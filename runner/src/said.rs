//! How TestComplete says in its log what is done. Only sentences that have been seen in its logs, or that differ from one of those in a word:
//! for the rest, the log keeps the ones of this program.

use crate::value::Value;

/// A value as part of a sentence: a text goes with quotes, and a position, without them.
fn item(v: Option<&Value>) -> String {
    match v {
        Some(Value::Int(n)) => n.to_string(),
        v => format!("'{}'", v.map(Value::text).unwrap_or_default()),
    }
}

/// What a method does on a control. `sort` is what it is: `button`, `check`, `radio`, `combo`, `edit`, `list`... `shown` is what is typed, or what is
/// seen instead of a password.
pub fn action(sort: &str, method: &str, a: &[Value], shown: &str) -> Option<String> {
    let at = |i: usize| a.get(i).map(Value::text).unwrap_or_default();
    let button = if method.ends_with('r') && method != "hover" { "right" } else if method == "clickm" { "middle" } else { "left" };
    Some(match (method, sort) {
        ("click" | "clickr" | "clickm", _) => format!("The window was clicked with the {button} mouse button."),
        ("dblclick" | "dblclickr", _) => format!("The window was double-clicked by the {button} mouse button."),
        ("clickbutton" | "setchecked", "check") => "The check box was clicked with the left mouse button.".into(),
        ("clickbutton" | "setchecked", "radio") => "The radio button was clicked with the left mouse button.".into(),
        ("clickbutton", _) => "The button was clicked with the left mouse button.".into(),
        ("settext", "combo") => format!("The text '{shown}' was entered in the combo box editor."),
        ("settext", _) => format!("The text '{shown}' was entered in the text editor."),
        ("keys", _) => "Keyboard input.".into(),
        ("clickitem", "combo") => format!("The combo box item {} was selected.", item(a.first())),
        ("clickitem" | "clickitemr" | "clickitemxy", "list") => format!("The list box item {} was clicked with the {button} mouse button.", item(a.first())),
        ("clickitem" | "clickitemr", "list view") => format!("The list view item ({}, {}) was clicked with the {button} mouse button.", item(a.first()), a.get(1).map_or("0".into(), |c| item(Some(c)))),
        ("dblclickitem", "list view") => format!("The list view item ({}, {}) was double-clicked by the left mouse button.", item(a.first()), a.get(1).map_or("0".into(), |c| item(Some(c)))),
        ("clickitem", "tool bar") => format!("Toolbar button {} was clicked.", item(a.first())),
        ("openfile", _) => format!("The file '{}' was selected in the Open dialog.", at(0).rsplit(['\\', '/']).next().unwrap_or_default()),
        ("clickitem", "tree") => format!("The tree item {} was clicked with the left mouse button.", item(a.first())),
        ("clicktab", _) => format!("The tab control page {} was selected with the left mouse button.", item(a.first())),
        ("clickcell" | "clickcellr", _) => format!("The grid cell ({}, {}) was clicked with the {button} mouse button.", at(0), item(a.get(1))),
        ("dblclickcell", _) => format!("The grid cell ({}, {}) was double-clicked with the left mouse button.", at(0), item(a.get(1))),
        ("drag", _) => "The drag operation was performed with the left mouse button.".into(),
        ("hovermouse", _) => "The mouse pointer hovered over the window.".into(),
        ("mousewheel", _) => "The mouse wheel was rotated.".into(),
        ("setfocus", _) => "The window got focus.".into(),
        _ => return None,
    })
}

/// A box that is already as it is asked for: it is not clicked.
pub fn already(sort: &str, checked: bool) -> Option<String> {
    let what = match sort { "check" => "check box", "radio" => "radio button", _ => return None };
    Some(format!("The {what} is already {}checked.", if checked { "" } else { "un" }))
}

/// A window that has been put in another place.
pub fn moved(title: &str) -> String {
    format!("The '{title}' window was moved/resized (see details).")
}

/// A window that has been made as big as the screen, or an icon, or as it was.
pub fn shown(title: &str, how: &str) -> String {
    format!("The '{title}' window was {how}.")
}

/// One that is still there when its time is over.
pub fn not_closed(title: &str) -> String {
    format!("The window '{title}' still exists in the system after the close command was used.")
}

pub fn process_not_closed(name: &str) -> String {
    format!("Process \"{name}\" stayed in the system after the close command was used.")
}

pub fn lost(object: &str) -> String {
    format!("The object \"{object}\" does not exist.")
}

pub fn unexpected(title: &str) -> String {
    format!("Unexpected window: '{title}'")
}

pub const NOT_CLOSED: &str = "Could not close the unexpected window";
pub const PREVENTED: &str = "The operation cannot be completed due to an unexpected window.";
pub const STOPPED: &str = "The test run has stopped because your test project is configured to stop on errors.";

pub fn closed(title: &str) -> String {
    format!("The '{title}' window was closed.")
}

pub fn activated(title: &str) -> String {
    format!("The '{title}' window was activated.")
}

pub fn process_closed(name: &str) -> String {
    format!("The process \"{name}\" was closed.")
}

/// A request to a server, before it goes and when it has been answered.
pub fn request(method: &str, url: &str, code: Option<i64>) -> String {
    match code {
        None => format!("Sending the '{method}' request to '{url}'."),
        Some(n) => format!("The '{method}' request to '{url}' was sent with the status code {n}."),
    }
}

pub fn menu(path: &str) -> String {
    format!("The menu item '{path}' was clicked.")
}

pub fn tab_is_there(name: &str) -> String {
    format!("The tab control page '{name}' is already selected.")
}

pub fn started(program: &str, parameters: &str) -> String {
    format!("The application \"{}\" started.", format!("{program} {parameters}").trim_end())
}

pub fn already_open(program: &str, open: usize, missing: i64) -> String {
    let then = if missing == 0 { "New instances will not be launched.".into() } else { format!("Only {missing} new instance(s) will be launched.") };
    format!("There is (are) {open} running instance(s) of \"{program}\". {then}")
}

pub fn ended(program: &str, terminated: bool) -> String {
    format!("The application \"{program}\" was {}.", if terminated { "terminated" } else { "closed" })
}

pub fn not_open(program: &str) -> String {
    format!("Unable to close \"{program}\". The process not found.")
}

pub fn disabled(caption: &str) -> String {
    format!("The button '{caption}' is disabled.")
}

pub const INCOMPLETE_KEYS: &str = "Incomplete keyboard input.";

/// A stored table, picture or file: `what` is `table`, `region` or `file`.
pub fn stored(what: &str, name: &str, ok: bool) -> String {
    format!("The {what} checkpoint \"{name}\" {}", if ok { "passed." } else { "failed. See Details for additional information." })
}

/// A value, shortened as TestComplete does.
fn value(v: &Value) -> String {
    const LONGEST: usize = 45;
    match v {
        Value::Bool(b) => b.to_string(),
        v if v.is_text() => {
            // Each line break is one sign.
            let t = v.text().replace("\r\n", "\n").replace('\n', "↵");
            if t.chars().count() > LONGEST { format!("\"{}...\"", t.chars().take(LONGEST).collect::<String>()) } else { format!("\"{t}\"") }
        }
        v => v.text(),
    }
}

/// What a comparison says, by its code: each one is followed by the opposite of it, but for those of order.
const RELATIONS: [&str; 16] = [
    "equals", "does not equal", "is greater than", "is less than", "is greater than or equal to", "is less than or equal to", "contains the substring", "does not contain the substring", "starts with the substring",
    "does not start with the substring", "ends with the substring", "does not end with the substring", "matches the pattern", "does not match the pattern", "is a substring of", "is not a substring of",
];

/// How two values are, when a comparison has been met or not: 1 is not greater than 2, so it «is less than or equal to».
fn relation(code: i64, ok: bool) -> Option<&'static str> {
    let code = usize::try_from(code).ok()?;
    RELATIONS.get(match code { _ if ok => code, 2 | 5 => 7 - code, 3 | 4 => 7 - code, _ => code ^ 1 }).copied()
}

/// A property that has been checked. `code` is the one of the comparison.
pub fn property(name: &str, code: i64, expected: &Value, case: bool, ok: bool) -> Option<String> {
    let how = relation(code, ok)?;
    let case = if !expected.is_text() || matches!(code, 2..=5) { "" } else if case { " (case-sensitive)" } else { " (case-insensitive)" };
    let said = format!("{name} {how}{case} {}", value(expected));
    Some(if ok { format!("The property checkpoint passed: {said}.") } else { format!("The property checkpoint failed, because {said}. See Details for additional information.") })
}

/// Two values that `CompareProperty` has compared. True and false are written as each language does: in small letters, `small`, but for VBScript and Python.
pub fn compared(code: i64, actual: &Value, expected: &Value, ok: bool, small: bool) -> Option<String> {
    let of = |v: &Value| match v {
        Value::Bool(b) if small => b.to_string(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        v => v.text(),
    };
    Some(format!("The property value \"{}\" {} \"{}\".", of(actual), relation(code, ok)?, of(expected)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_and_a_program() {
        assert_eq!(action("list", "clickitem", &[Value::str("GPS")], "GPS").unwrap(), "The list box item 'GPS' was clicked with the left mouse button.");
        assert_eq!(action("tree", "clickitem", &[Value::str("|Cars|Big")], "").unwrap(), "The tree item '|Cars|Big' was clicked with the left mouse button.");
        assert_eq!(process_closed("sample"), "The process \"sample\" was closed.");
    }

    #[test]
    fn two_values_that_are_compared() {
        let of = |code, a: Value, b: Value, ok| compared(code, &a, &b, ok, true).unwrap();
        assert_eq!(of(0, Value::str("ABC"), Value::str("ABC"), true), "The property value \"ABC\" equals \"ABC\".");
        assert_eq!(of(2, Value::Int(1), Value::Int(2), false), "The property value \"1\" is less than or equal to \"2\".");
        assert_eq!(of(3, Value::Int(2), Value::Int(1), false), "The property value \"2\" is greater than or equal to \"1\".");
        assert_eq!((of(4, Value::Int(1), Value::Int(2), false), of(5, Value::Int(3), Value::Int(2), false)), ("The property value \"1\" is less than \"2\".".into(), "The property value \"3\" is greater than \"2\".".into()));
        assert_eq!(of(15, Value::str("a"), Value::str("a,b"), false), "The property value \"a\" is a substring of \"a,b\".");
        let yes = |small| compared(0, &Value::Bool(true), &Value::Bool(true), true, small).unwrap();
        assert_eq!((yes(true), yes(false)), ("The property value \"true\" equals \"true\".".into(), "The property value \"True\" equals \"True\".".into()));
        assert_eq!(property("Name", 8, &Value::str("zz"), true, false).unwrap(), "The property checkpoint failed, because Name does not start with the substring (case-sensitive) \"zz\". See Details for additional information.");
        assert!(compared(16, &Value::Int(1), &Value::Int(1), true, true).is_none());
    }

    /// All of them, as they are in logs of TestComplete.
    #[test]
    fn as_in_its_logs() {
        let text = |t: &str| Value::str(t);
        let said = |sort: &str, method: &str, a: &[Value]| action(sort, method, a, &a.first().map(Value::text).unwrap_or_default()).unwrap();
        for (ours, theirs) in [
            (said("button", "click", &[Value::Int(-1)]), "The window was clicked with the left mouse button."),
            (said("edit", "dblclick", &[]), "The window was double-clicked by the left mouse button."),
            (said("button", "clickbutton", &[]), "The button was clicked with the left mouse button."),
            (said("check", "clickbutton", &[Value::Int(1)]), "The check box was clicked with the left mouse button."),
            (said("radio", "clickbutton", &[]), "The radio button was clicked with the left mouse button."),
            (said("edit", "settext", &[text("me")]), "The text 'me' was entered in the text editor."),
            (said("combo", "settext", &[text("me")]), "The text 'me' was entered in the combo box editor."),
            (said("edit", "keys", &[text("[Tab]")]), "Keyboard input."),
            (said("combo", "clickitem", &[text("One")]), "The combo box item 'One' was selected."),
            (said("combo", "clickitem", &[Value::Int(0)]), "The combo box item 0 was selected."),
            (said("list", "clickitemxy", &[Value::Int(4), Value::Int(9)]), "The list box item 4 was clicked with the left mouse button."),
            (said("list view", "clickitem", &[text("Samuel Clemens"), Value::Int(0)]), "The list view item ('Samuel Clemens', 0) was clicked with the left mouse button."),
            (said("list view", "clickitem", &[Value::Int(0)]), "The list view item (0, 0) was clicked with the left mouse button."),
            (said("list view", "dblclickitem", &[text("Samuel Clemens")]), "The list view item ('Samuel Clemens', 0) was double-clicked by the left mouse button."),
            (said("tool bar", "clickitem", &[Value::Int(5), Value::Bool(false)]), "Toolbar button 5 was clicked."),
            (action("", "openfile", &[text(r"C:\Any\..\MyTable.tbl"), text("Table (*.tbl)")], "").unwrap(), "The file 'MyTable.tbl' was selected in the Open dialog."),
            (said("tabs", "clicktab", &[text("One")]), "The tab control page 'One' was selected with the left mouse button."),
            (said("grid", "clickcell", &[Value::Int(0), Value::Int(2)]), "The grid cell (0, 2) was clicked with the left mouse button."),
            (said("grid", "clickcell", &[Value::Int(0), Value::str("Price")]), "The grid cell (0, 'Price') was clicked with the left mouse button."),
            (said("grid", "dblclickcell", &[Value::Int(0), Value::Int(2)]), "The grid cell (0, 2) was double-clicked with the left mouse button."),
            (said("button", "setfocus", &[]), "The window got focus."),
            (already("radio", true).unwrap(), "The radio button is already checked."),
            (already("check", false).unwrap(), "The check box is already unchecked."),
            (closed("Main"), "The 'Main' window was closed."),
            (shown("Main", "maximized"), "The 'Main' window was maximized."),
            (not_closed("Main"), "The window 'Main' still exists in the system after the close command was used."),
            (process_not_closed("Shop"), "Process \"Shop\" stayed in the system after the close command was used."),
            (request("PUT", "http://x", None), "Sending the 'PUT' request to 'http://x'."),
            (request("PUT", "http://x", Some(200)), "The 'PUT' request to 'http://x' was sent with the status code 200."),
            (property("wItemList", 0, &text("0\r\n1\r\n2"), true, true).unwrap(), "The property checkpoint passed: wItemList equals (case-sensitive) \"0↵1↵2\"."),
            (menu("File|Open"), "The menu item 'File|Open' was clicked."),
            (tab_is_there("One"), "The tab control page 'One' is already selected."),
            (started(r"C:\a.exe", "b.ini"), "The application \"C:\\a.exe b.ini\" started."),
            (started(r"C:\a.exe", ""), "The application \"C:\\a.exe\" started."),
            (disabled("Go"), "The button 'Go' is disabled."),
            (stored("table", "T", true), "The table checkpoint \"T\" passed."),
            (stored("region", "R", false), "The region checkpoint \"R\" failed. See Details for additional information."),
            (property("Enabled", 0, &Value::Bool(true), true, true).unwrap(), "The property checkpoint passed: Enabled equals true."),
            (property("Enabled", 1, &Value::Bool(true), true, true).unwrap(), "The property checkpoint passed: Enabled does not equal true."),
            (property("RowCount", 0, &Value::Int(1), true, true).unwrap(), "The property checkpoint passed: RowCount equals 1."),
            (property("wRowCount", 4, &Value::Int(1), true, true).unwrap(), "The property checkpoint passed: wRowCount is greater than or equal to 1."),
            (property("wText", 0, &text("456"), true, true).unwrap(), "The property checkpoint passed: wText equals (case-sensitive) \"456\"."),
            (property("Text", 0, &text("A"), false, true).unwrap(), "The property checkpoint passed: Text equals (case-insensitive) \"A\"."),
            (property("wItemList", 7, &text("A"), true, true).unwrap(), "The property checkpoint passed: wItemList does not contain the substring (case-sensitive) \"A\"."),
        ] {
            assert_eq!(ours, theirs);
        }
        let long = property("X", 0, &text(&"a".repeat(46)), true, true).unwrap();
        assert!(long.ends_with(&format!("\"{}...\".", "a".repeat(45))));
        assert!(action("form", "close", &[], "").is_none() && property("X", 16, &text("a*"), true, true).is_none());
    }
}
