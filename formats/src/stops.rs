//! Scripts of other languages as a run with pauses needs them: with a call before each statement, in the same lines. The engines do not say by
//! themselves where they are. And the names that can be seen at a line.

use crate::languages::{Language, bare, is_name, texts};
use crate::script::Piece;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Word,
    Number,
    Text,
    Symbol,
}

struct Token<'a> {
    at: usize,
    line: u32,
    kind: Kind,
    text: &'a str,
}

/// Those of JavaScript, without its comments.
fn tokens(language: Language, text: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut line = 1;
    let mut code = |from: usize, to: usize, line: &mut u32| {
        let mut at = from;
        while let Some(c) = text[at..to].chars().next() {
            let rest = &text[at..to];
            let word = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
            let long = if word > 0 { word } else if ["=>", "++", "--"].iter().any(|s| rest.starts_with(s)) { 2 } else { c.len_utf8() };
            if c == '\n' {
                *line += 1;
            } else if !c.is_whitespace() && c != '\u{feff}' {
                let kind = if word == 0 { Kind::Symbol } else if c.is_ascii_digit() { Kind::Number } else { Kind::Word };
                out.push(Token { at, line: *line, kind, text: &text[at..at + long] });
            }
            at += long;
        }
        out.len()
    };
    let mut strings = Vec::new();
    let mut at = 0;
    for (r, kind) in texts(language, text) {
        let place = code(at, r.start, &mut line);
        if kind == Piece::Text {
            strings.push((place, Token { at: r.start, line, kind: Kind::Text, text: &text[r.clone()] }));
        }
        line += text[r.clone()].matches('\n').count() as u32;
        at = r.end;
    }
    code(at, text.len(), &mut line);
    for (place, t) in strings.into_iter().rev() {
        out.insert(place, t);
    }
    out
}

/// What there is before a token.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Before {
    /// A statement begins.
    Start,
    /// The only statement of an `if` or of a loop without braces: nothing can go before it.
    Only,
    /// The end of a value: another statement can begin in the next line.
    Value,
    /// The end of what goes between brackets, that may be the header of a function.
    Closed,
    /// The value goes on.
    Open,
    /// What a brace comes after: `try`, `catch (e)`, `=>`.
    Braces(Brace),
    /// `do { }`: its `while` is not a statement.
    Do,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Brace {
    Block,
    Do,
    Switch,
    Class { apart: bool },
    /// Whether it is a statement by itself, and not a value.
    Function { apart: bool },
    Object,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Inside {
    Brace(Brace),
    /// Between brackets, and what comes after them.
    Round(Before),
    Square,
}

/// The places of the text where a statement begins, with their line and whether they are inside a function: at most one in each line.
fn statements(all: &[Token]) -> Vec<(usize, u32, bool)> {
    let mut out: Vec<(usize, u32, bool)> = Vec::new();
    let mut inside: Vec<Inside> = Vec::new();
    let mut before = Before::Start;
    // What the next brackets are for; the next brace, after a header; and a `case` that waits for its colon.
    let (mut header, mut brace, mut case, mut asks) = (None, None, false, 0);
    for (i, t) in all.iter().enumerate() {
        let next = all.get(i + 1).map_or("", |n| n.text);
        let previous = i.checked_sub(1).map(|p| &all[p]);
        let first = previous.is_none_or(|p| p.line < t.line);
        let body = !matches!(inside.last(), Some(Inside::Round(_) | Inside::Square | Inside::Brace(Brace::Object | Brace::Class { .. })));
        let after_dot = previous.is_some_and(|p| p.text == ".");
        // Without a semicolon, what cannot go on with the value begins another one.
        let begins = body && match before {
            Before::Start => true,
            Before::Value | Before::Closed | Before::Do => first && t.kind == Kind::Word && !["in", "instanceof", "of"].contains(&t.text) && !(before == Before::Do && t.text == "while"),
            _ => false,
        };
        let alone = ["else", "catch", "finally", "case", "default", "function", "class", "export", "import"].contains(&t.text) || t.text == "async" && next == "function"
            || matches!(t.text, "{" | "}" | ";") || t.kind == Kind::Text || t.kind == Kind::Word && next == ":";
        if begins && !alone && out.last().is_none_or(|l| l.1 < t.line) {
            out.push((t.at, t.line, inside.iter().any(|x| matches!(x, Inside::Brace(Brace::Function { .. })))));
        }
        let was = before;
        before = match t.text {
            _ if t.kind == Kind::Text || t.kind == Kind::Number || t.kind == Kind::Word && after_dot => Before::Value,
            "else" => Before::Only,
            "do" => Before::Braces(Brace::Do),
            "try" | "finally" => Before::Braces(Brace::Block),
            "if" | "for" | "while" | "with" if !matches!(inside.last(), Some(Inside::Brace(Brace::Object | Brace::Class { .. }))) => {
                header = Some(if was == Before::Do && t.text == "while" { Before::Value } else { Before::Only });
                Before::Open
            }
            "switch" => {
                header = Some(Before::Braces(Brace::Switch));
                Before::Open
            }
            "catch" => {
                header = Some(Before::Braces(Brace::Block));
                Before::Braces(Brace::Block)
            }
            "function" => {
                brace = Some(Brace::Function { apart: begins || previous.is_some_and(|p| p.text == "async" && begins) || was == Before::Start });
                Before::Open
            }
            "class" => {
                brace = Some(Brace::Class { apart: begins });
                Before::Open
            }
            // The one of `async function` is still to come.
            "async" if next == "function" => was,
            "case" | "default" if inside.last() == Some(&Inside::Brace(Brace::Switch)) => {
                (case, asks) = (true, 0);
                Before::Open
            }
            "return" | "throw" | "typeof" | "new" | "delete" | "void" | "in" | "of" | "instanceof" | "yield" | "await" | "extends" | "var" | "let" | "const" => Before::Open,
            _ if t.kind == Kind::Word => Before::Value,
            "(" => {
                inside.push(Inside::Round(header.take().unwrap_or(Before::Closed)));
                Before::Open
            }
            "[" => {
                inside.push(Inside::Square);
                Before::Open
            }
            ")" | "]" => match inside.pop() {
                Some(Inside::Round(then)) => then,
                _ => Before::Value,
            },
            "=>" if next == "{" => Before::Braces(Brace::Function { apart: false }),
            "{" => {
                let of = match (was, brace) {
                    (Before::Braces(b), _) => b,
                    (Before::Closed | Before::Value, Some(b)) => { brace = None; b }
                    (Before::Closed, None) => Brace::Function { apart: false },
                    (Before::Start | Before::Only, _) => Brace::Block,
                    (Before::Open, Some(b @ Brace::Class { .. })) => { brace = None; b }
                    _ => Brace::Object,
                };
                inside.push(Inside::Brace(of));
                if matches!(of, Brace::Object | Brace::Class { .. }) { Before::Open } else { Before::Start }
            }
            "}" => match inside.pop() {
                Some(Inside::Brace(Brace::Block | Brace::Switch | Brace::Class { apart: true } | Brace::Function { apart: true })) => Before::Start,
                Some(Inside::Brace(Brace::Do)) => Before::Do,
                _ => Before::Value,
            },
            ";" if matches!(inside.last(), Some(Inside::Round(_))) => Before::Open,
            ";" => Before::Start,
            "?" => {
                asks += 1;
                Before::Open
            }
            ":" if case && asks == 0 && inside.last() == Some(&Inside::Brace(Brace::Switch)) => {
                case = false;
                Before::Start
            }
            // A label.
            ":" if was == Before::Value && previous.is_some_and(|p| p.kind == Kind::Word) && body && asks == 0 => Before::Start,
            ":" => {
                asks = (asks - 1).max(0);
                Before::Open
            }
            "++" | "--" if matches!(was, Before::Value | Before::Closed) && !first => Before::Value,
            _ => Before::Open,
        };
    }
    out
}

/// A line of VBScript with those that it goes on in: where it begins, its number and its code without texts.
fn lines(code: &str) -> Vec<(usize, u32, String)> {
    let mut out: Vec<(usize, u32, String)> = Vec::new();
    let (mut at, mut goes_on) = (0, false);
    for (l, n) in code.split_inclusive('\n').zip(1..) {
        let plain = l.trim_end();
        match out.last_mut().filter(|_| goes_on) {
            Some(last) => last.2 += &format!(" {plain}"),
            None => out.push((at, n, plain.into())),
        }
        goes_on = plain == "_" || plain.ends_with(" _") || plain.ends_with("\t_");
        at += l.len();
    }
    out
}

fn words(line: &str) -> Vec<String> {
    line.split(|c| !is_name(c)).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// The name of the procedure that a line begins, and whether it ends one.
fn procedure(line: &str) -> (Option<String>, bool) {
    let w = words(line);
    let ends = w.len() > 1 && w[0] == "end" && ["sub", "function", "property"].contains(&w[1].as_str());
    let from = w.iter().position(|x| !["public", "private", "default"].contains(&x.as_str())).unwrap_or(0);
    let name = match w.get(from).map(String::as_str) {
        Some("sub" | "function") => w.get(from + 1),
        Some("property") => w.get(from + 2),
        _ => None,
    };
    // As it is written.
    (name.and_then(|n| line.split(|c| !is_name(c)).find(|x| x.to_lowercase() == *n).map(String::from)), ends)
}

/// The code with a call to `$at(unit, line, …)` before each statement, at most one in each line, that does not change.
///
/// In JavaScript and JScript the call also has how to calculate something there and, in JScript, the function that it is in. VBScript cannot give that: while the call
/// says so, the code that `$code` gives is executed there; and it tells which procedures it goes into and out of, with `$in` and `$out`.
pub fn marked(language: Language, unit: &str, text: &str) -> String {
    if language != Language::VBScript {
        let mut out = String::with_capacity(text.len() * 2);
        let mut from = 0;
        for (at, line, function) in statements(&tokens(language, text)) {
            out += &text[from..at];
            out += &match (language, function) {
                (Language::JavaScript, _) => format!("$at('{unit}',{line},$c=>eval($c));"),
                (_, true) => format!("$at('{unit}',{line},function($c){{return eval($c)}},arguments.callee);"),
                (_, false) => format!("$at('{unit}',{line},function($c){{return eval($c)}});"),
            };
            from = at;
        }
        return out + &text[from..];
    }
    with_marks(text, |line, _| format!("Do While [$at](\"{unit}\",{line}): Execute [$code]: Loop: "), |n| format!("[$in] \"{n}\": "), "[$out]: ")
}

/// A script of VBScript that knows by itself where it is, without stopping: it leaves the line in `$l`, a variable of its own, before each statement that may call something, and
/// only asks for something when it goes into a procedure, with `$in`, that also has the line of who called it, and out of it, with `$out`, that gives it back. `calls` says which
/// names are of routines. With it, its procedures: the lines where each one begins and ends, and its name.
pub fn traced(text: &str, calls: impl Fn(&str) -> bool) -> (String, Vec<(u32, u32, String)>) {
    let at = |line: u32, plain: &str| {
        let w = words(plain);
        // `a = b + 1`
        let assigned = plain.trim_start().split_once('=').is_some_and(|(to, _)| words(to).len() == 1 && to.trim().chars().all(is_name));
        if assigned && !plain.contains(['.', '(', ':']) && !w.iter().any(|w| calls(w)) { String::new() } else { format!("[$l]={line}: ") }
    };
    let mut procedures: Vec<(u32, u32, String)> = Vec::new();
    for (_, line, plain) in lines(&bare(Language::VBScript, text)) {
        match procedure(&plain) {
            (Some(name), _) => procedures.push((line, u32::MAX, name)),
            (None, true) => procedures.iter_mut().filter(|p| p.1 == u32::MAX).for_each(|p| p.1 = line),
            _ => {}
        }
    }
    (with_marks(text, at, |n| format!("[$in] \"{n}\",[$l]: "), "[$l]=[$out]: "), procedures)
}

/// The code of VBScript with something before its statements, by their line and their code, after each procedure begins and before it ends.
fn with_marks(text: &str, at_line: impl Fn(u32, &str) -> String, enter: impl Fn(&str) -> String, leave: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    let mut from = 0;
    let code = bare(Language::VBScript, text);
    let mut enters: Option<String> = None;
    for (at, line, plain) in lines(&code) {
        let w = words(&plain);
        let Some(first) = w.first() else { continue };
        let start = at + plain.len() - plain.trim_start().len();
        out += &text[from..start];
        from = start;
        let (name, ends) = procedure(&plain);
        if name.is_some() {
            // One in a single line has no place for this.
            enters = name.filter(|_| !plain.contains(':'));
            continue;
        }
        if let Some(n) = enters.take() {
            out += &enter(&n);
        }
        if ends {
            if !plain.contains(':') {
                out += leave;
            }
            continue;
        }
        let second = w.get(1).map_or("", String::as_str);
        let silent = ["else", "elseif", "case", "next", "loop", "wend", "option", "class", "dim", "const", "public", "private", "rem", "end"].contains(&first.as_str());
        if !silent {
            out += &at_line(line, &plain);
        }
        if first == "exit" && ["sub", "function", "property"].contains(&second) {
            out += leave;
        } else if first == "if" || first == "elseif" || first == "else" {
            // `If x Then Exit Sub`
            let low = plain.to_ascii_lowercase();
            let mut last = 0;
            while let Some(i) = low[last..].find("exit ").map(|i| i + last) {
                let next = words(&low[i + 5..]);
                if low[..i].ends_with([' ', '\t', ':']) && next.first().is_some_and(|n| ["sub", "function", "property"].contains(&n.as_str())) && !plain.contains(" _ ") {
                    out += &text[from..at + i];
                    out += leave;
                    from = at + i;
                }
                last = i + 5;
            }
        }
    }
    out + &text[from..]
}

/// The names of the variables of a declaration, from what comes after its `var`: `a = 1, {b, c: [d]} = x`. And how many pieces it takes.
fn declared(all: &[Token]) -> Vec<String> {
    let (mut out, mut depth, mut pattern, mut wants) = (Vec::new(), 0, 0, true);
    for (i, t) in all.iter().enumerate() {
        let next = all.get(i + 1).map_or("", |n| n.text);
        match t.text {
            "{" | "[" | "(" => {
                depth += 1;
                if wants && t.text != "(" && pattern == depth - 1 {
                    pattern = depth;
                }
            }
            "}" | "]" | ")" => {
                if depth == 0 {
                    break;
                }
                pattern = pattern.min(depth - 1);
                depth -= 1;
                wants = pattern == depth && pattern > 0;
            }
            "," if depth == pattern => wants = true,
            ":" if depth == pattern && pattern > 0 => wants = true,
            "=" if depth == pattern => wants = false,
            ";" if depth == 0 => break,
            "of" | "in" if depth == 0 => wants = false,
            _ if t.kind == Kind::Word && wants && depth == pattern => {
                if next != ":" {
                    out.push(t.text.to_string());
                    wants = false;
                }
            }
            // Without a semicolon.
            _ if depth == 0 && !wants && i > 0 && all[i - 1].line < t.line && t.kind == Kind::Word && (all[i - 1].kind != Kind::Symbol || [")", "]", "}"].contains(&all[i - 1].text)) => break,
            _ => {}
        }
    }
    out
}

fn add(all: &mut Vec<String>, name: &str, exact: bool) {
    if !all.iter().any(|n| if exact { n == name } else { n.eq_ignore_ascii_case(name) }) {
        all.push(name.into());
    }
}

/// The variables of a script that are not of any of its functions, for the other units.
pub fn own_names(language: Language, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    match language {
        Language::VBScript => {
            let mut deep = false;
            for (_, _, l) in lines(&bare(language, text)) {
                let w = words(&l);
                let class = w.first().is_some_and(|x| x == "class");
                let (name, ends) = procedure(&l);
                if name.is_some() || class {
                    deep = true;
                } else if ends || w.len() > 1 && w[0] == "end" && w[1] == "class" {
                    deep = false;
                } else if !deep {
                    basic(&l, &mut out, false);
                }
            }
        }
        Language::Python => {
            for l in bare(language, text).lines().filter(|l| l.starts_with(is_name)) {
                let end = l.find(|c| !is_name(c)).unwrap_or(l.len());
                let rest = l[end..].trim_start();
                if rest.starts_with(':') || rest.starts_with('=') && !rest.starts_with("==") {
                    add(&mut out, &l[..end], true);
                }
            }
        }
        _ => {
            let (all, mut depth) = (tokens(language, text), 0);
            for (i, t) in all.iter().enumerate() {
                match t.text {
                    "{" | "(" | "[" => depth += 1,
                    "}" | ")" | "]" => depth -= 1,
                    "var" | "let" | "const" if depth == 0 => declared(&all[i + 1..]).iter().for_each(|n| add(&mut out, n, true)),
                    "class" if depth == 0 => all.get(i + 1).filter(|n| n.kind == Kind::Word).iter().for_each(|n| add(&mut out, n.text, true)),
                    _ => {}
                }
            }
        }
    }
    out
}

/// Those that a line of VBScript declares or, with `also`, gives a value to.
fn basic(line: &str, out: &mut Vec<String>, also: bool) {
    let w = words(line);
    let as_written: Vec<&str> = line.split(|c| !is_name(c)).filter(|x| !x.is_empty()).collect();
    match w.first().map(String::as_str) {
        Some("dim" | "public" | "private" | "redim") => {
            let mut depth = 0;
            let rest = line.trim_start();
            let rest: String = rest[w[0].len()..].chars().filter(|c| { if *c == '(' { depth += 1 } let keep = depth == 0; if *c == ')' { depth -= 1 } keep }).collect();
            for n in rest.split(':').next().unwrap_or("").split(',') {
                if let Some(n) = n.split_whitespace().rfind(|x| !x.eq_ignore_ascii_case("preserve")) {
                    add(out, n, false);
                }
            }
        }
        Some("const") => as_written.get(1).iter().for_each(|n| add(out, n, false)),
        Some("set") if also => as_written.get(1).filter(|_| !line.contains('.')).iter().for_each(|n| add(out, n, false)),
        Some("for") if also => as_written.get(if w.get(1).is_some_and(|x| x == "each") { 2 } else { 1 }).iter().for_each(|n| add(out, n, false)),
        Some(first) if also && !["if", "while", "do", "loop", "until", "select", "case", "elseif", "call", "with"].contains(&first) => {
            if let Some((n, _)) = line.split_once('=').filter(|(n, _)| !n.trim().is_empty() && n.trim().chars().all(is_name)) {
                add(out, n.trim(), false);
            }
        }
        _ => {}
    }
}

/// The names that can be seen at a line, counted from 1: those of its routine or, out of them, those of the script.
pub fn names_at(language: Language, text: &str, line: u32) -> Vec<String> {
    let mut out = Vec::new();
    if language == Language::VBScript {
        let (mut own, mut found): (Option<Vec<String>>, bool) = (None, false);
        for (_, n, l) in lines(&bare(language, text)) {
            let (name, ends) = procedure(&l);
            if let Some(name) = name {
                let mut all = vec![];
                // The name of a function is its result.
                if words(&l).contains(&"function".to_string()) {
                    all.push(name);
                }
                if let Some((_, p)) = l.split_once('(') {
                    p.split([',', ')']).filter_map(|p| p.split(|c| !is_name(c)).rfind(|x| !x.is_empty())).for_each(|p| add(&mut all, p, false));
                }
                (own, found) = (Some(all), n == line);
            } else if let Some(all) = &mut own {
                basic(&l, all, true);
                found |= n == line;
                if ends {
                    if found {
                        return own.unwrap_or_default();
                    }
                    own = None;
                }
            }
        }
        return own_names(language, text);
    }
    // The function that has it, from the outside in: the variables of all of them are seen.
    let all = tokens(language, text);
    let mut open: Vec<(usize, bool)> = Vec::new();
    let mut found: Option<usize> = None;
    for (i, t) in all.iter().enumerate() {
        match t.text {
            "{" => {
                let top = !open.iter().any(|o| o.1);
                let header = all[..i].iter().rposition(|x| x.text == "function").filter(|f| open.is_empty() && all[*f..i].iter().all(|x| x.text != "{" && x.text != ";"));
                open.push((header.unwrap_or(i), top && header.is_some()));
            }
            "}" => {
                if let Some((from, true)) = open.pop() && all[from].line <= line && line <= t.line && found.is_none() {
                    found = Some(from);
                    let own = &all[from..i];
                    let params = own.iter().position(|x| x.text == "(").map_or(0, |p| p + 1);
                    declared(&own[params..]).iter().for_each(|n| add(&mut out, n, true));
                    for (j, x) in own.iter().enumerate() {
                        if ["var", "let", "const"].contains(&x.text) {
                            declared(&own[j + 1..]).iter().for_each(|n| add(&mut out, n, true));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if found.is_none() { own_names(language, text) } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The code with a mark where the calls go.
    fn js(text: &str) -> String {
        let out = marked(Language::JavaScript, "U", text);
        let mut lines: Vec<String> = out.split('\n').map(String::from).collect();
        for (i, l) in lines.iter_mut().enumerate() {
            *l = l.replace(&format!("$at('U',{},$c=>eval($c));", i + 1), "¶");
        }
        lines.join("\n")
    }

    #[test]
    fn where_javascript_stops() {
        for (code, marked) in [
            ("var a = 1;\nfunction f(x) {\n  a = 2;\n  return x;\n}", "¶var a = 1;\nfunction f(x) {\n  ¶a = 2;\n  ¶return x;\n}"),
            // Without semicolons, and values of several lines.
            ("a()\nb\n  .c()\nlet x = {\n  y: 1,\n  z() {\n    q()\n  }\n}\nd()", "¶a()\n¶b\n  .c()\n¶let x = {\n  y: 1,\n  z() {\n    ¶q()\n  }\n}\n¶d()"),
            // Nothing goes before the only statement of an `if`.
            ("if (a)\n  b();\nelse\n  c();\nd();", "¶if (a)\n  b();\nelse\n  c();\n¶d();"),
            ("if (a) {\n  b();\n} else {\n  c();\n}\nfor (var i = 0;\n i < 2; i++)\n  d();", "¶if (a) {\n  ¶b();\n} else {\n  ¶c();\n}\n¶for (var i = 0;\n i < 2; i++)\n  d();"),
            ("do {\n  a();\n} while (b)\nwhile (c) {\n  d();\n}", "¶do {\n  ¶a();\n} while (b)\n¶while (c) {\n  ¶d();\n}"),
            ("switch (a) {\n  case 1:\n    b();\n    break;\n  default:\n    c();\n}", "¶switch (a) {\n  case 1:\n    ¶b();\n    ¶break;\n  default:\n    ¶c();\n}"),
            ("try {\n  a();\n} catch (e) {\n  b();\n} finally {\n  c();\n}", "¶try {\n  ¶a();\n} catch (e) {\n  ¶b();\n} finally {\n  ¶c();\n}"),
            ("class A extends B {\n  constructor() {\n    super();\n  }\n  get x() {\n    return 1;\n  }\n}\na();", "class A extends B {\n  constructor() {\n    ¶super();\n  }\n  get x() {\n    ¶return 1;\n  }\n}\n¶a();"),
            ("[1].forEach(x => {\n  a(x);\n});\nconst f = async () => {\n  await b();\n};", "¶[1].forEach(x => {\n  ¶a(x);\n});\n¶const f = async () => {\n  ¶await b();\n};"),
            ("async function f() {\n  'use strict';\n  let r = a ? b : c;\n  out: for (;;) break out;\n}", "async function f() {\n  'use strict';\n  ¶let r = a ? b : c;\n  out: ¶for (;;) break out;\n}"),
            ("a(`x\n${b}\n`);\nc(function () {\n  d();\n}, 1);", "¶a(`x\n${b}\n`);\n¶c(function () {\n  ¶d();\n}, 1);"),
            ("function f() { a(); b(); }", "function f() { ¶a(); b(); }"),
            ("var a = 1,\n    b = 2;\nreturn {\n  a: a,\n  b: function () {\n    c();\n  }\n};", "¶var a = 1,\n    b = 2;\n¶return {\n  a: a,\n  b: function () {\n    ¶c();\n  }\n};"),
        ] {
            assert_eq!(js(code), marked);
        }
        assert_eq!(marked(Language::JScript, "U", "function f() {\n  a();\n}\nb();"), "function f() {\n  $at('U',2,function($c){return eval($c)},arguments.callee);a();\n}\n$at('U',4,function($c){return eval($c)});b();");
    }

    #[test]
    fn where_vbscript_stops() {
        let out = marked(Language::VBScript, "U", "Option Explicit\r\nDim a\r\na = 1 ' b\r\nSub One(x)\r\n\r\n  If x Then Exit Sub\r\n  a = x + _\r\n    2\r\n  If a Then\r\n    a = 3\r\n  Else\r\n    Exit Sub\r\n  End If\r\nEnd Sub\r\nFunction Two\r\nEnd Function\r\nSub Three : a = 1 : End Sub");
        let out = (1..20).fold(out, |o, n| o.replace(&format!("Do While [$at](\"U\",{n}): Execute [$code]: Loop: "), "¶")).replace("\r\n", "\n");
        assert_eq!(out, "Option Explicit\nDim a\n¶a = 1 ' b\nSub One(x)\n\n  [$in] \"One\": ¶If x Then [$out]: Exit Sub\n  ¶a = x + _\n    2\n  ¶If a Then\n    ¶a = 3\n  Else\n    ¶[$out]: Exit Sub\n  End If\n[$out]: End Sub\nFunction Two\n[$in] \"Two\": [$out]: End Function\nSub Three : a = 1 : End Sub");
    }

    #[test]
    fn vbscript_says_where_it_is() {
        let code = "Dim n\r\nn = 1\r\nSub One(x)\r\n  a = x + 1\r\n  a = Two\r\n  b(1) = 2\r\n  If x Then Exit Sub\r\n  Log.Message \"a\"\r\nEnd Sub\r\nFunction Two\r\nEnd Function";
        let (out, all) = traced(code, |w| w == "two");
        assert_eq!(out, "Dim n\r\nn = 1\r\nSub One(x)\r\n  [$in] \"One\",[$l]: a = x + 1\r\n  [$l]=5: a = Two\r\n  [$l]=6: b(1) = 2\r\n  [$l]=7: If x Then [$l]=[$out]: Exit Sub\r\n  [$l]=8: Log.Message \"a\"\r\n[$l]=[$out]: End Sub\r\nFunction Two\r\n[$in] \"Two\",[$l]: [$l]=[$out]: End Function");
        assert_eq!(all, [(3, 9, "One".into()), (10, 11, "Two".into())]);
    }

    /// What is put goes to the same place with letters of several bytes in the texts and in the comments before it.
    #[test]
    fn letters_of_several_bytes_move_nothing() {
        let code = |t: &str| format!("Sub One\n  a = \"{t}\" ' {t}\n  Say \"{t}\" & a : Two \"{t}\"\n  If a = \"{t}\" Then Exit Sub\nEnd Sub\n");
        let (plain, own) = (code("XX"), code("ñ€"));
        let same = |f: &dyn Fn(&str) -> String| assert_eq!(f(&own).replace("ñ€", "XX"), f(&plain));
        same(&|t| traced(t, |w| w == "two").0);
        same(&|t| marked(Language::VBScript, "U", t));
    }

    #[test]
    fn the_names_of_a_line() {
        let code = "var a = 1, b = [2, c],\n  d;\nconst { e, f: g = 1, h: [i] } = z;\nclass K {}\nfunction one(x, y = 2) {\n  let m = n\n  p = 1;\n  for (const q of r) { var s; }\n}\nfunction two() {}";
        assert_eq!(own_names(Language::JavaScript, code), ["a", "b", "d", "e", "g", "i", "K"]);
        assert_eq!(names_at(Language::JavaScript, code, 7), ["x", "y", "m", "q", "s"]);
        assert_eq!(names_at(Language::JavaScript, code, 2).len(), 7);
        let code = "Dim a, b(2), c\r\nConst d = 1\r\nFunction One(ByRef x, y)\r\n  Dim m\r\n  For Each n In y\r\n    o = n\r\n  Next\r\nEnd Function\r\nPublic e";
        assert_eq!(own_names(Language::VBScript, code), ["a", "b", "c", "d", "e"]);
        assert_eq!(names_at(Language::VBScript, code, 5), ["One", "x", "y", "m", "n", "o"]);
        assert_eq!(names_at(Language::VBScript, code, 1).len(), 5);
        assert_eq!(own_names(Language::Python, "import x\na = 1\nb: int = 2\nif a == 2:\n    c = 3\ndef f(): pass\nd == 3\n"), ["a", "b"]);
    }
}
