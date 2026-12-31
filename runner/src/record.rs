//! Writes down what somebody does with the program, as steps of a test. Only of that program: what is clicked or typed in any other one goes by
//! without being looked at. In a box, what counts is the text that is left in it, not the keys; and that of a password is not taken.
//!
//! A click is held for a moment, until it is known on what it is: the click itself may close it.

use crate::agent::Val;
use crate::app;
use crate::inspect;
use crate::runtime::Runtime;
use crate::value::{Flow, Res};
use serde_json::{Value as Json, json};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Sender, SyncSender, sync_channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, GetKeyboardLayout, ToUnicodeEx};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The most that a click or a key is held. Windows stops waiting a little after.
const HOLD: Duration = Duration::from_millis(230);

/// Something that has been done, still to be understood.
pub enum Raw {
    Down { x: i32, y: i32, right: bool, known: SyncSender<()> },
    Up { x: i32, y: i32 },
    Key { code: u32, scan: u32, known: SyncSender<()> },
    /// A click that has not got to the program: it says what has to be checked.
    Check { x: i32, y: i32 },
}

static OUT: OnceLock<Mutex<Sender<Raw>>> = OnceLock::new();
static ON: AtomicBool = AtomicBool::new(false);
static PROCESS: AtomicU32 = AtomicU32::new(0);
/// The next click is to check something.
static CHECKING: AtomicBool = AtomicBool::new(false);
/// The button of that click is still down.
static KEPT: AtomicBool = AtomicBool::new(false);

fn process_of(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

fn hand_over(raw: Raw) {
    if let Some(o) = OUT.get() {
        let _ = o.lock().unwrap_or_else(|e| e.into_inner()).send(raw);
    }
}

unsafe extern "system" fn on_mouse(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    if code >= 0 && ON.load(Ordering::Relaxed) {
        let at = unsafe { (*(about.0 as *const MSLLHOOKSTRUCT)).pt };
        let own = || process_of(inspect::real(|| unsafe { GetAncestor(WindowFromPoint(at), GA_ROOT) })) == PROCESS.load(Ordering::Relaxed);
        match what.0 as u32 {
            WM_LBUTTONDOWN if CHECKING.load(Ordering::Relaxed) && own() => {
                CHECKING.store(false, Ordering::Relaxed);
                KEPT.store(true, Ordering::Relaxed);
                hand_over(Raw::Check { x: at.x, y: at.y });
                return LRESULT(1);
            }
            WM_LBUTTONUP if KEPT.swap(false, Ordering::Relaxed) => return LRESULT(1),
            m @ (WM_LBUTTONDOWN | WM_RBUTTONDOWN) if own() => {
                let (known, wait) = sync_channel(1);
                hand_over(Raw::Down { x: at.x, y: at.y, right: m == WM_RBUTTONDOWN, known });
                let _ = wait.recv_timeout(HOLD);
            }
            // Wherever it is let go.
            WM_LBUTTONUP | WM_RBUTTONUP => hand_over(Raw::Up { x: at.x, y: at.y }),
            _ => {}
        }
    }
    unsafe { CallNextHookEx(None, code, what, about) }
}

unsafe extern "system" fn on_key(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    if code >= 0 && ON.load(Ordering::Relaxed) && matches!(what.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) && process_of(unsafe { GetForegroundWindow() }) == PROCESS.load(Ordering::Relaxed) {
        let k = unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) };
        // Those that do nothing by themselves.
        if !matches!(k.vkCode, 0x10..=0x12 | 0x14 | 0x5b | 0x5c | 0x90 | 0x91 | 0xa0..=0xa5) {
            let (known, wait) = sync_channel(1);
            hand_over(Raw::Key { code: k.vkCode, scan: k.scanCode, known });
            let _ = wait.recv_timeout(HOLD);
        }
    }
    unsafe { CallNextHookEx(None, code, what, about) }
}

/// A control, and how it is known.
#[derive(Clone)]
pub struct Target {
    pub object: u32,
    pub kind: &'static str,
    /// As `at` gives it.
    pub about: Json,
}

/// What has to be asked to a program about what somebody does with it, whatever it is made with.
pub trait Eyes {
    /// The control at a point of the screen, in its real pixels, and that point inside it.
    fn at(&mut self, x: i32, y: i32) -> Option<(Target, (i64, i64))>;
    /// The one that has the keyboard.
    fn focused(&mut self) -> Option<Target>;
    fn text(&mut self, o: u32) -> Option<String>;
    /// Whether it hides what is typed.
    fn secret(&mut self, o: u32) -> bool;
    /// Whether its list is unfolded.
    fn unfolded(&mut self, o: u32) -> bool;
    fn checked(&mut self, o: u32) -> Option<bool>;
    /// The item chosen in a list, by its text or, when it has none, by its position.
    fn item(&mut self, o: u32) -> Option<Json>;
    /// The page of some tabs that is seen, by its text.
    fn page(&mut self, o: u32) -> Option<String>;
    /// Row and column of the cell chosen in a grid.
    fn cell(&mut self, o: u32) -> Option<(i64, i64)>;
    /// Lets the program finish with a click.
    fn calm(&mut self);
    /// One of its windows.
    fn window(&mut self, window: HWND) -> Option<Target>;
    /// What is worth checking of a control: a property and what it has now.
    fn worth(&mut self, target: &Target) -> Option<(&'static str, Json)>;
}

struct Press {
    target: Target,
    right: bool,
    at: (i32, i32),
    /// The same, in the control.
    inside: (i64, i64),
}

#[derive(Default)]
pub struct Recorder {
    steps: Vec<Json>,
    pressed: Option<Press>,
    /// The last click, to know when two are one double.
    last: Option<(Instant, (i32, i32), u32)>,
    /// Box in which something is being typed, and what it had.
    typing: Option<(Target, String)>,
    /// List that has been unfolded, and what it had.
    unfolded: Option<(Target, String)>,
    /// What could not be written down.
    missed: Option<String>,
}

impl Recorder {
    /// Begins, or goes on.
    pub fn begin(&mut self, pid: u32, out: impl FnOnce() -> Sender<Raw>) {
        PROCESS.store(pid, Ordering::Relaxed);
        if OUT.get().is_none() {
            let _ = OUT.set(Mutex::new(out()));
            let (send, placed) = sync_channel(1);
            std::thread::spawn(move || inspect::real(|| unsafe {
                let own = GetModuleHandleW(None).ok().map(|m| m.into());
                let hooks = [SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), own, 0), SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), own, 0)];
                let _ = send.send(hooks.iter().all(Result::is_ok));
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).as_bool() {}
                hooks.into_iter().flatten().for_each(|h| drop(UnhookWindowsHookEx(h)));
            }));
            if !placed.recv().unwrap_or(false) {
                self.missed = Some("nothing: Windows does not let the mouse and the keyboard be seen".into());
            }
        }
        ON.store(true, Ordering::Relaxed);
    }

    /// The next click says what has to be checked, or it does not any more.
    pub fn ask_check(&mut self, on: bool) {
        CHECKING.store(on, Ordering::Relaxed);
    }

    fn check(&mut self, eyes: &mut dyn Eyes, x: i32, y: i32) {
        self.settle(eyes);
        let Some((target, _)) = eyes.at(x, y) else {
            self.missed = Some("the check: there is no control there that is recognised".into());
            return;
        };
        if eyes.secret(target.object) {
            self.missed = Some("the check: it is a password".into());
            return;
        }
        match eyes.worth(&target) {
            Some((property, value)) => self.put("check-property", &[("Property", json!(property)), ("Value", value)], &target),
            None => self.missed = Some("the check: that control says nothing to be checked".into()),
        }
    }

    /// Stops taking note, for a while or for good.
    pub fn end(&mut self, eyes: &mut dyn Eyes) {
        ON.store(false, Ordering::Relaxed);
        CHECKING.store(false, Ordering::Relaxed);
        self.settle(eyes);
        self.pressed = None;
    }

    /// What there is since the last time.
    pub fn take(&mut self, eyes: &mut dyn Eyes) -> Json {
        self.unfolded_done(eyes, false);
        json!({ "steps": std::mem::take(&mut self.steps), "missed": self.missed.take() })
    }

    pub fn note(&mut self, eyes: &mut dyn Eyes, raw: Raw) {
        match raw {
            Raw::Check { x, y } => self.check(eyes, x, y),
            Raw::Down { x, y, right, known } => {
                self.down(eyes, x, y, right);
                let _ = known.try_send(());
            }
            Raw::Up { x, y } => {
                if let Some(p) = self.pressed.take() {
                    let (target, inside) = (p.target.clone(), p.inside);
                    if self.up(eyes, p, (x, y)).is_err() {
                        // It does not say what it has now, or it has gone with the click.
                        self.put("click", &[("ClientX", json!(inside.0)), ("ClientY", json!(inside.1))], &target);
                    }
                }
            }
            Raw::Key { code, scan, known } => {
                let _ = self.key(eyes, code, scan);
                let _ = known.try_send(());
            }
        }
    }

    fn put(&mut self, step: &str, args: &[(&str, Json)], target: &Target) {
        let args: Vec<Json> = args.iter().map(|(n, v)| json!([n, v])).collect();
        self.steps.push(json!({ "step": step, "args": args, "at": target.about }));
    }

    /// Before doing something else: what has been typed, and what has been chosen in a list.
    fn settle(&mut self, eyes: &mut dyn Eyes) {
        if let Some((target, before)) = self.typing.take() {
            let now = eyes.text(target.object);
            if now.as_ref().is_some_and(|n| *n != before) {
                let secret = eyes.secret(target.object);
                self.put("write", &[("Text", json!(if secret { String::new() } else { now.unwrap_or_default() }))], &target);
                if secret {
                    self.missed = Some("a password: type it in the step".into());
                }
            }
        }
        self.unfolded_done(eyes, true);
    }

    /// A list that was unfolded and is not any more: what was chosen in it.
    fn unfolded_done(&mut self, eyes: &mut dyn Eyes, anyway: bool) {
        if self.unfolded.as_ref().is_none_or(|(t, _)| !anyway && eyes.unfolded(t.object)) {
            return;
        }
        let Some((target, before)) = self.unfolded.take() else { return };
        match eyes.text(target.object) {
            Some(now) if now != before => self.put("choose", &[("Item", json!(now))], &target),
            _ => {}
        }
    }

    fn down(&mut self, eyes: &mut dyn Eyes, x: i32, y: i32, right: bool) {
        // The place of the mouse comes in real pixels, whatever the scale of the screen.
        let window = inspect::real(|| unsafe { WindowFromPoint(POINT { x, y }) });
        let class = app::window_class(window);
        if class == "#32768" {
            let Some(items) = inspect::real(|| menu_path(window, POINT { x, y })) else {
                self.missed = Some("a menu item: the menu did not answer in time".into());
                return;
            };
            let bar = inspect::real(|| from_bar(window));
            if let Some(((first, form), items)) = bar.zip(items.clone()) {
                match eyes.window(form) {
                    Some(t) => self.put("main-menu", &[("Item", json!(format!("{first}|{items}")))], &t),
                    None => self.missed = Some("a menu item: its window is not recognised".into()),
                }
                return;
            }
            // It is of the window from which it came out.
            if let Some((t, items)) = self.last_form().zip(items) {
                self.put("menu", &[("Item", json!(items))], &t);
            }
            return;
        }
        // The bar of a menu: what counts is what is chosen in it.
        if let Some(name) = inspect::real(|| bar_item(window, POINT { x, y })) {
            self.settle(eyes);
            if let Some((name, t)) = name.zip(eyes.window(window)) {
                self.put("main-menu", &[("Item", json!(name))], &t);
            }
            return;
        }
        // The list of one that is unfolded.
        if class == "ComboLBox" {
            return;
        }
        let found = eyes.at(x, y);
        // What is chosen in a list that is unfolded is known when it folds again.
        if found.as_ref().is_some_and(|f| f.0.kind == "unfolded") {
            return;
        }
        self.settle(eyes);
        let Some((target, inside)) = found else {
            let title = app::window_text(unsafe { GetAncestor(window, GA_ROOT) });
            self.missed = Some(format!("a click in the window '{title}', which is not of the program but of Windows"));
            return;
        };
        if let Some(path) = target.about["menu"].as_str() {
            // An entry that opens another one does nothing by itself.
            if !path.is_empty() {
                // One of JavaFX says by which member it is reached.
                self.put(if target.about["member"].is_string() { "main-menu" } else { "choose" }, &[("Item", json!(path))], &target);
            }
            return;
        }
        if target.kind == "combo" {
            self.unfolded = eyes.text(target.object).map(|t| (target.clone(), t));
        }
        self.pressed = Some(Press { target, right, at: (x, y), inside });
    }

    fn up(&mut self, eyes: &mut dyn Eyes, p: Press, at: (i32, i32)) -> Res<()> {
        let far = |a: (i32, i32), b: (i32, i32), n: i32| (a.0 - b.0).abs() > n || (a.1 - b.1).abs() > n;
        let (o, t) = (p.target.object, &p.target);
        let place = [("ClientX", json!(p.inside.0)), ("ClientY", json!(p.inside.1))];
        if p.right {
            self.put("right-click", &place, t);
            return Ok(());
        }
        let time = Duration::from_millis(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }.into());
        let double = self.last.is_some_and(|(when, where_, of)| of == o && when.elapsed() < time && !far(where_, p.at, 4));
        self.last = if double { None } else { Some((Instant::now(), p.at, o)) };
        if far(p.at, at, 6) && matches!(t.kind, "other" | "grid" | "form") {
            self.put("drag", &[place[0].clone(), place[1].clone(), ("toX", json!(at.0 - p.at.0)), ("toY", json!(at.1 - p.at.1))], t);
            return Ok(());
        }
        // The first of the two had already been written down.
        if double && self.steps.last().is_some_and(|s| ["click", "cell", "choose", "button"].contains(&s["step"].as_str().unwrap_or(""))) {
            self.steps.pop();
        }
        let gone = || Flow::Error("it is no longer there".into());
        if ["check", "list", "tabs", "grid"].contains(&t.kind) {
            eyes.calm();
        }
        match t.kind {
            // Two clicks apart are not the same: the program may only attend to the double one.
            "button" if !double => self.put("button", &[], t),
            "own button" if !double => self.put("click", &[], t),
            "check" => {
                let state = eyes.checked(o).ok_or_else(gone)?;
                self.put("check-box", &[("State", json!(i64::from(state)))], t);
            }
            // When it folds again, it is known what was chosen.
            "combo" => {}
            "edit" if !double => self.put("click", &place, t),
            "list" => match eyes.item(o) {
                Some(_) if double => self.put("double-click", &place, t),
                Some(item) => self.put("choose", &[("Item", json!(item))], t),
                None => self.put("click", &place, t),
            },
            "tabs" => match eyes.page(o) {
                Some(name) => self.put("tab", &[("Item", json!(name.replace('&', "")))], t),
                None => self.put("click", &place, t),
            },
            "grid" => {
                let (row, column) = eyes.cell(o).ok_or_else(gone)?;
                self.put(if double { "double-cell" } else { "cell" }, &[("Row", json!(row)), ("Column", json!(column))], t);
            }
            _ => self.put(if double { "double-click" } else { "click" }, &place, t),
        }
        Ok(())
    }

    fn key(&mut self, eyes: &mut dyn Eyes, code: u32, scan: u32) -> Res<()> {
        let held = |k: i32| unsafe { GetAsyncKeyState(k) } < 0;
        let (shift, ctrl, alt) = (held(0x10), held(0x11), held(0x12));
        let Some(target) = eyes.focused() else { return Ok(()) };
        let name = key_name(code);
        let writes = !alt && matches!(name, None | Some("BS" | "Del" | "Left" | "Right" | "Home" | "End" | "Ins")) || ctrl && alt;
        if writes && matches!(target.kind, "edit" | "combo") {
            if self.typing.as_ref().is_none_or(|(t, _)| t.object != target.object) {
                self.settle(eyes);
                self.typing = eyes.text(target.object).map(|t| (target, t));
            }
            return Ok(());
        }
        self.settle(eyes);
        let mut said = String::new();
        for (on, sign) in [(ctrl, '^'), (alt, '~'), (shift && name.is_some(), '!')] {
            if on {
                said.push(sign);
            }
        }
        match (name, char::from_u32(code)) {
            (Some(n), _) => said += &format!("[{n}]"),
            (None, Some(c)) if ctrl || alt => said.push(c.to_ascii_lowercase()),
            _ => said += &typed(code, scan, shift),
        }
        // Those that follow others in the same place go with them.
        if let Some(last) = self.steps.last_mut().filter(|s| s["step"] == "keys" && s["at"]["object"] == target.about["object"]) {
            let before = last["args"][0][1].as_str().unwrap_or("").to_string();
            last["args"][0][1] = json!(before + &said);
        } else if !said.is_empty() {
            self.put("keys", &[("Keys", json!(said))], &target);
        }
        Ok(())
    }

    /// The window in which something was done last.
    fn last_form(&self) -> Option<Target> {
        let mut about = self.steps.last()?["at"].clone();
        about["chain"].as_array_mut()?.truncate(1);
        about["windowed"] = json!(true);
        about["twin"] = json!(false);
        Some(Target { object: 0, kind: "form", about })
    }
}

/// A program of Delphi, that is asked from inside. The dialogs of Windows that it opens are not of Delphi: they are seen as those of any
/// other program, and their controls have the numbers below `OUTSIDE`, where no object can be.
pub struct Delphi<'a> {
    rt: &'a Runtime,
    dialogs: Option<crate::uia::Seen>,
}

const OUTSIDE: u32 = 0x10000;

impl<'a> Delphi<'a> {
    pub fn new(rt: &'a Runtime) -> Delphi<'a> {
        Delphi { rt, dialogs: None }
    }

    pub fn runtime(&self) -> &'a Runtime {
        self.rt
    }

    fn dialogs(&mut self) -> Option<&mut crate::uia::Seen> {
        let pid = self.rt.agent.borrow().as_ref()?.pid;
        if self.dialogs.is_none() {
            self.dialogs = crate::uia::Seen::new(pid).ok();
        }
        self.dialogs.as_mut()
    }

    /// Those that see a control, when it is of a dialog.
    fn dialog(&mut self, o: u32) -> Option<&mut crate::uia::Seen> {
        if o < OUTSIDE { self.dialogs.as_mut() } else { None }
    }
}

/// Whether a window is a dialog of Windows, or it is in one.
fn in_dialog(window: HWND) -> bool {
    app::window_class(unsafe { GetAncestor(window, GA_ROOT) }) == "#32770"
}

impl Delphi<'_> {
    fn number(&self, o: u32, name: &str) -> Option<i64> {
        app::get_value(self.rt, o, name).and_then(|v| v.to_int()).ok()
    }
}

impl Eyes for Delphi<'_> {
    fn at(&mut self, x: i32, y: i32) -> Option<(Target, (i64, i64))> {
        if in_dialog(inspect::real(|| unsafe { WindowFromPoint(POINT { x, y }) })) {
            return self.dialogs()?.at(x, y);
        }
        let about = inspect::at(self.rt, x, y).ok().filter(Json::is_object)?;
        let object = about["object"].as_u64()? as u32;
        Some((Target { object, kind: app::sort_of(self.rt, object), about }, inspect::inside(self.rt, object, x, y).unwrap_or((-1, -1))))
    }
    fn focused(&mut self) -> Option<Target> {
        if in_dialog(unsafe { GetForegroundWindow() }) {
            return self.dialogs()?.focused();
        }
        focused(self.rt)
    }
    fn text(&mut self, o: u32) -> Option<String> {
        if let Some(d) = self.dialog(o) {
            return d.text(o);
        }
        app::get_text(self.rt, o, "Text")
    }
    fn secret(&mut self, o: u32) -> bool {
        if let Some(d) = self.dialog(o) {
            return d.secret(o);
        }
        app::get_text(self.rt, o, "PasswordChar").is_some_and(|c| !c.is_empty() && c != "\0" && c != "0")
    }
    fn unfolded(&mut self, o: u32) -> bool {
        if let Some(d) = self.dialog(o) {
            return d.unfolded(o);
        }
        app::get_text(self.rt, o, "DroppedDown").is_some_and(|t| t == "True")
    }
    fn checked(&mut self, o: u32) -> Option<bool> {
        if let Some(d) = self.dialog(o) {
            return d.checked(o);
        }
        app::get_value(self.rt, o, "Checked").and_then(|v| v.truthy()).ok()
    }
    fn item(&mut self, o: u32) -> Option<Json> {
        if let Some(d) = self.dialog(o) {
            return d.item(o);
        }
        self.number(o, "ItemIndex").filter(|i| *i >= 0)?;
        let i = app::get_value(self.rt, o, "ItemIndex").ok()?;
        let item = app::get_with(self.rt, o, "Items", &[]).ok().and_then(app::native).and_then(|l| app::get_with(self.rt, l, "Strings", std::slice::from_ref(&i)).ok());
        Some(json!(item.map_or(i.text(), |v| v.text())))
    }
    fn page(&mut self, o: u32) -> Option<String> {
        if let Some(d) = self.dialog(o) {
            return d.page(o);
        }
        app::get_value(self.rt, o, "ActivePage").ok().and_then(app::native).and_then(|p| app::get_text(self.rt, p, "Caption"))
    }
    fn cell(&mut self, o: u32) -> Option<(i64, i64)> {
        if let Some(d) = self.dialog(o) {
            return d.cell(o);
        }
        Some((self.number(o, "Row")? - self.number(o, "FixedRows")?, self.number(o, "Col")? - self.number(o, "FixedCols")?))
    }
    fn calm(&mut self) {
        app::calm(self.rt, Duration::from_millis(800));
    }
    fn window(&mut self, window: HWND) -> Option<Target> {
        let object = match app::ask(self.rt, vec![Val::Str("control".into()), Val::Int(window.0 as isize as i64)]).ok()? {
            Val::Obj(o) => o,
            _ => return self.dialogs()?.window(window),
        };
        let chain = vec![inspect::named(self.rt, object).ok()?];
        Some(Target { object, kind: "form", about: json!({ "object": object, "area": null, "chain": chain, "twin": false, "windowed": true }) })
    }
    fn worth(&mut self, t: &Target) -> Option<(&'static str, Json)> {
        let o = t.object;
        if let Some(d) = self.dialog(o) {
            return d.worth(t);
        }
        match t.kind {
            "edit" | "combo" => return self.text(o).map(|v| ("wText", json!(v))),
            "check" => return self.checked(o).map(|v| ("wState", json!(i64::from(v)))),
            "list" => return self.number(o, "ItemIndex").map(|v| ("wSelectedItem", json!(v))),
            "grid" => return self.number(o, "RowCount").zip(self.number(o, "FixedRows")).map(|(n, f)| ("wRowCount", json!(n - f))),
            _ => {}
        }
        // A picture or a line have no text: that they are seen.
        Some(app::get_text(self.rt, o, "Caption").filter(|c| !c.is_empty()).map_or(("VisibleOnScreen", json!(true)), |c| ("Caption", json!(c))))
    }
}

/// The control that has the focus.
fn focused(rt: &Runtime) -> Option<Target> {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(GetForegroundWindow(), None), &mut info) }.ok()?;
    let mut window = info.hwndFocus;
    // The box inside a list is a window without a control.
    let object = loop {
        if window.is_invalid() {
            return None;
        }
        match app::ask(rt, vec![Val::Str("control".into()), Val::Int(window.0 as isize as i64)]).ok()? {
            Val::Obj(o) => break o,
            _ => window = unsafe { GetParent(window) }.unwrap_or_default(),
        }
    };
    let mut chain = Vec::new();
    let mut at = Some(object);
    while let Some(o) = at {
        chain.insert(0, inspect::named(rt, o).ok()?);
        at = app::get_value(rt, o, "Parent").ok().and_then(app::native);
    }
    Some(Target { object, kind: app::sort_of(rt, object), about: json!({ "object": object, "area": null, "chain": chain, "twin": false, "windowed": true }) })
}

fn key_name(code: u32) -> Option<&'static str> {
    const F: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];
    Some(match code {
        0x08 => "BS",
        0x09 => "Tab",
        0x0d => "Enter",
        0x1b => "Esc",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2d => "Ins",
        0x2e => "Del",
        0x70..=0x7b => F[(code - 0x70) as usize],
        _ => return None,
    })
}

/// What a key writes, with the keyboard of the program.
fn typed(code: u32, scan: u32, shift: bool) -> String {
    let mut state = [0u8; 256];
    if shift {
        state[0x10] = 0x80;
    }
    state[0x14] = (unsafe { GetKeyState(0x14) } & 1) as u8;
    let mut out = [0u16; 8];
    let layout = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
    // 4: without changing what comes after an accent.
    let n = unsafe { ToUnicodeEx(code, scan, &state, &mut out, 4, Some(layout)) };
    String::from_utf16_lossy(&out[..n.clamp(0, 8) as usize]).chars().filter(|c| !c.is_control()).collect()
}

/// A point of the screen as a window sees it: a menu that is unfolded in a program that knows nothing of scales is in its own measures. The
/// bar is not: Windows gives it in those of who asks.
fn seen_by(window: HWND, mut at: POINT) -> POINT {
    let _ = unsafe { windows::Win32::UI::HiDpi::PhysicalToLogicalPointForPerMonitorDPI(Some(window), &mut at) };
    at
}

/// Text of an entry of a menu, without what marks its key.
fn entry(m: HMENU, i: u32) -> String {
    let mut text = [0u16; 200];
    let n = unsafe { GetMenuStringW(m, i, Some(&mut text), MF_BYPOSITION) }.max(0) as usize;
    let text = String::from_utf16_lossy(&text[..n]).split('\t').next().unwrap_or("").replace('&', "");
    if text.is_empty() { format!("[{i}]") } else { text }
}

/// Whether a point is in the bar of the menu of a window: the text of its entry there when it does not open anything.
fn bar_item(window: HWND, at: POINT) -> Option<Option<String>> {
    let bar = unsafe { GetMenu(window) };
    let i = if bar.is_invalid() { -1 } else { unsafe { MenuItemFromPoint(Some(window), bar, at) } };
    (i >= 0).then(|| unsafe { GetSubMenu(bar, i) }.is_invalid().then(|| entry(bar, i as u32)))
}

/// The entry of the bar of a window from which the open menu has come out, with that window. Nothing when it is another kind of menu.
fn from_bar(clicked: HWND) -> Option<(String, HWND)> {
    let pid = process_of(clicked);
    let mut form = HWND::default();
    while let Ok(w) = unsafe { FindWindowExW(None, Some(form).filter(|h| !h.is_invalid()), None, None) } {
        form = w;
        if process_of(w) != pid || !unsafe { IsWindowVisible(w) }.as_bool() {
            continue;
        }
        let bar = unsafe { GetMenu(w) };
        // The one that is open is marked.
        let open = |i: &i32| !unsafe { GetSubMenu(bar, *i) }.is_invalid() && unsafe { GetMenuState(bar, *i as u32, MF_BYPOSITION) } & MF_HILITE.0 != 0;
        if let Some(i) = (0..if bar.is_invalid() { 0 } else { unsafe { GetMenuItemCount(Some(bar)) } }).find(open) {
            return Some((entry(bar, i as u32), w));
        }
    }
    None
}

/// `Main|Sub|Item`: what has been clicked in a menu, with what was open before it; nothing inside, when that does nothing by itself. `None`: the menu does not answer.
pub fn menu_path(clicked: HWND, at: POINT) -> Option<Option<String>> {
    let menu = |w: HWND| {
        let mut out = 0usize;
        let done = unsafe { SendMessageTimeoutW(w, 0x01e1, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut out)) };
        (done.0 != 0 && out != 0).then_some(HMENU(out as *mut _))
    };
    let own = menu(clicked)?;
    let i = unsafe { MenuItemFromPoint(None, own, seen_by(clicked, at)) };
    // One that only opens another, or a line.
    if i < 0 || !unsafe { GetSubMenu(own, i) }.is_invalid() || unsafe { GetMenuState(own, i as u32, MF_BYPOSITION) } & (MF_SEPARATOR.0 | MF_GRAYED.0) != 0 {
        return Some(None);
    }
    // The last one that came out is the first.
    let mut all = Vec::new();
    let mut w = unsafe { FindWindowExW(None, None, windows::core::w!("#32768"), None) }.unwrap_or_default();
    while !w.is_invalid() {
        if unsafe { IsWindowVisible(w) }.as_bool() && process_of(w) == process_of(clicked) {
            all.push(w);
        }
        w = unsafe { FindWindowExW(None, Some(w), windows::core::w!("#32768"), None) }.unwrap_or_default();
    }
    let mut path: Vec<String> = all.iter().rev().take_while(|w| **w != clicked).filter_map(|w| {
        let m = menu(*w)?;
        (0..unsafe { GetMenuItemCount(Some(m)) }.max(0) as u32).find(|i| unsafe { GetMenuState(m, *i, MF_BYPOSITION) } & MF_HILITE.0 != 0).map(|i| entry(m, i))
    }).collect();
    path.push(entry(own, i as u32));
    Some(Some(path.join("|")))
}
