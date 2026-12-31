//! The controls that are kept with their properties, to compare those of the application with them; and the window that keeps one, from the inspector.

use super::*;
use openguitest_studio::objects::{self, Kept, Spot, sort};
use openguitest_studio::regions;
use openguitest_studio::session::Use;

/// What is seen of one of them: what is unfolded, what is looked for and the value that is being typed.
#[derive(Default)]
struct Seeing {
    /// The outer one is unfolded, unless it is here; the others, only when they are.
    folded: bool,
    open: HashSet<Vec<usize>>,
    search: String,
    /// Only what is compared.
    chosen: bool,
    typing: Option<(Spot, String)>,
}

/// What is done in the list of controls and properties.
enum Act {
    Select(Spot, bool),
    Value(Spot, String),
}

/// A control of the application that is going to be kept.
struct Storing {
    p: usize,
    /// Its number in the inspector.
    object: u64,
    name: String,
    kept: Kept,
    /// The same as it was read, to know what has been typed.
    read: Kept,
    /// What it has inside, of both, when it is left out: it may be wanted again.
    aside: Option<(Vec<Kept>, Vec<Kept>)>,
    inside: bool,
    seeing: Seeing,
    /// It is being read again, with what is inside or without it.
    reading: bool,
    error: Option<String>,
    fresh: bool,
}

/// Puts in what has been read again what had been chosen, and what had been typed.
fn carry(new: &mut Kept, old: &Kept, read: &Kept) {
    new.selected = old.selected;
    for p in &mut new.properties {
        let of = |k: &Kept| k.properties.iter().find(|o| o.name == p.name).cloned();
        if let (Some(o), Some(r)) = (of(old), of(read)) {
            p.selected = o.selected;
            if o.value != r.value {
                p.value = o.value;
            }
        }
    }
    let names: Vec<String> = new.children.iter().map(|c| c.name.clone()).collect();
    for (i, at) in objects::pair(&old.children, &names).into_iter().enumerate() {
        if let (Some(n), Some(r)) = (at, read.children.get(i)) {
            carry(&mut new.children[n], &old.children[i], r);
        }
    }
}

/// What a control is being read for.
enum Reading {
    /// To keep it in a project.
    New(usize),
    /// To put it in the place of one: its file and its name.
    Again(PathBuf, String),
}

#[derive(Default)]
pub(super) struct Objects {
    uses: Option<(PathBuf, u64, Vec<Vec<Use>>)>,
    seeing: Option<(PathBuf, Seeing)>,
    reading: Option<Reading>,
    storing: Option<Storing>,
    /// The one that has to be brought up to date with the control that is chosen in the inspector.
    pub(super) again: Option<(PathBuf, String)>,
}

/// What is done with them, after they are drawn.
enum Do {
    See(usize),
    Remove(usize),
    Go(Use),
    /// Another control instead of one, or a new one: from the application.
    Look(Option<(PathBuf, String)>),
    File,
    Act(PathBuf, Act),
}

/// A line of the list: how deep it is, and what it is.
struct Row {
    depth: usize,
    spot: Spot,
}

fn rows(kept: &Kept, s: &Seeing) -> Vec<Row> {
    fn walk(k: &Kept, path: &[usize], s: &Seeing, wanted: &str, out: &mut Vec<Row>) {
        let (depth, at) = (path.len(), out.len());
        out.push(Row { depth, spot: (path.to_vec(), None) });
        // What is looked for is seen wherever it is.
        if wanted.is_empty() && if path.is_empty() { s.folded } else { !s.open.contains(path) } {
            return;
        }
        let fits = |p: &objects::Property| (!s.chosen || p.selected) && (wanted.is_empty() || p.name.to_lowercase().contains(wanted) || p.value.to_lowercase().contains(wanted));
        out.extend(k.properties.iter().enumerate().filter(|(_, p)| fits(p)).map(|(i, _)| Row { depth: depth + 1, spot: (path.to_vec(), Some(i)) }));
        for (i, c) in k.children.iter().enumerate() {
            walk(c, &[path, &[i]].concat(), s, wanted, out);
        }
        if !wanted.is_empty() && out.len() == at + 1 && !path.is_empty() && !k.name.to_lowercase().contains(wanted) {
            out.pop();
        }
    }
    let mut out = Vec::new();
    walk(kept, &[], s, &s.search.trim().to_lowercase(), &mut out);
    out
}

/// The controls and their properties, with a box for what is compared.
fn list(ui: &mut Ui, kept: &Kept, s: &mut Seeing, locked: bool, high: f32) -> Option<Act> {
    let mut act = None;
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut s.search).hint_text(t!("Search a property or a value")).margin(Margin::symmetric(8, 5)).desired_width(260.0));
        ui.checkbox(&mut s.chosen, t!("Only what is compared"));
        ui.label(RichText::new(tf!("{}, {} compared", plan_ui::count(kept.count(), t!("control"), t!("controls")), plan_ui::count(kept.compared(), t!("property"), t!("properties")))).small().color(look().dim));
    });
    ui.add_space(6.0);
    let all = rows(kept, s);
    let mut fold = None;
    ScrollArea::vertical().id_salt("stored object").max_height(high).auto_shrink([false, false]).show_rows(ui, ROW, all.len(), |ui, range| {
        for row in &all[range] {
            let Some(k) = kept.at(&row.spot.0) else { continue };
            ui.push_id(&row.spot, |ui| ui.horizontal(|ui| {
                ui.set_height(ROW);
                ui.add_space(18.0 * row.depth as f32);
                let property = row.spot.1.and_then(|i| k.properties.get(i));
                let mut on = property.map_or(k.selected, |p| p.selected);
                let Some(p) = property else {
                    let open = if row.spot.0.is_empty() { !s.folded } else { s.open.contains(&row.spot.0) };
                    if theme::tool(ui, if open { icon::DOWN } else { icon::RIGHT }, if open { t!("Fold") } else { t!("Unfold") }, "", true) {
                        fold = Some(row.spot.0.clone());
                    }
                    if ui.add_enabled(!locked, egui::Checkbox::without_text(&mut on)).on_hover_text(t!("Whether this control is compared. What it has inside has its own boxes")).changed() {
                        act = Some(Act::Select(row.spot.clone(), on));
                    }
                    ui.add(egui::Label::new(RichText::new(&k.name).strong().color(if k.selected { look().strong } else { look().faint })).truncate()).on_hover_text(&k.class);
                    return;
                };
                let counts = on && k.selected;
                if ui.add_enabled(!locked && k.selected, egui::Checkbox::new(&mut on, RichText::new(&p.name).color(if counts { look().text } else { look().faint }))).changed() {
                    act = Some(Act::Select(row.spot.clone(), on));
                }
                if let Some((_, text)) = s.typing.as_mut().filter(|t| t.0 == row.spot) {
                    let r = ui.add(TextEdit::singleline(text).desired_width(ui.available_width() - 8.0));
                    if r.lost_focus() {
                        if !ui.input(|i| i.key_pressed(Key::Escape)) {
                            act = Some(Act::Value(row.spot.clone(), text.clone()));
                        }
                        s.typing = None;
                    } else if !r.has_focus() {
                        r.request_focus();
                    }
                    return;
                }
                let first = p.value.lines().next().unwrap_or_default();
                let shown = if p.sort == sort::OBJECT { t!("an object, that is not compared").into() } else if first.len() < p.value.len() { format!("{first}…") } else { first.to_string() };
                let editable = !locked && p.sort != sort::OBJECT;
                let r = ui.add(egui::Label::new(RichText::new(if shown.is_empty() { t!("(empty)").into() } else { shown }).monospace().color(if counts && !p.value.is_empty() { look().dim } else { look().faint })).truncate().sense(egui::Sense::click()));
                let r = if editable { r.on_hover_text(format!("{}\n{}", p.value, t!("Click to change it"))) } else { r.on_hover_text(&p.value) };
                if r.clicked() && editable {
                    s.typing = Some((row.spot.clone(), p.value.clone()));
                }
            }));
        }
    });
    if let Some(path) = fold {
        if path.is_empty() {
            s.folded = !s.folded;
        } else if !s.open.remove(&path) {
            s.open.insert(path);
        }
    }
    act
}

impl Objects {
    #[cfg(test)]
    pub(super) fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Its window is open.
    pub(super) fn is_asking(&self) -> bool {
        self.storing.is_some()
    }
}

impl Studio {
    pub(super) fn objects_view(&mut self, ui: &mut Ui, p: usize, e: usize) {
        let Some(extra) = self.projects().get(p).and_then(|x| x.extras.get(e)) else { return };
        let list_file = extra.path.clone();
        let all: Vec<(String, PathBuf)> = extra.entries.iter().map(|x| (x.name.clone(), x.file.clone().unwrap_or_default())).collect();
        let (locked, modified, version) = (self.session.locked(&list_file), self.session.is_modified(&list_file), self.session.version);
        if self.objects.uses.as_ref().is_none_or(|u| u.0 != list_file || u.1 != version) {
            let names = all.iter().map(|x| x.0.as_str()).collect::<Vec<_>>();
            self.objects.uses = Some((list_file.clone(), version, self.session.uses_of_objects(p, &names)));
        }
        let uses = self.objects.uses.as_ref().map(|u| u.2.clone()).unwrap_or_default();
        let about = plan_ui::count(all.len(), t!("object"), t!("objects"));
        heading(ui, icon::CONTROL, look().accent, "Objects", modified, &about, |ui| {
            beside(ui, &about, look().dim).map(|r| r.on_hover_text(t!("Controls with their properties, to compare those of the application with them. A script or a step does it: Objects.Name.Check(…)")));
        });
        let only = self.stored_at.filter(|s| (s.0, s.1) == (p, e) && s.2 < all.len()).map(|s| s.2);
        let mut act = None;
        if only.is_some() {
            if ui.add(theme::button(icon::LEFT, t!("All of them"))).clicked() {
                self.stored_at = None;
            }
        } else if !locked {
            ui.horizontal(|ui| {
                if ui.add(theme::button(icon::ADD, t!("Store an object of the application…"))).on_hover_text(t!("It is chosen in the inspector")).clicked() {
                    act = Some(Do::Look(None));
                }
                if ui.add(theme::button(icon::ADD, t!("Add a file…"))).on_hover_text(t!("Copies it next to the others and puts it in the list")).clicked() {
                    act = Some(Do::File);
                }
            });
        }
        ui.add_space(6.0);
        ScrollArea::vertical().id_salt(("objects", &list_file, only)).auto_shrink([false, only.is_some()]).show(ui, |ui| {
            if all.is_empty() {
                ui.label(RichText::new(t!("This project has no objects")).color(look().dim));
            }
            for (i, (name, file)) in all.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)) {
                let kept = self.session.object(file);
                Frame::new().fill(look().panel).corner_radius(6.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(theme::symbol(if kept.is_ok() { icon::CONTROL } else { icon::WARNING }, 14.0, if kept.is_ok() { look().accent } else { look().warn }));
                        self.input(ui, &Place::App(list_file.clone(), i, regions::NAME), 320.0);
                        if only.is_none() && theme::tool(ui, icon::LOOK, t!("See what it has"), "", kept.is_ok()) {
                            act = Some(Do::See(i));
                        }
                        if theme::tool(ui, icon::REPEAT, t!("Update from the application: its control is chosen in the inspector"), "", kept.is_ok() && !self.session.locked(file)) {
                            act = Some(Do::Look(Some((file.clone(), name.clone()))));
                        }
                        if !locked && theme::tool(ui, icon::DELETE, t!("Remove it from the list"), "", true) {
                            act = Some(Do::Remove(i));
                        }
                    });
                    match &kept {
                        Ok(k) => drop(ui.add(egui::Label::new(RichText::new(format!("{}: {}", k.name, tf!("{}, {} compared", plan_ui::count(k.count(), t!("control"), t!("controls")), plan_ui::count(k.compared(), t!("property"), t!("properties"))))).small().color(look().dim)).truncate())),
                        Err(e) => drop(ui.label(RichText::new(e).small().color(look().warn))),
                    }
                    let users = uses.get(i).map(Vec::as_slice).unwrap_or_default();
                    if users.is_empty() {
                        ui.label(RichText::new(tf!("Nobody in this project: no step or script names {name}"; name = name)).small().color(look().faint));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for u in users {
                            if ui.link(RichText::new(&u.name).small()).on_hover_text(t!("Go there")).clicked() {
                                act = Some(Do::Go(u.clone()));
                            }
                        }
                    });
                });
                ui.add_space(6.0);
            }
        });
        if let Some((_, file)) = only.and_then(|i| all.get(i)) && let Ok(kept) = self.session.object(file) {
            if self.objects.seeing.as_ref().is_none_or(|s| s.0 != *file) {
                self.objects.seeing = Some((file.clone(), Seeing::default()));
            }
            let (locked, high) = (self.session.locked(file), ui.available_height() - 40.0);
            if let Some((_, s)) = &mut self.objects.seeing && let Some(a) = list(ui, &kept, s, locked, high) {
                act = Some(Do::Act(file.clone(), a));
            }
        }
        let Some(act) = act else { return };
        if !self.set_aside() {
            return;
        }
        self.message = None;
        let done = match act {
            Do::See(i) => {
                self.see_stored(p, e, i);
                Ok(())
            }
            Do::Go(u) => {
                self.go_to_use(&u);
                Ok(())
            }
            Do::Remove(i) => {
                self.ask_to_remove(Node::Stored(p, e, i));
                Ok(())
            }
            Do::Look(again) => {
                self.look_for_object(again);
                Ok(())
            }
            Do::File => match files::choose_existing(t!("Add an object"), &[(t!("Stored objects"), "tcObject")], self.session.home().as_deref()).into_iter().next() {
                Some(f) => self.session.add_object_file(p, &f).map(|(_, name)| self.message = Some((true, tf!("{name} added. The list has to be saved"; name = name)))),
                None => Ok(()),
            },
            Do::Act(file, Act::Select(spot, on)) => self.session.select_in_object(&file, spot, on),
            Do::Act(file, Act::Value(spot, value)) => self.session.set_in_object(&file, spot, &value),
        };
        if let Err(e) = done {
            self.message = Some((false, e));
        }
    }

    /// Goes to the inspector to choose the control of a new one, or of one that has to be brought up to date.
    fn look_for_object(&mut self, again: Option<(PathBuf, String)>) {
        self.choose(Chosen::Live);
        let said = match &again {
            Some((_, name)) => tf!("Choose the control of {name} and press Update {name}"; name = name),
            None => t!("Choose the control and press Store Object").into(),
        };
        self.objects.again = again;
        self.inspector_says(said);
    }

    /// In the inspector, below what is known of a control of the application.
    pub(super) fn store_buttons(&mut self, ui: &mut Ui, object: u64) {
        let free = self.objects.reading.is_none();
        if let Some((file, name)) = self.objects.again.clone() {
            if ui.add_enabled(free, theme::main_button(icon::REPEAT, &tf!("Update {name}"; name = name))).on_hover_text(t!("What it compares stays, with the values that this control has now")).clicked() {
                self.objects.reading = Some(Reading::Again(file, name));
                // What it has inside is only used if it was kept.
                self.ask_store(object, true);
            }
            if ui.button(t!("Leave it as it was")).clicked() {
                self.objects.again = None;
            }
        }
        let p = self.inspected_project();
        let r = ui.add_enabled(free && p.is_some(), theme::button(icon::CONTROL, t!("Store Object…")));
        if r.on_hover_text(t!("Keeps it in Stores > Objects with the properties that are chosen, to compare it later")).clicked() && let Some(p) = p {
            self.objects.reading = Some(Reading::New(p));
            self.ask_store(object, false);
        }
    }

    /// What a control has now, to be kept.
    pub(super) fn object_read(&mut self, object: u64, text: &str) {
        let kept = objects::from_text(text);
        if let Some(s) = self.objects.storing.as_mut().filter(|s| s.object == object && s.reading) {
            s.reading = false;
            match kept {
                Ok(mut k) => {
                    let read = k.clone();
                    if let Some((kept, read)) = s.aside.take() {
                        (s.kept.children, s.read.children) = (kept, read);
                    }
                    carry(&mut k, &s.kept, &s.read);
                    if !s.inside {
                        s.aside = Some((std::mem::take(&mut s.kept.children), std::mem::take(&mut s.read.children)));
                    }
                    (s.kept, s.read) = (k, read);
                }
                Err(e) => s.error = Some(e),
            }
            return;
        }
        match (self.objects.reading.take(), kept) {
            (None, _) => {}
            (Some(_), Err(e)) => self.inspector_says(e),
            (Some(Reading::New(p)), Ok(kept)) => {
                let name = self.session.free_object_name(p, &kept);
                self.objects.storing = Some(Storing { p, object, name, read: kept.clone(), aside: None, kept, inside: false, seeing: Seeing::default(), reading: false, error: None, fresh: true });
            }
            (Some(Reading::Again(file, name)), Ok(kept)) => match self.session.renew_object(&file, &kept) {
                Ok(n) => {
                    self.objects.again = None;
                    self.inspector_says(if n == 0 { tf!("{name} already has the same as the control"; name = name) } else { tf!("{name} updated: {}. It has to be saved", plan_ui::count(n, t!("value changes"), t!("values change")); name = name) });
                }
                Err(e) => self.inspector_says(tf!("{name} stays as it was: {e}"; name = name, e = e)),
            },
        }
    }

    /// The control could not be read.
    pub(super) fn object_not_read(&mut self, why: &str) {
        self.objects.reading = None;
        if let Some(s) = self.objects.storing.as_mut().filter(|s| s.reading) {
            (s.reading, s.inside, s.error) = (false, !s.inside, Some(why.into()));
        }
    }

    /// The window that keeps a control: its name, with what is inside or without it, and what is compared.
    pub(super) fn storing_window(&mut self, ctx: &egui::Context) {
        // Whatever has happened to the program, nobody is going to answer.
        if (self.objects.reading.is_some() || self.objects.storing.as_ref().is_some_and(|s| s.reading)) && !self.is_storing() {
            self.object_not_read(t!("The application cannot be read"));
        }
        let Some(mut s) = self.objects.storing.take() else { return };
        let project = self.projects().get(s.p).map(|p| p.name.clone()).unwrap_or_default();
        let (title, about) = (t!("Store Object"), tf!("It is kept in Stores > Objects of {project}, and compared from a script or a step with Objects.{}.Check(…)", s.name; project = project));
        let (mut accept, mut cancel, mut again) = (false, false, false);
        let high = (ctx.content_rect().height() - 380.0).clamp(160.0, 420.0);
        let (_, leave) = dialog_ui::dialog(ctx, "store object", 760.0, dialog_ui::Head { icon: icon::CONTROL, shade: look().accent, title, about: &about }, |ui| {
            dialog_ui::label(ui, t!("Name"));
            let r = ui.add(TextEdit::singleline(&mut s.name).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
            if std::mem::take(&mut s.fresh) {
                r.request_focus();
            }
            accept = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                again = ui.add_enabled(!s.reading, egui::Checkbox::new(&mut s.inside, t!("With what it has inside"))).changed();
                if s.reading {
                    ui.spinner();
                }
            });
            ui.add_space(8.0);
            match list(ui, &s.kept, &mut s.seeing, false, high) {
                Some(Act::Select((path, property), on)) => if let Some(k) = s.kept.at_mut(&path) {
                    match property { Some(i) => k.properties[i].selected = on, None => k.selected = on }
                },
                Some(Act::Value((path, Some(i)), value)) => if let Some(p) = s.kept.at_mut(&path).and_then(|k| k.properties.get_mut(i)) {
                    s.error = objects::check_value(p, &value).err();
                    if s.error.is_none() {
                        p.value = value;
                    }
                },
                _ => {}
            }
            if let Some(e) = &s.error {
                ui.label(RichText::new(e).color(look().bad));
            }
            dialog_ui::foot(ui, |_| {}, |ui| {
                accept |= ui.add_enabled(!s.reading, dialog_ui::main(t!("Store¦button"))).clicked();
                cancel = ui.add(dialog_ui::other(t!("Cancel"))).clicked();
            });
        });
        if cancel || leave {
            return;
        }
        if again {
            (s.reading, s.error) = (true, None);
            self.ask_store(s.object, s.inside);
        } else if accept && !s.reading {
            match self.rearrange(|x| x.session.add_object(s.p, s.name.trim(), &s.kept)) {
                Ok((_, name)) => {
                    self.inspector_says(tf!("{name} is in Stores > Objects of {project}. It has to be saved"; name = name, project = project));
                    return;
                }
                Err(e) => s.error = Some(e),
            }
        }
        self.objects.storing = Some(s);
    }

    /// The window of a control, as if it had just been read.
    #[cfg(test)]
    pub(super) fn storing_starts_for_tests(&mut self, object: u64, text: &str) {
        self.objects.reading = Some(Reading::New(0));
        self.object_read(object, text);
    }

    #[cfg(test)]
    pub(super) fn storing_kept_for_tests(&mut self) -> &mut Kept {
        &mut self.objects.storing.as_mut().unwrap().kept
    }

    #[cfg(test)]
    pub(super) fn storing_again_for_tests(&mut self, inside: bool) {
        let s = self.objects.storing.as_mut().unwrap();
        (s.inside, s.reading) = (inside, true);
    }

    #[cfg(test)]
    pub(super) fn storing_for_tests(&self) -> Option<(&str, &Kept, bool, Option<&str>)> {
        self.objects.storing.as_ref().map(|s| (s.name.as_str(), &s.kept, s.reading, s.error.as_deref()))
    }
}
