//! Icons of the programs, as Windows shows them. Only what a file has inside is read: nothing is opened nor asked to the
//! Explorer. What goes wrong is only that there is no icon.

use std::ffi::c_void;
use std::path::Path;
use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, HBITMAP, ReleaseDC};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, PrivateExtractIconsW};

/// Side of the icon that is asked for: Windows gives the nearest one, stretched.
const SIDE: i32 = 48;

/// A square picture, with its colours as red, green, blue and alpha.
#[derive(Clone, PartialEq)]
pub struct Icon {
    pub side: usize,
    pub pixels: Vec<u8>,
}

/// The icon of a program that is in this computer. A `.bat` has the one that Windows gives to all of them.
pub fn of_program(program: &Path) -> Option<Icon> {
    let extension = program.extension()?.to_string_lossy().to_lowercase();
    if !program.is_file() {
        return None;
    }
    match extension.as_str() {
        "exe" => inside(program, 0),
        "bat" | "cmd" => inside(&Path::new(&std::env::var_os("SystemRoot")?).join(r"System32\imageres.dll"), -68),
        _ => None,
    }
}

/// An icon of a file: the first one, or the one with this number when it is negative.
fn inside(file: &Path, index: i32) -> Option<Icon> {
    // The function takes no longer path, and does not say so.
    let mut path = [0u16; 260];
    let text: Vec<u16> = file.to_string_lossy().encode_utf16().collect();
    if text.len() >= path.len() || text.contains(&0) {
        return None;
    }
    path[..text.len()].copy_from_slice(&text);
    let mut icon: HICON = std::ptr::null_mut();
    let mut id = 0;
    // Room for one icon, and the path ends in zero.
    let found = unsafe { PrivateExtractIconsW(path.as_ptr(), index, SIDE, SIDE, &mut icon, &mut id, 1, 0) };
    if icon.is_null() {
        return None;
    }
    let out = if found == 1 { pixels(icon) } else { None };
    unsafe { DestroyIcon(icon) };
    out
}

fn pixels(icon: HICON) -> Option<Icon> {
    let mut info: ICONINFO = unsafe { std::mem::zeroed() };
    if unsafe { GetIconInfo(icon, &mut info) } == 0 {
        return None;
    }
    let read = |bitmap: HBITMAP| if bitmap.is_null() { None } else { bits(bitmap) };
    let (colour, mask) = (read(info.hbmColor), read(info.hbmMask));
    for b in [info.hbmColor, info.hbmMask].into_iter().filter(|b| !b.is_null()) {
        unsafe { DeleteObject(b) };
    }
    // Without colours it is one of two: Windows has not had them for a long time.
    let mut out = colour?;
    // The old ones say what is transparent in the mask.
    let old = out.chunks_exact(4).all(|p| p[3] == 0);
    let mask = mask.filter(|m| m.len() == out.len());
    for (i, p) in out.chunks_exact_mut(4).enumerate() {
        p.swap(0, 2);
        if old {
            p[3] = if mask.as_ref().is_some_and(|m| m[i * 4] != 0) { 0 } else { 255 };
        }
    }
    Some(Icon { side: SIDE as usize, pixels: out })
}

/// Blue, green, red and alpha of each point, from the top.
fn bits(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let mut out = vec![0u8; (SIDE * SIDE * 4) as usize];
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: SIDE, biHeight: -SIDE, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..info.bmiHeader };
    // The icon was asked with this size, and the room is for all its lines.
    let lines = unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let lines = GetDIBits(screen, bitmap, 0, SIDE as u32, out.as_mut_ptr().cast::<c_void>(), &mut info, DIB_RGB_COLORS);
        ReleaseDC(std::ptr::null_mut(), screen);
        lines
    };
    (lines == SIDE).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_have_an_icon_and_the_rest_do_not_fail() {
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let dir = std::env::temp_dir().join(format!("openguitest-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, text: &[u8]| {
            std::fs::write(dir.join(name), text).unwrap();
            dir.join(name)
        };
        for good in [system.join("cmd.exe"), system.join("mspaint.exe"), file("ñ con espacios.bat", b"exit"), file("a.CMD", b"")] {
            // Not all the computers have all of them.
            if good.is_file() {
                let icon = of_program(&good).unwrap_or_else(|| panic!("{}", good.display()));
                assert_eq!((icon.side, icon.pixels.len()), (48, 48 * 48 * 4));
                let seen = icon.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
                assert!((100..=48 * 48).contains(&seen), "{}: {seen}", good.display());
            }
        }
        let long = format!(r"C:\{}\a.exe", "x".repeat(400));
        for bad in [file("empty.exe", b""), file("text.exe", b"this is not a program"), file("cut.exe", b"MZ\x90\0\x03"), file("a.txt", b"x"), file("none", b"x"), dir.clone(), dir.join("missing.exe"), "".into(), long.into(), r"%Desarrollo%\a.exe".into()] {
            assert!(of_program(&bad).is_none(), "{}", bad.display());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
