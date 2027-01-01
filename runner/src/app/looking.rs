//! `FindAll`, `FindAllChildren`, `FindEx`, `FindChildEx` and `WaitChild`, of any object; and what `Sys.Desktop` says of the windows that there are.

use super::*;

/// Whether an object has all those values. What is an action is never asked for.
fn suits(rt: &Runtime, o: &Rc<dyn Object>, wanted: &[(String, String)]) -> bool {
    wanted.iter().all(|(n, v)| {
        let low = n.to_ascii_lowercase();
        !ACTIONS.contains(&low.as_str()) && !["close", "terminate", "setfocus", "refresh"].contains(&low.as_str()) && o.invoke(rt, n, &[]).is_ok_and(|x| matches_pattern(v, &x.text()))
    })
}

/// Level by level, as TestComplete does unless it is told otherwise. Only the first one, or all of them.
fn within(rt: &Runtime, from: Vec<Rc<dyn Object>>, wanted: &[(String, String)], depth: i64, first: bool) -> Res<Vec<Rc<dyn Object>>> {
    let (mut level, mut out) = (from, vec![]);
    for left in (0..depth.max(1)).rev() {
        rt.over()?;
        for o in &level {
            if suits(rt, o, wanted) {
                out.push(o.clone());
                if first {
                    return Ok(out);
                }
            }
        }
        if left == 0 || level.is_empty() {
            break;
        }
        // One that closes meanwhile has nothing inside.
        level = level.iter().flat_map(|o| searched(rt, o).unwrap_or_default()).collect();
    }
    Ok(out)
}

/// What an object answers to them: itself, when it is looked for too, and how what is inside of it is got.
pub(super) fn looked(rt: &Runtime, low: &str, a: &[Value], itself: impl Fn() -> Option<Rc<dyn Object>>, below: impl Fn() -> Res<Vec<Rc<dyn Object>>>) -> Option<Res<Value>> {
    if !["findall", "findallchildren", "findex", "findchildex", "waitchild"].contains(&low) {
        return None;
    }
    let number = |i: usize, other: i64| a.get(i).filter(|v| !v.is_empty()).map_or(Ok(other), Value::to_int);
    let begun = Instant::now();
    let until = |time: i64, look: &dyn Fn() -> Res<Option<Value>>, none: String| loop {
        rt.over()?;
        if let Some(v) = look()? {
            return Ok(v);
        }
        if begun.elapsed() >= Duration::from_millis(time.max(0) as u64) {
            return Ok(missing(none));
        }
        pause();
    };
    Some((|| {
        if low == "waitchild" {
            let plain = |t: &str| t.replace('"', "'").to_lowercase();
            let wanted = plain(&a.first().map(Value::text).unwrap_or_default());
            // The whole name of a process says which one it is among those that are called alike, and that takes long: only of those that may be.
            let may = |o: &Rc<dyn Object>| !is_process(&**o) || wanted.contains(['*', '?']) || wanted.contains(&o.describe().to_lowercase());
            let look = || Ok(below()?.into_iter().filter(may).find(|o| o.invoke(rt, "Name", &[]).is_ok_and(|n| matches_pattern(&wanted, &plain(&n.text())))).map(Value::Obj));
            return until(number(1, 0)?, &look, wanted.clone());
        }
        let wanted = conditions(a.first().unwrap_or(&Value::Empty), a.get(1).unwrap_or(&Value::Empty))?;
        let own = || itself().filter(|o| ["findall", "findex"].contains(&low) && suits(rt, o, &wanted));
        let depth = number(2, 1)?;
        if low.starts_with("findall") {
            let all = own().into_iter().chain(within(rt, below()?, &wanted, depth, false)?);
            return Ok(Value::List(Rc::new(all.map(Value::Obj).collect())));
        }
        let look = || Ok(match own() { Some(o) => Some(o), None => within(rt, below()?, &wanted, depth, true)?.pop() }.map(Value::Obj));
        until(number(4, 0)?, &look, told(&wanted))
    })())
}

/// The window of that number, of any program.
pub(super) fn window_numbered(handle: &Value) -> Res<Value> {
    let n = handle.to_int()?;
    if unsafe { IsWindow(Some(hwnd(n as isize))) }.as_bool() { Ok(Value::obj(Window(n as isize))) } else { fail(format!("Cannot find the window with handle {n}.")) }
}

/// `Sys.Desktop.…`, besides its size, where the mouse is and its picture.
pub(super) fn desktop(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    let window = |h: HWND, name: &str| if h.is_invalid() { missing(String::from(name)) } else { Value::obj(Window(h.0 as isize)) };
    let int = |i: usize| a.get(i).map_or(Ok(0), Value::to_int).map(|n| n as i32);
    Some(match low {
        "windowfromhandle" => window_numbered(a.first().unwrap_or(&Value::Empty)),
        "activewindow" => Ok(window(unsafe { GetForegroundWindow() }, "Sys.Desktop.ActiveWindow")),
        "focusedwindow" => {
            let mut all = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            let _ = unsafe { GetGUIThreadInfo(0, &mut all) };
            Ok(window(if all.hwndFocus.is_invalid() { unsafe { GetForegroundWindow() } } else { all.hwndFocus }, "Sys.Desktop.FocusedWindow"))
        }
        "objectfrompoint" => (|| {
            let at = POINT { x: int(0)?, y: int(1)? };
            Ok(window(crate::screen::real(|| unsafe { WindowFromPoint(at) }), "Sys.Desktop.ObjectFromPoint"))
        })(),
        "pictureundermouse" => (|| {
            let (width, height) = (int(0)?, int(1)?);
            if width <= 0 || height <= 0 {
                return fail("PictureUnderMouse needs a width and a height");
            }
            let mut at = POINT::default();
            let _ = crate::screen::real(|| unsafe { GetCursorPos(&mut at) });
            let all = of_desktop(rt)?;
            // Near an edge it is moved inside, so that it measures what is asked for.
            let place = |at: i32, size: i32, from: i32, whole: usize| (at - from - size / 2).clamp(0, (whole as i32 - size).max(0));
            let (x, y) = (place(at.x, width, all.left, all.width), place(at.y, height, all.top, all.height));
            all.part(all.left + x, all.top + y, width as usize, height as usize).map(Taken::new).ok_or_else(|| Flow::Error("the area is outside the picture".into()))
        })(),
        "mousedown" | "mouseup" | "keydown" | "keyup" => (|| {
            let code = int(0)? as u16;
            finish(rt);
            if low.starts_with("key") { hand::hold_key(rt, code, low == "keyup")? } else { hand::hold_button(rt, code, int(1)?, int(2)?, low == "mouseup")? }
            Ok(Value::Empty)
        })(),
        _ => return None,
    })
}
