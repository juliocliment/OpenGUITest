//! A program, a window or a control as it is now, with what is inside of it if it is asked for: for `aqObject.SaveObjectSnapshotToFile`, for `Objects.Save` and for the inspector.

use crate::app;
use crate::host::{arg, text, writable};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use crate::objects::{Control, Live};
use openguitest_formats::objects::{self as files, Kept, Property, sort};
use std::rc::Rc;

/// What is kept of each kind of object.
const OF_SYS: &str = "ChildCount CPU CPUCount Exists FullName HostName Id MemUsage Name UserName";
const OF_PROCESS: &str = "ChildCount CommandLine Exists FullName Id Index MemUsage Name Path Priority ProcessName ProcessType ThreadCount UserName";
const OF_CONTROL: &str = "ChildCount Enabled Exists FullName Height Id Index Left Name Top Visible VisibleOnScreen Width WndCaption WndClass";

struct How {
    inside: bool,
    all: bool,
    fields: bool,
    /// Those that are asked for by their names.
    others: Vec<String>,
}

/// What `Objects` keeps of any control, besides what its program says of it.
const OF_STORED: &str = "ChildCount ControlId Enabled Exists Focused FullName Handle Height Id Index Left MappedName Name ScreenLeft ScreenTop Top Unicode Visible VisibleOnScreen Width WndCaption WndClass";
/// What TestComplete adds to some of them, that is read without doing anything.
const EXTENDED: [&str; 11] = ["wChecked", "wColumnCount", "wItemCount", "wItemList", "wReadOnly", "wRowCount", "wSelectedItem", "wSelection", "wState", "wText", "wValue"];

/// The type of a value, as TestComplete numbers it, and how it writes it.
pub fn valued(v: &Value) -> (&'static str, String) {
    match v {
        Value::Bool(_) => (sort::BOOLEAN, v.text()),
        Value::Int(_) | Value::Float(_) => (sort::INTEGER, v.text()),
        Value::Obj(_) => (sort::OBJECT, "(Object)".into()),
        v => (sort::TEXT, v.text()),
    }
}

fn child(rt: &Runtime, o: &Rc<dyn Object>, how: &How) -> Res<Kept> {
    rt.over()?;
    let sys = crate::host::is_global(&**o);
    let program = !sys && app::is_process(&**o);
    let mut names: Vec<String> = if sys { OF_SYS } else if program { OF_PROCESS } else { OF_CONTROL }.split(' ').map(String::from).collect();
    if (how.all || how.fields) && !sys && !program && let Ok(members) = app::members(rt, o) {
        let wanted = |m: &serde_json::Value| m["kind"] == "property" && how.all || m["kind"] == "field" && how.fields;
        names.extend(members.as_array().into_iter().flatten().filter(|m| wanted(m)).filter_map(|m| m["name"].as_str().map(String::from)));
    }
    names.extend(how.others.iter().cloned());
    in_order(&mut names);
    // What it does not have is left out.
    let values: Vec<(String, Value)> = names.into_iter().filter_map(|n| o.invoke(rt, &n, &[]).ok().map(|v| (n, v))).filter(|v| files::can_be_kept(&v.1.text())).collect();
    let name = values.iter().find(|v| v.0 == "Name").map_or_else(|| o.describe(), |v| v.1.text());
    let properties = values.iter().map(|(n, v)| {
        let (sort, value) = valued(v);
        Property { name: n.clone(), sort: sort.into(), kind: "0".into(), selected: true, value, ..Default::default() }
    }).collect();
    let mut children = Vec::new();
    for i in if how.inside { app::inside(rt, o)? } else { vec![] } {
        // One that is not there any more does not stop the rest.
        match child(rt, &i, how) {
            Err(Flow::Error(_)) => {}
            other => children.push(other?),
        }
    }
    Ok(Kept { name, class: String::new(), kind: "0".into(), selected: true, properties, children })
}

fn in_order(names: &mut Vec<String>) {
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
}

/// A control for `Objects`, with all that is known of it, and with the category and the kind of what is known to have them. Without what is an object, as TestComplete.
/// `chosen` says what of all that is wanted, and `more` are others that are asked for by their names.
pub fn stored(rt: &Runtime, live: &Control, name: String, inside: bool, chosen: &dyn Fn(&str) -> bool, more: &[String]) -> Res<Kept> {
    rt.over()?;
    let o = &live.object;
    let program = app::is_process(&**o);
    let own: Vec<&str> = if program { OF_PROCESS } else { OF_STORED }.split(' ').collect();
    // One that has nothing of its own, as a window of Windows, only has the others. One that does not answer is an error: it would look as if it had no more.
    let mut of_it = if program { vec![] } else { app::own_members(rt, o)? };
    let net = live.net;
    if net {
        // Its own ones, and not those of the accessibility, that TestComplete does not have.
        of_it.retain(|m| m["class"] != "UI Automation");
        // For the accessibility a box with a number is a list that unfolds.
        if live.read("ClrClassName")?.text() == "NumericUpDown" {
            of_it.retain(|m| m["kind"] != "testcomplete");
            of_it.push(serde_json::json!({"name": "wValue", "kind": "testcomplete"}));
        }
    }
    let found = |n: &str| of_it.iter().find(|m| m["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(n)));
    let mut names: Vec<String> = own.iter().copied().chain(EXTENDED.into_iter().filter(|n| found(n).is_some() || *n == "wText" && of_it.is_empty())).map(String::from).collect();
    names.extend(of_it.iter().filter(|m| m["kind"] == "property" || m["kind"] == "field").filter_map(|m| m["name"].as_str().map(String::from)));
    // Hidden above by those of the accessibility with the same name.
    if net && let Ok(Some(_)) = live.own("Value") {
        names.push("Value".into());
    }
    names.extend(more.iter().filter(|n| found(n).is_none_or(|m| m["kind"] != "method")).cloned());
    names.retain(|n| chosen(n));
    in_order(&mut names);
    let mut properties = Vec::new();
    for n in names {
        let value = match live.read(&n) {
            Ok(Value::Obj(_)) | Err(Flow::Error(_)) => continue,
            other => other?,
        };
        let (mut sort, text) = valued(&value);
        if !files::can_be_kept(&text) {
            continue;
        }
        if matches!(value, Value::Float(_)) {
            sort = sort::DECIMAL;
        }
        let extended = EXTENDED.iter().any(|e| e.eq_ignore_ascii_case(&n));
        let known = own.iter().any(|k| k.eq_ignore_ascii_case(&n));
        let kind = if found(&n).is_some_and(|m| m["kind"] == "field") { "4" } else if ["WndCaption", "wText", "wValue"].contains(&n.as_str()) || found(&n).is_some_and(|m| m["writable"] == true) { "3" } else { "0" };
        let category = if extended { "Extended" } else if net && !known { ".NET" } else { "" };
        properties.push(Property { name: n, category: category.into(), sort: sort.into(), kind: kind.into(), selected: true, value: text });
    }
    let class = if program { String::new() } else { o.invoke(rt, "WndClass", &[]).map(|v| v.text()).unwrap_or_default() };
    let mut children = Vec::new();
    if inside {
        for (name, i) in live.inside()? {
            children.push(stored(rt, &i, name, true, chosen, more)?);
        }
    }
    Ok(Kept { name, class, kind: app::sort_for_store(rt, o).into(), selected: true, properties, children })
}

/// The same for the inspector, as the text of a file: what TestComplete chooses by itself is chosen, and the rest is there to choose from.
pub fn offered(rt: &Runtime, o: &Rc<dyn Object>, inside: bool) -> Res<String> {
    fn choose(k: &mut Kept) {
        for p in &mut k.properties {
            p.selected = ["Enabled", "Visible", "WndCaption"].contains(&p.name.as_str()) || p.category == "Extended" && p.name != "wValue";
        }
        k.children.iter_mut().for_each(choose);
    }
    let mut kept = stored(rt, &Control::new(rt, o.clone()), crate::objects::called(rt, o)?, inside, &|_| true, &[])?;
    choose(&mut kept);
    Ok(files::written(&kept, files::STORED))
}

/// `(AObject, FileName, SaveRecursive, SaveAllProperties, AdditionalProperties, SaveFields, SaveMethods, Depth)`
pub fn save(rt: &Runtime, a: &[Value]) -> Res<bool> {
    let Value::Obj(o) = arg(a, 0) else { return fail("Parameter type mismatch") };
    let o = app::arrived(rt, &o)?;
    if !app::of_program(&*o) && !(crate::host::is_global(&*o) && o.describe().eq_ignore_ascii_case("sys")) {
        rt.note(Level::Error, "A call to the SaveObjectSnapshot method failed. Unable to save a snapshot of the objects of the specified type.", "");
        return Ok(false);
    }
    let yes = |i: usize| a.get(i).filter(|v| !v.is_empty()).map_or(Ok(false), Value::truthy);
    let others = text(a, 4).split([';', ',', '\n']).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
    let how = How { inside: yes(2)?, all: yes(3)?, others, fields: yes(5)? };
    let out = files::written(&child(rt, &o, &how)?, 0);
    let file = writable(rt, &text(a, 1))?;
    let done = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, out));
    done.map(|()| true).map_err(|e| Flow::Error(format!("{}: {e}", file.display())))
}
