//! Running tests from the window: what to run, how it goes and what went wrong.

use super::*;
use openguitest_studio::settings::{Choices, formats};
use openguitest_studio::runner::{self, End, Picture, Run, Scope, Status};
use openguitest_studio::trace::{self, TestResult};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, atomic::{AtomicBool, AtomicU16, Ordering}};
use std::time::Duration;

/// What the thread that asks the runner finds out.
struct News {
    status: Option<Status>,
    picture: Option<Picture>,
}

/// Error of a finished run.
struct Failure {
    test: usize,
    line: usize,
}

/// A run that waits for the changes to be saved.
pub(super) struct Later {
    options: Result<(Vec<String>, Vec<String>), String>,
    whole: bool,
    project: Option<usize>,
    title: String,
    first: Vec<String>,
}

#[derive(Default)]
pub(super) struct Running {
    /// There is something to save first.
    pub(super) later: Option<Later>,
    /// With the real mouse and keyboard. It is not remembered: nobody can use the computer meanwhile.
    pub physical: bool,
    run: Option<Run>,
    /// Suite of the run, and what was asked for.
    suite: PathBuf,
    title: String,
    /// It has ended, and its results can be read.
    left: bool,
    pub(super) status: Option<Status>,
    picture: Option<egui::TextureHandle>,
    results: Vec<TestResult>,
    failures: Vec<Failure>,
    news: Option<Receiver<News>>,
    /// Shared with the thread: whether it goes on, and whether the panel is open. When it is not, it asks less.
    alive: Arc<AtomicBool>,
    looking: Arc<AtomicBool>,
    /// It may stop, or it is stopped: it is asked more often.
    quick: Arc<AtomicBool>,
    /// Where it asks: a run says when it is not in the usual port.
    port: Arc<AtomicU16>,
    /// The next one stops at its first step.
    pub(super) stopped: bool,
    /// An agent of AI asked for it.
    pub(super) agent: bool,
    /// It has been told to stop once: it may do it again.
    pausing: bool,
    /// Port of the runner and seconds that it has to be free; the tests use their own.
    #[cfg(test)]
    pub test_setup: Option<(u16, u32, PathBuf)>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}

const NOTHING_TO_RUN: &str = n!("Choose first a test, a project or the suite");

/// What the runner can do when a test fails, and how it is said. Without choosing, the first one: it is not said to the runner.
pub(super) const ON_ERROR: [(&str, &str); 5] = [
    ("", n!("What each project says")), ("suite", n!("Stop the whole run")), ("project", n!("Do not run the rest of its project")), ("test", n!("Leave that test and go on with the others")),
    ("continue", n!("Go on with everything")),
];

/// What can be done with the chosen step: its name, its keys and whether it stops there.
pub(super) const PARTS: [(&str, &str, bool); 2] = [(n!("From the chosen step"), n!("Ctrl+Shift+F5"), false), (n!("Only the chosen steps"), "Ctrl+F10", true)];

/// When there are pictures of the program in the log, as the runner calls it, and how it is said.
pub(super) const PICTURES: [(&str, &str); 3] = [("steps", n!("In each step")), ("log", n!("In what is logged: checks, messages and warnings")), ("errors", n!("Only in the errors"))];

pub(super) fn time(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    if s < 60 { format!("{s} s") } else { format!("{} min {:02} s", s / 60, s % 60) }
}

pub(super) fn open_outside(path: &Path) {
    let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
}

/// The folder of a file, with it chosen.
pub(super) fn show_in_folder(path: &Path) {
    use std::os::windows::process::CommandExt;
    // Explorer has its own idea of the quotes.
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

/// A message as the runner tells it; `whole`, in all the lines that it needs.
pub(super) fn log_line(ui: &mut Ui, l: &str, whole: bool) {
    // `15.2 Message Wait for the object`: seconds, kind and text.
    let mut parts = l.splitn(3, ' ');
    let (at, kind, text) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next());
    // An action, as its step is told.
    let told = text.filter(|_| kind == "Event").and_then(openguitest_formats::describe::logged);
    let text = told.as_deref().or(text);
    let shade = match kind {
        "Error" => look().bad,
        "Warning" => look().warn,
        "Folder" => look().text,
        _ => look().dim,
    };
    let mut line = Line::default();
    line.small(&format!("{at:>6}  "), look().faint).small(text.unwrap_or(l), shade);
    let line = egui::Label::new(line.0);
    ui.add(if whole { line.wrap() } else { line.truncate() }).on_hover_text(text.unwrap_or(l));
}

/// What it is doing now, and its last messages: one line each.
fn run_log(ui: &mut Ui, s: &Status) {
    let slow = s.held || s.action_seconds > 20.0;
    let action = if s.held { t!("Paused in the window of the run") } else { &s.action };
    ui.horizontal(|ui| {
        ui.label(theme::symbol(icon::POINTER, 13.0, if slow { look().warn } else { look().accent }));
        ui.add(egui::Label::new(RichText::new(format!("{action} ({})", time(s.action_seconds))).color(if slow { look().warn } else { look().text })).truncate());
    });
    ScrollArea::vertical().id_salt("run log").auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for l in &s.recent {
            log_line(ui, l, false);
        }
    });
}

/// Variables of the test that steps before the first one fill, and that those that run use.
fn lost_variables(steps: &[Step], from: &[usize], to: Option<&Vec<usize>>) -> Vec<String> {
    fn walk<'a>(steps: &'a [Step], at: &[usize], out: &mut Vec<(Vec<usize>, &'a Step)>) {
        for (i, s) in steps.iter().enumerate().filter(|(_, s)| !s.disabled) {
            let path = [at, &[i]].concat();
            out.push((path.clone(), s));
            walk(&s.children, &path, out);
        }
    }
    let mut all = Vec::new();
    walk(steps, &[], &mut all);
    let runs = |p: &Vec<usize>| p[..] >= *from && to.is_none_or(|t| p <= t || p.starts_with(t));
    let mut out: Vec<String> = Vec::new();
    for (path, s) in all.iter().filter(|(p, _)| p[..] < *from) {
        let Kind::SetVariable(name) = &s.kind else { continue };
        if s.fields.first().is_some_and(|f| !f.is_local()) || from.starts_with(path) {
            continue;
        }
        let written = format!(".variables.{}", name.to_lowercase());
        let uses = |s: &Step| s.fields.iter().enumerate().any(|(i, f)| match f.format {
            Format::Column => f.is_local() && f.variable().is_some_and(|v| v.eq_ignore_ascii_case(name)),
            Format::Variable => f.is_local() && f.value.eq_ignore_ascii_case(name) && !(i == 0 && matches!(s.kind, Kind::SetVariable(_))),
            Format::Code | Format::Snippet => f.value.to_lowercase().contains(&written),
            _ => false,
        });
        // The first thing that is done with it tells whether its old value matters.
        let first = all.iter().filter(|(p, _)| runs(p)).find(|(_, s)| uses(s) || matches!(&s.kind, Kind::SetVariable(n) if n.eq_ignore_ascii_case(name)));
        if first.is_some_and(|(_, s)| uses(s)) && !out.iter().any(|o| o.eq_ignore_ascii_case(name)) {
            out.push(name.clone());
        }
    }
    out
}

/// What was said when the editor was opened, that the runner does not know. A part of a test runs without what is only for whole ones.
fn run_orders(choices: &Choices, whole: bool) -> Vec<String> {
    let mut out = vec![];
    for (key, option) in [("pictures", "--pictures"), ("settings", "--settings"), ("on_error", "--on-error"), ("max_test", "--max-test")] {
        if let Some(v) = choices.get(key).filter(|v| choices.given(key) && !v.is_empty() && (whole || key != "max_test")) {
            out.extend([option.to_string(), v]);
        }
    }
    for (key, on, off) in [("close_windows", "--close-windows", "--keep-windows"), ("retry", "--retry", "--no-retry"), ("fill_map", "--fill-map", "--keep-map"), ("any_scale", "--any-scale", "--same-scale"), ("heal", "--heal", "--no-heal")] {
        let yes = choices.is(key, "yes");
        if !whole && !["fill_map", "any_scale", "heal"].contains(&key) {
            out.extend(yes.then(|| off.to_string()));
        } else if choices.given(key) {
            out.push(if yes { on } else { off }.to_string());
        }
    }
    if !whole {
        out.extend(["max_test", "max_run"].into_iter().filter(|k| choices.get(k).is_some_and(|v| v != "0")).flat_map(|k| [format!("--{}", k.replace('_', "-")), "0".into()]));
    }
    out
}

impl Studio {
    /// Port, seconds of calm and folder of the runs: next to the suite, as TestComplete.
    pub(super) fn run_setup(&self) -> (u16, u32, PathBuf) {
        #[cfg(test)]
        if let Some(s) = &self.running.test_setup {
            return s.clone();
        }
        let beside = self.session.suite.as_ref().map(|s| s.path.with_file_name("Log"));
        (runner::PORT, 3, beside.unwrap_or_else(|| "Log".into()))
    }

    /// Names of the groups and of the test chosen in the tree.
    fn chosen_names(&self) -> Option<(usize, Vec<String>, bool)> {
        self.names_of(self.chosen.as_ref()?)
    }

    /// Names of the groups and of the test, and whether it is enabled.
    pub(super) fn names_of(&self, chosen: &Chosen) -> Option<(usize, Vec<String>, bool)> {
        let suite = self.session.suite.as_ref()?;
        let (p, path) = match chosen {
            Chosen::Item(p, path) => (p, path.clone()),
            // Where it runs, better one that is enabled.
            Chosen::Keyword(p, i) => {
                let project = suite.projects.get(*p)?;
                let places = project.entries_of(project.keywords.get(*i)?);
                let on = |path: &Vec<usize>| (1..=path.len()).all(|n| project.item(&path[..n]).is_some_and(|i| i.is_enabled()));
                (p, places.iter().find(|x| on(x)).or(places.first())?.clone())
            }
            _ => return None,
        };
        let path = &path;
        let project = suite.projects.get(*p)?;
        let items: Vec<&TestItem> = (1..=path.len()).filter_map(|n| project.item(&path[..n])).collect();
        Some((*p, items.iter().map(|i| i.name.clone()).collect(), items.iter().all(|i| i.is_enabled())))
    }

    /// A test that the plan does not run, by itself: what runs, its name and whether it has parameters.
    fn alone(&self, chosen: &Chosen) -> Option<(Scope, String, bool)> {
        let projects = &self.session.suite.as_ref()?.projects;
        let test = |p: usize, l: &suite::Listed| {
            let given = self.session.test_now(&l.path).is_some_and(|t| !t.parameters.is_empty());
            (Scope::Keyword(p, l.name.clone()), l.name.clone(), given)
        };
        match chosen {
            Chosen::Keyword(p, i) => Some(test(*p, projects.get(*p)?.keywords.get(*i)?)),
            Chosen::Item(p, path) => {
                let project = projects.get(*p)?;
                match project.target(project.item(path)?)? {
                    suite::Target::Keyword(l) => Some(test(*p, l)),
                    suite::Target::Routine(l, name) => Some((Scope::Routine(*p, l.name.clone(), name.into()), name.into(), false)),
                    suite::Target::Scenarios(f, one) => Some((Scope::Scenarios(*p, f.into(), one.map(Into::into)), one.unwrap_or(f).into(), false)),
                    suite::Target::Tags(_) => None,
                }
            }
            _ => None,
        }
    }

    /// It has been told to end, and has not done it yet.
    pub(super) fn stopping(&self) -> bool {
        self.running.run.as_ref().is_some_and(Run::stopping)
    }

    pub(super) fn busy(&self) -> bool {
        self.running.run.as_ref().is_some_and(|r| r.end.is_none())
    }

    #[cfg(all(test, feature = "own"))]
    pub(super) fn chosen_names_for_tests(&self) -> Scope {
        let (p, names, _) = self.chosen_names().unwrap();
        Scope::Test(p, names)
    }

    #[cfg(test)]
    pub(super) fn begun_for_tests(&self) -> bool {
        self.running.run.as_ref().is_some_and(Run::begun)
    }

    #[cfg(test)]
    pub(super) fn last_status(&mut self, s: Status) {
        self.running.status = Some(s);
    }

    /// Where the run in progress leaves its results.
    pub(super) fn results_in_progress(&self) -> Option<PathBuf> {
        self.running.run.as_ref().filter(|r| r.end.is_none()).map(|r| r.results.clone())
    }

    pub(super) fn running_end(&self) -> Option<End> {
        self.running.run.as_ref()?.end.clone()
    }

    pub(super) fn tell_run(&mut self, order: &str) {
        if let Some(r) = self.running.run.as_mut().filter(|r| r.end.is_none()) {
            r.tell(order);
        }
    }

    /// Stops it at its next step, to go on afterwards.
    pub(super) fn pause_run(&mut self) {
        self.running.pausing = true;
        self.tell_run("pause");
    }

    pub(super) fn stop_run(&mut self) {
        if let Some(r) = self.running.run.as_mut().filter(|r| r.end.is_none()) {
            r.stop();
        }
    }

    /// Runs what the button of the bar says.
    pub(super) fn run_target(&mut self) {
        match self.target() {
            Some(c) => self.run_this(&c),
            None => self.message = Some((false, t!("Open a suite first").into())),
        }
    }

    /// Runs the test or the project that is being seen.
    pub(super) fn run_chosen(&mut self) {
        match self.chosen.clone() {
            Some(c) => self.run_this(&c),
            None => self.message = Some((false, t!(NOTHING_TO_RUN).into())),
        }
    }

    pub(super) fn run_this(&mut self, chosen: &Chosen) {
        if self.busy() {
            self.message = Some((false, t!("There is already a run in progress: stop it first").into()));
            return;
        }
        match self.names_of(chosen) {
            Some((p, names, true)) => {
                let title = tf!("Only {}", names.last().map_or("", |n| n));
                self.start_run(Scope::Test(p, names), title);
            }
            // Out of the plan, as TestComplete does with any test of its tree.
            _ if self.alone(chosen).is_some() => {
                let Some((scope, name, given)) = self.alone(chosen) else { return };
                self.start_run(scope, tf!("Only {}", name));
                if given && (self.busy() || self.running.later.is_some()) {
                    self.message = Some((true, t!("It runs out of the plan: its parameters have their default values").into()));
                }
            }
            Some(_) => self.message = Some((false, t!("It is disabled: enable it to run it").into())),
            None if *chosen == Chosen::Suite => self.start_run(Scope::Suite, t!("The whole suite").into()),
            None if matches!(chosen, Chosen::Project(_)) => {
                let Chosen::Project(p) = chosen else { return };
                let name = self.session.suite.as_ref().and_then(|s| s.projects.get(*p)).map(|p| p.name.clone()).unwrap_or_default();
                self.start_run(Scope::Project(*p), tf!("The project {name}"; name = name));
            }
            None => self.message = Some((false, t!(NOTHING_TO_RUN).into())),
        }
    }

    pub(super) fn run_part_or_say(&mut self, only: bool) {
        self.message = None;
        if let Err(e) = self.run_part(only) {
            self.message = Some((false, e));
        }
    }

    /// Runs the test from the chosen step, or only the chosen ones, in the program that is already open.
    pub(super) fn run_part(&mut self, only: bool) -> Result<(), String> {
        if self.busy() {
            return Err(t!("There is already a run in progress: stop it first").into());
        }
        let ((file, _), steps) = (self.test.clone().ok_or(t!("open a test first"))?, self.selection().ok_or(t!("choose a step first"))?);
        let (project, names, _) = self.chosen_names().ok_or(t!("It is an auxiliary test: it is not in the plan. Do it from one that uses it"))?;
        let test = self.session.test(&file).ok_or(t!("that test is no longer there"))?;
        let at = |i: usize| [&steps.parent[..], &[i]].concat();
        let (from, last) = (at(steps.range.start), at(steps.range.end - 1));
        let above = (1..from.len()).filter_map(|n| test.step(&from[..n]));
        for s in above {
            if matches!(s.kind, Kind::While | Kind::For | Kind::DataLoop(_)) {
                return Err(t!("It is inside a loop: begin at the loop").into());
            }
            if s.disabled {
                return Err(t!("It is inside a disabled step").into());
            }
        }
        if test.step(&from).is_some_and(|s| s.disabled) {
            return Err(t!("That step is disabled").into());
        }
        let lost = lost_variables(&test.steps, &from, if only { Some(&last) } else { None });
        let program = self.session.program(project).ok_or(t!("The project has no map that says which program is tested"))?;
        let process = match runner::processes_of(&program)[..] {
            [p] => p,
            [] => return Err(tf!("{program} is not open: open it and leave it where that step begins"; program = program)),
            _ => return Err(tf!("{program} is open several times: leave only one"; program = program)),
        };
        let n = self.step_rows().iter().find(|r| r.path == from).map_or(0, |r| r.number);
        let test = names.last().cloned().unwrap_or_default();
        let title = match (only, steps.range.len()) {
            (true, 1) => tf!("Only the step {n} of {test}"; n = n, test = test),
            (true, k) => tf!("{k} steps of {test}, from {n}"; k = k, test = test, n = n),
            _ => tf!("{test} from step {n}"; test = test, n = n),
        };
        self.start_run(Scope::Part { project, names, from, to: only.then_some(last), process }, title);
        if self.message.is_none() && !lost.is_empty() {
            self.message = Some((false, tf!("Note: {} with the initial value. Steps that were skipped filled it", lost.join(", "))));
        }
        Ok(())
    }

    /// What can be run from here: with its name, and whether it is enabled.
    pub(super) fn scopes(&self) -> Vec<(Scope, String, bool)> {
        let Some(suite) = &self.session.suite else { return vec![] };
        let chosen = self.chosen_names();
        let test = chosen.as_ref().map(|(p, names, on)| (Scope::Test(*p, names.clone()), tf!("Only {}", names.last().map_or("", |n| n)), *on));
        let project = chosen.as_ref().map(|c| c.0).or(self.test.as_ref().map(|t| t.1)).or(if let Some(Chosen::Project(p)) = self.chosen { Some(p) } else { None });
        let project = project.and_then(|p| Some((Scope::Project(p), tf!("The project {}", suite.projects.get(p)?.name), true)));
        [test, project, Some((Scope::Suite, t!("The whole suite").into(), true))].into_iter().flatten().collect()
    }

    /// The whole suite, or the project of what is open.
    pub(super) fn run_whole(&mut self, suite: bool) {
        // Of a script, a table or any other part, its project; from a log, that of the last thing opened.
        let p = match &self.chosen {
            Some(Chosen::Project(p) | Chosen::Item(p, _) | Chosen::Keyword(p, _) | Chosen::Part(p, ..) | Chosen::Extra(p, _) | Chosen::Map(p)) => Some(*p),
            _ => match self.target() {
                Some(Chosen::Project(p) | Chosen::Item(p, _) | Chosen::Keyword(p, _)) => Some(p),
                _ => None,
            },
        };
        if self.busy() {
            self.message = Some((false, t!("There is already a run in progress: stop it first").into()));
            return;
        }
        match p.and_then(|p| Some((p, self.projects().get(p)?.name.clone()))) {
            _ if suite => self.start_run(Scope::Suite, t!("The whole suite").into()),
            Some((p, name)) => self.start_run(Scope::Project(p), tf!("The project {name}"; name = name)),
            None => self.message = Some((false, t!("Choose a project, or something of it, first").into())),
        }
    }

    /// What is done at the first error.
    pub(super) fn on_error(&self) -> &'static str {
        let now = self.run_choices().get("on_error").unwrap_or_default();
        ON_ERROR.iter().find(|o| o.0.eq_ignore_ascii_case(&now)).unwrap_or(&ON_ERROR[0]).0
    }

    pub(super) fn pictures(&self) -> &'static str {
        let now = self.run_choices().get("pictures").unwrap_or_default();
        PICTURES.iter().find(|p| p.0.eq_ignore_ascii_case(&now)).map_or("errors", |p| p.0)
    }

    /// Folder of the last run made from here, when it has left something.
    pub(super) fn last_log(&self) -> Option<PathBuf> {
        self.running.run.as_ref().filter(|r| r.end.is_some()).map(|r| r.results.clone()).filter(|_| self.running.left)
    }

    /// Report of the last run made from here.
    pub(super) fn last_report(&self) -> Option<PathBuf> {
        self.running.run.as_ref().filter(|r| r.end.is_some()).map(|r| r.results.join("report.html")).filter(|r| r.is_file())
    }

    /// Opens the panel, also for the captures.
    pub fn show_run(&mut self) {
        self.show_low(low_ui::Low::Run);
    }

    pub(super) fn start_run(&mut self, scope: Scope, title: String) {
        let Some(suite) = &self.session.suite else { return };
        let project = match &scope { Scope::Suite => None, Scope::Project(p) | Scope::Test(p, _) | Scope::Scenarios(p, ..) | Scope::Routine(p, ..) | Scope::Keyword(p, _) | Scope::Part { project: p, .. } => Some(*p) };
        let first: Vec<String> = [Some(self.stops_told()), self.running.stopped.then(|| "pause".into()), (!self.recent.no_front).then(|| "aside".into())].into_iter().flatten().collect();
        let last = if self.running.physical && scope.of_tests() { vec!["--input".into(), "physical".into()] } else { vec![] };
        let options = runner::options(suite, &scope).map(|o| (o, last));
        self.launch(options, scope.of_tests(), project, title, &first);
        self.running.pausing = self.running.stopped && self.busy();
    }

    /// The last run of here, for the agents.
    pub(super) fn ran(&self) -> (u16, Option<openguitest_studio::agents::Ran>) {
        let port = self.running.run.as_ref().filter(|r| r.end.is_none()).and_then(Run::port).unwrap_or(self.run_setup().0);
        (port, self.running.run.as_ref().map(|r| openguitest_studio::agents::Ran {
            title: self.running.title.clone(), suite: self.running.suite.clone(), results: r.results.clone(), begun: r.begun(), end: r.end.clone(), output: r.output(), agent: self.running.agent,
        }))
    }

    /// Runs what those options say: some go before those of the settings, and the others, after them, count more. `whole`, whole tests; `project`, when it is only of one; `first`, its first orders.
    pub(super) fn launch(&mut self, options: Result<(Vec<String>, Vec<String>), String>, whole: bool, project: Option<usize>, title: String, first: &[String]) {
        if !self.commit_all() {
            return;
        }
        // What runs is what is on the disk.
        if !self.session.modified().is_empty() {
            self.running.later = Some(Later { options, whole, project, title, first: first.to_vec() });
            return;
        }
        let Some(suite) = &self.session.suite else { return };
        let (port, calm, mut results) = self.run_setup();
        // What is run of a project goes with it.
        if let Some(p) = project.and_then(|p| suite.projects.get(p)).filter(|_| results == suite.path.with_file_name("Log")) {
            results = p.path.with_file_name("Log");
        }
        // The agent of the program only listens to one at a time.
        self.inspecting.leave();
        openguitest_studio::agents::app::release();
        let choices = self.run_choices();
        let started = options
            .map(|(mut out, last)| {
                // The rest is in the settings of the runner. The results are read from the junit and from the log, whatever they say.
                let mut wanted = formats(&choices.get("formats").unwrap_or_else(|| "tclog,html,junit".into()));
                wanted.extend(["tclog", "junit"].into_iter().filter(|f| !wanted.contains(f)).collect::<Vec<_>>());
                out.extend(["--formats".into(), wanted.join(",")]);
                out.extend(run_orders(&choices, whole));
                out.extend(last);
                out
            })
            .and_then(|o| Run::start(&self.session.settings, &suite.path, &o, &results, port, calm, first));
        match started {
            Ok(run) => {
                self.message = None;
                self.running.suite = suite.path.clone();
                self.running.title = title;
                self.running.run = Some(run);
                (self.running.pausing, self.running.agent) = (false, false);
                self.show_low(low_ui::Low::Run);
                self.running.status = None;
                self.running.picture = None;
                self.running.results.clear();
                self.running.failures.clear();
                self.running.left = false;
            }
            Err(e) => self.message = Some((false, tf!("Not run: {e}"; e = e))),
        }
    }

    /// What runs is what is on the disk: with changes, it is asked whether they are saved.
    pub(super) fn later_window(&mut self, ctx: &egui::Context) {
        let Some(later) = self.running.later.take() else { return };
        let files = self.session.modified();
        let home = self.session.home();
        // With the keyboard on a button, it is of that one.
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter)) && ctx.memory(|m| m.focused().is_none());
        let (mut save, mut cancel) = (enter, false);
        let head = dialog_ui::Head { icon: icon::SAVE, shade: look().accent, title: t!("Save and run?"), about: t!("What is on the disk is run, and there are changes that are not there") };
        let (_, leave) = dialog_ui::dialog(ctx, "save and run", 520.0, head, |ui| {
            dialog_ui::files(ui, &files, home.as_deref());
            dialog_ui::foot(ui, |_| {}, |ui| {
                save |= ui.add(dialog_ui::main(t!("Save and run"))).clicked();
                cancel |= ui.add(dialog_ui::other(t!("Cancel"))).clicked();
            });
        });
        if save && !cancel {
            // What was going to be said of the run.
            let said = self.message.take().filter(|m| m.0);
            self.save_all(None);
            // If it could not be saved, that is what is said.
            if self.session.modified().is_empty() {
                self.launch(later.options, later.whole, later.project, later.title, &later.first);
                if self.busy() {
                    self.message = self.message.take().or(said);
                }
            }
        } else if !cancel && !leave {
            self.running.later = Some(later);
        }
    }

    /// Every frame: what the thread has found out, and whether the run has ended.
    pub(super) fn follow_run(&mut self, ctx: &egui::Context) {
        let own = self.running.run.as_ref().filter(|r| r.end.is_none()).and_then(Run::port);
        self.running.port.store(own.unwrap_or(self.run_setup().0), Ordering::Relaxed);
        // The tests only ask when they open the panel: someone may be running something.
        let shown = self.low() == Some(low_ui::Low::Run);
        let wanted = shown || !cfg!(test);
        self.running.looking.store(shown, Ordering::Relaxed);
        let quick = self.busy() && (self.has_stops() || self.running.pausing || self.halted().is_some());
        self.running.quick.store(quick, Ordering::Relaxed);
        if wanted && self.running.news.is_none() {
            let (send, receive) = channel();
            let alive = Arc::new(AtomicBool::new(true));
            let (ctx, on, looking, quick, port) = (ctx.clone(), alive.clone(), self.running.looking.clone(), self.running.quick.clone(), self.running.port.clone());
            std::thread::spawn(move || {
                let mut last = None;
                let mut taken = std::time::Instant::now();
                while on.load(Ordering::Relaxed) {
                    let port = port.load(Ordering::Relaxed);
                    let status = runner::status(port);
                    let look = looking.load(Ordering::Relaxed);
                    let hurry = quick.load(Ordering::Relaxed);
                    let due = !hurry || taken.elapsed() > Duration::from_secs(1) || status.as_ref().map(|s| &s.paused) != last.as_ref().map(|s: &Status| &s.paused);
                    let picture = status.as_ref().filter(|s| look && !s.ended && due).and_then(|_| runner::picture(port));
                    if picture.is_some() {
                        taken = std::time::Instant::now();
                    }
                    let changed = status != last || picture.is_some();
                    last.clone_from(&status);
                    if changed {
                        if send.send(News { status, picture }).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                    }
                    // The panel may be opened meanwhile.
                    for _ in 0..if hurry { 1 } else if look { 8 } else { 32 } {
                        std::thread::sleep(Duration::from_millis(125));
                        if looking.load(Ordering::Relaxed) != look || quick.load(Ordering::Relaxed) != hurry || !on.load(Ordering::Relaxed) {
                            break;
                        }
                    }
                }
            });
            self.running.news = Some(receive);
            self.running.alive = alive;
        } else if !wanted && self.running.news.is_some() {
            self.running.alive.store(false, Ordering::Relaxed);
            self.running.news = None;
        }
        let news: Vec<News> = self.running.news.iter().flat_map(|n| n.try_iter()).collect();
        for n in news {
            // Between two tests it may not answer: what it said last stays, but only while it runs.
            if n.status.is_some() || !self.busy() {
                self.running.status = n.status;
            }
            if let Some((w, h, pixels)) = n.picture {
                let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels);
                match &mut self.running.picture {
                    Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                    None => self.running.picture = Some(ctx.load_texture("app", image, egui::TextureOptions::LINEAR)),
                }
            }
        }
        if self.busy() {
            ctx.request_repaint_after(Duration::from_millis(500));
            let run = self.running.run.as_mut().unwrap();
            if let Some(end) = run.poll() {
                // The runner closes without a last word. When it did not begin, what is known is of the other run.
                if !matches!(end, End::Busy(_)) {
                    self.running.status = None;
                }
                // One that is closed while it runs may leave nothing that can be read.
                self.running.left = openguitest_studio::log::Past::read(&run.results).is_some();
                let file = run.results.join("junit.xml");
                self.running.results = if file.is_file() { trace::read(&file).unwrap_or_default() } else { vec![] };
                self.running.failures = self.running.results.iter().enumerate()
                    .flat_map(|(test, r)| r.errors().into_iter().map(move |line| Failure { test, line })).collect();
                self.note_runs();
                // The runner may have written in them.
                if !self.run_choices().is("fill_map", "no") && self.session.forget_maps() {
                    self.catalog = None;
                }
                // What it has left is what is wanted to be seen. One that did not begin has nothing.
                if let Some(folder) = self.last_log() {
                    self.keep_tab();
                    self.open_log(&folder);
                }
            }
        }
    }

    pub(super) fn run_panel(&mut self, ui: &mut Ui) {
        let mine = self.busy() && self.running.run.as_ref().is_some_and(|r| r.begun());
        let live = self.running.status.clone().filter(|s| !s.ended);
        let (state, shade) = match (&self.running.run, &live) {
            (Some(r), _) if r.stopping() => (t!("Stopping: it writes what it has…").into(), look().warn),
            (Some(r), _) if r.end.is_none() && !r.begun() && self.halted().is_none() => (t!("Checking that there is no other run…").to_string(), look().dim),
            (Some(r), None) if r.end.is_none() => (t!("Starting…").into(), look().dim),
            (_, Some(s)) => {
                let who = if mine { String::new() } else { t!("Another run in progress · ").into() };
                if let Some(h) = self.halt_shown() {
                    let at = match h.stack.last() { Some(runner::Here::Step(t, _)) => t.clone(), Some(runner::Here::Line(r, n)) => tf!("{r}, line {n}"; r = r, n = n), None => String::new() };
                    (tf!("Paused at {at}"; at = at), look().warn)
                } else if s.held {
                    (tf!("{who}{} · paused in test {} of {}", s.suite, s.number, s.total; who = who), look().warn)
                } else {
                (tf!("{who}{} · test {} of {}{} · {}", s.suite, s.number, s.total, if s.failed > 0 { tf!(" · {} with errors", s.failed) } else { String::new() }, time(s.total_seconds); who = who), if mine { look().strong } else { look().warn })
                }
            }
            (Some(r), None) => match r.end.as_ref().unwrap() {
                End::Done(true) => (tf!("{}: everything right, {}", self.running.title, plan_ui::count(self.running.results.len(), "test", "tests")), look().good),
                End::Done(false) => {
                    let bad = self.running.results.iter().filter(|r| !r.errors().is_empty()).count();
                    let skipped = self.running.results.iter().filter(|r| r.skipped).count();
                    let left = if skipped > 0 { tf!(", {skipped} not run"; skipped = skipped) } else { String::new() };
                    (tf!("{}: {bad} of {} with errors{left}", self.running.title, plan_ui::count(self.running.results.len(), "test", "tests"); bad = bad, left = left), look().bad)
                }
                End::Busy(why) => (tf!("Not launched: {why}. Nothing was touched"; why = why), look().warn),
                End::Failed(why) => (tf!("It could not be run: {why}"; why = why), look().bad),
                End::Stopped if !self.running.left => (tf!("{}: stopped before it had any result", self.running.title), look().warn),
                End::Stopped => (tf!("{}: stopped", self.running.title), look().warn),
            },
            (None, None) => (t!("There is no run in progress").into(), look().dim),
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(state).font(FontId::new(16.0, theme::bold())).color(shade));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::tool(ui, icon::CLOSE, t!("Close¦button"), "", true) {
                    self.close_low();
                }
                if let Some(folder) = self.last_log() {
                    if ui.add(theme::main_button(icon::REPORT, t!("See the log"))).clicked() {
                        self.open_log(&folder);
                    }
                }
            });
        });
        if let Some(s) = &live {
            let part = s.finished.len() as f32 / s.total.max(1) as f32;
            ui.add(egui::ProgressBar::new(part).desired_height(4.0).fill(if s.failed > 0 { look().bad } else { look().good }));
        }
        ui.add_space(4.0);
        let room = ui.available_size();
        ui.horizontal_top(|ui| {
            let part = |ui: &mut Ui, width: f32, add: &mut dyn FnMut(&mut Ui)| {
                ui.allocate_ui_with_layout(egui::vec2(width, room.y), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(width);
                    add(ui);
                });
            };
            let tests = room.x * 0.32;
            let halted = self.halt_shown().is_some();
            part(ui, if halted { room.x * 0.27 } else { tests }, &mut |ui| if halted { self.halt_next(ui) } else { self.run_tests(ui, live.as_ref()) });
            ui.add_space(8.0);
            let Some(s) = &live else {
                let rest = ui.available_width();
                return part(ui, rest, &mut |ui| self.run_errors(ui));
            };
            // The picture takes what its height lets it, and the messages the rest.
            let picture = self.running.picture.as_ref().map(|t| (t.clone(), t.resolution_vec2()));
            let wide = picture.as_ref().map_or(0.0, |(_, size)| (room.y * size.x / size.y.max(1.0)).min(room.x * if halted { 0.2 } else { 0.36 }));
            let rest = ui.available_width() - wide - 14.0;
            if halted {
                let done = rest * 0.36;
                part(ui, rest - done - 14.0, &mut |ui| self.halt_values(ui));
                ui.add_space(8.0);
                part(ui, done, &mut |ui| self.halt_done(ui));
            } else {
                part(ui, rest, &mut |ui| run_log(ui, s));
            }
            if let Some((t, _)) = &picture {
                ui.add(egui::Image::new(t).max_size(egui::vec2(wide, room.y)).maintain_aspect_ratio(true).corner_radius(4.0));
            }
        });
    }

    /// Tests that have finished, and the one running.
    fn run_tests(&mut self, ui: &mut Ui, live: Option<&Status>) {
        let done: Vec<(String, usize, f64, bool)> = match live {
            Some(s) => s.finished.iter().map(|(n, e, t)| (n.clone(), *e, *t, false)).collect(),
            None => self.running.results.iter().map(|r| (format!("{} · {}", r.project, r.name), r.errors().len(), r.seconds, r.skipped)).collect(),
        };
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt("run tests").auto_shrink(false).stick_to_bottom(live.is_some()).show(ui, |ui| {
            for (name, errors, seconds, skipped) in &done {
                let mut line = Line::default();
                if *skipped {
                    line.plain(name, look().faint).small(t!("   not run¦row"), look().faint);
                    theme::row(ui, Row::flat(icon::DISABLE, look().faint, line));
                    continue;
                }
                line.plain(name, look().text);
                if *errors > 0 {
                    line.plain(&format!("   {errors} {}", if *errors == 1 { "error" } else { t!("errors") }), look().bad);
                }
                line.small(&format!("   {}", time(*seconds)), look().faint);
                theme::row(ui, if *errors > 0 { Row::flat(icon::FAILED, look().bad, line) } else { Row::flat(icon::DONE, look().good, line) });
            }
            if let Some(s) = live {
                let mut line = Line::default();
                let (symbol, shade, how) = if s.held { (icon::PAUSE, look().warn, t!("   paused")) } else { (icon::PLAY, look().accent, t!("   running")) };
                line.strong(&s.test, look().strong).small(how, shade);
                theme::row(ui, Row::flat(symbol, shade, line));
            }
        });
    }

    /// Errors of the run, each one leading to its step.
    fn run_errors(&mut self, ui: &mut Ui) {
        if self.running.failures.is_empty() {
            return;
        }
        ui.label(RichText::new(t!("Click an error to go to its step")).small().color(look().dim));
        let mut chosen = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt("run errors").auto_shrink(false).show(ui, |ui| {
            for (i, f) in self.running.failures.iter().enumerate() {
                let r = &self.running.results[f.test];
                let mut line = Line::default();
                line.plain(&r.log[f.line].text, look().text).small(&format!("   {}", r.name), look().faint);
                let done = theme::row(ui, Row::flat(icon::ERROR, look().bad, line));
                if done.response.clicked() {
                    chosen = Some(i);
                }
                done.response.on_hover_ui_at_pointer(|ui| {
                    ui.set_max_width(620.0);
                    ui.label(RichText::new(format!("{} · {}", r.project, r.name)).small().color(look().dim));
                    ui.label(&r.log[f.line].text);
                });
            }
        });
        if let Some(i) = chosen {
            if let Err(e) = self.go_to_error(i) {
                self.message = Some((false, e));
            }
        }
    }

    fn go_to_error(&mut self, i: usize) -> Result<(), String> {
        let f = self.running.failures.get(i).ok_or(t!("that error is no longer there"))?;
        let (result, line) = (self.running.results[f.test].clone(), f.line);
        self.session.suite.as_ref().filter(|s| file_id(&s.path) == file_id(&self.running.suite)).ok_or(t!("those errors are of another suite"))?;
        self.go_to_line(&result, line)
    }

    /// The step that a line of the log of a test is about.
    pub(super) fn go_to_line(&mut self, result: &TestResult, line: usize) -> Result<(), String> {
        let suite = self.session.suite.as_ref().ok_or(t!("no suite is open"))?;
        let p = suite.projects.iter().position(|p| p.name == result.project).ok_or(t!("the project is no longer in the suite"))?;
        let project = &suite.projects[p];
        fn find(items: &[TestItem], names: &str) -> Option<Vec<usize>> {
            items.iter().enumerate().find_map(|(i, item)| {
                if item.name == names {
                    return Some(vec![i]);
                }
                let rest = names.strip_prefix(&item.name)?.strip_prefix(" / ")?;
                find(&item.children, rest).map(|r| [&[i], &r[..]].concat())
            })
        }
        let path = find(&project.items, &result.name).ok_or(t!("the test is no longer in the project"))?;
        let found = match project.item(&path).and_then(|i| project.target(i)) {
            Some(Target::Keyword(k)) => trace::locate(project, &k.path, &result.log, line),
            _ => None,
        };
        // It may have happened in another test, called by this one.
        let own = found.as_ref().and_then(|f| project.target(project.item(&path)?).map(|t| matches!(t, Target::Keyword(k) if file_id(&k.path) == file_id(&f.file)))).unwrap_or(true);
        let called = found.as_ref().filter(|_| !own).and_then(|f| project.keywords.iter().position(|k| file_id(&k.path) == file_id(&f.file)));
        let text = result.log[line].text.clone();
        match called {
            Some(k) => {
                self.choose(Chosen::Keyword(p, k));
            }
            None => self.open_item(p, &path),
        }
        let steps = found.map(|f| f.steps).unwrap_or_default();
        self.step = steps.first().cloned();
        self.follow = self.step.is_some();
        self.message = Some((false, match steps.len() {
            0 => tf!("It is not known which step it is: {text}"; text = text),
            1 => text,
            n => tf!("It is one of {n} similar steps, this is the first one: {text}"; n = n, text = text),
        }));
        self.offer_from(result, line, steps.len() == 1);
        Ok(())
    }
}
