//! The window that asks before taking something out of a project or of the suite. It is the same for everything: before doing it, it looks for who uses it and, when
//! somebody does, it says where and asks again.

use super::*;
use dialog_ui::{Head, danger, dialog, foot, main, other};
use openguitest_studio::session::remove::{Goes, Place as Used};
use std::sync::mpsc::Receiver;

/// How many names are said of each place.
const SAID: usize = 8;

pub(super) struct Removing {
    p: usize,
    goes: Goes,
    name: String,
    /// Its files, that can go too.
    files: Vec<PathBuf>,
    /// It is in the plan, and its entries go with it.
    planned: bool,
    step: Step,
}

enum Step {
    Asked,
    /// It is being looked for who uses it. Whether its files go too.
    Looking(bool, Receiver<Vec<Used>>),
    Used(bool, Vec<Used>),
}

enum Answer {
    Take(bool),
    Sure(bool),
    Cancel,
}

impl Studio {
    /// What a node of the tree is, for who takes it out.
    fn goes_of(&self, node: &Node) -> Option<(usize, Goes)> {
        Some(match node {
            Node::Project(p) => (*p, Goes::Project),
            Node::Item(p, path) => (*p, Goes::Item(path.clone())),
            Node::Keyword(p, i) => (*p, Goes::Test(*i)),
            Node::Part(p, kind, i) => (*p, Goes::Part(*kind, *i)),
            Node::Stored(p, e, i) => (*p, Goes::Entry(*e, *i)),
            _ => (lists_ui::project_of(node)?, Goes::Whole(self.whole(node)?.0)),
        })
    }

    /// Before taking something out, wherever it is asked for.
    pub(super) fn ask_to_remove(&mut self, node: Node) {
        if let Node::Log(_) = node {
            return self.ask_to_erase(node);
        }
        if !self.commit_all() {
            return;
        }
        let Some((p, goes)) = self.goes_of(&node) else { return };
        let Some(name) = self.whole(&node).map(|w| w.1).or_else(|| self.session.name_of_goes(p, &goes)) else { return };
        let planned = if let Goes::Test(i) = goes { self.projects()[p].keywords.get(i).is_some_and(|k| !self.projects()[p].entries_of(k).is_empty()) } else { false };
        self.message = None;
        self.removing = Some(Removing { p, name, files: self.session.files_of_goes(p, &goes), goes, planned, step: Step::Asked });
    }

    pub(super) fn remove_window(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.removing.take() else { return };
        let Some(project) = self.projects().get(r.p).map(|p| p.name.clone()) else { return };
        if let Step::Looking(files, places) = &r.step {
            #[cfg(test)]
            let come = if create_ui::SLOW.get() { places.try_recv() } else { places.recv().map_err(|_| std::sync::mpsc::TryRecvError::Disconnected) };
            #[cfg(not(test))]
            let come = places.try_recv();
            match come {
                Ok(places) if places.is_empty() => return self.take_out(&r, *files),
                Ok(places) => r.step = Step::Used(*files, places),
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
                Err(_) => {
                    self.message = Some((false, t!("It could not be known who uses it: nothing has been removed").into()));
                    return;
                }
            }
        }
        let title = tf!("Remove {}", r.name);
        let from = if r.goes == Goes::Project { t!("from the suite").to_string() } else { tf!("from the project {}", project) };
        let about = match &r.goes {
            Goes::Item(_) => tf!("It is removed from the execution plan of {project}. What it runs stays in the project."; project = project),
            Goes::Entry(e, _) if self.is_of(r.p, *e, suite::ExtraKind::Apps) => tf!("It is removed from TestedApps in {project}. The program is not touched."; project = project),
            Goes::Entry(e, _) if self.is_of(r.p, *e, suite::ExtraKind::Events) => tf!("It is removed from Events in {project}. What answers it stays in the project."; project = project),
            _ if matches!(r.step, Step::Looking(true, _) | Step::Used(true, _)) => {
                if r.files.len() > 1 {
                    tf!("It is removed {from}, and its files go to the Recycle Bin when the suite is saved."; from = from)
                } else {
                    tf!("It is removed {from}, and its file goes to the Recycle Bin when the suite is saved."; from = from)
                }
            }
            _ if r.planned => tf!("It is removed {from}, and also from its execution plan. Its file stays on the disk."; from = from),
            _ if r.files.len() > 1 => tf!("It is removed {from}. Its files stay on the disk."; from = from),
            _ => tf!("It is removed {from}. Its file stays on the disk."; from = from),
        };
        let home = self.session.home();
        let (_, leave) = {
            let (mut answer, mut too) = (None, false);
            let shown = dialog(ctx, "take out", 580.0, Head { icon: icon::DELETE, shade: look().warn, title: &title, about: &about }, |ui| {
                match &r.step {
                    Step::Used(files, places) => {
                        used(ui, *files, places, home.as_deref());
                        foot(ui, |_| {}, |ui| {
                            if ui.add(danger(if *files { t!("Delete all the same") } else { t!("Remove all the same") })).clicked() {
                                answer = Some(Answer::Sure(*files));
                            }
                            if ui.add(other(t!("Cancel"))).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                    step => {
                        let free = matches!(step, Step::Asked);
                        if !free {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(14.0).color(look().dim));
                                ui.label(RichText::new(t!("Looking for who uses it…")).color(look().dim));
                            });
                        }
                        foot(ui, |ui| if !r.files.is_empty() {
                            let many = r.files.len() > 1;
                            let b = ui.add_enabled(free, danger(if many { t!("Delete also its files") } else { t!("Delete also the file") }));
                            let said = if many { tf!("They go to the Recycle Bin when the suite is saved: {}", plan_ui::count(r.files.len(), t!("file"), t!("files"))) } else { t!("It goes to the Recycle Bin when the suite is saved").into() };
                            if b.on_hover_text(said).clicked() {
                                too = true;
                            }
                        }, |ui| {
                            if ui.add_enabled(free, main(t!("Remove¦button"))).clicked() {
                                answer = Some(Answer::Take(false));
                            }
                            if ui.add(other(t!("Cancel"))).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                }
            });
            match answer.or(too.then_some(Answer::Take(true))) {
                Some(Answer::Take(files)) => {
                    let ctx = ctx.clone();
                    r.step = Step::Looking(files, self.session.look_for_places(r.p, &r.goes, files, move || ctx.request_repaint()));
                }
                Some(Answer::Sure(files)) => return self.take_out(&r, files),
                Some(Answer::Cancel) => return,
                None => {}
            }
            shown
        };
        if !leave {
            self.removing = Some(r);
        }
    }

    /// As if its button had been pressed, for the captures.
    pub(super) fn look_who_uses(&mut self, files: bool) {
        if let Some(r) = &mut self.removing {
            r.step = Step::Looking(files, self.session.look_for_places(r.p, &r.goes, files, || {}));
        }
    }

    fn is_of(&self, p: usize, e: usize, kind: suite::ExtraKind) -> bool {
        self.projects().get(p).and_then(|x| x.extras.get(e)).is_some_and(|x| x.kind == kind)
    }

    fn take_out(&mut self, r: &Removing, files: bool) {
        let (p, goes) = (r.p, r.goes.clone());
        if let Err(e) = self.rearrange(|s| s.session.take_out(p, &goes, files)) {
            self.message = Some((false, e));
            return;
        }
        self.catalog = None;
        self.stored_at = self.stored_at.filter(|s| !matches!(goes, Goes::Entry(e, _) if (s.0, s.1) == (p, e)));
        if self.chosen.is_none() && p < self.projects().len() && goes != Goes::Project {
            self.choose(Chosen::Project(p));
        }
        self.message = Some((true, match (files, r.files.len()) {
            (true, 1) => tf!("{} removed. Its file goes to the Recycle Bin when the suite is saved", r.name),
            (true, _) => tf!("{} removed. Its files go to the Recycle Bin when the suite is saved", r.name),
            _ => tf!("{} removed. It has to be saved", r.name),
        }));
    }
}

/// Where it is used, and what will happen.
fn used(ui: &mut Ui, files: bool, places: &[Used], home: Option<&Path>) {
    ui.separator();
    ui.add_space(6.0);
    let heading = if places.len() == 1 { t!("It is used in this place:").to_string() } else { tf!("It is used in {} places:", places.len()) };
    ui.label(RichText::new(heading).font(FontId::new(14.0, theme::bold())).color(look().warn));
    ui.add_space(4.0);
    Frame::new().fill(look().back).corner_radius(6.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ScrollArea::vertical().id_salt("who uses it").max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
            for (i, x) in places.iter().enumerate() {
                if i > 0 {
                    ui.add_space(8.0);
                }
                ui.horizontal(|ui| {
                    ui.label(theme::symbol(icon::PROJECT, 13.0, look().warn));
                    ui.label(RichText::new(&x.project).font(FontId::new(14.0, theme::bold())).color(look().strong)).on_hover_text(x.file.display().to_string());
                    let folder = x.file.parent().map(|f| home.and_then(|h| f.strip_prefix(h).ok()).unwrap_or(f).display().to_string()).unwrap_or_default();
                    let place = if x.own { t!("this project").to_string() } else if x.here { t!("of this suite").into() } else { tf!("nearby, in {}", folder) };
                    ui.add(egui::Label::new(RichText::new(place).small().color(look().dim)).truncate());
                });
                let mut say = |text: String| drop(ui.add(egui::Label::new(RichText::new(text).color(look().text)).wrap()));
                let list = |names: &[String]| if names.len() > SAID { tf!("{} and {} more", names[..SAID].join(", "), names.len() - SAID) } else { names.join(", ") };
                match &x.uses[..] {
                    [] if x.suites.is_empty() || !x.own => say(t!("It has it in its list").into()),
                    [] => {}
                    uses => say(list(uses)),
                }
                if !x.suites.is_empty() {
                    say(tf!("Also in the suites: {}", list(&x.suites)));
                }
            }
        });
    });
    ui.add_space(8.0);
    let said = if files { t!("Without the file, they will fail or they will not open it. Do you want to delete it all the same?") } else { t!("Without it, they will fail. Do you want to remove it all the same?") };
    ui.add(egui::Label::new(RichText::new(said).color(look().text)).wrap());
}
