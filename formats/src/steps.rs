//! New steps. Each one has the shape that TestComplete gives to the steps of its kind in the real suites
//! (`templates.xml`, taken from them), and the tests check that it keeps being so.

use crate::keyword::{Declared, Format, Kind};
use crate::namemap::Map;
use crate::suite::{Listed, Project};
use crate::syntax::{self, Expr, Literal, Unit};
use crate::xml::{Doc, escape};
use std::path::Path;

const TEMPLATES: &str = include_str!("templates.xml");

/// Steps that can be created without anything else, by groups: identifier and name.
/// Identifier, name in TestComplete and what it does.
pub type Offer = (&'static str, &'static str, &'static str);

pub const MENU: [(&str, &[Offer]); 5] = [
    (n!("On-screen action"), &[
        ("click", "Click", n!("Click¦grid")), ("button", "ClickButton", n!("Press a button")), ("double-click", "DblClick", n!("Double-click¦grid")), ("write", "SetText", n!("Type a text")),
        ("keys", "Keys", n!("Press keys¦menu")), ("choose", "ClickItem", n!("Choose an item")), ("check-box", n!("ClickButton with state"), n!("Check a check box")), ("tab", "ClickTab", n!("Open a tab")),
        ("cell", "ClickCell", n!("Click a cell")), ("double-cell", "DblClickCell", n!("Double-click a cell")), ("header", "ClickColumnHeader", n!("Click the title of a column")),
        ("choose-at", "ClickItemXY", n!("Click at a point of an item")), ("select", "SelectItem", n!("Select an item")), ("menu", "PopupMenu", n!("Choose in the popup menu")),
        ("right-click", "ClickR", n!("Click with the right button")), ("hover", "HoverMouse", n!("Put the mouse over it")), ("drag", "Drag", n!("Drag")), ("wheel", "MouseWheel", n!("Turn the wheel")),
        ("focus", "SetFocus", n!("Set the focus")), ("unfocus", "RemoveFocus", n!("Remove the focus")), ("clear", "Clear", n!("Empty it")), ("set-checked", "SetChecked", n!("Check or uncheck")),
        ("front", "BringToFront", n!("Bring to the front")), ("activate", "Activate", n!("Activate the window")), ("close", "Close", n!("Close the window")),
        ("wait-property", "WaitProperty", n!("Wait for a property")),
        ("run-app", "Run TestedApp", n!("Open a program of the project")),
    ]),
    (n!("Check¦group"), &[("check-property", "Property Checkpoint", n!("Check a property")), ("check-table", "Table Checkpoint", n!("Compare with a table")), ("check-picture", "Region Checkpoint", n!("Compare with a picture"))]),
    ("Control", &[
        ("if", "If", n!("If a condition is met")), ("if-object", "If Object", n!("If an object is visible")), ("else", "Else", n!("If not")), ("while", "While", n!("While it is met")),
        ("for", "For", n!("Repeat counting")), ("stop", "Stop Execution", n!("Stop the test")), ("return", "Return", n!("End and return a value")),
    ]),
    (n!("Data and waits"), &[("set-variable", "Set Variable", n!("Store in a variable")), ("delay", "Delay", n!("Wait for some time")), ("code", "Code Snippet", n!("Run code"))]),
    (n!("Notes and log"), &[
        ("comment", "Comment", n!("Comment")), ("group", "Group", n!("Group")), ("message", "Log Message", n!("Write in the log¦menu")), ("event", "Log Event", n!("Write an event")),
        ("warning", "Log Warning", n!("Give a warning")), ("error", "Log Error", n!("Give an error")), ("open-folder", "Append Log Folder", n!("Open a log folder")),
        ("close-folder", "Pop Log Folder", n!("Close the log folder")),
    ]),
];

/// What a step is, before what it does in particular: identifier of one that is so, its name in TestComplete and what it is for. The operation on
/// an object, or the kind of message, is chosen later in the step. `test` and `routine` ask first which one.
pub const KINDS: [Offer; 23] = [
    ("click", "On-Screen Action", n!("Do something in a control: click, type, choose…")),
    ("menu", "Menu Action", n!("Choose in the popup menu")),
    ("test", "Run Keyword Test", n!("Do another test")),
    ("routine", "Run Script Routine", n!("Run a script routine")),
    ("run-app", "Run TestedApp", n!("Open a program of the project")),
    ("code", "Run Code Snippet", n!("Run code")),
    ("check-property", "Property Checkpoint", n!("Check a property")),
    ("check-table", "Table Checkpoint", n!("Compare with a table")),
    ("check-picture", "Region Checkpoint", n!("Compare with a picture")),
    ("if-object", "If Object", n!("If an object is visible")),
    ("if", "If ... Then", n!("If a condition is met")),
    ("else", "Else", n!("If not")),
    ("while", "While Loop", n!("While it is met")),
    ("for", "For Loop", n!("Repeat counting")),
    ("set-variable", "Set Variable Value", n!("Store in a variable")),
    ("delay", "Delay", n!("Wait for some time")),
    ("comment", "Comment", n!("Comment")),
    ("group", "Group", n!("Group")),
    ("message", "Log", n!("Write a message, an event, a warning or an error")),
    ("open-folder", "Append Log Folder", n!("Open a log folder")),
    ("close-folder", "Pop Log Folder", n!("Close the log folder")),
    ("stop", "Stop Execution", n!("Stop the test")),
    ("return", "Return", n!("End and return a value")),
];

/// The one of `KINDS` that a step is.
pub fn kind_of(kind: &Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Action { .. } => "click",
        Kind::Menu => "menu",
        Kind::RunApp(_) => "run-app",
        Kind::CheckProperty | Kind::CompareProperty => "check-property",
        Kind::CheckTable(_) => "check-table",
        Kind::CheckPicture(_) => "check-picture",
        Kind::If => "if",
        Kind::IfObject(_) => "if-object",
        Kind::Else => "else",
        Kind::While => "while",
        Kind::For => "for",
        Kind::Stop => "stop",
        Kind::Return => "return",
        Kind::SetVariable(_) => "set-variable",
        Kind::Delay => "delay",
        Kind::Code => "code",
        Kind::Comment => "comment",
        Kind::Group => "group",
        Kind::Message(_) => "message",
        Kind::PushFolder => "open-folder",
        Kind::PopFolder => "close-folder",
        Kind::Keyword(_) => "test",
        Kind::Script { .. } => "routine",
        _ => return None,
    })
}

/// How a step is called: as in TestComplete, whatever the language is.
pub fn named(o: &Offer) -> &'static str {
    if o.0 == "check-box" { t!(o.1) } else { o.1 }
}

/// Operations that a step on an object can do, to change one for another: those of the first group that need only the object.
pub fn methods() -> impl Iterator<Item = &'static Offer> {
    MENU[0].1.iter().filter(|o| !["run-app", "menu"].contains(&o.0))
}

/// What a new step takes from the place where it is added.
#[derive(Debug, Clone, Default)]
pub struct Near {
    /// Object of a step close to it.
    pub object: Option<String>,
    pub variable: Option<String>,
    pub table: Option<String>,
    /// First picture of the project.
    pub picture: Option<String>,
    /// First program of the project.
    pub app: Option<String>,
}

/// A new step as text, without indentation.
pub fn create(id: &str, near: &Near) -> Result<String, String> {
    let xml = roxmltree::Document::parse(TEMPLATES).expect("the templates are part of the program");
    let step = xml.descendants().find(|n| n.attribute("Id") == Some(id)).and_then(|n| n.first_element_child()).ok_or(t!("unknown step"))?;
    let start = TEMPLATES[..step.range().start].rfind('\n').map_or(0, |i| i + 1);
    let depth = step.range().start - start;
    let mut text = TEMPLATES[start..step.range().end].lines().map(|l| &l[depth..]).collect::<Vec<_>>().join("\n");
    for (mark, value, missing) in [
        ("@object", &near.object, None),
        ("@variable", &near.variable, Some(t!("a variable has to be added to the test first"))),
        ("@name", &near.table, Some(t!("the project has no tables"))),
        ("@picture", &near.picture, Some(t!("the project has no pictures in Regions"))),
        ("@app", &near.app, Some(t!("the project has no programs in TestedApps"))),
    ] {
        if text.contains(mark) {
            let value = match (value, missing) {
                (Some(v), _) => v.as_str(),
                (None, Some(why)) => return Err(why.into()),
                (None, None) => "Aliases",
            };
            text = text.replace(mark, &escape(value));
        }
    }
    Ok(text)
}

/// Value for a parameter of a new step.
#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    Number(i64),
    Truth(bool),
    Text(String),
}

/// A new step on an object, with some of its parameters by their name.
pub fn given(id: &str, object: &str, values: &[(String, Given)]) -> Result<String, String> {
    let mut text = create(id, &Near { object: Some(object.into()), ..Default::default() })?;
    for (name, value) in values {
        let start = text.find(&format!("<Parameter Name=\"{}\"", escape(name))).ok_or_else(|| tf!("that step has no {name}"; name = name))?;
        let end = start + text[start..].find('>').ok_or(t!("malformed step"))?;
        let mut tag = text[start..end].to_string();
        let mut put = |attribute: &str, value: &str| {
            let mark = format!(" {attribute}=\"");
            let Some(from) = tag.find(&mark).map(|i| i + mark.len()) else { return };
            let to = from + tag[from..].find('"').unwrap_or(0);
            tag.replace_range(from..to, value);
        };
        match value {
            // The state of a box is written with its name.
            Given::Number(n) if name == "State" => put("Expression", if *n == 0 { "cbUnchecked" } else { "cbChecked" }),
            Given::Number(n) => {
                put("VarType", "3");
                put("ValueType", "1");
                put("ValueValue", &n.to_string());
            }
            Given::Truth(b) => {
                put("VarType", "11");
                put("ValueType", "7");
                put("ValueValue", if *b { "True" } else { "False" });
            }
            Given::Text(t) => {
                let lines = t.contains(['\r', '\n']);
                put("VarType", "8");
                put("ValueType", if lines { "9" } else { "6" });
                put("ValueValue", &if lines { crate::xml::encode_hex(t) } else { escape(t) });
            }
        }
        text.replace_range(start..end, &tag);
    }
    Ok(text)
}

/// Type and value of a default, and the value the step starts with.
struct Initial {
    kind: u8,
    value: String,
    variant: u8,
}

fn parameters(list: &[(String, u8, Initial)]) -> String {
    let lines = list.iter().map(|(name, declared, d)| {
        let value = escape(&d.value);
        format!(
            "\t\t\t<Parameter Name=\"{}\" DefVarType=\"{declared}\" DefValueType=\"{}\" DefValueValue=\"{value}\" VarType=\"{}\" ValueType=\"{}\" ValueValue=\"{value}\" />\n",
            escape(name), d.kind, d.variant, d.kind,
        )
    });
    format!("\t\t<Parameters LangId=\"{{9E432E59-33EF-4EAA-95C6-63FC35AF69EE}}\">\n{}\t\t</Parameters>\n", lines.collect::<String>())
}

fn call(id: &str, attributes: &str, list: &[(String, u8, Initial)]) -> String {
    let data = if list.is_empty() { format!("\t<Data {attributes} />") } else { format!("\t<Data {attributes}>\n{}\t</Data>", parameters(list)) };
    format!("<Operation Type=\"{{{id}}}\">\n{data}\n</Operation>")
}

/// A step that runs another keyword test, with its parameters at their defaults.
pub fn call_test(name: &str, declared: &[Declared]) -> String {
    let list: Vec<_> = declared.iter().map(|d| {
        let (kind, variant) = match d.field.format {
            Format::Int => (1, 3),
            Format::Float | Format::FloatComma => (3, 5),
            Format::Bool => (7, 11),
            _ => (6, 8),
        };
        // TestComplete declares the decimals of a call as "any type".
        let declared = if variant == 5 { 12 } else { variant };
        let encoded = kind == 6 && d.field.value.contains(|c: char| c.is_control());
        let default = if encoded { Initial { kind: 9, value: crate::xml::encode_hex(&d.field.value), variant } } else { Initial { kind, value: d.field.value.clone(), variant } };
        (d.field.name.clone(), declared, default)
    }).collect();
    call("E8089E1C-53BC-4D9C-A69D-7CDDB49422CB", &format!("Description=\"Runs a keyword test.\" TestName=\"{}\"", escape(name)), &list)
}

/// A routine that a test can run.
#[derive(Debug, Clone)]
pub struct Routine {
    pub unit: String,
    pub name: String,
    parameters: Vec<(String, Option<Literal>)>,
}

impl Routine {
    /// How many parameters it has.
    pub fn arity(&self) -> usize {
        self.parameters.len()
    }

    pub fn signature(&self) -> String {
        format!("{}.{}({})", self.unit, self.name, self.parameters.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", "))
    }
}

/// Default value of a parameter: a literal or a constant of its unit.
fn constant(unit: &Unit, e: &Expr) -> Option<Literal> {
    match e {
        Expr::Lit(v) => Some(v.clone()),
        Expr::Unary("-", e) => match constant(unit, e)? {
            Literal::Int(i) => Some(Literal::Int(-i)),
            Literal::Float(f) => Some(Literal::Float(-f)),
            _ => None,
        },
        Expr::Name(n) => constant(unit, unit.globals.iter().find(|g| g.name.eq_ignore_ascii_case(n))?.value.as_ref()?),
        _ => None,
    }
}

pub fn read_script(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // The comments of the old ones are in the code page of Windows; what is read here is plain ASCII.
    Ok(String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect()))
}

pub fn routines(script: &Listed) -> Result<Vec<Routine>, String> {
    routines_in(script, &read_script(&script.path)?)
}

fn routines_in(script: &Listed, text: &str) -> Result<Vec<Routine>, String> {
    let unit = syntax::parse_unit(&script.name, text).map_err(|e| format!("{}: {e}", script.path.display()))?;
    Ok(unit.routines.iter().map(|r| Routine {
        unit: script.name.clone(), name: r.name.clone(),
        parameters: r.params.iter().map(|p| (p.name.clone(), p.default.as_ref().map(|d| constant(&unit, d).unwrap_or(Literal::Empty)))).collect(),
    }).collect())
}

/// A step that runs a routine, with its parameters at their defaults.
pub fn call_routine(r: &Routine) -> String {
    let list: Vec<_> = r.parameters.iter().map(|(name, default)| {
        let (kind, value, variant) = match default {
            None | Some(Literal::Null) => (0, "0".into(), 12),
            Some(Literal::Empty) => (0, "1".into(), 12),
            Some(Literal::Int(i)) => (1, i.to_string(), 3),
            Some(Literal::Float(f)) => (3, f.to_string(), 5),
            Some(Literal::Bool(b)) => (7, if *b { "True" } else { "False" }.into(), 11),
            Some(Literal::Str(s)) => (6, s.to_string(), 8),
        };
        (name.clone(), 12, Initial { kind, value, variant })
    }).collect();
    let attributes = format!("Description=\"Runs a script routine.\" TestName=\"{}\" Unit=\"{}\"", escape(&r.name), escape(&r.unit));
    call("206B0810-0B42-45AB-90F5-9F8DF0D669D2", &attributes, &list)
}

/// Names that the steps of a project can use.
#[derive(Default)]
pub struct Catalog {
    pub map: Map,
    pub routines: Vec<Routine>,
    pub tables: Vec<String>,
    pub problems: Vec<String>,
}

impl Catalog {
    pub fn load(project: &Project) -> Catalog {
        Catalog::now(project, &|_| None, &|_| None)
    }

    /// The same with what has been changed and not saved: a map, or the text of a script. The rest is in the disk.
    pub fn now(project: &Project, map_of: &dyn Fn(&Path) -> Option<Map>, text_of: &dyn Fn(&Path) -> Option<String>) -> Catalog {
        let mut out = Catalog::default();
        for map in &project.maps {
            match map_of(map).map_or_else(|| Map::load(map), Ok) {
                Ok(map) => out.map = map,
                Err(e) => out.problems.push(e),
            }
        }
        for script in &project.scripts {
            match text_of(&script.path).map_or_else(|| routines(script), |t| routines_in(script, &t)) {
                Ok(list) => out.routines.extend(list),
                Err(e) => out.problems.push(e),
            }
        }
        out.routines.sort_by_key(|r| (r.unit.to_lowercase(), r.name.to_lowercase()));
        out.tables = project.tables.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        out.tables.sort_by_key(|t| t.to_lowercase());
        out
    }
}

/// Parameters of a test that is not open.
pub fn declared(path: &Path) -> Result<Vec<Declared>, String> {
    Ok(crate::keyword::KeywordTest::read(&Doc::open(path)?)?.parameters)
}
