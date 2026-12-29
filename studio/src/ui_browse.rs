//! The object browser: the inspector with all the programs that are open, and not only those of the suite. A program is only looked into when it is
//! unfolded. From here a process goes to `TestedApps`, or is ended, and what a control has inside goes to the name mapping, all at once.

use super::*;
use openguitest_studio::processes::{self, Listed};
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub(super) struct Browser {
    pub on: bool,
    /// Also those without any window.
    pub all: bool,
    pub list: Vec<Listed>,
    /// When it was read, and what is being read now, that may take a while.
    read: Option<Instant>,
    reading: Option<Receiver<Vec<Listed>>>,
    /// What is known of the chosen one.
    about: Option<processes::Process>,
    /// The one to look into as soon as the list is known.
    wanted: Option<String>,
    /// One that is going to be ended, when it is said again.
    end: Option<u32>,
    /// Those of a control that can go to the map, and which ones have been chosen.
    map: Option<Children>,
}

struct Children {
    title: String,
    all: Vec<Child>,
}

struct Child {
    object: u64,
    name: String,
    class: String,
    /// It is already there, or why it cannot be.
    known: Option<String>,
    failed: bool,
    chosen: bool,
}

/// The programs open and close: how long the list lasts.
const LASTS: Duration = Duration::from_secs(3);

impl Studio {
    /// For the captures: all the programs, inside of one of them and with one of its controls.
    pub fn browse(&mut self, what: &str) {
        let (program, control) = what.split_once('/').unwrap_or((what, ""));
        self.inspect_control(control);
        self.inspecting.browser.on = true;
        self.inspecting.browser.wanted = Some(program.to_string()).filter(|p| !p.is_empty());
    }

    /// Every frame, while they are seen.
    pub(super) fn follow_programs(&mut self, ctx: &egui::Context) {
        #[cfg(test)]
        if self.inspecting.fake.is_some() {
            return;
        }
        let b = &mut self.inspecting.browser;
        if !b.on {
            return;
        }
        if let Some(Ok(list)) = b.reading.as_ref().map(|r| r.try_recv()) {
            (b.list, b.reading, b.read) = (list, None, Some(Instant::now()));
            if let Some(p) = b.wanted.take().and_then(|w| b.list.iter().find(|p| p.seen && same_program(&p.name, &w)).map(|p| p.id)) {
                self.look_into(ctx, p);
            }
        }
        let b = &mut self.inspecting.browser;
        if b.reading.is_none() && b.read.is_none_or(|r| r.elapsed() > LASTS) {
            let (send, answer) = std::sync::mpsc::channel();
            let wake = ctx.clone();
            let begun = std::thread::Builder::new().name("programs".into()).spawn(move || {
                let _ = send.send(processes::list());
                wake.request_repaint();
            });
            b.reading = begun.is_ok().then_some(answer);
            b.read = Some(Instant::now());
        }
        ctx.request_repaint_after(LASTS);
    }

    /// Those that nobody is looking into, as rows of the tree.
    pub(super) fn program_rows(&self, fits: &dyn Fn(&str) -> bool) -> Vec<InspectRow> {
        let looked: Vec<u32> = self.inspecting.link.iter().flat_map(|l| l.processes()).collect();
        let b = &self.inspecting.browser;
        let own = std::process::id();
        b.list.iter().filter(|p| !looked.contains(&p.id) && p.id != own && (b.all || p.seen) && fits(&format!("{} {}", p.name, p.title))).map(|p| {
            let mut line = Line::default();
            line.plain(p.name.strip_suffix(".exe").unwrap_or(&p.name), if p.seen { look().text } else { look().dim }).small(&format!("   {}", p.id), look().faint);
            if !p.title.is_empty() {
                line.small(&format!("   {}", p.title.chars().take(70).collect::<String>()), look().dim);
            }
            InspectRow { spot: Spot::Process(p.id), depth: 0, fold: p.seen.then_some(false), line, mark: if p.seen { look().accent } else { look().faint }, icon: icon::APPS }
        }).collect()
    }

    pub(in super::super) fn choose_process(&mut self, id: u32) {
        self.inspecting.chosen = Some(Spot::Process(id));
        self.inspecting.members.clear();
        (self.inspecting.seen, self.inspecting.message, self.inspecting.browser.end) = (None, None, None);
        self.inspecting.browser.about = processes::by_id(id);
    }

    /// Begins to look into a program, whatever it is.
    pub(super) fn look_into(&mut self, ctx: &egui::Context, id: u32) {
        self.inspecting.message = None;
        if self.busy() || runner::status(runner::PORT).is_some_and(|s| !s.ended) {
            self.inspecting.message = Some(t!("There is a run in progress: the inspector has to wait until it ends").into());
            return;
        }
        let Some(p) = processes::by_id(id) else {
            self.inspecting.message = Some(t!("that program is no longer there").into());
            return;
        };
        let wake = ctx.clone();
        match Inspector::attach(&self.session.settings.runner_folder(), id, move || wake.request_repaint()) {
            Ok(i) => {
                let mut links = self.inspecting.link.take().unwrap_or_default();
                let before = links.programs().len();
                let name = p.name.strip_suffix(".exe").unwrap_or(&p.name).to_string();
                let place = links.add(&name, id, i, !processes::can_be_read(&p));
                self.linked(links, before);
                self.inspecting.chosen = Some(Spot::Program(place));
                self.inspecting.browser.about = Some(p);
            }
            Err(e) => self.inspecting.message = Some(e),
        }
    }

    fn stop_looking(&mut self, place: usize) {
        let Some(l) = &mut self.inspecting.link else { return };
        let process = l.process_at(place);
        l.leave(place);
        self.inspecting.waiting.retain(|i, _| inspect::place_of(*i) != place);
        inspect::of_program(&mut self.inspecting.tree, place, |_| vec![]);
        self.inspecting.changes.processes = l.processes();
        if l.programs().is_empty() {
            self.inspecting.link = None;
        }
        match process {
            Some(p) => self.choose_process(p),
            None => self.inspecting.chosen = None,
        }
    }

    /// What is known of the chosen program, and what can be done with it.
    pub(super) fn program_view(&mut self, ui: &mut Ui) {
        let (place, id) = match self.inspecting.chosen {
            Some(Spot::Program(place)) => (Some(place), self.inspecting.link.as_ref().and_then(|l| l.process_at(place))),
            Some(Spot::Process(id)) => (None, Some(id)),
            _ => return,
        };
        let Some(id) = id else { return };
        if self.inspecting.browser.about.as_ref().is_none_or(|p| p.id != id) {
            self.inspecting.browser.about = processes::by_id(id);
        }
        let Some(p) = self.inspecting.browser.about.clone().filter(|p| p.id == id) else {
            ui.label(RichText::new(t!("that program is no longer there")).color(look().dim));
            return;
        };
        ui.label(RichText::new(&p.name).font(FontId::new(18.0, theme::bold())).color(look().strong));
        ui.label(RichText::new(format!("Sys.Process('{}')", p.name.strip_suffix(".exe").unwrap_or(&p.name))).monospace().color(look().text));
        ui.add_space(6.0);
        let bits = p.bits.map_or(String::new(), |b| format!("{b} bits"));
        let memory = p.memory.map_or(String::new(), |m| format!("{} MB", m / 1_048_576));
        let command = p.command.as_deref().map(|c| processes::parameters(c).to_string()).unwrap_or_default();
        let path = p.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        egui::Grid::new("program").num_columns(2).spacing([18.0, 5.0]).show(ui, |ui| {
            for (name, value) in [(t!("Process"), id.to_string()), (t!("Window"), p.windows.join("\n")), (t!("File"), path), (t!("Parameters"), command), (t!("Kind"), bits), (t!("Memory"), memory)] {
                if !value.is_empty() {
                    ui.label(RichText::new(name).color(look().dim));
                    ui.add(egui::Label::new(RichText::new(value).color(look().text)).wrap());
                    ui.end_row();
                }
            }
        });
        ui.add_space(10.0);
        let some = !p.windows.is_empty();
        ui.horizontal_wrapped(|ui| {
            match place {
                Some(place) => {
                    if ui.add(theme::button(icon::CLOSE, t!("Stop looking inside"))).clicked() {
                        self.stop_looking(place);
                    }
                }
                None => {
                    if ui.add(theme::button(icon::LOOK, t!("Look inside"))).on_hover_text(t!("Its windows and its controls, with their properties")).clicked() {
                        self.look_into(ui.ctx(), id);
                    }
                }
            }
            if ui.add_enabled(some, theme::button(icon::UP, t!("Bring to the front"))).on_disabled_hover_text(t!("It has no window in view")).clicked() {
                processes::show(id);
            }
            self.tested_button(ui, &p);
            if let Some(path) = &p.path {
                if ui.add(theme::button(icon::OPEN, t!("See its folder"))).clicked() {
                    run_ui::show_in_folder(path);
                }
            }
            if self.inspecting.browser.end != Some(id) {
                if ui.add(theme::button(icon::STOP, t!("Stop…¦process"))).on_hover_text(t!("Ends it now, without letting it save anything")).clicked() {
                    self.inspecting.browser.end = Some(id);
                }
            }
        });
        if self.inspecting.browser.end == Some(id) {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tf!("{} is ended right now: what has not been saved in it is lost.", p.name)).color(look().warn));
                if ui.button(t!("End it")).clicked() {
                    self.inspecting.browser.end = None;
                    if let Some(place) = place {
                        self.stop_looking(place);
                    }
                    match processes::stop(id, p.started) {
                        Ok(()) => {
                            (self.inspecting.chosen, self.inspecting.browser.read) = (None, None);
                            self.inspecting.browser.list.retain(|x| x.id != id);
                        }
                        Err(e) => self.inspecting.message = Some(e),
                    }
                }
                if ui.button(t!("Cancel")).clicked() {
                    self.inspecting.browser.end = None;
                }
            });
        }
    }

    /// Puts its file in the `TestedApps` of the project.
    fn tested_button(&mut self, ui: &mut Ui, p: &processes::Process) {
        let (Some(project), Some(path)) = (self.inspected_project(), p.path.clone()) else { return };
        let there = self.session.apps().iter().any(|a| same_program(a, &p.name));
        let r = ui.add_enabled(!there, theme::button(icon::ADD, t!("Add to TestedApps"))).on_disabled_hover_text(t!("It is already there"));
        if r.on_hover_text(t!("The tests will be able to open it by its name")).clicked() {
            match self.rearrange(|s| s.session.add_program_to(project, &path)) {
                Ok(list) => {
                    self.show_added_program(project, &list);
                    self.message = Some((true, tf!("Added to {}. It has to be saved", name_of(&list))));
                    // From the small window, the other one comes to the front.
                    if ui.ctx().viewport_id() != egui::ViewportId::ROOT {
                        ui.ctx().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
                    }
                }
                Err(e) => self.inspecting.message = Some(e),
            }
        }
    }

    /// The button of a control that has others inside.
    pub(super) fn children_button(&mut self, ui: &mut Ui) {
        let Some(Spot::Control(o)) = self.inspecting.chosen else { return };
        let some = find(&self.inspecting.tree, o).is_some_and(|f| !f.control.children.is_empty());
        if some && self.map_place().is_some() && ui.add(theme::button(icon::CONTROL, t!("Map what it has inside…"))).on_hover_text(t!("Several of its controls go to the name mapping at once")).clicked() {
            self.ask_children(o);
        }
    }

    pub(super) fn ask_children(&mut self, object: u64) {
        let Some(f) = find(&self.inspecting.tree, object) else { return };
        let title = if f.control.name.is_empty() { f.control.class.clone() } else { f.control.name.clone() };
        let inside: Vec<(u64, String, String)> = f.control.children.iter().map(|c| (c.object, if c.name.is_empty() { c.text.clone() } else { c.name.clone() }, c.class.clone())).collect();
        let all = inside.into_iter().map(|(object, name, class)| {
            let known = self.alias_of_control(object);
            let failed = if known.is_some() { None } else { self.chain(object).err() };
            Child { object, name, class, chosen: known.is_none() && failed.is_none(), failed: failed.is_some(), known: known.or(failed) }
        }).collect();
        self.inspecting.browser.map = Some(Children { title, all });
    }

    /// Which ones go to the map.
    pub(in super::super) fn children_window(&mut self, ctx: &egui::Context) {
        let Some(mut c) = self.inspecting.browser.map.take() else { return };
        let title = tf!("Map what {} has inside", c.title);
        let mut yes = None;
        let (_, leave) = dialog_ui::dialog(ctx, "map children", 560.0, dialog_ui::Head { icon: icon::CONTROL, shade: look().accent, title: &title, about: t!("Those that are chosen go to the name mapping, with the names that TestComplete would give them.") }, |ui| {
            ui.horizontal(|ui| {
                for (name, set) in [(t!("All¦choose"), Some(true)), (t!("None¦choose"), Some(false)), (t!("The others"), None)] {
                    if ui.small_button(name).clicked() {
                        c.all.iter_mut().filter(|x| x.known.is_none()).for_each(|x| x.chosen = set.unwrap_or(!x.chosen));
                    }
                }
            });
            ui.add_space(6.0);
            ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                for x in &mut c.all {
                    ui.horizontal(|ui| {
                        let name = if x.name.is_empty() { t!("(without a name)") } else { x.name.lines().next().unwrap_or("") };
                        ui.add_enabled(x.known.is_none(), egui::Checkbox::new(&mut x.chosen, name));
                        ui.label(RichText::new(&x.class).small().color(look().faint));
                        if let Some(k) = &x.known {
                            ui.label(RichText::new(k).small().color(if x.failed { look().warn } else { look().dim }));
                        }
                    });
                }
            });
            let n = c.all.iter().filter(|x| x.chosen).count();
            dialog_ui::foot(ui, |_| {}, |ui| {
                if ui.add_enabled(n > 0, dialog_ui::main(&tf!("Map {n}"; n = n))).clicked() {
                    yes = Some(true);
                }
                if ui.add(Button::new(t!("Cancel")).min_size(egui::vec2(96.0, 32.0))).clicked() {
                    yes = Some(false);
                }
            });
        });
        match yes {
            Some(true) => self.map_children(&c.all.iter().filter(|x| x.chosen).map(|x| x.object).collect::<Vec<_>>()),
            None if !leave => self.inspecting.browser.map = Some(c),
            _ => {}
        }
    }

    pub(super) fn map_children(&mut self, objects: &[u64]) {
        let Some(p) = self.map_place() else {
            self.inspecting.message = Some(t!("the name mapping is read-only").into());
            return;
        };
        let (mut added, mut failed) = (0, None);
        for o in objects {
            let done = self.chain(*o).and_then(|c| self.session.map_control(p, self.program_at(*o).as_deref(), &c, None));
            match done {
                Ok((_, new, _)) => added += usize::from(new),
                Err(e) => failed = failed.or(Some(e)),
            }
        }
        self.catalog = None;
        self.load_map();
        let said = tf!("{}. It has to be saved", plan_ui::count(added, t!("object added to the name mapping"), t!("objects added to the name mapping")));
        self.inspecting.message = Some(failed.map_or(said.clone(), |e| format!("{said}. {e}")));
    }

    /// What can be done with a row, with the other button of the mouse.
    pub(super) fn row_menu(&mut self, ui: &mut Ui, spot: &Spot) {
        match *spot {
            Spot::Process(id) => {
                if ui.button(t!("Look inside")).clicked() {
                    self.look_into(ui.ctx(), id);
                    ui.close();
                }
            }
            Spot::Program(place) => {
                if ui.button(t!("Stop looking inside")).clicked() {
                    self.stop_looking(place);
                    ui.close();
                }
            }
            Spot::Control(o) => {
                if ui.button(t!("Highlight")).clicked() {
                    self.choose_control(o);
                    self.light_control(o);
                    ui.close();
                }
                let (open, mapped) = (self.map_place().is_some(), self.alias_of_control(o));
                if ui.add_enabled(open && mapped.is_none(), Button::new(t!("Map it"))).clicked() {
                    self.map_children(&[o]);
                    ui.close();
                }
                let some = find(&self.inspecting.tree, o).is_some_and(|f| !f.control.children.is_empty());
                if ui.add_enabled(open && some, Button::new(t!("Map what it has inside…"))).clicked() {
                    self.ask_children(o);
                    ui.close();
                }
                for (name, text) in [(t!("Copy its alias"), mapped), (t!("Copy its whole name"), self.full_name(o))] {
                    if let Some(text) = text {
                        if ui.button(name).clicked() {
                            ui.ctx().copy_text(text);
                            ui.close();
                        }
                    }
                }
            }
            Spot::Mapped(_) => {}
        }
    }
}
