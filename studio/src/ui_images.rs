//! The image repository: the controls that are found by their picture, by sets, and the chosen one with the part that is looked for. The pictures are taken from the open
//! program or from a file.

use super::*;
use openguitest_formats::images::Item;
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
    /// What is being written in one of its boxes, and in which one: its set, itself, which of its pictures and the box.
    typed: Option<((String, usize, usize, Value), String)>,
    /// The project that is being seen.
    project: usize,
    asking: Option<Asking>,
    /// Where the picture that has been asked for to the open program goes: its project, its set and its name.
    pub wanted: Option<(usize, String, String)>,
    /// For the captures: the window of the first picture of a project.
    pub part_of: Option<usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum Value {
    Name,
    Pixels,
    Colour,
}

enum Asking {
    Part(Part),
    /// Its project, its set, its place in it, its name and who uses it.
    Remove(usize, String, usize, String, Vec<Use>),
}

/// A picture of which the part that is looked for is chosen.
struct Part {
    p: usize,
    set: String,
    name: String,
    png: Vec<u8>,
    size: (usize, usize),
    texture: egui::TextureHandle,
    area: [usize; 4],
    /// Where the mouse was pressed, in pixels of the picture.
    from: Option<egui::Vec2>,
    /// Of a control that is already there: its place in its set and which of its pictures.
    of: Option<(usize, usize)>,
    /// The control that was chosen, of which it may be another picture: its set, its place, its name and whether it is so.
    more: Option<(String, usize, String, bool)>,
    fresh: bool,
    error: Option<String>,
}

enum Do {
    File,
    Part,
    Remove,
    RemoveLook,
    Name(String),
    Tolerate(i64, i64),
    Go(Use),
}

/// The area between two points of a picture, whole pixels, and inside it.
fn between(a: egui::Vec2, b: egui::Vec2, (width, height): (usize, usize)) -> [usize; 4] {
    let side = |a: f32, b: f32, most: usize| {
        let (from, to) = (a.min(b).floor().clamp(0.0, most as f32) as usize, a.max(b).ceil().clamp(0.0, most as f32) as usize);
        (from, to - from)
    };
    let ((x, w), (y, h)) = (side(a.x, b.x, width), side(a.y, b.y, height));
    [x, y, w, h]
}

/// A name for a control, with what it can have.
fn name_for(said: &str) -> String {
    let name: String = said.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') { name } else { format!("Image{name}") }
}

impl Images {
    pub fn see(&mut self, set: usize) {
        self.at = (set, 0, 0);
    }

    pub fn go(&mut self, (set, item): (usize, usize)) {
        self.at = (set, item, 0);
    }

    pub fn is_asking(&self) -> bool {
        self.asking.is_some()
    }

    fn texture(&mut self, ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
        if self.shown.as_ref().is_none_or(|s| s.0 != file) {
            let image = std::fs::read(file).ok().and_then(|b| runner::decode(&b)).map(|(w, h, p)| egui::ColorImage::from_rgba_unmultiplied([w, h], &p));
            self.shown = Some((file.into(), image.map(|i| ctx.load_texture("image", i, egui::TextureOptions::LINEAR))));
        }
        self.shown.as_ref()?.1.clone()
    }
}

impl Studio {
    pub(super) fn image_sets(&mut self, p: usize) -> Vec<(String, Vec<Item>)> {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return vec![] };
        let version = self.session.version;
        if self.images.read.as_ref().is_none_or(|r| r.0 != project.path || r.1 != version) {
            self.images.read = Some((project.path.clone(), version, self.session.image_sets(project)));
        }
        self.images.read.as_ref().map(|r| r.2.clone()).unwrap_or_default()
    }

    pub(super) fn images_view(&mut self, ui: &mut Ui, p: usize) {
        if self.images.project != p {
            self.commit_images();
            (self.images.project, self.images.typed) = (p, None);
        }
        let sets = self.image_sets(p);
        let Some(extra) = self.projects().get(p).and_then(|x| x.extras.iter().find(|x| x.kind == suite::ExtraKind::Images)) else { return };
        let files: Vec<PathBuf> = std::iter::once(extra.path.clone()).chain(extra.entries.iter().filter_map(|e| e.file.clone())).collect();
        let locked = files.iter().any(|f| self.session.locked(f));
        let modified = files.iter().any(|f| self.session.is_modified(f));
        let about = plan_ui::count(sets.iter().map(|s| s.1.len()).sum(), t!("picture"), t!("pictures"));
        heading(ui, icon::PICTURE, look().accent, "ImageRepository", modified, &about, |ui| {
            beside(ui, &about, look().dim).map(|r| r.on_hover_text(t!("Controls that are found by their picture")));
        });
        let (s, i, _) = self.images.at;
        if sets.get(s).is_none_or(|x| i >= x.1.len()) {
            self.images.at = (sets.iter().position(|x| !x.1.is_empty()).unwrap_or(0), 0, 0);
        }
        // Undoing may have taken out the one that was seen.
        let (s, i, which) = self.images.at;
        if sets.get(s).and_then(|x| x.1.get(i)).is_none_or(|x| which >= x.looks.len()) {
            self.images.at.2 = 0;
        }
        let mut done = None;
        if !locked {
            let (s, i, _) = self.images.at;
            let chosen = sets.get(s).is_some_and(|x| i < x.1.len());
            let set = sets.get(s).or(sets.first()).map_or_else(|| "ImageSet1".into(), |x| x.0.clone());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                self.aim_button(ui, inspect_ui::To::Picture(p, set.clone()), t!("Capture a control"));
                if ui.add(theme::button(icon::ADD, t!("Add a picture…"))).on_hover_text(t!("Copies a .png next to the others, and the part that is looked for is chosen")).clicked() {
                    done = Some(Do::File);
                }
                if theme::tool(ui, icon::EDIT, t!("Choose the part that is looked for…"), "", chosen) {
                    done = Some(Do::Part);
                }
                if theme::tool(ui, icon::DELETE, t!("Remove the picture…"), "", chosen) {
                    done = Some(Do::Remove);
                }
            });
            ui.add_space(4.0);
        }
        if sets.iter().all(|x| x.1.is_empty()) {
            if let Some(d) = done {
                self.image_done(ui.ctx(), p, &sets, d);
            }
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
                        if theme::row(ui, row).response.clicked() && self.commit_images() {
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
                done = self.image_side(ui, p, (set, i), item, locked).or(done.take());
            }
        });
        if let Some(d) = done {
            self.image_done(ui.ctx(), p, &sets, d);
        }
    }

    /// Takes what is being written in a box, before going to another control or saving.
    pub(super) fn commit_images(&mut self) -> bool {
        let Some((key, text)) = self.images.typed.take() else { return true };
        let (p, (set, index, look, which)) = (self.images.project, key.clone());
        let sets = self.projects().get(p).map(|x| self.session.image_sets(x)).unwrap_or_default();
        let Some(item) = sets.iter().find(|x| x.0 == set).and_then(|x| x.1.get(index)) else { return true };
        let Some(l) = item.looks.get(look).or(item.looks.first()) else { return true };
        let number = text.trim().parse::<i64>().ok();
        let done = match which {
            Value::Name if text != item.name => self.session.rename_image(p, &set, index, &text),
            Value::Pixels => number.filter(|n| *n != l.pixels && u32::try_from(*n).is_ok()).map_or(Ok(()), |n| self.session.tolerate_image(p, &set, (index, look), n, l.colour)),
            Value::Colour => number.filter(|n| *n != l.colour && u8::try_from(*n).is_ok()).map_or(Ok(()), |n| self.session.tolerate_image(p, &set, (index, look), l.pixels, n)),
            Value::Name => Ok(()),
        };
        if let Err(e) = done {
            self.message = Some((false, e));
            self.images.typed = Some((key, text));
            return false;
        }
        true
    }

    /// One of the values of the chosen control: what has been written, once its box is left.
    fn image_box(&mut self, ui: &mut Ui, key: (String, usize, usize, Value), value: &str, locked: bool) -> Option<String> {
        let mut text = self.images.typed.as_ref().filter(|t| t.0 == key).map_or_else(|| value.to_string(), |t| t.1.clone());
        let id = egui::Id::unique(("image value", match key.3 { Value::Name => "name", Value::Pixels => "pixels", Value::Colour => "colour" }));
        let r = ui.add_enabled(!locked, TextEdit::singleline(&mut text).id(id).desired_width(if key.3 == Value::Name { 320.0 } else { 90.0 }));
        if r.changed() {
            self.images.typed = Some((key.clone(), text));
        }
        // Without the focus, whoever it has gone to: nothing that was written is lost.
        if r.has_focus() { return None }
        self.images.typed.take_if(|t| t.0 == key).map(|t| t.1).filter(|t| t != value)
    }

    fn image_side(&mut self, ui: &mut Ui, p: usize, (set, index): (&str, usize), item: &Item, locked: bool) -> Option<Do> {
        let mut done = None;
        if item.looks.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                for (n, l) in item.looks.iter().enumerate() {
                    let name = if l.about.is_empty() { tf!("Picture {}", n + 1) } else { l.about.clone() };
                    if ui.selectable_label(self.images.at.2 == n, name).clicked() && self.commit_images() {
                        self.images.at.2 = n;
                    }
                }
                if !locked && ui.link(t!("Remove this one")).on_hover_text(t!("The control goes on being found by the others. The file stays on the disk")).clicked() && self.commit_images() {
                    done = Some(Do::RemoveLook);
                }
            });
        }
        let Some(l) = item.looks.get(self.images.at.2).or(item.looks.first()) else {
            ui.label(RichText::new(t!("It has no pictures")).color(look().dim));
            return None;
        };
        let height = (ui.available_height() - 260.0).max(120.0);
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
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, said, FontId::proportional(16.0), look().warn);
            }
        }
        ui.add_space(8.0);
        let written = format!("{set}.{}", item.name);
        let key = (self.images.read.as_ref().map(|r| r.0.clone()).unwrap_or_default(), self.session.version, written.clone());
        if self.images.uses.as_ref().is_none_or(|u| u.0 != key) {
            self.images.uses = Some((key, self.session.uses_of_images(p, &[&written]).remove(0)));
        }
        let uses = self.images.uses.as_ref().map(|u| u.1.clone()).unwrap_or_default();
        ScrollArea::vertical().id_salt("image values").auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("image values").num_columns(2).min_col_width(70.0).spacing([12.0, 5.0]).show(ui, |ui| {
                let key = |b: Value| (set.to_string(), index, self.images.at.2, b);
                let keys = [Value::Name, Value::Pixels, Value::Colour].map(key);
                let head = |ui: &mut Ui, name: &str, hint: &str| drop(ui.label(RichText::new(name).color(look().dim)).on_hover_text(hint));
                head(ui, t!("Name"), t!("What the steps call it. Changing it changes it in them too. The file keeps its name"));
                let [name, pixels, colour] = keys;
                done = self.image_box(ui, name, &item.name, locked).map(Do::Name).or(done.take());
                ui.end_row();
                for (name, hint, value) in [(t!("File"), "", l.file.display().to_string()), (t!("Size"), t!("Of the part that is looked for"), format!("{} × {}", l.area[2], l.area[3]))] {
                    head(ui, name, hint);
                    ui.add(egui::Label::new(&value).truncate()).on_hover_text(&value);
                    ui.end_row();
                }
                // What is not a number is as it was.
                head(ui, t!("Different pixels"), t!("How many may be different, at most"));
                if let Some(n) = self.image_box(ui, pixels, &l.pixels.to_string(), locked).and_then(|t| t.trim().parse::<u32>().ok()) {
                    done = Some(Do::Tolerate(n.into(), l.colour));
                }
                ui.end_row();
                head(ui, t!("Difference of colour"), t!("How much each colour of a pixel may change, from 0 to 255"));
                if let Some(n) = self.image_box(ui, colour, &l.colour.to_string(), locked).and_then(|t| t.trim().parse::<u8>().ok()) {
                    done = Some(Do::Tolerate(l.pixels, n.into()));
                }
                ui.end_row();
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
                    done = Some(Do::Go(u.clone()));
                }
            }
        });
        done
    }

    fn image_done(&mut self, ctx: &egui::Context, p: usize, sets: &[(String, Vec<Item>)], what: Do) {
        self.message = None;
        let (s, i, look) = self.images.at;
        let set = sets.get(s).or(sets.first()).map_or_else(|| "ImageSet1".into(), |x| x.0.clone());
        let item = sets.get(s).and_then(|x| x.1.get(i));
        let result = match (what, item) {
            (Do::File, _) => match files::choose_picture(t!("Add a picture"), self.session.home().as_deref()) {
                Some(f) => std::fs::read(&f).map_err(|e| tf!("{} cannot be read: {e}", f.display(); e = e)).and_then(|png| self.ask_which_part(ctx, p, &set, &name_of(&f), png)),
                None => Ok(()),
            },
            (Do::Part, Some(item)) => {
                let l = item.looks.get(look).or(item.looks.first()).cloned();
                l.ok_or(t!("It has no pictures").to_string()).and_then(|l| {
                    let png = std::fs::read(&l.file).map_err(|e| tf!("{} cannot be read: {e}", l.file.display(); e = e))?;
                    self.ask_which_part(ctx, p, &set, &item.name, png)?;
                    if let Some(Asking::Part(part)) = &mut self.images.asking {
                        (part.area, part.of) = (l.area, Some((i, look)));
                    }
                    Ok(())
                })
            }
            (Do::Remove, Some(item)) => {
                let uses = self.session.uses_of_images(p, &[&format!("{set}.{}", item.name)]).remove(0);
                self.images.asking = Some(Asking::Remove(p, set, i, item.name.clone(), uses));
                Ok(())
            }
            (Do::RemoveLook, Some(_)) => self.session.remove_look(p, &set, i, look).inspect(|()| self.images.at.2 = 0),
            (Do::Name(new), Some(_)) => self.session.rename_image(p, &set, i, &new),
            (Do::Tolerate(pixels, colour), Some(_)) => self.session.tolerate_image(p, &set, (i, look), pixels, colour),
            (Do::Go(u), _) => {
                self.go_to_use(&u);
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            self.message = Some((false, e));
        }
    }

    /// Asks which part of a picture is looked for, and how it is called: at first, all of it.
    pub(super) fn ask_which_part(&mut self, ctx: &egui::Context, p: usize, set: &str, name: &str, png: Vec<u8>) -> Result<(), String> {
        let (width, height, pixels) = runner::decode(&png).ok_or(t!("it is not a .png picture that can be read"))?;
        let texture = ctx.load_texture("part", egui::ColorImage::from_rgba_unmultiplied([width, height], &pixels), egui::TextureOptions::LINEAR);
        let (s, i, _) = self.images.at;
        let more = self.image_sets(p).get(s).filter(|x| x.0 == set).and_then(|x| Some((x.0.clone(), i, x.1.get(i)?.name.clone(), false)));
        self.images.asking = Some(Asking::Part(Part {
            more, p, set: set.into(), name: name_for(name), png, size: (width, height), texture, area: [0, 0, width, height], from: None, of: None, fresh: true, error: None,
        }));
        Ok(())
    }

    /// What is asked for before a picture enters, or goes.
    pub(super) fn image_window(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.images.part_of.take() {
            let sets = self.image_sets(p);
            self.image_done(ctx, p, &sets, Do::Part);
        }
        match self.images.asking.take() {
            Some(Asking::Part(part)) => self.part_window(ctx, part),
            Some(Asking::Remove(p, set, index, name, uses)) => {
                let title = tf!("Remove {}", name);
                let about = if uses.is_empty() { t!("Its picture stays on the disk.").to_string() } else { tf!("It is used by {}, that will fail without it. Its picture stays on the disk.", uses.iter().map(|u| u.name.as_str()).collect::<Vec<_>>().join(", ")) };
                let mut answer = None;
                let (_, leave) = dialog_ui::dialog(ctx, "remove image", 520.0, dialog_ui::Head { icon: icon::DELETE, shade: look().warn, title: &title, about: &about }, |ui| {
                    dialog_ui::foot(ui, |_| {}, |ui| {
                        if ui.add(if uses.is_empty() { dialog_ui::main(t!("Remove¦button")) } else { dialog_ui::danger(t!("Remove all the same")) }).clicked() {
                            answer = Some(true);
                        }
                        if ui.add(dialog_ui::other(t!("Cancel"))).clicked() {
                            answer = Some(false);
                        }
                    });
                });
                match answer {
                    Some(true) => self.message = Some(match self.session.remove_image(p, &set, index) {
                        Ok(()) => (true, tf!("{} removed. It has to be saved", name)),
                        Err(e) => (false, e),
                    }),
                    None if !leave => self.images.asking = Some(Asking::Remove(p, set, index, name, uses)),
                    _ => {}
                }
            }
            None => {}
        }
    }

    fn part_window(&mut self, ctx: &egui::Context, mut part: Part) {
        let (mut accept, mut cancel) = (false, false);
        let title = if part.of.is_some() { tf!("The part of {} that is looked for", part.name) } else { t!("A new picture").to_string() };
        let head = dialog_ui::Head { icon: icon::PICTURE, shade: look().accent, title: &title, about: t!("Drag over the picture to choose only a part: what does not change, without what is around it") };
        let (_, leave) = dialog_ui::dialog(ctx, "part of a picture", 900.0, head, |ui| {
            if let Some((_, _, name, so)) = part.more.as_mut().filter(|_| part.of.is_none()) {
                ui.horizontal(|ui| {
                    ui.radio_value(so, false, t!("Of a new control"));
                    ui.radio_value(so, true, tf!("Another picture of {name}"; name = name)).on_hover_text(t!("For a control that is not always seen in the same way: any of its pictures is it"));
                });
                ui.add_space(6.0);
            }
            if part.of.is_none() && !part.more.as_ref().is_some_and(|m| m.3) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t!("Name")).color(look().dim));
                    let r = ui.add(TextEdit::singleline(&mut part.name).id(egui::Id::unique("part name")).desired_width(260.0));
                    if std::mem::take(&mut part.fresh) {
                        r.request_focus();
                    }
                    accept |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    ui.add_space(12.0);
                    ui.label(RichText::new(t!("Set")).color(look().dim)).on_hover_text(t!("One that is not there yet is made"));
                    ui.add(TextEdit::singleline(&mut part.set).id(egui::Id::unique("part set")).desired_width(220.0));
                });
                ui.add_space(8.0);
            }
            let high = (ctx.content_rect().height() - 330.0).clamp(140.0, 620.0);
            let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), high), egui::Sense::drag());
            #[cfg(test)]
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("part of a picture"), rect));
            ui.painter().rect_filled(rect, 4.0, look().raised);
            let size = part.texture.resolution_vec2();
            let scale = (rect.width() / size.x).min(rect.height() / size.y).min(6.0) * 0.96;
            let at = egui::Rect::from_center_size(rect.center(), size * scale);
            ui.painter().image(part.texture.id(), at, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
            let pixel = |p: egui::Pos2| (p - at.min) / scale;
            if r.drag_started() {
                part.from = ctx.input(|i| i.pointer.press_origin()).map(pixel);
            }
            if let Some((from, to)) = part.from.zip(r.interact_pointer_pos().map(pixel)) {
                let area = between(from, to, part.size);
                // Only pressed, or out of it, it is not a part.
                if area[2] > 1 && area[3] > 1 {
                    part.area = area;
                }
            }
            if !r.dragged() {
                part.from = None;
            }
            let [x, y, w, h] = part.area.map(|n| n as f32 * scale);
            let chosen = egui::Rect::from_min_size(at.min + egui::vec2(x, y), egui::vec2(w, h));
            for around in [
                egui::Rect::from_min_max(at.min, egui::pos2(at.right(), chosen.top())), egui::Rect::from_min_max(egui::pos2(at.left(), chosen.bottom()), at.max),
                egui::Rect::from_min_max(egui::pos2(at.left(), chosen.top()), chosen.left_bottom()), egui::Rect::from_min_max(chosen.right_top(), egui::pos2(at.right(), chosen.bottom())),
            ] {
                ui.painter().rect_filled(around, 0.0, Color32::from_black_alpha(120));
            }
            ui.painter().rect_stroke(chosen, 0.0, egui::Stroke::new(2.0, look().bad), egui::StrokeKind::Outside);
            r.on_hover_cursor(egui::CursorIcon::Crosshair);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tf!("{} × {} pixels, from {}, {}", part.area[2], part.area[3], part.area[0], part.area[1])).color(look().dim));
                let whole = [0, 0, part.size.0, part.size.1];
                if part.area != whole && ui.link(t!("All of it")).clicked() {
                    part.area = whole;
                }
            });
            if let Some(e) = &part.error {
                ui.label(RichText::new(e).color(look().bad));
            }
            dialog_ui::foot(ui, |_| {}, |ui| {
                accept |= ui.add(dialog_ui::main(if part.of.is_some() { t!("Accept") } else { t!("Add") })).clicked();
                cancel |= ui.add(dialog_ui::other(t!("Cancel"))).clicked();
            });
        });
        if accept {
            let done = match part.of {
                Some(at) => self.session.choose_part(part.p, &part.set, at, part.size, part.area).map(|()| None),
                None if let Some((set, index, _, true)) = &part.more => self.session.add_look(part.p, set, *index, &part.png, part.area).map(|look| {
                    self.images.at.2 = look;
                    None
                }),
                None => {
                    let (p, set, name, png, area) = (part.p, part.set.trim().to_string(), part.name.trim().to_string(), part.png.clone(), part.area);
                    self.rearrange(|s| s.session.add_image(p, &set, &name, &png, area)).map(Some)
                }
            };
            match done {
                Ok(at) => {
                    if let Some((set, item)) = at {
                        self.images.go((set, item));
                        self.message = Some((true, tf!("{name} added. The list has to be saved"; name = part.name.trim())));
                    }
                    return;
                }
                Err(e) => part.error = Some(e),
            }
        }
        if !cancel && !leave {
            self.images.asking = Some(Asking::Part(part));
        }
    }

    /// The picture of a control of the open program has come.
    pub(super) fn picture_taken(&mut self, ctx: &egui::Context, png: Option<Vec<u8>>) {
        let Some((p, set, name)) = self.images.wanted.take() else { return };
        let done = png.ok_or(t!("It could not be seen: it may be hidden").to_string()).and_then(|png| self.ask_which_part(ctx, p, &set, &name, png));
        if let Err(e) = done {
            self.message = Some((false, e));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_has_whole_pixels_of_the_picture() {
        let at = |x: f32, y: f32| egui::vec2(x, y);
        assert_eq!(between(at(10.2, 5.9), at(3.7, 8.1), (100, 50)), [3, 5, 8, 4]);
        assert_eq!(between(at(-9.0, 40.0), at(300.0, 90.0), (100, 50)), [0, 40, 100, 10]);
        assert_eq!(between(at(120.0, 1.0), at(130.0, 2.0), (100, 50))[2], 0);
        assert_eq!((name_for("btn Pay-1"), name_for("1"), name_for("ñ")), ("btnPay1".into(), "Image1".into(), "Image".into()));
    }
}
