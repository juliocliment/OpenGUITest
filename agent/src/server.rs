//! Named pipe that receives the requests, and their execution on the program's main thread.

use crate::protocol::{self, Val};
use crate::win::{self, Hwnd, Point, Rect};
use crate::{asm, delphi, printing};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};

static MODULE: AtomicUsize = AtomicUsize::new(0);
/// Hidden window created on the main thread: sending it a message runs code there.
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// Window of the last button that notified a click, and how many there have been.
static CLICKED: AtomicUsize = AtomicUsize::new(0);
static CLICKS: AtomicU32 = AtomicU32::new(0);
/// Global atom with which the VCL links a window to its object.
static ATOM: AtomicUsize = AtomicUsize::new(0);

const RUN: u32 = 0x8000 + 0x4A7;
const RUN_LATER: u32 = RUN + 1;
const INVALID: usize = usize::MAX;

fn z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub unsafe fn start(module: usize) {
    MODULE.store(module, SeqCst);
    unsafe {
        let h = win::CreateThread(0, 0, serve, 0, 0, core::ptr::null_mut());
        win::CloseHandle(h);
    }
}

unsafe extern "system" fn serve(_: usize) -> u32 {
    unsafe {
        let name = z(&format!(concat!(r"\\.\pipe\", env!("CARGO_PKG_NAME"), "-{}"), win::GetCurrentProcessId()));
        // Duplex and first instance; byte mode, rejecting remote clients.
        let pipe = win::CreateNamedPipeW(name.as_ptr(), 0x0008_0003, 8, 1, 1 << 16, 1 << 16, 0, 0);
        if pipe == INVALID {
            return 1;
        }
        loop {
            // 535: the client was faster.
            if win::ConnectNamedPipe(pipe, 0) != 0 || win::GetLastError() == 535 {
                while let Some(request) = receive(pipe) {
                    let answer = attend(request);
                    let mut body = Vec::new();
                    protocol::write(&answer, &mut body);
                    let mut all = (body.len() as u32).to_le_bytes().to_vec();
                    all.append(&mut body);
                    let mut done = 0;
                    if win::WriteFile(pipe, all.as_ptr(), all.len() as u32, &mut done, 0) == 0 {
                        break;
                    }
                }
            }
            win::DisconnectNamedPipe(pipe);
        }
    }
}

unsafe fn receive(pipe: usize) -> Option<Val> {
    unsafe fn exact(pipe: usize, buf: &mut [u8]) -> bool {
        let mut at = 0;
        while at < buf.len() {
            let mut n = 0;
            let ok = unsafe { win::ReadFile(pipe, buf[at..].as_mut_ptr(), (buf.len() - at) as u32, &mut n, 0) };
            if ok == 0 || n == 0 {
                return false;
            }
            at += n as usize;
        }
        true
    }
    unsafe {
        let mut head = [0u8; 4];
        if !exact(pipe, &mut head) {
            return None;
        }
        let len = u32::from_le_bytes(head) as usize;
        if len > 1 << 24 {
            return None;
        }
        let mut body = vec![0u8; len];
        if !exact(pipe, &mut body) {
            return None;
        }
        protocol::read(&mut &body[..])
    }
}

struct Job {
    request: Val,
    answer: Option<Result<Val, String>>,
    /// How far the main thread is with it.
    done: AtomicU32,
    /// Nobody waits for it, but its answer will be asked for.
    kept: bool,
}

/// Nobody has begun it.
const WAITING: u32 = 0;
const DONE: u32 = 1;
const RUNNING: u32 = 2;
/// It was not begun in time, and it will not be: Windows takes out of the queue a message that expires.
const LOST: u32 = 3;

/// The request that took too long and is still being attended. Only one: another on top of it would
/// make the program work twice, and asking again and again it would never end.
static PENDING: AtomicUsize = AtomicUsize::new(0);

fn bytes(v: &Val) -> Vec<u8> {
    let mut out = Vec::new();
    protocol::write(v, &mut out);
    out
}

fn error(kind: &str, text: String) -> Val {
    Val::List(vec![Val::Str(kind.into()), Val::Str(text)])
}

/// `["ok", value]`, `["error", text]` or `["busy", text]`.
unsafe fn attend(request: Val) -> Val {
    unsafe {
        if !attach() {
            return error("busy", "the application has no windows yet or does not attend to messages".into());
        }
        match request.list().first().map(Val::str) {
            Some("idle") => return Val::List(vec![Val::Str("ok".into()), Val::Bool(idle())]),
            // The same, by its name, to explain why the program is busy.
            Some("waiting") => return Val::List(vec![Val::Str("ok".into()), Val::Str(waiting().unwrap_or("").into())]),
            // ended, what `begin` gave: whether it has ended and, then only once, its value and what went wrong.
            Some("ended") => {
                let job = request.list().get(1).map_or(0, Val::int) as usize as *mut Job;
                let mut said = vec![Val::Bool((*job).done.load(SeqCst) == DONE)];
                if said[0].int() != 0 {
                    said.extend(match Box::from_raw(job).answer {
                        Some(Ok(v)) => [v, Val::Str(String::new())],
                        Some(Err(e)) => [Val::Nil, Val::Str(e)],
                        None => [Val::Nil, Val::Str("without answer".into())],
                    });
                }
                return Val::List(vec![Val::Str("ok".into()), Val::List(said)]);
            }
            _ => {}
        }
        let pending = PENDING.load(SeqCst) as *mut Job;
        if !pending.is_null() {
            for _ in 0..500 {
                if (*pending).done.load(SeqCst) == DONE {
                    break;
                }
                win::Sleep(10);
            }
            if (*pending).done.load(SeqCst) != DONE {
                return error("busy", "the application does not answer".into());
            }
            PENDING.store(0, SeqCst);
            let job = Box::from_raw(pending);
            // Asked again: this is its answer.
            if bytes(&job.request) == bytes(&request) {
                return answer(*job);
            }
        }
        let window = WINDOW.load(SeqCst);
        // begin, another request: it is done without waiting for its end, that `ended` tells.
        if let (Some("begin"), Some(what)) = (request.list().first().map(Val::str), request.list().get(1)) {
            let job = Box::into_raw(Box::new(Job { request: what.clone(), answer: None, done: AtomicU32::new(WAITING), kept: true }));
            if win::PostMessageW(window, RUN_LATER, 0, job as isize) == 0 {
                drop(Box::from_raw(job));
                return error("busy", "the application does not answer".into());
            }
            // Until it has begun, the program still looks as if it had nothing to do.
            for _ in 0..500 {
                if (*job).done.load(SeqCst) != WAITING || win::IsWindow(window) == 0 {
                    break;
                }
                win::Sleep(10);
            }
            return Val::List(vec![Val::Str("ok".into()), Val::Int(job as usize as i64)]);
        }
        let later = matches!(request.list().first().map(Val::str), Some("later" | "press" | "chord" | "focus"));
        let job = Box::into_raw(Box::new(Job { request, answer: None, done: AtomicU32::new(WAITING), kept: false }));
        if later {
            // Calls that may open a modal window: nobody waits for them.
            win::PostMessageW(window, RUN_LATER, 0, job as isize);
            return Val::List(vec![Val::Str("ok".into()), Val::Nil]);
        }
        let mut done = 0;
        if win::SendMessageTimeoutW(window, RUN, 0, job as isize, 0, 5000, &mut done) == 0 || done != 1 {
            // Begun, its answer is collected when it is asked again. Otherwise it is asked again from the start,
            // and this one is never freed, in case its message arrives after all.
            if (*job).done.compare_exchange(WAITING, LOST, SeqCst, SeqCst).is_err() && win::IsWindow(window) != 0 {
                PENDING.store(job as usize, SeqCst);
            }
            return error("busy", "the application does not answer".into());
        }
        answer(*Box::from_raw(job))
    }
}

fn answer(job: Job) -> Val {
    match job.answer {
        Some(Ok(v)) => Val::List(vec![Val::Str("ok".into()), v]),
        Some(Err(e)) => error("error", e),
        None => error("error", "without answer".into()),
    }
}

unsafe extern "system" fn window_proc(h: Hwnd, msg: u32, w: usize, l: isize) -> isize {
    if msg != RUN && msg != RUN_LATER {
        return unsafe { win::DefWindowProcW(h, msg, w, l) };
    }
    let job = unsafe { &mut *(l as *mut Job) };
    if job.done.compare_exchange(WAITING, RUNNING, SeqCst, SeqCst).is_err() {
        return 0;
    }
    let mut answer = None;
    delphi::forget();
    let run = asm::protect(&mut || answer = Some(execute(&job.request)));
    job.answer = Some(match run {
        Ok(()) => answer.unwrap_or_else(|| Err("without answer".into())),
        Err((code, _)) => Err(format!("failure {code:#010X} when reading the application")),
    });
    if msg == RUN_LATER && !job.kept {
        drop(unsafe { Box::from_raw(job) });
    } else {
        // From here on it may not exist: whoever asked can take it.
        job.done.store(DONE, SeqCst);
    }
    1
}

unsafe extern "system" fn hook(code: i32, w: usize, l: isize) -> isize {
    unsafe {
        if WINDOW.load(SeqCst) == 0 {
            let (class, module) = (z(concat!(env!("CARGO_PKG_NAME"), "-window")), MODULE.load(SeqCst));
            let c = win::WndClass {
                style: 0, proc: window_proc, class_extra: 0, window_extra: 0, instance: module, icon: 0, cursor: 0, background: 0,
                menu_name: core::ptr::null(), class_name: class.as_ptr(),
            };
            win::RegisterClassW(&c);
            // -3: message-only window.
            let h = win::CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, -3isize as usize, 0, module, 0);
            // 4: WH_CALLWNDPROC, for as long as the program is open.
            win::SetWindowsHookExW(4, watch, 0, win::GetCurrentThreadId());
            WINDOW.store(h, SeqCst);
        }
        win::CallNextHookEx(0, code, w, l)
    }
}

/// Sees the messages sent inside the program. A button tells its parent of a click with WM_COMMAND and
/// BN_CLICKED, whose code is zero.
unsafe extern "system" fn watch(code: i32, w: usize, l: isize) -> isize {
    unsafe {
        // CWPSTRUCT: lParam, wParam, message, window
        let m = l as *const usize;
        if code >= 0 && *m.add(2) == 0x111 && *m.add(1) >> 16 == 0 && *m != 0 {
            CLICKED.store(*m, SeqCst);
            CLICKS.fetch_add(1, SeqCst);
        }
        win::CallNextHookEx(0, code, w, l)
    }
}

/// Finds the VCL thread and creates the window there, the first time.
unsafe fn attach() -> bool {
    unsafe {
        let ready = WINDOW.load(SeqCst);
        if ready != 0 && win::IsWindow(ready) != 0 {
            return true;
        }
        WINDOW.store(0, SeqCst);
        win::EnumWindows(find_thread, 0);
        let thread = THREAD.load(SeqCst);
        if thread == 0 {
            return false;
        }
        let h = win::SetWindowsHookExW(3, hook, 0, thread);
        if h == 0 {
            return false;
        }
        for _ in 0..100 {
            win::PostThreadMessageW(thread, 0, 0, 0);
            win::Sleep(20);
            if WINDOW.load(SeqCst) != 0 {
                break;
            }
        }
        win::UnhookWindowsHookEx(h);
        WINDOW.load(SeqCst) != 0
    }
}

/// The VCL registers the atom "ControlOfs" + instance + thread, both in hexadecimal.
unsafe extern "system" fn find_thread(h: Hwnd, _: isize) -> i32 {
    unsafe {
        let mut pid = 0;
        let thread = win::GetWindowThreadProcessId(h, &mut pid);
        if pid != win::GetCurrentProcessId() {
            return 1;
        }
        let name = z(&format!("ControlOfs{:08X}{:08X}", win::GetModuleHandleW(core::ptr::null()), thread));
        let atom = win::GlobalFindAtomW(name.as_ptr());
        if atom == 0 {
            return 1;
        }
        ATOM.store(atom.into(), SeqCst);
        THREAD.store(thread, SeqCst);
        0
    }
}

/// Whether the program shows a dialog (#32770) or a menu (#32768) of Windows.
fn asking() -> bool {
    unsafe extern "system" fn look(h: Hwnd, found: isize) -> i32 {
        unsafe {
            let (mut pid, mut name) = (0, [0u16; 8]);
            win::GetWindowThreadProcessId(h, &mut pid);
            if pid != win::GetCurrentProcessId() || win::IsWindowVisible(h) == 0 {
                return 1;
            }
            let n = win::GetClassNameW(h, name.as_mut_ptr(), 8).max(0) as usize;
            let is = [z("#32770"), z("#32768")].iter().any(|c| c[..6] == name[..6] && n == 6);
            if is {
                *(found as *mut bool) = true;
            }
            i32::from(!is)
        }
    }
    let mut found = false;
    unsafe { win::EnumWindows(look, &mut found as *mut bool as isize) };
    found
}

/// Whether the program is waiting for the user, and not in the middle of an event that attends messages
/// with `Application.ProcessMessages`: many handlers ignore clicks that arrive then.
///
/// Its main thread says it: when there is nothing to do it stays inside the system call that waits
/// for a message. Asked from another thread, because attending a question would wake it up. Dialogs
/// and menus of Windows wait in other ways.
fn idle() -> bool {
    waiting().is_some() || asking()
}

/// Name of the call in which the main thread waits for messages.
fn waiting() -> Option<&'static str> {
    unsafe {
        // 2 and 8: suspend and read its state.
        let thread = win::OpenThread(2 | 8, 0, THREAD.load(SeqCst));
        if thread == 0 {
            return None;
        }
        let mut c = win::Context::control();
        // Nothing here may ask for memory: the thread could be stopped while it has the heap.
        let stopped = win::SuspendThread(thread) != u32::MAX;
        let read = stopped && win::GetThreadContext(thread, &mut c) != 0;
        if stopped {
            win::ResumeThread(thread);
        }
        win::CloseHandle(thread);
        let module = win::GetModuleHandleW(z("win32u.dll").as_ptr());
        [(c"NtUserWaitMessage", "WaitMessage"), (c"NtUserGetMessage", "GetMessage")].into_iter().find_map(|(function, name)| {
            let at = win::GetProcAddress(module, function.as_ptr().cast());
            // Each one is a few instructions around the jump to the system.
            (read && at != 0 && (at..at + 16).contains(&(c.eip as usize))).then_some(name)
        })
    }
}

/// Functions of other libraries that the program.exe has in progress in this thread, the innermost first.
fn calls(most: usize) -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let (mut at, top): (usize, usize);
        core::arch::asm!("mov {}, esp", "mov {}, fs:[4]", out(reg) at, out(reg) top);
        let exe = win::GetModuleHandleW(core::ptr::null());
        let read = |p: usize| (p as *const u32).read_unaligned() as usize;
        let header = exe + read(exe + 0x3c);
        let (code, size) = (exe + read(header + 0x2c), read(header + 0x1c));
        let inside = |p: usize| p >= code + 6 && p < code + size;
        while at < top && out.len() < most {
            let back = read(at);
            at += 4;
            if !inside(back) || *((back - 5) as *const u8) != 0xe8 {
                continue;
            }
            // call thunk; thunk: jmp [import]
            let thunk = back.wrapping_add(read(back - 4));
            if !inside(thunk) || (thunk as *const u16).read_unaligned() != 0x25ff {
                continue;
            }
            out.extend(imported(exe, exe + read(header + 0x80), read(thunk + 2)));
        }
    }
    out
}

/// Name of the function whose address a program keeps in `slot`, from its table of imports.
unsafe fn imported(exe: usize, mut library: usize, slot: usize) -> Option<String> {
    unsafe {
        let read = |p: usize| (p as *const u32).read_unaligned() as usize;
        while read(library + 16) != 0 {
            let (first, names) = (exe + read(library + 16), read(library));
            let mut i = 0;
            while names != 0 && first + i <= slot && read(exe + names + i) != 0 {
                let name = read(exe + names + i);
                if first + i == slot {
                    // The high bit: imported by number.
                    return (name >> 31 == 0).then(|| core::ffi::CStr::from_ptr((exe + name + 2) as *const _).to_string_lossy().into_owned());
                }
                i += 4;
            }
            library += 20;
        }
        None
    }
}

fn pressable(window: Hwnd, class: &str) -> bool {
    struct Look<'a> {
        class: &'a str,
        found: bool,
    }
    unsafe extern "system" fn look(h: Hwnd, l: isize) -> i32 {
        unsafe {
            let l = &mut *(l as *mut Look);
            l.found = win::IsWindowVisible(h) != 0 && win::IsWindowEnabled(h) != 0 && control_of(h).is_some_and(|o| delphi::inherits(o, l.class));
            i32::from(!l.found)
        }
    }
    let mut l = Look { class, found: false };
    unsafe { win::EnumChildWindows(window, look, &mut l as *mut Look as isize) };
    l.found
}

fn control_of(h: Hwnd) -> Option<usize> {
    let o = unsafe { win::GetPropW(h, ATOM.load(SeqCst)) };
    delphi::is_object(o).then_some(o)
}

/// Top-level windows that belong to a Delphi object, front to back.
fn roots() -> Vec<usize> {
    unsafe extern "system" fn add(h: Hwnd, l: isize) -> i32 {
        let mut pid = 0;
        unsafe {
            win::GetWindowThreadProcessId(h, &mut pid);
            if pid == win::GetCurrentProcessId() {
                if let Some(o) = control_of(h) {
                    (*(l as *mut Vec<usize>)).push(o);
                }
            }
        }
        1
    }
    let mut out = Vec::new();
    unsafe { win::EnumWindows(add, &mut out as *mut Vec<usize> as isize) };
    out
}

fn children(o: Option<usize>) -> Vec<usize> {
    o.map_or_else(roots, delphi::controls)
}

fn matches(o: usize, class: &str, name: &str) -> bool {
    (class.is_empty() || delphi::class_name(o).is_ok_and(|c| c.eq_ignore_ascii_case(class)))
        && (name.is_empty() || delphi::name(o).eq_ignore_ascii_case(name))
}

/// Goes through what is inside `level`, level by level, until `stop` says so. Each control, once: some
/// forms give the same one again and again, and going through them all would never end.
fn descend(mut level: Vec<usize>, mut stop: impl FnMut(&[usize]) -> Option<usize>) -> Option<usize> {
    let mut seen = alloc::collections::BTreeSet::new();
    level.retain(|o| seen.insert(*o));
    while !level.is_empty() {
        if let Some(o) = stop(&level) {
            return Some(o);
        }
        level = level.iter().flat_map(|&o| delphi::controls(o)).collect();
        level.retain(|o| seen.insert(*o));
    }
    None
}

/// A control without a name goes by its class and its position among those like it: `TPanel` is the
/// first one, and `TPanel_2`, the second.
fn unnamed(from: usize, class: &str, name: &str) -> Option<usize> {
    let rest = name.get(class.len()..).filter(|_| !class.is_empty() && name[..class.len()].eq_ignore_ascii_case(class))?;
    let mut left = if rest.is_empty() { 1 } else { rest.strip_prefix('_')?.parse::<usize>().ok()? };
    descend(delphi::controls(from), |level| {
        level.iter().copied().find(|&o| {
            let one = delphi::name(o).is_empty() && matches(o, class, "");
            left = left.saturating_sub(usize::from(one));
            one && left == 0
        })
    })
}

/// Nearest descendant that matches, level by level: maps skip intermediate containers.
fn find(from: Option<usize>, class: &str, name: &str) -> Option<usize> {
    let found = descend(children(from), |level| {
        let hits: Vec<usize> = level.iter().copied().filter(|&o| matches(o, class, name)).collect();
        // Several instances of a form: the visible one.
        hits.iter().copied().find(|&o| shown(o)).or(hits.first().copied())
    });
    if found.is_some() {
        return found;
    }
    if let Some(o) = from.and_then(|f| unnamed(f, class, name)) {
        return Some(o);
    }
    // Not created as a child: component of the form (menus, timers, lists).
    if let (Some(owner), false) = (from, name.is_empty()) {
        return delphi::object(owner, name).filter(|&o| matches(o, class, name));
    }
    None
}

fn prop(o: usize, name: &str) -> i64 {
    delphi::get(o, name, &[]).map(|v| v.int()).unwrap_or(0)
}

fn shown(o: usize) -> bool {
    match delphi::window(o) {
        0 => !delphi::inherits(o, "TWinControl") && prop(o, "Visible") != 0 && delphi::object(o, "Parent").is_some_and(shown),
        h => unsafe { win::IsWindowVisible(h) != 0 },
    }
}

fn enabled(o: usize) -> bool {
    prop(o, "Enabled") != 0 && delphi::object(o, "Parent").is_none_or(enabled)
}

/// Class, name, window that receives its mouse messages, whether that window is its own, screen
/// rectangle, on screen, and enabled together with its containers.
fn describe(o: usize) -> Result<Val, String> {
    let class = delphi::class_name(o)?;
    if !delphi::inherits(o, "TControl") {
        return Ok(Val::List(vec![Val::Str(class), Val::Str(delphi::name(o)), Val::Int(0)]));
    }
    let own = delphi::window(o);
    let (mut r, mut window) = (Rect::default(), own);
    if own != 0 {
        unsafe { win::GetWindowRect(own, &mut r) };
    } else if let Some(p) = delphi::object(o, "Parent") {
        window = delphi::window(p);
        let mut at = Point { x: prop(o, "Left") as i32, y: prop(o, "Top") as i32 };
        unsafe { win::ClientToScreen(window, &mut at) };
        r = Rect { left: at.x, top: at.y, right: at.x + prop(o, "Width") as i32, bottom: at.y + prop(o, "Height") as i32 };
    }
    let alive = window == 0 || unsafe { win::IsWindowEnabled(window) != 0 };
    let ints = [window as i64, i64::from(own != 0), r.left.into(), r.top.into(), (r.right - r.left).into(), (r.bottom - r.top).into()];
    let mut out = vec![Val::Str(class), Val::Str(delphi::name(o))];
    out.extend(ints.map(Val::Int));
    out.extend([Val::Bool(shown(o)), Val::Bool(alive && enabled(o))]);
    Ok(Val::List(out))
}

fn popup(form: usize, handle: u32) -> Option<usize> {
    let all = delphi::get_many(form, "Components", (0..prop(form, "ComponentCount")).map(|i| vec![Val::Int(i)])).ok()?;
    all.iter().map(|v| v.int() as usize).find(|&o| {
        // The field and not the property, that creates the menu when it does not exist.
        delphi::inherits(o, "TPopupMenu") && delphi::object(o, "Items").is_some_and(|i| prop(i, "FHandle") as u32 == handle)
    })
}

fn execute(request: &Val) -> Result<Val, String> {
    let r = request.list();
    let at = |i: usize| r.get(i).unwrap_or(&Val::Nil);
    let object = |i: usize| at(i).int() as usize;
    match at(0).str() {
        // What the program is doing, to explain why it is busy.
        "calls" => Ok(Val::List(calls(12).into_iter().map(Val::Str).collect())),
        // Last button clicked and number of clicks so far.
        "clicks" => Ok(Val::List([CLICKED.load(SeqCst) as i64, CLICKS.load(SeqCst).into()].map(Val::Int).to_vec())),
        // away, [printers allowed], whether documents are held. Whether it could.
        "away" => Ok(Val::Bool(printing::protect(at(1).list().iter().map(|n| n.str().into()).collect(), at(2).int() != 0))),
        // Documents and pages that the program wanted to open.
        "held" => Ok(Val::List(printing::held().into_iter().map(Val::Str).collect())),
        "hello" => Ok(Val::Int(THREAD.load(SeqCst).into())),
        // find, parent or nil, [[class, name], ...]
        "find" => {
            let mut from = matches!(at(1), Val::Obj(_)).then(|| object(1));
            for step in at(2).list() {
                let (class, name) = (step.list().first().map_or("", Val::str), step.list().get(1).map_or("", Val::str));
                match find(from, class, name) {
                    Some(o) => from = Some(o),
                    None => return Ok(Val::Nil),
                }
            }
            Ok(from.map_or(Val::Nil, |o| Val::Obj(o as u32)))
        }
        // The Delphi control of a window, or nil.
        "control" => Ok(control_of(at(1).int() as usize as Hwnd).map_or(Val::Nil, |o| Val::Obj(o as u32))),
        // pressable, window, class: whether something of that class inside the window is shown and enabled.
        "pressable" => Ok(Val::Bool(pressable(object(1) as Hwnd, at(2).str()))),
        "describe" => describe(object(1)),
        "children" => {
            let from = matches!(at(1), Val::Obj(_)).then(|| object(1));
            Ok(Val::List(children(from).into_iter().map(|o| Val::Obj(o as u32)).collect()))
        }
        // For the inspector: what an object has, and several of its values, each one with whether it
        // could be read.
        "members" => delphi::members(object(1)).map(Val::List),
        "kind" => delphi::kind(object(1), at(2).str()).map(|k| Val::Str(k.into())),
        "values" => Ok(Val::List(at(2).list().iter().map(|n| match delphi::get(object(1), n.str(), &[]) {
            Ok(v) => Val::List(vec![Val::Bool(true), v]),
            Err(e) => Val::List(vec![Val::Bool(false), Val::Str(e)]),
        }).collect())),
        "inherits" => Ok(Val::Bool(delphi::inherits(object(1), at(2).str()))),
        // get and later, object, member, [arguments]
        "get" | "later" => delphi::get(object(1), at(2).str(), at(3).list()),
        // focus, window. As a click does it: what fails when the control before is left is shown by the program itself.
        "focus" => {
            unsafe { win::SetFocus(object(1) as Hwnd) };
            Ok(Val::Nil)
        }
        // press, window, key, whether with Shift. Given to the window itself: through the queue, Windows would write
        // its character too, and that one comes apart.
        "press" => {
            let mut keys = [0u8; 256];
            unsafe {
                win::GetKeyboardState(keys.as_mut_ptr());
                let shift = keys[0x10];
                keys[0x10] = if at(3).int() != 0 { 0x80 } else { 0 };
                win::SetKeyboardState(keys.as_ptr());
                win::SendMessageW(object(1), 0x100, at(2).int() as usize, 1);
                win::GetKeyboardState(keys.as_mut_ptr());
                keys[0x10] = shift;
                win::SetKeyboardState(keys.as_ptr());
            }
            Ok(Val::Nil)
        }
        // chord, window, key, what is held (1 Shift, 2 Ctrl, 4 Alt). As the loop of Delphi does it: first to who knows of shortcuts, and
        // only what nobody wants arrives as a key.
        "chord" => {
            const HELD: [(i64, [usize; 2]); 3] = [(1, [0x10, 0xa0]), (2, [0x11, 0xa2]), (4, [0x12, 0xa4])];
            let (window, key, held) = (object(1), at(2).int() as usize, at(3).int());
            let alone = held & 6 == 4;
            let (down, up, about) = if alone { (0x104, 0x105, 0x2000_0001) } else { (0x100, 0x101, 1) };
            unsafe {
                let mut keys = [0u8; 256];
                win::GetKeyboardState(keys.as_mut_ptr());
                let before = keys;
                for (bit, codes) in HELD {
                    codes.iter().for_each(|c| keys[*c] = if held & bit != 0 { 0x80 } else { 0 });
                }
                win::SetKeyboardState(keys.as_ptr());
                let give = |message: u32, key: usize| {
                    if win::SendMessageW(window, 0xbc00 + message, key, about) == 0 {
                        win::SendMessageW(window, message, key, about);
                    }
                };
                give(down, key);
                // The characters of Ctrl and a letter: a box copies and pastes with them.
                if held & 6 == 2 && (0x41..=0x5a).contains(&key) {
                    give(0x102, key - 0x40);
                }
                give(up, key);
                win::SetKeyboardState(before.as_ptr());
            }
            Ok(Val::Nil)
        }
        // All the texts of a TStrings at once: some lists have thousands.
        "texts" => {
            let n = delphi::get(object(1), "Count", &[])?.int();
            delphi::get_many(object(1), "Strings", (0..n).map(|i| vec![Val::Int(i)])).map(Val::List)
        }
        // The same with a grid, by rows: grid, first row, rows, first column, columns.
        "cells" => {
            let row = |r: i64| delphi::get_many(object(1), "Cells", (at(4).int()..at(4).int() + at(5).int()).map(|c| vec![Val::Int(c), Val::Int(r)])).map(Val::List);
            (at(2).int()..at(2).int() + at(3).int()).map(row).collect::<Result<_, _>>().map(Val::List)
        }
        // Popup menu that Windows is showing, by its handle: the program opens them from code, so no
        // control says which one it is.
        "menu" => Ok(roots().into_iter().find_map(|f| popup(f, at(1).int() as u32)).map_or(Val::Nil, |o| Val::Obj(o as u32))),
        "item" => delphi::default_item(object(1), at(2).list()),
        "set" => delphi::set(object(1), at(2).str(), at(3).list(), at(4)).map(|_| Val::Nil),
        // Message with a rectangle as its parameter: TCM_GETITEMRECT, LB_GETITEMRECT.
        "rect" => {
            let mut b = Rect::default();
            let done = unsafe { win::SendMessageW(object(1), at(2).int() as u32, at(3).int() as usize, &mut b as *mut Rect as isize) };
            Ok(Val::List([done as i64, b.left.into(), b.top.into(), b.right.into(), b.bottom.into()].map(Val::Int).to_vec()))
        }
        other => Err(format!("unknown request '{other}'")),
    }
}
