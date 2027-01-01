//! Runs keyword tests (.tcKDTest) operation by operation.

use crate::app;
use crate::debug;
use crate::host;
use crate::project::{Arg, Cond, Kind, Named, ObjectCheck, Op, Table, load_table};
use crate::report::Level;
use crate::runtime::{KeywordFrame, Runtime};
use crate::value::{Flow, Object, Res, Value, fail};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The code that TestComplete gives to what goes wrong in a script. Its other steps have codes of their own, that are not known here.
const UNEXPECTED: i64 = -2147418113;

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
                if depth + 1 < at.len() && matches!(op.kind, Kind::While(_) | Kind::For { .. } | Kind::DataLoop { .. }) {
                    return Err(format!("the step {} is inside a loop: {what} at the loop", shown()));
                }
                if depth + 1 < at.len() && let Kind::Unknown(of) = &op.kind {
                    return Err(format!("the step {} is inside of one that is not run: {of}", shown()));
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
    let test = rt.project.keywords.get(&name.to_lowercase()).cloned();
    let args = args.into_iter().enumerate().map(|(i, a)| match (test.as_ref().and_then(|t| t.params.get(i)), a) {
        (Some((_, default)), Some(v)) => Some(like(default, v)),
        (_, a) => a,
    }).collect();
    run_part(rt, name, args, Part::default())
}

/// What the plan gives to each parameter of a test. A variable is read now, and keeps its own kind; one that does not exist gives nothing, as
/// in TestComplete.
pub fn planned(rt: &Runtime, test: &crate::project::KeywordTest, given: &[(String, Arg)]) -> Vec<Option<Value>> {
    test.params.iter().map(|(n, default)| {
        let (_, a) = given.iter().find(|(p, _)| p.eq_ignore_ascii_case(n))?;
        Some(match a {
            Arg::Value(v) => like(default, v.clone()),
            _ => from_plan(rt, a),
        })
    }).collect()
}

/// The value of something of the plan.
pub fn from_plan(rt: &Runtime, a: &Arg) -> Value {
    value(rt, a).unwrap_or(Value::Empty)
}

pub fn run_part(rt: &Runtime, name: &str, args: Vec<Option<Value>>, part: Part) -> Res<Value> {
    let test = rt.project.keywords.get(&name.to_lowercase()).cloned().ok_or_else(|| Flow::Error(format!("the test '{name}' does not exist")))?;
    // Its steps are not of the script that has called it.
    let _spoken = crate::engine::Spoken::new(None);
    if args.len() > test.params.len() {
        return fail(format!("{name}: too many parameters"));
    }
    if rt.keyword_frames.borrow().len() > 50 {
        return fail(format!("{name}: too many nested tests"));
    }
    part.check(&test.ops).map_err(Flow::Error)?;
    let mut args = args.into_iter();
    let params = test.params.iter().map(|(n, default)| {
        let given = args.next().flatten().unwrap_or_else(|| default.clone());
        (n.to_lowercase(), given)
    }).collect();
    let variables = test.variables.iter().map(|(n, v)| (n.to_lowercase(), crate::data::begun(v))).collect();
    rt.keyword_frames.borrow_mut().push(KeywordFrame { test: test.name.clone(), params, variables, last: Value::Empty });
    rt.log.steps.borrow_mut().push((test.name.clone(), vec![]));
    rt.before_tests.borrow_mut().push(rt.calls.borrow().len());
    // What a step does not find is for the step; the scripts that it calls are apart.
    let done = rt.within(true, || block(rt, &test.ops, part));
    rt.log.steps.borrow_mut().pop();
    rt.before_tests.borrow_mut().pop();
    let frame = rt.keyword_frames.borrow_mut().pop();
    match done {
        Ok(()) => Ok(Value::Empty),
        Err(Flow::Exit) => Ok(frame.map_or(Value::Empty, |f| f.last)),
        Err(Flow::Jump(label)) => fail(format!("{name}: there is no label '{label}'")),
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

/// The last result after a step that is not known: nobody knows what it would have been, and the one of an earlier step must not pass for it.
struct Lost(String);

impl Object for Lost {
    fn describe(&self) -> String {
        "that of a step that has not been run".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, _name: &str, _a: &[Value]) -> Res<Value> {
        fail(self.0.clone())
    }
}

fn value(rt: &Runtime, a: &Arg) -> Res<Value> {
    match a {
        Arg::Value(v) => Ok(v.clone()),
        Arg::Missing => Ok(Value::Empty),
        Arg::Expr(e) => rt.eval(e),
        Arg::LastResult => match &frame(rt, |f| f.last.clone()) {
            Value::Obj(o) if let Some(Lost(why)) = o.as_any().downcast_ref() => fail(why.clone()),
            v => Ok(v.clone()),
        },
        Arg::Column(of, name) => match value(rt, of)? {
            Value::Obj(rows) => rows.invoke(rt, "Value", &[Value::str(name)]),
            _ => fail(format!("the variable with the column '{name}' has no data")),
        },
        Arg::Parameter(n) => frame(rt, |f| f.params.get(&n.to_lowercase()).cloned()).ok_or_else(|| Flow::Error(format!("the parameter '{n}' does not exist"))),
        Arg::ProjectVariable(n) => {
            rt.variables.borrow().get(&n.to_lowercase()).cloned().ok_or_else(|| Flow::Error(format!("the project variable '{n}' does not exist")))
        }
        Arg::SuiteVariable(n) => {
            rt.suite.variables.borrow().get(&n.to_lowercase()).cloned().ok_or_else(|| Flow::Error(format!("the suite variable '{n}' does not exist")))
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
            let before = rt.deciding.replace(true);
            let both = value(rt, l).and_then(|l| Ok((l, value(rt, r)?)));
            rt.deciding.set(before);
            let (l, r) = both?;
            // What an object that is not there gives is not true nor false, nor anything else, as a null.
            let nothing = |v: &Value| matches!(v, Value::Obj(o) if app::is_nowhere(&**o));
            if *op <= 5 && (nothing(&l) && !r.is_empty() || nothing(&r) && !l.is_empty()) {
                return Ok(*op == 1);
            }
            // A control compared with a text stands for its contents.
            let contents = |a: &Value, b: &Value| match a {
                Value::Obj(o) if b.is_text() => app::contents(rt, o),
                _ => a.clone(),
            };
            host::holds(i64::from(*op), &contents(&l, &r), &contents(&r, &l))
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

/// Where a label is: among these steps or inside of any of them. TestComplete goes in without looking at the condition, and does what is left of those
/// steps once, though they are in a loop.
fn label(ops: &[Op], name: &str) -> Option<Vec<usize>> {
    let own = |l: &str| l.trim().eq_ignore_ascii_case(name.trim());
    ops.iter().position(|o| matches!(&o.kind, Kind::Label(l) if own(l))).map(|i| vec![i])
        .or_else(|| ops.iter().enumerate().filter(|(_, o)| !matches!(o.kind, Kind::Unknown(_))).find_map(|(i, o)| Some([vec![i], label(&o.children, name)?].concat())))
}

/// The steps in their order, and again from a label when there is a jump to one of them.
fn steps(rt: &Runtime, ops: &[Op], part: Part) -> Res<()> {
    let mut from: Vec<usize> = part.from.to_vec();
    loop {
        match in_order(rt, ops, Part { from: &from, to: part.to }) {
            Err(Flow::Jump(to)) => match label(ops, &to) {
                Some(at) => from = at,
                None => return Err(Flow::Jump(to)),
            },
            done => return done,
        }
    }
}

fn in_order(rt: &Runtime, ops: &[Op], part: Part) -> Res<()> {
    // An "Else" follows its "If" as a sibling, sometimes with comments in between.
    let mut taken = true;
    let mut pending: Option<Flow> = None;
    let first = part.from.first().copied();
    for (i, op) in ops.iter().enumerate().skip(first.unwrap_or(0)) {
        if part.to.first().is_some_and(|last| i > *last) {
            break;
        }
        rt.between()?;
        rt.log.step(i);
        // Only what has gone wrong is caught: neither the end of the test nor that of the run.
        let caught = matches!(op.kind, Kind::Catch(_)) && matches!(pending, Some(Flow::Error(_)));
        if pending.is_none() || caught || matches!(op.kind, Kind::Finally) {
            let quiet = matches!(op.kind, Kind::Comment | Kind::Indicator(_)) || matches!(op.kind, Kind::Else) && taken || matches!(op.kind, Kind::Catch(_)) && !caught;
            debug::before(rt, || rt.log.steps.borrow().last().map_or(debug::Place::Step(String::new(), vec![]), |(t, p)| debug::Place::Step(t.to_lowercase(), p.clone())), quiet, &mut Here(rt))?;
        }
        let part = part.inside(i);
        // Those that contain the first step are entered whatever their condition says, and so is an "Else" chosen as such.
        let begins = first == Some(i) && (!part.from.is_empty() || matches!(op.kind, Kind::Else));
        if let Kind::Catch(what) = op.kind {
            // A test that begins inside of it goes in without anything to catch.
            if caught || begins {
                if let Some(Flow::Error(m)) = pending.take() {
                    // What `Catch` leaves for the next step.
                    frame(rt, |f| f.last = match what {
                        0 => Value::Int(UNEXPECTED),
                        2 => Value::str(format!("Exception({UNEXPECTED}) \n{m}")),
                        _ => Value::str(&m),
                    });
                }
                block(rt, &op.children, part)?;
            }
            continue;
        }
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
                    let object = match rt.eval(o) {
                        // An object that cannot be reached is one that does not exist, when that is what is asked. Only that it is not there: a name that is not in the map,
                        // or a sum that goes wrong, says nothing of the object, and would be taken for it.
                        Err(Flow::Error(why)) if *check == ObjectCheck::Exists || *check == ObjectCheck::NotExists && crate::absent::says_lost(rt, &why) => crate::app::missing(why),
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
            // A jump leaves without the `Finally`, as in TestComplete.
            Kind::Try => {
                rt.trying.set(rt.trying.get() + 1);
                let done = block(rt, &op.children, part);
                rt.trying.set(rt.trying.get() - 1);
                pending = match done {
                    Err(Flow::Jump(to)) => return Err(Flow::Jump(to)),
                    done => done.err(),
                };
            }
            Kind::Unknown(what) => {
                // Whatever it decided is not known: its "Else" is not run either.
                let other = ops[i + 1..].iter().find(|o| !matches!(o.kind, Kind::Comment)).is_some_and(|o| matches!(o.kind, Kind::Else));
                unknown(rt, what, count(&op.children), other);
                taken = true;
            }
            Kind::While(_) | Kind::For { .. } | Kind::DataLoop { .. } if begins => block(rt, &op.children, part)?,
            Kind::Group(name) => {
                rt.log.push_own(name);
                let done = block(rt, &op.children, part);
                rt.log.pop_folder();
                done?;
            }
            Kind::GroupTime(args) => {
                let (most, what) = (named(rt, args, "MaxExecTime")?.to_int()?, named(rt, args, "OperationName")?.text());
                let begun = std::time::Instant::now();
                block(rt, &op.children, part)?;
                let (now, what) = (begun.elapsed().as_millis() as i64, if what.is_empty() { most.to_string() } else { what });
                frame(rt, |f| f.last = Value::Empty);
                rt.log.as_testcomplete(|| Some(format!("The checkpoint '{what}' for the performance counter 'GroupCounter1' {}", if now <= most { "passed." } else { "failed. See Details for additional information." })));
                rt.note(if now <= most { Level::Checkpoint } else { Level::Error }, format!("{what}: {now} ms in the group, of {most} at most"), "");
            }
            // The wait is for the object of the step, not for the steps inside.
            Kind::Keyword { .. } | Kind::While(_) | Kind::For { .. } | Kind::DataLoop { .. } => step(rt, op)?,
            _ => waiting(rt, op.wait, || step(rt, op))?,
        }
    }
    pending.map_or(Ok(()), Err)
}

fn count(ops: &[Op]) -> usize {
    ops.iter().map(|o| usize::from(!matches!(o.kind, Kind::Comment)) + count(&o.children)).sum()
}

/// A step that is not known is an error, and what comes next runs or not as after any other.
fn unknown(rt: &Runtime, what: &str, inside: usize, other: bool) {
    let mut left = match inside {
        0 => String::new(),
        1 => ", nor the step inside it".into(),
        n => format!(", nor the {n} steps inside it"),
    };
    if other {
        left += ", nor its Else";
    }
    // Also with the log turned off: nobody else would say that the test is not whole.
    let was = rt.log.enabled.replace(true);
    rt.log.add(Level::Error, format!("{what}: it has not been run{left}"), "In TestComplete it may work. The rest of the test runs without what it does.");
    rt.log.enabled.set(was);
    frame(rt, |f| f.last = Value::obj(Lost(format!("the last result is not known, because its step has not been run: {what}"))));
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
    // Of one that is not there only that can be asked: the rest ends the test, as in TestComplete, and not even the `Else` is run. One that is hidden is there.
    let nowhere = |name: String| match check {
        ObjectCheck::Exists => Ok(false),
        ObjectCheck::NotExists => Ok(true),
        _ => fail(format!("The '{name}' object does not exist")),
    };
    let Value::Obj(o) = o else { return nowhere(o.text()) };
    let read = |p: &str| o.invoke(rt, p, &[]).and_then(|v| v.truthy());
    // It may be about to come, whatever is asked, also that it does not exist: it is waited for twice as long as any other object, as in TestComplete. One that was looked for and was not
    // there has already been.
    let limit = Instant::now() + 2 * rt.config.patient(rt.config.auto_wait.get());
    while !read("Exists")? {
        if crate::app::is_nowhere(&**o) || Instant::now() >= limit {
            return nowhere(o.describe());
        }
        rt.over()?;
        crate::app::pause();
    }
    match check {
        ObjectCheck::Exists => Ok(true),
        ObjectCheck::NotExists => Ok(false),
        ObjectCheck::Visible => read("VisibleOnScreen"),
        ObjectCheck::NotVisible => read("VisibleOnScreen").map(|v| !v),
        ObjectCheck::Enabled => read("Enabled"),
        ObjectCheck::Disabled => read("Enabled").map(|v| !v),
        ObjectCheck::Unknown => fail("unknown check of an object"),
    }
}

/// A step that has failed, in the log.
fn failed(rt: &Runtime, why: String) {
    crate::absent::as_testcomplete(rt, &why);
    rt.note(Level::Error, why, "");
}

fn step(rt: &Runtime, op: &Op) -> Res<()> {
    match &op.kind {
        Kind::Comment | Kind::Label(_) => {}
        Kind::Indicator(args) => {
            let given = args.as_ref().map(|a| values(rt, a)).transpose()?.map(|v| v.first().map(|v| v.text()).unwrap_or_default());
            let done = rt.log.point_out(|all| match given {
                Some(text) => all.push(text),
                None => drop(all.pop()),
            });
            frame(rt, |f| f.last = done);
        }
        Kind::Plain(what, args) => {
            let v = crate::steps::run(rt, what, args.iter().map(|a| Ok((a.name.as_str(), value(rt, &a.arg)?))).collect::<Res<Vec<_>>>()?)?;
            frame(rt, |f| f.last = v);
        }
        Kind::GoTo(label) => return Err(Flow::Jump(label.clone())),
        Kind::DataLoop { rows, from, to } => {
            let Value::Obj(rows) = value(rt, rows)? else {
                return match rows {
                    Arg::Variable(n) | Arg::ProjectVariable(n) | Arg::SuiteVariable(n) => fail(format!("the loop needs a variable that is a table, and '{n}' is not")),
                    _ => fail("the loop needs a variable that is a table"),
                };
            };
            let ask = |what: &str| rows.invoke(rt, what, &[]);
            ask("Reset")?;
            let mut at = 1;
            while !ask("IsEOF")?.truthy()? && to.is_none_or(|t| at <= t) {
                rt.over()?;
                if at >= *from {
                    block(rt, &op.children, Part::default())?;
                }
                ask("Next")?;
                at += 1;
            }
        }
        Kind::Action { object, method, args, menu } => {
            let args = values(rt, args)?;
            let done = (|| -> Res<Value> {
                let Value::Obj(o) = rt.eval(object)? else { return fail("the operation does not point to an object") };
                let Some(menu) = menu else { return app::act(rt, &o, method, &args) };
                // The one of its window, when it has it.
                if !openguitest_formats::keyword::is_popup(menu) && let Value::Obj(bar) = o.invoke(rt, menu, &[])? && bar.invoke(rt, "Exists", &[])?.truthy()? {
                    return bar.invoke(rt, method, &args);
                }
                app::click_menu(rt, &o, &args)
            })();
            match done {
                Ok(v) => frame(rt, |f| f.last = v),
                // Like TestComplete: a failed action is an error in the log and the test goes on. What was waited for is neither true nor false: an "If" on it ends the test.
                Err(Flow::Error(m)) => {
                    if method.eq_ignore_ascii_case("waitproperty") {
                        frame(rt, |f| f.last = Value::obj(Lost(format!("the last result is not known: {m}"))));
                    }
                    failed(rt, m);
                }
                Err(e) => return Err(e),
            }
        }
        // What is not found ends the test, unless a `Try` catches it: it is not as an action on an object that does not exist.
        Kind::FindObject { object, wanted, action, args } => {
            let Value::Obj(parent) = rt.eval(object)? else { return fail("the operation does not point to an object") };
            let found = app::find_object(rt, &parent, wanted)?;
            let args = values(rt, args)?;
            match app::act(rt, &found, action, &args) {
                Ok(v) => frame(rt, |f| f.last = v),
                Err(Flow::Error(m)) => failed(rt, m),
                Err(e) => return Err(e),
            }
        }
        Kind::Screenshot(args) => {
            let text = |n: &str| named(rt, args, n).map(|v| v.text());
            let (message, details) = (text("MessageText")?, text("Details")?);
            crate::host::dress(rt, &[named(rt, args, "Priority")?, named(rt, args, "Attrib")?, named(rt, args, "FolderId")?], 0, 2)?;
            // It leaves the path of the picture. Without it, the test goes on.
            let last = match named(rt, args, "Picture").and_then(|p| app::log_picture(rt, &p, message.clone(), details)) {
                Err(Flow::Error(m)) => {
                    rt.note(Level::Error, format!("the picture '{message}' could not be taken: {m}"), "");
                    Value::Empty
                }
                r => r?,
            };
            rt.log.dress.take();
            frame(rt, |f| f.last = last);
        }
        // It changes nothing by itself: the steps of the log take it in `Attrib`.
        Kind::LogAttributes(own) => {
            let made = Rc::new(crate::events::Style::default());
            own.iter().try_for_each(|(name, v)| made.assign(rt, name, &[], v.clone()))?;
            frame(rt, |f| f.last = Value::Obj(made));
        }
        Kind::Script { unit, routine, args } => {
            let r = rt.find_routine(Some(unit), routine).ok_or_else(|| Flow::Error(format!("{unit}.{routine} does not exist")))?;
            crate::status::action(|| format!("{unit}.{routine}"));
            let args = values(rt, args)?;
            let done = rt.call(&r, args);
            // There it is written as an error before the Catch gets it. Here what a Try has inside does not make the test fail, but whoever goes on using it has to know.
            if matches!(done, Err(Flow::Error(_))) && rt.trying.get() > 0 && rt.told.borrow_mut().insert(format!("{unit}.{routine}")) {
                rt.log.add(Level::Warning, format!("In TestComplete, the test fails with this error of {unit}.{routine}, although it is inside of a Try"), "Its Catch runs, but the error stays in the log. With the code of the routine in the step, or caught in the routine itself, it does not.");
            }
            let v = done?;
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
            rt.log.push_own(test);
            let v = run(rt, test, by_position);
            rt.log.pop_folder();
            let v = v?;
            frame(rt, |f| f.last = v);
        }
        Kind::Tagged(tag, args) => {
            let text = if tag.is_empty() { named(rt, args, "Expression")?.text() } else { tag.clone() };
            tagged(rt, &text)?;
            frame(rt, |f| f.last = Value::Empty);
        }
        Kind::While(c) => {
            while holds(rt, c)? {
                rt.over()?;
                block(rt, &op.children, Part::default())?;
            }
        }
        Kind::For { var, from, to, step, .. } => {
            let (mut i, end) = (value(rt, from)?.to_int()?, value(rt, to)?.to_int()?);
            let step = value(rt, step)?.to_int().ok().filter(|s| *s != 0).unwrap_or(1);
            while if step > 0 { i <= end } else { i >= end } {
                rt.over()?;
                if !var.is_empty() {
                    set_variable(rt, var, Value::Int(i));
                }
                block(rt, &op.children, Part::default())?;
                i += step;
            }
        }
        Kind::SetVariable { name, project, suite, value: v } => {
            let v = value(rt, v)?;
            if matches!(&v, Value::Str(t) if t.is_empty()) {
                // Usually read from the screen: it explains the comparisons that fail afterwards.
                rt.log.add(Level::Message, format!("the variable {name} is left empty"), "");
            }
            if *suite {
                crate::secret::put(&mut rt.suite.variables.borrow_mut(), name.to_lowercase(), v);
            } else if *project {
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
                    if crate::absent::says_lost(rt, &m) {
                        rt.log.as_testcomplete(|| Some("Unable to verify a value with the property checkpoint, because the target object does not exist.".into()));
                    } else if !m.contains(" has no '") { crate::absent::as_testcomplete(rt, &m) } else {
                        rt.log.as_testcomplete(|| Some(format!("Unable to perform a property checkpoint, because the object does not have a property named \"{property}\".")));
                    }
                    rt.note(Level::Error, m, "");
                    frame(rt, |f| f.last = Value::Bool(false));
                }
                Err(e) => return Err(e),
            }
        }
        Kind::CompareProperty(args) => {
            let actual = named(rt, args, "Property")?;
            // For TestComplete it is not a checkpoint.
            compare(rt, args, "value", &actual, Level::Message)?;
        }
        Kind::CheckTable(name) => {
            let ok = match check_table(rt, name) {
                Err(Flow::Error(m)) => {
                    rt.log.as_testcomplete(|| Some(crate::said::stored("table", name, false)));
                    rt.note(Level::Error, format!("table {name}: {m}"), "");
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
                    rt.note(Level::Error, format!("picture {name}: {m}"), "");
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
                    rt.note(Level::Error, format!("file {name}: {m}"), "");
                    false
                }
                r => r?,
            };
            frame(rt, |f| f.last = Value::Bool(ok));
        }
        Kind::CheckXml(name, args) => {
            let given = named(rt, args, "xmlSource")?;
            let ok = check_xml(rt, name, &given)?;
            frame(rt, |f| f.last = Value::Bool(ok));
        }
        Kind::CheckDb(name) => {
            let ok = match crate::databases::check(rt, name) {
                Err(Flow::Error(m)) => {
                    rt.log.as_testcomplete(|| Some(format!("The database table checkpoint \"{name}\" failed. See Details for additional information.")));
                    rt.note(Level::Error, format!("database {name}: {m}"), "");
                    false
                }
                r => r?,
            };
            frame(rt, |f| f.last = Value::Bool(ok));
        }
        Kind::Message(kind, args) => {
            let name = ["message", "error", "warning", "event"].get(*kind as usize).copied().unwrap_or("message");
            crate::host::log(rt, name, &values(rt, args)?).transpose()?;
            frame(rt, |f| f.last = Value::Empty);
        }
        Kind::PushFolder(args) => {
            let id = crate::host::log(rt, "appendfolder", &values(rt, args)?).transpose()?;
            frame(rt, |f| f.last = id.unwrap_or(Value::Empty));
        }
        Kind::PopFolder => {
            rt.close_folder();
            frame(rt, |f| f.last = Value::Empty);
        }
        Kind::Delay(args) => {
            crate::status::action(|| "pause".into());
            let ms = values(rt, args)?.first().map(|v| v.to_int()).transpose()?.unwrap_or(0);
            crate::host::delay(rt, ms);
            frame(rt, |f| f.last = Value::Empty);
        }
        Kind::Code(code) => {
            // As TestComplete says it, also to what catches it.
            let v = rt.run_snippet(code).map_err(|e| match e {
                Flow::Error(m) => Flow::Error(format!("An error occurred while executing the code snippet: {m}")),
                e => e,
            })?;
            frame(rt, |f| f.last = v);
        }
        Kind::RunApp(name, args) => {
            let count = Some(named(rt, args, "Count")?).filter(|v| !v.is_empty()).map(|v| v.to_int()).transpose()?;
            let more = named(rt, args, "IgnoreRunning")?;
            app::run_tested_app(rt, name, count, !more.is_empty() && more.truthy()?)?;
        }
        Kind::Process { name, method, index, args } => match app::act_process(rt, name, *index, method, &values(rt, args)?) {
            Ok(v) => frame(rt, |f| f.last = v),
            // As with the controls: the test goes on.
            Err(Flow::Error(m)) => failed(rt, m),
            Err(e) => return Err(e),
        },
        Kind::Image { set, item, action, args } => match crate::images::step(rt, set, item, action, &values(rt, args)?) {
            Ok(v) => frame(rt, |f| f.last = v),
            Err(Flow::Error(m)) => failed(rt, m),
            Err(e) => return Err(e),
        },
        // What fails is an error in the log, and the test goes on. It leaves whether the text was there, or what was asked of it.
        Kind::Ocr { object, action, args } => {
            let done = (|| -> Res<Value> {
                let Value::Obj(o) = rt.eval(object)? else { return fail("the operation does not point to an object") };
                let own = |n: &Named| ["Selected Text", "Selected Preferences"].iter().any(|o| n.name.eq_ignore_ascii_case(o));
                let more = args.iter().filter(|n| !own(n)).map(|n| value(rt, &n.arg)).collect::<Res<Vec<_>>>()?;
                crate::ocr::step(rt, o, [named(rt, args, "Selected Text")?, named(rt, args, "Selected Preferences")?], action, &more)
            })();
            let last = match done {
                Err(Flow::Error(m)) => {
                    rt.note(Level::Error, m, "");
                    Value::Bool(false)
                }
                r => r?,
            };
            frame(rt, |f| f.last = last);
        }
        // It leaves nothing, as its documentation says.
        Kind::CheckOcr(args) => {
            match (|| crate::ocr::check(rt, &named(rt, args, "SearchArea")?, &named(rt, args, "Text")?.text()))() {
                Err(Flow::Error(m)) => failed(rt, m),
                r => r?,
            }
            frame(rt, |f| f.last = Value::Empty);
        }
        Kind::Stop(args) => {
            let message = named(rt, args, "ErrorMessage")?.text();
            if !message.is_empty() {
                rt.note(Level::Error, message, "");
            }
            return Err(Flow::Stop { all: !named(rt, args, "CurrentTestOnly")?.truthy()? });
        }
        Kind::Return(args) => {
            let v = values(rt, args)?.into_iter().next().unwrap_or(Value::Empty);
            frame(rt, |f| f.last = v);
            return Err(Flow::Exit);
        }
        Kind::If(_) | Kind::IfObject(..) | Kind::Else | Kind::Try | Kind::Catch(_) | Kind::Finally | Kind::Group(_) | Kind::GroupTime(_) | Kind::Unknown(_) => unreachable!("handled by block"),
    }
    Ok(())
}

fn compare(rt: &Runtime, args: &[Named], what: &str, actual: &Value, good: Level) -> Res<()> {
    let (code, expected) = (named(rt, args, "Condition")?.to_int()?, named(rt, args, "Value")?);
    let case = named(rt, args, "CaseSensitive")?;
    let case = case.is_empty() || case.truthy()?;
    let ok = host::checked_condition(rt, code, actual, &expected, case)?;
    // In the other one it is an expression, that would be calculated twice.
    let property = if good == Level::Checkpoint { named(rt, args, "Property")?.text() } else { String::new() };
    rt.log.as_testcomplete(|| if good == Level::Checkpoint { crate::said::property(&property, code, &expected, case, ok) } else { crate::said::compared(code, actual, &expected, ok, host::small(rt)) });
    host::report_check(rt, ok, what, code, actual, &expected, good);
    // The next operation may ask how it went.
    frame(rt, |f| f.last = Value::Bool(ok));
    Ok(())
}

fn table(rt: &Runtime, name: &str) -> Res<Table> {
    let path = rt.project.tables.get(&name.to_lowercase()).ok_or_else(|| Flow::Error(format!("the table '{name}' does not exist")))?;
    let t = load_table(path).map_err(Flow::Error)?;
    // With nothing to compare with, anything would be right.
    if t.columns.is_empty() && t.rows.is_empty() { fail(format!("the table '{name}' has nothing: there is nothing to compare with")) } else { Ok(t) }
}

/// Runs all the tests and routines of the project that fit some tags, each one in its own folder of the log.
pub fn tagged(rt: &Runtime, text: &str) -> Res<()> {
    all_tagged(rt, text, false)
}

/// The same as an entry of the plan: each one of them is a test of the summary.
pub fn tagged_entry(rt: &Runtime, text: &str) -> Res<()> {
    all_tagged(rt, text, true)
}

fn all_tagged(rt: &Runtime, text: &str, counts: bool) -> Res<()> {
    let wanted = openguitest_formats::tags::Wanted::read(&text).map_err(|e| Flow::Error(format!("The \"{text}\" expression is invalid: {e}")))?;
    // As TestComplete: a routine that needs a value is left out, and without an expression everything runs. One that is already running is not begun again.
    let running: Vec<String> = rt.keyword_frames.borrow().iter().map(|f| format!("KeywordTests|{}", f.test)).collect();
    let fits = |l: &&crate::project::Loose| l.needs.is_none() && !l.path.starts_with("Scenarios|") && wanted.fits(&l.tags) && !running.iter().any(|r| r.eq_ignore_ascii_case(&l.path));
    let all: Vec<&str> = rt.project.loose.iter().filter(fits).map(|l| l.path.as_str()).collect();
    let scenarios = rt.project.features.iter().flat_map(|f| &f.1).any(|f| f.scenarios.iter().any(|s| f.fits(s, &wanted)));
    if all.is_empty() && !scenarios {
        return fail(format!("There are no tests that match the \"{text}\" tag expression."));
    }
    // Each one with its parameters at their defaults. They give nothing back.
    for path in all {
        rt.over()?;
        let parts: Vec<&str> = path.split('|').collect();
        let open = rt.open_cases();
        if counts {
            rt.begin_case(parts[parts.len() - 1]);
        }
        rt.log.push_folder(parts[parts.len() - 1]);
        let done = match parts[..] {
            [_, unit, routine] => rt.find_routine(Some(unit), routine).ok_or_else(|| Flow::Error(format!("{unit}.{routine} does not exist"))).and_then(|r| rt.call(&r, vec![])),
            _ => run(rt, parts[parts.len() - 1], vec![]),
        };
        rt.log.pop_folder();
        // What goes wrong in it is its own.
        let done = match done {
            Err(Flow::Error(e)) if counts => {
                rt.log.add(Level::Error, e, "");
                rt.over()
            }
            done => done.map(drop),
        };
        if counts {
            rt.end_cases(open);
        }
        done?;
    }
    crate::scenarios::tagged(rt, &wanted)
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
        rt.log.highest();
        rt.note(Level::Checkpoint, format!("table {name}: right"), "");
    } else {
        let text = format!("table {name}: it is not the same: {}", differences.iter().take(10).cloned().collect::<Vec<_>>().join("; "));
        rt.log.as_testcomplete(|| Some(crate::said::stored("table", name, false)));
        rt.note_table(text, whole_table(rt, &o, &actual));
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

/// The number that TestComplete gives to two files, its `HashValue`: a polynomial of 31 over the bytes of the first one and then of the second one.
fn hash_of(one: &std::path::Path, other: &std::path::Path) -> Res<i64> {
    let read = |p: &std::path::Path| std::fs::read(p).map_err(|e| Flow::Error(format!("{}: {e}", p.display())));
    let hash = [read(one)?, read(other)?].iter().flatten().fold(0i32, |h, b| h.wrapping_mul(31).wrapping_add((*b).into()));
    Ok(hash.into())
}

/// The path of a file, or that of one of the project by its name.
fn file_called(rt: &Runtime, name: &str) -> std::path::PathBuf {
    rt.kept(name).unwrap_or_else(|| host::readable(rt, name))
}

/// `Files.Compare`, and its step: two files, or the names that they have in the project, the difference that is allowed, whether it is said and how: a
/// warning, unless another thing is said.
pub fn compare_files(rt: &Runtime, args: &[Value]) -> Res<Value> {
    let given = |i: usize| args.get(i).filter(|v| !v.is_empty());
    let at = |i: usize| file_called(rt, &given(i).map(Value::text).unwrap_or_default());
    let (one, other) = (at(0), at(1));
    rt.files_error.borrow_mut().clear();
    let (allowed, said, how) = (given(2).map_or(Ok(0), Value::to_int)?, given(3).map_or(Ok(true), Value::truthy)?, given(4).map_or(Ok(2), Value::to_int)?);
    let what = format!("{} and {}", one.display(), other.display());
    // One that is not there is not a difference.
    if let Some(lost) = [&one, &other].into_iter().find(|f| !f.is_file()) {
        let said = format!("There is no item or file named \"{}\".", lost.display());
        *rt.files_error.borrow_mut() = said.clone();
        rt.log.as_testcomplete(|| Some(said));
        rt.note(Level::Error, format!("files {what}: {} is missing", lost.display()), "");
        return Ok(Value::Bool(false));
    }
    match same_file(&one, &other, 0) {
        Ok(()) => {
            rt.log.as_testcomplete(|| Some("The files are the same.".into()));
            rt.note(Level::Message, format!("files {what}: they are the same"), "");
        }
        Err(Flow::Error(m)) => {
            let hash = hash_of(&one, &other)?;
            // As TestComplete, that says nothing then.
            if allowed != 0 && hash == allowed {
                return Ok(Value::Bool(true));
            }
            let m = format!("{m}. HashValue = {hash}");
            let whole = format!("The files \"{}\" and \"{}\" are not equal. HashValue = {hash}.", one.display(), other.display());
            *rt.files_error.borrow_mut() = whole.clone();
            rt.log.as_testcomplete(|| Some(whole));
            if let Some(level) = [None, Some(Level::Message), Some(Level::Warning), Some(Level::Error)].get(how as usize).copied().flatten().filter(|_| said) {
                rt.note(level, format!("files {what}: {m}"), "");
            }
            // When nothing is said, it is not for the next message.
            rt.log.hold();
            return Ok(Value::Bool(false));
        }
        Err(e) => return Err(e),
    }
    Ok(Value::Bool(true))
}

/// `Files` in the scripts: `Files.Report.Check(path)` and `Files.Compare(one, other)`. What `Check` finds different is an error of the test.
pub fn files(rt: &Runtime, name: &str, args: &[Value]) -> Option<Res<Value>> {
    if name.eq_ignore_ascii_case("compare") {
        return Some(compare_files(rt, args));
    }
    if name.eq_ignore_ascii_case("lasterror") {
        return Some(Ok(Value::str(rt.files_error.borrow().clone())));
    }
    if name.eq_ignore_ascii_case("calculatehashvalue") {
        let [one, other] = [0, 1].map(|i| file_called(rt, &args.get(i).map(Value::text).unwrap_or_default()));
        let Some(lost) = [&one, &other].into_iter().find(|f| !f.is_file()) else { return Some(hash_of(&one, &other).map(Value::Int)) };
        rt.note(Level::Error, format!("There is no item or file named \"{}\".", lost.display()), "");
        return Some(Ok(Value::Int(0)));
    }
    if let Some(done) = crate::stores::files(rt, openguitest_formats::regions::Stored::File, &name.to_lowercase(), args) {
        return Some(done);
    }
    rt.kept(name).map(|_| Ok(Value::obj(StoredFile(name.into()))))
}

fn told(rt: &Runtime, what: &str, r: Res<()>) -> Value {
    match &r {
        Ok(()) => rt.note(Level::Checkpoint, format!("file {what}: right"), ""),
        Err(Flow::Error(m)) => rt.note(Level::Error, format!("file {what}: {m}"), ""),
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
        let stored = &rt.kept(&self.0).ok_or_else(|| Flow::Error(format!("There is no item named \"{}\".", self.0)))?;
        match name.to_ascii_lowercase().as_str() {
            "name" => Ok(Value::str(&self.0)),
            "check" => {
                let other = a.first().ok_or_else(|| Flow::Error("the file to be checked is missing".into()))?;
                let other = host::readable(rt, &other.text());
                // Up to that number of bytes.
                let allowed = a.get(1).filter(|v| !v.is_empty()).map_or(Ok(0), Value::to_int)?;
                let done = same_file(stored, &other, allowed);
                *rt.files_error.borrow_mut() = match &done {
                    Err(Flow::Error(m)) if other.is_file() => format!("The files \"{}\" and \"{}\" are not equal. {m}.", self.0, other.display()),
                    Err(Flow::Error(m)) => m.clone(),
                    _ => String::new(),
                };
                Ok(told(rt, &self.0, done))
            }
            _ => fail(format!("a stored file has no '{name}'")),
        }
    }
}

/// `XML.Name`.
pub fn xmls(rt: &Runtime, name: &str, args: &[Value]) -> Option<Res<Value>> {
    if let Some(done) = crate::stores::xml(rt, &name.to_lowercase(), args) {
        return Some(done);
    }
    rt.kept_xml(name).map(|_| Ok(Value::obj(StoredXml(name.into()))))
}

struct StoredXml(String);

impl Object for StoredXml {
    fn describe(&self) -> String {
        format!("XML.{}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "name" => Ok(Value::str(&self.0)),
            // As the documents of Windows call their text: one can be compared with another.
            "xml" => stored_xml(rt, &self.0).map(|(text, _)| Value::str(text)),
            "check" => check_xml(rt, &self.0, a.first().ok_or_else(|| Flow::Error("the document to be checked is missing".into()))?).map(Value::Bool),
            _ => fail(format!("a stored XML document has no '{name}'")),
        }
    }
}

fn stored_xml(rt: &Runtime, name: &str) -> Res<(String, openguitest_formats::xmls::Options)> {
    use openguitest_formats::{xml, xmls};
    let file = &rt.kept_xml(name).ok_or_else(|| Flow::Error("it is not in the project".into()))?;
    let options = xmls::options(&xml::Doc::open(file).map_err(Flow::Error)?);
    Ok((xml_of(&xmls::document(file))?, options))
}

/// Also those of UTF-16, that say it with their first bytes.
fn xml_of(file: &std::path::Path) -> Res<String> {
    let bytes = std::fs::read(file).map_err(|e| Flow::Error(format!("{}: {e}", file.display())))?;
    let wide = |of: fn([u8; 2]) -> u16| String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|c| of([c[0], c[1]])).collect::<Vec<_>>());
    match bytes.get(..2) {
        Some([0xFF, 0xFE]) => Ok(wide(u16::from_le_bytes)),
        Some([0xFE, 0xFF]) => Ok(wide(u16::from_be_bytes)),
        _ => openguitest_formats::xml::read_text(file).map_err(Flow::Error),
    }
}

/// Compares a document with a stored one: by its file, its address or its object. All that is not the same is said in one error.
fn check_xml(rt: &Runtime, name: &str, given: &Value) -> Res<bool> {
    let begun = std::time::Instant::now();
    let last = std::cell::RefCell::new(String::new());
    let once = || {
        let (stored, options) = stored_xml(rt, name)?;
        let actual = match given {
            Value::Obj(o) => o.invoke(rt, "xml", &[])?.text(),
            v => {
                let source = v.text();
                if source.trim().is_empty() {
                    return fail("it is not said with what it is compared");
                }
                if ["http://", "https://"].iter().any(|p| source.to_ascii_lowercase().starts_with(p)) {
                    host::fetched(rt, &source)?
                } else {
                    let file = host::readable(rt, &crate::settings::expanded(&source).to_string_lossy());
                    xml_of(&file)?
                }
            }
        };
        let found = crate::xmlcheck::differences(&stored, &actual, options).map_err(Flow::Error);
        *last.borrow_mut() = actual;
        found
    };
    let mut found = once();
    // It may be about to be written: as TestComplete, it is looked at again until it is the same or the longest wait is over.
    while !matches!(&found, Ok(d) if d.is_empty()) && !matches!(given, Value::Obj(_)) && begun.elapsed() < rt.config.auto_wait.get() && !rt.log.late() {
        std::thread::sleep(std::time::Duration::from_millis(200));
        found = once();
    }
    let said = |right: bool| rt.log.as_testcomplete(|| Some(format!("The XML checkpoint \"{name}\" {}", if right { "passed." } else { "failed. See Details for additional information." })));
    said(matches!(&found, Ok(d) if d.is_empty()));
    match found {
        Ok(d) if d.is_empty() => {
            rt.note(Level::Checkpoint, format!("XML {name}: right"), "");
            Ok(true)
        }
        Ok(d) => {
            rt.log.found("xml", openguitest_formats::xmls::unmarked(&last.borrow()).into_bytes());
            let more = if d.len() > 10 { format!("; and {} more", d.len() - 10) } else { String::new() };
            rt.note(Level::Error, format!("XML {name}: it is not the same: {}{more}", d.iter().take(10).cloned().collect::<Vec<_>>().join("; ")), d.join("\n"));
            Ok(false)
        }
        Err(Flow::Error(m)) => {
            rt.note(Level::Error, format!("XML {name}: {m}"), "");
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

/// Compares a file with a stored one.
fn check_file(rt: &Runtime, name: &str, args: &[Named]) -> Res<bool> {
    let path = &rt.kept(name).ok_or_else(|| Flow::Error("it is not in the project".into()))?;
    let other = host::readable(rt, &named(rt, args, "FileName")?.text());
    let done = same_file(path, &other, named(rt, args, "AllowedDifference").and_then(|v| v.to_int()).unwrap_or(0));
    if done.is_err() && let Ok(data) = std::fs::read(&other) {
        rt.log.found(&path.extension().unwrap_or_default().to_string_lossy(), data);
    }
    done?;
    rt.log.as_testcomplete(|| Some(crate::said::stored("file", name, true)));
    rt.note(Level::Checkpoint, format!("file {name}: right"), "");
    Ok(true)
}

/// Compares a control, or a part of it, with a stored picture.
fn check_picture(rt: &Runtime, name: &str, args: &[Named]) -> Res<bool> {
    let path = &rt.kept(name).ok_or_else(|| Flow::Error("it is not in the project".into()))?;
    let stored = crate::screen::load(path).map_err(Flow::Error)?;
    let Value::Obj(what) = named(rt, args, "Picture")? else { return fail("it is not compared with any control") };
    let shown = app::picture_of(rt, &what)?;
    let limit = |n: &str| named(rt, args, n).and_then(|v| v.to_int()).unwrap_or(0);
    let colour = limit("ColorTolerance").clamp(0, 255) as u8;
    let difference = stored.different(&shown, colour);
    if difference.is_none_or(|n| n as i64 > limit("PixelTolerance")) && let Some(png) = shown.png() {
        rt.log.found("png", png);
    }
    match difference {
        Some(n) if n as i64 <= limit("PixelTolerance") => {
            rt.log.as_testcomplete(|| Some(crate::said::stored("region", name, true)));
            rt.note(Level::Checkpoint, format!("picture {name}: right"), "");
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

    /// What was compared and is not like the stored one is left with the run, to be able to keep it; one that is right leaves nothing.
    #[test]
    fn what_differs_from_the_stored_one_is_kept() {
        let folder = std::env::temp_dir().join(format!("openguitest-new-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let put = |n: &str, t: &[u8]| std::fs::write(folder.join(n), t).unwrap();
        for (n, d) in [("stored.txt", &b"abc"[..]), ("same.txt", b"abc"), ("other.log", b"abX"), ("order.tcXmlCheckpoint", b"<Root/>"), ("order.xml", b"<a/>"), ("other.xml", b"\xff\xfe<\0b\0/\0>\0")] {
            put(n, d);
        }
        let mut rt = crate::tests::runtime_of(&[]);
        rt.config.auto_wait = std::time::Duration::ZERO.into();
        rt.project.pictures.insert("report".into(), folder.join("stored.txt"));
        rt.project.xmls.insert("order".into(), folder.join("order.tcXmlCheckpoint"));
        rt.log.start("P", "T");
        let given = |name: &str, v: Value| vec![Named { name: name.into(), arg: Arg::Value(v) }];
        let path = |n: &str| Value::str(folder.join(n).to_string_lossy());
        let fails = |done: Res<bool>| if let Err(Flow::Error(m)) = done { rt.note(Level::Error, m, "") };
        fails(check_file(&rt, "report", &given("FileName", path("other.log"))));
        assert!(check_file(&rt, "report", &given("FileName", path("same.txt"))).unwrap());
        rt.note(Level::Error, "another thing", "");
        assert!(!check_xml(&rt, "order", &path("other.xml")).unwrap());
        let all: Vec<_> = rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Error).map(|e| e.new.clone().map(|n| (n.0, n.1.len()))).collect();
        rt.log.save(&folder.join("run"), "S").unwrap();
        let said = std::fs::read_to_string(folder.join("run/junit.xml")).unwrap();
        let kept: Vec<String> = said.split("name=\"").filter_map(|p| p.strip_prefix("error.")?.split_once(".new\" value=\"")?.1.split('"').next().map(String::from)).collect();
        let read = |i: usize| std::fs::read(folder.join("run").join(&kept[i])).unwrap();
        assert_eq!((all.len(), all[0].clone(), all[1].clone(), kept.len()), (3, Some(("txt".into(), 3)), None, 2), "{said}");
        assert!(read(0) == b"abX" && read(1) == b"<b/>", "{kept:?}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The six conditions of an "If Object", on one that is there and on one that is not.
    #[test]
    fn what_an_if_object_asks() {
        struct Control { there: bool, visible: bool, enabled: bool }
        impl Object for Control {
            fn describe(&self) -> String {
                "control".into()
            }
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
                match name {
                    "Exists" => Ok(Value::Bool(self.there)),
                    "VisibleOnScreen" if self.there => Ok(Value::Bool(self.visible)),
                    "Enabled" if self.there => Ok(Value::Bool(self.enabled)),
                    _ => fail(name),
                }
            }
        }
        let rt = crate::tests::runtime_of(&[]);
        let all = |there, visible, enabled| {
            [ObjectCheck::Exists, ObjectCheck::NotExists, ObjectCheck::Visible, ObjectCheck::NotVisible, ObjectCheck::Enabled, ObjectCheck::Disabled]
                .map(|c| object_is(&rt, &Value::obj(Control { there, visible, enabled }), c).unwrap())
        };
        assert_eq!(all(true, true, false), [true, false, true, false, false, true]);
        assert_eq!(all(true, false, true), [true, false, false, true, true, false]);
        // One that comes a little later is waited for, also to know whether it exists.
        struct Late(std::cell::Cell<u32>);
        impl Object for Late {
            fn describe(&self) -> String {
                "late".into()
            }
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
                self.0.set(self.0.get() + 1);
                Ok(Value::Bool(name != "Exists" || self.0.get() > 3))
            }
        }
        let late = || Value::obj(Late(Default::default()));
        rt.config.auto_wait.set(Duration::from_secs(600));
        assert!(object_is(&rt, &late(), ObjectCheck::Exists).unwrap() && !object_is(&rt, &late(), ObjectCheck::NotExists).unwrap());
        assert!(object_is(&rt, &late(), ObjectCheck::Visible).unwrap() && !object_is(&rt, &late(), ObjectCheck::Disabled).unwrap());
        // Twice as long as an object is waited for, and not for ever.
        rt.config.auto_wait.set(Duration::from_millis(500));
        for c in [ObjectCheck::Exists, ObjectCheck::NotExists] {
            let begun = Instant::now();
            assert_eq!(object_is(&rt, &Value::obj(Control { there: false, visible: true, enabled: true }), c).unwrap(), c == ObjectCheck::NotExists);
            assert!((Duration::from_millis(1000)..Duration::from_millis(1450)).contains(&begun.elapsed()), "{c:?}: {:?}", begun.elapsed());
        }
        rt.config.auto_wait.set(Duration::ZERO);
        // Of something that is not there only that can be asked.
        let gone = Value::obj(Control { there: false, visible: true, enabled: true });
        for o in [&gone, &Value::Empty] {
            assert!(!object_is(&rt, o, ObjectCheck::Exists).unwrap() && object_is(&rt, o, ObjectCheck::NotExists).unwrap());
            for c in [ObjectCheck::Visible, ObjectCheck::NotVisible, ObjectCheck::Enabled, ObjectCheck::Disabled] {
                assert!(matches!(object_is(&rt, o, c), Err(Flow::Error(why)) if why.ends_with("object does not exist")), "{c:?}");
            }
        }
    }

    /// Of an object that is not there only `Exists` can be checked. In a condition, what it has is nothing, and it is said.
    #[test]
    fn what_is_not_there_is_not_hidden() {
        const MAP: &str = r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Child Name="App" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="openguitest-nothing"/></Property></Properties><Child Name="Form" Key="{2}"><Properties><Property Name="WndCaption"><Value Value="None"/></Property></Properties></Child></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{1}"><Child Name="Form" Owner="{2}"/></Child></LogicalNodes></Root>"#;
        let mut rt = crate::tests::runtime_of(&[]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
        rt.config.auto_wait.set(Duration::from_millis(20));
        rt.keyword_frames.borrow_mut().push(KeywordFrame { test: "t".into(), params: Default::default(), variables: Default::default(), last: Value::Empty });
        let expression = |code: &str| Arg::Expr(Rc::new(crate::syntax::parse_expression(code).unwrap()));
        let named = |name: &str, arg: Arg| Named { name: name.into(), arg };
        let errors = || rt.log.results.borrow().last().unwrap().entries.iter().filter(|e| e.level == Level::Error).count();
        for (property, wanted, wrong) in [("VisibleOnScreen", false, 1), ("Visible", false, 1), ("Name", false, 1), ("Enabled", true, 1), ("Exists", false, 0)] {
            rt.log.start("P", "T");
            let args = vec![named("Object", expression("Aliases.App.Form")), named("Property", Arg::Value(Value::str(property))), named("Condition", Arg::Value(Value::Int(0))), named("Value", Arg::Value(Value::Bool(wanted)))];
            step(&rt, &Op { kind: Kind::CheckProperty(args), wait: None, children: vec![] }).unwrap();
            assert_eq!(errors(), wrong, "{property}");
        }
        for (code, wrong) in [("Aliases.App.Form.Visible", 1), ("Aliases.App.Form.Enabled", 1), ("Aliases.App.Form.Exists", 0)] {
            rt.log.start("P", "T");
            assert!(!holds(&rt, &Cond::Compare(0, expression(code), Arg::Value(Value::Bool(true)))).unwrap(), "{code}");
            assert_eq!(errors(), wrong, "{code}");
        }
        // Nor is it false, and it is different from both.
        for (code, op, wanted, met) in [("Visible", 0, false, false), ("Enabled", 0, false, false), ("Enabled", 1, false, true), ("Exists", 0, false, true)] {
            assert_eq!(holds(&rt, &Cond::Compare(op, expression(&format!("Aliases.App.Form.{code}")), Arg::Value(Value::Bool(wanted)))).unwrap(), met, "{code} {op}");
        }
        // Outside of a condition it is an error of the step.
        assert!(matches!(rt.eval(&crate::syntax::parse_expression("Aliases.App.Form.Visible").unwrap()), Err(Flow::Error(why)) if why.contains("does not exist")));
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
