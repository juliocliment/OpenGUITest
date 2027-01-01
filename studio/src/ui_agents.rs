//! What the agents of AI ask for, done in the window: they work with what is open here, and what they do is seen.

use super::*;
use openguitest_studio::agents::{self, Done, Host, Look, Ran};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

type Job = Box<dyn FnOnce(&mut Studio, &egui::Context) + Send>;

#[derive(Default)]
pub(super) struct Agents {
    jobs: Option<Receiver<Job>>,
    /// The last thing that one has asked for.
    last: Option<(Instant, String)>,
    /// Files that they have changed, and are not saved.
    touched: HashSet<PathBuf>,
    /// Which of the changes that can be undone are of them, by how many there were with each one.
    made: Vec<usize>,
}

/// How long it is said that an agent is here since the last thing that it did.
const SEEN: Duration = Duration::from_secs(20);

/// The window, from the thread of an agent.
#[derive(Clone)]
pub(super) struct Wire {
    send: Sender<Job>,
    ctx: egui::Context,
}

impl Wire {
    fn ask<T: Send + 'static>(&self, job: impl FnOnce(&mut Studio, &egui::Context) -> T + Send + 'static) -> Result<T, String> {
        let (send, answer) = channel();
        self.send.send(Box::new(move |s, ctx| drop(send.send(job(s, ctx))))).map_err(|_| "Studio is closing")?;
        self.ctx.request_repaint();
        // A window of Windows to choose a file stops the rest.
        answer.recv_timeout(Duration::from_secs(30)).map_err(|_| "Studio does not answer: it may be busy, or waiting for the person to choose a file".into())
    }
}

impl Host for Wire {
    fn look(&self) -> Result<Look, String> {
        self.ask(|s, _| s.look_for_agents())
    }

    fn open(&self, suite: &Path) -> Result<(), String> {
        let suite = suite.to_path_buf();
        self.ask(move |s, _| s.open_for_agent(&suite))?
    }

    fn show(&self, name: &str, step: Option<Vec<usize>>) -> Result<(), String> {
        let name = name.to_string();
        self.ask(move |s, _| s.show_for_agent(&name, step))?
    }

    fn run(&self, options: Vec<String>, project: Option<usize>, title: String, first: Vec<String>) -> Result<(), String> {
        self.ask(move |s, _| s.run_for_agent(options, project, title, &first))?
    }

    fn tell(&self, order: String) -> Result<(), String> {
        self.ask(move |s, _| s.tell_run(&order))
    }

    fn change(&self, job: agents::Job) -> Result<Done, String> {
        self.ask(move |s, _| s.change_for_agent(job))?
    }

    fn undo(&self) -> Result<String, String> {
        self.ask(|s, _| s.undo_for_agent())?
    }

    fn save(&self) -> Result<String, String> {
        self.ask(|s, _| s.save_for_agent())?
    }

    fn leave_apps(&self) -> Result<(), String> {
        self.ask(|s, _| s.inspecting.leave_to_agent())
    }

    fn stop(&self) -> Result<(), String> {
        self.ask(|s, _| s.stop_run())
    }

    fn ran(&self) -> Result<(u16, Option<Ran>), String> {
        // With the window hidden nobody else looks whether it has ended.
        self.ask(|s, ctx| {
            s.follow_run(ctx);
            s.ran()
        })
    }

    fn doing(&self, what: &str) {
        let what = what.to_string();
        let _ = self.ask(move |s, _| s.agents.last = Some((Instant::now(), what)));
    }
}

/// What was going to be opened in another window.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Wanted {
    pub file: Option<PathBuf>,
    pub test: Option<String>,
    /// Its number, as it is seen.
    pub step: Option<usize>,
}

const TAKEN: &str = "taken";

impl Wanted {
    fn read(line: &str) -> Wanted {
        let v: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
        Wanted { file: v["file"].as_str().map(Into::into), test: v["test"].as_str().map(Into::into), step: v["step"].as_u64().map(|n| n as usize) }
    }

    fn written(&self) -> String {
        serde_json::json!({"file": self.file, "test": self.test, "step": self.step}).to_string()
    }
}

/// Takes the place of the only window of this program or, when there is one, gives it what was going to be opened. Nothing in the second case: there is nothing else to do.
/// Without a claim, there is one that does not answer, and this one is opened all the same.
pub fn only_window(wanted: &Wanted) -> Option<Option<agents::pipe::Claim>> {
    let name = agents::pipe::window();
    let until = Instant::now() + Duration::from_secs(15);
    // The other one can only come to the front if this one, that is what the person has just opened, lets it.
    // SAFETY: it takes no pointer.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows_sys::Win32::UI::WindowsAndMessaging::ASFW_ANY) };
    loop {
        if let Some(c) = agents::pipe::claim(&name) {
            return Some(Some(c));
        }
        if agents::pipe::tell(&name, &wanted.written(), Duration::from_secs(10)).as_deref() == Some(TAKEN) {
            return None;
        }
        // It is closing, as the one that a later version takes the place of: its name will be free.
        if Instant::now() > until {
            return Some(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

impl Studio {
    /// Comes to the front with what somebody wanted to open in another window. Not when it is closing.
    pub(super) fn take_from_another(&mut self, ctx: &egui::Context, wanted: Wanted) -> bool {
        if self.leaving {
            return false;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        // What it is asking goes first.
        if self.is_asking() {
            return true;
        }
        let is = |s: &Studio, f: &Path| s.session.suite.as_ref().is_some_and(|s| file_id(&s.path) == file_id(f));
        if let Some(f) = &wanted.file {
            if !is(self, f) {
                self.open_file(f.clone());
            }
        }
        // It may be asking what to do with what is not saved.
        if let Some(test) = wanted.test.filter(|_| !self.is_asking()) {
            self.go_to(&test, wanted.step);
        }
        true
    }

    /// The way for the agents to get here.
    pub(super) fn wire(&mut self, ctx: &egui::Context) -> Wire {
        let (send, jobs) = channel();
        self.agents.jobs = Some(jobs);
        Wire { send, ctx: ctx.clone() }
    }

    /// From now on, the agents can come, and another Studio that is opened gives way to this one.
    pub fn attend(&mut self, ctx: &egui::Context, window: Option<agents::pipe::Claim>) {
        let wire = self.wire(ctx);
        if let Some(w) = window {
            let wire = wire.clone();
            w.serve(move |line| {
                let wanted = Wanted::read(line);
                // Who asks opens its own window when this one does not take it.
                if wire.ask(move |s, ctx| s.take_from_another(ctx, wanted)).unwrap_or(false) { TAKEN.into() } else { String::from("no") }
            });
        }
        agents::pipe::serve(agents::pipe::name(), move |line| agents::answer(&wire, line).to_string());
    }

    /// Does what they have asked for. Also with the window hidden.
    pub(super) fn follow_agents(&mut self, ctx: &egui::Context) {
        // What the person has undone is not of them any more.
        let changes = self.session.changes();
        self.agents.made.retain(|n| *n <= changes);
        while let Some(job) = self.agents.jobs.as_ref().and_then(|j| j.try_recv().ok()) {
            job(self, ctx);
        }
        if self.agents.last.as_ref().is_some_and(|l| l.0.elapsed() < SEEN) {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    /// That one is here, and what it does, at the bottom.
    pub(super) fn agent_notice(&self, ui: &mut Ui) {
        if let Some((_, what)) = self.agents.last.as_ref().filter(|l| l.0.elapsed() < SEEN) {
            ui.label(RichText::new(tf!("Agent: {}", t!(what))).small().color(look().accent)).on_hover_text(t!("An agent of AI is using Studio. What it can do is chosen in the settings"));
        }
    }

    fn look_for_agents(&self) -> Look {
        let mut seen = vec![];
        if let Some((file, _)) = &self.test {
            let step = self.step.as_ref().map(|s| format!(", with the step {} chosen", s.iter().map(usize::to_string).collect::<Vec<_>>().join("/"))).unwrap_or_default();
            seen.push(format!("In front: the test {}{step}", name_of(file)));
        } else if let Some(file) = self.other_file() {
            seen.push(format!("In front: {}", file.display()));
        }
        if self.typing.is_some() || !self.drafts.is_empty() {
            seen.push("Something is half typed, and is not here yet".into());
        }
        Look { session: self.session.copy(), recent: self.recent.suites.clone(), seen }
    }

    /// Why nothing can be changed now, as it would be lost.
    fn is_free(&mut self) -> Result<(), String> {
        if self.is_asking() {
            return Err("Studio is asking something to the person, that has to answer first".into());
        }
        if !self.commit_all() || !self.session.modified().is_empty() {
            return Err("there are unsaved changes in Studio: they have to be saved or discarded first".into());
        }
        Ok(())
    }

    fn open_for_agent(&mut self, suite: &Path) -> Result<(), String> {
        let is = |s: &Studio| s.session.suite.as_ref().is_some_and(|s| openguitest_studio::suite::file_id(&s.path) == openguitest_studio::suite::file_id(suite));
        if is(self) {
            return Ok(());
        }
        self.is_free()?;
        if self.busy() {
            return Err("a run is in progress: opening another suite would leave it".into());
        }
        self.open_suite(suite);
        // Nobody has asked for the window: the agent is told, and who wants it opens the suite.
        if self.converting.take().is_some() {
            return Err("TestComplete 11 or an earlier version wrote it, in another format. Opening it by hand in Studio offers to convert a copy, and `OpenGUITestRunner convert` does it too".into());
        }
        if is(self) { Ok(()) } else { Err(self.message.take().map_or_else(|| "it could not be opened".into(), |m| m.1)) }
    }

    fn show_for_agent(&mut self, name: &str, step: Option<Vec<usize>>) -> Result<(), String> {
        if self.is_asking() {
            return Err("Studio is asking something to the person, that has to answer first".into());
        }
        self.message = None;
        self.go_to(name, None);
        if let Some((false, why)) = &self.message {
            return Err(why.clone());
        }
        if let Some(step) = step {
            if !self.test.as_ref().and_then(|(f, _)| self.session.test(f)).is_some_and(|t| t.step(&step).is_some()) {
                return Err(format!("{name} is in front, but it does not have that step"));
            }
            (self.step, self.follow) = (Some(step), true);
        }
        Ok(())
    }

    fn change_for_agent(&mut self, job: agents::Job) -> Result<Done, String> {
        if self.is_asking() {
            return Err("Studio is asking something to the person, that has to answer first".into());
        }
        if !self.commit_all() {
            return Err("the person has something half typed that is not right: they have to finish it first".into());
        }
        let before = self.session.modified();
        let count = self.session.changes();
        let only_read: Vec<PathBuf> = self.session.settings.agents.read_folders.iter().filter_map(|f| std::fs::canonicalize(f).ok()).collect();
        let memory = self.remember();
        let steps = self.steps_shown();
        let mut touched = vec![];
        let made = self.session.as_one(|s| {
            let done = job(s)?;
            touched = s.modified().into_iter().filter(|f| !before.contains(f)).collect();
            // One that is new is where its folder is.
            let real = |f: &PathBuf| std::fs::canonicalize(f).or_else(|_| std::fs::canonicalize(f.parent().unwrap_or(f)));
            match touched.iter().chain(done.show.iter().map(|x| &x.0)).find(|f| real(f).is_ok_and(|r| only_read.iter().any(|o| r.starts_with(o)))) {
                Some(f) => Err(format!("{} is in a folder where the agents can only read", f.display())),
                None => Ok(done),
            }
        });
        self.settle(memory, steps, &[]);
        let done = made?;
        if self.session.changes() > count {
            self.agents.made.push(self.session.changes());
        }
        self.agents.touched.extend(touched.iter().chain(done.show.iter().map(|x| &x.0)).map(|f| file_id(f)));
        // It is seen, with its step.
        if let Some((file, step)) = &done.show {
            if let Some(c) = self.chosen_of_file(file) {
                self.choose(c);
                if step.is_some() {
                    (self.step, self.anchor, self.follow) = (step.clone(), None, true);
                }
            }
        }
        self.message = None;
        Ok(done)
    }

    fn undo_for_agent(&mut self) -> Result<String, String> {
        if self.is_asking() || !self.commit_all() {
            return Err("the person is doing something in Studio, that has to be finished first".into());
        }
        if self.agents.made.last() != Some(&self.session.changes()) || self.session.changes() == 0 {
            return Err("the last change is not of an agent, or there is none".into());
        }
        let files: Vec<String> = self.session.last_change(false).iter().map(|f| name_of(f)).collect();
        self.agents.made.pop();
        self.travel(true);
        Ok(format!("Undone, in {}.", files.join(", ")))
    }

    fn save_for_agent(&mut self) -> Result<String, String> {
        if self.is_asking() || !self.commit_all() {
            return Err("the person is doing something in Studio, that has to be finished first".into());
        }
        let all = self.session.modified();
        // Saving is of all or nothing: what somebody is still changing is theirs.
        let theirs: Vec<String> = all.iter().filter(|f| !self.agents.touched.contains(&file_id(f))).map(|f| f.display().to_string()).collect();
        if !theirs.is_empty() {
            return Err(format!("the person has something that is not saved, and has to do it: {}", theirs.join(", ")));
        }
        match self.session.save_all() {
            Ok(_) => {
                self.agents.touched.clear();
                self.message = Some((true, t!("Saved").into()));
                if all.is_empty() {
                    return Ok("There was nothing to save.".into());
                }
                // One that has been taken away, or has another name now, was also something to save.
                let (there, gone): (Vec<&PathBuf>, Vec<&PathBuf>) = all.iter().partition(|f| f.is_file());
                let said = |list: &[&PathBuf]| list.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join(", ");
                Ok(format!("Saved: {}{}", said(&there), if gone.is_empty() { String::new() } else { format!(". Not in the disk any more: {}", said(&gone)) }))
            }
            Err(Problem::ChangedOnDisk(f)) => Err(format!("{} has been changed by another program: the person has to say, in Studio, which one stays", f.display())),
            Err(Problem::Other(e)) => Err(e),
        }
    }

    fn run_for_agent(&mut self, options: Vec<String>, project: Option<usize>, title: String, first: &[String]) -> Result<(), String> {
        self.is_free()?;
        if self.busy() {
            return Err("a run is in progress: run_status says how it goes".into());
        }
        if !self.commit_all() || !self.session.modified().is_empty() {
            return Err(t!("Save the changes first: what is on the disk is run").into());
        }
        self.message = None;
        // Where the person wants to stop is not for the agent: nobody would let it go on.
        self.launch(Ok((vec![], options)), true, project, title, first);
        match self.message.take() {
            Some((false, why)) => {
                self.message = Some((false, why.clone()));
                Err(why)
            }
            other => {
                self.message = other;
                self.running.agent = true;
                Ok(())
            }
        }
    }
}
