//! The programs that are open in this session of Windows.

use std::path::Path;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcessId, GetExitCodeProcess, OpenProcess, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

fn session(pid: u32) -> Option<u32> {
    let mut id = 0;
    unsafe { ProcessIdToSessionId(pid, &mut id) }.ok().map(|()| id)
}

/// Name of a program, as the tests call it: without its extension.
pub fn name_of(file: &str) -> &str {
    let file = file.rsplit(['\\', '/']).next().unwrap_or(file);
    let cut = file.len().saturating_sub(4);
    if file.get(cut..).is_some_and(|e| e.eq_ignore_ascii_case(".exe")) { &file[..cut] } else { file }
}

/// Number and name of each one.
pub fn all() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list, &mut p).is_ok();
        while more {
            let end = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(p.szExeFile.len());
            out.push((p.th32ProcessID, name_of(&String::from_utf16_lossy(&p.szExeFile[..end])).to_string()));
            more = Process32NextW(list, &mut p).is_ok();
        }
        let _ = CloseHandle(list);
        let own = session(GetCurrentProcessId());
        out.retain(|(pid, _)| *pid != 0 && session(*pid) == own);
    }
    out
}

pub fn find(name: &str) -> Option<u32> {
    let name = name_of(name);
    all().into_iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(pid, _)| pid)
}

/// Whether it ends in that time. One that cannot be opened is no longer there, unless the list says so.
pub fn ends(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return !all().iter().any(|(p, _)| *p == pid) };
        let ended = WaitForSingleObject(h, time.as_millis().min(u32::MAX as u128 - 1) as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(h);
        ended
    }
}

/// Opens a program, and gives it and its number. It receives nothing of this one, not even where this one writes: whoever waits
/// for the end of what this one says would wait for that program too.
pub fn create(command: &str, folder: &Path, flags: u32) -> Result<(HANDLE, u32), String> {
    let mut command = command.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut info = PROCESS_INFORMATION::default();
    let folder = HSTRING::from(folder);
    unsafe {
        // Without its folder, Windows looks for it.
        CreateProcessW(
            PCWSTR::null(), Some(PWSTR(command.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(flags), None,
            if folder.is_empty() { PCWSTR::null() } else { PCWSTR(folder.as_ptr()) }, &startup, &mut info,
        ).map_err(|e| e.message())?;
        let _ = CloseHandle(info.hThread);
    }
    Ok((info.hProcess, info.dwProcessId))
}

/// A program opened here, to know how it ends.
pub struct Opened(HANDLE);

impl Opened {
    pub fn new(command: &str, folder: &Path, flags: u32) -> Result<Opened, String> {
        create(command, folder, flags).map(|(h, _)| Opened(h))
    }

    /// The code that it ends with, or nothing if it is still open after that time.
    pub fn code(&self, time: Duration) -> Option<u32> {
        let mut code = 0;
        unsafe {
            let ended = WaitForSingleObject(self.0, time.as_millis().min(u32::MAX as u128 - 1) as u32) == WAIT_OBJECT_0;
            (ended && GetExitCodeProcess(self.0, &mut code).is_ok()).then_some(code)
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub fn terminate(pid: u32) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid).map_err(|e| e.message())?;
        let done = TerminateProcess(h, 1).map_err(|e| e.message());
        WaitForSingleObject(h, 5000);
        let _ = CloseHandle(h);
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_says_how_it_ended() {
        let open = |command: &str| Opened::new(command, Path::new(""), 0x0800_0000);
        assert_eq!(open("cmd.exe /c exit 7").unwrap().code(Duration::from_secs(60)), Some(7));
        assert_eq!(open("ping -n 3 127.0.0.1").unwrap().code(Duration::ZERO), None);
        assert!(open("there-is-no-such-program.exe").is_err());
    }

    #[test]
    fn programs_by_their_name() {
        assert_eq!(["C:\\x\\A b.EXE", "a.bat", "x", "ñ.exe"].map(name_of), ["A b", "a.bat", "x", "ñ"]);
        let mut c = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(all().contains(&(c.id(), "PING".into())) || all().iter().any(|(p, n)| *p == c.id() && n.eq_ignore_ascii_case("ping")));
        assert!(find("Ping.exe").is_some() && !ends(c.id(), Duration::ZERO));
        terminate(c.id()).unwrap();
        assert!(ends(c.id(), Duration::ZERO));
        c.wait().unwrap();
    }
}
