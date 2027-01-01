//! The scripts that are not of DelphiScript: what language they have and their routines. Their code is for the engine of Windows, not for ours.

use crate::members;
use crate::script::{self, Piece, Place, start_of_line};
use crate::syntax::{self, Expr, Param, Routine, Stmt, Unit};
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Language {
    JavaScript,
    JScript,
    VBScript,
    Python,
    /// These two are JScript with another name, also in TestComplete: `engine` says it.
    CSharpScript,
    CppScript,
}

/// The code of a unit of another language.
#[derive(Debug)]
pub struct Foreign {
    pub language: Language,
    pub text: String,
    /// The line of each routine, in the order of `Unit::routines`.
    pub lines: Vec<u32>,
    /// The variables that are not of any routine: the other units can use them.
    pub names: Vec<String>,
}

impl Foreign {
    /// What it uses of TestComplete that is not here, and in which line.
    pub fn absent(&self) -> Vec<(usize, String)> {
        absent(Path::new(&format!("a.{}", Language::ending(Some(self.language)))), &self.text)
    }
}

impl Language {
    /// The one that runs it. That of `Foreign` and `Expr::Foreign` already is.
    pub fn engine(self) -> Language {
        match self {
            Language::CSharpScript | Language::CppScript => Language::JScript,
            other => other,
        }
    }

    /// That of a file, by its extension. Nothing is DelphiScript, or one that is not known.
    pub fn of(path: &Path) -> Option<Language> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "js" => Some(Language::JavaScript),
            "sj" => Some(Language::JScript),
            "svb" => Some(Language::VBScript),
            "py" => Some(Language::Python),
            "scs" => Some(Language::CSharpScript),
            "scpp" => Some(Language::CppScript),
            _ => None,
        }
    }

    /// That of the keyword tests, by the identifier that TestComplete writes in each step. Nothing is DelphiScript, or one that is not known.
    pub fn of_id(id: &str) -> Option<Language> {
        match id.to_ascii_uppercase().as_str() {
            "{90F89436-9452-4F95-9882-6B5210079F13}" => Some(Language::JavaScript),
            "{E42909F2-4390-4F5D-94B8-FABF59BABFCE}" => Some(Language::JScript),
            "{897793E3-73F3-4895-A956-3D41D3A24A45}" => Some(Language::VBScript),
            "{7D0FC31C-B0A7-4F4F-B5AF-1F16370169CB}" => Some(Language::Python),
            "{90813F19-086D-4670-83BC-DB51386DC224}" => Some(Language::CSharpScript),
            "{16EA48F7-F0F6-48A6-B1FA-743F420D4630}" => Some(Language::CppScript),
            _ => None,
        }
    }

    /// The identifier that TestComplete writes, in the steps and in the project.
    pub fn id(language: Option<Language>) -> &'static str {
        match language {
            None => "{9E432E59-33EF-4EAA-95C6-63FC35AF69EE}",
            Some(Language::JavaScript) => "{90F89436-9452-4F95-9882-6B5210079F13}",
            Some(Language::JScript) => "{E42909F2-4390-4F5D-94B8-FABF59BABFCE}",
            Some(Language::VBScript) => "{897793E3-73F3-4895-A956-3D41D3A24A45}",
            Some(Language::Python) => "{7D0FC31C-B0A7-4F4F-B5AF-1F16370169CB}",
            Some(Language::CSharpScript) => "{90813F19-086D-4670-83BC-DB51386DC224}",
            Some(Language::CppScript) => "{16EA48F7-F0F6-48A6-B1FA-743F420D4630}",
        }
    }

    /// A script to begin with: a routine that does nothing.
    pub fn blank(language: Option<Language>) -> &'static str {
        match language {
            None => "\u{feff}procedure Main;\r\nbegin\r\n\r\nend;\r\n",
            Some(Language::JavaScript | Language::JScript | Language::CSharpScript | Language::CppScript) => "\u{feff}function Main()\r\n{\r\n\r\n}\r\n",
            Some(Language::VBScript) => "\u{feff}Sub Main\r\n\r\nEnd Sub\r\n",
            Some(Language::Python) => "\u{feff}def Main():\r\n  pass\r\n",
        }
    }

    /// All the languages that there can be: those that TestComplete recommends go after its own one.
    pub const ALL: [Option<Language>; 7] = [None, Some(Language::JavaScript), Some(Language::Python), Some(Language::VBScript), Some(Language::JScript), Some(Language::CSharpScript), Some(Language::CppScript)];

    /// The name of one of them, also of that of TestComplete.
    pub fn called(language: Option<Language>) -> &'static str {
        language.map_or("DelphiScript", Language::name)
    }

    /// How the names of its files end.
    pub fn ending(language: Option<Language>) -> &'static str {
        match language {
            None => "sd",
            Some(Language::JavaScript) => "js",
            Some(Language::JScript) => "sj",
            Some(Language::VBScript) => "svb",
            Some(Language::Python) => "py",
            Some(Language::CSharpScript) => "scs",
            Some(Language::CppScript) => "scpp",
        }
    }

    /// How Windows and TestComplete call it.
    pub fn name(self) -> &'static str {
        match self {
            Language::JavaScript => "JavaScript",
            Language::JScript => "JScript",
            Language::VBScript => "VBScript",
            Language::Python => "Python",
            Language::CSharpScript => "C#Script",
            Language::CppScript => "C++Script",
        }
    }
}

/// What a step calculates. The path to an object is the same in all of them, and the usual thing; the rest is for the engine.
pub fn expression(language: Option<Language>, text: &str) -> Result<Expr, String> {
    let path = || text.contains('.') && text.starts_with(|c: char| c.is_ascii_alphabetic()) && text.trim().chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    match language.filter(|_| !path()) {
        Some(language) => Ok(Expr::Foreign { language: language.engine(), text: text.into(), whole: false }),
        None => syntax::parse_expression(text),
    }
}

/// Whether the code of a step gives a value to something. In Python and VBScript it is an expression for TestComplete.
pub fn assigns(language: Option<Language>, text: &str) -> bool {
    let file = match language {
        Some(Language::Python) => "x.py",
        Some(Language::VBScript) => "x.svb",
        _ => return false,
    };
    let mut depth = 0;
    pieces(Path::new(file), text).into_iter().filter(|p| p.1 == Piece::Symbol).flat_map(|p| p.0).any(|i| {
        let near = |i: Option<usize>| i.and_then(|i| text.as_bytes().get(i)).copied().unwrap_or(b' ');
        match near(Some(i)) {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'=' if depth == 0 => return near(Some(i + 1)) != b'=' && !b"=<>!:".contains(&near(i.checked_sub(1))),
            _ => {}
        }
        false
    })
}

/// The code of a step.
pub fn snippet(language: Option<Language>, text: &str) -> Result<Vec<Stmt>, String> {
    match language {
        Some(language) => Ok(vec![Stmt::Expr(Expr::Foreign { language: language.engine(), text: text.into(), whole: true }, 1)]),
        None => syntax::parse_snippet(text),
    }
}

/// A script, in the language that its file says. In the other ones only the engine knows whether the code is right.
pub fn unit(path: &Path, name: &str, text: &str) -> Result<Unit, String> {
    match Language::of(path) {
        Some(l) => Ok(foreign(l.engine(), name, text)),
        None => syntax::parse_unit(name, text),
    }
}

/// Where the routines of a script of another language are.
pub fn places(path: &Path, text: &str) -> Vec<Place> {
    let Ok(Unit { routines, foreign: Some(f), .. }) = unit(path, "", text) else { return vec![] };
    let starts: Vec<usize> = f.lines.iter().map(|l| start_of_line(text, *l as usize)).collect();
    routines.iter().enumerate().map(|(i, r)| {
        let at = starts[i] + text[starts[i]..].find(&r.name).unwrap_or(0);
        Place { name: r.name.clone(), range: starts[i]..starts.get(i + 1).copied().unwrap_or(text.len()), at: at..at + r.name.len() }
    }).collect()
}

fn foreign(language: Language, name: &str, text: &str) -> Unit {
    // The mark of the file, that would hide what is in its first line.
    let whole = text;
    let text = text.trim_start_matches('\u{feff}');
    let bare = bare(language, text);
    let found = match language {
        Language::VBScript => procedures(&bare),
        Language::Python => definitions(&bare),
        _ => functions(&bare),
    };
    let mark = if language == Language::VBScript { "'" } else { "//" };
    let units = || text.lines().filter_map(|l| {
        // As TestComplete: with something before the mark it is only a comment.
        let l = l.strip_prefix(mark)?.trim_start();
        let used = l.get(..7).filter(|w| w.eq_ignore_ascii_case("USEUNIT")).map(|_| l[7..].trim())?;
        (!used.is_empty()).then(|| used.to_string())
    }).collect();
    let uses = if language == Language::Python { imports(&bare) } else { units() };
    let lines = found.iter().map(|f| f.0).collect();
    let routines = found.into_iter().map(|(_, routine, params)| Rc::new(Routine {
        name: routine, unit: name.into(), locals: vec![], body: vec![],
        params: params.into_iter().map(|(name, by_ref)| Param { name, by_ref, default: None }).collect(),
    })).collect();
    Unit { uses, routines, foreign: Some(Foreign { language, text: whole.into(), lines, names: crate::stops::own_names(language, text) }), ..Unit::default() }
}

/// The code with spaces where there are texts and comments, and the same lines. What is there is at the same place as in the text, also after a letter of several bytes.
pub(crate) fn bare(language: Language, text: &str) -> String {
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for (r, _) in texts(language, text) {
        out += &text[at..r.start];
        out.extend(text[r.clone()].bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }));
        at = r.end;
    }
    out + &text[at..]
}

/// Where the texts and the comments are.
pub(crate) fn texts(language: Language, text: &str) -> Vec<(Range<usize>, Piece)> {
    let (mut out, mut at) = (Vec::new(), 0);
    // The last thing that was not a space, to tell a division from a regular expression.
    let mut last = '\n';
    while let Some(c) = text[at..].chars().next() {
        let Some((long, kind)) = aside(language, text, at, last) else {
            if !c.is_whitespace() {
                last = c;
            }
            at += c.len_utf8();
            continue;
        };
        if kind == Piece::Text {
            last = ')';
        }
        out.push((at..at + long, kind));
        at += long;
    }
    out
}

/// The text or the comment that begins at a place, if there is one, and how long it is.
fn aside(language: Language, text: &str, at: usize, last: char) -> Option<(usize, Piece)> {
    let rest = &text[at..];
    let c = rest.chars().next()?;
    let line = rest.find('\n').unwrap_or(rest.len());
    Some(match (language, c) {
        (Language::JavaScript | Language::JScript, '/') if rest.starts_with("//") => (line, Piece::Comment),
        (Language::JavaScript | Language::JScript, '/') if rest.starts_with("/*") => (rest[2..].find("*/").map_or(rest.len(), |e| e + 4), Piece::Comment),
        (Language::JavaScript | Language::JScript, '/') if !last.is_alphanumeric() && !")]_$".contains(last) => (closed(&rest[..line], '/', true), Piece::Text),
        (Language::JavaScript | Language::JScript, '"' | '\'') => (closed(&rest[..line], c, true), Piece::Text),
        // It can have several lines, and code inside.
        (Language::JavaScript, '`') => (with_code(language, rest, "`", "${").unwrap_or_else(|| closed(rest, '`', true)), Piece::Text),
        (Language::VBScript, '\'') => (line, Piece::Comment),
        (Language::Python, '#') => (line, Piece::Comment),
        (Language::Python, '"' | '\'') => {
            let three = String::from_iter([c; 3]);
            let (mark, whole) = if rest.starts_with(&three) { (&three[..], rest) } else { (&rest[..1], &rest[..line]) };
            let simple = || if mark.len() == 3 { rest[3..].find(mark).map_or(rest.len(), |e| e + 6) } else { closed(whole, c, true) };
            (formatted(&text[..at]).then(|| with_code(language, whole, mark, "{")).flatten().unwrap_or_else(simple), Piece::Text)
        }
        // Two quotes are one of the text: as two texts, one after the other.
        (Language::VBScript, '"') => (closed(&rest[..line], '"', false), Piece::Text),
        _ => return None,
    })
}

/// Whether the text of Python that comes after this is an `f"…"`, that has code inside.
fn formatted(before: &str) -> bool {
    let prefix = &before[before.trim_end_matches(is_name).len()..];
    ["f", "fr", "rf"].iter().any(|k| prefix.eq_ignore_ascii_case(k))
}

/// How long a text with code inside is. Nothing when it is not closed.
fn with_code(language: Language, text: &str, mark: &str, open: &str) -> Option<usize> {
    let mut at = mark.len();
    loop {
        let rest = &text[at..];
        let c = rest.chars().next()?;
        if rest.starts_with(mark) {
            return Some(at + mark.len());
        }
        at = match c {
            // In Python a bar does not take the code away.
            '\\' if open == "${" || !rest[1..].starts_with('{') => at + 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            '{' if open == "{" && rest.starts_with("{{") => at + 2,
            _ if rest.starts_with(open) => end_of_code(language, text, at + open.len())? + 1,
            c => at + c.len_utf8(),
        };
    }
}

/// Where the code that a text has inside is: `${x}` in JavaScript, and `{x}` in an `f"…"` of Python. `before`, what there is before the text.
pub(crate) fn code_inside(language: Language, before: &str, text: &str) -> Vec<Range<usize>> {
    let open = match language {
        Language::JavaScript if text.starts_with('`') => "${",
        Language::Python if formatted(before) => "{",
        _ => return vec![],
    };
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        at = match c {
            '\\' if open == "${" || !rest[1..].starts_with('{') => at + 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            '{' if open == "{" && rest.starts_with("{{") => at + 2,
            _ if rest.starts_with(open) => {
                let Some(end) = end_of_code(language, text, at + open.len()) else { break };
                out.push(at + open.len()..end);
                end + 1
            }
            c => at + c.len_utf8(),
        };
    }
    out
}

/// Where the brace is that closes the code inside of a text.
fn end_of_code(language: Language, text: &str, from: usize) -> Option<usize> {
    let (mut at, mut depth, mut last, mut written) = (from, 0, '\n', false);
    loop {
        let c = text[at..].chars().next()?;
        // After its `:`, how it is written in Python: there a quote is a letter as any other, and only the braces count.
        let skipped = if written || language == Language::Python && c == '#' { None } else { aside(language, text, at, last) };
        if let Some((long, kind)) = skipped {
            if kind == Piece::Text {
                last = ')';
            }
            at += long;
            continue;
        }
        match c {
            '}' if depth == 0 => return Some(at),
            '{' if written => {
                at = end_of_code(language, text, at + 1)? + 1;
                continue;
            }
            '{' | '(' | '[' if !written => depth += 1,
            '}' | ')' | ']' if !written => depth -= 1,
            ':' if depth == 0 && language == Language::Python => written = true,
            _ => {}
        }
        if !c.is_whitespace() {
            last = c;
        }
        at += c.len_utf8();
    }
}

/// Those that JavaScript has besides.
const JAVASCRIPT: &str = "async await class const export extends import let of static super yield";
const JSCRIPT: &str = "break case catch continue default delete do else false finally for function if in instanceof new null return switch this throw true try typeof undefined var void while with";
const VBSCRIPT: &str = "and byref byval call case class const default dim do each else elseif empty end erase error exit explicit false for function get goto if in is let loop mod new next not \
    nothing null on option or preserve private property public randomize redim rem resume select set step stop sub then to true until wend while with xor";

const PYTHON: &str = "False None True and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield";

/// What each one has by itself, without any object before.
const OF_JAVASCRIPT: &str = "Array Boolean Date Error Infinity JSON Math NaN Number Object RegExp String decodeURIComponent encodeURIComponent isFinite isNaN parseFloat parseInt";
const OF_VBSCRIPT: &str = "Abs Array Asc CBool CByte CDate CDbl CInt CLng CStr Chr CreateObject Date DateAdd DateDiff DatePart DateSerial DateValue Day Err Filter Fix FormatCurrency FormatDateTime FormatNumber \
    FormatPercent Hex Hour InStr InStrRev Int IsArray IsDate IsEmpty IsNull IsNumeric IsObject Join LBound LCase LTrim Left Len Mid Minute Month MonthName Now RGB RTrim Replace Right Rnd Round Second Sgn Space \
    Split Sqr StrComp StrReverse String Time TimeSerial TimeValue Timer Trim TypeName UBound UCase VarType Weekday WeekdayName Year vbCr vbCrLf vbLf vbNullString vbTab";
const OF_PYTHON: &str = "abs all any bool bytes chr dict divmod enumerate filter float format getattr hasattr hex int isinstance iter len list map max min next object oct open ord pow print range repr reversed \
    round set setattr slice sorted str sum super tuple type zip Exception KeyError TypeError ValueError";

pub(crate) fn functions_of(language: Language) -> &'static str {
    match language {
        Language::VBScript => OF_VBSCRIPT,
        Language::Python => OF_PYTHON,
        _ => OF_JAVASCRIPT,
    }
}

pub(crate) fn keywords(language: Language) -> impl Iterator<Item = &'static str> {
    let (own, more) = match language {
        Language::JavaScript => (JSCRIPT, JAVASCRIPT),
        Language::VBScript => (VBSCRIPT, ""),
        Language::Python => (PYTHON, ""),
        Language::JScript | Language::CSharpScript | Language::CppScript => (JSCRIPT, ""),
    };
    own.split_whitespace().chain(more.split_whitespace())
}

/// The coloured pieces of a script, in the language that its file says.
pub fn pieces(path: &Path, text: &str) -> Vec<(Range<usize>, Piece)> {
    pieces_in(Language::of(path), text)
}

/// The same of a code whose language is known, as that of a step.
pub fn pieces_in(language: Option<Language>, text: &str) -> Vec<(Range<usize>, Piece)> {
    let Some(language) = language.map(Language::engine) else { return script::pieces(text) };
    let mut out = Vec::new();
    let code = |from: usize, to: usize, out: &mut Vec<(Range<usize>, Piece)>| {
        let mut at = from;
        while let Some(c) = text[at..to].chars().next() {
            let word = text[at..to].find(|c| !is_name(c)).unwrap_or(to - at);
            let long = word.max(c.len_utf8());
            let r = at..at + long;
            at += long;
            if c.is_whitespace() {
                continue;
            }
            let kind = match (word, language) {
                (0, _) => Piece::Symbol,
                _ if c.is_ascii_digit() => Piece::Number,
                (_, Language::JavaScript | Language::JScript) if JSCRIPT.split(' ').any(|k| k == &text[r.clone()]) => Piece::Keyword,
                (_, Language::JavaScript) if JAVASCRIPT.split(' ').any(|k| k == &text[r.clone()]) => Piece::Keyword,
                (_, Language::VBScript) if VBSCRIPT.split_whitespace().any(|k| k.eq_ignore_ascii_case(&text[r.clone()])) => Piece::Keyword,
                (_, Language::Python) if PYTHON.split(' ').any(|k| k == &text[r.clone()]) => Piece::Keyword,
                _ => Piece::Name,
            };
            out.push((r, kind));
        }
    };
    let mut at = 0;
    for (r, kind) in texts(language, text) {
        code(at, r.start, &mut out);
        at = r.end;
        out.push((r, kind));
    }
    code(at, text.len(), &mut out);
    out
}

/// The words of a script without its comments, to know what it names.
pub(crate) struct Words<'a> {
    pub all: Vec<(Range<usize>, Piece)>,
    text: &'a str,
    language: Option<Language>,
}

impl<'a> Words<'a> {
    pub fn of(path: &Path, text: &'a str) -> Words<'a> {
        Words { all: pieces(path, text).into_iter().filter(|p| p.1 != Piece::Comment).collect(), text, language: Language::of(path) }
    }

    pub fn word(&self, i: usize) -> &'a str {
        self.all.get(i).map_or("", |p| &self.text[p.0.clone()])
    }

    pub fn is_name(&self, i: usize) -> bool {
        self.all.get(i).is_some_and(|p| p.1 == Piece::Name)
    }

    /// Whether two names are the same: in JavaScript and Python another case is another name.
    pub fn same(&self, a: &str, b: &str) -> bool {
        if matches!(self.language, None | Some(Language::VBScript)) { a.eq_ignore_ascii_case(b) } else { a == b }
    }

    /// Whether a name is something of the script: it is given a value, or declared, as a parameter or as a variable.
    pub fn is_own(&self, w: &str) -> bool {
        (0..self.all.len()).any(|i| self.is_name(i) && self.same(self.word(i), w) && (i == 0 || self.word(i - 1) != ".") && match self.word(i + 1) {
            "=" => self.word(i + 2) != "=",
            ":" | "," | ")" => true,
            _ => i > 0 && ["var", "let", "const", "dim", "import", "as", "class"].iter().any(|k| self.word(i - 1).eq_ignore_ascii_case(k)),
        })
    }
}

/// What a script uses of TestComplete that is not here: its line, and `Mobile` or `aqFile.OpenBinaryFile`. Only what is surely one of its objects: before a point,
/// not after another one, and not something that the script calls so.
pub fn absent(path: &Path, text: &str) -> Vec<(usize, String)> {
    let words = Words::of(path, text);
    let (all, same, word, name) = (&words.all, |a: &str, b: &str| words.same(a, b), |i| words.word(i), |i| words.is_name(i));
    let mut out = Vec::new();
    for i in (0..all.len()).filter(|&i| name(i) && word(i + 1) == "." && name(i + 2) && (i == 0 || word(i - 1) != ".")) {
        let said = if let Some(o) = members::ABSENT.iter().find(|o| same(o, word(i))) {
            o.to_string()
        } else if let Some(h) = members::HELPERS.iter().find(|h| same(h.0, word(i)) && !h.1.split_whitespace().any(|m| m.eq_ignore_ascii_case(word(i + 2)))) {
            format!("{}.{}", h.0, word(i + 2))
        } else if let Some(l) = members::LACKING.iter().find(|l| same(l.0, word(i)) && l.1.eq_ignore_ascii_case(word(i + 2))) {
            format!("{}.{}", l.0, l.1)
        } else {
            continue;
        };
        if !words.is_own(word(i)) {
            out.push((script::line_of(text, all[i].0.start), said));
        }
    }
    out
}

/// Whether a file is a script, of any language.
pub fn is_script(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sd")) || Language::of(path).is_some()
}

/// Where a text of a single line ends, that begins with its mark.
fn closed(line: &str, mark: char, escapes: bool) -> usize {
    let mut all = line.char_indices().skip(1);
    // Between brackets, the bar of a regular expression does not close it.
    let mut set = false;
    while let Some((i, c)) = all.next() {
        match c {
            '\\' if escapes => drop(all.next()),
            '[' if mark == '/' => set = true,
            ']' if mark == '/' => set = false,
            c if c == mark && !set => return i + c.len_utf8(),
            _ => {}
        }
    }
    line.len()
}

/// The line of a routine, its name and its parameters, with whether they are given by reference.
type Found = (u32, String, Vec<(String, bool)>);

pub(crate) fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The parameters of a header, from what comes after the name.
fn params(rest: &str) -> Vec<(String, bool)> {
    let inside = rest.trim_start().strip_prefix('(').and_then(|r| r.split_once(')')).map_or("", |r| r.0);
    // The name is the last word. In JavaScript it can have a value, `x = 1`, and in Python also a type: `x: int`.
    inside.split(',').filter_map(|p| p.split(['=', ':']).next()?.split_whitespace().last().map(|n| (n.to_string(), false))).collect()
}

/// The ones of VBScript, that are given by reference unless they say another thing.
fn references(rest: &str) -> Vec<(String, bool)> {
    let rest = rest.trim_start();
    // `x()` is a list.
    let Some(inside) = rest.strip_prefix('(').map(|r| r.replace("()", "")) else { return vec![] };
    inside.split(')').next().unwrap_or("").split(',').filter_map(|p| Some((p.split_whitespace().last()?.to_string(), !p.trim_start().to_ascii_lowercase().starts_with("byval ")))).collect()
}

/// Those of Python that are not of a class or of another one.
fn definitions(bare: &str) -> Vec<Found> {
    let mut at = 0;
    bare.split_inclusive('\n').zip(1..).filter_map(|(l, line)| {
        let from = at;
        at += l.len();
        let rest = l.strip_prefix("async").map_or(l, str::trim_start).strip_prefix("def")?;
        let name = rest.trim_start();
        let end = name.find(|c| !is_name(c)).unwrap_or(name.len());
        // Its parameters can go on in the next lines.
        let after = from + (l.len() - name.len()) + end;
        (rest.len() > name.len() && end > 0).then(|| (line, name[..end].to_string(), params(&bare[after..])))
    }).collect()
}

/// The modules that a script of Python asks for, in any of its lines.
fn imports(bare: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in imported(bare) {
        if !out.iter().any(|o| o == m) {
            out.push(m.into());
        }
    }
    out
}

/// The same, each one where it is written.
pub(crate) fn imported(bare: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for l in bare.lines().map(|l| l.trim_start_matches('\u{feff}').trim_start()) {
        let found: Vec<&str> = match (l.strip_prefix("import "), l.strip_prefix("from ")) {
            (Some(l), _) => l.split(',').filter_map(|m| m.split_whitespace().next()).collect(),
            (_, Some(l)) => l.split_whitespace().take(1).collect(),
            _ => vec![],
        };
        out.extend(found);
    }
    out
}

/// Those of JavaScript and JScript that are not inside of anything.
fn functions(bare: &str) -> Vec<Found> {
    let (mut out, mut depth, mut line, mut before) = (Vec::new(), 0, 1, '\n');
    for (i, c) in bare.char_indices() {
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            '\n' => line += 1,
            'f' if depth == 0 && !is_name(before) && before != '=' => {
                if let Some(rest) = bare[i..].strip_prefix("function").filter(|r| r.starts_with(|c: char| c.is_whitespace() || c == '*')) {
                    let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '*');
                    let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
                    if end > 0 {
                        out.push((line, rest[..end].to_string(), params(&rest[end..])));
                    }
                }
            }
            _ => {}
        }
        if c != ' ' && c != '\t' {
            before = if is_name(c) && bare[i + c.len_utf8()..].starts_with([' ', '\t']) { ' ' } else { c };
        }
    }
    out
}

/// Those of VBScript that are not of a class.
fn procedures(bare: &str) -> Vec<Found> {
    let mut class = false;
    bare.lines().zip(1..).filter_map(|(text, line)| {
        let mut rest = text.trim_start();
        let word = |rest: &mut &str| {
            let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
            let w = rest[..end].to_string();
            *rest = rest[end..].trim_start();
            w
        };
        let mut first = word(&mut rest).to_ascii_lowercase();
        if first == "end" {
            class &= !rest.to_ascii_lowercase().starts_with("class");
            return None;
        }
        while ["public", "private", "default"].contains(&first.as_str()) {
            first = word(&mut rest).to_ascii_lowercase();
        }
        class |= first == "class";
        if class || !["sub", "function"].contains(&first.as_str()) {
            return None;
        }
        let name = word(&mut rest);
        (!name.is_empty()).then(|| (line, name, references(rest)))
    }).collect()
}

/// A text as code of a language; without one, of DelphiScript.
pub fn quoted(language: Option<Language>, text: &str) -> String {
    match language {
        None => format!("'{}'", text.replace('\'', "''")),
        Some(Language::VBScript) => format!("\"{}\"", text.replace('"', "\"\"")),
        Some(_) => format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(file: &str, text: &str) -> (Vec<String>, Vec<String>) {
        let u = unit(Path::new(file), "U", text).unwrap();
        let lines = u.foreign.unwrap().lines;
        (u.uses, u.routines.iter().zip(lines).map(|(r, l)| format!("{l} {}({})", r.name, r.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(","))).collect())
    }

    #[test]
    fn the_first_line_counts_after_the_mark_of_the_file() {
        assert_eq!(read("U.py", "\u{feff}def one(a):\n    pass\ndef two():\n    pass\n").1, ["1 one(a)", "3 two()"]);
        assert_eq!(read("U.js", "\u{feff}//USEUNIT Other\nfunction f() {}\n"), (vec!["Other".to_string()], vec!["2 f()".to_string()]));
        assert_eq!(read("U.svb", "\u{feff}Sub one\nEnd Sub\n").1, ["1 one()"]);
        let text = "\u{feff}def one():\n    pass\n";
        assert_eq!(&text[places(Path::new("U.py"), text)[0].at.clone()], "one");
        // TestComplete runs both with JScript: the same 298 messages in the three, with the same questions.
        for (file, language, name) in [("U.scs", Language::CSharpScript, "C#Script"), ("U.scpp", Language::CppScript, "C++Script")] {
            assert_eq!(read(file, "//USEUNIT Other\nfunction f(a) {}\n"), (vec!["Other".to_string()], vec!["2 f(a)".to_string()]));
            assert_eq!((Language::of(Path::new(file)), Language::of_id(Language::id(Some(language))), language.name()), (Some(language), Some(language), name));
            assert_eq!(unit(Path::new(file), "U", "").unwrap().foreign.unwrap().language, Language::JScript);
        }
    }

    #[test]
    fn what_gives_a_value_is_told_from_what_compares() {
        let is = |l, all: &[&str]| all.iter().map(|t| assigns(Some(l), t)).collect::<Vec<_>>();
        assert_eq!(is(Language::Python, &["x = 1", "Aliases.a.wState = 1", "x += 1", "f(a=1)", "x == 1", "x >= 2", "'a = b'", "f(1) # x = 2"]), [true, true, true, false, false, false, false, false]);
        assert_eq!(is(Language::VBScript, &["Aliases.a.wState = 1", "Log.Message \"a = b\"", "Call f(a = b)"]), [true, false, false]);
        assert!(!assigns(Some(Language::JavaScript), "x = 1") && !assigns(None, "x := 1"));
    }

    #[test]
    fn the_routines_of_jscript() {
        let code = "//USEUNIT Tools\n/* function no() {}\n*/ function One(a, b)\n{\n  var x = function inner() { return \"}\"; };\n  function deep() {}\n}\n\
            var s = 'function no()', r = /[/}]function no\\/{/;\nfunction Two() { return 4 / 2 / 1; }\nvar f = function named() {};\nmyfunction Three();\nfunction\tFour (z){}";
        assert_eq!(read("a.SJ", code), (vec!["Tools".into()], ["3 One(a,b)", "9 Two()", "12 Four(z)"].map(String::from).to_vec()));
    }

    #[test]
    fn the_pieces_of_each_language() {
        let read = |file: &str, text: &str| pieces(Path::new(file), text).into_iter().map(|(r, k)| format!("{k:?} {}", &text[r])).collect::<Vec<_>>();
        assert_eq!(read("a.sj", "if (é) { x = \"a\"; } /* b\n */ 12"), ["Keyword if", "Symbol (", "Name é", "Symbol )", "Symbol {", "Name x", "Symbol =", "Text \"a\"", "Symbol ;", "Symbol }", "Comment /* b\n */", "Number 12"]);
        assert_eq!(read("a.js", "let `a\n{` b"), ["Keyword let", "Text `a\n{`", "Name b"]);
        assert_eq!(read("a.svb", "DIM x ' it"), ["Keyword DIM", "Name x", "Comment ' it"]);
        assert_eq!(read("a.sd", "{ x }"), ["Comment { x }"]);
    }

    #[test]
    fn where_the_routines_are() {
        let text = "var a;\nfunction One() {}\nfunction Two() {}\n";
        let all = places(Path::new("a.sj"), text);
        assert_eq!(all.iter().map(|p| (&text[p.at.clone()], &text[p.range.clone()])).collect::<Vec<_>>(), [("One", "function One() {}\n"), ("Two", "function Two() {}\n")]);
    }

    #[test]
    fn the_routines_of_javascript() {
        let code = "const t = `\nfunction no() {}\n`;\nasync function One(a, b = 2) {}\nfunction* Two() {}\nclass K { function() {} }\nconst f = () => { function no() {} };";
        assert_eq!(read("a.js", code), (vec![], ["4 One(a,b)", "5 Two()"].map(String::from).to_vec()));
    }

    #[test]
    fn the_routines_of_python() {
        let code = "import Tools, os as o\nfrom More import x\n\"\"\"def no(): pass\n\"\"\"\ndef One(a, b: int = 2,\n        *c):\n    def inner(): pass\n    import Late\nclass K:\n    def two(self): pass\nasync def Three (): # def no()\n    pass\n";
        assert_eq!(read("a.py", code), (["Tools", "os", "More", "Late"].map(String::from).to_vec(), ["5 One(a,b,*c)", "11 Three()"].map(String::from).to_vec()));
        let text = "x = '''a\n' # '''\nif x: # c";
        assert_eq!(pieces(Path::new("a.py"), text).into_iter().map(|(r, k)| format!("{k:?} {}", &text[r])).collect::<Vec<_>>(), ["Name x", "Symbol =", "Text '''a\n' # '''", "Keyword if", "Name x", "Symbol :", "Comment # c"]);
    }

    #[test]
    fn what_is_given_by_reference() {
        let u = unit(Path::new("a.svb"), "U", "Sub One(ByRef a, ByVal b, c(), d)\r\nEnd Sub").unwrap();
        assert_eq!(u.routines[0].params.iter().map(|p| (p.name.as_str(), p.by_ref)).collect::<Vec<_>>(), [("a", true), ("b", false), ("c", true), ("d", true)]);
    }

    #[test]
    fn the_code_of_a_step() {
        let foreign = |l, t| matches!(expression(l, t).unwrap(), Expr::Foreign { .. });
        let js = Some(Language::JavaScript);
        assert!(!foreign(js, "Aliases.App.Form") && foreign(js, "Project.Path + \"a\\\\b\"") && foreign(js, "undefined") && !foreign(None, "1 + 1"));
        assert!(expression(None, "a === b").is_err() && snippet(None, "x == 1;").is_err() && snippet(js, "x == 1;").is_ok());
        assert_eq!((Language::of_id("{90f89436-9452-4F95-9882-6B5210079F13}"), Language::of_id("{9E432E59-33EF-4EAA-95C6-63FC35AF69EE}")), (js, None));
    }

    #[test]
    fn the_routines_of_vbscript() {
        let code = "'USEUNIT Tools\r\nSub One\r\n  x = \"Sub no()\" ' Sub no\r\nEnd Sub\r\nPublic Function Two(ByRef a, ByVal b, c())\r\nEnd Function\r\nClass K\r\n  Sub Inside\r\n  End Sub\r\nEnd Class\r\n\
            private sub three (x)\r\nend sub\r\nExit Sub";
        assert_eq!(read("a.svb", code), (vec!["Tools".into()], ["2 One()", "5 Two(a,b,c)", "11 three(x)"].map(String::from).to_vec()));
    }

    #[test]
    fn what_is_not_here_is_said() {
        let of = |file: &str, text: &str| absent(Path::new(file), text).into_iter().map(|(n, w)| format!("{n} {w}")).collect::<Vec<_>>();
        assert_eq!(of("a.js", "function f() {\n  Mobile.Recognize(x);\n  aqEnvironment.RebootAndContinue('a');\n  aqFile.Exists('Mobile.x'); // DLL.x\n  my.Mobile.x();\n}"), ["2 Mobile", "3 aqEnvironment.RebootAndContinue"]);
        assert_eq!(of("a.sd", "procedure a;\nbegin\n  mobile.System;\n  aqfile.exists('x');\nend;"), ["3 Mobile"]);
        assert_eq!(of("a.svb", "x = mobile.System"), ["1 Mobile"]);
        // Another case is another name there, and something of its own is not that of TestComplete.
        assert!(of("a.py", "mobile.x()\nWeb = 1\nWeb.y()").is_empty() && of("a.js", "function f(Mobile) { Mobile.x(); }").is_empty() && of("a.py", "import Jira\nJira.x()").is_empty());
        let u = unit(Path::new("a.py"), "U", "Mobile.x()").unwrap();
        assert_eq!(u.foreign.unwrap().absent(), [(1, "Mobile".into())]);
    }

    #[test]
    fn delphiscript_is_as_always() {
        assert!(unit(Path::new("a.sd"), "U", "procedure X; begin end;").unwrap().foreign.is_none() && unit(Path::new("a.sd"), "U", "function x() {}").is_err());
    }
}
