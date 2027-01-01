//! What a script does with an object of the program that does not exist. As in TestComplete it is not an exception: each use of it is an error in the log, it gives
//! nothing, and the script goes on. A `try` does not see it.
//!
//! Only in the code of the scripts. What a step of a keyword test looks at is an answer for that step, that knows what to do when there is none.

use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::rc::Rc;

/// An object that was looked for and is not there, by the way that it was asked for: `Window("X")`. As a value it is nothing: false, zero and an empty text.
/// It never comes, although what was looked for does: that has to be asked for again. Only an alias is looked for in each use.
///
/// The second is whether asking it for another object says nothing, and the other is called alone: so are those of a process that `Sys.Process` has not found. In the rest it is one
/// more use, and the other has the whole path: `late.other`.
pub struct Absent(String, bool);

impl Absent {
    pub fn new(name: impl Into<String>) -> Absent {
        Absent(name.into(), false)
    }
}

/// What gives another object, and is not yet a use of this one.
const GIVES: &[&str] = &[
    "window", "javafxobject", "swingobject", "awtobject", "swtobject", "winformsobject", "uiaobject", "wpfobject", "vclobject", "process", "child", "waitwindow", "waitjavafxobject", "waitswingobject", "waitawtobject", "waitswtobject", "waitwinformsobject", "waituiaobject", "waitwpfobject", "waitvclobject", "waitchild",
];

/// What looks for a control at once. `Wait…` and `FindChild` say nothing when there is none.
const LOOKS: &[&str] = &["window", "javafxobject", "swingobject", "awtobject", "swtobject", "winformsobject", "uiaobject", "wpfobject", "vclobject"];

/// As TestComplete writes what was asked for.
pub fn written(name: &str, args: &[Value]) -> String {
    if args.is_empty() {
        return name.into();
    }
    let args: Vec<String> = args.iter().map(|a| if a.is_text() { format!("\"{}\"", a.text()) } else { a.text() }).collect();
    format!("{name}({})", args.join(", "))
}

/// What `Wait…` looked for, without its time: `WaitWindow("X", "Y", 1, 500)` is `Window("X", "Y", 1)`.
fn awaited(name: &str, args: &[Value]) -> String {
    let process = name.eq_ignore_ascii_case("waitprocess");
    let args: Vec<Value> = match args.split_last() {
        _ if process => args.iter().enumerate().filter(|a| a.0 != 1).map(|a| a.1.clone()).collect(),
        Some((time, rest)) if !rest.is_empty() && !time.is_text() => rest.to_vec(),
        _ => args.to_vec(),
    };
    written(name.get(4..).filter(|_| name.to_ascii_lowercase().starts_with("wait")).unwrap_or(name), &args)
}

/// `why` is what is known besides what TestComplete says.
fn say(rt: &Runtime, object: &str, member: &str, why: &str) {
    let more = format!("You are trying to call the \"{member}\" method or property of the \"{object}\" object that does not exist.");
    rt.note(Level::Error, format!("The object \"{object}\" does not exist."), if why.is_empty() { more } else { format!("{more}\n{why}") });
}

/// Whether an error says that an object does not have something. With a reason after it, it is not known, and it is another one.
pub fn lacks(why: &str, name: &str) -> bool {
    why.ends_with(&format!(" has no '{name}'"))
}

impl Object for Absent {
    fn describe(&self) -> String {
        self.0.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn is_absent(&self) -> bool {
        true
    }
    fn has(&self, name: &str) -> bool {
        // What objects usually have: the other names inside of a `with` are of the script.
        use openguitest_formats::members::{CONTROLS, OF_CONTROLS};
        let same = |n: &str| n.eq_ignore_ascii_case(name);
        OF_CONTROLS.split_whitespace().any(same) || CONTROLS.iter().any(|c| c.1.split_whitespace().any(same)) || GIVES.iter().chain(crate::process::KNOWN.iter()).any(|n| same(n)) || same("Terminate")
    }
    fn invoke(&self, rt: &Runtime, name: &str, args: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        if low == "exists" {
            return Ok(Value::Bool(false));
        }
        if low == "waitproperty" {
            let property = args.first().map(Value::text).unwrap_or_default();
            if property.eq_ignore_ascii_case("Exists") {
                return Ok(Value::Bool(args.get(1).is_some_and(|v| v.same(&Value::Bool(false)))));
            }
            say(rt, &self.0, &property, "");
            return Ok(instead(name, args));
        }
        if self.1 && GIVES.contains(&low.as_str()) {
            return Ok(Value::obj(Absent(written(name, args), true)));
        }
        say(rt, &self.0, name, "");
        Ok(match instead(name, args) {
            Value::Obj(o) if !self.1 => Value::obj(Absent::new(format!("{}.{}", self.0, o.describe()))),
            other => other,
        })
    }
    fn assign(&self, rt: &Runtime, name: &str, _args: &[Value], _value: Value) -> Res<()> {
        say(rt, &self.0, name, "");
        Ok(())
    }
}

/// An object that is not there, as an error keeps it: what the error says, and which one it is.
#[derive(Clone)]
pub struct Lost {
    why: String,
    object: String,
}

/// That an object does not exist: whoever uses it from a script goes on.
pub fn lost<T>(rt: &Runtime, object: &str, why: String) -> Res<T> {
    // An alias is said by its own name, without those of the objects that contain it.
    let short = if object.starts_with("Aliases.") || object.starts_with("NameMapping.") { object.rsplit('.').next().unwrap_or(object) } else { object };
    *rt.lost.borrow_mut() = Some(Lost { why: why.clone(), object: short.into() });
    fail(why)
}

/// Whether the code that runs is that of a script, and not something that a step or a pause asks for.
pub fn goes_on(rt: &Runtime) -> bool {
    !rt.asking.get() && !stopped(rt)
}

/// Whether somebody looks at the test while it is stopped.
pub fn stopped(rt: &Runtime) -> bool {
    rt.debug.as_ref().is_some_and(|d| d.is_asking())
}

/// How TestComplete says an error, when it is that of an object that is not there: by its own name. Here it is said whole.
pub fn as_testcomplete(rt: &Runtime, why: &str) {
    let object = rt.lost.borrow().as_ref().filter(|l| !l.why.is_empty() && why.starts_with(&l.why)).map(|l| l.object.clone());
    rt.log.as_testcomplete(|| object.map(|o| crate::said::lost(&o)));
}

/// Whether an error is that of an object that is not there, and not another one.
pub fn says_lost(rt: &Runtime, why: &str) -> bool {
    rt.lost.borrow().as_ref().is_some_and(|l| l.why == why)
}

/// The object that an error says that does not exist, once.
fn taken(rt: &Runtime, e: &Flow) -> Option<Lost> {
    let Flow::Error(why) = e else { return None };
    if rt.lost.borrow().as_ref().is_none_or(|l| l.why != *why) || !goes_on(rt) && (!rt.deciding.get() || stopped(rt)) {
        return None;
    }
    rt.lost.take()
}

/// Whether an error says that a control does not have what it is asked for.
fn no_member(rt: &Runtime, o: &Rc<dyn Object>, e: &Flow, member: &str) -> bool {
    matches!(e, Flow::Error(why) if why.contains(&format!(" has no '{member}'"))) && crate::app::has_members(&**o) && goes_on(rt)
}

/// Whether it failed because an object does not exist, or does not have something, in a script. It is said here.
fn is_lost(rt: &Runtime, e: &Flow, o: &Rc<dyn Object>, name: &str, args: &[Value]) -> bool {
    let Flow::Error(why) = e else { return false };
    if let Some(l) = taken(rt, e) {
        // The one that is waited for, and not who waits.
        let property = args.first().filter(|_| name.eq_ignore_ascii_case("waitproperty")).map(Value::text);
        say(rt, &l.object, property.as_deref().unwrap_or(name), &l.why);
    } else if no_member(rt, o, e, name) {
        rt.note(Level::Error, format!("Unable to find the object {}.", written(name, args)), why.as_str());
    } else {
        return false;
    }
    true
}

/// A property of an object for a check of a script. Without the object, or without the property, it is said and there is nothing to check.
pub fn checked(rt: &Runtime, o: &Rc<dyn Object>, property: &str) -> Res<Option<Value>> {
    let first = property.split(['.', '(', '[']).next().unwrap_or(property).trim();
    // One that may still come is waited for.
    let read = if o.as_any().is::<Absent>() { lost(rt, &o.describe(), String::new()) } else { crate::app::read_property(rt, o, property) };
    let why = match read {
        Err(e) if taken(rt, &e).is_some() => "Unable to verify a value with the property checkpoint, because the target object does not exist.".into(),
        // A path that begins with something that is not a property, as the name of a control.
        Err(e) if no_member(rt, o, &e, first) && property.contains('.') && !property.contains(['(', '[']) => "Invalid property name.".into(),
        Err(e) if no_member(rt, o, &e, first) => format!("Unable to perform a property checkpoint, because the object does not have a property named \"{property}\"."),
        r => return r.map(Some),
    };
    rt.note(Level::Error, why, "");
    Ok(None)
}

/// What an object that is not there gives after its error.
fn instead(name: &str, args: &[Value]) -> Value {
    if ["name", "fullname", "processname"].contains(&name.to_ascii_lowercase().as_str()) { Value::str("Non-existent object") } else { Value::obj(Absent::new(written(name, args))) }
}

/// What a script gets when it asks an object for something.
pub fn asked(rt: &Runtime, o: &Rc<dyn Object>, name: &str, args: &[Value]) -> Res<Value> {
    use openguitest_formats::steps::{fewest_parameters, most_parameters};
    if crate::host::is_global(&**o) && (!args.is_empty() && most_parameters(&o.describe(), name).is_some_and(|most| args.len() > most) || args.len() < fewest_parameters(&o.describe(), name)) {
        return fail("Wrong number of parameters or invalid property assignment");
    }
    let mut done = o.invoke(rt, name, args);
    // Looking for something changes nothing: when the program does not answer, it is looked for again.
    if LOOKS.contains(&name.to_ascii_lowercase().as_str()) && !stopped(rt) {
        let limit = std::time::Instant::now() + rt.config.patient(rt.config.auto_wait.get());
        done = loop {
            match crate::app::attempt(done, limit) {
                Ok(None) => {}
                Ok(Some(found)) => break Ok(found),
                // That the program is not there is said below, and the script goes on.
                Err(e) => break Err(e),
            }
            rt.over()?;
            crate::app::pause();
            done = o.invoke(rt, name, args);
        };
    }
    if matches!(&done, Err(Flow::Error(why)) if lacks(why, name)) && crate::app::has_members(&**o) && let Some(now) = crate::app::awaited_member(rt, o, name, args)? {
        done = Ok(now);
    }
    match done {
        // `Sys.Process` looks for it at once, and says that it is not there.
        Ok(Value::Obj(p)) if name.eq_ignore_ascii_case("process") && goes_on(rt) && crate::app::process_missing(rt, &p)? => {
            rt.note(Level::Error, format!("The process \"{}\" was not found.", p.describe()), format!("Name = {}, Index = -1", p.describe()));
            Ok(Value::obj(Absent(written("Process", args), true)))
        }
        // It is that one, and not another that is opened later with the same name; and one that was not there never is.
        Ok(Value::Obj(p)) if ["process", "waitprocess"].contains(&name.to_ascii_lowercase().as_str()) && goes_on(rt) && crate::app::is_process(&*p) => {
            Ok(crate::app::that_process(&*p).unwrap_or_else(|| Value::obj(Absent::new(awaited(name, args)))))
        }
        // So does what looks for a control of a program that is open.
        Ok(Value::Obj(m)) if LOOKS.contains(&name.to_ascii_lowercase().as_str()) && goes_on(rt) => match crate::app::arrived(rt, &m) {
            Err(e) if let Some(Lost { why, .. }) = taken(rt, &e) => {
                let text = |i: usize| args.get(i).map(Value::text).unwrap_or_default();
                let said = if name.eq_ignore_ascii_case("window") {
                    let index = args.get(2).map_or("1".into(), Value::text);
                    format!("Cannot obtain the window with the window class '{}', window caption '{}' and index {index}.", text(0), text(1))
                } else {
                    format!("Unable to find the object {}.", written(name, args))
                };
                rt.note(Level::Error, said, why);
                Ok(Value::obj(Absent::new(written(name, args))))
            }
            done => done.map(Value::Obj),
        },
        // The same for a step, that decides what to do without it: nobody says it here, and it is not waited for again.
        Ok(Value::Obj(p)) if name.eq_ignore_ascii_case("process") && !stopped(rt) => {
            crate::app::process_missing(rt, &p)?;
            Ok(Value::Obj(p))
        }
        Ok(Value::Obj(m)) if LOOKS.contains(&name.to_ascii_lowercase().as_str()) && crate::app::is_missing(&*m) && !stopped(rt) => match crate::app::arrived(rt, &m) {
            Err(Flow::Error(why)) if says_lost(rt, &why) => Ok(crate::app::missing(m.describe())),
            done => done.map(Value::Obj),
        },
        // What `Wait…` and `FindChild` have not found.
        Ok(Value::Obj(m)) if goes_on(rt) && crate::app::is_missing(&*m) => {
            let low = name.to_ascii_lowercase();
            let by_its_name = low.starts_with("wait") && !["waitaliaschild", "waitchild", "waitnamedchild"].contains(&low.as_str());
            Ok(Value::obj(Absent::new(if by_its_name { awaited(name, args) } else { m.describe() })))
        }
        Err(e) if is_lost(rt, &e, o, name, args) => Ok(instead(name, args)),
        done => done,
    }
}

/// When a script gives a value to something of an object.
pub fn assigned(rt: &Runtime, o: &Rc<dyn Object>, name: &str, args: &[Value], value: Value) -> Res<()> {
    match o.assign(rt, name, args, value) {
        Err(e) if is_lost(rt, &e, o, name, args) => Ok(()),
        done => done,
    }
}

/// Does something that waits for as long as the project says, and looks that it has done it so many times and not once more. A computer that is slow is given longer waits,
/// until what it takes of its own is little beside them: one wait too many grows with them.
#[cfg(test)]
pub(crate) fn waited<T>(rt: &Runtime, times: u32, mut act: impl FnMut() -> T) -> T {
    use std::time::{Duration, Instant};
    let mut took = vec![];
    for n in 0..5 {
        let wait = Duration::from_millis(500 << n);
        rt.config.auto_wait.set(wait);
        let begun = Instant::now();
        let given = act();
        let time = begun.elapsed();
        assert!(time >= wait * times, "{time:?}, and it had to wait for {wait:?}, {times} times");
        if time < wait * times + wait * 9 / 10 {
            return given;
        }
        took.push(time);
    }
    panic!("it waits more than {times} times: {took:?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::runtime_of;
    use std::time::Duration;

    /// As TestComplete 15.86 says it. Those that take as many as they are given go on taking them.
    #[test]
    fn a_method_does_not_take_more_than_it_has() {
        for (code, wrong) in [("aqString.ToUpper('a', 1)", true), ("Log.Message('a', 'b', 300, 0, nil, -1, 1)", true), ("aqString.ToUpper('a')", false), ("aqString.Format('%d%d%d', 1, 2, 3)", false)] {
            let (done, _) = run("U.sd", &format!("function f; begin result := {code}; end;"));
            assert_eq!(done.is_err_and(|e| e.contains("Wrong number of parameters")), wrong, "{code}");
        }
        assert!(run("U.js", "function f() { return aqString.ToUpper('a', 1); }").0.unwrap_err().contains("Wrong number of parameters"));
    }

    /// As TestComplete 15.86 says it: without what it is compared with, `CompareProperty(0, cmpEqual)` was right.
    #[test]
    fn a_method_needs_its_parameters() {
        for (code, wrong) in [
            ("aqObject.CompareProperty(0, 0)", true), ("aqObject.CompareProperty('a', 1)", true), ("aqObject.CompareProperty(0)", true), ("aqObject.CheckProperty(Project, 'FileName', 1)", true),
            ("aqString.Compare('a', 'b')", true), ("aqString.Concat('a')", true), ("aqConvert.CurrencyToFormatStr(1, 2, 0)", true), ("aqString.GetLength()", true), ("aqString.SubString('abc', 1)", true), ("aqDateTime.SetTimeElements(1, 2)", true), ("aqUtils.IsValidIdent()", true),
            ("aqObject.CompareProperty(0, 0, 0)", false), ("aqObject.CompareProperty(0, 0, 0, true)", false), ("aqObject.CheckProperty(Project, 'Name', 1, 'x')", false), ("aqString.Compare('a', 'b', true)", false),
            ("aqString.Find('ab', 'b')", false), ("aqString.SubString('abc', 1, 1)", false), ("aqDateTime.SetTimeElements(1, 2, 3)", false), ("aqString.Trim(' a')", false), ("aqConvert.DateTimeToStr(aqDateTime.Now())", false),
        ] {
            for (file, text) in [("U.sd", format!("function f; begin result := {code}; end;")), ("U.js", format!("function f() {{ return {code}; }}")), ("U.sj", format!("function f() {{ return {code}; }}")),
                ("U.svb", format!("Function f\r\nf = {}\r\nEnd Function", code.replace('\'', "\"")))] {
                let (done, _) = run(file, &text);
                assert_eq!(done.as_ref().is_err_and(|e| e.contains("Wrong number of parameters")), wrong, "{file}: {code}: {done:?}");
                assert!(wrong || done.is_ok(), "{file}: {code}: {done:?}");
            }
        }
    }

    /// What a script leaves in the log, and what it gives.
    fn run(file: &str, code: &str) -> (Result<String, String>, Vec<String>) {
        run_for(20, file, code)
    }

    /// The same, with the time in ms that an object is waited for.
    fn run_for(wait: u64, file: &str, code: &str) -> (Result<String, String>, Vec<String>) {
        let rt = runtime_of(&[(file, code)]);
        rt.config.auto_wait.set(Duration::from_millis(wait));
        rt.log.start("P", "T");
        let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"));
        let said = rt.log.results.borrow()[0].entries.iter().map(|e| format!("{:?} {}", e.level, e.text)).collect();
        (done, said)
    }

    const PROCESS: &str = "Error The process \"NoSuch\" was not found.";

    #[test]
    fn a_script_goes_on_without_the_object() {
        let gone = |what: &str| format!("Error The object \"{what}\" does not exist.");
        let (done, said) = run("U.sd", "function f; var p, v; begin p := Sys.Process('NoSuch'); try p.Close; Log.Message('goes on'); except Log.Message('caught'); end; \
            v := p.Window('X', 'Y').Caption; if p.Visible then Log.Message('yes'); p.Window('X').Text := 'a'; Result := '[' + v + ']' + VarToStr(p.WaitProperty('Exists', True, 5)) + IntToStr(p.ChildCount + Round(1.4)); end;");
        assert_eq!(done, Ok("[]false1".into()));
        assert_eq!(said, [PROCESS.into(), gone("Process(\"NoSuch\")"), "Message goes on".into(), gone("Window(\"X\", \"Y\")"), gone("Process(\"NoSuch\")"), gone("Window(\"X\")"), gone("Process(\"NoSuch\")")]);
        for (file, code) in [
            ("U.js", "function f() { let p = Sys.Process('NoSuch'); try { p.Close(); } catch (e) { return 'caught'; } for (let i = 0; i < p.ChildCount; i++) return i; return p.Exists + 'x'; }"), ("U.sj", "function f() { var p = Sys.Process('NoSuch'); try { p.Close(); } catch (e) { return 'caught'; } return p.Exists + 'x'; }"),
            ("U.svb", "Function f\r\n  Set p = Sys.Process(\"NoSuch\")\r\n  p.Close\r\n  f = LCase(CStr(p.Exists = False)) & \"x\"\r\n  f = \"falsex\"\r\nEnd Function"),
        ] {
            let (done, said) = run(file, code);
            assert_eq!((done, said.len()), (Ok("falsex".into()), if file == "U.js" { 3 } else { 2 }), "{file} {said:?}");
        }
        assert_eq!(run("U.sd", "function f; begin with Sys.Process('NoSuch') do begin Log.Message('in'); Close; Result := IntToStr(3); end; end;").1, [PROCESS.into(), "Message in".into(), gone("Process(\"NoSuch\")")]);
    }

    #[test]
    #[ignore = "needs Python"]
    fn a_script_of_python_goes_on_without_the_object() {
        let (done, said) = run("U.py", "def f():\n    p = Sys.Process('NoSuch')\n    try:\n        p.Close()\n    except Exception:\n        return 'caught'\n    w = p.Window('X').Caption\n    if p.Exists:\n        return 'there'\n    try:\n        return 'yes' if p else 'no'\n    except Exception as e:\n        pass\n    try:\n        return str(w)\n    except Exception as e:\n        return str(e)\n");
        assert_eq!(said.len(), 3, "{said:?}");
        // In a condition or as a text it is an exception.
        assert!(done.as_ref().is_ok_and(|d| d.contains("does not exist")), "{done:?}");
    }

    #[test]
    fn what_it_gives_is_as_in_testcomplete() {
        // This very program is open, and has no windows.
        let me = std::env::current_exe().unwrap();
        let me = crate::process::name_of(&me.to_string_lossy()).to_string();
        let (done, said) = run("U.sd", &format!("function f; var w; begin w := Sys.Process('{me}').Window('No', 'none', 1); w.Click; Result := VarToStr(w.Exists) + VarToStr(aqObject.CheckProperty(w, 'Name', 0, 'x')) \
            + VarToStr(Sys.Process('{me}').WaitWindow('No', 'none', 1, 1).Exists) + w.Name; Sys.Process('{me}').Nothing; end;"));
        assert_eq!(done, Ok("falsefalsefalseNon-existent object".into()));
        assert_eq!(said, ["Error Cannot obtain the window with the window class 'No', window caption 'none' and index 1.", "Error The object \"Window(\"No\", \"none\", 1)\" does not exist.",
            "Error Unable to verify a value with the property checkpoint, because the target object does not exist.", "Error The object \"Window(\"No\", \"none\", 1)\" does not exist.", "Error Unable to find the object Nothing."]);
    }

    /// As TestComplete 15.86 says it: what has not come does not answer as if it were there, and each object of a chain has its error.
    #[test]
    fn what_has_been_waited_for_in_vain_says_nothing() {
        let me = std::env::current_exe().unwrap();
        let me = crate::process::name_of(&me.to_string_lossy()).to_string();
        let gone = |what: &str| format!("Error The object \"{what}\" does not exist.");
        // A busy computer may not answer at once.
        let (done, said) = run_for(20000, "U.sd", &format!("function f; var w; begin w := Sys.Process('{me}').WaitWindow('No', 'none', 1, 1); Result := VarToStr(w.Exists) + VarToStr(w.WaitProperty('Exists', true, 60000)) + w.Name; \
            if w.Visible then Result := 'seen'; w := Sys.Process('{me}').FindChild('WndCaption', 'nobody'); Result := Result + VarToStr(w.Exists) + w.Name; end;"));
        assert_eq!(done, Ok("falsefalseNon-existent objectfalseNon-existent object".into()));
        assert_eq!(said[..2], [gone("Window(\"No\", \"none\", 1)"), gone("Window(\"No\", \"none\", 1)")]);
        assert_eq!(said.len(), 3, "{said:?}");
        let (done, said) = run("U.sd", "function f; var p; begin p := Sys.WaitProcess('NoSuch', 1); Result := VarToStr(p.Exists) + p.WinFormsObject('Main').Name; end;");
        assert_eq!(done, Ok("falseNon-existent object".into()));
        assert_eq!(said, [gone("Process(\"NoSuch\")"), gone("Process(\"NoSuch\").WinFormsObject(\"Main\")")]);
        let (_, said) = run("U.sd", &format!("function f; begin Result := Sys.Process('{me}').Window('No').Other.Name; end;"));
        assert_eq!(said[1..], [gone("Window(\"No\")"), gone("Window(\"No\").Other")]);
    }

    /// What fails for a moment while it is waited for is asked again, and it is only said when it goes on until the end.
    #[test]
    fn a_program_that_does_not_answer_for_a_moment_is_asked_again() {
        let me = std::env::current_exe().unwrap();
        let me = crate::process::name_of(&me.to_string_lossy()).to_string();
        let fails = |times| crate::app::seen::FAILS.set(times);
        for look in ["FindChild('WndCaption', 'nobody')", "WaitUIAObject('nobody', 3000)", "WinFormsObject('nobody')"] {
            fails(2);
            let (done, _) = run_for(3000, "U.sd", &format!("function f; begin Result := VarToStr(Sys.Process('{me}').{look}.Exists); end;"));
            fails(0);
            assert_eq!(done, Ok("false".into()), "{look}");
        }
        fails(u32::MAX);
        let (done, _) = run_for(300, "U.sd", &format!("function f; begin Result := VarToStr(Sys.Process('{me}').FindChild('WndCaption', 'nobody').Exists); end;"));
        fails(0);
        assert!(done.is_err_and(|e| e.contains("does not answer")));
    }

    /// What could not be looked at is not taken as not there.
    #[test]
    fn a_window_that_cannot_be_looked_at_for_a_moment_has_not_gone() {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE};
        let me = std::env::current_exe().unwrap();
        let me = crate::process::name_of(&me.to_string_lossy()).to_string();
        let (tell, told) = std::sync::mpsc::channel();
        let (end, ended) = std::sync::mpsc::channel::<()>();
        let window = std::thread::spawn(move || unsafe {
            // Where nobody sees it.
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, windows::core::w!("STATIC"), windows::core::w!("Still here"), WS_POPUP | WS_VISIBLE, -4000, -4000, 120, 30, None, None, None, None).unwrap();
            tell.send(()).unwrap();
            while ended.recv_timeout(Duration::from_millis(5)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
            let _ = DestroyWindow(h);
        });
        told.recv().unwrap();
        let mut rt = runtime_of(&[("U.sd", "function f; begin Result := Aliases.App.Form.WaitProperty('Exists', false, 600); end; function g; begin Result := Aliases.App.Form.Exists; end; function h; begin Result := Aliases.App.WaitAliasChild('Form', 600).Exists; end;")]);
        let map = format!(r#"<Root><Nodes><Child Name="Sys" Key="{{0}}"><Child Name="App" Key="{{1}}"><Properties><Property Name="ProcessName"><Value Value="{me}"/></Property></Properties><Child Name="Form" Key="{{2}}"><Properties><Property Name="WndCaption"><Value Value="Still here"/></Property></Properties></Child></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{{1}}"><Child Name="Form" Owner="{{2}}"/></Child></LogicalNodes></Root>"#);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap();
        rt.config.auto_wait.set(Duration::from_secs(20));
        rt.log.start("P", "T");
        let call = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text().to_lowercase()).map_err(|e| format!("{e:?}"));
        let there = call("g");
        let fails = &crate::app::seen::FAILS;
        let said: Vec<_> = ["f", "g", "h"].iter().map(|name| {
            fails.set(1);
            (call(name), fails.replace(0))
        }).collect();
        drop(end);
        window.join().unwrap();
        assert_eq!(there, Ok("true".into()));
        assert_eq!(said, [(Ok("false".into()), 0), (Ok("true".into()), 0), (Ok("true".into()), 0)]);
    }

    /// Looking for something in a program that has been closed is an error in the log, and the script goes on.
    #[test]
    fn what_is_looked_for_in_a_closed_program_does_not_stop_the_script() {
        use crate::process::pretended::{self, One};
        let mut rt = runtime_of(&[("U.sd", "var p; procedure first; begin p := Sys.Process('waiting'); end; function f; begin p.Window('X'); Result := 'on'; end; function g; begin Aliases.App.WinFormsObject('A'); Result := 'on'; end;
            function h; begin Result := p.VCLObject('A').Name; end; function close; begin p.Close; Result := 'on'; end; function end_; begin p.Terminate; Result := 'on'; end;
            function both; begin Aliases.App.Close; Aliases.App.Terminate; Result := 'on'; end;")]);
        const MAP: &str = r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Child Name="App" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="waiting"/></Property></Properties></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{1}"/></LogicalNodes></Root>"#;
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
        rt.config.auto_wait.set(Duration::from_millis(20));
        rt.log.start("P", "T");
        let call = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"));
        let errors = || rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Error && e.text == "The object \"Process(\"waiting\")\" does not exist.").count();
        pretended::open(&[One { pid: 11, name: "waiting", path: r"C:\w\waiting.exe" }]);
        call("first").unwrap();
        pretended::open(&[]);
        assert_eq!((call("f"), errors()), (Ok("on".into()), 1));
        assert_eq!((call("g"), errors()), (Ok("on".into()), 2));
        assert_eq!((call("h"), errors()), (Ok("Non-existent object".into()), 3));
        // Closing it is not an error, and ending it is another one. An alias is of any process.
        let last = || rt.log.results.borrow()[0].entries.last().map(|e| (e.level, e.text.clone())).unwrap();
        assert_eq!((call("close"), last()), (Ok("on".into()), (Level::Event, "waiting.Close".into())));
        assert_eq!((call("end_"), last()), (Ok("on".into()), (Level::Error, "The process is already terminated.".into())));
        assert_eq!((call("both"), errors()), (Ok("on".into()), 5));
    }

    /// What nobody does is not written as done, neither once nor each time that it is looked for.
    #[test]
    fn an_action_that_an_object_does_not_have_is_not_done() {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};
        // One that is hidden.
        let h = unsafe { CreateWindowExW(Default::default(), windows::core::w!("Static"), windows::core::w!("Total"), Default::default(), 0, 0, 90, 40, None, None, None, None) }.unwrap();
        for action in ["ClickM", "DblClickR(1, 1)", "ClickItemR('a')", "ClickCellR(0, 0)"] {
            let (done, said) = run_for(400, "U.sd", &format!("function f; begin Sys.FindId({}).{action}; Result := 'on'; end;", h.0 as isize));
            assert_eq!(done, Ok("on".into()));
            assert!(said.len() == 1 && said[0].starts_with("Error Unable to find the object"), "{action}: {said:?}");
        }
        unsafe { DestroyWindow(h) }.unwrap();
    }

    /// With the program closed, an alias is waited for in any use, as it may be opened again, and who stops the run does not have to wait. What was found in it does not come back.
    #[test]
    #[ignore = "opens other programs"]
    fn a_program_that_has_been_closed_may_be_opened_again() {
        use std::os::windows::process::CommandExt;
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};
        let h = unsafe { CreateWindowExW(Default::default(), windows::core::w!("Static"), windows::core::w!("Total"), Default::default(), 0, 0, 90, 40, None, None, None, None) }.unwrap();
        let mut rt = runtime_of(&[("U.sd", &format!("var kept; procedure keep; begin kept := Sys.FindId({}); end; function f; begin Aliases.App.Form.Click; Result := 'on'; end; function g; begin Aliases.App.Close; Result := 'on'; end;
            function h; begin Result := kept.WaitProperty('Enabled', true, 1); end; function i; begin Result := Aliases.App.Form.WaitProperty('Enabled', true, 1); end;", h.0 as isize))]);
        const MAP: &str = r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Child Name="App" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="openguitest-nothing"/></Property></Properties><Child Name="Form" Key="{2}"><Properties><Property Name="WndCaption"><Value Value="None"/></Property></Properties></Child></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{1}"><Child Name="Form" Owner="{2}"/></Child></LogicalNodes></Root>"#;
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
        rt.config.auto_wait.set(Duration::from_millis(1000));
        rt.log.start("P", "T");
        let call = |name: &str| {
            let begun = std::time::Instant::now();
            (rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text()), begun.elapsed())
        };
        let errors = || rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Error).count();
        call("keep").0.unwrap();
        unsafe { DestroyWindow(h) }.unwrap();
        let mut program = std::process::Command::new("cmd").args(["/c", "pause"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).creation_flags(0x0800_0000).spawn().unwrap();
        *rt.agent.borrow_mut() = Some(crate::agent::Agent::attach(program.id()).unwrap());
        let _ = (program.kill(), program.wait());
        for name in ["f", "g", "i"] {
            waited(&rt, 1, || {
                let before = errors();
                assert!(call(name).0.is_ok() && errors() == before + 1, "{name}");
            });
        }
        // It is known at once that this one is not there.
        rt.config.auto_wait.set(Duration::from_secs(3600));
        let before = errors();
        let (done, time) = call("h");
        assert!(done.is_ok_and(|d| d.is_empty()) && time < Duration::from_secs(60) && errors() == before + 1, "{time:?}");
        // The longest time of a test, and the button that stops it.
        for name in ["f", "g", "i"] {
            rt.log.until.set(Some(std::time::Instant::now() + Duration::from_millis(200)));
            let (done, time) = call(name);
            assert!(done.is_err() && time < Duration::from_secs(60), "{name}: {time:?}");
        }
    }

    /// A process that a script keeps is that one: with another one of the same name, what is done would be done to it.
    #[test]
    fn a_process_that_has_been_closed_is_not_the_next_one() {
        use crate::process::pretended::{self, One};
        let one = |pid| One { pid, name: "waiting", path: r"C:\w\waiting.exe" };
        let rt = runtime_of(&[("U.sd", "var p, late; procedure before; begin late := Sys.WaitProcess('waiting', 1); end; procedure first; begin p := Sys.Process('waiting'); end; procedure close; begin p.Terminate; end; function name; begin Result := late.ProcessName; end;
            function f; begin Result := VarToStr(p.Exists) + VarToStr(late.Exists) + VarToStr(Sys.Process('waiting').Exists); end;")]);
        rt.config.auto_wait.set(Duration::from_millis(20));
        rt.log.start("P", "T");
        let call = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"));
        pretended::open(&[]);
        call("before").unwrap();
        pretended::open(&[one(11)]);
        call("first").unwrap();
        assert_eq!(call("f"), Ok("truefalsetrue".into()));
        pretended::open(&[one(12)]);
        assert_eq!(call("f"), Ok("falsefalsetrue".into()));
        // Windows gives its number to another one, that is not closed for it.
        pretended::open(&[one(11)]);
        pretended::LATER.set(1000);
        assert_eq!(call("f"), Ok("falsefalsetrue".into()));
        call("close").unwrap();
        assert_eq!(crate::process::find("waiting"), Some(11));
        pretended::LATER.set(0);
        assert_eq!(call("name"), Ok("Non-existent object".into()));
    }

    /// An alias is looked for in each use, and its `Exists` is one more, in a script and in a step.
    #[test]
    fn an_alias_is_waited_for_when_a_script_asks_whether_it_exists() {
        use crate::process::pretended::{self, One};
        let mut rt = runtime_of(&[("U.sd", "var kept; function f; begin kept := Aliases.App; Result := VarToStr(Aliases.App.Exists); end; function g; begin Result := VarToStr(Aliases.App.Form.Exists); end;
            function h; begin Result := VarToStr(kept.Exists); end; function i; begin Result := VarToStr(Aliases.App.WaitAliasChild('Form', 1).Exists) + Aliases.App.WaitAliasChild('Form', 1).Name; end;")]);
        const MAP: &str = r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Child Name="App" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="waiting"/></Property></Properties><Child Name="Form" Key="{2}"><Properties><Property Name="WndCaption"><Value Value="None"/></Property></Properties></Child></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{1}"><Child Name="Form" Owner="{2}"/></Child></LogicalNodes></Root>"#;
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
        rt.config.auto_wait.set(Duration::from_millis(1000));
        rt.log.start("P", "T");
        let call = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"));
        pretended::open(&[]);
        for name in ["f", "g"] {
            assert_eq!(waited(&rt, 1, || call(name)), Ok("false".into()), "{name}");
        }
        // `WaitAliasChild` waits its own time, and what it gives does not wait.
        rt.config.auto_wait.set(Duration::from_secs(3600));
        assert_eq!(call("i"), Ok("falseNon-existent object".into()));
        assert!(rt.log.results.borrow()[0].entries.iter().any(|e| e.text == "The object \"Form\" does not exist."));
        // A step too, as long as the project says: also what it asks without an alias.
        for code in ["Aliases.App.Exists", "Aliases.App.Form.Exists", "Sys.Process('waiting').Exists"] {
            let e = crate::syntax::parse_expression(code).unwrap();
            assert!(waited(&rt, 1, || rt.eval(&e)).is_ok_and(|v| v.text().eq_ignore_ascii_case("false")), "{code}");
        }
        rt.config.auto_wait.set(Duration::from_secs(3600));
        pretended::open(&[One { pid: 11, name: "waiting", path: r"C:\w\waiting.exe" }]);
        assert_eq!(call("h"), Ok("true".into()));
    }

    /// The property of an object that does not come is an error, and not false; whether it exists is an answer. A step waits for the object before.
    #[test]
    fn a_property_of_what_does_not_come_is_not_waited_for_in_silence() {
        use crate::process::pretended;
        pretended::open(&[]);
        let mut rt = runtime_of(&[("U.sd", "function f; begin Result := Aliases.App.Form.WaitProperty('Enabled', true, 1); end; function g; begin Result := Aliases.App.Form.WaitProperty('Exists', true, 1); end;
            function h; var o; begin o := Aliases.App.WaitAliasChild('Form', 1); Result := o.WaitProperty('Visible', false, 1); end;")]);
        const MAP: &str = r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Child Name="App" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="waiting"/></Property></Properties><Child Name="Form" Key="{2}"><Properties><Property Name="WndCaption"><Value Value="None"/></Property></Properties></Child></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{1}"><Child Name="Form" Owner="{2}"/></Child></LogicalNodes></Root>"#;
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
        rt.config.auto_wait.set(Duration::from_millis(1000));
        rt.log.start("P", "T");
        let call = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text());
        let errors = || rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Error && e.text == "The object \"Form\" does not exist.").count();
        waited(&rt, 1, || {
            let before = errors();
            assert!(call("f").is_ok_and(|g| g.is_empty()) && errors() == before + 1);
        });
        let before = errors();
        assert!(call("g").is_ok_and(|g| g.eq_ignore_ascii_case("false")) && errors() == before);
        assert!(call("h").is_ok_and(|g| g.is_empty()) && errors() == before + 1);
        let step = |code: &str| rt.eval(&crate::syntax::parse_expression(code).unwrap()).map(|v| v.text());
        assert!(matches!(step("Aliases.App.Form.WaitProperty('Enabled', true, 1)"), Err(Flow::Error(why)) if why.contains("does not exist")));
        assert!(waited(&rt, 1, || step("Aliases.App.Form.WaitProperty('Exists', true, 100)")).is_ok_and(|g| g.eq_ignore_ascii_case("false")));
    }

    #[test]
    fn what_a_step_asks_for_is_an_answer() {
        let rt = runtime_of(&[]);
        rt.config.auto_wait.set(Duration::from_millis(20));
        rt.log.start("P", "T");
        let e = crate::syntax::parse_expression("Sys.Process('NoSuch').ChildCount").unwrap();
        assert!(matches!(rt.eval(&e), Err(Flow::Error(m)) if m.contains("is not running")));
        assert!(rt.log.results.borrow()[0].entries.is_empty());
        // The code of a step is a script.
        assert!(rt.run_snippet(&crate::syntax::parse_snippet("Sys.Process('NoSuch').Close").unwrap()).is_ok());
        assert_eq!(rt.log.results.borrow()[0].entries.len(), 2);
    }

    #[test]
    fn the_run_ends_there_when_an_error_stops_it() {
        let rt = runtime_of(&[("U.sd", "function f; begin Sys.Process('NoSuch').Close; Log.Message('not here'); end;")]);
        rt.config.auto_wait.set(Duration::from_millis(20));
        rt.log.start("P", "T");
        rt.log.stops.set(true);
        assert!(matches!(rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]), Err(Flow::Stop { .. })));
        assert!(!rt.log.results.borrow()[0].entries.iter().any(|e| e.text == "not here"));
    }
}
