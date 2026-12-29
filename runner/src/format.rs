//! How numbers, dates and money are written as texts: `aqString.Format`, as in C; `aqConvert.DateTimeToFormatStr`, also as in C; and `Format` and `FormatDateTime`
//! of DelphiScript. All of them as TestComplete does, with what Windows says of the language of the computer.

use crate::dates::{self, Parts};
use crate::value::{Res, Value, fail};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{DATE_LONGDATE, DATE_SHORTDATE, ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetTimeFormatEx, TIME_FORMAT_FLAGS};
use windows::core::{HSTRING, PCWSTR};

/// What goes between the `%` and its letter.
#[derive(Default)]
struct Spec {
    left: bool,
    plus: bool,
    space: bool,
    other: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
}

impl Spec {
    /// In its width, with spaces or, for a number, with zeros after its sign.
    fn fit(&self, text: String, number: bool) -> String {
        let missing = self.width.saturating_sub(text.chars().count());
        if self.left {
            text + &" ".repeat(missing)
        } else if self.zero && number {
            let sign = text.len() - text.trim_start_matches(['+', '-', ' ']).len();
            let sign = if text[sign..].starts_with("0x") || text[sign..].starts_with("0X") { sign + 2 } else { sign };
            format!("{}{}{}", &text[..sign], "0".repeat(missing), &text[sign..])
        } else {
            " ".repeat(missing) + &text
        }
    }

    fn signed(&self, negative: bool, text: String) -> String {
        format!("{}{text}", if negative { "-" } else if self.plus { "+" } else if self.space { " " } else { "" })
    }

    /// At least that many digits.
    fn digits(&self, text: String) -> String {
        format!("{}{text}", "0".repeat(self.precision.unwrap_or(1).saturating_sub(text.len())))
    }
}

/// With an exponent of at least `least` digits: `1.234500e+03`.
fn exponent(n: f64, digits: usize, least: usize) -> String {
    let said = format!("{n:.digits$e}");
    let (number, power) = said.split_once('e').unwrap_or((&said, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    format!("{number}e{}{:0least$}", if power < 0 { '-' } else { '+' }, power.abs())
}

/// The shortest of the two ways, without the zeros of the end.
fn general(n: f64, digits: usize, least: usize) -> String {
    let digits = digits.max(1);
    if n == 0.0 {
        return "0".into();
    }
    let power: i32 = format!("{n:.*e}", digits - 1).split_once('e').and_then(|p| p.1.parse().ok()).unwrap_or(0);
    let bare = |t: &str| if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t.to_string() };
    if power < -4 || power >= digits as i32 {
        let said = exponent(n, digits - 1, least);
        let (number, power) = said.split_once('e').unwrap_or((&said, ""));
        format!("{}e{power}", bare(number))
    } else {
        bare(&format!("{n:.*}", (digits as i32 - 1 - power).max(0) as usize))
    }
}

/// `aqString.Format`, that writes as C does: the decimals always go after a point.
pub fn printf(pattern: &str, args: &[Value]) -> Res<Value> {
    const BAD: &str = "An error occurred while formatting the string. Possible reason: bad parameters of string formatting.";
    let (mut out, mut args) = (String::new(), args.iter());
    let all: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < all.len() {
        if all[i] != '%' {
            out.push(all[i]);
            i += 1;
            continue;
        }
        let begin = i;
        i += 1;
        let mut next = || args.next().map_or_else(|| fail("The number of control characters is less than the number of parameters."), Ok);
        let whole = |v: &Value| match v {
            Value::Empty | Value::Null | Value::Obj(_) | Value::List(_) => fail(BAD),
            Value::Float(f) => Ok(f.round_ties_even() as i64),
            v => v.to_int().or_else(|_| fail("Wrong parameter type in the method.")),
        };
        let mut s = Spec::default();
        while let Some(c) = all.get(i) {
            match c { '-' => s.left = true, '+' => s.plus = true, ' ' => s.space = true, '#' => s.other = true, '0' => s.zero = true, _ => break }
            i += 1;
        }
        let mut number = |i: &mut usize| -> Res<Option<usize>> {
            if all.get(*i) == Some(&'*') {
                *i += 1;
                return whole(next()?).map(|n| Some(n.clamp(0, 10_000) as usize));
            }
            let from = *i;
            while all.get(*i).is_some_and(char::is_ascii_digit) {
                *i += 1;
            }
            Ok(all[from..*i].iter().collect::<String>().parse::<usize>().ok().map(|n| n.min(10_000)))
        };
        s.width = number(&mut i)?.unwrap_or(0);
        if all.get(i) == Some(&'.') {
            i += 1;
            s.precision = Some(number(&mut i)?.unwrap_or(0));
        }
        while all.get(i).is_some_and(|c| matches!(c, 'l' | 'h')) {
            i += 1;
        }
        let Some(&kind) = all.get(i) else { return fail(BAD) };
        i += 1;
        let text = match kind {
            // With something in between, it stays as it is written.
            '%' => {
                out.extend(if i - begin == 2 { &all[begin + 1..i] } else { &all[begin..i] });
                continue;
            }
            'd' | 'i' => {
                let n = whole(next()?)?;
                s.fit(s.signed(n < 0, s.digits(n.unsigned_abs().to_string())), s.precision.is_none())
            }
            'u' | 'x' | 'X' | 'o' => {
                let n = whole(next()?)? as u32;
                let said = match kind { 'u' => n.to_string(), 'x' => format!("{n:x}"), 'X' => format!("{n:X}"), _ => format!("{n:o}") };
                let before = match kind { 'x' if s.other && n != 0 => "0x", 'X' if s.other && n != 0 => "0X", 'o' if s.other && n != 0 => "0", _ => "" };
                s.fit(format!("{before}{}", s.digits(said)), s.precision.is_none())
            }
            'f' | 'e' | 'E' | 'g' | 'G' => {
                let v = next()?;
                if matches!(v, Value::Empty | Value::Null | Value::Obj(_) | Value::List(_)) {
                    return fail(BAD);
                }
                let n = v.to_float().or_else(|_| fail("Wrong parameter type in the method."))?;
                let digits = s.precision.unwrap_or(6);
                let said = match kind { 'f' => format!("{:.digits$}", n.abs()), 'e' | 'E' => exponent(n.abs(), digits, 2), _ => general(n.abs(), digits, 2) };
                s.fit(s.signed(n.is_sign_negative(), if kind.is_uppercase() { said.to_uppercase() } else { said }), true)
            }
            'c' => match next()? {
                Value::Int(n) => s.fit(char::from_u32(*n as u32).unwrap_or(' ').to_string(), false),
                v => s.fit(v.text().chars().take(1).collect(), false),
            },
            's' => match next()? {
                Value::Empty | Value::Null | Value::Bool(_) | Value::Float(_) => return fail(BAD),
                v => {
                    let said = v.text();
                    s.fit(said.chars().take(s.precision.unwrap_or(usize::MAX)).collect(), false)
                }
            },
            _ => return fail(BAD),
        };
        out += &text;
    }
    Ok(Value::str(out))
}

fn moment(p: Parts) -> SYSTEMTIME {
    SYSTEMTIME { wYear: p.year as u16, wMonth: p.month as u16, wDay: p.day as u16, wHour: p.hour as u16, wMinute: p.minute as u16, wSecond: p.second as u16, ..Default::default() }
}

/// A date as Windows writes it, in the language of the computer. Without a pattern, one of the ways that the user has chosen.
fn of_windows(p: Parts, pattern: &str, way: ENUM_DATE_FORMATS_FLAGS) -> String {
    let (at, wide, mut out) = (moment(p), HSTRING::from(pattern), [0u16; 200]);
    let pattern = if pattern.is_empty() { PCWSTR::null() } else { PCWSTR(wide.as_ptr()) };
    let n = unsafe { GetDateFormatEx(PCWSTR::null(), way, Some(&at), pattern, Some(&mut out), PCWSTR::null()) };
    String::from_utf16_lossy(&out[..(n.max(1) - 1) as usize])
}

fn time_of_windows(p: Parts, pattern: &str) -> String {
    let (at, wide, mut out) = (moment(p), HSTRING::from(pattern), [0u16; 200]);
    let pattern = if pattern.is_empty() { PCWSTR::null() } else { PCWSTR(wide.as_ptr()) };
    let n = unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_FORMAT_FLAGS(0), Some(&at), pattern, Some(&mut out)) };
    String::from_utf16_lossy(&out[..(n.max(1) - 1) as usize])
}

/// From 0, that is Sunday.
fn weekday(date: f64) -> i64 {
    (date.floor() as i64 + 6).rem_euclid(7)
}

/// `aqConvert.DateTimeToFormatStr`, with the letters of `strftime`; `#` takes the zeros of the beginning away.
pub fn strftime(date: f64, pattern: &str) -> Res<String> {
    let p = dates::decode(date);
    let day = date.floor() as i64 - dates::encode(Parts { month: 1, day: 1, hour: 0, minute: 0, second: 0, ..p }).floor() as i64;
    let (mut out, mut it) = (String::new(), pattern.chars().peekable());
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let bare = it.next_if_eq(&'#').is_some();
        let short = |pattern: &str| of_windows(p, pattern, ENUM_DATE_FORMATS_FLAGS(0));
        let number = |n: i64, width: usize| if bare { n.to_string() } else { format!("{n:0width$}") };
        out += &match it.next() {
            Some('d') => number(p.day, 2),
            Some('m') => number(p.month, 2),
            Some('Y') => number(p.year, 4),
            Some('y') => number(p.year % 100, 2),
            Some('H') => number(p.hour, 2),
            Some('I') => number((p.hour + 11) % 12 + 1, 2),
            Some('M') => number(p.minute, 2),
            Some('S') => number(p.second, 2),
            Some('j') => number(day + 1, 3),
            // The weeks begin on Sunday, or on Monday; the days before the first one are of the week 0.
            Some('U') => number((day + 7 - weekday(date)) / 7, 2),
            Some('W') => number((day + 7 - (weekday(date) + 6) % 7) / 7, 2),
            Some('w') => weekday(date).to_string(),
            Some('a') => short("ddd"),
            Some('A') => short("dddd"),
            Some('b') => short("MMM"),
            Some('B') => short("MMMM"),
            Some('p') => time_of_windows(p, "tt"),
            Some(c @ ('x' | 'c')) => {
                let day = of_windows(p, "", if bare { DATE_LONGDATE } else { DATE_SHORTDATE });
                if c == 'x' { day } else { format!("{day} {}", time_of_windows(p, "")) }
            }
            Some('X') => time_of_windows(p, ""),
            Some('z' | 'Z') => dates::zone(date),
            Some('%') => "%".into(),
            _ => return fail("Incorrect formatting string."),
        };
    }
    Ok(out)
}

/// A number without its sign, with its decimals after a comma and, when it is asked for, a point for the thousands.
fn grouped(n: f64, digits: usize, thousands: bool) -> String {
    // The half goes up, as in Delphi, when it is really a half.
    let said = format!("{:.digits$}", half_up(n.abs(), digits));
    let (whole, part) = said.split_once('.').unwrap_or((&said, ""));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if thousands && i > 0 && (whole.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if part.is_empty() { out } else { format!("{out},{part}") }
}

fn half_up(n: f64, digits: usize) -> f64 {
    let Ok(places) = i32::try_from(digits) else { return n };
    let by = 10f64.powi(places);
    let far = n * by;
    if far.abs() < 1e15 && far.fract() == 0.5 { far.ceil() / by } else { n }
}

/// `aqConvert.CurrencyToFormatStr`. Each of the last three is -1, yes; 0, no; and -2, as the computer has it.
pub fn currency(n: f64, digits: i64, leading: i64, parentheses: i64, thousands: i64) -> Res<String> {
    if !(-2..=0).contains(&leading) {
        return fail("Invalid number that specifies whether to include the leading digit on numbers.");
    }
    let said = grouped(n, if digits < 0 { 2 } else { digits.min(30) as usize }, thousands != 0);
    let said = if leading == 0 && said.starts_with("0,") { said[1..].to_string() } else { said };
    let zero = !said.contains(|c: char| ('1'..='9').contains(&c));
    Ok(if n >= 0.0 || zero { format!("{said} €") } else if parentheses == -1 { format!("({said} €)") } else { format!("-{said} €") })
}

/// `Format` of DelphiScript: `%[index:][-][width][.precision]letter`.
pub fn delphi(pattern: &str, args: &[Value]) -> Res<String> {
    let all: Vec<char> = pattern.chars().collect();
    let bad = || fail(format!("Format '{pattern}' invalid or incompatible with argument"));
    let (mut out, mut i, mut at) = (String::new(), 0, 0);
    while i < all.len() {
        if all[i] != '%' {
            out.push(all[i]);
            i += 1;
            continue;
        }
        i += 1;
        if all.get(i) == Some(&'%') {
            out.push('%');
            i += 1;
            continue;
        }
        let number = |i: &mut usize| {
            let from = *i;
            while all.get(*i).is_some_and(char::is_ascii_digit) {
                *i += 1;
            }
            all[from..*i].iter().collect::<String>().parse::<usize>().ok().map(|n| n.min(10_000))
        };
        let mut s = Spec::default();
        let from = i;
        match (number(&mut i), all.get(i)) {
            (Some(n), Some(':')) => (at, i) = (n, i + 1),
            _ => i = from,
        }
        if all.get(i) == Some(&'-') {
            (s.left, i) = (true, i + 1);
        }
        s.width = number(&mut i).unwrap_or(0);
        if all.get(i) == Some(&'.') {
            i += 1;
            s.precision = number(&mut i).or(Some(0));
        }
        let Some(kind) = all.get(i).map(char::to_ascii_lowercase) else { return bad() };
        let Some(v) = args.get(at) else { return fail(format!("No argument for format '{pattern}'")) };
        (i, at) = (i + 1, at + 1);
        let sign = |n: f64, t: String| if n < 0.0 { format!("-{t}") } else { t };
        let said = match (kind, v) {
            ('d', Value::Int(n)) => sign(*n as f64, s.digits(n.unsigned_abs().to_string())),
            ('u', Value::Int(n)) => s.digits((*n as u32).to_string()),
            ('x', Value::Int(n)) => s.digits(if *n < 0 { format!("{:X}", *n as u32) } else { format!("{n:X}") }),
            ('s', Value::Str(_) | Value::Date(_)) => v.text().chars().take(s.precision.unwrap_or(usize::MAX)).collect(),
            ('f' | 'n' | 'm' | 'e' | 'g', Value::Int(_) | Value::Float(_)) => {
                let n = v.to_float()?;
                match kind {
                    'f' => sign(n, grouped(n, s.precision.unwrap_or(2), false)),
                    'n' => sign(n, grouped(n, s.precision.unwrap_or(2), true)),
                    'm' => currency(n, s.precision.map_or(-1, |p| p as i64), -2, -2, -2)?,
                    'e' => sign(n, exponent(n.abs(), s.precision.unwrap_or(15).max(1) - 1, 3).to_uppercase().replace('.', ",")),
                    _ => sign(n, general(n.abs(), s.precision.unwrap_or(15), 3).to_uppercase().replace('.', ",").replace("E+", "E")),
                }
            }
            _ => return bad(),
        };
        out += &s.fit(said, false);
    }
    Ok(out)
}

/// `FormatFloat` of DelphiScript: `#,##0.00`, and other parts, after a `;`, for a negative number and for zero.
pub fn delphi_float(pattern: &str, n: f64) -> String {
    let parts: Vec<&str> = pattern.split(';').collect();
    let (part, sign) = match (n, parts.len()) {
        (n, 2..) if n < 0.0 && !parts[1].is_empty() => (parts[1], ""),
        (n, 3..) if n == 0.0 && !parts[2].is_empty() => (parts[2], ""),
        (n, _) => (parts[0], if n < 0.0 { "-" } else { "" }),
    };
    let is = |c: char| matches!(c, '0' | '#' | ',' | '.');
    let (Some(from), Some(to)) = (part.find(is), part.rfind(is)) else { return format!("{sign}{}", if part.is_empty() { general(n.abs(), 15, 1).to_uppercase().replace('.', ",") } else { part.into() }) };
    let mask = &part[from..=to];
    let (whole, decimals) = mask.split_once('.').unwrap_or((mask, ""));
    let count = |t: &str| t.chars().filter(|c| matches!(c, '0' | '#')).count();
    let said = grouped(n, count(decimals), mask.contains(','));
    let (mut left, mut right) = said.split_once(',').map_or((said.clone(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
    // The digits that are only written when there are.
    let least = decimals.rfind('0').map_or(0, |i| count(&decimals[..=i]));
    while right.len() > least && right.ends_with('0') {
        right.pop();
    }
    let zeros = whole.find('0').map_or(0, |i| count(&whole[i..]));
    if left == "0" && zeros == 0 {
        left.clear();
    }
    left = format!("{}{left}", "0".repeat(zeros.saturating_sub(left.chars().filter(char::is_ascii_digit).count())));
    let clean = |t: &str| t.replace(['\'', '"'], "");
    let zero = !left.chars().chain(right.chars()).any(|c| ('1'..='9').contains(&c));
    format!("{}{}{left}{}{}", if zero { "" } else { sign }, clean(&part[..from]), if right.is_empty() { String::new() } else { format!(",{right}") }, clean(&part[to + 1..]))
}

/// `FormatDateTime` of DelphiScript. An `m` after an hour is of minutes.
pub fn delphi_date(pattern: &str, date: f64) -> String {
    let p = dates::decode(date);
    let all: Vec<char> = pattern.chars().collect();
    let low = pattern.to_lowercase();
    let half = low.contains("am/pm") || low.contains("a/p") || low.contains("ampm");
    let hour = if half { (p.hour + 11) % 12 + 1 } else { p.hour };
    let short = |pattern: &str| of_windows(p, pattern, ENUM_DATE_FORMATS_FLAGS(0));
    let (mut out, mut i, mut after_hour) = (String::new(), 0, false);
    while i < all.len() {
        let c = all[i].to_ascii_lowercase();
        if c == '\'' || c == '"' {
            let end = all[i + 1..].iter().position(|x| *x == all[i]).map_or(all.len(), |n| i + 1 + n);
            out.extend(&all[i + 1..end]);
            i = end + 1;
            continue;
        }
        let rest: String = all[i..].iter().take(5).collect::<String>().to_lowercase();
        if let Some(mark) = ["am/pm", "ampm", "a/p"].into_iter().find(|m| rest.starts_with(m)) {
            let said = if p.hour < 12 { "am" } else { "pm" };
            out += if mark == "a/p" { &said[..1] } else { said };
            i += mark.len();
            continue;
        }
        let count = all[i..].iter().take_while(|x| x.to_ascii_lowercase() == c).count();
        let number = |n: i64| if count == 1 { n.to_string() } else { format!("{n:02}") };
        let said = match c {
            'd' => match count { 1 | 2 => number(p.day), 3 => short("ddd"), 4 => short("dddd"), 5 => of_windows(p, "", DATE_SHORTDATE), _ => of_windows(p, "", DATE_LONGDATE) },
            'm' if after_hour => number(p.minute),
            'm' => match count { 1 | 2 => number(p.month), 3 => short("MMM"), _ => short("MMMM") },
            'y' => if count <= 2 { format!("{:02}", p.year % 100) } else { format!("{:04}", p.year) },
            'h' => number(hour),
            'n' => number(p.minute),
            's' => number(p.second),
            'z' => if count == 3 { "000".into() } else { "0".into() },
            't' => if count == 1 { time_of_windows(p, "HH:mm") } else { time_of_windows(p, "") },
            'c' => dates::format_default(date),
            _ => all[i..i + count].iter().collect(),
        };
        if c.is_ascii_alphabetic() {
            after_hour = c == 'h';
        }
        out += &said;
        i += count;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> Value {
        Value::str(t)
    }

    /// Each one is what TestComplete 15.86 gives.
    #[test]
    fn texts_as_in_c() {
        let of = |pattern: &str, args: &[Value]| printf(pattern, args).map(|v| v.text()).unwrap_or_else(|e| format!("{e:?}").replace("Error(\"", "! "));
        let (i, f) = (Value::Int, Value::Float);
        assert_eq!(of("%d|%5d|%-5d|%05d|%+d", &[i(7), i(7), i(7), i(7), i(7)]), "7|    7|7    |00007|+7");
        assert_eq!(of("%s|%5s|%-5s|%.2f|%8.3f|%x|%X|%%|%c", &[s("a"), s("b"), s("c"), f(1.005), f(2.5), i(255), i(255), s("z")]), "a|    b|c    |1.00|   2.500|ff|FF|%|z");
        assert_eq!(of("%i %u %o %e %g", &[i(5), i(5), i(8), f(1234.5), f(0.0001)]), "5 5 10 1.234500e+03 0.0001");
        assert_eq!(of("%+d % d %+.1f", &[i(5), i(5), f(1.25)]), "+5  5 +1.2");
        assert_eq!(of("%#x %#o %08x %-8x|", &[i(255), i(8), i(255), i(255)]), "0xff 010 000000ff ff      |");
        assert_eq!(of("%E %G %.3e %.0f", &[f(1234.5), f(1e20), f(1.5), f(2.5)]), "1.234500E+03 1E+20 1.500e+00 2");
        assert_eq!(of("%5.2f|%-8.2f|%08.2f|%+08.2f", &[f(1.5), f(1.5), f(1.5), f(1.5)]), " 1.50|1.50    |00001.50|+0001.50");
        assert_eq!(of("%.3s|%10.3s|", &[s("abcdef"), s("abcdef")]), "abc|       abc|");
        assert_eq!((of("%d", &[f(1.7)]), of("%d", &[s("12")]), of("%f", &[i(1)])), ("2".into(), "12".into(), "1.000000".into()));
        assert_eq!((of("%c%c", &[i(65), s("b")]), of("%u", &[i(-1)]), of("%x", &[i(-1)])), ("Ab".into(), "4294967295".into(), "ffffffff".into()));
        assert_eq!((of("%5%|", &[]), of("%ld %lu %hd", &[i(1), i(2), i(3)]), of("%*d", &[i(5), i(3)])), ("%5%|".into(), "1 2 3".into(), "    3".into()));
        assert_eq!((of("%f", &[f(1234567.891)]), of("%g", &[f(1234567.891)]), of("%g", &[f(0.00001234)])), ("1234567.891000".into(), "1.23457e+06".into(), "1.234e-05".into()));
        for (pattern, args) in [("%s", vec![f(1.5)]), ("%s", vec![Value::Bool(true)]), ("%q", vec![i(1)]), ("100%", vec![i(1)]), ("%s", vec![Value::Null])] {
            assert!(of(pattern, &args).starts_with("! An error occurred while formatting"), "{pattern}");
        }
        assert!(of("%s %s", &[s("a")]).contains("less than the number of parameters") && of("%d", &[s("x")]).contains("Wrong parameter type"));
    }

    #[test]
    fn dates_with_letters() {
        let d = dates::parse("07/04/2030 16:05:09").unwrap();
        assert_eq!(strftime(d, "%d/%m/%Y %H:%M:%S %I %y %j %U %w %W %%").unwrap(), "07/04/2030 16:05:09 04 30 097 14 0 13 %");
        assert_eq!(strftime(d, "%#d %#m %#H %#I %#j %#M %#S %#y %#Y").unwrap(), "7 4 16 4 97 5 9 30 2030");
        assert_eq!(strftime(dates::parse("01/01/2030").unwrap(), "%U %W").unwrap(), "00 00");
        assert!(strftime(d, "%e").is_err() && strftime(d, "%").is_err());
        assert_eq!(delphi_date("dd/mm/yyyy hh:nn:ss d m yy h:mm 'at' hh am/pm", d), "07/04/2030 16:05:09 7 4 30 4:05 at 04 pm".replace(" 16:", " 04:"));
        assert_eq!(delphi_date("dd/mm/yyyy hh:nn:ss h:mm", d), "07/04/2030 16:05:09 16:05");
    }

    #[test]
    fn money_and_numbers_of_delphi() {
        let of = |n, a, b, c, d| currency(n, a, b, c, d).unwrap();
        assert_eq!((of(1234.5, 2, 0, 0, 0), of(-1234.5, 2, -1, -1, -1), of(-1234.5, 2, -1, 0, -1)), ("1234,50 €".into(), "(1.234,50 €)".into(), "-1.234,50 €".into()));
        assert_eq!((of(-1234.5, 2, -2, -2, -2), of(-1234.5, 2, -1, -2, 0), of(1234567.891, -1, -2, -2, -2), of(-0.12345, -1, -2, -2, -2)), ("-1.234,50 €".into(), "-1234,50 €".into(), "1.234.567,89 €".into(), "-0,12 €".into()));
        assert!(currency(1.0, 2, 1, 1, 1).is_err());
        let (i, f) = (Value::Int, Value::Float);
        let args = [i(7), i(7), i(7), i(7), s("a"), s("b"), f(1.5), f(1.25), f(1234.5), f(1234.5), i(255), f(1234.5), f(0.5)];
        assert_eq!(delphi("%d|%5d|%-5d|%.3d|%s|%5s|%f|%.1f|%n|%m|%x|%e|%g|%%", &args).unwrap(), "7|    7|7    |007|a|    b|1,50|1,3|1.234,50|1.234,50 €|FF|1,23450000000000E+003|0,5|%");
        assert_eq!(delphi("%1:s %0:s", &[s("a"), s("b")]).unwrap(), "b a");
        assert!(delphi("%d", &[s("x")]).is_err() && delphi("%s", &[]).is_err() && delphi("%s", &[f(1.5)]).is_err() && delphi("%d", &[f(1.5)]).is_err());
        assert_eq!(delphi("%-8.3f|%8.2n|%.0f %x %.4x", &[f(1.5), f(1.5), f(2.5), i(-1), i(10)]).unwrap(), "1,500   |    1,50|3 FFFFFFFF 000A");
        assert_eq!(delphi("%g %g %g %e", &[f(1234567.891), f(0.00001234), f(1e20), f(0.00012)]).unwrap(), "1234567,891 1,234E-005 1E020 1,20000000000000E-004");
        assert_eq!(["#,##0.00", "0.###", "000", "#", "0.00;(0.00);-"].map(|p| delphi_float(p, 1234.5)), ["1.234,50", "1234,5", "1235", "1235", "1234,50"]);
        assert_eq!((delphi_float("0.00;(0.00);-", -2.0), delphi_float("0.00;(0.00);-", 0.0), delphi_float("$0.0", -1.25), delphi_float("0.###", 1.5)), ("(2,00)".into(), "-".into(), "-$1,3".into(), "1,5".into()));
    }
}
