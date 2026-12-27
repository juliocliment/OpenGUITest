//! The cells of the Excel files, that `openguitest_formats` reads, with the values of the tests.

use crate::value::Value;
use openguitest_formats::spreadsheet::{self, Cell};
use std::collections::BTreeMap;
use std::path::Path;

pub use openguitest_formats::spreadsheet::{reference, unzip};

#[derive(Debug, Default)]
pub struct Sheet {
    pub name: String,
    /// Row and column, from 1. Cells with only a format are there too, empty.
    pub cells: BTreeMap<(usize, usize), Value>,
}

impl Sheet {
    pub fn value(&self, row: usize, column: usize) -> Value {
        self.cells.get(&(row, column)).cloned().unwrap_or(Value::Empty)
    }

    /// First and last row, first and last column; as `UsedRange`.
    pub fn used(&self) -> (usize, usize, usize, usize) {
        let rows = || self.cells.keys().map(|k| k.0);
        let columns = || self.cells.keys().map(|k| k.1);
        (rows().min().unwrap_or(1), rows().max().unwrap_or(1), columns().min().unwrap_or(1), columns().max().unwrap_or(1))
    }
}

pub fn read(path: &Path) -> Result<Vec<Sheet>, String> {
    let value = |c: Cell| match c {
        Cell::Empty => Value::Empty,
        Cell::Int(n) => Value::Int(n),
        Cell::Float(n) => Value::Float(n),
        // As they are stored: a script asks for them as numbers.
        Cell::Date(n) if n.fract() == 0.0 => Value::Int(n as i64),
        Cell::Date(n) => Value::Float(n),
        Cell::Bool(b) => Value::Bool(b),
        Cell::Text(t) => Value::str(t),
    };
    Ok(spreadsheet::read(path)?.into_iter().map(|s| Sheet { name: s.name, cells: s.cells.into_iter().map(|(at, c)| (at, value(c))).collect() }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each `.xlsx` of a folder, copied and with another value in a cell: only that one changes. `SPREADSHEETS`, as below.
    #[test]
    #[ignore]
    fn real_files_are_written() {
        let copy = std::env::temp_dir().join(format!("openguitest-real-{}.xlsx", std::process::id()));
        let (mut folders, mut n) = (vec![std::path::PathBuf::from(std::env::var("SPREADSHEETS").unwrap())], 0);
        while let Some(f) = folders.pop() {
            for e in std::fs::read_dir(f).into_iter().flatten().flatten().map(|e| e.path()) {
                if e.is_dir() {
                    folders.push(e);
                    continue;
                }
                let Some(old) = Some(&e).filter(|e| e.extension().is_some_and(|x| x.eq_ignore_ascii_case("xlsx"))).and_then(|e| read(e).ok()) else { continue };
                std::fs::copy(&e, &copy).unwrap();
                let (_, row, _, column) = old[0].used();
                for (r, c) in [(row, column), (row + 3, column + 2)] {
                    crate::workbook::write(&copy, &copy, None, &[(r, c, Value::str("ñ & <new>"))], false).unwrap_or_else(|m| panic!("{}: {m}", e.display()));
                }
                let found = crate::workbook::differences(&old, &read(&copy).unwrap());
                assert!(found.len() == 2 && found.iter().all(|d| d.contains("ñ & <new>")), "{}: {found:?}", e.display());
                n += 1;
            }
        }
        let _ = std::fs::remove_file(copy);
        println!("{n} files");
    }

    /// For comparing with another reader: `SPREADSHEETS=<folder> cargo test -- --ignored --nocapture cells_of`.
    #[test]
    #[ignore]
    fn cells_of_real_files() {
        let mut folders = vec![std::path::PathBuf::from(std::env::var("SPREADSHEETS").unwrap())];
        while let Some(f) = folders.pop() {
            for e in std::fs::read_dir(f).unwrap().flatten().map(|e| e.path()) {
                if e.is_dir() {
                    folders.push(e);
                } else if e.extension().is_some_and(|x| x == "xls" || x == "xlsx") {
                    match read(&e) {
                        Err(m) => println!("ERROR\t{m}"),
                        Ok(all) => for s in all {
                            println!("SHEET\t{}\t{}", e.display(), s.name);
                            for ((r, c), v) in &s.cells {
                                if !v.text().is_empty() {
                                    println!("{r}\t{c}\t{}", v.text().replace(['\n', '\r', '\t'], " "));
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}
