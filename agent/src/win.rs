//! Windows functions used by the agent.

pub type Hwnd = usize;

/// What can be done with a piece of memory: PAGE_READWRITE, PAGE_EXECUTE_READ and PAGE_EXECUTE_READWRITE.
pub const READ_WRITE: u32 = 0x04;
pub const EXECUTE_READ: u32 = 0x20;
pub const EXECUTE_READ_WRITE: u32 = 0x40;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
pub struct WndClass {
    pub style: u32,
    pub proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    pub class_extra: i32,
    pub window_extra: i32,
    pub instance: usize,
    pub icon: usize,
    pub cursor: usize,
    pub background: usize,
    pub menu_name: *const u16,
    pub class_name: *const u16,
}

#[repr(C)]
#[derive(Default)]
pub struct MemoryInfo {
    pub base: usize,
    pub allocation: usize,
    pub allocation_protect: u32,
    pub size: usize,
    pub state: u32,
    pub protect: u32,
    pub kind: u32,
}

#[link(name = "kernel32", kind = "raw-dylib", import_name_type = "undecorated")]
unsafe extern "system" {
    pub fn GetProcessHeap() -> usize;
    pub fn HeapAlloc(heap: usize, flags: u32, size: usize) -> *mut u8;
    pub fn HeapReAlloc(heap: usize, flags: u32, p: *mut u8, size: usize) -> *mut u8;
    pub fn HeapFree(heap: usize, flags: u32, p: *mut u8) -> i32;
    pub fn RaiseException(code: u32, flags: u32, count: u32, args: *const usize);
    pub fn RtlUnwind(frame: usize, target: usize, record: usize, value: usize);
    pub fn ExitThread(code: u32) -> !;
    pub fn DisableThreadLibraryCalls(module: usize) -> i32;
    pub fn CreateThread(sec: usize, stack: usize, start: unsafe extern "system" fn(usize) -> u32, arg: usize, flags: u32, id: *mut u32) -> usize;
    pub fn CloseHandle(h: usize) -> i32;
    pub fn OpenThread(access: u32, inherit: i32, id: u32) -> usize;
    pub fn SuspendThread(thread: usize) -> u32;
    pub fn ResumeThread(thread: usize) -> u32;
    pub fn GetThreadContext(thread: usize, context: *mut Context) -> i32;
    pub fn Sleep(ms: u32);
    pub fn GetCurrentProcessId() -> u32;
    pub fn GetModuleHandleW(name: *const u16) -> usize;
    pub fn GetProcAddress(module: usize, name: *const u8) -> usize;
    pub fn GlobalFindAtomW(name: *const u16) -> u16;
    pub fn VirtualQuery(p: usize, info: *mut MemoryInfo, size: usize) -> usize;
    pub fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, max: u32, out: u32, inp: u32, timeout: u32, sec: usize) -> usize;
    pub fn ConnectNamedPipe(pipe: usize, overlapped: usize) -> i32;
    pub fn DisconnectNamedPipe(pipe: usize) -> i32;
    pub fn ReadFile(h: usize, buf: *mut u8, len: u32, read: *mut u32, overlapped: usize) -> i32;
    pub fn WriteFile(h: usize, buf: *const u8, len: u32, written: *mut u32, overlapped: usize) -> i32;
    pub fn GetLastError() -> u32;
    pub fn LoadLibraryW(name: *const u16) -> usize;
    pub fn VirtualAlloc(p: usize, size: usize, kind: u32, protect: u32) -> usize;
    pub fn VirtualProtect(p: usize, size: usize, to: u32, before: *mut u32) -> i32;
    pub fn FlushInstructionCache(process: usize, p: usize, size: usize) -> i32;
    pub fn GetCurrentThreadId() -> u32;
}

#[link(name = "user32", kind = "raw-dylib", import_name_type = "undecorated")]
unsafe extern "system" {
    pub fn EnumWindows(f: unsafe extern "system" fn(Hwnd, isize) -> i32, arg: isize) -> i32;
    pub fn EnumChildWindows(h: Hwnd, f: unsafe extern "system" fn(Hwnd, isize) -> i32, arg: isize) -> i32;
    pub fn GetWindowThreadProcessId(h: Hwnd, pid: *mut u32) -> u32;
    pub fn GetPropW(h: Hwnd, name: usize) -> usize;
    pub fn GetWindowRect(h: Hwnd, r: *mut Rect) -> i32;
    pub fn GetClassNameW(h: Hwnd, name: *mut u16, max: i32) -> i32;
    pub fn ClientToScreen(h: Hwnd, p: *mut Point) -> i32;
    pub fn IsWindowVisible(h: Hwnd) -> i32;
    pub fn IsWindowEnabled(h: Hwnd) -> i32;
    pub fn SetFocus(h: Hwnd) -> Hwnd;
    pub fn IsWindow(h: Hwnd) -> i32;
    pub fn SetWindowsHookExW(id: i32, f: unsafe extern "system" fn(i32, usize, isize) -> isize, module: usize, thread: u32) -> usize;
    pub fn UnhookWindowsHookEx(h: usize) -> i32;
    pub fn CallNextHookEx(h: usize, code: i32, w: usize, l: isize) -> isize;
    pub fn PostThreadMessageW(thread: u32, msg: u32, w: usize, l: isize) -> i32;
    pub fn PostMessageW(h: Hwnd, msg: u32, w: usize, l: isize) -> i32;
    pub fn SendMessageW(h: Hwnd, msg: u32, w: usize, l: isize) -> isize;
    pub fn GetKeyboardState(keys: *mut u8) -> i32;
    pub fn SetKeyboardState(keys: *const u8) -> i32;
    pub fn SendMessageTimeoutW(h: Hwnd, msg: u32, w: usize, l: isize, flags: u32, ms: u32, result: *mut usize) -> isize;
    pub fn DefWindowProcW(h: Hwnd, msg: u32, w: usize, l: isize) -> isize;
    pub fn RegisterClassW(c: *const WndClass) -> u16;
    pub fn CreateWindowExW(
        ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Hwnd, menu: usize,
        instance: usize, param: usize,
    ) -> Hwnd;
}

#[link(name = "oleaut32", kind = "raw-dylib", import_name_type = "undecorated")]
unsafe extern "system" {
    pub fn VariantClear(v: *mut u8) -> i32;
    pub fn VariantChangeType(to: *mut u8, from: *const u8, flags: u16, kind: u16) -> i32;
    pub fn SysFreeString(s: *const u16);
}

/// CONTEXT of a 32-bit thread: only what tells where it is.
#[repr(C, align(16))]
pub struct Context {
    pub flags: u32,
    skipped: [u32; 45],
    pub eip: u32,
    rest: [u32; 134],
}

impl Context {
    pub fn control() -> Context {
        Context { flags: 0x10001, skipped: [0; 45], eip: 0, rest: [0; 134] }
    }
}
