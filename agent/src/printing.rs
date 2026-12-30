//! When it is asked for, keeps the program away from real printers, so that whatever printer it opens becomes one of the
//! allowed ones, and documents are not sent to other programs to be printed; and writes down the documents and the pages
//! that it opens with other programs, instead of opening them.
//!
//! Windows functions compiled for 32 bits start with a two-byte instruction that does nothing, after
//! five spare bytes: a jump placed there diverts every caller, and skipping it is the original. Some
//! are only a jump to another library, which is copied apart to reach the original.

use crate::win;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};

/// Printers that may be used, and the one that takes the place of any other. The runner can change
/// them, and the program prints from several threads: a new list takes the place of the old one, that
/// stays in memory because somebody may be reading it.
static PRINTERS: AtomicUsize = AtomicUsize::new(0);

/// `None` while nothing is diverted.
fn printers() -> Option<&'static (Vec<String>, String)> {
    unsafe { (PRINTERS.load(SeqCst) as *const (Vec<String>, String)).as_ref() }
}

fn allowed(name: &str) -> bool {
    printers().is_none_or(|p| p.0.iter().any(|a| a.eq_ignore_ascii_case(name)))
}

fn other() -> &'static str {
    printers().map_or("", |p| &p.1)
}

static OPEN_PRINTER: AtomicUsize = AtomicUsize::new(0);
static CREATE_DC: AtomicUsize = AtomicUsize::new(0);
static CREATE_IC: AtomicUsize = AtomicUsize::new(0);
/// Whether the documents and the pages are written down.
static HOLD: AtomicU32 = AtomicU32::new(0);
static SHELL: AtomicUsize = AtomicUsize::new(0);
static SHELL_EX: AtomicUsize = AtomicUsize::new(0);

unsafe fn text(p: *const u16) -> String {
    unsafe {
        let len = (0..512).find(|&i| *p.add(i) == 0).unwrap_or(0);
        String::from_utf16_lossy(core::slice::from_raw_parts(p, len))
    }
}

/// The name to use instead, when it is not one of the virtual printers.
unsafe fn replacement(name: *const u16) -> Option<Vec<u16>> {
    // Low values are not pointers, and without a name it is the print server.
    if (name as usize) < 0x10000 {
        return None;
    }
    let name = unsafe { text(name) };
    // "Printer,options" and "\\.\DISPLAY1"
    let plain = name.split(',').next().unwrap_or("");
    if plain.is_empty() || plain.starts_with(r"\\.\") || allowed(plain) {
        return None;
    }
    Some(other().encode_utf16().chain([0]).collect())
}

unsafe extern "system" fn open_printer(name: *const u16, handle: *mut usize, defaults: usize) -> i32 {
    unsafe {
        let original: unsafe extern "system" fn(*const u16, *mut usize, usize) -> i32 = core::mem::transmute(OPEN_PRINTER.load(SeqCst));
        let other = replacement(name);
        original(other.as_ref().map_or(name, |o| o.as_ptr()), handle, defaults)
    }
}

unsafe fn create(original: usize, driver: *const u16, device: *const u16, port: *const u16, mode: *const u16) -> usize {
    unsafe {
        let original: unsafe extern "system" fn(*const u16, *const u16, *const u16, *const u16) -> usize = core::mem::transmute(original);
        let display = driver as usize >= 0x10000 && text(driver).eq_ignore_ascii_case("DISPLAY");
        match if display { None } else { replacement(device) } {
            None => original(driver, device, port, mode),
            Some(other) => {
                // The settings begin with the name of the printer they were made for.
                let own = !mode.is_null() && text(mode).eq_ignore_ascii_case(self::other());
                original(driver, other.as_ptr(), core::ptr::null(), if own { mode } else { core::ptr::null() })
            }
        }
    }
}

unsafe extern "system" fn create_dc(a: *const u16, b: *const u16, c: *const u16, d: *const u16) -> usize {
    unsafe { create(CREATE_DC.load(SeqCst), a, b, c, d) }
}

unsafe extern "system" fn create_ic(a: *const u16, b: *const u16, c: *const u16, d: *const u16) -> usize {
    unsafe { create(CREATE_IC.load(SeqCst), a, b, c, d) }
}

unsafe fn prints(verb: *const u16) -> bool {
    printers().is_some() && verb as usize >= 0x10000 && unsafe { text(verb) }.to_ascii_lowercase().starts_with("print")
}

/// What the program asked Windows to open, since the last time that it was asked for.
static mut HELD: Vec<String> = Vec::new();
static HOLDING: AtomicU32 = AtomicU32::new(0);

/// Written by any thread of the program and read by the agent, one at a time.
fn held_list<T>(f: impl FnOnce(&mut Vec<String>) -> T) -> T {
    while HOLDING.compare_exchange(0, 1, SeqCst, SeqCst).is_err() {
        unsafe { win::Sleep(1) };
    }
    let r = f(unsafe { &mut *core::ptr::addr_of_mut!(HELD) });
    HOLDING.store(0, SeqCst);
    r
}

pub fn held() -> Vec<String> {
    held_list(core::mem::take)
}

/// Anything but a program or a script, that are part of what is tested.
unsafe fn holds(file: *const u16) -> bool {
    if HOLD.load(SeqCst) == 0 || (file as usize) < 0x10000 {
        return false;
    }
    let file = unsafe { text(file) };
    let low = file.trim_matches([' ', '"']).to_ascii_lowercase();
    // A drive has a single letter before the colon; everything else there is a protocol.
    let protocol = low.split(':').next().filter(|p| low.contains(':') && p.len() > 1 && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-'));
    let kind = low.rsplit(['\\', '/']).next().unwrap_or("").rsplit_once('.').map_or("", |k| k.1);
    let is = protocol.is_some() || low.starts_with("www.") || !["", "exe", "com", "bat", "cmd", "lnk", "vbs", "ps1", "msi"].contains(&kind);
    if is {
        held_list(|l| l.push(file));
    }
    is
}

/// What ShellExecute returns when it goes well.
const DONE: usize = 42;

unsafe extern "system" fn shell(h: usize, verb: *const u16, file: *const u16, args: usize, dir: usize, show: i32) -> usize {
    unsafe {
        if prints(verb) || holds(file) {
            return DONE;
        }
        let original: unsafe extern "system" fn(usize, *const u16, *const u16, usize, usize, i32) -> usize = core::mem::transmute(SHELL.load(SeqCst));
        original(h, verb, file, args, dir, show)
    }
}

unsafe extern "system" fn shell_ex(info: *mut usize) -> i32 {
    unsafe {
        // SHELLEXECUTEINFO: verb and file in the fourth and fifth words, result in the ninth.
        if prints(*info.add(3) as *const u16) || holds(*info.add(4) as *const u16) {
            *info.add(8) = DONE;
            return 1;
        }
        let original: unsafe extern "system" fn(*mut usize) -> i32 = core::mem::transmute(SHELL_EX.load(SeqCst));
        original(info)
    }
}

unsafe fn divert(module: &str, function: &core::ffi::CStr, to: usize, original: &AtomicUsize) -> bool {
    unsafe {
        if original.load(SeqCst) != 0 {
            return true;
        }
        let name: Vec<u16> = module.encode_utf16().chain([0]).collect();
        let at = win::GetProcAddress(win::LoadLibraryW(name.as_ptr()), function.as_ptr().cast());
        if at == 0 || (0..5).any(|i| !matches!(*((at - 5 + i) as *const u8), 0xcc | 0x90)) {
            return false;
        }
        let rest = match (at as *const u16).read_unaligned() {
            // mov edi, edi
            0xff8b => at + 2,
            // jmp [address]
            0x25ff => {
                // It is written first and only then can it run: never both at once.
                let copy = win::VirtualAlloc(0, 16, 0x3000, win::READ_WRITE);
                if copy == 0 {
                    return false;
                }
                core::ptr::copy_nonoverlapping(at as *const u8, copy as *mut u8, 6);
                if win::VirtualProtect(copy, 16, win::EXECUTE_READ, &mut 0) == 0 {
                    return false;
                }
                win::FlushInstructionCache(usize::MAX, copy, 6);
                copy
            }
            _ => return false,
        };
        let mut before = 0;
        // Here both are needed for a moment: other threads of the program may be running what is in the same page.
        if win::VirtualProtect(at - 5, 7, win::EXECUTE_READ_WRITE, &mut before) == 0 {
            return false;
        }
        original.store(rest, SeqCst);
        *((at - 5) as *mut u8) = 0xe9;
        ((at - 4) as *mut u32).write_unaligned(to.wrapping_sub(at) as u32);
        // A short jump back, in a single write: another thread sees all of it or nothing.
        (at as *mut u16).write_volatile(0xf9eb);
        win::VirtualProtect(at - 5, 7, before, &mut before);
        win::FlushInstructionCache(usize::MAX, at - 5, 7);
        true
    }
}

/// True only when every way is diverted. The last printer takes the place of those that are not in the list.
pub fn protect(names: Vec<String>, documents: bool) -> bool {
    unsafe {
        HOLD.store(documents.into(), SeqCst);
        if let Some(last) = names.last().cloned() {
            PRINTERS.store(Box::into_raw(Box::new((names, last))) as usize, SeqCst);
        }
        divert("winspool.drv", c"OpenPrinterW", open_printer as *const () as usize, &OPEN_PRINTER)
            & divert("gdi32.dll", c"CreateDCW", create_dc as *const () as usize, &CREATE_DC)
            & divert("gdi32.dll", c"CreateICW", create_ic as *const () as usize, &CREATE_IC)
            & divert("shell32.dll", c"ShellExecuteW", shell as *const () as usize, &SHELL)
            & divert("shell32.dll", c"ShellExecuteExW", shell_ex as *const () as usize, &SHELL_EX)
    }
}
