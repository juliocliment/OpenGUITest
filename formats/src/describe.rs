//! Steps told in Spanish, but for the instructions: `If`, `While`, `SetText`... are said as in TestComplete. Only by what each operation means: nothing here knows a particular test.

use crate::keyword::{CAUGHT, Cond, Field, Format, Kind, ObjectCheck, Step, WHERE};

/// A piece of a sentence, so that the window can give each one its look.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Plain(String),
    /// Something on the screen: its name and the window it is in.
    Object { name: String, inside: String },
    Value(String),
    Code(String),
    /// A value as it is written in code.
    Literal(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Category {
    Action,
    Check,
    Call,
    Flow,
    Note,
    Data,
}

pub fn category(kind: &Kind) -> Category {
    match kind {
        Kind::Action { .. } | Kind::Menu(_) | Kind::RunApp(_) | Kind::Process { .. } | Kind::Image { .. } | Kind::Ocr { .. } | Kind::FindObject { .. } => Category::Action,
        Kind::CheckProperty | Kind::CompareProperty | Kind::CheckTable(_) | Kind::CheckPicture(_) | Kind::CheckFile(_) | Kind::CheckXml(_) | Kind::CheckDb(_) | Kind::CheckExcel(_) | Kind::CheckPdf(_) | Kind::CompareFiles | Kind::ComparePictures | Kind::CheckOcr | Kind::CounterCheck => Category::Check,
        Kind::Script { .. } | Kind::Keyword(_) | Kind::Tagged(_) | Kind::Code => Category::Call,
        Kind::If | Kind::IfObject(_) | Kind::Else | Kind::While | Kind::For | Kind::DataLoop(_) | Kind::Label(_) | Kind::GoTo(_) | Kind::GroupTime | Kind::Stop | Kind::Return | Kind::Try | Kind::Catch | Kind::Finally => Category::Flow,
        Kind::Comment | Kind::Group | Kind::Message(_) | Kind::PushFolder | Kind::PopFolder | Kind::Screenshot | Kind::LogAttributes | Kind::PushIndicator | Kind::PopIndicator | Kind::Unknown(_) => Category::Note,
        Kind::SetVariable(_) | Kind::Delay | Kind::Load | Kind::PdfText | Kind::Save | Kind::Request | Kind::CounterStart | Kind::CounterValue | Kind::ExcelRead | Kind::ExcelWrite | Kind::ExcelRow => Category::Data,
    }
}

pub fn plain(parts: &[Part]) -> String {
    parts.iter().map(|p| match p {
        Part::Plain(t) | Part::Code(t) | Part::Literal(t) => t.clone(),
        Part::Value(t) => tf!("'{}'", t),
        Part::Object { name, inside } if inside.is_empty() => name.clone(),
        Part::Object { name, inside } => format!("{name} ({inside})"),
    }).collect()
}

fn text(t: impl Into<String>) -> Part {
    Part::Plain(t.into())
}

/// Splits `a.b(c.d).e` into `a`, `b(c.d)` and `e`; nothing when it is more than a path.
fn path(code: &str) -> Option<Vec<&str>> {
    let (mut out, mut start, mut depth, mut quote) = (Vec::new(), 0, 0, None);
    for (i, c) in code.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, '.') if depth == 0 => {
                out.push(&code[start..i]);
                start = i + 1;
            }
            (None, c) if depth == 0 && !(c.is_alphanumeric() || c == '_') => return None,
            _ => {}
        }
    }
    out.push(&code[start..]);
    Some(out)
}

const STATES: [&str; 4] = ["Exists", "Visible", "VisibleOnScreen", "Enabled"];

/// Path inside the program: without `Aliases` nor the name of the process.
fn mapped(code: &str) -> Option<Vec<&str>> {
    let names = path(code.trim())?;
    let skip = match names.first()?.to_ascii_lowercase().as_str() {
        "aliases" => 2,
        "sys" => 2,
        "namemapping" => 3,
        _ => return None,
    };
    Some(if names.len() > skip { names[skip..].to_vec() } else { vec![names.last()?] })
}

fn object_of(names: &[&str]) -> Part {
    let name = names.last().copied().unwrap_or("").to_string();
    Part::Object { name, inside: if names.len() > 1 { names[0].into() } else { String::new() } }
}

fn code(expression: &str) -> Part {
    match mapped(expression) {
        Some(names) => object_of(&names),
        None => Part::Code(expression.trim().into()),
    }
}

fn value(f: &Field) -> Part {
    match f.format {
        Format::Code | Format::Snippet => code(&f.value),
        Format::Parameter => Part::Code(tf!("parameter {}", f.value)),
        Format::Variable if f.of_project => Part::Code(tf!("project variable {}", f.value)),
        Format::Variable if f.of_suite => Part::Code(tf!("suite variable {}", f.value)),
        Format::Variable => Part::Code(format!("variable {}", f.value)),
        Format::LastResult => text(t!("the last result")),
        Format::Column => Part::Code(tf!("column {}", f.value)),
        Format::Empty => text(t!("nothing¦value")),
        Format::Text if f.value.is_empty() => text(t!("an empty text")),
        _ => Part::Value(f.shown()),
    }
}

fn named(s: &Step, name: &str) -> Part {
    s.field(name).map_or_else(|| text("…"), value)
}

fn object(s: &Step) -> Part {
    named(s, "Object")
}

/// Arguments of an operation, without the object it acts on.
fn arguments(s: &Step) -> Vec<&Field> {
    let from = usize::from(matches!(s.kind, Kind::Action { .. } | Kind::Menu(_) | Kind::IfObject(_) | Kind::FindObject { .. } | Kind::Ocr { .. }) && s.field("Object").is_some());
    s.fields.get(from..).unwrap_or_default().iter().filter(|f| !f.name.starts_with(WHERE)).collect()
}

/// The values of an `OCR Action` that say which text it is, and not what is done with it.
const READ: [&str; 2] = ["Selected Text", "Selected Preferences"];

/// What is looked for: `Name = "x", Index = "1"`.
fn wanted(s: &Step) -> Vec<Part> {
    let mut out = Vec::new();
    for f in s.fields.iter().filter(|f| f.name.starts_with(WHERE)) {
        out.push(text(format!("{}{} = ", if out.is_empty() { "" } else { ", " }, &f.name[WHERE.len()..])));
        out.extend(coded(f));
    }
    if out.is_empty() { vec![text("…")] } else { out }
}

/// Of what a picture is: `Sys.Desktop.Picture` is of the desktop, and not of something called `Picture`.
fn taken(s: &Step) -> Vec<Part> {
    match s.field("Picture").filter(|f| f.format == Format::Code) {
        Some(f) => vec![code(f.value.trim().strip_suffix(".Picture").unwrap_or(&f.value))],
        None => coded_field(s, "Picture"),
    }
}

/// How the messages will look: only what is not as usual.
fn look(s: &Step) -> String {
    let of = |n: &str| s.field(n).map(|f| f.shown()).unwrap_or_default();
    let mut out = vec![tf!("{} on {}", of("FontColor"), of("BackColor"))];
    out.extend([("Bold", t!("bold")), ("Italic", t!("italic")), ("Underline", t!("underline")), ("StrikeOut", t!("strikeout"))].into_iter().filter(|(n, _)| of(n) == "True").map(|(_, t)| t.to_string()));
    if of("PlainTextRemarks") == "False" {
        out.push(t!("remarks in HTML").into());
    }
    out.join(", ")
}

fn listing(fields: &[&Field], names: bool) -> Vec<Part> {
    let mut out = Vec::new();
    for (i, f) in fields.iter().filter(|f| !f.unset).enumerate() {
        if i > 0 {
            out.push(text(", "));
        }
        if names && !f.name.is_empty() {
            out.push(text(format!("{} = ", f.name)));
        }
        out.push(value(f));
    }
    out
}

/// What an action does with a value that is empty: in a list it is the item without text, and not the first one.
pub fn nothing(s: &Step, f: &Field) -> &'static str {
    match (&s.kind, f.name.as_str()) {
        (Kind::Action { .. }, "Item") => t!("the empty item"),
        (Kind::Action { .. }, "Text" | "wText") => t!("an empty text"),
        _ => t!("no value"),
    }
}

fn action(s: &Step, method: &str, property: bool) -> Vec<Part> {
    let args = arguments(s);
    let said = |f: &Field| if f.format == Format::Empty { text(nothing(s, f)) } else { value(f) };
    let first = || args.first().map_or_else(|| text("…"), |f| said(f));
    let o = object(s);
    // Clicks with Shift, Ctrl or Alt.
    let keys = args.iter().find(|f| f.name == "Shift").filter(|f| f.format != Format::Int || f.value != "0");
    let mut out = match method {
        "Click" | "ClickButton" if args.iter().any(|f| f.name == "State") => vec![text(t!("Put ")), o, text(t!(" in ")), first()],
        "Click" if args.iter().any(|f| f.name == "Item") => vec![text(t!("Choose ")), first(), text(t!(" in ")), o],
        "Click" | "ClickButton" => vec![text(t!("Click ")), o],
        "ClickR" => vec![text(t!("Right-click ")), o],
        "DblClick" => vec![text(t!("Double-click ")), o],
        "ClickItem" | "SelectItem" | "ClickItemXY" => vec![text(t!("Choose ")), first(), text(t!(" in ")), o],
        "ClickTab" | "SetTabIndex" => vec![text(t!("Open the tab ")), first(), text(t!(" of ")), o],
        "SetText" => vec![text(t!("Type ")), first(), text(t!(" in ")), o],
        "Keys" => vec![text(t!("Press keys ")), first(), text(t!(" in ")), o],
        "KeyPress" => vec![text(t!("Press the key ")), first(), text(t!(" in ")), o],
        "Clear" => vec![text(t!("Empty ")), o],
        "SetFocus" => vec![text(t!("Set the focus on ")), o],
        "RemoveFocus" => vec![text(t!("Remove the focus from ")), o],
        "ClickCell" | "DblClickCell" if args.len() > 1 => {
            let verb = if method == "ClickCell" { t!("Click¦grid") } else { t!("Double-click¦grid") };
            vec![text(tf!("{verb} the row "; verb = verb)), first(), text(t!(", column ")), said(args[1]), text(t!(" of ")), o]
        }
        "ClickColumnHeader" => vec![text(t!("Click the header of the column ")), first(), text(t!(" of ")), o],
        "WaitProperty" if args.len() > 1 => {
            let mut out = vec![text(t!("Wait until ")), first(), text(t!(" of ")), o, text(t!(" is¦until ")), value(args[1])];
            if let Some(ms) = args.get(2).filter(|f| f.format == Format::Int) {
                out.push(text(format!(" ({})", duration(&ms.value))));
            }
            out
        }
        "Drag" => vec![text(t!("Drag ")), o],
        "MouseWheel" => vec![text(t!("Turn the mouse wheel on ")), o],
        "HoverMouse" => vec![text(t!("Move the mouse over ")), o],
        "BringToFront" | "Activate" => vec![text(t!("Bring to the front ")), o],
        "Close" => vec![text(t!("Close ")), o],
        "SelectAll" => vec![text(t!("Select all in ")), o],
        "SetChecked" | "Checked" | "wState" if !args.is_empty() => vec![text(t!("Put ")), o, text(t!(" in ")), first()],
        "wText" | "Text" if !args.is_empty() => vec![text(t!("Type ")), first(), text(t!(" in ")), o],
        _ if property && !args.is_empty() => vec![text(tf!("Set {method} of "; method = method)), o, text(t!(" in ")), first()],
        _ if args.is_empty() => vec![text(t!("Do ")), Part::Code(method.into()), text(t!(" in ")), o],
        _ => {
            let mut out = vec![text(t!("Do ")), Part::Code(method.into()), text(t!(" in ")), o, text(": ")];
            out.extend(listing(&args, true));
            return out;
        }
    };
    if let Some(k) = keys {
        out.extend([text(t!(" with ")), value(k)]);
    }
    out
}

/// What an action of a log says, as its step is told: `Aliases.Shop.Main.drink.ClickItem(Latte)`. Nothing when it is not one of the usual ones, or
/// cannot be told without losing something: then it stays as it is written.
pub fn logged(written: &str) -> Option<String> {
    let names = mapped(written)?;
    let (call, object) = names.split_last().filter(|(_, o)| !o.is_empty())?;
    let (method, given) = match call.split_once('(') {
        Some((m, rest)) => (m, Some(rest.strip_suffix(')')?).filter(|a| !a.is_empty())),
        None => (*call, None),
    };
    let o = object_of(object);
    // Where it was clicked, and not which one: two numbers.
    let place = |a: &str| a.split(',').count() == 2 && a.split(',').all(|n| n.trim().parse::<i64>().is_ok());
    let said = |a: &str| if a.is_empty() { text(t!("an empty text")) } else { Part::Value(a.into()) };
    Some(plain(&match (method, given) {
        ("Click" | "ClickButton", None) => vec![text(t!("Click ")), o],
        ("Click", Some(a)) if place(a) => vec![text(t!("Click ")), o],
        ("Click" | "ClickItem" | "SelectItem", Some(a)) => vec![text(t!("Choose ")), said(a), text(t!(" in ")), o],
        ("ClickR", None) => vec![text(t!("Right-click ")), o],
        ("DblClick", None) => vec![text(t!("Double-click ")), o],
        ("ClickR", Some(a)) if place(a) => vec![text(t!("Right-click ")), o],
        ("DblClick", Some(a)) if place(a) => vec![text(t!("Double-click ")), o],
        ("ClickTab", Some(a)) => vec![text(t!("Open the tab ")), said(a), text(t!(" of ")), o],
        ("SetText", a) => vec![text(t!("Type ")), said(a.unwrap_or("")), text(t!(" in ")), o],
        ("Keys", Some(a)) => vec![text(t!("Press keys ")), said(a), text(t!(" in ")), o],
        ("Clear", None) => vec![text(t!("Empty ")), o],
        ("Close", None) => vec![text(t!("Close ")), o],
        ("Activate" | "BringToFront", None) => vec![text(t!("Bring to the front ")), o],
        _ => return None,
    }))
}

/// Milliseconds as people say them.
fn duration(ms: &str) -> String {
    match ms.trim().parse::<f64>() {
        Ok(n) if n >= 1000.0 => crate::lang::decimals(format!("{} s", (n / 100.0).round() / 10.0)),
        Ok(n) => format!("{n} ms"),
        Err(_) => ms.into(),
    }
}

/// Codes of `cmpEqual`, `cmpNotEqual`..., for the checks of a property (`Condition`).
pub const OPERATORS: [&str; 16] = [
    n!("is equal to"), n!("is different from"), n!("is greater than"), n!("is less than"), n!("is greater than or equal to"), n!("is less than or equal to"), n!("contains"), n!("does not contain"),
    n!("starts with"), n!("does not start with"), n!("ends with"), n!("does not end with"), n!("matches the pattern"), n!("does not match the pattern"), n!("is in the text"), n!("is not in the text"),
];

/// The same ones, as they are written.
pub const CHECK_SIGNS: [&str; 16] = ["=", "<>", ">", "<", ">=", "<=", "contains", "not contains", "starts with", "not starts with", "ends with", "not ends with", "matches", "not matches", "in", "not in"];
/// Those of an `If` and of a `While`, that are numbered in another way.
pub const SIGNS: [&str; 6] = ["=", "<>", ">", ">=", "<", "<="];

fn sign(names: &[&str], code: &str) -> String {
    match code.parse().ok().and_then(|n: usize| names.get(n)) {
        Some(o) => format!(" {o} "),
        None => tf!(" (comparison {code}) "; code = code),
    }
}

/// Codes of the comparisons of an "if" or a "while" (`Operator`). **They are not those of the checks**: 3 and 4 are the other
/// way round, as the conditions of the suites show (`aqString.Find(...)` 3 `0`, `i` 4 `30`).
pub const COMPARISONS: [&str; 6] = [n!("is equal to"), n!("is different from"), n!("is greater than"), n!("is greater than or equal to"), n!("is less than"), n!("is less than or equal to")];

fn operator(code: &str) -> String {
    match code.parse().ok().and_then(|n: usize| OPERATORS.get(n)) {
        Some(o) => format!(" {} ", t!(o)),
        None => tf!(" (comparison {code}) "; code = code),
    }
}

/// `X.Visible = True` is "X se ve".
fn state(property: &str, yes: bool) -> Option<&'static str> {
    Some(match (property.to_ascii_lowercase().as_str(), yes) {
        ("exists", true) => t!(" exists"),
        ("exists", false) => t!(" does not exist"),
        ("visible" | "visibleonscreen", true) => t!(" is visible"),
        ("visible" | "visibleonscreen", false) => t!(" is not visible"),
        ("enabled", true) => t!(" is enabled"),
        ("enabled", false) => t!(" is not enabled"),
        _ => return None,
    })
}

/// A value as in the code: texts between quotes, and the names alone.
fn coded(f: &Field) -> Vec<Part> {
    let one = |p: Part| vec![p];
    match f.format {
        // `X.Caption`: the object by its name, and its property.
        Format::Code if f.property => match mapped(&f.value).filter(|n| n.len() > 1) {
            Some(names) => {
                let (property, object) = names.split_last().unwrap();
                match object_of(object) {
                    Part::Object { name, inside } => vec![Part::Object { name: format!("{name}.{property}"), inside }],
                    other => vec![other, Part::Code(format!(".{property}"))],
                }
            }
            None => one(value(f)),
        },
        Format::Code if mapped(&f.value).is_some_and(|n| n.len() > 1 && STATES.iter().any(|s| s.eq_ignore_ascii_case(n[n.len() - 1]))) => {
            let names = mapped(&f.value).unwrap();
            let (property, object) = names.split_last().unwrap();
            match object_of(object) {
                Part::Object { name, inside } => vec![Part::Object { name: format!("{name}.{property}"), inside }],
                other => vec![other, Part::Code(format!(".{property}"))],
            }
        }
        Format::Code | Format::Snippet => one(value(f)),
        Format::Variable if f.of_project => one(Part::Code(format!("Project.Variables.{}", f.value))),
        Format::Variable if f.of_suite => one(Part::Code(format!("ProjectSuite.Variables.{}", f.value))),
        Format::Parameter | Format::Variable => one(Part::Code(f.value.clone())),
        Format::LastResult => one(Part::Code("LastResult".into())),
        Format::Column => one(Part::Code(f.value.clone())),
        Format::Empty => one(Part::Literal("Empty".into())),
        Format::Text => one(Part::Literal(format!("\"{}\"", f.value))),
        _ => one(Part::Literal(f.shown())),
    }
}

fn coded_field(s: &Step, name: &str) -> Vec<Part> {
    s.field(name).map_or_else(|| vec![text("…")], coded)
}

fn coded_list(fields: &[&Field]) -> Vec<Part> {
    let mut out = Vec::new();
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(text(", "));
        }
        out.extend(coded(f));
    }
    out
}

fn condition(s: &Step, c: &Cond, nested: bool) -> Vec<Part> {
    match c {
        Cond::Compare { operator: op, left, right } => {
            let mut out = coded(&s.fields[*left]);
            out.push(text(sign(&SIGNS, &op.to_string())));
            out.extend(coded(&s.fields[*right]));
            out
        }
        Cond::Group { and, items } => {
            let mut out = Vec::new();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(text(if *and { " and " } else { " or " }));
                }
                out.extend(condition(s, item, true));
            }
            if nested && items.len() > 1 {
                out.insert(0, text("("));
                out.push(text(")"));
            }
            out
        }
    }
}

/// What an "If Object" asks for.
fn asked(check: ObjectCheck) -> &'static str {
    match check {
        ObjectCheck::Exists => "Exists",
        ObjectCheck::NotExists => "not Exists",
        ObjectCheck::Visible => "VisibleOnScreen",
        ObjectCheck::NotVisible => "not VisibleOnScreen",
        ObjectCheck::Enabled => "Enabled",
        ObjectCheck::Disabled => "not Enabled",
        ObjectCheck::Unknown => "…",
    }
}

fn first_line(t: &str) -> String {
    t.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// `1 to 10 step 2`
fn range(s: &Step) -> Vec<Part> {
    let mut out = coded_field(s, "Start Value");
    out.push(text(" to "));
    out.extend(coded_field(s, "End Value"));
    if s.field("Step").is_some_and(|f| f.value != "1") {
        out.push(text(" step "));
        out.extend(coded_field(s, "Step"));
    }
    out
}

pub fn step(s: &Step) -> Vec<Part> {
    let content = |name: &str| s.field(name).map(|f| first_line(&f.value)).unwrap_or_default();
    let call = |parts: Vec<Part>| {
        let args = listing(&arguments(s), true);
        let mut out = parts;
        if !args.is_empty() {
            out.push(text(": "));
            out.extend(args);
        }
        out
    };
    match &s.kind {
        Kind::Comment => vec![text(content("Comment"))],
        Kind::Group => vec![text(match content("GroupName") {
            n if n.is_empty() => t!("Group without a name").into(),
            n => n,
        })],
        Kind::Action { method, property, .. } => action(s, method, *property),
        Kind::Menu(which) => {
            let of = if crate::keyword::is_popup(which) { t!(" in the popup menu of ") } else { t!(" in the menu of ") };
            vec![text(t!("Choose ")), arguments(s).first().map_or_else(|| text("…"), |f| value(f)), text(of), object(s)]
        }
        Kind::Script { unit, routine } => call(vec![text(t!("Run ")), Part::Code(format!("{unit}.{routine}"))]),
        Kind::Keyword(test) => call(vec![text(t!("Do the test ")), Part::Code(test.clone())]),
        Kind::Tagged(tag) => {
            let mut out = vec![text(t!("Do the tests with the tags "))];
            if tag.is_empty() { out.extend(coded_field(s, "Expression")) } else { out.push(Part::Code(tag.clone())) }
            out
        }
        Kind::If | Kind::While => {
            let mut out = vec![text(if s.kind == Kind::If { "If " } else { "While " })];
            match &s.cond {
                Some(c) => out.extend(condition(s, c, false)),
                None => out.push(text("…")),
            }
            out
        }
        Kind::IfObject(check) => vec![text("If "), object(s), text(" "), Part::Code(asked(*check).into())],
        Kind::Else => vec![text("Else")],
        Kind::For => {
            // Without a variable it only repeats what it has inside.
            let mut out = vec![text("For ")];
            if s.field("Loop Variable").is_none_or(|f| !f.value.is_empty()) {
                out.extend(coded_field(s, "Loop Variable"));
                out.push(text(" = "));
            }
            out.extend(range(s));
            out
        }
        Kind::SetVariable(name) => vec![text(if s.field("VariableName").is_some_and(|f| f.of_project) { t!("Store in the project variable ") } else if s.field("VariableName").is_some_and(|f| f.of_suite) { t!("Store in the suite variable ") } else { t!("Store in the variable ") }), Part::Code(name.clone()), text(": "), named(s, "NewValue")],
        Kind::CheckProperty => {
            let code = s.field("Condition").map_or("0", |f| f.value.as_str());
            let (property, expected) = (s.field("Property").filter(|f| f.format == Format::Text), s.field("Value").filter(|f| f.format == Format::Bool));
            if let (Some(p), Some(v), "0" | "1") = (property, expected, code) {
                if let Some(phrase) = state(&p.value, (v.value == "True") == (code == "0")) {
                    return vec![text(t!("Check that ")), object(s), text(phrase)];
                }
            }
            let what = property.map_or_else(|| named(s, "Property"), |p| Part::Code(p.value.clone()));
            vec![text(t!("Check that ")), what, text(t!(" of ")), object(s), text(operator(code)), named(s, "Value")]
        }
        Kind::CompareProperty => {
            let code = s.field("Condition").map_or("0", |f| f.value.as_str());
            vec![text(t!("Check that ")), named(s, "Property"), text(operator(code)), named(s, "Value")]
        }
        Kind::CheckTable(name) => vec![text(t!("Compare with the table ")), Part::Code(name.clone())],
        Kind::CheckPicture(name) => vec![text(t!("Compare with the picture ")), Part::Code(name.clone())],
        Kind::CheckFile(name) => vec![text(t!("Compare with the file ")), Part::Code(name.clone())],
        Kind::CheckXml(name) => vec![text(t!("Compare with the XML ")), Part::Code(name.clone())],
        Kind::CheckDb(name) => vec![text(t!("Compare the database with ")), Part::Code(name.clone())],
        Kind::Message(kind) => {
            let what = [t!("Write in the log "), t!("Give the error "), t!("Give the warning "), t!("Write the event ")].get(*kind as usize).copied().unwrap_or(t!("Write in the log "));
            vec![text(what), arguments(s).first().map_or_else(|| text("…"), |f| value(f))]
        }
        Kind::PushFolder => vec![text(t!("Open the log folder ")), arguments(s).first().map_or_else(|| text("…"), |f| value(f))],
        Kind::PopFolder => vec![text(t!("Close the log folder"))],
        Kind::Delay => match s.field("ms") {
            Some(f) if f.format == Format::Int => vec![text(tf!("Wait {}", duration(&f.value)))],
            _ => vec![text(t!("Wait ")), named(s, "ms"), text(" ms")],
        },
        Kind::Code => vec![text(t!("Run the code ")), Part::Code(content("CodeExpression"))],
        Kind::RunApp(name) => vec![text(t!("Open the program ")), Part::Code(name.clone())],
        Kind::Process { name, action, .. } => match action.to_ascii_lowercase().as_str() {
            "close" => vec![text(t!("Close the program ")), Part::Code(name.clone())],
            "terminate" => vec![text(t!("Terminate the program ")), Part::Code(name.clone())],
            _ => vec![text(t!("Of the program ")), Part::Code(name.clone()), text(", "), Part::Code(action.clone())],
        },
        Kind::Image { set, item, action } => vec![text(t!("On the image ")), Part::Code(format!("{set}.{item}")), text(", "), Part::Code(action.clone())],
        Kind::Ocr { action } => {
            let mut out = vec![text(t!("On the text ")), named(s, "Selected Text"), text(t!(" that is read in ")), object(s), text(", "), Part::Code(action.clone())];
            // The text is said before, and which one of several is in the columns; the rest is of what is done, but for what nobody has changed.
            let more: Vec<&Field> = arguments(s).into_iter().filter(|f| !READ.contains(&f.name.as_str()) && f.default.as_ref() != Some(&f.value)).collect();
            if !more.is_empty() {
                out.push(text(": "));
                out.extend(listing(&more, true));
            }
            out
        }
        Kind::CheckOcr => vec![text(t!("Check that the text that is read in ")), named(s, "SearchArea"), text(t!(" is as ")), named(s, "Text")],
        Kind::Stop => vec![
            text(if s.field("CurrentTestOnly").is_some_and(|f| f.value == "True") { t!("Stop the test: ") } else { t!("Stop everything: ") }),
            named(s, "ErrorMessage"),
        ],
        Kind::Return => {
            let mut out = vec![text("Return ")];
            out.extend(arguments(s).first().map_or_else(|| vec![text("…")], |f| coded(f)));
            out
        },
        Kind::Load => vec![text(t!("Read the file ")), named(s, "FileName")],
        Kind::PdfText => vec![text(t!("Read the text of the PDF ")), named(s, "PathToPDF")],
        Kind::Save => vec![text(t!("Write ")), named(s, "Content"), text(t!(" in the file ")), named(s, "FileName")],
        Kind::ComparePictures => vec![text(t!("Compare the picture ")), named(s, "Picture1"), text(t!(" with ")), named(s, "Picture2")],
        Kind::CompareFiles => vec![text(t!("Compare the file ")), named(s, "File1"), text(t!(" with ")), named(s, "File2")],
        Kind::Request => vec![text(t!("Request ")), named(s, "Method"), text(" "), named(s, "URL")],
        Kind::CounterStart => vec![text(t!("Begin to count time in ")), named(s, "CounterName")],
        Kind::CounterCheck => vec![text(t!("Check that no more than ")), named(s, "MaxExecTime"), text(t!(" ms have passed in ")), named(s, "CounterName")],
        Kind::CounterValue => vec![text(t!("Take the time that has passed in ")), named(s, "CounterName")],
        Kind::GroupTime => vec![text(t!("In less than ")), named(s, "MaxExecTime"), text(" ms: "), named(s, "OperationName")],
        Kind::ExcelRead => vec![text(t!("Read ")), named(s, "Cell"), text(t!(" of ")), named(s, "FileName")],
        Kind::ExcelWrite => vec![text(t!("Write ")), named(s, "Value"), text(t!(" in ")), named(s, "Cell"), text(t!(" of ")), named(s, "FileName")],
        Kind::ExcelRow => vec![text(t!("Add a row to ")), named(s, "FileName")],
        Kind::CheckExcel(name) => vec![text(t!("Compare with the Excel ")), Part::Code(name.clone())],
        Kind::CheckPdf(name) => vec![text(t!("Compare the text of ")), named(s, "FileName"), text(t!(" with that of the PDF ")), Part::Code(name.clone())],
        Kind::Label(name) => vec![text(t!("Label ")), Part::Code(name.clone())],
        Kind::GoTo(name) => vec![text(t!("Go to the label ")), Part::Code(name.clone())],
        Kind::DataLoop(name) => {
            let mut out = vec![text(t!("For each row of ")), Part::Code(name.clone())];
            out.extend(rows(s).map(|r| text(format!(" ({r})"))));
            out
        }
        Kind::Try => vec![text("Try")],
        Kind::Catch => vec![text(match s.field("CatchLastResultType").map(|f| f.value.as_str()) {
            Some("0") => format!("Catch ({})", CAUGHT[0]),
            Some("2") => format!("Catch ({})", CAUGHT[2]),
            _ => "Catch".into(),
        })],
        Kind::FindObject { action, .. } => {
            let mut out = vec![text(t!("Look in ")), object(s), text(t!(" for what has "))];
            out.extend(wanted(s));
            out.extend([text(": "), Part::Code(action.clone())]);
            out
        }
        Kind::Screenshot => {
            let mut out = vec![text(t!("Put in the log the picture "))];
            out.extend(taken(s));
            out
        },
        Kind::LogAttributes => vec![text(t!("From here on, the log in ")), text(look(s))],
        Kind::Finally => vec![text("Finally")],
        Kind::PushIndicator => {
            let mut out = vec![text(t!("Say in the indicator "))];
            out.extend(coded_field(s, "Value"));
            out
        }
        Kind::PopIndicator => vec![text(t!("Give back its previous text to the indicator"))],
        Kind::Unknown(id) => vec![text(tf!("Step that Studio does not know ({id})"; id = id))],
    }
}

/// The rows of a loop on data, when they are not all of them.
fn rows(s: &Step) -> Option<String> {
    let said = |n: &str| s.field(n).map_or("", |f| f.value.as_str());
    let (from, to) = (said("FromBegin") != "True", said("ToEnd") != "True");
    let (first, last) = (said("StartRecord"), said("StopIndex"));
    match (from, to) {
        (true, true) => Some(tf!("rows {} to {}", first, last)),
        (true, false) => Some(tf!("from row {}", first)),
        (false, true) => Some(tf!("up to row {}", last)),
        (false, false) => None,
    }
}

/// A step in columns, as TestComplete shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Columns {
    /// What it acts on, or what it is.
    pub item: Vec<Part>,
    pub operation: Vec<Part>,
    pub value: Vec<Part>,
    /// The first one takes the whole row: a comment, a group.
    pub whole: bool,
}

/// Values of an operation, without the last ones that nobody has changed. An empty one that was chosen stays.
fn given<'a>(s: &'a Step) -> Vec<&'a Field> {
    let mut out = arguments(s);
    while out.last().is_some_and(|f| f.unset || f.format != Format::Empty && f.default.as_ref() == Some(&f.value)) {
        out.pop();
    }
    out
}

pub fn columns(s: &Step) -> Columns {
    let of = |item: Vec<Part>, operation: &str, value: Vec<Part>| Columns { item, operation: if operation.is_empty() { vec![] } else { vec![text(operation)] }, value, whole: false };
    let word = |t: &str| vec![Part::Plain(t.into())];
    let name = |t: &str| vec![Part::Code(t.into())];
    let first = || arguments(s).first().map(|f| coded(f)).unwrap_or_default();
    let values = || coded_list(&given(s));
    let compared = || {
        let code = s.field("Condition").map_or("0", |f| f.value.as_str());
        let mut out = vec![text(sign(&CHECK_SIGNS, code).trim_start())];
        out.extend(coded_field(s, "Value"));
        out
    };
    match &s.kind {
        Kind::Comment | Kind::Group | Kind::Else | Kind::Try | Kind::Catch | Kind::Finally | Kind::Unknown(_) => Columns { item: step(s), whole: true, ..Default::default() },
        Kind::Action { method, .. } => of(vec![object(s)], method, values()),
        Kind::Menu(which) => of(vec![object(s)], if which.is_empty() { "PopupMenu" } else { which }, values()),
        Kind::Script { unit, routine } => of(name(&format!("{unit}.{routine}")), "Run Script Routine", values()),
        Kind::Keyword(test) => of(name(test), "Run Keyword Test", values()),
        Kind::Tagged(tag) => of(name(if tag.is_empty() { "[Tag Expression]" } else { tag }), "Run Test", values()),
        Kind::If | Kind::While => {
            let said = s.cond.as_ref().map_or_else(|| word("…"), |c| condition(s, c, false));
            of(word(if s.kind == Kind::If { "If" } else { "While" }), "", said)
        }
        Kind::IfObject(check) => of(vec![object(s)], "If Object", name(asked(*check))),
        Kind::For => Columns { item: word("For"), operation: if s.field("Loop Variable").is_some_and(|f| f.value.is_empty()) { vec![] } else { coded_field(s, "Loop Variable") }, value: range(s), whole: false },
        Kind::Load => of(coded_field(s, "FileName"), "Load from File", vec![]),
        Kind::Save => of(coded_field(s, "FileName"), "Save to File", coded_field(s, "Content")),
        Kind::ComparePictures => of(coded_field(s, "Picture1"), "Compare Pictures", coded_field(s, "Picture2")),
        Kind::CompareFiles => of(coded_field(s, "File1"), "Compare Files", coded_field(s, "File2")),
        Kind::Request => of(coded_field(s, "URL"), "Send Request", coded_field(s, "Method")),
        Kind::CounterStart => of(coded_field(s, "CounterName"), "Performance - Start", vec![]),
        Kind::CounterCheck => of(coded_field(s, "CounterName"), "Performance - Check", coded_field(s, "MaxExecTime")),
        Kind::CounterValue => of(coded_field(s, "CounterName"), "Performance - Get Value", vec![]),
        Kind::GroupTime => of(coded_field(s, "OperationName"), "Performance - Group Check", coded_field(s, "MaxExecTime")),
        Kind::ExcelRead => of(coded_field(s, "FileName"), "Excel - Read Value", coded_field(s, "Cell")),
        Kind::ExcelWrite => of(coded_field(s, "FileName"), "Excel - Write Value", { let mut v = coded_field(s, "Cell"); v.push(text(" := ")); v.extend(coded_field(s, "Value")); v }),
        Kind::ExcelRow => of(coded_field(s, "FileName"), "Excel - Add Row", coded_list(&s.fields.iter().filter(|f| f.name.starts_with("Column")).collect::<Vec<_>>())),
        Kind::CheckExcel(n) => of(name(n), "Excel Checkpoint", vec![]),
        Kind::CheckPdf(n) => of(name(n), "PDF Checkpoint", coded_field(s, "FileName")),
        Kind::PdfText => of(coded_field(s, "PathToPDF"), "PDF to Text", vec![]),
        Kind::Label(n) => of(word("Label"), "", name(n)),
        Kind::GoTo(n) => of(word("Go to Label"), "", name(n)),
        Kind::DataLoop(n) => of(name(n), "Data-Driven Loop", rows(s).map(|r| word(&r)).unwrap_or_default()),
        Kind::SetVariable(v) => of(name(v), if s.field("VariableName").is_some_and(|f| f.of_project) { "Set Project Variable" } else if s.field("VariableName").is_some_and(|f| f.of_suite) { "Set Suite Variable" } else { "Set Variable" }, coded_field(s, "NewValue")),
        Kind::CheckProperty => {
            // The property goes with its value: it is what is looked at.
            let mut said = s.field("Property").map_or_else(|| word("…"), |p| if p.format == Format::Text { name(&p.value) } else { coded(p) });
            said.push(text(" "));
            said.extend(compared());
            of(vec![object(s)], "Property Checkpoint", said)
        }
        Kind::CompareProperty => of(coded_field(s, "Property"), "Compare Properties", compared()),
        Kind::FindObject { action, .. } => {
            let mut said = wanted(s);
            let given = coded_list(&given(s));
            if !given.is_empty() {
                said.push(text(": "));
                said.extend(given);
            }
            Columns { item: vec![object(s)], operation: vec![text(format!("Find Object: {action}"))], value: said, whole: false }
        }
        Kind::Screenshot => of(word("Log"), "Post Screenshot", { let mut v = taken(s); v.push(text(", ")); v.extend(coded_field(s, "MessageText")); v }),
        Kind::LogAttributes => of(word("Log"), "Log Attributes", word(&look(s))),
        Kind::CheckTable(n) => of(name(n), "Table Checkpoint", vec![]),
        Kind::CheckPicture(n) => of(name(n), "Region Checkpoint", vec![]),
        Kind::CheckFile(n) => of(name(n), "File Checkpoint", vec![]),
        Kind::CheckXml(n) => of(name(n), "XML Checkpoint", vec![]),
        Kind::CheckDb(n) => of(name(n), "Database Table Checkpoint", vec![]),
        Kind::Message(kind) => of(word("Log"), ["Message", "Error", "Warning", "Event"].get(*kind as usize).copied().unwrap_or("Message"), first()),
        Kind::PushFolder => of(word("Log"), "Append Folder", first()),
        Kind::PopFolder => of(word("Log"), "Pop Folder", vec![]),
        Kind::Delay => of(word("Delay"), "", match s.field("ms") {
            Some(f) if f.format == Format::Int => vec![Part::Literal(duration(&f.value))],
            _ => coded_field(s, "ms"),
        }),
        Kind::Code => of(word("Code Snippet"), "", name(&s.field("CodeExpression").map(|f| first_line(&f.value)).unwrap_or_default())),
        Kind::RunApp(n) => {
            // Its name is the first field.
            let mut given: Vec<&Field> = s.fields.iter().skip(1).collect();
            while given.last().is_some_and(|f| f.default.as_ref() == Some(&f.value)) {
                given.pop();
            }
            of(name(n), "Run TestedApp", coded_list(&given))
        }
        Kind::Process { name: n, action, .. } => of(name(n), if action.eq_ignore_ascii_case("Close") { "Close Process" } else { action }, vec![]),
        Kind::Image { set, item, action } => of(name(&format!("{item} [{set}]")), action, coded_list(&given(s).into_iter().filter(|f| !["Object", "ImageSet", "Image"].contains(&f.name.as_str())).collect::<Vec<_>>())),
        Kind::Ocr { action } => of(vec![object(s)], action, values()),
        Kind::CheckOcr => of(coded_field(s, "SearchArea"), "OCR Checkpoint", coded_field(s, "Text")),
        Kind::Stop => of(word("Stop Execution"), if s.field("CurrentTestOnly").is_some_and(|f| f.value == "True") { "Current test" } else { "All" }, coded_field(s, "ErrorMessage")),
        Kind::Return => of(word("Return"), "", first()),
        Kind::PushIndicator => of(word("Push Indicator Text"), "", first()),
        Kind::PopIndicator => of(word("Pop Indicator Text"), "", vec![]),
    }
}

/// Name of a value in the panel of the step.
pub fn label(s: &Step, f: &Field) -> String {
    match f.name.as_str() {
        "Object" => t!("Object"),
        "Comment" => t!("Comment"),
        "GroupName" => t!("Name of the group"),
        "CodeExpression" => t!("Code"),
        "ClientX" | "x" if matches!(s.kind, Kind::Ocr { .. }) => t!("X in the text"),
        "ClientY" | "y" if matches!(s.kind, Kind::Ocr { .. }) => t!("Y in the text"),
        "ClientX" => t!("X in the control"),
        "ClientY" => t!("Y in the control"),
        "Shift" => t!("Keys held down"),
        "Item" => t!("Item"),
        "Text" | "wText" => t!("Text"),
        "Keys" => t!("Keys"),
        "Row" => t!("Row"),
        "Column" => t!("Column"),
        "State" => t!("State"),
        "Property" if s.kind == Kind::CompareProperty => t!("Value"),
        "Property" | "PropertyName" => t!("Property"),
        "Condition" => t!("Comparison"),
        "Value" if s.kind == Kind::CompareProperty => t!("Expected value"),
        "Value" if s.kind == Kind::ExcelWrite => t!("Value"),
        "Value" | "PropertyValue" => t!("Expected value"),
        "CaseSensitive" => t!("Case-sensitive"),
        "WaitTime" => t!("Longest wait (ms)"),
        "ms" => t!("Milliseconds"),
        "Str" => t!("Text while waiting"),
        "NewValue" => t!("New value"),
        "MessageText" => t!("Message"),
        "AdditionalInformation" => t!("Additional information"),
        "ErrorMessage" => t!("Error message"),
        "CurrentTestOnly" => t!("Stop only this test"),
        "Priority" => t!("Priority"),
        "FolderId" => t!("Folder"),
        "OwnerFolderId" => t!("In the folder"),
        "Attrib" => t!("Format"),
        "Picture" => t!("Picture"),
        "Loop Variable" => "Variable",
        "Start Value" => t!("From"),
        "End Value" => t!("To"),
        "Step" => t!("Step"),
        "Return Value" => t!("Value that it returns"),
        "Operator" => t!("Comparison"),
        "Joint" => t!("What has to be met"),
        "Checkpoint" if matches!(s.kind, Kind::CheckPicture(_)) => t!("Picture"),
        "Checkpoint" if matches!(s.kind, Kind::CheckFile(_) | Kind::CheckExcel(_) | Kind::CheckPdf(_)) => t!("File"),
        "FileName" if !matches!(s.kind, Kind::CheckFile(_) | Kind::CheckExcel(_) | Kind::CheckPdf(_)) => t!("File"),
        "MessageType" if matches!(s.kind, Kind::CompareFiles | Kind::ComparePictures) => t!("If they are different"),
        "Encoding" => t!("Encoding"),
        "Content" => t!("What is written"),
        "File1" => t!("File, or its name in Files"),
        "File2" => t!("The other one"),
        "HashValue" => t!("Allowed difference (HashValue)"),
        "ReportDifference" => t!("Say it when they are different"),
        "Method" => t!("Method"),
        "User" => t!("User"),
        "Password" => t!("Password"),
        "CheckStatusCode" => t!("Status code (0, from 200 to 206; -1, any)"),
        "Body" => t!("Body"),
        "CounterName" => t!("Counter"),
        "WarnIfExists" => t!("Warn if it is already running"),
        "MaxExecTime" => t!("Longest time (ms)"),
        "OperationName" => t!("Name in the log"),
        "PathToPDF" => "PDF",
        "Picture1" => t!("First picture"),
        "Picture2" => t!("Second picture"),
        "Transparent" => t!("Its first colour is transparent"),
        "Mouse" => t!("With the mouse pointer"),
        "PixelTolerance" => t!("Pixels that may be different"),
        "Cell" => t!("Cell, as Sheet1!B2"),
        "Sheet" => t!("Sheet"),
        "Checkpoint" if matches!(s.kind, Kind::CheckXml(_)) => "XML",
        "xmlSource" => t!("Document"),
        "Checkpoint" => t!("Table"),
        "Process" => t!("Program"),
        "ImageSet" => t!("Set of images"),
        "Image" => t!("Image"),
        "Selected Text" => t!("Text"),
        "Selected Preferences" => t!("Which one, if there are several"),
        "Direction" => t!("At which side of the text"),
        "Offset" => t!("Pixels from the text"),
        "SearchArea" if s.kind == Kind::CheckOcr => t!("Where it is read"),
        "SearchArea" => t!("Only inside of"),
        "FileName" => t!("Compared with the file"),
        "AllowedDifference" => t!("Bytes that may be different"),
        "WaitTimeout" => t!("Longest wait (ms)"),
        "MessageType" => t!("If it is not met"),
        "TestedApp" => t!("Program"),
        "Count" => t!("Times"),
        "IgnoreRunning" => t!("Open it even if it is open already"),
        "Timeout" => t!("Longest wait (ms)"),
        "VariableName" => "Variable",
        "Left" => t!("Compared"),
        "Right" => t!("With"),
        "" => t!("Value"),
        "CatchLastResultType" => t!("What it leaves as the last result"),
        "Details" => t!("Additional information"),
        "FontColor" => t!("Colour of the letters"),
        "BackColor" => t!("Background"),
        "Bold" => t!("Bold"),
        "Italic" => t!("Italic"),
        "Underline" => t!("Underline"),
        "StrikeOut" => t!("Strikeout"),
        "PlainTextRemarks" => t!("Remarks as plain text (if not, HTML)"),
        other => {
            if let Some(p) = other.strip_prefix(WHERE) {
                return tf!("With {}", p);
            }
            if let Some(h) = other.strip_prefix("Header:") {
                return tf!("Header {}", h);
            }
            return other.strip_prefix("Column").filter(|_| s.kind == Kind::ExcelRow).map_or(other.into(), |c| tf!("Column {}", c));
        }
    }.into()
}

pub fn format_name(f: Format) -> &'static str {
    match f {
        Format::Int => t!("whole number"),
        Format::Float | Format::FloatComma => "decimal",
        Format::Bool => t!("yes/no"),
        Format::Text => t!("text"),
        Format::Code => t!("expression"),
        Format::Snippet => t!("code"),
        Format::Parameter => t!("parameter"),
        Format::Variable => "variable",
        Format::LastResult => t!("last result"),
        Format::Column => t!("column of some data"),
        Format::Empty => t!("no value"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_and_checks_have_different_codes() {
        let said = |i: usize| (COMPARISONS[i], OPERATORS[i]);
        assert_eq!(said(2), ("is greater than", "is greater than"));
        assert_eq!(said(3), ("is greater than or equal to", "is less than"));
        assert_eq!(said(4), ("is less than", "is greater than or equal to"));
        assert_eq!(said(5), ("is less than or equal to", "is less than or equal to"));
        assert_eq!((sign(&SIGNS, "3"), sign(&CHECK_SIGNS, "3"), sign(&SIGNS, "7")), (" >= ".into(), " < ".into(), " (comparison 7) ".into()));
    }

    #[test]
    fn an_action_of_a_log_is_told_as_its_step() {
        let told = |t: &str| logged(t).unwrap_or_else(|| "-".into());
        assert_eq!(told("Aliases.Shop.Main.drink.ClickItem(Latte)"), "Choose 'Latte' in drink (Main)");
        assert_eq!((told("Aliases.Shop.Main.add.ClickButton"), told("Aliases.Shop.Main.add.Click(10, -5)")), ("Click add (Main)".into(), "Click add (Main)".into()));
        assert_eq!((told("Aliases.Shop.Main.StripMainMenu.Click(Order|New)"), told("Aliases.Shop.Main.who.SetText")), ("Choose 'Order|New' in StripMainMenu (Main)".into(), "Type an empty text in who (Main)".into()));
        assert_eq!(told("Aliases.Shop.Main.who.SetText(it's 3.5 \"o'clock\")"), "Type 'it's 3.5 \"o'clock\"' in who (Main)");
        // What would lose something, or is not known, stays as it is.
        for text in ["Aliases.Shop.Main.grid.ClickCell(2, 3)", "Aliases.Shop.Main.Position(1, 2, 3, 4)", "Aliases.Shop.Main.a.SetText(x) y", "request GET to http://a.b/c", "", "Aliases", "Aliases.Shop.Close"] {
            assert!(logged(text).is_none() || text.ends_with("Shop.Close"), "{text}: {:?}", logged(text));
        }
    }

    #[test]
    fn a_menu_says_which_one_it_is() {
        let told = |which: &str| {
            let xml = format!(r#"<Root><TestData><Children><Operation Type="{{CE294ABA-E13B-4B94-AFC8-FA8F4249123D}}"><Data Action="Click"{which}><Parameters><Parameter Name="KeyPath" VarType="8" ValueType="6" ValueValue="File|New" /></Parameters><ObjectSyntax Code="Aliases.APP.FormA" /></Data></Operation></Children></TestData></Root>"#);
            let mut doc = crate::xml::Doc::create(std::path::Path::new("a.tcKDTest"));
            doc.apply(vec![crate::xml::Edit { range: 0..0, text: xml }]).unwrap();
            let test = crate::keyword::KeywordTest::read(&doc).unwrap();
            let s = test.step(&[0]).unwrap();
            (plain(&step(s)), plain(&columns(s).operation))
        };
        let (bar, popup) = ("Choose 'File|New' in the menu of FormA".to_string(), "Choose 'File|New' in the popup menu of FormA".to_string());
        assert_eq!(told(r#" MenuType="0" PreferredMenu="MainMenu""#), (bar.clone(), "MainMenu".into()));
        assert_eq!(told(r#" MenuType="1" PreferredMenu="StripMainMenu""#), (bar, "StripMainMenu".into()));
        assert_eq!((told(r#" MenuType="2" PreferredMenu="PopupMenu""#), told("")), ((popup.clone(), "PopupMenu".into()), (popup, "PopupMenu".into())));
    }

    #[test]
    fn an_empty_value_that_was_chosen_is_told() {
        let told = |action: &str, parameters: &str| {
            let xml = format!(r#"<Root><TestData><Children><Operation Type="{{575D0372-CCEB-4D0F-AFE8-D2004F108913}}"><Data Action="{action}"><Parameters>{parameters}</Parameters><ObjectSyntax Code="Aliases.APP.FormA.List" /></Data></Operation></Children></TestData></Root>"#);
            let mut doc = crate::xml::Doc::create(std::path::Path::new("a.tcKDTest"));
            doc.apply(vec![crate::xml::Edit { range: 0..0, text: xml }]).unwrap();
            let test = crate::keyword::KeywordTest::read(&doc).unwrap();
            let s = test.step(&[0]).unwrap();
            (plain(&step(s)), plain(&columns(s).value))
        };
        let empty = |name: &str, default: &str| format!(r#"<Parameter Name="{name}" {default} VarType="257" ValueType="0" ValueValue="0" />"#);
        let row = r#"<Parameter Name="Row" VarType="3" ValueType="1" ValueValue="2" />"#;
        assert_eq!(told("ClickItem", &empty("Item", "")), ("Choose the empty item in List (FormA)".into(), "Empty".into()));
        // The first item is another thing.
        assert_eq!(told("ClickItem", r#"<Parameter Name="Item" VarType="3" ValueType="1" ValueValue="0" />"#).1, "0");
        assert_eq!(told("SetText", &empty("Text", "")).0, "Type an empty text in List (FormA)");
        assert_eq!(told("ClickCell", &(row.to_string() + &empty("Column", ""))), ("Click the row '2', column no value of List (FormA)".into(), "2, Empty".into()));
        // What comes empty and nobody has touched is not told; what came with a text and was emptied, is.
        assert_eq!(told("ClickCell", &(row.to_string() + &empty("Extra", r#"DefValueType="0" DefValueValue="0""#))).1, "2");
        assert_eq!(told("ClickCell", &(row.to_string() + &empty("Extra", r#"DefValueType="6" DefValueValue="""#))).1, "2, Empty");
    }

    #[test]
    fn objects_are_named_by_their_control_and_window() {
        let o = |n: &str, i: &str| Part::Object { name: n.into(), inside: i.into() };
        assert_eq!(code("Aliases.APP.FormA.Panel.Button"), o("Button", "FormA"));
        assert_eq!(code("Aliases.APP.FormA"), o("FormA", ""));
        assert_eq!(code("Aliases.APP"), o("APP", ""));
        assert_eq!(code("Aliases.APP.FormA.Child(\"a.b\", 1).Edit"), o("Edit", "FormA"));
        assert_eq!(code("Aliases.APP.FormA.Count + 1"), Part::Code("Aliases.APP.FormA.Count + 1".into()));
        assert_eq!(code("cbChecked"), Part::Code("cbChecked".into()));
    }

    #[test]
    fn times() {
        assert_eq!([duration("500"), duration("2000"), duration("12500")], ["500 ms", "2 s", "12.5 s"]);
    }
}
