//! Agent loaded inside the program.exe (Delphi 10.2, Win32). It reads Delphi's own type information to
//! find controls and to read, write or call their members by name, always on the main thread.
//!
//! No standard library and no C runtime: the DLL only imports Windows functions.

#![no_std]
#![allow(non_snake_case, clippy::missing_safety_doc)]

extern crate alloc;

mod asm;
mod bare;
mod delphi;
mod printing;
mod protocol;
mod server;
mod win;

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
