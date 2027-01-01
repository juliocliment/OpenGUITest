//! The scripts of JScript and VBScript, with the engines that Windows has for them. They see our objects as any other automation object.
//!
//! These engines do not say where they are while they run. With `--debug`, their code goes with a call before each statement (`stops.rs`).

use crate::absent::{asked, assigned};
use crate::com::{ComObject, OF_SCRIPT, from_variant, of_list, to_variant};
use crate::debug::{self, Next, Pause, Place, Shown};
use crate::host;
use crate::limit::{self, Running, Target};
use crate::runtime::Runtime;
use crate::syntax::Routine;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::languages::{Foreign, Language};
use openguitest_formats::members::{HELPERS, OBJECTS};
use openguitest_formats::stops;
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::Win32::Foundation::{DISP_E_EXCEPTION, DISP_E_MEMBERNOTFOUND, DISP_E_UNKNOWNNAME, E_NOTIMPL, TYPE_E_ELEMENTNOTFOUND};
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::Debug::ActiveScript::*;
use windows::Win32::System::Variant::*;
use windows::core::{BSTR, GUID, HSTRING, IUnknown, Interface, OutRef, PCWSTR, Ref, Result as Win, implement, w};

/// The functions that go without an object. Those that both languages already have, as `Trim` or `Date`, are theirs.
pub const FUNCTIONS: &[&str] = &[
    "Delay", "MkSet", "IntToStr", "FloatToStr", "VarToStr", "DateTimeToStr", "DateToStr", "TimeToStr", "StrToInt", "VarToInt", "StrToFloat", "VarToFloat", "VarToBool",
    "StrToDateTime", "StrToDate", "StrToTime", "SameText", "CompareText", "QuotedStr", "Trim", "UpperCase", "LowerCase", "Chr", "IntToHex", "Now", "Time", "VarType",
    "FileExists", "CreateVariantArray", "CreateVariantArray2", "CreateVariantArray3", "GetEnvironmentVariable",
];
/// What our own code asks for, besides: where it is, with `--debug`; whether two objects are the same one; and one of Windows by its name.
const OWN: &[&str] = &["$at", "$stops", "$in", "$out", "$code", "$put", "$bad", "$same", "$com"];
pub const CONSTANTS: &[&str] = &[
    "cmpEqual", "cmpNotEqual", "cmpGreater", "cmpLess", "cmpGreaterOrEqual", "cmpLessOrEqual", "cmpContains", "cmpNotContains", "cmpStartsWith", "cmpNotStartsWith", "cmpEndsWith", "cmpNotEndsWith", "cmpMatches", "cmpNotMatches", "cmpIn", "cmpNotIn", "skNoShift",
    "skShift", "skCtrl", "skAlt", "cbUnchecked", "cbChecked", "cbGrayed", "lmNone", "lmMessage", "lmWarning", "lmError", "pmLowest", "pmLower", "pmNormal", "pmHigher", "pmHighest",
    "spNone", "spNearestToCenter", "spLeftMost", "spRightMost", "spTopMost", "spBottomMost", "spLargest", "spSmallest", "toLeft", "toTop", "toRight", "toBottom",
    "clAqua", "clBlack", "clBlue", "clDkGray", "clFuchsia", "clGray", "clGreen", "clLime", "clLtGray", "clMaroon", "clNavy", "clOlive", "clPurple", "clRed", "clSilver", "clTeal", "clWhite", "clYellow",
    "lesCurrentProject", "lesCurrentTestItem", "lesFull", "lsHTML", "lsJUnit", "lsMHT", "lsPackedHTML", "lsXML", "lsZip", "HKEY_CLASSES_ROOT", "HKEY_CURRENT_USER", "HKEY_LOCAL_MACHINE", "HKEY_USERS", "HKEY_CURRENT_CONFIG", "AQRT_32_BIT", "AQRT_64_BIT",
    "vt_i2", "vt_i4", "vt_r4", "vt_r8", "vt_date", "vt_bstr", "vt_bool", "vt_b4", "vt_variant", "vt_i1", "vt_ui1", "vt_ui2", "vt_ui4", "vt_i8", "vt_ui8", "vt_int", "vt_uint", "vt_void", "vt_ptr", "vt_lpstr", "vt_lpwstr", "vt_b1", "vt_empty", "vt_cy", "vt_dispatch", "vt_error", "vt_hresult", "vt_clsid", "vt_b2", "vt_byref",
];
/// Besides those that the editor knows.
const OTHERS: &[&str] = &["Xml"];

pub fn objects() -> impl Iterator<Item = &'static str> {
    OBJECTS.iter().chain(HELPERS).map(|o| o.0).chain(OTHERS.iter().copied())
}

thread_local! {
    /// The project whose script is running: the engine does not carry anything of ours when it asks for a member.
    static RUNNING: Cell<*const Runtime> = const { Cell::new(std::ptr::null()) };
    static IN_JS: Cell<bool> = const { Cell::new(false) };
    /// What stops the run: a script that catches its errors must not go on.
    static STOPPED: RefCell<Option<Flow>> = const { RefCell::new(None) };
    /// The names that have been asked for. Its number is their place.
    static NAMES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// How many routines there were in progress when each script in progress was called.
    static BASES: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// A script of VBScript that is stopped.
    static STILL: RefCell<Option<Still>> = const { RefCell::new(None) };
    /// The units whose code is being read for the first time.
    static STARTING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// While it lives, what is called from a script is on top of it.
struct Called;

impl Called {
    fn new(rt: &Runtime) -> Called {
        BASES.with_borrow_mut(|b| b.push(rt.calls.borrow().len()));
        Called
    }
}

impl Drop for Called {
    fn drop(&mut self) {
        BASES.with_borrow_mut(Vec::pop);
    }
}

/// How many routines there were when the last script was called, itself included.
pub fn base() -> usize {
    BASES.with_borrow(|b| b.last().copied().unwrap_or(0))
}

/// The run is over: whoever called the script has to know.
pub fn stop(why: Flow) {
    STOPPED.set(Some(why));
    limit::soon();
}

pub fn has_stopped() -> bool {
    STOPPED.with_borrow(Option::is_some)
}

/// While it lives, the objects answer with this project.
pub struct Inside(*const Runtime, bool);

impl Inside {
    /// `js`: the script is of JavaScript, that does not understand the lists of Windows.
    pub fn new(rt: &Runtime, js: bool) -> Inside {
        Inside(RUNNING.replace(rt), IN_JS.replace(js))
    }
}

impl Drop for Inside {
    fn drop(&mut self) {
        RUNNING.set(self.0);
        IN_JS.set(self.1);
    }
}

pub struct Engine {
    script: IActiveScript,
    own: ComObject,
    said: Rc<RefCell<Option<(u32, String)>>>,
    /// The procedures of a script of VBScript that says where it is: the lines where each one begins and ends.
    procedures: Vec<(u32, u32, String)>,
}

impl Engine {
    /// The line that a script of VBScript has left.
    fn line(&self) -> Option<u32> {
        if self.procedures.is_empty() { None } else { self.own.get("$l", &[]).ok()?.to_int().ok()?.try_into().ok() }
    }

    fn target(&self) -> Target {
        Target::Script(self.script.as_raw() as usize)
    }

    /// Once it has run. Its time may be what has cut it, and then it does not work any more: another one takes its place, with its variables as at the beginning.
    fn after<T>(self: &Rc<Self>, rt: &Runtime, done: Res<T>) -> Res<T> {
        if done.is_err() && !has_stopped() && let Err(stop) = rt.over() {
            STOPPED.set(Some(stop));
        }
        if limit::was_cut() {
            rt.engines.borrow_mut().retain(|_, e| !Rc::ptr_eq(e, self));
            waste();
        }
        done
    }

    /// Some code apart, or what it is worth.
    fn parse(&self, text: &str, value: bool) -> Res<Value> {
        let text = HSTRING::from(text);
        let mut out = VARIANT::default();
        let flags = if value { SCRIPTTEXT_ISEXPRESSION } else { SCRIPTTEXT_ISVISIBLE };
        let done = unsafe {
            #[cfg(target_pointer_width = "64")]
            let parse = self.script.cast::<IActiveScriptParse64>();
            #[cfg(target_pointer_width = "32")]
            let parse = self.script.cast::<IActiveScriptParse32>();
            parse.and_then(|p| p.ParseScriptText(&text, PCWSTR::null(), None, PCWSTR::null(), 0, 1, flags, if value { &mut out } else { std::ptr::null_mut() }, std::ptr::null_mut()))
        };
        done.map(|_| read(&out)).map_err(|e| Flow::Error(e.message()))
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = unsafe { self.script.Close() };
    }
}

/// What stops the run, once.
pub fn stopped() -> Option<Flow> {
    STOPPED.take()
}

/// The engine of a unit. Its code runs the first time.
fn of_unit(rt: &Runtime, unit: &str, code: &Foreign) -> Res<Rc<Engine>> {
    let key = unit.to_lowercase();
    let known = rt.engines.borrow().get(&key).cloned();
    if let Some(e) = known {
        return Ok(e);
    }
    if STARTING.with_borrow(|s| s.contains(&key)) {
        return fail(format!("the code of {unit} is used before it has been read: two units use each other out of their routines"));
    }
    STARTING.with_borrow_mut(|s| s.push(key.clone()));
    let made = start(unit, code, rt.debug.is_some());
    STARTING.with_borrow_mut(Vec::pop);
    let e = Rc::new(made?);
    rt.engines.borrow_mut().insert(key, e.clone());
    Ok(e)
}

/// Runs a routine of another language: what it gives, and its parameters at the end.
pub fn call(rt: &Runtime, routine: &Routine, code: &Foreign, args: &[Value]) -> Res<(Value, Vec<Value>)> {
    watched(rt, &routine.unit, code.language)?;
    let _called = Called::new(rt);
    if code.language == Language::Python {
        return crate::python::call(rt, routine, args).map(|v| (v, args.to_vec()));
    }
    if code.language == Language::JavaScript {
        return crate::chakra::call(rt, routine, args).map(|v| (v, args.to_vec()));
    }
    named(rt, &routine.unit, code, &routine.name, args, &routine.params.iter().map(|p| p.by_ref).collect::<Vec<_>>())
}

/// Calls something of a unit of JScript or VBScript.
fn named(rt: &Runtime, unit: &str, code: &Foreign, name: &str, args: &[Value], by_ref: &[bool]) -> Res<(Value, Vec<Value>)> {
    let _inside = Inside::new(rt, false);
    let engine = of_unit(rt, unit, code)?;
    let running = Running::new(rt, engine.target());
    // It may be in the middle of something else.
    let line = engine.line();
    let done = engine.own.run(name, args, by_ref);
    if let Some(l) = line {
        let _ = engine.own.put("$l", &[], &Value::Int(l.into()));
    }
    drop(running);
    let done = engine.after(rt, done);
    let said = engine.said.take();
    if let Some(stop) = STOPPED.take() {
        if let Some(still) = STILL.take() {
            still.pause.asking(false);
            still.pause.end(rt);
        }
        return Err(stop);
    }
    done.map_err(|e| match (said, e) {
        (Some((line, text)), _) => located(rt, unit, line, text),
        (None, e) => e,
    })
}

/// How the scripts of JScript and JavaScript say which steps they answer: `Given("the form is open", function () { ... })`.
pub const ANSWERING: &str = r#"var $answers = [];
function Given(t, f) { $answers.push(["Given", t, f]); }
function When(t, f) { $answers.push(["When", t, f]); }
function Then(t, f) { $answers.push(["Then", t, f]); }
function Step(t, f) { $answers.push(["Step", t, f]); }
function BeforeFeature(f) { $answers.push(["BeforeFeature", "", f]); }
function AfterFeature(f) { $answers.push(["AfterFeature", "", f]); }
function BeforeScenario(f) { $answers.push(["BeforeScenario", "", f]); }
function AfterScenario(f) { $answers.push(["AfterScenario", "", f]); }
function $said() { var all = []; for (var i = 0; i < $answers.length; i++) all.push($answers[i][0] + "\u0001" + $answers[i][1]); return all.join("\u0002"); }
function $answer(i) { var a = []; for (var k = 1; k < arguments.length; k++) a.push(arguments[k]); return $answers[i][2].apply(null, a); }
"#;

/// Who answers a step.
#[derive(Clone)]
pub enum Answer {
    Routine { unit: String, routine: String },
    /// A function without a name: the unit where it is, and its place among those of its language or, in JScript, of its unit.
    Placed { unit: String, number: usize },
}

/// Whether a script may have some function that answers steps.
pub fn declares(code: &Foreign) -> bool {
    let python = code.language == Language::Python;
    openguitest_formats::gherkin::ANSWERS.iter().any(|(word, _)| {
        let word = if python { format!("@{}", word.to_lowercase()) } else { word.to_string() };
        code.text.match_indices(&word).any(|(i, w)| {
            let rest = code.text[i + w.len()..].trim_start_matches([' ', '\t']);
            rest.starts_with('(') || python && rest.starts_with(['\r', '\n', '#'])
        })
    })
}

/// The functions of a unit that answer steps: their word, their text and how to call each one. Its code runs, if it has not yet.
pub fn answers(rt: &Runtime, unit: &str, code: &Foreign) -> Res<Vec<(String, String, Answer)>> {
    watched(rt, unit, code.language)?;
    let _called = Called::new(rt);
    let said: Vec<(String, String)> = match code.language {
        Language::Python => match crate::python::answers(rt, unit)? {
            Value::List(all) => all.iter().filter_map(|v| if let Value::List(two) = v { Some((two.first()?.text(), two.get(1)?.text())) } else { None }).collect(),
            _ => vec![],
        },
        _ => {
            let own = if code.language == Language::JavaScript { crate::chakra::answers(rt, unit)? } else { named(rt, unit, code, "$said", &[], &[])?.0 };
            own.text().split('\u{2}').filter_map(|l| l.split_once('\u{1}')).map(|(a, b)| (a.into(), b.into())).collect()
        }
    };
    // Each unit of JScript has its own engine; those of the others are together.
    let first = if code.language == Language::JScript { 0 } else { rt.placed.borrow_mut().insert(code.language.name(), said.len()).unwrap_or(0) };
    Ok(said.into_iter().enumerate().skip(first).map(|(number, (word, text))| (word, text, Answer::Placed { unit: unit.into(), number })).collect())
}

/// Calls one of them.
pub fn answer(rt: &Runtime, who: &Answer, args: &[Value]) -> Res<Value> {
    let (unit, number) = match who {
        Answer::Routine { unit, routine } => {
            let r = rt.find_routine(Some(unit), routine).ok_or_else(|| Flow::Error(format!("{unit}.{routine} does not exist")))?;
            return rt.call(&r, args.to_vec());
        }
        Answer::Placed { unit, number } => (unit, *number),
    };
    let own = rt.project.units.get(&unit.to_lowercase()).cloned();
    let Some(code) = own.as_ref().and_then(|u| u.foreign.as_ref()) else { return fail(format!("'{unit}' is not a unit of this project")) };
    let calls = rt.calls.borrow().len();
    rt.calls.borrow_mut().push((format!("{unit}."), 0, vec![]));
    let called = Called::new(rt);
    let done = rt.within(false, || match code.language {
        Language::JavaScript => crate::chakra::answer(rt, number, args),
        Language::Python => crate::python::answer(rt, number, args),
        _ => named(rt, unit, code, "$answer", &[&[Value::Int(number as i64)], args].concat(), &[]).map(|r| r.0),
    });
    drop(called);
    rt.calls.borrow_mut().truncate(calls);
    done
}

/// What some code of a keyword test gives. It sees all the units of the project.
pub fn eval(rt: &Runtime, language: Language, text: &str, whole: bool) -> Res<Value> {
    watched(rt, "the test", language)?;
    if language == Language::JavaScript {
        return crate::chakra::eval(rt, text);
    }
    if language == Language::Python {
        return crate::python::eval(rt, text, whole);
    }
    let _inside = Inside::new(rt, false);
    let _spoken = Spoken::new(Some(language));
    let key = format!("*{}", language.name());
    let known = rt.engines.borrow().get(&key).cloned();
    let engine = match known {
        Some(e) => e,
        None => {
            // JScript does not say apart whether it is a value or some code: its own `eval` knows.
            let text = if language == Language::JScript { "function $eval($c) { return eval($c); }" } else { "" };
            let e = Rc::new(start("", &Foreign { language, text: text.into(), lines: vec![], names: vec![] }, false)?);
            rt.engines.borrow_mut().insert(key, e.clone());
            e
        }
    };
    let running = Running::new(rt, engine.target());
    let done = if language == Language::JScript { engine.own.run("$eval", &[Value::str(text)], &[]).map(|r| r.0) } else { engine.parse(text, !whole || only_a_call(text)) };
    drop(running);
    let done = engine.after(rt, done);
    let said = engine.said.take();
    match (stopped(), said) {
        (Some(stop), _) => Err(stop),
        // There is no place to say: the step is the place.
        (None, Some((_, text))) => fail(text),
        (None, None) => done,
    }
}

/// Whether some code of VBScript is one call and nothing else, `a.b(1, 2)`. As a line of a script it is an error, with its parentheses; in a step of TestComplete it is
/// an expression, and gives what the call returns.
fn only_a_call(text: &str) -> bool {
    let (text, mut depth, mut quoted, mut called) = (text.trim(), 0, false, false);
    for c in text.chars() {
        match c {
            '"' if depth > 0 => quoted = !quoted,
            '\r' | '\n' => return false,
            _ if quoted => {}
            '(' => (depth, called) = (depth + 1, true),
            ')' => depth -= 1,
            _ if depth > 0 || c.is_alphanumeric() || "._[]".contains(c) => {}
            _ => return false,
        }
    }
    called && depth == 0 && !quoted && text.ends_with(')')
}

/// It can make objects of Windows by itself, and nobody would look at what they do.
fn watched(rt: &Runtime, who: &str, language: Language) -> Res<()> {
    let away = &rt.config.settings.away;
    if away.network || away.files.is_some() {
        return fail(format!("{who}: the scripts of {} are not run when the tests must stay in this computer or write in a folder: they cannot be watched", language.name()));
    }
    Ok(())
}

/// An error with its place, unless it comes from a routine that already said it.
pub fn located(rt: &Runtime, unit: &str, line: u32, text: String) -> Flow {
    if text.contains(" [") {
        return Flow::Error(text);
    }
    Flow::Error(format!("{text} [{unit}.{}:{line}]", routine_with(rt, unit, line).unwrap_or_default()))
}

/// What a script has that its language does not understand, with its line. Nothing of it runs.
pub fn syntax(language: Language, text: &str) -> Option<(u32, String)> {
    match language {
        Language::JavaScript => return crate::chakra::syntax(text),
        Language::Python => return crate::python::syntax(text),
        _ => {}
    }
    let said = Rc::new(RefCell::new(None));
    let read = || -> Win<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let script = made(language)?;
            let globals: IDispatch = Bridge { what: What::Globals { unit: String::new(), exact: true } }.into();
            let site: IActiveScriptSite = Site { globals: globals.cast()?, said: said.clone() }.into();
            script.SetScriptSite(&site)?;
            #[cfg(target_pointer_width = "64")]
            let parse: IActiveScriptParse64 = script.cast()?;
            #[cfg(target_pointer_width = "32")]
            let parse: IActiveScriptParse32 = script.cast()?;
            parse.InitNew()?;
            // It has not been started: the code only waits.
            let _ = parse.ParseScriptText(&HSTRING::from(text), PCWSTR::null(), None, PCWSTR::null(), 0, 1, SCRIPTTEXT_ISVISIBLE, std::ptr::null_mut(), std::ptr::null_mut());
            script.Close()
        }
    };
    let _ = read();
    said.take()
}

/// An engine of Windows. That of JScript is used as TestComplete does, with what it has since its version 5.8: `JSON`, and the kind of an error in its text.
fn made(language: Language) -> Win<IActiveScript> {
    unsafe {
        let script: IActiveScript = CoCreateInstance(&CLSIDFromProgID(&HSTRING::from(language.name()))?, None, CLSCTX_INPROC_SERVER)?;
        if language == Language::JScript {
            let version = VARIANT::from(SCRIPTLANGUAGEVERSION_5_8.0);
            script.cast::<IActiveScriptProperty>()?.SetProperty(SCRIPTPROP_INVOKEVERSIONING, std::ptr::null(), &version)?;
        }
        Ok(script)
    }
}

/// Windows also cuts the next script that begins after one that has been cut, whatever it is: one that does nothing, and that nobody watches.
fn waste() {
    let nothing = Foreign { language: Language::JScript, text: "0".into(), lines: vec![], names: vec![] };
    let stop = STOPPED.take();
    let _nobody = Inside(RUNNING.replace(std::ptr::null()), IN_JS.get());
    let _ = (0..4).any(|_| begin("", &nothing, false).is_ok());
    STOPPED.set(stop);
}

/// A new engine with some code. The time of the test may be over meanwhile, more so in a slow computer: it is not an error of the script.
fn start(unit: &str, code: &Foreign, marked: bool) -> Res<Engine> {
    let made = begin(unit, code, marked);
    let over = if made.is_err() { running(|rt| rt.over().err()) } else { None };
    if limit::was_cut() {
        waste();
    }
    match over {
        Some(stop) => Err(stop),
        None => made,
    }
}

fn begin(unit: &str, code: &Foreign, marked: bool) -> Res<Engine> {
    let name = code.language.name();
    let said = Rc::new(RefCell::new(None));
    let known = |name: &str| code.names.iter().any(|n| n.eq_ignore_ascii_case(name)) || running(|rt| Some(rt.project.units.values().any(|u| u.routines.iter().any(|r| r.name.eq_ignore_ascii_case(name))))).unwrap_or(false);
    let (marked, procedures) = match code.language {
        Language::VBScript if !marked && !unit.is_empty() => {
            let (text, all) = stops::traced(&code.text, known);
            (Some(text), all)
        }
        _ => (marked.then(|| stops::marked(code.language, unit, &code.text)), vec![]),
    };
    let marked = marked.filter(|t| syntax(code.language, t).is_none());
    let procedures = if marked.is_some() { procedures } else { vec![] };
    let made = || -> Win<Engine> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let script = self::made(code.language)?;
            let globals: IDispatch = Bridge { what: What::Globals { unit: unit.to_lowercase(), exact: code.language != Language::VBScript } }.into();
            let site: IActiveScriptSite = Site { globals: globals.cast()?, said: said.clone() }.into();
            script.SetScriptSite(&site)?;
            let own = HSTRING::from("OpenGUITest");
            #[cfg(target_pointer_width = "64")]
            let parse: IActiveScriptParse64 = script.cast()?;
            #[cfg(target_pointer_width = "32")]
            let parse: IActiveScriptParse32 = script.cast()?;
            parse.InitNew()?;
            script.AddNamedItem(PCWSTR(own.as_ptr()), SCRIPTITEM_ISVISIBLE | SCRIPTITEM_GLOBALMEMBERS)?;
            // By their own name: `Log` is also a function of VBScript, and only this goes before it.
            for name in objects() {
                script.AddNamedItem(&HSTRING::from(name), SCRIPTITEM_ISVISIBLE)?;
            }
            if code.language == Language::JScript && declares(code) {
                parse.ParseScriptText(&HSTRING::from(ANSWERING), PCWSTR::null(), None, PCWSTR::null(), 0, 1, SCRIPTTEXT_ISVISIBLE, std::ptr::null_mut(), std::ptr::null_mut())?;
            }
            if !procedures.is_empty() {
                // Apart, for one that has `Option Explicit`.
                parse.ParseScriptText(w!("Dim [$l]"), PCWSTR::null(), None, PCWSTR::null(), 0, 1, SCRIPTTEXT_ISVISIBLE, std::ptr::null_mut(), std::ptr::null_mut())?;
            }
            let text = HSTRING::from(marked.as_deref().unwrap_or(&code.text));
            parse.ParseScriptText(PCWSTR(text.as_ptr()), PCWSTR::null(), None, PCWSTR::null(), 0, 1, SCRIPTTEXT_ISVISIBLE, std::ptr::null_mut(), std::ptr::null_mut())?;
            if marked.is_some() && code.language == Language::JScript {
                parse.ParseScriptText(&HSTRING::from(WALK), PCWSTR::null(), None, PCWSTR::null(), 0, 1, SCRIPTTEXT_ISVISIBLE, std::ptr::null_mut(), std::ptr::null_mut())?;
            }
            // What is out of its routines runs now.
            let runs = running(|rt| Some(Running::new(rt, Target::Script(script.as_raw() as usize))));
            let started = script.SetScriptState(SCRIPTSTATE_CONNECTED);
            drop(runs);
            started?;
            let own = ComObject::new(script.GetScriptDispatch(PCWSTR::null())?, unit);
            Ok(Engine { script, own, said: said.clone(), procedures: procedures.clone() })
        }
    };
    let made = made();
    if let Some(stop) = STOPPED.take() {
        return Err(stop);
    }
    match (made, said.take()) {
        (_, Some((line, text))) => fail(if text.contains(" [") { text } else { format!("{text} [{unit}.:{line}]") }),
        (Ok(e), None) => Ok(e),
        (Err(e), None) => fail(format!("Windows cannot run the scripts of {name}: {}", e.message())),
    }
}

/// What the engine asks for: where our names are, and whom to tell the errors.
#[implement(IActiveScriptSite)]
struct Site {
    globals: IUnknown,
    said: Rc<RefCell<Option<(u32, String)>>>,
}

impl IActiveScriptSite_Impl for Site_Impl {
    fn GetLCID(&self) -> Win<u32> {
        Err(E_NOTIMPL.into())
    }
    fn GetItemInfo(&self, name: &PCWSTR, what: u32, item: OutRef<IUnknown>, _type: OutRef<ITypeInfo>) -> Win<()> {
        if what & SCRIPTINFO_IUNKNOWN == 0 {
            return Err(TYPE_E_ELEMENTNOTFOUND.into());
        }
        let name = unsafe { name.to_string() }.map_err(|_| TYPE_E_ELEMENTNOTFOUND)?;
        item.write(Some(match host::global(&name.to_lowercase()) {
            Some(Value::Obj(o)) => IDispatch::from(Bridge { what: What::Object(o) }).cast()?,
            _ => self.globals.clone(),
        }))
    }
    fn GetDocVersionString(&self) -> Win<BSTR> {
        Err(E_NOTIMPL.into())
    }
    fn OnScriptTerminate(&self, _result: *const VARIANT, _info: *const EXCEPINFO) -> Win<()> {
        Ok(())
    }
    fn OnStateChange(&self, _state: SCRIPTSTATE) -> Win<()> {
        Ok(())
    }
    fn OnScriptError(&self, error: Ref<IActiveScriptError>) -> Win<()> {
        let error = error.ok()?;
        let (mut info, mut line) = (EXCEPINFO::default(), 0);
        unsafe {
            error.GetExceptionInfo(&mut info)?;
            let _ = error.GetSourcePosition(std::ptr::null_mut(), &mut line, std::ptr::null_mut());
            let text = ManuallyDrop::take(&mut info.bstrDescription).to_string();
            drop((ManuallyDrop::take(&mut info.bstrSource), ManuallyDrop::take(&mut info.bstrHelpFile)));
            // The first one is the one that matters.
            self.said.borrow_mut().get_or_insert((line, if text.is_empty() { format!("error {:08X}", info.scode) } else { text }));
        }
        Ok(())
    }
    fn OnEnterScript(&self) -> Win<()> {
        Ok(())
    }
    fn OnLeaveScript(&self) -> Win<()> {
        Ok(())
    }
}

pub enum What {
    Object(Rc<dyn Object>),
    /// What is written without an object. JScript tells capitals apart.
    Globals { unit: String, exact: bool },
    /// Another unit of the project.
    Unit(String),
}

/// One of our objects, for the engine.
#[implement(IDispatch)]
pub struct Bridge {
    pub what: What,
}

/// The first number of a name: the lowest ones mean something else.
const FIRST: i32 = 1000;

impl IDispatch_Impl for Bridge_Impl {
    fn GetTypeInfoCount(&self) -> Win<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _which: u32, _lcid: u32) -> Win<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }
    fn GetIDsOfNames(&self, _: *const GUID, names: *const PCWSTR, count: u32, _: u32, ids: *mut i32) -> Win<()> {
        // Only the member: ours have no names for their parameters.
        if count != 1 || names.is_null() || ids.is_null() {
            return Err(DISP_E_UNKNOWNNAME.into());
        }
        let name = unsafe { (*names).to_string() }.map_err(|_| DISP_E_UNKNOWNNAME)?;
        if !self.what.has(&name) {
            return Err(DISP_E_UNKNOWNNAME.into());
        }
        let place = NAMES.with_borrow_mut(|all| all.iter().position(|n| *n == name).unwrap_or_else(|| {
            all.push(name);
            all.len() - 1
        }));
        unsafe { *ids = FIRST + place as i32 };
        Ok(())
    }
    fn Invoke(&self, id: i32, _: *const GUID, _: u32, flags: DISPATCH_FLAGS, params: *const DISPPARAMS, result: *mut VARIANT, info: *mut EXCEPINFO, _: *mut u32) -> Win<()> {
        let rt = RUNNING.get();
        if rt.is_null() || params.is_null() {
            return Err(DISP_E_MEMBERNOTFOUND.into());
        }
        // `Inside` is only made with a reference that lives longer than itself.
        let rt = unsafe { &*rt };
        // They come in the opposite order.
        let given = unsafe { &*params };
        let mut args: Vec<Value> = (0..given.cArgs as usize).rev().map(|i| read(unsafe { &*given.rgvarg.add(i) })).collect();
        let name = (id >= FIRST).then(|| NAMES.with_borrow(|n| n.get((id - FIRST) as usize).cloned())).flatten();
        // What a value of Windows loses here: VBScript has whole numbers of 16 bits and amounts.
        let kind = match &self.what {
            What::Object(o) if args.len() == 1 && name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("GetVarType")) && o.describe().eq_ignore_ascii_case("aqObject") => small_kind(unsafe { &*given.rgvarg }),
            _ => None,
        };
        let done = if has_stopped() { fail("the run is over") } else if let Some(k) = kind { Ok(Value::Int(k.into())) } else { rt.between().and_then(|_| self.what.invoke(rt, name.as_deref(), &mut args, flags)) };
        // Those that a routine has changed, in the variables of who called it.
        for (i, v) in args.iter().rev().enumerate().filter(|_| matches!(self.what, What::Unit(_) | What::Globals { .. }) || name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("CallMethod"))) {
            unsafe {
                let to = &*(*given.rgvarg.add(i)).Anonymous.Anonymous;
                if i < given.cArgs as usize && to.vt.0 == VT_BYREF.0 | VT_VARIANT.0 && !unchanged(&read(&*given.rgvarg.add(i)), v) {
                    *to.Anonymous.pvarVal = give(v);
                }
            }
        }
        // And what a function of .NET or of a library gives by reference, that only VBScript asks for.
        for (at, v) in rt.given_back.take() {
            if let Some(i) = (given.cArgs as usize).checked_sub(at + 1).filter(|_| matches!(self.what, What::Object(_))) {
                unsafe {
                    let to = &*(*given.rgvarg.add(i)).Anonymous.Anonymous;
                    if to.vt.0 == VT_BYREF.0 | VT_VARIANT.0 {
                        *to.Anonymous.pvarVal = give(&v);
                    }
                }
            }
        }
        match done {
            Ok(v) => {
                if !result.is_null() {
                    let own = Some(&v).filter(|v| IN_JS.get() && matches!(v, Value::List(_) | Value::Obj(_) | Value::Date(_))).and_then(|v| crate::chakra::for_script(rt, v));
                    let amount = || match (&v, &self.what, name.as_deref()) {
                        (Value::Float(n), What::Object(o), Some(f)) if f.eq_ignore_ascii_case("StrToCurrency") && !IN_JS.get() && o.describe().eq_ignore_ascii_case("aqConvert") => crate::com::amount(*n),
                        _ => None,
                    };
                    unsafe { result.write(own.or_else(amount).unwrap_or_else(|| give(&v))) };
                }
                Ok(())
            }
            Err(e) => {
                let text = match e {
                    Flow::Error(m) => m,
                    other => {
                        stop(other);
                        "the run is over".into()
                    }
                };
                if !info.is_null() {
                    let said = EXCEPINFO { bstrSource: ManuallyDrop::new("OpenGUITest".into()), bstrDescription: ManuallyDrop::new(BSTR::from(text)), scode: DISP_E_EXCEPTION.0, ..Default::default() };
                    unsafe { info.write(said) };
                }
                Err(DISP_E_EXCEPTION.into())
            }
        }
    }
}

/// The kind of a value of Windows, when it is one that ours do not have: a whole number of 8 or 16 bits, a decimal of 32, or an amount.
fn small_kind(v: &VARIANT) -> Option<u16> {
    unsafe {
        let a = &*v.Anonymous.Anonymous;
        if a.vt.0 == VT_BYREF.0 | VT_VARIANT.0 {
            return small_kind(&*a.Anonymous.pvarVal);
        }
        [VT_I2, VT_R4, VT_CY, VT_UI1].contains(&a.vt).then_some(a.vt.0)
    }
}

/// Whether a routine has left a parameter as it was: only what changes is written.
fn unchanged(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Obj(a), Value::Obj(b)) => Rc::ptr_eq(a, b),
        (Value::List(a), Value::List(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| unchanged(a, b)),
        _ => std::mem::discriminant(a) == std::mem::discriminant(b) && a.same(b),
    }
}

thread_local! {
    /// The language of the routine, or of the code of a keyword test, that is running.
    static SPOKEN: Cell<Option<Language>> = const { Cell::new(None) };
}

/// Puts again the one that there was.
pub struct Spoken { before: Option<Language>, _caller: host::Caller }

impl Spoken {
    /// What runs now is of another language; without one, of DelphiScript or a step.
    pub fn new(language: Option<Language>) -> Spoken {
        Spoken { before: SPOKEN.replace(language), _caller: host::Caller::new(language) }
    }
}

impl Drop for Spoken {
    fn drop(&mut self) {
        SPOKEN.set(self.before);
    }
}

/// The language that asks for something: a project only has one.
fn spoken(rt: &Runtime) -> Language {
    if IN_JS.get() {
        return Language::JavaScript;
    }
    SPOKEN.get().or_else(|| rt.project.units.values().find_map(|u| u.foreign.as_ref()).map(|f| f.language)).unwrap_or(Language::JScript)
}

/// The unit that has a name among those that another one uses: what is asked for without saying whose it is.
fn owner(rt: &Runtime, unit: &str, name: &str, exact: bool) -> Option<String> {
    let same = |n: &str| if exact { n == name } else { n.eq_ignore_ascii_case(name) };
    rt.project.units.get(unit)?.uses.iter().map(|u| u.to_lowercase()).find(|u| {
        rt.project.units.get(u).is_some_and(|u| u.routines.iter().any(|r| same(&r.name)) || u.foreign.as_ref().is_some_and(|f| f.names.iter().any(|n| same(n))))
    })
}

impl What {
    /// Of an object, nobody knows until it is asked for.
    fn has(&self, name: &str) -> bool {
        match self {
            // JavaScript asks for these by itself, to make a text or a number of it.
            What::Object(_) => !name.starts_with("Symbol."),
            What::Unit(unit) => running(|rt| {
                let Some(u) = rt.project.units.get(unit) else { return false };
                match &u.foreign {
                    None => rt.find_routine(Some(unit), name).is_some(),
                    // Only VBScript does not tell capitals apart.
                    Some(f) => f.language == Language::JavaScript || {
                        let same = |n: &str| if f.language == Language::VBScript { n.eq_ignore_ascii_case(name) } else { n == name };
                        f.names.iter().any(|n| same(n)) || u.routines.iter().any(|r| same(&r.name))
                    },
                }
            }),
            What::Globals { unit, exact } => {
                let same = |n: &str| if *exact { n == name } else { n.eq_ignore_ascii_case(name) };
                [FUNCTIONS, CONSTANTS, OWN].iter().any(|l| l.iter().any(|n| same(n)))
                    || running(|rt| match rt.project.units.get(unit) {
                        Some(u) => u.uses.iter().any(|n| same(n) && rt.project.units.contains_key(&n.to_lowercase()))
                            || u.routines.first().map(|r| &r.unit).is_some_and(|n| same(n)) || owner(rt, unit, name, *exact).is_some(),
                        // The code of a keyword test.
                        None => rt.project.units.contains_key(&name.to_lowercase()),
                    })
            }
        }
    }

    /// The arguments are left as the routine leaves them.
    pub fn invoke(&self, rt: &Runtime, name: Option<&str>, args: &mut Vec<Value>, flags: DISPATCH_FLAGS) -> Res<Value> {
        let puts = flags.contains(DISPATCH_PROPERTYPUT) || flags.contains(DISPATCH_PROPERTYPUTREF);
        match (self, name) {
            // How JavaScript reads and writes a property that has parameters: `list.$set("Item", 1, value)`.
            (What::Object(o), Some("$get" | "$set")) if !args.is_empty() => {
                let own = args.remove(0).text();
                if name == Some("$get") {
                    return asked(rt, o, &own, args);
                }
                let value = args.pop().unwrap_or(Value::Empty);
                assigned(rt, o, &own, args, value).map(|_| Value::Empty)
            }
            (What::Object(o), _) if puts => {
                let value = args.pop().unwrap_or(Value::Empty);
                assigned(rt, o, name.unwrap_or("Item"), args, value).map(|_| Value::Empty)
            }
            (What::Object(o), None) if args.is_empty() && o.is_absent() => Ok(Value::Empty),
            // As a text or as a number.
            (What::Object(o), None) if args.is_empty() => Ok(Value::str(o.describe())),
            (What::Object(o), Some(n)) if n.eq_ignore_ascii_case("CallMethod") && o.describe() == "runner" => {
                let (v, after) = host::call_method(rt, args)?;
                args.splice(1.., after);
                Ok(v)
            }
            (What::Object(o), n) => {
                let _caller = host::Caller::new(Some(spoken(rt)));
                asked(rt, o, n.unwrap_or("Item"), args)
            }
            (What::Unit(unit), Some(n)) => {
                if let Some(r) = rt.find_routine(Some(unit), n).filter(|_| !puts) {
                    let (v, after) = rt.call_ref(&r, args.clone())?;
                    after.into_iter().zip(args.iter_mut()).for_each(|(v, a)| *a = v);
                    return Ok(v);
                }
                let value = if puts { args.pop() } else { None };
                variable(rt, unit, n, value.as_ref())
            }
            (What::Globals { unit, exact }, Some(n)) => {
                let key = n.to_lowercase();
                if let Some(of) = owner(rt, unit, n, *exact) {
                    return What::Unit(of).invoke(rt, name, args, flags);
                }
                if puts {
                    return fail(format!("'{n}' cannot be assigned"));
                }
                if rt.project.units.contains_key(&key) {
                    return Ok(Value::obj(OtherUnit(key)));
                }
                if key.starts_with('$') {
                    return own(rt, &key, args);
                }
                if let ("inttostr", [Value::Float(n)]) = (key.as_str(), &args[..]) {
                    return Ok(Value::str((n.round_ties_even() as i64).to_string()));
                }
                // A number with a bit for each one: a list of ours means nothing to them.
                if key == "mkset" {
                    return args.iter().try_fold(0, |all, a| Ok(all | 1i64.checked_shl(a.to_int()? as u32 & 0xff).unwrap_or(0))).map(Value::Int);
                }
                if let Some(v) = host::constant(&key) {
                    return Ok(v);
                }
                host::function(rt, &key, args).unwrap_or_else(|| fail(format!("'{n}' does not exist")))
            }
            (_, None) => fail("there is nothing to read there"),
        }
    }
}

/// A variable of a unit, or another value for it.
fn variable(rt: &Runtime, unit: &str, name: &str, value: Option<&Value>) -> Res<Value> {
    let Some(u) = rt.project.units.get(unit).cloned() else { return fail(format!("'{unit}' is not a unit of this project")) };
    let known = |f: &&Foreign| f.names.iter().any(|n| n.eq_ignore_ascii_case(name));
    let Some(code) = u.foreign.as_ref().filter(known) else { return fail(format!("'{name}' is not a routine of {unit}")) };
    match code.language {
        Language::JavaScript => crate::chakra::variable(rt, unit, name, value),
        Language::Python => crate::python::variable(rt, unit, name, value),
        _ => {
            let engine = of_unit(rt, u.routines.first().map_or(unit, |r| &r.unit), code)?;
            match value {
                Some(v) => engine.own.put(name, &[], v).map(|_| Value::Empty),
                None => engine.own.get(name, &[]),
            }
        }
    }
}

/// What only our own code asks for.
fn own(rt: &Runtime, name: &str, args: &[Value]) -> Res<Value> {
    match (name, args) {
        // Each date is another object.
        ("$same", [a, b]) => Ok(Value::Bool(!matches!(a, Value::Date(_)) && a.same(b))),
        ("$com", [name]) => ComObject::create(&name.text()).map(Value::obj),
        ("$at", [unit, line, rest @ ..]) => {
            let (unit, line) = (unit.text(), line.to_int()? as u32);
            match rest {
                [] => basic_at(rt, &unit, line),
                [ask, function @ ..] => script_at(rt, &unit, line, ask, function.first()).map(|_| Value::Empty),
            }
        }
        // JavaScript asks before saying where it comes from, that takes longer.
        ("$stops", [unit, line]) => {
            let (unit, line) = (unit.text(), line.to_int()? as u32);
            arrives(rt, &unit, line);
            Ok(Value::Bool(debug::may_stop(rt, &Place::Line(unit.to_lowercase(), line))))
        }
        ("$in", [name, line]) => {
            // Who calls it, that has not said where it was; the first one has been called from out of the script.
            let entry = |c: &(String, u32, Vec<Value>)| c.1 == 0 && c.0.split_once('.').is_some_and(|c| c.1.eq_ignore_ascii_case(&name.text()));
            let first = { let calls = rt.calls.borrow(); calls.len() == base() && calls.last().is_some_and(entry) };
            if !first {
                here_at(rt, u32::try_from(line.to_int()?).unwrap_or(0));
            }
            own(rt, "$in", &args[..1])
        }
        ("$in", [name]) => {
            let base = base();
            let mut calls = rt.calls.borrow_mut();
            let unit = calls.last().and_then(|c| c.0.split_once('.')).map(|c| c.0.to_string()).unwrap_or_default();
            let own = format!("{unit}.{}", name.text());
            // The first one was already there: it is the one that was called from out of the script.
            if !(calls.len() == base && calls.last().is_some_and(|c| c.1 == 0 && c.0.eq_ignore_ascii_case(&own))) {
                calls.push((own, 0, vec![]));
            }
            Ok(Value::Empty)
        }
        ("$out", _) => {
            let base = base();
            let mut calls = rt.calls.borrow_mut();
            if calls.len() > base {
                calls.pop();
            }
            // Where who called it was.
            Ok(Value::Int(calls.last().map_or(0, |c| c.1.into())))
        }
        ("$code", _) => Ok(Value::str(STILL.with_borrow(|s| s.as_ref().map_or_else(String::new, |s| s.code.clone())))),
        ("$put" | "$bad", [i, v]) => {
            let v = if name == "$put" { Ok(v.clone()) } else { fail(v.text()) };
            STILL.with_borrow_mut(|s| s.iter_mut().for_each(|s| drop(s.got.insert(i.to_int().unwrap_or(-1), v.clone()))));
            Ok(Value::Empty)
        }
        _ => fail(format!("'{name}' does not exist")),
    }
}

/// Where the last routine is. Those that a script calls inside of itself are only known when it stops: until then, it is where it called them.
fn arrives(rt: &Runtime, unit: &str, line: u32) {
    if let Some(last) = rt.calls.borrow_mut().last_mut().filter(|c| c.0.eq_ignore_ascii_case(&routine_at(rt, unit, line))) {
        last.1 = line;
    }
}

/// Where a script of VBScript is now, when it is what runs: it does not say it until somebody asks.
pub fn here(rt: &Runtime) {
    let line = in_progress(rt).and_then(|e| e.line());
    here_at(rt, line.unwrap_or(0));
}

/// The engine of the last routine.
fn in_progress(rt: &Runtime) -> Option<Rc<Engine>> {
    let unit = rt.calls.borrow().last()?.0.split('.').next()?.to_lowercase();
    rt.engines.borrow().get(&unit).filter(|e| !e.procedures.is_empty()).cloned()
}

fn here_at(rt: &Runtime, line: u32) {
    let Some(engine) = in_progress(rt) else { return };
    let Some((.., name)) = engine.procedures.iter().find(|p| (p.0..=p.1).contains(&line)) else { return };
    let from = base().saturating_sub(1);
    let mut calls = rt.calls.borrow_mut();
    // One that ended with an error that somebody caught did not say that it was over.
    let own = |c: &(String, u32, Vec<Value>)| c.0.split_once('.').is_some_and(|c| c.1.eq_ignore_ascii_case(name));
    if let Some(i) = calls.iter().rposition(own).filter(|i| *i >= from) {
        calls.truncate(i + 1);
        calls[i].1 = line;
    }
}

/// The routine that has a line.
fn routine_at(rt: &Runtime, unit: &str, line: u32) -> String {
    format!("{unit}.{}", routine_with(rt, unit, line).unwrap_or_default())
}

fn routine_with(rt: &Runtime, unit: &str, line: u32) -> Option<String> {
    let u = rt.project.units.get(&unit.to_lowercase())?;
    let code = u.foreign.as_ref()?;
    let i = code.lines.iter().rposition(|l| *l <= line)?;
    // A function that answers a step is not in the routine before it.
    let from = code.lines[i] as usize;
    let apart = code.language != Language::Python && code.text.lines().skip(from).take((line as usize).saturating_sub(from)).any(|l| !l.starts_with([' ', '\t']) && openguitest_formats::gherkin::begins(l));
    if apart { None } else { Some(u.routines.get(i)?.name.clone()) }
}

fn text_of(rt: &Runtime, unit: &str) -> Option<(Language, String)> {
    rt.project.units.get(&unit.to_lowercase())?.foreign.as_ref().map(|f| (f.language, f.text.clone()))
}

/// Before a statement of JavaScript or JScript. `ask` calculates there whatever it is given, and `function` is the one that has it.
fn script_at(rt: &Runtime, unit: &str, line: u32, ask: &Value, function: Option<&Value>) -> Res<()> {
    let at = Place::Line(unit.to_lowercase(), line);
    if !debug::may_stop(rt, &at) {
        arrives(rt, unit, line);
        return Ok(());
    }
    let Value::Obj(ask) = ask else { return Ok(()) };
    let ask = |code: &str| ask.as_any().downcast_ref::<ComObject>().map_or_else(|| fail("it cannot be calculated there"), |f| f.apply(&[Value::str(code)]));
    let Some((language, text)) = text_of(rt, unit) else { return Ok(()) };
    // The functions that call each other inside of the script are only known by it: from the last one to the first.
    let said = match function {
        Some(f) if language == Language::JavaScript => Ok(f.clone()),
        // While the unit is still being read there is nobody to ask.
        Some(f) => rt.engines.borrow().get(&unit.to_lowercase()).cloned().map_or(Ok(Value::Empty), |e| e.own.run("$walk", &[f.clone()], &[]).map(|r| r.0)),
        None => Ok(Value::Empty),
    };
    let said = said.unwrap_or(Value::Empty).text();
    let mut inside: Vec<(String, u32)> = if language == Language::JavaScript {
        // `at name (Unit:3:5)`
        said.lines().filter_map(crate::chakra::place_of).filter(|p| rt.project.units.contains_key(&p.0.to_lowercase())).map(|(u, l)| (routine_at(rt, &u, l), l)).collect()
    } else {
        // Without ours.
        said.split('|').filter(|n| !n.is_empty() && !n.starts_with('$')).map(|n| (format!("{unit}.{}", n.trim_start_matches('?')), 0)).collect()
    };
    inside.reverse();
    let base = base();
    {
        let mut calls = rt.calls.borrow_mut();
        if language == Language::JavaScript {
            // The engine also counts the ones that called this script, that are already there.
            let before = calls[..base.saturating_sub(1).min(calls.len())].iter().filter(|c| c.0.split('.').next().and_then(|u| rt.project.units.get(&u.to_lowercase()))
                .is_some_and(|u| u.foreign.as_ref().is_some_and(|f| f.language == Language::JavaScript))).count();
            inside.drain(..before.min(inside.len()));
        }
        let from = base.min(calls.len());
        let known = calls.split_off(from);
        if let (Some(entry), Some((_, l @ 1..))) = (calls.last_mut(), inside.first()) {
            entry.1 = *l;
        }
        for (i, (name, l)) in inside.into_iter().skip(1).enumerate() {
            // The lines that were seen when each one went by.
            let seen = known.get(i).filter(|k| k.0 == name).map_or(0, |k| k.1);
            calls.push((name, if l == 0 { seen } else { l }, vec![]));
        }
        // The code of a unit that runs before any routine has none.
        if let Some(last) = calls.last_mut() {
            last.1 = line;
        }
    }
    let mut here = Here { rt, names: stops::names_at(language, &text, line), ask: &ask };
    limit::counts(rt, false);
    let done = debug::before(rt, || at, false, &mut here);
    limit::counts(rt, true);
    done
}

/// The names of the functions that called one, with JScript.
const WALK: &str = "function $walk($f){var $o='',$n=0;while($f&&$n++<60){var $m=/function\\s+([\\w$]+)/.exec(String($f).substr(0,200));$o+=($m?$m[1]:'?')+'|';var $c=$f.caller;if($c==$f)break;$f=$c}return $o}";

/// A script of JavaScript or JScript where it stops.
struct Here<'a> {
    rt: &'a Runtime,
    names: Vec<String>,
    ask: &'a dyn Fn(&str) -> Res<Value>,
}

impl Here<'_> {
    fn known(&self, name: &str) -> Option<Value> {
        // One that has not been declared yet cannot even be looked at.
        (self.ask)(name).ok()
    }
}

/// The value of a variable of a script, as a text that says something.
fn seen(name: &str, v: &Value, whole: impl FnOnce() -> Option<Value>) -> Shown {
    let mut out = debug::shown("local", name, v);
    if let Value::Obj(o) = v && o.as_any().is::<ComObject>() && let Some(Value::Str(t)) = whole() {
        out.value = t.chars().take(2000).collect();
    }
    out
}

impl debug::Scope for Here<'_> {
    fn values(&self) -> Vec<Shown> {
        let mut out: Vec<Shown> = self.names.iter().filter_map(|n| Some(seen(n, &self.known(n)?, || self.known(&format!("typeof {n}=='function'?String({n}):JSON.stringify({n})"))))).collect();
        out.extend(self.rt.project_values());
        out
    }
    fn set(&mut self, scope: &str, name: &str, text: &str) -> Result<(), String> {
        if scope != "local" {
            return self.rt.set_shown(scope, name, text);
        }
        let now = self.known(name).ok_or("that variable is no longer there")?;
        let value = match debug::typed(&now, text)? {
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(n) => n.to_string(),
            other => serde_json::Value::from(other.text()).to_string(),
        };
        (self.ask)(&format!("{name}={value}")).map(|_| ()).map_err(|e| if let Flow::Error(m) = e { m } else { "it is over".into() })
    }
    fn eval(&mut self, code: &str) -> Res<Value> {
        (self.ask)(code)
    }
}

/// A script of VBScript that is stopped: what is calculated there is done by the script itself, between one call and the next one.
struct Still {
    pause: Pause,
    names: Vec<String>,
    watched: Vec<String>,
    /// What the script has to do, and what came out of each thing.
    code: String,
    got: std::collections::HashMap<i64, Res<Value>>,
    /// The code or the variable that was asked for.
    doing: Option<(String, bool)>,
    /// The condition that it is calculating, to know whether it stops.
    when: Option<String>,
}

impl Still {
    /// What it has to be asked before stopping.
    fn wonder(&mut self, code: String) {
        self.code = format!("On Error Resume Next{}", question(0, &code, true));
        self.got.clear();
        self.when = Some(code);
        self.pause.asking(true);
    }

    /// The values of everything that is shown.
    fn look(&mut self) {
        self.watched = self.pause.watched();
        let all = self.names.iter().map(|n| (n.clone(), false)).chain(self.watched.iter().map(|w| (w.clone(), true)));
        self.code = "On Error Resume Next".into();
        all.enumerate().for_each(|(i, (code, apart))| self.code += &question(i as i64, &code, apart));
        self.got.clear();
        self.pause.asking(true);
    }
}

/// Some code of VBScript that calculates something and says how it went. `apart`, it may not even be right.
fn question(i: i64, code: &str, apart: bool) -> String {
    let value = if apart { format!("Eval({})", quoted(code)) } else { code.into() };
    format!("\r\nErr.Clear\r\n[$put] {i}, {value}\r\nIf Err.Number <> 0 Then [$bad] {i}, Err.Description")
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\"").replace("\r\n", "\n").replace('\n', "\" & vbCrLf & \""))
}

/// Before a statement of VBScript. While it gives `True`, the script does what `$code` says and asks again.
fn basic_at(rt: &Runtime, unit: &str, line: u32) -> Res<Value> {
    let Some(mut still) = STILL.take() else {
        let own = routine_at(rt, unit, line);
        let base = base();
        {
            // One that ended with an error that somebody caught did not say that it was over.
            let mut calls = rt.calls.borrow_mut();
            while calls.len() > base.max(1) && !calls.last().is_some_and(|c| c.0.eq_ignore_ascii_case(&own)) {
                calls.pop();
            }
        }
        arrives(rt, unit, line);
        let at = Place::Line(unit.to_lowercase(), line);
        if !debug::may_stop(rt, &at) {
            return Ok(Value::Bool(false));
        }
        let Some(mut pause) = Pause::begin(rt, || at, false) else { return Ok(Value::Bool(false)) };
        let when = pause.when.take();
        let names = text_of(rt, unit).map(|(l, t)| stops::names_at(l, &t, line)).unwrap_or_default();
        let mut still = Still { pause, names, watched: vec![], code: String::new(), got: Default::default(), doing: None, when: None };
        match when {
            Some(code) => still.wonder(code),
            None => still.look(),
        }
        STILL.set(Some(still));
        return Ok(Value::Bool(true));
    };
    still.pause.asking(false);
    if let Some(code) = still.when.take() {
        let v = still.got.remove(&0).unwrap_or_else(|| fail("it could not be calculated"));
        if !still.pause.holds(code, v)? {
            return Ok(Value::Bool(false));
        }
        still.look();
        STILL.set(Some(still));
        return Ok(Value::Bool(true));
    }
    if let Some((code, set)) = still.doing.take() {
        let v = still.got.remove(&0).unwrap_or_else(|| fail("it could not be done"));
        if set {
            still.pause.answer = if let Err(Flow::Error(e)) = v { Some((code, e, true)) } else { None };
        } else if let Err(e) = still.pause.answered(code, v) {
            still.pause.end(rt);
            return Err(e);
        }
        still.look();
        STILL.set(Some(still));
        return Ok(Value::Bool(true));
    }
    let of = |i: usize| still.got.get(&(i as i64)).cloned().unwrap_or_else(|| fail("it could not be calculated"));
    let mut values: Vec<Shown> = still.watched.iter().enumerate().map(|(i, w)| Pause::watch(w, of(still.names.len() + i))).collect();
    values.extend(still.names.iter().enumerate().filter_map(|(i, n)| Some(debug::shown("local", n, &of(i).ok()?))));
    values.extend(rt.project_values());
    let act = |mut still: Still, code: String, shown: String, set: bool| {
        still.code = format!("On Error Resume Next{code}");
        still.got.clear();
        still.doing = Some((shown, set));
        still.pause.asking(true);
        STILL.set(Some(still));
        Ok(Value::Bool(true))
    };
    match still.pause.next(rt, values) {
        Next::End(done) => {
            still.pause.end(rt);
            done.map(|_| Value::Bool(false))
        }
        Next::Again => {
            still.look();
            STILL.set(Some(still));
            Ok(Value::Bool(true))
        }
        Next::Set(scope, name, text) if scope == "local" => {
            let now = still.names.iter().position(|n| n.eq_ignore_ascii_case(&name)).and_then(|i| still.got.get(&(i as i64))?.clone().ok());
            let value = match now.ok_or_else(|| "that variable is no longer there".to_string()).and_then(|now| debug::typed(&now, &text)) {
                Ok(Value::Bool(b)) => b.to_string(),
                Ok(Value::Int(n)) => n.to_string(),
                Ok(Value::Float(n)) => n.to_string(),
                Ok(other) => quoted(&other.text()),
                Err(e) => {
                    still.pause.answer = Some((name, e, true));
                    still.look();
                    STILL.set(Some(still));
                    return Ok(Value::Bool(true));
                }
            };
            act(still, format!("\r\nErr.Clear\r\n{name} = {value}{SAID}"), name, true)
        }
        Next::Set(scope, name, text) => {
            still.pause.answer = rt.set_shown(&scope, &name, &text).err().map(|e| (name, e, true));
            still.look();
            STILL.set(Some(still));
            Ok(Value::Bool(true))
        }
        Next::Eval(code) => {
            // `a = 1` gives a value to a variable, as in a line of the script; the rest is calculated or, if it is not a value, done.
            let gives = code.split_once('=').is_some_and(|(n, _)| still.names.iter().any(|x| x.eq_ignore_ascii_case(n.trim())));
            let how = if gives || code.contains('\n') { format!("\r\nErr.Clear\r\nExecute {}{SAID}", quoted(&code)) } else {
                format!("{}\r\nIf Err.Number = 1002 Then\r\nErr.Clear\r\nExecute {}{SAID}\r\nEnd If", question(0, &code, true), quoted(&code))
            };
            act(still, how, code, false)
        }
    }
}

/// How something that gives no value went.
const SAID: &str = "\r\nIf Err.Number <> 0 Then [$bad] 0, Err.Description Else [$put] 0, Empty";

pub fn running<T: Default>(ask: impl FnOnce(&Runtime) -> T) -> T {
    let rt = RUNNING.get();
    // As in `Invoke`.
    if rt.is_null() { T::default() } else { ask(unsafe { &*rt }) }
}

/// A unit that a script uses, on its way to the engine.
pub struct OtherUnit(pub String);

impl Object for OtherUnit {
    fn describe(&self) -> String {
        self.0.clone()
    }
    fn invoke(&self, rt: &Runtime, name: &str, args: &[Value]) -> Res<Value> {
        What::Unit(self.0.clone()).invoke(rt, Some(name), &mut args.to_vec(), DISPATCH_METHOD)
    }
    fn assign(&self, rt: &Runtime, name: &str, _args: &[Value], value: Value) -> Res<()> {
        variable(rt, &self.0, name, Some(&value)).map(|_| ())
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// A value of ours for the engine.
pub fn give(v: &Value) -> VARIANT {
    match v {
        Value::Obj(o) if !o.as_any().is::<ComObject>() => {
            let what = match o.as_any().downcast_ref::<OtherUnit>() {
                Some(u) => What::Unit(u.0.clone()),
                None => What::Object(o.clone()),
            };
            if let Some(t) = o.as_any().downcast_ref::<crate::com::Table>() {
                return t.0.clone();
            }
            VARIANT::from(IDispatch::from(Bridge { what }))
        }
        Value::List(l) => of_list(l),
        other => to_variant(other),
    }
}

/// A value of the engine. An object of ours comes back as it was.
pub fn read(v: &VARIANT) -> Value {
    read_as(v, OF_SCRIPT)
}

/// The same, with the name that it has if it is an object of others.
pub fn read_as(v: &VARIANT, name: &str) -> Value {
    // VBScript gives its variables, and not what they have.
    let mut own = VARIANT::default();
    let v = match unsafe { VariantCopyInd(&mut own, v) } {
        Ok(()) => &own,
        Err(_) => v,
    };
    if v.vt() == VT_ERROR {
        // One that was left out.
        return Value::Empty;
    }
    if v.vt() == VT_DISPATCH {
        if let Some(disp) = unsafe { (*v.Anonymous.Anonymous.Anonymous.pdispVal).as_ref() } {
            if let Ok(ours) = disp.cast_object_ref::<Bridge>() {
                return match &ours.what {
                    What::Object(o) => Value::Obj(o.clone()),
                    What::Unit(u) => Value::obj(OtherUnit(u.clone())),
                    What::Globals { .. } => Value::Empty,
                };
            }
        }
    }
    from_variant(v, name)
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
        said(&[("U.sj", code)], vec![])
    }

    fn vb(code: &str) -> Result<String, String> {
        said(&[("U.svb", code)], vec![])
    }

    #[test]
    fn jscript_has_what_it_has_in_testcomplete() {
        // Measured in 15.86: without its version 5.8 there is no JSON, and an error does not say its kind.
        let code = "function f() { try { null.x; } catch (e) { return JSON.stringify([typeof JSON, 'abc'[1], typeof [].indexOf, String(e).split(':')[0]]); } }";
        for file in ["U.sj", "U.scs", "U.scpp"] {
            assert_eq!(said(&[(file, code)], vec![]).unwrap(), "'[\"object\",\"b\",\"undefined\",\"TypeError\"]'", "{file}");
        }
    }

    #[test]
    fn what_is_offered_is_there() {
        for n in CONSTANTS {
            assert!(host::constant(&n.to_lowercase()).is_some(), "{n}");
        }
        for n in objects() {
            assert!(host::global(&n.to_lowercase()).is_some(), "{n}");
        }
        let all: Vec<String> = objects().map(str::to_lowercase).collect();
        for g in host::GLOBALS {
            assert!(all.iter().any(|n| n == g), "{g}");
        }
        let rt = runtime_of(&[]);
        for n in FUNCTIONS {
            assert!(host::function(&rt, &n.to_lowercase(), &[Value::Int(0)]).is_some(), "{n}");
        }
    }

    #[test]
    fn jscript_runs_with_our_objects() {
        assert_eq!(js("function f() { var a = [1, 2]; a.push(3); return a.join('-') + aqString.ToUpper('b'); }").unwrap(), "'1-2-3B'");
        assert_eq!(js("function f() { return aqConvert.StrToInt('4') + 1; }").unwrap(), "5");
        assert_eq!(js("function f() { aqString.ListSeparator = ';'; return aqString.GetListItem('a;b', 1) + (cmpContains == 6) + IntToStr(3); }").unwrap(), "'btrue3'");
        // Its own names, also when ours are alike.
        assert_eq!(js("function f() { var log = 2, files = 3; return log + files + new Date(0).getTime(); }").unwrap(), "5");
        assert_eq!(js("function f() { try { aqConvert.StrToInt('x'); } catch (e) { return 'caught ' + (e.description.length > 0); } }").unwrap(), "'caught true'");
        assert_eq!(said(&[("U.sj", "function f(a, b) { return a + (b === undefined); }")], vec![Value::str("x")]).unwrap(), "'xtrue'");
    }

    #[test]
    fn vbscript_runs_with_our_objects() {
        assert_eq!(vb("Function f\r\n  Dim t\r\n  t = \"b\"\r\n  f = UCase(\"a\") & AQSTRING.ToUpper(t) & cmpcontains\r\nEnd Function").unwrap(), "'AB6'");
        // With letters of several bytes in its texts and its comments.
        assert_eq!(vb("Function g(t)\r\n  g = t & \"ñ€\" ' á\r\nEnd Function\r\nFunction f\r\n  Dim t\r\n  t = \"ñÁ€\" : t = g(\"€€€\") & t\r\n  If t = \"ñññ\" Then Exit Function\r\n  f = t\r\nEnd Function").unwrap(), "'€€€ñ€ñÁ€'");
        // `Log` is also one of its functions.
        assert_eq!(vb("Function f\r\n  Log.Message \"x\"\r\n  log.Message \"y\"\r\n  f = 1\r\nEnd Function").unwrap(), "1");
        assert_eq!(vb("Function f\r\n  On Error Resume Next\r\n  aqConvert.StrToInt \"x\"\r\n  f = Err.Number <> 0\r\nEnd Function").unwrap(), "True");
        assert_eq!(vb("Function f\r\n  Set o = CreateObject(\"Scripting.Dictionary\")\r\n  o.Add \"k\", 7\r\n  f = o.Item(\"k\")\r\nEnd Function").unwrap(), "7");
    }

    #[test]
    fn an_error_says_its_line() {
        assert!(js("function g() {\n  var x = null;\n  return x.y;\n}\nfunction f() { return g(); }").unwrap_err().ends_with(" [U.g:3]"));
        assert!(js("function f() {\n\n  return aqConvert.StrToInt('x');\n}").unwrap_err().ends_with(" [U.f:3]"));
        assert!(js("function f() {\n  return ;;) }").unwrap_err().contains(":2]"));
        assert!(vb("Function f\r\n  x = 1 / 0\r\nEnd Function").unwrap_err().ends_with(" [U.f:2]"));
    }

    #[test]
    fn units_of_several_languages_call_each_other() {
        let files = [
            ("U.sj", "//USEUNIT D\n//USEUNIT V\nfunction f() { return D.Twice(4) + V.Three(); }"), ("D.sd", "function Twice(n); begin result := n * 2; end;"),
            ("V.svb", "Function Three\r\n  Three = 3\r\nEnd Function"),
        ];
        assert_eq!(said(&files, vec![]).unwrap(), "11");
        let files = [("U.sd", "uses J; function f; begin result := J.Plus(1, 2); end;"), ("J.sj", "var base = 10;\nfunction Plus(a, b) { return base + a + b; }")];
        assert_eq!(said(&files, vec![]).unwrap(), "13");
        // The place is that of the unit that fails.
        let files = [("U.sj", "//USEUNIT D\nfunction f() { return D.Bad(); }"), ("D.sd", "function Bad;\nbegin\n  result := strtoint('x');\nend;")];
        assert!(said(&files, vec![]).unwrap_err().ends_with(" [D.Bad:3]"));
        // One that is not used is not seen.
        assert!(said(&[("U.sj", "function f() { return D.Twice(4); }"), ("D.sd", "function Twice(n); begin end;")], vec![]).is_err());
    }

    #[test]
    fn what_cannot_be_watched_is_not_run() {
        for network in [true, false] {
            let mut rt = runtime_of(&[("U.sj", "function f() { return 1; }")]);
            rt.config.settings.away.network = network;
            rt.config.settings.away.files = (!network).then(|| "C:\\x".into());
            let r = rt.find_routine(Some("u"), "f").unwrap();
            assert!(matches!(rt.call(&r, vec![]), Err(Flow::Error(m)) if m.contains("cannot be watched")));
        }
    }

    #[test]
    fn the_code_of_a_keyword_test() {
        let files = [("J.js", "let a = 1; function two() { return 2; }"), ("S.sj", "function two() { return 2; }"), ("V.svb", "Function two\r\n  two = 2\r\nEnd Function")];
        let mut rt = runtime_of(&files);
        rt.project.unit_keys = files.iter().map(|(f, _)| (f.to_string(), f[..1].to_string())).collect();
        let ask = |language, text: &str, whole| eval(&rt, language, text, whole).map(|v| format!("{v:?}")).map_err(|e| match e { Flow::Error(m) => m, other => format!("{other:?}") });
        for language in [Language::JavaScript, Language::JScript] {
            assert_eq!(ask(language, r#""a\\" + 'b'.length"#, false).unwrap(), r"'a\1'");
            assert_eq!(ask(language, "var x = 3; x == 3 && x != 4", true).unwrap(), "True");
            assert!(ask(language, "aqConvert.StrToInt('x')", false).unwrap_err().ends_with("not a number"));
            assert!(ask(language, "1 +", false).is_err());
        }
        assert_eq!(ask(Language::JavaScript, "J.a + J.two() + V.two()", false).unwrap(), "5");
        assert_eq!(ask(Language::JScript, "S.two() + J.two()", false).unwrap(), "4");
        assert_eq!(ask(Language::VBScript, "\"a\"\"b\" & V.two()", false).unwrap(), "'a\"b2'");
        assert_eq!(ask(Language::VBScript, "1 = 2", false).unwrap(), "False");
        // As code it gives a value to a variable, that stays for the next one.
        assert!(ask(Language::VBScript, "n = 5\r\nLog.Message n", true).is_ok());
        assert_eq!(ask(Language::VBScript, "n", false).unwrap(), "5");
        assert!(ask(Language::VBScript, "aqConvert", false).unwrap().len() > 2);
        // A call alone keeps its parentheses, also with several values, and gives what it returns.
        assert_eq!(ask(Language::VBScript, "aqString.Replace(\"a(,b\", \"(\", \"-\")", true).unwrap(), "'a-,b'");
        assert_eq!(["a.b(1, 2)", " a.b(c(1), \")\").d(2) ", "a.b 1, (2)", "a = b(1)", "a(1) = 2", "a.b", "a(1)\r\nb(2)", "a(1): b(2)"].map(only_a_call), [true, true, false, false, false, false, false, false]);
    }

    #[test]
    fn what_other_units_have_goes_without_their_names() {
        let v = "Dim common\r\ncommon = 1\r\nFunction Hello(x)\r\n  Hello = \"hello \" & x\r\nEnd Function\r\nFunction Read\r\n  Read = common\r\nEnd Function";
        assert_eq!(said(&[("U.svb", "'USEUNIT V\r\nFunction f\r\n  f = hello(\"x\") & common & V.common & U.Own\r\nEnd Function\r\nFunction Own\r\n  Own = 2\r\nEnd Function"), ("V.svb", v)], vec![]).unwrap(), "'hello x112'");
        let j = "var shared = 1;\nfunction hello(x) { return 'hello ' + x; }\nfunction read() { return shared; }";
        for (u, o) in [("U.sj", "O.sj"), ("U.js", "O.js")] {
            let run = |code: &str| said(&[(u, &format!("//USEUNIT O\nfunction own() {{ return 2; }}\nfunction f() {{ {code} }}")), (o, j)], vec![]);
            assert_eq!(run("O.shared = 5; return hello('x') + O.shared + O.read() + shared + U.own();").unwrap(), "'hello x5552'", "{u}");
            assert_eq!(run("shared = 7; return read();").unwrap(), "7", "{u}");
            assert!(run("return O.HELLO('x');").is_err() && run("return Hidden;").is_err());
        }
    }

    #[test]
    fn what_is_given_by_reference_comes_back() {
        let v = "Sub Change(ByRef x)\r\n  x = 2\r\nEnd Sub\r\nSub Keep(ByVal x)\r\n  x = 2\r\nEnd Sub\r\nSub First(x)\r\n  x(0) = 9\r\nEnd Sub";
        let u = "'USEUNIT V\r\nFunction f\r\n  Dim a, b, c, d\r\n  a = 1 : b = 1 : c = Array(1, 5) : d = 1\r\n  Change a\r\n  V.Keep b\r\n  Call V.First(c)\r\n  Runner.CallMethod \"V.Change\", d\r\n  f = a & b & c(0) & c(1) & UBound(c) & d\r\nEnd Function";
        assert_eq!(said(&[("U.svb", u), ("V.svb", v)], vec![]).unwrap(), "'219512'");
        assert_eq!(said(&[("U.sd", "uses V; function f; var a; begin a := 1; V.Change(a); Result := a; end;"), ("V.svb", v)], vec![]).unwrap(), "2");
    }

    #[test]
    fn lists_go_from_one_side_to_the_other() {
        let dictionary = "var d = Sys.OleObject('Scripting.Dictionary'); d.Add('a', 7); d.Add('b', 2);";
        assert_eq!(js(&format!("function f() {{ {dictionary} return new VBArray(d.Keys()).toArray().join() + aqConvert.VarToStr([1, 2]) + aqConvert.VarToStr({{}}); }}")).unwrap(), "'a,b1,2[object Object]'");
        let run = |code: &str| said(&[("U.js", &format!("function f() {{ {dictionary} {code} }}"))], vec![]).unwrap();
        assert_eq!(run("let k = d.Keys(); return [k[0], k.length, k.toArray().join(), new VBArray(k).toArray()[1]].join()"), "'a,2,a,b,b'");
        assert_eq!(run("d.$set('Item', 'a', 9); return d.Item('a') + d.$get('Item', 'b')"), "11");
        assert_eq!(run("aqString.$set('ListSeparator', ';'); return aqString.GetListItem('a;b', 1) + getActiveXObject('Scripting.Dictionary').Count"), "'b0'");
        assert_eq!(run("return [equal(1, '1'), equal(1, 2), equal(null, ''), strictEqual(1, '1'), equal(Project.Variables, Project.Variables), MkSet(1, 3)].join()"), "'true,false,false,false,false,10'");
        assert_eq!(vb("Function f\r\n  Set d = Sys.OleObject(\"Scripting.Dictionary\")\r\n  d.Add \"a\", 1\r\n  d.Add \"b\", 1\r\n  For Each k In d\r\n    f = f & k\r\n  Next\r\n  For Each k In d.Keys()\r\n    f = f & k\r\n  Next\r\nEnd Function").unwrap(), "'abab'");
    }

    #[test]
    fn functions_without_an_object() {
        for (code, result) in [("Trim(' a ') + UpperCase('b') + Chr(65)", "aBA"), ("CompareText('a', 'B')", "-1"), ("IntToHex(255, 4)", "00FF"), ("IntToStr(3.7)", "4"), ("VarToFloat('1,5')", "1.5"), ("StrToInt('0x10')", "16"),
            ("DateToStr(aqDateTime.SetDateElements(2020, 1, 2))", "02/01/2020"), ("TimeToStr(aqDateTime.SetTimeElements(3, 4, 5))", "3:04:05"), ("FileExists('C:\\\\Windows\\\\win.ini')", "true"), ("VarType(1.5)", "5"), ("Runner.CallMethod('U.g', 4)", "5")] {
            for file in ["U.js", "U.sj"] {
                assert_eq!(said(&[(file, &format!("function g(x) {{ return x + 1; }}\nfunction f() {{ return String({code}); }}"))], vec![]).unwrap(), format!("'{result}'"), "{code}");
            }
        }
    }

    #[test]
    fn a_date_of_javascript_is_not_one_of_ours() {
        for file in ["U.js", "U.sj"] {
            let run = |code: &str| said(&[(file, &format!("function f() {{ return {code}; }}"))], vec![]);
            assert!(run("aqDateTime.GetYear(new Date(2020, 0, 2))").unwrap_err().contains("is not a date"));
            assert!(run("aqConvert.DateTimeToStr(new Date(2020, 0, 2))").is_err());
            assert_eq!(run("new Date(aqDateTime.SetDateElements(2020, 1, 2)).getFullYear()").unwrap(), "2020");
        }
    }

    #[test]
    fn a_date_is_an_object_in_javascript() {
        // Measured in 15.86. JScript has it as a date.
        let run = |code: &str| said(&[("U.js", &format!("function f() {{ let d = aqDateTime.SetDateTimeElements(2024, 1, 31, 23, 59, 58), c = aqDateTime.AddDays(d, 0), e = aqDateTime.AddDays(d, 1); return String({code}); }}"))], vec![]);
        for (code, is) in [
            ("typeof d", "object"), ("Object.prototype.toString.call(d)", "[object COMDateTime]"), ("d ? 'yes' : 'no'", "yes"), ("d + 1 === String(d) + '1' && 1 + d === '1' + String(d) && `${d}` === d + ''", "true"),
            ("new Date(String(d)).getFullYear()", "2024"), ("[typeof (d - 1), e - d, d * 1 === +d, Number(d) === new Date(d).getTime(), d < e, e > d, d <= c, isNaN(d)]", "number,86400000,true,true,true,true,true,false"),
            ("[d == d, d == c, d === c, strictEqual(d, c), d instanceof Date, d.constructor === Date, Array.isArray(d)]", "true,false,false,false,false,false,false"),
            ("JSON.stringify({ when: d }) + Object.keys(d).length", "{\"when\":{}}0"), ("['getFullYear', 'toString', 'valueOf', 'getTime'].map(n => typeof d[n])", "undefined,undefined,undefined,undefined"),
            // It is still a date for whom it is given to, also when it comes back from somewhere else.
            ("[aqObject.GetVarType(d), aqConvert.DateTimeToStr(d), aqDateTime.Compare(d, c), aqObject.CompareProperty(d, cmpEqual, c, true, 0), aqString.Concat(d, 'x')]", "7,31/01/2024 23:59:58,0,true,31/01/2024 23:59:58x"),
            ("(Project.Variables.AddVariable('When', 'Variant'), Project.Variables.When = d, aqDateTime.GetYear(Project.Variables.When))", "2024"),
            ("new Date(aqDateTime.SetDateElements(1850, 3, 4)).getFullYear()", "1850"), ("aqObject.GetVarType({ $COMDateTime: 1 })", "9"),
        ] {
            assert_eq!(run(code).unwrap(), format!("'{is}'"), "{code}");
        }
        assert!(run("d.getFullYear()").is_err() && run("aqString.Format('%s', d)").unwrap_err().contains("bad parameters"));
        let (js, other) = (("U.js", "//USEUNIT V\nfunction f() { return V.year(aqDateTime.SetDateElements(2020, 1, 2)); }"), ("V.js", "function year(d) { return aqDateTime.GetYear(d); }"));
        assert_eq!(said(&[js, other], vec![]).unwrap(), "2020");
        // What a routine gives, and what it is given.
        assert!(matches!(crate::tests::runtime_of(&[("U.js", "function f(x) { return x ? x : 0; }")]), rt if matches!(rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::Date(45000.5)]).unwrap(), Value::Date(d) if d == 45000.5)));
    }

    #[test]
    fn each_routine_speaks_its_language() {
        // Measured in 15.86: a true is `True` in VBScript, and the one of `BuiltIn` in all of them.
        let rt = runtime_of(&[("V.svb", "Function f\r\nf = aqConvert.VarToStr(True)\r\nEnd Function"), ("D.sd", "function g; begin result := aqConvert.VarToStr(true) + VarToStr(true) + BuiltIn.VarToStr(true); end;\nprocedure h; begin aqConvert.StrToInt('x'); end;")]);
        let call = |unit: &str, name: &str| rt.call(&rt.find_routine(Some(unit), name).unwrap(), vec![]).map(|v| v.text());
        for asking in [None, Some(Language::JScript), Some(Language::VBScript)] {
            let _step = Spoken::new(asking);
            assert_eq!((call("v", "f").unwrap(), call("d", "g").unwrap()), ("True".into(), "truetrueTrue".into()), "{asking:?}");
            assert!(call("d", "h").is_err());
            // Who was asking goes on with its own, also after an error.
            assert_eq!((SPOKEN.get(), asking.is_none_or(host::Caller::is)), (asking, true));
        }
        for (file, code) in [("U.js", "function f() { return BuiltIn.VarToStr(true); }"), ("U.svb", "Function f\r\nf = BuiltIn.VarToStr(True)\r\nEnd Function")] {
            assert_eq!(said(&[(file, code)], vec![]).unwrap(), "'True'", "{file}");
        }
    }

    #[test]
    fn a_null_is_not_a_text_for_aqstring() {
        for call in ["ToUpper(null)", "ToLower(null)", "Trim(null)", "SubString(null, 0, 1)", "Replace(null, 'a', 'b')", "Replace('abc', null, 'b')", "Insert('abc', null, 1)", "Contains(null, 'a')", "FindLast(null, 'a')", "GetChar(null, 0)",
            "GetListLength(null)", "AddListItem(null, 'a', 0)", "Quote(null)", "StrMatches(null, 'a')", "StrMatches('a', null)", "Remove(null, 0, 0)", "Format(null, 1)", "Format('%s', null)"] {
            for (file, code) in [("U.js", format!("function f() {{ return aqString.{call}; }}")), ("U.sj", format!("function f() {{ return aqString.{call}; }}")), ("U.svb", format!("Function f\r\nf = aqString.{}\r\nEnd Function", call.replace('\'', "\"")))] {
                assert!(said(&[(file, &code)], vec![]).is_err(), "{file}: {call}");
            }
        }
    }

    #[test]
    fn a_loop_without_end_is_cut() {
        for (file, code) in [("U.sj", "function f() {\n  try { while (true) {} } catch (e) {}\n  return 1; }"), ("U.js", "function f() {\n  try { while (true) {} } catch (e) {}\n  return 1; }"), ("U.svb", "Function f\r\n  Do While True\r\n  Loop\r\nEnd Function"),
            ("U.js", "function f() {\n  while (true) { try { Runner.Stop(); } catch (e) {} } }")] {
            let rt = runtime_of(&[(file, code)]);
            rt.log.start("P", "T");
            rt.log.until.set(Some(std::time::Instant::now() + std::time::Duration::from_millis(300)));
            let r = rt.find_routine(Some("u"), "f").unwrap();
            let begun = std::time::Instant::now();
            let done = rt.call(&r, vec![]);
            assert!(matches!(done, Err(Flow::Stop { .. })), "{file} {done:?}");
            assert!(begun.elapsed().as_secs() < 60, "{file}");
            // Another one can run after it.
            rt.log.until.set(None);
            let _ = stopped();
            rt.log.start("P", "Other");
            let again = eval(&rt, rt.project.units["u"].foreign.as_ref().unwrap().language, "1 + 1", false);
            assert!(again.is_ok(), "{file} {again:?}");
        }
    }

    /// The time may be over while the engine is being made, as in a slow computer: it is the end too, and not an error of the script. The next one runs.
    #[test]
    fn a_script_is_cut_while_it_begins() {
        for (file, code) in [("U.sj", "while (true) {}\nfunction f() { return 1; }"), ("U.svb", "Do While True\r\nLoop\r\nFunction f\r\nEnd Function")] {
            for wait in [0, 30, 200] {
                let rt = runtime_of(&[(file, code)]);
                rt.log.start("P", "T");
                rt.log.until.set(Some(std::time::Instant::now() + std::time::Duration::from_millis(wait)));
                let r = rt.find_routine(Some("u"), "f").unwrap();
                let done = rt.call(&r, vec![]);
                assert!(matches!(done, Err(Flow::Stop { .. })), "{file} {wait} {done:?}");
                rt.log.until.set(None);
                rt.log.start("P", "Other");
                let again = eval(&rt, rt.project.units["u"].foreign.as_ref().unwrap().language, "1 + 1", false);
                assert!(again.is_ok(), "{file} {wait} {again:?}");
            }
        }
    }

    #[test]
    fn what_cannot_be_read_is_said_without_running_it() {
        for (language, good, bad) in [(Language::JavaScript, "while (true) {}", "function f() {\n  return ;;) }"), (Language::JScript, "while (true) {}", "function f() {\n  return ;;) }"), (Language::VBScript, "Do\r\nLoop", "Sub f\r\n  If x Then )\r\nEnd Sub")] {
            assert_eq!(syntax(language, good), None);
            assert!(matches!(syntax(language, bad), Some((2, t)) if !t.is_empty()), "{language:?}");
        }
    }

    #[test]
    fn stopping_is_not_caught() {
        assert!(js("function f() { try { Runner.Stop(); } catch (e) {} return 1; }").unwrap_err().starts_with("Stop"));
    }
}
