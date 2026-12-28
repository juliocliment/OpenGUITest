//! What the run is doing at each moment. The status window and the local API read it.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Instant;

pub struct Finished {
    pub test: String,
    pub errors: usize,
    pub seconds: f64,
}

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
    /// Warnings of the whole run, once it ends.
    pub warnings: usize,
    /// Last lines of the log.
    pub recent: VecDeque<String>,
    pub finished: Vec<Finished>,
}

static STATUS: Mutex<Option<Status>> = Mutex::new(None);

/// Runs with the status, if there is a run in progress.
pub fn with<T>(f: impl FnOnce(&mut Status) -> T) -> Option<T> {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(f)
}

pub fn begin(total: usize) {
    let now = Instant::now();
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Status {
        suite: String::new(), test: String::new(), action: String::new(), indicator: String::new(), hidden: false, action_begun: now, number: 0, total, passed: 0, failed: 0, errors: 0,
        begun: now, test_begun: now, pid: 0, program: String::new(), ended: false, warnings: 0, recent: VecDeque::new(), finished: vec![],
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

pub fn log(line: &str) {
    with(|s| {
        s.recent.push_back(line.chars().take(300).collect());
        if s.recent.len() > 60 {
            s.recent.pop_front();
        }
    });
}

pub fn error() {
    with(|s| s.errors += 1);
}

pub fn app(pid: u32, name: &str) {
    with(|s| (s.pid, s.program) = (pid, name.into()));
}
