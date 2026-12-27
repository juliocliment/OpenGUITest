//! Only one run at a time in a computer: the tests use the windows, the mouse and the files of all.

use openguitest_formats::NAME;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows::Win32::System::Threading::{CreateMutexW, INFINITE, ReleaseMutex, WaitForSingleObject};

/// The error when another run has the turn and this one does not want to wait.
pub const BUSY: &str = "Another run is in progress.";

pub struct Turn(HANDLE);

impl Turn {
    /// Without waiting, it has to be free for a while, `calm`: between two suites of a queue there are a few
    /// seconds without anybody.
    pub fn take(wait: bool, calm: Duration) -> Result<Turn, String> {
        // The one that is being developed does not wait for the one in use, nor stops it.
        let name = format!("Local\\{}{}", NAME, if cfg!(debug_assertions) { "-debug" } else { "" });
        let turn = Turn(unsafe { CreateMutexW(None, false, &windows::core::HSTRING::from(name)) }.map_err(|e| format!("the turn cannot be asked for: {e}"))?);
        // Abandoned: a run that was cut while it had it.
        let mine = |time| matches!(unsafe { WaitForSingleObject(turn.0, time) }, WAIT_OBJECT_0 | WAIT_ABANDONED);
        if !mine(0) {
            if !wait {
                return Err(BUSY.into());
            }
            println!("Another run is in progress: waiting for it to end.");
            if !mine(INFINITE) {
                return Err("the turn could not be waited for".into());
            }
        }
        let end = Instant::now() + calm;
        while !wait && Instant::now() < end {
            unsafe {
                let _ = ReleaseMutex(turn.0);
            }
            std::thread::sleep(Duration::from_millis(300));
            if !mine(0) {
                return Err(BUSY.into());
            }
        }
        Ok(turn)
    }
}

/// While it lasts, Windows neither sleeps nor turns the screen off, and so does not lock the session for being idle. No setting changes, and
/// it ends with the program even if it is cut. Somebody can still lock it.
pub struct Awake;

impl Awake {
    /// It belongs to this thread: it has to be the one of the whole run.
    pub fn keep() -> Awake {
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        Awake
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows says what this thread had asked for before.
    #[test]
    fn the_computer_is_awake_only_meanwhile() {
        let asked = || unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        let awake = Awake::keep();
        assert_eq!(asked(), ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
        drop(awake);
        assert_eq!(asked(), ES_CONTINUOUS);
        drop(Awake);
    }
}
