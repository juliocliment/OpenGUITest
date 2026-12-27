//! Agent loaded inside the program.exe (Delphi 10.2, Win32). It reads Delphi's own type information to
//! find controls and to read, write or call their members by name, always on the main thread.
//!
//! No standard library and no C runtime: the DLL only imports Windows functions.

#![no_std]
#![allow(non_snake_case, clippy::missing_safety_doc)]

extern crate alloc;

mod asm;
mod delphi;
mod printing;
mod protocol;
mod server;
mod win;

use core::alloc::{GlobalAlloc, Layout};
use core::ffi::c_void;

struct Heap;

unsafe impl GlobalAlloc for Heap {
    // The process heap aligns to 8 bytes, enough for everything allocated here.
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { win::HeapAlloc(win::GetProcessHeap(), 0, l.size().max(1)) }
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        unsafe { win::HeapFree(win::GetProcessHeap(), 0, p) };
    }
    unsafe fn realloc(&self, p: *mut u8, _: Layout, size: usize) -> *mut u8 {
        unsafe { win::HeapReAlloc(win::GetProcessHeap(), 0, p, size.max(1)) }
    }
}

#[global_allocator]
static HEAP: Heap = Heap;

/// A bug in the agent must not close the program: it becomes an exception that `asm::guarded` catches.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe {
        win::RaiseException(asm::AGENT_PANIC, 1, 0, core::ptr::null());
        win::ExitThread(1)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(module: usize, reason: u32, _: usize) -> i32 {
    if reason == 1 {
        unsafe {
            win::DisableThreadLibraryCalls(module);
            server::start(module);
        }
    }
    1
}

// Functions the compiler expects from a C runtime. Volatile accesses keep it from turning these
// loops into calls to themselves.
#[unsafe(no_mangle)]
unsafe extern "C" fn memcpy(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void {
    for i in 0..n {
        unsafe { (d as *mut u8).add(i).write_volatile(*(s as *const u8).add(i)) };
    }
    d
}
#[unsafe(no_mangle)]
unsafe extern "C" fn memmove(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void {
    if (d as usize) <= s as usize {
        return unsafe { memcpy(d, s, n) };
    }
    for i in (0..n).rev() {
        unsafe { (d as *mut u8).add(i).write_volatile(*(s as *const u8).add(i)) };
    }
    d
}
#[unsafe(no_mangle)]
unsafe extern "C" fn memset(d: *mut c_void, c: i32, n: usize) -> *mut c_void {
    for i in 0..n {
        unsafe { (d as *mut u8).add(i).write_volatile(c as u8) };
    }
    d
}
#[unsafe(no_mangle)]
unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    for i in 0..n {
        let (x, y) = unsafe { ((a as *const u8).add(i).read_volatile(), (b as *const u8).add(i).read_volatile()) };
        if x != y {
            return i32::from(x) - i32::from(y);
        }
    }
    0
}
#[unsafe(no_mangle)]
static _fltused: i32 = 0x9875;
#[unsafe(no_mangle)]
unsafe extern "C" fn strlen(s: *const core::ffi::c_char) -> usize {
    (0..).find(|&i| unsafe { s.add(i).read_volatile() } == 0).unwrap_or(0)
}

/// Exception handler of the precompiled Rust library. It never handles anything ("continue
/// search"): exceptions end in `asm::guarded`.
#[unsafe(no_mangle)]
extern "C" fn __CxxFrameHandler3() -> i32 {
    1
}

/// 64-bit division for 32-bit code, bit by bit: dividing here would call itself.
extern "C" fn divide(a: u64, b: u64) -> u64 {
    let (mut quotient, mut rest) = (0u64, 0u64);
    for i in (0..64).rev() {
        rest = rest << 1 | (a >> i & 1);
        if rest >= b {
            rest -= b;
            quotient |= 1 << i;
        }
    }
    quotient
}

// The compiler calls __aulldiv with the operands on the stack and expects it to remove them.
core::arch::global_asm!(
    ".globl __aulldiv",
    "__aulldiv:",
    "push dword ptr [esp + 16]",
    "push dword ptr [esp + 16]",
    "push dword ptr [esp + 16]",
    "push dword ptr [esp + 16]",
    "call {divide}",
    "add esp, 16",
    "ret 16",
    divide = sym divide,
);
