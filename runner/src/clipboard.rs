//! `Sys.Clipboard`: a text, or a picture.

use crate::screen::Picture;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};

const DIB: u32 = 8;
const TEXT: u32 = 13;

pub enum Content {
    Text(String),
    Picture(Picture),
    Nothing,
}

/// It is closed when this ends.
struct Open;

impl Open {
    /// Another program may be using it for a moment.
    fn new() -> Result<Open, String> {
        for _ in 0..40 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Open);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        Err("the clipboard is being used by another program".into())
    }

    fn bytes(&self, format: u32) -> Option<Vec<u8>> {
        unsafe {
            let data = HGLOBAL(GetClipboardData(format).ok()?.0);
            let at = GlobalLock(data) as *const u8;
            if at.is_null() {
                return None;
            }
            let out = std::slice::from_raw_parts(at, GlobalSize(data)).to_vec();
            let _ = GlobalUnlock(data);
            Some(out)
        }
    }

    fn put(&self, format: u32, bytes: &[u8]) -> Result<(), String> {
        unsafe {
            let data = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|e| e.message())?;
            let at = GlobalLock(data) as *mut u8;
            if at.is_null() {
                let _ = GlobalFree(Some(data));
                return Err("there is no memory for the clipboard".into());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len());
            let _ = GlobalUnlock(data);
            // From here on it is of Windows, unless it does not take it.
            SetClipboardData(format, Some(HANDLE(data.0))).map(drop).map_err(|e| {
                let _ = GlobalFree(Some(data));
                e.message()
            })
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub fn read() -> Result<Content, String> {
    let open = Open::new()?;
    if unsafe { IsClipboardFormatAvailable(TEXT) }.is_ok() {
        let bytes = open.bytes(TEXT).unwrap_or_default();
        let wide: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0).collect();
        return Ok(Content::Text(String::from_utf16_lossy(&wide)));
    }
    if unsafe { IsClipboardFormatAvailable(DIB) }.is_ok() {
        return open.bytes(DIB).and_then(|b| from_dib(&b)).map(Content::Picture).ok_or_else(|| "the picture of the clipboard is in a format that is not known".into());
    }
    Ok(Content::Nothing)
}

pub fn write(what: &Content) -> Result<(), String> {
    let open = Open::new()?;
    unsafe { EmptyClipboard() }.map_err(|e| e.message())?;
    match what {
        Content::Text(t) => open.put(TEXT, &t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>()),
        Content::Picture(p) => open.put(DIB, &to_dib(p)),
        Content::Nothing => Ok(()),
    }
}

/// As Windows keeps it: a header and the lines from the bottom, with blue first and each one filled up to four bytes.
fn to_dib(p: &Picture) -> Vec<u8> {
    let line = (p.width * 3).next_multiple_of(4);
    let mut out = Vec::with_capacity(40 + line * p.height);
    for n in [40, p.width as u32, p.height as u32, 1 | 24 << 16, 0, (line * p.height) as u32, 0, 0, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    for row in p.rgb.chunks_exact((p.width * 3).max(1)).rev() {
        out.extend(row.chunks_exact(3).flat_map(|c| [c[2], c[1], c[0]]));
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

fn from_dib(b: &[u8]) -> Option<Picture> {
    let n = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let (head, width, height, bits, packed) = (n(0)? as usize, n(4)? as i32, n(8)? as i32, n(12)? >> 16, n(16)?);
    // Without a palette. The three masks of the packed ones go after the shorter header.
    if !matches!((bits, packed), (24, 0) | (32, 0 | 3)) || width <= 0 || height == 0 || head < 40 {
        return None;
    }
    let (width, rows, each) = (width as usize, height.unsigned_abs() as usize, bits as usize / 8);
    let start = head + if packed == 3 && head == 40 { 12 } else { 0 };
    let line = width.checked_mul(each)?.next_multiple_of(4);
    let mut rgb = Vec::with_capacity(width * rows * 3);
    for y in 0..rows {
        let row = if height > 0 { rows - 1 - y } else { y };
        let at = start.checked_add(line.checked_mul(row)?)?;
        rgb.extend(b.get(at..at + width * each)?.chunks_exact(each).flat_map(|c| [c[2], c[1], c[0]]));
    }
    Some(Picture { left: 0, top: 0, width, height: rows, rgb })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_goes_and_comes_back() {
        let p = Picture { left: 0, top: 0, width: 3, height: 2, rgb: (0..18).collect() };
        let dib = to_dib(&p);
        assert_eq!(dib.len(), 40 + 12 * 2);
        let back = from_dib(&dib).unwrap();
        assert_eq!((back.width, back.height, back.rgb), (3, 2, p.rgb));
        assert!(from_dib(&dib[..50]).is_none() && from_dib(&[]).is_none());
    }
}
