//! Small window, always on top, that tells what is being run. It never takes the focus and lets
//! clicks through, so it disturbs neither the program nor whoever is using the computer. Only its two buttons
//! take them, to pause the run and to end it, and with Ctrl held over it, it can be dragged; it is remembered for the next time.

use crate::hold::{self, Now};
use crate::settings::Place;
use crate::status;
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetThreadDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::core::{HSTRING, PCWSTR, w};

/// Pixels for a size given at 100 % scale.
fn px(n: i32) -> i32 {
    n * unsafe { GetDpiForSystem() } as i32 / 96
}

/// Its size, at 100 % scale.
const SIZE: (i32, i32) = (520, 96);
/// Of the icon of the program and what is around it, at the right.
const LOGO: i32 = 104;
/// Side of a button, and what there is between both.
const SIDE: i32 = 30;
const GAP: i32 = 6;
/// How long the one that ends the run waits for the second click. The window is over others: one that was for them must not end hours of work.
const SURE: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Button {
    Pause,
    Stop,
}

thread_local! {
    static BUTTONS: Cell<bool> = const { Cell::new(false) };
    /// The one below the mouse.
    static OVER: Cell<Option<Button>> = const { Cell::new(None) };
    /// When the one that ends the run was clicked once.
    static ASKED: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn is_asked() -> bool {
    ASKED.get().is_some_and(|t| t.elapsed() < SURE)
}

/// Upper left corner of a button, at 100 % scale.
fn place_of(b: Button) -> (i32, i32) {
    let right = SIZE.0 - LOGO - SIDE;
    (if b == Button::Stop { right } else { right - SIDE - GAP }, 32)
}

/// The button of a place of the window, at 100 % scale.
fn button_at(x: i32, y: i32) -> Option<Button> {
    [Button::Pause, Button::Stop].into_iter().find(|b| {
        let (left, top) = place_of(*b);
        (left..left + SIDE).contains(&x) && (top..top + SIDE).contains(&y)
    })
}

fn click(b: Button) {
    match b {
        Button::Pause => {
            ASKED.set(None);
            hold::turn();
        }
        Button::Stop if is_asked() => {
            ASKED.set(None);
            hold::shared().stop();
            crate::limit::all_soon();
        }
        Button::Stop => ASKED.set(Some(Instant::now())),
    }
}

/// What is said instead of the action in progress, and whether it is a warning.
fn told(now: Now, over: Option<Button>, asked: bool) -> Option<(&'static str, bool)> {
    match (now, over) {
        (Now::Stopping, _) => Some(("Stopping…", true)),
        _ if asked => Some(("Click again to abort the run", true)),
        (_, Some(Button::Stop)) => Some(("Abort the run", false)),
        (Now::Runs, Some(Button::Pause)) => Some(("Pause", false)),
        (Now::Paused | Now::Pausing, Some(Button::Pause)) => Some(("Resume", false)),
        (Now::Pausing, None) => Some(("Pausing after this step…", false)),
        (Now::Paused, None) => Some(("Paused", false)),
        (Now::Runs, None) => None,
    }
}

/// `buttons`: whether it has those that pause and end the run.
pub fn open(place: Place, buttons: bool) {
    if place != Place::Hidden {
        std::thread::spawn(move || unsafe {
            BUTTONS.set(buttons);
            window(place);
        });
    }
}

/// Upper left corner. A place out of every screen, as when a monitor is taken away, does not count.
fn corner(place: Place, width: i32, height: i32) -> (i32, i32) {
    let seen = |x: i32, y: i32| !unsafe { MonitorFromRect(&RECT { left: x, top: y, right: x + width, bottom: y + height }, MONITOR_DEFAULTTONULL) }.is_invalid();
    let (right, bottom) = match place {
        Place::At(x, y) if seen(x, y) => return (inside(x, y, width, height), y),
        Place::Corner { right, bottom } => (right, bottom),
        _ => (true, false),
    };
    let mut area = RECT::default();
    let _ = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut area).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    let gap = px(12);
    (if right { area.right - width - gap } else { area.left + gap }, if bottom { area.bottom - height - gap } else { area.top + gap })
}

/// It was narrower before: where it was left at the right, a part of it would be out of the screen.
fn inside(x: i32, y: i32, width: i32, height: i32) -> i32 {
    let own = RECT { left: x, top: y, right: x + width, bottom: y + height };
    let mut of = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let known = unsafe { GetMonitorInfoW(MonitorFromRect(&own, MONITOR_DEFAULTTONEAREST), &mut of) }.as_bool();
    // Between two screens it stays as it is.
    let alone = || {
        let next = RECT { left: of.rcMonitor.right, top: y, right: of.rcMonitor.right + 1, bottom: y + height };
        unsafe { MonitorFromRect(&next, MONITOR_DEFAULTTONULL) }.is_invalid()
    };
    if known && own.right > of.rcMonitor.right && alone() { (of.rcMonitor.right - width).max(of.rcMonitor.left) } else { x }
}

fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

unsafe fn window(place: Place) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let (width, height) = (px(SIZE.0), px(SIZE.1));
        let class = w!("GuiTestStatus");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), lpszClassName: class, style: CS_DBLCLKS, ..Default::default() });
        let style = WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let (x, y) = corner(place, width, height);
        let Ok(h) = CreateWindowExW(style, class, w!("OpenGUITest"), WS_POPUP, x, y, width, height, None, None, None, None) else { return };
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 225, LWA_ALPHA);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(Some(h), 1, 250, None);
        SetTimer(Some(h), 2, 50, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    }
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER if w.0 == 2 => {
                // With Ctrl held over it, or over a button, it stops letting clicks through.
                let (mut at, mut area) = (POINT::default(), RECT::default());
                let over = GetCursorPos(&mut at).is_ok() && GetWindowRect(h, &mut area).is_ok() && PtInRect(&area, at).as_bool();
                let held = GetAsyncKeyState(VK_CONTROL.0.into()) < 0;
                let style = GetWindowLongW(h, GWL_EXSTYLE);
                let through = WS_EX_TRANSPARENT.0 as i32;
                let scale = GetDpiForSystem() as i32;
                let on = if over && !held && BUTTONS.get() && hold::now() != Now::Stopping { button_at((at.x - area.left) * 96 / scale, (at.y - area.top) * 96 / scale) } else { None };
                if OVER.replace(on) != on {
                    let _ = InvalidateRect(Some(h), None, false);
                }
                let wanted = if over && (held || on.is_some()) { style & !through } else { style | through };
                if wanted != style {
                    SetWindowLongW(h, GWL_EXSTYLE, wanted);
                }
                LRESULT(0)
            }
            // All of it but the buttons is as a title bar: Windows itself moves it.
            WM_NCHITTEST => LRESULT(if OVER.get().is_some() { HTCLIENT } else { HTCAPTION } as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR if OVER.get().is_some() => {
                if let Ok(hand) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(Some(hand));
                }
                LRESULT(1)
            }
            // With two quick clicks, the second one comes with its own name.
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let (at, scale) = (l.0 as i32, GetDpiForSystem() as i32);
                if let Some(b) = button_at(i32::from(at as i16) * 96 / scale, (at >> 16) * 96 / scale).filter(|_| BUTTONS.get()) {
                    click(b);
                    let _ = InvalidateRect(Some(h), None, false);
                }
                LRESULT(0)
            }
            WM_EXITSIZEMOVE => {
                let mut area = RECT::default();
                if GetWindowRect(h, &mut area).is_ok() {
                    crate::settings::keep("Window", "position", Some(format!("{},{}", area.left, area.top)));
                }
                LRESULT(0)
            }
            WM_NCLBUTTONDBLCLK => {
                crate::settings::keep("Window", "position", None);
                let (x, y) = corner(Place::Usual, px(SIZE.0), px(SIZE.1));
                let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                LRESULT(0)
            }
            WM_TIMER => {
                let shown = !status::with(|s| s.hidden).unwrap_or(false) && !crate::debug::current().is_some_and(|d| d.hides());
                if shown != IsWindowVisible(h).as_bool() {
                    let _ = ShowWindow(h, if shown { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
                // The program's own windows also ask to be on top.
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                let _ = InvalidateRect(Some(h), None, false);
                LRESULT(0)
            }
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let (width, height) = (px(SIZE.0), px(SIZE.1));
                let screen = BeginPaint(h, &mut p);
                // Drawn apart and copied at once, without flicker.
                let memory = CreateCompatibleDC(Some(screen));
                let bitmap = CreateCompatibleBitmap(screen, width, height);
                let before = SelectObject(memory, bitmap.into());
                paint(memory, width, height);
                let _ = BitBlt(screen, 0, 0, width, height, Some(memory), 0, 0, SRCCOPY);
                SelectObject(memory, before);
                let _ = DeleteObject(bitmap.into());
                let _ = DeleteDC(memory);
                let _ = EndPaint(h, &p);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
}

const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | g << 8 | b << 16)
}

/// The icon of the program, dimmed: what is said goes over it.
unsafe fn icon(dc: HDC, x: i32, y: i32, side: i32) {
    unsafe {
        let Ok(program) = GetModuleHandleW(None) else { return };
        let Ok(icon) = LoadImageW(Some(program.into()), PCWSTR(1 as _), IMAGE_ICON, side, side, LR_SHARED) else { return };
        // Over what there is, apart, and then only a part of it.
        let memory = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, side, side);
        let before = SelectObject(memory, bitmap.into());
        let _ = BitBlt(memory, 0, 0, side, side, Some(dc), x, y, SRCCOPY);
        let _ = DrawIconEx(memory, 0, 0, HICON(icon.0), side, side, 0, None, DI_NORMAL);
        let some = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 110, AlphaFormat: 0 };
        let _ = GdiAlphaBlend(dc, x, y, side, side, memory, 0, 0, side, side, some);
        SelectObject(memory, before);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
    }
}

/// A button with its drawing: two bars, a triangle or a square.
unsafe fn button(dc: HDC, b: Button, paused: bool) {
    unsafe {
        let (x, y) = place_of(b);
        let (over, asked) = (OVER.get() == Some(b), b == Button::Stop && is_asked());
        let back = CreateSolidBrush(if asked { rgb(176, 56, 48) } else if over { rgb(62, 78, 94) } else { rgb(40, 52, 64) });
        let front = CreateSolidBrush(if b == Button::Stop && !asked { rgb(226, 110, 100) } else { rgb(226, 234, 240) });
        let none = GetStockObject(NULL_PEN);
        let (pen, brush) = (SelectObject(dc, none), SelectObject(dc, back.into()));
        let _ = RoundRect(dc, px(x), px(y), px(x + SIDE) + 1, px(y + SIDE) + 1, px(8), px(8));
        SelectObject(dc, front.into());
        let part = |left: i32, top: i32, right: i32, bottom: i32| {
            FillRect(dc, &RECT { left: px(x + left), top: px(y + top), right: px(x + right), bottom: px(y + bottom) }, front);
        };
        match b {
            Button::Stop => part(10, 10, 20, 20),
            Button::Pause if paused => drop(Polygon(dc, &[(11, 8), (22, 15), (11, 22)].map(|(a, c)| POINT { x: px(x + a), y: px(y + c) }))),
            Button::Pause => {
                part(10, 9, 13, 21);
                part(17, 9, 20, 21);
            }
        }
        SelectObject(dc, pen);
        SelectObject(dc, brush);
        let _ = DeleteObject(back.into());
        let _ = DeleteObject(front.into());
    }
}

unsafe fn paint(dc: HDC, width: i32, height: i32) {
    let (now, buttons) = (hold::now(), BUTTONS.get());
    status::with(|s| unsafe {
        let fill = |color, r: RECT| {
            let b = CreateSolidBrush(color);
            FillRect(dc, &r, b);
            let _ = DeleteObject(b.into());
        };
        fill(rgb(24, 32, 40), RECT { left: 0, top: 0, right: width, bottom: height });
        // Progress along the bottom edge; red as soon as something fails.
        let done = (width as usize * (s.passed + s.failed) / s.total.max(1)) as i32;
        let wrong = rgb(214, 90, 80);
        fill(if s.failed + s.errors > 0 { wrong } else { rgb(64, 176, 128) }, RECT { left: 0, top: height - px(3), right: if s.errors > 0 { done.max(width / 20) } else { done }, bottom: height });
        SetBkMode(dc, TRANSPARENT);
        // At the right and in the middle, with its name below. Before the texts: a long one goes over them.
        icon(dc, width - px(LOGO / 2 + 20), px(30), px(40));
        let line = |top: i32, size: i32, weight: i32, color, text: &str, right: i32| {
            let font = CreateFontW(
                -px(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"),
            );
            let before = SelectObject(dc, font.into());
            SetTextColor(dc, color);
            let mut r = RECT { left: px(14), top: px(top), right: width - px(14), bottom: px(top + size + 8) };
            match right {
                0 if top < 20 => r.right -= px(180),
                // They do not go below the buttons.
                0 if buttons && top < 60 => r.right = px(place_of(Button::Pause).0 - 8),
                0 => {}
                // How far from the border it ends.
                n => r.right = width - px(n),
            }
            let mut text: Vec<u16> = HSTRING::from(text).to_vec();
            if !text.is_empty() {
                DrawTextW(dc, &mut text, &mut r, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | if right > 0 { DT_RIGHT } else { DT_LEFT });
            }
            SelectObject(dc, before);
            let _ = DeleteObject(font.into());
        };
        let (soft, bright) = (rgb(150, 165, 178), rgb(238, 242, 245));
        line(71, 10, 400, rgb(110, 124, 137), "OpenGUITest", 23);
        line(9, 12, 400, soft, &s.suite, 0);
        line(9, 12, 400, soft, &format!("{}/{}   {} passed   {} failed", s.number, s.total, s.passed, s.failed), 14);
        line(28, 16, 600, bright, &s.test, 0);
        // What the test wants to say, in its place.
        if let Some((text, warns)) = told(now, OVER.get(), is_asked()) {
            line(52, 12, 600, if warns { wrong } else { rgb(240, 190, 90) }, text, 0)
        } else if s.indicator.is_empty() { line(52, 12, 400, bright, &s.action, 0) } else { line(52, 12, 600, rgb(120, 190, 250), &s.indicator, 0) }
        line(71, 11, 400, soft, &format!("test {}   total {}", clock(s.test_begun.elapsed()), clock(s.begun.elapsed())), 0);
        // Without waiting for the test to end.
        if s.errors > 0 {
            line(71, 11, 600, wrong, &format!("{} {} in this test", s.errors, if s.errors == 1 { "error" } else { "errors" }), LOGO + 8);
        }
        if buttons {
            button(dc, Button::Pause, matches!(now, Now::Paused | Now::Pausing));
            button(dc, Button::Stop, false);
        }
    });
}

/// A frame that blinks around a place of the screen, as many times as it is told. It lets clicks through, and it does not take the focus.
pub fn blink(at: RECT, times: u32, color: u32) {
    const THICK: i32 = 3;
    let (width, height) = (at.right - at.left, at.bottom - at.top);
    if width <= 0 || height <= 0 || times == 0 {
        return;
    }
    // In its own thread, that has its own way of counting pixels.
    let _ = std::thread::spawn(move || unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let style = WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let Ok(h) = CreateWindowExW(style, w!("Static"), w!(""), WS_POPUP, at.left, at.top, width, height, None, None, None, None) else { return };
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        let (all, hole) = (CreateRectRgn(0, 0, width, height), CreateRectRgn(THICK, THICK, width - THICK, height - THICK));
        CombineRgn(Some(all), Some(all), Some(hole), RGN_DIFF);
        let _ = DeleteObject(hole.into());
        // The window keeps the region.
        SetWindowRgn(h, Some(all), false);
        let brush = CreateSolidBrush(COLORREF(color & 0xff_ffff));
        for _ in 0..times {
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(h);
            let dc = GetDC(Some(h));
            FillRect(dc, &RECT { left: 0, top: 0, right: width, bottom: height }, brush);
            ReleaseDC(Some(h), dc);
            std::thread::sleep(Duration::from_millis(150));
            let _ = ShowWindow(h, SW_HIDE);
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = DeleteObject(brush.into());
        let _ = DestroyWindow(h);
    }).join();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_are_where_they_are_seen() {
        for b in [Button::Pause, Button::Stop] {
            let (x, y) = place_of(b);
            assert_eq!([(x, y), (x + SIDE - 1, y + SIDE - 1), (x - 1, y), (x, y + SIDE)].map(|(x, y)| button_at(x, y)), [Some(b), Some(b), None, None]);
            assert!(x > SIZE.0 / 2 && x + SIDE <= SIZE.0 - LOGO && y + SIDE < SIZE.1);
        }
        assert_eq!(button_at(20, 40), None);
    }

    #[test]
    fn what_they_do_is_said() {
        assert_eq!(told(Now::Runs, None, false), None);
        assert_eq!(told(Now::Runs, Some(Button::Pause), false).unwrap().0, "Pause");
        assert_eq!(told(Now::Paused, Some(Button::Pause), false).unwrap().0, "Resume");
        // The second click is asked for although the mouse has gone.
        assert_eq!(told(Now::Paused, None, true), Some(("Click again to abort the run", true)));
        assert_eq!(told(Now::Stopping, Some(Button::Stop), true).unwrap().0, "Stopping…");
    }
}
