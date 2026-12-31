//! The image repository: the controls that are found by their picture, by sets, and the chosen one with the part that is looked for.

use super::*;
use openguitest_formats::images::{self, Item};
use openguitest_formats::xml::Doc;
use openguitest_studio::runner;
use openguitest_studio::session::Use;

/// What is known of the sets of a project, read again when something changes.
#[derive(Default)]
pub(super) struct Images {
    read: Option<(PathBuf, u64, Vec<(String, Vec<Item>)>)>,
    /// The chosen one: its set, itself and which of its pictures.
    at: (usize, usize, usize),
    shown: Option<(PathBuf, Option<egui::TextureHandle>)>,
    uses: Option<((PathBuf, u64, String), Vec<Use>)>,
}

impl Images {
    pub fn see(&mut self, set: usize) {
        self.at = (set, 0, 0);
    }

    pub fn go(&mut self, (set, item): (usize, usize)) {
        self.at = (set, item, 0);
    }

    fn texture(&mut self, ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
        if self.shown.as_ref().is_none_or(|s| s.0 != file) {
            let image = std::fs::read(file).ok().and_then(|b| runner::decode(&b)).map(|(w, h, p)| egui::ColorImage::from_rgba_unmultiplied([w, h], &p));
            self.shown = Some((file.into(), image.map(|i| ctx.load_texture("image", i, egui::TextureOptions::LINEAR))));
        }
        self.shown.as_ref()?.1.clone()
    }
}

/// The controls of each set of a project.
pub(super) fn sets_of(project: &Project) -> Vec<(String, Vec<Item>)> {
    let sets = project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Images).flat_map(|x| &x.entries);
    sets.map(|e| (e.name.clone(), e.file.as_deref().and_then(|f| Doc::open(f).ok()).map(|d| images::items(&d)).unwrap_or_default())).collect()
}

impl Studio {
    pub(super) fn image_sets(&mut self, p: usize) -> Vec<(String, Vec<Item>)> {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return vec![] };
        let version = self.session.version;
        if self.images.read.as_ref().is_none_or(|r| r.0 != project.path || r.1 != version) {
            self.images.read = Some((project.path.clone(), version, sets_of(project)));
        }
        self.images.read.as_ref().map(|r| r.2.clone()).unwrap_or_default()
    }

    pub(super) fn images_view(&mut self, ui: &mut Ui, p: usize) {
        let sets = self.image_sets(p);
        let about = plan_ui::count(sets.iter().map(|s| s.1.len()).sum(), t!("picture"), t!("pictures"));
        heading(ui, icon::PICTURE, look().accent, "ImageRepository", false, &about, |ui| {
            beside(ui, &about, look().dim).map(|r| r.on_hover_text(t!("Controls that are found by their picture. They are added in TestComplete")));
        });
        let (s, i, _) = self.images.at;
        if sets.get(s).is_none_or(|x| i >= x.1.len()) {
            self.images.at = (sets.iter().position(|x| !x.1.is_empty()).unwrap_or(0), 0, 0);
        }
        if sets.iter().all(|x| x.1.is_empty()) {
            ui.label(RichText::new(t!("This project has no pictures")).color(look().dim));
            return;
        }
        let area = ui.available_rect_before_wrap();
        let middle = area.left() + (area.width() * 0.3).clamp(180.0, 380.0);
        ui.painter().vline(middle + 8.0, area.y_range(), egui::Stroke::new(1.0, look().line));
        let left = egui::Rect::from_min_max(area.min, egui::pos2(middle, area.bottom()));
        let right = egui::Rect::from_min_max(egui::pos2(middle + 18.0, area.top()), area.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            ScrollArea::vertical().id_salt("images").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (s, (set, items)) in sets.iter().enumerate() {
                    ui.add_space(6.0);
                    ui.label(RichText::new(set).font(FontId::new(14.0, theme::bold())).color(look().strong));
                    for (i, item) in items.iter().enumerate() {
                        let mut line = Line::default();
                        line.plain(&item.name, look().text);
                        if item.looks.len() > 1 {
                            line.small(&format!("   {}", plan_ui::count(item.looks.len(), t!("picture"), t!("pictures"))), look().faint);
                        }
                        let mut row = Row::flat(icon::PICTURE, look().accent, line);
                        row.selected = (self.images.at.0, self.images.at.1) == (s, i);
                        if theme::row(ui, row).response.clicked() {
                            self.images.at = (s, i, 0);
                        }
                    }
                }
            });
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            ui.set_clip_rect(right.intersect(ui.clip_rect()));
            let (s, i, _) = self.images.at;
            if let Some((set, item)) = sets.get(s).and_then(|x| Some((&x.0, x.1.get(i)?))) {
                self.image_side(ui, p, set, item);
            }
        });
    }

    fn image_side(&mut self, ui: &mut Ui, p: usize, set: &str, item: &Item) {
        if item.looks.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                for (n, l) in item.looks.iter().enumerate() {
                    let name = if l.about.is_empty() { (n + 1).to_string() } else { l.about.clone() };
                    if ui.selectable_label(self.images.at.2 == n, name).clicked() {
                        self.images.at.2 = n;
                    }
                }
            });
        }
        let Some(l) = item.looks.get(self.images.at.2).or(item.looks.first()) else {
            ui.label(RichText::new(t!("It has no pictures")).color(look().dim));
            return;
        };
        let height = (ui.available_height() - 220.0).max(120.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
        ui.painter().rect_filled(rect, 4.0, look().raised);
        let texture = self.images.texture(ui.ctx(), &l.file);
        match &texture {
            Some(t) => {
                let size = t.resolution_vec2();
                let scale = (rect.width() / size.x).min(rect.height() / size.y).min(4.0) * 0.94;
                let at = egui::Rect::from_center_size(rect.center(), size * scale);
                ui.painter().image(t.id(), at, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                // The control, in all that was captured around it.
                let [x, y, w, h] = l.area.map(|n| n as f32 * scale);
                ui.painter().rect_stroke(egui::Rect::from_min_size(at.min + egui::vec2(x, y), egui::vec2(w, h)), 0.0, egui::Stroke::new(2.0, look().bad), egui::StrokeKind::Outside);
            }
            None => {
                let said = if l.file.is_file() { t!("The file is there, but it is not a .png picture that can be read") } else { t!("The file of this picture is missing") };
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, said, FontId::proportional(15.0), look().warn);
            }
        }
        ui.add_space(8.0);
        let written = format!("{set}.{}", item.name);
        let key = (self.images.read.as_ref().map(|r| r.0.clone()).unwrap_or_default(), self.session.version, written.clone());
        if self.images.uses.as_ref().is_none_or(|u| u.0 != key) {
            self.images.uses = Some((key, self.session.uses_of_images(p, &[&written]).remove(0)));
        }
        let uses = self.images.uses.as_ref().map(|u| u.1.clone()).unwrap_or_default();
        let mut go = None;
        ScrollArea::vertical().id_salt("image values").auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("image values").num_columns(2).min_col_width(70.0).spacing([12.0, 5.0]).show(ui, |ui| {
                let mut value = |name: &str, hint: &str, value: String| {
                    ui.label(RichText::new(name).color(look().dim)).on_hover_text(hint);
                    ui.add(egui::Label::new(&value).truncate()).on_hover_text(&value);
                    ui.end_row();
                };
                value(t!("File"), "", l.file.display().to_string());
                value(t!("Size"), t!("Of the part that is looked for"), format!("{} × {}", l.area[2], l.area[3]));
                value(t!("Different pixels"), t!("How many may be different, at most"), l.pixels.to_string());
                value(t!("Difference of colour"), t!("How much each colour of a pixel may change, from 0 to 255"), l.colour.to_string());
            });
            ui.add_space(8.0);
            ui.label(RichText::new(t!("Who uses it¦picture")).font(FontId::new(14.0, theme::bold())).color(look().strong));
            if uses.is_empty() {
                ui.label(RichText::new(tf!("Nobody in this project: no step or script names {name}"; name = written)).color(look().dim));
            }
            for u in &uses {
                let mut line = Line::default();
                line.plain(&u.name, look().text);
                let (symbol, shade) = if u.lines.is_empty() { (icon::TEST, look().accent) } else { (icon::CODE, look().violet) };
                if theme::row(ui, Row::flat(symbol, shade, line)).response.on_hover_text(t!("Go there")).clicked() {
                    go = Some(u.clone());
                }
            }
        });
        if let Some(u) = go {
            self.go_to_use(&u);
        }
    }
}
