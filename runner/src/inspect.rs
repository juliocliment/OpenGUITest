//! `inspect <pid>`: what an object inspector needs, asked by another program. One JSON object per
//! line on standard input and one per line as the answer, until the input is closed.
//!
//!   {"id":1,"do":"tree","hidden":false}                       everything
//!   {"id":1,"do":"tree","hidden":true,"object":n,"depth":1}   only what is inside a control, so many levels
//!   {"id":2,"do":"members","object":n}
//!   {"id":3,"do":"get","object":n,"member":"Cells","args":[0,1]}
//!   {"id":4,"do":"at","x":100,"y":200}                        in real pixels of the screen, as the area that it gives
//!   {"id":6,"do":"where","object":n}                          its area, in the same way
//!   {"id":7,"do":"picture","object":n}                        how it is seen now: a PNG, with two digits for each byte
//!   {"id":8,"do":"record","on":true}                          takes note of what is done with the program (`record.rs`), or not any more
//!   {"id":8,"do":"record","on":true,"check":true}             the next click does not get to the program: it says what has to be checked
//!   {"id":9,"do":"recorded"}                                  the steps since the last time
//!   {"id":5,"do":"rows","object":n}                           what a stored table is compared with, whole
//!   {"id":10,"do":"store","object":n,"inside":true}           the file of `Objects` that would keep it, with all its properties: only the usual ones are chosen

use crate::agent::Val;
use crate::app;
use crate::record;
use crate::runtime::Runtime;
use crate::value::{Flow, Res, Value, fail};
use serde_json::{Value as Json, json};
use std::io::{BufRead, Write};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, LogicalToPhysicalPointForPerMonitorDPI, GetWindowDpiAwarenessContext, PhysicalToLogicalPointForPerMonitorDPI, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint};

pub fn serve(rt: &Runtime) -> Result<bool, String> {
    // Apart: borrowed in the call, it would be so until the end, and nothing could be asked.
    let pid = rt.agent.borrow().as_ref().map_or(0, |a| a.pid);
    attend(&mut record::Delphi::new(rt), pid)
}

impl Program for record::Delphi<'_> {
    fn answer(&mut self, q: &Json) -> Result<Json, String> {
        answer(self.runtime(), q).map_err(|e| if let Flow::Error(m) = e { m } else { "the request was interrupted".into() })
    }
}

/// A program that can be looked at, whatever it is made with.
pub trait Program: record::Eyes {
    fn answer(&mut self, q: &Json) -> Result<Json, String>;
}

/// Answers what is asked about a program, and takes note of what is done with it when it is told to.
pub fn attend(program: &mut dyn Program, pid: u32) -> Result<bool, String> {
    enum News {
        Line(std::io::Result<String>),
        Done(record::Raw),
    }
    let mut out = std::io::stdout().lock();
    let (send, news) = std::sync::mpsc::channel();
    let lines = send.clone();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines() {
            if lines.send(Some(News::Line(l))).is_err() {
                return;
            }
        }
        let _ = lines.send(None);
    });
    let mut recorder = record::Recorder::default();
    while let Ok(Some(n)) = news.recv() {
        let line = match n {
            News::Done(raw) => {
                recorder.note(program, raw);
                continue;
            }
            News::Line(l) => l.map_err(|e| e.to_string())?,
        };
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Json>(&line) {
            Err(e) => json!({"id": null, "error": format!("the request is not understood: {e}")}),
            Ok(request) if request["do"] == "record" => {
                if request["on"].as_bool().unwrap_or(false) {
                    recorder.begin(pid, || {
                        let (raw, all) = std::sync::mpsc::channel();
                        let on = send.clone();
                        std::thread::spawn(move || all.into_iter().map_while(|r| on.send(Some(News::Done(r))).ok()).for_each(drop));
                        raw
                    });
                    recorder.ask_check(request["check"].as_bool().unwrap_or(false));
                } else {
                    recorder.end(program);
                }
                json!({"id": request["id"], "ok": recorder.take(program)})
            }
            Ok(request) if request["do"] == "recorded" => json!({"id": request["id"], "ok": recorder.take(program)}),
            Ok(request) => match program.answer(&request) {
                Ok(v) => json!({"id": request["id"], "ok": v}),
                Err(m) => json!({"id": request["id"], "error": m}),
            },
        };
        writeln!(out, "{answer}").and_then(|_| out.flush()).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

fn answer(rt: &Runtime, request: &Json) -> Res<Json> {
    let object = || request["object"].as_u64().and_then(|o| u32::try_from(o).ok()).ok_or_else(|| Flow::Error("the object is missing".into()));
    match request["do"].as_str().unwrap_or("") {
        "tree" => {
            let hidden = request["hidden"].as_bool().unwrap_or(false);
            let from = if request["object"].is_null() { Val::Nil } else { Val::Obj(object()?) };
            let depth = request["depth"].as_u64().unwrap_or(u64::MAX);
            if depth == 0 {
                return fail("depth is 1 or more");
            }
            children(rt, from)?.into_iter().filter_map(|o| node(rt, o, hidden, depth).transpose()).collect::<Res<Vec<_>>>().map(Json::Array)
        }
        "members" => members(rt, object()?),
        "get" => {
            let args: Vec<Value> = request["args"].as_array().into_iter().flatten().map(from_json).collect();
            let (o, member) = (app::numbered(object()?), request["member"].as_str().unwrap_or(""));
            // Step by step, to look at each name before using it: "get" reads and never does anything.
            let steps: Vec<&str> = member.split('.').map(str::trim).collect();
            let (last, before) = steps.split_last().unwrap_or((&"", &[]));
            let mut at = o;
            for step in before {
                reads(rt, &at, step)?;
                let Value::Obj(next) = at.invoke(rt, step, &[])? else { return fail(format!("'{step}' is not an object")) };
                at = next;
            }
            reads(rt, &at, last)?;
            Ok(shown(&at.invoke(rt, last, &args)?))
        }
        "at" => {
            let int = |k: &str| request[k].as_i64().and_then(|n| i32::try_from(n).ok()).ok_or_else(|| Flow::Error(format!("{k} is missing")));
            at(rt, int("x")?, int("y")?)
        }
        "where" => {
            let c = control(rt, object()?)?;
            Ok(json!({"area": on_screen(&c), "visible": c.visible}))
        }
        "picture" => picture(rt, object()?),
        "rows" => {
            Ok(app::whole_control(rt, &app::numbered(object()?))?.json())
        }
        "store" => stored(rt, &app::numbered(object()?), request),
        other => fail(format!("unknown request '{other}': tree, members, get, at, where, picture, rows, store")),
    }
}

/// The answer to `store`, whatever the program is made with.
pub fn stored(rt: &Runtime, o: &std::rc::Rc<dyn crate::value::Object>, request: &Json) -> Res<Json> {
    Ok(json!({"file": crate::snapshot::offered(rt, o, request["inside"].as_bool().unwrap_or(false))?}))
}

/// What TestComplete adds and only reads.
const READS: &[&str] = &[
    "exists", "visibleonscreen", "wndclass", "wndcaption", "wtext", "wselection", "wstate", "wchecked", "witemcount", "witemlist", "witem", "wselecteditem",
    "wrowcount", "wcolumncount", "wvalue",
];

/// An error when a member is something to do and not something to read.
fn reads(rt: &Runtime, o: &std::rc::Rc<dyn crate::value::Object>, member: &str) -> Res<()> {
    let Some(n) = app::native(Value::Obj(o.clone())) else { return fail(format!("'{member}' cannot be read here")) };
    if member.is_empty() || !member.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return fail(format!("'{member}' is not a name"));
    }
    if READS.contains(&member.to_ascii_lowercase().as_str()) {
        return Ok(());
    }
    match app::ask(rt, vec![Val::Str("kind".into()), Val::Obj(n), Val::Str(member.into())])?.str() {
        // Text and Caption: each control publishes only one of them, and both are read.
        "property" | "field" | "indexed" => Ok(()),
        "" if ["text", "caption"].contains(&member.to_ascii_lowercase().as_str()) => Ok(()),
        "" => fail(format!("it has no '{member}'")),
        _ => fail(format!("'{member}' is an action: get only reads")),
    }
}

fn from_json(v: &Json) -> Value {
    match v {
        Json::Null => Value::Empty,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n.as_i64().map_or_else(|| Value::Float(n.as_f64().unwrap_or(0.0)), Value::Int),
        v => Value::str(v.as_str().map_or_else(|| v.to_string(), String::from)),
    }
}

/// `{"value": text, "object": number}`: one of them, or none when it is empty.
fn shown(v: &Value) -> Json {
    match app::native(v.clone()) {
        Some(o) => json!({"value": null, "object": o}),
        None => json!({"value": v.text(), "object": null}),
    }
}

pub fn children(rt: &Runtime, of: Val) -> Res<Vec<u32>> {
    Ok(app::ask(rt, vec![Val::Str("children".into()), of])?.list().iter().filter_map(|v| if let Val::Obj(o) = v { Some(*o) } else { None }).collect())
}

struct Control {
    class: String,
    name: String,
    window: i64,
    area: [i64; 4],
    visible: bool,
    enabled: bool,
}

fn control(rt: &Runtime, o: u32) -> Res<Control> {
    let d = app::ask(rt, vec![Val::Str("describe".into()), Val::Obj(o)])?;
    let d = d.list();
    let (text, int) = (|i: usize| d.get(i).map_or(String::new(), |v| v.str().to_string()), |i: usize| d.get(i).map_or(0, Val::int));
    Ok(Control { class: text(0), name: text(1), window: int(2), area: [4, 5, 6, 7].map(int), visible: int(8) != 0, enabled: int(9) != 0 })
}

/// A control with what is inside, or nothing if it is hidden and those are not wanted. In the last
/// level `more` says whether there is something else to ask for.
fn node(rt: &Runtime, o: u32, hidden: bool, depth: u64) -> Res<Option<Json>> {
    let c = control(rt, o)?;
    if !c.visible && !hidden {
        return Ok(None);
    }
    let texts = values(rt, o, &["Caption", "Text"])?;
    let text = texts.into_iter().find_map(|v| v.ok().map(|v| v.text()).filter(|t| !t.is_empty())).unwrap_or_default();
    let inside = children(rt, Val::Obj(o))?;
    let more = depth == 1 && !inside.is_empty();
    let inside = if depth == 1 { vec![] } else { inside };
    let inside = inside.into_iter().filter_map(|o| node(rt, o, hidden, depth - 1).transpose()).collect::<Res<Vec<_>>>()?;
    let [x, y, width, height] = c.area;
    Ok(Some(json!({
        "object": o, "class": c.class, "name": c.name, "text": text, "x": x, "y": y, "width": width, "height": height,
        "visible": c.visible, "enabled": c.enabled, "children": inside, "more": more,
    })))
}

fn values(rt: &Runtime, o: u32, names: &[&str]) -> Res<Vec<Result<Value, String>>> {
    let names = names.iter().map(|n| Val::Str((*n).into())).collect();
    let all = app::ask(rt, vec![Val::Str("values".into()), Val::Obj(o), Val::List(names)])?;
    Ok(all.list().iter().map(|v| match v.list() {
        [Val::Bool(true), v] => Ok(app::to_value(v.clone())),
        [_, e] => Err(e.str().into()),
        _ => Err(String::new()),
    }).collect())
}

pub fn members(rt: &Runtime, o: u32) -> Res<Json> {
    let all = app::ask(rt, vec![Val::Str("members".into()), Val::Obj(o)])?;
    let field = |m: &Val, i: usize| m.list().get(i).map_or(String::new(), |v| v.str().to_string());
    let readable: Vec<String> = all.list().iter().filter(|m| ["property", "field"].contains(&field(m, 0).as_str())).map(|m| field(m, 2)).collect();
    // In blocks: the program attends each one in its main thread.
    let mut read = std::collections::HashMap::new();
    for block in readable.chunks(40) {
        let names: Vec<&str> = block.iter().map(String::as_str).collect();
        for (n, v) in block.iter().zip(values(rt, o, &names)?) {
            read.insert(n.clone(), v.map_or(json!({"value": null, "object": null}), |v| shown(&v)));
        }
    }
    let mut out: Vec<Json> = all.list().iter().map(|m| {
        let name = field(m, 2);
        let value = read.get(&name).cloned().unwrap_or(json!({"value": null, "object": null}));
        let params: Vec<Json> = m.list().get(5).map_or(&[][..], Val::list).iter()
            .map(|p| json!({"name": field(p, 0), "type": field(p, 1), "var": p.list().get(2) == Some(&Val::Bool(true))})).collect();
        json!({
            "name": name, "kind": field(m, 0), "class": field(m, 1), "type": field(m, 3), "writable": m.list().get(4) == Some(&Val::Bool(true)),
            "value": value["value"], "object": value["object"], "params": params, "result": field(m, 6),
        })
    }).collect();
    for (class, names) in app::MEMBERS {
        if app::ask(rt, vec![Val::Str("inherits".into()), Val::Obj(o), Val::Str((*class).into())])? == Val::Bool(true) {
            out.extend(names.split(' ').map(|n| json!({
                "name": n, "kind": "testcomplete", "class": class, "type": "", "writable": false, "value": null, "object": null, "params": [], "result": "",
            })));
        }
    }
    Ok(Json::Array(out))
}

/// A control as it is seen, also when other programs cover it. Nothing when it is not seen.
fn picture(rt: &Runtime, o: u32) -> Res<Json> {
    let c = control(rt, o)?;
    let pid = rt.agent.borrow().as_ref().map_or(0, |a| a.pid);
    if !c.visible {
        return Ok(Json::Null);
    }
    // With the measures of the program itself, that are those of the area.
    let all = unsafe {
        let own = GetWindowDpiAwarenessContext(HWND(c.window as isize as *mut _));
        let before = SetThreadDpiAwarenessContext(own);
        let all = crate::screen::capture(pid);
        if !before.0.is_null() {
            SetThreadDpiAwarenessContext(before);
        }
        all
    };
    let png = all.and_then(|p| p.part(c.area.map(|n| n as i32))?.png());
    Ok(png.map_or(Json::Null, |p| json!({"png": p.iter().map(|b| format!("{b:02x}")).collect::<String>()})))
}

/// Does something seeing the screen with its real pixels, whatever the scale of each monitor.
pub fn real<T>(what: impl FnOnce() -> T) -> T {
    unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let out = what();
        SetThreadDpiAwarenessContext(before);
        out
    }
}

/// Where a control is on the screen, in its real pixels. The program may see another size, when it knows nothing of scales.
fn on_screen(c: &Control) -> [i64; 4] {
    let [x, y, width, height] = c.area;
    let window = unsafe { GetAncestor(HWND(c.window as isize as *mut _), GA_ROOT) };
    let corner = |x: i64, y: i64| {
        let mut p = POINT { x: x as i32, y: y as i32 };
        let _ = unsafe { LogicalToPhysicalPointForPerMonitorDPI(Some(window), &mut p) };
        (i64::from(p.x), i64::from(p.y))
    };
    if window.is_invalid() {
        return c.area;
    }
    let ((left, top), (right, bottom)) = (corner(x, y), corner(x + width, y + height));
    [left, top, right - left, bottom - top]
}

/// Name and class of a control, as in the chain that `at` gives.
pub fn named(rt: &Runtime, o: u32) -> Res<Json> {
    control(rt, o).map(|c| json!({"name": c.name, "class": c.class}))
}

/// A point of the screen, in its real pixels, inside a control and with the measures of the program.
pub fn inside(rt: &Runtime, o: u32, x: i32, y: i32) -> Res<(i64, i64)> {
    let c = control(rt, o)?;
    let [left, top, width, _] = on_screen(&c);
    let scale = if width > 0 { c.area[2] as f64 / width as f64 } else { 1.0 };
    let part = |n: i64| (n as f64 * scale).round() as i64;
    Ok((part(i64::from(x) - left), part(i64::from(y) - top)))
}

/// Deepest visible control at a point of the screen, in its real pixels, if it is of the program: with those that contain it, and
/// whether it can be told from the ones next to it.
pub fn at(rt: &Runtime, x: i32, y: i32) -> Res<Json> {
    let top = real(|| unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) });
    let mut p = POINT { x, y };
    let _ = unsafe { PhysicalToLogicalPointForPerMonitorDPI(Some(top), &mut p) };
    let (x, y, top) = (i64::from(p.x), i64::from(p.y), top.0 as isize as i64);
    let mut chain: Vec<(u32, Control)> = Vec::new();
    let mut beside: Vec<u32> = children(rt, Val::Nil)?;
    let mut level = None;
    for o in &beside {
        if let Some(c) = control(rt, *o).ok().filter(|c| top != 0 && c.window as i32 == top as i32) {
            level = Some((*o, c));
            break;
        }
    }
    while let Some(found) = level.take() {
        let inside = children(rt, Val::Obj(found.0))?;
        chain.push(found);
        // The last ones are drawn over the first.
        for o in inside.iter().rev() {
            let Ok(c) = control(rt, *o) else { continue };
            let [left, top, width, height] = c.area;
            if c.visible && (left..left + width).contains(&x) && (top..top + height).contains(&y) {
                level = Some((*o, c));
                break;
            }
        }
        if level.is_some() {
            beside = inside;
        }
    }
    let Some((o, c)) = chain.last() else { return Ok(Json::Null) };
    let twin = beside.iter().filter(|b| *b != o).any(|b| control(rt, *b).is_ok_and(|b| !c.name.is_empty() && b.name.eq_ignore_ascii_case(&c.name) && b.class == c.class));
    // All those with a window of their own have it, and reading it does nothing.
    let windowed = values(rt, *o, &["Showing"])?.iter().any(|v| v.is_ok());
    let chain: Vec<Json> = chain.iter().map(|(_, c)| json!({"name": c.name, "class": c.class})).collect();
    Ok(json!({"object": o, "area": on_screen(c), "chain": chain, "twin": twin, "windowed": windowed}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_UNAWARE;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GetWindowRect, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP};
    use windows::core::w;

    /// A window as that of a program that knows nothing of scales, in each monitor. It is never seen.
    #[test]
    fn a_control_is_where_it_is_seen_whatever_the_scale() {
        for (x, y) in [(300, 200), (1700, 900), (4000, 300)] {
            unsafe {
                let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
                let h = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP, x, y, 240, 90, None, None, None, None).unwrap();
                let (mut own, mut seen) = (RECT::default(), RECT::default());
                GetWindowRect(h, &mut own).unwrap();
                SetThreadDpiAwarenessContext(before);
                real(|| GetWindowRect(h, &mut seen)).unwrap();
                let c = Control {
                    class: String::new(), name: String::new(), window: h.0 as isize as i64, area: [own.left, own.top, own.right - own.left, own.bottom - own.top].map(i64::from),
                    visible: true, enabled: true,
                };
                let [left, top, width, height] = on_screen(&c);
                let near = |a: i64, b: i32| (a - i64::from(b)).abs() <= 2;
                assert!(near(left, seen.left) && near(top, seen.top) && near(left + width, seen.right) && near(top + height, seen.bottom), "{own:?} {seen:?} {:?}", [left, top, width, height]);
                // And back: the point that the mouse says is inside.
                let mut p = POINT { x: seen.left + 30, y: seen.top + 30 };
                assert!(PhysicalToLogicalPointForPerMonitorDPI(Some(h), &mut p).as_bool());
                assert!(p.x > own.left && p.x < own.left + 32 && p.y > own.top && p.y < own.top + 32, "{p:?} {own:?}");
                println!("{own:?} -> {seen:?}");
                DestroyWindow(h).unwrap();
            }
        }
    }
}
