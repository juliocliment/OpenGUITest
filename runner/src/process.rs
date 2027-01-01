//! The programs that are open in this session of Windows.

use std::path::Path;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::Security::{
    GetTokenInformation, IsWellKnownSid, LookupAccountSidW, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER, TokenUser, WinLocalServiceSid, WinLocalSystemSid, WinNetworkServiceSid,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcessId, GetExitCodeProcess, GetPriorityClass, GetProcessHandleCount, GetProcessTimes, IsWow64Process, OpenProcess, OpenProcessToken, PROCESS_CREATION_FLAGS, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, PROCESS_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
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
    #[cfg(test)]
    if let Some(all) = pretended::all() {
        return all;
    }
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
    alike(name).first().copied()
}

/// Those with a name, the first one that was opened before.
pub fn alike(name: &str) -> Vec<u32> {
    let name = name_of(name);
    let mut out: Vec<(u64, u32)> = all().into_iter().filter(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(pid, _)| (begun(pid), pid)).collect();
    // One that Windows does not let be looked at stays in its place.
    out.sort_by_key(|p| p.0);
    out.into_iter().map(|p| p.1).collect()
}

/// When it was opened, as Windows counts it, or 0.
fn begun(pid: u32) -> u64 {
    #[cfg(test)]
    if pretended::all().is_some() {
        return u64::from(pid) + pretended::LATER.get();
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let h = Handle(h);
        let mut t = [Default::default(); 4];
        let [begun, ended, kernel, user] = &mut t;
        if GetProcessTimes(h.0, begun, ended, kernel, user).is_err() { 0 } else { u64::from(t[0].dwHighDateTime) << 32 | u64::from(t[0].dwLowDateTime) }
    }
}

/// A process, and not another one that has its number later.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct One {
    pid: u32,
    begun: u64,
}

pub fn one(pid: u32) -> One {
    One { pid, begun: begun(pid) }
}

impl One {
    /// Its number, while it is open.
    pub fn open(self) -> Option<u32> {
        (!ends(self.pid, Duration::ZERO) && begun(self.pid) == self.begun).then_some(self.pid)
    }
}

/// One of those with a name, from 1.
pub fn nth(name: &str, index: usize) -> Option<u32> {
    alike(name).get(index.max(1) - 1).copied()
}

/// Which one it is among those with its name, from 1.
pub fn position(pid: u32) -> usize {
    let name = all().into_iter().find(|p| p.0 == pid).map(|p| p.1).unwrap_or_default();
    alike(&name).iter().position(|p| *p == pid).map_or(1, |i| i + 1)
}

/// The first one of that name that has windows of Java that can be seen from the inside.
pub fn with_java(name: &str) -> Option<u32> {
    alike(name).into_iter().find(|p| crate::java::seen_inside(*p))
}

/// Whether it ends in that time. One that cannot be opened is no longer there, unless the list says so.
pub fn ends(pid: u32, time: Duration) -> bool {
    #[cfg(test)]
    if let Some(all) = pretended::all() {
        return !all.iter().any(|p| p.0 == pid);
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return !all().iter().any(|(p, _)| *p == pid) };
        let ended = WaitForSingleObject(h, time.as_millis().min(u32::MAX as u128 - 1) as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(h);
        ended
    }
}

/// What can be asked to a program that is open, in lower case.
pub const KNOWN: [&str; 14] = ["sessionid", "system", "vmsize", "path", "commandline", "cpuusage", "fileversioninfo", "handlecount", "id", "memusage", "priority", "processtype", "threadcount", "username"];

#[derive(Debug, PartialEq)]
pub enum Said {
    Text(String),
    Number(i64),
    Truth(bool),
}

/// One of `KNOWN`, of a program that is open.
pub fn said(pid: u32, what: &str) -> Result<Said, String> {
    if what == "id" {
        return Ok(Said::Number(pid.into()));
    }
    #[cfg(test)]
    if pretended::all().is_some() {
        return pretended::said(pid, what);
    }
    if what == "sessionid" {
        let mut n = 0;
        unsafe { ProcessIdToSessionId(pid, &mut n) }.map_err(|e| e.message())?;
        return Ok(Said::Number(n.into()));
    }
    let open = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) };
    if what == "system" {
        // Some of its own ones cannot be looked at. Those that are not in the session of a person are certain; of the others, as `winlogon`, nobody says it.
        return match open.ok().and_then(|h| of_system(&Handle(h)).ok()) {
            Some(own) => Ok(Said::Truth(own)),
            None if matches!(said(pid, "sessionid"), Ok(Said::Number(n)) if n != 0) => Err("Windows does not let its account be seen".into()),
            None => Ok(Said::Truth(true)),
        };
    }
    let h = Handle(open.map_err(|e| e.message())?);
    let bad = |e: windows::core::Error| e.message();
    unsafe {
        Ok(match what {
            "path" => Said::Text(path_of(&h)?),
            "commandline" => Said::Text(command_line(&h)?),
            "cpuusage" => {
                // Between two moments: what it has worked, among all the processors.
                let worked = || {
                    let (mut a, mut b, mut kernel, mut user) = Default::default();
                    GetProcessTimes(h.0, &mut a, &mut b, &mut kernel, &mut user).map_err(bad)?;
                    let of = |t: windows::Win32::Foundation::FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
                    Ok::<u64, String>(of(kernel) + of(user))
                };
                let (begun, before) = (std::time::Instant::now(), worked()?);
                std::thread::sleep(Duration::from_millis(200));
                let (now, passed) = (worked()?, begun.elapsed());
                let all = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
                Said::Number(((now - before) as f64 / (passed.as_nanos() as f64 / 100.0) / all * 100.0).round() as i64)
            }
            "fileversioninfo" => Said::Text(version_of(&path_of(&h)?)?),
            "handlecount" => {
                let mut n = 0;
                GetProcessHandleCount(h.0, &mut n).map_err(bad)?;
                Said::Number(n.into())
            }
            "memusage" => {
                let mut m = PROCESS_MEMORY_COUNTERS::default();
                GetProcessMemoryInfo(h.0, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32).map_err(bad)?;
                Said::Number((m.WorkingSetSize / 1024) as i64)
            }
            // What the Task Manager calls the commit size.
            "vmsize" => {
                let mut m = PROCESS_MEMORY_COUNTERS::default();
                GetProcessMemoryInfo(h.0, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32).map_err(bad)?;
                Said::Number((m.PagefileUsage / 1024) as i64)
            }
            "priority" => Said::Number(GetPriorityClass(h.0).into()),
            "processtype" => {
                let mut narrow = Default::default();
                IsWow64Process(h.0, &mut narrow).map_err(bad)?;
                Said::Text(if narrow.as_bool() { "x86" } else { "x64" }.into())
            }
            "threadcount" => {
                let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(bad)?;
                let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
                let mut more = Process32FirstW(list, &mut p).is_ok();
                while more && p.th32ProcessID != pid {
                    more = Process32NextW(list, &mut p).is_ok();
                }
                let _ = CloseHandle(list);
                Said::Number(if more { p.cntThreads.into() } else { 0 })
            }
            "username" => Said::Text(owner_of(&h)?),
            _ => return Err("it is not known".into()),
        })
    }
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn path_of(h: &Handle) -> Result<String, String> {
    let (mut text, mut n) = ([0u16; 1024], 1024);
    unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(text.as_mut_ptr()), &mut n) }.map_err(|e| e.message())?;
    Ok(String::from_utf16_lossy(&text[..n as usize]))
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(process: HANDLE, class: i32, out: *mut core::ffi::c_void, length: u32, needed: *mut u32) -> i32;
}

/// Windows gives it in one piece: a `UNICODE_STRING` and, after it, its text.
fn command_line(h: &Handle) -> Result<String, String> {
    const COMMAND_LINE: i32 = 60;
    // Aligned as its first part needs.
    let mut room = vec![0u64; 8192];
    let mut needed = 0;
    let state = unsafe { NtQueryInformationProcess(h.0, COMMAND_LINE, room.as_mut_ptr().cast(), 65536, &mut needed) };
    if state < 0 {
        return Err(format!("Windows does not say it ({state:#x})"));
    }
    let bytes: Vec<u8> = room.iter().flat_map(|w| w.to_ne_bytes()).collect();
    let length = usize::from(u16::from_ne_bytes([bytes[0], bytes[1]]));
    let start = 16;
    let text = bytes.get(start..start + length).ok_or("its command line is too long")?;
    Ok(String::from_utf16_lossy(&text.chunks_exact(2).map(|c| u16::from_ne_bytes([c[0], c[1]])).collect::<Vec<_>>()))
}

/// `5.2.3668.0`, the version of a file.
fn version_of(file: &str) -> Result<String, String> {
    let file = HSTRING::from(file);
    unsafe {
        let mut none = 0;
        let size = GetFileVersionInfoSizeW(&file, Some(&mut none));
        let mut all = vec![0u8; size as usize];
        if size == 0 || GetFileVersionInfoW(&file, None, size, all.as_mut_ptr().cast()).is_err() {
            return Err("its file has no version".into());
        }
        let (mut at, mut length) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(all.as_ptr().cast(), windows::core::w!("\\"), &mut at, &mut length).as_bool() || at.is_null() {
            return Err("its file has no version".into());
        }
        let v = &*at.cast::<VS_FIXEDFILEINFO>();
        Ok(format!("{}.{}.{}.{}", v.dwFileVersionMS >> 16, v.dwFileVersionMS & 0xffff, v.dwFileVersionLS >> 16, v.dwFileVersionLS & 0xffff))
    }
}

/// Whether it is run by Windows itself, and not by a person: the accounts have another name in each language.
fn of_system(h: &Handle) -> Result<bool, String> {
    let bad = |e: windows::core::Error| e.message();
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(h.0, TOKEN_QUERY, &mut token).map_err(bad)?;
        let token = Handle(token);
        let mut room = vec![0u64; 64];
        let mut needed = 0;
        GetTokenInformation(token.0, TokenUser, Some(room.as_mut_ptr().cast()), 512, &mut needed).map_err(bad)?;
        let user = &*room.as_ptr().cast::<TOKEN_USER>();
        Ok([WinLocalSystemSid, WinLocalServiceSid, WinNetworkServiceSid].into_iter().any(|k| IsWellKnownSid(user.User.Sid, k).as_bool()))
    }
}

/// Whether a program has loaded one of those libraries.
pub fn has_loaded(pid: u32, names: &[&str]) -> bool {
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid).map(Handle) else { return false };
        let mut m = MODULEENTRY32W { dwSize: size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
        let mut more = Module32FirstW(list.0, &mut m).is_ok();
        while more {
            let name = String::from_utf16_lossy(&m.szModule[..m.szModule.iter().position(|c| *c == 0).unwrap_or(m.szModule.len())]);
            if names.iter().any(|n| name.eq_ignore_ascii_case(n)) {
                return true;
            }
            more = Module32NextW(list.0, &mut m).is_ok();
        }
        false
    }
}

/// The account that opened it, without its domain.
fn owner_of(h: &Handle) -> Result<String, String> {
    let bad = |e: windows::core::Error| e.message();
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(h.0, TOKEN_QUERY, &mut token).map_err(bad)?;
        let token = Handle(token);
        let mut room = vec![0u64; 64];
        let mut needed = 0;
        GetTokenInformation(token.0, TokenUser, Some(room.as_mut_ptr().cast()), 512, &mut needed).map_err(bad)?;
        let user = &*room.as_ptr().cast::<TOKEN_USER>();
        let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
        let (mut n, mut d, mut kind) = (256, 256, SID_NAME_USE::default());
        LookupAccountSidW(PCWSTR::null(), user.User.Sid, Some(PWSTR(name.as_mut_ptr())), &mut n, Some(PWSTR(domain.as_mut_ptr())), &mut d, &mut kind).map_err(bad)?;
        Ok(String::from_utf16_lossy(&name[..n as usize]))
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

/// In a test, the only programs that are open are those that it says, and what is opened is only written down.
#[cfg(test)]
pub mod pretended {
    use super::Said;
    use std::cell::RefCell;

    #[derive(Clone)]
    pub struct One {
        pub pid: u32,
        pub name: &'static str,
        pub path: &'static str,
    }

    thread_local! {
        /// How much later than the others those that are open have begun.
        pub static LATER: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        static OPEN: RefCell<Option<Vec<One>>> = const { RefCell::new(None) };
        static OPENED: RefCell<Option<Vec<(String, String)>>> = const { RefCell::new(None) };
    }

    pub fn open(all: &[One]) {
        OPEN.set(Some(all.to_vec()));
    }

    pub(super) fn all() -> Option<Vec<(u32, String)>> {
        OPEN.with_borrow(|o| Some(o.as_ref()?.iter().map(|p| (p.pid, p.name.to_string())).collect()))
    }

    pub(super) fn said(pid: u32, what: &str) -> Result<Said, String> {
        let one = OPEN.with_borrow(|o| o.iter().flatten().find(|p| p.pid == pid).cloned()).ok_or("it is not open")?;
        Ok(match what {
            "path" => Said::Text(one.path.into()),
            "processtype" => Said::Text("x64".into()),
            "commandline" => Said::Text(format!("\"{}\" -n", one.path)),
            "username" | "fileversioninfo" => Said::Text("1.2.3.4".into()),
            "system" => Said::Truth(false),
            _ => Said::Number(7),
        })
    }

    pub(super) fn terminate(pid: u32) -> Result<(), String> {
        OPEN.with_borrow_mut(|o| o.iter_mut().for_each(|o| o.retain(|p| p.pid != pid)));
        Ok(())
    }

    /// From now on nothing is opened.
    pub fn write_down() {
        OPENED.set(Some(vec![]));
    }

    /// The orders and the folders of what would have been opened.
    pub fn written() -> Vec<(String, String)> {
        OPENED.with_borrow(|o| o.clone().unwrap_or_default())
    }

    pub(super) fn opens(command: &str, folder: &std::path::Path) -> bool {
        OPENED.with_borrow_mut(|o| o.as_mut().map(|o| o.push((command.into(), folder.display().to_string()))).is_some())
    }
}

/// A program opened here, to know how it ends.
pub struct Opened(HANDLE);

impl Opened {
    pub fn new(command: &str, folder: &Path, flags: u32) -> Result<Opened, String> {
        #[cfg(test)]
        if pretended::opens(command, folder) {
            return Ok(Opened(HANDLE::default()));
        }
        create(command, folder, flags).map(|(h, _)| Opened(h))
    }

    /// The code that it ends with, or nothing if it is still open after that time.
    pub fn code(&self, time: Duration) -> Option<u32> {
        // One that has only been written down.
        #[cfg(test)]
        if self.0.is_invalid() {
            return Some(0);
        }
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
    #[cfg(test)]
    if pretended::all().is_some() {
        return pretended::terminate(pid);
    }
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid).map_err(|e| e.message())?;
        let done = TerminateProcess(h, 1).map_err(|e| e.message());
        WaitForSingleObject(h, 5000);
        let _ = CloseHandle(h);
        done
    }
}

/// The memory of a process in a file, for a debugger: the least, or all of it.
pub fn dump(pid: u32, file: &std::path::Path, full: bool) -> Result<(), String> {
    #[cfg(test)]
    if pretended::all().is_some() {
        return std::fs::write(file, format!("{pid} {full}")).map_err(|e| e.to_string());
    }
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::Win32::System::Threading::{PROCESS_DUP_HANDLE, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};
    use windows::core::{s, w};
    type Write = unsafe extern "system" fn(HANDLE, u32, HANDLE, u32, *const u8, *const u8, *const u8) -> i32;
    let why = |e: windows::core::Error| e.message();
    unsafe {
        let write = GetProcAddress(LoadLibraryW(w!("dbghelp.dll")).map_err(why)?, s!("MiniDumpWriteDump")).ok_or("dbghelp.dll cannot do it")?;
        let write: Write = std::mem::transmute(write);
        let process = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_DUP_HANDLE, false, pid).map_err(why)?;
        let begun = std::time::Instant::now();
        let done = loop {
            let tried = std::fs::File::create(file).map_err(|e| (false, e.to_string())).and_then(|f| {
                // 2 is all its memory, and 4, what it has open.
                let ok = write(process, pid, HANDLE(f.as_raw_handle()), if full { 2 | 4 } else { 0 }, std::ptr::null(), std::ptr::null(), std::ptr::null()) != 0;
                let e = windows::core::Error::from_thread();
                if ok { Ok(()) } else { Err((e.code() == windows::Win32::Foundation::ERROR_PARTIAL_COPY.to_hresult(), why(e))) }
            });
            match tried {
                // Its memory was changing, as when it has just been opened: a moment later it is still.
                Err((true, _)) if begun.elapsed() < Duration::from_secs(2) => std::thread::sleep(Duration::from_millis(50)),
                other => break other.map_err(|e| e.1),
            }
        };
        let _ = windows::Win32::Foundation::CloseHandle(process);
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This one, that is always open.
    #[test]
    fn what_windows_says_of_a_program() {
        let own = std::process::id();
        // The program of Windows that is always there, that nobody may look at.
        assert_eq!((said(4, "system"), said(own, "system")), (Ok(Said::Truth(true)), Ok(Said::Truth(false))));
        assert!(matches!(said(own, "vmsize"), Ok(Said::Number(n)) if n > 100) && matches!(said(own, "sessionid"), Ok(Said::Number(_))) && has_loaded(own, &["KERNEL32.DLL"]) && !has_loaded(own, &["clr.dll"]));
        // Its memory is not saved: Windows stops the rest of the program meanwhile, and one of its parts may have what is needed to end.
        assert!(dump(0, Path::new(""), false).is_err() && terminate(0).is_err());
        assert_eq!(["C:\\x\\A b.EXE", "a.bat", "x", "ñ.exe"].map(name_of), ["A b", "a.bat", "x", "ñ"]);
        let me = std::env::current_exe().unwrap().display().to_string();
        assert!(all().iter().any(|(p, n)| *p == own && n.eq_ignore_ascii_case(name_of(&me))) && nth(name_of(&me), position(own)) == Some(own) && !ends(own, Duration::ZERO));
        let text = |what: &str| match said(own, what).unwrap() { Said::Text(t) => t.to_lowercase(), n => panic!("{n:?}") };
        assert!(text("path").eq_ignore_ascii_case(&me) && text("commandline").contains(&name_of(&me).to_lowercase()) && text("processtype") == "x64" && !text("username").is_empty());
        for what in ["handlecount", "memusage", "threadcount", "priority"] {
            assert!(matches!(said(own, what), Ok(Said::Number(n)) if n > 0), "{what}");
        }
        assert!(matches!(said(own, "cpuusage"), Ok(Said::Number(0..=100))));
        assert!(Opened::new("there-is-no-such-program.exe", Path::new(""), 0x0800_0000).is_err());
    }

    #[test]
    #[ignore = "opens other programs"]
    fn the_memory_of_a_program_is_saved() {
        let mut c = std::process::Command::new("ping").args(["-n", "20", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let file = std::env::temp_dir().join(format!("guitest-dump-{}.dmp", std::process::id()));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let done = [false, true].map(|full| dump(c.id(), &file, full).map(|()| std::fs::read(&file).unwrap()));
        let _ = (c.kill(), c.wait(), std::fs::remove_file(&file));
        let [small, whole] = done.map(Result::unwrap);
        assert!(small.starts_with(b"MDMP") && whole.starts_with(b"MDMP") && whole.len() > small.len(), "{} {}", small.len(), whole.len());
        assert!(dump(0, &file, false).is_err());
    }

    #[test]
    #[ignore = "opens other programs"]
    fn a_program_says_how_it_ended() {
        let open = |command: &str| Opened::new(command, Path::new(""), 0x0800_0000);
        assert_eq!(open("cmd.exe /c exit 7").unwrap().code(Duration::from_secs(60)), Some(7));
        assert_eq!(open("ping -n 3 127.0.0.1").unwrap().code(Duration::ZERO), None);
        assert!(open("there-is-no-such-program.exe").is_err());
    }

    #[test]
    #[ignore = "opens other programs"]
    fn programs_by_their_name() {
        assert_eq!(["C:\\x\\A b.EXE", "a.bat", "x", "ñ.exe"].map(name_of), ["A b", "a.bat", "x", "ñ"]);
        let mut c = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(all().contains(&(c.id(), "PING".into())) || all().iter().any(|(p, n)| *p == c.id() && n.eq_ignore_ascii_case("ping")));
        let text = |what: &str| match said(c.id(), what).unwrap() { Said::Text(t) => t.to_lowercase(), n => panic!("{n:?}") };
        assert!(text("path").ends_with(r"\ping.exe") && text("commandline").contains("127.0.0.1") && text("fileversioninfo").split('.').count() == 4, "{} {}", text("path"), text("commandline"));
        assert_eq!((text("processtype"), text("username")), ("x64".into(), std::env::var("USERNAME").unwrap().to_lowercase()));
        for what in ["handlecount", "memusage", "threadcount", "priority"] {
            assert!(matches!(said(c.id(), what), Ok(Said::Number(n)) if n > 0), "{what}");
        }
        assert!(matches!(said(c.id(), "cpuusage"), Ok(Said::Number(0..=100))));
        assert!(find("Ping.exe").is_some() && !ends(c.id(), Duration::ZERO));
        terminate(c.id()).unwrap();
        assert!(ends(c.id(), Duration::ZERO));
        c.wait().unwrap();
    }
}
