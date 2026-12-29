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
        ("clicktab", _) => format!("The tab control page {} was selected with the left mouse button.", item(a.first())),
        ("clickcell" | "clickcellr", _) => format!("The grid cell ({}, {}) was clicked with the {button} mouse button.", at(0), at(1)),
        ("dblclickcell", _) => format!("The grid cell ({}, {}) was double-clicked with the left mouse button.", at(0), at(1)),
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

pub fn closed(title: &str) -> String {
    format!("The '{title}' window was closed.")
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

/// A property that is as it had to be. `code` is the one of the comparison. Nothing for those that have not been seen.
pub fn property(name: &str, code: i64, expected: &Value, case: bool) -> Option<String> {
    let how = match code {
        0 => "equals", 1 => "does not equal", 2 => "is greater than", 3 => "is less than", 4 => "is greater than or equal to", 5 => "is less than or equal to",
        6 => "contains the substring", 7 => "does not contain the substring",
        _ => return None,
    };
    let case = if !expected.is_text() || matches!(code, 2..=5) { "" } else if case { " (case-sensitive)" } else { " (case-insensitive)" };
    Some(format!("The property checkpoint passed: {name} {how}{case} {}.", value(expected)))
}

/// Two values that are equal, for `CompareProperty`. Nothing for the other comparisons. True and false are written by each language in its way: `small` is that of JavaScript, and
/// that of the others is not known.
pub fn equal(code: i64, actual: &Value, expected: &Value, small: bool) -> Option<String> {
    if let (0, Value::Bool(a), Value::Bool(b), true) = (code, actual, expected, small) {
        return Some(format!("The property value \"{a}\" equals \"{b}\"."));
    }
    (code == 0 && !matches!(actual, Value::Bool(_))).then(|| format!("The property value \"{}\" equals \"{}\".", actual.text(), expected.text()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_and_a_program() {
        assert_eq!(action("list", "clickitem", &[Value::str("GPS")], "GPS").unwrap(), "The list box item 'GPS' was clicked with the left mouse button.");
        assert_eq!(process_closed("sample"), "The process \"sample\" was closed.");
    }

    #[test]
    fn two_values_that_are_equal() {
        assert_eq!(equal(0, &Value::str("ABC"), &Value::str("ABC"), false).unwrap(), "The property value \"ABC\" equals \"ABC\".");
        assert_eq!(equal(0, &Value::Int(160), &Value::Int(160), true).unwrap(), "The property value \"160\" equals \"160\".");
        assert_eq!((equal(1, &Value::Int(1), &Value::Int(2), true), equal(0, &Value::Bool(true), &Value::Bool(true), false)), (None, None));
        assert_eq!(equal(0, &Value::Bool(true), &Value::Bool(true), true).unwrap(), "The property value \"true\" equals \"true\".");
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
            (said("tabs", "clicktab", &[text("One")]), "The tab control page 'One' was selected with the left mouse button."),
            (said("grid", "clickcell", &[Value::Int(0), Value::Int(2)]), "The grid cell (0, 2) was clicked with the left mouse button."),
            (said("grid", "dblclickcell", &[Value::Int(0), Value::Int(2)]), "The grid cell (0, 2) was double-clicked with the left mouse button."),
            (said("button", "setfocus", &[]), "The window got focus."),
            (already("radio", true).unwrap(), "The radio button is already checked."),
            (already("check", false).unwrap(), "The check box is already unchecked."),
            (closed("Main"), "The 'Main' window was closed."),
            (request("PUT", "http://x", None), "Sending the 'PUT' request to 'http://x'."),
            (request("PUT", "http://x", Some(200)), "The 'PUT' request to 'http://x' was sent with the status code 200."),
            (property("wItemList", 0, &text("0\r\n1\r\n2"), true).unwrap(), "The property checkpoint passed: wItemList equals (case-sensitive) \"0↵1↵2\"."),
            (menu("File|Open"), "The menu item 'File|Open' was clicked."),
            (tab_is_there("One"), "The tab control page 'One' is already selected."),
            (started(r"C:\a.exe", "b.ini"), "The application \"C:\\a.exe b.ini\" started."),
            (started(r"C:\a.exe", ""), "The application \"C:\\a.exe\" started."),
            (disabled("Go"), "The button 'Go' is disabled."),
            (stored("table", "T", true), "The table checkpoint \"T\" passed."),
            (stored("region", "R", false), "The region checkpoint \"R\" failed. See Details for additional information."),
            (property("Enabled", 0, &Value::Bool(true), true).unwrap(), "The property checkpoint passed: Enabled equals true."),
            (property("Enabled", 1, &Value::Bool(true), true).unwrap(), "The property checkpoint passed: Enabled does not equal true."),
            (property("RowCount", 0, &Value::Int(1), true).unwrap(), "The property checkpoint passed: RowCount equals 1."),
            (property("wRowCount", 4, &Value::Int(1), true).unwrap(), "The property checkpoint passed: wRowCount is greater than or equal to 1."),
            (property("wText", 0, &text("456"), true).unwrap(), "The property checkpoint passed: wText equals (case-sensitive) \"456\"."),
            (property("Text", 0, &text("A"), false).unwrap(), "The property checkpoint passed: Text equals (case-insensitive) \"A\"."),
            (property("wItemList", 7, &text("A"), true).unwrap(), "The property checkpoint passed: wItemList does not contain the substring (case-sensitive) \"A\"."),
        ] {
            assert_eq!(ours, theirs);
        }
        let long = property("X", 0, &text(&"a".repeat(46)), true).unwrap();
        assert!(long.ends_with(&format!("\"{}...\".", "a".repeat(45))));
        assert!(action("form", "close", &[], "").is_none() && property("X", 8, &text("a*"), true).is_none());
    }
}
