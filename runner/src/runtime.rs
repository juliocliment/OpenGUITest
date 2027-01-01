//! Interpreter state and execution of DelphiScript.

use crate::absent::{asked, assigned};
use crate::agent::Agent;
use crate::debug;
use crate::host;
use crate::project::Project;
use crate::report::Log;
use crate::settings::Settings;
use crate::syntax::{Expr, Literal, Routine, Stmt, Unit};
use crate::value::{Flow, Object, Res, Value, asked_number, fail, ranked, yes_or_no};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

pub struct Config {
    /// How long an action waits for its object, like TestComplete's auto-wait.
    pub auto_wait: Cell<Duration>,
    /// The settings of the project, when they are followed.
    pub playback: Option<crate::project::Playback>,
    pub settings: Settings,
}

impl Config {
    /// A waiting time in this computer, which may be slower than usual.
    pub fn patient(&self, time: Duration) -> Duration {
        time.mul_f64(self.settings.patience.max(1.0))
    }
}

pub struct Runtime {
    pub project: Project,
    pub config: Config,
    pub log: Log,
    pub agent: RefCell<Option<Agent>>,
    /// The controls of a program that is not of Delphi, once they have been looked for.
    pub seen: RefCell<Option<crate::uia::Seen>>,
    /// What the last call to .NET gives by its parameters, with their places.
    pub given_back: RefCell<Vec<(usize, Value)>>,
    /// `Project.Variables`, shared by all the tests of the project.
    pub variables: RefCell<HashMap<String, Value>>,
    /// `ProjectSuite.Variables`, shared by all the projects of the suite.
    pub suite: Rc<crate::project::Suite>,
    /// Parameters and variables of the keyword tests in progress.
    pub keyword_frames: RefCell<Vec<KeywordFrame>>,
    /// What a script has given to `Options.Run`.
    pub options: RefCell<HashMap<String, Value>>,
    pub exception: RefCell<String>,
    /// Those of the map that are recognised in another way.
    pub healed: RefCell<crate::app::heal::Healed>,
    /// The last object that did not exist, as its error says it.
    pub lost: RefCell<Option<crate::absent::Lost>>,
    /// What runs is something that a step asks for, and not the code of a script.
    pub asking: Cell<bool>,
    /// What a step asks for is the condition of an If or of a While: what an object that is not there has is said, and is nothing, as in a script.
    pub deciding: Cell<bool>,
    /// What has already been said once: the classes of the buttons that TestComplete does not know, and the routines that go wrong inside of a Try.
    pub told: RefCell<std::collections::HashSet<String>>,
    /// How many Try steps what runs is inside of.
    pub trying: Cell<usize>,
    pub events: crate::events::Events,
    pub list_separator: RefCell<String>,
    /// The one of `aqString.Quote`.
    pub quote: RefCell<String>,
    /// The ones of `aqPerformance`, and when they began.
    pub counters: RefCell<HashMap<String, std::time::Instant>>,
    /// The program was asked for something and nobody has waited for it to finish yet.
    /// Item of an open menu whose submenu is where the next click goes.
    pub submenu: Cell<Option<u32>>,
    /// `Files.LastError`.
    pub files_error: RefCell<String>,
    /// What has been read of a file as binary: nothing else can be saved in that way.
    pub binaries: RefCell<Vec<Rc<str>>>,
    /// What the scripts have added to the project, or taken away.
    pub stores: crate::stores::Stores,
    /// `Utils.Timers`.
    pub timers: crate::timers::Timers,
    /// The test of the plan that is running.
    pub now: RefCell<Option<crate::plan::Now>>,
    /// Where the real mouse was left, and its last click: place, button and when.
    pub hand: Cell<Option<(i32, i32)>>,
    pub clicked: Cell<Option<((i32, i32), u32, std::time::Instant)>>,
    pub unsettled: Cell<bool>,
    /// What has been called without waiting for it.
    pub apart: crate::apart::Calls,
    /// A program has just been opened, and it may not have shown any window yet.
    pub opening: Cell<bool>,
    /// What is being done has already been written in the log, and it is done again with the control that has taken the place of the one that was found.
    pub again: Cell<bool>,
    /// When the pause of the last action ended.
    pub rested: Cell<Option<std::time::Instant>>,
    /// The object of the map or of a script that is being used, to look for it again while it is waited for.
    pub used: RefCell<Option<Rc<dyn Object>>>,
    /// Controls of this project that were found without being in the map.
    pub unmapped: RefCell<Vec<crate::filling::Found>>,
    /// Clicks notified by buttons before the last one that was pressed.
    pub pressed: Cell<Option<i64>>,
    /// Who can stop it between two steps, with `--debug`.
    pub debug: Option<std::sync::Arc<debug::Debugger>>,
    /// Routines in progress, as `Unit.Routine`, the line where each one is and what they were given, when it is known.
    pub calls: RefCell<Vec<(String, u32, Vec<Value>)>>,
    /// How many routines there were when each keyword test in progress began.
    pub before_tests: RefCell<Vec<usize>>,
    /// Sources of data that `DDT` has open, and how many there have been.
    pub drivers: RefCell<Vec<std::rc::Rc<crate::data::Driver>>>,
    pub drivers_made: Cell<u32>,
    /// The engines of the units that are not of DelphiScript, once they are used.
    pub engines: RefCell<HashMap<String, Rc<crate::engine::Engine>>>,
    /// That of all the units of JavaScript.
    pub chakra: std::cell::OnceCell<crate::chakra::Chakra>,
    /// The process of the units of Python.
    pub python: RefCell<Option<Rc<crate::python::Python>>>,
    /// An error stops only the test, and it is an error what has stopped it: neither its time nor who runs it.
    pub only_test: Cell<bool>,
    pub by_error: Cell<bool>,
    /// How many functions that answer steps the units of each language had so far.
    pub placed: RefCell<HashMap<&'static str, usize>>,
    /// The functions that answer the steps of the scenarios, once they are used.
    pub definitions: std::cell::OnceCell<Rc<Vec<crate::scenarios::Definition>>>,
    globals: RefCell<HashMap<String, Value>>,
    /// Those that have `nil`, that is a zero for a number, and not only nothing.
    nils: RefCell<std::collections::HashSet<String>>,
    depth: Cell<u32>,
}

pub struct KeywordFrame {
    pub test: String,
    pub params: HashMap<String, Value>,
    pub variables: HashMap<String, Value>,
    pub last: Value,
}

struct Frame<'a> {
    routine: Option<&'a Routine>,
    vars: HashMap<String, Value>,
    result: Value,
    with: Vec<Value>,
    /// The variables that have `nil`.
    nils: std::collections::HashSet<String>,
}

/// What a routine has when it stops at one of its lines.
struct Inside<'a, 'b, 'c>(&'a Runtime, &'b mut Frame<'c>);

impl debug::Scope for Inside<'_, '_, '_> {
    fn values(&self) -> Vec<debug::Shown> {
        let Inside(rt, f) = self;
        let mut out = Vec::new();
        if let Some(r) = f.routine {
            // As they are written, and in their order.
            for n in r.params.iter().map(|p| &p.name).chain(r.locals.iter().map(|d| &d.name)) {
                out.extend(f.vars.get(&n.to_lowercase()).map(|v| debug::shown("local", n, v)));
            }
        }
        out.push(debug::shown("local", "Result", &f.result));
        out.extend(rt.project_values());
        out
    }

    fn set(&mut self, scope: &str, name: &str, text: &str) -> Result<(), String> {
        let Inside(rt, f) = self;
        if scope != "local" {
            return rt.set_shown(scope, name, text);
        }
        let key = name.to_lowercase();
        let place = if key == "result" { &mut f.result } else { f.vars.get_mut(&key).ok_or("that variable is no longer there")? };
        *place = debug::typed(place, text)?;
        Ok(())
    }

    fn eval(&mut self, code: &str) -> Res<Value> {
        // Something to calculate, or something to do.
        if let Ok(e) = crate::syntax::parse_expression(code) {
            return self.0.expr(&e, self.1);
        }
        let all = crate::syntax::parse_snippet(code).map_err(Flow::Error)?;
        self.0.block(&all, self.1).map(|_| Value::Empty)
    }
}

impl Runtime {
    /// Variables of the project and of its suite, for a pause.
    pub fn project_values(&self) -> Vec<debug::Shown> {
        let of = |scope, declared: &[(String, Value)], now: &RefCell<HashMap<String, Value>>| {
            let now = now.borrow();
            declared.iter().filter_map(|(n, _)| Some(debug::shown(scope, n, now.get(&n.to_lowercase())?))).collect::<Vec<_>>()
        };
        let mut out = of("project", &self.project.variables, &self.variables);
        out.extend(of("suite", &self.suite.declared, &self.suite.variables));
        out
    }

    /// Another value for what `project_values` and those of the test in progress show.
    pub fn set_shown(&self, scope: &str, name: &str, text: &str) -> Result<(), String> {
        let key = name.to_lowercase();
        let change = |all: &mut HashMap<String, Value>| {
            let v = all.get_mut(&key).ok_or("that variable is no longer there")?;
            *v = debug::typed(v, text)?;
            Ok(())
        };
        match scope {
            "project" => change(&mut self.variables.borrow_mut()),
            "suite" => change(&mut self.suite.variables.borrow_mut()),
            "variable" | "parameter" => {
                let mut frames = self.keyword_frames.borrow_mut();
                let f = frames.last_mut().ok_or("no test is running")?;
                change(if scope == "variable" { &mut f.variables } else { &mut f.params })
            }
            _ => Err("that cannot be changed".into()),
        }
    }

    pub fn new(project: Project, config: Config, log: Log) -> Runtime {
        let variables = project.variables.iter().map(|(n, v)| (n.to_lowercase(), v.clone())).collect();
        Runtime {
            variables: RefCell::new(variables), suite: Default::default(),
            project, config, log, agent: RefCell::new(None), seen: RefCell::new(None), given_back: Default::default(), keyword_frames: Default::default(),
            before_tests: Default::default(), options: Default::default(), exception: Default::default(), lost: Default::default(), healed: Default::default(), asking: Cell::new(false), deciding: Cell::new(false), trying: Cell::new(0), told: Default::default(), events: Default::default(), list_separator: RefCell::new("|".into()), quote: RefCell::new("\"".into()), counters: Default::default(), unsettled: Cell::new(false), apart: Default::default(), opening: Cell::new(false), again: Default::default(), rested: Default::default(), used: Default::default(), unmapped: Default::default(), pressed: Cell::new(None), submenu: Cell::new(None), now: Default::default(), files_error: Default::default(), binaries: Default::default(), stores: Default::default(), timers: Default::default(), hand: Cell::new(None), clicked: Cell::new(None), drivers: Default::default(), drivers_made: Cell::new(0), debug: debug::current(), calls: Default::default(), engines: Default::default(), chakra: Default::default(), python: Default::default(), definitions: Default::default(), placed: Default::default(), only_test: Cell::new(false), by_error: Cell::new(false), globals: Default::default(), nils: Default::default(), depth: Cell::new(0),
        }
    }

    /// Evaluates an expression outside any routine (keyword tests).
    pub fn eval(&self, e: &Expr) -> Res<Value> {
        self.within(true, || self.expr(e, &mut Frame { routine: None, vars: HashMap::new(), result: Value::Empty, with: vec![], nils: Default::default() }))
    }

    /// Runs something as the code of a script or, `asking`, as what a step needs to know.
    pub fn within<T>(&self, asking: bool, run: impl FnOnce() -> T) -> T {
        let before = self.asking.replace(asking);
        let done = run();
        self.asking.set(before);
        done
    }

    /// Runs the code of a keyword test. Its value is that of a single expression.
    pub fn run_snippet(&self, code: &[Stmt]) -> Res<Value> {
        let mut f = Frame { routine: None, vars: HashMap::new(), result: Value::Empty, with: vec![], nils: Default::default() };
        self.within(false, || match code {
            [Stmt::Expr(e, _)] => self.expr(e, &mut f),
            _ => self.block(code, &mut f).map(|_| std::mem::replace(&mut f.result, Value::Empty)),
        })
    }

    pub fn find_routine(&self, unit: Option<&str>, name: &str) -> Option<Rc<Routine>> {
        let within = |u: &Unit| u.routines.iter().find(|r| r.name.eq_ignore_ascii_case(name)).cloned();
        match unit {
            Some(u) => self.project.units.get(&u.to_lowercase()).and_then(|u| within(u)),
            None => self.project.units.values().find_map(|u| within(u)),
        }
    }

    /// Visible from a unit: its own routines first and then those of the units it uses.
    fn visible_routine(&self, from: Option<&Routine>, name: &str) -> Option<Rc<Routine>> {
        let Some(from) = from else { return self.find_routine(None, name) };
        self.find_routine(Some(&from.unit), name).or_else(|| {
            let unit = self.project.units.get(&from.unit.to_lowercase())?;
            unit.uses.iter().find_map(|u| self.find_routine(Some(u), name))
        })
    }

    pub fn call(&self, routine: &Routine, args: Vec<Value>) -> Res<Value> {
        self.call_ref(routine, args).map(|(v, _)| v)
    }

    /// Returns the result and the final value of the parameters, for the `var` ones.
    pub fn call_ref(&self, routine: &Routine, args: Vec<Value>) -> Res<(Value, Vec<Value>)> {
        if args.len() > routine.params.len() {
            return fail(format!("{}: too many parameters ({} of {})", routine.name, args.len(), routine.params.len()));
        }
        if self.depth.get() > 200 {
            return fail(format!("{}: too many nested calls", routine.name));
        }
        let mut f = Frame { routine: Some(routine), vars: HashMap::new(), result: Value::Empty, with: vec![], nils: Default::default() };
        let foreign = self.project.units.get(&routine.unit.to_lowercase()).filter(|u| u.foreign.is_some()).cloned();
        // What was asking, if it was a step or a script of another language, goes on with its own when this ends.
        let _spoken = crate::engine::Spoken::new(foreign.as_ref().and_then(|u| u.foreign.as_ref()).map(|f| f.language));
        let said = args.clone();
        let mut args = args.into_iter();
        let mut given = Vec::new();
        for p in &routine.params {
            let value = match (args.next(), &p.default) {
                (Some(v), _) => v,
                (None, Some(d)) => self.expr(d, &mut f)?,
                (None, None) if foreign.is_some() => break,
                (None, None) => return fail(format!("{}: the parameter {} is missing", routine.name, p.name)),
            };
            if foreign.is_some() {
                given.push(value.clone());
            }
            f.vars.insert(p.name.to_lowercase(), value);
        }
        for d in &routine.locals {
            let value = d.value.as_ref().map(|e| self.expr(e, &mut f)).transpose()?.unwrap_or(Value::Empty);
            f.vars.insert(d.name.to_lowercase(), value);
        }
        self.depth.set(self.depth.get() + 1);
        crate::engine::here(self);
        let calls = self.calls.borrow().len();
        self.calls.borrow_mut().push((format!("{}.{}", routine.unit, routine.name), 0, said));
        let done = self.within(false, || match foreign.as_ref().and_then(|u| u.foreign.as_ref()) {
            Some(code) => crate::engine::call(self, routine, code, &given).map(|(v, refs)| {
                f.result = v;
                routine.params.iter().zip(refs).for_each(|(p, v)| drop(f.vars.insert(p.name.to_lowercase(), v)));
            }),
            None => self.block(&routine.body, &mut f),
        });
        // An engine of other languages may have left its own.
        self.calls.borrow_mut().truncate(calls);
        self.depth.set(self.depth.get() - 1);
        match done {
            Ok(()) | Err(Flow::Exit) => {}
            Err(e) => return Err(e),
        }
        let refs = routine.params.iter().map(|p| f.vars.remove(&p.name.to_lowercase()).unwrap_or(Value::Empty)).collect();
        Ok((f.result, refs))
    }

    fn block(&self, body: &[Stmt], f: &mut Frame) -> Res<()> {
        body.iter().try_for_each(|s| self.stmt(s, f))
    }

    fn stmt(&self, s: &Stmt, f: &mut Frame) -> Res<()> {
        let located = |line: u32, r: Res<()>, f: &Frame| match (r, f.routine) {
            (Err(Flow::Error(m)), Some(r)) if !m.contains(" [") => Err(Flow::Error(format!("{m} [{}.{}:{line}]", r.unit, r.name))),
            (r, _) => r,
        };
        self.between()?;
        if let (Stmt::Expr(_, line) | Stmt::Assign(_, _, line) | Stmt::At(line, _), Some(r)) = (s, f.routine) {
            if let Some(last) = self.calls.borrow_mut().last_mut() {
                last.1 = *line;
            }
            debug::before(self, || debug::Place::Line(r.unit.to_lowercase(), *line), false, &mut Inside(self, f))?;
        }
        match s {
            Stmt::Empty => Ok(()),
            Stmt::At(_, s) => self.stmt(s, f),
            Stmt::Expr(e, line) => {
                let r = self.expr(e, f).map(|_| ());
                located(*line, r, f)
            }
            Stmt::Assign(target, e, line) => {
                let nil = self.is_nil(e, f);
                let r = self.expr(e, f).and_then(|v| self.assign(target, v, f));
                if nil && let (Ok(()), Expr::Name(n)) = (&r, target) {
                    let key = n.to_lowercase();
                    if f.vars.contains_key(&key) {
                        f.nils.insert(key);
                    } else if let Some(global) = self.global_key(f.routine, n) {
                        self.nils.borrow_mut().insert(global);
                    }
                }
                located(*line, r, f)
            }
            Stmt::Block(b) => self.block(b, f),
            Stmt::If(c, yes, no) => {
                if decides(&self.expr(c, f)?)? {
                    self.stmt(yes, f)
                } else {
                    no.as_ref().map_or(Ok(()), |n| self.stmt(n, f))
                }
            }
            Stmt::While(c, body) => {
                while decides(&self.expr(c, f)?)? {
                    if self.iteration(body, f)? {
                        break;
                    }
                }
                Ok(())
            }
            Stmt::Repeat(body, until) => {
                loop {
                    match self.block(body, f) {
                        Err(Flow::Break) => return Ok(()),
                        Ok(()) | Err(Flow::Continue) => {}
                        Err(e) => return Err(e),
                    }
                    if decides(&self.expr(until, f)?)? {
                        return Ok(());
                    }
                }
            }
            Stmt::For { var, from, to, down, body } => {
                // The limit is not rounded: `1 to 7 / 2` goes to 3.
                let (first, end) = (self.expr(from, f)?.to_int()?, self.expr(to, f)?.to_float()?);
                // As in TestComplete, and not as in Delphi: the counter is one more variable, that the loop can change, and it ends one step after the limit.
                let counter = Expr::Name(var.clone());
                self.assign(&counter, Value::Int(first), f)?;
                loop {
                    let i = self.expr(&counter, f)?.to_int()?;
                    if if *down { (i as f64) < end } else { i as f64 > end } || self.iteration(body, f)? {
                        break;
                    }
                    let i = self.expr(&counter, f)?.to_int()?;
                    self.assign(&counter, Value::Int(if *down { i - 1 } else { i + 1 }), f)?;
                }
                Ok(())
            }
            Stmt::Case(subject, arms, other) => {
                let v = self.expr(subject, f)?;
                for (labels, body) in arms {
                    for (from, to) in labels {
                        let from = self.expr(from, f)?;
                        let hit = match to {
                            None => v.same(&from),
                            Some(to) => v.compare(&from)?.is_ge() && v.compare(&self.expr(to, f)?)?.is_le(),
                        };
                        if hit {
                            return self.stmt(body, f);
                        }
                    }
                }
                other.as_ref().map_or(Ok(()), |o| self.block(o, f))
            }
            Stmt::TryExcept(body, handler) => match self.block(body, f) {
                Err(Flow::Error(m)) => {
                    let previous = self.exception.replace(m);
                    let r = self.block(handler, f);
                    self.exception.replace(previous);
                    r
                }
                other => other,
            },
            Stmt::TryFinally(body, last) => {
                let r = self.block(body, f);
                self.block(last, f)?;
                r
            }
            Stmt::With(e, body) => {
                let v = self.expr(e, f)?;
                f.with.push(v);
                let r = self.stmt(body, f);
                f.with.pop();
                r
            }
            Stmt::Raise(e) => {
                let m = match e {
                    Some(e) => self.expr(e, f)?.text(),
                    None => self.exception.borrow().clone(),
                };
                fail(m)
            }
            Stmt::Break => Err(Flow::Break),
            Stmt::Continue => Err(Flow::Continue),
            Stmt::Exit => Err(Flow::Exit),
        }
    }

    /// One turn of a loop: true when it must end.
    fn iteration(&self, body: &Stmt, f: &mut Frame) -> Res<bool> {
        match self.stmt(body, f) {
            Err(Flow::Break) => Ok(true),
            Ok(()) | Err(Flow::Continue) => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn assign(&self, target: &Expr, v: Value, f: &mut Frame) -> Res<()> {
        match target {
            Expr::Name(n) => {
                let key = n.to_lowercase();
                if f.vars.contains_key(&key) {
                    f.nils.remove(&key);
                    f.vars.insert(key, v);
                } else if key == "result" || f.routine.is_some_and(|r| r.name.eq_ignore_ascii_case(n)) {
                    f.result = v;
                } else if let Some(w) = f.with.iter().rev().find_map(|w| with_member(w, n)) {
                    return assigned(self, &w, n, &[], v);
                } else if let Some(global) = self.global_key(f.routine, n) {
                    self.nils.borrow_mut().remove(&global);
                    self.globals.borrow_mut().insert(global, v);
                } else {
                    // Undeclared: DelphiScript would reject it, but some units rely on it.
                    f.vars.insert(key, v);
                }
                Ok(())
            }
            Expr::Member(o, name) => match self.expr(o, f)? {
                Value::Obj(o) => assigned(self, &o, name, &[], v),
                other => fail(format!("{other:?} is not an object (assigning '{name}')")),
            },
            Expr::Call(callee, args) => {
                let args = self.args(args, f)?;
                match &**callee {
                    Expr::Member(o, name) => match self.expr(o, f)? {
                        Value::Obj(o) => assigned(self, &o, name, &args, v),
                        other => fail(format!("{other:?} is not an object (assigning '{name}')")),
                    },
                    e => match self.expr(e, f)? {
                        Value::Obj(o) => match o.as_any().downcast_ref::<crate::com::Table>().map(|t| if Rc::strong_count(&o) <= 2 { t.put(&args, &v).map(|()| None) } else { t.with(&args, &v).map(Some) }) {
                            // Only this variable has it.
                            Some(Ok(None)) => Ok(()),
                            Some(new) => self.assign(e, new?.map_or(Value::Empty, Value::obj), f),
                            None => o.assign(self, "Item", &args, v),
                        },
                        // The variable gets another list, or another text: whoever had the same one keeps its own.
                        Value::List(l) if args.len() == 1 => {
                            let (at, mut l) = (args[0].to_int()?, l.to_vec());
                            *usize::try_from(at).ok().and_then(|i| l.get_mut(i)).ok_or_else(|| Flow::Error("Variant or safe array index out of bounds".into()))? = v;
                            self.assign(e, Value::List(Rc::new(l)), f)
                        }
                        Value::Str(s) if args.len() == 1 => {
                            let (at, mut all) = (args[0].to_int()? - 1, s.chars().collect::<Vec<_>>());
                            let Some(place) = usize::try_from(at).ok().and_then(|i| all.get_mut(i)) else { return fail("the position is not in the text") };
                            *place = v.text().chars().next().unwrap_or(' ');
                            self.assign(e, Value::str(all.into_iter().collect::<String>()), f)
                        }
                        _ => fail("assignment with an index on something that is not an object"),
                    },
                }
            }
            _ => fail("that expression cannot be assigned"),
        }
    }

    fn args(&self, list: &[Expr], f: &mut Frame) -> Res<Vec<Value>> {
        list.iter().map(|a| self.expr(a, f)).collect()
    }

    /// Unit-level variables and constants, evaluated the first time they are used.
    fn global_key(&self, from: Option<&Routine>, name: &str) -> Option<String> {
        let units: Vec<String> = match from {
            Some(r) => {
                let used = self.project.units.get(&r.unit.to_lowercase()).map(|u| u.uses.clone()).unwrap_or_default();
                std::iter::once(r.unit.clone()).chain(used).collect()
            }
            None => self.project.units.keys().cloned().collect(),
        };
        units.iter().find_map(|u| {
            let unit = self.project.units.get(&u.to_lowercase())?;
            let decl = unit.globals.iter().any(|d| d.name.eq_ignore_ascii_case(name));
            decl.then(|| format!("{}.{}", u.to_lowercase(), name.to_lowercase()))
        })
    }

    /// Whether it is `nil`, or a variable to which it was given.
    fn is_nil(&self, e: &Expr, f: &Frame) -> bool {
        match e {
            Expr::Lit(Literal::Empty) => true,
            Expr::Name(n) if f.vars.contains_key(&n.to_lowercase()) => f.nils.contains(&n.to_lowercase()),
            Expr::Name(n) if !self.nils.borrow().is_empty() => self.global_key(f.routine, n).is_some_and(|g| self.nils.borrow().contains(&g)),
            _ => false,
        }
    }

    fn global(&self, key: &str, f: &mut Frame) -> Res<Value> {
        if let Some(v) = self.globals.borrow().get(key) {
            return Ok(v.clone());
        }
        let (unit, name) = key.split_once('.').unwrap();
        let unit = self.project.units[unit].clone();
        let decl = unit.globals.iter().find(|d| d.name.eq_ignore_ascii_case(name)).unwrap();
        let v = decl.value.as_ref().map(|e| self.expr(e, f)).transpose()?.unwrap_or(Value::Empty);
        self.globals.borrow_mut().insert(key.into(), v.clone());
        Ok(v)
    }

    fn run_routine(&self, r: &Routine, exprs: &[Expr], f: &mut Frame) -> Res<Value> {
        let args = self.args(exprs, f)?;
        let (result, refs) = self.call_ref(r, args)?;
        for ((p, e), v) in r.params.iter().zip(exprs).zip(refs) {
            // In VBScript almost all of them are: a property is not written because of that.
            let own = || self.project.units.get(&r.unit.to_lowercase()).is_none_or(|u| u.foreign.is_none());
            if p.by_ref && (matches!(e, Expr::Name(_)) || matches!(e, Expr::Member(..)) && own()) {
                self.assign(e, v, f)?;
            }
        }
        Ok(result)
    }

    fn name(&self, n: &str, args: Option<&[Expr]>, f: &mut Frame) -> Res<Value> {
        let key = n.to_lowercase();
        if let Some(v) = f.vars.get(&key).cloned() {
            return match args {
                Some(a) => self.index(v, a, f),
                None => Ok(v),
            };
        }
        if key == "result" && args.is_none() {
            return Ok(f.result.clone());
        }
        if let Some(w) = f.with.iter().rev().find_map(|w| with_member(w, n)) {
            let args = self.args(args.unwrap_or(&[]), f)?;
            return asked(self, &w, n, &args);
        }
        if let Some(r) = self.visible_routine(f.routine, n) {
            return self.run_routine(&r, args.unwrap_or(&[]), f);
        }
        if let Some(g) = self.global_key(f.routine, n) {
            let v = self.global(&g, f)?;
            return match args {
                Some(a) => self.index(v, a, f),
                None => Ok(v),
            };
        }
        // Inc and Dec write on their argument.
        if let (Some([target, step @ ..]), "inc" | "dec") = (args, key.as_str()) {
            let step = step.first().map(|s| self.expr(s, f)).transpose()?.unwrap_or(Value::Int(1));
            let now = match self.expr(target, f)? {
                n @ (Value::Int(_) | Value::Float(_)) => n,
                other => Value::Int(other.to_int()?),
            };
            self.assign(target, binary(if key == "inc" { "+" } else { "-" }, &now, &step)?, f)?;
            return Ok(Value::Empty);
        }
        // These two too: from 1, and out of the text they do what they can.
        if let (Some([target, at, count]), "delete") = (args, key.as_str()) {
            let (text, at, count) = (self.expr(target, f)?.text(), self.expr(at, f)?.to_int()?, self.expr(count, f)?.to_int()?);
            let kept: String = text.chars().enumerate().filter(|(i, _)| at < 1 || !(at - 1..(at - 1).saturating_add(count)).contains(&(*i as i64))).map(|c| c.1).collect();
            self.assign(target, Value::str(kept), f)?;
            return Ok(Value::Empty);
        }
        if let (Some([what, target, at]), "insert") = (args, key.as_str()) {
            let (what, mut text, at) = (self.expr(what, f)?.text(), self.expr(target, f)?.text().chars().collect::<Vec<_>>(), self.expr(at, f)?.to_int()?);
            let at = (at.max(1) as usize - 1).min(text.len());
            text.splice(at..at, what.chars());
            self.assign(target, Value::str(text.into_iter().collect::<String>()), f)?;
            return Ok(Value::Empty);
        }
        let values = self.args(args.unwrap_or(&[]), f)?;
        if let Some(r) = host::function(self, &key, &values) {
            // In DelphiScript they are numbers, and not dates.
            return match (r, key.as_str()) {
                (Ok(Value::Date(d)), "now" | "date" | "time") => Ok(Value::Float(d)),
                (r, _) => r,
            };
        }
        if let Some(v) = host::constant(&key).or_else(|| host::global(&key)) {
            return match (v, args) {
                (Value::Obj(o), Some(_)) => o.invoke(self, "Item", &values),
                (v, _) => Ok(v),
            };
        }
        fail(format!("'{n}' does not exist"))
    }

    fn index(&self, v: Value, args: &[Expr], f: &mut Frame) -> Res<Value> {
        let args = self.args(args, f)?;
        match v {
            Value::Obj(o) if args.is_empty() => Ok(Value::Obj(o)),
            Value::Obj(o) => o.invoke(self, "Item", &args),
            Value::List(l) => {
                let i = args.first().map(|a| a.to_int()).transpose()?.unwrap_or(0);
                l.get(i as usize).cloned().ok_or_else(|| Flow::Error(format!("the index {i} is not in the list")))
            }
            // Strings are 1-based.
            Value::Str(s) if !args.is_empty() => {
                let i = args[0].to_int()?;
                s.chars().nth((i - 1).max(0) as usize).map(|c| Value::str(c.to_string())).ok_or_else(|| Flow::Error("the position is not in the text".into()))
            }
            other => Ok(other),
        }
    }

    fn member(&self, object: &Expr, name: &str, args: &[Expr], f: &mut Frame) -> Res<Value> {
        // Unit.Routine
        if let Expr::Name(unit) = object {
            if !f.vars.contains_key(&unit.to_lowercase()) && self.project.units.contains_key(&unit.to_lowercase()) {
                if let Some(r) = self.find_routine(Some(unit), name) {
                    return self.run_routine(&r, args, f);
                }
                let key = format!("{}.{}", unit.to_lowercase(), name.to_lowercase());
                let known = self.project.units[&unit.to_lowercase()].globals.iter().any(|d| d.name.eq_ignore_ascii_case(name));
                if known {
                    return self.global(&key, f);
                }
            }
        }
        let o = self.expr(object, f)?;
        let given = args;
        let args = self.args(given, f)?;
        match o {
            Value::Obj(o) => {
                let done = asked(self, &o, name, &args);
                for (i, v) in self.given_back.take() {
                    if let Some(e @ (Expr::Name(_) | Expr::Member(..))) = given.get(i) {
                        self.assign(e, v, f)?;
                    }
                }
                done
            }
            Value::Empty | Value::Null => fail(format!("'{name}' is used on an empty object")),
            v => host::value_member(&v, name).ok_or_else(|| Flow::Error(format!("{v:?} has no '{name}'"))),
        }
    }

    fn expr(&self, e: &Expr, f: &mut Frame) -> Res<Value> {
        match e {
            // A number that is written goes round in 32 bits, as in TestComplete: 3000000000 is -1294967296.
            Expr::Lit(Literal::Int(n)) => Ok(Value::Int(i64::from(*n as i32))),
            Expr::Lit(v) => Ok(v.into()),
            Expr::Foreign { language, text, whole } => crate::engine::eval(self, *language, text, *whole),
            Expr::Name(n) => self.name(n, None, f),
            Expr::Member(o, n) => self.member(o, n, &[], f),
            Expr::Call(callee, args) => match &**callee {
                Expr::Name(n) => self.name(n, Some(args), f),
                Expr::Member(o, n) => self.member(o, n, args, f),
                other => {
                    let v = self.expr(other, f)?;
                    self.index(v, args, f)
                }
            },
            Expr::Set(items) => Ok(Value::List(Rc::new(self.args(items, f)?))),
            Expr::Unary(op, e) => {
                let v = self.expr(e, f)?;
                match (*op, &v) {
                    ("not", Value::Int(_) | Value::Float(_)) => Ok(Value::Int(!bits(&v)?.unwrap_or_default())),
                    ("not", Value::Empty) => Ok(Value::Int(-1)),
                    ("not", Value::Null) => Ok(Value::Null),
                    ("not", Value::Str(s)) if yes_or_no(&v).is_none() || asked_number(&v).is_some() => match asked_number(&v) {
                        Some(n) => Ok(Value::Int(!bits(&Value::Float(n))?.unwrap_or_default())),
                        None => fail(format!("Invalid variant type conversion: '{s}'")),
                    },
                    // It is the same: a true that changes its sign goes on being -1.
                    ("-", Value::Bool(b)) => Ok(Value::Int(-i64::from(*b))),
                    ("-", Value::Empty) => Ok(Value::Int(0)),
                    ("-", Value::Str(_)) => Ok(Value::Float(0.0 - converted(&v)?)),
                    ("not", _) => Ok(Value::Bool(!v.truthy()?)),
                    (_, Value::Int(i)) => Ok(whole(*i, *i, -i)),
                    _ => Ok(Value::Float(0.0 - v.to_float()?)),
                }
            }
            Expr::Binary(op, left, right) => {
                let a = self.expr(left, f)?;
                if let (Value::Bool(known), "and" | "or") = (&a, *op) {
                    if *known == (*op == "or") {
                        return Ok(a);
                    }
                }
                let b = self.expr(right, f)?;
                // `nil` is a zero for a number, and nothing for the rest.
                let counted = |v: &Value| matches!(v, Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Null);
                let nil = |e: &Expr, v: &Value| matches!(v, Value::Empty) && self.is_nil(e, f);
                let (a, b) = if counted(&b) && nil(left, &a) { (Value::Int(0), b) } else if counted(&a) && nil(right, &b) { (a, Value::Int(0)) } else { (a, b) };
                match (constant(left) && constant(right)).then(|| folded(op, &a, &b)).flatten() {
                    Some(v) => Ok(v),
                    None => binary(op, &a, &b),
                }
            }
        }
    }
}

fn with_member(w: &Value, name: &str) -> Option<Rc<dyn Object>> {
    match w {
        Value::Obj(o) if o.has(name) => Some(o.clone()),
        _ => None,
    }
}

/// With a number, `true` is -1, and not 1.
fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Bool(t), Value::Int(n)) | (Value::Int(n), Value::Bool(t)) => *n == -i64::from(*t),
        _ => a.same(b),
    }
}

/// A value as a number for DelphiScript, with the error of TestComplete and the text that is not one.
fn converted(v: &Value) -> Res<f64> {
    asked_number(v).ok_or_else(|| Flow::Error(format!("Could not convert variant of type (OleStr) into type (Double): '{}'", v.text())))
}

/// Whether an `if`, a `while` or an `until` of DelphiScript is met. A null is neither true nor false: it does not say where to go.
fn decides(v: &Value) -> Res<bool> {
    if matches!(v, Value::Null) { fail("Could not convert variant of type (Null) into type (Boolean)") } else { v.truthy() }
}

/// What a null gives with `and`, `or` and `xor`: another one, but when the other value is enough, as in `false and` or `true or`.
fn null_with(op: &str, other: &Value) -> Res<Value> {
    if matches!(other, Value::Null | Value::Empty) || op == "xor" {
        return Ok(Value::Null);
    }
    let yes = yes_or_no(other).ok_or_else(|| Flow::Error(format!("Could not convert variant of type (OleStr) into type (Boolean): '{}'", other.text())))?;
    Ok(if yes == (op == "or") { other.clone() } else { Value::Null })
}

/// What DelphiScript does with a null, that of an empty field: it is less than anything else and only equal to another one and to 0, and what is calculated with it is another null.
fn with_null(op: &str, a: &Value, b: &Value) -> Option<Value> {
    let null = |v: &Value| matches!(v, Value::Null);
    if !null(a) && !null(b) || [a, b].iter().any(|v| matches!(v, Value::Obj(_) | Value::List(_))) {
        return None;
    }
    let zero = |v: &Value| matches!(v, Value::Int(0)) || matches!(v, Value::Float(n) if *n == 0.0);
    let order = null(b).cmp(&null(a));
    let same = null(a) && null(b) || zero(a) || zero(b);
    Some(match op {
        "=" => Value::Bool(same),
        "<>" => Value::Bool(!same),
        "<" => Value::Bool(order.is_lt()),
        ">" => Value::Bool(order.is_gt()),
        "<=" => Value::Bool(order.is_le()),
        ">=" => Value::Bool(order.is_ge()),
        "+" | "-" | "*" | "/" | "div" | "mod" | "shl" | "shr" => Value::Null,
        _ => return None,
    })
}

/// What DelphiScript does with two values that are not objects, dates nor nulls. Nothing when it is not for it to say.
fn mixed(op: &str, a: &Value, b: &Value) -> Res<Option<Value>> {
    use Value::{Bool, Date, Empty, Float, Int, Str};
    // A date is not joined either.
    if let ("+", (Str(t), Date(_)) | (Date(_), Str(t))) = (op, (a, b)) && crate::dates::parse(t).is_none() && asked_number(&Value::str(&**t)).is_none() {
        return fail(format!("Could not convert variant of type (OleStr) into type (Date): '{t}'"));
    }
    if !crate::value::plain(a, b) {
        return Ok(None);
    }
    // Two numbers, or two texts that are joined, as always.
    if matches!((a, b), (Int(_) | Float(_), Int(_) | Float(_))) && !matches!(op, "<" | ">" | "<=" | ">=") {
        return Ok(None);
    }
    Ok(Some(match op {
        // Nothing is not a zero, though it is neither less nor greater.
        "=" | "<>" if matches!((a, b), (Empty, Int(_) | Float(_)) | (Int(_) | Float(_), Empty)) => Bool(op == "<>"),
        "=" | "<>" | "<" | ">" | "<=" | ">=" => {
            let Some(how) = ranked(a, b) else {
                let text = if matches!(a, Str(_)) && asked_number(a).is_none() && yes_or_no(a).is_none() { a } else { b };
                return fail(format!("Could not convert variant of type (OleStr) into type ({}): '{}'", if matches!((a, b), (Bool(_), _) | (_, Bool(_))) { "Boolean" } else { "Double" }, text.text()));
            };
            Bool(match op { "=" => how.is_eq(), "<>" => how.is_ne(), "<" => how.is_lt(), ">" => how.is_gt(), "<=" => how.is_le(), _ => how.is_ge() })
        }
        "+" | "-" | "*" | "and" | "or" | "xor" | "shl" | "shr" if matches!((a, b), (Empty, Empty)) => Empty,
        "+" if matches!((a, b), (Str(_), Str(_) | Empty) | (Empty, Str(_))) => Value::str(a.text() + &b.text()),
        "+" | "-" | "*" => match (a, b) {
            (Int(_), Bool(_) | Empty) | (Bool(_) | Empty, Int(_)) => {
                let (x, y) = (converted(a)? as i64, converted(b)? as i64);
                whole(x, y, match op { "+" => x.wrapping_add(y), "-" => x.wrapping_sub(y), _ => x.wrapping_mul(y) })
            }
            _ => {
                let (x, y) = (converted(a)?, converted(b)?);
                Float(match op { "+" => x + y, "-" => x - y, _ => x * y } + 0.0)
            }
        },
        // First what it is divided by.
        "/" | "div" | "mod" => match converted(b)? {
            0.0 => return fail("Division by zero"),
            y if op == "/" => Float(converted(a)? / y + 0.0),
            y => return binary(op, &Int(Value::Float(converted(a)?).to_int()?), &Int(Float(y).to_int()?)).map(Some),
        },
        "and" | "or" | "xor" => match (a, b) {
            (Int(0), _) if op == "and" => Int(0),
            (Bool(_), Bool(_) | Str(_) | Empty) | (Str(_) | Empty, Bool(_)) => {
                let yes = |v: &Value| yes_or_no(v).ok_or_else(|| Flow::Error(format!("Could not convert variant of type (OleStr) into type (Boolean): '{}'", v.text())));
                let (x, y) = (yes(a)?, yes(b)?);
                Bool(match op { "and" => x && y, "or" => x || y, _ => x != y })
            }
            _ => {
                let (x, y) = (bits(&number(converted(a)?))?.unwrap_or_default(), bits(&number(converted(b)?))?.unwrap_or_default());
                Int(match op { "and" => x & y, "or" => x | y, _ => x ^ y })
            }
        },
        "shl" | "shr" => return binary(op, &Int(Float(converted(a)?).to_int()?), &Int(Float(converted(b)?).to_int()?)).map(Some),
        _ => return Ok(None),
    }))
}

pub fn binary(op: &str, a: &Value, b: &Value) -> Res<Value> {
    if let ("and" | "or" | "xor", (Value::Null, other) | (other, Value::Null)) = (op, (a, b)) && !matches!(other, Value::Obj(_) | Value::List(_)) {
        return null_with(op, other);
    }
    if let Some(v) = with_null(op, a, b) {
        return Ok(v);
    }
    if let Some(v) = mixed(op, a, b)? {
        return Ok(v);
    }
    let ints = match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some((*x, *y)),
        _ => None,
    };
    Ok(match op {
        "=" => Value::Bool(equal(a, b)),
        "<>" => Value::Bool(!equal(a, b)),
        "<" => Value::Bool(a.compare(b)?.is_lt()),
        ">" => Value::Bool(a.compare(b)?.is_gt()),
        "<=" => Value::Bool(a.compare(b)?.is_le()),
        ">=" => Value::Bool(a.compare(b)?.is_ge()),
        "in" => match b {
            Value::List(l) => Value::Bool(l.iter().any(|v| v.same(a))),
            _ => return fail("'in' needs a set"),
        },
        // With a number on one side it is done bit by bit, and `true` is -1: `time < 5000 and not found`
        // is `time < (5000 and (not found))`, a way to stop waiting that the scripts use.
        "and" | "or" | "xor" => match (match (bits(a)?, bits(b)?, a, b) {
            (Some(x), Some(y), ..) => Some((x, y)),
            (Some(x), _, _, Value::Bool(y)) => Some((x, -i64::from(*y))),
            (_, Some(y), Value::Bool(x), _) => Some((-i64::from(*x), y)),
            _ => None,
        }, op) {
            (Some((x, y)), "and") => Value::Int(x & y),
            (Some((x, y)), "or") => Value::Int(x | y),
            (Some((x, y)), _) => Value::Int(x ^ y),
            (None, _) => {
                let (x, y) = (a.truthy()?, b.truthy()?);
                Value::Bool(match op { "and" => x && y, "or" => x || y, _ => x != y })
            }
        },
        "+" => match (a, b) {
            // Text wins: 'n' + 1 is 'n1', as in variants with a non-numeric side.
            (Value::Str(_), _) | (_, Value::Str(_)) => match (a.is_text() && b.is_text(), a.number(), b.number()) {
                (false, Some(x), Some(y)) if !a.is_empty() && !b.is_empty() => number(x + y),
                _ => Value::str(a.text() + &b.text()),
            },
            (Value::Date(d), n) | (n, Value::Date(d)) => Value::Date(d + n.to_float()?),
            _ => ints.map_or_else(|| Ok(Value::Float(a.to_float()? + b.to_float()?)), |(x, y)| Ok(whole(x, y, x.wrapping_add(y))))?,
        },
        "-" => match (a, b, ints) {
            (_, _, Some((x, y))) => whole(x, y, x.wrapping_sub(y)),
            (Value::Date(x), Value::Date(y), _) => Value::Float(x - y),
            (Value::Date(x), n, _) => Value::Date(x - n.to_float()?),
            _ => decimal(a, b, a.to_float()? - b.to_float()?),
        },
        "*" => ints.map_or_else(|| Ok(decimal(a, b, a.to_float()? * b.to_float()?)), |(x, y)| Ok(whole(x, y, x.wrapping_mul(y))))?,
        "/" => match b.to_float()? {
            0.0 => return fail("Division by zero"),
            // It is a decimal also when it is exact.
            y => Value::Float(a.to_float()? / y + 0.0),
        },
        "div" | "mod" => match (a.to_int()?, b.to_int()?) {
            (_, 0) => return fail("Division by zero"),
            (x, y) => Value::Int(if op == "div" { x.wrapping_div(y) } else { x.wrapping_rem(y) }),
        },
        // In 32 bits, and by the remainder of 32: `1 shl 32` is 1. Without sign to the right.
        "shl" | "shr" => match (a.to_int()?, b.to_int()?) {
            (x, by) if i32::try_from(x).is_ok() => Value::Int(i64::from(if op == "shl" { (x as i32).wrapping_shl(by as u32) } else { (x as u32).wrapping_shr(by as u32) as i32 })),
            (x, by) => Value::Int(if op == "shl" { x.wrapping_shl(by as u32) } else { (x as u64).wrapping_shr(by as u32) as i64 }),
        },
        _ => return fail(format!("operador '{op}' desconocido")),
    })
}

/// Whether it is made only of numbers that are written, and not of anything that has to be asked.
fn constant(e: &Expr) -> bool {
    match e {
        Expr::Lit(Literal::Int(_) | Literal::Float(_) | Literal::Str(_)) => true,
        Expr::Unary("-", e) => constant(e),
        Expr::Binary("+" | "-" | "*" | "/", a, b) => constant(a) && constant(b),
        _ => false,
    }
}

/// TestComplete does by itself what is between numbers that are written, with decimals: what is exact and has room in 32 bits is a whole number, and the rest is a decimal.
/// That is why `65536 * 65536` is 4294967296, and the same with variables is 0.
fn folded(op: &str, a: &Value, b: &Value) -> Option<Value> {
    // A text that says a number counts as one, but two of them are joined.
    if matches!((op, a, b), ("+", Value::Str(_), Value::Str(_))) {
        return None;
    }
    let (x, y) = (asked_number(a)?, asked_number(b)?);
    let n = match op {
        "+" => x + y,
        "-" => x - y,
        "*" => x * y,
        "/" if y != 0.0 => x / y,
        _ => return None,
    };
    Some(if n.fract() == 0.0 && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) { Value::Int(n as i64) } else { Value::Float(n) })
}

/// What is done with whole numbers goes round in 32 bits, as in TestComplete, unless one of them already had more: those come from an object.
pub fn whole(x: i64, y: i64, n: i64) -> Value {
    Value::Int(if i32::try_from(x).is_ok() && i32::try_from(y).is_ok() { i64::from(n as i32) } else { n })
}

/// With a decimal the result is another one, also when it is exact.
fn decimal(a: &Value, b: &Value, n: f64) -> Value {
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) { Value::Float(n + 0.0) } else { number(n) }
}

/// A number to do something with it bit by bit: a decimal is rounded, a half to the even one, and has to have room in 32 bits.
fn bits(v: &Value) -> Res<Option<i64>> {
    match v {
        Value::Int(n) => Ok(Some(*n)),
        Value::Float(f) => match f.round_ties_even() {
            n if (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) => Ok(Some(n as i64)),
            _ => fail("Overflow while converting variant of type (Double) into type (Integer)"),
        },
        _ => Ok(None),
    }
}

fn number(f: f64) -> Value {
    if f.fract() == 0.0 && f.abs() < 9e15 { Value::Int(f as i64) } else { Value::Float(f) }
}
