//! The small window that is seen while the editor opens. It is of Windows itself and has its own thread: it is there before anything else is read, and it goes when the
//! first frame of the editor is seen. For now it is only shown with `OPENGUITEST_STUDIO_SPLASH`.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WIDE: i32 = 440;
const HIGH: i32 = 150;
const ICON: i32 = 64;
/// How long the bar takes to cross the window, in steps of its clock.
const STEPS: i32 = 70;

struct Look {
    title: Vec<u16>,
    about: Vec<u16>,
    light: bool,
    dpi: i32,
    /// The icon over the background, with its side.
    icon: Option<(u32, Vec<u8>)>,
}

static LOOK: OnceLock<Look> = OnceLock::new();
static WINDOW: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static OVER: AtomicBool = AtomicBool::new(false);
static STEP: AtomicI32 = AtomicI32::new(0);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

/// Background, name, what is said and bar.
fn colours(light: bool) -> (COLORREF, COLORREF, COLORREF, COLORREF) {
    if light { (rgb(240, 241, 245), rgb(20, 22, 28), rgb(95, 102, 115), rgb(15, 112, 183)) } else { (rgb(32, 35, 42), rgb(238, 240, 244), rgb(160, 167, 180), rgb(75, 160, 225)) }
}

/// A picture of 32 bits as Windows paints it, from the bottom of its transparency to the colour that is below, and made smaller by its mean.
fn over(rgba: &[u8], from: u32, to: u32, below: COLORREF) -> Vec<u8> {
    let back = [(below >> 16) as u8, (below >> 8) as u8, below as u8];
    let mut out = Vec::with_capacity((to * to * 4) as usize);
    let edge = |n: u32| (n * from / to, ((n + 1) * from).div_ceil(to).min(from));
    for y in 0..to {
        for x in 0..to {
            let ((x0, x1), (y0, y1)) = (edge(x), edge(y));
            let (mut sum, mut alpha, mut n) = ([0u32; 3], 0u32, 0u32);
            for j in y0..y1.max(y0 + 1) {
                for i in x0..x1.max(x0 + 1) {
                    let Some(p) = rgba.get(((j * from + i) * 4) as usize..).and_then(|p| p.get(..4)) else { continue };
                    let a = p[3] as u32;
                    // Blue goes first.
                    for (s, c) in sum.iter_mut().zip([p[2], p[1], p[0]]) {
                        *s += c as u32 * a;
                    }
                    (alpha, n) = (alpha + a, n + 1);
                }
            }
            let n = n.max(1);
            for (s, b) in sum.iter().zip(back) {
                out.push(((s + b as u32 * (255 * n - alpha)) / (255 * n)) as u8);
            }
            out.push(255);
        }
    }
    out
}

/// Shows it, with what is being opened. It does not wait for it.
pub fn show(title: &str, about: &str, light: bool, icon: &'static [u8]) {
    let (title, about) = (wide(title), wide(about));
    std::thread::spawn(move || {
        // SAFETY: the window is made, painted and closed in this thread, and what it reads is kept until the end of the program.
        unsafe {
            // As the editor itself does later: without it, Windows would stretch this one.
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let dpi = GetDpiForSystem().max(96) as i32;
            let side = (ICON * dpi / 96) as u32;
            let icon = eframe::icon_data::from_png_bytes(icon).ok().filter(|i| i.width == i.height).map(|i| (side, over(&i.rgba, i.width, side, colours(light).0)));
            let _ = LOOK.set(Look { title, about, light, dpi, icon });
            open(dpi);
        }
    });
}

/// The editor is seen: it is no longer needed.
pub fn close() {
    if !OVER.swap(true, Ordering::SeqCst) {
        let window = WINDOW.load(Ordering::SeqCst);
        if !window.is_null() {
            // SAFETY: when the window is not there any more, nothing is done.
            unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
        }
    }
}

unsafe fn open(dpi: i32) {
    unsafe {
        let module = GetModuleHandleW(null());
        let class = wide("OpenGUITestSplash");
        let kind = WNDCLASSW { lpfnWndProc: Some(answer), hInstance: module, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_APPSTARTING), ..std::mem::zeroed() };
        RegisterClassW(&kind);
        let (w, h) = (WIDE * dpi / 96, HIGH * dpi / 96);
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - h) / 2);
        // Over the others, for as little as it lasts, but it does not take the focus: that is for the editor.
        let window = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, class.as_ptr(), wide("OpenGUITest Studio").as_ptr(), WS_POPUP, x, y, w, h, null_mut(), null_mut(), module, null());
        if window.is_null() {
            return;
        }
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const round).cast(), size_of_val(&round) as u32);
        WINDOW.store(window, Ordering::SeqCst);
        // It may have been closed before it was there.
        if OVER.load(Ordering::SeqCst) {
            DestroyWindow(window);
            return;
        }
        ShowWindow(window, SW_SHOWNOACTIVATE);
        SetTimer(window, 1, 16, None);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }
}

unsafe extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER => {
                STEP.fetch_add(1, Ordering::Relaxed);
                let mut r: RECT = std::mem::zeroed();
                GetClientRect(window, &mut r);
                r.top = r.bottom - bar(LOOK.get().map_or(96, |l| l.dpi));
                InvalidateRect(window, &r, 0);
            }
            WM_PAINT => {
                let mut p: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(window, &mut p);
                if let Some(look) = LOOK.get() {
                    paint(window, dc, look);
                }
                EndPaint(window, &p);
            }
            WM_ERASEBKGND => return 1,
            WM_DESTROY => {
                WINDOW.store(null_mut(), Ordering::SeqCst);
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(window, message, w, l),
        }
        0
    }
}

fn bar(dpi: i32) -> i32 {
    3 * dpi / 96
}

unsafe fn paint(window: HWND, to: HDC, look: &Look) {
    unsafe {
        let mut all: RECT = std::mem::zeroed();
        GetClientRect(window, &mut all);
        // Apart, and then all at once: it does not blink.
        let dc = CreateCompatibleDC(to);
        let page = CreateCompatibleBitmap(to, all.right, all.bottom);
        let before = SelectObject(dc, page);
        let at = |n: i32| n * look.dpi / 96;
        let (back, strong, dim, accent) = colours(look.light);
        let fill = |r: &RECT, c: COLORREF| {
            let brush = CreateSolidBrush(c);
            FillRect(dc, r, brush);
            DeleteObject(brush);
        };
        fill(&all, back);
        let left = at(34);
        if let Some((side, pixels)) = &look.icon {
            let side = *side as i32;
            let mut about: BITMAPINFO = std::mem::zeroed();
            about.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: side, biHeight: -side, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            SetDIBitsToDevice(dc, left, (all.bottom - side) / 2, side as u32, side as u32, 0, 0, 0, side as u32, pixels.as_ptr().cast(), &about, DIB_RGB_COLORS);
        }
        SetBkMode(dc, TRANSPARENT as _);
        let write = |text: &[u16], size: i32, weight: i32, top: i32, c: COLORREF| {
            let font = CreateFontW(-at(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _, CLIP_DEFAULT_PRECIS as _, CLEARTYPE_QUALITY as _, DEFAULT_PITCH as _, wide("Segoe UI").as_ptr());
            let old = SelectObject(dc, font);
            SetTextColor(dc, c);
            let mut r = RECT { left: left + at(ICON + 22), top: at(top), right: all.right - at(20), bottom: at(top + size + 12) };
            DrawTextW(dc, text.as_ptr(), -1, &mut r, DT_SINGLELINE | DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
            SelectObject(dc, old);
            DeleteObject(font);
        };
        write(&look.title, 22, 600, 42, strong);
        write(&look.about, 13, 400, 78, dim);
        // It comes and goes from side to side: how long it takes is not known.
        let part = all.right / 4;
        let x = (all.right + part) * (STEP.load(Ordering::Relaxed) % STEPS) / STEPS - part;
        fill(&RECT { left: x.max(0), top: all.bottom - bar(look.dpi), right: (x + part).min(all.right), bottom: all.bottom }, accent);
        BitBlt(to, 0, 0, all.right, all.bottom, dc, 0, 0, SRCCOPY);
        SelectObject(dc, before);
        DeleteObject(page);
        DeleteDC(dc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_put_over_the_background() {
        // One half is red and the other one is not there.
        let red = [255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(over(&red, 2, 1, rgb(0, 0, 100)), [50, 0, 127, 255]);
        assert_eq!(over(&red, 2, 2, rgb(9, 8, 7))[..4], [0, 0, 255, 255]);
        assert_eq!(over(&red, 2, 2, rgb(9, 8, 7))[8..12], [7, 8, 9, 255]);
        assert_eq!(over(&red, 2, 4, 0).len(), 64);
    }

    #[test]
    fn closed_before_it_is_there_nothing_happens() {
        close();
        close();
        assert!(OVER.load(Ordering::SeqCst) && WINDOW.load(Ordering::SeqCst).is_null());
    }
}
