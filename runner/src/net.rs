//! `dotNET`: the types of the libraries of .NET in the scripts. What reaches them is `net.dll`, made from `agent/net/Bridge.cs`, that is loaded in the runner with the .NET Framework of Windows the
//! first time that a script asks for it. Here is what is asked to it; each thing of .NET is a number. Those of Java are asked the same: see `classes.rs`.

use crate::agent::Val;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use windows::Win32::System::ClrHosting::{CLSID_CLRMetaHost, ICLRMetaHost, ICLRRuntimeHost, ICLRRuntimeInfo};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{HSTRING, Interface, s, w};

const RUNTIME_HOST: windows::core::GUID = windows::core::GUID::from_u128(0x90f1a06e_7712_4762_86b5_7a5eba6bdb02);

type Asked = unsafe extern "system" fn(i32, i32, *const u16, *const u16, *mut VARIANT, *mut VARIANT, *mut VARIANT) -> i32;

pub const OPEN: i32 = 0;
const FORGET: i32 = 1;
const TEXT: i32 = 2;
const MEMBERS: i32 = 3;
const GET: i32 = 4;
const PUT: i32 = 5;

thread_local! {
    static ASKED: Cell<Option<Asked>> = const { Cell::new(None) };
    /// The libraries that are open, those of the project that asked for them, and the number of all of it.
    static ROOT: RefCell<Option<(Vec<String>, i32)>> = const { RefCell::new(None) };
}

/// Loads .NET and the library that talks with it.
fn begin() -> Result<Asked, String> {
    if let Some(a) = ASKED.get() {
        return Ok(a);
    }
    let file = crate::parts::find("net.dll")?;
    let why = |e: windows::core::Error| format!(".NET cannot be loaded: {}", e.message());
    let mut asked: usize = 0;
    unsafe {
        // Not everybody needs it: it is loaded now, and not with the program.
        let library = LoadLibraryW(w!("mscoree.dll")).map_err(why)?;
        let create = GetProcAddress(library, s!("CLRCreateInstance")).ok_or(".NET is not installed")?;
        let create: unsafe extern "system" fn(*const windows::core::GUID, *const windows::core::GUID, *mut *mut std::ffi::c_void) -> windows::core::HRESULT = std::mem::transmute(create);
        let mut meta = std::ptr::null_mut();
        create(&CLSID_CLRMetaHost, &ICLRMetaHost::IID, &mut meta).ok().map_err(why)?;
        let info: ICLRRuntimeInfo = ICLRMetaHost::from_raw(meta).GetRuntime(w!("v4.0.30319")).map_err(why)?;
        let host: ICLRRuntimeHost = info.GetInterface(&RUNTIME_HOST).map_err(why)?;
        host.Start().map_err(why)?;
        let place = HSTRING::from((&raw mut asked as usize).to_string());
        host.ExecuteInDefaultAppDomain(&HSTRING::from(file.as_os_str()), w!("OpenGUITest.Bridge"), w!("Start"), &place).map_err(why)?;
        if asked == 0 {
            return Err(".NET did not answer".into());
        }
        let asked: Asked = std::mem::transmute(asked);
        ASKED.set(Some(asked));
        Ok(asked)
    }
}

/// With a program that is open.
pub type Link = Rc<RefCell<crate::clr::Link>>;

/// Where the things are: in the runner, for `dotNET`, in the program that is tested, or in the Java of `JavaClasses`.
#[derive(Clone)]
enum Where {
    Here,
    Program(Link),
    Java(Rc<RefCell<crate::classes::Link>>),
}

impl Where {
    fn is_program(&self) -> bool {
        matches!(self, Where::Program(_))
    }
}

thread_local! {
    /// The last thing that was asked to a program has called a method: it may have changed something.
    static ACTED: Cell<bool> = const { Cell::new(false) };
}

/// What is given to a program and what comes from it.
fn sent(v: &Value) -> Val {
    match v {
        Value::Empty | Value::Null => Val::Nil,
        Value::Bool(b) => Val::Bool(*b),
        Value::Int(i) => Val::Int(*i),
        Value::Float(f) => Val::Float(*f),
        Value::Date(d) => Val::Date(*d),
        Value::List(l) => Val::List(l.iter().map(sent).collect()),
        v => Val::Str(v.text()),
    }
}

/// The things of .NET or of Java that are given, by their number, and the rest as it is.
fn numbered(at: &Where, args: &[Value]) -> Res<(String, Vec<Value>)> {
    // Something of another place is only its text there.
    let same = |n: &Net| match (&n.at, at) { (Where::Here, Where::Here) => true, (Where::Program(a), Where::Program(b)) => Rc::ptr_eq(a, b), (Where::Java(a), Where::Java(b)) => Rc::ptr_eq(a, b), _ => false };
    let number = |v: &Value| if let Value::Obj(o) = v { o.as_any().downcast_ref::<Net>().filter(|n| same(n)).map_or(0, |n| n.n) } else { 0 };
    let marks: String = args.iter().map(|a| number(a).to_string()).collect::<Vec<_>>().join(",");
    // Something of ours is not a text of Java.
    let ours = |a: &Value| matches!(a, Value::Obj(o) if !o.is_absent()) && number(a) == 0 || matches!(a, Value::List(l) if l.iter().any(|v| matches!(v, Value::Obj(_))));
    if matches!(at, Where::Java(_)) && args.iter().any(ours) {
        return fail("Parameter type mismatch");
    }
    Ok((marks, args.iter().map(|a| if number(a) != 0 { Value::Empty } else { a.clone() }).collect()))
}

/// What a program is asked: `ask` waits for its end, and `begin` does not.
fn request(at: &Where, order: &str, what: i32, of: i32, name: &str, args: &[Value]) -> Res<Vec<Val>> {
    let (marks, plain) = numbered(at, args)?;
    Ok(vec![Val::Str(order.into()), Val::Int(what.into()), Val::Int(of.into()), Val::Str(name.into()), Val::Str(marks), Val::List(plain.iter().map(sent).collect())])
}

/// What it says, and what goes out by the parameters.
fn ask(rt: Option<&Runtime>, at: &Where, what: i32, of: i32, name: &str, args: &[Value]) -> Res<(Value, Vec<(usize, Value)>)> {
    let (how, result, back) = match at {
        Where::Here => {
            let (marks, plain) = numbered(at, args)?;
            here(what, of, name, &marks, &plain)?
        }
        Where::Java(link) => {
            let (marks, plain) = numbered(at, args)?;
            let request = Val::List(vec![Val::Int(what.into()), Val::Int(of.into()), Val::Str(name.into()), Val::Str(marks), Val::List(plain.iter().map(sent).collect())]);
            let said = link.borrow_mut().ask(rt, &request)?;
            let part = |i: usize| said.list().get(i).cloned().map_or(Value::Empty, crate::app::to_value);
            (part(0).to_int()? as i32, part(1), Value::Empty)
        }
        Where::Program(link) => {
            let request = request(at, "ask", what, of, name, args)?;
            let said = link.borrow_mut().ask(request).map_err(crate::app::trouble)?;
            ACTED.set(said.list().get(3) == Some(&Val::Bool(true)));
            parts(&said)
        }
    };
    read(at, how, result, back)
}

/// How something ended in a program, its value and what goes out.
fn parts(said: &Val) -> (i32, Value, Value) {
    let part = |i: usize| said.list().get(i).cloned().map_or(Value::Empty, crate::app::to_value);
    (said.list().first().map_or(0, Val::int) as i32, part(1), part(2))
}

/// What the answer to `begin` says, once it has ended.
pub fn ended(at: &Link, said: &Val) -> Result<Value, String> {
    let (how, result, back) = parts(said);
    match read(&Where::Program(at.clone()), how, result, back) {
        // A text and a date are objects there, with their value.
        Ok((Value::Obj(o), _)) => Ok(o.as_any().downcast_ref::<Net>().and_then(|n| ask(None, &n.at, GET, n.n, "OleValue", &[]).ok()).map_or(Value::Empty, |v| v.0)),
        Ok((v, _)) => Ok(v),
        Err(Flow::Error(why)) => Err(why),
        Err(e) => Err(format!("{e:?}")),
    }
}

fn read(at: &Where, how: i32, result: Value, back: Value) -> Res<(Value, Vec<(usize, Value)>)> {
    let value = |how: i32, v: Value| match how {
        1 => Value::obj(Net { at: at.clone(), n: v.to_int().unwrap_or(0) as i32 }),
        2 => Value::obj(Net { at: Where::Here, n: 0 }),
        _ => v,
    };
    Err(Flow::Error(match how {
        0..=2 => {
            let back = if let Value::List(all) = back { all.iter().filter_map(|b| match b {
                Value::List(b) if b.len() == 3 => Some((usize::try_from(b[0].to_int().ok()?).ok()?, value(b[1].to_int().ok()? as i32, b[2].clone()))),
                _ => None,
            }).collect() } else { vec![] };
            return Ok((value(how, result), back));
        }
        10 => format!("Undeclared identifier: {}", result.text()),
        11 => "Wrong number of parameters or invalid property assignment".into(),
        12 => "Parameter type mismatch".into(),
        13 => windows::core::Error::from(windows::Win32::Foundation::DISP_E_TYPEMISMATCH).message(),
        15 => "The property or method does not exist or it is used incorrectly.\n(You are trying to read a write-only property or to write to a read-only property)".into(),
        _ => result.text(),
    }))
}

/// The same, in the .NET that is loaded in the runner: how it ended, its value and what goes out.
fn here(what: i32, of: i32, name: &str, marks: &str, plain: &[Value]) -> Res<(i32, Value, Value)> {
    let asked = begin().map_err(Flow::Error)?;
    let ended = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (name, marks) = (ended(name), ended(marks));
    let (mut given, mut result, mut back) = (crate::com::of_list(plain), VARIANT::default(), VARIANT::default());
    let how = unsafe { asked(what, of, name.as_ptr(), marks.as_ptr(), &mut given, &mut result, &mut back) };
    let read = |v: &VARIANT| crate::com::from_variant(v, crate::com::OF_SCRIPT);
    Ok((how, read(&result), read(&back)))
}

/// `dotNET.Something`, with the libraries that the project has chosen in `CLR Bridge`.
pub fn call(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
    let known = ROOT.with_borrow(|r| r.as_ref().filter(|r| r.0 == rt.project.libraries).map(|r| r.1));
    let root = match known {
        Some(r) => r,
        None => {
            let place = |l: &String| {
                let near: PathBuf = rt.project.dir.join(l);
                Value::str(if near.is_file() { near.to_string_lossy().into_owned() } else { l.clone() })
            };
            let (Value::List(all), _) = ask(Some(rt), &Where::Here, OPEN, 0, "", &rt.project.libraries.iter().map(place).collect::<Vec<_>>())? else { return fail(".NET did not answer") };
            if let Some(Value::List(wrong)) = all.get(1) {
                for w in wrong.iter() {
                    rt.log.add(crate::report::Level::Warning, format!("a library of CLR Bridge cannot be read: {}", w.text()), "");
                }
            }
            let root = all.first().map_or(Ok(0), Value::to_int)? as i32;
            ROOT.set(Some((rt.project.libraries.clone(), root)));
            root
        }
    };
    if !a.is_empty() {
        return fail("Wrong number of parameters or invalid property assignment");
    }
    ask(Some(rt), &Where::Here, GET, root, name, a).map(|r| r.0)
}

/// `JavaClasses.some_package`, once its Java is open.
pub fn of_java(rt: &Runtime, link: Rc<RefCell<crate::classes::Link>>, root: i32, name: &str, a: &[Value]) -> Res<Value> {
    ask(Some(rt), &Where::Java(link), GET, root, name, a).map(|r| r.0)
}

/// What a thing of .NET has: whether it is a method, a property or a field, by its letter, how it is called and its parameters.
pub fn members(rt: &Runtime, of: &Rc<dyn Object>) -> Option<Res<Vec<(char, String, Vec<String>)>>> {
    let (at, of) = match of.as_any().downcast_ref::<Net>() {
        Some(n) => (n.at.clone(), n.n),
        None if crate::host::is_global(&**of) && of.describe().eq_ignore_ascii_case("dotNET") => {
            // It is opened by asking for something that there always is.
            if let Err(e) = call(rt, "System", &[]) {
                return Some(Err(e));
            }
            (Where::Here, ROOT.with_borrow(|r| r.as_ref().map_or(0, |r| r.1)))
        }
        None if crate::host::is_global(&**of) && of.describe().eq_ignore_ascii_case("JavaClasses") => match crate::classes::root(rt) {
            Ok((link, root)) => (Where::Java(link), root),
            Err(e) => return Some(Err(e)),
        },
        None => return None,
    };
    Some(ask(Some(rt), &at, MEMBERS, of, "", &[]).map(|(all, _)| {
        let Value::List(all) = all else { return vec![] };
        all.iter().map(|m| {
            let m = m.text();
            let mut parts = m[1..].split(',').filter(|p| !p.is_empty()).map(String::from);
            (m.chars().next().unwrap_or('P'), parts.next().unwrap_or_default(), parts.collect())
        }).collect()
    }))
}

/// Something of .NET or of Java, by its number: a namespace, a type or an object. 0 is nothing.
struct Net {
    at: Where,
    n: i32,
}

/// A control of the program that is tested, as .NET has it: by its window or, in WPF, also by what the accessibility calls it.
pub fn control(link: &Rc<RefCell<crate::clr::Link>>, window: isize, id: &[i32], kind: &str) -> Res<Option<Rc<dyn Object>>> {
    let id = Val::List(id.iter().map(|i| Val::Int(i64::from(*i))).collect());
    let found = link.borrow_mut().ask(vec![Val::Str("find".into()), Val::Int(window as i64), id, Val::Str(kind.into())]).map_err(crate::app::trouble)?;
    Ok(Some(found.int() as i32).filter(|n| *n != 0).map(|n| Rc::new(Net { at: Where::Program(link.clone()), n }) as Rc<dyn Object>))
}

impl Drop for Net {
    fn drop(&mut self) {
        if self.n != 0 {
            let _ = ask(None, &self.at, FORGET, self.n, "", &[]);
        }
    }
}

impl Net {
    /// Begins it in its program, when nobody waits for it.
    fn begin(&self, rt: &Runtime, what: i32, name: &str, args: &[Value]) -> Res<bool> {
        let Where::Program(link) = &self.at else { return Ok(false) };
        if !crate::apart::wanted(rt, name) {
            return Ok(false);
        }
        let request = request(&self.at, "begin", what, self.n, name, args)?;
        let number = link.borrow_mut().ask(request).map_err(crate::app::trouble)?;
        crate::apart::begun(rt, crate::apart::Inside::Net(link.clone()), &number);
        Ok(true)
    }
}

impl Object for Net {
    /// A text is its text.
    fn describe(&self) -> String {
        if self.n == 0 { String::new() } else { ask(None, &self.at, TEXT, self.n, "", &[]).map(|r| r.0.text()).unwrap_or_default() }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn is_absent(&self) -> bool {
        self.n == 0
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        if self.n == 0 {
            return fail(format!("Undeclared identifier: {name}"));
        }
        if self.at.is_program() {
            crate::app::finish(rt);
        }
        if self.begin(rt, GET, name, a)? {
            return Ok(Value::Empty);
        }
        let (value, back) = ask(Some(rt), &self.at, GET, self.n, name, a)?;
        if self.at.is_program() && ACTED.get() {
            rt.unsettled.set(true);
        }
        rt.given_back.replace(back);
        Ok(value)
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        if self.at.is_program() {
            crate::app::finish(rt);
            rt.unsettled.set(true);
        }
        let args = [a, &[value]].concat();
        if self.begin(rt, PUT, name, &args)? {
            return Ok(());
        }
        ask(Some(rt), &self.at, PUT, self.n, name, &args).map(drop)
    }
}
