//! The program as seen by the tests: mapped objects, their TestComplete members (`wText`, `ClickItem`...)
//! and the own members of each control. What depends on Windows is in `win.rs`; what depends on how the
//! program is made, in `vcl.rs` (Delphi). Another kind of program needs its own file like that one, another
//! `Place` and, if it is not enough with what Windows tells, its own agent.

use crate::pictures::Taken;
use crate::absent::lost;
use crate::agent::{Agent, Trouble, Val};
use crate::host::matches_pattern;
use crate::process;
use crate::project::Playback;
use crate::settings::expanded;
use openguitest_formats::names::{MapNode, TYPES};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::EM_SETMODIFY;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

pub mod fx;
pub mod fx_look;
pub mod hand;
pub mod heal;
mod looking;
pub mod seen;
mod wpf;
mod given;
mod vcl;
mod win;

#[cfg(test)]
pub use vcl::menu_text;
pub use win::loose_windows;
pub use vcl::{MEMBERS, control_rows, whole_control};
use vcl::*;
use win::*;
#[cfg(test)]
pub use win::first_window;
pub use win::{window_class, window_text};
#[cfg(test)]
pub use win::menu_on_screen;

const POLL: Duration = Duration::from_millis(100);
/// How long the program may be busy. Apart from the auto-wait, which the scripts change to look for windows
/// that may not appear.
const BUSY: Duration = Duration::from_secs(45);
/// How long an answer is waited for when it does nothing: a user, and TestComplete, also wait for a
/// window that does not respond. While it works, as when it reads a large file, there is no limit but
/// the one of the test.
const ANSWER: Duration = Duration::from_secs(120);
/// From here on, a wait is worth writing down.
const SLOW: Duration = Duration::from_secs(20);
/// How long the program may be idle without any button to press.
const UNUSABLE: Duration = Duration::from_secs(15);

pub fn trouble(t: Trouble) -> Flow {
    Flow::Error(match t {
        Trouble::Gone => "the application is not running".into(),
        Trouble::Busy(m) | Trouble::Failed(m) => m,
    })
}

/// One request; while the program is busy it is repeated.
pub fn ask(rt: &Runtime, request: Vec<Val>) -> Res<Val> {
    patiently(rt, |a| a.ask(request.clone()))
}

fn patiently(rt: &Runtime, mut what: impl FnMut(&mut Agent) -> Result<Val, Trouble>) -> Res<Val> {
    let begun = Instant::now();
    let worked = || rt.agent.borrow().as_ref().map(Agent::worked).unwrap_or_default();
    // Last time it was seen working, and what it had worked then.
    let (mut seen, mut before) = (begun, None);
    loop {
        let r = match rt.agent.borrow_mut().as_mut() {
            Some(a) => what(a),
            None => Err(Trouble::Gone),
        };
        match r {
            Err(Trouble::Busy(_)) if seen.elapsed() < rt.config.patient(ANSWER) && !rt.log.late() => {
                std::thread::sleep(POLL);
                let now = worked();
                // Looked at every ten seconds: a program that does nothing also uses a little.
                match before {
                    Some((when, _)) if Instant::elapsed(&when) < SLOW / 2 => {}
                    Some((_, b)) if now < b + SLOW / 20 => before = Some((Instant::now(), now)),
                    _ => (seen, before) = (Instant::now(), Some((Instant::now(), now))),
                }
            }
            r => {
                if begun.elapsed() > SLOW {
                    rt.log.add(Level::Message, format!("the application did not answer for {} s", begun.elapsed().as_secs()), "");
                }
                return r.map_err(trouble);
            }
        }
    }
}

fn s(t: &str) -> Val {
    Val::Str(t.into())
}

fn to_val(v: &Value) -> Val {
    match v {
        Value::Empty | Value::Null => Val::Nil,
        Value::Bool(b) => Val::Bool(*b),
        Value::Int(i) => Val::Int(*i),
        Value::Float(f) => Val::Float(*f),
        Value::Date(d) => Val::Date(*d),
        Value::Obj(o) => match o.as_any().downcast_ref::<Native>() {
            Some(n) => Val::Obj(n.0),
            None => Val::Str(v.text()),
        },
        other => Val::Str(other.text()),
    }
}

pub fn to_value(v: Val) -> Value {
    match v {
        Val::Nil => Value::Empty,
        Val::Int(i) => Value::Int(i),
        Val::Float(f) => Value::Float(f),
        Val::Bool(b) => Value::Bool(b),
        Val::Date(d) => Value::Date(d),
        Val::Str(s) => Value::str(s),
        Val::Obj(o) => Value::obj(Native(o)),
        Val::List(l) => Value::List(Rc::new(l.into_iter().map(to_value).collect())),
    }
}

/// Where an object is at this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Delphi(u32),
    /// Plain window: system dialogs, inner editors of combo boxes.
    Window(isize),
    /// Control of a program that is not of Delphi, by its number in `seen`.
    Seen(u32),
    /// Object of a program with JavaFX, Swing, AWT or SWT, by its number in its agent.
    Java(u32),
}

/// What the mouse and the keyboard need to know about a control.
struct Spot {
    window: HWND,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    visible: bool,
    enabled: bool,
}

fn describe(rt: &Runtime, p: Place) -> Res<Spot> {
    match p {
        Place::Delphi(o) => {
            let d = ask(rt, vec![s("describe"), Val::Obj(o)])?;
            let d = d.list();
            let int = |i: usize| d.get(i).map_or(0, Val::int);
            Ok(Spot {
                window: hwnd(int(2) as isize), x: int(4) as i32, y: int(5) as i32, width: int(6) as i32, height: int(7) as i32,
                visible: int(8) != 0, enabled: int(9) != 0,
            })
        }
        Place::Window(h) => unsafe {
            let (h, mut r) = (hwnd(h), Default::default());
            let _ = GetWindowRect(h, &mut r);
            Ok(Spot {
                window: h, x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top,
                visible: IsWindowVisible(h).as_bool(), enabled: windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(h).as_bool(),
            })
        },
        Place::Seen(n) => seen::describe(rt, n),
        Place::Java(n) => fx::describe(rt, n),
    }
}

impl Spot {
    /// Seen by the user: shown, and not completely under another control of its form. Other
    /// programs on top do not count, so the computer can be used during a run.
    fn on_screen(&self) -> bool {
        self.visible && self.width > 0 && self.height > 0 && !self.window.is_invalid() && {
            let (w, h) = (self.width, self.height);
            [(w / 2, h / 2), (3, 3), (w - 4, 3), (3, h - 4), (w - 4, h - 4)].iter().any(|(x, y)| self.hit(self.x + x, self.y + y))
        }
    }

    fn hit(&self, x: i32, y: i32) -> bool {
        unsafe {
            let mut at = GetAncestor(self.window, GA_ROOT);
            loop {
                let mut p = POINT { x, y };
                let _ = ScreenToClient(at, &mut p);
                let next = ChildWindowFromPointEx(at, p, CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT);
                if next.is_invalid() || next == at {
                    break;
                }
                at = next;
            }
            at == self.window || IsChild(self.window, at).as_bool()
        }
    }
}

fn exists(rt: &Runtime, p: Place) -> bool {
    match p {
        Place::Delphi(o) => ask(rt, vec![s("describe"), Val::Obj(o)]).is_ok(),
        Place::Window(h) => unsafe { IsWindow(Some(hwnd(h))).as_bool() },
        Place::Seen(n) => seen::exists(rt, n),
        Place::Java(n) => fx::exists(rt, n),
    }
}

fn get(rt: &Runtime, o: u32, name: &str, args: &[Value]) -> Res<Value> {
    ask(rt, vec![s("get"), Val::Obj(o), s(name), Val::List(args.iter().map(to_val).collect())]).map(to_value)
}

fn later(rt: &Runtime, o: u32, name: &str, args: &[Value]) -> Res<()> {
    ask(rt, vec![s("later"), Val::Obj(o), s(name), Val::List(args.iter().map(to_val).collect())])?;
    settle(rt);
    Ok(())
}

/// The same, for who will ask later how it ended.
fn begin(rt: &Runtime, request: Vec<Val>) -> Res<()> {
    let number = ask(rt, vec![s("begin"), Val::List(request)])?;
    crate::apart::begun(rt, crate::apart::Inside::Delphi(pid(rt)), &number);
    Ok(())
}

fn pid(rt: &Runtime) -> u32 {
    rt.agent.borrow().as_ref().map_or(0, |a| a.pid)
}

/// Property of an object, for who looks at it from outside of a test.
pub fn get_value(rt: &Runtime, o: u32, name: &str) -> Res<Value> {
    get(rt, o, name, &[])
}

pub fn get_with(rt: &Runtime, o: u32, name: &str, args: &[Value]) -> Res<Value> {
    get(rt, o, name, args)
}

pub fn get_text(rt: &Runtime, o: u32, name: &str) -> Option<String> {
    get(rt, o, name, &[]).ok().map(|v| v.text())
}

/// Waits until the program is idle, but not for long.
pub fn calm(rt: &Runtime, most: Duration) {
    let limit = Instant::now() + most;
    std::thread::sleep(Duration::from_millis(30));
    while Instant::now() < limit && !matches!(ask(rt, vec![s("idle")]), Ok(Val::Bool(true)) | Err(_)) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// How a control is used.
pub fn sort_of(rt: &Runtime, o: u32) -> &'static str {
    let is = |class: &str| ask(rt, vec![s("inherits"), Val::Obj(o), s(class)]).is_ok_and(|v| v == Val::Bool(true));
    const SORTS: [(&str, &str); 8] = [
        ("TCustomCheckBox", "check"), ("TButtonControl", "button"), ("TCustomCombo", "combo"), ("TCustomEdit", "edit"), ("TCustomListBox", "list"), ("TCustomTabControl", "tabs"),
        ("TCustomGrid", "grid"), ("TCustomForm", "form"),
    ];
    SORTS.iter().find(|(class, _)| is(class)).map_or("other", |x| x.1)
}

/// Kinds of control that are used in their own way, whatever the program is made with.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Control,
    /// Control with a window of its own, that can have the focus.
    Window,
    Form,
    Button,
    Edit,
    /// Any with a list that unfolds, and the usual one.
    Combo,
    ComboBox,
    /// Any with items, and the usual one.
    List,
    ListBox,
    Grid,
    Menu,
    MenuItem,
}

fn is(rt: &Runtime, p: Place, kinds: &[Kind]) -> bool {
    if let Place::Seen(n) = p {
        return kinds.iter().any(|k| seen::is(rt, n, *k));
    }
    if let Place::Java(n) = p {
        return kinds.iter().any(|k| fx::is(rt, n, *k));
    }
    let Place::Delphi(o) = p else { return false };
    kinds.iter().any(|k| ask(rt, vec![s("inherits"), Val::Obj(o), s(vcl::class(*k))]).is_ok_and(|v| v == Val::Bool(true)))
}

/// Lets the program finish what it was asked: waits until it is idle, twice in a row because an event
/// can post more messages. After some time it goes on anyway.
///
/// With no window that can be used it is not idle either: that is how it works in another thread, as
/// when it charges a card. For less time, in case there is one without buttons.
fn settle(rt: &Runtime) {
    rt.unsettled.set(false);
    if fx::inside(rt) {
        return fx::quiet(rt);
    }
    if foreign(rt) {
        return seen::quiet(rt);
    }
    let limit = Instant::now() + rt.config.patient(BUSY);
    // In a slow computer the steps of an operation are further apart.
    let enough = (3.0 * rt.config.settings.patience.max(1.0)).ceil() as u32;
    let (mut quiet, mut unusable) = (0, None);
    while quiet < enough && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(25));
        match ask(rt, vec![s("idle")]) {
            Ok(Val::Bool(true)) if usable(rt) => {
                quiet += 1;
                unusable = None;
            }
            Ok(Val::Bool(true)) if unusable.get_or_insert_with(Instant::now).elapsed() > rt.config.patient(UNUSABLE) => quiet += 1,
            Ok(_) => quiet = 0,
            Err(_) => return,
        }
    }
    if quiet < enough {
        let calls = ask(rt, vec![s("calls")]).map(|v| v.list().iter().map(|c| c.str().to_string()).collect::<Vec<_>>().join(" ← ")).unwrap_or_default();
        rt.log.add(Level::Message, format!("the application is still busy after {} s: {calls}", rt.config.patient(BUSY).as_secs()), "");
    }
}

/// Whether the program is not of Delphi: only what Windows tells is known of it.
fn foreign(rt: &Runtime) -> bool {
    rt.agent.borrow().as_ref().is_some_and(|a| a.foreign && a.alive())
}

/// Last button that notified a click, and how many there have been. -1: it cannot be known.
fn clicks(rt: &Runtime) -> (i64, i64) {
    match ask(rt, vec![s("clicks")]) {
        Ok(v) => (v.list().first().map_or(0, Val::int), v.list().get(1).map_or(0, Val::int)),
        Err(_) => (0, -1),
    }
}

/// Waits for the step before, if nobody did.
pub fn finish(rt: &Runtime) {
    // What is asked of a program that is still opening would be that there is nothing in it.
    if rt.opening.take() && foreign(rt) {
        let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
        while windows_of(rt, None).is_empty() && foreign(rt) && Instant::now() < limit {
            pause();
        }
        rt.unsettled.set(true);
    }
    if rt.unsettled.get() {
        settle(rt);
        // It is only said: pressing it again would hide that the program lost a click.
        if rt.pressed.take().is_some_and(|before| clicks(rt).1 == before) {
            rt.log.add(Level::Warning, "the button did not say that it was pressed", "");
        }
    }
}

/// Whether some window of the program can be used: enabled, and with a button that can be pressed. A clock
/// or a "please wait" have none, and come between two steps of the same operation. Without any
/// window, there is nothing to wait for.
fn usable(rt: &Runtime) -> bool {
    let all = windows_of(rt, None);
    all.is_empty() || all.iter().any(|h| {
        unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(*h) }.as_bool()
            // Dialogs and menus of Windows always can.
            && (window_class(*h).starts_with('#') || ask(rt, vec![s("pressable"), Val::Int(h.0 as i64), s(vcl::class(Kind::Button))]).is_ok_and(|v| v == Val::Bool(true)))
    })
}

/// After a click in a dialog of Windows: only until it is closed. What the program does next is waited for
/// by the next step, unless it is a wait: a test can ask for something that is about to end, as
/// TestComplete does not wait after a click either.
fn leave_dialog(rt: &Runtime, window: HWND) {
    let dialog = unsafe { GetAncestor(window, GA_ROOT) };
    let limit = Instant::now() + Duration::from_secs(1);
    while Instant::now() < limit && unsafe { IsWindowVisible(dialog) }.as_bool() {
        std::thread::sleep(Duration::from_millis(10));
    }
    rt.unsettled.set(true);
}

const LEFT: [u32; 3] = [WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK];
const RIGHT: [u32; 3] = [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_RBUTTONDBLCLK];

/// Clicks through messages: the real mouse stays free, so the computer can be used meanwhile.
///
/// First the focus and then the button. A click moves the focus, and the program validates the control
/// that loses it; done apart, the click arrives when that has finished.
fn click(rt: &Runtime, p: Place, at: Option<(i32, i32)>, button: [u32; 3], double: bool, shift: i64) -> Res<()> {
    if let Place::Seen(n) = p {
        return seen::click(rt, n, at, button, double, shift);
    }
    if let Place::Java(n) = p {
        return fx::click(rt, n, at, button, double, shift);
    }
    close_menu(rt);
    let form = is(rt, p, &[Kind::Form]);
    if let Err(e) = if form { usual_ready(rt, p) } else { ready(rt, p) } {
        // Windows discards a click on a window that waits for another one, and TestComplete goes on.
        // Only for the window itself: a control that cannot be clicked is an error.
        let blocked = describe(rt, p).is_ok_and(|s| s.on_screen() && !s.enabled);
        if blocked && form {
            rt.log.add(Level::Message, "click without effect: the window is waiting for another one that is open", "");
            return Ok(());
        }
        return Err(e);
    }
    if describe(rt, p).is_ok_and(|s| on_border(rt, &s, at)) {
        return Ok(());
    }
    // With the real mouse, the click itself moves it. A grid also takes it by itself when it is pressed, and it has to be so: the control that
    // is left may open a window, and by then the whole click has to be waiting, as when somebody makes it.
    if !hand::real(rt) && is(rt, p, &[Kind::Button, Kind::Edit, Kind::Combo, Kind::List]) {
        // A control that cannot take the focus is clicked all the same.
        let _ = focus(rt, p);
    }
    let spot = ready(rt, p)?;
    overlapped(rt, &spot, at)?;
    let checked = button == LEFT && !double && is(rt, p, &[Kind::Button]);
    let before = if checked { clicks(rt).1 } else { -1 };
    press(rt, &spot, at, button, double, shift)?;
    if let Place::Window(h) = p {
        leave_dialog(rt, hwnd(h));
        return Ok(());
    }
    // Nobody waits after a click, and the next step may look for something that lasts very little: what comes
    // then waits, unless it is itself a wait.
    rt.unsettled.set(true);
    rt.pressed.set((checked && before >= 0).then_some(before));
    Ok(())
}

/// Whether that point is the border of the control, where the mouse does nothing: neither the focus nor
/// the caret move. It is Windows who tells.
fn on_border(rt: &Runtime, spot: &Spot, at: Option<(i32, i32)>) -> bool {
    let Some((x, y)) = at else { return false };
    let place = ((spot.y + y) as u16 as isize) << 16 | (spot.x + x) as u16 as isize;
    let border = send(spot.window, WM_NCHITTEST, 0, place) == HTBORDER as usize;
    if border {
        rt.log.add(Level::Message, "click without effect: it is on the edge of the control", "");
    }
    border
}

fn press(rt: &Runtime, spot: &Spot, at: Option<(i32, i32)>, button: [u32; 3], double: bool, shift: i64) -> Res<()> {
    let (x, y) = at.unwrap_or((spot.width / 2, spot.height / 2));
    if hand::real(rt) {
        return hand::click(rt, spot.window, (spot.x + x, spot.y + y), button, double, shift);
    }
    let mut to = POINT { x: spot.x + x, y: spot.y + y };
    let _ = unsafe { ScreenToClient(spot.window, &mut to) };
    let l = ((to.y as u16 as isize) << 16) | to.x as u16 as isize;
    let held = usize::from(button == LEFT) | usize::from(button == RIGHT) << 1;
    let keys = if shift & 0x2000 != 0 { 4 } else { 0 } | if shift & 0x4000 != 0 { 8 } else { 0 };
    post(spot.window, WM_MOUSEMOVE, keys, l);
    post(spot.window, button[0], held | keys, l);
    post(spot.window, button[1], keys, l);
    if double {
        post(spot.window, button[2], held | keys, l);
        post(spot.window, button[1], keys, l);
    }
    Ok(())
}

/// Why an object that is said not to exist may be there: what looks at the program has failed.
fn not_seen(rt: &Runtime) -> String {
    seen::refused(rt).map_or(String::new(), |why| format!(": it could not be looked for, because {why}"))
}

/// The same, when it is only asked whether it is there: the answer is that it is not, and it may not be true. Once for each object and reason.
fn doubted(rt: &Runtime, name: &str) {
    if let Some(why) = seen::refused(rt) && rt.told.borrow_mut().insert(format!("{name}: {why}")) {
        rt.log.add(Level::Warning, format!("{name} is taken as not there, but it could not be looked for: {why}"), "");
    }
}

/// What is said of a control that was found and is not in its program any more, before anything is done with it.
const GONE: &str = "the control is no longer there";

/// What an attempt has given, or nothing when it has to be made again: that is not that there is nothing. That the program does not answer is not an answer while there is time to ask again: what reads its controls fails now and then for a moment.
pub fn attempt<T>(done: Res<T>, limit: Instant) -> Res<Option<T>> {
    match done {
        Err(Flow::Error(why)) if why.contains(seen::NO_ANSWER) && Instant::now() < limit => Ok(None),
        done => done.map(Some),
    }
}

/// Pause between two looks at the program.
pub fn pause() {
    std::thread::sleep(POLL);
}

/// Whether the program that was being used has ended. When there has not been one yet, it may still come.
fn gone(rt: &Runtime) -> bool {
    rt.agent.borrow().as_ref().is_some_and(|a| !a.alive())
}

/// Gets to a program that is open, whoever opened it: from now on it is the one that is used. Whether there is one.
/// `own` is a process in particular, when several are called alike. Without it, it is the first one, or the one that is being used if nobody has asked for another.
fn reach(rt: &Runtime, name: &str, own: Option<u32>) -> Res<bool> {
    let name = process::name_of(name);
    let now = rt.agent.borrow().as_ref().filter(|a| a.name.eq_ignore_ascii_case(name) && a.alive()).map(|a| (a.pid, a.picked));
    let Some(pid) = own.or_else(|| now.filter(|n| !n.1).map(|n| n.0)).or_else(|| process::find(name)) else { return Ok(false) };
    if now.is_none_or(|n| n.0 != pid) {
        change_program(rt, pid, own.is_some() && process::find(name) != own)?;
    }
    Ok(true)
}

fn change_program(rt: &Runtime, pid: u32, picked: bool) -> Res<()> {
    if !gone(rt) {
        finish(rt);
    }
    let mut agent = Agent::attach(pid).map_err(Flow::Error)?;
    agent.picked = picked;
    use_program(rt, agent);
    Ok(())
}

/// The same with a program of Java that is seen from the inside. Several may be called alike, as every one that is opened with `java.exe`: it is the one with those windows.
fn reach_java(rt: &Runtime, name: &str, own: Option<u32>) -> Res<bool> {
    let name = process::name_of(name);
    let now = rt.agent.borrow().as_ref().filter(|a| a.name.eq_ignore_ascii_case(name) && a.alive()).map(|a| (a.pid, a.java.is_some() && !a.picked));
    let pid = match own {
        Some(pid) if !crate::java::seen_inside(pid) => return Ok(false),
        Some(pid) => pid,
        None if now.is_some_and(|n| n.1) => return Ok(true),
        None => match process::with_java(name) { Some(pid) => pid, None => return Ok(false) },
    };
    if now.is_none_or(|n| n.0 != pid) {
        change_program(rt, pid, own.is_some() && process::with_java(name) != own)?;
    }
    Ok(true)
}

fn use_program(rt: &Runtime, mut agent: Agent) {
    agent.keep_away(&rt.config.settings.away);
    crate::status::app(agent.pid, &agent.name);
    rt.unsettled.set(false);
    rt.pressed.set(None);
    *rt.agent.borrow_mut() = Some(agent);
}

/// Waits until a control can be used, as TestComplete does before each action.
fn ready(rt: &Runtime, p: Place) -> Res<Spot> {
    let Some(playback) = rt.config.playback else { return usual_ready(rt, p) };
    // Each one that is closed may leave another one below.
    for _ in 0..10 {
        let failed = match usual_ready(rt, p) {
            Err(Flow::Error(m)) => m,
            done => return done,
        };
        // Only a modal window counts: it leaves disabled the one of the control.
        let spot = describe(rt, p)?;
        let front = front_window(rt).filter(|_| spot.visible && blocked(spot.window));
        let Some(front) = front else { return fail(failed) };
        if playback.ignore_unexpected {
            return Ok(spot);
        }
        unexpected(rt, p, front, playback)?;
    }
    fail("unexpected windows keep appearing")
}

/// For what is asked to a window and not to a control: another one that waits for an answer does not let it, as with any action.
fn not_blocked(rt: &Runtime, p: Place) -> Res<()> {
    if waits(rt, p)? {
        ready(rt, p)?;
    }
    Ok(())
}

/// Whether the window of a control waits for another one that is open. Swing does not tell it to Windows: it is asked inside.
fn waits(rt: &Runtime, p: Place) -> Res<bool> {
    let spot = describe(rt, p)?;
    Ok(blocked(spot.window) || matches!(p, Place::Java(n) if !spot.enabled && fx::waits(rt, n)))
}

/// Before an action is written down: what a modal window does not let be done has not been done, and only the error goes to the log, as in TestComplete. It is waited for
/// here, so that the picture of the action is the one of the moment before it, without that window.
fn let_through(rt: &Runtime, p: Place) -> Res<()> {
    // Told to ignore those windows, the action waits by itself and is lost. What has no window, as an entry of a menu, does not wait for any.
    if rt.config.playback.is_some_and(|p| p.ignore_unexpected) || !waits(rt, p).unwrap_or(false) {
        return Ok(());
    }
    ready(rt, p).map(|_| ())
}

/// The same with a member of a control, when it is one that does something as somebody would.
fn let_do(rt: &Runtime, p: Place, low: &str, a: &[Value]) -> Res<()> {
    if !ACTIONS.contains(&low) && low != "close" || !waits(rt, p).unwrap_or(false) {
        return Ok(());
    }
    match low {
        // Asked for the state that it has, nothing is pressed.
        "clickbutton" if !a.is_empty() && checked(rt, p)? == a[0].to_int()? => Ok(()),
        "setchecked" if (checked(rt, p)? != 0) == a.first().map_or(Ok(false), Value::truthy)? => Ok(()),
        // The window itself takes the click and does nothing with it: it is not an error.
        "click" | "clickr" | "dblclick" if matches!(p, Place::Delphi(_) | Place::Window(_)) && is(rt, p, &[Kind::Form]) => Ok(()),
        _ => let_through(rt, p),
    }
}

fn blocked(control: HWND) -> bool {
    let top = unsafe { GetAncestor(control, GA_ROOT) };
    !top.is_invalid() && unsafe { !windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(top).as_bool() }
}

/// The window of the program that can be used, when others wait for it.
fn front_window(rt: &Runtime) -> Option<HWND> {
    windows_of(rt, None).into_iter().find(|h| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(*h) }.as_bool())
}

/// Nobody expected this window, and it does not let the test go on. As TestComplete: it is an error and, when the test goes
/// on after one, it is closed as somebody would: with the control that has the focus, Esc, Enter and its cross.
fn unexpected(rt: &Runtime, p: Place, window: HWND, playback: Playback) -> Res<()> {
    let mut title = [0u16; 256];
    let n = unsafe { GetWindowTextW(window, &mut title) } as usize;
    let open = || unsafe { IsWindowVisible(window).as_bool() };
    let title = String::from_utf16_lossy(&title[..n]);
    let said = crate::events::LogParams::new(&format!("unexpected window: '{title}' does not let the right one be used"), "", Default::default());
    if rt.answers("OnUnexpectedWindow") {
        rt.tell("OnUnexpectedWindow", &[("Window", Value::obj(Window(window.0 as isize))), ("LogParams", Value::Obj(said.clone()))]);
        settle(rt);
        // Whoever answers it may have closed it: then nothing has happened.
        if !open() {
            return rt.over();
        }
    }
    let mut error = None;
    if !said.locked.get() {
        rt.log.as_testcomplete(|| Some(crate::said::unexpected(&title)));
        rt.log.add(Level::Error, said.text(), "");
        error = rt.log.written.get();
    }
    let prevented = || (crate::said::PREVENTED, if let Value::Obj(o) = made(p) { format!("Object:\n{}", full_name(rt, &*o)) } else { String::new() });
    // It ends here, and the window is left as it is.
    if let Err(ends) = if playback.stop_unexpected { Err(Flow::Stop { all: true }) } else { rt.over() } {
        if let Some(id) = error {
            rt.log.also(id, &[(crate::said::NOT_CLOSED, "The run stops here, and it has not been tried.".into()), prevented()]);
        }
        return Err(ends);
    }
    let key = |code: u32| {
        let to = focused(window).unwrap_or(window);
        post(to, WM_KEYDOWN, code as usize, 1);
        post(to, WM_KEYUP, code as usize, 0xC000_0001u32 as i32 as isize);
    };
    let ways: [(&str, &dyn Fn()); 4] = [
        ("the control that had the focus", &|| {
            if let Some(h) = focused(window) {
                let _ = describe(rt, Place::Window(h.0 as isize)).and_then(|s| press(rt, &s, None, LEFT, false, 0));
            }
        }),
        ("Esc", &|| key(27)), ("Intro", &|| key(13)), ("its close button", &|| post(window, WM_CLOSE, 0, 0)),
    ];
    for (name, way) in ways {
        way();
        settle(rt);
        if !open() {
            rt.log.add(Level::Message, format!("unexpected window closed with {name}"), "");
            return Ok(());
        }
    }
    rt.log.as_testcomplete(|| Some(crate::said::NOT_CLOSED.into()));
    rt.note(Level::Error, "the unexpected window cannot be closed: it is not possible to go on", "");
    if let Some(id) = rt.log.written.get() {
        rt.log.also(id, &[prevented()]);
    }
    Err(Flow::Stop { all: playback.window_ends_run })
}

/// Control of a window that has the keyboard.
fn focused(window: HWND) -> Option<HWND> {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(window, None), &mut info).ok()? };
    Some(info.hwndFocus).filter(|h| !h.is_invalid() && unsafe { GetAncestor(*h, GA_ROOT) } == window)
}

/// Another window of the program over the point that is going to be clicked, without waiting for it: the click would not get
/// to the control. Hints and menus go away by themselves.
fn overlapped(rt: &Runtime, spot: &Spot, at: Option<(i32, i32)>) -> Res<()> {
    let Some(playback) = rt.config.playback.filter(|p| !p.ignore_overlapping) else { return Ok(()) };
    let (x, y) = at.unwrap_or((spot.width / 2, spot.height / 2));
    let (x, y) = (spot.x + x, spot.y + y);
    let own = unsafe { GetAncestor(spot.window, GA_ROOT) };
    let over = windows_of(rt, None).into_iter().take_while(|h| *h != own).find(|h| {
        let mut r = Default::default();
        let class = window_class(*h);
        unsafe { GetWindowRect(*h, &mut r) }.is_ok() && (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y) && !class.starts_with('#') && !class.contains("Hint") && !class.contains("tooltips_class32")
            // Those that let the mouse through, as the shadow of another one.
            && unsafe { GetWindowLongW(*h, GWL_EXSTYLE) } as u32 & WS_EX_TRANSPARENT.0 == 0
    });
    let Some(over) = over else { return Ok(()) };
    let mut title = [0u16; 256];
    let n = unsafe { GetWindowTextW(over, &mut title) } as usize;
    let said = crate::events::LogParams::new(&format!("another window, '{}', covers the control", if n > 0 { String::from_utf16_lossy(&title[..n]) } else { window_class(over) }), "", Default::default());
    if rt.answers("OnOverlappingWindow") {
        rt.tell("OnOverlappingWindow", &[("Window", Value::obj(Window(own.0 as isize))), ("OverlappingWindow", Value::obj(Window(over.0 as isize))), ("LogParams", Value::Obj(said.clone()))]);
        settle(rt);
        // Locked, that window does not matter.
        if said.locked.get() || !unsafe { IsWindowVisible(over).as_bool() } {
            return rt.over();
        }
    }
    rt.log.add(Level::Error, said.text(), "");
    Err(Flow::Stop { all: playback.window_ends_run })
}

/// Waits until a control can be used.
fn usual_ready(rt: &Runtime, p: Place) -> Res<Spot> {
    finish(rt);
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    loop {
        let spot = describe(rt, p)?;
        let seen = spot.on_screen();
        // Some of them say that they are enabled while their window waits for another one, as the bars of buttons of .NET.
        if seen && spot.enabled && !blocked(spot.window) {
            return Ok(spot);
        }
        if let (Place::Java(_), Some(used)) = (p, rt.used.borrow().clone()) {
            if current(rt, &*used)?.is_some_and(|now| now != p) {
                return fail(GONE);
            }
        }
        if Instant::now() > limit {
            return fail(match (seen, spot.visible) {
                (true, _) => "the control is disabled, or a modal window is open",
                (_, true) => "the control is covered by another one",
                _ => "the control is not visible",
            });
        }
        pause();
    }
}

/// `[Tab]`, `[Enter]`, `^a`...: characters are typed one by one and special keys by their code.
fn keys(rt: &Runtime, p: Place, text: &str) -> Res<()> {
    let spot = ready(rt, p)?;
    focus(rt, p)?;
    let target = || {
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let thread = unsafe { GetWindowThreadProcessId(spot.window, None) };
        match unsafe { GetGUIThreadInfo(thread, &mut info) } {
            Ok(()) if !info.hwndFocus.is_invalid() => info.hwndFocus,
            _ => spot.window,
        }
    };
    // Without the text, that may be a password.
    let (known, wrong) = openguitest_formats::keys::typed(text);
    wrong.into_iter().for_each(|w| {
        rt.log.as_testcomplete(|| Some(crate::said::INCOMPLETE_KEYS.into()));
        rt.note(Level::Warning, w, "TestComplete does not send it either: the names of the keys are case-sensitive.");
    });
    // Swing gives the keys to who has the focus of Windows, that may be of another program: they are given to it from the inside.
    let inside = match p {
        Place::Java(n) if fx::swing(rt, n) && !hand::real(rt) && fx::native(rt, n).is_none() => Some(n),
        _ => None,
    };
    let mut rest = known.as_str();
    while let Some(c) = rest.chars().next() {
        if let (true, Some(end)) = (rest.starts_with('['), rest.find(']')) {
            let name = rest[1..end].to_ascii_lowercase();
            rest = &rest[end + 1..];
            if matches!(name.as_str(), "hold" | "release" | "releaselast") {
                continue;
            }
            if name == "clear" {
                set_text(rt, p, "")?;
                continue;
            }
            let Some(code) = key_code(&name) else { return fail(format!("tecla [{name}] desconocida")) };
            if hand::real(rt) {
                hand::press_key(rt, target(), code)?;
            } else if let Some(n) = inside {
                fx::key(rt, n, code, "", 0)?;
            } else {
                post(target(), WM_KEYDOWN, code, 1);
                post(target(), WM_KEYUP, code, 0xC000_0001u32 as i32 as isize);
            }
            settle(rt);
            continue;
        }
        rest = &rest[c.len_utf8()..];
        // Pressed and released with nothing else: by itself it does nothing.
        if let (true, Some(after)) = (matches!(c, '^' | '~' | '!'), rest.strip_prefix("[ReleaseLast]")) {
            rest = after;
            continue;
        }
        if matches!(c, '^' | '~' | '!') && !rest.is_empty() {
            let (held, code, after) = chord(spot.window, c, rest).ok_or_else(|| Flow::Error(format!("unknown key combination '{text}'")))?;
            rest = after;
            if hand::real(rt) {
                let shift = [(1, 0x2000), (2, 0x4000), (4, 0x8000)].iter().filter(|m| held & m.0 != 0).map(|m| m.1).sum();
                hand::holding(shift, || hand::press_key(rt, target(), code))?;
            } else if let Some(n) = inside {
                fx::key(rt, n, code, "", held)?;
            } else {
                // It may open something that stays until it is closed.
                if foreign(rt) { seen::chord(target(), code, held) } else { ask(rt, vec![s("chord"), Val::Int(target().0 as i64), Val::Int(code as i64), Val::Int(held)])?; }
            }
            settle(rt);
            continue;
        }
        if hand::real(rt) {
            hand::type_char(rt, target(), c)?;
            continue;
        }
        if let Some(n) = inside {
            let code = char_key(spot.window, c);
            fx::key(rt, n, code.map_or(0, |k| k.0), &c.to_string(), code.map_or(0, |k| k.1.into()))?;
            continue;
        }
        // As with a keyboard: the key goes down, writes its character and comes up.
        let (to, key) = (target(), char_key(spot.window, c));
        // Without an agent, only the character: Windows would write it again for the key.
        let key = key.filter(|_| !foreign(rt));
        if let Some((code, shift)) = key {
            ask(rt, vec![s("press"), Val::Int(to.0 as i64), Val::Int(code as i64), Val::Bool(shift)])?;
        }
        let mut units = [0u16; 2];
        for u in c.encode_utf16(&mut units) {
            post(to, WM_CHAR, usize::from(*u), 1);
        }
        if let Some((code, _)) = key {
            post(to, WM_KEYUP, code, 0xC000_0001u32 as i32 as isize);
        }
    }
    settle(rt);
    Ok(())
}

/// `^a`, `!^[Enter]`...: what is held (1 Shift, 2 Ctrl, 4 Alt), the key and what comes after it.
fn chord(window: HWND, first: char, mut rest: &str) -> Option<(i64, usize, &str)> {
    let bit = |c: char| match c { '!' => 1, '^' => 2, '~' => 4, _ => 0 };
    let mut held = bit(first);
    loop {
        let c = rest.chars().next()?;
        if c == '[' {
            let end = rest.find(']')?;
            return Some((held, key_code(&rest[1..end].to_ascii_lowercase())?, &rest[end + 1..]));
        }
        rest = &rest[c.len_utf8()..];
        // The last one of all is a key as any other.
        if bit(c) != 0 && !rest.is_empty() {
            held |= bit(c);
            continue;
        }
        let (code, shift) = char_key(window, c)?;
        return Some((held | i64::from(shift), code, rest));
    }
}

/// Key that writes a character in the keyboard of the program, and whether with Shift. `None` when it needs
/// more than that.
fn char_key(window: HWND, c: char) -> Option<(usize, bool)> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, VkKeyScanExW};
    let unit = u16::try_from(u32::from(c)).ok()?;
    let found = unsafe { VkKeyScanExW(unit, GetKeyboardLayout(GetWindowThreadProcessId(window, None))) };
    (found != -1 && found >> 8 & !1 == 0).then_some(((found & 0xff) as usize, found >> 8 == 1))
}

fn key_code(name: &str) -> Option<usize> {
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(0x6f + n);
    }
    Some(match name {
        "bs" => 8, "tab" => 9, "enter" => 13, "caps" => 20, "esc" => 27, "pageup" => 33, "pagedown" => 34, "end" => 35, "home" => 36,
        "left" => 37, "up" => 38, "right" => 39, "down" => 40, "ins" => 45, "del" => 46,
        _ => return None,
    })
}

fn focus(rt: &Runtime, p: Place) -> Res<()> {
    if let Place::Seen(n) = p {
        return seen::focus(rt, n);
    }
    if let Place::Java(n) = p {
        return fx::focus(rt, n);
    }
    if is(rt, p, &[Kind::Window]) {
        ask(rt, vec![s("focus"), Val::Int(describe(rt, p)?.window.0 as i64)])?;
        settle(rt);
    }
    Ok(())
}

fn set_text(rt: &Runtime, p: Place, text: &str) -> Res<()> {
    let moved = file_in_dialog(rt, p, text)?;
    let text = moved.as_deref().unwrap_or(text);
    ready(rt, p)?;
    match p {
        Place::Seen(n) => {
            if !seen::set_text(rt, n, text)? {
                // Over all that it had.
                keys(rt, p, "^a[Del]")?;
                keys(rt, p, text)?;
            }
        }
        Place::Java(n) => fx::set_text(rt, n, text)?,
        Place::Delphi(o) => {
            ask(rt, vec![s("set"), Val::Obj(o), s("Text"), Val::List(vec![]), s(text)])?;
            // As when it is typed: some boxes only check what the user has changed.
            if is(rt, p, &[Kind::Edit]) {
                send(describe(rt, p)?.window, EM_SETMODIFY, 1, 0);
            }
        }
        Place::Window(h) => {
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            // A dialog that is still opening fills its boxes when it ends: it has to be still before writing.
            let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
            let (mut last, mut quiet) = (written(hwnd(h)), 0);
            while quiet < 5 && Instant::now() < limit {
                std::thread::sleep(POLL);
                let now = written(hwnd(h));
                quiet = if now == last { quiet + 1 } else { 0 };
                last = now;
            }
            send(hwnd(h), WM_SETTEXT, 0, wide.as_ptr() as isize);
        }
    }
    settle(rt);
    Ok(())
}

/// Path typed in a file dialog of Windows, when what is written goes to another folder: what is saved goes there, and what
/// is opened may have been saved before.
fn file_in_dialog(rt: &Runtime, p: Place, text: &str) -> Res<Option<String>> {
    let Place::Window(h) = p else { return Ok(None) };
    if rt.config.settings.away.files.is_none() || !Path::new(text).is_absolute() {
        return Ok(None);
    }
    let dialog = unsafe { GetAncestor(hwnd(h), GA_ROOT) };
    let main = unsafe { GetDlgItem(Some(dialog), IDOK.0) }.map(window_text).unwrap_or_default().replace('&', "").to_lowercase();
    let saves = ["guardar", "save"].iter().any(|w| main.starts_with(w));
    let to = if saves { crate::host::writable(rt, text)? } else { crate::host::lent(rt, text)? };
    let to = to.to_string_lossy().into_owned();
    if to.eq_ignore_ascii_case(text) {
        return Ok(None);
    }
    rt.log.add(Level::Message, format!("file in the working folder: {to}"), "");
    Ok(Some(to))
}

/// Folders of the programs that the project tests.
pub fn own_folders(rt: &Runtime) -> Vec<PathBuf> {
    let tested = |a: &&crate::project::TestedApp| rt.project.map.process(process::name_of(&a.file)).is_some();
    rt.project.apps.borrow().iter().filter(tested).filter_map(|a| expanded(&a.folder).join(expanded(&a.file)).parent().map(Into::into)).collect()
}

/// Texts of a combo or list box.
fn items(rt: &Runtime, p: Place) -> Res<Vec<String>> {
    let o = match p {
        Place::Delphi(o) => o,
        Place::Window(h) => return window_items(hwnd(h)),
        Place::Seen(n) => return seen::items(rt, n),
        Place::Java(n) => return fx::items(rt, n),
    };
    let list = ["Items", "Lines", "Tabs"].iter().find_map(|n| match get(rt, o, n, &[]) {
        Ok(Value::Obj(l)) => l.as_any().downcast_ref::<Native>().map(|n| n.0),
        _ => None,
    });
    let Some(list) = list else { return fail("the control has no items") };
    let texts = ask(rt, vec![s("texts"), Val::Obj(list)])?;
    Ok(texts.list().iter().map(|v| v.str().to_string()).collect())
}

/// Position of an item given by number or by text (which may have wildcards).
fn item_index(list: &[String], wanted: &Value) -> Res<usize> {
    let found = match wanted {
        Value::Str(t) => list.iter().position(|i| i == &**t).or_else(|| list.iter().position(|i| matches_pattern(t, i)))
            .or_else(|| list.iter().position(|i| i.trim() == t.trim())),
        // No value is the item without text, not the first one.
        Value::Empty | Value::Null => list.iter().position(|i| i.trim().is_empty()),
        v => usize::try_from(v.to_int()?).ok().filter(|i| *i < list.len()),
    };
    let there = || match list.len() {
        0 => "is empty".to_string(),
        n => format!("has '{}'{}", list.iter().take(8).map(|i| i.trim()).collect::<Vec<_>>().join("', '"), if n > 8 { format!(" and {} more", n - 8) } else { String::new() }),
    };
    found.ok_or_else(|| Flow::Error(format!("the item {wanted:?} is not in the list, which {}", there())))
}

/// Position of an item, waiting for the list to be filled if it is not there yet.
fn awaited_item(rt: &Runtime, p: Place, wanted: &Value) -> Res<usize> {
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    loop {
        match item_index(&items(rt, p)?, wanted) {
            Err(e) if Instant::now() > limit => return Err(e),
            Err(_) => pause(),
            i => return i,
        }
    }
}

fn select_item(rt: &Runtime, p: Place, wanted: &Value, shift: i64) -> Res<()> {
    if let Place::Seen(n) = p {
        return seen::choose(rt, n, wanted, shift, false);
    }
    if let Place::Java(n) = p {
        return fx::choose(rt, n, wanted, LEFT, false, shift);
    }
    ready(rt, p)?;
    // Lists are often refilled when the previous control loses the focus.
    let _ = focus(rt, p);
    let spot = ready(rt, p)?;
    let i = awaited_item(rt, p, wanted)?;
    let combo = match p {
        Place::Window(h) => list_kind(hwnd(h)) == Some(Kind::Combo),
        _ => is(rt, p, &[Kind::ComboBox]),
    };
    if hand::real(rt) {
        hand::choose(rt, &spot, i, combo, shift)?;
        settle(rt);
        return Ok(());
    }
    // A selection made by message does not notify: the notification is what fires OnChange and OnClick.
    // The order is that of Windows when an item of an open list is clicked.
    let (select, events): (u32, &[u32]) = if combo { (CB_SETCURSEL, &[CBN_SELENDOK, CBN_CLOSEUP, CBN_SELCHANGE]) } else { (LB_SETCURSEL, &[LBN_SELCHANGE]) };
    unsafe {
        let several = !combo && GetWindowLongW(spot.window, GWL_STYLE) & (LBS_EXTENDEDSEL | LBS_MULTIPLESEL) != 0;
        if several { select_several(spot.window, i, shift) } else { send(spot.window, select, i, 0); }
        // One that a click has left open closes when somebody chooses in it, and would cover what is below.
        if combo && send(spot.window, CB_GETDROPPEDSTATE, 0, 0) != 0 {
            send(spot.window, CB_SHOWDROPDOWN, 0, 0);
        }
        let parent = GetParent(spot.window).unwrap_or_default();
        let id = GetDlgCtrlID(spot.window) as u16 as usize;
        for e in events {
            post(parent, WM_COMMAND, (*e as usize) << 16 | id, spot.window.0 as isize);
        }
    }
    settle(rt);
    Ok(())
}

/// Object of the program by its number, to use it as from a script.
pub fn numbered(o: u32) -> Rc<dyn Object> {
    Rc::new(Native(o))
}

pub fn native(v: Value) -> Option<u32> {
    match v {
        Value::Obj(o) => o.as_any().downcast_ref::<Native>().map(|n| n.0),
        _ => None,
    }
}

/// `PopupMenu.Click('A|B|C')` of a control.
pub fn click_menu(rt: &Runtime, o: &Rc<dyn Object>, args: &[Value]) -> Res<Value> {
    finish(rt);
    let place = locate(rt, o)?;
    disabled(rt, place);
    let_through(rt, place)?;
    if let Place::Java(n) = place {
        let bar = fx::is_bar(rt, n);
        let Some(menu) = fx::menu(rt, n, bar)? else { return fail("no menu is open, and the control has none of its own") };
        let path = args.first().map(Value::text).unwrap_or_default();
        rt.action(|| crate::report::Action {
            text: format!("{}.{}.Click({path})", shown(rt, &**o), match (fx::swt(rt, n), bar) { (true, true) => "MainMenu", (true, false) => "PopupMenu", (_, true) => "JavaFXMenu", _ => "JavaFXPopupMenu" }), detail: format!("Object:\n{}", full_name(rt, &**o)), mark: None, said: Some(crate::said::menu(&path)),
        });
        return menu.click(rt, &path, None).inspect(|_| rest(rt));
    }
    let menu = popup_menu(rt, place)?;
    rt.action(|| crate::report::Action {
        text: format!("{}.PopupMenu.Click({})", shown(rt, &**o), args.first().map(Value::text).unwrap_or_default()), detail: format!("Object:\n{}", full_name(rt, &**o)), mark: None,
        said: Some(crate::said::menu(&args.first().map(Value::text).unwrap_or_default())),
    });
    match menu {
        Some(m) => m.click(rt, &args.first().map(|v| v.text()).unwrap_or_default()).inspect(|_| rest(rt)),
        None => fail("no menu is open, and the control has none of its own"),
    }
}

/// The menu of a disabled button is used all the same, as TestComplete does, but it is said.
fn disabled(rt: &Runtime, p: Place) {
    let Place::Delphi(o) = p else { return };
    if is(rt, p, &[Kind::Button]) && get(rt, o, "Enabled", &[]).is_ok_and(|v| v.same(&Value::Bool(false))) {
        let caption = get(rt, o, "Caption", &[]).map(|v| v.text()).unwrap_or_default();
        rt.log.as_testcomplete(|| Some(crate::said::disabled(&menu_text(&caption))));
        rt.note(Level::Warning, format!("the button '{}' is disabled", menu_text(&caption)), "");
    }
}

/// Part of a control: `Regions.CreateRegionInfo(control, x, y, width, height, mouse)`.
pub struct Region {
    pub of: Rc<dyn Object>,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Object for Region {
    fn describe(&self) -> String {
        format!("{} ({}, {}, {}×{})", self.of.describe(), self.x, self.y, self.width, self.height)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        fail(format!("a region has no '{name}'"))
    }
}

/// `Picture(x, y, width, height)` of a control or of the desktop: all of it, or that part.
fn part_of(all: crate::screen::Picture, a: &[Value]) -> Res<Value> {
    let n = |i: usize| a.get(i).map_or(Ok(0), Value::to_int);
    let (x, y, width, height) = (n(0)?, n(1)?, n(2)?, n(3)?);
    if x <= 0 && y <= 0 && width <= 0 && height <= 0 {
        return Ok(Taken::new(all));
    }
    let (x, y) = (x.max(0), y.max(0));
    let long = |given: i64, whole: usize, from: i64| if given > 0 { given } else { whole as i64 - from }.max(0) as usize;
    let part = all.part(all.left + x as i32, all.top + y as i32, long(width, all.width, x), long(height, all.height, y));
    part.filter(|p| p.width > 0 && p.height > 0).map(Taken::new).ok_or_else(|| Flow::Error("the area is outside the picture".into()))
}

fn of_desktop(rt: &Runtime) -> Res<crate::screen::Picture> {
    finish(rt);
    crate::screen::desktop().ok_or_else(|| Flow::Error("the desktop could not be captured: is the session locked?".into()))
}

/// `Log.Picture`: what is given may be a picture, or something that can be seen.
pub fn log_picture(rt: &Runtime, what: &Value, text: String, detail: String) -> Res<Value> {
    if !matches!(what, Value::Obj(_)) {
        return fail("Log.Picture needs a picture, a control or Sys.Desktop");
    }
    let picture = crate::pictures::given(rt, what)?.ok_or_else(|| Flow::Error("Log.Picture needs a picture".into()))?;
    Ok(Value::str(rt.note_picture(text, detail, &picture)))
}

/// What is seen of a control, or of all the screens.
pub fn seen(rt: &Runtime, o: &Rc<dyn Object>) -> Res<crate::screen::Picture> {
    if o.as_any().is::<Desktop>() { of_desktop(rt) } else { picture_of(rt, o) }
}

/// How a control, or a part of it, is seen now.
pub fn picture_of(rt: &Runtime, o: &Rc<dyn Object>) -> Res<crate::screen::Picture> {
    let region = o.as_any().downcast_ref::<Region>();
    let place = locate(rt, region.map_or(o, |r| &r.of))?;
    picture_at(rt, place, region)
}

fn picture_at(rt: &Runtime, place: Place, region: Option<&Region>) -> Res<crate::screen::Picture> {
    settle(rt);
    // To be looked at, it only has to be seen: it may be disabled, unless it is because another window waits.
    let seen = describe(rt, place).ok().filter(|s| s.on_screen() && !blocked(s.window));
    let spot = match seen {
        Some(s) => s,
        None => ready(rt, place)?,
    };
    let (x, y, width, height) = region.map_or((0, 0, spot.width, spot.height), |r| (r.x, r.y, r.width, r.height));
    let pid = rt.agent.borrow().as_ref().map_or(0, |a| a.pid);
    let all = crate::screen::capture(pid).ok_or_else(|| Flow::Error("the application could not be captured".into()))?;
    let outside = || Flow::Error("the area is outside the window".into());
    let whole = all.part([spot.x, spot.y, spot.width, spot.height]);
    if region.is_none() && all.long(spot.width) != spot.width {
        return whole.ok_or_else(outside);
    }
    // A region is measured in the pixels of the program, as they are seen.
    let (left, top) = all.inside(spot.x, spot.y);
    let p = &all.picture;
    p.part(p.left + left + x, p.top + top + y, width.max(0) as usize, height.max(0) as usize).ok_or_else(outside)
}

/// What a control says when it is used as a value: its text, or its items separated by '|'.
/// Nothing when it does not exist.
pub fn contents(rt: &Runtime, o: &Rc<dyn Object>) -> Value {
    finish(rt);
    let Ok(Some(p)) = current(rt, &**o) else {
        return editor_of(rt, o).unwrap_or_else(|| Value::str(""));
    };
    if is(rt, p, &[Kind::ListBox]) {
        return Value::str(items(rt, p).unwrap_or_default().join("|"));
    }
    member(rt, &**o, p, "wText", &[]).unwrap_or_else(|_| Value::str(""))
}

/// Text of a combo box, asked through the editor that Windows puts inside: a list that cannot be typed in has
/// none, and TestComplete gives its text all the same.
fn editor_of(rt: &Runtime, o: &Rc<dyn Object>) -> Option<Value> {
    let node = o.as_any().downcast_ref::<Alias>()?.0;
    // The object of the map that the alias stands for says how it is recognised.
    let editor = rt.project.map.chain(node).last()?.get("WndClass").is_some_and(|c| c.eq_ignore_ascii_case("Edit"));
    let combo = Alias::real(rt, rt.project.map.nodes[node].parent.filter(|_| editor)?);
    let p = combo.find(rt).ok()??;
    is(rt, p, &[Kind::Combo]).then(|| member(rt, &combo, p, "wText", &[]).ok()).flatten()
}

/// `Aliases`.
pub struct AliasRoot;

impl Object for AliasRoot {
    fn describe(&self) -> String {
        "Aliases".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match rt.project.map.child(None, name) {
            Some(i) => Ok(Value::obj(Alias(i, format!("Aliases.{}", rt.project.map.nodes[i].name)))),
            None => fail(format!("Aliases.{name} is not in the name mapping")),
        }
    }
}

/// Object of the name map. It is looked for again each time it is used.
pub struct Alias(usize, String);

impl Alias {
    /// An object by its real name, `NameMapping.Sys`, instead of by its alias.
    pub fn real(rt: &Runtime, node: usize) -> Alias {
        Alias(node, format!("NameMapping.{}", rt.project.map.nodes[node].name))
    }

    /// The alias inside of this one, once it is there or the time is over. Nobody says that it is not.
    fn wait_child(&self, rt: &Runtime, name: &str, time: i64) -> Res<Value> {
        let Some(i) = rt.project.map.child(Some(self.0), name) else { return Ok(missing(name)) };
        let child = Alias(i, format!("{}.{}", self.1, rt.project.map.nodes[i].name));
        let limit = Instant::now() + rt.config.patient(Duration::from_millis(time.max(0) as u64));
        loop {
            let looked = attempt(child.find(rt), limit)?;
            if let Some(Some(_)) = looked {
                break;
            }
            rt.over()?;
            if looked.is_some() && Instant::now() >= limit {
                doubted(rt, &child.1);
                return Ok(missing(name));
            }
            pause();
        }
        Ok(Value::obj(child))
    }

    fn find(&self, rt: &Runtime) -> Res<Option<Place>> {
        seen::forget_refused(rt);
        let at = rt.project.map.path(self.0);
        let found = Alias::follow(rt, &at.iter().map(|i| &rt.project.map.nodes[*i]).collect::<Vec<_>>())?;
        if found.is_some() || rt.healed.borrow().is_empty() {
            return Ok(found);
        }
        // As the map says goes first: the program may have been changed for another one.
        let healed = rt.healed.borrow().clone();
        heal::chain(rt, &healed, &at).map_or(Ok(None), |chain| Alias::follow(rt, &chain))
    }

    /// The object at the end of a chain of the map.
    fn follow(rt: &Runtime, chain: &[&MapNode]) -> Res<Option<Place>> {
        let java = chain.get(1).is_some_and(|n| n.is_java());
        if !match chain.first().and_then(|n| n.get("ProcessName")) {
            Some(p) if java => reach_java(rt, p, None)?,
            Some(p) => reach(rt, p, None)?,
            None => rt.agent.borrow().as_ref().is_some_and(Agent::alive),
        } {
            return Ok(None);
        }
        // Delphi controls first and then, sometimes, plain windows inside them.
        let nodes = &chain[1..];
        if java {
            return fx::find(rt, nodes);
        }
        let nodes = &worth(nodes)[..];
        let cut = nodes.iter().position(|n| n.get("WndClass").is_some() || n.accessible().is_some()).unwrap_or(nodes.len());
        let step = |n: &MapNode| (n.get("ClassName").unwrap_or("").to_string(), n.component().unwrap_or("").to_string());
        let steps: Vec<_> = nodes[..cut].iter().map(|n| step(n)).collect();
        // In a program that is not of Delphi, as the window of WPF that is told by what it shows: what it has is looked for in all the windows.
        let after = seen_from(nodes);
        let strange = cut > 0 && (cut == nodes.len() || after < nodes.len()) && foreign(rt) && steps.iter().all(|s| s.0.is_empty() && s.1.is_empty());
        if strange {
            // It is one of these windows, or it is not there: what it has is not looked for in others.
            let windows = seen::told_windows(rt, nodes[0])?;
            if nodes.len() == 1 {
                return Ok(windows.first().map(|h| plain(rt, *h)));
            }
            if cut == nodes.len() {
                seen::not_told(rt, nodes);
                return Ok(None);
            }
            let mut found = None;
            for h in windows {
                match (Alias::within(rt, Some(h), &nodes[cut..], &nodes[1..cut])?, found) {
                    (Some(_), Some(_)) => {
                        let name = nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>().join(".");
                        if rt.told.borrow_mut().insert(format!("{name}: windows")) {
                            rt.log.add(Level::Warning, format!("{name} is in several windows: the first one is used"), "They have the title and the type that the name mapping says.");
                        }
                        break;
                    }
                    (p, None) => found = p,
                    _ => {}
                }
            }
            return Ok(found);
        }
        let at = if steps.is_empty() { None } else { search(rt, None, steps)? };
        if cut == nodes.len() || at.is_none() && cut > 0 {
            return Ok(at);
        }
        let inside = at.map(|p| describe(rt, p).map(|s| s.window)).transpose()?;
        Alias::within(rt, inside, &nodes[cut..], &[])
    }

    /// The rest of a chain, from its first window or control that is not of Delphi, in a window or in all of them. `outside` are those that are between and cannot be told.
    fn within(rt: &Runtime, inside: Option<HWND>, nodes: &[&MapNode], outside: &[&MapNode]) -> Res<Option<Place>> {
        let step = |n: &MapNode| (n.get("ClassName").unwrap_or("").to_string(), n.component().unwrap_or("").to_string());
        let after = seen_from(nodes);
        // A window inside of a control: all of it is looked for in the same way.
        if window_in_control(nodes) {
            let known: Vec<&MapNode> = nodes.iter().copied().filter(|n| n.accessible().is_some() || n.get("WndClass").is_some()).collect();
            return seen::find(rt, inside, &known, outside);
        }
        // What comes after the last window, when it is seen through the accessibility.
        if after < nodes.len() {
            let windows: Vec<&MapNode> = nodes[..after].iter().copied().filter(|n| n.get("WndClass").is_some()).collect();
            let from = if windows.is_empty() { inside } else {
                match window_chain(rt, inside, &windows) {
                    Some(h) => Some(h),
                    None => return Ok(None),
                }
            };
            return seen::find(rt, from, &nodes[after..], outside);
        }
        // A control without a window of its own, inside a window that is of Delphi too.
        let drawn = nodes.iter().position(|n| n.is_drawn_control()).unwrap_or(nodes.len());
        // Levels without a window class are parts that Windows draws itself: nothing to look for.
        let windows: Vec<&MapNode> = nodes[..drawn].iter().copied().filter(|n| n.get("WndClass").is_some()).collect();
        let Some(h) = window_chain(rt, inside, &windows) else { return Ok(None) };
        if drawn == nodes.len() {
            return Ok(Some(plain(rt, h)));
        }
        let Val::Obj(owner) = ask(rt, vec![s("control"), Val::Int(h.0 as i64)])? else { return Ok(None) };
        search(rt, Some(Place::Delphi(owner)), nodes[drawn..].iter().map(|n| step(n)).collect())
    }
}

/// The levels of a map that are looked for. One that is only told by its type in .NET says something when what is looked for is seen through the accessibility, and nothing of a
/// window that is found by its class.
fn worth<'a>(nodes: &[&'a MapNode]) -> Vec<&'a MapNode> {
    let seen = nodes.last().is_some_and(|n| n.accessible().is_some());
    nodes.iter().copied().filter(|n| seen || !n.is_by_type() || n.get("WndClass").is_some()).collect()
}

/// From which level on all of it is looked for through the accessibility: after the last window. A window that also has its type is a window, unless it is what is looked for.
fn seen_from(nodes: &[&MapNode]) -> usize {
    let last = nodes.len().saturating_sub(1);
    nodes.iter().enumerate().rposition(|(i, n)| n.accessible().is_none() || n.is_by_type() && n.get("WndClass").is_some() && i < last).map_or(0, |i| i + 1)
}

/// Whether the map has a window inside of a control that is seen through the accessibility. The panels that Windows draws in its own dialogs, as the one of a
/// `TaskDialog`, do not count: its buttons are windows of the dialog, and are found by their classes.
fn window_in_control(nodes: &[&MapNode]) -> bool {
    let first = nodes.iter().position(|n| n.accessible().is_some() && !n.is_by_type() && n.get("FrameworkId") != Some("DirectUI"));
    first.is_some_and(|f| nodes[f..].iter().any(|n| (n.accessible().is_none() || n.is_by_type()) && n.get("WndClass").is_some()))
}

/// A window that has been found. In a program that is not of Delphi it is one more of its controls.
fn plain(rt: &Runtime, h: HWND) -> Place {
    if foreign(rt) { seen::of_window(rt, h) } else { None }.unwrap_or(Place::Window(h.0 as isize))
}

/// Follows a chain of windows, one inside another. The position recorded in the map depends on the
/// version of Windows: it is tried first, and then the others that match.
fn window_chain(rt: &Runtime, inside: Option<HWND>, chain: &[&MapNode]) -> Option<HWND> {
    let (first, rest) = chain.split_first()?;
    let (class, caption) = (first.get("WndClass")?, first.get("WndCaption"));
    let mut found: Vec<HWND> = windows_of(rt, inside).into_iter().filter(|h| window_matches(*h, class, caption)).collect();
    // Maps skip levels, but one that is right below goes before those that are deeper.
    if let Some(parent) = inside {
        let below: Vec<HWND> = found.iter().copied().filter(|h| unsafe { GetParent(*h) }.is_ok_and(|p| p == parent)).collect();
        if !below.is_empty() {
            found = below;
        }
    }
    let index = first.get("Index").and_then(|i| i.parse::<usize>().ok()).unwrap_or(1).saturating_sub(1);
    if index < found.len() {
        let preferred = found.remove(index);
        found.insert(0, preferred);
    }
    if rest.is_empty() { found.first().copied() } else { found.into_iter().find_map(|h| window_chain(rt, Some(h), rest)) }
}

fn search(rt: &Runtime, from: Option<Place>, steps: Vec<(String, String)>) -> Res<Option<Place>> {
    let from = match from {
        None => Val::Nil,
        Some(Place::Delphi(o)) => Val::Obj(o),
        Some(Place::Window(_) | Place::Seen(_) | Place::Java(_)) => return Ok(None),
    };
    if foreign(rt) {
        return Ok(None);
    }
    let steps = steps.iter().map(|(c, n)| Val::List(vec![s(c), s(n)])).collect();
    Ok(match ask(rt, vec![s("find"), from, Val::List(steps)])? {
        Val::Obj(o) => Some(Place::Delphi(o)),
        _ => None,
    })
}

/// Whether looking for a control by these classes and names, as the map would, gives that same one. What has no name is not in the map.
pub fn is_found_by(rt: &Runtime, chain: &[(String, String)], object: u32) -> bool {
    let steps = chain.iter().filter(|c| !c.1.is_empty()).cloned().collect();
    matches!(search(rt, None, steps), Ok(Some(Place::Delphi(o))) if o == object)
}

/// Object of the program reached through another one, outside the map.
pub struct Native(u32);

/// Control that is not in the map, given by its Delphi name after another object:
/// `Aliases.the program.MainForm.Panel.UserName`. Looked for again each time, like an alias.
struct Unmapped {
    from: From,
    name: String,
    label: String,
}

#[derive(Clone)]
enum From {
    /// A form of that program.
    Program(String),
    Object(Rc<dyn Object>),
}

/// Plain window outside the map.
struct Window(isize);

/// What looking for something returns when it is not there.
struct Missing(String, Option<(Asked, String, Vec<Value>)>);

pub fn missing(what: impl Into<String>) -> Value {
    Value::obj(Missing(what.into(), None))
}

/// Where a script looked for something.
enum Asked {
    Process(String, Option<process::One>),
    Place(Place),
    /// What a window of WPF has and the accessibility does not show: its number and its window.
    Inner(i32, isize),
}

/// Something that may still come: whoever uses it waits for it, and whoever asks whether it is there does not.
fn not_yet(from: Asked, member: &str, a: &[Value]) -> Value {
    // A window is known by its title, when it is said.
    let what = a.get(1).filter(|c| c.is_text()).or(a.first()).map(Value::text).unwrap_or_default();
    Value::obj(Missing(what, Some((from, member.into(), a.to_vec()))))
}

/// Why there is no picture of a control that was not in its program when it was looked for.
#[cfg(test)]
pub fn picture_of_one_to_come(rt: &Runtime, program: &str, name: &str) -> String {
    let Value::Obj(o) = not_yet(Asked::Process(program.into(), None), "winformsobject", &[Value::str(name)]) else { unreachable!() };
    if let Err(Flow::Error(why)) = picture_of(rt, &o) { why } else { String::new() }
}

impl Missing {
    /// What was looked for, once it is there.
    fn arrived(&self, rt: &Runtime) -> Res<Rc<dyn Object>> {
        let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
        while let Some((from, name, a)) = &self.1 {
            rt.over()?;
            let found = match from {
                Asked::Process(name_of, pid) => Process { name: name_of.clone(), pid: *pid, index: 1 }.invoke(rt, name, a),
                Asked::Place(p) if exists(rt, *p) => member(rt, self, *p, name, a),
                Asked::Place(_) => break,
                Asked::Inner(id, window) => wpf::again(rt, *id, *window, name, a),
            };
            let Some(found) = attempt(found, limit)? else {
                pause();
                continue;
            };
            match found {
                Value::Obj(o) if !o.as_any().is::<Missing>() => return Ok(o),
                _ if Instant::now() > limit => break,
                _ => pause(),
            }
        }
        lost(rt, &self.0, format!("{} does not exist{}", self.0, not_seen(rt)))
    }
}

/// Whether an object is a program or something of one.
pub fn of_program(o: &dyn Object) -> bool {
    let a = o.as_any();
    a.is::<Alias>() || a.is::<Native>() || a.is::<Unmapped>() || a.is::<Window>() || a.is::<seen::Control>() || a.is::<fx::Control>() || a.is::<Process>()
}

pub fn is_process(o: &dyn Object) -> bool {
    o.as_any().is::<Process>()
}

/// A process that is open, as that very one and no other with its name.
pub fn that_process(o: &dyn Object) -> Option<Value> {
    let p = o.as_any().downcast_ref::<Process>()?;
    Some(Value::obj(Process { name: p.name.clone(), pid: Some(process::one(p.open()?)), index: p.index }))
}

/// What something that looks for objects gives when there is none.
pub fn is_missing(o: &dyn Object) -> bool {
    o.as_any().is::<Missing>()
}

/// `Exists` of an object that is looked for in each use: as any other use of it, in a script or in a step, it waits for the object as long as the project says. What is asked while it is
/// stopped is answered at once.
fn in_time(rt: &Runtime, me: &dyn Object, there: impl Fn() -> Res<bool>) -> Res<Value> {
    let limit = Instant::now() + if crate::absent::stopped(rt) { Duration::ZERO } else { rt.config.patient(rt.config.auto_wait.get()) };
    for turn in 0.. {
        let looked = attempt(there(), limit)?;
        if looked == Some(true) {
            return Ok(Value::Bool(true));
        }
        if looked.is_some() && Instant::now() >= limit {
            break;
        }
        if turn == 5 {
            crate::status::action(|| format!("{} · waiting for it to exist", me.describe()));
        }
        rt.over()?;
        pause();
    }
    doubted(rt, &me.describe());
    Ok(Value::Bool(false))
}

fn made(p: Place) -> Value {
    match p { Place::Delphi(n) => Value::obj(Native(n)), Place::Java(n) => Value::obj(fx::Control(n)), Place::Seen(n) => Value::obj(seen::Control(n)), Place::Window(h) => Value::obj(Window(h)) }
}

/// What is directly inside of something, or the windows of the program.
fn below(rt: &Runtime, at: Option<Place>) -> Res<Vec<Place>> {
    let of_delphi = |v: Val| crate::inspect::children(rt, v).map(|all| all.into_iter().map(Place::Delphi).collect());
    match at {
        None if foreign(rt) => Ok(windows_of(rt, None).into_iter().map(|h| plain(rt, h)).collect()),
        None => of_delphi(Val::Nil),
        Some(Place::Delphi(n)) => of_delphi(Val::Obj(n)),
        Some(Place::Seen(n)) => seen::children(rt, n),
        Some(Place::Java(n)) => fx::below(rt, n),
        Some(Place::Window(h)) => Ok(windows_of(rt, Some(hwnd(h))).into_iter().filter(|w| unsafe { GetParent(*w) }.is_ok_and(|p| p == hwnd(h))).map(|w| plain(rt, w)).collect()),
    }
}

/// What is inside of something as `Child` and `ChildCount` count it.
fn counted(rt: &Runtime, at: Place) -> Res<Vec<Place>> {
    if let Place::Seen(n) = at { seen::all_children(rt, n) } else { below(rt, Some(at)) }
}

/// What is inside of an object, as `Child` counts it.
pub fn children_of(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Vec<Rc<dyn Object>>> {
    if !of_program(&**o) || is_process(&**o) {
        return inside(rt, o);
    }
    Ok(counted(rt, locate(rt, o)?)?.into_iter().filter_map(object_of).collect())
}

/// What is inside of an object, to look for something in it.
fn searched(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Vec<Rc<dyn Object>>> {
    if !of_program(&**o) || is_process(&**o) {
        return inside(rt, o);
    }
    Ok(searched_in(rt, locate(rt, o)?)?.into_iter().filter_map(object_of).collect())
}

fn searched_in(rt: &Runtime, at: Place) -> Res<Vec<Place>> {
    if let Place::Seen(n) = at { seen::searched(rt, n) } else { below(rt, Some(at)) }
}

fn object_of(p: Place) -> Option<Rc<dyn Object>> {
    if let Value::Obj(o) = made(p) { Some(o) } else { None }
}

/// The same, of any object: the programs that are open, for `Sys`.
pub fn inside(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Vec<Rc<dyn Object>>> {
    if let Some(p) = o.as_any().downcast_ref::<Process>() {
        return p.children(rt);
    }
    if !of_program(&**o) {
        return Ok(process::all().into_iter().map(|(pid, name)| Rc::new(Process { name, pid: Some(process::one(pid)), index: 1 }) as Rc<dyn Object>).collect());
    }
    let at = locate(rt, o)?;
    Ok(below(rt, Some(at))?.into_iter().filter_map(|p| if let Value::Obj(o) = made(p) { Some(o) } else { None }).collect())
}

/// Whether an object has a property or a method, without doing it. One that does not exist has them all, as in TestComplete.
pub fn supports(rt: &Runtime, o: &Rc<dyn Object>, name: &str) -> Res<bool> {
    use openguitest_formats::members::{CONTROLS, OF_CONTROLS};
    if o.is_absent() || of_program(&**o) && current(rt, &**o)?.is_none() && !o.as_any().is::<Process>() {
        return Ok(true);
    }
    let known = ACTIONS.iter().copied().chain(OF_CONTROLS.split_whitespace()).chain(CONTROLS.iter().flat_map(|c| c.1.split_whitespace())).any(|n| n.eq_ignore_ascii_case(name));
    Ok(known || read_property(rt, o, name).is_ok())
}

/// What a control has, as the inspector shows it.
pub fn members(rt: &Runtime, o: &Rc<dyn Object>) -> Res<serde_json::Value> {
    let place = if let Some(n) = o.as_any().downcast_ref::<Native>() { Place::Delphi(n.0) } else if let Some(n) = o.as_any().downcast_ref::<fx::Control>() { Place::Java(n.0) } else if of_program(&**o) { locate(rt, o)? } else {
        return fail(format!("the members of {} are not known", o.describe()));
    };
    match place {
        Place::Delphi(n) => crate::inspect::members(rt, n),
        Place::Java(n) => fx_look::Look::new(rt).members(n),
        Place::Seen(n) => rt.seen.borrow_mut().as_mut().map_or_else(|| Err("the program is closed".into()), |s| s.answer(&serde_json::json!({"do": "members", "object": n}))).map_err(Flow::Error),
        Place::Window(_) => fail("a window of Windows has no members of its own"),
    }
}

/// The same, with nothing for what has no members of its own.
pub fn own_members(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Vec<serde_json::Value>> {
    if let Place::Window(_) = locate(rt, o)? {
        return Ok(vec![]);
    }
    members(rt, o).map(|m| if let serde_json::Value::Array(all) = m { all } else { vec![] })
}

/// Whether it is a control of WinForms or of WPF.
pub fn is_net(rt: &Runtime, o: &Rc<dyn Object>) -> bool {
    !is_process(&**o) && matches!(locate(rt, o), Ok(Place::Seen(n)) if seen::written_in_net(rt, n).is_some())
}

/// `objectType`, as TestComplete numbers it: 2 is a button, a check box or a radio button, 3 a text box, and 1 any other one.
pub fn sort_for_store(rt: &Runtime, o: &Rc<dyn Object>) -> &'static str {
    match locate(rt, o) {
        Ok(p) if !is_process(&**o) => if is(rt, p, &[Kind::Edit]) { "3" } else if is(rt, p, &[Kind::Button]) { "2" } else { "1" },
        _ => "1",
    }
}

/// A control of .NET as its program has it. Nothing when it is not of .NET.
pub fn own_in_net(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Option<Rc<dyn Object>>> {
    if let Place::Seen(n) = locate(rt, o)? { seen::of_net(rt, n) } else { Ok(None) }
}

/// `FullName`, as TestComplete writes it.
pub fn written_path(rt: &Runtime, o: &Rc<dyn Object>) -> Res<String> {
    if !is_process(&**o) && let Place::Seen(n) = locate(rt, o)? && let Some(path) = seen::path_in_net(rt, n) {
        let pid = rt.agent.borrow().as_ref().map(|a| a.pid).unwrap_or_default();
        let name = process::all().into_iter().find(|p| p.0 == pid).map(|p| process::name_of(&p.1).to_string()).unwrap_or_default();
        return Ok(format!("Sys.{}.{path}", in_its_quotes(&written_process(&name, pid))));
    }
    Ok(in_its_quotes(&o.invoke(rt, "FullName", &[])?.text()))
}

/// Whether it is reached by a name of the map.
pub fn is_mapped(o: &dyn Object) -> bool {
    o.as_any().is::<Alias>()
}

/// How TestComplete writes the name of a control from the one that contains it, `WinFormsObject("save")`. In one of .NET without a name, by its class and its text.
pub fn written_name(rt: &Runtime, o: &Rc<dyn Object>) -> Res<String> {
    if !is_process(&**o) && let Place::Seen(n) = locate(rt, o)? && let Some(name) = seen::written_in_net(rt, n) {
        return Ok(name);
    }
    Ok(in_its_quotes(&o.invoke(rt, "Name", &[])?.text()))
}

/// A control that the inspector knows through UI Automation.
pub fn made_of_element(rt: &Runtime, e: &windows::Win32::UI::Accessibility::IUIAutomationElement) -> Res<Rc<dyn Object>> {
    Ok(Rc::new(seen::Control(seen::given(rt, e)?)))
}

/// Whether using a name does something in the program, instead of reading it.
pub fn does_something(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    ACTIONS.contains(&low.as_str()) || ["activate", "bringtofront", "clear", "close", "maximize", "minimize", "popupmenu", "position", "restore", "setfocus", "terminate", "validate"].contains(&low.as_str())
}

/// Something that may still come, once it is there; any other object, as it is.
pub fn arrived(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Rc<dyn Object>> {
    match o.as_any().downcast_ref::<Missing>() {
        Some(m) => m.arrived(rt),
        _ => Ok(o.clone()),
    }
}

/// `WaitWinFormsObject('Save', 5000)`: the same as without `Wait`, again until it is there or the time is over. The time goes the last.
const AWAITED: [&str; 9] = ["waitjavafxobject", "waitswingobject", "waitawtobject", "waitswtobject", "waitwinformsobject", "waituiaobject", "waitwpfobject", "waitvclobject", "waitwindow"];

fn awaited(rt: &Runtime, me: &dyn Object, low: &str, a: &[Value]) -> Res<Value> {
    let (args, time) = match a.split_last() {
        Some((t, rest)) if !rest.is_empty() && !t.is_text() => (rest, t.to_int()?.max(0) as u64),
        _ => (a, 0),
    };
    let limit = Instant::now() + rt.config.patient(Duration::from_millis(time));
    loop {
        rt.over()?;
        let Some(found) = attempt(me.invoke(rt, low.trim_start_matches("wait"), args), limit)? else {
            pause();
            continue;
        };
        if Instant::now() >= limit || !matches!(&found, Value::Obj(o) if o.as_any().is::<Missing>()) {
            return Ok(found);
        }
        pause();
    }
}

fn current(rt: &Runtime, o: &dyn Object) -> Res<Option<Place>> {
    // Whoever looks for a control is going to use it, in a step or in a comparison: the step before ends first.
    // `WaitProperty`, which looks at the program as it is, has already said that nothing is pending.
    finish(rt);
    seen::forget_refused(rt);
    let a = o.as_any();
    if let Some(x) = a.downcast_ref::<Alias>() {
        x.find(rt)
    } else if let Some(x) = a.downcast_ref::<Native>() {
        Ok(Some(Place::Delphi(x.0)).filter(|p| exists(rt, *p)))
    } else if let Some(x) = a.downcast_ref::<Unmapped>() {
        let from = match &x.from {
            From::Program(p) if !reach(rt, p, None)? => return Ok(None),
            From::Program(_) => None,
            From::Object(f) => match current(rt, &**f)? {
                Some(p) => Some(p),
                None => return Ok(None),
            },
        };
        if foreign(rt) {
            return match from { None => seen::named_form(rt, &x.name), Some(Place::Seen(n)) => seen::named_child(rt, n, &x.name).map(|v| if let Some(Value::Obj(o)) = v { o.as_any().downcast_ref::<seen::Control>().map(|c| Place::Seen(c.0)) } else { None }), _ => Ok(None) };
        }
        let found = search(rt, from, vec![(String::new(), x.name.clone())])?;
        if let Some(Place::Delphi(o)) = found {
            crate::filling::note(rt, &x.label, || shown(rt, x), o);
        }
        Ok(found)
    } else if let Some(x) = a.downcast_ref::<Window>() {
        Ok(Some(Place::Window(x.0)).filter(|p| exists(rt, *p)).map(|_| plain(rt, hwnd(x.0))))
    } else if let Some(x) = a.downcast_ref::<seen::Control>() {
        Ok(seen::exists(rt, x.0).then_some(Place::Seen(x.0)))
    } else if let Some(x) = a.downcast_ref::<fx::Control>() {
        Ok(fx::exists(rt, x.0).then_some(Place::Java(x.0)))
    } else {
        Ok(None)
    }
}

/// The name of an object as TestComplete gives it to a script, whatever its language: `Window("Edit", "", 1)`.
fn in_its_quotes(name: &str) -> String {
    name.replace("('", "(\"").replace("')", "\")").replace("', '", "\", \"").replace("',", "\",").replace(", '", ", \"")
}

/// Whether it is looked for by the name of its program, that may be opened again, and not in the very one in which it was found.
fn by_its_name(o: &dyn Object) -> bool {
    let a = o.as_any();
    a.is::<Alias>() || a.downcast_ref::<Unmapped>().is_some_and(|u| match &u.from { From::Program(_) => true, From::Object(f) => by_its_name(&**f) })
}

/// Waits for the object to exist.
fn locate(rt: &Runtime, o: &Rc<dyn Object>) -> Res<Place> {
    locate_ref(rt, &**o)
}

/// What takes the place of one that has been waited for, when that is wanted, or the error.
fn not_there(rt: &Runtime, o: &dyn Object) -> Res<Place> {
    if let Some(p) = o.as_any().downcast_ref::<Alias>().map(|a| heal::instead(rt, a)).transpose()?.flatten() {
        return Ok(p);
    }
    let open = rt.agent.borrow().as_ref().is_some_and(Agent::alive);
    lost(rt, &o.describe(), format!("{} does not exist{}", o.describe(), if open { not_seen(rt) } else { ": the application is not running".into() }))
}

fn locate_ref(rt: &Runtime, o: &dyn Object) -> Res<Place> {
    // One that was looked for and was not there yet is looked for again: by itself it never comes.
    if let Some(m) = o.as_any().downcast_ref::<Missing>() {
        return locate(rt, &m.arrived(rt)?);
    }
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    let mut turn = 0;
    loop {
        if turn == 5 {
            crate::status::action(|| format!("{} · waiting for it to exist", o.describe()));
        }
        rt.over()?;
        match attempt(current(rt, o), limit)? {
            Some(Some(p)) => return Ok(p),
            Some(None) => {}
            None => {
                pause();
                continue;
            }
        }
        // One that has ended does not come back by itself, but an alias is of any one that is opened.
        if Instant::now() > limit || gone(rt) && !by_its_name(o) {
            return not_there(rt, o);
        }
        turn += 1;
        pause();
    }
}

/// Writes down what the program wanted to open with other programs, when it is not left to.
pub fn note_held(rt: &Runtime) {
    if rt.config.settings.away.documents && rt.agent.borrow().as_ref().is_some_and(Agent::alive) {
        for d in ask(rt, vec![s("held")]).map(|v| v.list().to_vec()).unwrap_or_default() {
            rt.log.add(Level::Message, format!("the application wanted to open {}: it is not opened, because of --hold-documents", d.str()), "");
        }
    }
}

/// Closes the windows that a failed test left waiting for an answer, so that the next one does not
/// fail because of them. Only those: when nothing blocks the first window, it does nothing.
pub fn close_leftovers(rt: &Runtime) {
    if rt.agent.borrow().as_ref().is_none_or(|a| !a.alive()) {
        return;
    }
    close_menu(rt);
    let mut closed = 0;
    for attempt in 0..30 {
        // Front to back: the one that can be used is the last one opened.
        let open: Vec<_> = windows_of(rt, None).into_iter().map(|h| (h, unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(h).as_bool() })).collect();
        if open.iter().all(|(_, enabled)| *enabled) {
            break;
        }
        let Some((front, _)) = open.iter().find(|(_, enabled)| *enabled) else { break };
        // Some do not obey the first way.
        if attempt % 2 == 0 {
            post(*front, WM_CLOSE, 0, 0);
        } else {
            post(*front, WM_KEYDOWN, 27, 1);
            post(*front, WM_KEYUP, 27, 0xC000_0001u32 as i32 as isize);
        }
        settle(rt);
        if !unsafe { IsWindowVisible(*front).as_bool() } {
            closed += 1;
        }
    }
    if closed > 0 {
        rt.log.add(Level::Message, format!("the test left windows open: closing {closed}"), "");
    }
}

/// Windows' own "Open" dialog: the name goes in its edit box and then its main button.
fn open_file(rt: &Runtime, p: Place, path: &str) -> Res<()> {
    let dialog = describe(rt, p)?.window;
    let edit = pick_window(windows_of(rt, Some(dialog)), "Edit", None, 1).ok_or_else(|| Flow::Error("the window has no box for the name of the file".into()))?;
    set_text(rt, Place::Window(edit.0 as isize), path)?;
    post(dialog, WM_COMMAND, IDOK.0 as usize, 0);
    settle(rt);
    Ok(())
}

/// Vertical scroll bar of a control.
struct VScroll(isize);

impl Object for VScroll {
    fn describe(&self) -> String {
        "VScroll".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        fail(format!("VScroll.{name} is not implemented"))
    }
    fn assign(&self, rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        if !name.eq_ignore_ascii_case("pos") {
            return fail(format!("VScroll.{name} is not implemented"));
        }
        // 4: position of the thumb; 8: end of the movement.
        post(hwnd(self.0), WM_VSCROLL, (value.to_int()? as u16 as usize) << 16 | 4, 0);
        post(hwnd(self.0), WM_VSCROLL, 8, 0);
        settle(rt);
        Ok(())
    }
}

/// Action of a keyword test: a method call, or an assignment when it names a property.
pub fn act(rt: &Runtime, o: &Rc<dyn Object>, method: &str, args: &[Value]) -> Res<Value> {
    let properties = ["wtext", "text", "checked", "date", "itemindex", "wstate", "enabled", "pos", "wvalue", "wdate", "wtime"];
    if args.len() == 1 && properties.contains(&method.to_ascii_lowercase().as_str()) {
        return o.assign(rt, method, &[], args[0].clone()).map(|_| Value::Empty);
    }
    o.invoke(rt, method, args)
}

/// What a script or a step gets with a name that an object does not have, `Form.save`. In .NET it may be something directly inside with that name, and in any program it is waited for as
/// any other object, as TestComplete does: the window or the control may not be there yet. Only for who writes that name, and not when properties are read or looked for.
pub fn awaited_member(rt: &Runtime, o: &Rc<dyn Object>, name: &str, a: &[Value]) -> Res<Option<Value>> {
    let program = match o.as_any().downcast_ref::<Alias>() {
        Some(a) if rt.project.map.is_process(a.0) => Some(Process { name: process_name(rt, a.0), pid: None, index: 1 }),
        _ => o.as_any().downcast_ref::<Process>().map(|p| Process { name: p.name.clone(), pid: p.pid, index: p.index }),
    };
    let named = || -> Res<Option<Value>> {
        if !a.is_empty() || !foreign(rt) {
            return Ok(None);
        }
        if let Some(p) = &program {
            return if p.reach(rt).is_ok() { Ok(seen::named_form(rt, name)?.map(made)) } else { Ok(None) };
        }
        if let Some(i) = o.as_any().downcast_ref::<wpf::Inner>() {
            return wpf::named(rt, i.from(), name);
        }
        if let Some(Place::Seen(n)) = current(rt, &**o)? { seen::named_child(rt, n, name) } else { Ok(None) }
    };
    if let Some(p) = &program {
        let _ = p.reach(rt);
    }
    // What is asked while it is stopped is answered at once.
    let limit = Instant::now() + if crate::absent::stopped(rt) { Duration::ZERO } else { rt.config.patient(rt.config.auto_wait.get()) };
    loop {
        let looked = attempt(named(), limit)?;
        if let Some(Some(found)) = looked {
            return Ok(Some(found));
        }
        if looked.is_some() && (Instant::now() >= limit || gone(rt) && !by_its_name(&**o)) {
            return Ok(None);
        }
        rt.over()?;
        pause();
        match o.invoke(rt, name, a) {
            Err(Flow::Error(why)) if crate::absent::lacks(&why, name) => {}
            // What does something is not done again: it may have been done.
            other if ACTIONS.iter().any(|x| x.eq_ignore_ascii_case(name)) => return other.map(Some),
            other => if let Some(given) = attempt(other, limit)? {
                return Ok(Some(given));
            },
        }
    }
}

/// Whether what an object does not have is said as of a program: also a panel of WPF.
pub fn has_members(o: &dyn Object) -> bool {
    of_program(o) || o.as_any().is::<wpf::Inner>()
}

/// Property given as text in a checkpoint: `Caption`, `Cells[0, 1]`, `Items.Count`.
pub fn read_property(rt: &Runtime, o: &Rc<dyn Object>, property: &str) -> Res<Value> {
    let mut at = Value::Obj(o.clone());
    let mut rest = property.trim();
    while !rest.is_empty() {
        let end = rest.find(['.', '[', '(']).unwrap_or(rest.len());
        let name = rest[..end].trim();
        rest = &rest[end..];
        let mut args = Vec::new();
        if let Some(open) = rest.chars().next().filter(|c| *c != '.') {
            let close = rest.find(if open == '[' { ']' } else { ')' }).ok_or_else(|| Flow::Error(format!("propiedad '{property}' mal escrita")))?;
            args = rest[1..close].split(',').map(str::trim).filter(|a| !a.is_empty()).map(|a| {
                a.parse().map(Value::Int).unwrap_or_else(|_| Value::str(a.trim_matches(['\'', '"'])))
            }).collect();
            rest = &rest[close + 1..];
        }
        rest = rest.strip_prefix('.').unwrap_or(rest);
        at = match at {
            Value::Obj(o) => o.invoke(rt, name, &args)?,
            v => crate::host::value_member(&v, name).ok_or_else(|| Flow::Error(format!("'{property}' does not exist")))?,
        };
    }
    Ok(at)
}

fn wait_property(rt: &Runtime, o: &dyn Object, args: &[Value]) -> Res<Value> {
    let [name, wanted, ..] = args else { return fail("WaitProperty needs a property and a value") };
    let time = args.get(2).map(|v| v.to_int()).transpose()?.filter(|t| *t >= 0).map_or(rt.config.patient(rt.config.auto_wait.get()), |t| Duration::from_millis(t as u64));
    crate::status::action(|| format!("{} · waiting for {}", o.describe(), name.text()));
    // It looks at the program as it is, without waiting for it to finish with the step before: it may be asked about
    // something that lasts very little.
    rt.unsettled.set(false);
    let r = awaited_property(rt, o, &name.text(), wanted, time);
    // What has just appeared may not be ready yet: whoever uses it waits for the program.
    rt.unsettled.set(true);
    r
}

/// Window class of a form of the map, when what is asked about it is whether it can be seen.
fn form_to_see<'a>(rt: &'a Runtime, o: &dyn Object, name: &str, wanted: &Value) -> Option<&'a str> {
    let asked = ["exists", "visible", "visibleonscreen"].iter().any(|p| name.eq_ignore_ascii_case(p)) && wanted.same(&Value::Bool(true));
    let node = o.as_any().downcast_ref::<Alias>().filter(|_| asked)?.0;
    match rt.project.map.chain(node)[..] {
        [_, form] => form.get("ClassName"),
        _ => None,
    }
}

/// A property is of an object that is there: first it is waited for as in any other use of it, and without it that is an error and not an answer. The time of the property begins then.
/// Whether it exists is only asked for that time; a step waits for the object before, as in TestComplete.
fn awaited_property(rt: &Runtime, o: &dyn Object, name: &str, wanted: &Value, time: Duration) -> Res<Value> {
    let begun = Instant::now();
    let (exists, comes) = (name.eq_ignore_ascii_case("exists"), rt.config.patient(rt.config.auto_wait.get()));
    let mut found = false;
    let mut limit = begun + if !exists { time.max(comes) } else if wanted.same(&Value::Bool(true)) && !crate::absent::goes_on(rt) { comes + time } else { time };
    let form = form_to_see(rt, o, name, wanted);
    loop {
        // In the middle of something the program answers when it ends, and a progress window is no longer there by
        // then. Windows knows which ones are open: Delphi gives them the name of their class.
        if let Some(class) = form.filter(|_| Instant::now() < limit && ask(rt, vec![s("idle")]).is_ok_and(|v| v == Val::Bool(false))) {
            if windows_of(rt, None).iter().any(|h| window_class(*h).eq_ignore_ascii_case(class)) {
                return Ok(Value::Bool(true));
            }
            rt.over()?;
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        // An object that does not exist yet has no properties: keep waiting.
        rt.over()?;
        // When it has not been possible to look, it is not known that it is not there.
        let Some(place) = attempt(current(rt, o), limit)? else {
            pause();
            continue;
        };
        let ended = gone(rt) && !by_its_name(o);
        if !exists && !found && (place.is_some() || ended || Instant::now() >= begun + comes) {
            if place.is_none() {
                not_there(rt, o)?;
            }
            (found, limit) = (true, Instant::now() + time);
        }
        let now = match place {
            None if exists => Ok(Value::Bool(false)),
            None => fail("does not exist"),
            Some(p) => member(rt, o, p, name, &[]),
        };
        if now.is_ok_and(|v| v.same(wanted)) {
            return Ok(Value::Bool(true));
        }
        // Without the program nothing is going to change, but for an alias, that is of any one that is opened.
        if ended || Instant::now() >= limit {
            if place.is_none() {
                doubted(rt, &o.describe());
            }
            return Ok(Value::Bool(false));
        }
        // More often at the beginning.
        if begun.elapsed() < Duration::from_secs(3) { std::thread::sleep(Duration::from_millis(20)) } else { pause() }
    }
}

/// What the status window shows: only what takes time or changes something.
fn show_action(me: &dyn Object, name: &str) {
    let low = name.to_ascii_lowercase();
    if ["click", "dblclick", "settext", "keys", "select", "close", "clear", "drag", "hover", "set", "mousewheel"].iter().any(|p| low.starts_with(p)) {
        crate::status::action(|| format!("{} · {name}", me.describe()));
    }
}

/// Members that do something in the program, as somebody using it would.
const ACTIONS: [&str; 22] = [
    "openfile", "dblclickitem", "click", "clickr", "clickm", "dblclick", "dblclickr", "clickitem", "clickitemr", "selectitem", "clickitemxy", "clicktab", "clickcell", "clickcellr", "dblclickcell",
    "clickbutton", "setchecked", "settext", "keys", "drag", "hovermouse", "mousewheel",
];

/// Whether an action is done here, or only a program that has it of its own may do it: then it is not known that it has been done until it is.
fn done_here(p: Place, low: &str, a: &[Value]) -> bool {
    match low {
        "clickm" | "dblclickr" => false,
        "clickitemr" => matches!(p, Place::Java(_)),
        "dblclickitem" | "clickcellr" => matches!(p, Place::Seen(_) | Place::Java(_)),
        "close" => a.len() <= 1,
        _ => true,
    }
}

/// Writes it down with its picture, when they are wanted for each step.
pub fn note(rt: &Runtime, me: &dyn Object, place: Option<Placed>, name: &str, a: &[Value]) {
    let low = name.to_ascii_lowercase();
    if !ACTIONS.contains(&low.as_str()) && !["close", "setfocus", "activate"].contains(&low.as_str()) {
        return;
    }
    if let ("clickbutton" | "setchecked", Some(Placed(Place::Java(n)))) = (low.as_str(), place) && let Some(class) = fx::own_button(rt, n) && rt.told.borrow_mut().insert(class.clone()) {
        rt.log.add(Level::Warning, format!("TestComplete does not find {name} in {}: its class, {class}, is not one of Java", shown(rt, me)), "It knows a control by the name of its class, and not by the one that it extends, unless Object Mapping, in the properties of its project, has that class as a button. Click does in both.");
    }
    // TestComplete does not say anything of a window that already has the focus.
    if low == "activate" && place.and_then(|p| describe(rt, p.0).ok()).is_some_and(|s| unsafe { GetAncestor(s.window, GA_ROOT) == windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }) {
        return;
    }
    // TestComplete does not press it, and it is not something that was done.
    if let ("clicktab", Some(Placed(Place::Java(n))), Some(wanted)) = (low.as_str(), place, a.first()) && let Some(tab) = fx::tab_is_there(rt, n, wanted) {
        rt.log.as_testcomplete(|| Some(crate::said::tab_is_there(&tab)));
        return rt.note(Level::Message, format!("the tab '{tab}' is already selected"), "");
    }
    rt.action(|| {
        let place = place.map(|p| p.0);
        // What is typed is said, unless the box hides it.
        let typed = ["settext", "keys"].contains(&low.as_str());
        let said = if typed && place.is_none_or(|p| hides(rt, p)) { "…".into() } else { a.iter().map(Value::text).collect::<Vec<_>>().join(", ") };
        let text = format!("{}.{name}{}", shown(rt, me), if said.is_empty() { String::new() } else { format!("({said})") });
        let spot = place.and_then(|p| describe(rt, p).ok()).filter(|s| s.width > 0 && s.height > 0);
        // Only these take a point as their first values.
        let points = ["click", "clickr", "clickm", "dblclick", "dblclickr", "drag", "hovermouse"].contains(&low.as_str());
        let given = points.then(|| Some((a.first()?.to_int().ok()? as i32, a.get(1)?.to_int().ok()? as i32))).flatten();
        let point = spot.as_ref().filter(|_| points).map(|s| given.unwrap_or((s.width / 2, s.height / 2)));
        let keys = match a.get(2).and_then(|k| k.to_int().ok()).filter(|_| points && low != "drag").unwrap_or(0) {
            0 => "without any key".to_string(),
            k => format!("with {}", [(0x2000, "Shift"), (0x4000, "Ctrl"), (0x8000, "Alt")].iter().filter(|m| k & m.0 != 0).map(|m| m.1).collect::<Vec<_>>().join("+")),
        };
        let mut detail = point.map_or(String::new(), |(x, y)| format!("At the point ({x}, {y}) of the object, {keys}.\n\n"));
        detail += &format!("Object:\n{}", full_name(rt, me));
        let mark = spot.map(|s| crate::report::Mark { area: [s.x, s.y, s.x + s.width, s.y + s.height], point: point.map(|(x, y)| (s.x + x, s.y + y)) });
        let sort = place.map_or("", |p| sort_for_log(rt, p));
        let state = a.first().filter(|_| ["clickbutton", "setchecked"].contains(&low.as_str())).and_then(|v| v.to_int().ok());
        let same = state.zip(place).is_some_and(|(s, p)| checked(rt, p).is_ok_and(|n| (n != 0) == (s != 0)));
        let already = state.filter(|_| same).and_then(|s| crate::said::already(sort, s != 0));
        let window = place.filter(|_| ["close", "activate"].contains(&low.as_str())).and_then(|p| describe(rt, p).ok()).map(|s| {
            let title = window_text(s.window);
            if low == "close" { crate::said::closed(&title) } else { crate::said::activated(&title) }
        });
        let phrase = already.or(window).or_else(|| crate::said::action(sort, &low, a, &said));
        crate::report::Action { text, detail, mark, said: phrase }
    });
}

/// What a control is, for the sentences of TestComplete, that tells the radio buttons apart.
fn sort_for_log(rt: &Runtime, p: Place) -> &'static str {
    let Place::Delphi(o) = p else {
        let list = || matches!(p, Place::Seen(n) if seen::element(rt, n).is_ok_and(|e| seen::sort(&e) == "List"));
        let own = if let Place::Java(n) = p && !fx::javafx(rt, n) { fx::sort_for_log(rt, n) } else { "" };
        let of_windows = describe(rt, p).map(|s| window_class(s.window)).unwrap_or_default();
        return match () {
            _ if !own.is_empty() => own,
            _ if is(rt, p, &[Kind::Combo]) => "combo",
            _ if of_windows.contains("SysListView32") => "list view",
            _ if list() => "list",
            _ if of_windows.contains("ToolbarWindow32") => "tool bar",
            _ => "",
        };
    };
    // It costs some questions to the program: only when that log is written.
    if rt.log.keeper.borrow().is_none() {
        return "";
    }
    match sort_of(rt, o) {
        "button" if ask(rt, vec![s("inherits"), Val::Obj(o), s("TRadioButton")]).is_ok_and(|v| v == Val::Bool(true)) => "radio",
        sort => sort,
    }
}

/// Where an object is, for the log.
#[derive(Clone, Copy)]
pub struct Placed(Place);

/// Whether a box shows something else instead of what is typed in it.
fn hides(rt: &Runtime, p: Place) -> bool {
    match p {
        Place::Delphi(o) => get(rt, o, "PasswordChar", &[]).is_ok_and(|v| !["", "\0", "#0", "0"].contains(&v.text().as_str())),
        Place::Seen(n) => seen::hides(rt, n),
        Place::Java(n) => fx::hides(rt, n),
        Place::Window(h) => window_class(hwnd(h)).eq_ignore_ascii_case("Edit") && unsafe { GetWindowLongW(hwnd(h), GWL_STYLE) } & ES_PASSWORD != 0,
    }
}

/// The alias of an object and how it is reached without it, as TestComplete says it.
fn full_name(rt: &Runtime, me: &dyn Object) -> String {
    name_with(rt, me, "")
}

/// The same with what goes after it, as `.StripMainMenu`.
fn name_with(rt: &Runtime, me: &dyn Object, member: &str) -> String {
    let path = path_of(rt, me).map(|p| format!("Sys.{}{member}", in_the_same_quotes(p).join(".")));
    match path {
        Some(p) if me.as_any().is::<Alias>() => format!("{}{member}\n({p})", me.describe()),
        Some(p) => p,
        None => me.describe() + member,
    }
}

/// How an object is called in the log: by its alias or, without one, by how it is reached. Never by its number, that changes
/// in each run.
pub fn shown(rt: &Runtime, me: &dyn Object) -> String {
    fn numbered(me: &dyn Object) -> bool {
        let any = me.as_any();
        any.is::<Native>() || any.is::<Window>() || any.is::<seen::Control>() || any.is::<fx::Control>() || any.downcast_ref::<Unmapped>().is_some_and(|x| matches!(&x.from, From::Object(o) if numbered(&**o)))
    }
    if numbered(me) { full_name(rt, me) } else { me.describe() }
}

/// Each object from its process, as TestComplete names them: `Process('p')`, `VCLObject('MainForm')`... Nothing when it is
/// not a control nor a window, or when it has no name.
fn path_of(rt: &Runtime, me: &dyn Object) -> Option<Vec<String>> {
    let any = me.as_any();
    if let Some(alias) = any.downcast_ref::<Alias>() {
        // The map says the type of one, and not how it is called: that is known once it is found.
        let chain = rt.project.map.chain(alias.0);
        if chain.iter().any(|n| n.is_by_type()) && let Ok(Some(Place::Seen(n))) = alias.find(rt) && let Some(path) = path_of(rt, &seen::Control(n)) {
            return Some(path);
        }
        return Some(rt.project.map.chain(alias.0).iter().map(|n| match (n.get("ProcessName"), n.component(), n.get("WndClass")) {
            (Some(p), ..) => format!("Process('{p}')"),
            _ if n.is_java() => fx::named_in_map(rt, n),
            _ if n.accessible().is_some() => {
                let (kind, id) = n.accessible().unwrap();
                format!("{}('{id}')", match kind { "WinFormsControlName" => "WinFormsObject", "ObjectIdentifier" => "UIAObject", k if TYPES.contains(&k) => "Control", _ => "WPFObject" })
            }
            (_, Some(c), _) => format!("VCLObject('{c}')"),
            (_, _, Some(w)) => format!("Window('{w}', '{}', {})", n.get("WndCaption").unwrap_or(""), n.get("Index").unwrap_or("1")),
            _ => n.name.clone(),
        }).collect());
    }
    if let Some(x) = any.downcast_ref::<Unmapped>() {
        if foreign(rt) && let Ok(Some(Place::Seen(n))) = current(rt, x) {
            return path_of(rt, &seen::Control(n));
        }
        let mut path = match &x.from {
            From::Program(p) => vec![format!("Process('{p}')")],
            From::Object(o) => path_of(rt, &**o)?,
        };
        path.push(format!("VCLObject('{}')", x.name));
        return Some(path);
    }
    let pid = rt.agent.borrow().as_ref().map(|a| a.pid)?;
    let process = || Some(written_process(process::name_of(&process::all().into_iter().find(|p| p.0 == pid)?.1), pid));
    if let Some(x) = any.downcast_ref::<seen::Control>() {
        let mut path = seen::path(rt, x.0)?;
        path.insert(0, process()?);
        return Some(path);
    }
    if let Some(x) = any.downcast_ref::<fx::Control>() {
        let mut path = fx::path(rt, x.0)?;
        path.insert(0, process()?);
        return Some(path);
    }
    let mut path = Vec::new();
    let mut at = if let Some(x) = any.downcast_ref::<Window>() {
        let mut h = hwnd(x.0);
        // Up to the first one that is a control of Delphi.
        loop {
            let parent = unsafe { GetAncestor(h, GA_PARENT) };
            let top = parent.is_invalid() || parent == unsafe { GetDesktopWindow() };
            let (class, caption) = (window_class(h), window_text(h));
            let near = windows_of(rt, (!top).then_some(parent));
            let same = near.iter().take_while(|w| **w != h).filter(|w| window_class(**w) == class && window_text(**w) == caption).count();
            path.push(format!("Window('{class}', '{caption}', {})", same + 1));
            if top {
                break None;
            }
            if let Ok(Val::Obj(o)) = ask(rt, vec![s("control"), Val::Int(parent.0 as i64)]) {
                break Some(o);
            }
            h = parent;
        }
    } else {
        let o = any.downcast_ref::<Native>()?.0;
        if !is(rt, Place::Delphi(o), &[Kind::Control]) {
            return None;
        }
        Some(o)
    };
    while let Some(o) = at {
        path.push(format!("VCLObject('{}')", get(rt, o, "Name", &[]).ok().map(|n| n.text()).filter(|n| !n.is_empty())?));
        at = get(rt, o, "Parent", &[]).ok().and_then(native);
    }
    path.push(process()?);
    path.reverse();
    Some(path)
}

/// Those of WinForms come as TestComplete writes them, `WinFormsObject("save")`: then, all that contains them goes in the same way.
fn in_the_same_quotes(mut path: Vec<String>) -> Vec<String> {
    let in_forms = |p: &String| p.starts_with("WinFormsObject(\"") || p.starts_with("WPFObject(\"");
    if path.iter().any(in_forms) {
        path.iter_mut().filter(|p| !in_forms(p)).for_each(|p| *p = in_its_quotes(p));
    }
    path
}

/// `Name` and `FullName`, that a test can write in its log or compare.
fn name_of(rt: &Runtime, me: &dyn Object, full: bool) -> Option<String> {
    let path = in_the_same_quotes(path_of(rt, me)?);
    if full { Some(format!("Sys.{}", path.join("."))) } else { path.last().cloned() }
}

/// Members that work on anything located, with TestComplete's names; then, Delphi's own.
/// Members about what a control has inside, which only the control itself knows.
const CONTENTS: [&str; 14] = [
    "ClickItem", "SelectItem", "ClickItemXY", "wItem", "wItemCount", "wItemList", "wFocus", "ClickTab", "ClickCell", "DblClickCell", "ClickButton", "SetChecked",
    "wState", "wChecked",
];

/// After each action, the pause that the project wants or, when it is longer, what is left of the least that an action lasts. All that has happened since
/// the action before counts, as what the program has taken to attend it: in one that is slow nothing is added.
fn rest(rt: &Runtime) {
    let given = rt.options.borrow().get("delay").and_then(|v| v.to_int().ok()).map(|ms| Duration::from_millis(ms.max(0) as u64));
    let wanted = given.or(rt.config.playback.map(|p| p.delay)).map_or(Duration::ZERO, |d| rt.config.patient(d));
    // The real mouse is seen.
    let pace = if hand::real(rt) { Duration::ZERO } else { rt.config.settings.pace };
    let left = rt.rested.get().map_or(Duration::ZERO, |last| pace.saturating_sub(last.elapsed()));
    let pause = wanted.max(left);
    if !pause.is_zero() {
        std::thread::sleep(pause);
    }
    rt.rested.set(Some(Instant::now()));
}

fn member(rt: &Runtime, me: &dyn Object, p: Place, name: &str, a: &[Value]) -> Res<Value> {
    // Also of one whose program has ended: that is known there.
    if name.eq_ignore_ascii_case("waitproperty") {
        return wait_property(rt, me, a);
    }
    let done = member_now(rt, me, p, name, a);
    let low = name.to_ascii_lowercase();
    // A text is not typed: it is put there.
    if done.is_ok() && low != "settext" && (ACTIONS.contains(&low.as_str()) || ["close", "activate", "maximize", "minimize", "restore"].contains(&low.as_str())) {
        rest(rt);
    }
    done
}

/// `Validate`, that does nothing by itself: whoever answers `OnValidate` looks at the object. When nobody does, nothing has been looked at.
fn validate(rt: &Runtime, name: &str, o: Value, a: &[Value]) {
    if rt.answers("OnValidate") {
        rt.tell("OnValidate", &[("Obj", o), ("VParams", a.first().cloned().unwrap_or(Value::Empty))]);
    } else {
        rt.log.add(Level::Warning, format!("{name}.Validate: nothing answers the event OnValidate in the project, and nothing has been validated"), "");
    }
}

fn member_now(rt: &Runtime, me: &dyn Object, p: Place, name: &str, a: &[Value]) -> Res<Value> {
    let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Empty);
    let int = |i: usize| a.get(i).map_or(Ok(0), |v| v.to_int());
    // Clicks without coordinates, or with -1, go to the centre.
    let point = || -> Res<Option<(i32, i32)>> {
        Ok(match (a.first(), a.get(1)) {
            (Some(x), Some(y)) if x.to_int()? >= 0 && y.to_int()? >= 0 => Some((x.to_int()? as i32, y.to_int()? as i32)),
            _ => None,
        })
    };
    let done = |r: Res<()>| r.map(|_| Value::Empty);
    // A control mapped by its window is as any other when it is of Delphi.
    let p = match p {
        Place::Window(h) if CONTENTS.iter().any(|c| name.eq_ignore_ascii_case(c)) => match ask(rt, vec![s("control"), Val::Int(h as i64)]) {
            Ok(Val::Obj(o)) => Place::Delphi(o),
            _ => p,
        },
        p => p,
    };
    show_action(me, name);
    let low = name.to_ascii_lowercase();
    // One of the program that is called so is only its own when the project does not follow the event.
    if low == "validate" && (rt.answers("OnValidate") || !matches!(p, Place::Delphi(_) | Place::Java(_))) {
        validate(rt, &me.describe(), made(p), a);
        return Ok(Value::Empty);
    }
    // The message of this, when it has been written.
    let mut noted = None;
    if !name.eq_ignore_ascii_case("waitproperty") {
        finish(rt);
        if !rt.again.get() && done_here(p, &low, a) {
            let_do(rt, p, &low, a)?;
            rt.log.written.set(None);
            note(rt, me, Some(Placed(p)), name, a);
            noted = rt.log.written.get();
        }
    }
    if let Place::Seen(n) = p {
        if let Some(r) = seen::member(rt, n, &low, a) {
            return r;
        }
    }
    if let Place::Java(n) = p {
        if let Some(r) = fx::member(rt, me, n, &low, a) {
            return r;
        }
    }
    match low.as_str() {
        "exists" => return Ok(Value::Bool(true)),
        "waitproperty" => return wait_property(rt, me, a),
        "picture" => return part_of(picture_at(rt, p, None)?, a),
        // One of Delphi has its own.
        "handle" if !matches!(p, Place::Delphi(_)) => return describe(rt, p).map(|s| Value::Int(s.window.0 as i64)),
        "findall" | "findallchildren" | "findex" | "findchildex" | "waitchild" => {
            // How `WaitChild` finds one that is not shown has not been measured.
            let all = || if low == "waitchild" { below(rt, Some(p)) } else { searched_in(rt, p) };
            return looking::looked(rt, &low, a, || object_of(p), || Ok(all()?.into_iter().filter_map(object_of).collect())).unwrap_or(Ok(Value::Empty));
        }
        "childcount" => return counted(rt, p).map(|all| Value::Int(all.len() as i64)),
        "child" => {
            let i = a.first().map_or(Ok(0), Value::to_int)?;
            let all = counted(rt, p)?;
            return Ok(usize::try_from(i).ok().and_then(|i| all.get(i).copied()).map_or_else(|| missing(format!("{}.Child({i})", me.describe())), made));
        }
        "mappedname" => return Ok(Value::str(me.describe())),
        "fullname" => return Ok(Value::str(name_of(rt, me, true).unwrap_or_else(|| me.describe()))),
        // What is not a control has the name that Delphi gives it.
        "name" if a.is_empty() => {
            if let Some(name) = name_of(rt, me, false) {
                return Ok(Value::str(name));
            }
        }
        "visible" | "visibleonscreen" => {
            // Components without a window (menu items) keep their own meaning of Visible.
            if low == "visibleonscreen" || matches!(p, Place::Window(_) | Place::Seen(_) | Place::Java(_)) || is(rt, p, &[Kind::Control]) {
                let spot = describe(rt, p)?;
                return Ok(Value::Bool(if low == "visible" { spot.visible } else { spot.on_screen() }));
            }
        }
        // Whether it would have the keyboard with the program in front: here it runs behind other programs,
        // and Windows says that none of its windows is active.
        "active" if is(rt, p, &[Kind::Form]) => {
            let window = describe(rt, p)?.window;
            let front = windows_of(rt, None).into_iter().find(|h| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(*h) }.as_bool());
            return Ok(Value::Bool(front == Some(window)));
        }
        "refresh" | "refreshmappinginfo" => return Ok(Value::Empty),
        "popupmenu" => {
            disabled(rt, p);
            return Ok(popup_menu(rt, p)?.map_or_else(|| missing(format!("{}.PopupMenu", me.describe())), Value::obj));
        }
        "click" if is(rt, p, &[Kind::MenuItem]) => {
            let Place::Delphi(o) = p else { unreachable!() };
            return done(later(rt, o, "Click", &[]));
        }
        "click" => return done(click(rt, p, point()?, LEFT, false, int(2)?)),
        "clickr" => return done(click(rt, p, point()?, RIGHT, false, int(2)?)),
        "dblclick" => return done(click(rt, p, point()?, LEFT, true, int(2)?)),
        "hovermouse" => {
            let spot = ready(rt, p)?;
            let (x, y) = point()?.unwrap_or((spot.width / 2, spot.height / 2));
            if hand::real(rt) {
                hand::hover(rt, spot.window, (spot.x + x, spot.y + y))?;
                settle(rt);
                return Ok(Value::Empty);
            }
            let mut to = POINT { x: spot.x + x, y: spot.y + y };
            let _ = unsafe { ScreenToClient(spot.window, &mut to) };
            post(spot.window, WM_MOUSEMOVE, 0, ((to.y as u16 as isize) << 16) | to.x as u16 as isize);
            settle(rt);
            return Ok(Value::Empty);
        }
        "clickbutton" => {
            // With a state, only when it is not already in it.
            if a.is_empty() || checked(rt, p)? != int(0)? {
                click(rt, p, None, LEFT, false, 0)?;
            }
            return Ok(Value::Empty);
        }
        "setchecked" => {
            if (checked(rt, p)? != 0) != arg(0).truthy()? {
                click(rt, p, None, LEFT, false, 0)?;
            }
            return Ok(Value::Empty);
        }
        "wvalue" if a.is_empty() => {
            if let Some(v) = given::number(rt, p) {
                return v;
            }
        }
        "wdate" | "wtime" => {
            if let Some(v) = given::date(rt, p, low == "wtime") {
                return v;
            }
            if let Place::Delphi(o) = p {
                return get(rt, o, &low[1..], &[]);
            }
        }
        "wstate" | "wchecked" => return checked(rt, p).map(|n| if low == "wstate" { Value::Int(n) } else { Value::Bool(n != 0) }),
        "keys" => return done(keys(rt, p, &crate::secret::typed(&arg(0))?)),
        "settext" => return done(set_text(rt, p, &crate::secret::typed(&arg(0))?)),
        // In Delphi controls it is a method of their own, that also works when they are disabled.
        "clear" if matches!(p, Place::Window(_) | Place::Seen(_) | Place::Java(_)) => return done(set_text(rt, p, "")),
        "setfocus" | "activate" | "bringtofront" => return done(focus(rt, p)),
        // What is marked in a text box.
        "wselection" if is(rt, p, &[Kind::Edit]) => match p {
            Place::Delphi(o) => return get(rt, o, "SelText", &[]),
            Place::Java(n) => return fx::property(rt, me, n, if fx::made(rt, n) == crate::java::Made::Swt { "selectionText" } else { "selectedText" }, &[]),
            Place::Seen(n) => if let Some(t) = seen::marked(rt, n)? {
                return Ok(Value::str(t));
            },
            Place::Window(_) => {}
        },
        "wtext" | "gettext" => {
            return match p {
                Place::Delphi(o) => get(rt, o, "Text", &[]),
                Place::Window(h) => Ok(Value::str(written(hwnd(h)))),
                Place::Seen(_) => unreachable!("seen::member"),
                Place::Java(n) => fx::property(rt, me, n, name, a),
            };
        }
        "wndcaption" => return Ok(Value::str(window_text(describe(rt, p)?.window))),
        "wndclass" => return Ok(Value::str(window_class(describe(rt, p)?.window))),
        "clickitem" | "selectitem" => return done(select_item(rt, p, &arg(0), int(1).unwrap_or(0))),
        "clickitemxy" => {
            ready(rt, p)?;
            let _ = focus(rt, p);
            let i = awaited_item(rt, p, &arg(0))?;
            let spot = ready(rt, p)?;
            if is(rt, p, &[Kind::ListBox]) {
                send(spot.window, LB_SETTOPINDEX, i, 0);
            }
            let (l, t, _, _) = rect(rt, spot.window, LB_GETITEMRECT, i)?;
            let mut at = POINT { x: l + int(1)? as i32, y: t + int(2)? as i32 };
            let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(spot.window, &mut at) };
            return done(click(rt, p, Some((at.x - spot.x, at.y - spot.y)), LEFT, false, int(3)?));
        }
        "witemcount" => return Ok(Value::Int(items(rt, p)?.len() as i64)),
        // Each kind of control has its usual separator (`wListSeparator`).
        "witemlist" => return Ok(Value::str(items(rt, p)?.join(if is(rt, p, &[Kind::ListBox]) || matches!(p, Place::Java(n) if fx::swing(rt, n)) { "|" } else { "\r\n" }))),
        "witem" => {
            // In a list with columns, the text of one of them.
            let cell = match (p, a.get(1)) {
                (Place::Seen(n), Some(column)) => seen::cell_of_list(rt, n, &arg(0), column)?,
                (Place::Java(n), Some(column)) => fx::cell_of_list(rt, n, &arg(0), column)?,
                _ => None,
            };
            if let Some(text) = cell {
                return Ok(Value::str(text));
            }
            let list = items(rt, p)?;
            // The text of an item is its first column, and there is no other one.
            if let Some(column) = a.get(1).filter(|c| !c.to_int().is_ok_and(|c| c == 0)) {
                return fail(format!("the control has no columns: there is no column '{}'", column.text()));
            }
            return list.get(int(0)? as usize).map(Value::str).ok_or_else(|| Flow::Error("the item is not in the list".into()));
        }
        "wselecteditem" => {
            let Place::Delphi(o) = p else { return fail("list of another kind of application, not implemented") };
            return get(rt, o, "ItemIndex", &[]);
        }
        "clicktab" => return done(click_tab(rt, p, &arg(0))),
        "clickcell" | "dblclickcell" => return done(click_cell(rt, p, Some(&arg(0)), &arg(1), low == "dblclickcell", int(2)?)),
        "clickcolumnheader" => return done(click_cell(rt, p, None, &arg(0), false, int(1)?)),
        "wrowcount" | "wcolumncount" => {
            let Place::Delphi(o) = p else { return fail("grid of another kind of application, not implemented") };
            return if low == "wrowcount" { row_count(rt, o).map(Value::Int) } else { Ok(Value::Int(get(rt, o, "ColCount", &[])?.to_int()? - origin(rt, o)?.1)) };
        }
        "wvalue" => {
            let Place::Delphi(o) = p else { return fail("grid of another kind of application, not implemented") };
            let (row, column) = origin(rt, o)?;
            return get(rt, o, "Cells", &[Value::Int(int(1)? + column), Value::Int(int(0)? + row)]);
        }
        "close" if a.len() <= 1 => {
            not_blocked(rt, p)?;
            let window = describe(rt, p)?.window;
            let (title, time) = (window_text(window), a.first().map_or(Ok(CLOSING_WINDOW), Value::to_int)?.max(0) as u64);
            post(window, WM_CLOSE, 0, 0);
            let limit = Instant::now() + rt.config.patient(Duration::from_millis(time));
            let open = || unsafe { IsWindow(Some(window)).as_bool() && IsWindowVisible(window).as_bool() };
            while open() && Instant::now() < limit {
                rt.over()?;
                pause();
            }
            let stays = open();
            settle(rt);
            if stays {
                let text = format!("{}.Close: the window '{title}' is still open after {time} ms", shown(rt, me));
                match noted {
                    // It says that it is closed.
                    Some(id) => rt.log.was_not(id, &text, crate::said::not_closed(&title)),
                    None => {
                        rt.log.as_testcomplete(|| Some(crate::said::not_closed(&title)));
                        rt.note(Level::Message, text, "");
                    }
                }
            }
            return Ok(Value::Empty);
        }
        "vclobject" => {
            let from = if let Place::Delphi(o) = p { Some(Place::Delphi(o)) } else { None };
            return Ok(match search(rt, from, vec![(String::new(), arg(0).text())])? {
                Some(Place::Delphi(o)) => Value::obj(Native(o)),
                _ => not_yet(Asked::Place(p), &low, a),
            });
        }
        low if AWAITED.contains(&low) => return awaited(rt, me, low, a),
        "uiaobject" | "winformsobject" | "wpfobject" => {
            return Ok(seen::child_object(rt, Some(p), &low, a)?.unwrap_or_else(|| not_yet(Asked::Place(p), &low, a)));
        }
        // The one of a form of WinForms, and a menu of WPF.
        "stripmainmenu" | "wpfmenu" if matches!(p, Place::Seen(_)) => {
            let Place::Seen(n) = p else { unreachable!() };
            let owner: Rc<dyn Object> = if let Some(a) = me.as_any().downcast_ref::<Alias>() { Rc::new(Alias(a.0, a.1.clone())) } else { Rc::new(seen::Control(n)) };
            return Ok(seen::menu(rt, owner, n, low == "wpfmenu")?.map_or_else(|| missing(format!("{}.{name}", me.describe())), Value::obj));
        }
        // Of a form of Delphi, the one that it has; of others, the one that Windows draws under the title.
        "mainmenu" => {
            if let Place::Delphi(o) = p {
                let items = get(rt, o, "Menu", &[]).ok().and_then(native).and_then(|m| get(rt, m, "Items", &[]).ok()).and_then(native);
                return Ok(items.map_or_else(|| missing(format!("{}.MainMenu", me.describe())), |i| Value::obj(Menu::of(i))));
            }
            let window = describe(rt, p)?.window;
            let has = !unsafe { GetMenu(window) }.is_invalid();
            return Ok(if has { Value::obj(Bar(window.0 as isize)) } else { missing(format!("{}.MainMenu", me.describe())) });
        }
        "window" => {
            let inside = describe(rt, p)?.window;
            let caption = a.get(1).map(|c| c.text()).filter(|c| !c.is_empty());
            let found = pick_window(windows_of(rt, Some(inside)), &arg(0).text(), caption.as_deref(), int(2)?.max(1) as usize);
            return Ok(found.map_or_else(|| not_yet(Asked::Place(p), "window", a), |h| Value::obj(Window(h.0 as isize))));
        }
        "find" | "findchild" if foreign(rt) || matches!(p, Place::Seen(_)) => {
            let wanted = conditions(&arg(0), &arg(1))?;
            return Ok(match seen::with_properties(rt, Some(p), &wanted)? {
                Some(Place::Seen(n)) => Value::obj(seen::Control(n)),
                _ => missing(told(&wanted)),
            });
        }
        "find" | "findchild" => return find_child(rt, Some(p), &conditions(&arg(0), &arg(1))?),
        // The item with the focus, which in a list without a selection is not the selected one.
        "wfocus" if is(rt, p, &[Kind::ListBox]) => {
            return Ok(Value::Int(send(describe(rt, p)?.window, LB_GETCARETINDEX, 0, 0) as i32 as i64));
        }
        "wfocus" => return Ok(Value::Empty),
        "keypress" => return done(keys(rt, p, &arg(0).text())),
        "settabindex" => return done(click_tab(rt, p, &Value::Int(int(0)?))),
        "settop" | "setleft" if a.len() == 1 => return assign(rt, me, &low[3..], &[], arg(0)).map(|_| Value::Empty),
        "maximize" | "minimize" | "restore" if a.is_empty() && let Place::Seen(n) = p && let Some(window) = seen::whole_window(rt, n) => {
            not_blocked(rt, p)?;
            let (how, said) = match low.as_str() { "maximize" => (SW_MAXIMIZE, "maximized"), "minimize" => (SW_MINIMIZE, "minimized"), _ => (SW_RESTORE, "restored") };
            let title = window_text(window);
            rt.action(|| crate::report::Action { text: format!("{}.{name}", shown(rt, me)), detail: format!("Object:\n{}", full_name(rt, me)), said: Some(crate::said::shown(&title, said)), ..Default::default() });
            let _ = unsafe { ShowWindowAsync(window, how) };
            settle(rt);
            return Ok(Value::Empty);
        }
        "position" if a.len() == 4 => {
            let Place::Delphi(o) = p else {
                let window = describe(rt, p)?.window;
                // Only a whole window: a control is where its program puts it.
                if window != unsafe { GetAncestor(window, GA_ROOT) } || matches!(p, Place::Seen(_)) && !is(rt, p, &[Kind::Form]) {
                    return fail(format!("{}.Position: it is only for windows", me.describe()));
                }
                // In pixels of the screen, as TestComplete, also when the program has other measures.
                let [x, y, width, height] = [int(0)?, int(1)?, int(2)?, int(3)?].map(|n| n as i32);
                unsafe { MoveWindow(window, x, y, width, height, true) }.map_err(|e| Flow::Error(format!("{}.Position: {}", me.describe(), e.message())))?;
                rt.action(|| crate::report::Action {
                    text: format!("{}.{name}({x}, {y}, {width}, {height})", shown(rt, me)), detail: format!("Object:\n{}", full_name(rt, me)), said: Some(crate::said::moved(&window_text(window))), ..Default::default()
                });
                return Ok(Value::Empty);
            };
            return done(later(rt, o, "SetBounds", a));
        }
        "vscroll" => return Ok(Value::obj(VScroll(describe(rt, p)?.window.0 as isize))),
        "openfile" => return done(open_file(rt, p, &arg(0).text())),
        // DoExit is protected: it is what happens when the control loses the focus.
        "removefocus" | "doexit" => {
            // TWinControl.RemoveFocus is private: its form does the same.
            let Place::Delphi(mut form) = p else { return Ok(Value::Empty) };
            while !is(rt, Place::Delphi(form), &[Kind::Form]) {
                form = match get(rt, form, "Parent", &[])? {
                    Value::Obj(o) => o.as_any().downcast_ref::<Native>().map_or(0, |n| n.0),
                    _ => return fail("the control is not in any form"),
                };
            }
            let Place::Delphi(o) = p else { unreachable!() };
            return done(later(rt, form, "DefocusControl", &[Value::obj(Native(o)), Value::Bool(false)]));
        }
        "drag" => {
            let spot = ready(rt, p)?;
            if on_border(rt, &spot, Some((int(0)? as i32, int(1)? as i32))) {
                return Ok(Value::Empty);
            }
            let mut at = POINT { x: spot.x + int(0)? as i32, y: spot.y + int(1)? as i32 };
            if hand::real(rt) {
                hand::drag(rt, spot.window, (at.x, at.y), (int(2)? as i32, int(3)? as i32))?;
                settle(rt);
                return Ok(Value::Empty);
            }
            let _ = unsafe { ScreenToClient(spot.window, &mut at) };
            let to = |x: i32, y: i32| ((y as u16 as isize) << 16) | x as u16 as isize;
            let (dx, dy) = (int(2)? as i32, int(3)? as i32);
            post(spot.window, LEFT[0], 1, to(at.x, at.y));
            // Several steps: some controls only follow the mouse little by little.
            for i in 1..=8 {
                post(spot.window, WM_MOUSEMOVE, 1, to(at.x + dx * i / 8, at.y + dy * i / 8));
            }
            post(spot.window, LEFT[1], 0, to(at.x + dx, at.y + dy));
            settle(rt);
            return Ok(Value::Empty);
        }
        "mousewheel" => {
            let spot = ready(rt, p)?;
            let (x, y) = (spot.x + spot.width / 2, spot.y + spot.height / 2);
            if hand::real(rt) {
                hand::wheel(rt, spot.window, (x, y), int(0)?)?;
                settle(rt);
                return Ok(Value::Empty);
            }
            let turn = (int(0)? * 120) as i16 as u16 as usize;
            post(spot.window, WM_MOUSEWHEEL, turn << 16, ((y as u16 as isize) << 16) | x as u16 as isize);
            settle(rt);
            return Ok(Value::Empty);
        }
        "wposition" => return fail(format!("'{name}' is not implemented")),
        _ => {}
    }
    let own = match p {
        Place::Delphi(o) if crate::apart::wanted(rt, name) => begin(rt, vec![s("get"), Val::Obj(o), s(name), Val::List(a.iter().map(to_val).collect())]).map(|()| Value::Empty),
        Place::Delphi(o) => match get(rt, o, name, a) {
            // Index over an object without parentheses: Items(3).
            Err(Flow::Error(m)) if low == "item" => ask(rt, vec![s("item"), Val::Obj(o), Val::List(a.iter().map(to_val).collect())])
                .map(to_value).map_err(|_| Flow::Error(m)),
            r => r,
        },
        Place::Window(h) if low == "enabled" => Ok(Value::Bool(describe(rt, Place::Window(h))?.enabled)),
        Place::Window(_) if ["left", "top", "width", "height"].contains(&low.as_str()) => describe(rt, p).map(|s| Value::Int(match low.as_str() {
            "left" => s.x,
            "top" => s.y,
            "width" => s.width,
            _ => s.height,
        }.into())),
        Place::Window(_) => fail(format!("{} has no '{name}'", me.describe())),
        Place::Seen(n) => seen::property(rt, me, n, name, a),
        Place::Java(n) => fx::property(rt, me, n, name, a),
    };
    if own.is_ok() && !done_here(p, &low, a) {
        note(rt, me, Some(Placed(p)), name, a);
    }
    own
}

/// First control, at any depth, whose property has the value.
/// What `FindChild` is asked for: the name of a property and its value, or a list of each.
fn conditions(names: &Value, values: &Value) -> Res<Vec<(String, String)>> {
    let list = |v: &Value| match v {
        Value::List(l) => l.iter().map(Value::text).collect(),
        Value::Obj(o) if let Some(l) = o.as_any().downcast_ref::<crate::com::ComObject>().and_then(crate::com::ComObject::items) => l.iter().map(Value::text).collect(),
        v => vec![v.text()],
    };
    let (names, values): (Vec<String>, Vec<String>) = (list(names), list(values));
    if names.len() != values.len() {
        return fail(format!("{} properties and {} values: each one needs its own", names.len(), values.len()));
    }
    Ok(names.into_iter().zip(values).collect())
}

fn told(wanted: &[(String, String)]) -> String {
    wanted.iter().map(|(n, v)| format!("{n} = {v}")).collect::<Vec<_>>().join(", ")
}

/// What the step "Find Object" looks for, waiting for it as for any other object.
pub fn find_object(rt: &Runtime, parent: &Rc<dyn Object>, wanted: &[(String, String)]) -> Res<Rc<dyn Object>> {
    let list = |f: fn(&(String, String)) -> &String| Value::List(Rc::new(wanted.iter().map(|w| Value::str(f(w))).collect()));
    let asked = [list(|w| &w.0), list(|w| &w.1)];
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    loop {
        if let Value::Obj(o) = parent.invoke(rt, "FindChild", &asked)? && !o.as_any().is::<Missing>() {
            return Ok(o);
        }
        if Instant::now() >= limit || rt.log.late() {
            return fail(format!("{} has nothing with {}", parent.describe(), told(wanted)));
        }
        rt.over()?;
        pause();
    }
}

fn find_child(rt: &Runtime, from: Option<Place>, wanted: &[(String, String)]) -> Res<Value> {
    let children = |o: Val| ask(rt, vec![s("children"), o]).map(|v| v.list().to_vec());
    let mut level = children(match from { Some(Place::Delphi(o)) => Val::Obj(o), _ => Val::Nil })?;
    while !level.is_empty() {
        let mut next = Vec::new();
        for c in level {
            let Val::Obj(o) = c else { continue };
            if wanted.iter().all(|(property, wanted)| get(rt, o, property, &[]).is_ok_and(|v| matches_pattern(wanted, &v.text()))) {
                return Ok(Value::obj(Native(o)));
            }
            next.extend(children(Val::Obj(o))?);
        }
        level = next;
    }
    Ok(missing(told(wanted)))
}

fn assign(rt: &Runtime, me: &dyn Object, name: &str, a: &[Value], value: Value) -> Res<()> {
    finish(rt);
    let p = locate_ref(rt, me)?;
    let text = matches!(value, Value::Str(_));
    // Those that are done as somebody would.
    let used = match name.to_ascii_lowercase().as_str() {
        "wtext" => true,
        "wstate" => checked(rt, p)? != value.to_int()?,
        "text" | "value" => is(rt, p, &[Kind::Edit]) && matches!(p, Place::Seen(_) | Place::Java(_)),
        low @ ("checked" | "ischecked" | "wchecked") if matches!(p, Place::Seen(_)) || low != "ischecked" && matches!(p, Place::Java(_)) => (checked(rt, p)? != 0) != value.truthy()?,
        "itemindex" | "wselecteditem" => matches!(p, Place::Seen(_) | Place::Java(_)),
        _ => false,
    };
    if used {
        let_through(rt, p)?;
    }
    rt.action(|| {
        let spot = describe(rt, p).ok().filter(|s| s.width > 0 && s.height > 0);
        crate::report::Action {
            text: format!("{}.{name} = {}", shown(rt, me), if text && hides(rt, p) { "…".into() } else { value.text() }), detail: format!("Object:\n{}", full_name(rt, me)),
            mark: spot.map(|s| crate::report::Mark { area: [s.x, s.y, s.x + s.width, s.y + s.height], point: None }),
            // TestComplete does not say it.
            said: Some(String::new()),
        }
    });
    match name.to_ascii_lowercase().as_str() {
        "wtext" => return set_text(rt, p, &value.text()),
        "wstate" => {
            if checked(rt, p)? != value.to_int()? {
                click(rt, p, None, LEFT, false, 0)?;
            }
            return Ok(());
        }
        "wvalue" if a.is_empty() => {
            if let Some(done) = given::set_number(rt, p, &value) {
                return done;
            }
        }
        low @ ("wdate" | "wtime") => {
            if let Some(done) = given::set_date(rt, p, &value, low == "wtime") {
                return done;
            }
            // That of Delphi, by its own name.
            if let Place::Delphi(_) = p {
                return assign(rt, me, &low[1..], a, Value::Date(crate::host::date_of(&value)?));
            }
        }
        "text" | "value" if matches!(p, Place::Seen(n) if seen::is_written(rt, n) || !matches!(seen::of_net(rt, n), Ok(Some(_)))) => return set_text(rt, p, &value.text()),
        "itemindex" | "wselecteditem" if matches!(p, Place::Seen(_)) => return select_item(rt, p, &value, 0),
        "checked" | "ischecked" | "wchecked" if matches!(p, Place::Seen(_)) => {
            if (checked(rt, p)? != 0) != value.truthy()? {
                click(rt, p, None, LEFT, false, 0)?;
            }
            return Ok(());
        }
        _ => {}
    }
    if let Place::Java(n) = p {
        return fx::assign(rt, me, n, name, &value);
    }
    if let Place::Seen(n) = p {
        let own = seen::of_net(rt, n)?.ok_or_else(|| Flow::Error(format!("{}.{name} cannot be assigned", me.describe())))?;
        return own.assign(rt, name, a, value);
    }
    let Place::Delphi(o) = p else { return fail(format!("{}.{name} cannot be assigned", me.describe())) };
    // The agent needs the type of the property: texts given for numbers or booleans are converted.
    let value = match (&value, get(rt, o, name, a)) {
        (Value::Str(_), Ok(Value::Bool(_))) => Value::Bool(value.truthy()?),
        (Value::Str(_), Ok(Value::Int(_))) => Value::Int(value.to_int()?),
        (v, Ok(Value::Str(_))) => Value::str(v.text()),
        _ => value,
    };
    let args = a.iter().map(to_val).collect();
    let request = vec![s("set"), Val::Obj(o), s(name), Val::List(args), assigned(&value)];
    if crate::apart::wanted(rt, name) {
        return begin(rt, request);
    }
    ask(rt, request)?;
    settle(rt);
    Ok(())
}

/// A value as it is left in a property. True is the one of COM, -1, as TestComplete leaves it (15.86). It is not the same as 1:
/// `not` in Delphi only changes one bit, so a box that changes with `Checked := not Checked` goes on marked after a click.
fn assigned(value: &Value) -> Val {
    match value {
        Value::Bool(true) => Val::Int(-1),
        v => to_val(v),
    }
}

impl Object for Alias {
    fn describe(&self) -> String {
        self.1.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        // Naming an object asks the program nothing.
        if let (true, Some(i)) = (a.is_empty(), rt.project.map.child(Some(self.0), name)) {
            return Ok(Value::obj(Alias(i, format!("{}.{}", self.1, rt.project.map.nodes[i].name))));
        }
        let program = rt.project.map.is_process(self.0);
        if program && a.is_empty() && name.to_ascii_lowercase().starts_with("form") {
            return Ok(Value::obj(Unmapped { from: From::Program(process_name(rt, self.0)), name: name.into(), label: format!("{}.{name}", self.1) }));
        }
        if !name.eq_ignore_ascii_case("waitproperty") {
            finish(rt);
        }
        if let (true, Some(n)) = (name.eq_ignore_ascii_case("waitaliaschild"), a.first()) {
            return self.wait_child(rt, &n.text(), a.get(1).map_or(Ok(0), Value::to_int)?);
        }
        if program {
            let process = Process { name: process_name(rt, self.0), pid: None, index: 1 };
            let low = name.to_ascii_lowercase();
            if low == "exists" {
                return in_time(rt, self, || Ok(process.open().is_some()));
            }
            // It may be about to be opened again. These are known without it, or wait by themselves.
            if !["waitproperty", "mappedname", "parent", "validate", "processname", "name", "fullname"].contains(&&*low) {
                in_time(rt, self, || Ok(process.open().is_some()))?;
            }
            return process.invoke(rt, name, a);
        }
        match name.to_ascii_lowercase().as_str() {
            "exists" => return in_time(rt, self, || Ok(self.find(rt)?.is_some())),
            "waitproperty" => return wait_property(rt, self, a),
            "mappedname" => return Ok(Value::str(self.describe())),
            // Only whether it exists is an answer without it. Who looks at it with the test stopped does not wait.
            "name" | "fullname" | "visible" | "visibleonscreen" if !crate::absent::stopped(rt) => drop(locate_ref(rt, self)?),
            "name" | "fullname" => {
                return Ok(Value::str(name_of(rt, self, name.len() > 4).map(|n| in_its_quotes(&n)).unwrap_or_else(|| self.describe())));
            }
            "visible" | "visibleonscreen" if self.find(rt)?.is_none() => return Ok(Value::Bool(false)),
            _ => {}
        }
        member_or_child(rt, Rc::new(Alias(self.0, self.1.clone())), name, a)
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        assign(rt, self, name, a, value)
    }
}

/// A member of the object or, failing that, a control inside it with that name.
fn member_or_child(rt: &Runtime, me: Rc<dyn Object>, name: &str, a: &[Value]) -> Res<Value> {
    let label = me.describe();
    let mut place = locate_ref(rt, &*me)?;
    let before = rt.used.replace(Some(me.clone()));
    let mut done = member(rt, &*me, place, name, a);
    // A program may make its screen again while the control is waited for: the one that was found is not there any more, or stays behind, and another
    // one like it is what is seen.
    let limit = Instant::now() + 2 * rt.config.patient(rt.config.auto_wait.get());
    while Instant::now() < limit && matches!((&done, place), (Err(Flow::Error(m)), Place::Java(_)) if m == GONE) {
        place = match locate_ref(rt, &*me) {
            Ok(now) if now != place => now,
            Ok(_) => break,
            Err(e) => {
                done = Err(e);
                break;
            }
        };
        rt.again.set(true);
        done = member(rt, &*me, place, name, a);
        rt.again.set(false);
    }
    rt.used.replace(before);
    match done {
        Err(Flow::Error(m)) => {
            if a.is_empty() && matches!(place, Place::Delphi(_)) && search(rt, Some(place), vec![(String::new(), name.into())])?.is_some() {
                return Ok(Value::obj(Unmapped { from: From::Object(me), name: name.into(), label: format!("{label}.{name}") }));
            }
            fail(if m.starts_with("Aliases.") || m.starts_with("Sys.") { m } else { format!("{}.{name}: {m}", shown(rt, &*me)) })
        }
        r => r,
    }
}

impl Object for Unmapped {
    fn describe(&self) -> String {
        self.label.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        if !name.eq_ignore_ascii_case("waitproperty") {
            finish(rt);
        }
        match name.to_ascii_lowercase().as_str() {
            "exists" => return in_time(rt, self, || Ok(current(rt, self)?.is_some())),
            "waitproperty" => return wait_property(rt, self, a),
            "mappedname" => return Ok(Value::str(&self.label)),
            "name" | "fullname" | "visible" | "visibleonscreen" if !crate::absent::stopped(rt) => drop(locate_ref(rt, self)?),
            "name" | "fullname" => return Ok(Value::str(name_of(rt, self, name.len() > 4).map(|n| in_its_quotes(&n)).unwrap_or_else(|| self.label.clone()))),
            "visible" | "visibleonscreen" if current(rt, self)?.is_none() => return Ok(Value::Bool(false)),
            _ => {}
        }
        let me = Unmapped { from: self.from.clone(), name: self.name.clone(), label: self.label.clone() };
        member_or_child(rt, Rc::new(me), name, a)
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        assign(rt, self, name, a, value)
    }
}

impl Object for Native {
    fn describe(&self) -> String {
        format!("objeto {:#010X}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        if !name.eq_ignore_ascii_case("waitproperty") {
            finish(rt);
        }
        if name.eq_ignore_ascii_case("exists") {
            return Ok(Value::Bool(exists(rt, Place::Delphi(self.0))));
        }
        // A popup menu counts its entries through its root item.
        if name.eq_ignore_ascii_case("count") && is(rt, Place::Delphi(self.0), &[Kind::Menu]) {
            let Value::Obj(items) = get(rt, self.0, "Items", &[])? else { return Ok(Value::Int(0)) };
            return items.invoke(rt, "Count", &[]);
        }
        member_or_child(rt, numbered(self.0), name, a)
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        assign(rt, self, name, a, value)
    }
}

impl Object for Window {
    fn describe(&self) -> String {
        format!("window '{}'", window_text(hwnd(self.0)))
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        if !name.eq_ignore_ascii_case("waitproperty") {
            finish(rt);
        }
        if name.eq_ignore_ascii_case("exists") {
            return Ok(Value::Bool(exists(rt, Place::Window(self.0))));
        }
        member(rt, self, plain(rt, hwnd(self.0)), name, a)
    }
}

/// Whether it is an object of a program that was looked for and is not there.
pub fn is_nowhere(o: &dyn Object) -> bool {
    o.as_any().is::<Missing>() || o.as_any().is::<crate::absent::Absent>()
}

impl Object for Missing {
    fn describe(&self) -> String {
        self.0.clone()
    }
    fn is_absent(&self) -> bool {
        true
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        self.arrived(rt)?.assign(rt, name, a, value)
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "exists" => Ok(Value::Bool(false)),
            "waitproperty" if a.first().is_some_and(|p| p.text().eq_ignore_ascii_case("exists")) => Ok(Value::Bool(a.get(1).is_some_and(|v| v.same(&Value::Bool(false))))),
            _ => self.arrived(rt)?.invoke(rt, name, a),
        }
    }
}

/// Name of the process of the map that an alias stands for.
fn process_name(rt: &Runtime, node: usize) -> String {
    rt.project.map.chain(node).first().and_then(|n| n.get("ProcessName")).unwrap_or(&rt.project.map.nodes[node].name).to_string()
}

/// Whether an object is a process that does not come, after waiting for it as for any other object.
pub fn process_missing(rt: &Runtime, o: &Rc<dyn Object>) -> Res<bool> {
    let Some(p) = o.as_any().downcast_ref::<Process>() else { return Ok(false) };
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    while p.open().is_none() {
        if Instant::now() > limit {
            return Ok(true);
        }
        rt.over()?;
        pause();
    }
    Ok(false)
}

/// A process of this session: the first one with that name or, when it was looked for, that very one.
pub struct Process {
    name: String,
    /// Its number and when it was opened: Windows gives the number of one that has ended to another.
    pid: Option<process::One>,
    /// Which one of those that are called alike, from 1: the first one that was opened. Not looked at with its number.
    index: usize,
}

impl Process {
    fn named(name: impl Into<String>) -> Process {
        Process { name: name.into(), pid: None, index: 1 }
    }

    /// As TestComplete says it.
    fn said(&self) -> String {
        if self.index > 1 { format!("Process(\"{}\", {})", self.name, self.index) } else { format!("Process(\"{}\")", self.name) }
    }

    /// Its number, while it is open.
    fn open(&self) -> Option<u32> {
        match self.pid {
            Some(one) => one.open(),
            None => process::nth(&self.name, self.index),
        }
    }

    /// Its number, when it has been asked for and not only by its name.
    fn own(&self) -> Option<u32> {
        if self.pid.is_some() || self.index > 1 { self.open() } else { None }
    }

    /// With its position, when it is not the first one with that name.
    fn written(&self) -> String {
        self.open().map_or_else(|| format!("Process('{}')", self.name), |pid| written_process(&self.name, pid))
    }

    fn reach(&self, rt: &Runtime) -> Res<()> {
        if self.open().is_some() && reach(rt, &self.name, self.own())? { Ok(()) } else { lost(rt, &self.said(), format!("the process {} is not running", self.name)) }
    }

    /// Its windows; with Java, the last one first.
    fn children(&self, rt: &Runtime) -> Res<Vec<Rc<dyn Object>>> {
        let all = if process::with_java(&self.name).is_some() && reach_java(rt, &self.name, self.own())? {
            fx::windows(rt)?
        } else if reach(rt, &self.name, self.own())? {
            below(rt, None)?
        } else {
            self.open().map(windows_of_process).unwrap_or_default().into_iter().map(|h| Place::Window(h.0 as isize)).collect()
        };
        Ok(all.into_iter().filter_map(|p| if let Value::Obj(o) = made(p) { Some(o) } else { None }).collect())
    }

    /// Asks it to close, as the button of its window does, and waits for it.
    fn close(&self, rt: &Runtime, time: Duration) -> Res<()> {
        finish(rt);
        let Some(pid) = self.open() else { return Ok(()) };
        let title = ask_to_close(pid);
        self.closed(rt, pid, title, time, Instant::now() + rt.config.patient(time))
    }

    /// Whether it has ended in that time, in the log. Who runs the test, or its longest time, ends the wait.
    fn closed(&self, rt: &Runtime, pid: u32, title: Option<String>, time: Duration, limit: Instant) -> Res<()> {
        let detail = title.map_or(String::new(), |t| format!("To its window '{t}'."));
        loop {
            let left = limit.saturating_duration_since(Instant::now());
            if process::ends(pid, left.min(Duration::from_millis(100))) {
                rt.action(|| crate::report::Action { text: format!("{}.Close", self.name), detail, said: Some(crate::said::process_closed(&self.name)), ..Default::default() });
                return Ok(());
            }
            if left.is_zero() {
                rt.log.as_testcomplete(|| Some(crate::said::process_not_closed(&self.name)));
                rt.note(Level::Message, format!("{}.Close: the process is still open after {} ms", self.name, time.as_millis()), detail);
                return Ok(());
            }
            rt.over()?;
            #[cfg(test)]
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Only to one of its windows: with two orders, a program that asks whether to close would ask it twice. Its title.
fn ask_to_close(pid: u32) -> Option<String> {
    main_window(pid).map(|h| {
        let title = window_text(h);
        post(h, WM_CLOSE, 0, 0);
        title
    })
}

impl Object for Process {
    fn describe(&self) -> String {
        self.name.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Empty);
        let low = name.to_ascii_lowercase();
        match low.as_str() {
            "exists" => return Ok(Value::Bool(self.open().is_some())),
            // In TestComplete it is said too of one that is not running.
            "mappedname" => return Ok(Value::str(rt.project.map.process(&self.name).map_or(String::new(), |n| rt.project.map.written(n)))),
            "parent" => return Ok(crate::host::global("sys").unwrap_or(Value::Null)),
            "validate" => {
                validate(rt, &self.name, Value::obj(Process { name: self.name.clone(), pid: self.own().map(process::one), index: 1 }), a);
                return Ok(Value::Empty);
            }
            "processname" => return Ok(Value::str(&self.name)),
            "name" => return Ok(Value::str(self.written())),
            "fullname" => return Ok(Value::str(format!("Sys.{}", self.written()))),
            "waitproperty" => {
                let (wanted, ms) = (arg(1).truthy()?, arg(2).to_int()?.max(0) as u64);
                let limit = Instant::now() + Duration::from_millis(ms);
                while self.open().is_some() != wanted && Instant::now() < limit {
                    rt.over()?;
                    pause();
                }
                return Ok(Value::Bool(self.open().is_some() == wanted));
            }
            // The very one that was kept, when it has ended.
            "terminate" if self.pid.is_some() && self.open().is_none() => {
                rt.note(Level::Error, "The process is already terminated.", self.said());
                return Ok(Value::Empty);
            }
            "close" if self.pid.is_some() && self.open().is_none() => {
                let detail = "The close command did not find any visible top-level window in this process, but the process exits.".into();
                rt.action(|| crate::report::Action { text: format!("{}.Close", self.name), detail, said: Some(crate::said::process_closed(&self.name)), ..Default::default() });
                return Ok(Value::Empty);
            }
            _ if self.open().is_none() => return lost(rt, &self.said(), format!("the process {} is not running", self.name)),
            "close" => self.close(rt, a.first().map_or(Ok(CLOSING), |t| t.to_int().map(|t| Duration::from_millis(t.max(0) as u64)))?)?,
            "terminate" => {
                if let Some(pid) = self.open() {
                    process::terminate(pid).map_err(|e| Flow::Error(format!("{} cannot be terminated: {e}", self.name)))?;
                }
            }
            // Nothing is given back. What a big one takes is its memory.
            "savedumptofile" => {
                let file = crate::host::writable(rt, &arg(0).text())?;
                let full = a.get(1).map_or(Ok(false), Value::truthy)?;
                if let Err(e) = self.open().ok_or_else(String::new).and_then(|pid| process::dump(pid, &file, full)) {
                    rt.note(crate::report::Level::Error, format!("the memory of {} could not be saved in '{}': {e}", self.name, file.display()), "");
                }
                return Ok(Value::Empty);
            }
            // With a link to it in the log, that is the one that keeps it.
            "savedumptolog" => {
                let file = std::env::temp_dir().join(format!("{}-{}.dmp", self.name, self.open().unwrap_or(0)));
                let full = a.first().map_or(Ok(false), Value::truthy)?;
                let done = self.open().ok_or_else(String::new).and_then(|pid| process::dump(pid, &file, full))
                    .and_then(|()| rt.note_file(&file.to_string_lossy(), format!("The memory of {}", self.name), String::new()).map_err(|e| e.to_string()));
                if matches!(&done, Ok(kept) if kept.is_empty()) && rt.log.enabled.get() {
                    rt.log.add(Level::Warning, format!("the memory of {} has not been kept: this run leaves no results", self.name), "");
                }
                let _ = std::fs::remove_file(&file);
                if let Err(e) = done {
                    rt.note(crate::report::Level::Error, format!("the memory of {} could not be saved in the log: {e}", self.name), "");
                }
                return Ok(Value::Empty);
            }
            // Whether what it has inside is seen, and not only what the accessibility says of it.
            "isopen" => {
                let pid = self.open().unwrap_or(0);
                return Ok(Value::Bool(process::said(pid, "path").is_ok() && (crate::java::seen_inside(pid) || !crate::uia::suits(pid) || process::has_loaded(pid, &["clr.dll", "coreclr.dll"]))));
            }
            "findid" => {
                let id = arg(0).to_int()?;
                if self.open().is_some_and(|p| i64::from(p) == id) {
                    return Ok(Value::obj(Process { name: self.name.clone(), pid: self.open().map(process::one), index: 1 }));
                }
                // A window of another program is not one of this.
                let mut owner = 0;
                unsafe { GetWindowThreadProcessId(hwnd(id as isize), Some(&mut owner)) };
                if self.open() != Some(owner) {
                    return Ok(missing(format!("{}.FindId({id})", self.name)));
                }
                return looking::window_numbered(&Value::Int(id)).or_else(|_| Ok(missing(format!("{}.FindId({id})", self.name))));
            }
            low if AWAITED.contains(&low) => return awaited(rt, self, low, a),
            "uiaobject" | "winformsobject" | "wpfobject" => {
                self.reach(rt)?;
                return Ok(seen::child_object(rt, None, &low, a)?.unwrap_or_else(|| not_yet(Asked::Process(self.name.clone(), self.own().map(process::one)), &low, a)));
            }
            "javafxobject" | "swingobject" | "awtobject" | "swtobject" => {
                if !reach_java(rt, &self.name, self.own())? {
                    return Ok(not_yet(Asked::Process(self.name.clone(), self.own().map(process::one)), &low, a));
                }
                return Ok(match fx::child(rt, None, &low, a)? {
                    Some(p) => made(p),
                    _ => not_yet(Asked::Process(self.name.clone(), self.own().map(process::one)), &low, a),
                });
            }
            "findall" | "findallchildren" | "findex" | "findchildex" | "waitchild" => {
                let itself = || Some(Rc::new(Process { name: self.name.clone(), pid: self.open().map(process::one), index: 1 }) as Rc<dyn Object>);
                return looking::looked(rt, &low, a, itself, || self.children(rt)).unwrap_or(Ok(Value::Empty));
            }
            "childcount" => return self.children(rt).map(|all| Value::Int(all.len() as i64)),
            "child" => {
                let i = arg(0).to_int()?;
                let one = usize::try_from(i).ok().and_then(|i| self.children(rt).map(|mut all| (i < all.len()).then(|| all.swap_remove(i))).transpose()).transpose()?;
                return Ok(one.map_or_else(|| missing(format!("{}.Child({i})", self.name)), Value::Obj));
            }
            "vclobject" => {
                self.reach(rt)?;
                return Ok(match search(rt, None, vec![(String::new(), arg(0).text())])? {
                    Some(Place::Delphi(o)) => Value::obj(Native(o)),
                    _ => not_yet(Asked::Process(self.name.clone(), self.own().map(process::one)), &low, a),
                });
            }
            "window" => {
                let caption = a.get(1).map(|c| c.text()).filter(|c| !c.is_empty());
                // The first one that is named is the one that is used; another one does not take its place.
                if self.own().is_some() || rt.agent.borrow().as_ref().is_none_or(|a| !a.alive()) {
                    self.reach(rt)?;
                }
                let all = self.open().map(windows_of_process).unwrap_or_default();
                let found = pick_window(all, &arg(0).text(), caption.as_deref(), a.get(2).map_or(Ok(1), Value::to_int)?.max(1) as usize);
                return Ok(found.map_or_else(|| not_yet(Asked::Process(self.name.clone(), self.own().map(process::one)), &low, a), |h| Value::obj(Window(h.0 as isize))));
            }
            "find" | "findchild" => {
                let wanted = conditions(&arg(0), &arg(1))?;
                if process::with_java(&self.name).is_some() && reach_java(rt, &self.name, self.own())? {
                    return Ok(match fx::with_properties(rt, None, &wanted, fx::depth(a))? {
                        Some(p) => made(p),
                        _ => missing(told(&wanted)),
                    });
                }
                self.reach(rt)?;
                if !foreign(rt) {
                    return find_child(rt, None, &wanted);
                }
                return Ok(match seen::with_properties(rt, None, &wanted)? {
                    Some(Place::Seen(n)) => Value::obj(seen::Control(n)),
                    Some(Place::Window(h)) => Value::obj(Window(h)),
                    _ => missing(told(&wanted)),
                });
            }
            "refresh" => {}
            "index" => {
                return Ok(Value::Int(self.open().map_or(1, process::position) as i64));
            }
            _ if process::KNOWN.contains(&low.as_str()) => {
                let pid = self.open().unwrap_or(0);
                return process::said(pid, &low).map(|s| match s {
                    process::Said::Text(t) => Value::str(t),
                    process::Said::Number(n) => Value::Int(n),
                    process::Said::Truth(b) => Value::Bool(b),
                }).map_err(|e| Flow::Error(format!("{}.{name}: {e}", self.name)));
            }
            _ => return fail(format!("the process {} has no '{name}'", self.name)),
        }
        Ok(Value::Empty)
    }
}

/// How long a program that is asked to close may take, when it is not said.
const CLOSING: Duration = Duration::from_secs(60);

/// The same for a window, in milliseconds. One that asks something before closing stays, and the test goes on.
const CLOSING_WINDOW: i64 = 2000;

/// What a process can do here.
pub const OF_PROCESS: [&str; 57] = [
    "path", "commandline", "cpuusage", "fileversioninfo", "handlecount", "id", "index", "memusage", "vmsize", "priority", "processtype", "sessionid", "system", "threadcount", "username", "isopen", "mappedname", "parent",
    "close", "terminate", "exists", "waitproperty", "name", "fullname", "processname", "childcount", "child", "waitchild", "refresh", "validate", "savedumptofile", "savedumptolog",
    "find", "findchild", "findall", "findallchildren", "findex", "findchildex", "findid",
    "window", "vclobject", "uiaobject", "winformsobject", "wpfobject", "javafxobject", "swingobject", "awtobject", "swtobject",
    "waitwindow", "waitvclobject", "waituiaobject", "waitwinformsobject", "waitwpfobject", "waitjavafxobject", "waitswingobject", "waitawtobject", "waitswtobject",
];

/// A step on a process: the one of that number, from 1, among those of the same program.
pub fn act_process(rt: &Runtime, name: &str, index: usize, method: &str, a: &[Value]) -> Res<Value> {
    if !OF_PROCESS.contains(&method.to_ascii_lowercase().as_str()) {
        return fail(format!("'{method}' is not implemented for a process: nothing was done with {name}"));
    }
    crate::status::action(|| format!("{name}.{method}"));
    let mut process = Process::named(name);
    if index > 1 {
        process.pid = process::nth(name, index).map(process::one);
        if process.pid.is_none() {
            return fail(format!("there are not {index} {name} processes running"));
        }
    }
    if method.eq_ignore_ascii_case("close") && process.open().is_none() {
        rt.log.add(Level::Message, format!("{name} was not running any more: there is nothing to close"), "");
        return Ok(Value::Empty);
    }
    process.invoke(rt, method, a)
}

/// Which one of several processes with the same name: 1 when it is not said.
fn position(v: Option<&Value>) -> Res<usize> {
    v.map_or(Ok(1), Value::to_int).map(|n| n.max(1) as usize)
}

/// `Process('x')`, or `Process('x', 2)` when another one with that name was opened before.
fn written_process(name: &str, pid: u32) -> String {
    match process::position(pid) {
        n @ 2.. => format!("Process('{name}', {n})"),
        _ => format!("Process('{name}')"),
    }
}

/// The control with a window of its own that is in a point of another one, and that point in it. The real mouse finds it by itself; a message only gets to the one it is sent to.
pub fn what_is_at(rt: &Runtime, o: &Rc<dyn Object>, x: i32, y: i32) -> Res<Option<(Rc<dyn Object>, i32, i32)>> {
    if hand::real(rt) {
        return Ok(None);
    }
    let spot = ready(rt, locate(rt, o)?)?;
    let at = POINT { x: spot.x + x, y: spot.y + y };
    let mut window = spot.window;
    loop {
        let mut inside = at;
        let _ = unsafe { ScreenToClient(window, &mut inside) };
        let child = unsafe { ChildWindowFromPointEx(window, inside, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT) };
        if child.is_invalid() || child == window {
            break;
        }
        window = child;
    }
    if window == spot.window {
        return Ok(None);
    }
    let mut area = Default::default();
    unsafe { GetWindowRect(window, &mut area) }.map_err(|e| Flow::Error(e.message()))?;
    Ok(Some((Rc::new(Window(window.0 as isize)), at.x - area.left, at.y - area.top)))
}

/// The windows of the program that can be used, the one in front first.
pub fn windows_in_use(rt: &Runtime) -> Vec<Rc<dyn Object>> {
    windows_of(rt, None).into_iter().filter(|h| !blocked(*h)).map(|h| Rc::new(Window(h.0 as isize)) as Rc<dyn Object>).collect()
}

/// What to multiply the pixels of the picture of a control by, to have its measures: a program that adapts itself to the scale of the screen has more pixels.
pub fn scale_of(rt: &Runtime, o: &Rc<dyn Object>, (width, height): (usize, usize)) -> (f64, f64) {
    let one = |whole: usize, member: &str| match o.invoke(rt, member, &[]).ok().and_then(|v| v.to_int().ok()) {
        Some(n) if n > 0 && whole > 0 => n as f64 / whole as f64,
        _ => 1.0,
    };
    (one(width, "Width"), one(height, "Height"))
}

/// The dots per inch of the window of a control, that say its scale: 96, 100 %.
pub fn dpi_of(rt: &Runtime, o: &Rc<dyn Object>) -> u32 {
    let window = locate(rt, o).and_then(|p| describe(rt, p)).map(|s| s.window).unwrap_or_default();
    unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) }.max(96)
}

/// Something with the mouse in a point of the whole screen, in its pixels. There is no control to send it to: only the real mouse does it.
pub fn act_on_screen(rt: &Runtime, low: &str, (x, y): (i32, i32)) -> Res<()> {
    if !hand::real(rt) {
        return fail("what has been found is not of the application: only with the real mouse, --input physical, it can be used");
    }
    let button = match low {
        "click" | "dblclick" => 1,
        "clickr" | "dblclickr" => 2,
        "clickm" | "dblclickm" => 4,
        _ => return fail(format!("'{low}' is not implemented out of the application")),
    };
    (0..if low.starts_with("dbl") { 2 } else { 1 }).try_for_each(|_| {
        hand::hold_button(rt, button, x, y, false)?;
        hand::hold_button(rt, button, x, y, true)
    })
}

/// Writes in what has the keyboard of the window in use.
pub fn keys_to_focus(rt: &Runtime, text: &str) -> Res<()> {
    let Some(top) = windows_of(rt, None).into_iter().next() else { return fail("the application is not running") };
    keys(rt, Place::Window(focused(top).unwrap_or(top).0 as isize), text)
}

pub fn sys(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    let arg = |i: usize| a.get(i).map(|v| v.text()).unwrap_or_default();
    Some(match name {
        "process" => position(a.get(1)).map(|index| Value::obj(Process { index, ..Process::named(arg(0)) })),
        "waitprocess" => {
            let p = match position(a.get(2)) {
                Ok(index) => Process { index, ..Process::named(arg(0)) },
                Err(e) => return Some(Err(e)),
            };
            let limit = Instant::now() + Duration::from_millis(a.get(1).and_then(|v| v.to_int().ok()).unwrap_or(0).max(0) as u64);
            while p.open().is_none() && Instant::now() < limit {
                if let Err(e) = rt.over() {
                    return Some(Err(e));
                }
                pause();
            }
            Ok(Value::obj(p))
        }
        // The programs that are open: what is not a property of one of them is not found.
        "findchild" | "find" => conditions(a.first().unwrap_or(&Value::Empty), a.get(1).unwrap_or(&Value::Empty)).map(|wanted| {
            let found = process::all().into_iter().map(|(pid, name)| Process { name, pid: Some(process::one(pid)), index: 1 }).find(|p| {
                // Its name goes first: asking the rest to all of them takes long.
                let (names, others): (Vec<_>, Vec<_>) = wanted.iter().partition(|w| w.0.eq_ignore_ascii_case("ProcessName"));
                names.iter().all(|w| matches_pattern(&w.1, &p.name)) && others.iter().all(|(n, v)| OF_PROCESS.contains(&n.to_ascii_lowercase().as_str()) && !["close", "terminate"].contains(&n.to_ascii_lowercase().as_str())
                    && p.invoke(rt, n, &[]).is_ok_and(|x| matches_pattern(v, &x.text())))
            });
            found.map_or_else(|| missing(told(&wanted)), Value::obj)
        }),
        "desktop" => Ok(Value::obj(Desktop)),
        low if let Some(v) = looking::looked(rt, low, a, || None, || Ok(process::all().into_iter().map(|(pid, name)| Rc::new(Process { name, pid: Some(process::one(pid)), index: 1 }) as Rc<dyn Object>).collect())) => v,
        "windowfromhandle" => looking::window_numbered(a.first().unwrap_or(&Value::Empty)),
        "restart" | "shutdown" => fail("a test does not restart the computer or turn it off"),
        // That of a process or, as many programs have none, that of a window.
        "findid" => a.first().map_or(Ok(0), Value::to_int).map(|id| {
            let one = process::all().into_iter().find(|p| i64::from(p.0) == id);
            one.map_or_else(|| looking::window_numbered(&Value::Int(id)).unwrap_or_else(|_| missing(format!("Sys.FindId({id})"))), |(pid, name)| Value::obj(Process { name, pid: Some(process::one(pid)), index: 1 }))
        }),
        "mappedname" => Ok(Value::str("")),
        "parent" => Ok(Value::Null),
        "waitproperty" => match (a.first(), a.get(1)) {
            (Some(p), Some(v)) => sys(rt, &p.text().to_ascii_lowercase(), &[]).unwrap_or_else(|| fail(format!("Sys has no '{}'", p.text()))).map(|x| Value::Bool(x.same(v))),
            _ => fail("WaitProperty needs a property and a value"),
        },
        // The tests of pages are not for here.
        "browser" | "waitbrowser" => Ok(missing(format!("Sys.Browser('{}')", arg(0)))),
        "childcount" => Ok(Value::Int(process::all().len() as i64)),
        "child" => a.first().map_or(Ok(0), Value::to_int).map(|i| {
            let one = usize::try_from(i).ok().and_then(|i| process::all().into_iter().nth(i));
            one.map(|(pid, name)| Value::obj(Process { name, pid: Some(process::one(pid)), index: 1 })).ok_or_else(|| Flow::Error(format!("List index out of bounds ({i})")))
        }).and_then(|v| v),
        "keys" => {
            // To the window in use.
            let top = windows_of(rt, None).into_iter().next();
            match top {
                Some(h) => {
                    rt.action(|| crate::report::Action { text: format!("Sys.Keys({})", arg(0)), ..Default::default() });
                    crate::secret::typed(a.first().unwrap_or(&Value::Empty)).and_then(|t| keys(rt, Place::Window(h.0 as isize), &t)).map(|_| rest(rt)).map(|_| Value::Empty)
                }
                None => fail("the application is not running"),
            }
        }
        "refresh" => Ok(Value::Empty),
        "exists" => Ok(Value::Bool(true)),
        "clipboard" => match crate::clipboard::read() {
            Ok(crate::clipboard::Content::Text(t)) => Ok(Value::str(t)),
            Ok(crate::clipboard::Content::Picture(p)) => Ok(crate::pictures::Taken::new(p)),
            Ok(crate::clipboard::Content::Nothing) => Ok(Value::str("")),
            Err(e) => fail(e),
        },
        "oleobject" => crate::host::ole_object(rt, &arg(0)),
        "osinfo" | "hostname" | "username" | "domainname" | "cpuusage" | "memusage" | "name" | "fullname" | "id" | "cpu" | "cpucount" => Ok(crate::machine::sys(name).unwrap_or(Value::Empty)),
        // `Sys.Program`, besides `Sys.Process('Program')`.
        own if rt.project.map.process(own).is_some() || process::find(own).is_some() => Ok(Value::obj(Process::named(own))),
        _ => return None,
    })
}

struct Desktop;

impl Object for Desktop {
    fn describe(&self) -> String {
        "Sys.Desktop".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        if name.eq_ignore_ascii_case("keys") {
            return sys(rt, "keys", a).unwrap();
        }
        if name.eq_ignore_ascii_case("picture") {
            return part_of(of_desktop(rt)?, a);
        }
        if let Some(v) = looking::desktop(rt, &name.to_ascii_lowercase(), a) {
            return v;
        }
        if let Some(v) = crate::machine::desktop(&name.to_ascii_lowercase()) {
            return Ok(v);
        }
        Ok(Value::Empty)
    }
}

/// What a test has left pressed of the real keyboard and mouse.
pub fn release_held() {
    hand::release();
}

pub fn windows_of_number(pid: u32) -> Vec<HWND> {
    windows_of_process(pid)
}

fn tested_app(rt: &Runtime, name: &str) -> Res<crate::project::TestedApp> {
    rt.project.apps.borrow().iter().find(|a| a.name.eq_ignore_ascii_case(name)).cloned().ok_or_else(|| Flow::Error(format!("the application '{name}' does not exist")))
}

/// The copies of a program that are open, in the order in which they were: those of that same file, as TestComplete counts them.
fn copies(exe: &Path) -> Vec<u32> {
    let whole = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into()).to_string_lossy().to_lowercase();
    let own = whole(exe);
    process::alike(process::name_of(&exe.to_string_lossy())).into_iter().filter(|pid| match process::said(*pid, "path") {
        Ok(process::Said::Text(p)) => whole(Path::new(&p)) == own,
        _ => false,
    }).collect()
}

/// Whether some copy of a program of the project is open.
pub fn is_open(rt: &Runtime, name: &str) -> bool {
    tested_app(rt, name).is_ok_and(|a| !copies(&expanded(&a.folder).join(expanded(&a.file))).is_empty())
}

/// Closes all the copies of a program of the project, or ends them.
pub fn end_tested_app(rt: &Runtime, name: &str, how: &str, a: &[Value]) -> Res<Value> {
    let app = tested_app(rt, name)?;
    let exe = expanded(&app.folder).join(expanded(&app.file));
    let ends = how.eq_ignore_ascii_case("terminate");
    let open = copies(&exe);
    if open.is_empty() {
        rt.log.as_testcomplete(|| Some(crate::said::not_open(&exe.display().to_string())));
        rt.note(Level::Warning, format!("{} is not open: there is nothing to close", app.name), "");
        return Ok(Value::Bool(ends));
    }
    let process = process::name_of(&exe.to_string_lossy()).to_string();
    let mut all = true;
    // All of them are asked at once, and have the same time.
    let time = a.first().map_or(Ok(CLOSING), |t| t.to_int().map(|t| Duration::from_millis(t.max(0) as u64)))?;
    let (limit, mut titles) = (Instant::now() + rt.config.patient(time), vec![]);
    if !ends {
        finish(rt);
        titles = open.iter().map(|pid| ask_to_close(*pid)).collect();
    }
    for (i, pid) in open.into_iter().enumerate() {
        let one = Process { name: process.clone(), pid: Some(process::one(pid)), index: 1 };
        if ends { drop(one.invoke(rt, how, a)?) } else { one.closed(rt, pid, titles[i].take(), time, limit)? }
        if process::ends(pid, if ends { Duration::from_secs(5) } else { Duration::ZERO }) {
            rt.log.as_testcomplete(|| Some(crate::said::ended(&exe.display().to_string(), ends)));
            rt.note(Level::Message, format!("{process} is not open any more (process {pid})"), "");
        } else {
            all = false;
        }
    }
    Ok(Value::Bool(all))
}

/// How many copies of a program have to be opened, when there are some already: as TestComplete, those that are missing, or all of them if it is told so.
pub fn missing_copies(open: usize, wanted: i64, more: bool) -> i64 {
    if more { wanted } else { (wanted - open as i64).max(0) }
}

/// Opens a program of the project, whatever it is, and gives the process of the last one. Without a number, as many as its list says; those that are
/// already open count, unless `more`.
pub fn run_tested_app(rt: &Runtime, name: &str, count: Option<i64>, more: bool) -> Res<Value> {
    let app = tested_app(rt, name)?;
    let wanted = count.filter(|n| *n > 0).unwrap_or(app.count).max(1);
    let exe = expanded(&app.folder).join(expanded(&app.file));
    let open = if more { vec![] } else { copies(&exe) };
    let missing = missing_copies(open.len(), wanted, more);
    if missing < wanted {
        rt.log.as_testcomplete(|| Some(crate::said::already_open(&exe.display().to_string(), open.len(), missing)));
        rt.note(Level::Warning, format!("{} was open already ({}): {}", app.name, open.len(), if missing == 0 { "it is not opened again".into() } else { format!("only {missing} more opened") }), "");
    }
    let mut last = open.first().map(|pid| Value::obj(Process { name: process::name_of(&exe.to_string_lossy()).into(), pid: Some(process::one(*pid)), index: 1 }));
    for _ in 0..missing {
        last = Some(open_tested_app(rt, &app)?);
    }
    Ok(last.unwrap_or(Value::Empty))
}

fn open_tested_app(rt: &Runtime, app: &crate::project::TestedApp) -> Res<Value> {
    match app.mode.as_str() {
        openguitest_formats::apps::SIMPLE => {}
        // With this one it would not be the same program: it has other files and other permissions.
        "RunAs" => return fail(format!("{} is not opened: the project says that it has to be as another user (RunAs), and that is not implemented", app.name)),
        other => rt.note(Level::Warning, format!("{} is opened as any program: its way in the project, {other}, is not implemented", app.name), ""),
    }
    let folder = expanded(&app.folder);
    let exe = folder.join(expanded(&app.file));
    let parameters = expanded(&app.parameters).to_string_lossy().into_owned();
    let own = expanded(&app.work);
    // Said before anything else: what Windows says of such a path does not help.
    let lacks = |path: &Path, what: String| crate::settings::undefined(&path.to_string_lossy(), &what).filter(|_| !path.exists());
    if let Some(e) = lacks(&exe, format!("{} cannot be opened, its path is {}", app.name, exe.display())).or_else(|| lacks(&own, format!("{} cannot be opened, its working folder is {}", app.name, own.display()))) {
        return fail(e);
    }
    // They may be for the program, that is opened all the same.
    if let Some(e) = crate::settings::undefined(&parameters, &format!("{} is opened with the parameters {parameters}", app.name)) {
        rt.note(Level::Warning, e, "");
    }
    // One that is not there does not matter to TestComplete.
    let lost = !own.as_os_str().is_empty() && !own.is_dir();
    let work = if own.as_os_str().is_empty() || lost { folder } else { own.clone() };
    finish(rt);
    let process = process::name_of(&exe.to_string_lossy()).to_string();
    if exe.extension().is_some_and(|e| ["bat", "cmd"].iter().any(|k| e.eq_ignore_ascii_case(k))) {
        run_script(rt, &exe, &parameters, &work)?;
        return Ok(Value::obj(Process::named("cmd")));
    }
    let tested = rt.project.map.process(&process).is_some();
    // The tests go on with the first one, if it stays.
    let before = tested && process::find(&process).is_some();
    let agent = Agent::start(&exe, &parameters, &work).map_err(Flow::Error)?;
    let pid = agent.pid;
    if let Some(p) = rt.config.settings.processor.filter(|_| tested) {
        agent.limit(p).map_err(Flow::Error)?;
        rt.log.add(Level::Message, format!("{process}, limited to {p} % of a core"), "");
    }
    let how = if parameters.is_empty() { String::new() } else { format!(" with {parameters}") };
    rt.log.as_testcomplete(|| Some(crate::said::started(&exe.display().to_string(), &parameters)));
    // For TestComplete it is a message.
    rt.note(Level::Message, format!("{process} running{how} (process {pid}){}", if before { ". Another one was open already" } else { "" }), if lost { format!("Its working folder does not exist, and it is opened in its own: {}", own.display()) } else { String::new() });
    // Another program does not take the place of the one that is being tested; and, if it is one that opens it, it may still come.
    if tested && !before {
        use_program(rt, agent);
        rt.opening.set(true);
    } else if gone(rt) {
        rt.agent.borrow_mut().take();
    }
    Ok(Value::obj(Process { name: process, pid: Some(process::one(pid)), index: 1 }))
}

/// A script usually prepares something for what comes next: it is waited for, but no more than for any other thing, because
/// it may also be one that stays open.
fn run_script(rt: &Runtime, script: &Path, parameters: &str, work: &Path) -> Res<()> {
    // Seen, as any that is opened. The tests of this program do not open windows.
    const NEW_CONSOLE: u32 = if cfg!(test) { 0x0800_0000 } else { 0x10 };
    if script.is_absolute() && !script.is_file() {
        return fail(format!("{} cannot be opened: it does not exist", script.display()));
    }
    let work = if work.is_dir() { work } else { Path::new("") };
    let opened = process::Opened::new(&format!("cmd.exe /c \"\"{}\" {parameters}\"", script.display()), work, NEW_CONSOLE).map_err(|e| Flow::Error(format!("{}: {e}", script.display())))?;
    rt.note(Level::Event, format!("{} running", script.display()), "");
    match opened.code(rt.config.patient(rt.config.auto_wait.get())) {
        Some(0) => {}
        Some(code) => rt.note(Level::Warning, format!("{} ended with code {}", script.display(), code as i32), ""),
        None => rt.log.add(Level::Message, format!("{} is still running", script.display()), ""),
    }
    Ok(())
}

/// Forms and controls of a program already open, as the agent sees them.
pub fn tree(agent: &mut Agent, hidden: bool) -> Result<(), String> {
    fn ask(agent: &mut Agent, r: Vec<Val>) -> Result<Val, String> {
        agent.ask(r).map_err(|t| match t {
            Trouble::Gone => "the application is not running".into(),
            Trouble::Busy(m) | Trouble::Failed(m) => m,
        })
    }
    fn show(agent: &mut Agent, o: &Val, depth: usize, hidden: bool) -> Result<(), String> {
        let d = ask(agent, vec![s("describe"), o.clone()])?;
        let d = d.list();
        let int = |i: usize| d.get(i).map_or(0, Val::int);
        if int(8) == 0 && !hidden {
            return Ok(());
        }
        let text = ["Caption", "Text"].iter().find_map(|p| match ask(agent, vec![s("get"), o.clone(), s(p), Val::List(vec![])]) {
            Ok(Val::Str(t)) if !t.is_empty() => Some(t.chars().take(60).collect::<String>().replace(['\r', '\n'], " ")),
            _ => None,
        });
        let state = format!("{}{}", if int(8) == 0 { " hidden" } else { "" }, if int(9) == 0 { " disabled" } else { "" });
        println!("{}{}: {} [{}, {}, {}x{}]{state} {}", "  ".repeat(depth), d[1].str(), d[0].str(), int(4), int(5), int(6), int(7), text.unwrap_or_default());
        for c in ask(agent, vec![s("children"), o.clone()])?.list().to_vec() {
            show(agent, &c, depth + 1, hidden)?;
        }
        Ok(())
    }
    for o in ask(agent, vec![s("children"), Val::Nil])?.list().to_vec() {
        show(agent, &o, 0, hidden)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The button of a dialog that Windows draws is found by the classes of its windows, and what is inside of a control of WPF, all together.
    #[test]
    fn dialogs_of_windows_are_not_controls() {
        let level = |properties: &[(&str, &str)]| {
            let inside: String = properties.iter().map(|(k, v)| format!("<Property Name=\"{k}\"><Value Value=\"{v}\" /></Property>")).collect();
            format!("<Child Name=\"x\" Key=\"{{{}}}\"><Properties>{inside}</Properties><Children>", properties[0].1)
        };
        let window_in = |levels: &[&[(&str, &str)]]| {
            let text = format!("<Root><Nodes Name=\"NameMapping\" Key=\"{{0}}\"><Children>{}{}</Children></Nodes><LogicalNodes Name=\"Aliases\" Owner=\"{{0}}\"><Children /></LogicalNodes></Root>", levels.iter().map(|l| level(l)).collect::<String>(), "</Children></Child>".repeat(levels.len()));
            let doc = roxmltree::Document::parse(&text).unwrap();
            let map = openguitest_formats::names::NameMap::load(doc.root_element()).unwrap();
            window_in_control(&map.nodes.iter().filter(|n| !n.criteria.is_empty()).collect::<Vec<_>>())
        };
        let (dialog, notify, button) = ([("WndClass", "#32770")], [("WndClass", "CtrlNotifySink")], [("WndClass", "Button")]);
        assert!(!window_in(&[&dialog, &[("FrameworkId", "DirectUI"), ("ObjectIdentifier", "Title")], &notify, &button]));
        assert!(window_in(&[&dialog, &[("WPFControlName", "Host")], &button]) && !window_in(&[&dialog, &button]));
    }

    /// `not` of Delphi leaves -1 as true, as in the programs that a test uses; 1, it does not.
    #[test]
    fn true_is_left_as_testcomplete_does() {
        assert_eq!((assigned(&Value::Bool(true)), assigned(&Value::Bool(false)), assigned(&Value::Int(1))), (Val::Int(-1), Val::Bool(false), Val::Int(1)));
    }

    #[test]
    fn keys_that_are_pressed_together() {
        let none = HWND::default();
        assert_eq!(chord(none, '^', "a"), Some((2, 0x41, "")));
        assert_eq!(chord(none, '!', "^[F4]b"), Some((3, 0x73, "b")));
        assert_eq!(chord(none, '~', "[Down][Down]"), Some((4, 0x28, "[Down]")));
        assert_eq!(chord(none, '^', "A"), Some((3, 0x41, "")));
        assert_eq!((chord(none, '^', "[nothing]"), chord(none, '^', "[F4")), (None, None));
    }

    #[test]
    fn several_items_of_a_list() {
        let h = unsafe { CreateWindowExW(Default::default(), windows::core::w!("LISTBOX"), None, WS_POPUP | WINDOW_STYLE(LBS_EXTENDEDSEL as u32), 0, 0, 90, 90, None, None, None, None) }.unwrap();
        for _ in 0..6 {
            send(h, LB_ADDSTRING, 0, windows::core::w!("x").as_ptr() as isize);
        }
        let chosen = || (0..6).filter(|i| send(h, LB_GETSEL, *i, 0) != 0).collect::<Vec<_>>();
        select_several(h, 1, 0);
        select_several(h, 4, 0x2000);
        assert_eq!(chosen(), [1, 2, 3, 4]);
        select_several(h, 2, 0x4000);
        assert_eq!(chosen(), [1, 3, 4]);
        select_several(h, 0, 0);
        assert_eq!(chosen(), [0]);
        unsafe { DestroyWindow(h) }.unwrap();
    }

    #[test]
    fn what_a_box_has_written() {
        let h = unsafe { CreateWindowExW(Default::default(), windows::core::w!("EDIT"), None, WS_POPUP, 0, 0, 90, 20, None, None, None, None) }.unwrap();
        let wide: Vec<u16> = "C:\\año\\a.xls".encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(h, WM_SETTEXT, None, Some(LPARAM(wide.as_ptr() as isize))) };
        assert_eq!(written(h), "C:\\año\\a.xls");
        unsafe { DestroyWindow(h) }.unwrap();
    }

    #[test]
    fn items_of_a_list_of_windows() {
        for (class, add, style) in [(windows::core::w!("COMBOBOX"), CB_ADDSTRING, CBS_DROPDOWNLIST), (windows::core::w!("LISTBOX"), LB_ADDSTRING, 0)] {
            let h = unsafe { CreateWindowExW(Default::default(), class, None, WS_POPUP | WINDOW_STYLE(style as u32), 0, 0, 90, 90, None, None, None, None) }.unwrap();
            for t in ["Todos (*.*)", "Año"] {
                let wide: Vec<u16> = t.encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(h, add, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
            assert_eq!(window_items(h).unwrap(), ["Todos (*.*)", "Año"]);
            unsafe { DestroyWindow(h) }.unwrap();
        }
    }

    #[test]
    fn a_list_says_where_its_items_are_without_going_inside() {
        // There is no program here to load the agent in, as in one of 64 bits.
        let rt = crate::tests::runtime_of(&[]);
        let h = unsafe { CreateWindowExW(Default::default(), windows::core::w!("LISTBOX"), None, WS_POPUP, 0, 0, 90, 90, None, None, None, None) }.unwrap();
        for _ in 0..3 {
            send(h, LB_ADDSTRING, 0, windows::core::w!("x").as_ptr() as isize);
        }
        let (first, third) = (rect(&rt, h, LB_GETITEMRECT, 0).ok().unwrap(), rect(&rt, h, LB_GETITEMRECT, 2).ok().unwrap());
        assert!(first.1 == 0 && first.3 > 0 && third.1 == first.3 * 2, "{first:?} {third:?}");
        assert!(rect(&rt, h, LB_GETITEMRECT, 9).is_err());
        unsafe { DestroyWindow(h) }.unwrap();
    }

    #[test]
    fn no_value_is_the_item_without_text() {
        let list = ["Pendiente".to_string(), "Validado".into(), String::new()];
        assert_eq!((item_index(&list, &Value::Empty).ok(), item_index(&list, &Value::Int(0)).ok()), (Some(2), Some(0)));
        assert!(item_index(&list[..2], &Value::Empty).is_err());
    }
}
