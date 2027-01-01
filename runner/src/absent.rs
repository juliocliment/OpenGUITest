//! What a script does with an object of the program that does not exist. As in TestComplete it is not an exception: each use of it is an error in the log, it gives
//! nothing, and the script goes on. A `try` does not see it.
//!
//! Only in the code of the scripts. What a step of a keyword test looks at is an answer for that step, that knows what to do when there is none.

use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::rc::Rc;

/// An object that was looked for and is not there, by the way that it was asked for: `Window("X")`. As a value it is nothing: false, zero and an empty text.
pub struct Absent(pub String);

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

/// `why` is what is known besides what TestComplete says.
fn say(rt: &Runtime, object: &str, member: &str, why: &str) {
    let more = format!("You are trying to call the \"{member}\" method or property of the \"{object}\" object that does not exist.");
    rt.note(Level::Error, format!("The object \"{object}\" does not exist."), if why.is_empty() { more } else { format!("{more}\n{why}") });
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
            let gone = args.first().is_some_and(|p| p.text().eq_ignore_ascii_case("Exists")) && args.get(1).is_some_and(|v| v.same(&Value::Bool(false)));
            return Ok(Value::Bool(gone));
        }
        if !GIVES.contains(&low.as_str()) {
            say(rt, &self.0, name, "");
        }
        Ok(instead(name, args))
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
    !rt.asking.get() && !rt.debug.as_ref().is_some_and(|d| d.is_asking())
}

/// Whether an error is that of an object that is not there, and not another one.
pub fn says_lost(rt: &Runtime, why: &str) -> bool {
    rt.lost.borrow().as_ref().is_some_and(|l| l.why == why)
}

/// The object that an error says that does not exist, once.
fn taken(rt: &Runtime, e: &Flow) -> Option<Lost> {
    let Flow::Error(why) = e else { return None };
    if rt.lost.borrow().as_ref().is_none_or(|l| l.why != *why) || !goes_on(rt) {
        return None;
    }
    rt.lost.take()
}

/// Whether an error says that a control does not have what it is asked for.
fn no_member(rt: &Runtime, o: &Rc<dyn Object>, e: &Flow, member: &str) -> bool {
    matches!(e, Flow::Error(why) if why.contains(&format!(" has no '{member}'"))) && crate::app::of_program(&**o) && goes_on(rt)
}

/// Whether it failed because an object does not exist, or does not have something, in a script. It is said here.
fn is_lost(rt: &Runtime, e: &Flow, o: &Rc<dyn Object>, name: &str, args: &[Value]) -> bool {
    let Flow::Error(why) = e else { return false };
    if let Some(l) = taken(rt, e) {
        say(rt, &l.object, name, &l.why);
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
        Err(e) if no_member(rt, o, &e, first) => format!("Unable to perform a property checkpoint, because the object does not have a property named \"{property}\"."),
        r => return r.map(Some),
    };
    rt.note(Level::Error, why, "");
    Ok(None)
}

/// What an object that is not there gives after its error.
fn instead(name: &str, args: &[Value]) -> Value {
    if ["name", "fullname"].contains(&name.to_ascii_lowercase().as_str()) { Value::str("Non-existent object") } else { Value::obj(Absent(written(name, args))) }
}

/// What a script gets when it asks an object for something.
pub fn asked(rt: &Runtime, o: &Rc<dyn Object>, name: &str, args: &[Value]) -> Res<Value> {
    use openguitest_formats::steps::{fewest_parameters, most_parameters};
    if crate::host::is_global(&**o) && (!args.is_empty() && most_parameters(&o.describe(), name).is_some_and(|most| args.len() > most) || args.len() < fewest_parameters(&o.describe(), name)) {
        return fail("Wrong number of parameters or invalid property assignment");
    }
    let done = o.invoke(rt, name, args);
    match done {
        // `Sys.Process` looks for it at once, and says that it is not there.
        Ok(Value::Obj(p)) if name.eq_ignore_ascii_case("process") && goes_on(rt) && crate::app::process_missing(rt, &p)? => {
            rt.note(Level::Error, format!("The process \"{}\" was not found.", p.describe()), format!("Name = {}, Index = -1", p.describe()));
            Ok(Value::obj(Absent(written("Process", args))))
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
                Ok(Value::obj(Absent(written(name, args))))
            }
            done => done.map(Value::Obj),
        },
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
        let rt = runtime_of(&[(file, code)]);
        rt.config.auto_wait.set(Duration::from_millis(20));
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
