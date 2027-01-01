//! COM automation objects (ADO), called by name like scripts do.

use crate::guard;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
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
                Some(disp) => {
                    let o = ComObject { disp, name: name.into() };
                    if let Some(d) = o.date() { Value::Date(d) } else { Value::obj(o) }
                }
                None => Value::Empty,
            },
            t if t.0 & VT_ARRAY.0 != 0 && t.0 & VT_BYREF.0 == 0 => list(v).unwrap_or_else(|| Value::obj(Table(v.clone()))),
            // The big ones do not fit in the others.
            VT_I8 => Value::Int(a.Anonymous.llVal),
            VT_UI4 => Value::Int(a.Anonymous.ulVal.into()),
            VT_UI8 => i64::try_from(a.Anonymous.ullVal).map_or(Value::Float(a.Anonymous.ullVal as f64), Value::Int),
            VT_I1 | VT_I2 | VT_I4 | VT_INT | VT_UI1 | VT_UI2 => convert(v, VT_I4).map(|x| Value::Int((*x.Anonymous.Anonymous).Anonymous.lVal.into())).unwrap_or(Value::Empty),
            _ => match convert(v, VT_R8) {
                Some(x) => Value::Float((*x.Anonymous.Anonymous).Anonymous.dblVal),
                None => convert(v, VT_BSTR).map(|x| Value::str((*(*x.Anonymous.Anonymous).Anonymous.bstrVal).to_string())).unwrap_or(Value::Empty),
            },
        }
    }
}

/// A number as an amount of money.
pub fn amount(n: f64) -> Option<VARIANT> {
    convert(&VARIANT::from(n), VT_CY)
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

impl Table {
    /// An empty one, with the first and the last place of each side.
    pub fn new(sides: &[(i64, i64)]) -> Res<Table> {
        let wrong = || Flow::Error("Variant or safe array index out of bounds".into());
        let bounds = sides.iter().map(|(from, to)| {
            let (first, count) = (i32::try_from(*from).ok()?, u32::try_from(to - from + 1).ok().filter(|n| *n > 0)?);
            Some(SAFEARRAYBOUND { cElements: count, lLbound: first })
        }).collect::<Option<Vec<_>>>().filter(|b| b.iter().try_fold(1u64, |n, b| n.checked_mul(b.cElements.into())).is_some_and(|n| n <= 10_000_000)).ok_or_else(wrong)?;
        unsafe {
            let array = SafeArrayCreate(VT_VARIANT, bounds.len() as u32, bounds.as_ptr());
            if array.is_null() {
                return Err(wrong());
            }
            let mut out = VARIANT::default();
            let inner = &mut *out.Anonymous.Anonymous;
            inner.vt = VARENUM(VT_ARRAY.0 | VT_VARIANT.0);
            inner.Anonymous.parray = array;
            Ok(Table(out))
        }
    }

    /// The first and the last place of a side, that begin at 1.
    pub fn side(&self, which: i64) -> Res<(i64, i64)> {
        unsafe {
            let all = (*self.0.Anonymous.Anonymous).Anonymous.parray;
            let n = u32::try_from(which).ok().filter(|n| (1..=SafeArrayGetDim(all)).contains(n)).ok_or_else(|| Flow::Error("Variant or safe array index out of bounds".into()))?;
            let read = || Ok::<_, windows::core::Error>((SafeArrayGetLBound(all, n)?.into(), SafeArrayGetUBound(all, n)?.into()));
            read().map_err(|e| Flow::Error(e.message()))
        }
    }

    /// Another one with that value: whoever had the same one keeps its own, as with a list.
    pub fn with(&self, args: &[Value], v: &Value) -> Res<Table> {
        let out = Table(self.0.clone());
        out.put(args, v)?;
        Ok(out)
    }

    /// Writes a value in it: for a table that nobody else has. A copy for each one would take minutes to fill a big one.
    pub fn put(&self, args: &[Value], v: &Value) -> Res<()> {
        let at = args.iter().map(|a| a.to_int().map(|i| i as i32)).collect::<Res<Vec<_>>>()?;
        unsafe {
            let all = (*self.0.Anonymous.Anonymous).Anonymous.parray;
            if SafeArrayGetDim(all) as usize != at.len() || !SafeArrayGetVartype(all).is_ok_and(|k| k == VT_VARIANT) {
                return fail("a value of a table is given with its place in each of its dimensions");
            }
            let given = crate::engine::give(v);
            SafeArrayPutElement(all, at.as_ptr(), (&raw const given).cast()).map_err(|_| Flow::Error("Variant or safe array index out of bounds".into()))
        }
    }
}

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

    /// A date that JavaScript has as an object (`$date` in `chakra.rs`).
    fn date(&self) -> Option<f64> {
        let inside = self.of_script().then(|| self.call("$COMDateTime", DISPATCH_PROPERTYGET, &[], None).ok()).flatten()?;
        if let Value::Date(d) = inside { Some(d) } else { None }
    }

    /// What a list of JavaScript or of JScript has, that comes as an object of its engine.
    pub fn items(&self) -> Option<Vec<Value>> {
        let get = |name: &str| self.call(name, DISPATCH_PROPERTYGET, &[], None).ok();
        let long = self.of_script().then(|| get("length")).flatten()?.to_int().ok()?;
        (0..long).map(|i| get(&i.to_string())).collect()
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
pub fn check(rt: &Runtime, name: &str, v: &Value) -> Res<()> {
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

/// What a test says that there is in a database, without any.
#[cfg(test)]
pub mod pretended {
    use crate::value::Value;
    use std::cell::RefCell;

    type Rows = Result<(Vec<String>, Vec<Vec<Value>>), String>;

    thread_local!(static ALL: RefCell<Vec<(String, Rows)>> = const { RefCell::new(Vec::new()) });

    /// From now on, those of a source are these.
    pub fn put(source: &str, rows: Rows) {
        ALL.with_borrow_mut(|a| {
            a.retain(|x| x.0 != source);
            a.push((source.into(), rows));
        });
    }

    pub(super) fn rows(source: &str) -> Option<Rows> {
        ALL.with_borrow(|a| a.iter().find(|x| x.0 == source).map(|x| x.1.clone()))
    }
}

/// All the rows of a table or of a query, with the names of their columns: what a variable with data goes through.
pub fn rows(rt: &Runtime, connection: &str, source: &str, table: bool) -> Res<(Vec<String>, Vec<Vec<Value>>)> {
    first_rows(rt, connection, source, table, usize::MAX)
}

/// Only so many of them.
pub fn first_rows(rt: &Runtime, connection: &str, source: &str, table: bool, most: usize) -> Res<(Vec<String>, Vec<Vec<Value>>)> {
    #[cfg(test)]
    if let Some(rows) = pretended::rows(source) {
        return rows.map_err(|e| Flow::Error(format!("it is not possible to connect to the data: {e}")));
    }
    crate::app::finish(rt);
    let why = |e: Flow| if let Flow::Error(m) = e { Flow::Error(format!("it is not possible to connect to the data: {m}")) } else { e };
    let c = Rc::new(crate::dataset::connect(rt, connection).map_err(why)?);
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
    while out.len() < most && !set.get("EOF", &[])?.truthy()? {
        rt.over()?;
        out.push(all.iter().map(|f| own(f, "Value", &[])).collect::<Res<Vec<_>>>()?);
        set.get("MoveNext", &[])?;
    }
    let _ = set.get("Close", &[]);
    let _ = c.get("Close", &[]);
    Ok((names, out))
}
