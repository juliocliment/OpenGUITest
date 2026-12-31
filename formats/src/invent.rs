//! Data that are made up, to feed a test: rows with a kind of value in each column. The same seed gives the same ones, in any computer.

/// What a column has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// 1, 2, 3… beginning with `from`.
    Count,
    Int,
    /// With as many decimals as its limits have.
    Decimal,
    Date,
    FirstName,
    LastName,
    FullName,
    /// In `example.com`, that is of nobody: whatever a test sends there arrives nowhere.
    Email,
    /// A letter for each `A`, a digit for each `#`, and the rest as it is.
    Code,
    /// One of several texts, separated by `|`.
    One,
    Bool,
}

impl Sort {
    pub const ALL: [Sort; 11] = [Sort::Count, Sort::Int, Sort::Decimal, Sort::Date, Sort::FirstName, Sort::LastName, Sort::FullName, Sort::Email, Sort::Code, Sort::One, Sort::Bool];

    /// Whether it goes from a value to another one.
    pub fn has_limits(self) -> bool {
        matches!(self, Sort::Int | Sort::Decimal | Sort::Date)
    }

    /// What it has at first: from, to and its text.
    pub fn usual(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sort::Count => ("1", "", ""),
            Sort::Int => ("1", "100", ""),
            Sort::Decimal => ("0.00", "100.00", ""),
            Sort::Date => ("2026-01-01", "2026-12-31", ""),
            Sort::Code => ("", "", "AA-####"),
            Sort::One => ("", "", "red|green|blue"),
            _ => ("", "", ""),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub name: String,
    pub sort: Sort,
    pub from: String,
    pub to: String,
    pub text: String,
}

impl Column {
    pub fn new(name: &str, sort: Sort) -> Column {
        let (from, to, text) = sort.usual();
        Column { name: name.into(), sort, from: from.into(), to: to.into(), text: text.into() }
    }
}

const FIRST: &[&str] = &["Ada", "Alba", "Alex", "Ana", "Bruno", "Carla", "Carlos", "Clara", "Daniel", "Diego", "Elena", "Emma", "Eva", "Felix", "Hugo", "Ines", "Irene", "Ivan", "Jaime", "Julia", "Laura", "Leo", "Lucas", "Lucia", "Marco", "Maria", "Martin", "Nora", "Olga", "Oscar", "Pablo", "Paula", "Raquel", "Sara", "Sofia", "Tomas", "Vera", "Victor"];
const LAST: &[&str] = &["Adams", "Baker", "Blanco", "Brown", "Campos", "Castro", "Clark", "Cruz", "Diaz", "Evans", "Ferrer", "Flores", "Garcia", "Gomez", "Green", "Harris", "Iglesias", "Jones", "King", "Lopez", "Marin", "Martin", "Miller", "Mora", "Navarro", "Ortega", "Parker", "Ramos", "Reyes", "Rivera", "Santos", "Serra", "Smith", "Torres", "Vega", "Vidal", "Walker", "White"];

/// Numbers that follow a seed (SplitMix64).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Both included.
    fn between(&mut self, from: i64, to: i64) -> i64 {
        let many = (i128::from(to) - i128::from(from) + 1) as u128;
        (i128::from(from) + (u128::from(self.next()) % many) as i128) as i64
    }

    fn one<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.between(0, all.len() as i64 - 1) as usize]
    }
}

/// Days since 1970-01-01 of a civil date, and the other way round (Howard Hinnant's algorithms).
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    (year + era * 400 + i64::from(month <= 2), month, day)
}

/// How a date is written: with the order of its parts, and what separates them.
#[derive(Clone, Copy)]
struct Written(&'static str, char);

/// `2026-12-31`, `31/12/2026` or `12/31/2026`: the last one, only when it cannot be the one before.
fn read_date(text: &str) -> Option<(i64, Written)> {
    let separator = if text.contains('-') { '-' } else { '/' };
    let parts: Vec<i64> = text.trim().split(separator).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [a, b, c] = parts[..] else { return None };
    let (y, m, d, order) = if a > 31 { (a, b, c, "ymd") } else if b > 12 { (c, a, b, "mdy") } else { (c, b, a, "dmy") };
    let n = days(y, m, d);
    ((1..=9999).contains(&y) && (1..=12).contains(&m) && date(n) == (y, m, d)).then_some((n, Written(order, separator)))
}

fn write_date(days: i64, Written(order, separator): Written) -> String {
    let (y, m, d) = date(days);
    order.chars().map(|p| match p { 'y' => format!("{y:04}"), 'm' => format!("{m:02}"), _ => format!("{d:02}") }).collect::<Vec<_>>().join(&separator.to_string())
}

/// A decimal as a whole number, and how many decimals it had.
fn read_decimal(text: &str) -> Option<(i64, usize)> {
    let text = text.trim().replace(',', ".");
    let decimals = text.split_once('.').map_or(0, |t| t.1.len());
    text.parse::<f64>().ok()?;
    (decimals <= 9).then(|| text.replace('.', "").parse().ok().map(|n| (n, decimals)))?
}

/// What a column needs, already read.
enum Ready<'a> {
    Count(i64),
    Int(i64, i64),
    Decimal(i64, i64, usize),
    Date(i64, i64, Written),
    One(Vec<&'a str>),
    Rest,
}

fn ready(c: &Column) -> Result<Ready<'_>, String> {
    let wrong = |what: &str| tf!("the column {}: '{}' is not a right value", c.name, what);
    let limits = |from: i64, to: i64| if from <= to { Ok((from, to)) } else { Err(tf!("the column {}: it ends before it begins", c.name)) };
    Ok(match c.sort {
        Sort::Count => Ready::Count(c.from.trim().parse().map_err(|_| wrong(&c.from))?),
        Sort::Int => {
            let (from, to) = limits(c.from.trim().parse().map_err(|_| wrong(&c.from))?, c.to.trim().parse().map_err(|_| wrong(&c.to))?)?;
            Ready::Int(from, to)
        }
        Sort::Decimal => {
            let ((from, a), (to, b)) = (read_decimal(&c.from).ok_or_else(|| wrong(&c.from))?, read_decimal(&c.to).ok_or_else(|| wrong(&c.to))?);
            let most = a.max(b);
            let whole = |n: i64, d: usize, said: &str| n.checked_mul(10i64.pow((most - d) as u32)).ok_or_else(|| wrong(said));
            let (from, to) = limits(whole(from, a, &c.from)?, whole(to, b, &c.to)?)?;
            Ready::Decimal(from, to, most)
        }
        Sort::Date => {
            let ((from, how), (to, _)) = (read_date(&c.from).ok_or_else(|| wrong(&c.from))?, read_date(&c.to).ok_or_else(|| wrong(&c.to))?);
            let (from, to) = limits(from, to)?;
            Ready::Date(from, to, how)
        }
        Sort::One => Ready::One(c.text.split('|').map(str::trim).collect()),
        Sort::Code if c.text.trim().is_empty() => return Err(wrong(&c.text)),
        _ => Ready::Rest,
    })
}

/// The rows, or what is wrong in a column. Those of a person go together: the address of a row is made with its names.
pub fn rows(columns: &[Column], count: usize, seed: u64) -> Result<Vec<Vec<String>>, String> {
    let mut seen: Vec<String> = vec![];
    for c in columns {
        let name = c.name.trim().to_lowercase();
        if name.is_empty() {
            return Err(t!("a column has no name").into());
        }
        if seen.contains(&name) {
            return Err(tf!("there are two columns called {}", c.name));
        }
        seen.push(name);
    }
    let all: Vec<Ready> = columns.iter().map(ready).collect::<Result<_, _>>()?;
    let mut dice = Dice(seed);
    Ok((0..count).map(|n| {
        let (first, last) = (dice.one(FIRST), dice.one(LAST));
        columns.iter().zip(&all).map(|(c, r)| match r {
            Ready::Count(from) => from.saturating_add(n as i64).to_string(),
            Ready::Int(from, to) => dice.between(*from, *to).to_string(),
            Ready::Decimal(from, to, decimals) => {
                let v = dice.between(*from, *to);
                let digits = format!("{:0>1$}", v.unsigned_abs(), decimals + 1);
                let (whole, rest) = digits.split_at(digits.len() - decimals);
                format!("{}{whole}{}{rest}", if v < 0 { "-" } else { "" }, if *decimals > 0 { "." } else { "" })
            }
            Ready::Date(from, to, how) => write_date(dice.between(*from, *to), *how),
            Ready::One(all) => dice.one(all).to_string(),
            Ready::Rest => match c.sort {
                Sort::FirstName => first.into(),
                Sort::LastName => last.into(),
                Sort::FullName => format!("{first} {last}"),
                // With its number no two of them are the same.
                Sort::Email => format!("{}.{}{}@example.com", first.to_lowercase(), last.to_lowercase(), n + 1),
                Sort::Bool => if dice.between(0, 1) == 1 { "True" } else { "False" }.into(),
                _ => c.text.chars().map(|x| match x {
                    'A' => char::from(b'A' + dice.between(0, 25) as u8),
                    '#' => char::from(b'0' + dice.between(0, 9) as u8),
                    x => x,
                }).collect(),
            },
        }).collect()
    }).collect())
}

/// As a CSV with the names of the columns, as `rows::fields` reads it.
pub fn csv(columns: &[Column], rows: &[Vec<String>]) -> String {
    let field = |t: &str| if t.contains([',', '"', '\n', '\r']) || t.trim() != t { format!("\"{}\"", t.replace('"', "\"\"")) } else { t.to_string() };
    let line = |all: &mut dyn Iterator<Item = &str>| all.map(field).collect::<Vec<_>>().join(",") + "\r\n";
    std::iter::once(line(&mut columns.iter().map(|c| c.name.trim()))).chain(rows.iter().map(|r| line(&mut r.iter().map(String::as_str)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_stays_in_its_limits() {
        let mut columns: Vec<Column> = Sort::ALL.iter().map(|s| Column::new(&format!("{s:?}"), *s)).collect();
        (columns[1].from, columns[1].to) = ("-3".into(), "3".into());
        (columns[2].from, columns[2].to) = ("-0.5".into(), "1.25".into());
        (columns[3].from, columns[3].to) = ("28/02/2024".into(), "01/03/2024".into());
        columns[9].text = "a, b|\"c\"".into();
        let all = rows(&columns, 300, 7).unwrap();
        let of = |i: usize| all.iter().map(|r| r[i].as_str()).collect::<std::collections::BTreeSet<_>>();
        assert!(all.len() == 300 && all[0][0] == "1" && all[299][0] == "300");
        assert_eq!(of(1).len(), 7);
        assert!(of(2).iter().all(|v| v.parse::<f64>().is_ok_and(|n| (-0.5..=1.25).contains(&n)) && v.split_once('.').unwrap().1.len() == 2), "{:?}", of(2));
        assert!(of(2).iter().any(|v| v.starts_with("-0.")));
        assert_eq!(of(3).into_iter().collect::<Vec<_>>(), ["01/03/2024", "28/02/2024", "29/02/2024"]);
        for r in &all {
            assert!(r[6] == format!("{} {}", r[4], r[5]) && r[7].starts_with(&format!("{}.{}", r[4], r[5]).to_lowercase()) && r[7].ends_with("@example.com"), "{r:?}");
            let code: Vec<char> = r[8].chars().collect();
            assert!(code.len() == 7 && code[..2].iter().all(char::is_ascii_uppercase) && code[2] == '-' && code[3..].iter().all(char::is_ascii_digit), "{r:?}");
        }
        assert!(of(7).len() == 300 && of(9).into_iter().eq(["\"c\"", "a, b"]) && of(10).into_iter().eq(["False", "True"]));
        // The same seed, the same rows; and what is written is what is read.
        assert_eq!(rows(&columns, 300, 7).unwrap(), all);
        assert_ne!(rows(&columns, 300, 8).unwrap(), all);
        let read = crate::rows::fields(&csv(&columns, &all), ",", false, Some('"'));
        assert!(read[0][0] == "Count" && read[1..] == all[..]);
    }

    /// The first rows of a seed are always these: a test may have been written with them.
    #[test]
    fn a_seed_does_not_change_with_the_versions() {
        let columns = [Column::new("Id", Sort::Count), Column::new("Units", Sort::Int), Column::new("Code", Sort::Code)];
        let mut dice = Dice(1);
        assert_eq!([dice.next(), dice.next()], [0x910A_2DEC_8902_5CC1, 0xBEEB_8DA1_658E_EC67]);
        assert_eq!(rows(&columns, 2, 1).unwrap(), [["1", "91", "DF-8530"], ["2", "71", "YY-6951"]]);
    }

    #[test]
    fn what_cannot_be_made_is_said() {
        let one = |sort: Sort, from: &str, to: &str| rows(&[Column { from: from.into(), to: to.into(), ..Column::new("a", sort) }], 1, 1);
        for (sort, from, to) in [(Sort::Int, "5", "4"), (Sort::Int, "x", "4"), (Sort::Decimal, "1", ""), (Sort::Decimal, "0.0000000001", "1"), (Sort::Date, "2026-02-30", "2026-03-01"), (Sort::Date, "2026-03-02", "2026-03-01"), (Sort::Count, "", "")] {
            assert!(one(sort, from, to).is_err(), "{sort:?} {from} {to}");
        }
        assert!(one(Sort::Int, &i64::MIN.to_string(), &i64::MAX.to_string()).is_ok() && one(Sort::Date, "12/31/2026", "12/31/2026").unwrap() == [["12/31/2026"]]);
        assert!(rows(&[Column::new("a", Sort::Int), Column::new("A ", Sort::Int)], 1, 1).is_err() && rows(&[Column::new(" ", Sort::Int)], 1, 1).is_err());
    }
}
