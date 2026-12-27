//! Runs keyword tests (.tcKDTest) operation by operation.

use crate::app;
use crate::debug;
use crate::host;
use crate::project::{Arg, Cond, Kind, Named, ObjectCheck, Op, Table, load_table};
use crate::report::Level;
use crate::runtime::{KeywordFrame, Runtime};
use crate::value::{Flow, Object, Res, Value, fail};
use std::rc::Rc;
use std::time::Duration;

/// Part of a test: from one step to another, both included, by their positions from the outside in. No position,
/// from the beginning or to the end.
#[derive(Clone, Copy, Debug, Default)]
pub struct Part<'a> {
    pub from: &'a [usize],
    pub to: &'a [usize],
}

impl<'a> Part<'a> {
    /// What of it is inside the step `i`.
    fn inside(self, i: usize) -> Part<'a> {
        let rest = |p: &'a [usize]| if p.first() == Some(&i) { &p[1..] } else { &[] };
        Part { from: rest(self.from), to: rest(self.to) }
    }

    /// Whether those steps exist and can be the first and the last one.
    pub fn check(self, ops: &[Op]) -> Result<(), String> {
        for (at, what) in [(self.from, "it has to begin"), (self.to, "it has to end")] {
            let mut list = ops;
            for (depth, i) in at.iter().enumerate() {
                let shown = || at.iter().map(usize::to_string).collect::<Vec<_>>().join("/");
                let op = list.get(*i).ok_or_else(|| format!("the test has no step {}", shown()))?;
                if depth + 1 < at.len() && matches!(op.kind, Kind::While(_) | Kind::For { .. }) {
                    return Err(format!("the step {} is inside a loop: {what} at the loop", shown()));
                }
                list = &op.children;
            }
        }
        // A step that contains the first one ends after it.
        if !self.to.is_empty() && self.to < self.from && !self.from.starts_with(self.to) {
            return Err("the last step is before the first one".into());
        }
        Ok(())
    }
}

/// Arguments by position; `None` keeps the default value of the parameter.
pub fn run(rt: &Runtime, name: &str, args: Vec<Option<Value>>) -> Res<Value> {
    run_part(rt, name, args, Part::default())
}

pub fn run_part(rt: &Runtime, name: &str, args: Vec<Option<Value>>, part: Part) -> Res<Value> {
    let test = rt.project.keywords.get(&name.to_lowercase()).cloned().ok_or_else(|| Flow::Error(format!("the test '{name}' does not exist")))?;
    if args.len() > test.params.len() {
        return fail(format!("{name}: too many parameters"));
    }
    if rt.keyword_frames.borrow().len() > 50 {
        return fail(format!("{name}: too many nested tests"));
    }
    part.check(&test.ops).map_err(Flow::Error)?;
    let mut args = args.into_iter();
    let params = test.params.iter().map(|(n, default)| {
        let given = args.next().flatten().map_or_else(|| default.clone(), |v| like(default, v));
        (n.to_lowercase(), given)
    }).collect();
    let variables = test.variables.iter().map(|(n, v)| (n.to_lowercase(), v.clone())).collect();
    rt.keyword_frames.borrow_mut().push(KeywordFrame { test: test.name.clone(), params, variables, last: Value::Empty });
    rt.log.steps.borrow_mut().push((test.name.clone(), vec![]));
    let done = block(rt, &test.ops, part);
    rt.log.steps.borrow_mut().pop();
    let frame = rt.keyword_frames.borrow_mut().pop();
    match done {
        Ok(()) => Ok(Value::Empty),
        Err(Flow::Exit) => Ok(frame.map_or(Value::Empty, |f| f.last)),
        Err(e) => Err(e),
    }
}

/// Test items store their parameters as text: they take the type of the default value.
fn like(default: &Value, v: Value) -> Value {
    match (default, &v) {
        (Value::Bool(_), Value::Str(_)) => v.truthy().map(Value::Bool).unwrap_or(v),
        (Value::Int(_), Value::Str(s)) => s.trim().parse().map(Value::Int).unwrap_or(v),
        _ => v,
    }
}

fn frame<T>(rt: &Runtime, f: impl FnOnce(&mut KeywordFrame) -> T) -> T {
    f(rt.keyword_frames.borrow_mut().last_mut().expect("keyword test in progress"))
}

fn value(rt: &Runtime, a: &Arg) -> Res<Value> {
    match a {
        Arg::Value(v) => Ok(v.clone()),
        Arg::Missing => Ok(Value::Empty),
        Arg::Expr(e) => rt.eval(e),
        Arg::LastResult => Ok(frame(rt, |f| f.last.clone())),
        Arg::Parameter(n) => frame(rt, |f| f.params.get(&n.to_lowercase()).cloned()).ok_or_else(|| Flow::Error(format!("the parameter '{n}' does not exist"))),
        Arg::ProjectVariable(n) => {
            rt.variables.borrow().get(&n.to_lowercase()).cloned().ok_or_else(|| Flow::Error(format!("the project variable '{n}' does not exist")))
        }
        Arg::Variable(n) => {
            let key = n.to_lowercase();
            let own = frame(rt, |f| f.variables.get(&key).cloned());
            own.or_else(|| rt.variables.borrow().get(&key).cloned()).ok_or_else(|| Flow::Error(format!("the variable '{n}' does not exist")))
        }
    }
}

fn values(rt: &Runtime, args: &[Named]) -> Res<Vec<Value>> {
    args.iter().map(|n| value(rt, &n.arg)).collect()
}

fn named(rt: &Runtime, args: &[Named], name: &str) -> Res<Value> {
    args.iter().find(|n| n.name.eq_ignore_ascii_case(name)).map_or(Ok(Value::Empty), |n| value(rt, &n.arg))
}

fn set_variable(rt: &Runtime, name: &str, v: Value) {
    let key = name.to_lowercase();
    let own = frame(rt, |f| f.variables.contains_key(&key));
    if own { frame(rt, |f| crate::secret::put(&mut f.variables, key, v)) } else { crate::secret::put(&mut rt.variables.borrow_mut(), key, v) }
}

fn holds(rt: &Runtime, c: &Cond) -> Res<bool> {
    match c {
        Cond::Compare(op, l, r) => {
            let (l, r) = (value(rt, l)?, value(rt, r)?);
            // A control compared with a text stands for its contents.
            let contents = |a: &Value, b: &Value| match a {
                Value::Obj(o) if b.is_text() => app::contents(rt, o),
                _ => a.clone(),
            };
            host::check_condition(i64::from(*op), &contents(&l, &r), &contents(&r, &l), true)
        }
        Cond::Group { and, items } => {
            for i in items {
                if holds(rt, i)? != *and {
                    return Ok(!*and);
                }
            }
            Ok(*and)
        }
    }
}

/// What a test has when it stops at one of its steps.
struct Here<'a>(&'a Runtime);

impl debug::Scope for Here<'_> {
    fn values(&self) -> Vec<debug::Shown> {
        let rt = self.0;
        let mut out = Vec::new();
        if let Some(f) = rt.keyword_frames.borrow().last() {
            if let Some(test) = rt.project.keywords.get(&f.test.to_lowercase()) {
                // As they are written, and in their order.
                out.extend(test.params.iter().filter_map(|(n, _)| Some(debug::shown("parameter", n, f.params.get(&n.to_lowercase())?))));
                out.extend(test.variables.iter().filter_map(|(n, _)| Some(debug::shown("variable", n, f.variables.get(&n.to_lowercase())?))));
            }
            out.push(debug::shown("last", "LastResult", &f.last));
        }
        out.extend(rt.project_values());
        out
    }

    fn set(&mut self, scope: &str, name: &str, text: &str) -> Result<(), String> {
        self.0.set_shown(scope, name, text)
    }

    fn eval(&mut self, code: &str) -> Res<Value> {
        // Something to calculate, or something to do.
        if let Ok(e) = crate::syntax::parse_expression(code) {
            return self.0.eval(&e);
        }
        self.0.run_snippet(&crate::syntax::parse_snippet(code).map_err(Flow::Error)?)
    }
}

fn block(rt: &Runtime, ops: &[Op], part: Part) -> Res<()> {
    rt.log.enter();
    let done = steps(rt, ops, part);
    rt.log.leave(matches!(done, Err(Flow::Error(_))));
    done
}

fn steps(rt: &Runtime, ops: &[Op], part: Part) -> Res<()> {
    // An "Else" follows its "If" as a sibling, sometimes with comments in between.
    let mut taken = true;
    let mut pending: Option<Flow> = None;
    let first = part.from.first().copied();
    for (i, op) in ops.iter().enumerate().skip(first.unwrap_or(0)) {
        if part.to.first().is_some_and(|last| i > *last) {
            break;
        }
        if rt.log.ends() {
            return Err(Flow::Stop { all: false });
        }
        rt.log.step(i);
        if !(pending.is_some() && !matches!(op.kind, Kind::Finally)) {
            let quiet = matches!(op.kind, Kind::Comment | Kind::Indicator) || matches!(op.kind, Kind::Else) && taken;
            debug::before(rt, || rt.log.steps.borrow().last().map_or(debug::Place::Step(String::new(), vec![]), |(t, p)| debug::Place::Step(t.to_lowercase(), p.clone())), quiet, &mut Here(rt))?;
        }
        let part = part.inside(i);
        // Those that contain the first step are entered whatever their condition says, and so is an "Else" chosen as such.
        let begins = first == Some(i) && (!part.from.is_empty() || matches!(op.kind, Kind::Else));
        if let Kind::Finally = op.kind {
            block(rt, &op.children, part)?;
            if let Some(e) = pending.take() {
                return Err(e);
            }
            continue;
        }
        if pending.is_some() {
            continue;
        }
        match &op.kind {
            Kind::If(c) => {
                taken = begins || waiting(rt, op.wait, || holds(rt, c))?;
                if taken {
                    block(rt, &op.children, part)?;
                }
            }
            Kind::IfObject(o, check) => {
                taken = begins || waiting(rt, op.wait, || {
                    // An object that cannot be reached is one that does not exist: it is what is asked.
                    let object = match rt.eval(o) {
                        Err(Flow::Error(why)) => crate::app::missing(why),
                        r => r?,
                    };
                    object_is(rt, &object, *check)
                })?;
                if taken {
                    block(rt, &op.children, part)?;
                }
            }
            Kind::Else => {
                if begins || !taken {
                    block(rt, &op.children, part)?;
                }
                taken = true;
            }
            Kind::Try => pending = block(rt, &op.children, part).err(),
            Kind::Group(name) => {
                rt.log.push_folder(name);
                let done = block(rt, &op.children, part);
                rt.log.pop_folder();
                done?;
            }
            // The wait is for the object of the step, not for the steps inside.
            Kind::Keyword { .. } | Kind::While(_) | Kind::For { .. } => step(rt, op)?,
            _ => waiting(rt, op.wait, || step(rt, op))?,
        }
    }
    pending.map_or(Ok(()), Err)
}

/// Does something with the longest wait of the step, when it has its own.
fn waiting<T>(rt: &Runtime, wait: Option<Duration>, f: impl FnOnce() -> Res<T>) -> Res<T> {
    let Some(wait) = wait else { return f() };
    let before = rt.config.auto_wait.replace(wait);
    let r = f();
    rt.config.auto_wait.set(before);
    r
}

fn object_is(rt: &Runtime, o: &Value, check: ObjectCheck) -> Res<bool> {
    let Value::Obj(o) = o else { return Ok(false) };
    let read = |p: &str| o.invoke(rt, p, &[]).and_then(|v| v.truthy());
    if !read("Exists")? {
        return Ok(matches!(check, ObjectCheck::NotVisible));
    }
    match check {
        ObjectCheck::Exists => Ok(true),
        ObjectCheck::Visible => read("VisibleOnScreen"),
        ObjectCheck::NotVisible => read("VisibleOnScreen").map(|v| !v),
        ObjectCheck::Enabled => read("Enabled"),
        ObjectCheck::Unknown => fail("unknown check of an object"),
    }
}

fn step(rt: &Runtime, op: &Op) -> Res<()> {
    match &op.kind {
        Kind::Comment | Kind::Indicator => {}
        Kind::Action { object, method, args, menu } => {
            let args = values(rt, args)?;
            let done = (|| -> Res<Value> {
                let Value::Obj(o) = rt.eval(object)? else { return fail("the operation does not point to an object") };
                if *menu { app::click_menu(rt, &o, &args) } else { app::act(rt, &o, method, &args) }
            })();
            match done {
                Ok(v) => frame(rt, |f| f.last = v),
                // Like TestComplete: a failed action is an error in the log and the test goes on.
                Err(Flow::Error(m)) => rt.log.add(Level::Error, m, ""),
                Err(e) => return Err(e),
            }
        }
        Kind::Script { unit, routine, args } => {
            let r = rt.find_routine(Some(unit), routine).ok_or_else(|| Flow::Error(format!("{unit}.{routine} does not exist")))?;
            crate::status::action(|| format!("{unit}.{routine}"));
            let v = rt.call(&r, values(rt, args)?)?;
            frame(rt, |f| f.last = v);
        }
        Kind::Keyword { test, args } => {
            let called = rt.project.keywords.get(&test.to_lowercase()).cloned().ok_or_else(|| Flow::Error(format!("the test '{test}' does not exist")))?;
            let mut by_position: Vec<Option<Value>> = vec![None; called.params.len()];
            for a in args {
                let Some(i) = called.params.iter().position(|(n, _)| n.eq_ignore_ascii_case(&a.name)) else { continue };
                if !matches!(a.arg, Arg::Missing) {
                    by_position[i] = Some(value(rt, &a.arg)?);
                }
            }
            rt.log.push_folder(test);
            let v = run(rt, test, by_position);
            rt.log.pop_folder();
            let v = v?;
            frame(rt, |f| f.last = v);
        }
        Kind::While(c) => {
            while holds(rt, c)? {
                if rt.log.ends() {
                    return Err(Flow::Stop { all: false });
                }
                block(rt, &op.children, Part::default())?;
            }
        }
        Kind::For { var, from, to, step, .. } => {
            let (mut i, end) = (value(rt, from)?.to_int()?, value(rt, to)?.to_int()?);
            let step = value(rt, step)?.to_int().ok().filter(|s| *s != 0).unwrap_or(1);
            while if step > 0 { i <= end } else { i >= end } {
                set_variable(rt, var, Value::Int(i));
                block(rt, &op.children, Part::default())?;
                i += step;
            }
        }
        Kind::SetVariable { name, project, value: v } => {
            let v = value(rt, v)?;
            if matches!(&v, Value::Str(t) if t.is_empty()) {
                // Usually read from the screen: it explains the comparisons that fail afterwards.
                rt.log.add(Level::Message, format!("the variable {name} is left empty"), "");
            }
            if *project {
                crate::secret::put(&mut rt.variables.borrow_mut(), name.to_lowercase(), v);
            } else {
                set_variable(rt, name, v);
            }
        }
        Kind::CheckProperty(args) => {
            let (o, property) = (named(rt, args, "Object")?, named(rt, args, "Property")?.text());
            let Value::Obj(o) = o else { return fail("check on something that is not an object") };
            match app::read_property(rt, &o, &property) {
                Ok(actual) => compare(rt, args, &format!("{}.{property}", crate::app::shown(rt, &*o)), &actual, Level::Checkpoint)?,
                Err(Flow::Error(m)) => {
                    rt.log.add(Level::Error, m, "");
                    frame(rt, |f| f.last = Value::Bool(false));
                }
                Err(e) => return Err(e),
            }
        }
        Kind::CompareProperty(args) => {
            let actual = named(rt, args, "Property")?;
            // For TestComplete it is not a checkpoint.
            compare(rt, args, "valor", &actual, Level::Message)?;
        }
        Kind::CheckTable(name) => {
            let ok = match check_table(rt, name) {
                Err(Flow::Error(m)) => {
                    rt.log.as_testcomplete(|| Some(crate::said::stored("table", name, false)));
                    rt.log.add(Level::Error, format!("table {name}: {m}"), "");
                    false
                }
                r => r?,
            };
            frame(rt, |f| f.last = Value::Bool(ok));
        }
        Kind::CheckPicture(name, args) => {
            let ok = match check_picture(rt, name, args) {
                Err(Flow::Error(m)) => {
                    rt.log.as_testcomplete(|| Some(crate::said::stored("region", name, false)));
                    rt.log.add(Level::Error, format!("picture {name}: {m}"), "");
                    false
                }
                r => r?,
            };
            frame(rt, |f| f.last = Value::Bool(ok));
        }
        Kind::CheckFile(name, args) => {
            let ok = match check_file(rt, name, args) {
                Err(Flow::Error(m)) => {
                    rt.log.as_testcomplete(|| Some(crate::said::stored("file", name, false)));
                    rt.log.add(Level::Error, format!("file {name}: {m}"), "");
                    false
                }
                r => r?,
            };
            frame(rt, |f| f.last = Value::Bool(ok));
        }
        Kind::Message(kind, args) => {
            let level = [Level::Message, Level::Error, Level::Warning, Level::Event].get(*kind as usize).copied().unwrap_or(Level::Message);
            let v = values(rt, args)?;
            rt.log.add(level, v.first().map(|v| v.text()).unwrap_or_default(), v.get(1).map(|v| v.text()).unwrap_or_default());
        }
        Kind::PushFolder(args) => rt.log.push_folder(&values(rt, args)?.first().map(|v| v.text()).unwrap_or_default()),
        Kind::PopFolder => rt.log.pop_folder(),
        Kind::Delay(args) => {
            crate::status::action(|| "pause".into());
            let ms = values(rt, args)?.first().map(|v| v.to_int()).transpose()?.unwrap_or(0);
            crate::host::delay(rt, ms);
        }
        Kind::Code(code) => {
            let v = rt.run_snippet(code)?;
            frame(rt, |f| f.last = v);
        }
        Kind::RunApp(name) => {
            app::run_tested_app(rt, name)?;
        }
        Kind::Process { name, method, index, args } => match app::act_process(rt, name, *index, method, &values(rt, args)?) {
            Ok(v) => frame(rt, |f| f.last = v),
            // As with the controls: the test goes on.
            Err(Flow::Error(m)) => rt.log.add(Level::Error, m, ""),
            Err(e) => return Err(e),
        },
        Kind::Stop(args) => {
            let message = named(rt, args, "ErrorMessage")?.text();
            if !message.is_empty() {
                rt.log.add(Level::Error, message, "");
            }
            return Err(Flow::Stop { all: !named(rt, args, "CurrentTestOnly")?.truthy()? });
        }
        Kind::Return(args) => {
            let v = values(rt, args)?.into_iter().next().unwrap_or(Value::Empty);
            frame(rt, |f| f.last = v);
            return Err(Flow::Exit);
        }
        Kind::If(_) | Kind::IfObject(..) | Kind::Else | Kind::Try | Kind::Finally | Kind::Group(_) => unreachable!("handled by block"),
    }
    Ok(())
}

fn compare(rt: &Runtime, args: &[Named], what: &str, actual: &Value, good: Level) -> Res<()> {
    let (code, expected) = (named(rt, args, "Condition")?.to_int()?, named(rt, args, "Value")?);
    let case = named(rt, args, "CaseSensitive")?;
    let case = case.is_empty() || case.truthy()?;
    let ok = host::check_condition(code, actual, &expected, case)?;
    // In the other one it is an expression, that would be calculated twice.
    let property = if good == Level::Checkpoint { named(rt, args, "Property")?.text() } else { String::new() };
    rt.log.as_testcomplete(|| (ok && good == Level::Checkpoint).then(|| crate::said::property(&property, code, &expected, case)).flatten());
    host::report_check(rt, ok, what, code, actual, &expected, good);
    // The next operation may ask how it went.
    frame(rt, |f| f.last = Value::Bool(ok));
    Ok(())
}

fn table(rt: &Runtime, name: &str) -> Res<Table> {
    let path = rt.project.tables.get(&name.to_lowercase()).ok_or_else(|| Flow::Error(format!("the table '{name}' does not exist")))?;
    load_table(path).map_err(Flow::Error)
}

/// Compares a stored table with the control it was taken from.
fn check_table(rt: &Runtime, name: &str) -> Res<bool> {
    let t = table(rt, name)?;
    let e = crate::syntax::parse_expression(&t.object).map_err(Flow::Error)?;
    let Value::Obj(o) = rt.eval(&e)? else { return fail("it does not point to an object") };
    let actual = app::control_rows(rt, &o, t.columns.iter().map(|c| c.at + 1).max().unwrap_or(0))?;
    let differences = table_differences(&t, &actual);
    if differences.is_empty() {
        rt.log.as_testcomplete(|| Some(crate::said::stored("table", name, true)));
        rt.log.add(Level::Checkpoint, format!("table {name}: right"), "");
    } else {
        let text = format!("table {name}: it is not the same: {}", differences.iter().take(10).cloned().collect::<Vec<_>>().join("; "));
        rt.log.as_testcomplete(|| Some(crate::said::stored("table", name, false)));
        rt.log.add_table(text, whole_table(rt, &o, &actual));
    }
    Ok(differences.is_empty())
}

/// All that the control has, also the columns that are not compared, to bring the stored table up to date. Nothing
/// when it is no longer what was compared.
fn whole_table(rt: &Runtime, o: &Rc<dyn Object>, compared: &[Vec<String>]) -> Option<String> {
    let table = app::whole_control(rt, o).ok()?;
    let same = table.rows.len() == compared.len() && table.rows.iter().zip(compared).all(|(a, b)| a.iter().zip(b).all(|(a, b)| a == b));
    same.then(|| table.json().to_string())
}

/// Compares two files, byte by byte.
fn same_file(stored: &std::path::Path, other: &std::path::Path, allowed: i64) -> Res<()> {
    let read = |p: &std::path::Path| std::fs::read(p).map_err(|e| Flow::Error(format!("{}: {e}", p.display())));
    let (stored, found) = (read(stored)?, read(other)?);
    let different = stored.iter().zip(&found).filter(|(a, b)| a != b).count() + stored.len().abs_diff(found.len());
    if different as i64 > allowed {
        return fail(format!("{different} different bytes (it has {} and the stored one {})", found.len(), stored.len()));
    }
    Ok(())
}

/// `Files` in the scripts: `Files.Report.Check(path)` and `Files.Compare(one, other)`. As in the steps, a difference is an error of the
/// test, and what it returns says whether they are the same.
pub fn files(rt: &Runtime, name: &str, args: &[Value]) -> Option<Res<Value>> {
    if name.eq_ignore_ascii_case("compare") {
        let at = |i: usize| host::readable(rt, &args.get(i).map(Value::text).unwrap_or_default());
        return Some(Ok(told(rt, &format!("{} y {}", at(0).display(), at(1).display()), same_file(&at(0), &at(1), 0))));
    }
    rt.project.pictures.contains_key(&name.to_lowercase()).then(|| Ok(Value::obj(StoredFile(name.into()))))
}

fn told(rt: &Runtime, what: &str, r: Res<()>) -> Value {
    match &r {
        Ok(()) => rt.log.add(Level::Checkpoint, format!("file {what}: right"), ""),
        Err(Flow::Error(m)) => rt.log.add(Level::Error, format!("file {what}: {m}"), ""),
        Err(_) => {}
    }
    Value::Bool(r.is_ok())
}

struct StoredFile(String);

impl Object for StoredFile {
    fn describe(&self) -> String {
        format!("Files.{}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let stored = &rt.project.pictures[&self.0.to_lowercase()];
        match name.to_ascii_lowercase().as_str() {
            "name" => Ok(Value::str(&self.0)),
            "check" => {
                let other = a.first().ok_or_else(|| Flow::Error("the file to be checked is missing".into()))?;
                Ok(told(rt, &self.0, same_file(stored, &host::readable(rt, &other.text()), 0)))
            }
            _ => fail(format!("a stored file has no '{name}'")),
        }
    }
}

/// Compares a file with a stored one.
fn check_file(rt: &Runtime, name: &str, args: &[Named]) -> Res<bool> {
    let path = rt.project.pictures.get(&name.to_lowercase()).ok_or_else(|| Flow::Error("it is not in the project".into()))?;
    same_file(path, &host::readable(rt, &named(rt, args, "FileName")?.text()), named(rt, args, "AllowedDifference").and_then(|v| v.to_int()).unwrap_or(0))?;
    rt.log.as_testcomplete(|| Some(crate::said::stored("file", name, true)));
    rt.log.add(Level::Checkpoint, format!("file {name}: right"), "");
    Ok(true)
}

/// Compares a control, or a part of it, with a stored picture.
fn check_picture(rt: &Runtime, name: &str, args: &[Named]) -> Res<bool> {
    let path = rt.project.pictures.get(&name.to_lowercase()).ok_or_else(|| Flow::Error("it is not in the project".into()))?;
    let stored = crate::screen::load(path).map_err(Flow::Error)?;
    let Value::Obj(what) = named(rt, args, "Picture")? else { return fail("it is not compared with any control") };
    let shown = app::picture_of(rt, &what)?;
    let limit = |n: &str| named(rt, args, n).and_then(|v| v.to_int()).unwrap_or(0);
    let colour = limit("ColorTolerance").clamp(0, 255) as u8;
    match stored.different(&shown, colour) {
        Some(n) if n as i64 <= limit("PixelTolerance") => {
            rt.log.as_testcomplete(|| Some(crate::said::stored("region", name, true)));
            rt.log.add(Level::Checkpoint, format!("picture {name}: right"), "");
            Ok(true)
        }
        Some(n) => fail(format!("{n} different pixels of {} ({:.1} %)", stored.width * stored.height, 100.0 * n as f64 / (stored.width * stored.height) as f64)),
        None => fail(format!("it measures {}×{} and the stored one {}×{}", shown.width, shown.height, stored.width, stored.height)),
    }
}

/// With key columns, rows are matched by key; otherwise by position.
fn table_differences(t: &Table, actual: &[Vec<String>]) -> Vec<String> {
    let mut out = Vec::new();
    let keys: Vec<usize> = t.columns.iter().enumerate().filter(|(_, c)| c.key).map(|(i, _)| i).collect();
    if keys.is_empty() && if t.partial { actual.len() < t.rows.len() } else { actual.len() != t.rows.len() } {
        out.push(format!("it has {} rows and should have {}", actual.len(), t.rows.len()));
    }
    let shown = |row: &Vec<String>, c: usize| -> String { row.get(t.columns.get(c).map_or(c, |c| c.at)).cloned().unwrap_or_default() };
    for (r, row) in t.rows.iter().enumerate() {
        let found = if keys.is_empty() { actual.get(r) } else { actual.iter().find(|a| keys.iter().all(|&k| row.get(k).is_some_and(|c| c.matches(&shown(a, k))))) };
        let Some(found) = found else {
            out.push(format!("the row {r} is missing"));
            continue;
        };
        for (c, expected) in row.iter().enumerate() {
            let got = shown(found, c);
            if !expected.matches(&got) {
                out.push(format!("row {r}, column {} is '{got}' and should be '{}'", t.columns.get(c).map_or("?", |c| &c.name), expected.text));
            }
        }
    }
    out
}

/// `Tables.X` for scripts.
pub fn table_object(rt: &Runtime, name: &str) -> Option<Res<Value>> {
    rt.project.tables.contains_key(&name.to_lowercase()).then(|| table(rt, name).map(|t| Value::obj(TableObject(Rc::new(t)))))
}

struct TableObject(Rc<Table>);

impl Object for TableObject {
    fn describe(&self) -> String {
        format!("Tables.{}", self.0.name)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(&self.0.name),
            "rowcount" => Value::Int(self.0.rows.len() as i64),
            "columncount" => Value::Int(self.0.columns.len() as i64),
            "values" => {
                let at = |i: usize| a.get(i).map_or(Ok(0), |v| v.to_int()).map(|n| n as usize);
                let cell = self.0.rows.get(at(0)?).and_then(|r| r.get(at(1).unwrap_or(usize::MAX)));
                Value::str(&cell.ok_or_else(|| Flow::Error("the cell is outside the table".into()))?.text)
            }
            "check" => {
                Value::Bool(check_table(rt, &self.0.name)?)
            }
            _ => return fail(format!("a table has no '{name}'")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Cell, Column};

    fn t(key: bool, rows: &[&[&str]]) -> Table {
        let columns = ["a", "b"].iter().enumerate().map(|(i, n)| Column { name: n.to_string(), key: key && i == 0, at: i }).collect();
        Table { name: "t".into(), object: String::new(), columns, partial: false, rows: rows.iter().map(|r| r.iter().map(|c| Cell { text: c.to_string(), number: None, ignored: false }).collect()).collect() }
    }

    #[test]
    fn tables_match_by_position_or_by_key() {
        let actual = vec![vec!["2".to_string(), "y".into()], vec!["1".into(), "x".into()]];
        assert_eq!(table_differences(&t(true, &[&["1", "x"], &["2", "y"]]), &actual).len(), 0);
        assert_eq!(table_differences(&t(false, &[&["1", "x"], &["2", "y"]]), &actual).len(), 4);
        assert_eq!(table_differences(&t(false, &[&["2", "y"]]), &actual).len(), 1);
        let first = Table { partial: true, ..t(false, &[&["2", "y"]]) };
        assert_eq!(table_differences(&first, &actual).len(), 0);
        assert_eq!(table_differences(&t(true, &[&["3", "z"]]), &actual), ["the row 0 is missing"]);
    }

    #[test]
    fn tables_leave_columns_out_and_keep_numbers_without_format() {
        let actual = vec![vec!["a".to_string(), "x".into(), "1.044,50".into()]];
        let mut table = t(false, &[&["a", "1044.5"]]);
        table.columns[1].at = 2;
        assert_eq!(table_differences(&table, &actual).len(), 1);
        table.rows[0][1].number = Some(1044.5);
        assert_eq!(table_differences(&table, &actual).len(), 0);
    }
}
