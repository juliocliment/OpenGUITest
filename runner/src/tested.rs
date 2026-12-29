//! `TestedApps`: the programs of the project, that a script opens and closes, and also adds, changes and takes away. That lasts until the end of the run: the files of the
//! project stay as they are.

use crate::app;
use crate::host::{arg, text};
use crate::project::TestedApp;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::path::Path;

/// `TestedApps.X`, and also its parameters.
struct Tested(String);

fn place(rt: &Runtime, name: &str) -> Option<usize> {
    rt.project.apps.borrow().iter().position(|a| a.name.eq_ignore_ascii_case(name))
}

/// Its folder with the bar, as TestComplete keeps it, and its file.
fn parts(path: &str) -> (String, String) {
    let (folder, file) = path.split_at(path.rfind(['\\', '/']).map_or(0, |i| i + 1));
    (folder.into(), file.into())
}

fn full(a: &TestedApp) -> String {
    if a.folder.is_empty() || a.folder.ends_with(['\\', '/']) { format!("{}{}", a.folder, a.file) } else { format!("{}\\{}", a.folder, a.file) }
}

pub fn call(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    let named = |i: usize| rt.project.apps.borrow().get(i).map(|a| Value::obj(Tested(a.name.clone())));
    // Whether all of those that were open could be closed.
    let all = |what: &str| -> Res<Value> {
        let names: Vec<String> = rt.project.apps.borrow().iter().map(|a| a.name.clone()).collect();
        for n in names {
            Tested(n).invoke(rt, what, &[])?;
        }
        Ok(Value::Bool(true))
    };
    let run = || -> Res<Value> {
        let names: Vec<(String, i64)> = rt.project.apps.borrow().iter().filter(|a| a.launch).map(|a| (a.name.clone(), a.count)).collect();
        for (n, times) in names {
            for _ in 0..times.max(1) {
                app::run_tested_app(rt, &n)?;
            }
        }
        Ok(Value::Empty)
    };
    let add = || -> Res<Value> {
        let (folder, file) = parts(text(a, 0).trim());
        if file.is_empty() {
            return fail("the program is missing");
        }
        let stem = Path::new(&file).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
        let name = (0..).map(|n| if n == 0 { stem.clone() } else { format!("{stem}{n}") }).find(|n| place(rt, n).is_none()).unwrap_or_default();
        let given = |i: usize| a.get(i).filter(|v| !v.is_empty());
        let one = TestedApp { name, file, folder, parameters: text(a, 1), work: text(a, 4), count: given(2).map_or(Ok(1), Value::to_int)?, launch: given(3).map_or(Ok(true), Value::truthy)? };
        rt.project.apps.borrow_mut().push(one);
        Ok(Value::Int(rt.project.apps.borrow().len() as i64 - 1))
    };
    Some(match name.to_ascii_lowercase().as_str() {
        "count" => Ok(Value::Int(rt.project.apps.borrow().len() as i64)),
        "items" => {
            let wanted = arg(a, 0);
            let at = if wanted.is_text() { place(rt, &wanted.text()) } else { wanted.to_int().ok().and_then(|n| usize::try_from(n).ok()) };
            at.and_then(named).ok_or_else(|| Flow::Error(format!("Invalid index of the tested application: '{}'", wanted.text())))
        }
        "find" => Ok(Value::Int(rt.project.apps.borrow().iter().position(|p| full(p).eq_ignore_ascii_case(text(a, 0).trim())).map_or(-1, |i| i as i64))),
        "add" => add(),
        "delete" => arg(a, 0).to_int().map(|n| {
            let mut apps = rt.project.apps.borrow_mut();
            let at = usize::try_from(n).ok().filter(|n| *n < apps.len());
            at.map(|n| apps.remove(n));
            Value::Bool(at.is_some())
        }),
        "clear" => {
            rt.project.apps.borrow_mut().clear();
            Ok(Value::Empty)
        }
        "runall" => run(),
        "closeall" => all("close"),
        "terminateall" => all("terminate"),
        _ => place(rt, name).and_then(named).map(Ok)?,
    })
}

impl Object for Tested {
    fn describe(&self) -> String {
        format!("TestedApps.{}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let own = |what: fn(&TestedApp) -> Value| {
            let apps = rt.project.apps.borrow();
            place(rt, &self.0).map(|i| what(&apps[i])).ok_or_else(|| Flow::Error(format!("the application '{}' does not exist", self.0)))
        };
        match name.to_ascii_lowercase().as_str() {
            "run" => {
                let mut last = app::run_tested_app(rt, &self.0);
                for _ in 1..a.first().filter(|v| !v.is_empty()).map_or(Ok(1), Value::to_int)? {
                    last = last.and_then(|_| app::run_tested_app(rt, &self.0));
                }
                last
            }
            "close" | "terminate" => app::end_tested_app(rt, &own(|a| Value::str(&a.file))?.text(), name, a),
            "params" | "activeparams" | "simpleparams" | "simple" => Ok(Value::obj(Tested(self.0.clone()))),
            // Of the ways to open it that TestComplete has, this is the only one.
            "name" => Ok(Value::str("Simple")),
            "isactive" => Ok(Value::Bool(true)),
            "activate" => Ok(Value::Empty),
            "runas" => fail("RunAs is not implemented: a program is always opened as the user of the tests"),
            "autorunonrecording" => Ok(Value::Bool(false)),
            "itemname" => own(|a| Value::str(&a.name)),
            "launch" => own(|a| Value::Bool(a.launch)),
            "count" => own(|a| Value::Int(a.count)),
            "filename" => own(|a| Value::str(&a.file)),
            "path" | "filepath" => own(|a| Value::str(full(a).strip_suffix(a.file.as_str()).unwrap_or(&a.folder))),
            "fullfilename" => own(|a| Value::str(full(a))),
            "commandlineparameters" => own(|a| Value::str(&a.parameters)),
            "workfolder" => own(|a| Value::str(&a.work)),
            _ => fail(format!("{} has no '{name}'", self.describe())),
        }
    }
    fn assign(&self, rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        let at = place(rt, &self.0).ok_or_else(|| Flow::Error(format!("the application '{}' does not exist", self.0)))?;
        let mut apps = rt.project.apps.borrow_mut();
        let own = &mut apps[at];
        match name.to_ascii_lowercase().as_str() {
            "launch" => own.launch = value.truthy()?,
            "count" => own.count = value.to_int()?,
            "filename" => own.file = value.text(),
            "path" | "filepath" => own.folder = value.text(),
            "fullfilename" => (own.folder, own.file) = parts(&value.text()),
            "commandlineparameters" => own.parameters = value.text(),
            "workfolder" => own.work = value.text(),
            _ => return fail(format!("{}: '{name}' cannot be assigned", self.describe())),
        }
        Ok(())
    }
}
