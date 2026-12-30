//! What the run is doing at each moment. The status window and the local API read it.

use crate::report::{Entry, Level};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

pub struct Finished {
    pub test: String,
    pub errors: usize,
    pub seconds: f64,
}

/// A message of the log, as it was when it was written.
pub struct Note {
    /// Its number in the run, from 1. The tests that are repeated go on with it.
    pub number: u64,
    pub test: String,
    pub level: Level,
    /// Seconds from the beginning of its test.
    pub at: f64,
    pub text: String,
    pub detail: String,
    /// Where an error was: each keyword test and the position of its step, from 0.
    pub steps: Vec<(String, Vec<usize>)>,
}

/// How many messages are kept: a run of hours has to fit in memory.
const KEPT: usize = 10_000;

pub struct Status {
    pub suite: String,
    pub test: String,
    pub action: String,
    /// What the test says with `Indicator`, instead of the action, and whether it has hidden the window.
    pub indicator: String,
    pub hidden: bool,
    pub action_begun: Instant,
    pub number: usize,
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    /// Errors of the test in progress, so far.
    pub errors: usize,
    pub begun: Instant,
    pub test_begun: Instant,
    /// Process of the program, 0 when it is closed.
    pub pid: u32,
    /// Name of that process.
    pub program: String,
    pub ended: bool,
    /// Warnings so far.
    pub warnings: usize,
    /// Last lines of the log.
    pub recent: VecDeque<String>,
    pub finished: Vec<Finished>,
    /// The last messages of the log, with their numbers.
    pub notes: VecDeque<Note>,
    /// Folder where the results are left.
    pub results: PathBuf,
}

static STATUS: Mutex<Option<Status>> = Mutex::new(None);

/// Runs with the status, if there is a run in progress.
pub fn with<T>(f: impl FnOnce(&mut Status) -> T) -> Option<T> {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(f)
}

pub fn begin(total: usize) {
    let now = Instant::now();
    let mut status = STATUS.lock().unwrap_or_else(|e| e.into_inner());
    // Of the same run: what is repeated begins again, but not its log.
    let (notes, results) = status.take().map(|s| (s.notes, s.results)).unwrap_or_default();
    *status = Some(Status {
        suite: String::new(), test: String::new(), action: String::new(), indicator: String::new(), hidden: false, action_begun: now, number: 0, total, passed: 0, failed: 0, errors: 0,
        begun: now, test_begun: now, pid: 0, program: String::new(), ended: false, warnings: 0, recent: VecDeque::new(), finished: vec![], notes, results,
    });
}

pub fn test(suite: &str, test: &str) {
    with(|s| {
        s.suite = suite.into();
        s.test = test.into();
        s.action = "starting".into();
        s.number += 1;
        s.errors = 0;
        s.test_begun = Instant::now();
        s.action_begun = s.test_begun;
    });
}

pub fn result(errors: usize) {
    with(|s| {
        s.errors = 0;
        *(if errors == 0 { &mut s.passed } else { &mut s.failed }) += 1;
        s.finished.push(Finished { test: s.test.clone(), errors, seconds: s.test_begun.elapsed().as_secs_f64() });
    });
}

/// The text is only made when somebody is going to see it.
pub fn action(text: impl FnOnce() -> String) {
    with(|s| {
        let full = text();
        let text = full.strip_prefix("Aliases.").and_then(|t| t.strip_prefix(s.program.as_str())).and_then(|t| t.strip_prefix('.')).unwrap_or(&full).to_string();
        if s.action != text {
            s.action = text;
            s.action_begun = Instant::now();
        }
    });
}

pub fn log(e: &Entry) {
    with(|s| {
        s.recent.push_back(format!("{:.1} {:?} {}", e.at, e.level, e.text).chars().take(300).collect());
        if s.recent.len() > 60 {
            s.recent.pop_front();
        }
        s.warnings += usize::from(e.level == Level::Warning);
        let short = |t: &str| t.chars().take(4000).collect();
        s.notes.push_back(Note { number: s.notes.back().map_or(1, |n| n.number + 1), test: s.test.clone(), level: e.level, at: e.at, text: short(&e.text), detail: short(&e.detail), steps: e.steps.clone() });
        if s.notes.len() > KEPT {
            s.notes.pop_front();
        }
    });
}

/// Where the results of the run are left.
pub fn results(folder: &Path) {
    with(|s| s.results = std::path::absolute(folder).unwrap_or_else(|_| folder.into()));
}

pub fn error() {
    with(|s| s.errors += 1);
}

pub fn app(pid: u32, name: &str) {
    with(|s| (s.pid, s.program) = (pid, name.into()));
}
