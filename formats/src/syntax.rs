//! DelphiScript lexer and parser: the subset (and the quirks) found in the real suites.

use std::rc::Rc;

/// What is written as it is: numbers, texts and the like.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Empty,
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<str>),
}

impl Literal {
    fn str(s: impl AsRef<str>) -> Literal {
        Literal::Str(Rc::from(s.as_ref()))
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Int(i64),
    Float(f64),
    Sym(&'static str),
    Eof,
}

#[derive(Debug)]
pub enum Expr {
    Lit(Literal),
    Name(String),
    Member(Box<Expr>, String),
    Call(Box<Expr>, Vec<Expr>),
    Set(Vec<Expr>),
    Unary(&'static str, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    /// Of another language, as it is written. `whole`: it is some code, and not only a value.
    Foreign { language: crate::languages::Language, text: String, whole: bool },
}

#[derive(Debug)]
pub enum Stmt {
    Expr(Expr, u32),
    Assign(Expr, Expr, u32),
    Block(Vec<Stmt>),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    Repeat(Vec<Stmt>, Expr),
    For { var: String, from: Expr, to: Expr, down: bool, body: Box<Stmt> },
    Case(Expr, Vec<(Vec<(Expr, Option<Expr>)>, Stmt)>, Option<Vec<Stmt>>),
    TryExcept(Vec<Stmt>, Vec<Stmt>),
    TryFinally(Vec<Stmt>, Vec<Stmt>),
    With(Expr, Box<Stmt>),
    Raise(Option<Expr>),
    Break,
    Continue,
    Exit,
    Empty,
    /// Line of one that does not have its own: all but those with others inside and no code of their own.
    At(u32, Box<Stmt>),
}

#[derive(Debug)]
pub struct Param {
    pub name: String,
    pub by_ref: bool,
    pub default: Option<Expr>,
}

#[derive(Debug)]
pub struct Decl {
    pub name: String,
    pub value: Option<Expr>,
}

#[derive(Debug)]
pub struct Routine {
    pub name: String,
    pub unit: String,
    pub params: Vec<Param>,
    pub locals: Vec<Decl>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Default)]
pub struct Unit {
    pub uses: Vec<String>,
    pub globals: Vec<Decl>,
    pub routines: Vec<Rc<Routine>>,
    /// The code, when it is not of DelphiScript: its routines have no body.
    pub foreign: Option<crate::languages::Foreign>,
}

const SYMBOLS: &[&str] = &[
    ":=", "<>", "<=", ">=", "..", "+", "-", "*", "/", "=", "<", ">", "(", ")", "[", "]", ",", ";", ":", ".", "@", "^",
];
const KEYWORDS: &[&str] = &[
    "begin", "end", "if", "then", "else", "while", "do", "repeat", "until", "for", "to", "downto", "case", "of", "try",
    "except", "finally", "with", "var", "const", "procedure", "function", "uses", "and", "or", "not", "xor", "div",
    "mod", "shl", "shr", "in", "raise",
];

fn lex(src: &str) -> Result<Vec<(Tok, u32)>, String> {
    let s: Vec<char> = src.trim_start_matches('\u{feff}').chars().collect();
    let (mut i, mut line, mut out) = (0, 1u32, Vec::new());
    let at = |i: usize| s.get(i).copied().unwrap_or('\0');
    while i < s.len() {
        let c = s[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '/' && at(i + 1) == '/' {
            while i < s.len() && s[i] != '\n' {
                i += 1;
            }
        } else if c == '{' || (c == '(' && at(i + 1) == '*') {
            let start = line;
            while i < s.len() && !(if c == '{' { s[i] == '}' } else { s[i] == '*' && at(i + 1) == ')' && at(i - 1) != '(' }) {
                line += u32::from(s[i] == '\n');
                i += 1;
            }
            if i >= s.len() {
                return Err(tf!("line {start}: unclosed comment"; start = start));
            }
            i += if c == '{' { 1 } else { 2 };
        } else if c == '\'' || c == '"' || (c == '#' && at(i + 1).is_ascii_digit()) {
            // 'text'#13'more' is a single literal.
            let mut text = String::new();
            loop {
                match at(i) {
                    '#' => {
                        let mut n = 0u32;
                        i += 1;
                        while at(i).is_ascii_digit() {
                            n = n * 10 + at(i).to_digit(10).unwrap();
                            i += 1;
                        }
                        text.push(char::from_u32(n).unwrap_or('?'));
                    }
                    q @ ('\'' | '"') if q == c || (c == '#' && q == '\'') => {
                        i += 1;
                        loop {
                            if i >= s.len() || s[i] == '\n' {
                                return Err(tf!("line {line}: unclosed text"; line = line));
                            }
                            if s[i] == q {
                                if at(i + 1) == q {
                                    text.push(q);
                                    i += 2;
                                    continue;
                                }
                                i += 1;
                                break;
                            }
                            text.push(s[i]);
                            i += 1;
                        }
                    }
                    _ => break,
                }
            }
            out.push((Tok::Str(text), line));
        } else if c.is_ascii_digit() || (c == '$' && at(i + 1).is_ascii_hexdigit()) {
            if c == '$' {
                let start = i + 1;
                i += 1;
                while at(i).is_ascii_hexdigit() {
                    i += 1;
                }
                let hex: String = s[start..i].iter().collect();
                out.push((Tok::Int(i64::from_str_radix(&hex, 16).map_err(|e| e.to_string())?), line));
                continue;
            }
            let start = i;
            while at(i).is_ascii_digit() {
                i += 1;
            }
            let mut float = at(i) == '.' && at(i + 1).is_ascii_digit();
            if float {
                i += 1;
                while at(i).is_ascii_digit() {
                    i += 1;
                }
            }
            // `1e20`, `2.5E-3`.
            let sign = usize::from(matches!(at(i + 1), '+' | '-'));
            if matches!(at(i), 'e' | 'E') && at(i + 1 + sign).is_ascii_digit() {
                float = true;
                i += 1 + sign;
                while at(i).is_ascii_digit() {
                    i += 1;
                }
            }
            let text: String = s[start..i].iter().collect();
            out.push((if float { Tok::Float(text.parse().unwrap()) } else { Tok::Int(text.parse().map_err(|_| tf!("line {line}: number"; line = line))?) }, line));
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while at(i).is_alphanumeric() || at(i) == '_' {
                i += 1;
            }
            out.push((Tok::Ident(s[start..i].iter().collect()), line));
        } else {
            let sym = SYMBOLS.iter().find(|y| y.chars().enumerate().all(|(k, ch)| at(i + k) == ch));
            let sym = sym.ok_or_else(|| tf!("line {line}: unexpected symbol '{c}'"; line = line, c = c))?;
            i += sym.len();
            out.push((Tok::Sym(sym), line));
        }
    }
    out.push((Tok::Eof, line));
    Ok(out)
}

struct Parser {
    t: Vec<(Tok, u32)>,
    i: usize,
    /// Where the code of the person ends: what is after it was put here.
    end: usize,
}

impl Parser {
    fn new(t: Vec<(Tok, u32)>, added: usize) -> Parser {
        let end = t.len() - 1 - added;
        Parser { t, i: 0, end }
    }
}

/// As it is written in the code.
impl std::fmt::Display for Tok {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Tok::Ident(x) => write!(f, "'{x}'"),
            Tok::Str(s) => write!(f, "'{}'", s.replace('\'', "''")),
            Tok::Int(n) => write!(f, "{n}"),
            Tok::Float(n) => write!(f, "{n}"),
            Tok::Sym(s) => write!(f, "'{s}'"),
            Tok::Eof => f.write_str(t!("the end of the code")),
        }
    }
}

type P<T> = Result<T, String>;

pub fn parse_unit(name: &str, src: &str) -> P<Unit> {
    let mut p = Parser::new(lex(src)?, 0);
    p.unit(name)
}

pub fn parse_expression(src: &str) -> P<Expr> {
    let mut p = Parser::new(lex(src)?, 0);
    let e = p.expr()?;
    p.sym(";");
    match p.peek() {
        Tok::Eof => Ok(e),
        t => Err(tf!("{t} is left over at the end of the expression"; t = t)),
    }
}

/// Code snippet of a keyword test: one or more statements.
pub fn parse_snippet(src: &str) -> P<Vec<Stmt>> {
    let mut p = Parser::new(lex(&format!("{src}\nend"))?, 1);
    p.statements(&["end"])
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.t[self.i].0
    }
    fn line(&self) -> u32 {
        self.t[self.i].1
    }
    fn next(&mut self) -> Tok {
        let t = self.t[self.i].0.clone();
        if self.i + 1 < self.t.len() {
            self.i += 1;
        }
        t
    }
    fn sym(&mut self, s: &str) -> bool {
        let hit = matches!(self.peek(), Tok::Sym(x) if *x == s);
        if hit {
            self.next();
        }
        hit
    }
    fn is_kw(&self, k: &str) -> bool {
        matches!(self.peek(), Tok::Ident(x) if x.eq_ignore_ascii_case(k))
    }
    fn kw(&mut self, k: &str) -> bool {
        let hit = self.is_kw(k);
        if hit {
            self.next();
        }
        hit
    }
    fn err<T>(&self, what: &str) -> P<T> {
        if self.i < self.end {
            return Err(tf!("line {}: {what} was expected and there is {}", self.line(), self.peek(); what = what));
        }
        // It is not finished: what was left open says more than what comes next.
        let mut open: Vec<(&str, u32)> = Vec::new();
        for (t, line) in &self.t[..self.end] {
            match t {
                Tok::Sym(s @ ("(" | "[")) => open.push((*s, *line)),
                Tok::Sym(")" | "]") => drop(open.pop()),
                _ => {}
            }
        }
        if let Some((s, line)) = open.pop() {
            return Err(tf!("line {line}: the '{s}' is not closed"; line = line, s = s));
        }
        let line = self.t[..self.end].last().map_or(1, |t| t.1);
        Err(tf!("line {line}: {what} was expected and the code ends there"; line = line, what = what))
    }
    fn need(&mut self, s: &str) -> P<()> {
        if self.sym(s) { Ok(()) } else { self.err(&format!("'{s}'")) }
    }
    fn need_kw(&mut self, k: &str) -> P<()> {
        if self.kw(k) { Ok(()) } else { self.err(&format!("'{k}'")) }
    }
    fn ident(&mut self) -> P<String> {
        match self.peek() {
            Tok::Ident(x) if !KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(x)) => {
                let x = x.clone();
                self.next();
                Ok(x)
            }
            _ => self.err(t!("a name")),
        }
    }

    fn unit(&mut self, name: &str) -> P<Unit> {
        let mut u = Unit::default();
        loop {
            if self.kw("uses") {
                loop {
                    u.uses.push(self.ident()?);
                    if !self.sym(",") {
                        break;
                    }
                }
                self.sym(";");
            } else if self.is_kw("var") || self.is_kw("const") {
                self.declarations(&mut u.globals)?;
            } else if self.is_kw("procedure") || self.is_kw("function") {
                let r = self.routine(name)?;
                u.routines.push(Rc::new(r));
            } else if self.sym(";") {
            } else if self.kw("begin") {
                self.statements(&["end"])?;
                self.need_kw("end")?;
                self.sym(".");
            } else if *self.peek() == Tok::Eof {
                return Ok(u);
            } else {
                return self.err(t!("a declaration"));
            }
        }
    }

    fn declarations(&mut self, out: &mut Vec<Decl>) -> P<()> {
        while self.kw("var") || self.kw("const") {
            while matches!(self.peek(), Tok::Ident(x) if !KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(x))) {
                let first = out.len();
                loop {
                    out.push(Decl { name: self.ident()?, value: None });
                    if !self.sym(",") {
                        break;
                    }
                }
                if self.sym(":") {
                    self.type_name()?;
                }
                if self.sym("=") || self.sym(":=") {
                    let value = self.expr()?;
                    out[first].value = Some(value);
                }
                if !self.sym(";") {
                    break;
                }
            }
        }
        Ok(())
    }

    fn type_name(&mut self) -> P<()> {
        if self.kw("array") {
            if self.sym("[") {
                while !self.sym("]") {
                    if self.next() == Tok::Eof {
                        return self.err("']'");
                    }
                }
            }
            self.need_kw("of")?;
            return self.type_name();
        }
        self.ident()?;
        while self.sym(".") {
            self.ident()?;
        }
        Ok(())
    }

    fn routine(&mut self, unit: &str) -> P<Routine> {
        self.next();
        let mut r = Routine { name: self.ident()?, unit: unit.into(), params: vec![], locals: vec![], body: vec![] };
        if self.sym("(") {
            while !self.sym(")") {
                let by_ref = self.kw("var") || self.kw("out");
                if !by_ref {
                    self.kw("const");
                }
                let name = self.ident()?;
                if self.sym(":") {
                    self.type_name()?;
                }
                let default = if self.sym("=") { Some(self.expr()?) } else { None };
                r.params.push(Param { name, by_ref, default });
                // Units mix ';' and ',' between parameters.
                if !self.sym(";") {
                    self.sym(",");
                }
            }
        }
        if self.sym(":") {
            self.type_name()?;
        }
        self.sym(";");
        self.declarations(&mut r.locals)?;
        self.need_kw("begin")?;
        r.body = self.statements(&["end"])?;
        self.need_kw("end")?;
        self.sym(";");
        Ok(r)
    }

    fn statements(&mut self, until: &[&str]) -> P<Vec<Stmt>> {
        let mut out = Vec::new();
        loop {
            while self.sym(";") {}
            if until.iter().any(|k| self.is_kw(k)) {
                return Ok(out);
            }
            if *self.peek() == Tok::Eof {
                return self.err(&format!("'{}'", until.join(t!("' or '"))));
            }
            out.push(self.statement()?);
            if !self.sym(";") && !until.iter().any(|k| self.is_kw(k)) {
                return self.err("';'");
            }
        }
    }

    fn statement(&mut self) -> P<Stmt> {
        let line = self.line();
        Ok(match self.bare_statement()? {
            s @ (Stmt::Expr(..) | Stmt::Assign(..) | Stmt::Block(_) | Stmt::TryExcept(..) | Stmt::TryFinally(..) | Stmt::Empty | Stmt::At(..)) => s,
            s => Stmt::At(line, Box::new(s)),
        })
    }

    fn bare_statement(&mut self) -> P<Stmt> {
        let line = self.line();
        if self.kw("begin") {
            let b = self.statements(&["end"])?;
            self.need_kw("end")?;
            return Ok(Stmt::Block(b));
        }
        if self.kw("if") {
            let c = self.expr()?;
            self.need_kw("then")?;
            let yes = if self.is_kw("else") { Stmt::Empty } else { self.statement()? };
            let no = if self.kw("else") { Some(Box::new(self.statement()?)) } else { None };
            return Ok(Stmt::If(c, Box::new(yes), no));
        }
        if self.kw("while") {
            let c = self.expr()?;
            self.need_kw("do")?;
            return Ok(Stmt::While(c, Box::new(self.statement()?)));
        }
        if self.kw("repeat") {
            let b = self.statements(&["until"])?;
            self.need_kw("until")?;
            return Ok(Stmt::Repeat(b, self.expr()?));
        }
        if self.kw("for") {
            let var = self.ident()?;
            self.need(":=")?;
            let from = self.expr()?;
            let down = self.kw("downto");
            if !down {
                self.need_kw("to")?;
            }
            let to = self.expr()?;
            self.need_kw("do")?;
            return Ok(Stmt::For { var, from, to, down, body: Box::new(self.statement()?) });
        }
        if self.kw("case") {
            return self.case();
        }
        if self.kw("try") {
            let body = self.statements(&["except", "finally"])?;
            let except = self.kw("except");
            if !except {
                self.need_kw("finally")?;
            }
            let handler = self.statements(&["end"])?;
            self.need_kw("end")?;
            return Ok(if except { Stmt::TryExcept(body, handler) } else { Stmt::TryFinally(body, handler) });
        }
        if self.kw("with") {
            let e = self.expr()?;
            self.need_kw("do")?;
            return Ok(Stmt::With(e, Box::new(self.statement()?)));
        }
        if self.kw("raise") {
            let bare = matches!(self.peek(), Tok::Sym(";")) || self.is_kw("end");
            return Ok(Stmt::Raise(if bare { None } else { Some(self.expr()?) }));
        }
        if matches!(self.peek(), Tok::Sym(";")) || self.is_kw("end") || self.is_kw("else") {
            return Ok(Stmt::Empty);
        }
        for (k, s) in [("break", Stmt::Break), ("continue", Stmt::Continue), ("exit", Stmt::Exit)] {
            if self.kw(k) {
                return Ok(s);
            }
        }
        let target = self.postfix()?;
        // Some units write ": =", which DelphiScript accepts.
        if self.sym(":=") || self.sym(":") && self.sym("=") {
            return Ok(Stmt::Assign(target, self.expr()?, line));
        }
        Ok(Stmt::Expr(target, line))
    }

    fn case(&mut self) -> P<Stmt> {
        let subject = self.expr()?;
        self.need_kw("of")?;
        let mut arms = Vec::new();
        loop {
            while self.sym(";") {}
            if self.kw("end") {
                return Ok(Stmt::Case(subject, arms, None));
            }
            if self.kw("else") {
                let other = self.statements(&["end"])?;
                self.need_kw("end")?;
                return Ok(Stmt::Case(subject, arms, Some(other)));
            }
            let mut labels = Vec::new();
            loop {
                let from = self.additive()?;
                let to = if self.sym("..") { Some(self.additive()?) } else { None };
                labels.push((from, to));
                if !self.sym(",") {
                    break;
                }
            }
            self.need(":")?;
            arms.push((labels, self.statement()?));
        }
    }

    fn expr(&mut self) -> P<Expr> {
        let mut left = self.additive()?;
        loop {
            let op = match self.peek() {
                Tok::Sym(s @ ("=" | "<>" | "<" | ">" | "<=" | ">=")) => *s,
                Tok::Ident(x) if x.eq_ignore_ascii_case("in") => "in",
                _ => return Ok(left),
            };
            self.next();
            left = Expr::Binary(op, Box::new(left), Box::new(self.additive()?));
        }
    }

    fn additive(&mut self) -> P<Expr> {
        let mut left = self.term()?;
        loop {
            let op = match self.peek() {
                Tok::Sym(s @ ("+" | "-")) => *s,
                Tok::Ident(x) if x.eq_ignore_ascii_case("or") => "or",
                Tok::Ident(x) if x.eq_ignore_ascii_case("xor") => "xor",
                _ => return Ok(left),
            };
            self.next();
            left = Expr::Binary(op, Box::new(left), Box::new(self.term()?));
        }
    }

    fn term(&mut self) -> P<Expr> {
        let mut left = self.unary()?;
        loop {
            let op = match self.peek() {
                Tok::Sym(s @ ("*" | "/")) => *s,
                Tok::Ident(x) => match ["and", "div", "mod", "shl", "shr"].iter().find(|k| k.eq_ignore_ascii_case(x)) {
                    Some(k) => k,
                    None => return Ok(left),
                },
                _ => return Ok(left),
            };
            self.next();
            left = Expr::Binary(op, Box::new(left), Box::new(self.unary()?));
        }
    }

    fn unary(&mut self) -> P<Expr> {
        if self.kw("not") {
            return Ok(Expr::Unary("not", Box::new(self.unary()?)));
        }
        if self.sym("-") {
            return Ok(Expr::Unary("-", Box::new(self.unary()?)));
        }
        if self.sym("+") {
            return self.unary();
        }
        self.postfix()
    }

    fn list(&mut self, close: &str) -> P<Vec<Expr>> {
        let mut out = Vec::new();
        while !self.sym(close) {
            out.push(self.expr()?);
            if !self.sym(",") {
                self.need(close)?;
                break;
            }
        }
        Ok(out)
    }

    fn postfix(&mut self) -> P<Expr> {
        let mut e = match self.peek().clone() {
            Tok::Int(i) => { self.next(); Expr::Lit(Literal::Int(i)) }
            Tok::Float(f) => { self.next(); Expr::Lit(Literal::Float(f)) }
            Tok::Str(s) => { self.next(); Expr::Lit(Literal::str(s)) }
            Tok::Sym("(") => {
                self.next();
                let inner = self.expr()?;
                self.need(")")?;
                inner
            }
            Tok::Sym("[") => { self.next(); Expr::Set(self.list("]")?) }
            _ => {
                let name = self.ident()?;
                match name.to_ascii_lowercase().as_str() {
                    "true" => Expr::Lit(Literal::Bool(true)),
                    "false" => Expr::Lit(Literal::Bool(false)),
                    // With a number it is a 0. `Unassigned`, that is not, is a name as the others.
                    "nil" => Expr::Lit(Literal::Empty),
                    "null" => Expr::Lit(Literal::Null),
                    _ => Expr::Name(name),
                }
            }
        };
        loop {
            if self.sym(".") {
                // Members may be called like a keyword (Folder.End, Obj.To).
                let name = match self.next() {
                    Tok::Ident(x) => x,
                    _ => return self.err(t!("a member")),
                };
                e = Expr::Member(Box::new(e), name);
            } else if self.sym("(") {
                e = Expr::Call(Box::new(e), self.list(")")?);
            } else if self.sym("[") {
                e = Expr::Call(Box::new(e), self.list("]")?);
            } else {
                return Ok(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_wrong_is_said_with_the_words_of_the_code() {
        let wrong = |code: &str| parse_snippet(code).unwrap_err();
        assert_eq!(wrong("Sys.WaitProcess("), "line 1: the '(' is not closed");
        assert_eq!(wrong("a := 1;\nb := List[2 + "), "line 2: the '[' is not closed");
        assert_eq!(wrong("a := 1 +"), "line 1: a name was expected and the code ends there");
        assert_eq!(wrong("a := ) + 1"), "line 1: a name was expected and there is ')'");
        assert_eq!(parse_expression("(1 + 2").unwrap_err(), "line 1: the '(' is not closed");
        assert_eq!(parse_expression("1 2").unwrap_err(), "2 is left over at the end of the expression");
        assert!(parse_snippet("Log.Message('a (b');").is_ok() && parse_snippet("").is_ok());
    }
}
