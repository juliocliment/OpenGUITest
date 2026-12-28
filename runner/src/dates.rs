//! OLE dates (days since 1899-12-30) without external libraries.

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

const OLE_EPOCH: i64 = -25569;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

pub fn encode(p: Parts) -> f64 {
    let days = days_from_civil(p.year, p.month, p.day) - OLE_EPOCH;
    days as f64 + (p.hour * 3600 + p.minute * 60 + p.second) as f64 / 86400.0
}

pub fn decode(date: f64) -> Parts {
    let mut days = date.floor() as i64;
    let mut secs = ((date - date.floor()) * 86400.0).round() as i64;
    if secs >= 86400 {
        days += 1;
        secs = 0;
    }
    let (year, month, day) = civil_from_days(days + OLE_EPOCH);
    Parts { year, month, day, hour: secs / 3600, minute: secs / 60 % 60, second: secs % 60 }
}

pub fn add_months(date: f64, months: i64) -> f64 {
    let mut p = decode(date);
    let total = p.year * 12 + p.month - 1 + months;
    p.year = total.div_euclid(12);
    p.month = total.rem_euclid(12) + 1;
    let next = if p.month == 12 { (p.year + 1, 1) } else { (p.year, p.month + 1) };
    p.day = p.day.min(days_from_civil(next.0, next.1, 1) - days_from_civil(p.year, p.month, 1));
    encode(p)
}

/// Local time.
pub fn now() -> f64 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    encode(Parts {
        year: t.wYear.into(), month: t.wMonth.into(), day: t.wDay.into(),
        hour: t.wHour.into(), minute: t.wMinute.into(), second: t.wSecond.into(),
    }) + f64::from(t.wMilliseconds) / 86_400_000.0
}

/// `2026-12-25T10:53:31`
pub fn iso(date: f64) -> String {
    let p = decode(date);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", p.year, p.month, p.day, p.hour, p.minute, p.second)
}

/// The same with its thousandths and how far this computer is from the universal time: `2026-12-25T10:53:31.250+01:00`
pub fn iso_here(date: f64) -> String {
    let ms = (date * 86_400_000.0).round() as i64;
    let universal = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() / 86_400.0) + 25_569.0;
    // In quarters of an hour, as all of them are.
    let away = ((now() - universal) * 96.0).round() as i64 * 15;
    format!("{}.{:03}{}{:02}:{:02}", iso(ms.div_euclid(1000) as f64 / 86_400.0), ms.rem_euclid(1000), if away < 0 { '-' } else { '+' }, away.abs() / 60, away.abs() % 60)
}

pub fn format_default(date: f64) -> String {
    let p = decode(date);
    let day = format!("{:02}/{:02}/{:04}", p.day, p.month, p.year);
    if (p.hour, p.minute, p.second) == (0, 0, 0) { day } else { format!("{day} {}:{:02}:{:02}", p.hour, p.minute, p.second) }
}

/// `dd/mm/yyyy [hh:mm[:ss]]` or `yyyy-mm-dd ...`.
pub fn parse(text: &str) -> Option<f64> {
    let mut n = Vec::new();
    for part in text.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()) {
        n.push(part.parse::<i64>().ok()?);
    }
    if text.contains(':') && !text.contains(['/', '-']) {
        n.splice(0..0, [30, 12, 1899]);
    }
    if n.len() < 3 {
        return None;
    }
    let (y, m, d) = if n[0] > 31 { (n[0], n[1], n[2]) } else { (n[2], n[1], n[0]) };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let year = if y < 100 { y + 2000 } else { y };
    let at = |i: usize| n.get(i).copied().unwrap_or(0);
    Some(encode(Parts { year, month: m, day: d, hour: at(3), minute: at(4), second: at(5) }))
}

/// strftime-like patterns of `aqConvert.DateTimeToFormatStr`.
pub fn format(date: f64, pattern: &str) -> String {
    let p = decode(date);
    let mut out = String::new();
    let mut it = pattern.chars();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('d') => out += &format!("{:02}", p.day),
            Some('m') => out += &format!("{:02}", p.month),
            Some('Y') => out += &format!("{:04}", p.year),
            Some('y') => out += &format!("{:02}", p.year % 100),
            Some('H') => out += &format!("{:02}", p.hour),
            Some('I') => out += &format!("{:02}", (p.hour + 11) % 12 + 1),
            Some('M') => out += &format!("{:02}", p.minute),
            Some('S') => out += &format!("{:02}", p.second),
            Some('%') => out.push('%'),
            Some(other) => { out.push('%'); out.push(other); }
            None => out.push('%'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_matches_ole() {
        let d = parse("24/12/2026 08:13:27").unwrap();
        assert_eq!(d.floor(), 46380.0);
        assert_eq!(format_default(d), "24/12/2026 8:13:27");
        assert_eq!(format(d, "%Y-%m-%d %H:%M"), "2026-12-24 08:13");
        assert_eq!(format_default(add_months(parse("31/01/2024").unwrap(), 1)), "29/02/2024");
    }
}
