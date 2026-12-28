//! Pictures that the screen is compared with: the list at the left and, at the right, the chosen one.

use super::*;
use super::columns_ui::Fixed;
use openguitest_studio::{log, regions, runner};
use openguitest_studio::session::Use;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

const BOX: f32 = 84.0;

/// What the disk says of a picture.
#[derive(Clone, Default, PartialEq)]
struct Facts {
    there: bool,
    /// Width, height and bits of each pixel, when it can be read.
    size: Option<(u32, u32, usize)>,
    changed: Option<SystemTime>,
}

fn facts(file: &Path) -> Facts {
    let changed = file.metadata().ok().filter(|m| m.is_file()).map(|m| m.modified().ok());
    let size = std::fs::File::open(file).ok().and_then(|f| {
        let read = png::Decoder::new(std::io::BufReader::new(f)).read_info().ok()?;
        let i = read.info();
        Some((i.width, i.height, i.bits_per_pixel()))
    });
    Facts { there: changed.is_some(), size, changed: changed.flatten() }
}

/// What is known of the list that is seen.
#[derive(Default)]
pub(super) struct Regions {
    row: usize,
    follow: bool,
    list: PathBuf,
    find: String,
    /// Asked apart now and then: a folder of the network may take long.
    asked: Option<(Instant, u64)>,
    answer: Option<Receiver<Vec<(PathBuf, Facts)>>>,
    known: HashMap<PathBuf, Facts>,
    /// Who names each one, and when it was looked for.
    uses: Option<(u64, Vec<Vec<Use>>)>,
    shown: Option<(PathBuf, Option<SystemTime>, Option<egui::TextureHandle>)>,
    /// Points for each pixel. Nothing: as big as it fits.
    scale: Option<f32>,
    /// Part of the width for the list.
    part: Option<f32>,
    columns: Vec<f32>,
    asking: Option<Asking>,
}

enum Asking {
    Remove(PathBuf, String),
    /// Another picture, for its file.
    Replace(PathBuf, String, PathBuf),
}

enum Do {
    Add,
    Remove(usize),
    Replace(usize),
    Update(usize),
    Go(Use),
}

impl Regions {
    pub fn choose(&mut self, i: usize) {
        (self.row, self.follow) = (i, true);
    }

    /// One that has been chosen in the tree, before its list is seen.
    pub fn see(&mut self, list: PathBuf, i: usize) {
        if self.list != list {
            *self = Regions { list, part: self.part, columns: std::mem::take(&mut self.columns), ..Default::default() };
        }
        self.find.clear();
        self.choose(i);
    }

    pub fn is_asking(&self) -> bool {
        self.asking.is_some()
    }

    fn look(&mut self, ctx: &egui::Context, files: Vec<PathBuf>, version: u64) {
        const PAUSE: Duration = Duration::from_secs(3);
        if let Some(answer) = &self.answer {
            match answer.try_recv() {
                Err(TryRecvError::Empty) => return,
                found => {
                    self.known = found.map(|f| f.into_iter().collect()).unwrap_or_default();
                    self.answer = None;
                }
            }
        }
        if let Some((at, _)) = self.asked.filter(|(at, v)| *v == version && at.elapsed() < PAUSE) {
            return ctx.request_repaint_after(PAUSE.saturating_sub(at.elapsed()));
        }
        let (send, answer) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        let begun = std::thread::Builder::new().name("pictures".into()).spawn(move || {
            let _ = send.send(files.into_iter().map(|f| (f.clone(), facts(&f))).collect());
            ctx.request_repaint();
        });
        (self.asked, self.answer) = (Some((Instant::now(), version)), begun.ok().map(|_| answer));
    }

    /// The chosen picture, read again when it changes.
    fn texture(&mut self, ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
        let changed = self.known.get(file).and_then(|f| f.changed);
        if self.shown.as_ref().is_none_or(|s| s.0 != file || s.1 != changed) {
            let image = std::fs::read(file).ok().and_then(|b| runner::decode(&b)).map(|(w, h, p)| egui::ColorImage::from_rgba_unmultiplied([w, h], &p));
            // Each pixel is seen when it is made bigger: they are small.
            let options = egui::TextureOptions { magnification: egui::TextureFilter::Nearest, ..egui::TextureOptions::LINEAR };
            self.shown = Some((file.into(), changed, image.map(|i| ctx.load_texture("region", i, options))));
        }
        self.shown.as_ref()?.2.clone()
    }
}

impl Studio {
    pub(super) fn regions_view(&mut self, ui: &mut Ui, p: usize, e: usize) {
        let Some(extra) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)?.extras.get(e)) else { return };
        let list = extra.path.clone();
        let all: Vec<(String, PathBuf, bool)> = extra.entries.iter().map(|x| {
            (x.name.clone(), x.file.clone().unwrap_or_default(), x.fields.get(regions::UPDATE).is_some_and(|f| f.value.eq_ignore_ascii_case("True")))
        }).collect();
        let (locked, modified, version) = (self.session.locked(&list), self.session.is_modified(&list), self.session.version);
        let mut r = std::mem::take(&mut self.regions);
        if r.list != list {
            let (part, columns, row) = (r.part, std::mem::take(&mut r.columns), if r.follow { r.row } else { 0 });
            r = Regions { list: list.clone(), part, columns, row, ..Default::default() };
        }
        r.row = r.row.min(all.len().saturating_sub(1));
        r.look(ui.ctx(), all.iter().map(|x| x.1.clone()).collect(), version);
        if r.uses.as_ref().is_none_or(|u| u.0 != version) {
            r.uses = Some((version, self.session.uses_of_regions(p, &all.iter().map(|x| x.0.as_str()).collect::<Vec<_>>())));
        }
        let gone = all.iter().filter(|x| r.known.get(&x.1).is_some_and(|f| !f.there)).count();
        let about = plan_ui::count(all.len(), t!("picture"), t!("pictures"));
        heading(ui, icon::PICTURE, look().accent, "Regions", modified, &about, |ui| {
            beside(ui, &about, look().dim).map(|r| r.on_hover_text(t!("Pictures to compare the screen with")));
            if gone > 0 && ui.available_width() > 16.0 {
                let said = tf!("{gone} without their file"; gone = gone);
                ui.label(theme::symbol(icon::WARNING, 13.0, look().warn)).on_hover_text(&said);
                beside(ui, &said, look().warn);
            }
        });
        let mut done = None;
        let at = r.row;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if !locked {
                if ui.add(theme::button(icon::ADD, t!("Add a picture…"))).on_hover_text(t!("Copies a .png next to the others and puts it in the list")).clicked() {
                    done = Some(Do::Add);
                }
                if theme::tool(ui, icon::REPEAT, t!("Replace the picture…"), "", !all.is_empty()) {
                    done = Some(Do::Replace(at));
                }
                if theme::tool(ui, icon::DELETE, t!("Remove the picture…"), "", !all.is_empty()) {
                    done = Some(Do::Remove(at));
                }
                ui.add_space(8.0);
            }
            ui.add(TextEdit::singleline(&mut r.find).hint_text(t!("Search")).desired_width(200.0));
        });
        ui.add_space(4.0);
        if all.is_empty() {
            ui.label(RichText::new(t!("This project has no pictures")).color(look().dim));
        } else {
            let area = ui.available_rect_before_wrap();
            let most = (area.width() - 300.0).max(320.0);
            let middle = area.left() + (area.width() * r.part.unwrap_or(0.58)).clamp(320.0, most);
            let bar = ui.interact(egui::Rect::from_center_size(egui::pos2(middle + 8.0, area.center().y), egui::vec2(10.0, area.height())), ui.scope_id().with("regions bar"), egui::Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if let Some(at) = bar.interact_pointer_pos().filter(|_| bar.dragged()) {
                r.part = Some(((at.x - 8.0 - area.left()) / area.width()).clamp(0.2, 0.8));
            }
            ui.painter().vline(middle + 8.0, area.y_range(), egui::Stroke::new(1.0, look().line));
            let left = egui::Rect::from_min_max(area.min, egui::pos2(middle, area.bottom()));
            let right = egui::Rect::from_min_max(egui::pos2(middle + 18.0, area.top()), area.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| region_list(ui, &mut r, &all, locked, &mut done));
            ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
                ui.set_clip_rect(right.intersect(ui.clip_rect()));
                self.region_side(ui, &mut r, &all[at], &mut done);
            });
        }
        self.regions = r;
        if let Some(d) = done.filter(|_| self.set_aside()) {
            self.region_done(p, &all, d);
        }
    }

    fn region_side(&mut self, ui: &mut Ui, r: &mut Regions, (name, file, _): &(String, PathBuf, bool), done: &mut Option<Do>) {
        let known = r.known.get(file).cloned();
        let there = known.as_ref().is_some_and(|f| f.there);
        let texture = if there { r.texture(ui.ctx(), file) } else { None };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if theme::tool(ui, icon::OPEN, t!("Open the picture"), "", there) {
                run_ui::open_outside(file);
            }
            if theme::tool(ui, icon::FOLDER, t!("See the folder"), "", true) {
                if there { run_ui::show_in_folder(file) } else { run_ui::open_outside(r.list.parent().unwrap_or(&r.list)) }
            }
            if theme::tool(ui, icon::COPY, t!("Copy the picture"), "", texture.is_some()) {
                if let Some((w, h, p)) = std::fs::read(file).ok().and_then(|b| runner::decode(&b)) {
                    ui.ctx().copy_image(egui::ColorImage::from_rgba_unmultiplied([w, h], &p));
                }
            }
            ui.separator();
            let now = r.scale.unwrap_or(4.0);
            if theme::tool(ui, icon::LESS, t!("Zoom out¦picture"), "", texture.is_some()) {
                r.scale = Some((now / 1.5).max(0.1));
            }
            if theme::tool(ui, icon::ADD, t!("Zoom in¦picture"), "", texture.is_some()) {
                r.scale = Some((now * 1.5).min(32.0));
            }
            if ui.selectable_label(r.scale.is_none(), t!("Fit")).clicked() {
                r.scale = None;
            }
            let real = 1.0 / ui.ctx().pixels_per_point();
            if ui.selectable_label(r.scale == Some(real), "100 %").clicked() {
                r.scale = Some(real);
            }
        });
        ui.add_space(4.0);
        // Below, its values; the picture takes the rest.
        let height = (ui.available_height() - 250.0).max(120.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
        ui.painter().rect_filled(rect, 4.0, look().raised);
        match &texture {
            Some(t) => {
                let size = t.resolution_vec2();
                let fit = (rect.width() / size.x).min(rect.height() / size.y).min(12.0) * 0.92;
                let scale = *r.scale.get_or_insert_with(|| fit);
                // It is not kept: it fits again when the room changes.
                if scale == fit {
                    r.scale = None;
                }
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    ScrollArea::both().id_salt(("picture", file)).auto_shrink(false).show(ui, |ui| {
                        let (place, _) = ui.allocate_exact_size((size * scale).max(rect.size() - egui::vec2(4.0, 4.0)), egui::Sense::hover());
                        let at = egui::Rect::from_center_size(place.center(), size * scale);
                        ui.painter().image(t.id(), at, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                        ui.painter().rect_stroke(at, 0.0, egui::Stroke::new(1.0, look().line), egui::StrokeKind::Outside);
                    });
                });
            }
            None => {
                let (said, shade) = match &known {
                    None => (t!("Looking for it…"), look().dim),
                    Some(f) if !f.there => (t!("The file of this picture is missing"), look().warn),
                    _ => (t!("The file is there, but it is not a .png picture that can be read"), look().warn),
                };
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, said, FontId::proportional(15.0), shade);
            }
        }
        ui.add_space(8.0);
        ScrollArea::vertical().id_salt(("region values", file)).auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("region values").num_columns(2).min_col_width(70.0).spacing([12.0, 5.0]).show(ui, |ui| {
                ui.label(RichText::new(t!("Name")).color(look().dim)).on_hover_text(t!("What the steps call it. Changing it changes it in them too. The file keeps its name"));
                self.input(ui, &Place::App(r.list.clone(), r.row, regions::NAME), 420.0);
                ui.end_row();
                ui.label(RichText::new(t!("File")).color(look().dim));
                let path = file.display().to_string();
                ui.add(egui::Label::new(RichText::new(&path).monospace().color(if known.as_ref().is_some_and(|f| !f.there) { look().warn } else { look().text })).truncate()).on_hover_text(&path);
                ui.end_row();
                if let Some((w, h, bits)) = known.as_ref().and_then(|f| f.size) {
                    ui.label(RichText::new(t!("Size")).color(look().dim));
                    ui.label(tf!("{w} × {h} pixels, of {bits} bits"; w = w, h = h, bits = bits));
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            let uses = r.uses.as_ref().and_then(|u| u.1.get(r.row)).map(Vec::as_slice).unwrap_or_default();
            ui.label(RichText::new(t!("Who uses it¦picture")).font(FontId::new(14.0, theme::bold())).color(look().strong));
            if uses.is_empty() {
                ui.label(RichText::new(tf!("Nobody in this project: no step or script names {name}"; name = name)).color(look().dim));
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            for u in uses {
                let script = !u.lines.is_empty();
                let mut line = Line::default();
                line.plain(&u.name, look().text);
                line.small(&if script { tf!("   line {}", u.lines.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")) } else { format!("   {}", plan_ui::count(u.steps.len(), t!("step"), t!("steps"))) }, look().faint);
                if theme::row(ui, if script { Row::flat(icon::CODE, look().violet, line) } else { Row::flat(icon::TEST, look().accent, line) }).response.on_hover_text(t!("Go there")).clicked() {
                    *done = Some(Do::Go(u.clone()));
                }
            }
        });
    }

    fn region_done(&mut self, p: usize, all: &[(String, PathBuf, bool)], what: Do) {
        self.message = None;
        let list = self.regions.list.clone();
        let result = match what {
            Do::Add => match files::choose_picture(t!("Add a picture"), list.parent()) {
                Some(f) => self.session.add_region(p, &f).map(|(_, name)| {
                    self.regions.find.clear();
                    self.regions.choose(all.len());
                    self.message = Some((true, tf!("{name} added. The list has to be saved"; name = name)));
                }),
                None => Ok(()),
            },
            Do::Replace(i) => {
                if let Some(f) = files::choose_picture(&tf!("New picture for {}", all[i].0), all[i].1.parent().filter(|f| f.is_dir())) {
                    self.regions.asking = Some(Asking::Replace(list, all[i].0.clone(), f));
                }
                Ok(())
            }
            Do::Remove(i) => {
                self.regions.asking = Some(Asking::Remove(list, all[i].0.clone()));
                Ok(())
            }
            Do::Update(i) => self.session.set(&Place::App(list, i, regions::UPDATE), if all[i].2 { "False" } else { "True" }),
            Do::Go(u) => {
                self.go_to_use(&u);
                Ok(())
            }
        };
        if let Err(e) = result {
            self.message = Some((false, e));
        }
    }

    /// Before taking a picture out, or writing over its file.
    pub(super) fn region_window(&mut self, ctx: &egui::Context) {
        let Some(asking) = &self.regions.asking else { return };
        let (Asking::Remove(list, name) | Asking::Replace(list, name, _)) = asking;
        let place = self.session.programs(list).and_then(|l| l.iter().position(|e| e.name == *name).map(|i| (i, l[i].file.clone().unwrap_or_default())));
        let Some((i, file)) = place else {
            self.regions.asking = None;
            return;
        };
        let users = self.regions.uses.as_ref().filter(|_| self.regions.list == *list).and_then(|u| u.1.get(i)).map_or(0, Vec::len);
        let (title, about, yes) = match asking {
            Asking::Remove(..) => (tf!("Remove {name}¦picture"; name = name), t!("It is removed from the list of the project. Its file is not deleted, and Ctrl+Z brings it back.").to_string(), t!("Remove¦button")),
            Asking::Replace(_, _, new) => (
                tf!("Replace the picture of {name}"; name = name),
                tf!("{} is written with {}. The change is immediate and cannot be undone with Ctrl+Z.", file.display(), new.display()), t!("Replace¦picture"),
            ),
        };
        let removing = matches!(asking, Asking::Remove(..));
        let mut answer = None;
        let (_, leave) = dialog_ui::dialog(ctx, "region", 560.0, dialog_ui::Head { icon: if removing { icon::DELETE } else { icon::PICTURE }, shade: if removing { look().bad } else { look().warn }, title: &title, about: &about }, |ui| {
            if removing && users > 0 {
                ui.add(egui::Label::new(RichText::new(tf!("It is used in {} without it", plan_ui::count(users, t!("place, which will fail"), t!("places, which will fail")))).color(look().warn)).wrap());
            }
            dialog_ui::foot(ui, |_| {}, |ui| {
                if ui.add(if removing { dialog_ui::danger(yes) } else { dialog_ui::main(yes) }).clicked() {
                    answer = Some(true);
                }
                if ui.add(dialog_ui::other(t!("Cancel"))).clicked() {
                    answer = Some(false);
                }
            });
        });
        if answer.is_none() && !leave {
            return;
        }
        let Some(asking) = self.regions.asking.take().filter(|_| answer == Some(true)) else { return };
        let said = match &asking {
            Asking::Remove(list, name) => self.session.remove_region(list, i).map(|_| tf!("{name} removed. The list has to be saved"; name = name)),
            Asking::Replace(list, name, new) => self.session.replace_region(list, i, new).map(|_| tf!("{name} has the new picture"; name = name)),
        };
        self.message = Some(match said {
            Ok(s) => (true, s),
            Err(e) => (false, e),
        });
    }
}

/// The table of the left.
fn region_list(ui: &mut Ui, r: &mut Regions, all: &[(String, PathBuf, bool)], locked: bool, done: &mut Option<Do>) {
    let mut parts = columns_ui::parts(&r.columns, &[0.5, 0.72]);
    let (starts, moved) = columns_ui::head(ui, "regions", &[Fixed { name: t!("Update"), hint: t!("Update: TestComplete takes the picture again instead of comparing it. OpenGUITest does not change it: it always compares"), width: BOX }],
        &[(t!("Name"), ""), (t!("Size"), t!("In pixels")), (t!("Date"), t!("When the file was changed"))], &mut parts);
    if moved {
        r.columns = parts;
    }
    let wanted = r.find.trim().to_string();
    let seen: Vec<usize> = (0..all.len()).filter(|i| matches(&all[*i].0, &wanted)).collect();
    if seen.is_empty() {
        ui.label(RichText::new(t!("None is called that")).color(look().dim));
    }
    let at = seen.iter().position(|i| *i == r.row).filter(|_| std::mem::take(&mut r.follow));
    ui.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical().id_salt((&r.list, "regions")).auto_shrink(false).show_rows(ui, ROW, seen.len(), |ui, range| {
        if let Some(at) = at {
            theme::show_row(ui, at, range.start);
        }
        for i in seen[range.start.min(seen.len())..range.end.min(seen.len())].iter().copied() {
            let (name, file, update) = &all[i];
            let known = r.known.get(file);
            let gone = known.is_some_and(|f| !f.there);
            let idle = r.uses.as_ref().and_then(|u| u.1.get(i)).is_some_and(Vec::is_empty);
            let mut line = Line::default();
            line.plain(name, if gone { look().warn } else if idle { look().dim } else { look().text });
            let cell = |text: String| {
                let mut l = Line::default();
                l.plain(&text, if gone { look().warn } else { look().dim });
                l
            };
            let size = known.and_then(|f| f.size);
            let cells = vec![
                (starts[0], cell(match size { Some((w, h, _)) => format!("{w} × {h}"), None if gone => t!("the file is missing").into(), _ => String::new() })),
                (starts[1], cell(known.and_then(|f| f.changed).map(log::date).unwrap_or_default())),
            ];
            let row = theme::row(ui, Row {
                selected: i == r.row, tight: true, check: Some(*update), wide: BOX, icon: if gone { icon::WARNING } else { icon::PICTURE },
                mark: if gone { look().warn } else { look().accent }, line, cells, ..Default::default()
            });
            if row.check_clicked && !locked {
                *done = Some(Do::Update(i));
            } else if row.response.clicked() {
                r.row = i;
                if row.response.double_clicked() && !gone {
                    run_ui::open_outside(file);
                }
            }
            let hint = if gone { tf!("The file {} is missing", file.display()) } else { file.display().to_string() };
            row.response.on_hover_text_at_pointer(if idle { tf!("{hint}\nUnused: no step or script of this project names it"; hint = hint) } else { hint });
        }
    });
}
