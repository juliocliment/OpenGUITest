//! What Windows knows of the programs that are open. Nothing is asked to them, so it does not matter whether they answer.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, RECT};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcessId, GetGuiResources, GetProcessHandleCount, GetProcessTimes, IsWow64Process, OpenProcess, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsWindowVisible, PostMessageW, SetForegroundWindow, WM_CLOSE};

/// How many of each kind a process may have in Windows.
pub const MOST_OBJECTS: u32 = 10_000;

/// A process, as it was at a moment. What Windows does not let see is missing.
#[derive(Clone, Debug)]
pub struct Process {
    pub id: u32,
    /// `Program.exe`
    pub name: String,
    pub threads: u32,
    pub path: Option<PathBuf>,
    /// How it was opened: the program and what goes behind.
    pub command: Option<String>,
    /// Whether it is the file that was looked for, or another one with its name.
    pub same_file: Option<bool>,
    pub started: Option<SystemTime>,
    pub bits: Option<u8>,
    /// Time of the processor since it began.
    pub worked: Option<Duration>,
    /// Part of the whole computer that it uses, from 0 to 1. Only known the second time.
    pub busy: Option<f64>,
    pub memory: Option<u64>,
    pub most_memory: Option<u64>,
    pub handles: Option<u32>,
    pub gdi: Option<u32>,
    pub user: Option<u32>,
    /// Titles of its windows, the biggest one first.
    pub windows: Vec<String>,
    /// Some window has not answered Windows for a while.
    pub hung: bool,
    seen: Instant,
}

/// Whether it can be known if a program is open: a `.bat` is run by another one.
pub fn can_be_known(program: &Path) -> bool {
    program.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

/// Whether the runner can look inside a program that is open: one of Delphi, of 32 bits. It is known without touching it.
pub fn can_be_read(p: &Process) -> bool {
    p.bits == Some(32) && p.path.as_ref().is_some_and(|f| is_delphi(f))
}

/// Delphi puts this in every program with windows.
fn is_delphi(file: &Path) -> bool {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{FindResourceW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW};
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (file, name) = (wide(&file.to_string_lossy()), wide("DVCLAL"));
    unsafe {
        // Only as data: nothing of it is run.
        let module = LoadLibraryExW(file.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE);
        if module.is_null() {
            return false;
        }
        // 10: data of the program.
        let found = !FindResourceW(module, name.as_ptr(), 10 as *const u16).is_null();
        FreeLibrary(module);
        found
    }
}

/// Those that are not of Windows, for the tests: they are seen with the others, and stopped as they are.
static PRETENDED: std::sync::Mutex<Vec<Process>> = std::sync::Mutex::new(Vec::new());

/// A process that nobody has opened, with the file of its program and how it was opened.
pub fn pretend(id: u32, file: &Path, command: &str) {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    PRETENDED.lock().unwrap_or_else(|e| e.into_inner()).push(Process {
        id, name, threads: 1, path: Some(file.into()), command: Some(command.into()), same_file: None, started: Some(UNIX_EPOCH + Duration::from_secs(id.into())), bits: Some(64), worked: None, busy: None,
        memory: None, most_memory: None, handles: None, gdi: None, user: None, windows: vec![], hung: false, seen: Instant::now(),
    });
}

/// Those of a program that nobody has opened.
pub fn pretended(name: &str) -> Vec<Process> {
    PRETENDED.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|p| p.name.eq_ignore_ascii_case(name)).cloned().collect()
}

/// The processes of each program, that are looked for by their name in the session of the user. `before` is the last answer.
pub fn of(programs: &[PathBuf], before: &[Vec<Process>]) -> Vec<Vec<Process>> {
    let all = all();
    let mut windows = None;
    programs.iter().map(|program| {
        let name = program.file_name().unwrap_or_default().to_string_lossy();
        if !can_be_known(program) {
            return vec![];
        }
        let own = pretended(&name);
        all.iter().filter(|p| p.1.eq_ignore_ascii_case(&name)).map(|(id, name, threads)| look(*id, name, *threads, windows.get_or_insert_with(windows_of_all))).chain(own).map(|mut p| {
            // Without a folder, any of them is good.
            let whole = program.parent().is_some_and(|f| !f.as_os_str().is_empty());
            p.same_file = p.path.as_ref().filter(|_| whole).map(|x| same(x, program));
            p.busy = before.iter().flatten().find(|b| b.id == p.id && b.started == p.started).and_then(|b| busy(b, &p));
            p
        }).collect()
    }).collect()
}

/// One of a list of all that are open: only what is seen at once.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub id: u32,
    pub name: String,
    /// That of its biggest window.
    pub title: String,
    /// It has some window in view.
    pub seen: bool,
}

/// All those of the session of the user, by their name, those with a window first.
pub fn list() -> Vec<Listed> {
    let (seen, mut windows) = (with_windows(), windows_of_all());
    windows.sort_by_key(|w| std::cmp::Reverse(w.area));
    let mut out: Vec<Listed> = all().into_iter().map(|(id, name, _)| Listed { id, name, title: windows.iter().find(|w| w.process == id).map(|w| w.title.clone()).unwrap_or_default(), seen: seen.contains(&id) }).collect();
    out.sort_by_key(|p| (!p.seen, p.name.to_lowercase(), p.id));
    out
}

/// One that is open, by its number.
pub fn by_id(id: u32) -> Option<Process> {
    let (id, name, threads) = all().into_iter().find(|p| p.0 == id)?;
    Some(look(id, &name, threads, &windows_of_all()))
}

fn busy(before: &Process, now: &Process) -> Option<f64> {
    let real = now.seen.duration_since(before.seen).as_secs_f64();
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    (real > 0.1).then_some((now.worked?.saturating_sub(before.worked?).as_secs_f64() / real / cores).min(1.0))
}

fn same(a: &Path, b: &Path) -> bool {
    let whole = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.into()).to_string_lossy().replace('/', "\\").to_lowercase();
    whole(a) == whole(b)
}

/// Number, name and threads of those of this session.
fn all() -> Vec<(u32, String, u32)> {
    let session = |id: u32| {
        let mut out = 0;
        (unsafe { ProcessIdToSessionId(id, &mut out) } != 0).then_some(out)
    };
    let mut out = Vec::new();
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if list == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut p: PROCESSENTRY32W = std::mem::zeroed();
        p.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(list, &mut p);
        while more != 0 {
            out.push((p.th32ProcessID, text(&p.szExeFile), p.cntThreads));
            more = Process32NextW(list, &mut p);
        }
        CloseHandle(list);
        let own = session(GetCurrentProcessId());
        out.retain(|p| p.0 != 0 && session(p.0) == own);
    }
    out
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(&units[..units.iter().position(|c| *c == 0).unwrap_or(units.len())])
}

fn look(id: u32, name: &str, threads: u32, windows: &[Window]) -> Process {
    let mut own: Vec<&Window> = windows.iter().filter(|w| w.process == id).collect();
    own.sort_by_key(|w| std::cmp::Reverse(w.area));
    let mut out = Process {
        id, name: name.into(), threads, path: None, command: None, same_file: None, started: None, bits: None, worked: None, busy: None, memory: None, most_memory: None, handles: None, gdi: None,
        user: None, windows: own.iter().map(|w| w.title.clone()).collect(), hung: own.iter().any(|w| w.hung), seen: Instant::now(),
    };
    // One of an administrator only lets the least be seen.
    let open = |rights| unsafe { OpenProcess(rights, 0, id) };
    let mut whole = true;
    let mut process = open(PROCESS_QUERY_INFORMATION);
    if process.is_null() {
        (whole, process) = (false, open(PROCESS_QUERY_LIMITED_INFORMATION));
    }
    if process.is_null() {
        return out;
    }
    unsafe {
        (out.path, out.command) = (path(process), command(process));
        if let Some((started, worked)) = times(process) {
            (out.started, out.worked) = (Some(started), Some(worked));
        }
        let mut memory: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        memory.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(process, &mut memory, memory.cb) != 0 {
            (out.memory, out.most_memory) = (Some(memory.WorkingSetSize as u64), Some(memory.PeakWorkingSetSize as u64));
        }
        let mut handles = 0;
        out.handles = (GetProcessHandleCount(process, &mut handles) != 0).then_some(handles);
        let mut small = 0;
        out.bits = (IsWow64Process(process, &mut small) != 0).then_some(if small != 0 { 32 } else { 64 });
        if whole {
            (out.gdi, out.user) = (Some(GetGuiResources(process, GR_GDIOBJECTS)), Some(GetGuiResources(process, GR_USEROBJECTS)));
        }
        CloseHandle(process);
    }
    out
}

/// When it began, and the time of the processor that it has used.
fn times(process: HANDLE) -> Option<(SystemTime, Duration)> {
    let (mut created, mut ended, mut kernel, mut user) = unsafe { std::mem::zeroed::<(FILETIME, FILETIME, FILETIME, FILETIME)>() };
    if unsafe { GetProcessTimes(process, &mut created, &mut ended, &mut kernel, &mut user) } == 0 {
        return None;
    }
    // From 1601, in tenths of a microsecond.
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    let lasted = |t: u64| Duration::from_nanos(t.saturating_mul(100));
    Some((UNIX_EPOCH + lasted(ticks(created).saturating_sub(116_444_736_000_000_000)), lasted(ticks(kernel) + ticks(user))))
}

fn command(process: HANDLE) -> Option<String> {
    use windows_sys::Wdk::System::Threading::NtQueryInformationProcess;
    use windows_sys::Win32::Foundation::UNICODE_STRING;
    /// `ProcessCommandLineInformation`: the text, with its length and its place before.
    const COMMAND: i32 = 60;
    // In pieces of eight bytes, as the place of the text has to be.
    let mut buffer = vec![0u64; 9000];
    let mut long = 0;
    let done = unsafe { NtQueryInformationProcess(process, COMMAND, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut long) };
    if done < 0 || (long as usize) < size_of::<UNICODE_STRING>() {
        return None;
    }
    // SAFETY: Windows has written the structure at the beginning of the buffer, and its text goes after it, inside the buffer.
    let said = unsafe { &*buffer.as_ptr().cast::<UNICODE_STRING>() };
    if said.Buffer.is_null() {
        return None;
    }
    Some(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(said.Buffer, usize::from(said.Length) / 2) }).trim().to_string()).filter(|c| !c.is_empty())
}

/// What goes behind the program in the order with which it was opened.
pub fn parameters(command: &str) -> &str {
    let command = command.trim();
    let end = match command.strip_prefix('"') {
        Some(inside) => inside.find('"').map(|i| i + 2),
        None => command.find(char::is_whitespace),
    };
    match end.map_or("", |i| command[i..].trim()) {
        "" => t!("Without parameters"),
        some => some,
    }
}

/// Ends a process at once, without letting it save anything, and waits until it has gone. Not another one that has its number now.
pub fn stop(id: u32, started: Option<SystemTime>) -> Result<(), String> {
    {
        let mut all = PRETENDED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = all.iter().position(|p| p.id == id && p.started == started) {
            all.remove(i);
            return Ok(());
        }
    }
    let why = || std::io::Error::last_os_error().to_string();
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return Err(tf!("Windows does not let the process {id} be stopped: {}", why(); id = id));
        }
        let done = if times(process).map(|t| t.0) != started {
            Err(tf!("the process {id} is no longer there"; id = id))
        } else if TerminateProcess(process, 1) == 0 {
            Err(tf!("Windows does not let the process {id} be stopped: {}", why(); id = id))
        } else if WaitForSingleObject(process, 10_000) != 0 {
            Err(tf!("the process {id} does not finish closing"; id = id))
        } else {
            Ok(())
        };
        CloseHandle(process);
        done
    }
}

/// Asks the windows of a process to close, as with their cross: the program may ask before, or say no.
pub fn close(id: u32) {
    for w in windows_of_all().iter().filter(|w| w.process == id) {
        unsafe { PostMessageW(w.handle as HWND, WM_CLOSE, 0, 0) };
    }
}

/// Puts the windows of a process in front, and gives it the focus.
pub fn show(id: u32) {
    crate::frame::raise(id);
    if let Some(w) = windows_of_all().iter().filter(|w| w.process == id).max_by_key(|w| w.area) {
        unsafe { SetForegroundWindow(w.handle as HWND) };
    }
}

fn path(process: HANDLE) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 32768];
    let mut long = buffer.len() as u32;
    let done = unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut long) };
    (done != 0).then(|| text(&buffer[..long as usize]).into())
}

struct Window {
    handle: isize,
    process: u32,
    title: String,
    area: i64,
    hung: bool,
}

/// The processes with some window that is seen, also without a title.
pub fn with_windows() -> std::collections::HashSet<u32> {
    unsafe extern "system" fn add(w: HWND, out: LPARAM) -> i32 {
        // SAFETY: as in `windows_of_all`.
        let out = unsafe { &mut *(out as *mut c_void).cast::<std::collections::HashSet<u32>>() };
        unsafe {
            let (mut process, mut r) = (0, std::mem::zeroed::<RECT>());
            if IsWindowVisible(w) != 0 && GetWindowRect(w, &mut r) != 0 && r.right > r.left && r.bottom > r.top {
                GetWindowThreadProcessId(w, &mut process);
                out.insert(process);
            }
        }
        1
    }
    let mut out = std::collections::HashSet::new();
    unsafe { EnumWindows(Some(add), (&raw mut out) as LPARAM) };
    out
}

/// Those that are seen and have a title.
fn windows_of_all() -> Vec<Window> {
    unsafe extern "system" fn add(w: HWND, out: LPARAM) -> i32 {
        // SAFETY: it is the list of below, that nobody else has while the windows are gone through.
        let out = unsafe { &mut *(out as *mut c_void).cast::<Vec<Window>>() };
        unsafe {
            let (mut title, mut process, mut r) = ([0u16; 512], 0, std::mem::zeroed::<RECT>());
            // Of a window of another process, Windows gives the title that it keeps, without asking it.
            if IsWindowVisible(w) != 0 && GetWindowTextW(w, title.as_mut_ptr(), title.len() as i32) > 0 && GetWindowRect(w, &mut r) != 0 {
                GetWindowThreadProcessId(w, &mut process);
                let area = i64::from(r.right - r.left) * i64::from(r.bottom - r.top);
                // The window that a program has only for the taskbar has no size.
                if area > 0 {
                    out.push(Window { handle: w as isize, process, title: text(&title), area, hung: IsHungAppWindow(w) != 0 });
                }
            }
        }
        1
    }
    let mut out: Vec<Window> = Vec::new();
    unsafe { EnumWindows(Some(add), (&raw mut out) as LPARAM) };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_them_are_listed() {
        let own = std::process::id();
        let all = list();
        assert_eq!(all.iter().filter(|p| p.id == own).count(), 1);
        // Those that show something, before.
        assert!(all.windows(2).all(|p| p[0].seen || !p[1].seen));
    }

    #[test]
    fn a_program_that_is_open_is_found() {
        let own = std::env::current_exe().unwrap();
        let other = Path::new(r"C:\nowhere").join(own.file_name().unwrap());
        let asked = [own.clone(), other, own.with_extension("bat"), PathBuf::from("no such program.exe"), own.file_name().unwrap().into()];
        let found = of(&asked, &[]);
        assert_eq!(found.iter().map(|f| f.is_empty()).collect::<Vec<_>>(), [false, false, true, true, false]);
        let mine = |all: &[Process]| all.iter().find(|p| p.id == std::process::id()).cloned().unwrap();
        let p = mine(&found[0]);
        assert_eq!((p.same_file, mine(&found[1]).same_file, mine(&found[4]).same_file), (Some(true), Some(false), None));
        assert!(p.threads > 0 && p.memory.unwrap() > 0 && p.most_memory >= p.memory && p.handles.unwrap() > 0 && p.gdi.is_some() && p.bits == Some(64), "{p:?}");
        assert!(p.command.as_ref().is_some_and(|c| c.to_lowercase().contains(&own.file_name().unwrap().to_string_lossy().to_lowercase())), "{p:?}");
        assert!(p.started.unwrap().elapsed().unwrap().as_secs() < 3600 && p.busy.is_none());
        // What it works is known from one time to the other.
        let begun = Instant::now();
        while begun.elapsed().as_millis() < 300 {
            std::hint::black_box(0);
        }
        let again = mine(&of(&asked, &found)[0]);
        assert!(again.busy.is_some_and(|b| b > 0.0 && b <= 1.0), "{again:?}");
    }

    #[test]
    fn only_a_program_of_delphi_can_be_read() {
        assert!(!is_delphi(&std::env::current_exe().unwrap()) && !is_delphi(Path::new(r"C:\Windows\System32\notepad.exe")) && !is_delphi(Path::new(r"C:\nothing.exe")));
        // A real one, where there is.
        if let Some(f) = std::env::var_os("OPENGUITEST_DELPHI") {
            assert!(is_delphi(Path::new(&f)));
        }
    }

    #[test]
    fn the_program_is_not_one_of_its_parameters() {
        let all = [r#""C:\a b\x.exe"  /c "one two""#, r"C:\x.exe -n 3", "x.exe", r#""C:\a b\x.exe""#, ""];
        assert_eq!(all.map(parameters), [r#"/c "one two""#, "-n 3", "Without parameters", "Without parameters", "Without parameters"]);
    }

    /// This one goes on: it is not the one that was seen.
    #[test]
    fn a_process_is_stopped_only_if_it_is_the_same_one() {
        assert!(stop(std::process::id(), Some(UNIX_EPOCH)).unwrap_err().contains("no longer"));
        // No process has an odd number.
        assert!(stop(7, None).is_err());
    }

    #[test]
    #[ignore = "opens another program"]
    fn a_process_of_windows_is_stopped() {
        let mut c = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let found = of(&["ping.exe".into()], &[]).remove(0).into_iter().find(|p| p.id == c.id()).unwrap();
        assert!(found.command.as_ref().unwrap().ends_with("-n 60 127.0.0.1"), "{found:?}");
        assert!(stop(c.id(), Some(UNIX_EPOCH)).unwrap_err().contains("no longer") && c.try_wait().unwrap().is_none());
        stop(c.id(), found.started).unwrap();
        assert_eq!(c.wait().unwrap().code(), Some(1));
        assert!(stop(c.id(), found.started).is_err());
    }
}
