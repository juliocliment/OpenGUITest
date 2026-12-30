//! `library32.exe`: where the libraries of 32 bits that a script uses are loaded, because a program of 64, as the runner, cannot. The runner opens it and asks it for each call; it has no
//! window. Those of 64 bits go in the same way, in another `OpenGUITestRunner.exe`. As the agent, without standard library or C runtime.

#![no_std]
#![no_main]
#![allow(clippy::missing_safety_doc)]

extern crate alloc;

#[path = "../../agent/src/bare.rs"]
mod bare;
pub mod host;
#[allow(dead_code)]
#[path = "../../agent/src/win.rs"]
mod win;

/// A bug of this program: the runner says that it has ended.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    host::end(101)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn start() -> ! {
    host::serve()
}
