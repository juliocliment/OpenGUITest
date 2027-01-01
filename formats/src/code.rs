//! Steps as lines of a script, in the language of a project: what is recorded with a script open. Only the steps that a line of code says the same as; the others
//! are an error, and never something that only looks like them.

use crate::keyword::{Field, KeywordTest, Kind, Source, Step};
use crate::languages::{Language, quoted};
use crate::xml::{Doc, Edit};

type P<T> = Result<T, String>;

/// The conditions of a property check, by their number.
pub(crate) const CONDITIONS: [&str; 8] = ["cmpEqual", "cmpNotEqual", "cmpGreater", "cmpLess", "cmpGreaterOrEqual", "cmpLessOrEqual", "cmpContains", "cmpNotContains"];

/// JavaScript and the three that are JScript.
pub(crate) fn braces(l: Option<Language>) -> bool {
    matches!(l, Some(Language::JavaScript | Language::JScript | Language::CSharpScript | Language::CppScript))
}

/// A text, also one of several lines.
pub(crate) fn text(l: Option<Language>, t: &str) -> String {
    if !t.contains(['\r', '\n', '\t']) {
        return quoted(l, t);
    }
    let codes = |c: char| match l {
        None => format!("#{}", c as u32),
        Some(Language::VBScript) => format!("Chr({})", c as u32),
        _ => match c { '\r' => "\\r".into(), '\n' => "\\n".into(), _ => "\\t".into() },
    };
    if braces(l) || l == Some(Language::Python) {
        return quoted(l, t).replace('\r', &codes('\r')).replace('\n', &codes('\n')).replace('\t', &codes('\t'));
    }
    // Those have no way to write them inside of the quotes.
    let (mut out, mut plain): (Vec<String>, String) = (vec![], String::new());
    for c in t.chars() {
        if ['\r', '\n', '\t'].contains(&c) {
            if !plain.is_empty() {
                out.push(quoted(l, &std::mem::take(&mut plain)));
            }
            out.push(codes(c));
        } else {
            plain.push(c);
        }
    }
    if !plain.is_empty() {
        out.push(quoted(l, &plain));
    }
    out.join(if l.is_none() { " + " } else { " & " })
}

/// `Aliases.App.Form`; in C#Script and C++Script, as TestComplete writes it there: `Aliases["App"]["Form"]`.
fn object(l: Option<Language>, name: &str) -> String {
    let plain = name.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_'));
    if !matches!(l, Some(Language::CSharpScript | Language::CppScript)) || !plain {
        return name.into();
    }
    let mut all = name.split('.');
    all.next().unwrap_or("").to_string() + &all.map(|p| format!("[\"{p}\"]")).collect::<String>()
}

pub(crate) fn truth(l: Option<Language>, yes: bool) -> &'static str {
    match (l, yes) {
        (None | Some(Language::VBScript | Language::Python), true) => "True",
        (None | Some(Language::VBScript | Language::Python), false) => "False",
        (_, true) => "true",
        (_, false) => "false",
    }
}

pub(crate) fn value(l: Option<Language>, f: &Field) -> P<String> {
    Ok(match f.source() {
        Some(Source::Text) => text(l, &f.value),
        Some(Source::Int) => f.value.clone(),
        Some(Source::Float) => f.value.replace(',', "."),
        Some(Source::Bool) => truth(l, f.value.eq_ignore_ascii_case("True") || f.value == "-1" || f.value == "1").into(),
        Some(Source::Object | Source::Property) => object(l, &f.value),
        Some(Source::Code) => f.value.clone(),
        _ => return Err(tf!("the value of {} cannot be written as code", f.name)),
    })
}

/// Those that are given, up to the last one: the others are what the method takes by itself.
fn arguments(l: Option<Language>, s: &Step) -> P<Vec<String>> {
    let all = &s.fields[s.arguments.clone()];
    let last = all.iter().rposition(|f| !f.unset && f.default.as_deref() != Some(f.value.as_str())).map_or(0, |i| i + 1);
    all[..last].iter().map(|f| value(l, f)).collect()
}

/// A call that is a line of its own.
pub(crate) fn call(l: Option<Language>, of: &str, method: &str, args: &[String]) -> String {
    let (of, args) = (object(l, &if of.is_empty() { method.to_string() } else { format!("{of}.{method}") }), args.join(", "));
    match l {
        None if args.is_empty() => format!("{of};"),
        None => format!("{of}({args});"),
        Some(Language::VBScript) if args.is_empty() => format!("Call {of}"),
        Some(Language::VBScript) => format!("Call {of}({args})"),
        Some(Language::Python) => format!("{of}({args})"),
        _ => format!("{of}({args});"),
    }
}

/// The lines of a step that is written as in the file of a test.
pub fn of_xml(l: Option<Language>, xml: &str) -> P<Vec<String>> {
    let mut doc = Doc::create(std::path::Path::new("step.tcKDTest"));
    doc.apply(vec![Edit { range: 0..0, text: format!("<Root><TestData><Children>{xml}</Children></TestData></Root>") }])?;
    lines(l, KeywordTest::read(&doc)?.steps.first().ok_or(t!("that step cannot be written as code"))?)
}

/// A name for a new routine that no other one has: `Test1`, as TestComplete calls the first one.
pub fn free_name(taken: &[String]) -> String {
    (1..).map(|n| format!("Test{n}")).find(|n| taken.iter().all(|t| !t.eq_ignore_ascii_case(n))).unwrap_or_default()
}

/// The lines of a step, without what is around them.
pub fn lines(l: Option<Language>, s: &Step) -> P<Vec<String>> {
    let first = || s.fields.first().map(|f| f.value.as_str()).unwrap_or("");
    let cannot = || Err(t!("that step cannot be written as code").to_string());
    if s.disabled || s.wait.is_some() || !s.children.is_empty() {
        return cannot();
    }
    Ok(match &s.kind {
        Kind::Comment => comment(l, first()),
        Kind::Action { method, property: false, .. } => vec![call(l, first(), method, &arguments(l, s)?)],
        // What is chosen in a menu that comes out of a control.
        Kind::Menu(menu) => vec![call(l, &format!("{}.{menu}", first()), "Click", &arguments(l, s)?)],
        Kind::CheckProperty => {
            let field = |name: &str| s.field(name).ok_or_else(|| tf!("that step has no {name}"; name = name));
            let condition = field("Condition")?.value.parse::<usize>().ok().and_then(|n| CONDITIONS.get(n)).ok_or(t!("that step cannot be written as code"))?;
            let args = [object(l, &field("Object")?.value), value(l, field("Property")?)?, condition.to_string(), value(l, field("Value")?)?];
            vec![call(l, "aqObject", "CheckProperty", &args)]
        }
        Kind::Code => {
            let code = first().trim();
            // There a snippet is an expression, and here a line.
            vec![if braces(l) || l.is_none() { format!("{};", code.trim_end_matches(';')) } else if l == Some(Language::VBScript) && code.ends_with(')') && !code.contains('=') { format!("Call {code}") } else { code.into() }]
        }
        Kind::RunApp(name) => vec![call(l, &format!("TestedApps.{name}"), "Run", &[])],
        _ => return cannot(),
    })
}

/// A comment, that may have several lines.
pub fn comment(l: Option<Language>, text: &str) -> Vec<String> {
    let mark = match l { Some(Language::VBScript) => "'", Some(Language::Python) => "#", _ => "//" };
    // A lone return ends a line too, and what comes after it would be code.
    let text = text.replace("\r\n", "\n");
    text.split(['\r', '\n', '\u{2028}', '\u{2029}']).map(|t| format!("{mark} {t}").trim_end().to_string()).collect()
}

/// A routine without parameters with those lines, to go at the end of a script.
pub fn routine(l: Option<Language>, name: &str, lines: &[String], end: &str) -> String {
    let body = |margin: &str| lines.iter().map(|t| format!("{margin}{t}{end}")).collect::<String>();
    match l {
        None => format!("procedure {name};{end}begin{end}{}end;{end}", body("  ")),
        Some(Language::VBScript) => format!("Sub {name}{end}{}End Sub{end}", body("  ")),
        // A comment is not enough for a routine to have something.
        Some(Language::Python) => format!("def {name}():{end}{}{}", body("  "), if lines.iter().all(|t| t.starts_with('#')) { format!("  pass{end}") } else { String::new() }),
        _ => format!("function {name}(){end}{{{end}{}}}{end}", body("  ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steps::{self, Given, Near};

    const EACH: [Option<Language>; 5] = [None, Some(Language::JavaScript), Some(Language::VBScript), Some(Language::Python), Some(Language::CSharpScript)];

    /// What a step says in each language.
    fn all(xml: &str) -> Vec<String> {
        EACH.iter().map(|l| of_xml(*l, xml).unwrap().join("|")).collect()
    }

    #[test]
    fn a_step_is_a_line_in_each_language() {
        let click = steps::given("click", "Aliases.App.Main.Save", &[("ClientX".into(), Given::Number(5)), ("ClientY".into(), Given::Number(7))]).unwrap();
        assert_eq!(all(&click), ["Aliases.App.Main.Save.Click(5, 7);", "Aliases.App.Main.Save.Click(5, 7);", "Call Aliases.App.Main.Save.Click(5, 7)", "Aliases.App.Main.Save.Click(5, 7)", "Aliases[\"App\"][\"Main\"][\"Save\"][\"Click\"](5, 7);"]);
        // Nothing of what it takes by itself.
        let button = steps::given("button", "Aliases.App.Ok", &[]).unwrap();
        assert_eq!(all(&button)[..4], ["Aliases.App.Ok.ClickButton;", "Aliases.App.Ok.ClickButton();", "Call Aliases.App.Ok.ClickButton", "Aliases.App.Ok.ClickButton()"]);
        let write = |t: &str| all(&steps::given("write", "Aliases.App.Name", &[("Text".into(), Given::Text(t.into()))]).unwrap());
        assert_eq!(write("it's \"C:\\a\"")[..4], ["Aliases.App.Name.SetText('it''s \"C:\\a\"');", "Aliases.App.Name.SetText(\"it's \\\"C:\\\\a\\\"\");", "Call Aliases.App.Name.SetText(\"it's \"\"C:\\a\"\"\")", "Aliases.App.Name.SetText(\"it's \\\"C:\\\\a\\\"\")"]);
        assert_eq!(write("a\r\nb")[..4], ["Aliases.App.Name.SetText('a' + #13 + #10 + 'b');", "Aliases.App.Name.SetText(\"a\\r\\nb\");", "Call Aliases.App.Name.SetText(\"a\" & Chr(13) & Chr(10) & \"b\")", "Aliases.App.Name.SetText(\"a\\r\\nb\")"]);
        let check = steps::given("check-property", "Aliases.App.Vip", &[("Property".into(), Given::Text("Enabled".into())), ("Value".into(), Given::Truth(true))]).unwrap();
        assert_eq!(all(&check)[..4], ["aqObject.CheckProperty(Aliases.App.Vip, 'Enabled', cmpEqual, True);", "aqObject.CheckProperty(Aliases.App.Vip, \"Enabled\", cmpEqual, true);", "Call aqObject.CheckProperty(Aliases.App.Vip, \"Enabled\", cmpEqual, True)", "aqObject.CheckProperty(Aliases.App.Vip, \"Enabled\", cmpEqual, True)"]);
        assert_eq!(write("print()")[2], "Call Aliases.App.Name.SetText(\"print()\")");
        let popup = steps::given("menu", "Aliases.App.Name", &[("Item".into(), Given::Text("Copy".into()))]).unwrap();
        assert_eq!(all(&popup)[..3], ["Aliases.App.Name.PopupMenu.Click('Copy');", "Aliases.App.Name.PopupMenu.Click(\"Copy\");", "Call Aliases.App.Name.PopupMenu.Click(\"Copy\")"]);
        // What is code already is a line as it is.
        for l in EACH {
            let menu = of_xml(l, &steps::main_menu("Aliases.App.Main", "MainMenu", "File|Open", l).unwrap()).unwrap();
            let item = quoted(l, "File|Open");
            assert_eq!(menu, [match l { Some(Language::VBScript) => format!("Call Aliases.App.Main.MainMenu.Click({item})"), Some(Language::Python) => format!("Aliases.App.Main.MainMenu.Click({item})"), _ => format!("Aliases.App.Main.MainMenu.Click({item});") }]);
        }
        // Another kind is not made up.
        assert!(of_xml(None, &steps::create("delay", &Near::default()).unwrap()).is_err());
    }

    #[test]
    fn the_routines_can_be_read() {
        let lines = ["Log.Message(1)".to_string()];
        for l in Language::ALL {
            let text = routine(l, "Test1", &lines, "\r\n");
            let unit = crate::languages::unit(std::path::Path::new(&format!("U.{}", Language::ending(l))), "U", &text).unwrap();
            assert_eq!(unit.routines.iter().map(|r| r.name.to_string()).collect::<Vec<_>>(), ["Test1"], "{text}");
        }
        assert_eq!(routine(Some(Language::Python), "Test1", &["# a".into()], "\n"), "def Test1():\n  # a\n  pass\n");
        assert_eq!(free_name(&["test1".into(), "Test3".into()]), "Test2");
    }
}
