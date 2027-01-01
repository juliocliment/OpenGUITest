//! The scripts of JavaScript, with the engine that Windows has for the programs that want one: Chakra. It has what JavaScript had in 2017, as the one of
//! TestComplete. All the units of a project are in the same engine, so what one gives to another is as if it were of its own.

use crate::com::ComObject;
use crate::engine::{Bridge, CONSTANTS, FUNCTIONS, Inside, OtherUnit, What, give, objects, read, stopped};
use crate::host;
use crate::limit::{Running, Target};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::syntax::Routine;
use crate::value::{Flow, Res, Value};
use openguitest_formats::languages::Language;
use openguitest_formats::stops;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows::Win32::Foundation::DISP_E_EXCEPTION;
use windows::Win32::System::Com::IDispatch;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{HSTRING, PCSTR, w};

/// Something of the engine: a value, a context or the name of a property.
type Ref = *mut c_void;
type Native = unsafe extern "system" fn(callee: Ref, constructs: bool, args: *const Ref, count: u16, state: Ref) -> Ref;
type Later = unsafe extern "system" fn(task: Ref, state: Ref);

/// Its functions are looked for when they are needed: a Windows without them runs everything else.
macro_rules! api {
    ($($name:ident($($arg:ty),*);)*) => {
        #[allow(non_snake_case)]
        struct Api { $($name: unsafe extern "system" fn($($arg),*) -> u32,)* }

        impl Api {
            fn load() -> Option<Api> {
                unsafe {
                    let dll = LoadLibraryExW(w!("chakra.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                    // They are declared as in `jsrt.h`.
                    Some(Api { $($name: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn($($arg),*) -> u32>(GetProcAddress(dll, PCSTR(concat!(stringify!($name), "\0").as_ptr()))?),)* })
                }
            }
        }
    };
}

api! {
    JsCreateRuntime(i32, *const c_void, *mut Ref);
    JsCreateContext(Ref, *mut Ref);
    JsGetCurrentContext(*mut Ref);
    JsSetCurrentContext(Ref);
    JsAddRef(Ref, *mut u32);
    JsRelease(Ref, *mut u32);
    JsRunScript(*const u16, usize, *const u16, *mut Ref);
    JsParseScript(*const u16, usize, *const u16, *mut Ref);
    JsDisableRuntimeExecution(Ref);
    JsEnableRuntimeExecution(Ref);
    JsCallFunction(Ref, *const Ref, u16, *mut Ref);
    JsCreateFunction(Native, *const c_void, *mut Ref);
    JsGetGlobalObject(*mut Ref);
    JsGetPropertyIdFromName(*const u16, *mut Ref);
    JsGetProperty(Ref, Ref, *mut Ref);
    JsSetProperty(Ref, Ref, Ref, bool);
    JsGetUndefinedValue(*mut Ref);
    JsConvertValueToString(Ref, *mut Ref);
    JsStringToPointer(Ref, *mut *const u16, *mut usize);
    JsPointerToString(*const u16, usize, *mut Ref);
    JsVariantToValue(*const VARIANT, *mut Ref);
    JsValueToVariant(Ref, *mut VARIANT);
    JsGetAndClearException(*mut Ref);
    JsSetException(Ref);
    JsCreateError(Ref, *mut Ref);
    JsSetPromiseContinuationCallback(Later, *const c_void);
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(Api::load).as_ref()
}

/// An exception is waiting to be asked for, or something else is wrong.
type Js<T> = Result<T, u32>;

/// Of `JsErrorCode`: whatever the script itself does wrong.
const SCRIPT_ERRORS: std::ops::RangeInclusive<u32> = 0x30001..=0x30002;

thread_local! {
    /// What a promise leaves for when the script ends.
    static LATER: RefCell<Vec<Ref>> = const { RefCell::new(Vec::new()) };
}

/// `$scope`: the names of another unit. `$names`: what a unit sees without being its own, the other units and their names. `$list`: a list that comes from Windows. `$date`: a date of Windows, that
/// in the engine would be a false in a condition. As in TestComplete it is an object without methods, a text when it is added to something and its milliseconds in the rest.
/// `$wait`: what a routine ends with, that with `async` is only known when the promises have run.
const BEFORE: &str = "\
Error.stackTraceLimit = 100;
function $stack() { try { throw new Error(); } catch (e) { return e.stack; } }
function $scope(all, find) {
  return new Proxy({}, {
    get: (_, n) => all.includes(n) ? find()(n) : undefined,
    has: (_, n) => all.includes(n),
    set: (_, n, v) => { find()(n, v, true); return true; }
  });
}
function $names(units, own) {
  let all = Object.create(null);
  for (let n in own) Object.defineProperty(all, n, { get: () => own[n][n], set: v => { own[n][n] = v; }, configurable: true });
  for (let n in units) Object.defineProperty(all, n, { value: units[n], writable: true });
  return all;
}
function $list(...all) {
  return Object.defineProperty(all, 'toArray', { value: () => Array.from(all) });
}
function $date(v) {
  return Object.create(null, {
    [Symbol.toStringTag]: { value: 'COMDateTime' },
    [Symbol.toPrimitive]: { value: kind => kind === 'number' ? Number(v) : String(v) },
    $COMDateTime: { value: v }
  });
}
function VBArray(all) { this.toArray = () => Array.from(all); }
function getActiveXObject(name) { return $ours.$com(name); }
function strictEqual(a, b) { return a === b || typeof a === 'object' && typeof b === 'object' && a !== null && b !== null && $ours.$same(a, b); }
function equal(a, b) { return a == b || strictEqual(a, b); }
function $wait(v) {
  if (!(v instanceof Promise)) return () => v;
  let end = () => v, wait = () => end();
  v.then(x => end = () => x, e => { end = () => { throw e; }; wait.late = true; });
  return wait;
}
";

pub struct Chakra {
    api: &'static Api,
    runtime: Ref,
    context: Ref,
    /// How many calls from out of the scripts are in progress.
    calls: Cell<u32>,
    /// How many codes it has had.
    codes: Cell<usize>,
    /// What the units have, by their names in lower case: how to reach their names, and what they export.
    units: RefCell<HashMap<String, (Ref, Ref)>>,
}

/// The context that there was comes back at the end: a script can call one of another project.
struct Current(&'static Api, Ref);

impl Drop for Current {
    fn drop(&mut self) {
        unsafe { (self.0.JsSetCurrentContext)(self.1) };
    }
}

/// Runs a routine of a unit of JavaScript.
pub fn call(rt: &Runtime, routine: &Routine, args: &[Value]) -> Res<Value> {
    inside(rt, |js| {
        let (scope, _) = js.unit(rt, &routine.unit)?;
        let f = js.call(scope, &[js.text(&routine.name)?])?;
        let args = args.iter().map(|a| js.value(a)).collect::<Js<Vec<_>>>()?;
        js.call(f, &args)
    })
}

/// What some code of a keyword test gives. It sees all the units of the project by their names.
pub fn eval(rt: &Runtime, text: &str) -> Res<Value> {
    inside(rt, |js| {
        let units: Vec<&String> = rt.project.unit_keys.values().collect();
        let names: String = units.iter().map(|n| format!(", {n}")).collect();
        let f = js.run(&format!("(function ($c{names}) {{ return eval($c); }})"), "")?;
        let mut args = vec![js.text(text)?];
        for n in units {
            args.push(js.seen(rt, n)?);
        }
        js.call(f, &args)
    })
}

/// The functions of a unit that answer steps, after those of the units before it.
pub fn answers(rt: &Runtime, unit: &str) -> Res<Value> {
    inside(rt, |js| {
        js.unit(rt, unit)?;
        js.call(js.run("$said", "")?, &[])
    })
}

pub fn answer(rt: &Runtime, number: usize, args: &[Value]) -> Res<Value> {
    inside(rt, |js| {
        let mut all = vec![js.value(&Value::Int(number as i64))?];
        for a in args {
            all.push(js.value(a)?);
        }
        js.call(js.run("$answer", "")?, &all)
    })
}

/// A variable of a unit, or another value for it.
pub fn variable(rt: &Runtime, unit: &str, name: &str, value: Option<&Value>) -> Res<Value> {
    inside(rt, |js| {
        let (scope, _) = js.unit(rt, unit)?;
        let mut args = vec![js.text(name)?];
        if let Some(v) = value {
            args.extend([js.value(v)?, js.run("true", "")?]);
        }
        js.call(scope, &args)
    })
}

/// What a script has that this engine does not understand, with its line. Nothing of it runs.
pub fn syntax(text: &str) -> Option<(u32, String)> {
    thread_local! {
        static APART: Option<Chakra> = api().and_then(|api| Chakra::empty(api).ok());
    }
    APART.with(|js| {
        let js = js.as_ref()?;
        let _current = js.enter();
        let (code, name) = (HSTRING::from(format!("(function (module, exports) {{{text}\n}})")), HSTRING::new());
        let mut out = null_mut();
        let done = unsafe { (js.api.JsParseScript)(code.as_ptr(), js.codes.replace(js.codes.get() + 1), name.as_ptr(), &mut out) };
        if done == 0 {
            return None;
        }
        let thrown = got(null_mut(), |o| unsafe { (js.api.JsGetAndClearException)(o) }).ok()?;
        let part = |name: &str| js.get(thrown, name).and_then(|v| js.said(v)).ok();
        Some((part("line")?.parse::<u32>().ok()? + 1, part("message")?))
    })
}

/// `at name (Unit:3:5)`, a line of the stack of an error: the unit and its line.
pub fn place_of(line: &str) -> Option<(String, u32)> {
    let mut parts = line.trim_end_matches(')').rsplitn(3, ':');
    let line = parts.nth(1)?.parse::<u32>().ok()?;
    Some((parts.next()?.rsplit(['(', ' ']).next()?.to_string(), line))
}

/// The functions in progress, from the last one: their unit, their line and their name, or nothing when they have none.
pub fn stack(rt: &Runtime) -> Vec<(String, u32, String)> {
    let Some(js) = rt.chakra.get().filter(|js| js.calls.get() > 0) else { return vec![] };
    let _current = js.enter();
    let said = js.run("$stack", "").and_then(|f| js.call(f, &[])).and_then(|v| js.said(v)).unwrap_or_default();
    said.lines().filter_map(|l| {
        let (unit, line) = place_of(l)?;
        rt.project.units.contains_key(&unit.to_lowercase()).then_some(())?;
        // `at Box.prototype.Do (…)`, `at Anonymous function (…)`
        let name = l.trim().strip_prefix("at ").and_then(|l| l.split_once(" (")).map_or("", |l| l.0);
        Some((unit, line, if name.contains(' ') { String::new() } else { name.rsplit('.').next().unwrap_or("").into() }))
    }).collect()
}

fn inside(rt: &Runtime, run: impl FnOnce(&Chakra) -> Js<Ref>) -> Res<Value> {
    let _inside = Inside::new(rt, true);
    if rt.chakra.get().is_none() {
        let made = Chakra::new().map_err(|e| Flow::Error(format!("Windows cannot run the scripts of JavaScript: {e}")))?;
        let _ = rt.chakra.set(made);
    }
    let js = rt.chakra.get().unwrap();
    let _current = js.enter();
    js.calls.set(js.calls.get() + 1);
    let running = Running::new(rt, Target::Chakra(js.runtime as usize, js.api.JsDisableRuntimeExecution));
    let mut late = false;
    let done = run(js).and_then(|v| {
        let end = js.call(js.run("$wait", "")?, &[v])?;
        js.finish()?;
        late = js.get(end, "late").and_then(|l| js.said(l)).is_ok_and(|l| l == "true");
        js.ours(js.call(end, &[])?)
    });
    let cut = matches!(done, Err(CUT | DISABLED));
    let done = done.map_err(|e| js.error(rt, e));
    drop(running);
    js.calls.set(js.calls.get() - 1);
    if js.calls.get() == 0 {
        unsafe { (js.api.JsEnableRuntimeExecution)(js.runtime) };
    }
    if let Some(stop) = stopped() {
        return Err(stop);
    }
    if cut {
        rt.over()?;
    }
    match done {
        // For TestComplete nothing has happened, and the test goes on.
        Err(Flow::Error(m)) if late => {
            rt.log.add(Level::Warning, format!("{m}: an async routine has failed, and nobody looks at it. TestComplete does not even say it"), "");
            Ok(Value::Empty)
        }
        done => done,
    }
}

/// Of `JsErrorCode`: it was cut while it was running, or it is not allowed to run.
const CUT: u32 = 0x30003;
const DISABLED: u32 = 0x10009;

fn check(code: u32) -> Js<()> {
    if code == 0 { Ok(()) } else { Err(code) }
}

/// An answer that the function writes.
fn got<T: Copy>(empty: T, ask: impl FnOnce(*mut T) -> u32) -> Js<T> {
    let mut out = empty;
    check(ask(&mut out)).map(|_| out)
}

impl Chakra {
    fn new() -> Result<Chakra, String> {
        let api = api().ok_or("this one does not have the engine (chakra.dll)")?;
        let made = || -> Js<Chakra> {
            unsafe {
                let js = Chakra::empty(api)?;
                let _current = js.enter();
                check((api.JsSetPromiseContinuationCallback)(later, api as *const Api as *const c_void))?;
                js.run(&(BEFORE.to_string() + crate::engine::ANSWERING), "")?;
                let global = got(null_mut(), |o| (api.JsGetGlobalObject)(o))?;
                for name in objects() {
                    if let Some(v) = host::global(&name.to_lowercase()) {
                        js.put(global, name, js.value(&v)?)?;
                    }
                }
                for name in CONSTANTS {
                    js.put(global, name, js.value(&host::constant(&name.to_lowercase()).unwrap_or(Value::Empty))?)?;
                }
                // Ours are not functions of the language: they are called through one that is.
                let ours = IDispatch::from(Bridge { what: What::Globals { unit: String::new(), exact: true } });
                js.put(global, "$ours", got(null_mut(), |o| (api.JsVariantToValue)(&VARIANT::from(ours), o))?)?;
                js.run(&FUNCTIONS.iter().map(|f| format!("function {f}(...a) {{ return $ours.{f}(...a); }}")).collect::<String>(), "")?;
                let find = got(null_mut(), |o| (api.JsCreateFunction)(require, null(), o))?;
                js.put(find, "$scope", got(null_mut(), |o| (api.JsCreateFunction)(require, api as *const Api as *const c_void, o))?)?;
                js.put(global, "require", find)?;
                Ok(js)
            }
        };
        made().map_err(|e| format!("error {e:X}"))
    }

    /// Without anything of ours. It is never taken away: a variable of the suite may still have an object of it.
    fn empty(api: &'static Api) -> Js<Chakra> {
        unsafe {
            // 2 is that what runs can be cut.
            let runtime = got(null_mut(), |o| (api.JsCreateRuntime)(2, null(), o))?;
            let context = got(null_mut(), |o| (api.JsCreateContext)(runtime, o))?;
            check((api.JsAddRef)(context, null_mut()))?;
            Ok(Chakra { api, runtime, context, calls: Cell::new(0), codes: Cell::new(1), units: Default::default() })
        }
    }

    fn enter(&self) -> Current {
        unsafe {
            let before = got(null_mut(), |o| (self.api.JsGetCurrentContext)(o)).unwrap_or(null_mut());
            (self.api.JsSetCurrentContext)(self.context);
            Current(self.api, before)
        }
    }

    fn run(&self, code: &str, name: &str) -> Js<Ref> {
        let (code, name) = (HSTRING::from(code), HSTRING::from(name));
        // The engine keeps the name of the first code with each number.
        let number = self.codes.replace(self.codes.get() + 1);
        got(null_mut(), |o| unsafe { (self.api.JsRunScript)(code.as_ptr(), number, name.as_ptr(), o) })
    }

    fn text(&self, text: &str) -> Js<Ref> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        got(null_mut(), |o| unsafe { (self.api.JsPointerToString)(wide.as_ptr(), wide.len(), o) })
    }

    fn undefined(&self) -> Ref {
        got(null_mut(), |o| unsafe { (self.api.JsGetUndefinedValue)(o) }).unwrap_or(null_mut())
    }

    fn value(&self, v: &Value) -> Js<Ref> {
        if let Value::List(all) = v {
            // The engine does not know what to do with those of Windows.
            let all = all.iter().map(|v| self.value(v)).collect::<Js<Vec<_>>>()?;
            return self.call(self.run("$list", "")?, &all);
        }
        let given = match v {
            // Through ours, for `$get` and `$set`.
            Value::Obj(o) if o.as_any().downcast_ref::<ComObject>().is_some_and(|c| !c.of_script()) => VARIANT::from(IDispatch::from(Bridge { what: What::Object(o.clone()) })),
            v => give(v),
        };
        let made = got(null_mut(), |o| unsafe { (self.api.JsVariantToValue)(&given, o) })?;
        if matches!(v, Value::Date(_)) { self.call(self.run("$date", "")?, &[made]) } else { Ok(made) }
    }

    fn ours(&self, v: Ref) -> Js<Value> {
        let mut out = VARIANT::default();
        check(unsafe { (self.api.JsValueToVariant)(v, &mut out) })?;
        Ok(read(&out))
    }

    fn property(&self, name: &str) -> Js<Ref> {
        let name = HSTRING::from(name);
        got(null_mut(), |o| unsafe { (self.api.JsGetPropertyIdFromName)(name.as_ptr(), o) })
    }

    fn put(&self, object: Ref, name: &str, v: Ref) -> Js<()> {
        check(unsafe { (self.api.JsSetProperty)(object, self.property(name)?, v, true) })
    }

    fn get(&self, object: Ref, name: &str) -> Js<Ref> {
        let id = self.property(name)?;
        got(null_mut(), |o| unsafe { (self.api.JsGetProperty)(object, id, o) })
    }

    fn call(&self, function: Ref, args: &[Ref]) -> Js<Ref> {
        let all: Vec<Ref> = std::iter::once(self.undefined()).chain(args.iter().copied()).collect();
        got(null_mut(), |o| unsafe { (self.api.JsCallFunction)(function, all.as_ptr(), all.len() as u16, o) })
    }

    fn said(&self, v: Ref) -> Js<String> {
        unsafe {
            let v = got(null_mut(), |o| (self.api.JsConvertValueToString)(v, o))?;
            let (mut at, mut long) = (null(), 0);
            check((self.api.JsStringToPointer)(v, &mut at, &mut long))?;
            Ok(String::from_utf16_lossy(std::slice::from_raw_parts(at, long)))
        }
    }

    /// What there is in a unit. Its code runs the first time.
    fn unit(&self, rt: &Runtime, name: &str) -> Js<(Ref, Ref)> {
        let key = name.to_lowercase();
        if let Some(known) = self.units.borrow().get(&key) {
            return Ok(*known);
        }
        let unit = rt.project.units.get(&key).filter(|u| u.foreign.as_ref().is_some_and(|f| f.language == Language::JavaScript));
        let Some((unit, code)) = unit.and_then(|u| Some((u, u.foreign.as_ref()?))) else {
            return self.throw(&format!("'{name}' is not a unit of JavaScript of this project"));
        };
        let module = self.run("({ exports: {} })", "")?;
        let keep = |v: Ref| check(unsafe { (self.api.JsAddRef)(v, null_mut()) }).map(|_| v);
        keep(module)?;
        // What it sees of the others, and itself by its name.
        let (units, names) = (self.run("Object.create(null)", "")?, self.run("Object.create(null)", "")?);
        let mut known: Vec<String> = Vec::new();
        let own = unit.routines.first().map_or(name, |r| &r.unit);
        for n in unit.uses.iter().map(String::as_str).chain([own]) {
            let Some(other) = rt.project.units.get(&n.to_lowercase()) else { continue };
            let seen = self.seen(rt, n)?;
            self.put(units, n, seen)?;
            if n != own {
                for x in names_of(other) {
                    if !known.contains(&x) {
                        self.put(names, &x, seen)?;
                        known.push(x);
                    }
                }
            }
        }
        let used = self.call(self.run("$names", "")?, &[units, names])?;
        // The names of the unit are only for itself. In the same line, so that the errors say theirs.
        let whole = |text: &str| format!("(function ($used) {{ with ($used) {{ return (function (module, exports) {{{text}\n;return function ($n, $v, $s) {{ return $s ? eval($n + '=$v') : eval($n); }} }}) }} }})");
        let marked = rt.debug.as_ref().map(|_| stops::marked(Language::JavaScript, own, &code.text)).filter(|t| syntax(t).is_none());
        if marked.is_some() {
            self.run("function $at(u, l, f) { if ($ours.$stops(u, l)) { let s; try { throw new Error(); } catch (e) { s = e.stack; } $ours.$at(u, l, f, s); } }", "")?;
        }
        let make = self.call(self.run(&whole(marked.as_deref().unwrap_or(&code.text)), name)?, &[used])?;
        let scope = keep(self.call(make, &[module, self.get(module, "exports")?])?)?;
        self.units.borrow_mut().insert(key, (scope, module));
        Ok((scope, module))
    }

    /// The names of another unit. Its code runs when one is asked for: two units can use each other.
    fn seen(&self, rt: &Runtime, unit: &str) -> Js<Ref> {
        let own = rt.project.units.get(&unit.to_lowercase()).filter(|u| u.foreign.as_ref().is_some_and(|f| f.language == Language::JavaScript));
        let Some(own) = own else { return self.value(&Value::obj(OtherUnit(unit.to_lowercase()))) };
        self.call(self.run("((n, all) => $scope(all.split(' '), () => require.$scope(n)))", "")?, &[self.text(unit)?, self.text(&names_of(own).join(" "))?])
    }

    fn throw<T>(&self, text: &str) -> Js<T> {
        unsafe {
            let error = got(null_mut(), |o| (self.api.JsCreateError)(self.text(text).unwrap_or(null_mut()), o))?;
            check((self.api.JsSetException)(error))?;
        }
        Err(*SCRIPT_ERRORS.start())
    }

    /// Runs what the promises left.
    fn finish(&self) -> Js<()> {
        while let Some(task) = LATER.with_borrow_mut(|l| (!l.is_empty()).then(|| l.remove(0))) {
            let done = self.call(task, &[]);
            unsafe { (self.api.JsRelease)(task, null_mut()) };
            done?;
        }
        Ok(())
    }

    /// What went wrong, with its place.
    fn error(&self, rt: &Runtime, code: u32) -> Flow {
        let Ok(thrown) = got(null_mut(), |o| unsafe { (self.api.JsGetAndClearException)(o) }) else { return Flow::Error(format!("error {code:X} of JavaScript")) };
        let part = |name: &str| self.get(thrown, name).and_then(|v| self.said(v)).ok().filter(|t| !t.is_empty() && t != "undefined");
        let text = part("message").or_else(|| self.said(thrown).ok()).unwrap_or_default();
        if text.contains(" [") {
            // Of a routine of another language, that already said it.
            return Flow::Error(text);
        }
        // What kind of error it is, as TestComplete says it; ours have none.
        let ours = part("number").is_some_and(|n| n == DISP_E_EXCEPTION.0.to_string());
        let kind = part("message").and_then(|_| part("name")).or_else(|| {
            self.run("(v => Object.prototype.toString.call(v).slice(8, -1))", "").and_then(|f| self.call(f, &[thrown])).and_then(|v| self.said(v)).ok()
        });
        let text = kind.filter(|_| !ours).map_or(text.clone(), |k| format!("{k}: {text}"));
        // When it cannot even be read, its line is apart and begins at zero.
        let place = part("stack").and_then(|s| s.lines().filter_map(place_of).find(|p| rt.project.units.contains_key(&p.0.to_lowercase())))
            .or_else(|| Some((part("url")?, part("line")?.parse::<u32>().ok()? + 1)));
        match place {
            Some((unit, line)) => crate::engine::located(rt, &unit, line, text),
            None => Flow::Error(text),
        }
    }
}

/// A list, a date or an object for the script that is running, that would not understand one of Windows.
pub fn for_script(rt: &Runtime, v: &Value) -> Option<VARIANT> {
    let js = rt.chakra.get()?;
    let mut out = VARIANT::default();
    check(unsafe { (js.api.JsValueToVariant)(js.value(v).ok()?, &mut out) }).ok()?;
    Some(out)
}

/// The names of a unit that the others can use.
fn names_of(unit: &crate::syntax::Unit) -> Vec<String> {
    unit.routines.iter().map(|r| r.name.clone()).chain(unit.foreign.iter().flat_map(|f| f.names.iter().cloned())).collect()
}

unsafe extern "system" fn later(task: Ref, state: Ref) {
    let api = unsafe { &*(state as *const Api) };
    unsafe { (api.JsAddRef)(task, null_mut()) };
    LATER.with_borrow_mut(|l| l.push(task));
}

/// `require("Unit")`: what that unit exports or, with a state, how to reach all its names.
unsafe extern "system" fn require(_: Ref, _: bool, args: *const Ref, count: u16, state: Ref) -> Ref {
    let given = unsafe { std::slice::from_raw_parts(args, count as usize) };
    crate::engine::running(|rt| {
        let js = rt.chakra.get()?;
        let name = given.get(1).and_then(|n| js.said(*n).ok()).unwrap_or_default();
        let other = rt.project.units.get(&name.to_lowercase()).is_some_and(|u| u.foreign.as_ref().is_none_or(|f| f.language != Language::JavaScript));
        // The error stays in the engine: it goes on in the script that asked.
        if other { js.value(&Value::obj(OtherUnit(name.to_lowercase()))).ok() } else { js.unit(rt, &name).and_then(|(scope, m)| if state.is_null() { js.get(m, "exports") } else { Ok(scope) }).ok() }
    }).unwrap_or(null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::runtime_of;

    fn said(files: &[(&str, &str)], args: Vec<Value>) -> Result<String, String> {
        let rt = runtime_of(files);
        let r = rt.find_routine(Some("u"), "f").unwrap();
        rt.call(&r, args).map(|v| format!("{v:?}")).map_err(|e| match e { Flow::Error(m) => m, other => format!("{other:?}") })
    }

    fn js(code: &str) -> Result<String, String> {
        said(&[("U.js", code)], vec![])
    }

    #[test]
    fn it_has_the_language_of_its_time() {
        for (code, result) in [
            ("let a = 1; const b = 2; return a + b", "3"), ("return [1,2].map(x => x * 2).join()", "'2,4'"), ("var n = 3; return `n=${n}`", "'n=3'"),
            ("class A { constructor() { this.x = 1 } get y() { return 2 } static z() { return 3 } } class B extends A {} return new B().x + new B().y + B.z()", "6"),
            ("let {a, b: [c]} = {a: 1, b: [2]}; return a + c", "3"), ("function g(...r) { return r.length } return g(...[1,2,3])", "3"),
            ("let s = 0; for (let [k, v] of new Map([[1,2]])) s += k + v; return s", "3"), ("function* g() { yield 1; yield 2 } return [...g()].join()", "'1,2'"),
            ("return 2 ** 3 + 'a'.padStart(3, '-') + [1].includes(1)", "'8--atrue'"), ("return Object.entries({a: 1}).join()", "'a,1'"), ("return JSON.stringify({a: [1, 'x']})", "'{\"a\":[1,\"x\"]}'"),
        ] {
            assert_eq!(js(&format!("function f() {{ {code} }}")), Ok(result.into()), "{code}");
        }
    }

    #[test]
    fn it_runs_with_our_objects() {
        for (code, result) in [
            ("return aqConvert.StrToInt('4') + 1", "5"), ("aqString.ListSeparator = ';'; return aqString.GetListItem('a;b', 1) + (cmpContains === 6) + IntToStr(3)", "'btrue3'"),
            ("try { aqConvert.StrToInt('x') } catch (e) { return 'caught ' + e.message.includes('x') }", "'caught true'"), ("return typeof Nothing", "'undefined'"),
            // The names of the script go first.
            ("let Log = 2, files = 3; return Log + files", "5"), ("return [undefined, null].map(x => aqConvert.VarToStr(x)).join('-')", "'-'"),
        ] {
            assert_eq!(js(&format!("function f() {{ {code} }}")), Ok(result.into()), "{code}");
        }
        assert_eq!(said(&[("U.js", "function f(a, b = 'y') { return a + b }")], vec![Value::str("x")]), Ok("'xy'".into()));
    }

    #[test]
    fn an_error_says_its_line() {
        for (code, end) in [
            ("function g() {\n  var x = null;\n  return x.y;\n}\nfunction f() { return g(); }", " [U.g:3]"), ("function f() {\n\n  return aqConvert.StrToInt('x');\n}", " [U.f:3]"),
            ("function f() {\n  return ;;) }", " [U.f:2]"), ("\n\nmissing();\nfunction f() {}", " [U.:3]"), ("function f() {\n  throw new Error('mine');\n}", "mine [U.f:2]"),
        ] {
            let e = js(code).unwrap_err();
            assert!(e.ends_with(end), "{e}");
        }
        assert_eq!(js("function f() { throw 'only a text'; }").unwrap_err(), "String: only a text");
        assert_eq!(js("function f() { null.x; }").unwrap_err().split(':').next(), Some("TypeError"));
        assert_eq!(js("function f() { aqConvert.StrToInt('x'); }").unwrap_err(), "'x' is not a number [U.f:1]");
    }

    #[test]
    fn units_use_each_other() {
        let other = "let count = 0;\nclass Box { constructor(n) { this.n = n } twice() { return this.n * 2 } }\nfunction add() { return ++count }\nmodule.exports = { Box, add, list: [1, 2] };";
        let u = "const { Box, add, list } = require('Other');\nfunction f() { add(); let b = new Box(4); return [b.twice(), b instanceof Box, add(), Array.isArray(list)].join(); }";
        assert_eq!(said(&[("U.js", u), ("Other.js", other)], vec![]), Ok("'8,true,2,true'".into()));
        // As in JScript, with its name, and in both directions.
        let files = [("U.js", "//USEUNIT V\nvar base = 1;\nfunction f() { V.more = 5; return V.sum(); }"), ("V.js", "//USEUNIT U\nvar more = 0;\nfunction sum() { return U.base + more; }")];
        assert_eq!(said(&files, vec![]), Ok("6".into()));
        // Of other languages.
        let files = [("U.js", "const D = require('D');\nfunction f() { return D.Twice(4); }"), ("D.sd", "function Twice(n); begin result := n * 2; end;")];
        assert_eq!(said(&files, vec![]), Ok("8".into()));
        let files = [("U.sd", "uses J; function f; var o; begin o := J.Make(3); result := o.n + o.Plus(1); end;"), ("J.js", "function Make(n) { return { n, Plus(x) { return n + x } } }")];
        assert_eq!(said(&files, vec![]), Ok("7".into()));
        let files = [("U.js", "function f() {\n  return require('D').Bad(); }"), ("D.sd", "function Bad;\nbegin\n  result := strtoint('x');\nend;")];
        assert!(said(&files, vec![]).unwrap_err().ends_with(" [D.Bad:3]"));
        assert!(js("function f() {\n  return require('Lost'); }").unwrap_err().ends_with(" [U.f:2]"));
        // Its names are not seen in the others.
        assert_eq!(said(&[("U.js", "function f() { require('V'); return typeof hidden; }"), ("V.js", "var hidden = 1;")], vec![]), Ok("'undefined'".into()));
    }

    #[test]
    fn promises_end_before_the_routine() {
        assert_eq!(js("async function g() { return 4 }\nasync function f() { let x = await g(); return x + 1; }"), Ok("5".into()));
        // One that fails is only a warning.
        let rt = runtime_of(&[("U.js", "async function f() {\n  await 1;\n  null.x; }\nasync function g() { try { await f(); } catch (e) { return 'seen'; } }")]);
        rt.log.start("P", "T");
        let run = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).unwrap().text();
        assert_eq!((run("f"), run("g")), (String::new(), "seen".into()));
        let said: Vec<_> = rt.log.results.borrow()[0].entries.iter().map(|e| (e.level, e.text.clone())).collect();
        assert!(matches!(&said[..], [(Level::Warning, t)] if t.contains(" [U.f:3]: an async routine")), "{said:?}");
        // One that never ends is given as it is.
        assert!(js("function f() { return new Promise(() => {}); }").is_ok());
        assert!(js("function f() { Promise.resolve().then(() => Log.Message('later')); return 1; }").is_ok());
    }

    #[test]
    fn stopping_is_not_caught() {
        assert!(js("function f() { try { Runner.Stop(); } catch (e) {} return 1; }").unwrap_err().starts_with("Stop"));
    }
}
