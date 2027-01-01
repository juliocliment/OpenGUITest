//! The bar below the menus: what is open, saving, what is going to run or how it goes, and the panels.

use super::*;
use eframe::egui::{CornerRadius, Rect, Response, Sense, Stroke, pos2, vec2};
use openguitest_studio::runner::Status;

/// How big the buttons and their icons are.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Size {
    height: f32,
    icon: f32,
}

const BIG: Size = Size { height: 34.0, icon: 18.0 };
const SMALL: Size = Size { height: 28.0, icon: 14.0 };

/// In a small window the room is for the tests.
fn size(ctx: &egui::Context) -> Size {
    let window = ctx.content_rect().size();
    if window.x >= 1150.0 && window.y >= 640.0 { BIG } else { SMALL }
}

/// From this width of the window, also the buttons that are hardly missed: they are in the menus too. That of the settings is always there.
const ALL: f32 = 1000.0;

/// From this one, with a name also those that an icon does not explain.
const NAMED: f32 = 1500.0;

/// A button that has its name beside it when there is room to spare.
fn wide_tool(ui: &mut Ui, size: Size, what: Tool, name: &str, on: bool) -> bool {
    if ui.ctx().content_rect().width() < NAMED {
        return tool(ui, size, what, on);
    }
    let button = Button::new((theme::symbol(what.icon, size.icon, if on { what.shade } else { look().off }), RichText::new(name).color(if on { look().text } else { look().off }))).min_size(vec2(size.height, size.height));
    let r = theme::flat(ui, false, |ui| ui.add_enabled(on, button));
    theme::told(ui, r, what.name, what.name, what.keys)
}

/// What is said of a button.
struct Tool<'a> {
    icon: &'a str,
    shade: Color32,
    name: &'a str,
    keys: &'a str,
}

/// A name that does not push the others out of the bar.
fn short(name: &str, most: usize) -> String {
    if name.chars().count() <= most { name.into() } else { name.chars().take(most - 1).chain(['…']).collect() }
}

/// How the bar says what it has, with the room that there is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Said {
    /// Whether these two have their name beside their icon.
    open: bool,
    inspector: bool,
    /// Width of the names of the suite and of what runs.
    suite: f32,
    play: f32,
}

/// `room` is what is left for the texts, and the others what each one takes. First the long names are cut, then the names of the buttons go
/// away and, at the end, the names are cut more.
fn said(room: f32, open: f32, inspector: f32, suite: f32, play: f32) -> Said {
    const ENOUGH: f32 = 110.0;
    const LEAST: f32 = 24.0;
    let small = suite.min(ENOUGH) + play.min(ENOUGH);
    let (with_open, with_inspector) = (open + inspector + small <= room, inspector + small <= room);
    let left = room - if with_open { open } else { 0.0 } - if with_inspector { inspector } else { 0.0 };
    // Each one has half of it, and what the other one does not need.
    let half = left / 2.0;
    let own = |a: f32, b: f32| a.min(half.max(left - b)).max(LEAST);
    Said { open: with_open, inspector: with_inspector, suite: own(suite, play), play: own(play, suite) }
}

/// A name cut to a width.
fn cut(ui: &Ui, name: &str, width: f32) -> String {
    let all = width_of(ui, name);
    if all <= width + 0.5 {
        return name.into();
    }
    let mut out: Vec<char> = name.chars().collect();
    while !out.is_empty() {
        out.pop();
        let now: String = out.iter().chain(&['…']).collect();
        if width_of(ui, &now) <= width {
            return now;
        }
    }
    "…".into()
}

/// Projects that belong to several suites: which one is going to be opened.
pub(super) struct Which {
    project: PathBuf,
    suites: Vec<PathBuf>,
}

impl Studio {
    /// In groups: the files, running and recording, and what is looked at. What is said is on the right.
    pub(super) fn top(&mut self, ui: &mut Ui) {
        let size = size(ui.ctx());
        let all = ui.ctx().content_rect().width() >= ALL;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let suite = self.session.suite.is_some();
            let said = self.bar_texts(ui);
            self.create_button(ui, size);
            let open = Button::new((theme::symbol(icon::OPEN, size.icon, look().alert), if said.open { t!("Open") } else { "" })).min_size(vec2(size.height, size.height));
            if theme::flat(ui, false, |ui| ui.add(open)).on_hover_text(t!("A suite or a project · Ctrl+O")).clicked() {
                self.choose_suite();
            }
            if suite {
                self.suite_button(ui, said.suite);
            }
            let changed = self.session.modified().len();
            let pending = changed > 0 || self.half_typed() || self.script_changed();
            let name = if changed > 1 { tf!("Save the {changed} files"; changed = changed) } else { t!("Save").into() };
            if theme::bar_tool(ui, (size.height, size.icon), icon::SAVE, look().accent, t!("Save"), &name, "Ctrl+S", pending, false, changed.max(pending.into())) {
                self.save = true;
            }
            if tool(ui, size, Tool { icon: icon::UNDO, shade: look().text, name: t!("Undo"), keys: "Ctrl+Z" }, self.session.can_undo()) && self.commit_all() {
                self.travel(true);
            }
            if tool(ui, size, Tool { icon: icon::REDO, shade: look().text, name: t!("Redo"), keys: "Ctrl+Y" }, self.session.can_redo()) && self.commit_all() {
                self.travel(false);
            }
            if suite {
                ui.separator();
                self.play_button(ui, said.play);
                if all && !self.busy() && wide_tool(ui, size, Tool { icon: icon::WALK, shade: look().good, name: t!("Run step by step"), keys: "F11" }, t!("Step by step"), true) {
                    self.run_stopped();
                }
                self.record_button(ui, size);
                // The last run: its report or, when it is only the log, the log.
                let past = self.running_end().is_some() || !self.past.is_empty();
                if all && wide_tool(ui, size, Tool { icon: icon::REPORT, shade: look().violet, name: t!("Last report"), keys: "" }, t!("Report¦button"), past) {
                    let what = if self.last_report().is_some() { menu_ui::Do::Report } else { menu_ui::Do::LastLog };
                    self.menu_done(ui.ctx(), what);
                }
                ui.separator();
                self.inspector_button(ui, said.inspector);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool(ui, size, Tool { icon: icon::SLIDERS, shade: look().text, name: t!("Settings"), keys: "Ctrl+," }, true) {
                    self.open_options(0);
                }
                self.panel_buttons(ui);
                ui.separator();
                let status = self.running.status.clone().filter(|s| !s.ended);
                if status.is_some() || self.busy() {
                    self.progress(ui, status);
                } else if suite {
                    self.find_button(ui);
                }
            });
        });
    }

    /// What can be made: a suite and, inside of the open one, the same as adding in the tree.
    fn create_button(&mut self, ui: &mut Ui, size: Size) {
        let node = self.current_node();
        let project = node.as_ref().and_then(|n| self.projects().get(lists_ui::project_of(n)?)).map(|p| p.name.clone());
        let free = self.session.suite.as_ref().is_some_and(|s| !self.session.locked(&s.path));
        let (mut change, mut suite) = (None, false);
        let r = theme::flat(ui, false, |ui| {
            let button = Button::new((theme::symbol(icon::ADD, size.icon, look().accent), theme::symbol(icon::MORE, 9.0, look().dim))).min_size(vec2(size.height, size.height));
            egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
                if menu_ui::entry(ui, icon::SUITE, t!("New suite…"), "", true) {
                    suite = true;
                }
                if free && menu_ui::entry(ui, icon::PROJECT, t!("New project…"), "", true) {
                    change = Some((Node::Suite, lists_ui::Change::NewProject));
                }
                if let (Some(name), Some(n)) = (&project, &node) {
                    ui.separator();
                    ui.label(RichText::new(tf!("In {}", name)).small().color(look().dim));
                    change = change.take().or(self.add_menu(ui, n, true).map(|c| (n.clone(), c)));
                }
            }).0
        });
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", t!("New").to_string())), r.rect));
        r.on_hover_text(t!("New"));
        if suite {
            self.ask_for_new_suite();
        }
        if let Some((n, c)) = change.filter(|(_, c)| self.ready_for(c)) {
            self.change_list(&n, c);
        }
    }

    /// In the open test, below the chosen step.
    fn record_button(&mut self, ui: &mut Ui, size: Size) {
        if self.recording() {
            if tool(ui, size, Tool { icon: icon::HALT, shade: look().bad, name: t!("Stop recording"), keys: "" }, true) {
                self.stop_recording();
            }
            return;
        }
        let in_script = self.script.as_ref().is_some_and(|v| openguitest_studio::languages::is_script(&v.file) && !self.session.locked(&v.file));
        let free = in_script || self.test.as_ref().is_some_and(|t| !self.session.locked(&t.0)) && self.script.is_none() && self.table.is_none();
        let what = if in_script { t!("What is done with the open application is a new routine, at the end of the script") } else { t!("What is done with the open application is added as steps, below the chosen one") };
        let said = if free { format!("{}. {what}", t!("Record")) } else { t!("Record: open first the test or the script to record in").into() };
        if theme::bar_tool(ui, (size.height, size.icon), icon::RECORD, look().bad, t!("Record"), &said, "", free && !self.busy(), false, 0) {
            self.start_recording(ui.ctx());
        }
    }

    /// What fits in the bar, so that nothing is over anything.
    fn bar_texts(&mut self, ui: &Ui) -> Said {
        // The icons, their margins, the lines between them and the box to look for something, when it is only its icon; and some more for the
        // numbers beside saving and the problems.
        let window = ui.ctx().content_rect().width();
        let size = size(ui.ctx());
        // Each button is as wide as it is high, at least.
        let buttons = if window >= ALL { 15.0 } else { 13.0 };
        let named = if window >= NAMED { width_of(ui, t!("Step by step")) + width_of(ui, t!("Report¦button")) + 12.0 } else { 0.0 };
        let fixed = 205.0 + buttons * (size.height + 5.0) + named;
        let suite = self.session.suite.as_ref().map(|s| width_of(ui, &short(&s.name, 28))).unwrap_or_default();
        let play = if self.busy() { width_of(ui, t!("Stop")) } else { self.target().map(|t| width_of(ui, &short(&self.target_name(&t).0, 34))).unwrap_or_default() };
        said(ui.available_width() - fixed, width_of(ui, t!("Open")), width_of(ui, "Inspector"), suite, play)
    }

    /// The controls of the open program: in a tab, or in a small window over everything.
    fn inspector_button(&mut self, ui: &mut Ui, named: bool) {
        let size = size(ui.ctx());
        let r = theme::flat(ui, self.chosen == Some(Chosen::Live), |ui| ui.add(Button::new((theme::symbol(icon::STOP, size.icon, Color32::TRANSPARENT), if named { "Inspector" } else { "" })).min_size(vec2(size.height, size.height))));
        theme::paint_target(ui.painter(), pos2(r.rect.left() + ui.spacing().button_padding.x + size.icon / 2.0, r.rect.center().y), look().accent);
        if r.on_hover_text(t!("The controls of the open application: what they are, their properties and their methods")).clicked() {
            self.choose(Chosen::Live);
        }
        if theme::bar_tool(ui, (size.height, size.icon), icon::OUT, look().accent, t!("Inspector in its window"), t!("The inspector in a small window, always in view"), "", true, self.spying(), 0) {
            self.toggle_spy();
        }
    }

    fn suite_button(&mut self, ui: &mut Ui, width: f32) {
        let Some((path, name)) = self.session.suite.as_ref().map(|s| (s.path.clone(), s.name.clone())) else { return };
        let (mut next, mut close) = (None, false);
        let id = file_id(&path);
        let r = ui.menu_button((theme::symbol(icon::SUITE, 14.0, look().accent), RichText::new(cut(ui, &short(&name, 28), width)).color(look().strong), theme::symbol(icon::MORE, 9.0, look().dim)), |ui| {
            ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                let mut list = |ui: &mut Ui, title: &str, suites: Vec<&PathBuf>| {
                    if !suites.is_empty() {
                        ui.label(RichText::new(title).small().color(look().dim));
                    }
                    for s in suites {
                        let here = file_id(s) == id;
                        if menu_ui::entry_of(ui, if here { icon::TICK } else { "" }, &name_of(s), "", true).on_hover_text(s.display().to_string()).clicked() {
                            next = Some(s.clone()).filter(|_| !here);
                            ui.close();
                        }
                    }
                };
                let near: HashSet<PathBuf> = self.suites.iter().map(|s| file_id(s)).collect();
                list(ui, t!("Near this one"), self.suites.iter().collect());
                list(ui, t!("Recent"), self.recent.suites.iter().filter(|s| !near.contains(&file_id(s))).collect());
            });
            ui.separator();
            if menu_ui::entry(ui, icon::CLOSE, t!("Close the suite"), "", true) {
                close = true;
            }
        });
        r.response.on_hover_text(path.display().to_string());
        if close {
            self.request(Next::CloseSuite);
        }
        if let Some(s) = next {
            self.request(Next::Open(s));
        }
    }

    // ---- opening ----

    /// Opens a suite, a project inside its suite, or a test, a script or a table inside its project.
    pub(super) fn open_file(&mut self, file: PathBuf) {
        self.inside = None;
        let inner = suite::has_extension(&file, "tcKDTest") || suite::has_extension(&file, "tcTbl") || openguitest_studio::languages::is_script(&file);
        if inner && file.is_file() {
            let Some(project) = suite::project_with(&file) else {
                self.message = Some((false, tf!("No project of the folders above has {}: add it to one", file.file_name().unwrap_or_default().to_string_lossy())));
                return;
            };
            self.inside = Some(file);
            return self.open_project(project);
        }
        if suite::has_extension(&file, "mds") { self.open_project(file) } else { self.request(Next::Open(file)) }
    }

    fn open_project(&mut self, file: PathBuf) {
        if self.project_at(&file).is_some() {
            return self.show_project(&file);
        }
        let mut suites = suite::suites_with(&file);
        match suites.len() {
            0 => {
                if !self.offer_to_convert(&file) {
                    self.message = Some((false, tf!("No suite of its folder has the project {}: open a suite and add it", name_of(&file))));
                }
            }
            1 => self.request(Next::Project(suites.remove(0), file)),
            _ => self.which = Some(Which { project: file, suites }),
        }
    }

    fn project_at(&self, file: &Path) -> Option<usize> {
        let id = file_id(file);
        self.session.suite.as_ref()?.projects.iter().position(|p| file_id(&p.path) == id)
    }

    pub(super) fn show_project(&mut self, file: &Path) {
        if let Some(p) = self.project_at(file) {
            self.open_nodes.insert(Node::Project(p));
            // One of its files, that is what was opened.
            let part = self.inside.take().and_then(|f| {
                let (id, project) = (file_id(&f), &self.projects()[p]);
                let at = |l: &[suite::Listed]| l.iter().position(|l| file_id(&l.path) == id);
                at(&project.keywords).map(|i| Chosen::Keyword(p, i)).or_else(|| [ListKind::Scripts, ListKind::Tables].into_iter().find_map(|k| Some(Chosen::Part(p, k, at(project.files(k))?))))
            });
            self.choose(part.unwrap_or(Chosen::Project(p)));
        }
    }

    /// Asks from which suite a project is opened.
    pub(super) fn which_suite(&mut self, ctx: &egui::Context) {
        let Some(which) = self.which.take() else { return };
        let mut next = None;
        let mut cancel = false;
        let title = tf!("Open {}", name_of(&which.project));
        let about = tf!("It is in {} suites. From which one should it be opened?", which.suites.len());
        let (_, leave) = dialog_ui::dialog(ctx, "which", 460.0, dialog_ui::Head { icon: icon::PROJECT, shade: look().warn, title: &title, about: &about }, |ui| {
            Frame::new().fill(look().back).corner_radius(6.0).inner_margin(Margin::symmetric(6, 6)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().max_height(12.0 * ROW).auto_shrink([false, true]).show(ui, |ui| {
                    for s in &which.suites {
                        let mut line = Line::default();
                        line.plain(&name_of(s), look().text);
                        if theme::row(ui, Row::flat(icon::SUITE, look().accent, line)).response.on_hover_text(s.display().to_string()).clicked() {
                            next = Some(s.clone());
                        }
                    }
                });
            });
            dialog_ui::foot(ui, |_| {}, |ui| cancel = ui.add(dialog_ui::other(t!("Cancel"))).clicked());
        });
        match next {
            Some(s) => self.request(Next::Project(s, which.project)),
            None if leave || cancel => {}
            None => self.which = Some(which),
        }
    }

    // ---- running ----

    /// What the button runs: the last suite, project or test that was opened. A script, a table or an auxiliary test do not run
    /// by themselves: what was there before stays, and it is usually what uses them.
    pub(super) fn target(&mut self) -> Option<Chosen> {
        let runs = match &self.chosen {
            Some(c @ (Chosen::Item(..) | Chosen::Keyword(..))) => self.names_of(c).is_some(),
            Some(Chosen::Suite | Chosen::Project(_)) => true,
            _ => false,
        };
        if runs {
            self.last_opened = self.chosen_identity();
        }
        self.session.suite.as_ref()?;
        self.last_opened.as_ref().and_then(|i| self.chosen_at(i)).or(Some(Chosen::Suite))
    }

    /// How it is called, and what it is.
    fn target_name(&self, target: &Chosen) -> (String, &'static str) {
        let suite = self.session.suite.as_ref();
        match target {
            Chosen::Project(p) => (suite.and_then(|s| s.projects.get(*p)).map(|p| p.name.clone()).unwrap_or_default(), t!("the project")),
            Chosen::Item(..) | Chosen::Keyword(..) => (self.names_of(target).and_then(|n| n.1.last().cloned()).unwrap_or_default(), t!("the test")),
            _ => (suite.map(|s| s.name.clone()).unwrap_or_default(), t!("the whole suite")),
        }
    }

    fn play_button(&mut self, ui: &mut Ui, width: f32) {
        let size = size(ui.ctx());
        if self.busy() {
            if self.halted().is_some() {
                self.go_on_buttons(ui);
            } else if theme::tool(ui, icon::PAUSE, t!("Pause: it stops at the next step"), "", true) {
                self.pause_run();
            }
            let red = look().bad;
            let stop = Button::new((theme::symbol(icon::STOP, 13.0, red), RichText::new(t!("Stop")).color(red))).fill(red.gamma_multiply(0.14)).stroke(Stroke::NONE).min_size(vec2(0.0, size.height));
            if ui.add(stop).on_hover_text(if self.stopping() { t!("It is ending. Once more closes it at once, without its log") } else { t!("Shift+F5. Stops the run and closes the application of the tests") }).clicked() {
                self.stop_run();
            }
            return;
        }
        let Some(target) = self.target() else { return };
        let (name, what) = self.target_name(&target);
        let green = look().good;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            let w = &mut ui.visuals_mut().widgets;
            for (part, strength) in [(&mut w.inactive, 0.14), (&mut w.hovered, 0.26), (&mut w.active, 0.36), (&mut w.open, 0.26)] {
                (part.weak_bg_fill, part.bg_stroke) = (green.gamma_multiply(strength), Stroke::NONE);
            }
            let play = Button::new((theme::symbol(icon::PLAY, size.icon - 1.0, green), RichText::new(cut(ui, &short(&name, 34), width)).color(look().strong))).corner_radius(CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 }).min_size(vec2(0.0, size.height));
            let r = ui.add(play);
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", t!("Run the last thing opened").to_string())), r.rect));
            if r.on_hover_text(tf!("Run {what}{} · F5", if target == Chosen::Suite { String::new() } else { format!(" {name}") }; what = what)).clicked() {
                self.run_this(&target);
            }
            let more = Button::new(theme::symbol(icon::MORE, 9.0, look().text)).corner_radius(CornerRadius { nw: 0, sw: 0, ne: 5, se: 5 }).min_size(vec2(20.0, size.height));
            let mut done = None;
            let (r, _) = egui::containers::menu::MenuButton::from_button(more).ui(ui, |ui| self.runs_menu(ui, &mut done));
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", t!("What to run and how").to_string())), r.rect));
            r.on_hover_text(t!("What to run and how"));
            if let Some(d) = done {
                self.menu_done(ui.ctx(), d);
            }
        });
    }

    /// How the run goes, also one that was not begun here. It opens its panel.
    fn progress(&mut self, ui: &mut Ui, status: Option<Status>) {
        let s = status.unwrap_or_default();
        let height = size(ui.ctx()).height;
        let so_far = if s.total == 0 { t!("Starting…").into() } else if self.busy() { tf!("{} of {}", s.number, s.total) } else { tf!("Application in use: {} · {} of {}", s.suite, s.number, s.total) };
        let paused = (s.total > 0 && (s.held || s.paused.is_some())).then(|| t!("Paused"));
        let failures = (s.failed > 0).then(|| plan_ui::count(s.failed, t!("failure"), t!("failures")));
        // Cut, it has to say something: if not, only its icon, and the rest with the mouse on it.
        const ENOUGH: f32 = 130.0;
        let room = ui.available_width() - 6.0;
        let needed = 20.0 + width_of(ui, &so_far) + paused.map_or(0.0, |p| width_of(ui, p) + 12.0);
        let small = room < needed.min(ENOUGH);
        let (rect, r) = ui.allocate_exact_size(vec2(if small { height } else { room }, height), Sense::click());
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", "progress".to_string())), rect));
        if r.hovered() {
            ui.painter().rect_filled(rect, 5.0, look().raised);
        }
        let whole = [paused.map(String::from), Some(so_far.clone()), failures.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let r = r.on_hover_text(format!("{whole}\n{}", t!("Show or hide the run")));
        if r.clicked() {
            self.press_low(low_ui::Low::Run);
        }
        if small {
            theme::paint_symbol(ui.painter(), rect.center(), icon::TIMER, size(ui.ctx()).icon - 2.0, if failures.is_some() { look().bad } else if paused.is_some() { look().warn } else { look().text });
            return;
        }
        let painter = ui.painter_at(rect);
        let font = FontId::proportional(13.0);
        let mut left = rect.left() + 10.0;
        let mut right = rect.right() - 10.0;
        let say = |x: f32, text: String, shade: Color32, align: egui::Align2| painter.text(pos2(x, rect.center().y), align, text, font.clone(), shade).width() + 12.0;
        const LEFT: egui::Align2 = egui::Align2::LEFT_CENTER;
        if s.total == 0 {
            say(left, so_far, look().dim, LEFT);
        } else {
            // First of all: with little room, what goes after is not seen.
            if let Some(p) = paused {
                left += say(left, p.into(), look().warn, LEFT);
            }
            // The failures, only beside the rest whole.
            if let Some(f) = failures.filter(|f| left + width_of(ui, &so_far) + width_of(ui, f) + 24.0 <= right) {
                right -= say(right, f, look().bad, egui::Align2::RIGHT_CENTER);
            }
            left += say(left, cut(ui, &so_far, right - left), look().text, LEFT);
            // With room, also the name of the test.
            if right - left > 420.0 {
                left += say(left, short(&s.test, 34), look().dim, LEFT);
            }
            if right - left > 30.0 {
                let bar = Rect::from_min_max(pos2(left, rect.center().y - 3.0), pos2(right, rect.center().y + 3.0));
                painter.rect_filled(bar, 3.0, look().line);
                // The failed ones after those that went well.
                for (n, shade) in [(s.passed + s.failed, look().bad), (s.passed, look().good)] {
                    let end = bar.left() + bar.width() * (n as f32 / s.total as f32).min(1.0);
                    painter.rect_filled(Rect::from_min_max(bar.min, pos2(end, bar.bottom())), 3.0, shade);
                }
            }
        }
    }

    // ---- the right and the middle ----

    /// From the right to the left.
    fn panel_buttons(&mut self, ui: &mut Ui) {
        let suite = self.session.suite.is_some();
        let size = size(ui.ctx());
        if theme::bar_tool(ui, (size.height, size.icon), icon::ACTIVITY, look().good, t!("Run¦noun"), t!("Run: follow the one in progress"), "", true, self.low() == Some(low_ui::Low::Run), 0) {
            self.press_low(low_ui::Low::Run);
        }
        let n = self.health.errors();
        let said = match n {
            None => t!("Problems: looking…").to_string(),
            Some(0) => t!("Problems: none in what the suite runs").into(),
            Some(n) => tf!("{} in what the suite runs", plan_ui::count(n, t!("problem"), t!("problems"))),
        };
        let shade = if n.unwrap_or(0) > 0 { look().warn } else { look().text };
        if theme::bar_tool(ui, (size.height, size.icon), icon::WARNING, shade, t!("Problems"), if suite { &said } else { t!("Problems of the suite") }, "", suite, self.low() == Some(low_ui::Low::Problems), n.unwrap_or(0)) {
            self.toggle_health();
        }
    }

    /// It looks like the box that it opens.
    fn find_button(&mut self, ui: &mut Ui) {
        let room = ui.available_width() - 6.0;
        let width = if room > 260.0 { room.clamp(240.0, 440.0) } else { 34.0 };
        // In the middle of what is left.
        ui.add_space(((room - width) / 2.0).max(0.0));
        let (rect, r) = ui.allocate_exact_size(vec2(width, size(ui.ctx()).height), Sense::click());
        paint_box(ui, rect, &r);
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", t!("Go to").to_string())), rect));
        if r.on_hover_text(t!("Go to a project, test, script, table, routine or object · Ctrl+P")).clicked() {
            self.open_finder();
        }
    }
}

/// A button of the bar with only its icon.
fn tool(ui: &mut Ui, size: Size, t: Tool, on: bool) -> bool {
    theme::bar_tool(ui, (size.height, size.icon), t.icon, t.shade, t.name, t.name, t.keys, on, false, 0)
}

fn paint_box(ui: &Ui, rect: Rect, r: &Response) {
    let p = ui.painter_at(rect);
    p.rect(rect, 5.0, look().back, Stroke::new(1.0, if r.hovered() { look().accent } else { look().line }), egui::StrokeKind::Inside);
    if rect.width() < 100.0 {
        theme::paint_symbol(&p, rect.center(), icon::SEARCH, 13.0, look().dim);
        return;
    }
    theme::paint_symbol(&p, pos2(rect.left() + 16.0, rect.center().y), icon::SEARCH, 12.0, look().dim);
    p.text(pos2(rect.left() + 32.0, rect.center().y), egui::Align2::LEFT_CENTER, t!("Go to a test, script, object…"), FontId::proportional(13.0), look().dim);
    p.text(pos2(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, "Ctrl+P", FontId::proportional(12.0), look().faint);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_bar_fit() {
        let all = |room| said(room, 31.0, 57.0, 104.0, 190.0);
        assert_eq!(all(400.0), Said { open: true, inspector: true, suite: 104.0, play: 190.0 });
        assert_eq!(all(330.0), Said { open: true, inspector: true, suite: 104.0, play: 138.0 });
        assert_eq!(all(290.0), Said { open: false, inspector: true, suite: 104.0, play: 129.0 });
        assert_eq!(all(200.0), Said { open: false, inspector: false, suite: 100.0, play: 100.0 });
        for room in (60..500).step_by(7).map(|r| r as f32) {
            let s = all(room);
            assert!(s.suite + s.play + if s.open { 31.0 } else { 0.0 } + if s.inspector { 57.0 } else { 0.0 } <= room, "{room} {s:?}");
        }
    }
}
