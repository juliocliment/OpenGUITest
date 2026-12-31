//! Windows, messages and menus: the same for any program.

use super::*;

pub(super) fn hwnd(h: isize) -> HWND {
    HWND(h as *mut _)
}

pub fn window_text(h: HWND) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// Sends a message and waits for its answer. The program may take its time in a slow computer, and a message
/// that is not waited for is lost without anybody knowing.
pub(super) fn send(h: HWND, msg: u32, w: usize, l: isize) -> usize {
    let mut answer = 0usize;
    let done = unsafe { SendMessageTimeoutW(h, msg, WPARAM(w), LPARAM(l), SMTO_NORMAL, 60_000, Some(&mut answer)) };
    if done.0 == 0 && unsafe { IsWindow(Some(h)) }.as_bool() {
        eprintln!("warning: the application did not answer a message ({msg:#x})");
    }
    answer
}

/// What a box has written. The text of a window of another program does not tell it.
pub(super) fn written(h: HWND) -> String {
    let mut b = [0u16; 4096];
    let n = send(h, WM_GETTEXT, b.len(), b.as_mut_ptr() as isize);
    String::from_utf16_lossy(&b[..n.min(b.len())])
}

pub fn window_class(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// Windows of the program under test: all its top-level ones, or those inside another.
pub(super) fn windows_of(rt: &Runtime, parent: Option<HWND>) -> Vec<HWND> {
    match parent {
        Some(p) => list_windows(Some(p)),
        None => rt.agent.borrow().as_ref().map(|a| windows_of_process(a.pid)).unwrap_or_default(),
    }
}

pub(super) fn process_of(window: HWND) -> u32 {
    let mut owner = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut owner)) };
    owner
}

/// The top-level windows of a process that are shown.
pub(super) fn windows_of_process(pid: u32) -> Vec<HWND> {
    let mut out = list_windows(None);
    out.retain(|h| unsafe {
        let mut owner = 0;
        GetWindowThreadProcessId(*h, Some(&mut owner));
        owner == pid && IsWindowVisible(*h).as_bool()
    });
    out
}

/// The middle of the first menu that a program has unfolded, if there is one.
#[cfg(test)]
pub fn menu_on_screen(pid: u32) -> Option<(i32, i32)> {
    let menu = windows_of_process(pid).into_iter().find(|h| window_class(*h) == "#32768")?;
    let mut r = Default::default();
    unsafe { GetWindowRect(menu, &mut r) }.ok()?;
    Some(((r.left + r.right) / 2, (r.top + r.bottom) / 2))
}

/// Those that no other one of its program that is shown owns.
pub fn loose_windows(pid: u32) -> Vec<HWND> {
    let all = windows_of_process(pid);
    all.iter().copied().filter(|h| !unsafe { GetWindow(*h, GW_OWNER) }.is_ok_and(|o| all.contains(&o))).collect()
}

/// The window that closes a program when it is closed: the first one that is seen and that no other one owns. In Delphi it is usually that of `TApplication`,
/// that has no size and passes it to the main form; when it is hidden, it is the owner of the others.
pub(super) fn main_window(pid: u32) -> Option<HWND> {
    let owner = |h: HWND| unsafe { GetWindow(h, GW_OWNER) }.ok().filter(|o| !o.is_invalid());
    main_of(&windows_of_process(pid), owner, |h| window_class(h) == "TApplication")
}

fn main_of<T: Copy>(seen: &[T], owner: impl Fn(T) -> Option<T>, delphi: impl Fn(T) -> bool) -> Option<T> {
    seen.iter().copied().find(|h| owner(*h).is_none()).or_else(|| seen.iter().find_map(|h| owner(*h).filter(|o| delphi(*o)))).or(seen.first().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_window_closes_a_program() {
        // Windows are numbers here: 1 is that of `TApplication`, that owns the forms 2 and 3.
        let owner = |h: i32| [2, 3].contains(&h).then_some(1);
        assert_eq!(main_of(&[3, 2, 1], owner, |h| h == 1), Some(1));
        // Hidden, it is still the one.
        assert_eq!(main_of(&[3, 2], owner, |h| h == 1), Some(1));
        // A dialog in front of the main window of another kind of program.
        assert_eq!(main_of(&[5, 4], |h| (h == 5).then_some(4), |_| false), Some(4));
        assert_eq!(main_of(&[3, 2], owner, |_| false), Some(3));
        assert_eq!(main_of(&[], owner, |_| true), None);
    }
}

/// All the top-level windows, or all that there is inside of one, those that are above first.
pub(super) fn list_windows(parent: Option<HWND>) -> Vec<HWND> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut out: Vec<HWND> = Vec::new();
    let l = LPARAM(&mut out as *mut _ as isize);
    let _ = unsafe {
        match parent {
            Some(p) => EnumChildWindows(Some(p), Some(add), l).ok(),
            None => EnumWindows(Some(add), l),
        }
    };
    out
}

pub(super) fn window_matches(h: HWND, class: &str, caption: Option<&str>) -> bool {
    // Some programs give it a different one each time: `HwndWrapper[...]`.
    matches_pattern(class, &window_class(h)) && caption.is_none_or(|c| matches_pattern(c, &window_text(h)))
}

pub(super) fn pick_window(list: Vec<HWND>, class: &str, caption: Option<&str>, index: usize) -> Option<HWND> {
    list.into_iter().filter(|h| window_matches(*h, class, caption)).nth(index.saturating_sub(1))
}

pub(super) fn post(h: HWND, msg: u32, w: usize, l: isize) {
    let _ = unsafe { PostMessageW(Some(h), msg, WPARAM(w), LPARAM(l)) };
}

/// Which list of Windows a window is, also when a program gives it a name of its own: `WindowsForms10.COMBOBOX.app...`.
pub(super) fn list_kind(h: HWND) -> Option<Kind> {
    let class = window_class(h).to_ascii_lowercase();
    let is = |k: &str| class == k || class.contains(&format!(".{k}."));
    if is("combobox") { Some(Kind::Combo) } else { is("listbox").then_some(Kind::List) }
}

/// Texts of a list of Windows, as the one with the types of file in its dialogs.
pub(super) fn window_items(h: HWND) -> Res<Vec<String>> {
    let (count, length, text) = match list_kind(h) {
        Some(Kind::Combo) => (CB_GETCOUNT, CB_GETLBTEXTLEN, CB_GETLBTEXT),
        Some(_) => (LB_GETCOUNT, LB_GETTEXTLEN, LB_GETTEXT),
        None => return fail(format!("the window '{}' is not a list", window_class(h))),
    };
    // Windows itself carries these texts from one process to the other.
    let send = |msg, w: usize, l: isize| send(h, msg, w, l) as i32;
    Ok((0..send(count, 0, 0).max(0) as usize).map(|i| {
        let mut buffer = vec![0u16; send(length, i, 0).max(0) as usize + 1];
        let n = send(text, i, buffer.as_mut_ptr() as isize).clamp(0, buffer.len() as i32 - 1) as usize;
        String::from_utf16_lossy(&buffer[..n])
    }).collect())
}

/// Selects in a list where several items can be, as a click does: alone, with Shift from the last one
/// clicked, or with Ctrl besides the others.
pub(super) fn select_several(list: HWND, i: usize, shift: i64) {
    let set = |on: bool, i: isize| send(list, LB_SETSEL, usize::from(on), i);
    if shift & 0x2000 != 0 {
        let from = send(list, LB_GETANCHORINDEX, 0, 0);
        set(false, -1);
        send(list, LB_SELITEMRANGE, 1, ((from.max(i) as u16 as isize) << 16) | from.min(i) as u16 as isize);
    } else {
        let on = shift & 0x4000 == 0 || send(list, LB_GETSEL, i, 0) == 0;
        if shift & 0x4000 == 0 {
            set(false, -1);
        }
        set(on, i as isize);
        send(list, LB_SETANCHORINDEX, i, 0);
    }
    send(list, LB_SETCARETINDEX, i, 0);
}

pub(super) fn rect(rt: &Runtime, h: HWND, msg: u32, i: usize) -> Res<(i32, i32, i32, i32)> {
    // Windows takes those of its own lists from one program to another, also of 64 bits; the rest are only understood from the inside.
    if msg < WM_USER {
        let mut r = windows::Win32::Foundation::RECT::default();
        return if send(h, msg, i, &raw mut r as isize) as i32 == LB_ERR { fail("the list does not say where the item is") } else { Ok((r.left, r.top, r.right, r.bottom)) };
    }
    let r = ask(rt, vec![s("rect"), Val::Int(h.0 as i64), Val::Int(msg.into()), Val::Int(i as i64)])?;
    let n = |i: usize| r.list().get(i).map_or(0, |v| v.int() as i32);
    Ok((n(1), n(2), n(3), n(4)))
}

/// Menu that the program has open, as the window that gets its messages and its handle.
pub(super) fn open_menu(rt: &Runtime) -> Option<(HWND, Vec<i64>)> {
    let thread = ask(rt, vec![s("hello")]).ok()?.int() as u32;
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(thread, &mut info) }.ok()?;
    if info.hwndMenuOwner.is_invalid() {
        return None;
    }
    const MN_GETHMENU: u32 = 0x1e1;
    let handle = |h: HWND| send(h, MN_GETHMENU, 0, 0) as i64;
    let shown = windows_of(rt, None).into_iter().filter(|h| window_class(*h) == "#32768").map(handle).collect();
    Some((info.hwndMenuOwner, shown))
}

/// Closes the open menu, as the user does by going somewhere else.
pub(super) fn close_menu(rt: &Runtime) {
    rt.submenu.set(None);
    for _ in 0..5 {
        let Some((owner, _)) = open_menu(rt) else { return };
        post(owner, WM_CANCELMODE, 0, 0);
        settle(rt);
    }
}

/// `[2]`: the item of a menu by its position, from 0, that is how one without a text is chosen.
pub(super) fn menu_position(step: &str) -> Option<usize> {
    step.trim().strip_prefix('[')?.strip_suffix(']')?.parse().ok()
}

/// The menu that a window has under its title, when it is of Windows.
pub(super) struct Bar(pub isize);

impl Bar {
    /// `File|Open`: the order that the window gets when it is chosen. Nothing is unfolded.
    fn find(&self, path: &str) -> Res<u32> {
        let mut menu = unsafe { GetMenu(hwnd(self.0)) };
        let steps: Vec<&str> = path.split('|').filter(|p| !p.is_empty()).collect();
        for (n, step) in steps.iter().enumerate() {
            let texts = |m: HMENU| (0..unsafe { GetMenuItemCount(Some(m)) }.max(0)).map(|i| {
                let mut text = [0u16; 200];
                let n = unsafe { GetMenuStringW(m, i as u32, Some(&mut text), MF_BYPOSITION) }.max(0) as usize;
                String::from_utf16_lossy(&text[..n]).split('\t').next().unwrap_or("").replace('&', "")
            }).collect::<Vec<_>>();
            // Some programs put the state of their entries when their menu opens.
            let texts = texts(menu);
            let i = texts.iter().position(|t| t.trim() == step.trim() || matches_pattern(step, t)).or_else(|| menu_position(step).filter(|i| *i < texts.len())).ok_or_else(|| Flow::Error(format!("the menu has no '{step}' (in '{path}')")))? as i32;
            let inside = unsafe { GetSubMenu(menu, i) };
            if n + 1 < steps.len() {
                if inside.is_invalid() {
                    return fail(format!("the item '{step}' does not open any menu (in '{path}')"));
                }
                send(hwnd(self.0), WM_INITMENUPOPUP, inside.0 as usize, i as isize);
                menu = inside;
                continue;
            }
            if !inside.is_invalid() {
                return fail(format!("'{path}' opens another menu: what to choose in it is missing"));
            }
            if unsafe { GetMenuState(menu, i as u32, MF_BYPOSITION) } & (MF_GRAYED.0 | MF_DISABLED.0) != 0 {
                return fail(format!("the menu item '{path}' is disabled"));
            }
            return Ok(unsafe { GetMenuItemID(menu, i) });
        }
        fail("the menu item is missing")
    }
}

impl Object for Bar {
    fn describe(&self) -> String {
        "MainMenu".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "exists" => Ok(Value::Bool(true)),
            "count" => Ok(Value::Int(unsafe { GetMenuItemCount(Some(GetMenu(hwnd(self.0)))) }.max(0).into())),
            "click" => {
                let path = a.first().map(Value::text).unwrap_or_default();
                not_blocked(rt, Place::Window(self.0))?;
                rt.action(|| crate::report::Action { text: format!("MainMenu.Click({path})"), said: Some(crate::said::menu(&path)), ..Default::default() });
                let order = self.find(&path)?;
                post(hwnd(self.0), WM_COMMAND, order as usize, 0);
                settle(rt);
                Ok(Value::Empty)
            }
            _ => fail(format!("MainMenu has no '{name}'")),
        }
    }
}

/// Place and size of the window of a process that is in front of the others of it.
#[cfg(test)]
pub fn first_window(pid: u32) -> [i32; 4] {
    let mut r = Default::default();
    let _ = windows_of_process(pid).first().map(|h| unsafe { GetWindowRect(*h, &mut r) });
    [r.left, r.top, r.right - r.left, r.bottom - r.top]
}
