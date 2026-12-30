//! What somebody asks of a run with the buttons of its window: to wait between two steps, to go on, or to end it there.

use crate::report::{Level, Log};
use crate::runtime::Runtime;
use crate::status;
use crate::value::Res;
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How the log says it, and how those that did not run are told from those that another one stopped.
pub const ABORTED: &str = "aborted by the user";

#[derive(Default)]
struct State {
    /// It has to wait before its next step.
    pause: bool,
    /// It is waiting.
    waits: bool,
    /// It has to end, and nobody has seen it yet.
    stop: bool,
    /// It was asked to end at some time.
    aborted: bool,
}

#[derive(Default)]
pub struct Hold {
    state: Mutex<State>,
    signal: Condvar,
}

/// How it is, for its window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Now {
    Runs,
    /// It ends first the step that it is doing.
    Pausing,
    Paused,
    Stopping,
}

/// How this run is, and what its button does. With somebody that follows it step by step, as Studio, the pause is theirs.
pub fn now() -> Now {
    let hold = shared();
    match crate::debug::current().filter(|d| d.listens() && !hold.aborted()) {
        Some(d) => d.now(),
        None => hold.now(),
    }
}

pub fn turn() {
    match crate::debug::current().filter(|d| d.listens()) {
        Some(d) => d.turn(),
        None => shared().turn(),
    }
}

/// That of this run.
pub fn shared() -> Arc<Hold> {
    static SHARED: LazyLock<Arc<Hold>> = LazyLock::new(Arc::default);
    SHARED.clone()
}

impl Hold {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn now(&self) -> Now {
        let s = self.state();
        match () {
            _ if s.aborted => Now::Stopping,
            _ if s.waits => Now::Paused,
            _ if s.pause => Now::Pausing,
            _ => Now::Runs,
        }
    }

    /// Waits, or goes on.
    pub fn turn(&self) {
        let mut s = self.state();
        s.pause = !s.pause && !s.aborted;
        self.signal.notify_all();
    }

    pub fn stop(&self) {
        let mut s = self.state();
        (s.pause, s.stop, s.aborted) = (false, true, true);
        self.signal.notify_all();
    }

    /// Whether it has to end and has not done it yet.
    pub fn stops(&self) -> bool {
        self.state().stop
    }

    /// The same, once: what a test does to clean up afterwards still runs.
    pub fn take_stop(&self) -> bool {
        std::mem::take(&mut self.state().stop)
    }

    pub fn aborted(&self) -> bool {
        self.state().aborted
    }

    /// While it has to wait. How long it has been.
    fn wait(&self) -> Option<Duration> {
        let mut s = self.state();
        if !s.pause {
            return None;
        }
        let begun = Instant::now();
        s.waits = true;
        while s.pause {
            s = self.signal.wait(s).unwrap_or_else(|e| e.into_inner());
        }
        s.waits = false;
        Some(begun.elapsed())
    }
}

impl Log {
    /// Once it goes on: a handler of the messages would find it still waiting.
    pub fn paused(&self, time: Duration) {
        self.add(Level::Message, format!("paused by the user for {} s", time.as_secs()), "");
    }

    /// The time that somebody looks at a run that waits is not of the test.
    pub fn longer(&self, by: Duration) {
        for clock in [&self.until, &self.item, &self.project, &self.limit] {
            clock.set(clock.get().map(|t| t + by));
        }
        self.groups.borrow_mut().iter_mut().for_each(|g| g.1 += by);
    }
}

impl Runtime {
    /// Between two steps, or two lines: the only places where it waits. In the middle of one, the time of what it looks for would go by.
    pub fn between(&self) -> Res<()> {
        if self.log.hold.now() == Now::Pausing {
            let change = |action: String| status::with(|s| {
                s.action_begun = Instant::now();
                std::mem::replace(&mut s.action, action)
            });
            let before = change("paused by the user".into());
            crate::limit::counts(self, false);
            if let Some(time) = self.log.hold.wait() {
                self.log.longer(time);
                self.log.paused(time);
            }
            crate::limit::counts(self, true);
            change(before.unwrap_or_default());
        }
        self.over()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_until_it_is_told() {
        let hold = Arc::new(Hold::default());
        assert!(hold.now() == Now::Runs && hold.wait().is_none());
        hold.turn();
        assert_eq!(hold.now(), Now::Pausing);
        let own = hold.clone();
        let waits = std::thread::spawn(move || own.wait());
        while hold.now() != Now::Paused {
            std::thread::yield_now();
        }
        hold.turn();
        assert!(waits.join().unwrap().is_some() && hold.now() == Now::Runs);
        // Ending it also takes it out of a pause, and it is said once.
        hold.turn();
        let own = hold.clone();
        let waits = std::thread::spawn(move || own.wait());
        while hold.now() != Now::Paused {
            std::thread::yield_now();
        }
        hold.stop();
        assert!(waits.join().unwrap().is_some() && hold.now() == Now::Stopping);
        assert!(hold.stops() && hold.take_stop() && !hold.take_stop() && !hold.stops() && hold.aborted());
        // It does not wait again.
        hold.turn();
        assert_eq!(hold.now(), Now::Stopping);
    }
}
