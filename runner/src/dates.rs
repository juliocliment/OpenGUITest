//! OLE dates: days since 1899-12-30. Before that day the whole part is negative and the time still goes forward: -1.25 is the 29th at 6:00.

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
    at(days as f64, (p.hour * 3600 + p.minute * 60 + p.second) as f64 / 86400.0)
}

/// A day with its time, from 0 to 1.
fn at(day: f64, time: f64) -> f64 {
    if day < 0.0 { day - time } else { day + time }
}

/// How many days there are from the first one, to add and to compare.
pub fn passed(date: f64) -> f64 {
    date.trunc() + date.fract().abs()
}

/// The date that is that many days after the first one.
pub fn after(days: f64) -> f64 {
    at(days.floor(), days - days.floor())
}

pub fn decode(date: f64) -> Parts {
    let mut days = date.trunc() as i64;
    let mut secs = (date.fract().abs() * 86400.0).round() as i64;
    if secs >= 86400 {
        days += 1;
        secs = 0;
    }
    let (year, month, day) = civil_from_days(days + OLE_EPOCH);
    Parts { year, month, day, hour: secs / 3600, minute: secs / 60 % 60, second: secs % 60 }
}

/// The same time of another month, on its last day when it has fewer.
pub fn add_months(date: f64, months: i64) -> f64 {
    let mut p = decode(date.trunc());
    let total = p.year * 12 + p.month - 1 + months;
    p.year = total.div_euclid(12);
    p.month = total.rem_euclid(12) + 1;
    let next = if p.month == 12 { (p.year + 1, 1) } else { (p.year, p.month + 1) };
    p.day = p.day.min(days_from_civil(next.0, next.1, 1) - days_from_civil(p.year, p.month, 1));
    at(encode(p), date.fract().abs())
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

/// A text that a script asks to turn into a date, as Windows does it for TestComplete, in Spanish: `12,5` is the 12th of May of this year, and `12.5` a time.
pub fn read(text: &str) -> Option<f64> {
    use crate::value::{AS_IT_COMES, SPANISH};
    unsafe { windows::Win32::System::Ole::VarDateFromStr(&windows::core::HSTRING::from(text), SPANISH, AS_IT_COMES) }.ok()
}

/// `dd/mm/yyyy [hh:mm[:ss]]` or `yyyy-mm-dd ...`.
pub fn parse(text: &str) -> Option<f64> {
    let mut n = Vec::new();
    for part in text.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()) {
        n.push(part.parse::<i64>().ok()?);
    }
    if text.contains(':') && !text.contains(['/', '-']) && n.len() > 1 {
        n.splice(0..0, [30, 12, 1899]);
    }
    if n.len() < 3 {
        return None;
    }
    let (y, m, d) = if n[0] > 31 { (n[0], n[1], n[2]) } else { (n[2], n[1], n[0]) };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // As Windows does: up to 49, of this century.
    let year = match y { 0..50 => y + 2000, 50..100 => y + 1900, _ => y };
    let at = |i: usize| n.get(i).copied().unwrap_or(0);
    let p = Parts { year, month: m, day: d, hour: at(3), minute: at(4), second: at(5) };
    if p.hour > 23 || p.minute > 59 || p.second > 59 {
        return None;
    }
    // The 31st of April is not a day.
    let again = decode(encode(Parts { hour: 0, minute: 0, second: 0, ..p }));
    Some(encode(p)).filter(|_| (again.month, again.day) == (m, d))
}

/// The name that Windows gives to the time of a day in this computer, of winter or of summer.
pub fn zone(date: f64) -> String {
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION, TzSpecificLocalTimeToSystemTime};
    let (p, mut zone, mut universal) = (decode(date), TIME_ZONE_INFORMATION::default(), SYSTEMTIME::default());
    let here = SYSTEMTIME { wYear: p.year as u16, wMonth: p.month as u16, wDay: p.day as u16, wHour: p.hour as u16, wMinute: p.minute as u16, wSecond: p.second as u16, ..Default::default() };
    let _ = unsafe { GetTimeZoneInformation(&mut zone) };
    let _ = unsafe { TzSpecificLocalTimeToSystemTime(None, &here, &mut universal) };
    let u = encode(Parts { year: universal.wYear.into(), month: universal.wMonth.into(), day: universal.wDay.into(), hour: universal.wHour.into(), minute: universal.wMinute.into(), second: universal.wSecond.into() });
    let summer = ((u - encode(p)) * 1440.0).round() as i32 != zone.Bias + zone.StandardBias;
    let name = if summer { &zone.DaylightName } else { &zone.StandardName };
    String::from_utf16_lossy(name).trim_end_matches('\0').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn before_the_first_day_the_time_goes_forward() {
        assert_eq!((format_default(-1.25), format_default(1.75)), ("29/12/1899 6:00:00".into(), "31/12/1899 18:00:00".into()));
        assert_eq!((passed(-1.25), after(-0.75), after(-0.25), after(2.5), passed(-0.25)), (-0.75, -1.25, -1.75 + 0.0, 2.5, 0.25));
        assert_eq!((encode(decode(-1.25)), encode(decode(-400.5))), (-1.25, -400.5));
        // The time is kept, and not added twice.
        assert_eq!((add_months(-1.25, 2), add_months(1.75, -25), add_months(-1.25, 0)), (60.25, -760.75, -1.25));
        assert_eq!(format_default(add_months(parse("31/01/2024 23:59:58").unwrap(), 13)), "28/02/2025 23:59:58");
    }

    #[test]
    fn what_is_not_a_date_is_not_read() {
        assert_eq!(["C:", "25:00", "10:61", "01/02/2020 24:00"].map(parse), [None; 4]);
        assert_eq!([read("C:"), read("25:00"), read("29/02/2023"), read("0"), read("1e3"), read("9999999999"), read("")], [None; 7]);
        assert_eq!((parse("1/1/99").map(format_default), read("1/1/99").map(format_default)), (Some("01/01/1999".into()), Some("01/01/1999".into())));
        assert_eq!((read("10:30").map(format_default), read("12.5").map(format_default)), (Some("30/12/1899 10:30:00".into()), Some("30/12/1899 12:05:00".into())));
        assert_eq!(read("12,5"), Some(encode(Parts { year: decode(now()).year, month: 5, day: 12, hour: 0, minute: 0, second: 0 })));
    }

    #[test]
    fn round_trips_and_matches_ole() {
        let d = parse("24/12/2026 08:13:27").unwrap();
        assert_eq!(d.floor(), 46380.0);
        assert_eq!(format_default(d), "24/12/2026 8:13:27");
        assert_eq!(format_default(add_months(parse("31/01/2024").unwrap(), 1)), "29/02/2024");
    }
}
