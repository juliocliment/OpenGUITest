//! Small window, always on top, that tells what is being run. It never takes the focus and lets
//! clicks through, so it disturbs neither the program nor whoever is using the computer. Only with Ctrl
//! held over it can it be dragged; it is remembered for the next time.

use crate::settings::Place;
use crate::status;
use std::time::Duration;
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

pub fn open(place: Place) {
    if place != Place::Hidden {
        std::thread::spawn(move || unsafe { window(place) });
    }
}

/// Upper left corner. A place out of every screen, as when a monitor is taken away, does not count.
fn corner(place: Place, width: i32, height: i32) -> (i32, i32) {
    let seen = |x: i32, y: i32| !unsafe { MonitorFromRect(&RECT { left: x, top: y, right: x + width, bottom: y + height }, MONITOR_DEFAULTTONULL) }.is_invalid();
    let (right, bottom) = match place {
        Place::At(x, y) if seen(x, y) => return (x, y),
        Place::Corner { right, bottom } => (right, bottom),
        _ => (true, false),
    };
    let mut area = RECT::default();
    let _ = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut area).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    let gap = px(12);
    (if right { area.right - width - gap } else { area.left + gap }, if bottom { area.bottom - height - gap } else { area.top + gap })
}

fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

unsafe fn window(place: Place) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let (width, height) = (px(460), px(96));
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
                // With Ctrl held over it, it stops letting clicks through.
                let (mut at, mut area) = (POINT::default(), RECT::default());
                let over = GetCursorPos(&mut at).is_ok() && GetWindowRect(h, &mut area).is_ok() && PtInRect(&area, at).as_bool();
                let held = GetAsyncKeyState(VK_CONTROL.0.into()) < 0;
                let style = GetWindowLongW(h, GWL_EXSTYLE);
                let through = WS_EX_TRANSPARENT.0 as i32;
                let wanted = if over && held { style & !through } else { style | through };
                if wanted != style {
                    SetWindowLongW(h, GWL_EXSTYLE, wanted);
                }
                LRESULT(0)
            }
            // All of it is as a title bar: Windows itself moves it.
            WM_NCHITTEST => LRESULT(HTCAPTION as isize),
            WM_EXITSIZEMOVE => {
                let mut area = RECT::default();
                if GetWindowRect(h, &mut area).is_ok() {
                    crate::settings::keep("Window", "position", Some(format!("{},{}", area.left, area.top)));
                }
                LRESULT(0)
            }
            WM_NCLBUTTONDBLCLK => {
                crate::settings::keep("Window", "position", None);
                let (x, y) = corner(Place::Usual, px(460), px(96));
                let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                LRESULT(0)
            }
            WM_TIMER => {
                let shown = !status::with(|s| s.hidden).unwrap_or(false);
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
                let (width, height) = (px(460), px(96));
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

unsafe fn paint(dc: HDC, width: i32, height: i32) {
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
        const LOGO: i32 = 104;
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
        if s.indicator.is_empty() { line(52, 12, 400, bright, &s.action, 0) } else { line(52, 12, 600, rgb(120, 190, 250), &s.indicator, 0) }
        line(71, 11, 400, soft, &format!("test {}   total {}", clock(s.test_begun.elapsed()), clock(s.begun.elapsed())), 0);
        // Without waiting for the test to end.
        if s.errors > 0 {
            line(71, 11, 600, wrong, &format!("{} {} in this test", s.errors, if s.errors == 1 { "error" } else { "errors" }), LOGO + 8);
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
