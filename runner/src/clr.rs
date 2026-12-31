//! Gets into a program of .NET that is open, to see its controls from inside: their properties and methods, and not only what the accessibility tells. The machine of .NET can be
//! asked to load a library and to call something of it, by who is inside of the program: it is called from a thread that is started there, and nothing else is put in it. What it
//! loads is `net.dll`, that of `dotNET`, whose `Door` answers by a pipe. It works with the .NET Framework 4 and with the modern .NET, in 32 and in 64 bits.

use crate::agent::{Trouble, Val, exchange};
use crate::jvm::{ANSWER, connected, entry_of, module_of, own_name, pipe};
use std::fs::File;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx, VirtualProtectEx};
use windows::Win32::System::Threading::{CreateRemoteThread, GetExitCodeThread, WaitForSingleObject};
use windows::core::GUID;

const CLASS: GUID = GUID::from_u128(0x90f1a06e_7712_4762_86b5_7a5eba6bdb02);
const HOST: GUID = GUID::from_u128(0x90f1a06c_7712_4762_86b5_7a5eba6bdb02);
/// Where `Start` and `ExecuteInDefaultAppDomain` are among the functions of `ICLRRuntimeHost`.
const START: usize = 3;
const EXECUTE: usize = 11;

/// A connection with what has been loaded. When it is dropped, who answers ends too.
pub struct Link(File);

impl Link {
    /// `Busy` when .NET is still starting.
    pub fn open(process: HANDLE, pid: u32, small: bool) -> Result<Link, Trouble> {
        let library = crate::parts::find("net.dll").map_err(Trouble::Failed)?;
        let name = own_name(&format!("{}-net-{pid}", openguitest_formats::NAME));
        let door = pipe(&name).map_err(Trouble::Failed)?;
        let size = if small { 4 } else { 8 };
        let failed = |what: &str, code: u32| Trouble::Failed(format!(".NET does not let the agent in: {what} {code:#010x}"));
        // The one that is there: the modern one has its own way of giving it.
        let modern = entry_of(process, small, "coreclr.dll", b"GetCLRRuntimeHost\0").ok();
        let (code, host) = match modern {
            Some(give) => call(process, small, give, &[Given::Data(bytes(&HOST)), Given::Data(vec![0; 8])], 1)?,
            None => {
                // Loading the other one in a program that does not use it would change it.
                if module_of(process, small, "clr.dll").is_none() {
                    return Err(Trouble::Failed("the application has not started .NET 4 or later".into()));
                }
                let bind = entry_of(process, small, "mscoree.dll", b"CorBindToRuntimeEx\0")?;
                call(process, small, bind, &[Given::Data(wide("v4.0.30319")), Given::Number(0), Given::Number(0), Given::Data(bytes(&CLASS)), Given::Data(bytes(&HOST)), Given::Data(vec![0; 8])], 5)?
            }
        };
        let host = number(&host[..size]);
        if (code as i32) < 0 || host == 0 {
            return Err(failed("host", code));
        }
        let table = number(&peek(process, host, size).ok_or_else(|| failed("table", 0))?);
        let function = |i: usize| peek(process, table + i * size, size).map(|b| number(&b)).ok_or_else(|| failed("function", 0));
        // It has already started: this only says that who asks knows it.
        call(process, small, function(START)?, &[Given::Number(host)], 0)?;
        let what = [Given::Number(host), Given::Data(wide(&library.to_string_lossy())), Given::Data(wide("OpenGUITest.Door")), Given::Data(wide("Open")), Given::Data(wide(name.trim_start_matches(r"\\.\pipe\"))), Given::Data(vec![0; 8])];
        let (code, _) = call(process, small, function(EXECUTE)?, &what, 5)?;
        if (code as i32) < 0 {
            return Err(failed("load", code));
        }
        let pipe = connected(door, ANSWER).ok_or_else(|| Trouble::Failed("the agent of .NET does not answer".into()))?;
        Ok(Link(pipe))
    }

    pub fn ask(&mut self, request: Vec<Val>) -> Result<Val, Trouble> {
        let answer = exchange(&mut self.0, &Val::List(request)).map_err(|_| Trouble::Gone)?;
        let second = answer.list().get(1).cloned().unwrap_or(Val::Nil);
        match answer.list().first().map(Val::str) {
            Some("ok") => Ok(second),
            _ => Err(Trouble::Failed(second.str().into())),
        }
    }
}

/// What a function of the program receives: a number, or where what is put there for it is.
enum Given {
    Number(usize),
    Data(Vec<u8>),
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn bytes(id: &GUID) -> Vec<u8> {
    [&id.data1.to_le_bytes()[..], &id.data2.to_le_bytes(), &id.data3.to_le_bytes(), &id.data4].concat()
}

fn number(b: &[u8]) -> usize {
    b.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b))
}

fn peek(process: HANDLE, at: usize, len: usize) -> Option<Vec<u8>> {
    let mut out = vec![0u8; len];
    unsafe { ReadProcessMemory(process, at as *const _, out.as_mut_ptr().cast(), len, None) }.ok().map(|()| out)
}

/// What the thread does: it receives where a block is, with the function and, after it, all that it is given.
fn code(small: bool, count: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    if small {
        out.extend([0x8b, 0x44, 0x24, 0x04]); // mov eax, [esp+4]
        (0..count).rev().for_each(|i| out.extend([0xff, 0x70, 4 * (i as u8 + 1)])); // push [eax+..]
        out.extend([0xff, 0x10, 0xc2, 0x04, 0x00]); // call [eax], that takes them away; ret 4
        return out;
    }
    // Room for the four that go in registers and for the rest, with the stack where Windows wants it.
    let room = (0x28 + count.saturating_sub(4).next_multiple_of(2) * 8) as u8;
    out.extend([0x48, 0x83, 0xec, room]); // sub rsp, room
    out.extend([0x48, 0x89, 0xc8]); // mov rax, rcx
    for i in 4..count {
        out.extend([0x4c, 0x8b, 0x50, 8 * (i as u8 + 1)]); // mov r10, [rax+..]
        out.extend([0x4c, 0x89, 0x54, 0x24, 0x20 + 8 * (i as u8 - 4)]); // mov [rsp+..], r10
    }
    // mov rcx, rdx, r8 and r9, [rax+..]
    for (i, to) in [[0x48, 0x8b, 0x48], [0x48, 0x8b, 0x50], [0x4c, 0x8b, 0x40], [0x4c, 0x8b, 0x48]].into_iter().enumerate().take(count) {
        out.extend(to);
        out.push(8 * (i as u8 + 1));
    }
    out.extend([0xff, 0x10, 0x48, 0x83, 0xc4, room, 0xc3]); // call [rax]; add rsp, room; ret
    out
}

/// Calls a function of the program in a thread of its own: what it gives back, and how the data of one of what it was given is left.
fn call(process: HANDLE, small: bool, function: usize, given: &[Given], back: usize) -> Result<(u32, Vec<u8>), Trouble> {
    let size = if small { 4 } else { 8 };
    let failed = |e: windows::core::Error| Trouble::Failed(format!("the agent of .NET could not be loaded: {}", e.message()));
    const PAGE: usize = 4096;
    let code = code(small, given.len());
    let all: usize = given.iter().map(|g| if let Given::Data(d) = g { d.len().next_multiple_of(8) } else { 0 }).sum::<usize>() + (given.len() + 1) * size + 8;
    unsafe {
        let at = VirtualAllocEx(process, None, PAGE + all, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if at.is_null() {
            return Err(Trouble::Failed("no memory could be reserved in the application".into()));
        }
        // One that has not ended still needs it.
        let mut pending = false;
        let done = (|| {
            let block = at as usize + PAGE;
            let start = ((given.len() + 1) * size).next_multiple_of(8);
            let (mut words, mut data, mut place) = (vec![function], Vec::new(), 0);
            for (i, g) in given.iter().enumerate() {
                words.push(match g {
                    Given::Number(n) => *n,
                    Given::Data(d) => {
                        let there = block + start + data.len();
                        if i == back {
                            place = there;
                        }
                        data.extend(d);
                        data.resize(data.len().next_multiple_of(8), 0);
                        there
                    }
                });
            }
            let mut all: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()[..size].to_vec()).collect();
            all.resize(start, 0);
            all.extend(data);
            WriteProcessMemory(process, at, code.as_ptr().cast(), code.len(), None).map_err(failed)?;
            WriteProcessMemory(process, block as *const _, all.as_ptr().cast(), all.len(), None).map_err(failed)?;
            VirtualProtectEx(process, at, PAGE, PAGE_EXECUTE_READ, &mut PAGE_PROTECTION_FLAGS::default()).map_err(failed)?;
            let begin: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32 = std::mem::transmute(at);
            let thread = CreateRemoteThread(process, None, 0, Some(begin), Some(block as *const _), 0, None).map_err(failed)?;
            let ended = WaitForSingleObject(thread, Duration::as_millis(&ANSWER) as u32) == WAIT_OBJECT_0;
            pending = !ended;
            let mut said = 0;
            let _ = GetExitCodeThread(thread, &mut said);
            let _ = CloseHandle(thread);
            if !ended {
                return Err(Trouble::Failed(".NET does not take the order".into()));
            }
            Ok((said, if place == 0 { vec![] } else { peek(process, place, 8).unwrap_or_default() }))
        })();
        if !pending {
            let _ = VirtualFreeEx(process, at, 0, MEM_RELEASE);
        }
        done
    }
}
