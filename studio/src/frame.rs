//! A red frame over the screen that points at a control, and what puts the windows of a program in front without giving them the focus.

use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateSolidBrush, DeleteObject, RGN_DIFF, SetWindowRgn};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Left, top, width and height, in pixels of the screen.
pub type Area = [i32; 4];

const THICK: i32 = 4;
/// What it lasts when nobody is choosing with the mouse, and how it calls the attention at first.
const LASTS: Duration = Duration::from_millis(2600);
const BLINK: Duration = Duration::from_millis(180);
const BLINKS: Duration = Duration::from_millis(900);
/// Before the first one, for the windows of the program to come to the front.
const BEFORE: Duration = Duration::from_millis(250);

enum Order {
    Show(Area),
    /// And whether the windows of this program come back at the end.
    Flash(Area, bool),
    Hide,
}

/// It lets clicks through and never takes the focus. It goes away with this.
pub struct Frame(Sender<Order>);

impl Default for Frame {
    fn default() -> Frame {
        let (send, orders) = channel();
        // Without a thread there is no frame, and nothing else fails.
        let _ = std::thread::Builder::new().name("frame".into()).spawn(move || {
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            let Some(window) = window() else { return };
            let mut flash: Option<Instant> = None;
            let (mut back, mut next) = (false, None);
            loop {
                match orders.recv_timeout(if flash.is_some() { Duration::from_millis(30) } else { Duration::from_millis(100) }) {
                    Ok(Order::Show(a)) => {
                        flash = None;
                        put(window, a);
                    }
                    Ok(Order::Flash(a, comes)) => {
                        (flash, back) = (Some(Instant::now()), comes);
                        unsafe { ShowWindow(window, SW_HIDE) };
                        next = Some(a);
                    }
                    Ok(Order::Hide) => {
                        flash = None;
                        unsafe { ShowWindow(window, SW_HIDE) };
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                if let Some(since) = flash.and_then(|f| f.elapsed().checked_sub(BEFORE)) {
                    if let Some(a) = next.take() {
                        put(window, a);
                    }
                    let seen = since > BLINKS || (since.as_millis() / BLINK.as_millis()) % 2 == 0;
                    unsafe { ShowWindow(window, if seen && since < LASTS { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
                    if since >= LASTS {
                        flash = None;
                        if back {
                            come_back();
                        }
                    }
                }
                attend();
            }
            unsafe { DestroyWindow(window) };
        });
        Frame(send)
    }
}

impl Frame {
    /// Until something else is said.
    pub fn show(&self, area: Area) {
        let _ = self.0.send(Order::Show(area));
    }

    /// For a moment. At the end, with `back`, the windows of this program are in front again, unless the user has gone to another one.
    pub fn flash(&self, area: Area, back: bool) {
        let _ = self.0.send(Order::Flash(area, back));
    }

    pub fn hide(&self) {
        let _ = self.0.send(Order::Hide);
    }
}

fn window() -> Option<HWND> {
    let class: Vec<u16> = "OpenGUITestFrame\0".encode_utf16().collect();
    unsafe {
        let mut c: WNDCLASSW = std::mem::zeroed();
        // All of it is background: there is nothing to draw.
        c.lpfnWndProc = Some(DefWindowProcW);
        (c.lpszClassName, c.hbrBackground) = (class.as_ptr(), CreateSolidBrush(0x0000_20F0));
        // The second time it is already there.
        RegisterClassW(&c);
        let style = WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let none = std::ptr::null_mut();
        let w = CreateWindowExW(style, class.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 1, 1, none, none, none, std::ptr::null());
        if w.is_null() {
            return None;
        }
        SetLayeredWindowAttributes(w, 0, 255, LWA_ALPHA);
        Some(w)
    }
}

/// Around an area, without covering it.
fn put(window: HWND, [x, y, width, height]: Area) {
    let (w, h) = (width.max(1) + 2 * THICK, height.max(1) + 2 * THICK);
    unsafe {
        let (all, hole) = (CreateRectRgn(0, 0, w, h), CreateRectRgn(THICK, THICK, w - THICK, h - THICK));
        CombineRgn(all, all, hole, RGN_DIFF);
        DeleteObject(hole);
        // Windows keeps the region.
        SetWindowRgn(window, all, 1);
        SetWindowPos(window, HWND_TOPMOST, x - THICK, y - THICK, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

fn attend() {
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&m);
        }
    }
}

/// The process whose window is at a point of the screen, in its real pixels.
pub fn process_at(x: i32, y: i32) -> Option<u32> {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(WindowFromPoint(windows_sys::Win32::Foundation::POINT { x, y }), &mut process) };
    (process != 0).then_some(process)
}

/// Puts the windows of a process in front of the others, in the order that they had, without giving them the focus.
pub fn raise(process: u32) {
    // From the last one: each one goes over the one before.
    for w in windows_of(process).into_iter().rev() {
        unsafe {
            if IsIconic(w) != 0 {
                PostMessageW(w, WM_SYSCOMMAND, SC_RESTORE as usize, 0);
            }
            // Over all the others for an instant: only asking for the first place, Windows may leave it behind the one that is being used.
            // Without waiting for it: the program may be busy.
            let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
            let always = GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, how);
            if !always {
                SetWindowPos(w, HWND_NOTOPMOST, 0, 0, 0, 0, how);
            }
        }
    }
}

/// Gives the focus to the window of a process that is in front of the others of the same one, and can be used: a question, if there is one.
pub fn activate(process: u32) {
    let usable = |w: &HWND| unsafe {
        let mut r = std::mem::zeroed();
        GetWindowRect(*w, &mut r);
        // The programs of Delphi have one that is not seen, without size.
        let sized = IsIconic(*w) != 0 || (r.right > r.left && r.bottom > r.top);
        sized && IsWindowEnabled(*w) != 0 && GetWindowLongW(*w, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE == 0
    };
    if let Some(w) = windows_of(process).into_iter().find(usable) {
        unsafe { SetForegroundWindow(w) };
    }
}

/// The windows of this program in front again, if it is still the one that is being used.
pub fn come_back() {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    if process == std::process::id() {
        raise(process);
    }
}

/// A number that changes when a window or a control of a process comes, goes, is shown or is hidden. Only Windows is asked, and not the
/// program: it is not slowed down. What has no window of its own, like a label, does not count.
pub fn mark(process: u32) -> u64 {
    use std::hash::{Hash, Hasher};
    unsafe extern "system" fn add(w: HWND, out: LPARAM) -> i32 {
        // SAFETY: it is the list of below, that nobody else has while the windows are gone through.
        unsafe { (*(out as *mut Vec<HWND>)).push(w) };
        1
    }
    let mut all: Vec<HWND> = Vec::new();
    unsafe {
        EnumWindows(Some(add), (&raw mut all) as LPARAM);
        all.retain(|w| {
            let mut own = 0;
            GetWindowThreadProcessId(*w, &mut own);
            // Hints and lists that unfold come and go with the mouse.
            let style = GetWindowLongW(*w, GWL_STYLE) as u32;
            own == process && (style & WS_CAPTION == WS_CAPTION || GetWindowLongW(*w, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0) && !passing(*w)
        });
        for top in all.clone() {
            EnumChildWindows(top, Some(add), (&raw mut all) as LPARAM);
        }
    }
    // Whoever is in front changes the order, and that is nothing new.
    let mut all: Vec<(isize, bool)> = all.into_iter().map(|w| (w as isize, unsafe { GetWindowLongW(w, GWL_STYLE) as u32 & WS_VISIBLE != 0 })).collect();
    all.sort_unstable();
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    all.hash(&mut hash);
    hash.finish()
}

/// A menu, a hint, the list of a combo box, or what Windows itself puts in each thread to write.
fn passing(w: HWND) -> bool {
    let mut name = [0u16; 32];
    let long = unsafe { GetClassNameW(w, name.as_mut_ptr(), name.len() as i32) }.max(0) as usize;
    let name = String::from_utf16_lossy(&name[..long]);
    ["#32768", "ComboLBox", "IME", "MSCTFIME UI"].contains(&name.as_str()) || name.starts_with("tooltips_") || name.contains("HintWindow")
}

/// Those that are seen, from the one in front to the last one.
fn windows_of(process: u32) -> Vec<HWND> {
    unsafe extern "system" fn add(w: HWND, out: LPARAM) -> i32 {
        // SAFETY: it is the list of below, that nobody else has while the windows are gone through.
        unsafe { (*(out as *mut Vec<HWND>)).push(w) };
        1
    }
    let mut out: Vec<HWND> = Vec::new();
    unsafe {
        EnumWindows(Some(add), (&raw mut out) as LPARAM);
        out.retain(|w| {
            let mut own = 0;
            GetWindowThreadProcessId(*w, &mut own);
            // The frame is always over all of them, and is not one of the program.
            own == process && IsWindowVisible(*w) != 0 && GetWindowLongW(*w, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::RECT;

    #[test]
    fn a_program_comes_to_the_front_without_the_focus() {
        // Out of every screen, as before, and with somebody else's window in use.
        let none = std::ptr::null_mut();
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let w = unsafe { CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, class.as_ptr(), std::ptr::null(), WS_POPUP, -30_000, -30_000, 40, 40, none, none, none, std::ptr::null()) };
        unsafe extern "system" fn add(w: HWND, out: LPARAM) -> i32 {
            // SAFETY: the list of below.
            unsafe { (*(out as *mut Vec<HWND>)).push(w) };
            1
        }
        // Those that are not always over the others.
        let first = || {
            let mut all: Vec<HWND> = Vec::new();
            unsafe {
                EnumWindows(Some(add), (&raw mut all) as LPARAM);
                all.into_iter().find(|w| IsWindowVisible(*w) != 0 && GetWindowLongW(*w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST == 0)
            }
        };
        unsafe {
            SetWindowPos(w, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            assert_ne!(first(), Some(w));
            raise(std::process::id());
            attend();
            assert_eq!(first(), Some(w));
            assert_ne!(GetForegroundWindow(), w);
            DestroyWindow(w);
        }
    }

    #[test]
    fn a_change_in_the_windows_is_noticed() {
        let none = std::ptr::null_mut();
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let make = |ex, style, above| unsafe { CreateWindowExW(ex, class.as_ptr(), std::ptr::null(), style, -30_000, -30_000, 40, 40, above, none, none, std::ptr::null()) };
        // In a process of its own there would be nobody else: here, the other tests make windows too, but tool ones, that do not count.
        let me = std::process::id();
        let at = mark(me);
        let top = make(WS_EX_NOACTIVATE, WS_POPUP, none);
        let with = mark(me);
        let child = make(0, WS_CHILD | WS_VISIBLE, top);
        let more = mark(me);
        unsafe { ShowWindow(child, SW_HIDE) };
        let hidden = mark(me);
        unsafe { ShowWindow(child, SW_SHOWNOACTIVATE) };
        assert!(at != with && with != more && more != hidden && mark(me) == more);
        unsafe { DestroyWindow(top) };
        assert_eq!(mark(me), at);
    }

    /// How long it takes with a real program: `OPENGUITEST_SHOT` is the number of its process. It is only looked at.
    #[test]
    #[ignore = "needs OPENGUITEST_SHOT"]
    fn the_cost_of_noticing_a_change() {
        let process = std::env::var("OPENGUITEST_SHOT").unwrap().parse().unwrap();
        let begun = Instant::now();
        let all: Vec<u64> = (0..50).map(|_| mark(process)).collect();
        println!("{:.2} ms each; {} different", begun.elapsed().as_secs_f64() * 20.0, all.iter().collect::<std::collections::HashSet<_>>().len());
    }

    #[test]
    fn the_frame_goes_around_and_disturbs_nobody() {
        // Out of every screen: nobody has to see it.
        let w = window().unwrap();
        put(w, [-30_000, -30_000, 50, 20]);
        attend();
        let (mut r, mut own) = unsafe { (std::mem::zeroed::<RECT>(), 0) };
        unsafe {
            GetWindowRect(w, &mut r);
            GetWindowThreadProcessId(GetForegroundWindow(), &mut own);
            assert!(IsWindowVisible(w) != 0 && GetWindowLongW(w, GWL_EXSTYLE) as u32 & (WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) == WS_EX_TRANSPARENT | WS_EX_NOACTIVATE);
        }
        assert_eq!((r.left, r.top, r.right - r.left, r.bottom - r.top), (-30_004, -30_004, 58, 28));
        assert_ne!(own, std::process::id());
        assert!(!windows_of(std::process::id()).contains(&w));
        unsafe { DestroyWindow(w) };
        // Asked from another thread, and gone with it.
        let f = Frame::default();
        f.show([-30_000, -30_000, 10, 10]);
        f.hide();
    }
}
