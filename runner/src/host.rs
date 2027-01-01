//! TestComplete's global objects and functions, limited to what the program suites use.

use openguitest_formats::languages::Language;
use crate::format;
use crate::spreadsheet::Sheet;
use crate::app::{self, AliasRoot};
use crate::com::ComObject;
use crate::dataset::{Connection, Dataset, Kind as Data};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use crate::{aq, dates, guard};
use std::cell::{Cell, RefCell};
use std::path::{Component, Prefix, Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Objects reachable by name from any script.
pub const GLOBALS: &[&str] = &[
    "aliases", "log", "aqstring", "aqconvert", "aqdatetime", "aqenvironment", "aqfile", "aqfilesystem", "aqobject", "aqutils",
    "aqperformance", "aqtestcase", "aqhttp", "utilities", "builtin", "sys", "project", "projectsuite", "testedapps", "keywordtests", "storages", "ado", "runner", "options",
    "hisutils", "wshshell", "tables", "namemapping", "ddt", "javaclasses", "imagerepository", "ocr", "pdf", "regions", "files", "xml", "objects", "aqhttpstatuscode", "indicator", "utils", "wmi", "win32api", "dll", "dbtables", "dotnet", "slpacker", "features",
];

/// `aqHttpStatusCode`.
const STATUS_CODES: &[(&str, i64)] = &[
    ("continue", 100), ("switchingprotocols", 101), ("ok", 200), ("created", 201), ("accepted", 202), ("nonauthoritativeinformation", 203), ("nocontent",
    204), ("resetcontent", 205), ("partialcontent", 206), ("multiplechoices", 300), ("movedpermanently", 301), ("found", 302), ("seeother", 303),
    ("notmodified", 304), ("useproxy", 305), ("unused", 306), ("temporaryredirect", 307), ("badrequest", 400), ("unauthorized", 401), ("paymentrequired",
    402), ("forbidden", 403), ("notfound", 404), ("methodnotallowed", 405), ("notacceptable", 406), ("proxyauthenticationrequired", 407),
    ("requesttimeout", 408), ("conflict", 409), ("gone", 410), ("lengthrequired", 411), ("preconditionfailed", 412), ("requestentitytoolarge", 413),
    ("requesturitoolong", 414), ("unsupportedmediatype", 415), ("requestedrangenotsatisfiable", 416), ("expectationfailed", 417), ("internalservererror",
    500), ("notimplemented", 501), ("badgateway", 502), ("serviceunavailable", 503), ("gatewaytimeout", 504), ("httpversionnotsupported", 505),
];

pub struct Global(&'static str);

/// Whether an object is one of those that a script names by itself.
pub fn is_global(o: &dyn Object) -> bool {
    o.as_any().is::<Global>()
}

/// Whether one of them has a member with that name, among those that are known.
pub fn member_known(object: &str, name: &str) -> bool {
    if object.eq_ignore_ascii_case("win32api") {
        return crate::native::has(name);
    }
    use openguitest_formats::members::{HELPERS, OBJECTS};
    HELPERS.iter().chain(OBJECTS).filter(|o| o.0.eq_ignore_ascii_case(object)).any(|o| o.1.split_whitespace().any(|m| m.eq_ignore_ascii_case(name)))
}

pub fn global(key: &str) -> Option<Value> {
    GLOBALS.iter().find(|g| **g == key).map(|g| if *g == "aliases" { Value::obj(AliasRoot) } else { Value::obj(Global(g)) })
}

pub fn constant(key: &str) -> Option<Value> {
    if key == "unassigned" {
        return Some(Value::Empty);
    }
    if key.starts_with("vt_") {
        return crate::native::TYPES.iter().find(|t| t.0 == key).map(|t| Value::Int(t.1));
    }
    let n = match key {
        "cmpequal" => 0, "cmpnotequal" => 1, "cmpgreater" => 2, "cmpless" => 3, "cmpgreaterorequal" => 4, "cmplessorequal" => 5,
        "cmpcontains" => 6, "cmpnotcontains" => 7, "cmpstartswith" => 8, "cmpnotstartswith" => 9, "cmpendswith" => 10, "cmpnotendswith" => 11,
        "cmpmatches" => 12, "cmpnotmatches" => 13, "cmpin" => 14, "cmpnotin" => 15,
        "sknoshift" => 0, "skshift" => 0x2000, "skctrl" => 0x4000, "skalt" => 0x8000,
        "cbunchecked" => 0, "cbchecked" => 1, "cbgrayed" => 2,
        "lmnone" => 0, "lmmessage" => 1, "lmwarning" => 2, "lmerror" => 3,
        "hkey_classes_root" => 0x8000_0000, "hkey_current_user" => 0x8000_0001, "hkey_local_machine" => 0x8000_0002, "hkey_users" => 0x8000_0003, "hkey_current_config" => 0x8000_0005, "aqrt_32_bit" => 0, "aqrt_64_bit" => 1,
        "adcmdtext" => 1, "rfreplaceall" => 0, "rfignorecase" => 1, "ffgeneral" => 0, "ffexponent" => 1, "fffixed" => 2, "ffnumber" => 3, "ffcurrency" => 4, "lsxml" => 0, "lshtml" => 1, "lsmht" => 2, "lszip" => 3, "lspackedhtml" => 4, "lsjunit" => 5, "lesfull" => 0, "lescurrentproject" => 1, "lescurrenttestitem" => 2,
        // The usual colours, with red in the lowest byte.
        "clblack" => 0, "clmaroon" => 0x80, "clgreen" => 0x8000, "clolive" => 0x8080, "clnavy" => 0x80_0000, "clpurple" => 0x80_0080, "clteal" => 0x80_8000, "clgray" | "cldkgray" => 0x80_8080,
        "clsilver" | "clltgray" => 0xc0_c0c0, "clred" => 0xff, "cllime" => 0xff00, "clyellow" => 0xffff, "clblue" => 0xff_0000, "clfuchsia" => 0xff_00ff, "claqua" => 0xff_ff00, "clwhite" => 0xff_ffff,
        "pmlowest" => 100, "pmlower" => 200, "pmnormal" => 300, "pmhigher" => 400, "pmhighest" => 500,
        "exceptionmessage" => return None,
        _ => return crate::ocr::CONSTANTS.iter().find(|c| c.0.eq_ignore_ascii_case(key)).map(|c| Value::Int(c.1)),
    };
    Some(Value::Int(n))
}

pub fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(Value::Empty)
}

pub fn text(args: &[Value], i: usize) -> String {
    arg(args, i).text()
}

/// A pause of the test. It is cut when its time, or that of the run, is over.
pub fn delay(rt: &Runtime, ms: i64) {
    let end = Instant::now() + Duration::from_millis(ms.max(0) as u64);
    while let Some(left) = end.checked_duration_since(Instant::now()).filter(|l| !l.is_zero()) {
        if rt.log.late() {
            break;
        }
        std::thread::sleep(left.min(Duration::from_millis(200)).min(rt.timers.next().unwrap_or(left)));
        if crate::timers::answer(rt).is_err() {
            break;
        }
    }
}

/// Functions called without an object.
pub fn function(rt: &Runtime, key: &str, a: &[Value]) -> Option<Res<Value>> {
    Some(match key {
        "exceptionmessage" => Ok(Value::str(&*rt.exception.borrow())),
        "delay" => {
            let ms = match arg(a, 0).to_int() { Ok(n) => n, Err(e) => return Some(Err(e)) };
            delay(rt, ms);
            Ok(Value::Empty)
        }
        "mkset" => Ok(Value::List(Rc::new(a.to_vec()))),
        // An empty value is zero as a number and nothing as a text.
        "inttostr" | "floattostr" if arg(a, 0).is_empty() => Ok(Value::str("0")),
        "datetimetostr" if matches!(arg(a, 0), Value::Obj(_)) => date_of(&arg(a, 0)).map(Value::Date),
        // What `EncodeDate` gives is a number.
        "datetimetostr" if matches!(arg(a, 0), Value::Float(_) | Value::Int(_)) => date_of(&arg(a, 0)).map(|d| Value::str(dates::format_default(d))),
        "inttostr" => written_whole(&arg(a, 0)),
        "vararrayhighbound" | "vararraylowbound" => match &arg(a, 0) {
            Value::List(l) => Ok(Value::Int(if key == "vararrayhighbound" { l.len() as i64 - 1 } else { 0 })),
            Value::Obj(o) if let Some(t) = o.as_any().downcast_ref::<crate::com::Table>() => a.get(1).map_or(Ok(1), Value::to_int).and_then(|n| t.side(n)).map(|s| Value::Int(if key == "vararrayhighbound" { s.1 } else { s.0 })),
            _ => fail("it is not a list of values"),
        },
        "vartostr" | "floattostr" | "datetimetostr" => Ok(Value::str(converted(&arg(a, 0)))),
        "vartype" => Ok(Value::Int(match arg(a, 0) { Value::Empty => 0, Value::Null => 1, Value::Int(_) => 3, Value::Float(_) => 5, Value::Date(_) => 7, Value::Str(_) => 8, Value::Obj(o) if o.as_any().is::<crate::com::Table>() => 0x200c, Value::Obj(_) => 9, Value::Bool(_) => 11, Value::List(_) => 0x200c })),
        "strtoint" | "vartoint" | "strtoint64" => whole_number(&arg(a, 0)),
        "strtofloat" => decimal_number(&arg(a, 0)),
        "random" => {
            // From 0 to the limit, not included; without a limit, a fraction.
            let bits = std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), std::time::Instant::now());
            match a.first().map(Value::to_int) {
                None => Ok(Value::Float((bits >> 11) as f64 / (1u64 << 53) as f64)),
                Some(Ok(n)) => Ok(Value::Int((bits % n.max(1) as u64) as i64)),
                Some(Err(e)) => Err(e),
            }
        }
        "round" => arg(a, 0).to_float().and_then(|n| in_32_bits(n.round_ties_even())),
        "randomize" => Ok(Value::Empty),
        "vartofloat" | "vartobool" | "strtotime" | "strtodatetime" | "strtodate" => return convert(key, a),
        "datetostr" => date_of(&arg(a, 0)).map(|d| Value::str(dates::format_default(d.trunc()))),
        "timetostr" => date_of(&arg(a, 0)).map(|d| { let p = dates::decode(d); Value::str(format!("{}:{:02}:{:02}", p.hour, p.minute, p.second)) }),
        "time" => Ok(Value::Date(dates::now().fract())),
        // As those of Delphi, they only know the letters of English; those that begin with `Ansi`, all of them.
        // How far the first letters that are different are, or how much longer one is.
        "comparetext" => Ok(Value::Int(apart(&text(a, 0).to_ascii_uppercase(), &text(a, 1).to_ascii_uppercase()))),
        "comparestr" => Ok(Value::Int(apart(&text(a, 0), &text(a, 1)))),
        "ansicomparetext" => Ok(Value::Int(text(a, 0).to_lowercase().cmp(&text(a, 1).to_lowercase()) as i64)),
        "ansisametext" => Ok(Value::Bool(text(a, 0).to_lowercase() == text(a, 1).to_lowercase())),
        "trimleft" => Ok(Value::str(text(a, 0).trim_start())),
        "trimright" => Ok(Value::str(text(a, 0).trim_end())),
        "succ" | "pred" => arg(a, 0).to_int().map(|n| crate::runtime::whole(n, n, if key == "succ" { n.wrapping_add(1) } else { n.wrapping_sub(1) })),
        // What has no room in 32 bits is a decimal, and does not go round.
        "sqr" => match arg(a, 0) {
            Value::Int(n) => Ok(n.checked_mul(n).filter(|r| i32::try_from(*r).is_ok()).map_or(Value::Float(n as f64 * n as f64), Value::Int)),
            v => v.to_float().map(|n| Value::Float(n * n)),
        },
        // Of these two, a whole result is a whole number.
        "exp" => arg(a, 0).to_float().map(|n| exact(n.exp())),
        "ln" | "sin" | "cos" | "arctan" => arg(a, 0).to_float().and_then(|n| match key {
            // It is not an error: less than nothing is not a number, and that of zero has no end.
            "ln" if n < 0.0 => Ok(-f64::NAN),
            "ln" if n == 0.0 => Ok(f64::NEG_INFINITY),
            "ln" => Ok(n.ln()),
            "sin" => Ok(n.sin()),
            "cos" => Ok(n.cos()),
            _ => Ok(n.atan()),
        }).map(Value::Float),
        "pi" => Ok(Value::Float(std::f64::consts::PI)),
        "isleapyear" => arg(a, 0).to_int().map(|y| Value::Bool(y % 4 == 0 && y % 100 != 0 || y % 400 == 0)),
        "incmonth" => date_of(&arg(a, 0)).and_then(|d| Ok(Value::Float(dates::add_months(d, if a.len() > 1 { arg(a, 1).to_int()? } else { 1 })))),
        "encodetime" => (|| {
            // Each one has 16 bits, and the rest is lost.
            let [hour, minute, second, thousandths] = [arg(a, 0).to_int()?, arg(a, 1).to_int()?, arg(a, 2).to_int()?, arg(a, 3).to_int()?].map(|n| i64::from(n as u16));
            if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) || !(0..1000).contains(&thousandths) {
                return fail("Invalid argument to time encode");
            }
            Ok(Value::Float((((hour * 60 + minute) * 60 + second) * 1000 + thousandths) as f64 / 86_400_000.0))
        })(),
        "strtocurr" => decimal_number(&arg(a, 0)),
        "currtostr" => Ok(Value::str(converted(&arg(a, 0)))),
        "formatfloat" => arg(a, 1).to_float().map(|n| Value::str(format::delphi_float(&text(a, 0), n))),
        "floattostrf" => (|| {
            Ok(Value::str(format::delphi_text(arg(a, 0).to_float()?, arg(a, 1).to_int()?, arg(a, 2).to_int()?, arg(a, 3).to_int()?)))
        })(),
        "lastdelimiter" => {
            let marks = text(a, 0);
            Ok(Value::Int(text(a, 1).chars().collect::<Vec<_>>().iter().rposition(|c| marks.contains(*c)).map_or(0, |i| i as i64 + 1)))
        }
        "includetrailingbackslash" | "excludetrailingbackslash" => {
            let path = text(a, 0);
            let bare = path.strip_suffix('\\').unwrap_or(&path);
            Ok(Value::str(if key.starts_with('i') { format!("{bare}\\") } else { bare.to_string() }))
        }
        "expandfilename" => io(std::path::absolute(text(a, 0)), &text(a, 0)).map(|p| Value::str(p.to_string_lossy())),
        "inttohex" => (|| {
            let n = arg(a, 0).to_int()?;
            let said = format!("{:X}", if (i64::from(i32::MIN)..0).contains(&n) { i64::from(n as u32) } else { n });
            match usize::try_from(arg(a, 1).to_int()?).unwrap_or(0) {
                0..=10_000_000 => Ok(Value::str("0".repeat((arg(a, 1).to_int()?.max(0) as usize).saturating_sub(said.len())) + &said)),
                _ => fail("Integer overflow"),
            }
        })(),
        // Only one byte: that of the euro, 8364, is not there.
        "chr" => arg(a, 0).to_int().map(|n| Value::str(char::from(n as u8).to_string())),
        "fileexists" => Ok(Value::Bool(Path::new(&text(a, 0)).is_file())),
        // Each side, with its first and its last place.
        "createvariantarray2" | "createvariantarray3" => (|| {
            let sides = if key.ends_with('2') { 2 } else { 3 };
            if a.len() != sides * 2 {
                return fail("Wrong number of parameters or invalid property assignment");
            }
            let sides = (0..sides).map(|i| Ok((arg(a, i * 2).to_int()?, arg(a, i * 2 + 1).to_int()?))).collect::<Res<Vec<_>>>()?;
            crate::com::Table::new(&sides).map(Value::obj)
        })(),
        "createvariantarray" => arg(a, 0).to_int().and_then(|from| Ok(Value::List(Rc::new(vec![Value::Empty; (arg(a, 1).to_int()? - from + 1).clamp(0, 10_000_000) as usize])))),
        "trim" => Ok(Value::str(text(a, 0).trim())),
        "lowercase" => Ok(Value::str(text(a, 0).to_ascii_lowercase())),
        "uppercase" => Ok(Value::str(text(a, 0).to_ascii_uppercase())),
        "ansilowercase" => Ok(Value::str(text(a, 0).to_lowercase())),
        "ansiuppercase" => Ok(Value::str(text(a, 0).to_uppercase())),
        "directoryexists" => Ok(Value::Bool(Path::new(&text(a, 0)).is_dir())),
        "abs" => match arg(a, 0) {
            // A decimal, also that of a whole number.
            v => v.to_float().map(|n| Value::Float(n.abs())),
        },
        "trunc" => arg(a, 0).to_float().and_then(|n| in_32_bits(n.trunc())),
        // Never `-0`.
        "int" => arg(a, 0).to_float().map(|n| Value::Float(n.trunc() + 0.0)),
        "frac" => arg(a, 0).to_float().map(|n| Value::Float(n.fract())),
        "sqrt" => arg(a, 0).to_float().map(|n| exact(if n < 0.0 { -f64::NAN } else { n.sqrt() })),
        "ord" => match arg(a, 0) {
            Value::Str(s) => Ok(Value::Int(s.chars().next().map_or(0, |c| c as i64))),
            v => v.to_int().map(Value::Int),
        },
        // Only the digits of a whole number: with decimals, a point or a space after them, the other one.
        "strtointdef" => Ok(match arg(a, 0) {
            Value::Str(s) => {
                let t = s.trim_start_matches(' ');
                let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
                let plain = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
                let n = if plain { t.parse().ok() } else if t.ends_with(|c: char| c.is_ascii_hexdigit()) { hexadecimal(t) } else { None };
                n.filter(|n| i32::try_from(*n).is_ok()).map_or_else(|| arg(a, 1), Value::Int)
            }
            v => v.to_int().map_or_else(|_| arg(a, 1), Value::Int),
        }),
        "stringreplace" => Ok(Value::str(replace(&text(a, 0), &text(a, 1), &text(a, 2), &arg(a, 3)))),
        "encodedate" => (|| {
            let (year, month, day) = (arg(a, 0).to_int()?, arg(a, 1).to_int()?, arg(a, 2).to_int()?);
            let date = dates::encode(dates::Parts { year, month: month.clamp(1, 12), day, hour: 0, minute: 0, second: 0 });
            let p = dates::decode(date);
            if (p.year, p.month, p.day) == (year, month, day) { Ok(Value::Float(date)) } else { fail("Invalid argument to date encode") }
        })(),
        "dayofweek" => date_of(&arg(a, 0)).map(|d| Value::Int((d.trunc() as i64 + 6).rem_euclid(7) + 1)),
        "format" => match arg(a, 1) {
            Value::List(l) => format::delphi(&text(a, 0), &l).map(Value::str),
            _ => fail("Format needs its values between brackets"),
        },
        "formatdatetime" => date_of(&arg(a, 1)).map(|d| Value::str(format::delphi_date(&text(a, 0), d))),
        "extractfilename" | "extractfilepath" | "extractfiledir" | "extractfiledrive" | "extractfileext" | "changefileext" => {
            let path = text(a, 0);
            let name = path.rfind(['\\', ':']).map_or(0, |i| i + 1);
            let dot = path[name..].rfind('.').map_or(path.len(), |i| name + i);
            Ok(Value::str(match key {
                "extractfilename" => path[name..].to_string(),
                "extractfilepath" => path[..name].to_string(),
                "extractfiledir" => { let folder = &path[..name]; if folder.len() > 3 { folder.trim_end_matches('\\') } else { folder }.to_string() }
                "extractfiledrive" => match path.strip_prefix("\\\\") {
                    // The one of a network: the computer and what it shares.
                    Some(rest) => format!("\\\\{}", rest.splitn(3, '\\').take(2).collect::<Vec<_>>().join("\\")),
                    None if path.get(1..2) == Some(":") => path[..2].to_string(),
                    None => String::new(),
                },
                "extractfileext" => path[dot..].to_string(),
                _ => format!("{}{}", &path[..dot], text(a, 1)),
            }))
        }
        "length" => Ok(Value::Int(text(a, 0).chars().count() as i64)),
        "copy" => slice(&text(a, 0), arg(a, 1).to_int().unwrap_or(1) - 1, arg(a, 2).to_int().unwrap_or(0)),
        "pos" => Ok(Value::Int(find(&text(a, 1), &text(a, 0), 0, true) + 1)),
        "sametext" => Ok(Value::Bool(text(a, 0).eq_ignore_ascii_case(&text(a, 1)))),
        "quotedstr" => Ok(Value::str(format!("'{}'", text(a, 0).replace('\'', "''")))),
        "getenvironmentvariable" => Ok(Value::str(environment(&text(a, 0)))),
        "now" => Ok(Value::Date(dates::now())),
        "date" => Ok(Value::Date(dates::now().floor())),
        _ => return None,
    })
}

/// `Runner.CallMethod("Unit.Routine", …)`: what it gives, and its parameters at the end.
pub fn call_method(rt: &Runtime, a: &[Value]) -> Res<(Value, Vec<Value>)> {
    let path = text(a, 0);
    let Some(r) = path.split_once('.').and_then(|(unit, name)| rt.find_routine(Some(unit), name)) else { return fail(format!("CallMethod: there is no routine '{path}'")) };
    rt.call_ref(&r, a.iter().skip(1).cloned().collect())
}

/// Members of plain values: `Items(0).Text`.
pub fn value_member(v: &Value, name: &str) -> Option<Value> {
    match name.to_ascii_lowercase().as_str() {
        "text" | "value" | "olevalue" => Some(v.clone()),
        "length" => Some(Value::Int(v.text().chars().count() as i64)),
        _ => None,
    }
}

pub fn date_of(v: &Value) -> Res<f64> {
    match v {
        Value::Date(d) | Value::Float(d) => Ok(*d),
        Value::Int(i) => Ok(*i as f64),
        // The `Date` of JavaScript is not one of ours: its text would be read as another day.
        Value::Obj(_) => fail("an object is not a date: a Date of JavaScript is not one of TestComplete, that aqDateTime makes"),
        other => dates::parse(&other.text()).ok_or_else(|| Flow::Error(format!("The string cannot be parsed: '{}' is not a date.", other.text()))),
    }
}

/// As `CompareStr` of Delphi: what goes from one letter to the other in the first difference, and how much longer one is when there is none.
fn apart(one: &str, other: &str) -> i64 {
    one.encode_utf16().zip(other.encode_utf16()).find(|(a, b)| a != b).map_or_else(|| one.encode_utf16().count() as i64 - other.encode_utf16().count() as i64, |(a, b)| i64::from(a) - i64::from(b))
}

fn slice(s: &str, start: i64, count: i64) -> Res<Value> {
    Ok(Value::str(s.chars().skip(start.max(0) as usize).take(count.max(0) as usize).collect::<String>()))
}

/// What `aqString` says of a place that is not in the text, or in the list.
const OUT_OF_RANGE: &str = "One or more arguments are out of range.";

/// A place or a count of `aqString`: a negative one is an error.
fn place(n: i64) -> Res<usize> {
    usize::try_from(n).or_else(|_| fail("Invalid negative parameters."))
}

/// 0-based position in characters, -1 when missing.
fn find(s: &str, sub: &str, from: usize, case: bool) -> i64 {
    let fold = |t: &str| -> Vec<char> { if case { t.chars().collect() } else { t.chars().flat_map(|c| c.to_lowercase()).collect() } };
    let (s, sub) = (fold(s), fold(sub));
    if sub.is_empty() || sub.len() > s.len() {
        return -1;
    }
    (from..=s.len() - sub.len()).find(|&i| s[i..i + sub.len()] == sub[..]).map_or(-1, |i| i as i64)
}

fn environment(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// Where a script really writes or deletes: in that very place, unless a folder has been given for what the tests write.
/// Then, what is out of the folder of the program goes there, under the same path.
pub fn writable(rt: &Runtime, path: &str) -> Res<PathBuf> {
    let Some(work) = &rt.config.settings.away.files else { return Ok(path.into()) };
    let clean: PathBuf = PathBuf::from(path).components().fold(PathBuf::new(), |mut acc, c| {
        match c {
            Component::ParentDir => { acc.pop(); }
            Component::CurDir => {}
            c => acc.push(c),
        }
        acc
    });
    let inside = |folder: &Path| (clean.to_string_lossy().to_lowercase() + "\\").starts_with(&(folder.to_string_lossy().trim_end_matches('\\').to_lowercase() + "\\"));
    if inside(work) || clean.is_absolute() && app::own_folders(rt).iter().any(|f| inside(f)) {
        return Ok(clean);
    }
    let mut parts = clean.components();
    match (parts.next(), parts.next()) {
        (Some(Component::Prefix(p)), Some(Component::RootDir)) if matches!(p.kind(), Prefix::Disk(_)) => {
            let to = work.join(p.as_os_str().to_string_lossy().trim_end_matches(':')).join(parts.as_path());
            if let Some(folder) = to.parent() {
                io(std::fs::create_dir_all(folder), path)?;
            }
            Ok(to)
        }
        _ => fail(format!("'{path}' is not changed: it cannot be taken to {}", work.display())),
    }
}

/// Where a file is read from: what a test wrote before, or else the path given.
pub fn readable(rt: &Runtime, path: &str) -> PathBuf {
    writable(rt, path).ok().filter(|p| p.exists()).unwrap_or_else(|| path.into())
}

/// A file that the program is going to open: a copy in the work folder, because programs also write next to
/// what they open.
pub fn lent(rt: &Runtime, path: &str) -> Res<PathBuf> {
    let from = readable(rt, path);
    if rt.config.settings.away.files.is_none() {
        return Ok(from);
    }
    let Ok(to) = writable(rt, path) else { return Ok(from) };
    if from != to && from.is_file() {
        io(std::fs::copy(&from, &to), path)?;
        return Ok(to);
    }
    Ok(from)
}

/// "My Documents" and the like, as Windows says; with a folder for what the tests write, empty ones inside it.
fn special_folder(rt: &Runtime, name: &str) -> Res<Value> {
    if let Some(w) = &rt.config.settings.away.files {
        io(std::fs::create_dir_all(w.join(name)), name)?;
        return Ok(Value::str(w.join(name).to_string_lossy()));
    }
    let Value::Obj(folders) = ComObject::create("WScript.Shell")?.get("SpecialFolders", &[])? else { return fail("Windows does not say its folders") };
    let found = folders.invoke(rt, "Item", &[Value::str(name)])?;
    if found.text().is_empty() { fail(format!("unknown special folder '{name}'")) } else { Ok(found) }
}

fn wildcard(pattern: &str, name: &str) -> bool {
    fn go(p: &[char], n: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => (0..=n.len()).any(|i| go(&p[1..], &n[i..])),
            Some('?') => !n.is_empty() && go(&p[1..], &n[1..]),
            Some(c) => n.first() == Some(c) && go(&p[1..], &n[1..]),
        }
    }
    let low = |s: &str| s.to_lowercase().chars().collect::<Vec<_>>();
    go(&low(pattern), &low(name)) || pattern.strip_suffix(".*").is_some_and(|p| go(&low(p), &low(name)))
}

pub fn matches_pattern(pattern: &str, name: &str) -> bool {
    match pattern.strip_prefix("regexp:") {
        Some(r) => regex::RegexBuilder::new(&format!("^(?:{r})$")).case_insensitive(true).build().is_ok_and(|r| r.is_match(name)),
        None => wildcard(pattern, name),
    }
}

pub fn io<T>(r: std::io::Result<T>, what: &str) -> Res<T> {
    r.map_err(|e| Flow::Error(format!("{what}: {e}")))
}

/// The value of the property in the type of the expected one, which is how TestComplete compares them: with 33, `33,06` is 33; with a true, any number but zero is true;
/// and with a text, a true is `-1`. With a date, `24/12/26` is that day. Nothing when it cannot be.
fn in_type_of(actual: &Value, expected: &Value) -> Option<Value> {
    use crate::value::{asked_number, yes_or_no};
    match (actual, expected) {
        (Value::Str(t), Value::Date(_)) => crate::dates::parse(t).map(Value::Date),
        (_, Value::Int(_)) => asked_number(actual).map(|n| Value::Int(n.round_ties_even() as i64)),
        (_, Value::Float(_)) => asked_number(actual).map(Value::Float),
        (_, Value::Bool(_)) => yes_or_no(actual).map(Value::Bool),
        (Value::Bool(b), Value::Str(_)) => Some(Value::str(if *b { "-1" } else { "0" })),
        (_, Value::Str(_)) => Some(Value::str(actual.text())),
        _ => None,
    }
}

thread_local! {
    static CALLER: Cell<Option<Language>> = const { Cell::new(None) };
}

/// While it lives, the objects are asked by a script of this language; without one, by DelphiScript or by a step. Nothing and nulls are not the same in all of them.
pub struct Caller(Option<Language>);

impl Caller {
    pub fn new(language: Option<Language>) -> Self {
        Caller(CALLER.replace(language))
    }

    pub fn is(language: Language) -> bool {
        CALLER.get() == Some(language)
    }

    /// Whether it is another language than DelphiScript.
    fn is_foreign() -> bool {
        CALLER.get().is_some()
    }
}

impl Drop for Caller {
    fn drop(&mut self) {
        CALLER.set(self.0);
    }
}

/// What Windows says when a null is given for a text or for a number.
fn no_null<T>() -> Res<T> {
    fail(windows::core::HRESULT(0x8002_0005_u32 as i32).message().trim_end())
}

/// The same as `check_condition` in a run: a regular expression that is not right is not in any text, and is an error in the log.
pub fn checked_condition(rt: &Runtime, code: i64, actual: &Value, expected: &Value, case: bool) -> Res<bool> {
    if let (12 | 13, Value::Str(pattern)) = (code, expected) && !pattern.is_empty() && !matches!(actual, Value::Null) && let Err(e) = regex::Regex::new(pattern) {
        // One that is right there, and that is not understood here: it is not known whether the text has it.
        if e.to_string().contains("not supported") {
            return fail(format!("the pattern '{pattern}' is not supported: {e}"));
        }
        wrong_expression(rt, &e.to_string());
        return Ok(code == 13);
    }
    condition(code, actual, expected, case, Caller::is_foreign())
}

fn wrong_expression(rt: &Runtime, why: &str) {
    rt.note(Level::Error, "An error occurred while creating a regular expression.", format!("Possible reason: the regular expression is incorrect. {why}").trim_end());
}

/// Comparison of `aqObject.CheckProperty` and `CompareProperty`, and of their steps. A text that cannot be as the expected one is not equal to it, and is greater.
#[cfg(test)]
pub fn check_condition(code: i64, actual: &Value, expected: &Value, case: bool) -> Res<bool> {
    condition(code, actual, expected, case, false)
}

/// `foreign` is for the languages that are not DelphiScript.
fn condition(code: i64, actual: &Value, expected: &Value, case: bool, foreign: bool) -> Res<bool> {
    let nulls = [actual, expected].map(|v| matches!(v, Value::Null));
    if nulls.contains(&true) {
        return Ok(match (foreign, code) {
            // One more value, that is only equal to itself.
            (true, 0) => nulls == [true; 2],
            (true, 1) => nulls != [true; 2],
            // With a null nothing is met, but that something is not one.
            _ => code == 1 && !nulls[0],
        });
    }
    // Nothing is a zero for a number and an empty text for a text.
    if foreign && code < 6 && matches!(expected, Value::Empty) && crate::value::plain(actual, expected) {
        let order = match actual {
            Value::Str(s) => (**s).cmp(""),
            v => v.number().unwrap_or(0.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Less),
        };
        return if matches!(actual, Value::Float(n) if n.is_nan()) { Ok(false) } else { met(code, order) };
    }
    // Only a text is looked for: with anything else no condition is met, neither one nor the opposite. `12` does not contain the number 2, and it is not that it does not contain it.
    let bare = matches!(expected, Value::Empty | Value::Int(_) | Value::Float(_) | Value::Bool(_));
    if (6..16).contains(&code) && bare {
        return Ok(false);
    }
    // An empty one is in none, nor says any, and nothing is in it.
    let blank = |v: &Value| matches!(v, Value::Str(t) if t.is_empty());
    if (6..16).contains(&code) && (blank(expected) || code > 13 && (blank(actual) || matches!(actual, Value::Empty))) {
        return Ok(code % 2 == 1);
    }
    if code > 5 && matches!((actual, expected), (Value::Bool(_), Value::Str(_))) {
        return compared(code, &in_type_of(actual, expected).unwrap_or(Value::Empty), expected, case);
    }
    if code > 5 || !crate::value::plain(actual, expected) {
        return compared(code, actual, expected, case);
    }
    // What is not a number is not equal to anything, and not even different.
    let not_one = |v: &Value| matches!(v, Value::Float(n) if n.is_nan());
    if not_one(expected) || not_one(actual) && !expected.is_text() {
        return Ok(false);
    }
    let Some(actual) = in_type_of(actual, expected) else { return Ok(code == 1 || matches!(code, 2 | 4) && !expected.is_empty()) };
    let order = match (&actual, expected) {
        // Here a true is less than a false, as -1 and 0.
        (Value::Bool(a), Value::Bool(b)) => b.cmp(a),
        (Value::Str(a), Value::Str(b)) if !case => a.to_lowercase().cmp(&b.to_lowercase()),
        _ => crate::value::ranked(&actual, expected).unwrap_or(std::cmp::Ordering::Less),
    };
    met(code, order)
}

fn met(code: i64, order: std::cmp::Ordering) -> Res<bool> {
    Ok(match code { 0 => order.is_eq(), 1 => order.is_ne(), 2 => order.is_gt(), 3 => order.is_lt(), 4 => order.is_ge(), 5 => order.is_le(), _ => return fail(format!("unknown condition {code}")) })
}

/// The condition of the steps If and While, and of those that wait for one. Neither is turned into the other: a text that is not a number is not equal to one, nor less, nor greater; and so
/// is what has no value with anything but another one without it, that is equal. A null is only different from the rest, also from an empty text.
pub fn holds(code: i64, a: &Value, b: &Value) -> Res<bool> {
    if code <= 5 && [a, b].iter().any(|v| matches!(v, Value::Null)) {
        return Ok(code == 1);
    }
    if code > 5 || !crate::value::plain(a, b) {
        return compared(code, a, b, true);
    }
    let order = if a.is_empty() != b.is_empty() { None } else { crate::value::ranked(a, b) };
    Ok(order.map_or(code == 1, |o| match code { 0 => o.is_eq(), 1 => o.is_ne(), 2 => o.is_gt(), 3 => o.is_lt(), 4 => o.is_ge(), _ => o.is_le() }))
}

/// The same with objects, dates and nulls, and the conditions of texts.
fn compared(code: i64, actual: &Value, expected: &Value, case: bool) -> Res<bool> {
    let whole = match (actual, expected) {
        (Value::Str(_), Value::Date(_)) => in_type_of(actual, expected),
        _ => None,
    }.filter(|_| code <= 5);
    let actual = whole.as_ref().unwrap_or(actual);
    let fold = |v: &Value| if case { v.text() } else { v.text().to_lowercase() };
    let equal = || if actual.is_text() && expected.is_text() { fold(actual) == fold(expected) } else { actual.same(expected) };
    Ok(match code {
        0 => equal(),
        1 => !equal(),
        2 => actual.compare(expected)?.is_gt(),
        3 => actual.compare(expected)?.is_lt(),
        4 => actual.compare(expected)?.is_ge(),
        5 => actual.compare(expected)?.is_le(),
        6 => fold(actual).contains(&fold(expected)),
        7 => !fold(actual).contains(&fold(expected)),
        8 | 9 => fold(actual).starts_with(&fold(expected)) == (code == 8),
        10 | 11 => fold(actual).ends_with(&fold(expected)) == (code == 10),
        // The pattern can be of any part of the text.
        12 | 13 => regex::RegexBuilder::new(&expected.text()).case_insensitive(!case).build().map_err(|e| Flow::Error(format!("the pattern '{}' is not right: {e}", expected.text())))?.is_match(&actual.text()) == (code == 12),
        14 | 15 => fold(expected).contains(&fold(actual)) == (code == 14),
        _ => return fail(format!("unknown condition {code}")),
    })
}

pub fn condition_name(code: i64) -> &'static str {
    ["equal to", "different from", "greater than", "less than", "greater than or equal to", "less than or equal to", "text that contains", "text that does not contain",
        "text that starts with", "text that does not start with", "text that ends with", "text that does not end with", "text that matches", "text that does not match", "text that is in", "text that is not in"]
        .get(code as usize).copied().unwrap_or("?")
}

impl Object for Global {
    fn describe(&self) -> String {
        self.0.into()
    }
    /// For `with aqString do`.
    fn has(&self, name: &str) -> bool {
        member_known(self.0, name)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn assign(&self, rt: &Runtime, name: &str, _args: &[Value], value: Value) -> Res<()> {
        match (self.0, name.to_ascii_lowercase().as_str()) {
            ("aqstring", "listseparator") => *rt.list_separator.borrow_mut() = value.text(),
            ("aqstring", "quotesymbol") => *rt.quote.borrow_mut() = value.text(),
            ("log", "enabled") => rt.log.enabled.set(value.truthy()?),
            ("sys", "clipboard") => {
                use crate::clipboard::{Content, write};
                let what = match &value {
                    Value::Obj(_) => match crate::pictures::given(rt, &value)? {
                        Some(p) => Content::Picture(crate::screen::Picture { rgb: p.rgb.clone(), ..*p }),
                        None => return fail("the clipboard takes a text or a picture"),
                    },
                    v => Content::Text(v.text()),
                };
                return write(&what).map_err(Flow::Error);
            }
            ("wmi", _) => return crate::wmi::assign(name, &value),
            ("wshshell", _) => return ComObject::create("WScript.Shell")?.assign(rt, name, _args, value),
            _ => return fail(format!("{}.{name} cannot be assigned", self.0)),
        }
        Ok(())
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        let known = match self.0 {
            "log" if low == "callstacksettings" => Some(Ok(Value::obj(CallStack))),
            "log" if low == "createpictureconfiguration" => Some(crate::pictures::configuration(a, false)),
            "log" if low == "setdefaultpictureconfiguration" => Some(crate::pictures::for_the_log(rt, a)),
            "log" => log(rt, &low, a),
            "aqstring" => string(rt, &low, a),
            "aqconvert" => convert(&low, a),
            "aqdatetime" => datetime(&low, a),
            "aqenvironment" if low == "getenvironmentvariable" => {
                // For a program of 32 bits, when it is said so, the folder of the programs is another one.
                let of_32 = a.get(1).is_some_and(|v| !v.is_empty() && !v.truthy().unwrap_or(true)) && ["ProgramFiles", "CommonProgramFiles"].iter().any(|n| n.eq_ignore_ascii_case(&text(a, 0)));
                Some(Ok(Value::str(environment(&if of_32 { format!("{}(x86)", text(a, 0)) } else { text(a, 0) }))))
            }
            "aqenvironment" | "aqperformance" | "aqtestcase" => aq::other(rt, self.0, &low, a),
            "aqfile" => aq::file(rt, &low, a),
            "aqfilesystem" => aq::file_system(rt, &low, a),
            "aqobject" if low == "checkproperty" => Some(check_property(rt, a)),
            "aqobject" if low == "compareproperty" => Some(compare_property(rt, a)),
            "aqobject" => aq::object(rt, &low, a),
            "namemapping" => rt.project.map.real(name).map(|i| Ok(Value::obj(app::Alias::real(rt, i)))),
            "aqhttpstatuscode" => STATUS_CODES.iter().find(|c| c.0 == low).map(|c| Ok(Value::Int(c.1))),
            // The texts are of the whole run, as in TestComplete: what a test leaves is still there in the next one.
            "indicator" => match (low.as_str(), a.len()) {
                ("text", 0) => Some(Ok(Value::str(rt.log.indicator.borrow().last().map_or("Playback", String::as_str)))),
                ("pushtext", 1) => Some(Ok(rt.log.point_out(|all| all.push(text(a, 0))))),
                ("poptext", 0) => Some(Ok(rt.log.point_out(|all| drop(all.pop())))),
                ("clear", 0) => Some(Ok(rt.log.point_out(Vec::clear))),
                ("hide" | "show", 0) => {
                    crate::status::with(|s| s.hidden = low == "hide");
                    Some(Ok(Value::Empty))
                }
                ("text" | "pushtext" | "poptext" | "clear" | "hide" | "show", _) => Some(fail("Invalid number of parameters.")),
                _ => None,
            },
            "aqhttp" => match low.as_str() {
                "createrequest" => Some(Ok(Value::obj(HttpRequest::new(text(a, 0), text(a, 1))))),
                "createpostrequest" => Some(Ok(Value::obj(HttpRequest::new("POST".into(), text(a, 0))))),
                "creategetrequest" => Some(Ok(Value::obj(HttpRequest::new("GET".into(), text(a, 0))))),
                _ => None,
            },
            "aqutils" if aq::has("aqutils", &low) == Some(true) && low != "delay" => aq::other(rt, "aqutils", &low, a),
            // Those of the runner, that are not those of TestComplete.
            "builtin" if low == "getord" => Some(Ok(Value::Int(text(a, 0).encode_utf16().next().unwrap_or(0).into()))),
            "builtin" if low == "paramcount" => Some(Ok(Value::Int(std::env::args_os().count() as i64 - 1))),
            "builtin" if low == "paramstr" => Some(arg(a, 0).to_int().map(|n| Value::str(usize::try_from(n).ok().and_then(|n| std::env::args_os().nth(n)).unwrap_or_default().to_string_lossy()))),
            // In all the languages, and not as the one without an object.
            "builtin" if low == "vartostr" && matches!(a, [Value::Bool(_)]) => Some(Ok(Value::str(a[0].text()))),
            "utilities" | "builtin" | "aqutils" => match low.as_str() {
                "stringreplace" => Some(Ok(Value::str(replace(&text(a, 0), &text(a, 1), &text(a, 2), &arg(a, 3))))),
                "rfreplaceall" => Some(Ok(Value::Int(0))),
                "rfignorecase" => Some(Ok(Value::Int(1))),
                _ => function(rt, &low, a),
            },
            "sys" if low == "highlightobject" => Some((|| {
                let Value::Obj(of) = arg(a, 0) else { return fail("HighlightObject needs an object") };
                let n = |what: &str| of.invoke(rt, what, &[]).and_then(|v| v.to_int()).map(|n| n as i32);
                let (left, top) = (n("ScreenLeft")?, n("ScreenTop")?);
                let at = windows::Win32::Foundation::RECT { left, top, right: left + n("Width")?, bottom: top + n("Height")? };
                let or = |i: usize, other: i64| a.get(i).filter(|v| !v.is_empty()).map_or(Ok(other), Value::to_int);
                crate::overlay::blink(at, or(1, 10)?.clamp(0, 100) as u32, or(2, 255)? as u32);
                Ok(Value::Empty)
            })()),
            "sys" => app::sys(rt, &low, a),
            "project" => match low.as_str() {
                "path" | "configpath" => Some(Ok(Value::str(format!("{}\\", rt.project.dir.display())))),
                "filename" => Some(Ok(Value::str(rt.project.dir.join(format!("{}.mds", rt.project.name)).to_string_lossy()))),
                "variables" => Some(Ok(Value::obj(Variables { suite: false }))),
                "name" => Some(Ok(Value::str(&rt.project.name))),
                "testitems" => Some(Ok(Value::obj(crate::plan::Items))),
                "logs" => Some(Ok(Value::obj(crate::plan::Logs))),
                _ => None,
            },
            "projectsuite" => match (low.as_str(), &rt.suite.file) {
                ("variables", _) => Some(Ok(Value::obj(Variables { suite: true }))),
                ("testitems", _) => Some(Ok(Value::obj(crate::plan::Projects))),
                ("path" | "configpath" | "filename", None) => Some(fail("the project is run without its suite: it has no path")),
                ("path" | "configpath", Some(f)) => Some(Ok(Value::str(format!("{}\\", f.parent().unwrap_or(Path::new("")).display())))),
                ("filename", Some(f)) => Some(Ok(Value::str(f.to_string_lossy()))),
                _ => None,
            },
            "testedapps" => crate::tested::call(rt, name, a),
            "keywordtests" => rt.project.keywords.get(&low).map(|k| Ok(Value::obj(KeywordObject(k.name.clone()))))
                .map(|k| if a.is_empty() { k } else { crate::keyword::run(rt, name, a.iter().cloned().map(Some).collect()) }),
            "storages" => crate::storage::storages(rt, &low, a),
            "ado" => match low.as_str() {
                "createconnection" => Some(ComObject::create("ADODB.Connection").map(Value::obj)),
                "createcommand" => Some(ComObject::create("ADODB.Command").map(Value::obj)),
                "createrecordset" => Some(ComObject::create("ADODB.Recordset").map(Value::obj)),
                "createadoquery" => Some(Ok(Value::obj(Dataset::new(Data::Query)))),
                "createadocommand" => Some(Ok(Value::obj(Dataset::new(Data::Command)))),
                "createadodataset" => Some(Ok(Value::obj(Dataset::new(Data::Data)))),
                "createadotable" => Some(Ok(Value::obj(Dataset::new(Data::Table)))),
                "createadostoredproc" => Some(Ok(Value::obj(Dataset::new(Data::Procedure)))),
                "createadoconnection" => Some(Connection::new().map(Value::obj)),
                _ => None,
            },
            "runner" => match low.as_str() {
                "stop" => Some(Err(Flow::Stop { all: !arg(a, 0).truthy().unwrap_or(false) })),
                // It ends as `Stop`, with an error that says why.
                "halt" => {
                    let why = arg(a, 0).text();
                    rt.log.add(Level::Error, if why.is_empty() { "Script (Test) was interrupted".into() } else { why }, "");
                    Some(Err(Flow::Stop { all: true }))
                }
                "callmethod" => Some(call_method(rt, a).map(|r| r.0)),
                "start" => Some(fail("TestComplete is already in the playing state")),
                // Somebody would have to be looking at it: with a run that nobody watches, as when it is launched from the command line, it does nothing there either.
                "pause" => Some(Ok(Value::Empty)),
                "callobjectmethodasync" => Some(match (arg(a, 0), a.get(1)) {
                    (Value::Obj(o), Some(name)) => crate::apart::call(rt, &o, &name.text(), &a[2..], None),
                    _ => fail("CallObjectMethodAsync needs an object and the name of a method"),
                }),
                "setobjectpropertyasync" => Some(match (arg(a, 0), a.len()) {
                    (Value::Obj(o), 3..) => crate::apart::call(rt, &o, &a[1].text(), &a[2..a.len() - 1], a.last().cloned()),
                    _ => fail("SetObjectPropertyAsync needs an object, the name of a property and a value"),
                }),
                _ => None,
            },
            "javaclasses" => Some(crate::classes::call(rt, name, a)),
            "imagerepository" => crate::images::set(rt, name),
            "ocr" => crate::ocr::call(rt, &low, a),
            "pdf" if low == "converttotext" => Some(crate::pdf::content(rt, &text(a, 0)).map(|c| Value::str(c.text()))),
            "pdf" if low == "gettextcontent" => Some(crate::pdf::content(rt, &text(a, 0)).map(|c| Value::str(c.given()))),
            "ddt" => crate::data::ddt(rt, &low, a),
            "options" => (low == "run").then(|| Ok(Value::obj(Options))),
            "hisutils" => match low.as_str() {
                "stopwatch" => Some(Ok(Value::obj(StopWatch::default()))),
                "regexpr" => Some(Ok(Value::obj(crate::regexpr::RegExpr::new()))),
                _ => None,
            },
            "wshshell" if low == "specialfolders" && !a.is_empty() => Some(special_folder(rt, &text(a, 0))),
            // All the rest is the one of Windows.
            "wshshell" => {
                app::finish(rt);
                Some(ComObject::create("WScript.Shell").and_then(|s| s.invoke(rt, name, a)))
            }
            "tables" => crate::keyword::table_object(rt, name),
            "dbtables" => crate::databases::table(rt, name),
            "files" => crate::keyword::files(rt, name, a),
            "xml" => crate::keyword::xmls(rt, name, a),
            "objects" => Some(crate::objects::called_by_script(rt, name, a)),
            "regions" if low == "compare" => Some(crate::pictures::compare(rt, a)),
            "wmi" => crate::wmi::call(rt, &low, a),
            "win32api" => Some(crate::native::win32(rt, name, a)),
            "dotnet" => Some(crate::net::call(rt, name, a)),
            "features" => Some(crate::scenarios::features(rt, &low, a)),
            "slpacker" => crate::packer::call(rt, &low, a),
            "dll" => crate::native::dll(rt, &low, a),
            "utils" => crate::timers::utils(rt, &low, a).or_else(|| crate::pictures::utils(&low)),
            "regions" if low == "createregioninfo" => Some((|| {
                let Value::Obj(of) = arg(a, 0) else { return fail("CreateRegionInfo needs a control") };
                let n = |i: usize| arg(a, i).to_int().map(|n| n as i32);
                Ok(Value::obj(app::Region { of, x: n(1)?, y: n(2)?, width: n(3)?, height: n(4)? }))
            })()),
            "regions" => crate::pictures::regions(rt, name, a),
            _ => None,
        };
        known.unwrap_or_else(|| fail(format!("{}.{name} is not implemented", self.0)))
    }
}

/// What a message says of how it is seen and of where it goes: its priority and its attributes from an argument on, and its folder in another one.
pub fn dress(rt: &Runtime, a: &[Value], from: usize, folder: usize) -> Res<()> {
    let mut look = match a.get(from + 1) {
        Some(Value::Obj(o)) => o.as_any().downcast_ref::<crate::events::Style>().map(|s| s.0.get()).unwrap_or_default(),
        _ => Default::default(),
    };
    let number = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Empty | Value::Null)).map(Value::to_int).transpose();
    look.priority = number(from)?.unwrap_or(300);
    let folder = number(folder)?.and_then(|n| usize::try_from(n).ok());
    rt.log.dress.set((look != Default::default() || folder.is_some()).then_some((look, folder)));
    Ok(())
}

pub fn log(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    let done = written(rt, name, a);
    // Nobody may have taken it.
    rt.log.dress.take();
    done
}

fn written(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    let level = match name {
        "message" => Level::Message,
        "event" => Level::Event,
        "warning" => Level::Warning,
        "error" => Level::Error,
        "checkpoint" => Level::Checkpoint,
        "picture" => {
            return Some(dress(rt, a, 3, 5).and_then(|_| match app::log_picture(rt, &arg(a, 0), text(a, 1), text(a, 2)) {
                // The script goes on: it was only to be looked at.
                Err(Flow::Error(m)) => {
                    rt.note(Level::Error, format!("the picture '{}' could not be kept: {m}", text(a, 1)), "");
                    Ok(Value::str(""))
                }
                r => r,
            }));
        }
        "file" => {
            return Some(dress(rt, a, 3, 5).and_then(|_| rt.note_file(&text(a, 0), text(a, 1), text(a, 2)).map(Value::str).map_err(|e| Flow::Error(format!("the file '{}' could not be kept: {e}", text(a, 0))))));
        }
        "link" => {
            return Some(dress(rt, a, 3, 5).map(|_| {
                rt.note_link(&text(a, 0), text(a, 1), text(a, 2));
                Value::Empty
            }));
        }
        // Of the kinds that somebody else adds to TestComplete there is none: it is a message.
        "custommessage" => {
            return Some(arg(a, 0).to_int().map_err(|_| Flow::Error("Parameter type mismatch".into())).and_then(|_| dress(rt, a, 3, 6)).map(|()| {
                rt.note(Level::Message, text(a, 1), text(a, 2));
                Value::Empty
            }));
        }
        "custommessagecount" => {
            return Some(match a {
                [kind, folder] => kind.to_int().and_then(|_| folder.to_int()).map(|_| Value::Int(0)).map_err(|_| Flow::Error("Parameter type mismatch".into())),
                _ => fail("Wrong number of parameters or invalid property assignment"),
            });
        }
        // It is always written as it goes.
        "savetodisk" => return Some(Ok(Value::Empty)),
        // There is no bug tracker to send it to.
        "createissuefromcurrentlog" => return Some(Ok(Value::Bool(false))),
        "appendfolder" => return Some(dress(rt, a, 2, 4).map(|_| Value::Int(rt.open_folder(&text(a, 0), &text(a, 1))))),
        // What is written goes in it only when it is chosen.
        "createfolder" => return Some(dress(rt, a, 2, 4).map(|_| Value::Int(rt.new_folder(&text(a, 0), &text(a, 1))))),
        "pushlogfolder" => {
            return Some(arg(a, 0).to_int().map(|n| {
                rt.log.enter_folder(usize::try_from(n).ok());
                Value::Empty
            }));
        }
        "poplogfolder" => {
            rt.close_folder();
            return Some(Ok(Value::Empty));
        }
        "enabled" => return Some(Ok(Value::Bool(rt.log.enabled.get()))),
        "createnewattributes" => return Some(Ok(Value::obj(crate::events::Style::default()))),
        "lockevents" | "unlockevents" => {
            let keep = if name == "unlockevents" { Ok(None) } else { a.first().map_or(Ok(20), Value::to_int).map(|n| Some(n.max(0) as usize)) };
            return Some(keep.map(|n| {
                rt.log.lock_events(n);
                Value::Empty
            }));
        }
        "path" => {
            let own = rt.log.keeper.borrow().as_ref().map(|k| k.folder().to_path_buf()).or_else(|| Some(rt.log.place_of(Path::new("x"))?.1.parent()?.parent()?.to_path_buf()));
            return Some(own.map_or_else(|| fail("this run keeps no log"), |f| Ok(Value::str(format!("{}\\", f.display())))));
        }
        "saveresultsas" => {
            return Some((|| {
                let to = writable(rt, &text(a, 0))?;
                let title = rt.suite.file.as_ref().and_then(|f| f.file_stem()).map_or_else(|| rt.project.name.clone(), |n| n.to_string_lossy().into_owned());
                let (format, scope) = (a.get(1).map_or(Ok(0), Value::to_int)?, a.get(3).map_or(Ok(0), Value::to_int)?);
                Ok(Value::Bool(match crate::report::save_as(&rt.log, &title, &to, format, scope == 2) {
                    Ok(()) => true,
                    Err(e) => {
                        rt.log.add(Level::Error, format!("the log could not be saved in '{}': {e}", to.display()), "");
                        false
                    }
                }))
            })());
        }
        _ => return counted(rt, name, a),
    };
    if let Err(e) = dress(rt, a, 2, 5) {
        return Some(Err(e));
    }
    // A picture goes with the message.
    if let Some(p) = a.get(4).filter(|p| matches!(p, Value::Obj(_)) || !p.text().is_empty()) {
        let dress = rt.log.dress.take();
        return Some(crate::pictures::given(rt, p).map(|p| {
            rt.log.dress.set(dress);
            match p {
                Some(p) => drop(rt.note_with(level, text(a, 0), text(a, 1), &p)),
                None => rt.note(level, text(a, 0), text(a, 1)),
            }
            Value::Empty
        }));
    }
    rt.note(level, text(a, 0), text(a, 1));
    Some(Ok(Value::Empty))
}

/// `Log.ErrCount`, `Log.FolderErrCount(folder)`…: how many there are in the test, or in one of its folders.
fn counted(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    use crate::report::{Entry, Link};
    let (inside, kind) = match name.strip_prefix("folder") {
        Some("count") | None => (false, name),
        Some(kind) => (true, kind),
    };
    let (file, link) = (|e: &Entry| matches!(e.link, Some(Link::File(_))), |e: &Entry| matches!(e.link, Some(Link::To(_))));
    let of = |level: Level| move |e: &Entry| e.level == level && e.link.is_none() && !e.drawn;
    let wanted: Box<dyn Fn(&Entry) -> bool> = match kind {
        "msgcount" => Box::new(of(Level::Message)),
        "evncount" => Box::new(of(Level::Event)),
        "wrncount" => Box::new(of(Level::Warning)),
        "errcount" => Box::new(of(Level::Error)),
        "checkpointcount" => Box::new(of(Level::Checkpoint)),
        "imgcount" => Box::new(|e| e.drawn),
        "filecount" if !inside => Box::new(file),
        "linkcount" if !inside => Box::new(link),
        "fileandlinkcount" if inside => Box::new(move |e| file(e) || link(e)),
        "foldercount" => Box::new(of(Level::Folder)),
        _ => return None,
    };
    let folder = if inside { arg(a, 0).to_int().map(Some) } else { a.first().map(Value::to_int).transpose() };
    Some(folder.map(|f| Value::Int(rt.log.how_many(f.filter(|n| inside || *n >= 0), wanted) as i64)))
}

fn replace(s: &str, from: &str, to: &str, flags: &Value) -> String {
    // What `MkSet` gives: in the other languages, a number with a bit for each one. `rfReplaceAll` by itself is 0, and does nothing, as in TestComplete.
    let has = |n: i64| match flags {
        Value::List(l) => l.iter().any(|v| v.same(&Value::Int(n))),
        Value::Int(all) => all >> n & 1 == 1,
        _ => false,
    };
    if from.is_empty() {
        return s.into();
    }
    if has(1) {
        let r = regex::RegexBuilder::new(&regex::escape(from)).case_insensitive(true).build().unwrap();
        return r.replacen(s, if has(0) { 0 } else { 1 }, regex::NoExpand(to)).into();
    }
    if has(0) { s.replace(from, to) } else { s.replacen(from, to, 1) }
}

fn string(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    // The values that `Format` writes may be anything.
    if Caller::is_foreign() && a.iter().take(if name == "format" { 1 } else { a.len() }).any(|v| matches!(v, Value::Null)) {
        return Some(no_null());
    }
    let s = text(a, 0);
    let int = |i: usize, default: i64| a.get(i).map_or(Ok(default), |v| v.to_int());
    let case = |i: usize| a.get(i).map_or(Ok(true), |v| v.truthy());
    let list = || -> Vec<String> { s.split(rt.list_separator.borrow().as_str()).map(String::from).collect() };
    let run = || -> Res<Value> {
        Ok(match name {
            "getlength" => Value::Int(s.chars().count() as i64),
            "find" => Value::Int(find(&s, &text(a, 1), place(int(2, 0)?)?, case(3)?)),
            // aqString.Contains is case-insensitive unless told otherwise, and returns a position too.
            "contains" => Value::Int(find(&s, &text(a, 1), place(int(2, 0)?)?, a.get(3).map_or(Ok(false), |v| v.truthy())?)),
            "compare" => {
                let (x, y) = if case(2)? { (s.clone(), text(a, 1)) } else { (s.to_lowercase(), text(a, 1).to_lowercase()) };
                Value::Int(x.cmp(&y) as i64)
            }
            "trim" => match int(1, 3)? {
                1 => Value::str(s.trim_start()),
                2 => Value::str(s.trim_end()),
                _ => Value::str(s.trim()),
            },
            "stleading" => Value::Int(1),
            "sttrailing" => Value::Int(2),
            "stall" => Value::Int(3),
            "substring" => {
                let (from, count) = (place(int(1, 0)?)?, place(int(2, i64::MAX)?)?);
                // Of nothing, nothing, wherever it is.
                if count > 0 && from >= s.chars().count() {
                    return fail(OUT_OF_RANGE);
                }
                Value::str(s.chars().skip(from).take(count).collect::<String>())
            }
            "remove" => {
                let (from, count) = (place(int(1, 0)?)?, place(int(2, 0)?)?);
                if from >= s.chars().count() {
                    return fail(OUT_OF_RANGE);
                }
                Value::str(s.chars().take(from).chain(s.chars().skip(from.saturating_add(count))).collect::<String>())
            }
            "replace" => Value::str(replace(&s, &text(a, 1), &text(a, 2), &Value::List(Rc::new(if case(3)? { vec![Value::Int(0)] } else { vec![Value::Int(0), Value::Int(1)] })))),
            "concat" => Value::str(s.clone() + &text(a, 1)),
            "format" => format::printf(&s, a.get(1..).unwrap_or(&[]))?,
            "toupper" => Value::str(s.to_uppercase()),
            "tolower" => Value::str(s.to_lowercase()),
            "listseparator" => Value::str(&*rt.list_separator.borrow()),
            "addlistitem" | "changelistitem" | "deletelistitem" => {
                let (mut all, change) = (if s.is_empty() { vec![] } else { list() }, name != "addlistitem");
                let at = if name == "deletelistitem" { int(1, 0)? } else { int(2, if change { 0 } else { -1 })? };
                let at = if !change && at == -1 { all.len() } else { usize::try_from(at).unwrap_or(usize::MAX) };
                if at >= all.len() + usize::from(!change) {
                    return fail(OUT_OF_RANGE);
                }
                match name {
                    "addlistitem" => all.insert(at, text(a, 1)),
                    "changelistitem" => all[at] = text(a, 1),
                    _ => drop(all.remove(at)),
                }
                Value::str(all.join(&rt.list_separator.borrow()))
            }
            "findlast" => {
                let (mut at, mut from) = (-1, 0);
                while let n @ 0.. = find(&s, &text(a, 1), from, case(2)?) {
                    (at, from) = (n, n as usize + 1);
                }
                Value::Int(at)
            }
            "getchar" => match s.chars().nth(place(int(1, 0)?)?) {
                Some(c) => Value::str(c.to_string()),
                None => return fail(OUT_OF_RANGE),
            },
            "insert" => {
                let at = place(int(2, 0)?)?;
                if at > s.chars().count() {
                    return fail(OUT_OF_RANGE);
                }
                Value::str(s.chars().take(at).chain(text(a, 1).chars()).chain(s.chars().skip(at)).collect::<String>())
            }
            "quotesymbol" => Value::str(&*rt.quote.borrow()),
            // One that has them already is as it was.
            "quote" => {
                let q = rt.quote.borrow();
                let has = s.strip_prefix(q.as_str()).is_some_and(|t| t.ends_with(q.as_str()));
                Value::str(if has { s.clone() } else { format!("{q}{s}{q}") })
            }
            "unquote" => {
                let q = rt.quote.borrow();
                Value::str(s.strip_prefix(q.as_str()).and_then(|t| t.strip_suffix(q.as_str())).unwrap_or(&s))
            }
            "strmatches" => match crate::atl::matches(&s, &text(a, 1)).map_err(|e| Flow::Error(format!("aqString.StrMatches: {e}")))? {
                Some(is) => Value::Bool(is),
                None => {
                    wrong_expression(rt, "");
                    Value::Bool(false)
                }
            },
            "getlistlength" => Value::Int(if s.is_empty() { 0 } else { list().len() as i64 }),
            "getlistitem" => match usize::try_from(int(1, 0)?).ok().and_then(|n| list().into_iter().nth(n)) {
                Some(x) => Value::str(x),
                None => return fail(OUT_OF_RANGE),
            },
            _ => return Err(Flow::Continue),
        })
    };
    match run() {
        Err(Flow::Continue) => None,
        r => Some(r),
    }
}

/// `0x10` is also a whole number.
fn hexadecimal(text: &str) -> Option<i64> {
    i64::from_str_radix(text.trim().strip_prefix("0x").or_else(|| text.trim().strip_prefix('$'))?, 16).ok()
}

/// As TestComplete turns a value into a text: `true`, though in the log it is `True`.
fn converted(v: &Value) -> String {
    if let Value::Bool(b) = v { b.to_string() } else { v.text() }
}

/// `StrToInt` and the others like it, of a text: `$1F` and `0x1F` too. An empty one is an error; an empty value, a zero.
fn whole_number(v: &Value) -> Res<Value> {
    match v {
        Value::Str(s) if let Some(n) = hexadecimal(s) => Ok(Value::Int(n)),
        Value::Str(_) => decimal_number(v)?.to_int().map(Value::Int),
        v => v.to_int().map(Value::Int),
    }
}

/// `StrToFloat` and the others like it.
fn decimal_number(v: &Value) -> Res<Value> {
    match v {
        Value::Str(s) => crate::value::read_number(s).map_or_else(|| fail(format!("'{s}' is not a number")), |n| Ok(Value::Float(n))),
        v => v.to_float().map(Value::Float),
    }
}

/// `IntToStr`: what it is given is turned into a whole number before, also a text, and what is not one is an error.
fn written_whole(v: &Value) -> Res<Value> {
    match v {
        Value::Null => Ok(0),
        Value::Str(s) => crate::value::read_number(s).map_or_else(|| fail(format!("Parameter type mismatch: '{s}' is not a number")), |n| Value::Float(n).to_int()),
        Value::List(_) | Value::Obj(_) => return Ok(Value::str(converted(v))),
        v => v.to_int(),
    }.map(|n| Value::str(n.to_string()))
}

/// A whole number when it is one and has room in 32 bits, and a decimal when not.
fn exact(n: f64) -> Value {
    if n.fract() == 0.0 && i32::try_from(n as i64).is_ok() { Value::Int(n as i64) } else { Value::Float(n) }
}

/// What `Round` and `Trunc` give: it goes round in 32 bits.
fn in_32_bits(n: f64) -> Res<Value> {
    if n.is_finite() { Ok(Value::Int((n as i64 as i32).into())) } else { fail("Invalid floating point operation") }
}

fn convert(name: &str, a: &[Value]) -> Option<Res<Value>> {
    let v = arg(a, 0);
    Some(match name {
        "datetimetostr" if matches!(v, Value::Obj(_)) => date_of(&v).map(Value::Date),
        "datetimetostr" if matches!(v, Value::Float(_) | Value::Int(_)) => date_of(&v).map(|d| Value::str(dates::format_default(d))),
        "inttostr" if Caller::is_foreign() && matches!(v, Value::Null) => no_null(),
        "inttostr" => written_whole(&v),
        // As each language writes them.
        "vartostr" if matches!(CALLER.get(), Some(Language::VBScript | Language::Python)) => Ok(Value::str(v.text())),
        // Only of a text or of a number.
        "strtofloat" if Caller::is_foreign() && matches!(v, Value::Bool(_) | Value::Empty) => fail("The argument is not a number."),
        "vartobool" if Caller::is_foreign() && matches!(v, Value::Null) => fail("The argument cannot be converted."),
        "vartostr" | "floattostr" | "datetimetostr" => Ok(Value::str(converted(&v))),
        "vartoint" | "strtoint" | "strtoint64" => whole_number(&v),
        "vartofloat" | "strtofloat" | "strtocurrency" => decimal_number(&v),
        "vartobool" => v.truthy().map(Value::Bool),
        "vartodatetime" => date_of(&v).map(Value::Date),
        // The first one is only the day, and the last one only the time.
        "strtodate" | "strtodatetime" | "strtotime" => match &v {
            Value::Str(s) => dates::read(s).map_or_else(|| fail(format!("The string cannot be parsed: '{s}' is not a {}.", if name == "strtotime" { "time" } else { "date" })), Ok),
            v => date_of(v),
        }.map(|d| Value::Date(match name { "strtodate" => d.trunc(), "strtotime" => d.fract().abs(), _ => d })),
        "timeintervaltostr" => date_of(&v).map(|d| {
            let n = (d.abs() * 86400.0).round() as i64;
            Value::str(format!("{}:{:02}:{:02}:{:02}", n / 86400, n / 3600 % 24, n / 60 % 60, n % 60))
        }),
        // What is left in nothing is an error there, and also zero.
        "currencytostr" => v.to_float().and_then(|n| if n.abs() < 0.005 { fail("The parameter is incorrect.") } else { format::currency(n, -1, -2, -2, -2) }).map(Value::str),
        "currencytoformatstr" => (|| {
            let of = |i: usize| arg(a, i).to_int();
            if a.len() != 5 {
                return fail("Invalid number of parameters.");
            }
            format::currency(v.to_float()?, of(1)?, of(2)?, of(3)?, of(4)?).map(Value::str)
        })(),
        "datetimetoformatstr" => date_of(&v).and_then(|d| format::strftime(d, &text(a, 1))).map(Value::str),
        _ => return None,
    })
}

fn datetime(name: &str, a: &[Value]) -> Option<Res<Value>> {
    let add = |unit: f64| date_of(&arg(a, 0)).and_then(|d| Ok(Value::Date(dates::after(dates::passed(d) + arg(a, 1).to_float()? * unit))));
    let part = |f: fn(dates::Parts) -> i64| date_of(&arg(a, 0)).map(|d| Value::Int(f(dates::decode(d))));
    Some(match name {
        "now" => Ok(Value::Date(dates::now())),
        "today" => Ok(Value::Date(dates::now().floor())),
        // A whole number: one and a half are two.
        "adddays" => date_of(&arg(a, 0)).and_then(|d| Ok(Value::Date(dates::after(dates::passed(d) + arg(a, 1).to_int()? as f64)))),
        "addhours" => add(1.0 / 24.0),
        "addminutes" => add(1.0 / 1440.0),
        "addseconds" => add(1.0 / 86400.0),
        "addmonths" => date_of(&arg(a, 0)).and_then(|d| Ok(Value::Date(dates::add_months(d, arg(a, 1).to_int()?)))),
        "getyear" => part(|p| p.year),
        "getmonth" => part(|p| p.month),
        "getday" => part(|p| p.day),
        "gethours" => part(|p| p.hour),
        "getminutes" => part(|p| p.minute),
        "getseconds" => part(|p| p.second),
        // From 1, that is Sunday.
        "getdayofweek" => date_of(&arg(a, 0)).map(|d| Value::Int((d.trunc() as i64 - 1).rem_euclid(7) + 1)),
        "getdayofyear" => date_of(&arg(a, 0)).map(|d| Value::Int((d.trunc() - dates::encode(dates::Parts { month: 1, day: 1, hour: 0, minute: 0, second: 0, ..dates::decode(d) })) as i64 + 1)),
        "isleapyear" => arg(a, 0).to_int().map(|y| Value::Bool(y % 4 == 0 && y % 100 != 0 || y % 400 == 0)),
        "time" => Ok(Value::Date(dates::now().fract())),
        "timeinterval" => date_of(&arg(a, 0)).and_then(|x| Ok(Value::Date((dates::passed(x) - dates::passed(date_of(&arg(a, 1))?)).abs()))),
        // To the second: the rest is lost when they are written.
        "compare" => date_of(&arg(a, 0)).and_then(|x| Ok(Value::Int(((dates::passed(x) - dates::passed(date_of(&arg(a, 1))?)) * 86400.0).round().partial_cmp(&0.0).map_or(0, |o| o as i64)))),
        "addtime" => (|| {
            let n = |i: usize| arg(a, i).to_int();
            Ok(Value::Date(dates::after(dates::passed(date_of(&arg(a, 0))?) + n(1)? as f64 + (n(2)? * 3600 + n(3)? * 60 + n(4)?) as f64 / 86400.0)))
        })(),
        "setdateelements" | "setdatetimeelements" | "settimeelements" => (|| {
            let n: Vec<i64> = a.iter().map(Value::to_int).collect::<Res<_>>()?;
            let at = |i: usize| n.get(i).copied().unwrap_or(0);
            let (day, time) = match name { "settimeelements" => (None, 0), _ => (Some((at(0), at(1), at(2))), 3) };
            let (hour, minute, second) = if name == "setdateelements" { (0, 0, 0) } else { (at(time), at(time + 1), at(time + 2)) };
            if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) {
                return fail("One or more arguments are out of range.");
            }
            let Some((year, month, day)) = day else { return Ok(Value::Date((hour * 3600 + minute * 60 + second) as f64 / 86400.0)) };
            if !(100..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
                return fail("One or more arguments are out of range.");
            }
            let p = dates::Parts { year, month, day, hour, minute, second };
            // The 31st of February would be another day.
            if (1..=12).contains(&month) && dates::decode(dates::encode(p)) == p { Ok(Value::Date(dates::encode(p))) } else { fail("The input value is an invalid date or time.") }
        })(),
        _ => return None,
    })
}

fn check_property(rt: &Runtime, a: &[Value]) -> Res<Value> {
    let Value::Obj(o) = arg(a, 0) else { return fail("CheckProperty on something that is not an object") };
    let property = text(a, 1);
    let Some(actual) = crate::absent::checked(rt, &o, &property)? else { return Ok(Value::Bool(false)) };
    let (code, expected) = (arg(a, 2).to_int()?, arg(a, 3));
    let case = a.get(4).map_or(Ok(true), |v| v.truthy())?;
    let ok = checked_condition(rt, code, &actual, &expected, case)?;
    rt.log.as_testcomplete(|| crate::said::property(&property, code, &expected, case, ok));
    report_check(rt, ok, &format!("{}.{property}", crate::app::shown(rt, &*o)), code, &actual, &expected, Level::Checkpoint);
    Ok(Value::Bool(ok))
}

/// Whether true and false are written in small letters in the log, by the language of the project.
pub fn small(rt: &Runtime) -> bool {
    !rt.project.units.values().filter_map(|u| u.foreign.as_ref()).any(|f| matches!(f.language, Language::VBScript | Language::Python))
}

/// The same with a value. Unless it is said, one that is not as it had to be is only a warning.
fn compare_property(rt: &Runtime, a: &[Value]) -> Res<Value> {
    let (actual, code, expected) = (arg(a, 0), arg(a, 1).to_int()?, arg(a, 2));
    // Of two numbers, only which one is greater.
    if code > 5 && [&actual, &expected].iter().all(|v| matches!(v, Value::Int(_) | Value::Float(_))) {
        rt.log.add(Level::Error, "The specified operation cannot be performed. See Details for additional information.", format!("{actual:?} and {expected:?} are numbers, and they cannot be compared as texts"));
        return Ok(Value::Bool(false));
    }
    let ok = checked_condition(rt, code, &actual, &expected, a.get(3).map_or(Ok(true), |v| v.truthy())?)?;
    let level = [Level::Message, Level::Message, Level::Warning, Level::Error].get(a.get(4).map_or(Ok(2), Value::to_int)? as usize).copied().unwrap_or(Level::Warning);
    rt.log.as_testcomplete(|| crate::said::compared(code, &actual, &expected, ok, small(rt)));
    if ok {
        report_check(rt, ok, "value", code, &actual, &expected, Level::Message);
    } else {
        rt.note(level, format!("value is {actual:?} and should be {} {expected:?}", condition_name(code)), "");
    }
    Ok(Value::Bool(ok))
}

pub fn report_check(rt: &Runtime, ok: bool, what: &str, code: i64, actual: &Value, expected: &Value, good: Level) {
    if ok {
        // Right, but it is not what is seen on the screen.
        let whole = in_type_of(actual, expected).filter(|w| code <= 5 && matches!((w, actual), (Value::Int(_), Value::Str(_) | Value::Float(_))) && !w.same(actual)).map_or(String::new(), |_| format!(" (it is {actual:?}; compared as a whole number)"));
        rt.note(good, format!("{what} {} {expected:?}{whole}", condition_name(code)), "");
    } else {
        rt.note(Level::Error, format!("{what} is {actual:?} and should be {} {expected:?}", condition_name(code)), "");
    }
}

/// What a new variable of a type has.
fn empty_variable(name: &str, kind: &str) -> Value {
    match kind.to_ascii_lowercase().as_str() {
        "table" => Value::obj(crate::data::TableVariable::default()),
        "password" => crate::secret::Password::given(name, String::new()),
        "string" => Value::str(""),
        "integer" => Value::Int(0),
        "double" => Value::Float(0.0),
        "boolean" => Value::Bool(false),
        _ => Value::Empty,
    }
}

/// How TestComplete calls the type of a variable. It is known by what it has.
fn type_of_variable(v: &Value) -> &'static str {
    match v {
        Value::Int(_) => "Integer",
        Value::Float(_) | Value::Date(_) => "Double",
        Value::Bool(_) => "Boolean",
        Value::Str(_) => "String",
        Value::Obj(o) if o.as_any().is::<crate::data::TableVariable>() => "Table",
        v if crate::secret::is(v) => "Password",
        _ => "Object",
    }
}

/// Those of the project, or those of its suite.
struct Variables {
    suite: bool,
}

impl Variables {
    fn all<'a>(&self, rt: &'a Runtime) -> &'a RefCell<std::collections::HashMap<String, Value>> {
        if self.suite { &rt.suite.variables } else { &rt.variables }
    }

    /// Their names: first the declared ones, in their order, and then those added while running.
    fn names(&self, rt: &Runtime) -> Vec<String> {
        let declared = if self.suite { &rt.suite.declared } else { &rt.project.variables };
        let now = self.all(rt).borrow();
        let mut out: Vec<String> = declared.iter().map(|d| d.0.clone()).filter(|n| now.contains_key(&n.to_lowercase())).collect();
        let mut added: Vec<String> = now.keys().filter(|k| !out.iter().any(|n| n.to_lowercase() == **k)).cloned().collect();
        added.sort();
        out.extend(added);
        out
    }

    /// The one that is asked for by its name, or by its number from 0.
    fn asked(&self, rt: &Runtime, which: &Value) -> Res<String> {
        let names = self.names(rt);
        let found = match which {
            Value::Int(_) | Value::Float(_) => usize::try_from(which.to_int()?).ok().and_then(|i| names.get(i)),
            _ => names.iter().find(|n| n.eq_ignore_ascii_case(&which.text())),
        };
        found.cloned().ok_or_else(|| self.missing(&which.text()))
    }

    fn missing(&self, name: &str) -> Flow {
        Flow::Error(format!("the {} variable '{name}' does not exist", if self.suite { "suite" } else { "project" }))
    }
}

impl Object for Variables {
    fn describe(&self) -> String {
        if self.suite { "ProjectSuite.Variables" } else { "Project.Variables" }.into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let key = text(a, 0).to_lowercase();
        match name.to_ascii_lowercase().as_str() {
            "getvariablename" => return self.asked(rt, &Value::Int(arg(a, 0).to_int()?)).map(Value::str),
            "getvariabletype" => {
                let name = self.asked(rt, &arg(a, 0))?;
                return Ok(Value::str(type_of_variable(&self.all(rt).borrow()[&name.to_lowercase()])));
            }
            // One that a script has added has neither.
            what @ ("getvariabledescription" | "getvariablecategory") => {
                let name = self.asked(rt, &arg(a, 0))?.to_lowercase();
                let notes = if self.suite { &rt.suite.notes } else { &rt.project.notes };
                return Ok(Value::str(notes.get(&name).map(|n| if what == "getvariabledescription" { &*n.0 } else { &*n.1 }).unwrap_or_default()));
            }
            "getvariabledefaultvalue" => {
                let name = self.asked(rt, &arg(a, 0))?;
                let declared = if self.suite { &rt.suite.declared } else { &rt.project.variables };
                let first = declared.iter().find(|d| d.0.eq_ignore_ascii_case(&name)).map(|d| crate::data::original(&d.1));
                return Ok(first.unwrap_or_else(|| empty_variable(&name, type_of_variable(&self.all(rt).borrow()[&name.to_lowercase()]))));
            }
            _ => {}
        }
        let mut vars = self.all(rt).borrow_mut();
        match name.to_ascii_lowercase().as_str() {
            "variableexists" => Ok(Value::Bool(vars.contains_key(&key))),
            "removevariable" => Ok(Value::Bool(vars.remove(&key).is_some())),
            "addvariable" => {
                // As TestComplete: it has to be removed before.
                if vars.contains_key(&key) {
                    return fail(format!("there is already a variable called '{}'", text(a, 0)));
                }
                vars.insert(key, empty_variable(&text(a, 0), &text(a, 1)));
                Ok(Value::Empty)
            }
            "variablecount" => Ok(Value::Int(vars.len() as i64)),
            "variablebyname" => vars.get(&key).cloned().ok_or_else(|| self.missing(&key)),
            other => vars.get(other).cloned().ok_or_else(|| self.missing(name)),
        }
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        let key = if name.eq_ignore_ascii_case("variablebyname") { text(a, 0) } else { name.into() };
        crate::secret::put(&mut self.all(rt).borrow_mut(), key.to_lowercase(), value);
        Ok(())
    }
}

/// `KeywordTests.X`: run it, or reach the parameters and variables of the one in progress.
struct KeywordObject(String);

impl Object for KeywordObject {
    fn describe(&self) -> String {
        format!("KeywordTests.{}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "run" | "item" => crate::keyword::run(rt, &self.0, a.iter().cloned().map(Some).collect()),
            "parameters" => Ok(Value::obj(FrameValues { test: self.0.clone(), params: true })),
            "variables" => Ok(Value::obj(FrameValues { test: self.0.clone(), params: false })),
            _ => fail(format!("{} has no '{name}'", self.describe())),
        }
    }
}

struct FrameValues {
    test: String,
    params: bool,
}

impl Object for FrameValues {
    fn describe(&self) -> String {
        format!("KeywordTests.{}.{}", self.test, if self.params { "Parameters" } else { "Variables" })
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let key = name.to_lowercase();
        if !self.params && key == "getvariabledefaultvalue" && let Some(test) = rt.project.keywords.get(&self.test.to_lowercase()) {
            // By its name or, as those of the project, by its number.
            let which = arg(a, 0);
            let found = match &which {
                Value::Int(_) | Value::Float(_) => usize::try_from(which.to_int()?).ok().and_then(|i| test.variables.get(i)),
                _ => test.variables.iter().find(|(n, _)| n.eq_ignore_ascii_case(&which.text())),
            };
            return found.map(|(_, v)| crate::data::original(v)).ok_or_else(|| Flow::Error(format!("{} has no '{}'", self.describe(), which.text())));
        }
        let frames = rt.keyword_frames.borrow();
        let frame = frames.iter().rev().find(|f| f.test.eq_ignore_ascii_case(&self.test));
        let found = frame.and_then(|f| if self.params { f.params.get(&key) } else { f.variables.get(&key) }).cloned();
        // Outside its execution, a test only offers its default values.
        found.or_else(|| {
            let test = rt.project.keywords.get(&self.test.to_lowercase())?;
            let list = if self.params { &test.params } else { &test.variables };
            list.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone())
        }).ok_or_else(|| Flow::Error(format!("{} has no '{name}'", self.describe())))
    }
    fn assign(&self, rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        let mut frames = rt.keyword_frames.borrow_mut();
        let Some(f) = frames.iter_mut().rev().find(|f| f.test.eq_ignore_ascii_case(&self.test)) else {
            return fail(format!("{} is not running", self.test));
        };
        crate::secret::put(if self.params { &mut f.params } else { &mut f.variables }, name.to_lowercase(), value);
        Ok(())
    }
}

/// When it began, and what it had until it was stopped.
#[derive(Default)]
struct StopWatch(Cell<Option<Instant>>, Cell<Duration>);

impl Object for StopWatch {
    fn describe(&self) -> String {
        "StopWatch".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let elapsed = self.1.get() + self.0.get().map_or(Duration::ZERO, |s| s.elapsed());
        match name.to_ascii_lowercase().as_str() {
            "start" => {
                self.1.set(Duration::ZERO);
                self.0.set(Some(Instant::now()));
                Ok(Value::Empty)
            }
            "stop" => {
                self.0.set(None);
                self.1.set(elapsed);
                Ok(Value::Int(elapsed.as_millis() as i64))
            }
            "split" => Ok(Value::Int(elapsed.as_millis() as i64)),
            "reset" => {
                self.0.set(None);
                self.1.set(Duration::ZERO);
                Ok(Value::Empty)
            }
            "tostring" => {
                let s = elapsed.as_secs();
                Ok(Value::str(format!("{:02}:{:02}:{:02}.{:03}", s / 3600, s / 60 % 60, s % 60, elapsed.subsec_millis())))
            }
            _ => fail(format!("StopWatch has no '{name}'")),
        }
    }
}

/// `Options.Run`. `Timeout` is the longest wait for a control, and `Delay`, the pause after each action, in milliseconds. The others are kept, and
/// change nothing.
struct Options;

/// `Log.CallStackSettings`: which messages keep who called whom. What a test changes is only for it.
struct CallStack;

const STACKS: [&str; 8] = ["enablestackoncheckpoint", "enablestackonerror", "enablestackonevent", "enablestackonfile", "enablestackonimage", "enablestackonlink", "enablestackonmessage", "enablestackonwarning"];

impl Object for CallStack {
    fn describe(&self) -> String {
        "Log.CallStackSettings".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        if !STACKS.contains(&&*low) {
            return fail(format!("{} has no '{name}'", self.describe()));
        }
        Ok(rt.options.borrow().get(&low).cloned().unwrap_or(Value::Bool(low == "enablestackonerror")))
    }
    fn assign(&self, rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        let low = name.to_ascii_lowercase();
        if !STACKS.contains(&&*low) {
            return fail(format!("{} has no '{name}'", self.describe()));
        }
        rt.options.borrow_mut().insert(low, Value::Bool(value.truthy()?));
        Ok(())
    }
}

/// What a test has changed of them does not reach the next one.
pub fn forget_stacks(rt: &Runtime) {
    rt.options.borrow_mut().retain(|k, _| !STACKS.contains(&&**k));
}

/// Those that TestComplete has, with what they are in a new project.
const RUN: [(&str, Value); 9] = [
    ("casesensitive", Value::Bool(false)), ("clickonbutton", Value::Bool(true)), ("errordialog", Value::Bool(true)), ("ignoreoverwindow", Value::Bool(false)), ("pressenter", Value::Bool(true)),
    ("pressesc", Value::Bool(true)), ("sendwmclose", Value::Bool(true)), ("stoponunexpwindow", Value::Bool(false)), ("objectsearchstrategy", Value::Empty),
];

impl Object for Options {
    fn describe(&self) -> String {
        "Options.Run".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        if let Some(v) = rt.options.borrow().get(&low) {
            return Ok(v.clone());
        }
        let playback = rt.config.playback.unwrap_or_default();
        Ok(match low.as_str() {
            "timeout" => Value::Int(rt.config.auto_wait.get().as_millis() as i64),
            "delay" => Value::Int(playback.delay.as_millis() as i64),
            "ignoreoverwindow" => Value::Bool(playback.ignore_overlapping),
            "stoponunexpwindow" => Value::Bool(playback.stop_unexpected),
            "objectsearchstrategy" => Value::str("Breadth-first"),
            _ => return RUN.iter().find(|r| r.0 == low).map(|r| r.1.clone()).ok_or_else(|| Flow::Error(format!("Options.Run has no '{name}'"))),
        })
    }
    fn assign(&self, rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        let low = name.to_ascii_lowercase();
        match low.as_str() {
            "timeout" => rt.config.auto_wait.set(Duration::from_millis(value.to_int()?.max(0) as u64)),
            // The name of one of them, and nothing else. Here a control is found by the program itself: it changes nothing.
            "objectsearchstrategy" => {
                let known = ["Depth-first", "Breadth-first"].into_iter().find(|n| n.eq_ignore_ascii_case(&value.text()));
                let Some(known) = known else { return fail(format!("Object search strategy\r\nUnable to apply the \"{}\" value.\r\n\r\nPossible values: \"Depth-first\", \"Breadth-first\"", value.text())) };
                rt.options.borrow_mut().insert(low, Value::str(known));
            }
            "delay" => {
                value.to_int()?;
                rt.options.borrow_mut().insert(low, value);
            }
            _ if RUN.iter().any(|r| r.0 == low) => {
                rt.log.add(Level::Warning, format!("Options.Run.{name} := {value:?} is ignored"), "");
                rt.options.borrow_mut().insert(low, value);
            }
            _ => return fail(format!("Options.Run has no '{name}'")),
        }
        Ok(())
    }
}

pub struct HttpRequest {
    method: String,
    url: String,
    headers: RefCell<Vec<(String, String)>>,
    /// To know the address, to connect, to send and to receive, in milliseconds.
    timeouts: RefCell<Option<Vec<Value>>>,
}

impl HttpRequest {
    pub fn new(method: String, url: String) -> HttpRequest {
        HttpRequest { method, url, headers: Default::default(), timeouts: Default::default() }
    }

    pub fn header(&self, name: &str, value: &str) {
        self.headers.borrow_mut().push((name.into(), value.into()));
    }

    /// Through Windows, as any program.
    pub fn send(&self, rt: &Runtime, body: &str) -> Res<HttpResponse> {
        if rt.config.settings.away.network {
            guard::check_url(&self.url).map_err(Flow::Error)?;
        }
        let request = ComObject::create("WinHttp.WinHttpRequest.5.1")?;
        request.get("Open", &[Value::str(&self.method), Value::str(&self.url), Value::Bool(false)])?;
        if let Some(t) = &*self.timeouts.borrow() {
            request.get("SetTimeouts", t)?;
        }
        for (k, v) in self.headers.borrow().iter() {
            request.get("SetRequestHeader", &[Value::str(k), Value::str(v)])?;
        }
        rt.log.as_testcomplete(|| Some(crate::said::request(&self.method, &self.url, None)));
        rt.log.add(Level::Event, format!("request {} to {}", self.method, self.url), body);
        request.get("Send", if body.is_empty() { vec![] } else { vec![Value::str(body)] }.as_slice()).map_err(|e| match e {
            Flow::Error(m) => Flow::Error(format!("{}: {}", self.url, m.trim())),
            other => other,
        })?;
        let response = HttpResponse { status: request.get("Status", &[])?.to_int()?, body: request.get("ResponseText", &[])?.text(), said: request.get("StatusText", &[])?.text(), headers: request.get("GetAllResponseHeaders", &[])?.text() };
        rt.log.as_testcomplete(|| Some(crate::said::request(&self.method, &self.url, Some(response.status))));
        rt.log.add(Level::Event, format!("answer {} from {}", response.status, self.url), &response.body);
        Ok(response)
    }
}

/// What there is in an address.
pub fn fetched(rt: &Runtime, url: &str) -> Res<String> {
    let answer = HttpRequest::new("GET".into(), url.into()).send(rt, "")?;
    if answer.status == 200 { Ok(answer.body) } else { fail(format!("{url} answered {}", answer.status)) }
}

impl Object for HttpRequest {
    fn describe(&self) -> String {
        format!("{} {}", self.method, self.url)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        // Another program may answer differently from now on: this one ends first what it was doing.
        app::finish(rt);
        match name.to_ascii_lowercase().as_str() {
            "setheader" => {
                self.headers.borrow_mut().push((text(a, 0), text(a, 1)));
                Ok(Value::Empty)
            }
            "settimeouts" => {
                let of = |i: usize| arg(a, i).to_int().map(|n| Value::Int(n.max(0)));
                *self.timeouts.borrow_mut() = Some(vec![of(0)?, of(1)?, of(2)?, of(3)?]);
                Ok(Value::Empty)
            }
            "send" => self.send(rt, &text(a, 0)).map(Value::obj),
            _ => fail(format!("an HTTP request has no '{name}'")),
        }
    }
}

pub struct HttpResponse {
    pub status: i64,
    pub body: String,
    said: String,
    headers: String,
}

impl Object for HttpResponse {
    fn describe(&self) -> String {
        format!("HTTP {}", self.status)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "statuscode" => Ok(Value::Int(self.status)),
            "text" => Ok(Value::str(&self.body)),
            "statustext" => Ok(Value::str(&self.said)),
            "allheaders" => Ok(Value::str(&self.headers)),
            "getheader" => {
                let wanted = text(a, 0);
                let found = self.headers.lines().filter_map(|l| l.split_once(':')).find(|(n, _)| n.trim().eq_ignore_ascii_case(wanted.trim()));
                Ok(Value::str(found.map_or("", |(_, v)| v.trim())))
            }
            "savetofile" => {
                let path = text(a, 0);
                io(std::fs::write(writable(rt, &path)?, &self.body), &path)?;
                Ok(Value::Empty)
            }
            _ => fail(format!("an HTTP answer has no '{name}'")),
        }
    }
}

/// `Sys.OleObject`: any that this computer has.
pub fn ole_object(rt: &Runtime, name: &str) -> Res<Value> {
    app::finish(rt);
    match ComObject::create(name) {
        Err(_) if name.eq_ignore_ascii_case("Excel.Application") => {
            rt.log.add(Level::Message, "Excel is not installed: the workbook is read without it, and cannot be saved", "");
            Ok(Value::obj(Excel::Application))
        }
        made => made.map(Value::obj),
    }
}

/// For when there is no Excel, what the scripts use of `Excel.Application`, to read files: `Workbooks.Open`, `Worksheets`,
/// `UsedRange` and `Cells`. Nothing is written, and Excel does not take part.
pub enum Excel {
    Application,
    Workbooks,
    Book(Rc<Vec<Sheet>>),
    Sheets(Rc<Vec<Sheet>>),
    Sheet(Rc<Vec<Sheet>>, usize),
    /// Rows and columns, and which of the two are counted.
    Range(usize, usize, Option<bool>),
    Cell(Value),
}

impl Object for Excel {
    fn describe(&self) -> String {
        "Excel".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        app::finish(rt);
        let low = name.to_ascii_lowercase();
        let position = |i: usize| arg(a, i).to_int().map(|n| n.max(0) as usize);
        let sheet = |all: &Rc<Vec<Sheet>>| -> Res<Value> {
            let found = match arg(a, 0) {
                Value::Str(n) => all.iter().position(|s| s.name.eq_ignore_ascii_case(&n)),
                _ => position(0)?.checked_sub(1).filter(|i| *i < all.len()),
            };
            found.map(|i| Value::obj(Excel::Sheet(all.clone(), i))).ok_or_else(|| Flow::Error(format!("the workbook has no sheet {}", arg(a, 0).text())))
        };
        Ok(match (self, low.as_str()) {
            (Excel::Application, "workbooks") => Value::obj(Excel::Workbooks),
            (Excel::Application, "quit") => Value::Empty,
            (Excel::Workbooks, "open") => Value::obj(Excel::Book(Rc::new(crate::spreadsheet::read(&readable(rt, &text(a, 0))).map_err(Flow::Error)?))),
            // Saved again only to recalculate its formulas, which here are read as they are.
            (Excel::Book(_), "save" | "close") => Value::Empty,
            (Excel::Book(all), "worksheets" | "sheets") if a.is_empty() => Value::obj(Excel::Sheets(all.clone())),
            (Excel::Book(all), "worksheets" | "sheets") | (Excel::Sheets(all), "item") => sheet(all)?,
            (Excel::Sheets(all), "count") => Value::Int(all.len() as i64),
            (Excel::Sheet(all, i), "name") => Value::str(&all[*i].name),
            (Excel::Sheet(all, i), "usedrange") => {
                let (top, bottom, left, right) = all[*i].used();
                Value::obj(Excel::Range(bottom - top + 1, right - left + 1, None))
            }
            (Excel::Sheet(all, i), "cells") => Value::obj(Excel::Cell(all[*i].value(position(0)?, position(1)?))),
            (Excel::Range(r, c, _), "rows") => Value::obj(Excel::Range(*r, *c, Some(true))),
            (Excel::Range(r, c, _), "columns") => Value::obj(Excel::Range(*r, *c, Some(false))),
            (Excel::Range(r, c, by_rows), "count") => Value::Int(by_rows.map_or(r * c, |rows| if rows { *r } else { *c }) as i64),
            (Excel::Cell(v), "value" | "value2") => v.clone(),
            (Excel::Cell(v), "text") => Value::str(v.text()),
            _ => return fail(format!("Excel.{name} is not implemented")),
        })
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], _value: Value) -> Res<()> {
        match (self, name.to_ascii_lowercase().as_str()) {
            (Excel::Application, "displayalerts" | "visible") => Ok(()),
            _ => fail(format!("Excel.{name} cannot be changed")),
        }
    }
}
