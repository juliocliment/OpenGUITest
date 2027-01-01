//! Recording: what is done with the open program becomes steps of the test that is being seen, or a new routine of the script, with a small window over the program.

use super::*;
use openguitest_studio::frame;
use openguitest_studio::languages::Language;

/// How many of the recorded steps are seen in the small window.
const SEEN: usize = 10;
const ROW: f32 = 26.0;

/// A recorded step: where it is among those of its parent, and what it says.
struct Recorded {
    at: usize,
    said: String,
    /// How many lines it is, in a script.
    lines: usize,
    /// It has been taken out. It is kept, because undoing that brings it back.
    out: bool,
}

/// The recording in progress.
pub(in super::super) struct Recording {
    test: PathBuf,
    /// When it is a script: its language, and the lines of the routine. They are written at the end, all at once.
    code: Option<(Option<Language>, Vec<String>)>,
    project: usize,
    /// Where the next step goes.
    parent: Vec<usize>,
    index: usize,
    pub(super) paused: bool,
    /// The next click says what has to be checked.
    checking: bool,
    asked: Instant,
    /// What contains the control under the mouse, and the control.
    under: Option<(String, String)>,
    /// What has been recorded, in the order of the test, and the changes that there were when it was looked at.
    done: Vec<Recorded>,
    version: u64,
    /// What has gone wrong with the last thing that was done.
    missed: Option<String>,
    /// How many things that were done are not there.
    lost: usize,
    /// What is being written, and whether its box has not been seen yet.
    comment: Option<(String, bool)>,
    /// It has been told to stop, and its last steps are on their way.
    ending: Option<Instant>,
    /// The editor has been minimized to leave the program alone: it comes back at the end.
    away: bool,
}

/// What has just been recorded or added: steps of a test, or programs of a list, by their position. It is forgotten in a few seconds, or when something changes.
pub(super) struct Fresh {
    test: PathBuf,
    steps: Vec<Vec<usize>>,
    version: u64,
    /// Seconds that they stand out.
    lasts: f64,
    /// When they were seen first.
    since: Option<f64>,
}

impl Recording {
    /// Those that are in the test.
    fn there(&self) -> impl DoubleEndedIterator<Item = (usize, &Recorded)> {
        self.done.iter().enumerate().filter(|(_, d)| !d.out)
    }
}

impl Studio {
    pub(in super::super) fn recording(&self) -> bool {
        self.inspecting.recording.is_some()
    }

    /// Begins below the chosen step or, without any, at the end of the test. With a script, it will be another routine at its end.
    pub(in super::super) fn start_recording(&mut self, ctx: &egui::Context) {
        if self.recording() || !self.commit() {
            return;
        }
        let script = self.script.as_ref().map(|v| (v.file.clone(), v.project)).filter(|v| openguitest_studio::languages::is_script(&v.0));
        let code = script.as_ref().map(|v| (Language::of(&v.0), vec![]));
        let Some((test, project)) = script.or_else(|| self.test.clone()) else {
            self.message = Some((false, t!("Open first the test or the script to record in").into()));
            return;
        };
        if self.session.locked(&test) {
            self.message = Some((false, if code.is_some() { t!("This script is read-only") } else { t!("This test is read-only") }.into()));
            return;
        }
        self.message = None;
        if self.inspecting.link.is_none() {
            self.inspecting.connect = false;
            self.connect(ctx);
        }
        if self.inspecting.link.is_none() {
            self.message = Some((false, self.inspecting.message.clone().unwrap_or(t!("The application cannot be read").into())));
            return;
        }
        let (parent, index) = match self.selection().filter(|_| code.is_none()) {
            Some(s) => (s.parent, s.range.end),
            None => (vec![], self.session.test(&test).map_or(0, |t| t.steps.len())),
        };
        self.inspecting.recording = Some(Recording {
            test, code, project, parent, index, paused: false, checking: false, asked: Instant::now(), under: None, done: vec![], version: self.session.version, missed: None, lost: 0, comment: None, ending: None, away: false,
        });
        self.tell_recorder(true);
        self.leave_the_screen(ctx);
    }

    /// The same, for the captures, with these comments.
    pub fn record_now(&mut self, ctx: &egui::Context, comments: &str) {
        self.start_recording(ctx);
        comments.split('|').skip(1).for_each(|c| self.put_comment(c));
    }

    /// The program that is recorded goes to the front, with the focus, and the editor is minimized.
    fn leave_the_screen(&mut self, ctx: &egui::Context) {
        self.show_program(None);
        // For the captures, nobody has to be disturbed.
        if std::env::var_os("OPENGUITEST_STUDIO_BACKGROUND").is_some() {
            return;
        }
        // First the program: when the window in use is minimized, Windows chooses the next one.
        self.use_program();
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Minimized(true));
        if let Some(r) = &mut self.inspecting.recording {
            r.away = true;
        }
    }

    fn tell_recorder(&mut self, on: bool) {
        let check = self.inspecting.recording.as_ref().is_some_and(|r| r.checking);
        for id in self.inspecting.link.as_mut().map(|l| l.record(on, check)).unwrap_or_default() {
            self.inspecting.waiting.insert(id, Wanted::Recorded);
        }
    }

    pub(super) fn pause_recording(&mut self, ctx: &egui::Context) {
        let Some(r) = &mut self.inspecting.recording else { return };
        (r.paused, r.checking) = (!r.paused, false);
        let on = !r.paused;
        self.tell_recorder(on);
        if on {
            self.leave_the_screen(ctx);
        }
    }

    pub(in super::super) fn stop_recording(&mut self) {
        let Some(r) = self.inspecting.recording.as_mut().filter(|r| r.ending.is_none()) else { return };
        r.ending = Some(Instant::now());
        self.tell_recorder(false);
    }

    /// Every frame while it is recording.
    pub(super) fn follow_recording(&mut self, ctx: &egui::Context) {
        const EACH: Duration = Duration::from_millis(200);
        let waiting = self.inspecting.waiting.values().any(|w| *w == Wanted::Recorded);
        let gone = self.inspecting.link.is_none();
        let Some(r) = &mut self.inspecting.recording else { return };
        // The last steps have come, or nobody is going to send them.
        if gone || r.ending.is_some_and(|e| !waiting || e.elapsed() > Duration::from_secs(5)) {
            self.find_recorded();
            let r = self.inspecting.recording.take().unwrap();
            let written = r.code.as_ref().map(|(language, lines)| self.write_routine(&r.test, *language, lines));
            if written.is_none() {
                let steps = r.there().map(|(_, d)| [&r.parent[..], &[d.at]].concat()).collect();
                self.inspecting.fresh = Some(Fresh { test: r.test.clone(), steps, version: self.session.version, lasts: 6.0, since: None });
            }
            self.message = Some(match r.there().count() {
                n if n > 0 && written.is_some() => match written.unwrap() {
                    Ok(name) => (true, tf!("Recorded in the routine {name}: {}", plan_ui::count(n, t!("step"), t!("steps")); name = name)),
                    Err(e) => {
                        // It is the only place where it is.
                        ctx.copy_text(r.code.map(|c| c.1.join("\r\n")).unwrap_or_default());
                        (false, tf!("What was recorded could not be written, and has been copied to the clipboard: {e}"; e = e))
                    }
                },
                0 => (false, tf!("No step was recorded{}", r.missed.map(|m| format!(". {m}")).unwrap_or_default())),
                n => (true, tf!("Recorded: {}", plan_ui::count(n, t!("step"), t!("steps")))),
            });
            if let Some((right, said)) = self.message.as_mut().filter(|m| r.lost > 0 && m.0) {
                (*right, *said) = (false, tf!("{said}. Not recorded: {}", r.lost; said = said));
            }
            if r.away {
                for order in [egui::ViewportCommand::Minimized(false), egui::ViewportCommand::Focus] {
                    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, order);
                }
            } else if !cfg!(test) {
                frame::come_back();
            }
            return;
        }
        ctx.request_repaint_after(EACH);
        self.find_recorded();
        let Some(r) = &mut self.inspecting.recording else { return };
        if r.ending.is_some() || r.paused || r.asked.elapsed() < EACH {
            return;
        }
        r.asked = Instant::now();
        if !waiting {
            for id in self.inspecting.link.as_mut().map(|l| l.recorded()).unwrap_or_default() {
                self.inspecting.waiting.insert(id, Wanted::Recorded);
            }
        }
        if !self.inspecting.waiting.values().any(|w| *w == Wanted::Under) {
            self.ask_at(mouse(), Wanted::Under);
        }
    }

    /// Steps that have just been added: for a moment, so that it is seen where they are.
    pub(in super::super) fn stand_out(&mut self, file: &Path, steps: Vec<Vec<usize>>) {
        self.inspecting.fresh = Some(Fresh { test: file.into(), steps, version: self.session.version, lasts: 3.0, since: None });
    }

    /// Whether what stands out has not been painted yet: only then it is brought into view.
    pub(in super::super) fn not_seen_yet(&self) -> bool {
        self.inspecting.fresh.as_ref().is_some_and(|f| f.since.is_none())
    }

    /// The steps that have just been recorded or added while they stand out, and how much: they fade at the end.
    pub(in super::super) fn just_recorded(&mut self, ui: &Ui, file: &Path) -> Option<(Vec<Vec<usize>>, f32)> {
        const FADES: f64 = 2.0;
        let f = self.inspecting.fresh.as_mut().filter(|f| f.test == file)?;
        let now = ui.input(|i| i.time);
        if f.since.is_none() {
            // Adding a step may do more things after it.
            f.version = self.session.version;
        }
        let left = f.lasts - (now - *f.since.get_or_insert(now));
        if left <= 0.0 || f.version != self.session.version {
            self.inspecting.fresh = None;
            return None;
        }
        ui.ctx().request_repaint_after(Duration::from_secs_f64(if left > FADES { left - FADES } else { 0.03 }));
        Some((f.steps.clone(), (left / FADES).min(1.0) as f32))
    }

    /// What is under the mouse, to be seen in the small window.
    pub(super) fn under_mouse(&mut self, v: &serde_json::Value) {
        let Some(r) = &mut self.inspecting.recording else { return };
        let named = |c: &serde_json::Value| {
            let (name, class) = (c["name"].as_str().unwrap_or(""), c["class"].as_str().unwrap_or(""));
            if name.is_empty() { class.to_string() } else { format!("{name} ({class})") }
        };
        r.under = v["chain"].as_array().and_then(|c| Some((c.len().checked_sub(2).map_or(String::new(), |i| named(&c[i])), named(c.last()?))));
    }

    /// Puts in the test what has been done since the last time.
    pub(super) fn recorded(&mut self, v: &serde_json::Value) {
        if let (Some(m), Some(r)) = (v["missed"].as_str(), &mut self.inspecting.recording) {
            r.missed = Some(tf!("It was not possible to record {m}"; m = t!(m)));
            r.lost += 1;
            r.checking = false;
        }
        if let Some(r) = self.inspecting.recording.as_mut().filter(|_| v["steps"].as_array().is_some_and(|s| s.iter().any(|s| s["step"] == "check-property"))) {
            r.checking = false;
        }
        for s in v["steps"].as_array().into_iter().flatten() {
            if let Err(e) = self.put_recorded(s) {
                if let Some(r) = &mut self.inspecting.recording {
                    r.missed = Some(tf!("A step could not be recorded: {e}"; e = e));
                    r.lost += 1;
                }
            }
        }
    }

    /// A new routine at the end of the script. Its name, when there is something to write.
    fn write_routine(&mut self, file: &Path, language: Option<Language>, lines: &[String]) -> Result<String, String> {
        if lines.is_empty() {
            return Ok(String::new());
        }
        // What is being typed in it goes first.
        if !self.commit_script() {
            return Err(self.message.take().map(|m| m.1).unwrap_or_default());
        }
        let text = self.session.script_text(file).ok_or(t!("the script cannot be read"))?;
        let taken: Vec<String> = openguitest_studio::languages::places(file, &text).into_iter().map(|p| p.name).collect();
        let name = openguitest_studio::code::free_name(&taken);
        let end = if text.contains("\r\n") || !text.contains('\n') { "\r\n" } else { "\n" };
        let before = text.trim_end_matches(['\r', '\n']);
        let gap = if before.trim_start_matches('\u{feff}').is_empty() { String::new() } else { end.repeat(2) };
        self.session.set_script(file, &format!("{before}{gap}{}", openguitest_studio::code::routine(language, &name, lines, end)))?;
        self.reread_script();
        self.catalog = None;
        Ok(name)
    }

    /// The steps can be changed in the editor at the same time: those that are no longer there leave the list, and the next one goes after the last.
    fn find_recorded(&mut self) {
        let Some(r) = self.inspecting.recording.as_mut().filter(|r| r.version != self.session.version && r.code.is_none()) else { return };
        r.version = self.session.version;
        let test = self.session.test(&r.test);
        let steps = test.map_or(&[][..], |t| if r.parent.is_empty() { &t.steps } else { t.step(&r.parent).map_or(&[], |s| &s.children) });
        let (mut from, before) = (0, r.done.first().map_or(r.index, |d| d.at));
        for d in &mut r.done {
            // One that comes back does it to its place: anywhere else it is another one that says the same.
            let place = if from == 0 { d.at } else { from };
            let among = if d.out { place..steps.len().min(place + 1) } else { from..steps.len() };
            let found = among.filter(|i| says(&steps[*i]) == d.said).min_by_key(|i| i.abs_diff(d.at));
            d.out = found.is_none();
            if let Some(i) = found {
                (d.at, from) = (i, i + 1);
            }
        }
        r.index = r.there().last().map_or(before, |(_, d)| d.at + 1).min(steps.len());
    }

    /// Takes a recorded step out of the test.
    fn drop_recorded(&mut self, which: usize) {
        self.find_recorded();
        if let Some(r) = self.inspecting.recording.as_mut().filter(|r| r.code.is_some()) {
            // Its lines stay with their numbers: they are only empty.
            if let (Some(d), Some((_, lines))) = (r.done.get_mut(which).filter(|d| !d.out), &mut r.code) {
                lines.drain(d.at..d.at + d.lines);
                let (at, gone) = (d.at, d.lines);
                (d.out, d.lines) = (true, 0);
                r.done.iter_mut().filter(|d| d.at > at).for_each(|d| d.at -= gone);
            }
            return;
        }
        let Some(r) = &self.inspecting.recording else { return };
        let Some(d) = r.done.get(which).filter(|d| !d.out) else { return };
        let (test, parent, at) = (r.test.clone(), r.parent.clone(), d.at);
        let steps = Steps { parent: parent.clone(), range: at..at + 1 };
        let seen = self.test.as_ref().is_some_and(|t| t.0 == test);
        let done = if seen { self.remove(&test, &steps) } else { self.session.remove_steps(&test, &steps) };
        let version = self.session.version;
        let Some(r) = &mut self.inspecting.recording else { return };
        if let Err(e) = done {
            r.missed = Some(tf!("It could not be removed: {e}"; e = e));
            return;
        }
        r.done[which].out = true;
        r.done[which + 1..].iter_mut().for_each(|d| d.at -= 1);
        r.index -= 1;
        (r.version, r.missed) = (version, None);
        // The next one goes below this one.
        if let Some((_, last)) = r.there().last().filter(|_| seen) {
            (self.step, self.anchor, self.follow) = (Some([&parent[..], &[last.at]].concat()), None, true);
        }
    }

    fn put_recorded(&mut self, s: &serde_json::Value) -> Result<(), String> {
        self.find_recorded();
        let r = self.inspecting.recording.as_ref().ok_or(t!("it is no longer recording"))?;
        let (test, project, parent, index, in_script) = (r.test.clone(), r.project, r.parent.clone(), r.index, r.code.is_some());
        let p = aim_ui::pointed(&s["at"]).ok_or(t!("it is not known in which control it was"))?;
        let (alias, changed, _) = self.alias_of(project, &test, &p)?;
        let args: Vec<(String, steps::Given)> = s["args"].as_array().into_iter().flatten().map(|a| {
            let given = match &a[1] {
                serde_json::Value::Bool(b) => steps::Given::Truth(*b),
                v => v.as_i64().map_or_else(|| steps::Given::Text(v.as_str().unwrap_or("").into()), steps::Given::Number),
            };
            (a[0].as_str().unwrap_or("").to_string(), given)
        }).collect();
        if s["step"] == "main-menu" {
            // Its own kind of step has not been seen in any test of TestComplete; its code is known.
            let item = args.iter().find_map(|a| if let steps::Given::Text(t) = &a.1 { Some(t.clone()) } else { None }).ok_or(t!("it is not known what was chosen in the menu"))?;
            let xml = steps::main_menu(&alias, s["at"]["member"].as_str().unwrap_or("MainMenu"), &item, self.session.language_of(project))?;
            self.put_at(&test, &parent, index, &xml)?;
            if changed && !in_script {
                self.session.join_last();
            }
            return Ok(());
        }
        let state = args.iter().find_map(|a| if let steps::Given::Number(n) = a.1 { Some(n) } else { None });
        let xml = match state.filter(|_| s["step"] == "check-box" && self.session.is_forms(project, &alias)) {
            Some(n) => steps::state_of_box(&alias, n != 0, self.session.language_of(project))?,
            None => steps::given(s["step"].as_str().unwrap_or(""), &alias, &args)?,
        };
        self.put_at(&test, &parent, index, &xml)?;
        if changed && !in_script {
            // Undoing one takes away the other too.
            self.session.join_last();
        }
        Ok(())
    }

    fn put_at(&mut self, test: &Path, parent: &[usize], index: usize, xml: &str) -> Result<(), String> {
        if let Some(r) = self.inspecting.recording.as_mut().filter(|r| r.code.is_some()) {
            let (language, lines) = r.code.as_mut().unwrap();
            let new = openguitest_studio::code::of_xml(*language, xml)?;
            r.done.push(Recorded { at: lines.len(), said: new.join(" "), lines: new.len(), out: false });
            lines.extend(new);
            r.missed = None;
            return Ok(());
        }
        self.session.insert_steps(test, parent, index, xml)?;
        let path = [parent, &[index]].concat();
        let said = self.session.test(test).and_then(|t| t.step(&path)).map(says).unwrap_or_default();
        if let Some(r) = &mut self.inspecting.recording {
            (r.index, r.version, r.missed) = (index + 1, self.session.version, None);
            r.done.push(Recorded { at: index, said, lines: 0, out: false });
        }
        // It is seen as it grows.
        if self.test.as_ref().is_some_and(|t| t.0 == test) {
            (self.step, self.anchor, self.follow) = (Some(path), None, true);
        }
        Ok(())
    }

    fn put_comment(&mut self, text: &str) {
        self.find_recorded();
        let Some(r) = &self.inspecting.recording else { return };
        let (test, parent, index) = (r.test.clone(), r.parent.clone(), r.index);
        if let Some(r) = self.inspecting.recording.as_mut().filter(|r| r.code.is_some()) {
            let (language, lines) = r.code.as_mut().unwrap();
            let new = openguitest_studio::code::comment(*language, text);
            r.done.push(Recorded { at: lines.len(), said: new.join(" "), lines: new.len(), out: false });
            lines.extend(new);
            return;
        }
        let text = &text.replace("\r\n", "\n").replace('\n', "\r\n");
        let done = steps::create("comment", &steps::Near::default()).and_then(|xml| self.put_at(&test, &parent, index, &xml)).and_then(|_| self.session.set(&Place::Step(test, [&parent[..], &[index]].concat(), 0), text));
        let Some(r) = &mut self.inspecting.recording else { return };
        let said = self.session.test(&r.test).and_then(|t| t.step(&[&r.parent[..], &[index]].concat())).map(says).unwrap_or_default();
        match (done, r.done.last_mut()) {
            // It was empty when it was put.
            (Ok(()), Some(d)) => (d.said, r.version) = (said, self.session.version),
            (Ok(()), None) => {}
            (Err(e), _) => r.missed = Some(tf!("The comment could not be added: {e}"; e = e)),
        }
    }

    /// Over the program: how it goes, and to pause it, stop it or write a comment.
    pub(in super::super) fn recording_window(&mut self, ctx: &egui::Context) {
        if !self.recording() {
            return;
        }
        #[cfg(test)]
        {
            egui::Window::new(t!("Recording")).show(ctx, |ui| self.recording_view(ui));
        }
        #[cfg(not(test))]
        {
            // It grows with what is recorded.
            let (rows, comment) = self.inspecting.recording.as_ref().map_or((0, 0.0), |r| (r.there().count().min(SEEN), if r.comment.is_some() { 70.0 } else { 0.0 }));
            let builder = egui::ViewportBuilder::default().with_title(t!("OpenGUITest · Recording")).with_inner_size([520.0, 184.0 + comment + rows as f32 * ROW]).with_resizable(false).with_maximize_button(false);
            // For the captures, nobody has to be disturbed.
            let builder = if std::env::var_os("OPENGUITEST_STUDIO_BACKGROUND").is_some() { builder.with_active(false) } else { builder.with_always_on_top().with_active(false) };
            let close = ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("recording"), builder, |ui, _| {
                theme::title_bar();
                egui::CentralPanel::no_frame().frame(Frame::new().fill(look().panel).inner_margin(Margin::same(10))).show(ui, |ui| self.recording_view(ui));
                ui.ctx().input(|i| i.viewport().close_requested())
            });
            if close {
                self.stop_recording();
            }
        }
    }

    /// Where the next step goes: below which one, and in which test.
    fn recorded_goes(&self) -> String {
        let Some(r) = &self.inspecting.recording else { return String::new() };
        let test = name_of(&r.test);
        let steps = self.session.test(&r.test).map_or(&[][..], |t| if r.parent.is_empty() { &t.steps } else { t.step(&r.parent).map_or(&[], |s| &s.children) });
        match r.index.checked_sub(1).and_then(|i| steps.get(i)) {
            Some(s) => tf!("The next step goes in {test}, below «{}»", says(s); test = test),
            None if r.parent.is_empty() => tf!("The next step goes at the beginning of {test}"; test = test),
            None => tf!("The next step goes in {test}, inside «{}»", self.session.test(&r.test).and_then(|t| t.step(&r.parent)).map(says).unwrap_or_default(); test = test),
        }
    }

    fn recording_view(&mut self, ui: &mut Ui) {
        let goes = self.recorded_goes();
        let Some(r) = &mut self.inspecting.recording else { return };
        let (paused, mut turn, mut stop, mut said, mut drop, mut check) = (r.paused, false, false, None, None, false);
        ui.horizontal(|ui| {
            let red = look().bad;
            if ui.add_enabled(paused, Button::new((theme::symbol(icon::RECORD, 13.0, red), t!("Record")))).on_hover_text(t!("Go on recording")).clicked() {
                turn = true;
            }
            if ui.add_enabled(!paused, Button::new((theme::symbol(icon::PAUSE, 13.0, look().accent), t!("Pause")))).on_hover_text(t!("What is done meanwhile is not recorded")).clicked() {
                turn = true;
            }
            if ui.add(Button::new((theme::symbol(icon::HALT, 13.0, look().accent), t!("Stop")))).on_hover_text(t!("End the recording")).clicked() {
                stop = true;
            }
            ui.separator();
            let button = Button::new((theme::symbol(icon::TICK, 13.0, look().good), t!("Check¦button"))).selected(r.checking);
            if ui.add_enabled(!paused, button).on_hover_text(t!("The next click does not reach the program: it adds a check of what there is now in that control")).clicked() {
                check = true;
            }
            if ui.add(Button::new((theme::symbol(icon::COMMENT, 13.0, look().text), t!("Comment")))).on_hover_text(t!("Write a comment in the test")).clicked() {
                r.comment = if r.comment.is_some() { None } else { Some((String::new(), true)) };
            }
        });
        ui.add_space(4.0);
        if let Some((text, fresh)) = &mut r.comment {
            let another = KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter);
            let edit = TextEdit::multiline(text).return_key(another).desired_rows(3).hint_text(t!("Comment. Enter adds it, and Shift+Enter goes to another line"));
            let done = ui.add(edit.id(find_box("recorded comment")).desired_width(f32::INFINITY));
            if !ui.input(|i| i.pointer.any_click()) && std::mem::take(fresh) {
                done.request_focus();
            }
            if done.has_focus() && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift))) {
                said = r.comment.take().map(|c| c.0).filter(|t| !t.trim().is_empty());
            }
        }
        let (over, under) = r.under.clone().unwrap_or_default();
        for (name, text) in [(t!("Inside"), over), (t!("Object"), under)] {
            ui.horizontal(|ui| {
                ui.add_sized([62.0, 18.0], egui::Label::new(RichText::new(name).small().color(look().dim)));
                ui.add(egui::Label::new(RichText::new(text).color(look().text)).truncate());
            });
        }
        ui.separator();
        // It is written and not asked: this way it is known before doing anything.
        if r.code.is_none() {
            ui.add(egui::Label::new(RichText::new(goes).small().color(look().dim)).truncate());
        }
        let there = r.there().count();
        let line = match (&r.missed, there) {
            _ if r.checking => RichText::new(t!("Click what has to be checked")).color(look().accent),
            (Some(m), _) => RichText::new(m).color(look().warn),
            (None, 0) => RichText::new(if paused { t!("Paused") } else { t!("Use the program: everything done will be a step") }).color(look().dim),
            (None, n) => {
                let last = if n > SEEN { tf!(" · the last {SEEN}:"; SEEN = SEEN) } else { String::new() };
                RichText::new(format!("{}{last}", plan_ui::count(n, t!("step recorded"), t!("steps recorded")))).color(look().dim)
            }
        };
        ui.add(egui::Label::new(line).truncate());
        ui.spacing_mut().item_spacing.y = 0.0;
        // As in the test: the last one, below. A row that moves while it is being pressed is not the same any more.
        for (n, (i, d)) in r.there().enumerate().skip(there.saturating_sub(SEEN)) {
            ui.push_id(("recorded", i), |ui| {
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), ROW), Layout::right_to_left(Align::Center), |ui| {
                    if theme::small_tool(ui, icon::CLOSE, &tf!("Remove the step {}", n + 1), r.ending.is_none()) {
                        drop = Some(i);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_sized([22.0, 18.0], egui::Label::new(RichText::new((n + 1).to_string()).small().color(look().dim)));
                        ui.add(egui::Label::new(RichText::new(&d.said).color(look().text)).truncate());
                    });
                });
            });
        }
        if let Some(i) = drop {
            self.drop_recorded(i);
        }
        if check {
            if let Some(r) = &mut self.inspecting.recording {
                (r.checking, r.missed) = (!r.checking, None);
            }
            self.tell_recorder(true);
        }
        if turn {
            self.pause_recording(ui.ctx());
        }
        if stop {
            self.stop_recording();
        }
        if let Some(t) = said {
            self.put_comment(t.trim());
        }
    }
}

fn says(s: &openguitest_formats::keyword::Step) -> String {
    describe::plain(&describe::step(s))
}
