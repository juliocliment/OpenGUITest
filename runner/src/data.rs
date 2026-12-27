//! Data for the tests: `DDT`, that goes through the rows of a sheet or of a CSV file, and the variables that are a table.

use crate::host::readable;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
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
#[derive(Debug, Default)]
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
    let head = text.lines().next().unwrap_or("");
    let separator = [',', ';', '\t'].into_iter().max_by_key(|s| (head.matches(*s).count(), *s == ',')).unwrap_or(',');
    let (mut out, mut row, mut field, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut all = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = all.next() {
        match c {
            '"' if quoted && all.peek() == Some(&'"') => {
                all.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            c if c == separator && !quoted => row.push(std::mem::take(&mut field)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                out.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        out.push(row);
    }
    out.retain(|r| r.len() > 1 || r.iter().any(|f| !f.is_empty()));
    out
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
        "adodriver" => fail("DDT.ADODriver is not implemented"),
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

/// A variable of the type `Table`: it begins empty, and is filled by the script.
#[derive(Default)]
pub struct TableVariable {
    data: RefCell<Rows>,
    at: Cell<usize>,
}

impl TableVariable {
    fn resize(&self, rows: Option<usize>, columns: Option<usize>) {
        let d = &mut *self.data.borrow_mut();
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
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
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
                self.data.borrow_mut().columns[columns] = arg(a, 0).text();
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
        let count = || value.to_int().and_then(|n| usize::try_from(n).map_err(|_| Flow::Error("it cannot be less than 0".into())));
        match name.to_ascii_lowercase().as_str() {
            "rowcount" => self.resize(Some(count()?), None),
            "columncount" => self.resize(None, Some(count()?)),
            "columnname" => {
                let i = column(&self.data.borrow().columns, &Value::Int(arg(a, 0).to_int()?))?;
                self.data.borrow_mut().columns[i] = value.text();
            }
            "item" => {
                let (r, c) = self.cell(a)?;
                self.data.borrow_mut().rows[r][c] = value;
            }
            _ => return fail(format!("'{name}' cannot be changed in a table")),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_csv_keeps_what_is_between_quotes() {
        let r = table_of_csv("\u{feff}Name;Price;Zip\r\n\"Ana; \"\"la\"\" 1\";12,5;03001\r\nLuis;-7;\r\n\r\n");
        assert_eq!(r.columns, ["Name", "Price", "Zip"]);
        let texts: Vec<Vec<String>> = r.rows.iter().map(|r| r.iter().map(Value::text).collect()).collect();
        assert_eq!(texts, [["Ana; \"la\" 1", "12,5", "03001"], ["Luis", "-7", ""]]);
        assert!(matches!(r.rows[0][1], Value::Float(_)) && matches!(r.rows[1][1], Value::Int(-7)) && matches!(r.rows[0][2], Value::Str(_)));
    }
}
