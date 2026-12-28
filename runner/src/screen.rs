//! Pictures of the program's windows, even when other programs cover them.

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

pub struct Window {
    pub handle: HWND,
    pub class: String,
    pub title: String,
    pub enabled: bool,
    pub area: RECT,
}

/// Visible top-level windows of a process, front to back.
pub fn windows(pid: u32) -> Vec<Window> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&raw mut all as isize));
        all.into_iter().filter_map(|h| {
            let mut owner = 0;
            GetWindowThreadProcessId(h, Some(&mut owner));
            let mut area = RECT::default();
            if owner != pid || !IsWindowVisible(h).as_bool() || GetWindowRect(h, &mut area).is_err() || area.right <= area.left {
                return None;
            }
            let (mut class, mut title) = ([0u16; 128], [0u16; 256]);
            let (c, t) = (GetClassNameW(h, &mut class) as usize, GetWindowTextW(h, &mut title) as usize);
            Some(Window {
                handle: h, class: String::from_utf16_lossy(&class[..c]), title: String::from_utf16_lossy(&title[..t]),
                enabled: IsWindowEnabled(h).as_bool(), area,
            })
        }).collect()
    }
}

/// Pixels, three bytes each, and where they were on the screen.
pub struct Picture {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

impl Picture {
    pub fn png(&self) -> Option<Vec<u8>> {
        png(self.width as u32, self.height as u32, &self.rgb)
    }

    /// A part of it, in coordinates of the screen. Nothing if it is not whole.
    pub fn part(&self, left: i32, top: i32, width: usize, height: usize) -> Option<Picture> {
        let (x, y) = (usize::try_from(left - self.left).ok()?, usize::try_from(top - self.top).ok()?);
        if x + width > self.width || y + height > self.height {
            return None;
        }
        let rgb = (y..y + height).flat_map(|r| &self.rgb[(r * self.width + x) * 3..(r * self.width + x + width) * 3]).copied().collect();
        Some(Picture { left, top, width, height, rgb })
    }

    /// Pixels that are not the same, or nothing if the sizes are not.
    pub fn different(&self, other: &Picture, tolerance: u8) -> Option<usize> {
        let same = |(a, b): (&[u8], &[u8])| a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= tolerance);
        ((self.width, self.height) == (other.width, other.height))
            .then(|| self.rgb.chunks_exact(3).zip(other.rgb.chunks_exact(3)).filter(|p| !same(*p)).count())
    }
}

/// A stored picture, without its transparency.
pub fn load(path: &std::path::Path) -> Result<Picture, String> {
    let fail = |e: String| format!("{}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| fail(e.to_string()))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| fail(e.to_string()))?;
    let mut data = vec![0; reader.output_buffer_size().ok_or_else(|| fail("too big".into()))?];
    let info = reader.next_frame(&mut data).map_err(|e| fail(e.to_string()))?;
    data.truncate(info.buffer_size());
    let rgb = match info.color_type {
        png::ColorType::Rgb => data,
        png::ColorType::Rgba => data.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|g| [*g; 3]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [p[0]; 3]).collect(),
        png::ColorType::Indexed => return Err(fail("colour format not supported".into())),
    };
    Ok(Picture { left: 0, top: 0, width: info.width as usize, height: info.height as usize, rgb })
}

pub fn picture(pid: u32) -> Option<Vec<u8>> {
    capture(pid)?.png()
}

/// All the windows of the process, one over another as they are on the screen.
pub fn capture(pid: u32) -> Option<Picture> {
    let list = windows(pid);
    let area = list.iter().map(|w| w.area).reduce(|a, b| RECT {
        left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom),
    })?;
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    if width > 8000 || height > 8000 {
        return None;
    }
    unsafe {
        let screen = GetDC(None);
        let make = |w: i32, h: i32| {
            let dc = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            (dc, bitmap, SelectObject(dc, bitmap.into()))
        };
        let free = |(dc, bitmap, before): (HDC, HBITMAP, HGDIOBJ)| {
            SelectObject(dc, before);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
        };
        let all = make(width, height);
        for w in list.iter().rev() {
            let (ww, wh) = (w.area.right - w.area.left, w.area.bottom - w.area.top);
            let one = make(ww, wh);
            // 2: also what is drawn by the graphics card.
            let _ = PrintWindow(w.handle, one.0, PRINT_WINDOW_FLAGS(2));
            let _ = BitBlt(all.0, w.area.left - area.left, w.area.top - area.top, ww, wh, Some(one.0), 0, 0, SRCCOPY);
            free(one);
        }
        // The bitmap cannot be selected while it is read.
        SelectObject(all.0, all.2);
        let read = pixels(screen, all.1, area.left, area.top, width, height);
        free(all);
        ReleaseDC(None, screen);
        read
    }
}

/// What a bitmap has, that is not selected anywhere.
unsafe fn pixels(screen: HDC, bitmap: HBITMAP, left: i32, top: i32, width: i32, height: i32) -> Option<Picture> {
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default()
    };
    let mut info = BITMAPINFO { bmiHeader: header, ..Default::default() };
    let mut data = vec![0u8; width as usize * height as usize * 4];
    let lines = unsafe { GetDIBits(screen, bitmap, 0, height as u32, Some(data.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) };
    let rgb = data.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]);
    (lines != 0).then(|| Picture { left, top, width: width as usize, height: height as usize, rgb: rgb.collect() })
}

/// With the real pixels of each screen, and not those that Windows says to who does not know their scale.
pub fn real<T>(f: impl FnOnce() -> T) -> T {
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
    let before = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let done = f();
    unsafe { SetThreadDpiAwarenessContext(before) };
    done
}

/// All that is on the screens, of any program. Nothing when Windows does not let it be seen, as with the session locked.
pub fn desktop() -> Option<Picture> {
    real(|| unsafe {
        let [left, top, width, height] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
        if width <= 0 || height <= 0 {
            return None;
        }
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let before = SelectObject(dc, bitmap.into());
        let copied = BitBlt(dc, 0, 0, width, height, Some(screen), left, top, SRCCOPY).is_ok();
        SelectObject(dc, before);
        let read = copied.then(|| pixels(screen, bitmap, left, top, width, height)).flatten();
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        read
    })
}

fn png(width: u32, height: u32, rgb: &[u8]) -> Option<Vec<u8>> {
    packed(width, height, rgb, png::Compression::Balanced)
}

fn packed(width: u32, height: u32, rgb: &[u8], how: png::Compression) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, width, height);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(how);
    let mut w = e.write_header().ok()?;
    w.write_image_data(rgb).ok()?;
    w.finish().ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long a picture takes, and how much it fills: `OPENGUITEST_SHOT` is the number of a process.
    #[test]
    #[ignore = "needs OPENGUITEST_SHOT"]
    fn the_cost_of_a_picture() {
        let pid = std::env::var("OPENGUITEST_SHOT").unwrap().parse().unwrap();
        let time = |f: &mut dyn FnMut()| {
            let begun = std::time::Instant::now();
            (0..10).for_each(|_| f());
            begun.elapsed().as_secs_f64() * 100.0
        };
        let p = capture(pid).unwrap();
        println!("{}x{}: taken in {:.0} ms", p.width, p.height, time(&mut || drop(capture(pid))));
        for (name, c) in [("fastest", png::Compression::Fastest), ("fast", png::Compression::Fast), ("balanced", png::Compression::Balanced)] {
            let mut size = 0;
            let ms = time(&mut || size = packed(p.width as u32, p.height as u32, &p.rgb, c).unwrap().len());
            println!("{name}: {ms:.0} ms, {} KB", size / 1024);
        }
    }

    #[test]
    fn parts_and_differences() {
        let p = Picture { left: 10, top: 20, width: 2, height: 2, rgb: vec![0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3] };
        let right = p.part(11, 20, 1, 2).unwrap();
        assert_eq!(right.rgb, [1, 1, 1, 3, 3, 3]);
        assert!(p.part(11, 20, 2, 2).is_none() && p.part(9, 20, 1, 1).is_none());
        let left = p.part(10, 20, 1, 2).unwrap();
        assert_eq!((left.different(&right, 0), left.different(&right, 1), p.different(&right, 0)), (Some(2), Some(0), None));
    }
}
