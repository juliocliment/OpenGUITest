//! COM automation objects (ADO), called by name like scripts do.

use crate::guard;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::Win32::Foundation::VARIANT_TRUE;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Variant::*;
use windows::core::{BSTR, GUID, HSTRING, IUnknown, Interface, PCWSTR};

/// The name of what a script gives, that has none.
pub const OF_SCRIPT: &str = "object of the script";

pub struct ComObject {
    disp: IDispatch,
    name: String,
}

pub fn to_variant(v: &Value) -> VARIANT {
    match v {
        Value::Empty => VARIANT::default(),
        Value::Null => {
            let mut x = VARIANT::default();
            unsafe { (*x.Anonymous.Anonymous).vt = VT_NULL };
            x
        }
        Value::Bool(b) => VARIANT::from(*b),
        Value::Int(i) => i32::try_from(*i).map(VARIANT::from).unwrap_or_else(|_| VARIANT::from(*i as f64)),
        Value::Float(f) => VARIANT::from(*f),
        Value::Date(d) => {
            let mut x = VARIANT::from(*d);
            unsafe { (*x.Anonymous.Anonymous).vt = VT_DATE };
            x
        }
        Value::Obj(o) => match o.as_any().downcast_ref::<ComObject>() {
            Some(c) => VARIANT::from(c.disp.clone()),
            None => VARIANT::from(BSTR::from(v.text())),
        },
        other => VARIANT::from(BSTR::from(other.text())),
    }
}

pub fn from_variant(v: &VARIANT, name: &str) -> Value {
    unsafe {
        let a = &*v.Anonymous.Anonymous;
        match a.vt {
            VT_EMPTY => Value::Empty,
            VT_NULL => Value::Null,
            VT_BOOL => Value::Bool(a.Anonymous.boolVal == VARIANT_TRUE),
            VT_BSTR => Value::str((*a.Anonymous.bstrVal).to_string()),
            VT_DATE => Value::Date(a.Anonymous.date),
            VT_DISPATCH => match (*a.Anonymous.pdispVal).clone() {
                Some(disp) => Value::obj(ComObject { disp, name: name.into() }),
                None => Value::Empty,
            },
            t if t.0 & VT_ARRAY.0 != 0 && t.0 & VT_BYREF.0 == 0 => list(v).unwrap_or_else(|| Value::obj(Table(v.clone()))),
            VT_I1 | VT_I2 | VT_I4 | VT_INT | VT_UI1 | VT_UI2 | VT_UI4 | VT_I8 => convert(v, VT_I4).map(|x| Value::Int((*x.Anonymous.Anonymous).Anonymous.lVal.into())).unwrap_or(Value::Empty),
            _ => match convert(v, VT_R8) {
                Some(x) => Value::Float((*x.Anonymous.Anonymous).Anonymous.dblVal),
                None => convert(v, VT_BSTR).map(|x| Value::str((*(*x.Anonymous.Anonymous).Anonymous.bstrVal).to_string())).unwrap_or(Value::Empty),
            },
        }
    }
}

fn convert(v: &VARIANT, to: VARENUM) -> Option<VARIANT> {
    let mut out = VARIANT::default();
    unsafe { VariantChangeType(&mut out, v, VAR_CHANGE_FLAGS(0), to).ok()? };
    Some(out)
}

/// The values of a list of one dimension.
fn list(v: &VARIANT) -> Option<Value> {
    unsafe {
        let all = (*v.Anonymous.Anonymous).Anonymous.parray;
        if all.is_null() || SafeArrayGetDim(all) != 1 {
            return None;
        }
        let kind = SafeArrayGetVartype(all).ok()?;
        let read = |i: i32| {
            let mut out = VARIANT::default();
            let place: *mut std::ffi::c_void = if kind == VT_VARIANT { (&raw mut out).cast() } else {
                (*out.Anonymous.Anonymous).vt = kind;
                // All the plain values are in the same place.
                (&raw mut (*out.Anonymous.Anonymous).Anonymous).cast()
            };
            SafeArrayGetElement(all, &i, place).ok()?;
            Some(from_variant(&out, OF_SCRIPT))
        };
        let (from, to) = (SafeArrayGetLBound(all, 1).ok()?, SafeArrayGetUBound(all, 1).ok()?);
        Some(Value::List(Rc::new((from..=to).map(read).collect::<Option<_>>()?)))
    }
}

/// A list for a script or for an object of Windows.
pub fn of_list(all: &[Value]) -> VARIANT {
    unsafe {
        let array = SafeArrayCreateVector(VT_VARIANT, 0, all.len() as u32);
        for (i, v) in all.iter().enumerate() {
            let given = crate::engine::give(v);
            let _ = SafeArrayPutElement(array, &(i as i32), (&raw const given).cast());
        }
        let mut out = VARIANT::default();
        let inner = &mut *out.Anonymous.Anonymous;
        inner.vt = VARENUM(VT_ARRAY.0 | VT_VARIANT.0);
        inner.Anonymous.parray = array;
        out
    }
}

/// A list of several dimensions, as the one of `GetRows`: it only goes from one side to the other, or gives one of its values.
pub struct Table(pub VARIANT);

impl Object for Table {
    fn describe(&self) -> String {
        "table".into()
    }
    fn invoke(&self, _rt: &Runtime, name: &str, args: &[Value]) -> Res<Value> {
        let at = args.iter().map(|a| a.to_int().map(|i| i as i32)).collect::<Res<Vec<_>>>()?;
        unsafe {
            let all = (*self.0.Anonymous.Anonymous).Anonymous.parray;
            if !name.eq_ignore_ascii_case("item") || SafeArrayGetDim(all) as usize != at.len() || !SafeArrayGetVartype(all).is_ok_and(|k| k == VT_VARIANT) {
                return fail("a value of a table is asked for with its place in each of its dimensions");
            }
            let mut out = VARIANT::default();
            SafeArrayGetElement(all, at.as_ptr(), (&raw mut out).cast()).map_err(|e| Flow::Error(e.message()))?;
            Ok(from_variant(&out, OF_SCRIPT))
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl ComObject {
    pub fn new(disp: IDispatch, name: &str) -> ComObject {
        ComObject { disp, name: name.into() }
    }

    pub fn create(prog_id: &str) -> Res<ComObject> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let made = CLSIDFromProgID(&HSTRING::from(prog_id)).and_then(|id| CoCreateInstance::<_, IDispatch>(&id, None, CLSCTX_INPROC_SERVER));
            match made {
                Ok(disp) => Ok(ComObject { disp, name: prog_id.into() }),
                Err(e) => fail(format!("{prog_id}: {}", e.message())),
            }
        }
    }

    /// A routine of a script: it only answers to a call. Those that are given by reference come back with what they have at the end.
    pub fn run(&self, name: &str, args: &[Value], by_ref: &[bool]) -> Res<(Value, Vec<Value>)> {
        let mut cells: Vec<VARIANT> = args.iter().map(crate::engine::give).collect();
        let given = (0..args.len()).rev().map(|i| if by_ref.get(i) == Some(&true) {
            let mut out = VARIANT::default();
            unsafe {
                let inner = &mut *out.Anonymous.Anonymous;
                inner.vt = VARENUM(VT_BYREF.0 | VT_VARIANT.0);
                inner.Anonymous.pvarVal = &raw mut cells[i];
            }
            out
        } else {
            cells[i].clone()
        }).collect();
        let done = self.send(Some(name), DISPATCH_METHOD, given, false)?;
        Ok((done, cells.iter().zip(args).enumerate().map(|(i, (c, a))| if by_ref.get(i) == Some(&true) { crate::engine::read(c) } else { a.clone() }).collect()))
    }

    pub fn of_script(&self) -> bool {
        self.name == OF_SCRIPT
    }

    /// A function that a script gives.
    pub fn apply(&self, args: &[Value]) -> Res<Value> {
        self.send(None, DISPATCH_METHOD, args.iter().rev().map(crate::engine::give).collect(), false)
    }

    fn call(&self, name: &str, flags: DISPATCH_FLAGS, args: &[Value], value: Option<&Value>) -> Res<Value> {
        // Arguments go in reverse order, with the assigned value first.
        self.send(Some(name), flags, value.into_iter().chain(args.iter().rev()).map(crate::engine::give).collect(), value.is_some())
    }

    /// Without a name it is the object itself: its value, or what it does as a function.
    fn send(&self, name: Option<&str>, flags: DISPATCH_FLAGS, mut variants: Vec<VARIANT>, puts: bool) -> Res<Value> {
        let mut put = DISPID_PROPERTYPUT;
        let params = DISPPARAMS {
            rgvarg: variants.as_mut_ptr(),
            cArgs: variants.len() as u32,
            rgdispidNamedArgs: if puts { &mut put } else { std::ptr::null_mut() },
            cNamedArgs: u32::from(puts),
        };
        let (wide, mut id, mut out, mut info) = (HSTRING::from(name.unwrap_or("")), 0, VARIANT::default(), EXCEPINFO::default());
        let done = unsafe {
            name.map_or(Ok(()), |_| self.disp.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(wide.as_ptr()), 1, 0, &mut id))
                .and_then(|_| self.disp.Invoke(id, &GUID::zeroed(), 0, flags, &params, Some(&mut out), Some(&mut info), None))
        };
        let name = name.unwrap_or("value");
        match done {
            Ok(()) => Ok(crate::engine::read_as(&out, &if self.name == OF_SCRIPT { OF_SCRIPT.into() } else { format!("{}.{name}", self.name) })),
            Err(e) => {
                let detail = unsafe { ManuallyDrop::take(&mut info.bstrDescription) }.to_string();
                fail(format!("{}.{name}: {}", self.name, if detail.is_empty() { e.message() } else { detail }))
            }
        }
    }

    pub fn get(&self, name: &str, args: &[Value]) -> Res<Value> {
        self.call(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, args, None)
    }

    pub fn put(&self, name: &str, args: &[Value], v: &Value) -> Res<()> {
        let object = matches!(v, Value::Obj(o) if o.as_any().is::<ComObject>());
        self.call(name, if object { DISPATCH_PROPERTYPUTREF } else { DISPATCH_PROPERTYPUT }, args, Some(v)).map(|_| ())
    }
}

/// What a collection of Windows has, one after another. Nothing when it is not an object of Windows.
pub fn each(o: &Rc<dyn Object>) -> Option<Res<Vec<Value>>> {
    let own = o.as_any().downcast_ref::<ComObject>()?;
    let nothing = || Flow::Error("Object not a collection".into());
    let read = || -> Res<Vec<Value>> {
        let (params, mut out) = (DISPPARAMS::default(), VARIANT::default());
        // SAFETY: what is asked for has no arguments, and what comes is let go of by its own types.
        unsafe {
            own.disp.Invoke(DISPID_NEWENUM, &GUID::zeroed(), 0, DISPATCH_METHOD | DISPATCH_PROPERTYGET, &params, Some(&mut out), None, None).map_err(|_| nothing())?;
            let unknown = IUnknown::try_from(&out).or_else(|_| IDispatch::try_from(&out).and_then(|d| d.cast())).map_err(|_| nothing())?;
            let all: IEnumVARIANT = unknown.cast().map_err(|_| nothing())?;
            let mut found = vec![];
            loop {
                let (mut one, mut n) = ([VARIANT::default()], 0);
                if all.Next(&mut one, &mut n).is_err() || n == 0 {
                    return Ok(found);
                }
                found.push(crate::engine::read_as(&one[0], &own.name));
            }
        }
    };
    Some(read())
}

/// When only this computer is to be reached, every connection string is checked before ADO sees it.
fn check(rt: &Runtime, name: &str, v: &Value) -> Res<()> {
    let connects = ["connectionstring", "activeconnection"].contains(&name.to_ascii_lowercase().as_str());
    if rt.config.settings.away.network && connects && v.is_text() { guard::check_connection(&v.text()).map_err(Flow::Error) } else { Ok(()) }
}

impl Object for ComObject {
    fn describe(&self) -> String {
        // What a script says of its own: `1,2` for a list.
        if self.name == OF_SCRIPT && let Ok(v) = self.send(None, DISPATCH_PROPERTYGET, vec![], false) && !matches!(v, Value::Obj(_)) {
            return v.text();
        }
        self.name.clone()
    }
    fn invoke(&self, rt: &Runtime, name: &str, args: &[Value]) -> Res<Value> {
        // Outside the program: what it was saving has to be there, and nothing may change while it works.
        crate::app::finish(rt);
        if rt.config.settings.away.network && name.eq_ignore_ascii_case("open") {
            for a in args.iter().filter(|a| a.is_text() && a.text().contains('=') && a.text().contains(';')) {
                guard::check_connection(&a.text()).map_err(Flow::Error)?;
            }
        }
        self.get(name, args)
    }
    fn assign(&self, rt: &Runtime, name: &str, args: &[Value], value: Value) -> Res<()> {
        check(rt, name, &value)?;
        self.put(name, args, &value)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// `ADO.CreateADOQuery` and `CreateADOCommand`: the Delphi-like wrappers of TestComplete over ADODB.
pub struct AdoDataset {
    connection: RefCell<String>,
    sql: RefCell<String>,
    params: Rc<RefCell<Vec<(String, Value)>>>,
    open: RefCell<Option<(Rc<ComObject>, Rc<ComObject>)>>,
}

impl AdoDataset {
    pub fn new() -> AdoDataset {
        AdoDataset { connection: Default::default(), sql: Default::default(), params: Default::default(), open: RefCell::new(None) }
    }

    fn connect(&self, rt: &Runtime) -> Res<ComObject> {
        if rt.config.settings.away.network {
            guard::check_connection(&self.connection.borrow()).map_err(Flow::Error)?;
        }
        let c = ComObject::create("ADODB.Connection")?;
        c.put("ConnectionString", &[], &Value::str(&*self.connection.borrow()))?;
        c.get("Open", &[])?;
        Ok(c)
    }

    /// ADO command with the parameters of the query, in the order in which they appear.
    fn command(&self, c: &Rc<ComObject>) -> Res<ComObject> {
        let command = ComObject::create("ADODB.Command")?;
        command.put("ActiveConnection", &[], &Value::Obj(c.clone()))?;
        let (sql, names) = positional(&self.sql.borrow());
        command.put("CommandText", &[], &Value::str(sql))?;
        command.put("CommandType", &[], &Value::Int(1))?;
        let Value::Obj(list) = command.get("Parameters", &[])? else { return fail("ADO without parameters") };
        for name in names {
            let given = self.params.borrow().iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)).map(|(_, v)| v.clone());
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
            list.as_any().downcast_ref::<ComObject>().unwrap().get("Append", &[p])?;
        }
        Ok(command)
    }

    fn records(&self) -> Res<Rc<ComObject>> {
        self.open.borrow().as_ref().map(|o| o.1.clone()).ok_or_else(|| Flow::Error("the query is not open".into()))
    }
}

impl Object for AdoDataset {
    fn describe(&self) -> String {
        "ADOQuery".into()
    }
    fn has(&self, name: &str) -> bool {
        ["open", "close", "eof", "bof", "next", "first", "isempty", "recordcount", "fieldbyname", "execsql", "execute", "sql"]
            .contains(&name.to_ascii_lowercase().as_str())
    }
    fn invoke(&self, rt: &Runtime, name: &str, args: &[Value]) -> Res<Value> {
        crate::app::finish(rt);
        match name.to_ascii_lowercase().as_str() {
            "open" => {
                let c = self.connect(rt)?;
                let rs = ComObject::create("ADODB.Recordset")?;
                // Client cursor, static, read only: allows RecordCount.
                rs.put("CursorLocation", &[], &Value::Int(3))?;
                let c = Rc::new(c);
                rs.put("CursorType", &[], &Value::Int(3))?;
                rs.get("Open", &[Value::obj(self.command(&c)?)])?;
                *self.open.borrow_mut() = Some((c, Rc::new(rs)));
                Ok(Value::Empty)
            }
            "close" => {
                if let Some((c, rs)) = self.open.borrow_mut().take() {
                    let _ = rs.get("Close", &[]);
                    let _ = c.get("Close", &[]);
                }
                Ok(Value::Empty)
            }
            "execsql" | "execute" => {
                let c = Rc::new(self.connect(rt)?);
                let done = self.command(&c)?.get("Execute", &[])?;
                // Without rows the recordset comes closed. Otherwise it keeps its connection.
                let rows = match &done {
                    Value::Obj(rs) => rs.as_any().downcast_ref::<ComObject>().unwrap().get("State", &[])?.to_int()? != 0,
                    _ => false,
                };
                if rows {
                    return Ok(done);
                }
                let _ = c.get("Close", &[]);
                Ok(Value::Empty)
            }
            "eof" => self.records()?.get("EOF", &[]),
            "bof" => self.records()?.get("BOF", &[]),
            "next" => self.records()?.get("MoveNext", &[]),
            "first" => self.records()?.get("MoveFirst", &[]),
            "recordcount" => self.records()?.get("RecordCount", &[]),
            "isempty" => {
                let n = self.records()?.get("RecordCount", &[])?.to_int()?;
                Ok(Value::Bool(n == 0))
            }
            "fieldbyname" => {
                let Value::Obj(fields) = self.records()?.get("Fields", &[])? else { return fail("the query has no fields") };
                let field = fields.as_any().downcast_ref::<ComObject>().unwrap().get("Item", args)?;
                Ok(Value::obj(Field(field)))
            }
            "parameters" => Ok(Value::obj(Parameters(self.params.clone()))),
            "sql" | "commandtext" => Ok(Value::str(&*self.sql.borrow())),
            "connectionstring" => Ok(Value::str(&*self.connection.borrow())),
            _ => fail(format!("ADOQuery has no '{name}'")),
        }
    }
    fn assign(&self, rt: &Runtime, name: &str, _args: &[Value], value: Value) -> Res<()> {
        check(rt, name, &value)?;
        match name.to_ascii_lowercase().as_str() {
            "connectionstring" => *self.connection.borrow_mut() = value.text(),
            "sql" | "commandtext" => *self.sql.borrow_mut() = value.text(),
            // Text commands are the only kind the suites use.
            "commandtype" if value.same(&Value::Int(1)) => {}
            _ => return fail(format!("ADOQuery: '{name}' cannot be assigned")),
        }
        Ok(())
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// All the rows of a table or of a query, with the names of their columns: what a variable with data goes through.
pub fn rows(rt: &Runtime, connection: &str, source: &str, table: bool) -> Res<(Vec<String>, Vec<Vec<Value>>)> {
    crate::app::finish(rt);
    let from = AdoDataset::new();
    *from.connection.borrow_mut() = connection.into();
    let why = |e: Flow| if let Flow::Error(m) = e { Flow::Error(format!("it is not possible to connect to the data: {m}")) } else { e };
    let c = Rc::new(from.connect(rt).map_err(why)?);
    let set = ComObject::create("ADODB.Recordset")?;
    // It only goes forward and does not change anything; 2 is the name of a table and 1 a text.
    set.get("Open", &[Value::str(source), Value::Obj(c.clone()), Value::Int(0), Value::Int(1), Value::Int(if table { 2 } else { 1 })]).map_err(why)?;
    let of = |v: Value| match v {
        Value::Obj(o) => Ok(o),
        _ => fail("the data have no columns"),
    };
    let own = |o: &Rc<dyn Object>, name: &str, a: &[Value]| o.as_any().downcast_ref::<ComObject>().unwrap().get(name, a);
    let fields = of(set.get("Fields", &[])?)?;
    let all = (0..own(&fields, "Count", &[])?.to_int()?).map(|i| of(own(&fields, "Item", &[Value::Int(i)])?)).collect::<Res<Vec<_>>>()?;
    let names = all.iter().map(|f| own(f, "Name", &[]).map(|n| n.text())).collect::<Res<Vec<_>>>()?;
    let mut out = Vec::new();
    while !set.get("EOF", &[])?.truthy()? {
        rt.over()?;
        out.push(all.iter().map(|f| own(f, "Value", &[])).collect::<Res<Vec<_>>>()?);
        set.get("MoveNext", &[])?;
    }
    let _ = set.get("Close", &[]);
    let _ = c.get("Close", &[]);
    Ok((names, out))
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

struct Parameters(Rc<RefCell<Vec<(String, Value)>>>);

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

struct Parameter(Rc<RefCell<Vec<(String, Value)>>>, String);

impl Object for Parameter {
    fn describe(&self) -> String {
        format!("parameter {}", self.1)
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _args: &[Value]) -> Res<Value> {
        if !name.eq_ignore_ascii_case("value") {
            return fail(format!("a parameter has no '{name}'"));
        }
        Ok(self.0.borrow().iter().find(|(n, _)| n.eq_ignore_ascii_case(&self.1)).map_or(Value::Empty, |(_, v)| v.clone()))
    }
    fn assign(&self, _rt: &Runtime, name: &str, _args: &[Value], value: Value) -> Res<()> {
        // The type is taken from the value.
        if name.eq_ignore_ascii_case("value") {
            let mut all = self.0.borrow_mut();
            all.retain(|(n, _)| !n.eq_ignore_ascii_case(&self.1));
            all.push((self.1.clone(), value));
        }
        Ok(())
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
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

struct Field(Value);

impl Object for Field {
    fn describe(&self) -> String {
        "campo".into()
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _args: &[Value]) -> Res<Value> {
        let Value::Obj(o) = &self.0 else { return fail("empty field") };
        let v = o.as_any().downcast_ref::<ComObject>().unwrap().get("Value", &[])?;
        Ok(match name.to_ascii_lowercase().as_str() {
            "value" => v,
            "asstring" => Value::str(v.text()),
            "asinteger" => Value::Int(if v.is_empty() { 0 } else { v.to_int()? }),
            "asfloat" => Value::Float(if v.is_empty() { 0.0 } else { v.to_float()? }),
            "asboolean" => Value::Bool(v.truthy()?),
            "isnull" => Value::Bool(v.is_empty()),
            _ => return fail(format!("a field has no '{name}'")),
        })
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
