//! `HISUtils.RegExpr`: the regular expressions of TestComplete, that are those of a library of Delphi, over the ones of here. Those that point back to a part of what
//! they have found, `\1`, are looked for in `backtrack`.

use crate::host::{arg, text};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::{Cell, RefCell};

const WORD: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_";

pub struct RegExpr {
    expression: RefCell<String>,
    /// Those that are on, of `gsrimx`.
    modifiers: RefCell<String>,
    word: RefCell<String>,
    space: RefCell<String>,
    lines: RefCell<String>,
    pair: RefCell<String>,
    input: RefCell<String>,
    /// Where each part of the last match is, in bytes. Nothing when there is none.
    found: RefCell<Option<Vec<Option<(usize, usize)>>>>,
    /// Something has been looked for, and it was there.
    begun: Cell<bool>,
    error: Cell<i64>,
}

/// One that is ready to look for.
enum Compiled {
    Plain(regex::Regex),
    Back(crate::backtrack::Expression),
}

impl Compiled {
    /// Where each part of the first one from a place is, in bytes.
    fn at(&self, text: &str, from: usize) -> Res<Option<Vec<Option<(usize, usize)>>>> {
        Ok(match self {
            Compiled::Plain(r) => r.captures_at(text, from).map(|c| (0..c.len()).map(|i| c.get(i).map(|m| (m.start(), m.end()))).collect()),
            Compiled::Back(e) => e.find(text, from).map_err(|e| Flow::Error(format!("TRegExpr(exec): {e}")))?,
        })
    }
}

impl RegExpr {
    pub fn new() -> RegExpr {
        RegExpr {
            expression: Default::default(), modifiers: RefCell::new("gsr".into()), word: RefCell::new(WORD.into()), space: RefCell::new(" \t\n\r\u{c}".into()), lines: RefCell::new("\n\r\u{b}\u{c}\u{2028}\u{2029}\u{85}".into()), pair: RefCell::new("\r\n".into()),
            input: Default::default(), found: Default::default(), begun: Cell::new(false), error: Cell::new(0),
        }
    }

    /// The expression as the ones of here are written: `\w` and `\s` are what the script says that they are.
    fn compiled(&self) -> Res<Compiled> {
        let given = self.expression.borrow();
        if given.is_empty() {
            return fail("TRegExpr(exec): Not Assigned Expression Property");
        }
        let class = |t: &str| t.chars().map(|c| regex::escape(&c.to_string()).replace('-', "\\-").replace('^', "\\^")).collect::<String>();
        let (word, space) = (if *self.word.borrow() == WORD { "0-9a-zA-Z_".to_string() } else { class(&self.word.borrow()) }, class(&self.space.borrow()));
        let (mut out, mut inside, mut all) = (String::new(), false, given.chars());
        while let Some(c) = all.next() {
            match c {
                '\\' => match all.next() {
                    Some(k @ ('w' | 's')) => {
                        let own = if k == 'w' { &word } else { &space };
                        out += &if inside { own.clone() } else { format!("[{own}]") };
                    }
                    Some(k @ ('W' | 'S')) if !inside => out += &format!("[^{}]", if k == 'W' { &word } else { &space }),
                    Some(k) => out.extend(['\\', k]),
                    None => out.push('\\'),
                },
                '[' if !inside => {
                    inside = true;
                    out.push(c);
                }
                '[' => out += "\\[",
                // Any letter, but for those that end a line.
                '.' if !inside && !self.modifiers.borrow().contains('s') => out += &format!("[^{}]", class(&self.lines.borrow())),
                ']' => {
                    inside = false;
                    out.push(c);
                }
                c => out.push(c),
            }
        }
        let on = |m: char| self.modifiers.borrow().contains(m);
        if crate::backtrack::points_back(&out) {
            return crate::backtrack::Expression::new(&out, &on).map(Compiled::Back).ok_or_else(|| Flow::Error(format!("TRegExpr(comp): the expression '{given}' is not understood")));
        }
        regex::RegexBuilder::new(&out).case_insensitive(on('i')).multi_line(on('m')).crlf(on('m')).ignore_whitespace(on('x')).dot_matches_new_line(on('s')).swap_greed(!on('g')).build().map(Compiled::Plain).map_err(|_| {
            let (code, what) = if inside { (0, "TRegExpr(comp): Unmatched []".to_string()) } else if given.matches('(').count() != given.matches(')').count() { (103, "TRegExpr(comp): ParseReg Unmatched ()".into()) } else { (0, format!("TRegExpr(comp): the expression '{given}' is not understood")) };
            self.error.set(code);
            Flow::Error(format!("{what} (pos {})", given.chars().count()))
        })
    }

    /// Looks from a place, in bytes.
    fn look(&self, from: usize) -> Res<Value> {
        self.found.take();
        self.begun.set(false);
        let r = self.compiled()?;
        let input = self.input.borrow();
        let found = if from > input.len() { None } else { r.at(&input, from)? };
        self.begun.set(found.is_some());
        self.found.replace(found);
        Ok(Value::Bool(self.begun.get()))
    }

    fn part(&self, n: i64) -> Option<(usize, usize)> {
        self.found.borrow().as_ref()?.get(usize::try_from(n).ok()?).copied().flatten()
    }

    fn piece(&self, n: i64) -> String {
        self.part(n).map_or(String::new(), |(a, b)| self.input.borrow()[a..b].to_string())
    }

    /// `$1`, `${1}` and `$&` are what has been found; `\` leaves the next one as it is.
    fn filled(&self, template: &str) -> String {
        let (mut out, mut rest) = (String::new(), template);
        while let Some(c) = rest.chars().next() {
            rest = &rest[c.len_utf8()..];
            if c == '\\' {
                if let Some(next) = rest.chars().next() {
                    out.push(match next { 'n' => '\n', 'r' => '\r', 't' => '\t', c => c });
                    rest = &rest[next.len_utf8()..];
                }
                continue;
            }
            let bare = rest.strip_prefix('{').and_then(|r| r.split_once('}'));
            let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            match (c, bare) {
                ('$', _) if rest.starts_with('&') => (out, rest) = (out + &self.piece(0), &rest[1..]),
                ('$', Some((n, after))) if n.parse::<i64>().is_ok() => (out, rest) = (out + &self.piece(n.parse().unwrap_or(-1)), after),
                ('$', _) if digits > 0 => (out, rest) = (out + &self.piece(rest[..digits].parse().unwrap_or(-1)), &rest[digits..]),
                _ => out.push(c),
            }
        }
        out
    }

    /// Places are said in letters, from 1.
    fn letters(&self, to: usize) -> i64 {
        self.input.borrow()[..to].encode_utf16().count() as i64
    }
}

impl Object for RegExpr {
    fn describe(&self) -> String {
        "RegExpr".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        let new = value.text();
        match name.to_ascii_lowercase().as_str() {
            "expression" => *self.expression.borrow_mut() = new,
            "inputstring" => {
                *self.input.borrow_mut() = new;
                self.found.take();
                self.begun.set(false);
            }
            "wordchars" => *self.word.borrow_mut() = new,
            "spacechars" => *self.space.borrow_mut() = new,
            "lineseparators" => *self.lines.borrow_mut() = new,
            "linepairedseparator" => *self.pair.borrow_mut() = new,
            // `i-s`: those after the hyphen are taken away.
            "modifierstr" => {
                let (mut now, mut on) = (self.modifiers.borrow().clone(), true);
                for c in new.chars() {
                    match c {
                        '-' => on = false,
                        'g' | 's' | 'r' | 'i' | 'm' | 'x' => {
                            now.retain(|x| x != c);
                            if on {
                                now.push(c);
                            }
                        }
                        _ => return fail("Unknown error"),
                    }
                }
                *self.modifiers.borrow_mut() = now;
            }
            _ => return fail(format!("RegExpr.{name} cannot be assigned")),
        }
        Ok(())
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let n = || arg(a, 0).to_int();
        Ok(match name.to_ascii_lowercase().as_str() {
            "expression" => Value::str(self.expression.borrow().clone()),
            "inputstring" => Value::str(self.input.borrow().clone()),
            "wordchars" => Value::str(self.word.borrow().clone()),
            "spacechars" => Value::str(self.space.borrow().clone()),
            "lineseparators" => Value::str(self.lines.borrow().clone()),
            "linepairedseparator" => Value::str(self.pair.borrow().clone()),
            "modifierstr" => {
                let now = self.modifiers.borrow();
                let (on, off): (Vec<char>, Vec<char>) = "gsrimx".chars().partition(|c| now.contains(*c));
                Value::str(format!("{}{}{}", on.iter().collect::<String>(), if off.is_empty() { "" } else { "-" }, off.iter().collect::<String>()))
            }
            "compile" => {
                self.compiled()?;
                Value::Empty
            }
            "exec" => {
                *self.input.borrow_mut() = text(a, 0);
                self.look(0)?
            }
            "execpos" => {
                let at = a.first().map_or(Ok(1), Value::to_int)?.max(1) as usize - 1;
                let input = self.input.borrow().clone();
                let mut units = 0;
                let byte = input.char_indices().find(|(_, c)| {
                    let here = units >= at;
                    units += c.len_utf16();
                    here
                }).map_or(if at <= units { input.len() } else { input.len() + 1 }, |(i, _)| i);
                self.look(byte)?
            }
            "execnext" => {
                if !self.begun.get() {
                    return fail("TRegExpr(exec): ExecNext Without Exec[Pos]");
                }
                let (from, to) = self.part(0).unwrap_or_default();
                // After nothing, the next letter: it would find the same for ever.
                let next = if from == to { to + self.input.borrow()[to..].chars().next().map_or(1, char::len_utf8) } else { to };
                self.look(next)?
            }
            "match" => Value::str(self.piece(n()?)),
            "matchpos" => Value::Int(self.part(n()?).map_or(-1, |p| self.letters(p.0) + 1)),
            "matchlen" => Value::Int(self.part(n()?).map_or(-1, |p| self.letters(p.1) - self.letters(p.0))),
            "subexprmatchcount" => Value::Int(self.found.borrow().as_ref().map_or(-1, |f| f.iter().rposition(Option::is_some).unwrap_or(0) as i64)),
            "substitute" => Value::str(self.filled(&text(a, 0))),
            "replace" => {
                let (r, given, new) = (self.compiled()?, text(a, 0), text(a, 1));
                let (mut out, mut kept, mut from) = (String::new(), 0, 0);
                while from <= given.len() && let Some((start, end)) = r.at(&given, from)?.and_then(|p| p[0]) {
                    out += &given[kept..start];
                    out += &new;
                    kept = end;
                    // After nothing, the next letter: it would find the same for ever.
                    from = if start == end { end + given[end..].chars().next().map_or(1, char::len_utf8) } else { end };
                }
                Value::str(out + &given[kept..])
            }
            // It is forgotten when it is said.
            "lasterror" => Value::Int(self.error.take()),
            "compilererrorpos" => Value::Int(0),
            "errormsg" => Value::str(match n()? { 0 | 103 => "No errors", 104 => "TRegExpr(comp): ParseReg Unmatched ()", _ => "Unknown error" }),
            _ => return fail(format!("RegExpr has no '{name}'")),
        })
    }
}
