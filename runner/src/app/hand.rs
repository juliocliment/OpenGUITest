//! The real mouse and keyboard, as a user and TestExecute do. Slower, and nobody else can use the computer
//! meanwhile. Every action checks before that what it is going to touch belongs to the program.

use super::*;
use std::cell::RefCell;
use windows::Win32::UI::Controls::{COMBOBOXINFO, GetComboBoxInfo};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Between two movements of the hand: enough for a program that follows the mouse, and too little to be noticed.
const STEP: Duration = Duration::from_millis(15);

pub(super) fn real(rt: &Runtime) -> bool {
    rt.config.settings.physical
}

/// Whether there is a desktop to use: not with the session locked, or in a service.
pub fn available() -> Result<(), String> {
    let mut at = POINT::default();
    unsafe {
        if GetCursorPos(&mut at).is_err() || crate::machine::locked() {
            return Err("the mouse cannot be used: the session is locked or has no desktop".into());
        }
    }
    Ok(())
}

/// Stops the whole run: somebody needs the computer.
fn given_up(rt: &Runtime, why: &str) -> Flow {
    rt.log.add(Level::Error, format!("run stopped: {why}"), "");
    Flow::Stop { all: true }
}

/// Whether nobody has touched anything since the last movement.
fn undisturbed(rt: &Runtime) -> Res<()> {
    let mut at = POINT::default();
    unsafe {
        if GetAsyncKeyState(VK_PAUSE.0.into()) as u16 & 0x8000 != 0 {
            return Err(given_up(rt, "the Pause key was pressed"));
        }
        let _ = GetCursorPos(&mut at);
    }
    match rt.hand.get() {
        Some((x, y)) if (at.x - x).abs() > 8 || (at.y - y).abs() > 8 => Err(given_up(rt, "somebody moved the mouse")),
        _ => Ok(()),
    }
}

fn input(list: &[INPUT]) -> Res<()> {
    let sent = unsafe { SendInput(list, size_of::<INPUT>() as i32) };
    if sent as usize == list.len() { Ok(()) } else { fail("Windows does not let the mouse and the keyboard be used: the session is locked, or an administrator program is in front") }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32, x: i32, y: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: x, dy: y, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn stroke(code: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(code), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

/// A key that goes down or up. Those that the numeric pad repeats need a mark.
fn key(code: u16, up: bool) -> INPUT {
    let scan = unsafe { MapVirtualKeyW(code.into(), MAPVK_VK_TO_VSC) } as u16;
    let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    if (0x21..=0x2e).contains(&code) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    stroke(code, scan, flags)
}

fn owner(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

fn of_program(rt: &Runtime, h: HWND) -> bool {
    !h.is_invalid() && rt.agent.borrow().as_ref().is_some_and(|a| a.pid == owner(h))
}

/// Brings the program to the front, with that window. Windows only lets it to who has just used the
/// keyboard: a key that does nothing is enough.
pub(super) fn front(rt: &Runtime, window: HWND) -> Res<()> {
    undisturbed(rt)?;
    let top = unsafe { GetAncestor(window, GA_ROOT) };
    let limit = Instant::now() + rt.config.patient(Duration::from_secs(3));
    // What unfolds, as a menu or a list, is never the one in front: trying it takes time, and may fold it.
    let unfolds = unsafe { GetWindowLongW(top, GWL_EXSTYLE) } as u32 & (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) != 0;
    loop {
        let now = unsafe { GetForegroundWindow() };
        if now == top || of_program(rt, now) && (unfolds || !unsafe { IsWindowEnabled(top) }.as_bool()) {
            return Ok(());
        }
        input(&[stroke(0xe8, 0, KEYBD_EVENT_FLAGS(0)), stroke(0xe8, 0, KEYEVENTF_KEYUP)])?;
        let _ = unsafe { SetForegroundWindow(top) };
        std::thread::sleep(POLL);
        if Instant::now() > limit {
            // A menu or an unfolded list of the program are in front in their own way.
            return if of_program(rt, unsafe { GetForegroundWindow() }) { Ok(()) } else { fail("the application cannot be brought in front of the other programs") };
        }
    }
}

/// Takes the mouse to a point of the screen.
fn go(rt: &Runtime, x: i32, y: i32) -> Res<()> {
    let (left, top, width, height) = unsafe {
        (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN))
    };
    if !(left..left + width).contains(&x) || !(top..top + height).contains(&y) {
        return fail(format!("the point ({x}, {y}) is outside the screen"));
    }
    // From 0 to 65535 in the whole desktop, whatever its size; the middle of the pixel.
    let part = |v: i32, size: i32| ((i64::from(v) * 65536 + 32768) / i64::from(size)) as i32;
    input(&[mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, 0, part(x - left, width), part(y - top, height))])?;
    std::thread::sleep(STEP);
    rt.hand.set(Some((x, y)));
    Ok(())
}

thread_local! {
    /// What a script has pressed and not released yet: keys and buttons, with what releases them.
    static HELD: RefCell<Vec<(bool, u16)>> = const { RefCell::new(Vec::new()) };
}

/// The real mouse and keyboard, also when the run does not use them: there is no other way to do what is asked for. Somebody may be using the computer then, so
/// moving the mouse does not stop anything.
fn forced(rt: &Runtime, what: impl FnOnce() -> Res<()>) -> Res<()> {
    if real(rt) {
        undisturbed(rt)?;
        return what();
    }
    available().map_err(Flow::Error)?;
    let done = what();
    rt.hand.set(None);
    done
}

fn hold(is_key: bool, code: u16, up: bool) {
    HELD.with_borrow_mut(|h| {
        h.retain(|k| *k != (is_key, code));
        if !up {
            h.push((is_key, code));
        }
    });
}

/// Releases what a test has left pressed: it would be so for whoever uses the computer after it.
pub fn release() {
    for (is_key, code) in HELD.take().into_iter().rev() {
        let _ = input(&[if is_key { key(code, true) } else { mouse(press(code, true).unwrap_or_default(), 0, 0, 0) }]);
    }
}

/// `Sys.Desktop.KeyDown` and `KeyUp`: whoever is in front gets it.
pub(super) fn hold_key(rt: &Runtime, code: u16, up: bool) -> Res<()> {
    forced(rt, || input(&[key(code, up)]))?;
    hold(true, code, up);
    Ok(())
}

/// The left, right and middle buttons, as `VK_LBUTTON`, `VK_RBUTTON` and `VK_MBUTTON` call them.
fn press(button: u16, up: bool) -> Option<MOUSE_EVENT_FLAGS> {
    Some(match (button, up) {
        (1, false) => MOUSEEVENTF_LEFTDOWN,
        (1, true) => MOUSEEVENTF_LEFTUP,
        (2, false) => MOUSEEVENTF_RIGHTDOWN,
        (2, true) => MOUSEEVENTF_RIGHTUP,
        (4, false) => MOUSEEVENTF_MIDDLEDOWN,
        (4, true) => MOUSEEVENTF_MIDDLEUP,
        _ => return None,
    })
}

/// `Sys.Desktop.MouseDown` and `MouseUp`, in a point of the screen.
pub(super) fn hold_button(rt: &Runtime, button: u16, x: i32, y: i32, up: bool) -> Res<()> {
    let Some(flags) = press(button, up) else { return fail(format!("{button} is not a button of the mouse: 1, 2 or 4")) };
    crate::screen::real(|| forced(rt, || go(rt, x, y).and_then(|()| input(&[mouse(flags, 0, 0, 0)]))))?;
    hold(false, button, up);
    Ok(())
}

/// Takes the mouse to a control, and checks that what is there belongs to the program.
fn reach(rt: &Runtime, window: HWND, x: i32, y: i32) -> Res<()> {
    front(rt, window)?;
    // From somewhere else, so that the control sees it come in.
    go(rt, x + 1, y + 1)?;
    go(rt, x, y)?;
    // What is there has to be the control itself. A hint of the program goes away by itself, and a text on it lets
    // the click through.
    let limit = Instant::now() + rt.config.patient(Duration::from_secs(6));
    loop {
        let there = unsafe { WindowFromPoint(POINT { x, y }) };
        let place = (y as u16 as isize) << 16 | x as u16 as isize;
        if there == window || unsafe { IsChild(window, there) }.as_bool() || of_program(rt, there) && send(window, WM_NCHITTEST, 0, place) as i32 == HTTRANSPARENT {
            return Ok(());
        }
        if Instant::now() > limit {
            let whose = if of_program(rt, there) { "of the application" } else { "of another program" };
            return fail(format!("at ({x}, {y}) there is another window {whose}: {} '{}'", window_class(there), window_text(there)));
        }
        std::thread::sleep(POLL);
    }
}

fn buttons(button: [u32; 3]) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS) {
    if button == RIGHT { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) }
}

/// Keys held during a click, as the tests give them.
pub(super) fn holding(shift: i64, act: impl FnOnce() -> Res<()>) -> Res<()> {
    let held: Vec<u16> = [(0x2000, VK_SHIFT), (0x4000, VK_CONTROL), (0x8000, VK_MENU)].iter().filter(|(b, _)| shift & b != 0).map(|(_, k)| k.0).collect();
    held.iter().try_for_each(|k| input(&[key(*k, false)]))?;
    let r = act();
    // Released whatever happens: a key left down would spoil everything after.
    for k in held.iter().rev() {
        let _ = input(&[key(*k, true)]);
    }
    r
}

pub(super) fn click(rt: &Runtime, window: HWND, (x, y): (i32, i32), button: [u32; 3], double: bool, shift: i64) -> Res<()> {
    reach(rt, window, x, y)?;
    // Two clicks in a row in the same place would be a double one.
    let again = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
    if let Some(rest) = rt.clicked.get().and_then(|(at, b, when)| (b == button[0] && (at.0 - x).abs() < 5 && (at.1 - y).abs() < 5).then(|| again.saturating_sub(when.elapsed()))) {
        std::thread::sleep(rest);
    }
    let (down, up) = buttons(button);
    let r = holding(shift, || {
        for _ in 0..if double { 2 } else { 1 } {
            input(&[mouse(down, 0, 0, 0)])?;
            std::thread::sleep(STEP);
            input(&[mouse(up, 0, 0, 0)])?;
        }
        Ok(())
    });
    rt.clicked.set(Some(((x, y), button[0], Instant::now())));
    r
}

pub(super) fn hover(rt: &Runtime, window: HWND, (x, y): (i32, i32)) -> Res<()> {
    reach(rt, window, x, y)
}

pub(super) fn drag(rt: &Runtime, window: HWND, (x, y): (i32, i32), (dx, dy): (i32, i32)) -> Res<()> {
    reach(rt, window, x, y)?;
    input(&[mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0)])?;
    let moved = (1..=8).try_for_each(|i| go(rt, x + dx * i / 8, y + dy * i / 8));
    input(&[mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0)])?;
    moved
}

pub(super) fn wheel(rt: &Runtime, window: HWND, (x, y): (i32, i32), turns: i64) -> Res<()> {
    reach(rt, window, x, y)?;
    let one = if turns < 0 { -120 } else { 120 };
    (0..turns.abs()).try_for_each(|_| {
        std::thread::sleep(STEP);
        input(&[mouse(MOUSEEVENTF_WHEEL, one, 0, 0)])
    })
}

/// Presses and releases a key, with the program in front.
pub(super) fn press_key(rt: &Runtime, window: HWND, code: usize) -> Res<()> {
    front(rt, window)?;
    input(&[key(code as u16, false), key(code as u16, true)])
}

/// Types a character with the keys that write it in the keyboard of the program. One that it does not have is
/// sent as it is.
pub(super) fn type_char(rt: &Runtime, window: HWND, c: char) -> Res<()> {
    front(rt, window)?;
    let mut units = [0u16; 2];
    let units = c.encode_utf16(&mut units);
    let layout = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(window, None)) };
    let found = if units.len() == 1 { unsafe { VkKeyScanExW(units[0], layout) } } else { -1 };
    let mut list = Vec::new();
    if found == -1 {
        list.extend(units.iter().flat_map(|u| [stroke(0, *u, KEYEVENTF_UNICODE), stroke(0, *u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]));
    } else {
        let (code, state) = (found as u16 & 0xff, found >> 8);
        // Capitals fixed would turn the letters around.
        let fixed = c.is_alphabetic() && unsafe { GetKeyState(VK_CAPITAL.0.into()) } & 1 != 0;
        let shift = (state & 1 != 0) != fixed;
        let held: Vec<u16> = [(shift, VK_SHIFT), (state & 2 != 0, VK_CONTROL), (state & 4 != 0, VK_MENU)].iter().filter(|h| h.0).map(|h| h.1.0).collect();
        list.extend(held.iter().map(|k| key(*k, false)));
        list.extend([key(code, false), key(code, true)]);
        list.extend(held.iter().rev().map(|k| key(*k, true)));
    }
    input(&list)?;
    std::thread::sleep(STEP);
    Ok(())
}

/// Chooses an item of a list with the mouse. That of a combo box has to be unfolded before.
pub(super) fn choose(rt: &Runtime, spot: &Spot, i: usize, combo: bool, shift: i64) -> Res<()> {
    let done = choose_in(rt, spot, i, combo, shift);
    if done.is_err() && combo {
        // Left open, it would cover what is below for the steps that come after.
        send(spot.window, CB_SHOWDROPDOWN, 0, 0);
    }
    done
}

fn choose_in(rt: &Runtime, spot: &Spot, i: usize, combo: bool, shift: i64) -> Res<()> {
    let list = if combo {
        let mut info = COMBOBOXINFO { cbSize: size_of::<COMBOBOXINFO>() as u32, ..Default::default() };
        unsafe { GetComboBoxInfo(spot.window, &mut info) }.map_err(|e| Flow::Error(format!("the list cannot be dropped down: {e}")))?;
        let open = || send(spot.window, CB_GETDROPPEDSTATE, 0, 0) != 0;
        if !open() {
            // The arrow, that works in all of them.
            click(rt, spot.window, (spot.x + spot.width - 9, spot.y + spot.height / 2), LEFT, false, 0)?;
            let unfolded = |time: Duration| {
                let limit = Instant::now() + rt.config.patient(time);
                while !open() {
                    if Instant::now() > limit {
                        return false;
                    }
                    std::thread::sleep(STEP);
                }
                true
            };
            if !unfolded(Duration::from_secs(3)) {
                // A user would be stuck here, and has to be said; the rest of the test is still worth it.
                rt.log.add(Level::Warning, "the list does not open when it is clicked with the mouse: it is opened with a message", "It may be a bug of the application: the same would happen to a person.");
                send(spot.window, CB_SHOWDROPDOWN, 1, 0);
                if !unfolded(Duration::from_secs(3)) {
                    return fail("the list does not open, neither with the mouse nor with a message");
                }
            }
            // It is seen before the program has attended that the button was released: with the mouse already over the list, that folds it again.
            settle(rt);
        }
        info.hwndList
    } else {
        spot.window
    };
    let place = || rect(rt, list, LB_GETITEMRECT, i);
    let mut inside = Default::default();
    let _ = unsafe { GetClientRect(list, &mut inside) };
    let (l, mut t, r, mut b) = place()?;
    if t < 0 || b > inside.bottom {
        // Out of sight: the list is moved, as with its bar.
        send(list, LB_SETTOPINDEX, i, 0);
        (_, t, _, b) = place()?;
    }
    let mut at = POINT { x: (l + r.min(inside.right)) / 2, y: (t + b) / 2 };
    let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(list, &mut at) };
    if !combo {
        return click(rt, list, (at.x, at.y), LEFT, false, shift);
    }
    // The unfolded list is a window apart, that disappears if another one is brought to the front.
    undisturbed(rt)?;
    go(rt, at.x, at.y)?;
    // It appears little by little: until it is there, the mouse is over what is below.
    let limit = Instant::now() + rt.config.patient(Duration::from_secs(2));
    while unsafe { WindowFromPoint(at) } != list {
        if Instant::now() > limit {
            let there = unsafe { WindowFromPoint(at) };
            return fail(format!("the open list is covered by {} '{}'{}", window_class(there), window_text(there), if unsafe { IsWindowVisible(list) }.as_bool() { "" } else { ": it has been closed" }));
        }
        std::thread::sleep(STEP);
    }
    tap()
}

/// Presses the main button where the mouse is.
fn tap() -> Res<()> {
    input(&[mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0)])?;
    std::thread::sleep(STEP);
    input(&[mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0)])
}

/// Goes through the menu that is open: the position of an option in each level. The last one may open another.
pub(super) fn menu(rt: &Runtime, way: &[usize], more: bool) -> Res<()> {
    // The one unfolded last is the first one.
    let open = || open_menu(rt).map(|m| m.1).unwrap_or_default();
    for (level, i) in way.iter().enumerate() {
        let now = open();
        let Some(&deepest) = now.first() else { return fail("the menu was closed") };
        let mut r = Default::default();
        if unsafe { GetMenuItemRect(None, HMENU(deepest as *mut _), *i as u32, &mut r) }.is_err() {
            return fail("the menu does not say where the item is");
        }
        undisturbed(rt)?;
        go(rt, (r.left + r.right) / 2, (r.top + r.bottom) / 2)?;
        tap()?;
        if level + 1 == way.len() && !more {
            return Ok(());
        }
        let limit = Instant::now() + rt.config.patient(Duration::from_secs(5));
        while open().len() <= now.len() {
            if Instant::now() > limit {
                return fail("the menu item does not open anything");
            }
            std::thread::sleep(STEP);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_of_the_arrows_are_not_those_of_the_numeric_pad() {
        let flags = |i: INPUT| unsafe { i.Anonymous.ki }.dwFlags;
        assert_eq!(flags(key(VK_LEFT.0, false)), KEYEVENTF_EXTENDEDKEY);
        assert_eq!(flags(key(VK_RETURN.0, true)), KEYEVENTF_KEYUP);
    }

    #[test]
    fn each_button_has_its_own_signals() {
        assert_eq!(buttons(LEFT), (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP));
        assert_eq!(buttons(RIGHT), (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP));
    }
}
