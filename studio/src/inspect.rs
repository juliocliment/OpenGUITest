//! Looking at the controls of an open the program, through `runner inspect`: one JSON object per line in
//! each direction. Questions are numbered and nobody waits for the answers here.

use crate::opened::{Opened, Order};
use openguitest_formats::table::Shown;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Control {
    pub object: u64,
    pub class: String,
    pub name: String,
    pub text: String,
    /// Left, top, width and height on the screen.
    pub area: [i64; 4],
    pub visible: bool,
    pub enabled: bool,
    pub children: Vec<Control>,
    /// It has something inside that has not been read.
    pub more: bool,
    /// Class and name by which the map recognises it, when they are not those of Delphi.
    pub mapped: Option<(String, String)>,
}

impl Control {
    /// Class and name for the map.
    pub fn in_map(&self) -> (&str, &str) {
        self.mapped.as_ref().map_or((&self.class, &self.name), |m| (&m.0, &m.1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemberKind {
    /// Added by TestComplete, like `wText`.
    TestComplete,
    Property,
    Field,
    Indexed,
    Method,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    pub name: String,
    pub kind: MemberKind,
    /// Class that declares it.
    pub class: String,
    pub type_name: String,
    pub writable: bool,
    pub value: Option<String>,
    /// The value is another object.
    pub object: Option<u64>,
    /// Name and type of each parameter, and whether it is given back.
    pub params: Vec<(String, String, bool)>,
    pub result: String,
}

impl Member {
    /// Whether it is a value that TestComplete adds, and that is asked for apart. **Asking for one of its
    /// actions does it**: `Click` clicks and `Close` closes. So only what is known to be a value.
    pub fn is_added_value(&self) -> bool {
        const VALUES: [&str; 13] = [
            "Exists", "VisibleOnScreen", "WndClass", "WndCaption", "ChildCount", "JavaFullClassName", "JavaClassName", "JavaFXObjectName", "JavaFXObjectText", "JavaFXObjectIndex",
            "AWTComponentName", "AWTComponentAccessibleName", "AWTComponentIndex",
        ];
        // wText, wRowCount...: with a capital after the w.
        let own = self.name.strip_prefix('w').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_uppercase()));
        self.kind == MemberKind::TestComplete && (own || VALUES.contains(&self.name.as_str()))
    }

    /// `Cells[ACol: Integer, ARow: Integer]: string`
    pub fn signature(&self) -> String {
        let params: Vec<String> = self.params.iter().map(|(n, t, var)| format!("{}{n}{}{t}", if *var { "var " } else { "" }, if t.is_empty() { "" } else { ": " })).collect();
        let list = params.join(", ");
        match self.kind {
            MemberKind::Indexed => format!("{}[{list}]", self.name),
            _ if list.is_empty() => self.name.clone(),
            _ => format!("{}({list})", self.name),
        }
    }
}

fn text(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub fn controls(v: &Value) -> Vec<Control> {
    v.as_array().into_iter().flatten().map(control).collect()
}

fn control(v: &Value) -> Control {
    let n = |k: &str| v[k].as_i64().unwrap_or(0);
    Control {
        object: v["object"].as_u64().unwrap_or(0), class: text(v, "class"), name: text(v, "name"), text: text(v, "text"),
        area: [n("x"), n("y"), n("width"), n("height")],
        visible: v["visible"].as_bool().unwrap_or(true), enabled: v["enabled"].as_bool().unwrap_or(true), children: controls(&v["children"]),
        more: v["more"].as_bool().unwrap_or(false),
        mapped: v["map"].is_object().then(|| (text(&v["map"], "class"), text(&v["map"], "name"))),
    }
}

/// The bytes of a picture, that come as two digits for each one.
pub fn picture(v: &Value) -> Option<Vec<u8>> {
    let text = v["png"].as_str()?.as_bytes();
    text.chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect()
}

/// What a grid has, or a list, of one column.
pub fn rows(v: &Value) -> Shown {
    let texts = |r: &Value| r.as_array().into_iter().flatten().map(|c| c.as_str().unwrap_or("").to_string()).collect();
    Shown { columns: texts(&v["columns"]), rows: v["rows"].as_array().into_iter().flatten().map(texts).collect() }
}

/// Puts in its place what has been read inside a control, or the windows. What was known deeper stays.
pub fn put_level(tree: &mut Vec<Control>, object: Option<u64>, mut read: Vec<Control>) -> bool {
    let Some(o) = object else {
        for c in &mut read {
            if let Some(old) = tree.iter_mut().find(|t| t.object == c.object) {
                c.children = std::mem::take(&mut old.children);
            }
        }
        *tree = read;
        return true;
    };
    for c in tree {
        if c.object == o {
            c.more = false;
            return put_level(&mut c.children, None, read);
        }
        if find(std::slice::from_ref(c), o) {
            return put_level(&mut c.children, object, read);
        }
    }
    false
}

/// What is seen has been read again: the hidden controls that were known stay in their place, until they are read again too.
pub fn keep_hidden(old: Vec<Control>, read: &mut Vec<Control>) {
    let mut out: Vec<Control> = Vec::with_capacity(read.len());
    for mut o in old {
        match read.iter().position(|r| r.object == o.object) {
            Some(i) => {
                let mut now = read.remove(i);
                now.more |= o.more;
                keep_hidden(std::mem::take(&mut o.children), &mut now.children);
                out.push(now);
            }
            None if !o.visible => out.push(o),
            // It has gone, or it is not seen any more.
            None => {}
        }
    }
    out.append(read);
    *read = out;
}

fn find(list: &[Control], object: u64) -> bool {
    list.iter().any(|c| c.object == object || find(&c.children, object))
}

pub fn members(v: &Value) -> Vec<Member> {
    let mut out: Vec<Member> = v.as_array().into_iter().flatten().map(|m| Member {
        name: text(m, "name"),
        kind: match m["kind"].as_str() {
            Some("testcomplete") => MemberKind::TestComplete,
            Some("field") => MemberKind::Field,
            Some("indexed") => MemberKind::Indexed,
            Some("method") => MemberKind::Method,
            _ => MemberKind::Property,
        },
        class: text(m, "class"), type_name: text(m, "type"), writable: m["writable"].as_bool().unwrap_or(false),
        value: (!m["value"].is_null()).then(|| text(m, "value")), object: m["object"].as_u64().filter(|o| *o != 0),
        params: m["params"].as_array().into_iter().flatten().map(|p| (text(p, "name"), text(p, "type"), p["var"].as_bool().unwrap_or(false))).collect(),
        result: text(m, "result"),
    }).collect();
    out.sort_by(|a, b| (a.kind, a.name.to_lowercase()).cmp(&(b.kind, b.name.to_lowercase())));
    // A class may declare again a member of the one it comes from: the first one is the one that counts.
    out.dedup_by(|b, a| a.kind == b.kind && a.name.eq_ignore_ascii_case(&b.name));
    out
}

pub struct Inspector {
    child: Opened,
    input: Option<Box<dyn Write + Send>>,
    answers: Receiver<Value>,
    last: u64,
}

impl Inspector {
    /// With the the runner of a folder, on an open the program.
    pub fn attach(runner: &Path, pid: u32, wake: impl Fn() + Send + 'static) -> Result<Inspector, String> {
        Inspector::start(crate::runner::program(runner)?.args(["inspect", &pid.to_string()]), wake)
    }

    /// `wake` is called when there is something to read.
    pub fn start(order: Order, wake: impl Fn() + Send + 'static) -> Result<Inspector, String> {
        let mut child = order.open().map_err(|e| tf!("the runner cannot be opened: {e}"; e = e))?;
        let (output, errors) = (child.output.take().ok_or(t!("without output"))?, child.errors.take().ok_or(t!("without output"))?);
        let (send, answers) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    if send.send(v).is_err() {
                        return;
                    }
                    wake();
                }
            }
            // It has gone: what it said to explain it.
            let said: Vec<String> = BufReader::new(errors).lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()).collect();
            let _ = send.send(json!({ "gone": said.last().cloned().unwrap_or(t!("the application or the runner has been closed").into()) }));
            wake();
        });
        let input = child.input.take();
        Ok(Inspector { child, input, answers, last: 0 })
    }

    /// Asks something and gives the number that the answer will have.
    pub fn ask(&mut self, mut question: Value) -> u64 {
        self.last += 1;
        question["id"] = self.last.into();
        if let Some(i) = &mut self.input {
            // If it has gone, the other thread says so.
            let _ = writeln!(i, "{question}").and_then(|_| i.flush());
        }
        self.last
    }

    /// Everything that is seen.
    pub fn tree(&mut self) -> u64 {
        self.ask(json!({ "do": "tree", "hidden": false }))
    }

    /// What is directly inside a control, also what is hidden, or the windows. The program keeps thousands of hidden
    /// controls: all of them at once take more than a minute.
    pub fn level(&mut self, object: Option<u64>) -> u64 {
        self.ask(json!({ "do": "tree", "hidden": true, "object": object, "depth": 1 }))
    }

    /// Everything inside a control, also what is hidden: only for one window, as a big one takes seconds.
    pub fn whole(&mut self, object: u64) -> u64 {
        self.ask(json!({ "do": "tree", "hidden": true, "object": object }))
    }

    pub fn members(&mut self, object: u64) -> u64 {
        self.ask(json!({ "do": "members", "object": object }))
    }

    /// Value of something that TestComplete adds. See `Member::is_added_value`.
    pub fn value(&mut self, object: u64, member: &Member) -> Option<u64> {
        member.is_added_value().then(|| self.ask(json!({ "do": "get", "object": object, "member": member.name })))
    }

    /// What is at a point of the screen, in its real pixels: the control, its area and those that contain it.
    pub fn at(&mut self, x: i32, y: i32) -> u64 {
        self.ask(json!({ "do": "at", "x": x, "y": y }))
    }

    /// What a grid or a list has, as a table is compared with it.
    pub fn rows(&mut self, object: u64) -> u64 {
        self.ask(json!({ "do": "rows", "object": object }))
    }

    /// The file of `Objects` that would keep a control, with all its properties.
    pub fn store(&mut self, object: u64, inside: bool) -> u64 {
        self.ask(json!({ "do": "store", "object": object, "inside": inside }))
    }

    /// How a control is seen now.
    pub fn picture(&mut self, object: u64) -> u64 {
        self.ask(json!({ "do": "picture", "object": object }))
    }

    /// Where a control is, in real pixels of the screen.
    pub fn place(&mut self, object: u64) -> u64 {
        self.ask(json!({ "do": "where", "object": object }))
    }

    /// Next answer: its number and what it says. An error without number means that it has ended.
    pub fn next(&self) -> Option<(Option<u64>, Result<Value, String>)> {
        let v = self.answers.try_recv().ok()?;
        if let Some(why) = v["gone"].as_str() {
            return Some((None, Err(why.into())));
        }
        let what = match v.get("error").and_then(Value::as_str) {
            Some(e) => Err(e.to_string()),
            None => Ok(v["ok"].clone()),
        };
        Some((v["id"].as_u64(), what))
    }
}

/// Bits of a number that say from which program it comes: the first one has none, and its objects are as it gives them.
const PROGRAM: u32 = 40;

/// Place, in the list of programs, of the one that an object or an answer is of.
pub fn place_of(number: u64) -> usize {
    (number >> PROGRAM) as usize
}

struct Link {
    name: String,
    process: u32,
    inspector: Inspector,
    gone: bool,
    /// Of it only what Windows knows of any program is seen: its controls cannot go into a map.
    outside: bool,
}

/// The programs that are being looked at, each one with its runner. An object is asked to its own.
#[derive(Default)]
pub struct Links(Vec<Link>);

impl Links {
    /// Its place.
    pub fn add(&mut self, name: &str, process: u32, inspector: Inspector, outside: bool) -> usize {
        self.0.push(Link { name: name.into(), process, inspector, gone: false, outside });
        self.0.len() - 1
    }

    /// The number of its process, when it is known.
    pub fn process_at(&self, place: usize) -> Option<u32> {
        self.0.get(place).filter(|l| !l.gone && l.process != 0).map(|l| l.process)
    }

    /// Lets go of one of them. The others keep their places.
    pub fn leave(&mut self, place: usize) {
        if let Some(l) = self.0.get_mut(place) {
            l.gone = true;
            // The runner ends when nobody can ask it anything else.
            l.inspector.input.take();
        }
    }

    /// Those that are still there: their place and their name.
    pub fn programs(&self) -> Vec<(usize, &str)> {
        self.0.iter().enumerate().filter(|(_, l)| !l.gone).map(|(i, l)| (i, l.name.as_str())).collect()
    }

    pub fn processes(&self) -> Vec<u32> {
        self.0.iter().filter(|l| !l.gone && l.process != 0).map(|l| l.process).collect()
    }

    /// Whether an object is of a program of which only the outside is seen.
    pub fn is_outside(&self, object: u64) -> bool {
        self.0.get(place_of(object)).is_some_and(|l| l.outside)
    }

    /// Name of the program of an object.
    pub fn program(&self, object: u64) -> Option<&str> {
        self.0.get(place_of(object)).map(|l| l.name.as_str())
    }

    fn all(&mut self, ask: impl Fn(&mut Inspector) -> u64) -> Vec<u64> {
        self.0.iter_mut().enumerate().filter(|(_, l)| !l.gone).map(|(i, l)| (i as u64) << PROGRAM | ask(&mut l.inspector)).collect()
    }

    /// Nobody answers to 0.
    fn one(&mut self, object: u64, ask: impl FnOnce(&mut Inspector, u64) -> u64) -> u64 {
        let place = place_of(object);
        self.0.get_mut(place).filter(|l| !l.gone).map_or(0, |l| (place as u64) << PROGRAM | ask(&mut l.inspector, object & ((1 << PROGRAM) - 1)))
    }

    /// Everything that is seen, one question for each program.
    pub fn tree(&mut self) -> Vec<u64> {
        self.all(Inspector::tree)
    }

    /// Whether what is done with them is taken note of.
    pub fn record(&mut self, on: bool, check: bool) -> Vec<u64> {
        self.all(|i| i.ask(json!({ "do": "record", "on": on, "check": check })))
    }

    /// The steps that have been done since the last time.
    pub fn recorded(&mut self) -> Vec<u64> {
        self.all(|i| i.ask(json!({ "do": "recorded" })))
    }

    /// The windows, also the hidden ones, in the same way.
    pub fn windows(&mut self) -> Vec<u64> {
        self.all(|i| i.level(None))
    }

    pub fn level(&mut self, object: u64) -> u64 {
        self.one(object, |i, o| i.level(Some(o)))
    }

    pub fn whole(&mut self, object: u64) -> u64 {
        self.one(object, Inspector::whole)
    }

    pub fn members(&mut self, object: u64) -> u64 {
        self.one(object, Inspector::members)
    }

    pub fn value(&mut self, object: u64, member: &Member) -> Option<u64> {
        member.is_added_value().then(|| self.get(object, &member.name))
    }

    /// A member of an object as it comes. The runner only reads.
    pub fn get(&mut self, object: u64, member: &str) -> u64 {
        self.one(object, |i, o| i.ask(json!({ "do": "get", "object": o, "member": member })))
    }

    pub fn rows(&mut self, object: u64) -> u64 {
        self.one(object, Inspector::rows)
    }

    pub fn store(&mut self, object: u64, inside: bool) -> u64 {
        self.one(object, |i, o| i.store(o, inside))
    }

    pub fn picture(&mut self, object: u64) -> u64 {
        self.one(object, Inspector::picture)
    }

    pub fn place(&mut self, object: u64) -> u64 {
        self.one(object, Inspector::place)
    }

    /// What is at a point of the screen, asked to the program whose process is there. Nothing when it is of no one of them.
    pub fn at(&mut self, x: i32, y: i32, process: Option<u32>) -> Option<u64> {
        let place = match process {
            Some(p) => self.0.iter().position(|l| !l.gone && l.process == p)?,
            None => self.0.iter().position(|l| !l.gone)?,
        };
        Some(self.one((place as u64) << PROGRAM, |i, _| i.at(x, y)))
    }

    /// Next answer: the place of the program, its number and what it says. Without a number, the program has gone.
    pub fn next(&mut self) -> Option<(usize, Option<u64>, Result<Value, String>)> {
        for (place, l) in self.0.iter_mut().enumerate().filter(|(_, l)| !l.gone) {
            let Some((id, mut said)) = l.inspector.next() else { continue };
            l.gone = id.is_none();
            let base = (place as u64) << PROGRAM;
            if let (Ok(v), true) = (&mut said, base > 0) {
                numbered(v, base);
            }
            return Some((place, id.map(|i| base | i), said));
        }
        None
    }
}

/// The objects of an answer, with the program that they are of.
fn numbered(v: &mut Value, base: u64) {
    match v {
        Value::Array(all) => all.iter_mut().for_each(|v| numbered(v, base)),
        Value::Object(all) => {
            for (k, v) in all.iter_mut() {
                match v.as_u64().filter(|o| k == "object" && *o != 0) {
                    Some(o) => *v = (o | base).into(),
                    None => numbered(v, base),
                }
            }
        }
        _ => {}
    }
}

/// Puts what has been read of a program in place of what there was of it, and leaves the others.
pub fn of_program(tree: &mut Vec<Control>, place: usize, change: impl FnOnce(Vec<Control>) -> Vec<Control>) {
    let (own, mut all): (Vec<_>, Vec<_>) = std::mem::take(tree).into_iter().partition(|c| place_of(c.object) == place);
    all.extend(change(own));
    all.sort_by_key(|c| place_of(c.object));
    *tree = all;
}

impl Drop for Inspector {
    fn drop(&mut self) {
        // It ends by itself when nobody can ask anything else.
        self.input.take();
        for _ in 0..20 {
            if self.child.code().is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        self.child.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_are_never_asked_for_as_values() {
        // Everything that the runner lists today.
        let names = "Exists VisibleOnScreen WaitProperty Click ClickR DblClick HoverMouse Drag WndClass WndCaption Keys SetFocus ClickButton wState \
            wChecked wText SetText ClickItem wItemCount wItemList wItem wSelectedItem ClickItemXY SelectItem wRowCount wColumnCount wValue ClickCell \
            DblClickCell ClickColumnHeader ClickTab Close Activate wait write SwingMenu SwingPopupMenu JavaFXMenu JavaFXPopupMenu";
        let list: Vec<Value> = names.split_whitespace().map(|n| json!({ "name": n, "kind": "testcomplete" })).collect();
        let asked: Vec<String> = members(&json!(list)).into_iter().filter(Member::is_added_value).map(|m| m.name).collect();
        assert_eq!(asked.join(" "), "Exists VisibleOnScreen wChecked wColumnCount wItem wItemCount wItemList WndCaption WndClass wRowCount wSelectedItem wState wText wValue");
        // Nor a real property or method with such a name.
        assert!(!members(&json!([{ "name": "wText", "kind": "method" }]))[0].is_added_value());
    }

    #[test]
    fn levels_are_put_in_their_place() {
        let mut tree = controls(&json!([{ "object": 1, "children": [{ "object": 2, "children": [{ "object": 3 }] }] }]));
        let read = |v| controls(&v);
        // The windows, with a hidden one before: what was known of the first one stays.
        assert!(put_level(&mut tree, None, read(json!([{ "object": 9, "visible": false, "more": true }, { "object": 1, "more": true }]))));
        assert_eq!((tree[0].object, tree[0].more, tree[1].children[0].children[0].object), (9, true, 3));
        assert!(put_level(&mut tree, Some(2), read(json!([{ "object": 3 }, { "object": 4, "visible": false }]))));
        assert_eq!(tree[1].children[0].children.iter().map(|c| c.object).collect::<Vec<_>>(), [3, 4]);
        // Nothing inside after all.
        assert!(put_level(&mut tree, Some(9), vec![]) && !tree[0].more);
        assert!(!put_level(&mut tree, Some(77), vec![]));
    }

    #[test]
    fn hidden_controls_stay_while_they_are_read_again() {
        let old = controls(&json!([{ "object": 9, "visible": false }, { "object": 1, "children": [{ "object": 2, "visible": false, "more": true }, { "object": 3 }, { "object": 4 }] }, { "object": 5 }]));
        let mut now = controls(&json!([{ "object": 1, "children": [{ "object": 6 }, { "object": 4, "text": "new" }] }, { "object": 7 }]));
        keep_hidden(old, &mut now);
        assert_eq!(now.iter().map(|c| c.object).collect::<Vec<_>>(), [9, 1, 7]);
        assert_eq!(now[1].children.iter().map(|c| c.object).collect::<Vec<_>>(), [2, 4, 6]);
        assert!(now[1].children[0].more && now[1].children[1].text == "new");
    }

    #[test]
    fn each_program_has_its_own_objects() {
        let second = 1u64 << PROGRAM;
        let mut v = json!([{ "object": 5, "children": [{ "object": 6, "more": true }] }, { "value": "5", "object": null }]);
        numbered(&mut v, second);
        assert_eq!((v[0]["object"].as_u64(), v[0]["children"][0]["object"].as_u64(), v[1]["object"].is_null()), (Some(second | 5), Some(second | 6), true));
        let mut tree = controls(&json!([{ "object": 5 }, { "object": second | 5 }, { "object": 7 }]));
        of_program(&mut tree, 0, |old| { assert_eq!(old.len(), 2); controls(&json!([{ "object": 9 }])) });
        assert_eq!(tree.iter().map(|c| c.object).collect::<Vec<_>>(), [9, second | 5]);
        of_program(&mut tree, 1, |_| vec![]);
        assert_eq!((tree.len(), place_of(second | 5), place_of(9)), (1, 1, 0));
    }

    #[test]
    fn members_are_sorted_and_not_repeated() {
        let v = json!([
            { "name": "Width", "kind": "property", "class": "TControl", "type": "Integer", "writable": true, "value": 12 },
            { "name": "Cells", "kind": "indexed", "class": "TGrid", "type": "string", "params": [{ "name": "ACol", "type": "Integer" }, { "name": "ARow", "type": "Integer" }] },
            { "name": "wText", "kind": "testcomplete", "value": "" },
            { "name": "Click", "kind": "method", "class": "TButton" }, { "name": "click", "kind": "method", "class": "TControl" },
            { "name": "Parent", "kind": "property", "class": "TControl", "type": "TWinControl", "value": null, "object": 7 },
        ]);
        let m = members(&v);
        assert_eq!(m.iter().map(|m| m.signature()).collect::<Vec<_>>(), ["wText", "Parent", "Width", "Cells[ACol: Integer, ARow: Integer]", "Click"]);
        assert_eq!((m[0].value.as_deref(), m[1].object, m[1].value.is_none(), m[2].value.as_deref()), (Some(""), Some(7), true, Some("12")));
        assert_eq!(m[4].class, "TButton");
    }
}
