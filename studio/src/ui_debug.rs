//! Stopping a run between two steps, or two lines of a script: where it stops, how it goes on, and what there is meanwhile.

use super::*;
use openguitest_studio::runner::{Halt, Here};

/// Where a run stops: a step of a test, or a line of a script, from 0.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum At {
    Step(Vec<usize>),
    Line(usize),
}

/// With what it says, to find it again when something else in its file changes.
struct Stop {
    file: PathBuf,
    at: At,
    text: String,
}

#[derive(Default)]
pub(super) struct Debugging {
    stops: Vec<Stop>,
    /// Version of the session in which they were in their place.
    version: u64,
    /// The pause that has been shown.
    seen: Option<Vec<Here>>,
    ask: String,
    watched: Vec<String>,
    /// Value that is being changed: where it is, its name and what has been typed.
    editing: Option<(String, String, String)>,
}

/// What a step says, as it is seen.
fn said(step: &Step) -> String {
    describe::plain(&describe::step(step))
}

/// All the steps in their order.
fn all_steps(steps: &[Step], at: &[usize], out: &mut Vec<(Vec<usize>, String)>) {
    for (i, s) in steps.iter().enumerate() {
        let path = [at, &[i]].concat();
        out.push((path.clone(), said(s)));
        all_steps(&s.children, &path, out);
    }
}

fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\t', "\\t").replace("\r\n", "\\n").replace('\n', "\\n")
}

impl Studio {
    /// How the run that was begun here is stopped, if it is.
    pub(super) fn halted(&self) -> Option<&Halt> {
        self.running.status.as_ref().filter(|_| self.busy()).and_then(|s| s.paused.as_ref())
    }

    fn text_at(&self, file: &Path, at: &At) -> Option<String> {
        match at {
            At::Step(path) => self.session.test_now(file)?.step(path).map(said),
            At::Line(n) => self.session.script_text(file)?.lines().nth(*n).map(|l| l.trim().to_string()),
        }
    }

    /// The step or the line that is chosen.
    fn place_now(&self) -> Option<(PathBuf, At)> {
        if let Some(v) = &self.script {
            return Some((v.file.clone(), At::Line(v.text.get(..v.cursor)?.matches('\n').count())));
        }
        Some((self.test.as_ref()?.0.clone(), At::Step(self.step.clone()?)))
    }

    pub(super) fn toggle_stop(&mut self, file: &Path, at: At) {
        self.settle_stops();
        let id = file_id(file);
        if let Some(i) = self.debugging.stops.iter().position(|s| s.file == id && s.at == at) {
            self.debugging.stops.remove(i);
        } else if let Some(text) = self.text_at(file, &at) {
            self.debugging.stops.push(Stop { file: id, at, text });
        }
        self.tell_stops();
    }

    pub(super) fn toggle_stop_here(&mut self) {
        match self.place_now() {
            Some((file, at)) => self.toggle_stop(&file, at),
            None => self.message = Some((false, t!("Choose a step or a line of a script first").into())),
        }
    }

    pub(super) fn drop_stops(&mut self) {
        self.debugging.stops.clear();
        self.tell_stops();
    }

    pub(super) fn has_stops(&self) -> bool {
        !self.debugging.stops.is_empty()
    }

    /// Those of a file, to be painted.
    pub(super) fn stops_of(&self, file: &Path) -> Vec<At> {
        let id = file_id(file);
        self.debugging.stops.iter().filter(|s| s.file == id).map(|s| s.at.clone()).collect()
    }

    /// Where the run is in a file, and whether it is the last thing that it was doing or only called it.
    pub(super) fn halted_in(&self, file: &Path) -> Option<(At, bool)> {
        let name = name_of(file);
        let stack = &self.halted()?.stack;
        let last = stack.len().checked_sub(1)?;
        let script = openguitest_studio::languages::is_script(file);
        stack.iter().enumerate().rev().find_map(|(i, h)| match h {
            Here::Step(test, path) if !script && test.eq_ignore_ascii_case(&name) => Some((At::Step(path.clone()), i == last)),
            Here::Line(routine, line) if script && routine.split('.').next().is_some_and(|u| u.eq_ignore_ascii_case(&name)) => Some((At::Line(line.saturating_sub(1) as usize), i == last)),
            _ => None,
        })
    }

    /// Something may have been added or taken away before them.
    pub(super) fn settle_stops(&mut self) {
        if self.debugging.version == self.session.version {
            return;
        }
        self.debugging.version = self.session.version;
        let mut stops = std::mem::take(&mut self.debugging.stops);
        let before: Vec<(PathBuf, At)> = stops.iter().map(|s| (s.file.clone(), s.at.clone())).collect();
        stops.retain_mut(|s| {
            let now = self.text_at(&s.file, &s.at);
            if now.as_ref() == Some(&s.text) {
                return true;
            }
            // The nearest one that says the same.
            let moved = match &s.at {
                At::Step(path) => self.session.test_now(&s.file).and_then(|t| {
                    let mut all = Vec::new();
                    all_steps(&t.steps, &[], &mut all);
                    let old = all.iter().position(|x| x.0 >= *path).unwrap_or(all.len());
                    all.iter().enumerate().filter(|(_, x)| x.1 == s.text).min_by_key(|(i, _)| i.abs_diff(old)).map(|(_, x)| At::Step(x.0.clone()))
                }),
                At::Line(n) => self.session.script_text(&s.file).and_then(|t| t.lines().enumerate().filter(|(_, l)| l.trim() == s.text).min_by_key(|(i, _)| i.abs_diff(*n)).map(|(i, _)| At::Line(i))),
            };
            match (moved, now) {
                (Some(at), _) => s.at = at,
                // It is the same one, with something else in it.
                (None, Some(text)) => s.text = text,
                (None, None) => return false,
            }
            true
        });
        let changed = before.len() != stops.len() || before.iter().zip(&stops).any(|(b, s)| b.1 != s.at);
        self.debugging.stops = stops;
        if changed {
            self.tell_stops();
        }
    }

    fn told_place(file: &Path, at: &At) -> String {
        match at {
            At::Step(path) => format!("step|{}|{}", name_of(file), path.iter().map(usize::to_string).collect::<Vec<_>>().join("/")),
            At::Line(n) => format!("line|{}|{}", name_of(file), n + 1),
        }
    }

    /// What the runner is told before it begins: it waits for it.
    pub(super) fn stops_told(&self) -> String {
        std::iter::once("breaks".to_string()).chain(self.debugging.stops.iter().map(|s| Self::told_place(&s.file, &s.at))).collect::<Vec<_>>().join("\t")
    }

    fn watched_told(&self) -> String {
        std::iter::once("watch".to_string()).chain(self.debugging.watched.iter().map(|w| escaped(w))).collect::<Vec<_>>().join("\t")
    }

    fn tell_stops(&mut self) {
        let told = self.stops_told();
        self.tell_run(&told);
    }

    /// Goes on, in one of the ways of the runner: `go`, `over`, `into`, `out` or `to` with a place.
    pub(super) fn go_on(&mut self, how: &str) {
        if self.halted().is_none() {
            return;
        }
        self.debugging.editing = None;
        self.tell_run(how);
        // Until it says where it stops next.
        if let Some(s) = &mut self.running.status {
            s.paused = None;
        }
    }

    pub(super) fn go_on_to_here(&mut self) {
        if let Some((file, at)) = self.place_now() {
            self.go_on(&format!("to\t{}", Self::told_place(&file, &at)));
        }
    }

    /// Runs what the button of the bar says, stopping at its first step.
    pub(super) fn run_stopped(&mut self) {
        self.running.stopped = true;
        self.run_target();
        self.running.stopped = false;
    }

    /// The same, for the captures.
    pub fn run_step_by_step(&mut self) {
        self.run_stopped();
    }

    /// Goes to where it has stopped, once for each time.
    pub(super) fn follow_halt(&mut self) {
        self.settle_stops();
        let now = self.halted().map(|h| h.stack.clone());
        if now == self.debugging.seen {
            return;
        }
        let was = std::mem::replace(&mut self.debugging.seen, now.clone());
        let Some(stack) = now else { return };
        if was.is_none() && !self.debugging.watched.is_empty() {
            let told = self.watched_told();
            self.tell_run(&told);
        }
        self.running.shown = true;
        self.show_here(stack.len().saturating_sub(1));
    }

    /// Shows one of the places of the stack of a pause.
    fn show_here(&mut self, i: usize) {
        let Some(status) = &self.running.status else { return };
        let Some(here) = status.paused.as_ref().and_then(|p| p.stack.get(i)).cloned() else { return };
        // `Suite · Project`.
        let project = status.suite.rsplit(" · ").next().unwrap_or("").to_string();
        let found = self.session.suite.as_ref().and_then(|s| {
            let p = s.projects.iter().position(|p| p.name == project)?;
            Some((p, match &here {
                Here::Step(test, _) => Chosen::Keyword(p, s.projects[p].keywords.iter().position(|k| k.name.eq_ignore_ascii_case(test))?),
                Here::Line(routine, _) => {
                    let unit = routine.split('.').next().unwrap_or("");
                    Chosen::Part(p, ListKind::Scripts, s.projects[p].scripts.iter().position(|s| s.name.eq_ignore_ascii_case(unit))?)
                }
            }))
        });
        let Some((_, chosen)) = found else { return };
        match here {
            Here::Step(_, path) => {
                let same = |t: &Chosen| *t == chosen && self.test.is_some() && self.script.is_none() && self.side == declared_ui::Side::Steps;
                if !self.chosen.as_ref().is_some_and(same) {
                    self.choose(chosen);
                }
                self.folded.retain(|f| !path.starts_with(f) || f.len() == path.len());
                self.search.clear();
                (self.step, self.anchor, self.follow) = (Some(path), None, true);
            }
            Here::Line(_, line) => {
                if self.chosen.as_ref() != Some(&chosen) || self.script.is_none() {
                    self.choose(chosen);
                }
                if let Some(v) = &mut self.script {
                    let at = v.text.split_inclusive('\n').take(line.saturating_sub(1) as usize).map(str::len).sum();
                    v.show_place(at);
                }
            }
        }
    }

    /// The buttons to go on, instead of the one to run.
    pub(super) fn go_on_buttons(&mut self, ui: &mut Ui) {
        let mut how = None;
        if theme::tool(ui, icon::PLAY, t!("Go on"), "F5", true) {
            how = Some("go");
        }
        if theme::tool(ui, icon::OVER, t!("Next step, without going into what it calls"), "F10", true) {
            how = Some("over");
        }
        if theme::tool(ui, icon::ENTER, t!("Next step, going into the test or routine that it calls"), "F11", true) {
            how = Some("into");
        }
        if theme::tool(ui, icon::LEAVE, t!("Until this test or routine ends"), t!("Shift+F11"), true) {
            how = Some("out");
        }
        if let Some(h) = how {
            self.go_on(h);
        }
    }

    /// What was being done, the last one first. Each one leads to its place.
    pub(super) fn halt_stack(&mut self, ui: &mut Ui) {
        let Some(stack) = self.halted().map(|h| h.stack.clone()) else { return };
        ui.label(RichText::new(t!("Call stack")).small().color(look().dim));
        let mut go = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt("halt stack").auto_shrink(false).show(ui, |ui| {
            for (i, h) in stack.iter().enumerate().rev() {
                let mut line = Line::default();
                let symbol = match h {
                    Here::Step(test, path) => {
                        line.plain(test, look().text).small(&tf!("   step {}", self.number_of(test, path)), look().faint);
                        icon::TEST
                    }
                    Here::Line(routine, n) => {
                        line.plain(routine, look().text).small(&tf!("   line {n}"; n = n), look().faint);
                        icon::CODE
                    }
                };
                let last = i + 1 == stack.len();
                if theme::row(ui, Row { selected: last, ..Row::flat(symbol, if last { look().warn } else { look().dim }, line) }).response.clicked() {
                    go = Some(i);
                }
            }
        });
        if let Some(i) = go {
            self.show_here(i);
        }
    }

    /// Number of a step, as it is seen in its test.
    fn number_of(&self, test: &str, path: &[usize]) -> String {
        let project = self.running.status.as_ref().map(|s| s.suite.rsplit(" · ").next().unwrap_or("").to_string()).unwrap_or_default();
        let file = self.session.suite.as_ref().and_then(|s| s.projects.iter().find(|p| p.name == project)?.keywords.iter().find(|k| k.name.eq_ignore_ascii_case(test)).map(|k| k.path.clone()));
        let number = file.and_then(|f| self.session.test_now(&f)).and_then(|t| {
            let mut all = Vec::new();
            all_steps(&t.steps, &[], &mut all);
            all.iter().position(|x| x.0 == path)
        });
        number.map_or("?".into(), |n| (n + 1).to_string())
    }

    /// Variables and parameters: name, value and type. A value is changed by clicking on it.
    pub(super) fn halt_values(&mut self, ui: &mut Ui) {
        let Some(h) = self.halted().cloned() else { return };
        let (mut set, mut asked, mut unwatch) = (None, None, None);
        let room = ui.available_height() - 58.0;
        ui.allocate_ui(egui::vec2(ui.available_width(), room.max(40.0)), |ui| {
            ScrollArea::vertical().id_salt("halt values").auto_shrink(false).show(ui, |ui| {
                let wide = ui.available_width();
                ui.spacing_mut().interact_size.y = 18.0;
                egui::Grid::new("halt values").num_columns(3).striped(true).min_col_width(60.0).spacing([10.0, 3.0]).show(ui, |ui| {
                    for title in [t!("Name"), t!("Value"), t!("Type¦kind")] {
                        ui.label(RichText::new(title).small().color(look().dim));
                    }
                    ui.end_row();
                    let mut group = "";
                    for v in &h.values {
                        if ["project", "suite"].contains(&v.scope.as_str()) && group != v.scope {
                            ui.label(RichText::new(if v.scope == "suite" { t!("Of the suite") } else { t!("Of the project") }).small().color(look().dim));
                            ui.end_row();
                        }
                        group = &v.scope;
                        ui.horizontal(|ui| {
                            ui.set_width(wide * 0.3);
                            if v.scope == "watch" && ui.add(Button::new(theme::symbol(icon::CLOSE, 9.0, look().faint)).frame(false)).on_hover_text(t!("Stop watching it")).clicked() {
                                unwatch = Some(v.name.clone());
                            }
                            ui.add(egui::Label::new(RichText::new(&v.name).color(if v.scope == "watch" { look().accent } else { look().text })).truncate());
                        });
                        let own = self.debugging.editing.as_ref().is_some_and(|e| e.0 == v.scope && e.1 == v.name);
                        if own {
                            let text = &mut self.debugging.editing.as_mut().unwrap().2;
                            let r = ui.add(TextEdit::singleline(text).id(find_box("halt value")).desired_width(wide * 0.5));
                            if r.lost_focus() {
                                let (_, name, text) = self.debugging.editing.take().unwrap();
                                if ui.input(|i| i.key_pressed(Key::Enter)) {
                                    set = Some(format!("set\t{}\t{name}\t{}", v.scope, escaped(&text)));
                                }
                            }
                        } else {
                            let shade = if v.kind == "error" { look().bad } else { look().value };
                            let can = ["parameter", "variable", "project", "suite", "local"].contains(&v.scope.as_str()) && !["object", "list", "date"].contains(&v.kind.as_str());
                            ui.scope(|ui| {
                                ui.set_width(wide * 0.5);
                                let text = v.value.replace(['\r', '\n'], " ");
                                let r = ui.add(egui::Label::new(RichText::new(if text.is_empty() { "—" } else { &text }).color(shade)).truncate().sense(if can { egui::Sense::click() } else { egui::Sense::hover() }));
                                let r = r.on_hover_text(if can { tf!("{}\nClick to change it", v.value) } else { v.value.clone() });
                                if r.clicked() {
                                    self.debugging.editing = Some((v.scope.clone(), v.name.clone(), v.value.clone()));
                                    ui.memory_mut(|m| m.request_focus(find_box("halt value")));
                                }
                            });
                        }
                        ui.label(RichText::new(t!(&v.kind)).small().color(look().dim));
                        ui.end_row();
                    }
                });
            });
        });
        ui.horizontal(|ui| {
            let r = ui.add(TextEdit::singleline(&mut self.debugging.ask).id(find_box("evaluate")).hint_text(t!("Evaluate an expression or run code · Ctrl+F12")).desired_width((ui.available_width() - 160.0).max(100.0)));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let some = !self.debugging.ask.trim().is_empty();
            if (ui.add_enabled(some, Button::new(t!("Evaluate"))).clicked() || enter) && some {
                asked = Some(format!("eval\t{}", escaped(self.debugging.ask.trim())));
            }
            if ui.add_enabled(some, Button::new(t!("Watch"))).on_hover_text(t!("See its value at each stop")).clicked() {
                let one = self.debugging.ask.trim().to_string();
                if !self.debugging.watched.contains(&one) {
                    self.debugging.watched.push(one);
                }
                self.debugging.ask.clear();
                asked = Some(self.watched_told());
            }
        });
        if let Some((what, answer, bad)) = &h.answer {
            let mut line = Line::default();
            line.small(&format!("{what}  →  "), look().dim).plain(if answer.is_empty() { t!("done") } else { answer }, if *bad { look().bad } else { look().value });
            ui.add(egui::Label::new(line.0).truncate()).on_hover_text(answer);
        }
        if let Some(w) = unwatch {
            self.debugging.watched.retain(|x| *x != w);
            asked = Some(self.watched_told());
        }
        for told in [set, asked].into_iter().flatten() {
            self.tell_run(&told);
        }
    }

    /// The keys of a pause. Says whether there was one.
    pub(super) fn halt_keys(&mut self, ctx: &egui::Context, pressed: &impl Fn(Modifiers, Key) -> bool) {
        if pressed(Modifiers::NONE, Key::F9) {
            self.toggle_stop_here();
        }
        if self.halted().is_none() {
            if !self.busy() && pressed(Modifiers::NONE, Key::F11) {
                self.run_stopped();
            }
            return;
        }
        if pressed(Modifiers::CTRL, Key::F12) {
            ctx.memory_mut(|m| m.request_focus(find_box("evaluate")));
        }
        // The ones with Shift first: the others would take them.
        if pressed(Modifiers::SHIFT, Key::F11) {
            self.go_on("out");
        } else if pressed(Modifiers::NONE, Key::F11) {
            self.go_on("into");
        } else if pressed(Modifiers::NONE, Key::F10) {
            self.go_on("over");
        } else if pressed(Modifiers::NONE, Key::F4) {
            self.go_on_to_here();
        } else if !ctx.input(|i| i.modifiers.shift) && pressed(Modifiers::NONE, Key::F5) {
            self.go_on("go");
        }
    }
}
