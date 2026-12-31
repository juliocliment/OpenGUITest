//! `ADO.CreateADOQuery`, `CreateADODataSet`, `CreateADOTable`, `CreateADOStoredProc`, `CreateADOCommand` and `CreateADOConnection`: those of TestComplete, that are the ones of
//! Delphi, over the ADO of Windows. A set of data is always in one of its rows: past the last one it stays there, and says that it is the end.

use crate::com::ComObject;
use crate::guard;
use crate::host::{arg, readable, text, writable};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Query,
    Command,
    Data,
    Table,
    Procedure,
}

/// The states of a set of data.
const CLOSED: i64 = 0;
const BROWSE: i64 = 1;
const EDIT: i64 = 2;
const INSERT: i64 = 3;

/// A text, a table and a procedure, for ADO.
const TEXT: i64 = 1;
const TABLE: i64 = 2;
const PROCEDURE: i64 = 4;

type Given = RefCell<Vec<(String, Value)>>;

struct Data {
    kind: Kind,
    connection: RefCell<String>,
    /// The query, the table or the procedure.
    command: RefCell<String>,
    sort_of: Cell<i64>,
    params: Given,
    /// The rows, with the connection they come from when it is not a file.
    rows: RefCell<Option<Rc<ComObject>>>,
    from: RefCell<Option<Rc<ComObject>>>,
    state: Cell<i64>,
    /// What has been written in the row and not kept yet: as Delphi, it does not reach the rows until `Post`.
    pending: RefCell<Vec<(usize, Value)>>,
    first: Cell<bool>,
    last: Cell<bool>,
    filter: RefCell<String>,
    filtered: Cell<bool>,
    /// What the last `FindFirst` or one of its kind said.
    found: Cell<bool>,
    order: RefCell<String>,
    lock: Cell<i64>,
    /// What only has to be said back: `CommandTimeout`, `CacheSize`…
    others: Given,
}

/// What can be asked and changed, and how it is before.
const OTHERS: [(&str, i64); 7] = [("commandtimeout", 30), ("cachesize", 1), ("maxrecords", 0), ("cursorlocation", 2), ("cursortype", 1), ("tabledirect", 0), ("readonly", 0)];

pub struct Dataset(Rc<Data>);

fn inside(v: Value) -> Res<Rc<dyn Object>> {
    match v { Value::Obj(o) if o.as_any().is::<ComObject>() => Ok(o), _ => fail("ADO does not answer") }
}

fn of(o: &Rc<dyn Object>) -> &ComObject {
    o.as_any().downcast_ref().expect("it is one of Windows")
}

fn closed<T>() -> Res<T> {
    fail("Cannot perform this operation on a closed dataset")
}

/// Opens a connection, when it can be reached.
pub fn connect(rt: &Runtime, connection: &str) -> Res<ComObject> {
    if rt.config.settings.away.network {
        guard::check_connection(connection).map_err(Flow::Error)?;
    }
    let c = ComObject::create("ADODB.Connection")?;
    c.put("ConnectionString", &[], &Value::str(connection))?;
    c.get("Open", &[])?;
    Ok(c)
}

impl Data {
    fn rows(&self) -> Res<Rc<ComObject>> {
        self.rows.borrow().clone().map_or_else(closed, Ok)
    }

    /// ADO command with the parameters, in the order in which they appear.
    fn command(&self, c: &Rc<ComObject>) -> Res<ComObject> {
        let command = ComObject::create("ADODB.Command")?;
        command.put("ActiveConnection", &[], &Value::Obj(c.clone()))?;
        let given = self.command.borrow();
        let params = self.params.borrow();
        let (sql, names) = if self.sort_of.get() == TEXT { positional(&given) } else { (given.clone(), params.iter().map(|p| p.0.clone()).collect()) };
        command.put("CommandText", &[], &Value::str(sql))?;
        command.put("CommandType", &[], &Value::Int(self.sort_of.get()))?;
        if let Some((_, v)) = self.others.borrow().iter().find(|o| o.0 == "commandtimeout") {
            command.put("CommandTimeout", &[], v)?;
        }
        if self.sort_of.get() == PROCEDURE && !names.is_empty() {
            command.put("NamedParameters", &[], &Value::Bool(true))?;
        }
        let list = inside(command.get("Parameters", &[])?)?;
        for name in names {
            let given = params.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)).map(|(_, v)| v.clone());
            let value = given.filter(|v| !v.is_empty()).unwrap_or(Value::Null);
            // adInteger, adDouble, adBoolean, adDBTimeStamp and adVarWChar; 1 is an input parameter.
            let (kind, size) = match &value {
                Value::Int(i) if i32::try_from(*i).is_ok() => (3, 0),
                Value::Int(_) | Value::Float(_) => (5, 0),
                Value::Bool(_) => (11, 0),
                Value::Date(_) => (135, 0),
                v => (202, v.text().encode_utf16().count().max(1) as i64),
            };
            let p = command.get("CreateParameter", &[Value::str(&name), Value::Int(kind), Value::Int(1), Value::Int(size), value])?;
            of(&list).get("Append", &[p])?;
        }
        Ok(command)
    }

    fn connect(&self, rt: &Runtime) -> Res<Rc<ComObject>> {
        if self.connection.borrow().trim().is_empty() {
            return fail("Missing Connection or ConnectionString");
        }
        connect(rt, &self.connection.borrow()).map(Rc::new)
    }

    /// Its rows, that are all brought here: they are counted and gone through in any direction.
    fn set(&self) -> Res<ComObject> {
        let rows = ComObject::create("ADODB.Recordset")?;
        rows.put("CursorLocation", &[], &Value::Int(3))?;
        rows.put("CursorType", &[], &Value::Int(3))?;
        rows.put("LockType", &[], &Value::Int(self.lock.get()))?;
        Ok(rows)
    }

    fn open(&self, rt: &Runtime) -> Res<()> {
        if self.rows.borrow().is_some() {
            return Ok(());
        }
        let c = self.connect(rt)?;
        let rows = self.set()?;
        rows.get("Open", &[Value::obj(self.command(&c)?)])?;
        self.opened(rows, Some(c))
    }

    fn opened(&self, rows: ComObject, from: Option<Rc<ComObject>>) -> Res<()> {
        *self.rows.borrow_mut() = Some(Rc::new(rows));
        *self.from.borrow_mut() = from;
        self.state.set(BROWSE);
        let order = self.order.borrow().clone();
        if !order.is_empty() {
            self.rows()?.put("Sort", &[], &Value::str(order))?;
        }
        self.sift()
    }

    fn close(&self) {
        if let Some(rows) = self.rows.borrow_mut().take() {
            let _ = rows.get("Close", &[]);
        }
        if let Some(c) = self.from.borrow_mut().take() {
            let _ = c.get("Close", &[]);
        }
        self.state.set(CLOSED);
        self.pending.borrow_mut().clear();
    }

    fn count(&self) -> Res<i64> {
        self.rows()?.get("RecordCount", &[])?.to_int()
    }

    fn at(&self) -> Res<i64> {
        // Without rows, or in a new one, it is a number below zero.
        self.rows()?.get("AbsolutePosition", &[])?.to_int()
    }

    /// The filter, when it is in use, and to the first row.
    fn sift(&self) -> Res<()> {
        let filter = if self.filtered.get() && !self.filter.borrow().is_empty() { Value::str(&*self.filter.borrow()) } else { Value::Int(0) };
        self.rows()?.put("Filter", &[], &filter)?;
        self.end(false)
    }

    /// To the first row or to the last one.
    fn end(&self, last: bool) -> Res<()> {
        let empty = self.count()? == 0;
        if !empty {
            self.rows()?.get(if last { "MoveLast" } else { "MoveFirst" }, &[])?;
        }
        self.first.set(!last || empty);
        self.last.set(last || empty);
        Ok(())
    }

    /// What was being written is kept, if there is something, before going to another place.
    fn settle(&self) -> Res<()> {
        match self.state.get() {
            CLOSED => closed(),
            BROWSE => Ok(()),
            _ if !self.pending.borrow().is_empty() => self.post(),
            _ => self.browse(),
        }
    }

    fn post(&self) -> Res<()> {
        let rows = self.rows()?;
        let keep = || {
            if self.state.get() == INSERT {
                rows.get("AddNew", &[])?;
            }
            for (i, v) in &*self.pending.borrow() {
                of(&self.native(*i)?).put("Value", &[], v)?;
            }
            rows.get("Update", &[])
        };
        if let Err(e) = keep() {
            // It is still being written, and the rows are as before.
            let _ = rows.get("CancelUpdate", &[]);
            return Err(e);
        }
        self.browse()
    }

    fn browse(&self) -> Res<()> {
        self.state.set(BROWSE);
        self.pending.borrow_mut().clear();
        let empty = self.count()? == 0;
        self.first.set(empty);
        self.last.set(empty);
        Ok(())
    }

    /// As many rows as it can, forward or back. How many they were.
    fn step(&self, by: i64) -> Res<i64> {
        self.settle()?;
        let (count, at) = (self.count()?, self.at()?);
        if count == 0 || by == 0 {
            return Ok(0);
        }
        let to = (at + by).clamp(1, count);
        self.rows()?.put("AbsolutePosition", &[], &Value::Int(to))?;
        self.first.set(at + by < 1);
        self.last.set(at + by > count);
        Ok(to - at)
    }

    fn fields(&self) -> Res<Vec<Rc<dyn Object>>> {
        let Ok(rows) = self.rows() else { return Ok(vec![]) };
        let all = inside(rows.get("Fields", &[])?)?;
        (0..of(&all).get("Count", &[])?.to_int()?).map(|i| inside(of(&all).get("Item", &[Value::Int(i)])?)).collect()
    }

    /// The place of a field, by its name.
    fn field(&self, name: &str) -> Res<Option<usize>> {
        for (i, f) in self.fields()?.iter().enumerate() {
            if of(f).get("Name", &[])?.text().eq_ignore_ascii_case(name) {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    fn needed(&self, name: &str) -> Res<usize> {
        self.field(name)?.ok_or_else(|| Flow::Error(format!("Field '{name}' not found")))
    }

    fn native(&self, i: usize) -> Res<Rc<dyn Object>> {
        let rows = inside(self.rows()?.get("Fields", &[])?)?;
        inside(of(&rows).get("Item", &[Value::Int(i as i64)])?)
    }

    fn value(&self, i: usize) -> Res<Value> {
        if let Some((_, v)) = self.pending.borrow().iter().find(|p| p.0 == i) {
            return Ok(v.clone());
        }
        // Without rows, or in a new one, there is nothing in the fields.
        if self.state.get() == INSERT || self.count()? == 0 { Ok(Value::Null) } else { of(&self.native(i)?).get("Value", &[]) }
    }

    fn write(&self, i: usize, v: &Value) -> Res<()> {
        if self.state.get() < EDIT {
            return fail("Dataset not in edit or insert mode");
        }
        let mut pending = self.pending.borrow_mut();
        pending.retain(|p| p.0 != i);
        pending.push((i, if matches!(v, Value::Empty) { Value::Null } else { v.clone() }));
        Ok(())
    }

    /// The first row whose fields have those values: 1, it does not matter how it is written, as ADO always does; 2, it may be only the beginning.
    fn locate(&self, names: &str, wanted: &Value, options: i64) -> Res<bool> {
        let found = self.search(names, wanted, options)?;
        if let Some(at) = found {
            self.go(at)?;
        }
        Ok(found.is_some())
    }

    fn go(&self, at: i64) -> Res<()> {
        self.rows()?.put("AbsolutePosition", &[], &Value::Int(at))?;
        self.first.set(false);
        self.last.set(false);
        Ok(())
    }

    /// The same row, without going to it: what it has in other fields, a list when they are several. Null without it.
    fn lookup(&self, names: &str, wanted: &Value, results: &str) -> Res<Value> {
        let results = results.split(';').map(|n| self.needed(n.trim())).collect::<Res<Vec<_>>>()?;
        let Some(at) = self.search(names, wanted, 0)? else { return Ok(Value::Null) };
        let (rows, before) = (self.rows()?, self.at()?);
        rows.put("AbsolutePosition", &[], &Value::Int(at))?;
        let all = results.iter().map(|i| self.value(*i)).collect::<Res<Vec<_>>>();
        rows.put("AbsolutePosition", &[], &Value::Int(before))?;
        let mut all = all?;
        Ok(if all.len() == 1 { all.remove(0) } else { Value::List(Rc::new(all)) })
    }

    /// `FindFirst`, `FindNext`, `FindPrior` and `FindLast`: among the rows of the filter, also when it is not in use. It stays where it was when there is none.
    fn find(&self, restart: bool, forward: bool) -> Res<bool> {
        self.settle()?;
        self.found.set(false);
        let (rows, count, before) = (self.rows()?, self.count()?, self.at()?);
        if count == 0 {
            return Ok(false);
        }
        // Another look at the same rows: a filter in this one would move it.
        let clone = inside(rows.get("Clone", &[])?)?;
        let other = of(&clone);
        let filter = self.filter.borrow().clone();
        other.put("Filter", &[], &if filter.is_empty() { Value::Int(0) } else { Value::str(filter) })?;
        let mut places = vec![];
        while !other.get("EOF", &[])?.truthy()? {
            rows.put("Bookmark", &[], &other.get("Bookmark", &[])?)?;
            places.push(self.at()?);
            other.get("MoveNext", &[])?;
        }
        let _ = other.get("Close", &[]);
        // With another filter in use, a row that it leaves out has no place.
        let places = places.into_iter().filter(|p| *p > 0 && (restart || if forward { *p > before } else { *p < before }));
        match if forward { places.min() } else { places.max() } {
            Some(at) => {
                self.go(at)?;
                self.found.set(true);
            }
            None => rows.put("AbsolutePosition", &[], &Value::Int(before))?,
        }
        Ok(self.found.get())
    }

    fn search(&self, names: &str, wanted: &Value, options: i64) -> Res<Option<i64>> {
        self.settle()?;
        let places = names.split(';').map(|n| self.needed(n.trim())).collect::<Res<Vec<_>>>()?;
        let wanted: Vec<Value> = match wanted { Value::List(l) => l.to_vec(), v => vec![v.clone()] };
        if wanted.len() != places.len() {
            return fail(format!("Locate: {} fields and {} values", places.len(), wanted.len()));
        }
        let (rows, count, before) = (self.rows()?, self.count()?, self.at()?);
        let mut found = None;
        for at in 1..=count {
            rows.put("AbsolutePosition", &[], &Value::Int(at))?;
            let mut all = true;
            for (i, w) in places.iter().zip(&wanted) {
                let has = self.value(*i)?;
                let (a, b) = (has.text().to_lowercase(), w.text().to_lowercase());
                all &= has.is_empty() == w.is_empty() && (a == b || !has.is_text() && has.same(w) || options & 2 != 0 && has.is_text() && a.starts_with(&b));
            }
            if all {
                found = Some(at);
                break;
            }
        }
        if count > 0 {
            rows.put("AbsolutePosition", &[], &Value::Int(before))?;
        }
        Ok(found)
    }

    fn execute(&self, rt: &Runtime) -> Res<Value> {
        let c = self.connect(rt)?;
        let done = self.command(&c)?.get("Execute", &[])?;
        // Without rows the recordset comes closed. Otherwise it keeps its connection.
        if let Value::Obj(rows) = &done && of(rows).get("State", &[])?.to_int()? != 0 {
            return Ok(done);
        }
        let _ = c.get("Close", &[]);
        Ok(Value::Empty)
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        self.close();
    }
}

impl Dataset {
    pub fn new(kind: Kind) -> Dataset {
        let sort_of = Cell::new(match kind { Kind::Table => TABLE, Kind::Procedure => PROCEDURE, _ => TEXT });
        // A query is only read, unless it is said.
        let lock = Cell::new(if matches!(kind, Kind::Query | Kind::Command) { 1 } else { 3 });
        Dataset(Rc::new(Data { kind, sort_of, lock, connection: Default::default(), command: Default::default(), params: Default::default(), rows: Default::default(), from: Default::default(), state: Cell::new(CLOSED), pending: Default::default(), first: Cell::new(true), last: Cell::new(true), filter: Default::default(), filtered: Default::default(), found: Default::default(), order: Default::default(), others: Default::default() }))
    }

    /// What its text is called in each one.
    fn is_command(&self, name: &str) -> bool {
        match self.0.kind { Kind::Query | Kind::Command => ["sql", "commandtext"].contains(&name), Kind::Data => name == "commandtext", Kind::Table => name == "tablename", Kind::Procedure => name == "procedurename" }
    }
}

const MEMBERS: &str = "open close active first next prior last moveby eof bof isempty recordcount recno fieldcount field fieldbyname findfield fieldvalues edit insert append post cancel delete modified state canmodify locate lookup findfirst findlast findnext findprior found filter filtered sort \
    parameters connectionstring loadfromfile savetofile requery refresh getbookmark gotobookmark bookmark recordset recordsetstate supports updatebatch cancelbatch cancelupdates disablecontrols enablecontrols checkbrowsemode execsql execute execproc sql commandtext tablename procedurename";

impl Object for Dataset {
    fn describe(&self) -> String {
        match self.0.kind { Kind::Query => "ADOQuery", Kind::Command => "ADOCommand", Kind::Data => "ADODataSet", Kind::Table => "ADOTable", Kind::Procedure => "ADOStoredProc" }.into()
    }
    fn has(&self, name: &str) -> bool {
        MEMBERS.split_whitespace().any(|m| m.eq_ignore_ascii_case(name))
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        crate::app::finish(rt);
        let d = &self.0;
        let field = |i: usize| Value::obj(Field(d.clone(), i));
        let nothing = |r: Res<()>| r.map(|()| Value::Empty);
        let low = name.to_ascii_lowercase();
        match low.as_str() {
            "open" => nothing(d.open(rt)),
            "close" => {
                d.close();
                Ok(Value::Empty)
            }
            "active" => Ok(Value::Bool(d.state.get() != CLOSED)),
            "state" => Ok(Value::Int(d.state.get())),
            "execsql" | "execute" | "execproc" => d.execute(rt),
            "eof" => Ok(Value::Bool(d.state.get() == CLOSED || d.last.get())),
            "bof" => Ok(Value::Bool(d.state.get() == CLOSED || d.first.get())),
            "first" | "last" => nothing(d.settle().and_then(|()| d.end(low == "last"))),
            "next" | "prior" => d.step(if low == "next" { 1 } else { -1 }).map(|_| Value::Empty),
            "moveby" => d.step(arg(a, 0).to_int()?).map(Value::Int),
            "recordcount" => d.count().map(Value::Int),
            "isempty" => d.count().map(|n| Value::Bool(n == 0)),
            "recno" => d.at().map(|n| Value::Int(n.max(0))),
            "canmodify" => Ok(Value::Bool(d.state.get() != CLOSED && d.lock.get() != 1)),
            "modified" => Ok(Value::Bool(!d.pending.borrow().is_empty())),
            "fieldcount" => Ok(Value::Int(d.fields()?.len() as i64)),
            "field" | "fields" => {
                let (i, n) = (arg(a, 0).to_int()?, d.fields()?.len());
                usize::try_from(i).ok().filter(|i| *i < n).map(field).ok_or_else(|| Flow::Error(format!("List index out of bounds ({i})")))
            }
            "fieldbyname" => d.needed(&text(a, 0)).map(field),
            "findfield" => Ok(d.field(&text(a, 0))?.map_or(Value::Null, field)),
            "fieldvalues" => d.value(d.needed(&text(a, 0))?),
            "edit" => {
                if d.state.get() == BROWSE {
                    // Without rows, what is written goes in a new one.
                    if d.count()? == 0 {
                        return self.invoke(rt, "append", &[]);
                    }
                    d.state.set(EDIT);
                }
                if d.state.get() == CLOSED { closed() } else { Ok(Value::Empty) }
            }
            "append" | "insert" => {
                d.settle()?;
                d.state.set(INSERT);
                Ok(Value::Empty)
            }
            "post" if d.state.get() < EDIT => fail("Dataset not in edit or insert mode"),
            "post" => nothing(d.post()),
            "cancel" => nothing(if d.state.get() == CLOSED { Ok(()) } else { d.browse() }),
            "checkbrowsemode" => nothing(d.settle()),
            "delete" => {
                if d.state.get() == CLOSED {
                    return closed();
                }
                let new = d.state.get() == INSERT;
                d.browse()?;
                if new {
                    return Ok(Value::Empty);
                }
                if d.count()? == 0 {
                    return fail("Cannot perform this operation on an empty dataset");
                }
                let rows = d.rows()?;
                let at = d.at()?;
                rows.get("Delete", &[])?;
                let count = d.count()?;
                if count > 0 {
                    rows.put("AbsolutePosition", &[], &Value::Int(at.min(count)))?;
                }
                nothing(d.browse())
            }
            "locate" => d.locate(&text(a, 0), &arg(a, 1), a.get(2).map_or(Ok(0), Value::to_int)?).map(Value::Bool),
            "lookup" => d.lookup(&text(a, 0), &arg(a, 1), &text(a, 2)),
            "findfirst" | "findlast" | "findnext" | "findprior" => d.find(low.ends_with('t') && low != "findnext", low == "findfirst" || low == "findnext").map(Value::Bool),
            "found" => Ok(Value::Bool(d.found.get())),
            "filter" => Ok(Value::str(&*d.filter.borrow())),
            "filtered" => Ok(Value::Bool(d.filtered.get())),
            "sort" => Ok(Value::str(&*d.order.borrow())),
            "requery" | "refresh" => {
                d.settle()?;
                if d.from.borrow().is_some() {
                    d.rows()?.get("Requery", &[])?;
                }
                nothing(d.end(false))
            }
            "bookmark" | "getbookmark" => d.rows()?.get("Bookmark", &[]),
            "gotobookmark" => nothing(d.settle().and_then(|()| d.rows()?.put("Bookmark", &[], &arg(a, 0))).and_then(|()| d.browse())),
            "supports" => d.rows()?.get("Supports", a),
            "updatebatch" | "cancelbatch" => d.rows()?.get(name, a),
            "cancelupdates" => d.rows()?.get("CancelBatch", &[]),
            "recordset" => Ok(Value::Obj(d.rows()?)),
            "recordsetstate" => d.rows()?.get("State", &[]),
            // Nothing is shown here.
            "disablecontrols" | "enablecontrols" | "updatecursorpos" | "cursorposchanged" | "freebookmark" => Ok(Value::Empty),
            "controlsdisabled" => Ok(Value::Bool(false)),
            "loadfromfile" => {
                let file = readable(rt, &text(a, 0));
                let rows = d.set()?;
                // 4, they are not sent to anybody; 256, it is a file.
                rows.put("LockType", &[], &Value::Int(4))?;
                rows.get("Open", &[Value::str(file.to_string_lossy()), Value::str("Provider=MSPersist"), Value::Int(3), Value::Int(4), Value::Int(256)])?;
                d.close();
                nothing(d.opened(rows, None))
            }
            "savetofile" => {
                d.settle()?;
                let file = writable(rt, &text(a, 0))?;
                // ADO does not write over another one.
                if file.is_file() {
                    std::fs::remove_file(&file).map_err(|e| Flow::Error(format!("{}: {e}", file.display())))?;
                }
                d.rows()?.get("Save", &[Value::str(file.to_string_lossy()), Value::Int(a.get(1).map_or(Ok(0), Value::to_int)?)]).map(|_| Value::Empty)
            }
            "parameters" => Ok(Value::obj(Parameters(d.clone()))),
            "connectionstring" => Ok(Value::str(&*d.connection.borrow())),
            "commandtype" if d.kind != Kind::Procedure => Ok(Value::Int(d.sort_of.get())),
            "locktype" => Ok(Value::Int(d.lock.get())),
            n if self.is_command(n) => Ok(Value::str(&*d.command.borrow())),
            n => match OTHERS.iter().find(|o| o.0 == n) {
                Some((_, v)) => Ok(d.others.borrow().iter().find(|o| o.0 == n).map_or(if ["tabledirect", "readonly"].contains(&n) { Value::Bool(false) } else { Value::Int(*v) }, |o| o.1.clone())),
                None => fail(format!("{} has no '{name}'", self.describe())),
            },
        }
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        crate::com::check(rt, name, &value)?;
        let d = &self.0;
        let low = name.to_ascii_lowercase();
        match low.as_str() {
            "connectionstring" => *d.connection.borrow_mut() = value.text(),
            "active" => if value.truthy()? { d.open(rt)? } else { d.close() },
            "fieldvalues" => d.write(d.needed(&text(a, 0))?, &value)?,
            "filter" => {
                *d.filter.borrow_mut() = value.text();
                if d.filtered.get() && d.rows().is_ok() {
                    d.settle().and_then(|()| d.sift())?;
                }
            }
            "filtered" => {
                d.filtered.set(value.truthy()?);
                if d.rows().is_ok() {
                    d.settle().and_then(|()| d.sift())?;
                }
            }
            "sort" => {
                if d.rows().is_ok() {
                    d.settle()?;
                    d.rows()?.put("Sort", &[], &value)?;
                    d.end(false)?;
                }
                *d.order.borrow_mut() = value.text();
            }
            "recno" => {
                let by = value.to_int()? - d.at()?;
                d.step(by)?;
            }
            "bookmark" => {
                self.invoke(rt, "gotobookmark", &[value])?;
            }
            "locktype" => d.lock.set(value.to_int()?),
            "commandtype" => match value.to_int()? {
                n @ (TEXT | TABLE | PROCEDURE | 512) => d.sort_of.set(n),
                n => return fail(format!("{}: the command type {n} is not known", self.describe())),
            },
            n if self.is_command(n) => *d.command.borrow_mut() = value.text(),
            n if OTHERS.iter().any(|o| o.0 == n) => {
                let mut others = d.others.borrow_mut();
                others.retain(|o| o.0 != n);
                others.push((low, value));
            }
            _ => return fail(format!("{}: '{name}' cannot be assigned", self.describe())),
        }
        Ok(())
    }
}

struct Field(Rc<Data>, usize);

/// The type of a field for Delphi, by that of ADO.
fn delphi(ado: i64) -> i64 {
    match ado {
        3 => 3, 2 | 16 => 2, 17 | 18 => 4, 11 => 5, 4 | 5 => 6, 6 => 7, 14 | 131 | 139 => 8, 7 | 133..=135 => 11, 20 | 21 => 25, 72 => 38, 128 => 12, 204 => 13, 205 => 15, 129 | 200 => 1, 130 | 202 => 24, 201 => 16, 203 => 39, _ => 0,
    }
}

impl Object for Field {
    fn describe(&self) -> String {
        "field".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn has(&self, name: &str) -> bool {
        "value asstring asinteger asfloat asboolean asdatetime ascurrency asvariant isnull fieldname".split(' ').any(|n| n.eq_ignore_ascii_case(name))
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let (d, i) = (&self.0, self.1);
        let v = || d.value(i);
        let own = |n: &str| of(&d.native(i)?).get(n, &[]);
        Ok(match name.to_ascii_lowercase().as_str() {
            "value" | "asvariant" | "newvalue" | "curvalue" => v()?,
            "oldvalue" => own("OriginalValue")?,
            "asstring" | "text" | "displaytext" => Value::str(v()?.text()),
            "asinteger" => Value::Int(if v()?.is_empty() { 0 } else { v()?.to_int()? }),
            "asfloat" | "ascurrency" => Value::Float(if v()?.is_empty() { 0.0 } else { v()?.to_float()? }),
            "asboolean" => Value::Bool(v()?.truthy()?),
            "asdatetime" => match v()? {
                Value::Str(s) => Value::Date(crate::dates::parse(&s).ok_or_else(|| Flow::Error(format!("'{s}' is not a valid date and time")))?),
                Value::Empty | Value::Null => Value::Date(0.0),
                v => Value::Date(v.to_float()?),
            },
            "isnull" => Value::Bool(v()?.is_empty()),
            "fieldname" | "fullname" | "displayname" | "displaylabel" => own("Name")?,
            "index" => Value::Int(i as i64),
            "fieldno" => Value::Int(i as i64 + 1),
            "datatype" => Value::Int(delphi(own("Type")?.to_int()?)),
            "size" | "datasize" => {
                let (kind, size) = (own("Type")?.to_int()?, own("DefinedSize")?.to_int()?);
                let long = name.len() > 4;
                Value::Int(match delphi(kind) { 24 => if long { (size + 1) * 2 } else { size }, 1 => size + i64::from(long), _ if long => size, _ => 0 })
            }
            "isblob" => Value::Bool([15, 16, 39].contains(&delphi(own("Type")?.to_int()?))),
            "canmodify" => Value::Bool(d.lock.get() != 1),
            "readonly" => Value::Bool(false),
            "clear" => {
                d.write(i, &Value::Null)?;
                Value::Empty
            }
            _ => return fail(format!("a field has no '{name}'")),
        })
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        let value = match name.to_ascii_lowercase().as_str() {
            "value" | "asvariant" => value,
            "asstring" | "text" => Value::str(value.text()),
            "asinteger" => Value::Int(value.to_int()?),
            "asfloat" | "ascurrency" => Value::Float(value.to_float()?),
            "asboolean" => Value::Bool(value.truthy()?),
            "asdatetime" => Value::Date(value.to_float()?),
            _ => return fail(format!("a field: '{name}' cannot be assigned")),
        };
        self.0.write(self.1, &value)
    }
}

struct Parameters(Rc<Data>);

impl Object for Parameters {
    fn describe(&self) -> String {
        "Parameters".into()
    }
    fn invoke(&self, _rt: &Runtime, name: &str, args: &[Value]) -> Res<Value> {
        match (name.to_ascii_lowercase().as_str(), args.first()) {
            ("parambyname", Some(n)) => Ok(Value::obj(Parameter(self.0.clone(), n.text()))),
            _ => fail(format!("Parameters has no '{name}'")),
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

struct Parameter(Rc<Data>, String);

impl Object for Parameter {
    fn describe(&self) -> String {
        format!("parameter {}", self.1)
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _args: &[Value]) -> Res<Value> {
        if !name.eq_ignore_ascii_case("value") {
            return fail(format!("a parameter has no '{name}'"));
        }
        Ok(self.0.params.borrow().iter().find(|(n, _)| n.eq_ignore_ascii_case(&self.1)).map_or(Value::Empty, |(_, v)| v.clone()))
    }
    fn assign(&self, _rt: &Runtime, name: &str, _args: &[Value], value: Value) -> Res<()> {
        // The type is taken from the value.
        if name.eq_ignore_ascii_case("value") {
            let mut all = self.0.params.borrow_mut();
            // Where it was: a procedure takes them in their order.
            match all.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&self.1)) {
                Some(p) => p.1 = value,
                None => all.push((self.1.clone(), value)),
            }
        }
        Ok(())
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Turns `:name` into `?`, except inside quotes, and returns the names in order.
fn positional(sql: &str) -> (String, Vec<String>) {
    let (mut out, mut names, mut quoted) = (String::new(), Vec::new(), false);
    let mut it = sql.chars().peekable();
    while let Some(c) = it.next() {
        quoted ^= c == '\'';
        if c == ':' && !quoted && it.peek().is_some_and(|n| n.is_alphabetic() || *n == '_') {
            let mut name = String::new();
            while let Some(n) = it.next_if(|n| n.is_alphanumeric() || *n == '_') {
                name.push(n);
            }
            names.push(name);
            out.push('?');
        } else {
            out.push(c);
        }
    }
    (out, names)
}

/// `ADO.CreateADOConnection`. Its window of the user and the password is never opened: nobody would answer it.
pub struct Connection {
    own: ComObject,
    prompt: Cell<bool>,
    inside: Cell<bool>,
}

impl Connection {
    pub fn new() -> Res<Connection> {
        Ok(Connection { own: ComObject::create("ADODB.Connection")?, prompt: Cell::new(true), inside: Cell::new(false) })
    }

    fn open(&self, rt: &Runtime, a: &[Value]) -> Res<()> {
        if self.is_open()? {
            return Ok(());
        }
        let connection = self.own.get("ConnectionString", &[])?.text();
        if rt.config.settings.away.network {
            guard::check_connection(&connection).map_err(Flow::Error)?;
        }
        // The user and the password go after the text of the connection, that it has already.
        let given: Vec<Value> = if a.is_empty() { vec![] } else { [Value::str(connection)].into_iter().chain(a.iter().take(2).cloned()).collect() };
        self.own.get("Open", &given).map(|_| ())
    }

    fn is_open(&self) -> Res<bool> {
        Ok(self.own.get("State", &[])?.to_int()? != 0)
    }
}

impl Object for Connection {
    fn describe(&self) -> String {
        "ADOConnection".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn has(&self, name: &str) -> bool {
        "open close connected execute execute_ begintrans committrans rollbacktrans intransaction connectionstring loginprompt state".split(' ').any(|n| n.eq_ignore_ascii_case(name))
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        crate::app::finish(rt);
        Ok(match name.to_ascii_lowercase().as_str() {
            "open" => {
                self.open(rt, a)?;
                Value::Empty
            }
            "close" => {
                if self.is_open()? {
                    self.own.get("Close", &[])?;
                }
                self.inside.set(false);
                Value::Empty
            }
            "connected" => Value::Bool(self.is_open()?),
            "loginprompt" => Value::Bool(self.prompt.get()),
            "keepconnection" => Value::Bool(true),
            "intransaction" => Value::Bool(self.inside.get()),
            low @ ("begintrans" | "committrans" | "rollbacktrans") => {
                self.open(rt, &[])?;
                let done = self.own.get(name, &[])?;
                self.inside.set(low == "begintrans");
                done
            }
            "execute" | "execute_" => {
                self.open(rt, &[])?;
                let rows = self.own.get("Execute", &[arg(a, 0)])?;
                match &rows {
                    // One that only does something gives them closed.
                    Value::Obj(o) if of(o).get("State", &[])?.to_int()? == 0 => Value::Empty,
                    _ => rows,
                }
            }
            "defaultdatabase" if !self.is_open()? => Value::str(""),
            "state" | "version" | "provider" | "connectionstring" | "connectiontimeout" | "commandtimeout" | "cursorlocation" | "isolationlevel" | "mode" | "defaultdatabase" | "attributes" | "errors" | "properties" => self.own.get(name, &[])?,
            _ => return fail(format!("ADOConnection has no '{name}'")),
        })
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        crate::com::check(rt, name, &value)?;
        match name.to_ascii_lowercase().as_str() {
            "connected" => self.invoke(rt, if value.truthy()? { "open" } else { "close" }, &[]).map(|_| ()),
            "loginprompt" => {
                self.prompt.set(value.truthy()?);
                Ok(())
            }
            "connectionstring" | "provider" | "connectiontimeout" | "commandtimeout" | "cursorlocation" | "isolationlevel" | "mode" | "defaultdatabase" | "attributes" => self.own.put(name, a, &value),
            _ => fail(format!("ADOConnection: '{name}' cannot be assigned")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_parameters_become_positional() {
        let (sql, names) = positional("INSERT t VALUES (:A, '10:20 :no', :B_1, :A)");
        assert_eq!(sql, "INSERT t VALUES (?, '10:20 :no', ?, ?)");
        assert_eq!(names, ["A", "B_1", "A"]);
    }
}
