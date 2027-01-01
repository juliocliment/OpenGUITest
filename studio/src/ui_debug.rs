//! Stopping a run between two steps, or two lines of a script: where it stops, how it goes on, and what there is meanwhile.

use super::*;
use openguitest_studio::runner::{Halt, Here, Shown};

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
    /// What has to be true for it to stop; empty, always.
    when: String,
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
    /// How it was when it went on, and what the log had: what is new is known with that.
    before: Option<(Halt, Vec<String>)>,
    /// When it went on: until it stops again, that is usually at once, the panel stays as it was.
    left: Option<std::time::Instant>,
    /// It has just stopped: the window has to come to the front.
    pub(super) comes: bool,
}

/// The lines of the log that were not there. It only keeps the last ones, so the first ones of before may have gone.
fn new_lines<'a>(before: &[String], now: &'a [String]) -> &'a [String] {
    let same = (0..=before.len()).find(|i| now.starts_with(&before[*i..])).map_or(0, |i| before.len() - i);
    &now[same..]
}

/// Whether a text names something, as a whole word.
fn names(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_lowercase(), name.to_lowercase());
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    !name.is_empty() && text.match_indices(&name).any(|(i, _)| !part(text[..i].chars().next_back()) && !part(text[i + name.len()..].chars().next()))
}

/// What a value was before the last step, when it has changed. Those of a test are only compared inside of the same one.
fn was<'a>(before: &'a Halt, now: &Halt, v: &Shown) -> Option<&'a str> {
    let of = |h: &Halt| h.stack.last().map(|h| match h { Here::Step(t, _) => t.to_lowercase(), Here::Line(r, _) => r.to_lowercase() });
    if !["project", "suite", "watch"].contains(&v.scope.as_str()) && of(before) != of(now) {
        return None;
    }
    before.values.iter().find(|b| b.scope == v.scope && b.name == v.name).filter(|b| b.value != v.value).map(|b| b.value.as_str())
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

    /// The pause that the panel shows: that of now or, for a moment, the one that has just ended.
    pub(super) fn halt_shown(&self) -> Option<Halt> {
        let recent = || self.debugging.left.is_some_and(|l| l.elapsed().as_millis() < 700) && self.busy();
        self.halted().cloned().or_else(|| self.debugging.before.as_ref().filter(|_| recent()).map(|b| b.0.clone()))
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
            self.debugging.stops.push(Stop { file: id, at, text, when: String::new() });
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
        std::iter::once("breaks".to_string()).chain(self.debugging.stops.iter().map(|s| Self::told_place(&s.file, &s.at) + &if s.when.trim().is_empty() { String::new() } else { format!("|{}", escaped(s.when.trim())) })).collect::<Vec<_>>().join("\t")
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
        self.debugging.before = self.halted().cloned().zip(self.running.status.as_ref().map(|s| s.recent.clone()));
        self.debugging.left = Some(std::time::Instant::now());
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
        if !self.busy() {
            (self.debugging.before, self.debugging.left) = (None, None);
        }
        let was = std::mem::replace(&mut self.debugging.seen, now.clone());
        let Some(stack) = now else { return };
        if was.is_none() && !self.debugging.watched.is_empty() {
            let told = self.watched_told();
            self.tell_run(&told);
        }
        self.debugging.comes = !self.recent.no_front;
        if !self.lows.typing {
            self.show_low(low_ui::Low::Run);
        }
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
        self.show_at(chosen, match here { Here::Step(_, path) => At::Step(path), Here::Line(_, line) => At::Line(line.saturating_sub(1) as usize) });
    }

    /// A step of a test, or a line of a script.
    fn show_at(&mut self, chosen: Chosen, at: At) {
        match at {
            At::Step(path) => {
                self.side = declared_ui::Side::Steps;
                let same = |t: &Chosen| *t == chosen && self.test.is_some() && self.script.is_none() && self.side == declared_ui::Side::Steps;
                if !self.chosen.as_ref().is_some_and(same) {
                    self.choose(chosen);
                }
                self.folded.retain(|f| !path.starts_with(f) || f.len() == path.len());
                self.search.clear();
                (self.step, self.anchor, self.follow) = (Some(path), None, true);
            }
            At::Line(line) => {
                if self.chosen.as_ref() != Some(&chosen) || self.script.is_none() {
                    self.choose(chosen);
                }
                if let Some(v) = &mut self.script {
                    let at = v.text.split_inclusive('\n').take(line).map(str::len).sum();
                    v.show_place(at);
                }
            }
        }
    }

    /// All the places where a run stops: each one leads to its own, and may have a condition.
    pub(super) fn stops_panel(&mut self, ui: &mut Ui) {
        self.settle_stops();
        let n = self.debugging.stops.len();
        ui.horizontal(|ui| {
            ui.label(RichText::new(if n == 0 { t!("There are no breakpoints").to_string() } else { plan_ui::count(n, t!("breakpoint"), t!("breakpoints")) }).color(look().strong));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::tool(ui, icon::CLOSE, t!("Close¦button"), "", true) {
                    self.close_low();
                }
                if ui.add_enabled(n > 0, theme::button(icon::DELETE, t!("Remove all"))).clicked() {
                    self.drop_stops();
                }
            });
        });
        ui.add_space(4.0);
        if n == 0 {
            ui.label(RichText::new(t!("F9, or a click on the number of a step or of a line, puts one there: the run stops before doing it")).color(look().dim));
            return;
        }
        let names: Vec<(String, String)> = self.debugging.stops.iter().map(|s| (self.name_of_stop(s), s.text.clone())).collect();
        let (mut go, mut remove, mut changed) = (None, None, false);
        ScrollArea::vertical().id_salt("stops").auto_shrink(false).show(ui, |ui| {
            for (i, (stop, (name, text))) in self.debugging.stops.iter_mut().zip(&names).enumerate() {
                ui.push_id(i, |ui| ui.horizontal(|ui| {
                    if theme::small_tool(ui, icon::CLOSE, &tf!("Remove the breakpoint of {name}"; name = name), true) {
                        remove = Some(i);
                    }
                    let (width, height) = (ui.available_width(), ui.spacing().interact_size.y);
                    let first = ui.allocate_ui_with_layout(egui::vec2(width * 0.24, height), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(width * 0.24);
                        ui.add(egui::Label::new(RichText::new(name).color(look().accent)).truncate().sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand)
                    }).inner;
                    if first.on_hover_text(t!("Go there")).clicked() {
                        go = Some(i);
                    }
                    ui.allocate_ui_with_layout(egui::vec2(width * 0.4, height), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(width * 0.4);
                        ui.add(egui::Label::new(RichText::new(text).color(look().text)).truncate()).on_hover_text(text);
                    });
                    let box_ = TextEdit::singleline(&mut stop.when).hint_text(t!("Only if… for example, i = 50")).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY);
                    changed |= ui.add(box_).on_hover_text(t!("What is written is calculated there each time, and it stops when it is true. If it cannot be calculated it also stops, and says why")).lost_focus();
                }));
            }
        });
        if changed {
            self.tell_stops();
        }
        if let Some(i) = remove {
            self.debugging.stops.remove(i);
            self.tell_stops();
        } else if let Some(i) = go {
            self.go_to_stop(i);
        }
    }

    pub(super) fn how_many_stops(&self) -> usize {
        self.debugging.stops.len()
    }

    /// `First · step 3`, or `Tools · line 8`.
    fn name_of_stop(&self, s: &Stop) -> String {
        // As it is in the lists: its file is only an identity.
        let name = self.projects().iter().flat_map(|p| p.keywords.iter().chain(&p.scripts)).find(|l| file_id(&l.path) == s.file).map_or_else(|| name_of(&s.file), |l| l.name.clone());
        match &s.at {
            At::Line(n) => tf!("{} · line {}", name, n + 1),
            At::Step(path) => {
                let mut all = Vec::new();
                if let Some(t) = self.session.test_now(&s.file) {
                    all_steps(&t.steps, &[], &mut all);
                }
                tf!("{} · step {}", name, all.iter().position(|x| x.0 == *path).map_or(0, |i| i + 1))
            }
        }
    }

    fn go_to_stop(&mut self, i: usize) {
        let Some((file, at)) = self.debugging.stops.get(i).map(|s| (s.file.clone(), s.at.clone())) else { return };
        let found = self.projects().iter().enumerate().find_map(|(p, x)| {
            let of = |list: &[suite::Listed]| list.iter().position(|l| file_id(&l.path) == file);
            of(&x.keywords).map(|i| Chosen::Keyword(p, i)).or_else(|| of(&x.scripts).map(|i| Chosen::Part(p, ListKind::Scripts, i)))
        });
        if let Some(chosen) = found {
            self.show_at(chosen, at);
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
    fn halt_stack(&mut self, ui: &mut Ui, h: &Halt) {
        let stack = &h.stack;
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

    /// The file of one of the places of the stack.
    fn file_of(&self, here: &Here) -> Option<PathBuf> {
        let name = self.running.status.as_ref()?.suite.rsplit(" · ").next()?;
        let project = self.projects().iter().find(|p| p.name == name)?;
        let (list, name) = match here {
            Here::Step(test, _) => (&project.keywords, test.as_str()),
            Here::Line(routine, _) => (&project.scripts, routine.split('.').next()?),
        };
        list.iter().find(|l| l.name.eq_ignore_ascii_case(name)).map(|l| l.path.clone())
    }

    /// Number of a step, as it is seen in its test.
    fn number_of(&self, test: &str, path: &[usize]) -> String {
        let number = self.file_of(&Here::Step(test.into(), path.into())).and_then(|f| self.session.test_now(&f)).and_then(|t| {
            let mut all = Vec::new();
            all_steps(&t.steps, &[], &mut all);
            all.iter().position(|x| x.0 == path)
        });
        number.map_or("?".into(), |n| (n + 1).to_string())
    }

    /// What it says there, and all that it has inside, to know what it uses.
    fn text_of(&self, here: &Here) -> Option<(String, String)> {
        let file = self.file_of(here)?;
        let (at, all) = match here {
            Here::Step(_, path) => {
                let values = self.session.test_now(&file)?.step(path)?.fields.iter().map(|f| f.value.as_str()).collect::<Vec<_>>().join("\n");
                (At::Step(path.clone()), values)
            }
            Here::Line(_, n) => (At::Line(n.saturating_sub(1) as usize), String::new()),
        };
        let text = self.text_at(&file, &at)?;
        Some((text.clone(), format!("{text}\n{all}")))
    }

    /// What it is going to do, how to go on and, when there is more than one, the calls that have led there.
    pub(super) fn halt_next(&mut self, ui: &mut Ui) {
        let Some(h) = self.halt_shown() else { return };
        let Some(last) = h.stack.last() else { return };
        let title = match last {
            Here::Step(test, path) => tf!("Now: step {}", self.number_of(test, path)),
            Here::Line(_, n) => tf!("Now: line {n}"; n = n),
        };
        ui.label(RichText::new(title).small().color(look().dim));
        let text = self.text_of(last).map_or(String::new(), |t| t.0);
        let font = if matches!(last, Here::Line(..)) { FontId::monospace(13.0) } else { FontId::new(14.0, theme::bold()) };
        let r = egui::Frame::new().fill(look().warn.gamma_multiply(0.14)).corner_radius(4.0).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Those of its own test, only by their name.
            let text = match last { Here::Step(test, _) => text.replace(&format!("KeywordTests.{test}.Variables."), "").replace(&format!("KeywordTests.{test}.Parameters."), ""), _ => text.clone() };
            let short: String = if text.chars().count() > 220 { text.chars().take(220).chain(['…']).collect() } else { text.clone() };
            ui.add(egui::Label::new(RichText::new(short).font(font).color(look().strong)).wrap());
        });
        r.response.on_hover_text(text);
        ui.add_space(4.0);
        let mut how = None;
        ui.add_enabled_ui(self.halted().is_some(), |ui| ui.horizontal_wrapped(|ui| {
            for (symbol, name, about, key, order) in [
                (icon::OVER, t!("Next"), t!("Next step, without going into what it calls"), "F10", "over"), (icon::ENTER, t!("Go in"), t!("Next step, going into the test or routine that it calls"), "F11", "into"),
                (icon::LEAVE, t!("Go out"), t!("Until this test or routine ends"), t!("Shift+F11"), "out"), (icon::PLAY, t!("Go on"), t!("Until the next breakpoint or the end"), "F5", "go"),
            ] {
                if ui.add(theme::button(symbol, name)).on_hover_text(format!("{about} · {key}")).clicked() {
                    how = Some(order);
                }
            }
        }));
        if let Some(order) = how {
            self.go_on(order);
        }
        if h.stack.len() > 1 {
            ui.add_space(6.0);
            self.halt_stack(ui, &h);
        }
    }

    /// What the log has since the last time that it stopped.
    pub(super) fn halt_done(&self, ui: &mut Ui) {
        let Some(s) = &self.running.status else { return };
        let before = self.debugging.before.as_ref();
        ui.label(RichText::new(if before.is_some() { t!("What the last step left in the log") } else { t!("What there is in the log") }).small().color(look().dim));
        let lines = before.map_or(&s.recent[..], |b| new_lines(&b.1, &s.recent));
        if lines.is_empty() {
            ui.label(RichText::new(t!("Nothing")).color(look().faint));
            return;
        }
        ScrollArea::vertical().id_salt("halt done").auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            lines.iter().for_each(|l| run_ui::log_line(ui, l, true));
        });
    }

    /// Variables and parameters: name, value and type. A value is changed by clicking on it.
    pub(super) fn halt_values(&mut self, ui: &mut Ui) {
        let Some(h) = self.halt_shown() else { return };
        let used = h.stack.last().and_then(|l| self.text_of(l)).map_or(String::new(), |t| t.1);
        let before = self.debugging.before.as_ref().map(|b| b.0.clone());
        // First what is watched, then what the step uses, what has changed and the rest, that keeps its order.
        let mut values: Vec<(u8, &Shown, Option<&str>)> = h.values.iter().filter_map(|v| {
            let was = before.as_ref().and_then(|b| was(b, &h, v));
            let uses = names(&used, &v.name);
            let rank = if v.scope == "watch" { 0 } else if uses { 1 } else if was.is_some() { 2 } else if v.scope == "last" && v.value.is_empty() { return None } else if v.scope == "project" { 4 } else if v.scope == "suite" { 5 } else { 3 };
            Some((rank, v, was))
        }).collect();
        values.sort_by_key(|v| v.0);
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
                    let mut group = None;
                    for (rank, v, was) in &values {
                        if group != Some(*rank) {
                            let title = [t!("Watched"), t!("Used by this step"), t!("Changed by the last step"), t!("Of the test"), t!("Of the project"), t!("Of the suite")][usize::from(*rank)];
                            ui.label(RichText::new(title).small().strong().color(if *rank < 3 { look().accent } else { look().dim }));
                            ui.end_row();
                        }
                        group = Some(*rank);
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
                            let shade = if v.kind == "error" { look().bad } else if was.is_some() { look().warn } else { look().value };
                            let can = ["parameter", "variable", "project", "suite", "local"].contains(&v.scope.as_str()) && !["object", "list", "date"].contains(&v.kind.as_str());
                            ui.scope(|ui| {
                                ui.set_width(wide * 0.5);
                                let flat = |t: &str| if t.is_empty() { "—".to_string() } else { t.replace(['\r', '\n'], " ") };
                                let mut line = Line::default();
                                if was.is_some() { line.strong(&flat(&v.value), shade) } else { line.plain(&flat(&v.value), shade) };
                                if let Some(old) = was {
                                    line.small(&tf!("   before: {}", flat(old)), look().dim);
                                }
                                let r = ui.add(egui::Label::new(line.0).truncate().sense(if can { egui::Sense::click() } else { egui::Sense::hover() }));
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
            // With Shift, F10 is the menu of Windows.
            let alone = ctx.input(|i| !i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::F10 | Key::F11, modifiers, .. } if modifiers.shift || modifiers.alt)));
            if !self.busy() && alone && (pressed(Modifiers::NONE, Key::F11) || pressed(Modifiers::NONE, Key::F10)) {
                self.run_stopped();
            }
            return;
        }
        if pressed(Modifiers::CTRL, Key::F12) {
            self.show_low(low_ui::Low::Run);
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
        } else if !ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::F5, modifiers, .. } if modifiers.shift))) && pressed(Modifiers::NONE, Key::F5) {
            self.go_on("go");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_last_step_did_is_known() {
        let all = |t: &[&str]| t.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(new_lines(&all(&["a", "b"]), &all(&["a", "b", "c"])), all(&["c"]));
        // The first ones have gone, and all of them.
        assert_eq!((new_lines(&all(&["a", "b", "c"]), &all(&["c", "d"])), new_lines(&all(&["a"]), &all(&["x"]))), (&all(&["d"])[..], &all(&["x"])[..]));
        assert!(new_lines(&all(&["a"]), &all(&["a"])).is_empty() && new_lines(&[], &[]).is_empty());
        assert!(names("Project.Variables.City + 1", "city") && names("City", "City") && !names("Cityhall", "city") && !names("my_city", "city") && !names("x", ""));
        let halt = |test: &str, city: &str| Halt { stack: vec![Here::Step(test.into(), vec![0])], values: ["variable", "project"].map(|s| Shown { scope: s.into(), name: "city".into(), kind: "text".into(), value: city.into() }).into(), ..Default::default() };
        let (one, two, other) = (halt("A", "x"), halt("a", "y"), halt("B", "y"));
        assert_eq!((was(&one, &two, &two.values[0]), was(&one, &one, &one.values[0])), (Some("x"), None));
        // Another test has its own ones; those of the project are the same.
        assert_eq!((was(&one, &other, &other.values[0]), was(&one, &other, &other.values[1])), (None, Some("x")));
    }
}
