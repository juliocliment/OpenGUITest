//! Starts the program, loads the agent in it and talks to it through a named pipe.

use crate::settings::Away;
use openguitest_formats::NAME;
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx};
use windows::Win32::System::ProcessStatus::{EnumProcessModulesEx, GetModuleBaseNameW, LIST_MODULES_32BIT};
use windows::Win32::System::Threading::{
    CreateRemoteThread, GetExitCodeThread, INFINITE, OpenProcess, PROCESS_ALL_ACCESS, PROCESS_NAME_FORMAT, QueryFullProcessImageNameW,
    IsWow64Process, WaitForSingleObject,
};
use windows::core::PWSTR;

/// Same encoding as `agent/src/protocol.rs`.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Nil,
    Int(i64),
    Float(f64),
    Bool(bool),
    Date(f64),
    Str(String),
    Obj(u32),
    List(Vec<Val>),
}

impl Val {
    pub fn int(&self) -> i64 {
        match self {
            Val::Int(i) => *i,
            Val::Bool(b) => i64::from(*b),
            Val::Obj(o) => i64::from(*o),
            Val::Float(f) | Val::Date(f) => *f as i64,
            _ => 0,
        }
    }
    pub fn str(&self) -> &str {
        if let Val::Str(s) = self { s } else { "" }
    }
    pub fn list(&self) -> &[Val] {
        if let Val::List(l) = self { l } else { &[] }
    }
}

/// A request with its length before, as it goes.
pub fn framed(request: &Val) -> Vec<u8> {
    let mut body = Vec::new();
    write(request, &mut body);
    let mut all = (body.len() as u32).to_le_bytes().to_vec();
    all.append(&mut body);
    all
}

/// An answer, without its length.
pub fn parsed(body: &[u8]) -> Option<Val> {
    read(&mut &body[..])
}

fn write(v: &Val, out: &mut Vec<u8>) {
    match v {
        Val::Nil => out.push(0),
        Val::Int(i) => { out.push(1); out.extend(i.to_le_bytes()); }
        Val::Float(f) => { out.push(2); out.extend(f.to_le_bytes()); }
        Val::Bool(b) => out.extend([3, u8::from(*b)]),
        Val::Str(s) => { out.push(4); out.extend((s.len() as u32).to_le_bytes()); out.extend(s.as_bytes()); }
        Val::Obj(o) => { out.push(5); out.extend(o.to_le_bytes()); }
        Val::List(l) => { out.push(6); out.extend((l.len() as u32).to_le_bytes()); l.iter().for_each(|v| write(v, out)); }
        Val::Date(d) => { out.push(7); out.extend(d.to_le_bytes()); }
    }
}

fn read(b: &mut &[u8]) -> Option<Val> {
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, tail) = b.split_at_checked(n)?;
        *b = tail;
        Some(head)
    }
    let size = |b: &mut &[u8]| Some(u32::from_le_bytes(take(b, 4)?.try_into().ok()?) as usize);
    Some(match take(b, 1)?[0] {
        0 => Val::Nil,
        1 => Val::Int(i64::from_le_bytes(take(b, 8)?.try_into().ok()?)),
        2 => Val::Float(f64::from_le_bytes(take(b, 8)?.try_into().ok()?)),
        3 => Val::Bool(take(b, 1)?[0] != 0),
        4 => { let n = size(b)?; Val::Str(String::from_utf8_lossy(take(b, n)?).into_owned()) }
        5 => Val::Obj(u32::from_le_bytes(take(b, 4)?.try_into().ok()?)),
        6 => { let n = size(b)?; Val::List((0..n).map(|_| read(b)).collect::<Option<_>>()?) }
        7 => Val::Date(f64::from_le_bytes(take(b, 8)?.try_into().ok()?)),
        _ => return None,
    })
}

/// Sends a request and gives its answer, both with their length before.
pub fn exchange(pipe: &mut File, request: &Val) -> std::io::Result<Val> {
    pipe.write_all(&framed(request))?;
    let mut head = [0u8; 4];
    pipe.read_exact(&mut head)?;
    let mut body = vec![0u8; u32::from_le_bytes(head) as usize];
    pipe.read_exact(&mut body)?;
    parsed(&body).ok_or_else(|| std::io::Error::other("the answer is not valid"))
}

pub struct Agent {
    pipe: Option<File>,
    process: HANDLE,
    pub pid: u32,
    /// Of its program, as the tests call it.
    pub name: String,
    /// Of 64 bits: it is only seen from outside, by its windows.
    closed: bool,
    /// It is not of Delphi: its controls are seen through the accessibility of Windows.
    pub foreign: bool,
    /// The agent inside of a program of Java, once it has been needed.
    pub java: Option<crate::jvm::Link>,
    /// What its windows are made with, as that agent says.
    pub made: Option<crate::java::Made>,
    /// Besides SWT, it has windows of Swing or AWT, and which controls are of them.
    pub mixed: bool,
    pub awt: std::collections::HashSet<u32>,
    /// What is loaded inside of a program of .NET, once it has been needed, or why it is not.
    net: Option<Result<Rc<RefCell<crate::clr::Link>>, String>>,
    /// It is not the first one with its name: it was asked for in particular, and its name alone is of the other.
    pub picked: bool,
    /// What it has to keep away, while it has not been told.
    away: Option<Away>,
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.process) };
    }
}

/// How a request ended without a value.
#[derive(Debug)]
pub enum Trouble {
    /// The program is closed.
    Gone,
    /// It is not attending messages now: worth trying again.
    Busy(String),
    Failed(String),
}

fn moment(t: windows::Win32::Foundation::FILETIME) -> std::time::SystemTime {
    // Windows counts from 1601.
    let since = (u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)).saturating_sub(116_444_736_000_000_000);
    std::time::SystemTime::UNIX_EPOCH + Duration::from_nanos(since * 100)
}

/// Now, by a clock that is never ahead of the one that says when a program was opened: the most exact one is, by some milliseconds.
pub fn now() -> std::time::SystemTime {
    moment(unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() })
}

/// The library that is loaded in the program.
fn library() -> Result<PathBuf, String> {
    crate::parts::find("agent.dll")
}

impl Agent {
    /// Starts a program. The agent is loaded on the first request, once it has windows.
    pub fn start(exe: &Path, arguments: &str, folder: &Path) -> Result<Agent, String> {
        let (process, pid) = crate::process::create(&format!("\"{}\" {arguments}", exe.display()), folder, 0).map_err(|e| format!("{}: {e}", exe.display()))?;
        Ok(Agent::of(process, pid))
    }

    fn of(process: HANDLE, pid: u32) -> Agent {
        let mut out = Agent { pipe: None, process, pid, name: String::new(), closed: false, foreign: false, java: None, made: None, mixed: false, awt: Default::default(), net: None, picked: false, away: None };
        out.name = out.exe().map(|e| crate::process::name_of(&e.to_string_lossy()).to_string()).unwrap_or_default();
        let mut small = windows::core::BOOL(0);
        out.closed = unsafe { IsWow64Process(process, &mut small) }.is_ok() && !small.as_bool();
        out.foreign = crate::uia::suits(pid);
        out
    }

    /// Leaves it that part of a processor core, in percentage, as if the computer were slower.
    pub fn limit(&self, percent: u32) -> Result<(), String> {
        use windows::Win32::System::JobObjects::*;
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        let mut rate = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION { ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, ..Default::default() };
        // In hundredths of a percentage of the whole computer.
        rate.Anonymous.CpuRate = (percent * 100 / cores).clamp(1, 10_000);
        unsafe {
            // The job lasts as long as the program that is in it.
            let job = CreateJobObjectW(None, None).map_err(|e| e.message())?;
            let done = SetInformationJobObject(job, JobObjectCpuRateControlInformation, (&raw const rate).cast(), size_of_val(&rate) as u32)
                .and_then(|()| AssignProcessToJobObject(job, self.process));
            let _ = CloseHandle(job);
            done.map_err(|e| format!("the processor could not be limited: {}", e.message()))
        }
    }

    /// A program that is already open.
    pub fn attach(pid: u32) -> Result<Agent, String> {
        let process = unsafe { OpenProcess(PROCESS_ALL_ACCESS, false, pid) }.map_err(|e| format!("process {pid} cannot be used: {}", e.message()))?;
        Ok(Agent::of(process, pid))
    }

    /// Before anything else is done in it.
    pub fn keep_away(&mut self, away: &Away) {
        self.away = Some(away.clone()).filter(|a| !a.printers.is_empty() || a.documents);
    }

    fn tell_away(&mut self, away: &Away) -> Result<(), Trouble> {
        let printers = Val::List(away.printers.iter().cloned().map(Val::Str).collect());
        match self.exchange(&Val::List(vec![Val::Str("away".into()), printers, Val::Bool(away.documents)])).as_ref().map(|v| v.list()) {
            Ok([Val::Str(ok), Val::Bool(true)]) if ok == "ok" => Ok(()),
            Ok([Val::Str(busy), Val::Str(why)]) if busy == "busy" => Err(Trouble::Busy(why.clone())),
            _ => Err(Trouble::Failed("the printers and the documents of the application cannot be redirected".into())),
        }
    }

    /// Path of the program of a process that is open.
    pub fn exe(&self) -> Option<PathBuf> {
        let (mut path, mut len) = ([0u16; 1024], 1024);
        unsafe { QueryFullProcessImageNameW(self.process, PROCESS_NAME_FORMAT(0), PWSTR(path.as_mut_ptr()), &mut len).ok()? };
        Some(String::from_utf16_lossy(&path[..len as usize]).into())
    }

    /// Processor time it has used so far.
    pub fn worked(&self) -> Duration {
        let (mut unused, mut kernel, mut user) = ([Default::default(); 2], Default::default(), Default::default());
        let [a, b] = &mut unused;
        let _ = unsafe { windows::Win32::System::Threading::GetProcessTimes(self.process, a, b, &mut kernel, &mut user) };
        let ticks = |t: windows::Win32::Foundation::FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
    }

    /// When it was opened.
    pub fn born(&self) -> std::time::SystemTime {
        let mut all = [windows::Win32::Foundation::FILETIME::default(); 4];
        let [created, a, b, c] = &mut all;
        let _ = unsafe { windows::Win32::System::Threading::GetProcessTimes(self.process, created, a, b, c) };
        moment(*created)
    }

    pub fn alive(&self) -> bool {
        unsafe { WaitForSingleObject(self.process, 0) != WAIT_OBJECT_0 }
    }

    /// Waits for the program to end; true when it did.
    pub fn wait(&self, time: Duration) -> bool {
        unsafe { WaitForSingleObject(self.process, time.as_millis() as u32) == WAIT_OBJECT_0 }
    }

    #[cfg(test)]
    pub fn terminate(&self) {
        let _ = unsafe { windows::Win32::System::Threading::TerminateProcess(self.process, 1) };
        self.wait(Duration::from_secs(5));
    }

    pub fn ask(&mut self, request: Vec<Val>) -> Result<Val, Trouble> {
        if !self.alive() {
            return Err(Trouble::Gone);
        }
        if self.closed {
            return Err(Trouble::Failed(format!("{} is 64-bit: only 32-bit programs are seen from the inside", self.name)));
        }
        if self.pipe.is_none() {
            self.connect()?;
        }
        if let Some(away) = self.away.clone() {
            self.tell_away(&away)?;
            self.away = None;
        }
        let answer = self.exchange(&Val::List(request)).map_err(|e| {
            self.pipe = None;
            if self.alive() { Trouble::Failed(format!("the connection with the agent was lost: {e}")) } else { Trouble::Gone }
        })?;
        let parts = answer.list();
        let second = parts.get(1).cloned().unwrap_or(Val::Nil);
        match parts.first().map(Val::str) {
            Some("ok") => Ok(second),
            Some("busy") => Err(Trouble::Busy(second.str().into())),
            _ => Err(Trouble::Failed(second.str().into())),
        }
    }

    fn exchange(&mut self, request: &Val) -> std::io::Result<Val> {
        exchange(self.pipe.as_mut().unwrap(), request)
    }

    /// The same as `ask`, to the agent that a program of Java has inside.
    pub fn ask_java(&mut self, request: Vec<Val>) -> Result<Val, Trouble> {
        if !self.alive() {
            return Err(Trouble::Gone);
        }
        if self.java.is_none() {
            self.java = Some(crate::jvm::Link::open(self.process, self.pid, !self.closed)?);
        }
        let answer = self.asked_java(request);
        if matches!(answer, Err(Trouble::Gone)) {
            self.java = None;
            if self.alive() {
                return Err(Trouble::Failed("the connection with the agent of Java was lost".into()));
            }
        }
        answer
    }

    /// What its windows are made with is asked before the first request, and again when its whole tree is: a program that has SWT and Swing does not open both at once.
    fn asked_java(&mut self, request: Vec<Val>) -> Result<Val, Trouble> {
        use crate::java::Made;
        let link = self.java.as_mut().unwrap();
        let whole = matches!(&request[..], [Val::Str(what), Val::Nil] if what == "all") || matches!(&request[..], [Val::Str(what)] if what == "look");
        if self.made.is_none() || self.made != Some(Made::JavaFX) && whole {
            match link.ask(vec![Val::Str("made".into())]) {
                Ok(said) => (self.made, self.mixed) = (Made::named(said.str()), said.str().contains('+')),
                Err(Trouble::Gone) => return Err(Trouble::Gone),
                Err(_) => self.made = Some(Made::loaded(&crate::java::of(self.pid).map(|j| j.windows).unwrap_or_default()).map_err(Trouble::Failed)?),
            }
            if self.made.is_none() {
                return Err(Trouble::Busy("the application is loading".into()));
            }
        }
        link.ask(request)
    }

    /// The way into a program of .NET. It is tried once: one that does not let anything in will not do it later.
    pub fn inside_net(&mut self) -> Result<Rc<RefCell<crate::clr::Link>>, Trouble> {
        if !self.alive() {
            return Err(Trouble::Gone);
        }
        if self.net.is_none() {
            self.net = match crate::clr::Link::open(self.process, self.pid, !self.closed) {
                Ok(l) => Some(Ok(Rc::new(RefCell::new(l)))),
                Err(Trouble::Failed(m)) => Some(Err(m)),
                Err(e) => return Err(e),
            };
        }
        self.net.clone().unwrap().map_err(Trouble::Failed)
    }

    fn open_pipe(&mut self) -> bool {
        self.pipe = OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\{NAME}-agent-{}", self.pid)).ok();
        self.pipe.is_some()
    }

    fn connect(&mut self) -> Result<(), Trouble> {
        if self.open_pipe() {
            return Ok(());
        }
        let load = match self.load_library_address() {
            Some(a) => a,
            None => return Err(Trouble::Busy("the application is loading".into())),
        };
        self.inject(load).map_err(Trouble::Failed)?;
        let limit = Instant::now() + Duration::from_secs(5);
        while Instant::now() < limit {
            if self.open_pipe() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err(Trouble::Failed("the agent does not answer; an antivirus may have blocked it".into()))
    }

    fn inject(&self, load: usize) -> Result<(), String> {
        let dll = library()?;
        let path: Vec<u8> = dll.to_string_lossy().encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        unsafe {
            let at = VirtualAllocEx(self.process, None, path.len(), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            if at.is_null() {
                return Err("no memory could be reserved in the application".into());
            }
            let say = |e: windows::core::Error| format!("the agent could not be loaded: {}", e.message());
            WriteProcessMemory(self.process, at, path.as_ptr().cast(), path.len(), None).map_err(say)?;
            let entry: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32 = std::mem::transmute(load);
            let thread = CreateRemoteThread(self.process, None, 0, Some(entry), Some(at), 0, None).map_err(say)?;
            WaitForSingleObject(thread, INFINITE.min(15000));
            let mut module = 0;
            let _ = GetExitCodeThread(thread, &mut module);
            let _ = CloseHandle(thread);
            if module == 0 { Err("the application could not load the agent".into()) } else { Ok(()) }
        }
    }

    fn peek(&self, at: usize, len: usize) -> Option<Vec<u8>> {
        let mut out = vec![0u8; len];
        unsafe { ReadProcessMemory(self.process, at as *const _, out.as_mut_ptr().cast(), len, None).ok()? };
        Some(out)
    }

    /// Address of LoadLibraryW in the 32-bit kernel32 of the program: this runner is 64-bit, so
    /// its own address is of no use.
    fn load_library_address(&self) -> Option<usize> {
        let mut modules = [Default::default(); 1024];
        let mut needed = 0;
        let size = size_of_val(&modules) as u32;
        unsafe { EnumProcessModulesEx(self.process, modules.as_mut_ptr(), size, &mut needed, LIST_MODULES_32BIT).ok()? };
        let count = (needed as usize / size_of::<usize>()).min(modules.len());
        let kernel = modules[..count].iter().find(|m| {
            let mut name = [0u16; 64];
            let n = unsafe { GetModuleBaseNameW(self.process, Some(**m), &mut name) } as usize;
            String::from_utf16_lossy(&name[..n]).eq_ignore_ascii_case("kernel32.dll")
        })?;
        let base = kernel.0 as usize;
        let u32_at = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        let header = self.peek(base, 1024)?;
        let pe = u32_at(&header, 0x3c);
        let exports = u32_at(&header, pe + 24 + 96);
        let table = self.peek(base + exports, 40)?;
        let (names, functions) = (u32_at(&table, 24), u32_at(&table, 20));
        let (functions_rva, names_rva, ordinals_rva) = (u32_at(&table, 28), u32_at(&table, 32), u32_at(&table, 36));
        let functions = self.peek(base + functions_rva, functions * 4)?;
        let name_list = self.peek(base + names_rva, names * 4)?;
        let ordinals = self.peek(base + ordinals_rva, names * 2)?;
        (0..names).find_map(|i| {
            let name = self.peek(base + u32_at(&name_list, i * 4), 13)?;
            (name == b"LoadLibraryW\0").then(|| {
                let ordinal = u16::from_le_bytes([ordinals[i * 2], ordinals[i * 2 + 1]]) as usize;
                base + u32_at(&functions, ordinal * 4)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In a program of Windows of 32 bits, that is opened and closed here.
    #[test]
    #[ignore = "opens a window for a moment"]
    fn the_library_is_loaded_in_another_program() {
        let mut a = Agent::start(Path::new(r"C:\Windows\SysWOW64\charmap.exe"), "", Path::new("")).unwrap();
        let done = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            a.pipe.is_some() || a.connect().is_ok()
        });
        a.terminate();
        assert!(done);
    }

    #[test]
    fn values_survive_the_trip() {
        let v = Val::List(vec![Val::Nil, Val::Int(-5), Val::Float(1.5), Val::Bool(true), Val::Str("ñandú".into()), Val::Obj(0x1234), Val::Date(46380.5), Val::List(vec![])]);
        let mut b = Vec::new();
        write(&v, &mut b);
        assert_eq!(read(&mut &b[..]), Some(v));
        assert_eq!(read(&mut &b[..b.len() - 1]), None);
    }
}
