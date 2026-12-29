//! `aqObject.SaveObjectSnapshotToFile`: a program, a window or a control as it is now, in the file of XML that TestComplete writes, with what is inside of it if it is asked for.

use crate::app;
use crate::host::{arg, text, writable};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::xml::escape;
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

fn property(name: &str, v: &Value, tabs: &str) -> String {
    let (sort, said) = match v {
        Value::Bool(b) => (3, if *b { "True" } else { "False" }.to_string()),
        Value::Int(_) | Value::Float(_) => (1, v.text()),
        Value::Obj(_) => (7, "(Object)".into()),
        v => (2, v.text()),
    };
    let head = format!("{tabs}<property name=\"{}\" type=\"{sort}\" kind=\"0\" selected=\"True\" basic=\"False\" value=\"{}\"", escape(name), escape(&said));
    if sort == 7 { format!("{head}>\r\n{tabs}\t<properties />\r\n{tabs}</property>\r\n") } else { format!("{head} />\r\n") }
}

fn child(rt: &Runtime, o: &Rc<dyn Object>, how: &How, depth: usize, out: &mut String) -> Res<()> {
    rt.over()?;
    let sys = crate::host::is_global(&**o);
    let program = !sys && app::is_process(&**o);
    let mut names: Vec<String> = if sys { OF_SYS } else if program { OF_PROCESS } else { OF_CONTROL }.split(' ').map(String::from).collect();
    if (how.all || how.fields) && !sys && !program && let Ok(members) = app::members(rt, o) {
        let wanted = |m: &serde_json::Value| m["kind"] == "property" && how.all || m["kind"] == "field" && how.fields;
        names.extend(members.as_array().into_iter().flatten().filter(|m| wanted(m)).filter_map(|m| m["name"].as_str().map(String::from)));
    }
    names.extend(how.others.iter().cloned());
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    // What it does not have is left out.
    let values: Vec<(String, Value)> = names.into_iter().filter_map(|n| o.invoke(rt, &n, &[]).ok().map(|v| (n, v))).collect();
    let name = values.iter().find(|v| v.0 == "Name").map_or_else(|| o.describe(), |v| v.1.text());
    let tabs = "\t".repeat(depth);
    *out += &format!("{tabs}<child name=\"{}\" className=\"\" groupName=\"\" objectType=\"0\" selected=\"True\">\r\n{tabs}\t<properties>\r\n", escape(&name));
    values.iter().for_each(|(n, v)| *out += &property(n, v, &format!("{tabs}\t\t")));
    *out += &format!("{tabs}\t</properties>\r\n");
    let inside = if how.inside { app::inside(rt, o)? } else { vec![] };
    if inside.is_empty() {
        *out += &format!("{tabs}\t<children />\r\n");
    } else {
        *out += &format!("{tabs}\t<children>\r\n");
        for i in &inside {
            // One that is not there any more does not stop the rest.
            let from = out.len();
            match child(rt, i, how, depth + 2, out) {
                Err(Flow::Error(_)) => out.truncate(from),
                other => other?,
            }
        }
        *out += &format!("{tabs}\t</children>\r\n");
    }
    *out += &format!("{tabs}</child>\r\n");
    Ok(())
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
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root identifier=\"Stores.Objects\" version=\"2\" mode=\"0\" name=\"\" className=\"\" groupName=\"\" objectType=\"0\" selected=\"True\">\r\n\t<properties />\r\n\t<children>\r\n");
    child(rt, &o, &how, 2, &mut out)?;
    out += "\t</children>\r\n</Root>\r\n";
    let file = writable(rt, &text(a, 1))?;
    let done = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, out));
    done.map(|()| true).map_err(|e| Flow::Error(format!("{}: {e}", file.display())))
}
