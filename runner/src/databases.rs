//! `Database Table Checkpoint` and `DBTables`: the rows of a database with those that are kept. How they are is in `dbtable`, of `formats`; the data come through ADO.

use crate::host::arg;
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::dbtable::{Cell, DbTable, Sort};

/// A value of a database, as it is kept.
fn cell(v: &Value) -> Cell {
    let (sort, text) = match v {
        Value::Empty | Value::Null => (Sort::Null, String::new()),
        Value::Int(n) => (Sort::Integer, n.to_string()),
        Value::Float(n) => (Sort::Double, n.to_string()),
        Value::Bool(b) => (Sort::Boolean, if *b { "True" } else { "False" }.into()),
        Value::Date(d) => (Sort::Date, format!("{}.000Z", crate::dates::iso(*d))),
        v => (Sort::Text, v.text()),
    };
    Cell { sort, text }
}

/// And back, for a script.
fn value(c: &Cell) -> Value {
    match c.sort {
        Sort::Null => Value::Null,
        Sort::Integer => c.text.trim().parse().map_or_else(|_| Value::str(&c.text), Value::Int),
        Sort::Double => c.text.trim().parse().map_or_else(|_| Value::str(&c.text), Value::Float),
        Sort::Boolean => Value::Bool(c.text.eq_ignore_ascii_case("true")),
        Sort::Date => crate::dates::parse(&c.shown()).map_or_else(|| Value::str(&c.text), Value::Date),
        Sort::Text => Value::str(&c.text),
    }
}

fn now(rt: &Runtime, t: &DbTable) -> Res<(Vec<String>, Vec<Vec<Cell>>)> {
    // The user goes apart, and a connection that already says one keeps it.
    let connection = if t.login.is_empty() || t.connection.to_lowercase().contains("user id=") { t.connection.clone() } else { format!("{};User ID={}", t.connection.trim_end_matches(';'), t.login) };
    let (columns, rows) = crate::com::first_rows(rt, &connection, &t.source, !t.query, t.only.unwrap_or(usize::MAX))?;
    Ok((columns, rows.iter().map(|r| r.iter().map(cell).collect()).collect()))
}

fn stored(rt: &Runtime, name: &str) -> Res<DbTable> {
    let file = rt.project.databases.get(&name.to_lowercase()).ok_or_else(|| Flow::Error("it is not in the project".into()))?;
    DbTable::open(file).map_err(Flow::Error)
}

/// Whether the database still has what is kept. What is not the same is said in one error.
pub fn check(rt: &Runtime, name: &str) -> Res<bool> {
    compare(rt, name, true, Level::Error)
}

fn compare(rt: &Runtime, name: &str, say: bool, level: Level) -> Res<bool> {
    let t = stored(rt, name)?;
    let (columns, rows) = now(rt, &t)?;
    let found = t.differences(&columns, &rows);
    if found.is_empty() {
        if say {
            rt.log.as_testcomplete(|| Some(format!("The database table checkpoint \"{name}\" passed.")));
            rt.log.highest();
            rt.note(Level::Checkpoint, format!("database {name}: right"), "");
        }
        return Ok(true);
    }
    if say {
        let more = if found.len() > 10 { format!(" and {} more", found.len() - 10) } else { String::new() };
        rt.log.as_testcomplete(|| Some(format!("The database table checkpoint \"{name}\" failed. See Details for additional information.")));
        rt.log.found("dbt", t.renewed(&columns, &rows).written().into_bytes());
        rt.log.highest();
        rt.note(level, format!("database {name}: it is not the same: {}{more}", found.iter().take(10).cloned().collect::<Vec<_>>().join(" ")), found.iter().take(200).cloned().collect::<Vec<_>>().join("\n"));
    }
    Ok(false)
}

/// `DBTables.Name`.
pub fn table(rt: &Runtime, name: &str) -> Option<Res<Value>> {
    rt.project.databases.contains_key(&name.to_lowercase()).then(|| Ok(Value::obj(Table(name.into()))))
}

struct Table(String);

impl Object for Table {
    fn describe(&self) -> String {
        format!("DBTables.{}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let t = stored(rt, &self.0)?;
        let place = |i: usize, count: usize, what: &str| -> Res<usize> { usize::try_from(arg(a, i).to_int()?).ok().filter(|n| *n < count).ok_or_else(|| Flow::Error(format!("The {what} index is out of bounds."))) };
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(&t.name),
            "description" => Value::str(""),
            "columncount" => Value::Int(t.columns.len() as i64),
            "rowcount" => Value::Int(t.rows.len() as i64),
            "columnindex" => Value::Int(t.columns.iter().position(|c| c.name.eq_ignore_ascii_case(&arg(a, 0).text())).map_or(-1, |i| i as i64)),
            "values" => {
                if arg(a, 1).is_text() {
                    return fail("Parameter type mismatch");
                }
                let row = place(0, t.rows.len(), "row")?;
                t.rows[row].get(place(1, t.columns.len(), "column")?).map_or(Value::Null, value)
            }
            "valuesselected" => Value::Bool(true),
            "connectionstring" => Value::str(&t.connection),
            "login" => Value::str(&t.login),
            "check" => Value::Bool(check(rt, &self.0)?),
            // Whether it is said, and how: a warning unless it is said, as with the tables.
            "compare" => {
                let given = |i: usize| a.get(i).filter(|v| !v.is_empty());
                let how = given(1).map_or(Ok(2), Value::to_int)?;
                let level = match how { 1 => Level::Message, 3 => Level::Error, _ => Level::Warning };
                Value::Bool(compare(rt, &self.0, how != 0 && given(0).map_or(Ok(true), Value::truthy)?, level)?)
            }
            _ => return fail(format!("{} has no '{name}'", self.describe())),
        })
    }
}

/// `runner rows`: reads the data of a database again, for Studio. The table comes through the standard input, as its file has it, because its connection may have a password; the new one goes to
/// the standard output.
pub fn read_again() -> Result<bool, String> {
    use std::io::Read;
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).map_err(|e| e.to_string())?;
    let t = DbTable::read(&text)?;
    let settings = crate::settings::Settings::load()?;
    let config = crate::runtime::Config { auto_wait: std::cell::Cell::new(std::time::Duration::from_secs(5)), playback: None, settings };
    let rt = Runtime::new(crate::project::Project::empty(), config, crate::report::Log::new(false));
    let (columns, rows) = now(&rt, &t).map_err(|e| if let Flow::Error(m) = e { m } else { "it was stopped".into() })?;
    print!("{}", t.renewed(&columns, &rows).written());
    Ok(true)
}
