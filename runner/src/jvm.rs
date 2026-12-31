//! Loads the agent for JavaFX (`agent/java`) in a program that is open, and talks to it.
//!
//! It gets in as the tools of Java itself do (`jcmd`, `jstack`): the machine of Java has a function, `JVM_EnqueueOperation`, that receives an order and
//! the name of a pipe for the answer. It has to be called from inside, so a thread is started there that only does that. Nothing changes in how the
//! program is opened, and the program does not have to be prepared.

use crate::agent::{Trouble, Val, exchange};
use std::fs::File;
use std::io::Read;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx, VirtualProtectEx};
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, NAMED_PIPE_MODE, PIPE_NOWAIT, PIPE_REJECT_REMOTE_CLIENTS, PIPE_WAIT, SetNamedPipeHandleState};
use windows::Win32::System::ProcessStatus::{EnumProcessModulesEx, GetModuleBaseNameW, LIST_MODULES_32BIT, LIST_MODULES_64BIT};
use windows::Win32::System::Threading::{CreateRemoteThread, GetExitCodeThread, WaitForSingleObject};
use windows::core::HSTRING;

/// How long the machine of Java may take to attend, in a slow computer that is starting it.
pub const ANSWER: Duration = Duration::from_secs(20);

/// A connection with the agent. When it is dropped, the agent ends too.
pub struct Link(File);

impl Link {
    /// Loads the agent in a program, that may be of 32 bits. `Busy` when Java is still starting.
    pub fn open(process: HANDLE, pid: u32, small: bool) -> Result<Link, Trouble> {
        let jar = library().map_err(Trouble::Failed)?;
        let name = own_name(&format!("{}-java-{pid}", openguitest_formats::NAME));
        let pipe = pipe(&name).map_err(Trouble::Failed)?;
        let said = order(process, small, ["load", "instrument", "false", &format!("{}={name}", jar.display())])?;
        // The first line says how the order went and, from Java 9, the next one how the agent did.
        if said.lines().any(|l| l.trim_start_matches("return code:").trim().parse::<i32>().is_ok_and(|n| n != 0)) {
            return Err(Trouble::Failed(format!("Java does not let the agent in: {}", said.split_whitespace().collect::<Vec<_>>().join(" "))));
        }
        Ok(Link(connected(pipe, ANSWER).ok_or_else(|| Trouble::Failed("the agent of Java does not answer".into()))?))
    }

    pub fn ask(&mut self, request: Vec<Val>) -> Result<Val, Trouble> {
        let answer = exchange(&mut self.0, &Val::List(request)).map_err(|_| Trouble::Gone)?;
        let second = answer.list().get(1).cloned().unwrap_or(Val::Nil);
        match answer.list().first().map(Val::str) {
            Some("ok") => Ok(second),
            Some("busy") => Err(Trouble::Busy(second.str().into())),
            _ => Err(Trouble::Failed(second.str().into())),
        }
    }
}

fn library() -> Result<PathBuf, String> {
    crate::parts::find("agent.jar")
}

/// One that no other has: neither another runner nor another connection of this one.
pub fn own_name(start: &str) -> String {
    static LAST: AtomicU32 = AtomicU32::new(0);
    format!(r"\\.\pipe\{start}-{}-{}", std::process::id(), LAST.fetch_add(1, Ordering::Relaxed))
}

/// The end of a pipe that waits for the program, only for this computer.
pub fn pipe(name: &str) -> Result<OwnedHandle, String> {
    // In both ways also for what is only read: without it, Windows does not let it be told to wait.
    let ways = FILE_FLAGS_AND_ATTRIBUTES(PIPE_ACCESS_DUPLEX.0) | FILE_FLAG_FIRST_PIPE_INSTANCE;
    // Without waiting: who has to come may never do it.
    let handle = unsafe { CreateNamedPipeW(&HSTRING::from(name), ways, NAMED_PIPE_MODE(PIPE_NOWAIT.0 | PIPE_REJECT_REMOTE_CLIENTS.0), 1, 65536, 65536, 0, None) };
    if handle.is_invalid() { Err(format!("the pipe for the agent cannot be made: {}", windows::core::Error::from_thread().message())) } else { Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) }) }
}

/// The pipe, once the program is at the other end.
pub fn connected(pipe: OwnedHandle, time: Duration) -> Option<File> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{ERROR_NO_DATA, ERROR_PIPE_CONNECTED};
    let handle = HANDLE(pipe.as_raw_handle());
    let limit = Instant::now() + time;
    loop {
        // One that has already written and gone has left what it wrote.
        if unsafe { ConnectNamedPipe(handle, None) }.is_err_and(|e| [ERROR_PIPE_CONNECTED.to_hresult(), ERROR_NO_DATA.to_hresult()].contains(&e.code())) {
            unsafe { SetNamedPipeHandleState(handle, Some(&PIPE_WAIT), None, None) }.ok()?;
            return Some(pipe.into());
        }
        if Instant::now() > limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Gives an order to the machine of Java, and what it says.
fn order(process: HANDLE, small: bool, words: [&str; 4]) -> Result<String, Trouble> {
    let busy = |t: &str| Trouble::Busy(t.into());
    let entry = entry(process, small)?;
    let name = own_name("javatool");
    let pipe = pipe(&name).map_err(Trouble::Failed)?;
    let code = call(process, small, entry, &[words[0], words[1], words[2], words[3], &name])?;
    if code != 0 {
        // Until it has started, it does not attend orders. One that never does was opened with `-XX:+DisableAttachMechanism`.
        return Err(busy("Java does not attend orders: it is starting, or it was opened with DisableAttachMechanism"));
    }
    let mut said = String::new();
    connected(pipe, ANSWER).ok_or_else(|| busy("Java does not answer"))?.read_to_string(&mut said).ok();
    Ok(said)
}

/// Where the program has the function of Java that takes orders.
fn entry(process: HANDLE, small: bool) -> Result<usize, Trouble> {
    if module_of(process, small, "jvm.dll").is_none() {
        return Err(Trouble::Busy("the application has not started Java".into()));
    }
    // In 32 bits, with the bytes of its parameters, as Windows calls its functions there.
    entry_of(process, small, "jvm.dll", if small { b"_JVM_EnqueueOperation@20\0" } else { b"JVM_EnqueueOperation\0" })
        .map_err(|_| Trouble::Failed("this Java does not take orders from outside".into()))
}

/// Where a library is in the program, when it has loaded it.
pub fn module_of(process: HANDLE, small: bool, wanted: &str) -> Option<usize> {
    let mut modules = vec![HMODULE::default(); 2048];
    let mut needed = 0;
    let read = unsafe { EnumProcessModulesEx(process, modules.as_mut_ptr(), size_of_val(&modules[..]) as u32, &mut needed, if small { LIST_MODULES_32BIT } else { LIST_MODULES_64BIT }) };
    modules.truncate(if read.is_ok() { needed as usize / size_of::<HMODULE>() } else { 0 });
    modules.iter().find(|m| {
        let mut name = [0u16; 64];
        let n = unsafe { GetModuleBaseNameW(process, Some(**m), &mut name) } as usize;
        String::from_utf16_lossy(&name[..n]).eq_ignore_ascii_case(wanted)
    }).map(|m| m.0 as usize)
}

/// Where one of the functions that a library offers is, by its name, that ends in 0.
pub fn entry_of(process: HANDLE, small: bool, library: &str, wanted: &[u8]) -> Result<usize, Trouble> {
    let base = module_of(process, small, library).ok_or_else(|| Trouble::Busy(format!("the application has not loaded {library}")))?;
    let peek = |at: usize, len: usize| {
        let mut out = vec![0u8; len];
        unsafe { ReadProcessMemory(process, (base + at) as *const _, out.as_mut_ptr().cast(), len, None) }.ok().map(|()| out)
    };
    let number = |b: &[u8], i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize);
    // The table of what a library offers: farther in a file of 64 bits, whose addresses are longer.
    let found = (|| {
        let header = peek(0, 1024)?;
        let table = peek(number(&header, number(&header, 0x3c)? + 24 + if small { 96 } else { 112 })?, 40)?;
        let (functions, names) = (number(&table, 20)?, number(&table, 24)?);
        let addresses = peek(number(&table, 28)?, functions * 4)?;
        let list = peek(number(&table, 32)?, names * 4)?;
        let order = peek(number(&table, 36)?, names * 2)?;
        (0..names).find(|i| number(&list, i * 4).and_then(|at| peek(at, wanted.len())).is_some_and(|n| n == wanted))
            .and_then(|i| number(&addresses, u16::from_le_bytes([order[i * 2], order[i * 2 + 1]]) as usize * 4))
    })();
    found.map(|at| base + at).ok_or_else(|| Trouble::Failed(format!("{library} does not have what is needed")))
}

/// Calls a function of the program with those texts, in a thread of its own.
fn call(process: HANDLE, small: bool, function: usize, texts: &[&str; 5]) -> Result<u32, Trouble> {
    // Receives where the block is: the function, and after it where each text is.
    let code: Vec<u8> = if small { [
        &[0x8b, 0x44, 0x24, 0x04][..],             // mov eax, [esp+4]
        &[0xff, 0x70, 0x14, 0xff, 0x70, 0x10],     // push [eax+20]; push [eax+16]
        &[0xff, 0x70, 0x0c, 0xff, 0x70, 0x08],     // push [eax+12]; push [eax+8]
        &[0xff, 0x70, 0x04, 0xff, 0x10],           // push [eax+4]; call [eax], that takes them away
        &[0xc2, 0x04, 0x00],                       // ret 4
    ].concat() } else { [
        &[0x48, 0x83, 0xec, 0x38][..],             // sub rsp, 38h
        &[0x48, 0x89, 0xc8],                       // mov rax, rcx
        &[0x48, 0x8b, 0x48, 0x08],                 // mov rcx, [rax+8]
        &[0x48, 0x8b, 0x50, 0x10],                 // mov rdx, [rax+16]
        &[0x4c, 0x8b, 0x40, 0x18],                 // mov r8, [rax+24]
        &[0x4c, 0x8b, 0x48, 0x20],                 // mov r9, [rax+32]
        &[0x4c, 0x8b, 0x50, 0x28],                 // mov r10, [rax+40]
        &[0x4c, 0x89, 0x54, 0x24, 0x20],           // mov [rsp+20h], r10
        &[0xff, 0x10],                             // call [rax]
        &[0x48, 0x83, 0xc4, 0x38, 0xc3],           // add rsp, 38h; ret
    ].concat() };
    let size = if small { 4 } else { 8 };
    let failed = |e: windows::core::Error| Trouble::Failed(format!("the agent of Java could not be loaded: {}", e.message()));
    const DATA: usize = 4096;
    unsafe {
        let at = VirtualAllocEx(process, None, 2 * DATA, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if at.is_null() {
            return Err(Trouble::Failed("no memory could be reserved in the application".into()));
        }
        // One that has not ended still needs it.
        let mut pending = false;
        let done = (|| {
            let block = at as usize + DATA;
            let (mut places, mut written) = (vec![function], Vec::new());
            for t in texts {
                places.push(block + 6 * size + written.len());
                // Java reads them in the letters of Windows.
                written.extend(ansi(t));
            }
            let data: Vec<u8> = places.iter().flat_map(|p| p.to_le_bytes()[..size].to_vec()).chain(written).collect();
            if data.len() > DATA {
                return Err(Trouble::Failed("the path of the agent is too long".into()));
            }
            WriteProcessMemory(process, at, code.as_ptr().cast(), code.len(), None).map_err(failed)?;
            WriteProcessMemory(process, block as *const _, data.as_ptr().cast(), data.len(), None).map_err(failed)?;
            VirtualProtectEx(process, at, DATA, PAGE_EXECUTE_READ, &mut PAGE_PROTECTION_FLAGS::default()).map_err(failed)?;
            let start: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32 = std::mem::transmute(at);
            let thread = CreateRemoteThread(process, None, 0, Some(start), Some(block as *const _), 0, None).map_err(failed)?;
            let ended = WaitForSingleObject(thread, ANSWER.as_millis() as u32) == WAIT_OBJECT_0;
            pending = !ended;
            let mut said = 0;
            let _ = GetExitCodeThread(thread, &mut said);
            let _ = CloseHandle(thread);
            if ended { Ok(said) } else { Err(Trouble::Failed("Java does not take the order".into())) }
        })();
        if !pending {
            let _ = VirtualFreeEx(process, at, 0, MEM_RELEASE);
        }
        done
    }
}

fn ansi(text: &str) -> Vec<u8> {
    use windows::Win32::Globalization::{CP_ACP, WideCharToMultiByte};
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let mut out = vec![0u8; wide.len() * 4];
    let n = unsafe { WideCharToMultiByte(CP_ACP, 0, &wide, Some(&mut out), windows::core::PCSTR::null(), None) };
    out.truncate(n.max(0) as usize);
    out
}
