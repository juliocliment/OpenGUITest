//! Cuts the scripts of the engines of Windows when their time is over. They ask nobody while they run, and in a loop that calls nothing of ours nobody else could.
//! It is the only thing that can be asked of them from another thread.

use crate::runtime::Runtime;
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Debug::ActiveScript::IActiveScript;
use windows::Win32::System::Threading::TerminateProcess;
use windows::Win32::System::Com::EXCEPINFO;
use windows::core::Interface;

/// `SCRIPTTHREADID_BASE`, of `activscp.h`: the one where the engine was made.
const BASE: u32 = -2i32 as u32;

/// How long something that has been cut is waited for, before cutting it again.
const AGAIN: Duration = Duration::from_millis(50);

/// Something that runs, by its place in memory: whoever puts it here takes it away before it is gone.
#[derive(Clone, Copy)]
pub enum Target {
    Script(usize),
    /// A runtime of Chakra, and how it is told not to go on.
    Chakra(usize, unsafe extern "system" fn(*mut c_void) -> u32),
    /// The one of Python: it is ended.
    Process(usize),
}

impl Target {
    pub fn cut(self) {
        unsafe {
            match self {
                Target::Script(at) => {
                    let at = at as *mut c_void;
                    if let Some(script) = IActiveScript::from_raw_borrowed(&at) {
                        let _ = script.InterruptScriptThread(BASE, &EXCEPINFO::default(), 0);
                    }
                }
                Target::Chakra(runtime, disable) => drop(disable(runtime as *mut c_void)),
                Target::Process(handle) => drop(TerminateProcess(HANDLE(handle as *mut c_void), 1)),
            }
        }
    }
}

#[derive(Default)]
struct State {
    end: Option<Instant>,
    /// Something has been cut, and nobody has asked yet.
    cut: bool,
    running: Vec<Target>,
}

type Shared = Arc<(Mutex<State>, Condvar)>;

/// Those of every thread, for who asks from another one that the run ends.
static ALL: Mutex<Vec<Weak<(Mutex<State>, Condvar)>>> = Mutex::new(Vec::new());

thread_local! {
    static CLOCK: RefCell<Option<Shared>> = const { RefCell::new(None) };
}

fn held(all: &Shared) -> MutexGuard<'_, State> {
    all.0.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whoever watches the time, if there is anybody.
fn watch(all: Shared) {
    let mut s = held(&all);
    loop {
        s = match s.end.map(|t| t.saturating_duration_since(Instant::now())) {
            None => all.1.wait(s).unwrap_or_else(|e| e.into_inner()),
            Some(t) if t.is_zero() => {
                s.running.iter().for_each(|t| t.cut());
                // It may have been about to begin, and then Windows forgets it: again until it ends, that is when nobody is running.
                (s.end, s.cut) = ((!s.running.is_empty()).then(|| Instant::now() + AGAIN), true);
                s
            }
            Some(t) => all.1.wait_timeout(s, t).unwrap_or_else(|e| e.into_inner()).0,
        };
    }
}

fn change(what: impl FnOnce(&mut State)) {
    CLOCK.with_borrow_mut(|c| {
        let all = c.get_or_insert_with(|| {
            let all = Shared::default();
            ALL.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::downgrade(&all));
            let own = all.clone();
            std::thread::spawn(move || watch(own));
            all
        });
        what(&mut held(all));
        all.1.notify_all();
    });
}

/// While it lives, what runs is cut when the time of the test or of the run is over.
pub struct Running;

impl Running {
    pub fn new(rt: &Runtime, target: Target) -> Running {
        let end = end(rt);
        change(|s| {
            s.running.push(target);
            s.end = end;
        });
        Running
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        change(|s| {
            s.running.pop();
            if s.running.is_empty() {
                s.end = None;
            }
        });
    }
}

fn end(rt: &Runtime) -> Option<Instant> {
    [rt.log.until.get(), rt.log.limit.get()].into_iter().flatten().min()
}

/// While somebody looks at a pause, the time does not count.
pub fn counts(rt: &Runtime, yes: bool) {
    change(|s| s.end = if yes && !s.running.is_empty() { end(rt) } else { None });
}

/// The run is over, and nothing answers to the scripts any more: one that catches its errors and does not end is cut.
pub fn soon() {
    let soon = Instant::now() + Duration::from_secs(1);
    change(|s| s.end = Some(s.end.map_or(soon, |e| e.min(soon))));
}

/// Somebody wants the run to end. A script that calls something of ours knows it then; one in a loop that calls nothing is cut.
pub fn all_soon() {
    let soon = Instant::now() + Duration::from_secs(1);
    for all in ALL.lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(Weak::upgrade) {
        let mut s = held(&all);
        if !s.running.is_empty() {
            s.end = Some(s.end.map_or(soon, |e| e.min(soon)));
        }
        all.1.notify_all();
    }
}

/// Whether something has been cut, once.
pub fn was_cut() -> bool {
    let mut cut = false;
    change(|s| cut = std::mem::take(&mut s.cut));
    cut
}
