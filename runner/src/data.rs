//! Data for the tests: `DDT`, that goes through the rows of a sheet or of a CSV file, and the variables that are a table.

use crate::host::readable;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::keyword::Origin;
use openguitest_formats::rows::{fields, separator_of};
use openguitest_formats::spreadsheet;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

fn arg(a: &[Value], i: usize) -> Value {
    a.get(i).cloned().unwrap_or(Value::Empty)
}

/// Position of a column, by its number or by its name.
fn column(names: &[String], wanted: &Value) -> Res<usize> {
    let by_name = |n: &str| names.iter().position(|c| c.trim().eq_ignore_ascii_case(n.trim()));
    let found = match wanted {
        Value::Str(s) => by_name(s).or_else(|| s.trim().parse().ok()),
        v => Some(v.to_int()? as usize),
    };
    found.filter(|i| *i < names.len()).ok_or_else(|| Flow::Error(format!("there is no column '{}'", wanted.text())))
}

/// What a file has: names of its columns, that are its first row, and the others.
#[derive(Debug, Default, Clone)]
struct Rows {
    columns: Vec<String>,
    rows: Vec<Vec<Value>>,
}

fn sheet(path: &Path, name: &str) -> Result<Rows, String> {
    let all = crate::spreadsheet::read(path)?;
    let name = name.trim_end_matches('$');
    let sheet = all.iter().find(|s| s.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("{} has no sheet '{name}'", path.display()))?;
    let (top, bottom, left, right) = sheet.used();
    let columns = (left..=right).map(|c| sheet.value(top, c).text()).enumerate().map(|(i, t)| if t.is_empty() { format!("F{}", i + 1) } else { t }).collect();
    let rows = (top + 1..=bottom).map(|r| (left..=right).map(|c| sheet.value(r, c)).collect::<Vec<_>>());
    // Those that only have a format are not data.
    Ok(Rows { columns, rows: rows.filter(|r| r.iter().any(|v| !v.is_empty())).collect() })
}

/// Fields of a CSV text: one between quotes may have separators, new lines and, twice, quotes.
fn csv(text: &str) -> Vec<Vec<String>> {
    fields(text, &separator_of(text).to_string(), false, Some('"'))
}

/// A number when it is written as one: `0900` and `+34` are texts.
fn guessed(t: &str) -> Value {
    let plain = t.strip_prefix('-').unwrap_or(t);
    let zero = plain.len() > 1 && plain.starts_with('0') && !plain.starts_with("0.") && !plain.starts_with("0,");
    if t.is_empty() {
        return Value::Empty;
    }
    if zero || !plain.starts_with(|c: char| c.is_ascii_digit()) {
        return Value::str(t);
    }
    if let Ok(n) = t.parse::<i64>() {
        return Value::Int(n);
    }
    match t.replace(',', ".").parse::<f64>() {
        Ok(n) if t.matches([',', '.']).count() == 1 && !t.contains(['e', 'E']) => Value::Float(n),
        _ => Value::str(t),
    }
}

fn table_of_csv(text: &str) -> Rows {
    let mut all = csv(text).into_iter();
    let columns: Vec<String> = all.next().unwrap_or_default().into_iter().map(|c| c.trim().to_string()).collect();
    let n = columns.len();
    Rows { columns, rows: all.map(|r| (0..n).map(|i| r.get(i).map_or(Value::Empty, |t| guessed(t))).collect()).collect() }
}

/// The values of the rows of a text file, as TestComplete reads them in a variable.
fn typed(all: &[Vec<String>], n: usize) -> Vec<Vec<Value>> {
    // Each column is of whole numbers or of decimals, by all that it has; what is not a number is a text, and so is a whole one that does not fit in 32 bits.
    let numbers: Vec<Vec<Option<f64>>> = all.iter().map(|r| (0..n).map(|i| r.get(i).and_then(|t| number(t))).collect()).collect();
    let whole: Vec<bool> = (0..n).map(|i| numbers.iter().filter_map(|r| r[i]).all(|v| v.fract() == 0.0) && !all.iter().filter_map(|r| r.get(i)).any(|t| number(t).is_some() && t.contains([',', 'e', 'E']))).collect();
    let value = |r: usize, i: usize| match numbers[r][i] {
        Some(v) if whole[i] && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&v) => Value::Int(v as i64),
        Some(_) if whole[i] => Value::str(all[r][i].trim()),
        Some(v) => Value::Float(v),
        None => Value::str(all[r].get(i).map_or("", String::as_str)),
    };
    (0..all.len()).map(|r| (0..n).map(|i| value(r, i)).collect()).collect()
}

/// The file of a database, when its connection says one of this computer: `Data Source=C:\Data\shop.mdb`.
fn file_in(connection: &str) -> Option<std::path::PathBuf> {
    let value = connection.split(';').filter_map(|p| p.split_once('=')).find(|(k, _)| ["data source", "dbq"].contains(&k.trim().to_ascii_lowercase().as_str()))?.1;
    let value = value.trim().trim_matches(['"', '\'']);
    let b = value.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/')).then(|| value.into())
}

/// A variable of the type `DB Table`: the rows of a file, that is read when they are needed.
pub struct DataVariable {
    /// Of the variable, for what goes wrong.
    name: String,
    from: openguitest_formats::keyword::Data,
    read: RefCell<Option<TableVariable>>,
    /// The rows that were read the last time, for all the runs of its test.
    kept: Rc<RefCell<Option<Rows>>>,
}

impl DataVariable {
    pub fn new(name: &str, from: openguitest_formats::keyword::Data) -> DataVariable {
        DataVariable { name: name.into(), from, read: Default::default(), kept: Default::default() }
    }

    /// Whether it is known where its rows are and how to take them.
    pub fn known(&self) -> bool {
        self.from.more.is_empty() && !matches!(self.from.from, Origin::Unknown | Origin::Nothing)
    }

    fn file(&self, rt: &Runtime) -> Res<std::path::PathBuf> {
        // It has been made whole when it was read.
        let file = readable(rt, &crate::settings::expanded(&self.from.file).to_string_lossy());
        let lacks = crate::settings::undefined(&self.from.file, &format!("the data of {} cannot be read", self.from.file)).filter(|_| !file.exists());
        if let Some(e) = lacks {
            return fail(e);
        }
        if file.exists() { Ok(file) } else { fail(format!("the file {} does not exist", file.display())) }
    }

    /// Those of a sheet, as TestComplete gives them: all the numbers are decimals, an empty cell is Null, and a column that has numbers and texts is of texts.
    fn sheet(&self, rt: &Runtime, name: &str, header: bool) -> Res<Rows> {
        let path = self.file(rt)?;
        let all = spreadsheet::read(&path).map_err(Flow::Error)?;
        let wanted = name.trim_matches('\'').trim_end_matches('$');
        let sheet = all.iter().find(|s| s.name.eq_ignore_ascii_case(wanted)).ok_or_else(|| Flow::Error(format!("{} has no sheet '{wanted}'", path.display())))?;
        let columns = openguitest_formats::rows::columns(&path, &self.from).map_err(Flow::Error)?;
        let (top, bottom, left, right) = sheet.used();
        let first = if header { top + 1 } else { top };
        let texts: Vec<bool> = (left..=right).map(|c| (first..=bottom).any(|r| matches!(sheet.value(r, c), spreadsheet::Cell::Text(t) if !t.is_empty()))).collect();
        let value = |r: usize, c: usize| {
            let v = match sheet.value(r, c) {
                spreadsheet::Cell::Empty => return Value::Null,
                spreadsheet::Cell::Text(t) if t.is_empty() => return Value::Null,
                spreadsheet::Cell::Text(t) => return Value::str(t),
                spreadsheet::Cell::Int(n) => Value::Float(n as f64),
                spreadsheet::Cell::Float(n) => Value::Float(n),
                spreadsheet::Cell::Date(n) => Value::Date(n),
                spreadsheet::Cell::Bool(b) => Value::Bool(b),
            };
            if texts[c - left] { Value::str(v.text()) } else { v }
        };
        let rows = (first..=bottom).map(|r| (left..=right).map(|c| value(r, c)).collect::<Vec<_>>());
        // Those that only have a format are not data.
        Ok(Rows { columns, rows: rows.filter(|r| r.iter().any(|v| !matches!(v, Value::Null))).collect() })
    }

    fn rows(&self, rt: &Runtime) -> Res<Rows> {
        if !self.from.more.is_empty() {
            return fail(format!("its connection has something that is not known here: {}", self.from.more.join(", ")));
        }
        let how = match &self.from.from {
            Origin::Csv(how) => how,
            Origin::Sheet { name, header } => return self.sheet(rt, name, *header),
            Origin::Table { connection, .. } | Origin::Query { connection, .. } if let Some(file) = file_in(connection).filter(|f| !f.exists()) => return fail(format!("the file {} does not exist", file.display())),
            Origin::Table { connection, name } => return crate::com::rows(rt, connection, name, true).map(|(columns, rows)| Rows { columns, rows }),
            Origin::Query { connection, text } => return crate::com::rows(rt, connection, text, false).map(|(columns, rows)| Rows { columns, rows }),
            Origin::Nothing => return fail("it is not said where its rows come from"),
            Origin::Unknown => return fail("its rows come from a place that is not known here"),
        };
        let path = self.file(rt)?;
        let bytes = std::fs::read(&path).map_err(|e| Flow::Error(format!("{}: {e}", path.display())))?;
        // Without its mark, one of UTF-8 is read as ANSI, as in TestComplete.
        let text = if bytes.starts_with(&[0xef, 0xbb, 0xbf]) || bytes.starts_with(&[0xff, 0xfe]) { crate::aq::read(&path)? } else { crate::aq::from_ansi(&bytes) };
        let separators = if how.separators.is_empty() { separator_of(&text).to_string() } else { how.separators.clone() };
        let mut all = fields(&text, &separators, how.united, how.quote);
        let columns: Vec<String> = if how.header && !all.is_empty() { all.remove(0).into_iter().map(|c| c.trim().to_string()).collect() } else { (1..=all.iter().map(Vec::len).max().unwrap_or(0)).map(|n| format!("F{n}")).collect() };
        let n = columns.len();
        Ok(Rows { rows: typed(&all, n), columns })
    }
}

/// A number as a variable of TestComplete takes it from a CSV, in Spanish: `0900` is 900, `5,5` is a decimal and `5.5`, with the point of the thousands, 55.
fn number(t: &str) -> Option<f64> {
    let t = t.trim();
    let plain = t.strip_prefix(['-', '+']).unwrap_or(t);
    let known = plain.starts_with(|c: char| c.is_ascii_digit()) && plain.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | 'e' | 'E'));
    known.then(|| t.replace('.', "").replace(',', ".").parse().ok()).flatten()
}

impl Object for DataVariable {
    fn describe(&self) -> String {
        match &self.from.from {
            // Not the connection: it may have a password.
            Origin::Table { name, .. } => format!("the data of the table {name}"),
            Origin::Query { .. } => "the data of a query".into(),
            _ => format!("the data of {}", self.from.file),
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        // From the beginning it is read again: the test may have written it.
        let again = name.eq_ignore_ascii_case("reset");
        let kept = if again || self.read.borrow().is_some() { None } else { self.kept.borrow().clone() };
        if let Some(rows) = kept {
            *self.read.borrow_mut() = Some(TableVariable { data: RefCell::new(Rc::new(rows)), ..Default::default() });
        } else if again || self.read.borrow().is_none() {
            let rows = self.rows(rt).map_err(|e| if let Flow::Error(why) = e { Flow::Error(format!("the rows of the variable '{}' cannot be read: {why}", self.name)) } else { e })?;
            *self.kept.borrow_mut() = Some(rows.clone());
            *self.read.borrow_mut() = Some(TableVariable { data: RefCell::new(Rc::new(rows)), ..Default::default() });
        }
        self.read.borrow().as_ref().unwrap().invoke(rt, name, a)
    }
}

/// What `DDT` gives: it goes from one row to the next.
pub struct Driver {
    name: String,
    data: Rows,
    at: Cell<usize>,
}

/// The driver as an object of a script.
struct Handle(Rc<Driver>);

impl Object for Handle {
    fn describe(&self) -> String {
        self.0.name.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let d = &self.0;
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(&d.name),
            "eof" => Value::Bool(d.at.get() >= d.data.rows.len()),
            "bof" => Value::Bool(d.at.get() == 0),
            "next" => {
                d.at.set((d.at.get() + 1).min(d.data.rows.len()));
                Value::Empty
            }
            "first" => {
                d.at.set(0);
                Value::Empty
            }
            "columncount" => Value::Int(d.data.columns.len() as i64),
            "columnname" => Value::str(&d.data.columns[column(&d.data.columns, &Value::Int(arg(a, 0).to_int()?))?]),
            "value" => {
                let row = d.data.rows.get(d.at.get()).ok_or_else(|| Flow::Error(format!("{}: no quedan filas", d.name)))?;
                row[column(&d.data.columns, &arg(a, 0))?].clone()
            }
            // Calls a routine with each row.
            "drivemethod" => {
                let wanted = arg(a, 0).text();
                let (unit, routine) = wanted.rsplit_once('.').map_or((None, wanted.as_str()), |(u, r)| (Some(u), r));
                let r = rt.find_routine(unit, routine).ok_or_else(|| Flow::Error(format!("the routine {wanted} does not exist")))?;
                while d.at.get() < d.data.rows.len() {
                    rt.call(&r, vec![])?;
                    d.at.set(d.at.get() + 1);
                }
                Value::Empty
            }
            _ => return fail(format!("a data source has no '{name}'")),
        })
    }
}

/// `DDT`.
pub fn ddt(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    let add = |data: Result<Rows, String>| {
        let data = data.map_err(Flow::Error)?;
        let n = rt.drivers_made.get() + 1;
        rt.drivers_made.set(n);
        let d = Rc::new(Driver { name: format!("DDTDriver{n}"), data, at: Cell::new(0) });
        // The last one is the one in use.
        rt.drivers.borrow_mut().push(d.clone());
        Ok(Value::obj(Handle(d)))
    };
    Some(match low {
        "exceldriver" => add(sheet(&readable(rt, &arg(a, 0).text()), &arg(a, 1).text())),
        "csvdriver" => {
            let path = readable(rt, &arg(a, 0).text());
            add(openguitest_formats::xml::read_text(&path).map(|t| table_of_csv(&t)))
        }
        "adodriver" => crate::com::rows(rt, &arg(a, 0).text(), &arg(a, 1).text(), true).and_then(|(columns, rows)| add(Ok(Rows { columns, rows }))),
        // One that is not there is an object without anything.
        "driverbyname" => {
            let name = arg(a, 0).text();
            let found = rt.drivers.borrow().iter().find(|d| d.name.eq_ignore_ascii_case(&name)).cloned();
            Ok(found.map_or_else(|| Value::obj(crate::absent::Absent::new(format!("DDT.DriverByName(\"{name}\")"))), |d| Value::obj(Handle(d))))
        }
        "currentdriver" => match rt.drivers.borrow().last() {
            Some(d) => Ok(Value::obj(Handle(d.clone()))),
            None => fail("DDT has no open data source"),
        },
        "closedriver" => {
            let name = arg(a, 0).text();
            rt.drivers.borrow_mut().retain(|d| !d.name.eq_ignore_ascii_case(&name));
            Ok(Value::Empty)
        }
        _ => return None,
    })
}

/// The value with which a variable of a test begins. A table is its own in each run, and in its first row: what a script changes in it, and where it has got to, is not there in
/// the next one. The rows that come from somewhere else are not asked for again.
pub fn begun(v: &Value) -> Value {
    match v {
        Value::Obj(o) if let Some(t) = o.as_any().downcast_ref::<TableVariable>() => {
            Value::obj(TableVariable { data: RefCell::new(t.data.borrow().clone()), at: Cell::new(0), ..t.original() })
        }
        Value::Obj(o) if let Some(d) = o.as_any().downcast_ref::<DataVariable>() => Value::obj(DataVariable { name: d.name.clone(), from: d.from.clone(), read: Default::default(), kept: d.kept.clone() }),
        v => v.clone(),
    }
}

/// The value that a variable has in its file, whatever a script has changed in it.
pub fn original(v: &Value) -> Value {
    match v {
        Value::Obj(o) if let Some(t) = o.as_any().downcast_ref::<TableVariable>() => Value::obj(t.original()),
        v => begun(v),
    }
}

/// A variable of the type `Table`: with the rows that it has in its file, or empty, for the script to fill it.
#[derive(Default)]
pub struct TableVariable {
    data: RefCell<Rc<Rows>>,
    at: Cell<usize>,
    /// Those of its file, for `GetVariableDefaultValue`.
    first: Rc<Rows>,
    /// What its file has and is not understood: the log says it when it is used.
    unknown: Option<String>,
    /// Its file cannot be read: whatever asks it for something fails.
    wrong: Option<String>,
}

impl TableVariable {
    /// Why it cannot be used, for `check`.
    pub fn wrong(&self) -> Option<&str> {
        self.wrong.as_deref()
    }

    fn usable(&self) -> Res<()> {
        self.wrong.as_ref().map_or(Ok(()), |why| fail(why.clone()))
    }

    fn original(&self) -> TableVariable {
        TableVariable { data: RefCell::new(self.first.clone()), at: Cell::new(0), first: self.first.clone(), unknown: self.unknown.clone(), wrong: self.wrong.clone() }
    }

    /// With the rows that its file has.
    pub fn with(name: &str, inside: &openguitest_formats::keyword::Inside) -> TableVariable {
        use openguitest_formats::keyword::Cell as Kept;
        let value = |c: &Kept| match c {
            Kept::Empty => Value::Empty,
            Kept::Null => Value::Null,
            Kept::Text(t) => Value::str(t),
            Kept::Int(n) => Value::Int(*n),
            Kept::Float(n) => Value::Float(*n),
            Kept::Bool(b) => Value::Bool(*b),
        };
        let first = Rc::new(Rows { columns: inside.columns.clone(), rows: inside.rows.iter().map(|r| r.iter().map(value).collect()).collect() });
        let unknown = (!inside.unknown.is_empty()).then(|| format!("the table {name} has values of a type that is not known here, and they are taken as they are written: {}. TestComplete does not read that table, and leaves it without rows", inside.unknown.join(", ")));
        TableVariable { data: RefCell::new(first.clone()), at: Cell::new(0), first, unknown, wrong: inside.wrong.as_ref().map(|why| format!("the table {name} is not right: {why}")) }
    }

    fn resize(&self, rows: Option<usize>, columns: Option<usize>) {
        let mut d = self.data.borrow_mut();
        let d = Rc::make_mut(&mut *d);
        if let Some(n) = columns {
            let had = d.columns.len();
            d.columns.truncate(n);
            d.columns.extend((had..n).map(|i| format!("Column{i}")));
        }
        let n = d.columns.len();
        if let Some(r) = rows {
            d.rows.resize_with(r, Vec::new);
        }
        d.rows.iter_mut().for_each(|r| r.resize(n, Value::Empty));
    }

    /// Position of a cell, that a script gives as column and row.
    fn cell(&self, a: &[Value]) -> Res<(usize, usize)> {
        let d = self.data.borrow();
        let (c, r) = (column(&d.columns, &arg(a, 0))?, arg(a, 1).to_int()?);
        match usize::try_from(r).ok().filter(|r| *r < d.rows.len()) {
            Some(r) => Ok((r, c)),
            None => fail(format!("the table has no row {r}")),
        }
    }
}

impl Object for TableVariable {
    fn describe(&self) -> String {
        "table".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        self.usable()?;
        if let Some(why) = &self.unknown && rt.told.borrow_mut().insert(why.clone()) {
            rt.log.add(crate::report::Level::Warning, why, "");
        }
        let size = |d: &Rows| (d.rows.len(), d.columns.len());
        let (rows, columns) = size(&self.data.borrow());
        Ok(match name.to_ascii_lowercase().as_str() {
            "rowcount" => Value::Int(rows as i64),
            "columncount" => Value::Int(columns as i64),
            "columnname" => {
                let d = self.data.borrow();
                Value::str(&d.columns[column(&d.columns, &Value::Int(arg(a, 0).to_int()?))?])
            }
            "addcolumn" => {
                self.resize(None, Some(columns + 1));
                Rc::make_mut(&mut *self.data.borrow_mut()).columns[columns] = arg(a, 0).text();
                Value::Empty
            }
            "item" => {
                let (r, c) = self.cell(a)?;
                self.data.borrow().rows[r][c].clone()
            }
            // As a source of data.
            "reset" => {
                self.at.set(0);
                Value::Empty
            }
            "next" => {
                self.at.set((self.at.get() + 1).min(rows));
                Value::Empty
            }
            "iseof" => Value::Bool(self.at.get() >= rows),
            "value" => {
                let (r, c) = self.cell(&[arg(a, 0), Value::Int(self.at.get() as i64)])?;
                self.data.borrow().rows[r][c].clone()
            }
            _ => return fail(format!("a table has no '{name}'")),
        })
    }
    fn assign(&self, _rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        self.usable()?;
        let count = || value.to_int().and_then(|n| usize::try_from(n).map_err(|_| Flow::Error("it cannot be less than 0".into())));
        match name.to_ascii_lowercase().as_str() {
            "rowcount" => self.resize(Some(count()?), None),
            "columncount" => self.resize(None, Some(count()?)),
            "columnname" => {
                let i = column(&self.data.borrow().columns, &Value::Int(arg(a, 0).to_int()?))?;
                Rc::make_mut(&mut *self.data.borrow_mut()).columns[i] = value.text();
            }
            "item" => {
                let (r, c) = self.cell(a)?;
                Rc::make_mut(&mut *self.data.borrow_mut()).rows[r][c] = value;
            }
            _ => return fail(format!("'{name}' cannot be changed in a table")),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asked to TestComplete 15.86, with Windows in Spanish.
    #[test]
    fn whole_numbers_that_do_not_fit_in_32_bits_are_texts() {
        let row = |t: &str| t.split(';').map(String::from).collect::<Vec<_>>();
        let rows = typed(&[row("3000000000;1234567812345678;7;-3000000000;5;1234567812345678,5"), row("3000000001;8765432187654321;1234567812345678;-1;2147483647;1,5")], 6);
        let said: Vec<String> = rows.iter().map(|r| r.iter().map(|v| format!("{}{}", match v { Value::Str(_) => "t", Value::Int(_) => "i", _ => "d" }, v.text())).collect::<Vec<_>>().join(" ")).collect();
        assert_eq!(said, ["t3000000000 t1234567812345678 i7 t-3000000000 i5 d1,23456781234568E+15", "t3000000001 t8765432187654321 t1234567812345678 i-1 i2147483647 d1,5"]);
    }

    #[test]
    fn a_csv_keeps_what_is_between_quotes() {
        let r = table_of_csv("\u{feff}Name;Price;Zip\r\n\"Ana; \"\"la\"\" 1\";12,5;03001\r\nLuis;-7;\r\n\r\n");
        assert_eq!(r.columns, ["Name", "Price", "Zip"]);
        let texts: Vec<Vec<String>> = r.rows.iter().map(|r| r.iter().map(Value::text).collect()).collect();
        assert_eq!(texts, [["Ana; \"la\" 1", "12,5", "03001"], ["Luis", "-7", ""]]);
        assert!(matches!(r.rows[0][1], Value::Float(_)) && matches!(r.rows[1][1], Value::Int(-7)) && matches!(r.rows[0][2], Value::Str(_)));
    }
}
