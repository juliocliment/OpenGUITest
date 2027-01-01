//! The scripts of Python, with the one that is installed in the computer, in a process of its own: `python.py` is what runs there. Each side asks the other through
//! its standard input and output.

use crate::absent::{asked, assigned};
use crate::debug::{self, Place, Shown};
use crate::engine::{CONSTANTS, FUNCTIONS, Inside, What, has_stopped, objects, running, stopped};
use crate::host;
use crate::limit::{Running, Target};
use crate::runtime::Runtime;
use crate::syntax::Routine;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::languages::Language;
use serde_json::{Value as Json, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::rc::Rc;
use windows::Win32::System::Com::DISPATCH_METHOD;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const CODE: &str = include_str!("python.py");
/// It begins by reading our own code, that is too long for an order.
const FIRST: &str = "import sys;n=int(sys.stdin.buffer.readline());exec(compile(sys.stdin.buffer.read(n),'<openguitest>','exec'),{'__name__':'openguitest'})";
const NO_WINDOW: u32 = 0x0800_0000;

pub struct Python {
    child: RefCell<Child>,
    input: RefCell<ChildStdin>,
    output: RefCell<BufReader<ChildStdout>>,
    /// Our objects that a script has, by the number that it knows.
    given: RefCell<HashMap<u64, Value>>,
    numbers: Cell<u64>,
    /// Its version, and where it is.
    about: String,
}

impl Drop for Python {
    fn drop(&mut self) {
        let mut child = self.child.borrow_mut();
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// An object of a script, on its way through ours: only its process knows what it is.
struct Theirs {
    number: u64,
    text: String,
}

impl Object for Theirs {
    fn describe(&self) -> String {
        self.text.clone()
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _args: &[Value]) -> Res<Value> {
        fail(format!("'{name}' is of an object of Python, that is only used from its scripts"))
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// What our own objects have that is read, and not done: the rest are methods. By object, in lower case; those of the first one are of any of them.
const PROPERTIES: &[(&str, &str)] = &[
    ("", "enabled filename name path configpath variables testitems variablecount timeout"),
    ("aqstring", "listseparator quotesymbol stall stleading sttrailing"),
    ("aqfile", "ctansi ctunicode ctutf8 faread fareadwrite fawrite"),
    ("aqfilesystem", "drives faarchive fahidden fanormal fanotcontentindexed faoffline fareadonly fasystem fatemporary fattrfree fattrinvert fattrset"),
    ("aqtestcase", "currenttestcase"),
    ("sys", "clipboard cpu cpucount cpuusage desktop domainname exists fullname hostname id memusage osinfo username"),
    ("log", "callstacksettings checkpointcount errcount evncount filecount foldercheckpointcount foldercount foldererrcount folderevncount folderfileandlinkcount folderimgcount foldermsgcount folderwrncount imgcount \
        linkcount msgcount wrncount"),
    ("ddt", "currentdriver"), ("options", "run"), ("files", "lasterror"), ("indicator", "text"), ("wmi", "computername maxeventcount service"), ("wshshell", "currentdirectory"), ("features", "count item"),
];

fn property(object: &str, name: &str) -> bool {
    if object.eq_ignore_ascii_case("win32api") {
        return crate::native::is_constant(name);
    }
    let (object, name) = (object.to_lowercase(), name.to_lowercase());
    ["aqhttpstatuscode", "utils"].contains(&&*object) || PROPERTIES.iter().filter(|p| p.0.is_empty() || p.0 == object).any(|p| p.1.split_whitespace().any(|n| n == name))
}

/// The programs of Python that there are, the ones to try first at the beginning. The one of TestComplete is only for TestComplete.
fn installed() -> Vec<PathBuf> {
    let mut found: Vec<(bool, (u32, u32), PathBuf)> = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for company in keys(root, r"Software\Python") {
            for version in keys(root, &format!(r"Software\Python\{company}")) {
                let at = format!(r"Software\Python\{company}\{version}\InstallPath");
                let file = text(root, &at, "ExecutablePath").map(PathBuf::from).or_else(|| Some(Path::new(&text(root, &at, "")?).join("python.exe")));
                let digits = version.trim_start_matches(|c: char| !c.is_ascii_digit());
                let mut n = digits.split(|c: char| !c.is_ascii_digit()).map(|n| n.parse().unwrap_or(0));
                let number = (n.next().unwrap_or(0), n.next().unwrap_or(0));
                found.extend(file.filter(|f| f.is_file()).map(|f| (company.eq_ignore_ascii_case("PythonCore"), number, f)));
            }
        }
    }
    // The last version goes first. Those that another program has brought for itself, at the end.
    found.sort_by_key(|(own, n, _)| std::cmp::Reverse((*own, *n)));
    let others = found.iter().position(|f| !f.0).unwrap_or(found.len());
    let last = found.split_off(others);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::split_paths(&path).map(|p| p.join("python.exe")).filter(|f| std::fs::symlink_metadata(f).is_ok());
    let mut out: Vec<PathBuf> = Vec::new();
    for f in found.into_iter().map(|f| f.2).chain(path).chain(last.into_iter().map(|f| f.2)) {
        if !out.contains(&f) && !f.to_string_lossy().to_lowercase().contains("smartbear") {
            out.push(f);
        }
    }
    out
}

fn open(root: HKEY, path: &str) -> Option<HKEY> {
    let mut key = HKEY::default();
    unsafe { RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ | KEY_WOW64_64KEY, &mut key) }.ok().ok()?;
    Some(key)
}

/// The names inside of a key of the registry.
fn keys(root: HKEY, path: &str) -> Vec<String> {
    let Some(key) = open(root, path) else { return vec![] };
    let mut out = Vec::new();
    loop {
        let (mut name, mut long) = ([0u16; 256], 256);
        if unsafe { RegEnumKeyExW(key, out.len() as u32, Some(PWSTR(name.as_mut_ptr())), &mut long, None, None, None, None) }.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&name[..long as usize]));
    }
    let _ = unsafe { RegCloseKey(key) };
    out
}

/// A text of the registry.
pub fn registry(root: HKEY, path: &str, name: &str) -> Option<String> {
    text(root, path, name)
}

/// A whole number of the registry.
pub fn registry_number(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let key = open(root, path)?;
    let (mut data, mut long) = (0u32, 4);
    let done = unsafe { RegGetValueW(key, PCWSTR::null(), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some((&raw mut data).cast()), Some(&mut long)) };
    let _ = unsafe { RegCloseKey(key) };
    done.is_ok().then_some(data)
}

fn text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let key = open(root, path)?;
    let (mut data, mut long) = ([0u16; 1024], 2048);
    let done = unsafe { RegGetValueW(key, PCWSTR::null(), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(data.as_mut_ptr().cast()), Some(&mut long)) };
    let _ = unsafe { RegCloseKey(key) };
    done.is_ok().then(|| String::from_utf16_lossy(&data[..(long as usize / 2).saturating_sub(1)])).filter(|t| !t.is_empty())
}

const MISSING: &str = "the scripts of Python need Python 3.8 or later, that is not in this computer or is not found: it can be said where it is with 'python' in runner.ini, or with --python";

thread_local! {
    /// The functions that were in progress when the scripts asked for something the last time.
    static FROM: RefCell<Vec<(String, u32, String)>> = const { RefCell::new(Vec::new()) };
}

/// From the last one: their unit, their line and their name, or nothing when they have none.
pub fn stack() -> Vec<(String, u32, String)> {
    FROM.with_borrow(Clone::clone)
}

fn called(all: &Json) -> Vec<(String, u32, String)> {
    let text = |v: &Json| v.as_str().unwrap_or("").to_string();
    // `<lambda>`, `<module>`
    all.as_array().into_iter().flatten().map(|c| (text(&c[0]), c[2].as_u64().unwrap_or(0) as u32, Some(text(&c[1])).filter(|n| !n.starts_with('<')).unwrap_or_default())).collect()
}

impl Python {
    /// The one that is asked for or, without it, the first one that answers.
    fn start(wanted: Option<&str>, folder: Option<&Path>) -> Result<Python, String> {
        // `private/tests/alone.py`: a test that uses it does not go with the others.
        #[cfg(test)]
        if std::env::var_os("OPENGUITEST_ALONE").is_some() {
            return Err(MISSING.into());
        }
        if let Some(file) = wanted {
            return Python::with(Path::new(file), folder).map_err(|e| format!("{file} does not run the scripts of Python: {e}"));
        }
        // Looking for it takes longer than using it.
        thread_local! {
            static KNOWN: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
        }
        let known = KNOWN.with_borrow(Clone::clone);
        for file in known.map_or_else(installed, |f| vec![f]) {
            if let Ok(p) = Python::with(&file, folder) {
                KNOWN.set(Some(file));
                return Ok(p);
            }
        }
        Err(MISSING.into())
    }

    fn with(file: &Path, folder: Option<&Path>) -> Result<Python, String> {
        let mut order = Command::new(file);
        // Nothing of the variables of the computer changes what a suite finds, but for its own packages.
        order.args(["-X", "utf8", "-u", "-c", FIRST]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW);
        if let Some(f) = folder.filter(|f| f.is_dir()) {
            order.current_dir(f);
        }
        let mut child = order.spawn().map_err(|e| e.to_string())?;
        let (input, output) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        let mut p = Python { child: RefCell::new(child), input: RefCell::new(input), output: RefCell::new(output), given: Default::default(), numbers: Cell::new(0), about: String::new() };
        let code = CODE.replace("\r\n", "\n");
        let gone = |_| "it does not answer".to_string();
        p.input.borrow_mut().write_all(format!("{}\n{code}", code.len()).as_bytes()).map_err(gone)?;
        p.input.borrow_mut().flush().map_err(gone)?;
        let ready = p.hear().ok_or("it does not answer")?;
        let version: Vec<u64> = ready["ready"].as_array().map(|v| v.iter().filter_map(Json::as_u64).collect()).unwrap_or_default();
        if version < vec![3, 8] {
            return Err("it has to be 3.8 or later".into());
        }
        p.about = format!("Python {}  ({})", version.iter().map(u64::to_string).collect::<Vec<_>>().join("."), file.display());
        Ok(p)
    }

    fn say(&self, message: &Json) -> Option<()> {
        let mut to = self.input.borrow_mut();
        writeln!(to, "{message}").and_then(|_| to.flush()).ok()
    }

    fn hear(&self) -> Option<Json> {
        let mut line = String::new();
        self.output.borrow_mut().read_line(&mut line).ok().filter(|n| *n > 0)?;
        let m: Json = serde_json::from_str(&line).ok()?;
        for n in m["gone"].as_array().into_iter().flatten().filter_map(Json::as_u64) {
            self.given.borrow_mut().remove(&n);
        }
        Some(m)
    }

    fn give(&self, v: &Value) -> Json {
        match v {
            Value::Empty | Value::Null => Json::Null,
            Value::Bool(b) => json!(b),
            Value::Int(n) => json!(n),
            // JSON does not have them.
            Value::Float(f) if !f.is_finite() => json!({ "f": if f.is_nan() { "nan" } else if *f > 0.0 { "inf" } else { "-inf" } }),
            Value::Float(f) => json!(f),
            Value::Date(d) => json!({ "d": d }),
            Value::Str(s) => json!(**s),
            Value::List(l) => json!({ "l": l.iter().map(|v| self.give(v)).collect::<Vec<_>>() }),
            Value::Obj(o) => match o.as_any().downcast_ref::<Theirs>() {
                Some(t) => json!({ "p": t.number }),
                None => {
                    let n = self.numbers.get() + 1;
                    self.numbers.set(n);
                    self.given.borrow_mut().insert(n, v.clone());
                    json!({ "o": n })
                }
            },
        }
    }

    fn read(&self, v: &Json) -> Value {
        match v {
            Json::Null => Value::Empty,
            Json::Bool(b) => Value::Bool(*b),
            Json::Number(n) => n.as_i64().map_or_else(|| Value::Float(n.as_f64().unwrap_or(0.0)), Value::Int),
            Json::String(s) => Value::str(s),
            Json::Array(l) => Value::List(Rc::new(l.iter().map(|v| self.read(v)).collect())),
            Json::Object(o) => {
                if let Some(d) = o.get("d").and_then(Json::as_f64) {
                    return Value::Date(d);
                }
                if let Some(f) = o.get("f").and_then(Json::as_str).and_then(openguitest_formats::objects::decimal) {
                    return Value::Float(f);
                }
                if let Some(l) = o.get("l") {
                    return self.read(l);
                }
                if let Some(n) = o.get("o").and_then(Json::as_u64) {
                    return self.given.borrow().get(&n).cloned().unwrap_or(Value::Empty);
                }
                Value::obj(Theirs { number: o.get("p").and_then(Json::as_u64).unwrap_or(0), text: o.get("t").and_then(Json::as_str).unwrap_or("").into() })
            }
        }
    }

    /// Something to do there, and what it gives. Meanwhile it is answered whatever it asks.
    fn does(&self, what: &Json) -> Result<Value, Json> {
        let gone = || json!({ "gone away": true });
        self.say(what).ok_or_else(gone)?;
        loop {
            let m = self.hear().ok_or_else(gone)?;
            if m["done"] == true {
                return if m.get("value").is_some() { Ok(self.read(&m["value"])) } else { Err(m) };
            }
            let answer = match running(|rt| Some(if has_stopped() { fail("the run is over") } else { rt.between().and_then(|_| self.answer(rt, &m)) })).unwrap_or_else(|| fail("nothing is running")) {
                _ if has_stopped() => json!({ "stop": true }),
                Ok(v) => json!({ "value": self.give(&v) }),
                Err(Flow::Error(e)) => json!({ "error": e }),
                Err(stop) => {
                    crate::engine::stop(stop);
                    json!({ "stop": true })
                }
            };
            self.say(&answer).ok_or_else(gone)?;
        }
    }

    fn answer(&self, rt: &Runtime, m: &Json) -> Res<Value> {
        let of = |name: &str| m[name].as_str().unwrap_or("");
        let args: Vec<Value> = m["args"].as_array().into_iter().flatten().map(|v| self.read(v)).collect();
        let object = || match self.given.borrow().get(&m["object"].as_u64().unwrap_or(0)).cloned() {
            Some(Value::Obj(o)) => Ok(o),
            _ => fail("that object is no longer there"),
        };
        if m["from"].is_array() {
            FROM.set(called(&m["from"]));
        }
        match of("ask") {
            "get" => {
                let _caller = host::Caller::new(Some(Language::Python));
                asked(rt, &object()?, of("name"), &args)
            }
            "set" => assigned(rt, &object()?, of("name"), &args, self.read(&m["value"])).map(|_| Value::Empty),
            // One that was looked for and is not there cannot be used as a text: only asked whether it exists.
            "text" if crate::app::is_nowhere(&*object()?) => fail(format!("the object {} does not exist: it is not a text", object()?.describe())),
            "text" => Ok(Value::str(Value::Obj(object()?).text())),
            "same" => Ok(Value::Bool(args.len() == 2 && args[0].same(&args[1]))),
            "method" => {
                let o = object()?;
                Ok(Value::Bool(host::is_global(&*o) && !property(&o.describe(), of("name")) && host::member_known(&o.describe(), of("name"))))
            }
            "function" => What::Globals { unit: String::new(), exact: true }.invoke(rt, Some(of("name")), &mut args.clone(), DISPATCH_METHOD),
            "stops" => {
                let line = m["line"].as_u64().unwrap_or(0) as u32;
                if let Some(last) = rt.calls.borrow_mut().last_mut() {
                    last.1 = line;
                }
                Ok(Value::Bool(debug::may_stop(rt, &Place::Line(of("unit").to_lowercase(), line))))
            }
            "at" => self.stops(rt, of("unit"), m),
            other => fail(format!("'{other}' is not understood")),
        }
    }

    /// A pause before a line.
    fn stops(&self, rt: &Runtime, unit: &str, m: &Json) -> Res<Value> {
        let line = |v: &Json| v.as_u64().unwrap_or(0) as u32;
        let base = crate::engine::base();
        {
            // Those of the script, from the one that was called from out of it.
            let mut calls = rt.calls.borrow_mut();
            let earlier = calls[..base.saturating_sub(1).min(calls.len())].iter().filter(|c| c.0.split('.').next().and_then(|u| rt.project.units.get(&u.to_lowercase()))
                .is_some_and(|u| u.foreign.as_ref().is_some_and(|f| f.language == Language::Python))).count();
            let all: Vec<(String, u32, Vec<Value>)> = m["stack"].as_array().into_iter().flatten().map(|s| {
                let name = s[1].as_str().unwrap_or("");
                (format!("{}.{}", s[0].as_str().unwrap_or(""), if name.starts_with('<') { "" } else { name }), line(&s[2]), vec![])
            }).skip(earlier).collect();
            calls.truncate(base);
            if let (Some(entry), Some(first)) = (calls.last_mut(), all.first()) {
                entry.1 = first.1;
            }
            calls.extend(all.into_iter().skip(1));
        }
        let at = Place::Line(unit.to_lowercase(), line(&m["line"]));
        crate::limit::counts(rt, false);
        let done = debug::before(rt, || at, false, &mut Here { rt, python: self });
        crate::limit::counts(rt, true);
        // What it called is over when it goes on.
        done.map(|_| Value::Empty)
    }
}

/// A script where it is stopped.
struct Here<'a> {
    rt: &'a Runtime,
    python: &'a Python,
}

impl Here<'_> {
    fn ask(&self, mut what: Json) -> Res<Value> {
        what["do"] = json!("here");
        self.python.does(&what).map_err(|m| if m["stop"] == true { Flow::Stop { all: false } } else { Flow::Error(m["failed"].as_str().unwrap_or("it could not be done").into()) })
    }
}

impl debug::Scope for Here<'_> {
    fn values(&self) -> Vec<Shown> {
        let names = match self.ask(json!({ "what": "names" })) {
            Ok(Value::List(l)) => l.iter().map(Value::text).collect(),
            _ => vec![],
        };
        let mut out: Vec<Shown> = names.iter().filter_map(|n| {
            let v = self.ask(json!({ "what": "value", "text": n })).ok()?;
            let mut s = debug::shown("local", n, &v);
            if matches!(v, Value::Obj(_) | Value::List(_)) && let Ok(t) = self.ask(json!({ "what": "whole", "name": n })) {
                s.value = t.text().chars().take(2000).collect();
            }
            Some(s)
        }).collect();
        out.extend(self.rt.project_values());
        out
    }
    fn set(&mut self, scope: &str, name: &str, text: &str) -> Result<(), String> {
        if scope != "local" {
            return self.rt.set_shown(scope, name, text);
        }
        let said = |e: Flow| if let Flow::Error(m) = e { m } else { "it is over".into() };
        let now = self.ask(json!({ "what": "value", "text": name })).map_err(said)?;
        let value = debug::typed(&now, text)?;
        self.ask(json!({ "what": "set", "name": name, "value": self.python.give(&value) })).map(drop).map_err(said)
    }
    fn eval(&mut self, code: &str) -> Res<Value> {
        self.ask(json!({ "what": "value", "text": code }))
    }
}

/// That of the project, with its units. It begins the first time.
fn of_project(rt: &Runtime) -> Res<Rc<Python>> {
    if let Some(p) = rt.python.borrow().clone() {
        return Ok(p);
    }
    let folder = std::path::absolute(&rt.project.dir).unwrap_or_else(|_| rt.project.dir.clone());
    let p = Python::start(rt.config.settings.python.as_deref(), Some(&folder)).map_err(Flow::Error)?;
    let units: serde_json::Map<String, Json> = rt.project.units.values().filter_map(|u| {
        let code = u.foreign.as_ref().filter(|f| f.language == Language::Python)?;
        Some((u.routines.first().map_or_else(String::new, |r| r.unit.clone()), json!(code.text.trim_start_matches('\u{feff}'))))
    }).filter(|(n, _)| !n.is_empty()).collect();
    // One without routines says its name nowhere else.
    let mut units = units;
    for (key, name) in rt.project.unit_keys.values().map(|n| (n.to_lowercase(), n)) {
        if let Some(code) = rt.project.units.get(&key).and_then(|u| u.foreign.as_ref()).filter(|f| f.language == Language::Python) {
            units.insert(name.clone(), json!(code.text.trim_start_matches('\u{feff}')));
        }
    }
    let names: serde_json::Map<String, Json> = objects().map(|n| (n.to_string(), host::global(&n.to_lowercase()))).chain(CONSTANTS.iter().map(|n| (n.to_string(), host::constant(&n.to_lowercase()))))
        .filter_map(|(n, v)| Some((n, p.give(&v?)))).collect();
    let path = [folder.clone(), folder.join("Script")].map(|f| f.to_string_lossy().into_owned());
    // The other languages have their own `Date`.
    let functions = [FUNCTIONS, &["Date"]].concat();
    let _ = p.does(&json!({ "do": "begin", "units": units, "names": names, "functions": functions, "path": path, "marks": rt.debug.is_some() }));
    let p = Rc::new(p);
    *rt.python.borrow_mut() = Some(p.clone());
    Ok(p)
}

fn does(rt: &Runtime, what: impl FnOnce(&Python) -> Json) -> Res<Value> {
    let _inside = Inside::new(rt, false);
    let p = of_project(rt)?;
    let running = Running::new(rt, Target::Process(p.child.borrow().as_raw_handle() as usize));
    let what = what(&p);
    let done = p.does(&what);
    drop(running);
    if matches!(&done, Err(m) if m["gone away"] == true) {
        // It was cut, or it ended by itself. The next one begins again.
        crate::limit::was_cut();
        rt.python.borrow_mut().take();
        if !has_stopped() && let Err(stop) = rt.over() {
            crate::engine::stop(stop);
        }
    }
    if let Some(stop) = stopped() {
        return Err(stop);
    }
    done.map_err(|m| {
        let text = m["failed"].as_str().unwrap_or("the process of Python has ended").to_string();
        match (m["unit"].as_str(), m["line"].as_u64()) {
            (Some(unit), Some(line)) => crate::engine::located(rt, unit, line as u32, text),
            _ => Flow::Error(text),
        }
    })
}

/// Runs a routine of a unit.
pub fn call(rt: &Runtime, routine: &Routine, args: &[Value]) -> Res<Value> {
    does(rt, |p| json!({ "do": "call", "unit": routine.unit, "name": routine.name, "args": args.iter().map(|a| p.give(a)).collect::<Vec<_>>() }))
}

/// The functions of a unit that answer steps: their kinds and their texts, after those of the units before it.
pub fn answers(rt: &Runtime, unit: &str) -> Res<Value> {
    does(rt, |_| json!({ "do": "answers", "unit": unit }))
}

pub fn answer(rt: &Runtime, number: usize, args: &[Value]) -> Res<Value> {
    let units: Vec<&String> = rt.project.unit_names.iter().filter(|n| rt.project.units.get(&n.to_lowercase()).and_then(|u| u.foreign.as_ref()).is_some_and(|f| f.language == Language::Python && crate::engine::declares(f))).collect();
    does(rt, |p| json!({ "do": "answer", "units": units, "number": number, "args": args.iter().map(|a| p.give(a)).collect::<Vec<_>>() }))
}

/// What some code of a keyword test gives. It sees all the units of the project by their names.
pub fn eval(rt: &Runtime, text: &str, whole: bool) -> Res<Value> {
    does(rt, |_| json!({ "do": "eval", "text": text, "whole": whole }))
}

/// A variable of a unit, or another value for it.
pub fn variable(rt: &Runtime, unit: &str, name: &str, value: Option<&Value>) -> Res<Value> {
    let unit = rt.project.unit_keys.values().find(|n| n.eq_ignore_ascii_case(unit)).cloned().unwrap_or_else(|| unit.into());
    does(rt, |p| {
        let mut what = json!({ "do": "variable", "unit": unit, "name": name });
        if let Some(v) = value {
            what["value"] = p.give(v);
        }
        what
    })
}

/// Which one runs the scripts: that of a file or, without it, that of the settings or one that is installed.
pub fn found(file: Option<&str>) -> Result<String, String> {
    let set = crate::settings::Settings::load()?.python;
    Python::start(file.or(set.as_deref()), None).map(|p| p.about.clone())
}

/// In a test that does not need Python, its scripts are not looked at.
#[cfg(test)]
pub mod pretended {
    thread_local! {
        pub static UNREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
}

/// What a script has that Python does not understand, with its line. Without Python, that it is missing.
pub fn syntax(text: &str) -> Option<(u32, String)> {
    #[cfg(test)]
    if pretended::UNREAD.get() {
        return None;
    }
    thread_local! {
        static APART: Result<Python, String> = crate::settings::Settings::load().and_then(|s| Python::start(s.python.as_deref(), None));
    }
    APART.try_with(|p| match p {
        Err(e) => Some((1, e.clone())),
        Ok(p) => match p.does(&json!({ "do": "syntax", "text": text.trim_start_matches('\u{feff}') })) {
            Ok(Value::List(l)) if l.len() == 2 => Some((l[0].to_int().unwrap_or(1) as u32, l[1].text())),
            _ => None,
        },
    }).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::runtime_of;

    #[test]
    fn who_called_is_read() {
        let all = json!([["U", "Third", 2], ["U", "<lambda>", 7], ["U", "Do", 9]]);
        assert_eq!(called(&all), [("U".into(), 2, "Third".into()), ("U".into(), 7, String::new()), ("U".into(), 9, "Do".into())]);
        assert!(called(&Json::Null).is_empty());
    }

    #[test]
    #[ignore = "needs Python"]
    fn messages_say_who_called_them() {
        let code = "def Third(t):\n  Log.Error(str(t))\n\ndef Second(a, b=2):\n  Third(a)\n\nclass Box:\n  def Do(self, n):\n    Second(n)\n\ndef First():\n  Second(1, 2.5)\n  (lambda x: Third(x))(2)\n  Box().Do(3)\n  [Third(n) for n in [4]]\n";
        let rt = runtime_of(&[("U.py", code)]);
        rt.log.start("P", "T");
        rt.call(&rt.find_routine(Some("u"), "First").unwrap(), vec![]).unwrap();
        let all = rt.log.results.borrow();
        let said: Vec<_> = all[0].entries.iter().map(|e| e.from.iter().map(|c| format!("{} {}", c.line, c.text)).collect::<Vec<_>>().join(" < ")).collect();
        // As TestComplete wrote it.
        assert_eq!(said, ["1 Third < 4 Second < 11 First", "1 Third < 12  < 12 First", "1 Third < 4 Second < 8 Do < 13 First", "1 Third < 14 First"]);
    }

    fn said(files: &[(&str, &str)], args: Vec<Value>) -> Result<String, String> {
        let rt = runtime_of(files);
        let r = rt.find_routine(Some("u"), "f").unwrap();
        rt.call(&r, args).map(|v| format!("{v:?}")).map_err(|e| match e { Flow::Error(m) => m, other => format!("{other:?}") })
    }

    fn py(code: &str) -> Result<String, String> {
        said(&[("U.py", code)], vec![])
    }

    /// Without it in the computer there is nothing to try.
    #[test]
    #[ignore = "needs Python"]
    fn it_runs_with_our_objects() {
        for (code, result) in [
            ("aqConvert.StrToInt('4') + 1", "5"), ("aqString.ToUpper('é') + str(cmpContains) + IntToStr(3)", "'É63'"), ("[1, 2.5, None, True, 'a', 2.0]", "1,2,5,,True,a,2"),
            ("type(aqString.ListSeparator).__name__ + type(Project.Variables).__name__", "'str_Object'"), ("len(Sys.OleObject['Scripting.Dictionary'].Keys())", "0"),
            ("aqDateTime.SetDateElements(2020, 1, 2).year", "2020"), ("aqConvert.DateTimeToStr(__import__('datetime').datetime(2020, 1, 2, 3, 4, 5))", "'02/01/2020 3:04:05'"),
            ("Log == Log", "True"), ("Runner.CallMethod('U.g', 2)", "3"), ("eval('aqString.ListSeparator') + 'x'", "'|x'"), ("MkSet(1, 3)", "10"), ("VarType(Date())", "7"), ("hasattr(aqString.ToUpper, 'x')", "False"),
            ("[aqString.ToUpper(x) for x in 'ab'][1]", "'B'"), ("(lambda t: t('a'))(aqString.ToUpper)", "'A'"),
        ] {
            assert_eq!(py(&format!("def g(x):\n    return x + 1\ndef f():\n    return {code}\n")), Ok(result.into()), "{code}");
        }
        let code = "def f():\n    aqString.ListSeparator = ';'\n    d = Sys.OleObject['Scripting.Dictionary']\n    d.Add('a', 7)\n    d.Item['a'] += 2\n    if d.Exists('b'): return 'no'\n    print('nowhere')\n    return aqString.GetListItem('a;b', 1) + str(d.Item['a']) + str(d.Count)\n";
        assert_eq!(py(code), Ok("'b91'".into()));
        assert_eq!(said(&[("U.py", "def f(a, b='y'):\n    return a + b\n")], vec![Value::str("x")]), Ok("'xy'".into()));
        assert_eq!(py("import asyncio\nasync def f():\n    await asyncio.sleep(0)\n    return 1\n"), Ok("1".into()));
    }

    /// For a name that is only known while it runs, as TestComplete has them.
    #[test]
    #[ignore = "needs Python"]
    fn the_members_of_an_object_are_reached_by_their_name() {
        let with = |code: &str| py(&format!("def f():\n    d = Sys.OleObject['Scripting.Dictionary']\n    d.__setprop__('Item', 'a', 5)\n    return {code}\n"));
        assert_eq!(with("[d.Item['a'], d.__getprop__('Item', 'a'), d.__getprop__('count'), d.__callmethod__('Exists', 'a'), hasattr(d, '__getprop__')]"), Ok("5,5,1,True,True".into()));
        assert_eq!(with("Sys.__getprop__('OleObject', 'Scripting.Dictionary').Count"), Ok("0".into()));
        assert!(with("d.__getprop__('Nope')").is_err());
    }

    /// Also one that is there: what has to be asked is whether it `Exists`. As TestComplete says it.
    #[test]
    #[ignore = "needs Python"]
    fn an_object_is_neither_true_nor_false() {
        for code in ["bool(d)", "not d", "1 if d else 2", "d and 1", "bool(Sys.WaitProcess('nobody-has-this-name', 0))"] {
            let e = py(&format!("def f():\n    d = Sys.OleObject['Scripting.Dictionary']\n    return {code}\n")).unwrap_err();
            assert!(e.contains("RuntimeError: Unable to convert the specified object to the bool object."), "{code}: {e}");
        }
        // What is not a number, and what has no end, go and come back.
        assert_eq!(py("def f():\n    a = BuiltIn.Ln(0)\n    b = BuiltIn.Sqrt(-1)\n    return [a == float('-inf'), b != b, a]\n"), Ok("True,True,-inf".into()));
        assert_eq!(py("def f():\n    return [aqObject.CompareProperty(None, 0, None), aqObject.CompareProperty(None, 1, None), aqObject.CompareProperty(None, 0, 5)]\n"), Ok("True,False,False".into()));
        // It is as what has no value: a zero or an empty text, and nothing has it.
        for (a, b, told) in [("0", "None", "0"), ("False", "None", "0"), ("None", "False", "0"), ("''", "None", "0"), ("None", "''", "07"), ("5", "None", "12"), ("'abc'", "None", "12"), ("True", "None", "13"), ("None", "5", "13"), ("None", "True", "12"), ("None", "'abc'", "137")] {
            assert_eq!(py(&format!("def f():\n    return ''.join(str(c) for c in [0, 1, 2, 3, 6, 7] if aqObject.CompareProperty({a}, c, {b}, True, 0))\n")), Ok(format!("'{told}'")), "{a} and {b}");
        }
        assert_eq!(py("def f():\n    return [aqConvert.VarToStr(True), aqConvert.VarToStr(None), aqString.Concat(None, 'x')]\n"), Ok("True,,x".into()));
        assert!(["True", "None"].iter().all(|v| py(&format!("def f():\n    return aqConvert.StrToFloat({v})\n")).unwrap_err().contains("The argument is not a number.")));
        // Before the first day the time still goes forward, also when it is given back.
        assert_eq!(py("def f():\n    d = aqDateTime.AddHours(-1.25, 12)\n    return [str(d), str(aqDateTime.AddSeconds(0, -1)), aqConvert.DateTimeToStr(d), str(aqDateTime.SetDateElements(2024, 1, 31))]\n"), Ok("1899-12-29 18:00:00,1899-12-29 23:59:59,29/12/1899 18:00:00,2024-01-31 00:00:00".into()));
        // Only what is compared is a null: the kind of message is not.
        assert_eq!(py("def f():\n    return [aqObject.CompareProperty('a', 0, 'b', True, None), aqObject.CompareProperty('a', 0, 'a', True, None)]\n"), Ok("False,True".into()));
        assert_eq!(py("def f():\n    p = Sys.WaitProcess('nobody-has-this-name', 0)\n    return [bool(p.Exists), p is None, p == p]\n"), Ok("False,False,True".into()));
    }

    #[test]
    #[ignore = "needs Python"]
    fn an_error_says_its_line() {
        for (code, end) in [
            ("def g():\n    x = None\n    return x.y\ndef f():\n    return g()\n", "AttributeError: 'NoneType' object has no attribute 'y' [U.g:3]"), ("def f():\n\n    return aqConvert.StrToInt('x')\n", "'x' is not a number [U.f:3]"),
            ("import sys\ndef f():\n    sys.exit(3)\n", "SystemExit: 3 [U.f:3]"), ("def f():\n    return )\n", " [U.f:2]"), ("missing()\ndef f():\n    pass\n", "NameError: name 'missing' is not defined [U.:1]"),
        ] {
            let e = py(code).unwrap_err();
            assert!(e.ends_with(end), "{e}");
        }
        assert_eq!(py("def f():\n    try:\n        aqConvert.StrToInt('x')\n    except COMException as e:\n        return 'caught ' + str(e)\n"), Ok("'caught 'x' is not a number'".into()));
        assert!(matches!(syntax("def B():\n  return )\n"), Some((2, _))) && syntax("while True: pass").is_none());
    }

    #[test]
    #[ignore = "needs Python"]
    fn units_use_each_other() {
        let other = "shared = 1\nclass Box:\n    def __init__(self, n): self.n = n\ndef hello(x):\n    return 'hello ' + x\ndef read():\n    return shared\n";
        let u = "import Other\nfrom Other import Box\ndef f():\n    Other.shared = 5\n    import Late\n    return Other.hello('x') + str(Other.read()) + str(Box(3).n) + Late.name\n";
        assert_eq!(said(&[("U.py", u), ("Other.py", other), ("Late.py", "name = 'late'\ndef no(): pass\n")], vec![]), Ok("'hello x53late'".into()));
        // An object of Python goes through the others as it is.
        let files = [("U.sd", "uses P; function f; var o; begin o := P.Make(3); Result := P.Twice(o); end;"), ("P.py", "class Box:\n    def __init__(self, n): self.n = n\ndef Make(n):\n    return Box(n)\ndef Twice(b):\n    return b.n * 2\n")];
        assert_eq!(said(&files, vec![]), Ok("6".into()));
        // One calls the other from inside, in both directions.
        let files = [("U.py", "def f():\n    return Runner.CallMethod('D.Twice', 4)\ndef g(n):\n    return n * 2\n"), ("D.sd", "uses U; function Twice(n); begin Result := U.g(n) + 1; end;")];
        assert_eq!(said(&files, vec![]), Ok("9".into()));
    }

    #[test]
    #[ignore = "needs Python"]
    fn the_code_of_a_keyword_test() {
        let mut rt = runtime_of(&[("P.py", "a = 1\ndef two():\n    return 2\n")]);
        rt.project.unit_keys = HashMap::from([("k".to_string(), "P".to_string())]);
        let ask = |text: &str, whole| super::eval(&rt, text, whole).map(|v| format!("{v:?}")).map_err(|e| match e { Flow::Error(m) => m, other => format!("{other:?}") });
        assert_eq!(ask("P.a + P.two()", false), Ok("3".into()));
        assert_eq!(ask("n = 5\nLog.Message(n)", true), Ok("(empty)".into()));
        assert_eq!(ask("n + 1", false), Ok("6".into()));
        assert_eq!(ask("[aqHttpStatusCode.OK, Indicator.PushText('x'), Indicator.Text][::2]", false).map(|t| t.contains("200") && t.contains('x')), Ok(true));
        assert!(ask("1 +", false).unwrap_err().starts_with("SyntaxError") && ask("aqConvert.StrToInt('x')", false).unwrap_err() == "'x' is not a number");
        assert_eq!(super::variable(&rt, "p", "a", None).unwrap().text(), "1");
    }

    #[test]
    #[ignore = "needs Python"]
    fn it_is_stopped_and_cut() {
        assert!(py("def f():\n    try:\n        Runner.Stop()\n    except Exception:\n        pass\n    return 1\n").unwrap_err().starts_with("Stop"));
        let rt = runtime_of(&[("U.py", "def f():\n    while True: pass\ndef g():\n    return 1\n")]);
        rt.log.start("P", "T");
        rt.log.until.set(Some(std::time::Instant::now() + std::time::Duration::from_millis(500)));
        assert!(matches!(rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]), Err(Flow::Stop { .. })));
        rt.log.until.set(None);
        rt.log.start("P", "Other");
        assert_eq!(rt.call(&rt.find_routine(Some("u"), "g").unwrap(), vec![]).unwrap().text(), "1");
    }
}
