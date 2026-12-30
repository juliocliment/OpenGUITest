# Reference: agent-delphi

`agent.dll`: what is loaded in the Delphi programs.

Made from the comments of the code by `formats/tests/reference.rs`: it is not changed by hand. Only what a file offers to the others.

## asm.rs

Delphi's register calling convention and structured exception handling, both in assembler.

- `const DELPHI_EXCEPTION: u32`
- `const AGENT_PANIC: u32`
- `struct Call`: Call to a Delphi routine: first three words in EAX, EDX and ECX, the rest on the stack from left to right, removed by the callee.
- `unsafe fn invoke(c: &mut Call) -> Result<(), (u32, usize)>`: Runs the call; on an exception returns its code and the Delphi exception object, if any.
- `fn protect(f: &mut dyn FnMut()) -> Result<(), (u32, usize)>`: Runs agent code that touches the program's memory: a bad pointer becomes an error.

## bare.rs

What a program without standard library or C runtime needs: memory, and the functions that the compiler expects. `library32.exe` has it too.

## delphi.rs

Run-time type information of Delphi 10.2 (Win32): members of an object by name.

- `type R<T> = Result<T, String>`
- `fn forget()`: For each request: between two of them the program may have freed any of it.
- `fn is_object(o: P) -> bool`
- `fn class_name(o: P) -> R<String>`
- `fn inherits(o: P, class: &str) -> bool`
- `fn members(o: P) -> R<Vec<Val>>`: Everything an object has, its own class first: `[kind, class, name, type, writable, [[name, type, by reference], ...], result]`. The same tables as `find_in`, from beginning to end.
- `fn kind(o: P, name: &str) -> R<&'static str>`: `property`, `field`, `indexed` or `method`, as in `members`; empty when there is none.
- `fn get_many(o: P, name: &str, indexes: impl Iterator<Item = Vec<Val>>) -> R<Vec<Val>>`: Reads an indexed property many times, looking for it only once.
- `fn get(o: P, name: &str, args: &[Val]) -> R<Val>`: Reads a property or field, or calls a method.
- `fn default_item(o: P, args: &[Val]) -> R<Val>`
- `fn set(o: P, name: &str, args: &[Val], v: &Val) -> R<()>`
- `fn object(o: P, name: &str) -> Option<P>`: Object kept in a property or field. Never through a method: looking for something must not do anything, and a control has methods called Click or Close.
- `fn name(o: P) -> String`
- `fn controls(o: P) -> Vec<P>`: Child controls of a container.
- `fn window(o: P) -> usize`: Window of a control, without creating it as the `Handle` property would.

## lib.rs

Agent loaded inside the program.exe (Delphi 10.2, Win32). It reads Delphi's own type information to
find controls and to read, write or call their members by name, always on the main thread.

No standard library and no C runtime: the DLL only imports Windows functions.

## printing.rs

When it is asked for, keeps the program away from real printers, so that whatever printer it opens becomes one of the
allowed ones, and documents are not sent to other programs to be printed; and writes down the documents and the pages
that it opens with other programs, instead of opening them.

Windows functions compiled for 32 bits start with a two-byte instruction that does nothing, after
five spare bytes: a jump placed there diverts every caller, and skipping it is the original. Some
are only a jump to another library, which is copied apart to reach the original.

- `fn held() -> Vec<String>`
- `fn protect(names: Vec<String>, documents: bool) -> bool`: True only when every way is diverted. The last printer takes the place of those that are not in the list.

## protocol.rs

Messages exchanged with the runner: a list of values, preceded by its length in bytes.
The runner has the same code in `agent.rs`.

- `enum Val`

**`Val`**

- `fn int(&self) -> i64`
- `fn str(&self) -> &str`
- `fn list(&self) -> &[Val]`

**In the file**

- `fn write(v: &Val, out: &mut Vec<u8>)`
- `fn read(b: &mut &[u8]) -> Option<Val>`

## server.rs

Named pipe that receives the requests, and their execution on the program's main thread.

- `unsafe fn start(module: usize)`

## win.rs

Windows functions used by the agent.

- `type Hwnd = usize`
- `const READ_WRITE: u32`: What can be done with a piece of memory: PAGE_READWRITE, PAGE_EXECUTE_READ and PAGE_EXECUTE_READWRITE.
- `const EXECUTE_READ: u32`
- `const EXECUTE_READ_WRITE: u32`
- `struct Rect`
- `struct Point`
- `struct WndClass`
- `struct MemoryInfo`
- `fn GetProcessHeap() -> usize`
- `fn HeapAlloc(heap: usize, flags: u32, size: usize) -> *mut u8`
- `fn HeapReAlloc(heap: usize, flags: u32, p: *mut u8, size: usize) -> *mut u8`
- `fn HeapFree(heap: usize, flags: u32, p: *mut u8) -> i32`
- `fn RaiseException(code: u32, flags: u32, count: u32, args: *const usize)`
- `fn RtlUnwind(frame: usize, target: usize, record: usize, value: usize)`
- `fn ExitThread(code: u32) -> !`
- `fn DisableThreadLibraryCalls(module: usize) -> i32`
- `fn CreateThread(sec: usize, stack: usize, start: unsafe extern "system" fn(usize) -> u32, arg: usize, flags: u32, id: *mut u32) -> usize`
- `fn CloseHandle(h: usize) -> i32`
- `fn OpenThread(access: u32, inherit: i32, id: u32) -> usize`
- `fn SuspendThread(thread: usize) -> u32`
- `fn ResumeThread(thread: usize) -> u32`
- `fn GetThreadContext(thread: usize, context: *mut Context) -> i32`
- `fn Sleep(ms: u32)`
- `fn GetCurrentProcessId() -> u32`
- `fn GetModuleHandleW(name: *const u16) -> usize`
- `fn GetProcAddress(module: usize, name: *const u8) -> usize`
- `fn GlobalFindAtomW(name: *const u16) -> u16`
- `fn VirtualQuery(p: usize, info: *mut MemoryInfo, size: usize) -> usize`
- `fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, max: u32, out: u32, inp: u32, timeout: u32, sec: usize) -> usize`
- `fn ConnectNamedPipe(pipe: usize, overlapped: usize) -> i32`
- `fn DisconnectNamedPipe(pipe: usize) -> i32`
- `fn ReadFile(h: usize, buf: *mut u8, len: u32, read: *mut u32, overlapped: usize) -> i32`
- `fn WriteFile(h: usize, buf: *const u8, len: u32, written: *mut u32, overlapped: usize) -> i32`
- `fn GetLastError() -> u32`
- `fn LoadLibraryW(name: *const u16) -> usize`
- `fn VirtualAlloc(p: usize, size: usize, kind: u32, protect: u32) -> usize`
- `fn VirtualProtect(p: usize, size: usize, to: u32, before: *mut u32) -> i32`
- `fn FlushInstructionCache(process: usize, p: usize, size: usize) -> i32`
- `fn GetCurrentThreadId() -> u32`
- `fn EnumWindows(f: unsafe extern "system" fn(Hwnd, isize) -> i32, arg: isize) -> i32`
- `fn EnumChildWindows(h: Hwnd, f: unsafe extern "system" fn(Hwnd, isize) -> i32, arg: isize) -> i32`
- `fn GetWindowThreadProcessId(h: Hwnd, pid: *mut u32) -> u32`
- `fn GetPropW(h: Hwnd, name: usize) -> usize`
- `fn GetWindowRect(h: Hwnd, r: *mut Rect) -> i32`
- `fn GetClassNameW(h: Hwnd, name: *mut u16, max: i32) -> i32`
- `fn ClientToScreen(h: Hwnd, p: *mut Point) -> i32`
- `fn IsWindowVisible(h: Hwnd) -> i32`
- `fn IsWindowEnabled(h: Hwnd) -> i32`
- `fn SetFocus(h: Hwnd) -> Hwnd`
- `fn IsWindow(h: Hwnd) -> i32`
- `fn SetWindowsHookExW(id: i32, f: unsafe extern "system" fn(i32, usize, isize) -> isize, module: usize, thread: u32) -> usize`
- `fn UnhookWindowsHookEx(h: usize) -> i32`
- `fn CallNextHookEx(h: usize, code: i32, w: usize, l: isize) -> isize`
- `fn PostThreadMessageW(thread: u32, msg: u32, w: usize, l: isize) -> i32`
- `fn PostMessageW(h: Hwnd, msg: u32, w: usize, l: isize) -> i32`
- `fn SendMessageW(h: Hwnd, msg: u32, w: usize, l: isize) -> isize`
- `fn GetKeyboardState(keys: *mut u8) -> i32`
- `fn SetKeyboardState(keys: *const u8) -> i32`
- `fn SendMessageTimeoutW(h: Hwnd, msg: u32, w: usize, l: isize, flags: u32, ms: u32, result: *mut usize) -> isize`
- `fn DefWindowProcW(h: Hwnd, msg: u32, w: usize, l: isize) -> isize`
- `fn RegisterClassW(c: *const WndClass) -> u16`
- `fn CreateWindowExW( ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Hwnd, menu: usize, instance: usize, param: usize, ) -> Hwnd`
- `fn VariantClear(v: *mut u8) -> i32`
- `fn VariantChangeType(to: *mut u8, from: *const u8, flags: u16, kind: u16) -> i32`
- `fn SysFreeString(s: *const u16)`
- `struct Context`: CONTEXT of a 32-bit thread: only what tells where it is.

**`Context`**

- `fn control() -> Context`
