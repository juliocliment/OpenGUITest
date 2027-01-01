//! The menus at the top, and the windows of help.

use super::steps_ui::Action;
use super::*;
use eframe::egui::{Id, Rect, TextureHandle, ViewportCommand, text::CCursorRange, text_edit::TextEditState};
use openguitest_studio::runner::Scope;

/// What a menu asks for.
pub(super) enum Do {
    News,
    Updates,
    Drawer(Drawer),
    Description,
    ByName,
    ChooseSuite,
    Everything,
    NewSuite,
    Open(PathBuf),
    Save,
    Discard,
    CloseTab,
    CloseSuite,
    Leave,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Step(Action),
    Find(&'static str),
    SearchAll,
    ReplaceAll,
    NextHit(isize),
    ShowHealth,
    Part(bool),
    Unfold,
    Fold,
    Back(bool),
    NextTab,
    ShowRun,
    ShowInspector,
    Zoom(f32),
    Run(Scope, String),
    Stop,
    Pause,
    /// Goes on after a pause, in one of the ways of the runner.
    GoOn(&'static str),
    GoOnToHere,
    RunStopped,
    ToggleStop,
    DropStops,
    OnError(&'static str),
    RealInput,
    Options(usize),
    Pictures(&'static str),
    Light(Option<bool>),
    Phrases,
    Report,
    LastLog,
    ChooseLog,
    Help(Help),
    Guide,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Help {
    Keys,
    License,
    About,
    Updates,
}

#[derive(Default)]
pub(super) struct Menus {
    /// Box that was being typed in before a menu was opened, and what was chosen in it: cutting and pasting are for it.
    typed: Option<(Id, Option<CCursorRange>)>,
    bar: Option<Rect>,
    /// Box to go to, and what to do there. In the next frame: a box loses the focus in the one of the click.
    then: Option<(Option<(Id, Option<CCursorRange>)>, Option<ViewportCommand>)>,
    pub help: Option<Help>,
    /// The picture of the program, once it has been shown.
    logo: Option<TextureHandle>,
}

impl Menus {
    /// Something to be done in a box in the next frame: a box loses the focus in the one of the click.
    pub fn ask_box(&mut self, ctx: &egui::Context, id: Id, chosen: Option<CCursorRange>, what: Option<ViewportCommand>) {
        self.then = Some((Some((id, chosen)), what));
        ctx.request_repaint();
    }
}

/// The one that goes next to the program.
const LICENSE: &str = include_str!("../../LICENSE.txt");

const PAGE: &str = "github.com/juliocliment/OpenGUITest";

/// The keys, by what they are for.
const KEYS: [(&str, &[(&str, &str)]); 5] = [
    (n!("File"), &[("Ctrl+O", n!("Open a suite or a project")), ("Ctrl+S", n!("Save all")), ("F2", n!("Rename a test, script or table")), ("Ctrl+W", n!("Close the tab")), ("Ctrl+,", n!("Settings"))]),
    (n!("Moving around"), &[
        ("Ctrl+P", n!("Go to a test, script, table, routine or object")), ("Ctrl+F", n!("Search in the steps or in the script")), (n!("Ctrl+Shift+F"), n!("Search in the whole suite")), (n!("Ctrl+Shift+H"), n!("Replace in the whole suite")), (n!("F4  Shift+F4"), n!("Next or previous result or problem")), (n!("F8  Shift+F8"), n!("Next or previous error of a log")), ("Ctrl+Tab", n!("Next tab")), (n!("Ctrl+Shift+Tab"), n!("Previous tab")),
        ("Ctrl+B", n!("Hide or show the projects")), ("F6", n!("From the projects to the middle, and from there to the values")), ("↑  ↓  ←  →", n!("In the projects, after clicking in them: move, fold and unfold. Enter opens")), ("Ctrl+Alt+←", n!("Back")), ("Ctrl+Alt+→", n!("Forward")), ("↑  ↓", n!("Previous or next step, or message of a log")),
    ]),
    (n!("Steps"), &[
        (n!("Insert"), n!("Add below")), ("Ctrl+D", n!("Duplicate")), ("Ctrl+E", n!("Enable or disable")), (n!("Del"), n!("Delete")), ("Alt+↑  Alt+↓", n!("Move up or down")),
        ("Alt+→", n!("Put inside the one above")), ("Alt+←", n!("Take out")), ("Ctrl+G", n!("Group¦verb")), (n!("Ctrl+Shift+G"), n!("Undo the group")), (n!("Shift+click"), n!("Choose several in a row")),
    ]),
    (n!("Edit"), &[("Ctrl+Z", n!("Undo")), ("Ctrl+Y", n!("Redo")), ("Ctrl+X", n!("Cut")), ("Ctrl+C", n!("Copy")), ("Ctrl+V", n!("Paste")), ("Ctrl+/", n!("Script: comment or uncomment the lines")), (n!("Tab  Shift+Tab"), n!("Script: indent or unindent the lines")), ("Ctrl+G", n!("Script: go to a line")), (n!("Ctrl+Space"), n!("Script: names that can be typed"))]),
    (n!("Running and viewing"), &[("F5", n!("Run the last thing opened: test, project or suite")), ("Ctrl+F5", n!("Run its project")), ("Ctrl+Alt+F5", n!("Run the whole suite")), (n!("Ctrl+Shift+F5"), n!("Run from the chosen step")), ("Ctrl+F10", n!("Run only the chosen steps")), (n!("Shift+F5"), n!("Stop")), ("F9", n!("Set or remove a breakpoint")), ("F11", n!("Run step by step; when paused, go into what it calls")), ("F10", n!("Run step by step; when paused, next step")), (n!("Shift+F11"), n!("When paused: leave the test or routine")), ("F4", n!("When paused: up to the chosen step or line")), ("Ctrl+F12", n!("When paused: evaluate an expression")), (n!("Ctrl and +"), n!("Zoom in")), (n!("Ctrl and -"), n!("Zoom out")), ("Ctrl+0", n!("Normal size")), ("F1", n!("These shortcuts"))]),
];

/// An entry of a menu: without icon, its place stays empty so that the texts are in line.
pub(super) fn entry(ui: &mut Ui, symbol: &str, name: &str, keys: &str, on: bool) -> bool {
    let clicked = entry_of(ui, symbol, name, keys, on).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

pub(super) fn entry_of(ui: &mut Ui, symbol: &str, name: &str, keys: &str, on: bool) -> egui::Response {
    let shade = if on { look().dim } else { look().off };
    let picture = if symbol.is_empty() { icon::CLOSE } else { symbol };
    let button = Button::new((theme::symbol(picture, 13.0, if symbol.is_empty() { Color32::TRANSPARENT } else { shade }), name)).shortcut_text(RichText::new(keys).small().color(look().faint));
    ui.add_enabled(on, button)
}

impl Studio {
    /// Every frame, before anything is painted: the box in which one was typing before going to the menus.
    fn note_typed(&mut self, ctx: &egui::Context) {
        if let Some((focus, what)) = self.menus.then.take() {
            if let Some((id, chosen)) = focus {
                ctx.memory_mut(|m| m.request_focus(id));
                // Losing the focus it forgot it.
                if let Some(mut state) = TextEditState::load(ctx, id).filter(|_| chosen.is_some()) {
                    state.cursor.set_char_range(chosen);
                    state.store(ctx, id);
                }
            }
            if let Some(w) = what {
                ctx.send_viewport_cmd(w);
            }
        }
        let at_bar = ctx.input(|i| {
            let p = &i.pointer;
            (p.any_down() || p.any_released()) && p.latest_pos().is_some_and(|p| self.menus.bar.is_some_and(|b| b.contains(p)))
        });
        if !at_bar && !egui::Popup::is_any_open(ctx) {
            self.menus.typed = ctx.memory(|m| m.focused()).map(|id| (id, TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range())));
        }
    }

    pub(super) fn menu_bar(&mut self, ui: &mut Ui) {
        self.note_typed(ui.ctx());
        let mut done = None;
        let r = egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t!("File"), |ui| self.file_menu(ui, &mut done));
            ui.menu_button(t!("Edit"), |ui| self.edit_menu(ui, &mut done));
            ui.menu_button(t!("View"), |ui| self.view_menu(ui, &mut done));
            ui.menu_button(t!("Run¦button"), |ui| self.runs_menu(ui, &mut done));
            ui.menu_button(t!("Help"), |ui| self.help_menu(ui, &mut done));
        });
        self.menus.bar = Some(r.response.rect);
        if let Some(d) = done {
            self.menu_done(ui.ctx(), d);
        }
    }

    fn file_menu(&mut self, ui: &mut Ui, done: &mut Option<Do>) {
        let suite = self.session.suite.is_some();
        if entry(ui, icon::OPEN, t!("Open a suite or a project…"), "Ctrl+O", true) {
            *done = Some(Do::ChooseSuite);
        }
        if entry(ui, icon::SUITE, t!("New suite…"), "", true) {
            *done = Some(Do::NewSuite);
        }
        ui.add_enabled_ui(!self.recent.suites.is_empty(), |ui| {
            ui.menu_button((theme::symbol(icon::CLOSE, 13.0, Color32::TRANSPARENT), t!("Recent")), |ui| {
                for s in &self.recent.suites {
                    if ui.button(name_of(s)).on_hover_text(s.display().to_string()).clicked() {
                        *done = Some(Do::Open(s.clone()));
                        ui.close();
                    }
                }
            });
        });
        ui.separator();
        let pending = !self.session.modified().is_empty() || self.half_typed() || self.script_changed();
        for (symbol, name, keys, on, what) in [
            (icon::SAVE, t!("Save all"), "Ctrl+S", pending, Do::Save),
            ("", t!("Discard all the changes…"), "", pending, Do::Discard),
            ("", t!("Close the tab"), "Ctrl+W", self.has_tab(), Do::CloseTab),
            ("", t!("Close the suite"), "", suite, Do::CloseSuite),
        ] {
            if entry(ui, symbol, name, keys, on) {
                *done = Some(what);
            }
        }
        ui.separator();
        if entry(ui, icon::SLIDERS, t!("Settings…"), "Ctrl+,", true) {
            *done = Some(Do::Options(0));
        }
        ui.separator();
        if entry(ui, "", t!("Exit"), "Alt+F4", true) {
            *done = Some(Do::Leave);
        }
    }

    fn edit_menu(&mut self, ui: &mut Ui, done: &mut Option<Do>) {
        let file = self.test.as_ref().map(|t| t.0.clone());
        let free = file.as_ref().is_some_and(|f| !self.session.locked(f));
        let step = file.as_ref().and_then(|f| self.session.test(f)?.step(self.step.as_ref()?));
        let (some, disabled) = (step.is_some(), step.is_some_and(|s| s.disabled));
        let typing = self.menus.typed.is_some();
        let list = [
            Some((icon::UNDO, t!("Undo"), "Ctrl+Z", self.session.can_undo() || self.script_changed(), Do::Undo)),
            Some((icon::REDO, t!("Redo"), "Ctrl+Y", self.session.can_redo(), Do::Redo)),
            None,
            Some((icon::CUT, t!("Cut"), "Ctrl+X", typing || some && free, Do::Cut)),
            Some((icon::COPY, t!("Copy"), "Ctrl+C", typing || some, Do::Copy)),
            Some((icon::PASTE, t!("Paste"), "Ctrl+V", typing || free, Do::Paste)),
            None,
            Some((icon::ADD, t!("Add a step…"), t!("Insert"), free, Do::Step(Action::Pick))),
            Some(("", t!("Duplicate the step"), "Ctrl+D", some && free, Do::Step(Action::Duplicate))),
            Some((icon::GROUP, t!("Group the steps"), "Ctrl+G", some && free, Do::Step(Action::Group))),
            Some((icon::DELETE, t!("Delete the step"), t!("Del"), some && free, Do::Step(Action::Remove))),
            Some((icon::DISABLE, if disabled { t!("Enable the step") } else { t!("Disable the step") }, "Ctrl+E", some && free, Do::Step(Action::Disable(!disabled)))),
            Some((icon::UP, t!("Move the step up"), "Alt+↑", some && free, Do::Step(Action::Up))),
            Some((icon::DOWN, t!("Move the step down"), "Alt+↓", some && free, Do::Step(Action::Down))),
            None,
            Some((icon::SEARCH, match self.find_name() { "script" => t!("Search in the script"), "log" => t!("Search in the log"), "inspector" => t!("Search for an object"), _ => t!("Search in the steps") }, "Ctrl+F", self.find_name() != "steps" || file.is_some(), Do::Find(self.find_name()))),
            Some((icon::SEARCH, t!("Search in the whole suite"), t!("Ctrl+Shift+F"), self.session.suite.is_some(), Do::SearchAll)),
            Some(("", t!("Replace in the whole suite"), t!("Ctrl+Shift+H"), self.session.suite.is_some(), Do::ReplaceAll)),
            Some(("", if self.lows.found == Some(low_ui::Low::Problems) { t!("Next problem") } else { t!("Next result") }, "F4", self.lows.found.is_some(), Do::NextHit(1))),
            Some(("", if self.lows.found == Some(low_ui::Low::Problems) { t!("Previous problem") } else { t!("Previous result") }, t!("Shift+F4"), self.lows.found.is_some(), Do::NextHit(-1))),
            Some(("", t!("Go to a test, script, table, routine or object…"), "Ctrl+P", self.session.suite.is_some(), Do::Everything)),
        ];
        for item in list {
            match item {
                None => {
                    ui.separator();
                }
                Some((symbol, name, keys, on, what)) => {
                    if entry(ui, symbol, name, keys, on) {
                        *done = Some(what);
                    }
                }
            }
        }
    }

    fn view_menu(&mut self, ui: &mut Ui, done: &mut Option<Do>) {
        ui.menu_button((theme::symbol(icon::CLOSE, 13.0, Color32::TRANSPARENT), t!("Colours")), |ui| {
            for (light, name) in [(None, t!("Those of Windows")), (Some(false), t!("Dark")), (Some(true), t!("Light"))] {
                if entry(ui, if self.recent.light == light { icon::TICK } else { "" }, name, "", true) {
                    *done = Some(Do::Light(light));
                }
            }
        });
        ui.separator();
        let (suite, test) = (self.session.suite.is_some(), self.test.is_some() && self.script.is_none() && self.table.is_none());
        let tick = |on: bool| if on { icon::TICK } else { "" };
        let zoom = ui.ctx().zoom_factor();
        let list = [
            Some((tick(self.low() == Some(low_ui::Low::Run)), t!("Run¦noun"), "", true, Do::ShowRun)),
            Some((tick(self.low() == Some(low_ui::Low::Problems)), t!("Problems of the suite"), "", self.session.suite.is_some(), Do::ShowHealth)),
            Some((tick(matches!(self.chosen, Some(Chosen::Map(_) | Chosen::Live))), "Inspector", "", suite, Do::ShowInspector)),
            Some((tick(!self.recent.no_projects), t!("Projects"), "Ctrl+B", suite, Do::Drawer(Drawer::Projects))),
            Some((tick(self.recent.by_name), t!("Tests of the tree by name"), "", suite, Do::ByName)),
            Some((tick(!self.recent.no_palette), t!("Operations"), "", suite, Do::Drawer(Drawer::Operations))),
            Some((tick(!self.recent.no_values), t!("Values panel"), "", suite, Do::Drawer(Drawer::Values))),
            Some((tick(!self.recent.phrases), t!("Steps in columns"), "", suite, Do::Phrases)),
            Some((tick(!self.recent.no_description && !self.recent.phrases), t!("Description of the steps"), "", suite && !self.recent.phrases, Do::Description)),
            None,
            Some((icon::LEFT, t!("Back"), "Ctrl+Alt+←", self.can_travel(true), Do::Back(true))),
            Some((icon::RIGHT, t!("Forward"), "Ctrl+Alt+→", self.can_travel(false), Do::Back(false))),
            Some(("", t!("Next tab"), "Ctrl+Tab", self.has_tab(), Do::NextTab)),
            None,
            Some((icon::UNFOLD, t!("Unfold all the steps"), "", test && !self.folded.is_empty(), Do::Unfold)),
            Some((icon::FOLD, t!("Fold all the steps"), "", test, Do::Fold)),
            None,
            Some(("", t!("Zoom in"), t!("Ctrl and +"), zoom < 2.5, Do::Zoom(zoom + 0.1))),
            Some(("", t!("Zoom out"), t!("Ctrl and -"), zoom > 0.6, Do::Zoom(zoom - 0.1))),
            Some(("", t!("Normal size"), "Ctrl+0", zoom != 1.0, Do::Zoom(1.0))),
        ];
        for item in list {
            match item {
                None => {
                    ui.separator();
                }
                Some((symbol, name, keys, on, what)) => {
                    if entry(ui, symbol, name, keys, on) {
                        *done = Some(what);
                    }
                }
            }
        }
    }

    pub(super) fn runs_menu(&mut self, ui: &mut Ui, done: &mut Option<Do>) {
        let busy = self.busy();
        let scopes = self.scopes();
        if !scopes.iter().any(|s| matches!(s.0, Scope::Test(..))) {
            entry(ui, icon::PLAY, t!("The chosen test"), "F5", false);
        }
        for (scope, name, on) in scopes {
            let keys = match scope { Scope::Test(..) => "F5", Scope::Project(_) => "Ctrl+F5", Scope::Suite => "Ctrl+Alt+F5", _ => "" };
            if entry(ui, icon::PLAY, &name, keys, on && !busy) {
                *done = Some(Do::Run(scope, name));
            }
        }
        for (name, keys, only) in run_ui::PARTS {
            if entry(ui, "", t!(name), t!(keys), !busy && self.test.is_some() && self.step.is_some()) {
                *done = Some(Do::Part(only));
            }
        }
        ui.separator();
        if entry(ui, icon::STOP, t!("Stop"), t!("Shift+F5"), busy) {
            *done = Some(Do::Stop);
        }
        ui.menu_button((theme::symbol(icon::PAUSE, 13.0, look().dim), t!("Debug")), |ui| {
            let halted = self.halted().is_some();
            for (symbol, name, keys, on, what) in [
                (icon::PLAY, t!("Go on"), "F5", halted, Do::GoOn("go")), (icon::PAUSE, t!("Pause"), "", busy && !halted, Do::Pause),
                (icon::OVER, t!("Next step"), "F10", halted, Do::GoOn("over")),
                (icon::ENTER, if halted { t!("Next step, going into what it calls") } else { t!("Run step by step") }, "F11", halted || !busy, if halted { Do::GoOn("into") } else { Do::RunStopped }),
                (icon::LEAVE, t!("Until this test or routine ends¦menu"), t!("Shift+F11"), halted, Do::GoOn("out")), ("", t!("Up to the chosen step or line"), "F4", halted, Do::GoOnToHere),
                ("", t!("Set or remove a breakpoint"), "F9", self.step.is_some() || self.script.is_some(), Do::ToggleStop), ("", t!("Remove all the breakpoints"), "", self.has_stops(), Do::DropStops),
            ] {
                if entry(ui, symbol, name, keys, on) {
                    *done = Some(what);
                }
            }
        });
        ui.menu_button((theme::symbol(icon::CLOSE, 13.0, Color32::TRANSPARENT), t!("If a test fails")), |ui| {
            for (what, name) in run_ui::ON_ERROR {
                if entry(ui, if self.on_error() == what { icon::TICK } else { "" }, t!(name), "", true) {
                    *done = Some(Do::OnError(what));
                }
            }
        });
        ui.menu_button((theme::symbol(icon::CLOSE, 13.0, Color32::TRANSPARENT), t!("Keep pictures")), |ui| {
            for (when, name) in run_ui::PICTURES {
                if entry(ui, if self.pictures() == when { icon::TICK } else { "" }, t!(name), "", true) {
                    *done = Some(Do::Pictures(when));
                }
            }
        });
        if entry(ui, if self.running.physical { icon::TICK } else { "" }, t!("With the real mouse and keyboard"), "", true) {
            *done = Some(Do::RealInput);
        }
        if entry(ui, icon::SLIDERS, t!("More run settings…"), "", true) {
            *done = Some(Do::Options(options_ui::RUN));
        }
        ui.separator();
        if entry(ui, icon::REPORT, t!("See the last log"), "", !self.past.is_empty()) {
            *done = Some(Do::LastLog);
        }
        if entry(ui, "", t!("Open a log…"), "", self.session.suite.is_some()) {
            *done = Some(Do::ChooseLog);
        }
        if entry(ui, icon::PAGE, t!("Open the last report"), "", self.last_report().is_some()) {
            *done = Some(Do::Report);
        }
    }

    fn help_menu(&mut self, ui: &mut Ui, done: &mut Option<Do>) {
        if entry(ui, icon::KEYBOARD, t!("Keyboard shortcuts"), "F1", true) {
            *done = Some(Do::Help(Help::Keys));
        }
        if entry(ui, icon::PAGE, t!("User guide"), "", true) {
            *done = Some(Do::Guide);
        }
        if entry(ui, icon::LIST, t!("What is new"), "", true) {
            *done = Some(Do::News);
        }
        if entry(ui, icon::DOWNLOAD, t!("Check for updates"), "", true) {
            *done = Some(Do::Updates);
        }
        ui.separator();
        if entry(ui, icon::PAGE, t!("Licence"), "", true) {
            *done = Some(Do::Help(Help::License));
        }
        if entry(ui, icon::INFO, t!("About OpenGUITest Studio"), "", true) {
            *done = Some(Do::Help(Help::About));
        }
    }

    pub(super) fn menu_done(&mut self, ctx: &egui::Context, what: Do) {
        match what {
            Do::ChooseSuite => self.choose_suite(),
            Do::Everything => self.open_finder(),
            Do::Updates => self.look_for_updates(ctx),
            Do::NewSuite => self.ask_for_new_suite(),
            Do::Open(path) => self.request(Next::Open(path)),
            Do::Save => self.save = true,
            Do::Discard => self.ask_to_discard(),
            Do::CloseTab => self.close_current_tab(),
            Do::CloseSuite => self.request(Next::CloseSuite),
            Do::LastLog => {
                if let Some(f) = self.past.first().map(|p| p.folder.clone()) {
                    self.open_log(&f);
                }
            }
            Do::ChooseLog => self.ask_for_log(),
            Do::Leave => ctx.send_viewport_cmd(ViewportCommand::Close),
            Do::Undo if self.commit_all() => self.travel(true),
            Do::Redo if self.commit_all() => self.travel(false),
            Do::Undo | Do::Redo => {}
            Do::Cut | Do::Copy | Do::Paste => {
                // To the box where one was typing; without one, the steps take it.
                self.menus.then = Some((self.menus.typed, Some(match what {
                    Do::Cut => ViewportCommand::RequestCut,
                    Do::Copy => ViewportCommand::RequestCopy,
                    _ => ViewportCommand::RequestPaste,
                })));
                ctx.request_repaint();
            }
            Do::Step(a) => {
                if self.ready_to(&a) {
                    self.run(ctx, a);
                }
            }
            Do::Find(name) => {
                self.log_details();
                self.menus.then = Some((Some((find_box(name), None)), None));
                ctx.request_repaint();
            }
            Do::ReplaceAll => self.open_replace(ctx),
            Do::SearchAll => {
                self.show_low(low_ui::Low::Search);
                self.menus.then = Some((Some((find_box("suite"), None)), None));
                ctx.request_repaint();
            }
            Do::NextHit(by) => self.next_found(by),
            Do::Part(only) => self.run_part_or_say(only),
            Do::ShowHealth => self.toggle_health(),
            Do::Unfold => self.folded.clear(),
            Do::Fold => {
                if let Some((f, _)) = self.test.clone() {
                    self.fold_all(&f);
                }
            }
            Do::Back(back) => self.go_back(back),
            Do::NextTab => self.next_tab(1),
            Do::ShowRun => self.press_low(low_ui::Low::Run),
            Do::ShowInspector => self.choose(Chosen::Live),
            Do::Zoom(z) => ctx.set_zoom_factor(z),
            Do::Run(scope, name) => self.start_run(scope, name),
            Do::Stop => self.stop_run(),
            Do::Pause => self.pause_run(),
            Do::GoOn(how) => self.go_on(how),
            Do::GoOnToHere => self.go_on_to_here(),
            Do::RunStopped => self.run_stopped(),
            Do::ToggleStop => self.toggle_stop_here(),
            Do::DropStops => self.drop_stops(),
            Do::OnError(what) => self.choose_run_option("on_error", what),
            Do::Pictures(when) => self.choose_run_option("pictures", when),
            Do::Options(page) => self.open_options(page),
            Do::RealInput => {
                self.running.physical = !self.running.physical;
                let text = t!("During the run the computer cannot be touched: moving the mouse, or the Pause key, stops it");
                self.message = self.running.physical.then(|| (true, text.into()));
            }
            Do::Drawer(which) => self.toggle_drawer(which),
            Do::Phrases => {
                self.recent.phrases = !self.recent.phrases;
                self.recent.save();
            }
            Do::ByName => {
                self.recent.by_name = !self.recent.by_name;
                self.recent.save();
            }
            Do::Description => {
                self.recent.no_description = !self.recent.no_description;
                self.recent.save();
            }
            Do::Light(on) => {
                self.recent.light = on;
                self.recent.save();
            }
            Do::Report => {
                if let Some(r) = self.last_report() {
                    run_ui::open_outside(&r);
                }
            }
            Do::Help(h) => self.menus.help = Some(h),
            Do::Guide => self.open_guide(0),
            Do::News => self.open_guide(openguitest_studio::guide::CHANGES),
        }
    }

    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        let Some(help) = self.menus.help else { return };
        if help == Help::Updates {
            return self.updates_window(ctx);
        }
        if help == Help::About {
            return self.about_window(ctx);
        }
        let mut close = false;
        let head = match help {
            Help::Keys => dialog_ui::Head { icon: icon::KEYBOARD, shade: look().accent, title: t!("Keyboard shortcuts"), about: "" },
            _ => dialog_ui::Head { icon: icon::PAGE, shade: look().accent, title: t!("Licence"), about: t!("GNU General Public License, version 3") },
        };
        let (_, leave) = dialog_ui::dialog(ctx, "help", match help { Help::Keys => 900.0, _ => 610.0 }, head, |ui| {
            match help {
            Help::Keys => {
                ScrollArea::vertical().max_height(ui.ctx().content_rect().height() - 220.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.columns(2, |columns| {
                        for (i, (group, keys)) in KEYS.iter().enumerate() {
                            // The two longest ones, one on each side.
                            let ui = &mut columns[usize::from(i >= 2 && i != 3)];
                            ui.label(RichText::new(t!(group)).color(look().accent));
                            egui::Grid::new(group).num_columns(2).min_col_width(118.0).spacing([10.0, 4.0]).show(ui, |ui| {
                                for (key, what) in *keys {
                                    ui.label(RichText::new(t!(key)).small().color(look().dim));
                                    ui.label(t!(what));
                                    ui.end_row();
                                }
                            });
                            ui.add_space(10.0);
                        }
                    });
                });
            }
            _ => {
                Frame::new().fill(look().field).corner_radius(6.0).stroke(egui::Stroke::new(1.0, look().line)).inner_margin(Margin::same(12)).show(ui, |ui| {
                    ScrollArea::vertical().max_height(ui.ctx().content_rect().height() - 260.0).auto_shrink([false, true]).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(LICENSE).monospace()).selectable(true));
                    });
                });
            }
            }
            dialog_ui::foot(ui, |_| {}, |ui| close = ui.add(dialog_ui::main(t!("Close¦button"))).clicked());
        });
        if close || leave {
            self.menus.help = None;
        }
    }

    fn about_window(&mut self, ctx: &egui::Context) {
        let logo = self.menus.logo.get_or_insert_with(|| {
            let i = eframe::icon_data::from_png_bytes(include_bytes!("../icon.png")).unwrap_or_default();
            ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba), egui::TextureOptions::LINEAR)
        });
        let logo = egui::load::SizedTexture::new(logo.id(), egui::vec2(96.0, 96.0));
        let folder = self.session.settings.runner_folder();
        let runner = folder.join("OpenGUITestRunner.exe").is_file();
        let (mut close, mut license) = (false, false);
        let (_, leave) = dialog_ui::bare(ctx, "about", 460.0, |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.image(logo);
                ui.add_space(6.0);
                ui.label(RichText::new("OpenGUITest Studio").font(FontId::new(28.0, theme::bold())).color(look().strong));
                ui.add(egui::Label::new(RichText::new(tf!("Version {}", env!("OPENGUITEST_VERSION"))).color(look().dim)).selectable(true));
                ui.add_space(8.0);
                ui.label(t!("Opens, edits and records TestComplete suites, without TestComplete."));
            });
            ui.add_space(16.0);
            Frame::new().fill(look().field).corner_radius(8.0).stroke(egui::Stroke::new(1.0, look().line)).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::Grid::new("about").num_columns(2).min_col_width(72.0).spacing([14.0, 9.0]).show(ui, |ui| {
                    let name = |ui: &mut Ui, text: &str| { ui.label(RichText::new(text).color(look().dim)); };
                    name(ui, "Web");
                    if ui.link(PAGE).on_hover_text(t!("Open in the browser")).clicked() {
                        run_ui::open_outside(Path::new(&format!("https://{PAGE}")));
                    }
                    ui.end_row();
                    name(ui, t!("Updates"));
                    self.update_row(ui);
                    ui.end_row();
                    name(ui, t!("Licence"));
                    license = ui.link(t!("GNU GPL, version 3")).on_hover_text(t!("Read it")).clicked();
                    ui.end_row();
                    let libraries = folder.join("docs").join("THIRD-PARTY.txt");
                    if libraries.is_file() {
                        name(ui, t!("Libraries"));
                        if ui.link(t!("Their licences")).on_hover_text(t!("Those of others that go inside the programs")).clicked() {
                            run_ui::open_outside(&libraries);
                        }
                        ui.end_row();
                    }
                    name(ui, t!("Runner"));
                    // It is what is looked at when nothing runs.
                    if runner {
                        let place = folder.display().to_string();
                        let link = egui::Label::new(RichText::new(&place).color(look().accent)).truncate().selectable(false).sense(egui::Sense::click());
                        if ui.add(link).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tf!("See OpenGUITestRunner.exe in its folder\n{place}"; place = place)).clicked() {
                            run_ui::show_in_folder(&folder.join("OpenGUITestRunner.exe"));
                        }
                    } else {
                        ui.add(egui::Label::new(RichText::new(tf!("It is not in {}", folder.display())).color(look().bad)).wrap());
                    }
                    ui.end_row();
                });
            });
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Label::new(RichText::new(t!("Personal project, not related to SmartBear Software. TestComplete is a trademark of SmartBear Software.")).small().color(look().dim)).wrap());
            });
            dialog_ui::foot(ui, |_| {}, |ui| close = ui.add(dialog_ui::main(t!("Close¦button"))).clicked());
        });
        if license {
            self.menus.help = Some(Help::License);
        } else if close || leave {
            self.menus.help = None;
        }
    }
}
