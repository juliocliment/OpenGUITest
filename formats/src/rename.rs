//! Another name for a keyword test, a script or a table, everywhere it is named.

use crate::keyword::{Format, KeywordTest};
use crate::languages::{self, Language};
use crate::script::Piece;
use crate::suite::ListKind;
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;
use std::ops::Range;

/// A word of a code: where it is, what it is, and how it is read.
#[derive(Clone)]
pub struct Word<'a> {
    pub at: Range<usize>,
    pub kind: Piece,
    pub text: &'a str,
}

/// The words of a code in its language, without its comments. What a text calculates inside is code too: `${x}` in JavaScript, and `{x}` in an `f"…"` of Python.
/// `a["b"]` is read as `a.b`: it is how TestComplete writes C#Script and C++Script.
pub fn words(language: Option<Language>, code: &str) -> Vec<Word<'_>> {
    let mut out: Vec<Word> = Vec::new();
    let pieces: Vec<_> = languages::pieces_in(language, code).into_iter().filter(|p| p.1 != Piece::Comment).collect();
    let text = |i: usize| pieces.get(i).map_or("", |p: &(Range<usize>, Piece)| &code[p.0.clone()]);
    let mut i = 0;
    while let Some((r, kind)) = pieces.get(i) {
        let member = language.is_some_and(|l| l != Language::VBScript) && text(i) == "[" && text(i + 2) == "]" && out.last().is_some_and(|w| w.kind == Piece::Name || [")", "]"].contains(&w.text));
        if let Some((at, name)) = pieces.get(i + 1).filter(|_| member).and_then(|p| quoted(code, p)).filter(|(_, n)| n.chars().all(languages::is_name) && !n.starts_with(|c: char| c.is_ascii_digit())) {
            out.push(Word { at: r.clone(), kind: Piece::Symbol, text: "." });
            out.push(Word { at, kind: Piece::Name, text: name });
            i += 3;
            continue;
        }
        let inside = language.filter(|_| *kind == Piece::Text).map_or(vec![], |l| languages::code_inside(l, &code[..r.start], text(i)));
        if inside.is_empty() {
            out.push(Word { at: r.clone(), kind: *kind, text: text(i) });
        }
        for c in inside {
            // The braces are kept: what is before is not of the same expression.
            let (from, end) = (r.start + c.start, r.start + c.end);
            out.push(Word { at: from - 1..from, kind: Piece::Symbol, text: "{" });
            out.extend(words(language, &code[from..end]).into_iter().map(|w| Word { at: from + w.at.start..from + w.at.end, ..w }));
            out.push(Word { at: end..end + 1, kind: Piece::Symbol, text: "}" });
        }
        i += 1;
    }
    out
}

/// Whether a word is a member of something: after a point, that is not the last one of `...x`.
fn member(said: &[Word], i: usize) -> bool {
    i > 0 && said[i - 1].text == "." && !(i > 1 && said[i - 2].text == ".")
}

fn put(code: &str, mut places: Vec<Range<usize>>, new: &str) -> Option<String> {
    places.sort_by_key(|r| r.start);
    places.dedup();
    let (mut out, mut at) = (String::new(), 0);
    for r in places {
        out += &code[at..r.start];
        out += new;
        at = r.end;
    }
    (at > 0).then(|| out + &code[at..])
}

/// The code of a step with the new name, or nothing when it does not name it. Texts and comments stay as they are.
pub fn in_code(language: Option<Language>, code: &str, kind: ListKind, old: &str, new: &str) -> Option<String> {
    put(code, named(language, code, kind, old, true).0, new)
}

/// The same with a script. In the languages that are not DelphiScript only the one that asks for a unit knows it: `itself` is for its own file.
pub fn in_script(language: Option<Language>, code: &str, kind: ListKind, old: &str, new: &str, itself: bool) -> Option<String> {
    put(code, named(language, code, kind, old, itself && language != Some(Language::Python)).0, new)
}

/// Whether a script of another language has something of its own that is called as a unit that it asks for.
pub fn hidden(language: Language, code: &str, unit: &str) -> bool {
    named(Some(language), code, ListKind::Scripts, unit, false).1
}

/// Where something is named, and whether a name of the code hides it. `known`, that a unit is there without asking for it.
fn named(language: Option<Language>, code: &str, kind: ListKind, old: &str, known: bool) -> (Vec<Range<usize>>, bool) {
    let said = words(language, code);
    let word = |i: usize| said.get(i).map_or("", |w| w.text);
    let is = |i: usize| word(i).eq_ignore_ascii_case(old) && (said[i].kind == Piece::Name || said[i].kind == Piece::Keyword && i > 0 && word(i - 1) == ".");
    let all = (0..said.len()).filter(|&i| is(i));
    let of = |i: usize, owner: &str| i > 1 && word(i - 1) == "." && word(i - 2).eq_ignore_ascii_case(owner);
    let places = |all: Vec<usize>| all.into_iter().map(|i| said[i].at.clone()).collect::<Vec<_>>();
    match (kind, language) {
        (ListKind::Keywords, _) => (places(all.filter(|&i| of(i, "KeywordTests")).collect()), false),
        (ListKind::Tables, _) => (places(all.filter(|&i| of(i, "Tables")).collect()), false),
        (ListKind::Scripts, None) => {
            let mut uses = false;
            let listed: Vec<bool> = said.iter().map(|w| {
                match (w.kind, w.text) {
                    (Piece::Keyword, w) => uses = w.eq_ignore_ascii_case("uses"),
                    (_, ";") => uses = false,
                    _ => {}
                }
                uses
            }).collect();
            (places(all.filter(|&i| said[i].kind == Piece::Name && (i == 0 || word(i - 1) != ".") && (listed[i] || word(i + 1) == ".")).collect()), false)
        }
        (ListKind::Scripts, Some(language)) => {
            let Asked { places: mut asked, by_name } = asked(language, code, old);
            // It is called as it was asked for, that in JavaScript counts with its capitals.
            let calls: Vec<&str> = if by_name { asked.iter().map(|r| &code[r.clone()]).collect() } else { vec![old] };
            let same = |i: usize| said[i].kind == Piece::Name && !member(&said, i) && !asked.contains(&said[i].at) && if language == Language::VBScript { is(i) } else { calls.contains(&word(i)) };
            let own = (0..said.len()).any(|i| same(i) && declared(language, code, &said, i));
            let mut found = if (known || by_name) && !own { places((0..said.len()).filter(|&i| same(i) && word(i + 1) == ".").collect()) } else { vec![] };
            // `require("Unit")`, that gives it another name or none.
            if language == Language::JavaScript {
                found.extend((0..said.len()).filter(|&i| word(i) == "require" && word(i + 1) == "(" && word(i + 3) == ")").filter_map(|i| text_of(said.get(i + 2)?)).filter(|(_, n)| n.eq_ignore_ascii_case(old)).map(|x| x.0));
            }
            found.append(&mut asked);
            (found, by_name && own)
        }
    }
}

/// Whether a name is made there: a variable, a parameter or a routine. Not the key of an object, a comparison, or the value given to a routine.
fn declared(language: Language, code: &str, said: &[Word], i: usize) -> bool {
    let word = |i: usize| said.get(i).map_or("", |w| w.text);
    let back = |n: usize| i.checked_sub(n).map_or("", word);
    let any = |w: &str, all: &[&str]| all.iter().any(|k| w.eq_ignore_ascii_case(k));
    if any(back(1), &["var", "let", "const", "dim", "redim", "import", "as", "class", "for", "each", "function", "def", "sub", "lambda"]) && !any(back(2), &["end", "exit"]) || language != Language::VBScript && any(word(i + 1), &["of", "in"]) && any(back(2), &["for"]) {
        return true;
    }
    // What contains it: the bracket, and what there is before it in the same list.
    let (mut depth, mut open, mut listed) = (0, None, false);
    for j in (0..i).rev() {
        match word(j) {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" if depth == 0 => {
                open = Some(j);
                break;
            }
            "(" | "[" | "{" => depth -= 1,
            ";" if depth == 0 => break,
            w if depth == 0 => listed |= any(w, &["var", "let", "const", "dim"]),
            _ => {}
        }
    }
    // Of VBScript, whose lines end without a mark.
    let line = code[..said[i].at.start].rsplit('\n').next().unwrap_or("").trim().to_ascii_lowercase();
    let close = |open: usize| {
        let mut depth = 0;
        (open..said.len()).find(|&j| {
            depth += i32::from(["(", "[", "{"].contains(&word(j))) - i32::from([")", "]", "}"].contains(&word(j)));
            depth == 0
        }).unwrap_or(said.len())
    };
    if let Some(o) = open.filter(|&o| word(o) == "(") {
        let before = |n: usize| o.checked_sub(n).map_or("", word);
        let end = close(o);
        let header = any(before(1), &["function", "catch"]) || any(before(2), &["function", "def", "sub"]) || word(end + 1) == "=" && word(end + 2) == ">"
            || language != Language::VBScript && word(end + 1) == "{" && !any(before(1), &["if", "while", "for", "switch", "with"]);
        if header || language == Language::Python {
            return header && !["=", ":"].contains(&back(1));
        }
    }
    // `const { Old, b: Old } = x`
    if let Some(o) = open.filter(|&o| ["{", "["].contains(&word(o)) && any(o.checked_sub(1).map_or("", word), &["var", "let", "const"])) {
        return word(close(o) + 1) == "=" && word(i + 1) != ":";
    }
    let given = word(i + 1) == "=" && word(i + 2) != "=" && !["=", "!", "<", ">"].contains(&back(1));
    match language {
        Language::VBScript => given && (line.is_empty() || line.ends_with(':') || [" then", " else", "set"].iter().any(|k| line.ends_with(k))) || line.starts_with("dim ") && back(1) == ",",
        _ => given || listed && back(1) == ",",
    }
}

/// A whole text, as `quoted` gives it.
fn text_of<'a>(w: &Word<'a>) -> Option<(Range<usize>, &'a str)> {
    let whole = w.kind == Piece::Text && w.text.len() > 2 && ['\'', '"', '`'].iter().any(|q| w.text.starts_with(*q) && w.text.ends_with(*q));
    whole.then(|| (w.at.start + 1..w.at.end - 1, &w.text[1..w.text.len() - 1]))
}

/// A whole text, without its quotes, and where it is.
fn quoted<'a>(code: &'a str, piece: &(Range<usize>, Piece)) -> Option<(Range<usize>, &'a str)> {
    text_of(&Word { at: piece.0.clone(), kind: piece.1, text: &code[piece.0.clone()] })
}

struct Asked {
    places: Vec<Range<usize>>,
    /// Whether the script then calls the unit as it has asked for it.
    by_name: bool,
}

/// Where a script asks for a unit: `//USEUNIT Unit`, `'USEUNIT Unit` or `import Unit`.
fn asked(language: Language, code: &str, unit: &str) -> Asked {
    if language == Language::Python {
        let bare = languages::bare(language, code);
        let places: Vec<_> = languages::imported(&bare).into_iter().filter(|m| m.eq_ignore_ascii_case(unit)).map(|m| m.as_ptr() as usize - bare.as_ptr() as usize).map(|at| at..at + unit.len()).collect();
        let by_name = places.iter().any(|r| {
            let line = bare[..r.start].rsplit('\n').next().unwrap_or("").trim_start_matches('\u{feff}').trim_start();
            !line.starts_with("from ") && !bare[r.end..].trim_start_matches([' ', '\t']).starts_with("as ")
        });
        return Asked { places, by_name };
    }
    let places: Vec<_> = languages::pieces_in(Some(language), code).into_iter().filter(|p| p.1 == Piece::Comment).filter_map(|(r, _)| {
        // As TestComplete: only at the beginning of a line.
        let first = code[..r.start].trim_end_matches('\u{feff}');
        let text = code[r].strip_prefix(if language == Language::VBScript { "'" } else { "//" })?.trim_start();
        let name = text.get(..7).filter(|w| w.eq_ignore_ascii_case("USEUNIT")).map(|_| text[7..].trim())?;
        let at = name.as_ptr() as usize - code.as_ptr() as usize;
        ((first.is_empty() || first.ends_with('\n')) && name.eq_ignore_ascii_case(unit)).then(|| at..at + name.len())
    }).collect();
    Asked { by_name: !places.is_empty(), places }
}

/// Code with another name for a variable of the project: `Project.Variables.Old`.
pub fn variable_in_code(language: Option<Language>, code: &str, old: &str, new: &str) -> Option<String> {
    variable_of("Project", language, code, old, new)
}

fn variable_of(owner: &str, language: Option<Language>, code: &str, old: &str, new: &str) -> Option<String> {
    put(code, suite_like(owner, language, code).into_iter().filter(|s| s.name.eq_ignore_ascii_case(old)).map(|s| s.at).collect(), new)
}

/// The variables that a code names after `Project.Variables` or `ProjectSuite.Variables`: where, how, and whether it is in quotes, as in `VariableByName('x')`.
struct Said {
    at: Range<usize>,
    name: String,
    /// The method that names it, in lower case.
    by: Option<String>,
}

fn suite_like(owner: &str, language: Option<Language>, code: &str) -> Vec<Said> {
    let said = words(language, code);
    let word = |i: usize| said.get(i).map_or("", |w| w.text);
    let is = |i: usize, text: &str| word(i).eq_ignore_ascii_case(text);
    let text = |i: usize| said.get(i).and_then(text_of);
    let whole = |i: usize| text(i).filter(|_| [",", ")"].contains(&word(i + 1)));
    // A word of the language is also the name of a variable after a point.
    (4..said.len()).filter(|&i| matches!(said[i].kind, Piece::Name | Piece::Keyword) && is(i - 1, ".") && is(i - 2, "Variables") && is(i - 3, ".") && is(i - 4, owner) && !member(&said, i - 4)).filter_map(|i| {
        let method = |w: &str| crate::members::VARIABLES.split_whitespace().any(|m| m.eq_ignore_ascii_case(w));
        // Its first value, when it is a whole text. VBScript also calls without brackets.
        let first = || match word(i + 1) {
            "(" => whole(i + 2),
            _ if language == Some(Language::VBScript) => text(i + 1).filter(|_| !["&", "+"].contains(&word(i + 2))),
            _ => None,
        };
        let by = |(at, name): (Range<usize>, &str), method: &str| Said { at, name: name.into(), by: Some(method.to_lowercase()) };
        // `Variables.$set("Old", 1)` and `Variables.$set("VariableByName", "Old", 1)`, and what Python has for the same.
        if language.is_some() && ["$get", "$set", "__getprop__", "__setprop__", "__callmethod__"].iter().any(|m| is(i, m)) {
            let (at, name) = first()?;
            return if method(name) { Some(by(whole(i + 4)?, name)) } else { Some(Said { at, name: name.into(), by: None }) };
        }
        if method(word(i)) { Some(by(first()?, word(i))) } else { Some(Said { at: said[i].at.clone(), name: word(i).into(), by: None }) }
    }).collect()
}

/// Code with another name for a variable of the suite: `ProjectSuite.Variables.Old`, or `VariableByName('Old')`.
pub fn suite_variable_in_code(language: Option<Language>, code: &str, old: &str, new: &str) -> Option<String> {
    variable_of("ProjectSuite", language, code, old, new)
}

/// The variables of the suite, or of the project, that a code takes for granted, with their places, and those that it makes.
pub fn variables_of(suite: bool, language: Option<Language>, code: &str) -> (Vec<(usize, String)>, Vec<String>) {
    let (made, used): (Vec<Said>, Vec<Said>) = suite_like(if suite { "ProjectSuite" } else { "Project" }, language, code).into_iter().partition(|s| s.by.as_deref() == Some("addvariable"));
    // Asking whether it exists says that it may not.
    (used.into_iter().filter(|s| s.by.as_deref() != Some("variableexists")).map(|s| (s.at.start, s.name)).collect(), made.into_iter().map(|s| s.name).collect())
}

/// Changes in a test for another name of a variable of the project.
pub fn variable_in_test(test: &KeywordTest, old: &str, new: &str) -> Result<Vec<Edit>, String> {
    let (mut edits, mut wrong) = (Vec::new(), None);
    test.visit(&mut |s| {
        for f in &s.fields {
            let changed = match f.format {
                Format::Code | Format::Snippet => variable_in_code(f.language, &f.value, old, new),
                Format::Variable | Format::Column if f.of_project && f.variable().is_some_and(|v| v.eq_ignore_ascii_case(old)) => Some(f.with_variable(new)),
                _ => None,
            };
            match changed.map(|c| f.set(&c)) {
                Some(Ok(e)) => edits.extend(e),
                Some(Err(e)) => wrong = Some(e),
                None => {}
            }
        }
    });
    wrong.map_or(Ok(edits), Err)
}

/// Changes in a keyword test: the steps that use what is renamed, and the code that names it.
pub fn in_test(doc: &Doc, test: &KeywordTest, kind: ListKind, old: &str, new: &str) -> Result<Vec<Edit>, String> {
    let is = |v: Option<&str>| v.is_some_and(|v| v.eq_ignore_ascii_case(old));
    let mut edits: Vec<Edit> = doc.read(|root, offset| {
        let mut out = Vec::new();
        let mut put = |n: Node, name: &str, text: String| if let Some(a) = n.attribute_node(name) {
            let r = a.range_value();
            out.push(Edit { range: r.start + offset..r.end + offset, text: escape(&text) });
        };
        for d in root.descendants().filter(|n| n.has_tag_name("Data")) {
            // The steps of old versions say also where it is: `KeywordTests|Name`, `Script|Unit`.
            let (folder, last) = d.attribute("Path").and_then(|p| p.rsplit_once('|')).unwrap_or(("", ""));
            let full = d.attribute("FullName").unwrap_or("");
            match kind {
                ListKind::Keywords if is(d.attribute("TestName")) && !d.has_attribute("Unit") && ["", "KeywordTests"].contains(&folder) => {
                    put(d, "TestName", new.into());
                    if !folder.is_empty() {
                        put(d, "Path", format!("{folder}|{new}"));
                        put(d, "FullName", full.rsplit_once(" - ").map_or(full.into(), |(head, _)| format!("{head} - {new}")));
                    }
                }
                ListKind::Scripts if is(d.attribute("Unit")) => put(d, "Unit", new.into()),
                ListKind::Scripts if folder == "Script" && last.eq_ignore_ascii_case(old) => {
                    put(d, "Path", format!("{folder}|{new}"));
                    put(d, "FullName", full.split_once(" - ").map_or(full.into(), |(_, routine)| format!("{folder}\\{new} - {routine}")));
                }
                ListKind::Tables if is(d.attribute("Checkpoint")) && d.parent().and_then(|o| o.attribute("Type")).is_some_and(|t| t.starts_with("{29FFF95E")) => put(d, "Checkpoint", new.into()),
                _ => {}
            }
        }
        out
    });
    let mut wrong = None;
    test.visit(&mut |s| {
        for f in s.fields.iter().filter(|f| matches!(f.format, Format::Code | Format::Snippet)) {
            match in_code(f.language, &f.value, kind, old, new).map(|c| f.set(&c)) {
                Some(Ok(e)) => edits.extend(e),
                Some(Err(e)) => wrong = Some(e),
                None => {}
            }
        }
    });
    wrong.map_or(Ok(edits), Err)
}

/// The objects of the map that a code names, `Aliases.App.Form`, each one by its names. `Aliases.App.WaitAliasChild("Form")` names it too.
fn aliases<'a>(said: &[Word<'a>]) -> Vec<Vec<(Range<usize>, &'a str)>> {
    let text = |i: usize| said.get(i).map_or("", |w| w.text);
    (0..said.len()).filter(|&i| text(i).eq_ignore_ascii_case("Aliases") && !member(said, i)).map(|i| {
        let (mut out, mut at) = (vec![(said[i].at.clone(), said[i].text)], i);
        while text(at + 1) == "." && said.get(at + 2).is_some_and(|w| matches!(w.kind, Piece::Name | Piece::Keyword)) {
            at += 2;
            if !text(at).eq_ignore_ascii_case("WaitAliasChild") {
                out.push((said[at].at.clone(), said[at].text));
                continue;
            }
            // Of something that is calculated, it is not known.
            let Some(name) = said.get(at + 2).and_then(text_of).filter(|_| text(at + 1) == "(" && [",", ")"].contains(&text(at + 3))) else { break };
            out.push(name);
            let mut depth = 0;
            let Some(end) = (at + 1..said.len()).find(|&j| {
                depth += i32::from(text(j) == "(") - i32::from(text(j) == ")");
                depth == 0
            }) else { break };
            at = end;
        }
        out
    }).collect()
}

/// The same, in lower case and with points.
pub fn aliases_in(language: Option<Language>, code: &str) -> Vec<String> {
    aliases(&words(language, code)).into_iter().map(|a| a.iter().map(|n| n.1.to_lowercase()).collect::<Vec<_>>().join(".")).collect()
}

/// Code with another name for an object of the map, `Aliases.App.Form`, also where something that it has inside is named.
pub fn alias_in_code(language: Option<Language>, code: &str, alias: &str, new: &str) -> Option<String> {
    let path: Vec<&str> = alias.split('.').collect();
    let is = |a: &Vec<(Range<usize>, &str)>| a.len() >= path.len() && path.iter().zip(a).all(|(p, n)| p.eq_ignore_ascii_case(n.1));
    put(code, aliases(&words(language, code)).iter().filter(|a| is(a)).map(|a| a[path.len() - 1].0.clone()).collect(), new)
}

/// The lines where a code names something of an object that is not written from `Aliases`, as `form.save` after `form = Aliases.App.Form`: it may be that one.
pub fn maybe_in_code(language: Option<Language>, code: &str, alias: &str) -> Vec<usize> {
    let name = alias.rsplit('.').next().unwrap_or("");
    let said = words(language, code);
    let mut out: Vec<usize> = (1..said.len()).filter(|&i| {
        if !said[i].text.eq_ignore_ascii_case(name) || !member(&said, i) {
            return false;
        }
        let mut from = i;
        while from > 1 && said[from - 1].text == "." {
            from -= 2;
        }
        // What is after a variable, and not the variable itself: `Project.Variables.form.save`, `KeywordTests.Test.Variables.form.save`.
        let (root, deep) = (said[from].text.to_ascii_lowercase(), (i - from) / 2);
        match root.as_str() {
            "aliases" | "namemapping" | "testedapps" => false,
            "project" | "projectsuite" => deep > 2,
            "keywordtests" => deep > 3,
            _ => true,
        }
    }).map(|i| crate::script::line_of(code, said[i].at.start)).collect();
    out.dedup();
    out
}

/// Changes in a list of files: the entry of the file with this key, that stays in its folder.
pub fn in_list(doc: &Doc, key: &str, new: &str, file: &str) -> Result<Vec<Edit>, String> {
    doc.read(|root, offset| {
        let n = root.descendants().find(|n| n.has_tag_name("child") && n.attribute("key").is_some_and(|k| k.eq_ignore_ascii_case(key))).ok_or(t!("that item is no longer there"))?;
        let (Some(name), Some(path)) = (n.attribute_node("name"), n.attribute_node("path")) else { return Err(t!("list with an unknown form").into()) };
        let folder = path.value().rfind('\\').map_or("", |i| &path.value()[..=i]);
        Ok([(name.range_value(), new.to_string()), (path.range_value(), format!("{folder}{file}"))].into_iter()
            .map(|(r, text)| Edit { range: r.start + offset..r.end + offset, text: escape(&text) }).collect())
    })
}

/// Entries of a project that run a test and are called as it.
pub fn in_plan(doc: &Doc, key: &str, old: &str, new: &str) -> Vec<Edit> {
    let moniker = format!("KDT\\{key}");
    doc.read(|root, offset| {
        root.descendants().filter(|n| n.has_tag_name("testItem") && n.attribute("testMoniker").is_some_and(|m| m.eq_ignore_ascii_case(&moniker)))
            .filter_map(|n| n.attribute_node("name")).filter(|a| a.value().eq_ignore_ascii_case(old))
            .map(|a| Edit { range: a.range_value().start + offset..a.range_value().end + offset, text: escape(new) }).collect()
    })
}

/// The name that a table has inside.
pub fn in_table(doc: &Doc, old: &str, new: &str) -> Vec<Edit> {
    doc.read(|root, offset| {
        root.children().filter(|n| n.has_tag_name("Table")).filter_map(|n| n.attribute_node("Name")).filter(|a| a.value().eq_ignore_ascii_case(old))
            .map(|a| Edit { range: a.range_value().start + offset..a.range_value().end + offset, text: escape(new) }).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_named_changes() {
        let test = |c: &str| in_code(None, c, ListKind::Keywords, "Old", "New");
        assert_eq!(test("KeywordTests.old.Run(KeywordTests.Older.Variables.Old)").unwrap(), "KeywordTests.New.Run(KeywordTests.Older.Variables.Old)");
        assert_eq!(test("Old.X + 'KeywordTests.Old' // KeywordTests.Old"), None);
        let unit = |c: &str| in_code(None, c, ListKind::Scripts, "Old", "New");
        assert_eq!(unit("uses\r\n  A, Old;\r\nprocedure P;\r\nbegin\r\n  Old.Go(x.Old.y, 'Old.z'); { Old.k }\r\nend;").unwrap(), "uses\r\n  A, New;\r\nprocedure P;\r\nbegin\r\n  New.Go(x.Old.y, 'Old.z'); { Old.k }\r\nend;");
        assert_eq!(unit("Old := 1"), None);
        assert_eq!(variable_in_code(None, "Project.Variables.Old + ProjectSuite.Variables.Old + Variables.Old", "old", "New").unwrap(), "Project.Variables.New + ProjectSuite.Variables.Old + Variables.Old");
        let suite = |c: &str| suite_variable_in_code(None, c, "Old", "New");
        assert_eq!(suite("x := ProjectSuite.Variables.old + 1; ProjectSuite.Variables.VariableByName('Old') := 'Old'").unwrap(), "x := ProjectSuite.Variables.New + 1; ProjectSuite.Variables.VariableByName('New') := 'Old'");
        assert!(["Project.Variables.Old", "ProjectSuite.Variables.Older // ProjectSuite.Variables.Old", "ProjectSuite.Variables", "x.ProjectSuite.Variables.Old", "ProjectSuite.Variables.VariableByName('Old' + x)"].iter().all(|c| suite(c).is_none()));
        assert_eq!(variable_in_code(None, "Project.Variables.VariableByName('old')", "Old", "New").unwrap(), "Project.Variables.VariableByName('New')");
        let (used, made) = variables_of(true, None, "ProjectSuite.Variables.A; ProjectSuite.Variables.AddVariable('B', 'String'); ProjectSuite.Variables.VariableExists('C'); ProjectSuite.Variables.RemoveVariable('D')");
        assert_eq!((used.iter().map(|u| u.1.as_str()).collect::<Vec<_>>(), made), (vec!["A", "D"], vec!["B".to_string()]));
        assert_eq!(variables_of(false, None, "x = Project.Variables.A + ProjectSuite.Variables.B").0, [(22, "A".to_string())]);
        assert_eq!(in_code(None, "Tables.Old.Check() + Files.Old", ListKind::Tables, "Old", "New").unwrap(), "Tables.New.Check() + Files.Old");
    }

    /// A function between braces was a comment for DelphiScript, and nothing in it was seen.
    #[test]
    fn each_language_is_read_as_it_is() {
        use Language::*;
        let of = |l: Language, c: &str| variable_in_code(Some(l), c, "Old", "New").unwrap_or_default();
        assert_eq!(of(JavaScript, "// Project.Variables.Old\nfunction f() { return { a: Project.Variables.Old, b: 'Project.Variables.Old' }; }"), "// Project.Variables.Old\nfunction f() { return { a: Project.Variables.New, b: 'Project.Variables.Old' }; }");
        assert_eq!(of(JavaScript, "`a ${Project.Variables.Old + `}`} \\${Project.Variables.Old} ${f({a: '}'}, Project.Variables.Old)}`"), "`a ${Project.Variables.New + `}`} \\${Project.Variables.Old} ${f({a: '}'}, Project.Variables.New)}`");
        assert_eq!(of(JavaScript, "Project.Variables.$set(\"Old\", 1); Project.Variables.$set('VariableByName', 'Old', 1); Project.Variables.VariableByName(\"Old\")"), "Project.Variables.$set(\"New\", 1); Project.Variables.$set('VariableByName', 'New', 1); Project.Variables.VariableByName(\"New\")");
        assert_eq!(of(JScript, "function f() { return Project.Variables.Old /* { */ + \"`${Project.Variables.Old}`\"; }"), "function f() { return Project.Variables.New /* { */ + \"`${Project.Variables.Old}`\"; }");
        assert_eq!(of(CSharpScript, "{ Project[\"x\"]; Project.Variables.Old }"), "{ Project[\"x\"]; Project.Variables.New }");
        assert_eq!(of(VBScript, "' it's Project.Variables.Old\r\nx = \"{\" & project.variables.OLD ' }"), "' it's Project.Variables.Old\r\nx = \"{\" & project.variables.New ' }");
        assert_eq!(of(Python, "# it's {\nx = f\"{Project.Variables.Old:>5} {{Project.Variables.Old}}\" + \"{Project.Variables.Old}\"\n\"\"\"Project.Variables.Old\"\"\""), "# it's {\nx = f\"{Project.Variables.New:>5} {{Project.Variables.Old}}\" + \"{Project.Variables.Old}\"\n\"\"\"Project.Variables.Old\"\"\"");
        assert_eq!(variable_in_code(Some(VBScript), "Project.Variables.Step", "Step", "Pace").unwrap(), "Project.Variables.Pace");
        // A quote of a regular expression or of a comment, inside of a template, does not take what comes after.
        assert_eq!(of(JavaScript, "f = s => `x ${s.replace(/'/g, \"\") /* it's */}`;\nProject.Variables.Old; `${Project.Variables.Old"), "f = s => `x ${s.replace(/'/g, \"\") /* it's */}`;\nProject.Variables.New; `${Project.Variables.Old");
        assert_eq!(of(JavaScript, "[...Project.Variables.Old, x.Project.Variables.Old, Project.Variables[\"Old\"], Project.Variables.VariableByName(`Old`)]"), "[...Project.Variables.New, x.Project.Variables.Old, Project.Variables[\"New\"], Project.Variables.VariableByName(`New`)]");
        // As TestComplete writes it.
        assert_eq!(of(CSharpScript, "{ Project[\"Variables\"][\"Old\"]; Project[\"Variables\"][\"VariableByName\"](\"Old\"); a[\"Old\"] }"), "{ Project[\"Variables\"][\"New\"]; Project[\"Variables\"][\"VariableByName\"](\"New\"); a[\"Old\"] }");
        assert_eq!(in_script(Some(CppScript), "{ KeywordTests[\"Old\"][\"Run\"](); }", ListKind::Keywords, "Old", "New", false).unwrap(), "{ KeywordTests[\"New\"][\"Run\"](); }");
        // In Python the bar does not hide the code, its quotes can be the same ones inside, and after `:` they are letters.
        for (before, after) in [
            (r#"rf"C:\{Project.Variables.Old}""#, r#"rf"C:\{Project.Variables.New}""#),
            (r#"f"{f("a", Project.Variables.Old)}" + "x""#, r#"f"{f("a", Project.Variables.New)}" + "x""#),
            (r#"f"{x:'>5} {y!r:{Project.Variables.Old}}"; Project.Variables.Old"#, r#"f"{x:'>5} {y!r:{Project.Variables.New}}"; Project.Variables.New"#),
            ("f\"\"\"\n{Project.Variables.Old}\n\"\"\"\nx = f\"{\" + Project.Variables.Old", "f\"\"\"\n{Project.Variables.New}\n\"\"\"\nx = f\"{\" + Project.Variables.New"),
        ] {
            assert_eq!(of(Python, before), after);
        }
        let (used, made) = variables_of(false, Some(VBScript), "Project.Variables.AddVariable \"A\", \"String\"\nProject.Variables.RemoveVariable \"B\"\nx = Project.Variables.A");
        assert_eq!((used.iter().map(|u| u.1.as_str()).collect::<Vec<_>>(), made), (vec!["B", "A"], vec!["A".to_string()]));
        assert_eq!(in_code(Some(JavaScript), "(() => { KeywordTests.Old.Run(); })()", ListKind::Keywords, "Old", "New").unwrap(), "(() => { KeywordTests.New.Run(); })()");
        assert_eq!(in_script(Some(Python), "x = {1: Tables.Old.Check()}", ListKind::Tables, "Old", "New", false).unwrap(), "x = {1: Tables.New.Check()}");
        let (used, made) = variables_of(false, Some(JavaScript), "function f() { Project.Variables.AddVariable('A', 'String'); Project.Variables.$set('B', 1); Project.Variables.VariableExists('C'); }");
        assert_eq!((used.iter().map(|u| u.1.as_str()).collect::<Vec<_>>(), made), (vec!["B"], vec!["A".to_string()]));
    }

    #[test]
    fn an_object_of_the_map_is_named_in_several_ways() {
        use Language::*;
        let of = |l: Option<Language>, c: &str| alias_in_code(l, c, "Aliases.App.Form", "Main");
        assert_eq!(of(None, "Aliases.app.FORM.Save.Click; Aliases.App.Forms.Form; x.Aliases.App.Form; // Aliases.App.Form").unwrap(), "Aliases.app.Main.Save.Click; Aliases.App.Forms.Form; x.Aliases.App.Form; // Aliases.App.Form");
        assert_eq!(of(None, "if Aliases.App.WaitAliasChild('Form', 0).Exists then Log.Message('Form')").unwrap(), "if Aliases.App.WaitAliasChild('Main', 0).Exists then Log.Message('Form')");
        assert_eq!(of(Some(CSharpScript), "Aliases[\"App\"][\"Form\"][\"Click\"]();").unwrap(), "Aliases[\"App\"][\"Main\"][\"Click\"]();");
        assert_eq!(alias_in_code(None, "Aliases.App.WaitAliasChild('Form', f(1)).Save.Click", "Aliases.App.Form.Save", "Keep").unwrap(), "Aliases.App.WaitAliasChild('Form', f(1)).Keep.Click");
        assert_eq!(aliases_in(Some(JavaScript), "f(Aliases.App.WaitAliasChild(name).x, `${Aliases.App.Form.Save}`)"), ["aliases.app", "aliases.app.form.save"]);
        let maybe = |c: &str| maybe_in_code(Some(JavaScript), c, "Aliases.App.Form.Save");
        assert_eq!(maybe("form.Save.Click();\nAliases.App.Form.Save.Click(); Project.Variables.Save; TestedApps.Save.Run();\nProject.Variables.form.Save.Click();\nKeywordTests.T.Variables.form.Save"), [1, 3, 4]);
    }

    #[test]
    fn a_unit_changes_where_it_is_asked_for() {
        use Language::*;
        let of = |l: Language, c: &str| in_script(Some(l), c, ListKind::Scripts, "Old", "New", false);
        for (l, before, after) in [
            (JavaScript, "\u{feff}//USEUNIT Old\r\n//USEUNIT Older\r\nfunction f() { Old.Go(a.Old.b, \"Old.x\"); }", "\u{feff}//USEUNIT New\r\n//USEUNIT Older\r\nfunction f() { New.Go(a.Old.b, \"Old.x\"); }"),
            (JavaScript, "const Old = require(\"Old\"), { a } = require('Old');\nOld.Go();", "const Old = require(\"New\"), { a } = require('New');\nOld.Go();"),
            (VBScript, "'USEUNIT Old\r\nSub f\r\n  OLD.Go\r\nEnd Sub", "'USEUNIT New\r\nSub f\r\n  New.Go\r\nEnd Sub"),
            (Python, "import os, Old\nfrom Old import x\nOld.go({1: Old.y})", "import os, New\nfrom New import x\nNew.go({1: New.y})"),
            (Python, "import Old as o\nOld.go()", "import New as o\nOld.go()"),
        ] {
            assert_eq!(of(l, before).as_deref(), Some(after), "{l:?}");
            assert!(!hidden(l, before, "Old"), "{before}");
        }
        // Without asking for it, that name is of something else. The code of a step does not ask.
        assert_eq!(of(JavaScript, "function f() { Old.Go(); } // USEUNIT Old"), None);
        assert_eq!(in_code(Some(JavaScript), "Old.Go()", ListKind::Scripts, "Old", "New").unwrap(), "New.Go()");
        assert_eq!(in_script(Some(JScript), "function f() { Old.g(); }", ListKind::Scripts, "Old", "New", true).unwrap(), "function f() { New.g(); }");
        // It is called as it was asked for.
        assert_eq!(of(JavaScript, "//USEUNIT old\nfunction f() { old.Go(); Old.Go(); }").unwrap(), "//USEUNIT New\nfunction f() { New.Go(); Old.Go(); }");
        assert_eq!(in_script(Some(JavaScript), "function Old() {}\nOld.prototype.go = 1;", ListKind::Scripts, "Old", "New", true), None);
        for (l, code) in [
            (JavaScript, "function f(Old) { Old.Go(); }"), (JavaScript, "const f = (a, Old) => Old.Go();"), (JavaScript, "const { Old } = x; Old.Go();"), (JavaScript, "for (Old of x) Old.Go();"),
            (JavaScript, "let a = f(1, 2), Old = 2; Old.Go();"), (JavaScript, "try { } catch (Old) { Old.Go(); }"), (VBScript, "Dim a, Old\nOld.Go"), (VBScript, "Set Old = x\nOld.Go"), (VBScript, "Function f(a, Old)\nEnd Function"),
        ] {
            let mark = if l == VBScript { "'" } else { "//" };
            assert!(hidden(l, &format!("{mark}USEUNIT Old\n{code}"), "Old"), "{code}");
        }
        for (l, code) in [(JavaScript, "var o = { Old: 1 }; f(Old, 1); if (Old == 1) { Old.Go({Old: 1}); }"), (VBScript, "If Old = True Then f Old, 1"), (VBScript, "Sub g\nEnd Sub\nOld.Go"), (JScript, "g(a, Old);")] {
            let mark = if l == VBScript { "'" } else { "//" };
            assert!(!hidden(l, &format!("{mark}USEUNIT Old\n{code}"), "Old"), "{code}");
        }
        assert_eq!(in_code(Some(JavaScript), "Old.Go({Old: 1})", ListKind::Scripts, "Old", "New").unwrap(), "New.Go({Old: 1})");
        assert!(!hidden(Python, "import Old\nf(Old=1)\nOld.go()", "Old") && hidden(Python, "import Old\ndef f(a, Old=1): pass", "Old") && hidden(Python, "import Old\nOld = 1", "Old"));
    }
}
