//! Values handled by scripts and keyword tests. DelphiScript variables are all variants.

use crate::runtime::Runtime;
use std::fmt;
use std::rc::Rc;

#[derive(Clone)]
pub enum Value {
    Empty,
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// OLE date: days since 1899-12-30.
    Date(f64),
    Str(Rc<str>),
    List(Rc<Vec<Value>>),
    Obj(Rc<dyn Object>),
}

/// Why the execution of a statement was interrupted.
#[derive(Debug, Clone)]
pub enum Flow {
    /// Script exception: `try..except` can catch it.
    Error(String),
    Break,
    Continue,
    Exit,
    /// `Go to Label`, until the steps that have it.
    Jump(String),
    /// `Runner.Stop`: ends the current test, or the whole run when `all`.
    Stop { all: bool },
}

pub type Res<T> = Result<T, Flow>;

pub fn fail<T>(message: impl Into<String>) -> Res<T> {
    Err(Flow::Error(message.into()))
}

/// Anything a script can reach with a dot. DelphiScript does not tell a property from a call
/// without parentheses, so reading and calling are the same operation.
pub trait Object {
    fn describe(&self) -> String;
    fn invoke(&self, rt: &Runtime, name: &str, args: &[Value]) -> Res<Value>;
    fn assign(&self, _rt: &Runtime, name: &str, _args: &[Value], _value: Value) -> Res<()> {
        fail(format!("{}: '{}' cannot be assigned", self.describe(), name))
    }
    fn as_any(&self) -> &dyn std::any::Any;
    /// One that was looked for and is not there.
    fn is_absent(&self) -> bool {
        false
    }
    /// Whether `with` must look for this name in the object.
    fn has(&self, _name: &str) -> bool {
        false
    }
}

impl From<&openguitest_formats::syntax::Literal> for Value {
    fn from(l: &openguitest_formats::syntax::Literal) -> Value {
        use openguitest_formats::syntax::Literal;
        match l {
            Literal::Empty => Value::Empty,
            Literal::Null => Value::Null,
            Literal::Bool(b) => Value::Bool(*b),
            Literal::Int(i) => Value::Int(*i),
            Literal::Float(f) => Value::Float(*f),
            Literal::Str(s) => Value::Str(s.clone()),
        }
    }
}

impl Value {
    pub fn str(s: impl AsRef<str>) -> Value {
        Value::Str(Rc::from(s.as_ref()))
    }
    pub fn obj(o: impl Object + 'static) -> Value {
        Value::Obj(Rc::new(o))
    }
    pub fn is_empty(&self) -> bool {
        matches!(self, Value::Empty | Value::Null)
    }
    pub fn is_text(&self) -> bool {
        matches!(self, Value::Str(_))
    }
    pub fn text(&self) -> String {
        match self {
            Value::Empty | Value::Null => String::new(),
            Value::Bool(b) => if *b { "True" } else { "False" }.into(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => format_float(*f),
            Value::Date(d) => crate::dates::format_default(*d),
            Value::Str(s) => s.to_string(),
            Value::List(l) => l.iter().map(|v| v.text()).collect::<Vec<_>>().join(","),
            Value::Obj(o) if o.is_absent() => String::new(),
            Value::Obj(o) => o.describe(),
        }
    }
    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Empty => Some(0.0),
            Value::Obj(o) if o.is_absent() => Some(0.0),
            Value::Bool(b) => Some(if *b { -1.0 } else { 0.0 }),
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) | Value::Date(f) => Some(*f),
            Value::Str(s) => parse_float(s).or_else(|| money(s)),
            _ => None,
        }
    }
    pub fn to_float(&self) -> Res<f64> {
        self.number().ok_or_else(|| Flow::Error(format!("'{}' is not a number", self.text())))
    }
    pub fn to_int(&self) -> Res<i64> {
        match self {
            Value::Int(i) => Ok(*i),
            other => Ok(other.to_float()?.round_ties_even() as i64),
        }
    }
    pub fn truthy(&self) -> Res<bool> {
        match self {
            Value::Bool(b) => Ok(*b),
            Value::Empty | Value::Null => Ok(false),
            Value::Str(s) if s.eq_ignore_ascii_case("true") => Ok(true),
            Value::Str(s) if s.eq_ignore_ascii_case("false") => Ok(false),
            other => Ok(other.to_float()? != 0.0),
        }
    }
    /// Variant equality: a number and its text are the same value.
    pub fn same(&self, other: &Value) -> bool {
        use Value::*;
        // Compared with something, it is as nothing.
        if let Obj(o) = self && o.is_absent() && !matches!(other, Obj(_)) {
            return Empty.same(other);
        }
        if matches!(other, Obj(o) if o.is_absent()) && !matches!(self, Obj(_)) {
            return other.same(self);
        }
        match (self, other) {
            (Empty | Null, Empty | Null) => true,
            (Empty | Null, Str(s)) | (Str(s), Empty | Null) => s.is_empty(),
            (Str(a), Str(b)) => a == b,
            (Bool(b), Str(s)) | (Str(s), Bool(b)) => {
                s.eq_ignore_ascii_case(if *b { "true" } else { "false" }) || parse_float(s).is_some_and(|n| (n != 0.0) == *b)
            }
            (Bool(a), Bool(b)) => a == b,
            (Bool(b), n) | (n, Bool(b)) => n.number().is_some_and(|n| (n != 0.0) == *b),
            (Obj(a), Obj(b)) => Rc::ptr_eq(a, b),
            (Obj(_), _) | (_, Obj(_)) => false,
            (a, b) => match (a.number(), b.number()) {
                (Some(x), Some(y)) => x == y,
                _ => a.text() == b.text(),
            },
        }
    }
    pub fn compare(&self, other: &Value) -> Res<std::cmp::Ordering> {
        if let (Value::Str(a), Value::Str(b)) = (self, other) {
            return Ok(a.cmp(b));
        }
        Ok(self.to_float()?.total_cmp(&other.to_float()?))
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Str(s) => write!(f, "'{s}'"),
            Value::Empty => write!(f, "(empty)"),
            Value::Null => write!(f, "(nulo)"),
            other => write!(f, "{}", other.text()),
        }
    }
}

/// Spanish regional settings, like the machines where the suites run: decimal comma.
fn format_float(f: f64) -> String {
    // Fifteen figures, as TestComplete: more would show the noise of the last ones.
    let round: f64 = format!("{f:.14e}").parse().unwrap_or(f);
    // Those that are very big or very small go with their exponent: `1E+20`.
    if round != 0.0 && round.is_finite() && !(1e-5..1e15).contains(&round.abs()) {
        let said = format!("{round:e}");
        let (number, power) = said.split_once('e').unwrap_or((&said, "0"));
        let (sign, power) = power.strip_prefix('-').map_or(('+', power), |p| ('-', p));
        return format!("{}E{sign}{power:0>2}", number.replace('.', ","));
    }
    round.to_string().replace('.', ",")
}

pub fn parse_float(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || !t.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    if t.contains(',') {
        return t.replace('.', "").replace(',', ".").parse().ok();
    }
    if thousands(t) { t.replace('.', "").parse().ok() } else { t.parse().ok() }
}

/// `10.000`: a point before each group of three digits, as the program shows them. `1.5` is not that.
fn thousands(text: &str) -> bool {
    let mut groups = text.trim_start_matches(['-', '+']).split('.');
    let digits = |g: &str| g.bytes().all(|b| b.is_ascii_digit());
    let first = groups.next().is_some_and(|g| (1..=3).contains(&g.len()) && digits(g) && g != "0");
    let mut rest = groups.peekable();
    first && rest.peek().is_some() && rest.all(|g| g.len() == 3 && digits(g))
}

/// Amount as it is shown, `-1.195,66 €`: Windows takes it for a number when it converts a variant.
fn money(text: &str) -> Option<f64> {
    let plain = text.trim().strip_suffix('€')?.trim_end_matches([' ', '\u{a0}']);
    parse_float(&plain.replace('.', ""))
}
