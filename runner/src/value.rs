//! Values handled by scripts and keyword tests. DelphiScript variables are all variants.

use crate::runtime::Runtime;
use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SDECIMAL};
use windows::Win32::System::Ole::{VarBstrFromR8, VarR8FromStr};
use windows::core::{HSTRING, PCWSTR};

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
    pub fn compare(&self, other: &Value) -> Res<Ordering> {
        if let (Value::Str(a), Value::Str(b)) = (self, other) {
            return Ok(a.cmp(b));
        }
        Ok(self.to_float()?.total_cmp(&other.to_float()?))
    }
}

/// How two values that are not objects, dates nor nulls go, in the scripts of DelphiScript and in the conditions of the steps: two texts by their letters; a text with a
/// number, or with a true or a false, as what it says; and true is greater than false, but with a number it is -1. Nothing when the text does not say a number.
pub fn ranked(a: &Value, b: &Value) -> Option<Ordering> {
    use Value::{Bool, Empty, Str};
    Some(match (a, b) {
        (Str(a), Str(b)) => a.cmp(b),
        (Str(a), Empty) => (**a).cmp(""),
        (Empty, Str(b)) => "".cmp(&**b),
        (Bool(_), Bool(_) | Str(_) | Empty) | (Str(_) | Empty, Bool(_)) => yes_or_no(a)?.cmp(&yes_or_no(b)?),
        _ => {
            let (a, b) = (asked_number(a)?, asked_number(b)?);
            a.partial_cmp(&b).unwrap_or_else(|| a.total_cmp(&b))
        }
    })
}

/// Whether both are of those that `ranked` knows.
pub fn plain(a: &Value, b: &Value) -> bool {
    [a, b].iter().all(|v| matches!(v, Value::Empty | Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Str(_)))
}

/// As a number, with the texts read as Windows does.
pub fn asked_number(v: &Value) -> Option<f64> {
    if let Value::Str(s) = v { read_number(s) } else { v.number() }
}

/// As a true or a false: a number, unless it is zero, also when it is written in a text.
pub fn yes_or_no(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Str(s) if s.eq_ignore_ascii_case("true") => Some(true),
        Value::Str(s) if s.eq_ignore_ascii_case("false") => Some(false),
        v => asked_number(v).map(|n| n != 0.0),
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
    // As Windows turns a number into a text, that is what TestComplete does: fifteen figures, and with an exponent when it is too big or has more than fifteen decimals.
    unsafe { VarBstrFromR8(f, SPANISH, AS_IT_COMES) }.map_or_else(|_| f.to_string().replace('.', ","), |t| t.to_string())
}

/// Spanish of Spain.
pub const SPANISH: u32 = 0x0c0a;
/// Without what the user has changed of it: the same in every computer.
pub const AS_IT_COMES: u32 = 0x8000_0000;

/// A text that a script asks to turn into a number, as Windows does it for TestComplete: `12.5` is 125 where the point is of the thousands, and 12.5 where it is of
/// the decimals. A comma is always of the decimals, as in the numbers that are written here. `€ 1.234,50` and `1e3` are numbers too.
pub fn read_number(text: &str) -> Option<f64> {
    number_in(text, point_is_decimal())
}

fn number_in(text: &str, point_is_decimal: bool) -> Option<f64> {
    let english = point_is_decimal && text.contains('.') && !text.contains(',');
    unsafe { VarR8FromStr(&HSTRING::from(text), if english { 0x0409 } else { SPANISH }, AS_IT_COMES) }.ok()
}

/// Whether this computer writes the decimals after a point. The tests are always in Spanish.
fn point_is_decimal() -> bool {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !cfg!(test) && *SAID.get_or_init(|| {
        let mut out = [0u16; 8];
        unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SDECIMAL, Some(&mut out)) > 0 && out[0] == u16::from(b'.') }
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Each one is what TestComplete 15.86 gives with Windows in Spanish.
    #[test]
    fn texts_are_read_as_windows_does() {
        let of = |t: &str| number_in(t, false);
        assert_eq!((of("12.5"), of("12,5"), of("€ 1.234,50"), of(" 7 "), of("1e3"), of("-1"), of("9999999999")), (Some(125.0), Some(12.5), Some(1234.5), Some(7.0), Some(1000.0), Some(-1.0), Some(9999999999.0)));
        assert_eq!(["", " ", "0x1F", "$FF", "25:00", "01/02/2020", "true", "a", "a%"].map(of), [None; 9]);
        // Where the decimals go after a point, so they do here; a comma is what is written here.
        assert_eq!((number_in("12.5", true), number_in("12,5", true), number_in("1.234,50", true)), (Some(12.5), Some(12.5), Some(1234.5)));
    }

    #[test]
    fn a_number_has_an_exponent_when_its_decimals_do_not_fit() {
        let said = [1e-7, 0.0465307291666667, 1e-7f64.sqrt(), 0.134039363425926, -0.004, 0.1 + 0.2, 1e20, 1000000000000.5].map(format_float);
        assert_eq!(said, ["0,0000001", "4,65307291666667E-02", "3,16227766016838E-04", "0,134039363425926", "-0,004", "0,3", "1E+20", "1000000000000,5"]);
    }
}
