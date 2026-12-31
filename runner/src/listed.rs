//! `aqObject.GetProperties`, `GetMethods` and `GetFields`: what an object has, one by one.

use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::members::{HELPERS, OBJECTS, VARIABLES};
use serde_json::Value as Json;
use std::cell::Cell;
use std::rc::Rc;

/// What is read of the objects of a script; the rest of what they have are methods.
const READ: &[(&str, &str)] = &[
    ("aqString", "ListSeparator QuoteSymbol StAll StLeading StTrailing"), ("aqFile", "ctANSI ctUnicode ctUTF8 faRead faReadWrite faWrite"),
    ("aqFileSystem", "Drives faArchive faHidden faNormal faNotContentIndexed faOffline faReadOnly faSystem faTemporary fattrFree fattrInvert fattrSet"),
    ("aqObject", "EmptyObject EmptyVariant"), ("aqTestCase", "CurrentTestCase"), ("Indicator", "Text"), ("DDT", "CurrentDriver"), ("Options", "Run"), ("Features", "Count Item"), ("WshShell", "CurrentDirectory Environment SpecialFolders"), ("TestedApps", "Count"),
    ("Log", "CheckpointCount Enabled ErrCount EvnCount FileCount FolderCheckpointCount FolderErrCount FolderEvnCount FolderFileAndLinkCount FolderImgCount FolderMsgCount FolderWrnCount ImgCount LinkCount MsgCount Path WrnCount"),
    ("Project", "ConfigPath FileName Name Path Variables"), ("ProjectSuite", "ConfigPath FileName Path Variables"), ("Sys", "Clipboard CPU CPUCount CPUUsage Desktop DomainName Exists FullName HostName Id MemUsage Name OleObject OSInfo UserName"),
];

/// And those that can be changed.
const CHANGED: [&str; 5] = ["ListSeparator", "QuoteSymbol", "Enabled", "Clipboard", "CurrentDirectory"];

/// An object that is given to a script, with its properties and its methods.
const MADE: [(&str, &str, &str); 16] = [
    ("LogAttributes", "FontColor BackColor Bold Italic Underline StrikeOut ExtendedMessageAsPlainText", ""),
    ("Options.Run", "CaseSensitive ClickOnButton Delay ErrorDialog IgnoreOverWindow ObjectSearchStrategy PressEnter PressEsc SendWMClose StopOnUnexpWindow Timeout", ""),
    ("aqObjIterator", "Count", "HasNext Next Reset Skip Item"), ("aqObjProperty", "Access Name ParamCount ParamName ParamType Value ValueType", ""),
    ("aqObjMethod", "Name ParamCount ParamName ParamType ValueType", "HasRetValue"), ("aqObjField", "Category Name Value", ""),
    // With the names of their parameters.
    ("Feature", "Name Description Scenarios Tags StopOnError", "Run"), ("Scenario", "Name Description Tags Examples StopOnError", "Run"), ("Scenarios", "Count Item(Index)", ""), ("Tags", "Count Item(Index)", "Contains(Tag)"),
    ("Examples", "Count Item(Index)", ""), ("Example", "Tags", "Run"), ("DataTable", "ColumnCount RowCount Value(RowIndex,ColumnIndex)", ""),
    ("StoredObject", "Name ChildCount Children(Index) ChildByName(Name) PropertyCount Properties(Index) PropertyByName(Name)", "Check(Object)"),
    ("KeptObject", "Name ChildCount Children(Index) ChildByName(Name) PropertyCount Properties(Index) PropertyByName(Name)", ""), ("KeptProperty", "Name Value", ""),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Property,
    Method,
    Field,
}

struct Known {
    of: Rc<dyn Object>,
    kind: Kind,
    name: String,
    /// Its type, or that of what it gives.
    sort: String,
    /// The names of its parameters and their types.
    params: Vec<(String, String)>,
    writable: bool,
    category: String,
}

struct Member(Rc<Known>);

struct Iterator {
    all: Vec<Rc<Known>>,
    at: Cell<usize>,
}

/// One that is TestComplete who adds, by its name.
fn is_read(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next() == Some('w') && letters.next().is_some_and(char::is_uppercase)
        || ["Exists", "VisibleOnScreen", "WndClass", "WndCaption", "ChildCount", "SwingMenu", "SwingPopupMenu", "JavaFXMenu", "JavaFXPopupMenu", "MainMenu", "PopupMenu"].contains(&name) || ["Java", "AWTComponent"].iter().any(|p| name.starts_with(p))
}

pub fn list(rt: &Runtime, of: &Rc<dyn Object>, kind: Kind) -> Res<Value> {
    let named = of.describe();
    let known = |name: &str, kind: Kind, writable: bool| {
        let (name, params) = name.strip_suffix(')').and_then(|n| n.split_once('(')).unwrap_or((name, ""));
        Known { of: of.clone(), kind, name: name.into(), sort: String::new(), params: params.split(',').filter(|p| !p.is_empty()).map(|p| (p.into(), String::new())).collect(), writable, category: String::new() }
    };
    let own = HELPERS.iter().chain(OBJECTS).find(|o| crate::host::is_global(&**of) && o.0.eq_ignore_ascii_case(&named)).map(|o| (o.0, o.1));
    if let Some(all) = crate::net::members(rt, of) {
        let letter = match kind { Kind::Method => 'M', Kind::Property => 'P', Kind::Field => 'F' };
        let all = all?.into_iter().filter(|m| m.0 == letter);
        let all = all.map(|(_, name, params)| Rc::new(Known { params: params.into_iter().map(|p| (p, String::new())).collect(), ..known(&name, kind, true) })).collect();
        return Ok(Value::obj(Iterator { all, at: Cell::new(0) }));
    }
    if let Some(all) = crate::pictures::configured(&**of) {
        let all = all.into_iter().filter(|_| kind == Kind::Property).map(|n| Rc::new(known(n, kind, true))).collect();
        return Ok(Value::obj(Iterator { all, at: Cell::new(0) }));
    }
    let made = MADE.iter().find(|m| m.0 == crate::objects::listed(&**of).unwrap_or(&named));
    let own = own.or_else(|| named.ends_with(".Variables").then_some(("Variables", VARIABLES)));
    let all: Vec<Known> = match (made, own) {
        (Some((_, read, does)), _) => read.split_whitespace().map(|n| known(n, Kind::Property, true)).chain(does.split_whitespace().map(|n| known(n, Kind::Method, false))).collect(),
        (_, Some((object, names))) => {
            let read = READ.iter().find(|r| r.0 == object).map_or("", |r| r.1);
            names.split_whitespace().map(|n| {
                let property = read.split(' ').any(|r| r == n);
                known(n, if property { Kind::Property } else { Kind::Method }, CHANGED.contains(&n))
            }).collect()
        }
        _ => {
            let rows = crate::app::members(rt, of)?;
            let text = |m: &Json, k: &str| m[k].as_str().unwrap_or("").to_string();
            rows.as_array().into_iter().flatten().map(|m| {
                let name = text(m, "name");
                let kind = match m["kind"].as_str().unwrap_or("") {
                    "field" => Kind::Field,
                    "property" | "indexed" => Kind::Property,
                    "testcomplete" if is_read(&name) => Kind::Property,
                    _ => Kind::Method,
                };
                let sort = if kind == Kind::Method { text(m, "result") } else { text(m, "type") };
                let params = m["params"].as_array().into_iter().flatten().map(|p| (text(p, "name"), text(p, "type"))).collect();
                Known { of: of.clone(), kind, name, sort, params, writable: m["writable"] == true, category: text(m, "class") }
            }).collect()
        }
    };
    Ok(Value::obj(Iterator { all: all.into_iter().filter(|m| m.kind == kind).map(Rc::new).collect(), at: Cell::new(0) }))
}

/// The number of a type for Windows, by how the program calls it.
fn variant(name: &str) -> i64 {
    let low = name.rsplit('.').next().unwrap_or(name).to_ascii_lowercase();
    match low.as_str() {
        "" | "variant" | "olevariant" => 12,
        "boolean" | "bool" | "bytebool" | "wordbool" | "longbool" => 11,
        "string" | "ansistring" | "widestring" | "unicodestring" | "shortstring" | "char" | "widechar" | "tcaption" => 8,
        "integer" | "longint" | "int" | "cardinal" | "longword" | "smallint" | "word" | "byte" | "shortint" | "short" => 3,
        "int64" | "uint64" | "long" => 20,
        "single" | "double" | "extended" | "real" | "currency" | "float" => 5,
        "tdatetime" | "tdate" | "ttime" => 7,
        "void" => 0,
        _ => 9,
    }
}

impl Object for Iterator {
    fn describe(&self) -> String {
        "aqObjIterator".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let number = |i: usize| a.get(i).map_or(Ok(0), Value::to_int);
        let get = |i: usize| self.all.get(i).map(|m| Value::obj(Member(m.clone())));
        Ok(match name.to_ascii_lowercase().as_str() {
            "count" => Value::Int(self.all.len() as i64),
            "hasnext" => Value::Bool(self.at.get() < self.all.len()),
            "next" => {
                let i = self.at.get();
                self.at.set(i + 1);
                get(i).ok_or_else(|| Flow::Error("there are no more".into()))?
            }
            "item" => usize::try_from(number(0)?).ok().and_then(get).ok_or_else(|| Flow::Error(format!("there is no item {}: there are {}", number(0).unwrap_or(0), self.all.len())))?,
            "reset" => {
                self.at.set(0);
                Value::Empty
            }
            "skip" => {
                let n = usize::try_from(number(0)?).unwrap_or(0);
                self.at.set((self.at.get() + n).min(self.all.len()));
                Value::Empty
            }
            _ => return fail(format!("aqObjIterator has no '{name}'")),
        })
    }
}

impl Object for Member {
    fn describe(&self) -> String {
        match self.0.kind { Kind::Property => "aqObjProperty", Kind::Method => "aqObjMethod", Kind::Field => "aqObjField" }.into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let m = &self.0;
        let param = || a.first().map_or(Ok(0), Value::to_int).and_then(|i| usize::try_from(i).ok().and_then(|i| m.params.get(i)).ok_or_else(|| Flow::Error(format!("{} has {} parameters", m.name, m.params.len()))));
        Ok(match (name.to_ascii_lowercase().as_str(), m.kind) {
            ("name", _) => Value::str(&m.name),
            ("value", Kind::Property | Kind::Field) => return m.of.invoke(rt, &m.name, a),
            ("category", Kind::Field) => Value::str(&m.category),
            ("access", Kind::Property) => Value::Int(if m.writable { 6 } else { 2 }),
            ("hasretvalue", Kind::Method) => Value::Bool(!m.sort.is_empty() && !m.sort.eq_ignore_ascii_case("void")),
            ("valuetype", Kind::Property | Kind::Method) => Value::Int(variant(&m.sort)),
            ("paramcount", Kind::Property | Kind::Method) => Value::Int(m.params.len() as i64),
            ("paramname", Kind::Property | Kind::Method) => Value::str(&param()?.0),
            ("paramtype", Kind::Property | Kind::Method) => Value::Int(variant(&param()?.1)),
            _ => return fail(format!("{} has no '{name}'", self.describe())),
        })
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        if !name.eq_ignore_ascii_case("value") || self.0.kind == Kind::Method {
            return fail(format!("{}.{name} cannot be assigned", self.describe()));
        }
        self.0.of.assign(rt, &self.0.name, a, value)
    }
}
