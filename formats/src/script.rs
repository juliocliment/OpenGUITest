//! DelphiScript as the editor sees it: coloured pieces, routines, and names that do not exist.

use crate::syntax::{self, Expr, Routine, Stmt, Unit};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    Keyword,
    Name,
    Text,
    Number,
    Comment,
    Symbol,
}

pub(crate) const KEYWORDS: [&str; 37] = [
    "and", "array", "begin", "case", "const", "div", "do", "downto", "else", "end", "except", "finally", "for", "function", "if", "in", "mod",
    "not", "of", "or", "procedure", "raise", "repeat", "shl", "shr", "then", "to", "try", "until", "uses", "var", "while", "with", "xor",
    "break", "continue", "exit",
];

/// Splits a script, whatever its errors. Spaces are left out.
pub fn pieces(text: &str) -> Vec<(Range<usize>, Piece)> {
    let b = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let start = i;
        let until = |from: usize, mark: &str| text[from..].find(mark).map_or(text.len(), |n| from + n + mark.len());
        let piece = match b[i] {
            c if c.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = text[i..].find(['\r', '\n']).map_or(text.len(), |n| i + n);
                Piece::Comment
            }
            b'{' => {
                i = until(i, "}");
                Piece::Comment
            }
            b'(' if b.get(i + 1) == Some(&b'*') => {
                i = until(i + 2, "*)");
                Piece::Comment
            }
            q @ (b'\'' | b'"') => {
                // To the end of the line when it is not closed.
                i += 1;
                while i < b.len() && b[i] != q && b[i] != b'\n' && b[i] != b'\r' {
                    i += 1;
                }
                i += usize::from(b.get(i) == Some(&q));
                Piece::Text
            }
            b'#' | b'$' | b'0'..=b'9' => {
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
                    i += 1;
                }
                if b[start] == b'#' { Piece::Text } else { Piece::Number }
            }
            c if c.is_ascii_alphabetic() || c == b'_' || c >= 0x80 => {
                i = text[i..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(text.len(), |n| i + n);
                if i == start {
                    // Something like «€», which is not part of a name.
                    i += text[i..].chars().next().map_or(1, char::len_utf8);
                    Piece::Symbol
                } else if KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(&text[start..i])) {
                    Piece::Keyword
                } else {
                    Piece::Name
                }
            }
            _ => {
                i += 1;
                Piece::Symbol
            }
        };
        out.push((start..i, piece));
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: String,
    /// Where the routine is, up to the next one.
    pub range: Range<usize>,
    /// Where its name is.
    pub at: Range<usize>,
}

/// Routines of a script in order.
pub fn routines(text: &str) -> Vec<Place> {
    let pieces = pieces(text);
    let mut out: Vec<Place> = Vec::new();
    for (i, (r, p)) in pieces.iter().enumerate() {
        let word = &text[r.clone()];
        if *p == Piece::Keyword && ["procedure", "function"].iter().any(|k| k.eq_ignore_ascii_case(word)) {
            if let Some((name, Piece::Name)) = pieces.get(i + 1) {
                if let Some(last) = out.last_mut() {
                    last.range.end = r.start;
                }
                out.push(Place { name: text[name.clone()].into(), range: r.start..text.len(), at: name.clone() });
            }
        }
    }
    out
}

/// A stretch of lines that can be folded under its first one, counting from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fold {
    /// The one that stays.
    pub head: usize,
    pub last: usize,
    pub routine: bool,
}

/// What can be folded: the routines, the blocks and the long comments. One for each first line, the longest, whatever the
/// errors of the script.
pub fn folds(text: &str) -> Vec<Fold> {
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let line = |at: usize| starts.partition_point(|s| *s <= at) - 1;
    let pieces = pieces(text);
    let mut found: Vec<Fold> = Vec::new();
    // Blocks that are open: where, and whether only `until` closes them.
    let mut open: Vec<(usize, bool)> = Vec::new();
    // The routine whose body has not ended.
    let mut routine: Option<usize> = None;
    for (r, p) in &pieces {
        match p {
            Piece::Comment => found.push(Fold { head: line(r.start), last: line(r.end - 1), routine: false }),
            Piece::Keyword => match text[r.clone()].to_ascii_lowercase().as_str() {
                "procedure" | "function" => {
                    // One without its end is not known where it ends.
                    open.clear();
                    routine = Some(r.start);
                }
                "begin" | "try" | "case" => open.push((r.start, false)),
                "repeat" => open.push((r.start, true)),
                word @ ("end" | "until") => {
                    let Some((start, _)) = open.pop_if(|o| o.1 == (word == "until")) else { continue };
                    found.push(Fold { head: line(start), last: line(r.start), routine: false });
                    if open.is_empty() {
                        if let Some(start) = routine.take() {
                            found.push(Fold { head: line(start), last: line(r.start), routine: true });
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    found.retain(|f| f.last > f.head);
    found.sort_by_key(|f| (f.head, std::cmp::Reverse(f.last), !f.routine));
    found.dedup_by_key(|f| f.head);
    found
}

/// The same folded lines after a change in the text: those of what has been written again are lost.
pub fn moved_folds(folded: &[usize], old: &str, new: &str) -> Vec<usize> {
    if folded.is_empty() || old == new {
        return folded.to_vec();
    }
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let before = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let after = a[before..].iter().rev().zip(b[before..].iter().rev()).take_while(|(x, y)| x == y).count();
    let lines = |t: &[u8]| t.iter().filter(|c| **c == b'\n').count();
    let (first, last) = (lines(&a[..before]), lines(&a[..a.len() - after]));
    let grown = lines(b) as isize - lines(a) as isize;
    // When it changes from its beginning, the line where it starts is another one.
    let whole = before == 0 || a[before - 1] == b'\n';
    folded.iter().filter_map(|l| match *l {
        l if l < first || l == first && !whole => Some(l),
        l if l >= last => Some(l.saturating_add_signed(grown)),
        _ => None,
    }).collect()
}

/// Line of a position, counting from 1.
pub fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// Where a line begins, counting from 1.
pub fn start_of_line(text: &str, line: usize) -> usize {
    if line < 2 { 0 } else { text.match_indices('\n').nth(line - 2).map_or(text.len(), |(i, _)| i + 1) }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub line: usize,
    pub text: String,
    /// It cannot be read; otherwise, it only fails when that line runs.
    pub fatal: bool,
    /// It runs, but does not do all that it says.
    pub warning: bool,
}

/// Functions and objects that every script has.
const KNOWN: &str = "exceptionmessage delay mkset inttostr vartostr floattostr datetimetostr strtoint vartoint strtofloat strtodatetime strtodate trim \
    lowercase uppercase length copy pos sametext quotedstr getenvironmentvariable now date time inc dec random randomize createoleobject \
    getactiveoleobject round trunc abs ord chr low high format showmessage inputquery vartype varisnull varisempty varclear \
    vararraycreate vararrayhighbound vararraylowbound vararrayof stringreplace result varnull varempty varinteger varsingle vardouble vardate \
    varolestr varboolean varvariant cmpequal cmpnotequal cmpgreater cmpless cmpgreaterorequal cmplessorequal cmpcontains cmpnotcontains \
    cmpmatches cmpnotmatches cmpstartswith cmpnotstartswith cmpendswith cmpnotendswith cmpin cmpnotin sknoshift skshift skctrl skalt cbunchecked cbchecked cbgrayed adcmdtext \
    claqua clblack clblue cldkgray clfuchsia clgray clgreen cllime clltgray clmaroon clnavy clolive clpurple clred clsilver clteal clwhite clyellow \
    lescurrentproject lescurrenttestitem lesfull lshtml lsjunit lsmht lspackedhtml lsxml lszip \
    spnone spnearesttocenter spleftmost sprightmost sptopmost spbottommost splargest spsmallest toleft totop toright tobottom \
    pmlowest pmlower pmnormal pmhigher pmhighest vk_return vk_tab vk_escape mbyes mbno mbok mbcancel mtconfirmation mtinformation mtwarning mterror \
    aliases sys log aqstring aqconvert aqdatetime aqfile aqfilesystem aqobject aqperformance aqenvironment aqhttp aqutils ado bdeado win32api options \
    runner project projectsuite keywordtests testedapps namemapping regions tables files ddt javaclasses imagerepository ocr pdf dll storages xml dbtables objects indicator \
    slpacker utilities buildin builtin stores browsers slnet orca hisutils wshshell utils";

/// Names of a routine or of a unit that others may use.
fn exported(u: &Unit) -> impl Iterator<Item = &str> {
    u.routines.iter().map(|r| r.name.as_str()).chain(u.globals.iter().map(|g| g.name.as_str()))
}

struct Names<'a> {
    known: HashSet<String>,
    unknown: Vec<String>,
    unit: &'a Unit,
}

impl Names<'_> {
    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Lit(_) | Expr::Foreign { .. } => {}
            Expr::Name(n) => {
                if !self.known.contains(&n.to_lowercase()) && !self.unknown.iter().any(|u| u.eq_ignore_ascii_case(n)) {
                    self.unknown.push(n.clone());
                }
            }
            Expr::Member(o, _) | Expr::Unary(_, o) => self.expr(o),
            Expr::Call(c, args) => {
                self.expr(c);
                args.iter().for_each(|a| self.expr(a));
            }
            Expr::Set(l) => l.iter().for_each(|a| self.expr(a)),
            Expr::Binary(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
        }
    }

    fn list(&mut self, l: &[Stmt]) {
        l.iter().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Expr(e, _) => self.expr(e),
            Stmt::Assign(a, b, _) => {
                self.expr(b);
                self.expr(a);
            }
            Stmt::At(_, s) => self.list(std::slice::from_ref(s)),
            Stmt::Block(b) => self.list(b),
            Stmt::If(c, y, n) => {
                self.expr(c);
                self.stmt(y);
                n.iter().for_each(|n| self.stmt(n));
            }
            Stmt::While(c, b) => {
                self.expr(c);
                self.stmt(b);
            }
            Stmt::Repeat(b, c) => {
                self.list(b);
                self.expr(c);
            }
            Stmt::For { var, from, to, body, .. } => {
                self.expr(&Expr::Name(var.clone()));
                self.expr(from);
                self.expr(to);
                self.stmt(body);
            }
            Stmt::Case(e, arms, other) => {
                self.expr(e);
                for (labels, s) in arms {
                    for (a, b) in labels {
                        self.expr(a);
                        b.iter().for_each(|b| self.expr(b));
                    }
                    self.stmt(s);
                }
                other.iter().for_each(|o| self.list(o));
            }
            Stmt::TryExcept(a, b) | Stmt::TryFinally(a, b) => {
                self.list(a);
                self.list(b);
            }
            // Inside a "with", a name may be a member of the object: nothing can be said.
            Stmt::With(e, _) => self.expr(e),
            Stmt::Raise(e) => e.iter().for_each(|e| self.expr(e)),
            Stmt::Break | Stmt::Continue | Stmt::Exit | Stmt::Empty => {}
        }
    }

    fn routine(&mut self, r: &Routine) {
        self.known.extend(r.params.iter().map(|p| p.name.to_lowercase()));
        self.known.extend(r.locals.iter().map(|l| l.name.to_lowercase()));
        self.known.extend(exported(self.unit).map(str::to_lowercase));
        self.known.insert(r.name.to_lowercase());
        self.list(&r.body);
    }
}

/// What is wrong in a script. `others` are the other units of its project, by name in lower case.
pub fn problems(name: &str, text: &str, others: &HashMap<String, Unit>) -> Vec<Problem> {
    let unit = match syntax::parse_unit(name, text) {
        Ok(u) => u,
        Err(e) => {
            // «línea 12: se esperaba…»
            let (line, text) = e.strip_prefix(t!("line ")).and_then(|r| r.split_once(": ")).and_then(|(n, t)| Some((n.parse().ok()?, t.to_string()))).unwrap_or((1, e.clone()));
            return vec![Problem { line, text, fatal: true, warning: false }];
        }
    };
    let mut out = Vec::new();
    let places = routines(text);
    let used: Vec<&Unit> = unit.uses.iter().filter_map(|u| others.get(&u.to_lowercase())).collect();
    let mut common: HashSet<String> = KNOWN.split_whitespace().map(Into::into).collect();
    common.extend(others.keys().cloned());
    common.insert(name.to_lowercase());
    common.extend(used.iter().flat_map(|u| exported(u)).map(str::to_lowercase));
    for (i, r) in unit.routines.iter().enumerate() {
        let mut names = Names { known: common.clone(), unknown: vec![], unit: &unit };
        names.routine(r);
        let Some(place) = places.get(i) else { continue };
        for n in names.unknown {
            // Its first use, after the header.
            let at = pieces(&text[place.range.clone()]).into_iter().find(|(p, k)| *k == Piece::Name && text[place.range.clone()][p.clone()].eq_ignore_ascii_case(&n));
            let line = line_of(text, at.map_or(place.range.start, |(p, _)| place.range.start + p.start));
            let owner = others.iter().find(|(_, u)| exported(u).any(|e| e.eq_ignore_ascii_case(&n))).map(|(k, _)| k);
            let text = match owner {
                Some(u) => tf!("'{n}' belongs to {u}, which is not in \"uses\""; n = n, u = u),
                None => tf!("'{n}' is not declared in {}", r.name; n = n),
            };
            out.push(Problem { line, text, fatal: false, warning: false });
        }
    }
    out.extend(crate::keys::wrong_in_code(None, text).into_iter().map(|(at, w)| Problem { line: line_of(text, at), text: w, fatal: false, warning: true }));
    out.sort_by_key(|p| p.line);
    out
}

/// Lines where a routine is called. With `own`, the script is the one of the routine, or uses its unit, and its
/// name is enough; otherwise it has to be `Unit.Routine`.
pub fn calls(language: Option<crate::languages::Language>, text: &str, unit: &str, routine: &str, own: bool) -> Vec<usize> {
    let said = crate::rename::words(language, text);
    let word = |i: usize| said[i].text;
    let mut out: Vec<usize> = (0..said.len()).filter(|&i| {
        if said[i].kind != Piece::Name || !word(i).eq_ignore_ascii_case(routine) {
            return false;
        }
        let member = i > 1 && word(i - 1) == ".";
        // Not after the `End Sub` of the one before.
        let declared = i > 0 && ["procedure", "function", "sub", "def"].iter().any(|k| k.eq_ignore_ascii_case(word(i - 1))) && !(i > 1 && ["end", "exit"].iter().any(|k| k.eq_ignore_ascii_case(word(i - 2))));
        if member { word(i - 2).eq_ignore_ascii_case(unit) } else { own && !declared }
    }).map(|i| line_of(text, said[i].at.start)).collect();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "uses B;\r\nvar g;\r\n// procedure Fake;\r\nprocedure One(a: string);\r\nvar i;\r\nbegin\r\n  i := a + g + Shared(1); { x\r\n y }\r\n  lost := 'it''s';\r\n  Other.Two;\r\nend;\r\n\r\nfunction Two: Integer;\r\nbegin\r\n  One('ñ'); Result := missing;\r\nend;\r\n";

    #[test]
    fn what_can_be_folded() {
        let text = "uses A;\n{\n  what\n}\nprocedure One(\n  a);\nbegin\n  if a then begin\n    b;\n  end;\n  repeat c; until d;\n  case x of\n    1: y;\n  end;\nend;\n\nfunction Two; begin end;\nprocedure Broken;\nbegin\n  try\nprocedure Three;\nbegin\n  // begin\n  s := 'end';\nend;";
        let seen: Vec<_> = folds(text).iter().map(|f| (f.head, f.last, f.routine)).collect();
        assert_eq!(seen, [(1, 3, false), (4, 14, true), (6, 14, false), (7, 9, false), (11, 13, false), (20, 24, true), (21, 24, false)]);
        // On the same line, the longest one.
        assert_eq!(folds("procedure A; begin\n x;\nend;"), [Fold { head: 0, last: 2, routine: true }]);
        assert!(folds("").is_empty() && folds("end; until begin").is_empty());
    }

    #[test]
    fn folds_follow_the_text() {
        let old = "a\nb\nc\nd\ne";
        assert_eq!(moved_folds(&[0, 1, 3], old, "a\nb\nNEW\nc\nd\ne"), [0, 1, 4]);
        assert_eq!(moved_folds(&[0, 1, 3], old, "a\nd\ne"), [0, 1]);
        assert_eq!(moved_folds(&[0, 3], old, "a\nb\nc\ndx\ne"), [0, 3]);
        assert_eq!(moved_folds(&[1, 2, 4], old, "a\nX\nY\nZ\nd\ne"), [3, 5]);
        assert_eq!(moved_folds(&[1, 2], old, "a\nb more\nc\nd\ne"), [1, 2]);
        assert_eq!(moved_folds(&[1], old, "a\n\nb\nc\nd\ne"), [2]);
        assert_eq!(moved_folds(&[2], old, ""), Vec::<usize>::new());
        assert_eq!(moved_folds(&[2], old, old), [2]);
    }

    #[test]
    fn a_script_is_split() {
        let p = pieces("if a>='x''y' then // ñ\r\n  b:=$1F+2.5;");
        let text = "if a>='x''y' then // ñ\r\n  b:=$1F+2.5;";
        let shown: Vec<_> = p.iter().map(|(r, k)| (&text[r.clone()], *k)).collect();
        assert_eq!(shown[0], ("if", Piece::Keyword));
        assert_eq!(shown[1], ("a", Piece::Name));
        assert!(shown.contains(&("// ñ", Piece::Comment)) && shown.contains(&("$1F", Piece::Number)) && shown.contains(&("2.5", Piece::Number)));
        assert!(pieces("'open").len() == 1 && pieces("{ open").len() == 1 && pieces("€").len() == 1);
    }

    #[test]
    fn routines_and_missing_names() {
        let r = routines(TEXT);
        assert_eq!(r.iter().map(|r| (r.name.as_str(), line_of(TEXT, r.at.start))).collect::<Vec<_>>(), [("One", 4), ("Two", 13)]);
        let others = HashMap::from([
            ("b".to_string(), syntax::parse_unit("B", "function Shared(x); begin end;").unwrap()),
            ("other".to_string(), syntax::parse_unit("Other", "var missing; procedure Two; begin end;").unwrap()),
        ]);
        let p = problems("A", TEXT, &others);
        assert_eq!(p.iter().map(|p| (p.line, p.text.as_str())).collect::<Vec<_>>(), [(9, "'lost' is not declared in One"), (15, "'missing' belongs to other, which is not in \"uses\"")]);
        assert!(problems("A", "procedure X; begin a := ; end;", &others)[0].fatal);
        let keys = problems("A", "procedure X;\nbegin\n  Aliases.B.Keys('[TAB]');\nend;", &others);
        assert!(keys.len() == 1 && keys[0].warning && keys[0].line == 3);
    }

    #[test]
    fn calls_are_found() {
        assert_eq!(calls(None, TEXT, "A", "One", true), [15]);
        assert_eq!(calls(None, TEXT, "A", "One", false), Vec::<usize>::new());
        assert_eq!(calls(None, TEXT, "Other", "Two", false), [10]);
        use crate::languages::Language;
        assert_eq!(calls(Some(Language::JavaScript), "function f() {\n  return `${Other.Two()}`;\n}", "Other", "Two", false), [2]);
        assert_eq!(calls(Some(Language::VBScript), "Sub Two\nEnd Sub\nTwo", "A", "Two", true), [3]);
        assert_eq!((start_of_line("a\nbc\nd", 2), start_of_line("a\nbc\nd", 1)), (2, 0));
    }
}
