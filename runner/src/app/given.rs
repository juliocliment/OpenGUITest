//! Values of the controls of Windows that are neither a text nor a list: the number of a counter and the date of a calendar box.

use super::*;
use crate::dates::{self, Parts};
use windows::Win32::Foundation::{CloseHandle, HANDLE, SYSTEMTIME};
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE};
use windows::Win32::UI::Accessibility::{IUIAutomationRangeValuePattern, UIA_RangeValuePatternId};
use windows::Win32::UI::Controls::{DTM_GETSYSTEMTIME, DTM_SETSYSTEMTIME};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_RETURN, VK_RIGHT, VK_UP};

/// Room in another program for a date: these messages carry its address, that has to be one of its own.
struct Room {
    process: HANDLE,
    at: *mut core::ffi::c_void,
}

impl Room {
    fn new(window: HWND) -> Res<Room> {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut pid));
            let say = |e: windows::core::Error| Flow::Error(format!("the application does not let its date be read: {}", e.message()));
            let process = OpenProcess(PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE, false, pid).map_err(say)?;
            let at = VirtualAllocEx(process, None, size_of::<SYSTEMTIME>(), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            // It is dropped as any other, also when there was no room.
            let room = Room { process, at };
            if at.is_null() { fail("no memory could be reserved in the application") } else { Ok(room) }
        }
    }

    /// Nothing, when the box has no date.
    fn read(&self, window: HWND) -> Res<Option<Parts>> {
        // 1 is GDT_NONE, of those that can be without a date.
        if send(window, DTM_GETSYSTEMTIME, 0, self.at as isize) != 0 {
            return Ok(None);
        }
        let mut t = SYSTEMTIME::default();
        unsafe { ReadProcessMemory(self.process, self.at, (&raw mut t).cast(), size_of::<SYSTEMTIME>(), None) }.map_err(|e| Flow::Error(e.message()))?;
        Ok(Some(Parts { year: t.wYear.into(), month: t.wMonth.into(), day: t.wDay.into(), hour: t.wHour.into(), minute: t.wMinute.into(), second: t.wSecond.into() }))
    }

    fn write(&self, window: HWND, p: Parts) -> Res<()> {
        let t = SYSTEMTIME {
            wYear: p.year as u16, wMonth: p.month as u16, wDay: p.day as u16, wHour: p.hour as u16, wMinute: p.minute as u16, wSecond: p.second as u16, ..Default::default()
        };
        unsafe { WriteProcessMemory(self.process, self.at, (&raw const t).cast(), size_of::<SYSTEMTIME>(), None) }.map_err(|e| Flow::Error(e.message()))?;
        if send(window, DTM_SETSYSTEMTIME, 0, self.at as isize) == 0 {
            return fail("the control does not take that date: it may be out of its limits");
        }
        Ok(())
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        unsafe {
            if !self.at.is_null() {
                let _ = VirtualFreeEx(self.process, self.at, 0, MEM_RELEASE);
            }
            let _ = CloseHandle(self.process);
        }
    }
}

/// The window of a calendar box of Windows, whatever the program that has it calls its class.
fn calendar(rt: &Runtime, p: Place) -> Res<Option<HWND>> {
    let Some(h) = own_window(rt, p)? else { return Ok(None) };
    Ok(window_class(h).to_lowercase().contains("sysdatetimepick32").then_some(h))
}

fn own_window(rt: &Runtime, p: Place) -> Res<Option<HWND>> {
    Ok(match p {
        Place::Window(h) => Some(hwnd(h)),
        Place::Seen(n) => seen::own_window(rt, n)?,
        Place::Java(n) => fx::own_window(rt, n)?,
        Place::Delphi(_) => None,
    })
}

/// The day of a box, or its time. Without a day it is null, as in TestComplete.
pub(super) fn date(rt: &Runtime, p: Place, time: bool) -> Option<Res<Value>> {
    let h = calendar(rt, p).transpose()?;
    Some(h.and_then(|h| Room::new(h)?.read(h)).map(|d| d.map_or(Value::Null, |d| {
        let whole = dates::encode(d);
        Value::Date(if time { whole.fract() } else { whole.floor() })
    })))
}

/// Puts the day, or the time, and leaves the other one as it was.
pub(super) fn set_date(rt: &Runtime, p: Place, value: &Value, time: bool) -> Option<Res<()>> {
    let h = calendar(rt, p).transpose()?;
    Some((|| {
        let h = h?;
        let given = crate::host::date_of(value)?;
        let room = Room::new(h)?;
        let now = room.read(h)?.map_or(0.0, dates::encode);
        let wanted = dates::decode(if time { now.floor() + given.fract() } else { given.floor() + now.fract() });
        if room.read(h)? == Some(wanted) {
            return Ok(());
        }
        let _ = focus(rt, p);
        put(&room, h, wanted)?;
        settle(rt);
        Ok(())
    })())
}

/// Windows does not tell the program about a date that comes in a message, only about those that somebody chooses. So one part of it goes
/// up and comes back, as with the arrows. In some it does not come back to the same: the 31st, a month up and down, is another day; and at
/// a limit it does not move. Then another part is tried.
fn put(room: &Room, h: HWND, wanted: Parts) -> Res<()> {
    let key = |k: u16| {
        send(h, WM_KEYDOWN, k.into(), 1);
        send(h, WM_KEYUP, k.into(), 0xC000_0001u32 as i32 as isize);
    };
    for _ in 0..6 {
        for (there, back) in [(VK_UP, VK_DOWN), (VK_DOWN, VK_UP)] {
            room.write(h, wanted)?;
            key(there.0);
            if room.read(h)? == Some(wanted) {
                continue;
            }
            key(back.0);
            if room.read(h)? == Some(wanted) {
                return Ok(());
            }
        }
        key(VK_RIGHT.0);
    }
    room.write(h, wanted)
}

/// The box where the number of a counter is written.
fn inside(rt: &Runtime, p: Place) -> Res<Option<HWND>> {
    // That of SWT is known by its program, with its decimals.
    if matches!(p, Place::Java(_)) {
        return Ok(None);
    }
    let Some(h) = own_window(rt, p)? else { return Ok(None) };
    Ok(windows_of(rt, Some(h)).into_iter().find(|w| *w != h && window_class(*w).to_lowercase().contains("edit")))
}

fn range(rt: &Runtime, p: Place) -> Option<IUIAutomationRangeValuePattern> {
    let Place::Seen(n) = p else { return None };
    seen::pattern(&seen::element(rt, n).ok()?, UIA_RangeValuePatternId)
}

/// The number of a counter, a bar or anything that has one.
pub(super) fn number(rt: &Runtime, p: Place) -> Option<Res<Value>> {
    let round = |f: f64| if f.fract() == 0.0 { Value::Int(f as i64) } else { Value::Float(f) };
    match inside(rt, p) {
        Err(e) => Some(Err(e)),
        Ok(Some(h)) => {
            let text = written(h);
            Some(Ok(crate::value::parse_float(&text).map_or_else(|| Value::str(text), round)))
        }
        Ok(None) => Some(unsafe { range(rt, p)?.CurrentValue() }.map(round).map_err(|e| Flow::Error(e.message()))),
    }
}

pub(super) fn set_number(rt: &Runtime, p: Place, value: &Value) -> Option<Res<()>> {
    let done = match inside(rt, p) {
        Err(e) => Err(e),
        Ok(Some(h)) => {
            let _ = focus(rt, p);
            let text: Vec<u16> = value.text().encode_utf16().chain([0]).collect();
            send(h, WM_SETTEXT, 0, text.as_ptr() as isize);
            // It takes it as finished. Sent to the box, it does not get to the button that `Intro` presses in the window.
            send(h, WM_KEYDOWN, VK_RETURN.0.into(), 1);
            send(h, WM_KEYUP, VK_RETURN.0.into(), 0xC000_0001u32 as i32 as isize);
            Ok(())
        }
        Ok(None) => {
            let r = range(rt, p)?;
            value.to_float().and_then(|f| unsafe { r.SetValue(f) }.map_err(|e| Flow::Error(e.message())))
        }
    };
    settle(rt);
    Some(done)
}
