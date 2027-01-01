//! Programs that the tests of a project open: `TestedApps`.

use super::*;
use openguitest_studio::lang;
use openguitest_studio::apps;
use openguitest_studio::icons::{self, Icon};
use openguitest_studio::processes::{self, Process};
use openguitest_studio::session::Use;

/// Values of a program that the suites use, and what they are for. The position is that of `apps::fields`; the path is made of two.
const VALUES: [(Option<usize>, &str, &str); 4] = [
    (Some(apps::NAME), n!("Name"), n!("What tests and scripts call it: TestedApps.Name")),
    (None, n!("Program"), n!("The .exe or .bat to be opened, with its folder. It can have variables, such as that of the folder of the tests: %Variable%")),
    (Some(apps::PARAMETERS), n!("Parameters"), n!("What is written after the program. For example, its configuration file")),
    (Some(apps::WORK_FOLDER), n!("Working folder"), n!("Empty, that of the program")),
];

const PROGRAM_ROW: f32 = 50.0;
const SIDE: f32 = 32.0;

enum Do {
    Add,
    Choose(usize),
    Copy(usize),
    /// Asks before.
    Remove(usize),
    Open(usize),
    /// Its path, with a variable.
    Shorten(usize, String),
    Go(Use),
    /// Ends one of its processes, and opens it again when it is said so.
    Stop(usize, Box<Process>, bool),
}

/// Who names each program of a list, and the changes that there were when it was looked for.
pub(super) struct Uses {
    file: PathBuf,
    version: u64,
    all: Vec<(String, Vec<Use>)>,
}

impl Uses {
    fn of(&self, name: &str) -> &[Use] {
        self.all.iter().find(|x| x.0 == name).map_or(&[], |x| &x.1)
    }
}

/// A process to be ended, that is asked before.
pub(super) struct Stopping {
    process: Box<Process>,
    /// Project and name of the program to open again.
    again: Option<(usize, String)>,
}

/// What the disk says of a program. It is asked apart: a folder of the network may take long, and the file may be anything.
pub(super) struct OnDisk {
    asked: std::time::Instant,
    answer: Option<std::sync::mpsc::Receiver<(bool, Option<Icon>)>>,
    /// Whether it is there, when it is already known.
    there: Option<bool>,
    icon: Option<(Icon, egui::TextureHandle)>,
}

/// Which programs are open. It is asked apart every second, only while they are seen.
#[derive(Default)]
pub(super) struct Open {
    programs: Vec<PathBuf>,
    asked: Option<std::time::Instant>,
    answer: Option<std::sync::mpsc::Receiver<Vec<Vec<Process>>>>,
    /// Those of each program, when they are already known.
    found: Option<Vec<Vec<Process>>>,
}

impl Open {
    const PAUSE: std::time::Duration = std::time::Duration::from_secs(1);

    fn follow(&mut self, ctx: &egui::Context, programs: Vec<PathBuf>) {
        if self.programs != programs {
            *self = Open { programs, ..Default::default() };
        }
        if let Some(answer) = &self.answer {
            match answer.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                found => (self.found, self.answer) = (found.ok().or(self.found.take()), None),
            }
        }
        let gone = self.asked.map(|a| a.elapsed());
        if let Some(gone) = gone.filter(|g| *g < Self::PAUSE) {
            return ctx.request_repaint_after(Self::PAUSE - gone);
        }
        let (send, answer) = std::sync::mpsc::channel();
        let (ctx, programs, before) = (ctx.clone(), self.programs.clone(), self.found.clone().unwrap_or_default());
        let begun = std::thread::Builder::new().name("processes".into()).spawn(move || {
            let _ = send.send(processes::of(&programs, &before));
            ctx.request_repaint();
        });
        (self.asked, self.answer) = (Some(std::time::Instant::now()), begun.ok().map(|_| answer));
    }

    fn of(&self, i: usize) -> Option<&[Process]> {
        self.found.as_ref()?.get(i).map(Vec::as_slice)
    }
}

impl Studio {
    /// Whether a program is in this computer, and its icon. Nothing while it is not known.
    fn on_disk(&mut self, ctx: &egui::Context, program: &Path) -> (Option<bool>, Option<egui::TextureId>) {
        let known = self.app_files.entry(program.into()).or_insert_with(|| OnDisk { asked: std::time::Instant::now(), answer: ask(ctx, program), there: None, icon: None });
        if let Some(answer) = &known.answer {
            use std::sync::mpsc::TryRecvError;
            match answer.try_recv() {
                Ok((there, icon)) => {
                    known.there = Some(there);
                    // The same picture is not given again to the graphics card.
                    if known.icon.as_ref().map(|i| &i.0) != icon.as_ref() {
                        known.icon = icon.map(|i| {
                            let image = egui::ColorImage::from_rgba_unmultiplied([i.side, i.side], &i.pixels);
                            let texture = ctx.load_texture("program", image, egui::TextureOptions::LINEAR);
                            (i, texture)
                        });
                    }
                    known.answer = None;
                }
                Err(TryRecvError::Empty) => {}
                // It could not be asked: it is seen without an icon.
                Err(TryRecvError::Disconnected) => known.answer = None,
            }
        } else if known.asked.elapsed().as_secs() >= 5 {
            // It may have been put there, or taken away.
            (known.asked, known.answer) = (std::time::Instant::now(), ask(ctx, program));
        }
        (known.there, known.icon.as_ref().map(|i| i.1.id()))
    }

    /// The programs at the left and, at the right, the values of the chosen one.
    pub(super) fn apps_view(&mut self, ui: &mut Ui, p: usize, e: usize) {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let Some(extra) = project.extras.get(e) else { return };
        let file = extra.path.clone();
        let programs: Vec<(String, String, PathBuf)> = extra.entries.iter().map(|x| {
            let path = x.whole.as_ref().map(|w| w.value.clone()).unwrap_or_default();
            (x.name.clone(), path, apps::located(&file, project.path.parent(), &x.fields[apps::FOLDER].value, &x.fields[apps::PROGRAM].value, None))
        }).collect();
        let locked = self.session.locked(&file);
        let modified = self.session.is_modified(&file);
        let about = plan_ui::count(programs.len(), t!("program"), t!("programs"));
        heading(ui, icon::APPS, look().accent, "TestedApps", modified, &about, |ui| {
            beside(ui, &about, look().dim);
        });
        self.app_row = self.app_row.min(programs.len().saturating_sub(1));
        let at = self.app_row;
        let mut done = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if !locked {
                if ui.add(theme::button(icon::ADD, t!("Add a program…"))).clicked() {
                    done = Some(Do::Add);
                }
                for (symbol, what, d) in [(icon::COPY, t!("Duplicate the program"), Do::Copy(at)), (icon::DELETE, t!("Remove the program"), Do::Remove(at))] {
                    if theme::tool(ui, symbol, what, "", !programs.is_empty()) {
                        done = Some(d);
                    }
                }
            }
        });
        ui.add_space(4.0);
        if programs.is_empty() {
            ui.label(RichText::new(t!("This project has no programs")).color(look().dim));
        } else {
            // Looked for again only when something changes.
            let version = self.session.version;
            if self.app_uses.as_ref().is_none_or(|u| u.file != file || u.version != version) {
                let names: Vec<&str> = programs.iter().map(|x| x.0.as_str()).collect();
                let all = self.session.uses_of_programs(p, &names);
                self.app_uses = Some(Uses { file: file.clone(), version, all: programs.iter().map(|x| x.0.clone()).zip(all).collect() });
            }
            let seen: Vec<_> = programs.iter().map(|x| self.on_disk(ui.ctx(), &x.2)).collect();
            self.app_open.follow(ui.ctx(), programs.iter().map(|x| x.2.clone()).collect());
            let new = self.not_seen_yet();
            let fresh = self.just_recorded(ui, &file);
            let area = ui.available_rect_before_wrap();
            let middle = area.left() + (area.width() * 0.4).clamp(240.0, 460.0);
            let list = egui::Rect::from_min_max(area.min, egui::pos2(middle, area.bottom()));
            let values = egui::Rect::from_min_max(egui::pos2(middle + 18.0, area.top()), area.max);
            ui.painter().vline(middle + 8.0, area.y_range(), egui::Stroke::new(1.0, look().line));
            ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
                ScrollArea::vertical().id_salt((&file, "programs")).auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, (name, path, _)) in programs.iter().enumerate() {
                        let idle = self.app_uses.as_ref().is_some_and(|u| u.of(name).is_empty());
                        let hint = if idle { tf!("Unused: no step or script of this project names it\n{path}"; path = path) } else { path.clone() };
                        let row = program_row(ui, name, path, seen[i], (self.app_open.of(i).is_some_and(|p| !p.is_empty()), idle), i == at);
                        if let Some((_, much)) = fresh.as_ref().filter(|f| f.0.contains(&vec![i])) {
                            theme::just_come(ui.painter(), row.rect, *much);
                            if new {
                                row.scroll_to_me(None);
                            }
                        }
                        if row.on_hover_text_at_pointer(hint).clicked() {
                            done = Some(Do::Choose(i));
                        }
                    }
                });
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(values), |ui| {
                ScrollArea::vertical().id_salt((&file, "values", at)).auto_shrink(false).show(ui, |ui| self.program_values(ui, &file, at, &programs[at], seen[at], locked, &mut done));
            });
        }
        if let Some(d) = done.filter(|_| self.set_aside()) {
            self.app_done(p, &file, &programs, d);
        }
    }

    /// Goes to the programs of a project, to the one that has just been added, that is the last one and stands out for a moment.
    pub(super) fn show_added_program(&mut self, p: usize, list: &Path) {
        let Some(e) = self.projects()[p].extras.iter().position(|x| file_id(&x.path) == file_id(list)) else { return };
        self.app_row = self.projects()[p].extras[e].entries.len().saturating_sub(1);
        self.choose(Chosen::Extra(p, e));
        if self.projects()[p].extras[e].entries.is_empty() {
            return;
        }
        self.stand_out(list, vec![vec![self.app_row]]);
    }

    #[allow(clippy::too_many_arguments)]
    fn program_values(&mut self, ui: &mut Ui, file: &Path, i: usize, (name, _, path): &(String, String, PathBuf), seen: (Option<bool>, Option<egui::TextureId>), locked: bool, done: &mut Option<Do>) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(SIDE, SIDE), egui::Sense::hover());
            picture(ui, rect, seen);
            ui.add(egui::Label::new(RichText::new(name).font(FontId::new(17.0, theme::bold())).color(look().strong)).truncate());
        });
        ui.add_space(8.0);
        for (n, label, hint) in VALUES {
            ui.label(RichText::new(t!(label)).color(look().dim)).on_hover_text(t!(hint));
            let place = n.map_or_else(|| Place::AppPath(file.into(), i), |n| Place::App(file.into(), i, n));
            ui.horizontal(|ui| {
                let folder = n == Some(apps::WORK_FOLDER);
                let button = !locked && (n.is_none() || folder);
                self.input(ui, &place, if button { (ui.available_width() - 44.0).min(720.0) } else { 720.0 });
                if button && theme::tool(ui, icon::FOLDER, t!("Browse…"), if folder { t!("Choose the folder") } else { t!("Choose the program") }, true) {
                    let now = path.parent().filter(|d| d.is_dir()).map(Path::to_path_buf).or_else(|| self.session.home());
                    let found = if folder { files::choose_folder(t!("Working folder"), now.as_deref()) } else { files::choose_program(now.as_deref()) };
                    if let Some(f) = found.filter(|_| self.set_aside()) {
                        self.message = self.set(&place, &f.display().to_string()).err().map(|e| (false, e));
                    }
                }
            });
            if n.is_none() {
                let (symbol, shade, said) = match seen.0 {
                    Some(true) => (icon::DONE, look().good, t!("It is on this computer")),
                    Some(false) => (icon::WARNING, look().warn, t!("It is not on this computer")),
                    None => (icon::SEARCH, look().faint, t!("Looking for it")),
                };
                ui.horizontal(|ui| {
                    ui.label(theme::symbol(symbol, 12.0, shade));
                    ui.add(egui::Label::new(RichText::new(format!("{said}: {}", path.display())).small().color(look().dim)).truncate());
                });
                let lacks = apps::undefined(&path.to_string_lossy());
                if !lacks.is_empty() && seen.0 != Some(true) {
                    let names: Vec<String> = lacks.iter().map(|v| format!("%{v}%")).collect();
                    ui.horizontal(|ui| {
                        ui.label(theme::symbol(icon::ERROR, 12.0, look().bad));
                        ui.label(RichText::new(tf!("Not defined in Windows: {}", names.join(", "))).small().color(look().bad)).on_hover_text(t!("Define it in the environment variables of Windows, and open Studio again: it only has those of when it was opened"));
                    });
                }
                if let Some(short) = self.session.shorter_program(file, i).filter(|_| !locked) {
                    ui.horizontal(|ui| {
                        ui.label(theme::symbol(icon::INFO, 12.0, look().accent));
                        let variable = short.split('%').nth(1).unwrap_or("");
                        ui.label(RichText::new(tf!("With %{}% it is worth also in other computers.", variable)).small().color(look().dim));
                        if ui.link(RichText::new(t!("Change the path")).small().color(look().accent).underline()).on_hover_text(tf!("It would be {short}"; short = short)).clicked() {
                            *done = Some(Do::Shorten(i, short));
                        }
                    });
                }
            }
            ui.add_space(8.0);
        }
        self.program_unusual(ui, file, i);
        ui.horizontal(|ui| {
            let opening = self.app_opening.is_some();
            let r = ui.add_enabled(!opening && !self.busy() && seen.0 != Some(false), theme::main_button(icon::PLAY, if opening { t!("Opening…") } else { t!("Run¦button") }));
            if r.on_hover_text(t!("Runs the application")).clicked() {
                *done = Some(Do::Open(i));
            }
            if !locked && ui.add(Button::new((theme::symbol(icon::DELETE, 13.0, look().bad), RichText::new(t!("Remove…")).color(look().bad)))).on_hover_text(t!("Removes it from TestedApps. Its file is not touched")).clicked() {
                *done = Some(Do::Remove(i));
            }
        });
        if let Some(found) = self.app_open.of(i) {
            ui.add_space(12.0);
            let chosen = found.iter().find(|p| Some(p.id) == self.app_process).or(found.first()).cloned();
            let pressed = running(ui, path, found, chosen.as_ref().map(|p| p.id));
            self.app_process = pressed.or(self.app_process);
            if let Some(p) = chosen {
                self.process_buttons(ui, i, &p, done);
            }
        }
        ui.add_space(14.0);
        self.program_uses(ui, name, done);
    }

    /// What a program has that is not usual, and that otherwise would not be seen.
    fn program_unusual(&mut self, ui: &mut Ui, file: &Path, i: usize) {
        let entry = self.projects().iter().flat_map(|p| &p.extras).find(|x| file_id(&x.path) == file_id(file)).and_then(|x| x.entries.get(i));
        let Some((mode, launch, count)) = entry.map(|e| (e.mode.clone(), e.launch, e.fields.get(apps::COUNT).map_or(String::new(), |f| f.value.clone()))) else { return };
        if !["", "1"].contains(&count.as_str()) {
            ui.label(RichText::new(t!("Copies")).color(look().dim)).on_hover_text(t!("How many are opened each time that a test runs it"));
            self.input(ui, &Place::App(file.into(), i, apps::COUNT), 80.0);
            ui.add_space(8.0);
        }
        let mut said = Vec::new();
        if mode != apps::SIMPLE {
            said.push(tf!("TestComplete opens it in the mode {mode}, that is changed there"; mode = mode));
        }
        if !launch {
            said.push(t!("TestedApps.RunAll does not open it").to_string());
        }
        for s in said {
            ui.horizontal(|ui| {
                ui.label(theme::symbol(icon::INFO, 12.0, look().warn));
                ui.label(RichText::new(s).small().color(look().dim));
            });
            ui.add_space(4.0);
        }
    }

    /// What can be done with the chosen process.
    fn process_buttons(&mut self, ui: &mut Ui, i: usize, p: &Process, done: &mut Option<Do>) {
        ui.add_space(6.0);
        let free = self.app_stopping.is_none() && self.app_opening.is_none();
        ui.horizontal_wrapped(|ui| {
            let some = !p.windows.is_empty();
            if ui.add_enabled(some, theme::button(icon::UP, t!("Bring to the front"))).on_disabled_hover_text(t!("It has no window in view")).clicked() {
                processes::show(p.id);
            }
            if ui.add_enabled(some, theme::button(icon::CLOSE, t!("Close¦button"))).on_hover_text(t!("As with the cross of its window: the program may ask first")).on_disabled_hover_text(t!("It has no window in view")).clicked() {
                processes::close(p.id);
                self.message = Some((true, tf!("{} ({}) has been asked to close", p.name, p.id)));
            }
            if ui.add_enabled(free, theme::button(icon::STOP, t!("Stop…¦process"))).on_hover_text(t!("Ends it now, without letting it save anything")).clicked() {
                *done = Some(Do::Stop(i, Box::new(p.clone()), false));
            }
            if ui.add_enabled(free && !self.busy(), theme::button(icon::REPEAT, t!("Restart…"))).on_hover_text(t!("Ends it and opens it again as said above")).clicked() {
                *done = Some(Do::Stop(i, Box::new(p.clone()), true));
            }
            if let Some(path) = &p.path {
                if ui.add(theme::button(icon::OPEN, t!("See its folder"))).clicked() {
                    run_ui::show_in_folder(path);
                }
            }
        });
    }

    /// Before ending a process, that may have something without saving.
    pub(super) fn stop_window(&mut self, ctx: &egui::Context) {
        let Some(s) = &self.app_ask else { return };
        let title = format!("{} {}", if s.again.is_some() { t!("Restart") } else { t!("Stop¦process") }, s.process.name);
        let window = s.process.windows.first().map_or(String::new(), |w| tf!(" ('{}')", w));
        let mut about = tf!("The process {}{window} is ended right now: what has not been saved in it is lost.", s.process.id; window = window);
        if s.process.same_file == Some(false) {
            about += &tf!(" It is not the program of the project, but {}.", s.process.path.as_ref().map_or(t!("other").into(), |p| p.display().to_string()));
        }
        if self.busy() {
            about += t!(" There is a run in progress, which may need it.");
        }
        let mut yes = None;
        let (_, leave) = dialog_ui::dialog(ctx, "stop process", 520.0, dialog_ui::Head { icon: icon::WARNING, shade: look().warn, title: &title, about: &about }, |ui| {
            dialog_ui::foot(ui, |_| {}, |ui| {
                if ui.add(dialog_ui::main(if s.again.is_some() { t!("Restart") } else { t!("Stop¦process") })).clicked() {
                    yes = Some(true);
                }
                if ui.add(Button::new(t!("Cancel")).min_size(egui::vec2(96.0, 32.0))).clicked() {
                    yes = Some(false);
                }
            });
        });
        if yes.is_none() && !leave {
            return;
        }
        let Some(s) = self.app_ask.take().filter(|_| yes == Some(true)) else { return };
        let (send, answer) = std::sync::mpsc::channel();
        let (ctx, id, started) = (ctx.clone(), s.process.id, s.process.started);
        let begun = std::thread::Builder::new().name("stop".into()).spawn(move || {
            let _ = send.send(processes::stop(id, started));
            ctx.request_repaint();
        });
        match begun {
            Ok(_) => self.app_stopping = Some((s, answer)),
            Err(e) => self.message = Some((false, e.to_string())),
        }
    }

    /// Every frame: whether the process that had to end has gone. The program is then opened again, when that is what was asked.
    fn follow_stop(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some((_, answer)) = &self.app_stopping else { return };
        let said = match answer.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(said) => said,
            Err(TryRecvError::Disconnected) => Err(t!("it could not be stopped").into()),
        };
        let Some((s, _)) = self.app_stopping.take() else { return };
        // It is asked again at once.
        self.app_open.asked = None;
        let again = said.and_then(|_| s.again.as_ref().map_or(Ok(false), |(p, name)| self.open_program(*p, name).map(|_| true)));
        self.message = Some(match again {
            Ok(true) => (true, tf!("{} stopped: opening it again…", s.process.name)),
            Ok(false) => (true, tf!("{} ({}) stopped", s.process.name, s.process.id)),
            Err(e) => (false, e),
        });
    }

    /// Who names it.
    fn program_uses(&self, ui: &mut Ui, name: &str, done: &mut Option<Do>) {
        let uses = self.app_uses.as_ref().map(|u| u.of(name)).unwrap_or_default();
        ui.label(RichText::new(t!("Who uses it")).font(FontId::new(14.0, theme::bold())).color(look().strong));
        ui.add_space(2.0);
        if uses.is_empty() {
            ui.label(RichText::new(t!("Nobody in this project: no step or script names it")).color(look().dim));
        }
        ui.scope(|ui| {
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

    /// The place of a part of a project, by its file.
    pub(super) fn extra_at(&self, p: usize, file: &Path) -> Option<usize> {
        self.projects().get(p)?.extras.iter().position(|x| file_id(&x.path) == file_id(file))
    }

    fn app_done(&mut self, p: usize, file: &Path, programs: &[(String, String, PathBuf)], what: Do) {
        self.message = None;
        let result = match what {
            Do::Add => {
                self.add(Node::Project(p), vec![create_ui::New::App], create_ui::New::App, None);
                Ok(())
            }
            Do::Choose(i) => {
                self.app_row = i;
                Ok(())
            }
            // It goes below the one that is copied.
            Do::Copy(i) => self.session.copy_program(file, i).map(|_| self.app_row = i + 1),
            Do::Remove(i) => {
                if let Some(e) = self.extra_at(p, file) {
                    self.ask_to_remove(Node::Stored(p, e, i));
                }
                Ok(())
            }
            Do::Shorten(i, short) => self.session.set(&Place::AppPath(file.into(), i), &short),
            Do::Go(u) => {
                self.go_to_use(&u);
                Ok(())
            }
            Do::Open(i) => self.open_program(p, &programs[i].0),
            Do::Stop(_, _, true) if !self.session.modified().is_empty() => Err(t!("Save the changes first: what is on the disk is opened").into()),
            Do::Stop(i, process, again) => {
                self.app_ask = Some(Stopping { process, again: again.then(|| (p, programs[i].0.clone())) });
                Ok(())
            }
        };
        if let Err(e) = result {
            self.message = Some((false, e));
        }
    }

    fn open_program(&mut self, p: usize, name: &str) -> Result<(), String> {
        // The runner reads the disk.
        if !self.session.modified().is_empty() {
            return Err(t!("Save the changes first: what is on the disk is opened").into());
        }
        let project = self.session.suite.as_ref().and_then(|s| s.projects.get(p)).ok_or(t!("that project is no longer there"))?;
        self.app_opening = Some(openguitest_studio::runner::open_program(&self.session.settings, &project.path, name)?);
        Ok(())
    }

    /// Every frame: whether the program that was asked for is open.
    pub(super) fn follow_program(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        self.follow_stop();
        let Some(answer) = &self.app_opening else { return };
        self.message = Some(match answer.try_recv() {
            Err(TryRecvError::Empty) => return ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            Ok(Ok(said)) => (true, said),
            Ok(Err(why)) => (false, tf!("Not opened: {why}"; why = why)),
            Err(TryRecvError::Disconnected) => (false, t!("Not opened: the runner did not answer").into()),
        });
        self.app_opening = None;
    }

    /// Names of the programs of the project of the test.
    pub(super) fn app_names(&self) -> Vec<String> {
        self.extra_names(suite::ExtraKind::Apps)
    }

    /// The same, of its pictures.
    pub(super) fn picture_names(&self) -> Vec<String> {
        self.extra_names(suite::ExtraKind::Regions)
    }

    /// The same, of its files.
    pub(super) fn file_names(&self) -> Vec<String> {
        self.extra_names(suite::ExtraKind::Files)
    }

    /// Those of its files that keep the text of a PDF.
    pub(super) fn pdf_names(&self) -> Vec<String> {
        let project = self.test.as_ref().and_then(|t| self.projects().get(t.1));
        let files = project.into_iter().flat_map(|p| &p.extras).filter(|x| x.kind == suite::ExtraKind::Files).flat_map(|x| &x.entries);
        files.filter(|e| e.file.as_ref().is_some_and(|f| suite::has_extension(f, "json"))).map(|e| e.name.clone()).collect()
    }

    pub(super) fn xml_names(&self) -> Vec<String> {
        self.extra_names(suite::ExtraKind::Xml)
    }

    pub(super) fn extra_names(&self, kind: suite::ExtraKind) -> Vec<String> {
        let project = self.test.as_ref().and_then(|t| self.session.suite.as_ref()?.projects.get(t.1));
        project.into_iter().flat_map(|p| &p.extras).filter(|x| x.kind == kind).flat_map(|x| &x.entries).map(|e| e.name.clone()).collect()
    }

    /// Reads the settings again when their file changes.
    pub(super) fn watch_settings(&mut self) {
        let now = std::time::Instant::now();
        if cfg!(test) || self.settings_seen.is_some_and(|(at, _)| now.duration_since(at).as_secs() < 1) {
            return;
        }
        self.windows_light = openguitest_studio::settings::windows_is_light();
        self.session.look_again();
        let written = Settings::file().and_then(|f| f.metadata().ok()?.modified().ok());
        if self.settings_seen.is_some_and(|(_, before)| before != written) {
            // The editor writes in it too: only what has changed is said.
            let new = self.session.settings.again();
            if new != self.session.settings {
                self.session.use_settings(new);
                self.message = Some((true, t!("Settings read again").into()));
            }
            self.read_recent();
        }
        self.settings_seen = Some((now, written));
    }
}

/// Why nothing can be changed, where nobody can miss it.
pub(super) fn locked_bar(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(theme::symbol(icon::LOCK, 14.0, look().warn));
        ui.label(RichText::new(t!("Read-only: everything can be seen, but not changed. It is marked in the Windows properties of the file")).color(look().text));
    });
}

/// Looks at the file of a program without waiting for it.
fn ask(ctx: &egui::Context, program: &Path) -> Option<std::sync::mpsc::Receiver<(bool, Option<Icon>)>> {
    let (send, answer) = std::sync::mpsc::channel();
    let (ctx, program) = (ctx.clone(), program.to_path_buf());
    std::thread::Builder::new().name("icon".into()).spawn(move || {
        // Nobody may be waiting for it any more.
        let _ = send.send((program.is_file(), icons::of_program(&program)));
        ctx.request_repaint();
    }).ok().map(|_| answer)
}

/// The icon of a program or, when it has none, a drawing.
fn picture(ui: &Ui, rect: egui::Rect, (there, icon): (Option<bool>, Option<egui::TextureId>)) {
    match icon {
        Some(texture) => {
            ui.painter().image(texture, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            ui.painter().rect_filled(rect, 5.0, look().raised);
            let (symbol, shade) = if there == Some(false) { (icon::WARNING, look().warn) } else { (icon::APPS, look().dim) };
            theme::paint_symbol(ui.painter(), rect.center(), symbol, 15.0, shade);
        }
    }
}

/// `1.234`
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(lang::thousand());
        }
        out.push(d);
    }
    out
}

/// `2 h 05 min`, or as in the other places when it is less than an hour.
fn long_time(seconds: u64) -> String {
    match seconds {
        ..3600 => run_ui::time(seconds as f64),
        ..86400 => format!("{} h {:02} min", seconds / 3600, seconds / 60 % 60),
        _ => format!("{} d {} h", seconds / 86400, seconds / 3600 % 24),
    }
}

const MB: u64 = 1024 * 1024;

/// All that is known of a process: a name, and what it says.
fn details(p: &Process) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&str, String)> = vec![(t!("Process"), p.id.to_string())];
    out.extend(p.path.as_ref().map(|x| (t!("File"), x.display().to_string())));
    out.extend(p.command.as_ref().map(|c| (t!("Command"), c.chars().take(600).collect())));
    out.extend((!p.windows.is_empty()).then(|| (t!("Windows"), p.windows.join("\n"))));
    out.extend(p.started.map(|s| (t!("Open since"), format!("{} · {}", openguitest_studio::log::date(s), long_time(s.elapsed().map_or(0, |d| d.as_secs()))))));
    out.extend(p.worked.map(|w| (t!("CPU"), tf!("{}{} in total", busy_text(p).map_or(String::new(), |b| format!("{b} · ")), long_time(w.as_secs())))));
    out.extend(p.memory.zip(p.most_memory).map(|(m, most)| (t!("Memory"), tf!("{} MB · maximum {} MB", thousands(m / MB), thousands(most / MB)))));
    out.push((t!("Threads"), thousands(p.threads.into())));
    out.extend(p.handles.map(|h| (t!("Handles"), thousands(h.into()))));
    out.extend(p.gdi.zip(p.user).map(|(g, u)| (t!("GDI and USER objects"), tf!("{} and {}, of {} of each kind", thousands(g.into()), thousands(u.into()), thousands(processes::MOST_OBJECTS.into())))));
    out
}

fn busy_text(p: &Process) -> Option<String> {
    p.busy.map(|b| lang::decimals(format!("{:.1} %", b * 100.0)))
}

/// A column of the table of processes: its name, what it is, the room it takes and what it says.
type Column = (&'static str, &'static str, f32, fn(&Process) -> String);

const COLUMNS: [Column; 7] = [
    (n!("Open since"), "", 96.0, |p| p.started.map_or(String::new(), |s| {
        let (date, today) = (openguitest_studio::log::date(s), openguitest_studio::log::date(std::time::SystemTime::now()));
        // Of today, only the hour.
        let part = |r: std::ops::Range<usize>| date.get(r).unwrap_or("");
        if part(0..10) == &today[..10.min(today.len())] { part(11..19).into() } else if today.get(6..10) == Some(part(6..10)) { format!("{} {}", part(0..5), part(11..16)) } else { part(0..10).into() }
    })),
    (n!("CPU"), n!("Part of the whole computer that it uses now"), 78.0, |p| busy_text(p).unwrap_or_default()),
    (n!("Memory"), n!("Physical memory that it takes now"), 76.0, |p| p.memory.map_or(String::new(), |m| format!("{} MB", thousands(m / MB)))),
    (n!("Threads"), "", 48.0, |p| thousands(p.threads.into())),
    (n!("Handles¦short"), n!("Files, events and other things of Windows that it has open (handles)"), 62.0, |p| p.handles.map_or(String::new(), |h| thousands(h.into()))),
    ("GDI", n!("Drawing objects. Windows allows 10,000 per process"), 54.0, |p| p.gdi.map_or(String::new(), |h| thousands(h.into()))),
    ("USER", n!("Windows and menus. Windows allows 10,000 per process"), 54.0, |p| p.user.map_or(String::new(), |h| thousands(h.into()))),
];

/// Whether a program is open and, in a table, its processes. Returns the one that has been pressed.
fn running(ui: &mut Ui, program: &Path, found: &[Process], chosen: Option<u32>) -> Option<u32> {
    if !processes::can_be_known(program) {
        ui.label(RichText::new(t!("Whether it is open is only known when it is an .exe")).small().color(look().faint));
        return None;
    }
    let first = found.first();
    let (shade, said) = match first {
        None => (look().faint, t!("It is not open")),
        Some(_) if found.iter().any(|p| p.hung) => (look().bad, t!("It does not answer")),
        Some(_) => (look().good, t!("Open¦state")),
    };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 18.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.0, shade);
        ui.label(RichText::new(said).font(FontId::new(14.0, theme::bold())).color(if first.is_none() { look().dim } else { shade }));
        if let Some(p) = first {
            let bits = p.bits.map_or(String::new(), |b| format!(" · {b} bits"));
            let many = if found.len() > 1 { tf!(" · {} processes", found.len()) } else { String::new() };
            ui.label(RichText::new(format!("{}{bits}{many}", p.name)).color(look().text));
        }
    });
    first?;
    ui.add_space(4.0);
    const NUMBER: f32 = 72.0;
    // The last ones, only when there is room for what says which one it is.
    let width = ui.available_width() - ui.spacing().scroll.bar_width - ui.spacing().scroll.bar_inner_margin;
    let mut columns = &COLUMNS[..];
    while columns.len() > 3 && width - NUMBER - columns.iter().map(|c| c.2).sum::<f32>() < 170.0 {
        columns = &columns[..columns.len() - 1];
    }
    let mut left = width - columns.iter().map(|c| c.2).sum::<f32>();
    let mut parts = vec![NUMBER / width];
    for c in columns {
        parts.push(left.max(NUMBER + 40.0) / width);
        left += c.2;
    }
    let names: Vec<(&str, &str)> = [(t!("Process"), ""), (t!("Window or parameters"), t!("The title of its window or, without any in view, the parameters with which it was opened"))].into_iter().chain(columns.iter().map(|c| (t!(c.0), t!(c.1)))).collect();
    // As wide as what they say: they are not dragged.
    let starts = ui.add_enabled_ui(false, |ui| columns_ui::head(ui, "processes", &[], &names, &mut parts).0).inner;
    let mut pressed = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt("processes").max_height(ROW * 10.0).auto_shrink([false, true]).show(ui, |ui| {
            for p in found {
                let plain = |text: String, shade: Color32| { let mut l = Line::default(); l.plain(&text, shade); l };
                let what = match p.windows.first() {
                    Some(w) => plain(w.clone(), look().text),
                    None => plain(p.command.as_ref().map_or(t!("Without a window"), |c| processes::parameters(c)).into(), look().dim),
                };
                let near = p.gdi.max(p.user) > Some(processes::MOST_OBJECTS / 5 * 4);
                let cells = std::iter::once(what).chain(columns.iter().map(|c| plain(c.3(p), if near && ["GDI", "USER"].contains(&c.0) { look().warn } else { look().text })));
                let mark = if p.hung { look().bad } else if p.same_file == Some(false) { look().warn } else { look().good };
                let r = theme::row(ui, Row { selected: chosen == Some(p.id), mark, tight: true, line: plain(p.id.to_string(), look().text), cells: starts.iter().copied().zip(cells).collect(), ..Default::default() }).response;
                if r.clicked() || r.secondary_clicked() {
                    pressed = Some(p.id);
                }
                r.context_menu(|ui| {
                    for (name, text) in [(t!("Copy the process number"), Some(p.id.to_string())), (t!("Copy the command line"), p.command.clone()), (t!("Copy the path"), p.path.as_ref().map(|x| x.display().to_string()))] {
                        if let Some(text) = text {
                            if ui.button(name).clicked() {
                                ui.ctx().copy_text(text);
                                ui.close();
                            }
                        }
                    }
                });
                r.on_hover_ui_at_pointer(|ui| {
                    ui.set_max_width(620.0);
                    egui::Grid::new("process").num_columns(2).min_row_height(16.0).spacing([18.0, 3.0]).show(ui, |ui| {
                        for (name, value) in details(p) {
                            ui.label(RichText::new(name).color(look().dim));
                            ui.label(value);
                            ui.end_row();
                        }
                    });
                });
            }
        });
    });
    if let Some(p) = found.iter().find(|p| chosen == Some(p.id) && p.same_file == Some(false)) {
        ui.add_space(4.0);
        let path = p.path.as_ref().map_or(String::new(), |x| x.display().to_string());
        ui.add(egui::Label::new(RichText::new(tf!("{} is not the program above, but another one with its name: {path}", p.id; path = path)).small().color(look().warn)).wrap());
    }
    pressed
}

/// A program in the list: its icon, its name, its path and whether it is open.
fn program_row(ui: &mut Ui, name: &str, path: &str, seen: (Option<bool>, Option<egui::TextureId>), (open, idle): (bool, bool), chosen: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), PROGRAM_ROW), egui::Sense::click());
    if chosen || response.hovered() {
        ui.painter().rect_filled(rect, 5.0, if chosen { look().selected } else { look().hover });
    }
    picture(ui, egui::Rect::from_center_size(egui::pos2(rect.left() + 26.0, rect.center().y), egui::vec2(SIDE, SIDE)), seen);
    let left = rect.left() + 52.0;
    let mut right = rect.right() - 6.0;
    for (_, said, shade) in [(open, t!("Open¦state"), look().good), (idle, t!("Unused"), look().bad)].into_iter().filter(|x| x.0) {
        let said = ui.painter().text(egui::pos2(right, rect.top() + 9.0), egui::Align2::RIGHT_TOP, said, FontId::proportional(12.0), shade);
        ui.painter().circle_filled(egui::pos2(said.left() - 8.0, said.center().y), 3.5, shade);
        right = said.left() - 18.0;
    }
    let painter = ui.painter_at(egui::Rect::from_min_max(egui::pos2(left, rect.top()), egui::pos2(rect.right() - 6.0, rect.bottom())));
    let over = painter.with_clip_rect(egui::Rect::from_min_max(egui::pos2(left, rect.top()), egui::pos2(right, rect.bottom())));
    over.text(egui::pos2(left, rect.top() + 7.0), egui::Align2::LEFT_TOP, name, FontId::new(14.0, theme::bold()), look().strong);
    let small = |t: &str| painter.layout_no_wrap(t.to_string(), FontId::proportional(12.0), look().dim);
    let shown = plan_ui::end_of_path(path, |t| small(t).size().x <= rect.right() - 6.0 - left);
    painter.galley(egui::pos2(left, rect.top() + 27.0), small(&shown), look().dim);
    response
}
