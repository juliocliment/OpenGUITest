//! Stops a run between two steps, or two lines of a script, and lets whoever launched it look and go on. Orders come through the
//! standard input, one per line with tabulators between its parts, and how it is comes out in `/status` of the local API:
//!
//!   breaks [step|<test>|4/1] [line|<unit>|33]...   where it stops: all of them each time
//!   to     step|<test>|4/1                         goes on up to there
//!   go, into, over, out, pause
//!   set    <parameter|variable|project|local> <name> <value>
//!   eval   <code>
//!
//!   watch  <code>...                              what is calculated each time it stops
//!
//! In a value, `\t`, `\n` and `\\` are a tabulator, a new line and a bar. When the input ends it does not stop any more, and if it was stopped it ends there:
//! nobody would let it go on.

use crate::hold::Now;
use crate::runtime::Runtime;
use crate::status;
use crate::value::{Flow, Res, Value};
use std::io::BufRead;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

/// A step of a test, or a line of a script.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Name, in lower case, and position from the outside in.
    Step(String, Vec<usize>),
    Line(String, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Go,
    /// At the next step, wherever it is.
    Into,
    /// At the next one of this depth, or of a lesser one.
    Over(usize),
    Out(usize),
}

#[derive(Debug, PartialEq)]
enum Order {
    Breaks(Vec<Place>),
    To(Place),
    Go,
    Into,
    Over,
    Out,
    Pause,
    Set(String, String, String),
    Eval(String),
    Watch(Vec<String>),
}

struct State {
    watched: Vec<String>,
    breaks: Vec<Place>,
    /// Only once.
    to: Option<Place>,
    mode: Mode,
    orders: std::collections::VecDeque<Order>,
    /// Nobody gives orders any more.
    gone: bool,
    /// Something asked for in a pause is running: it does not stop.
    asking: bool,
    /// The pause was asked for in the window of the run, and the log says it.
    window: bool,
    /// How many times something has changed in a pause.
    turn: u64,
}

/// Whoever gives the orders of a run.
pub struct Debugger {
    state: Mutex<State>,
    signal: Condvar,
    paused: Mutex<Option<Paused>>,
}

/// That of this run, with `--debug`.
static CURRENT: OnceLock<Arc<Debugger>> = OnceLock::new();

pub fn current() -> Option<Arc<Debugger>> {
    CURRENT.get().cloned()
}

/// A value that can be seen in a pause.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// As in the order `set`.
    pub scope: &'static str,
    pub name: String,
    pub kind: &'static str,
    pub value: String,
}

/// How it is while it is stopped.
#[derive(Clone, Debug, Default)]
pub struct Paused {
    pub turn: u64,
    /// Where it is, from the test of the plan in: test or unit and routine, and its step or its line.
    pub stack: Vec<(String, Result<Vec<usize>, u32>)>,
    pub values: Vec<Shown>,
    /// What was asked for last, its answer and whether it is an error.
    pub answer: Option<(String, String, bool)>,
}

/// What can be seen and changed where it stops.
pub trait Scope {
    fn values(&self) -> Vec<Shown>;
    fn set(&mut self, scope: &str, name: &str, text: &str) -> Result<(), String>;
    fn eval(&mut self, code: &str) -> Res<Value>;
}

fn unescaped(text: &str) -> String {
    let mut out = String::new();
    let mut all = text.chars();
    while let Some(c) = all.next() {
        match c {
            '\\' => match all.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some(c) => out.push(c),
                None => out.push('\\'),
            },
            c => out.push(c),
        }
    }
    out
}

fn place(text: &str) -> Option<Place> {
    let mut parts = text.split('|');
    let (kind, name, at) = (parts.next()?, parts.next()?.to_lowercase(), parts.next()?);
    match kind {
        "step" => Some(Place::Step(name, at.split('/').map(|n| n.parse().ok()).collect::<Option<_>>()?)),
        "line" => Some(Place::Line(name, at.parse().ok()?)),
        _ => None,
    }
}

fn order(line: &str) -> Option<Order> {
    let parts: Vec<&str> = line.trim_end_matches(['\r', '\n']).split('\t').collect();
    Some(match parts[..] {
        ["breaks", ..] => Order::Breaks(parts[1..].iter().filter_map(|p| place(p)).collect()),
        ["to", at] => Order::To(place(at)?),
        ["go"] => Order::Go,
        ["into"] => Order::Into,
        ["over"] => Order::Over,
        ["out"] => Order::Out,
        ["pause"] => Order::Pause,
        ["set", scope, name, value] => Order::Set(scope.into(), name.into(), unescaped(value)),
        ["eval", code] => Order::Eval(unescaped(code)),
        ["watch", ..] => Order::Watch(parts[1..].iter().map(|c| unescaped(c)).collect()),
        _ => return None,
    })
}

impl Debugger {
    pub fn new() -> Debugger {
        let state = State { watched: vec![], breaks: vec![], to: None, mode: Mode::Go, orders: Default::default(), gone: false, asking: false, window: false, turn: 0 };
        Debugger { state: Mutex::new(state), signal: Condvar::new(), paused: Mutex::new(None) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether something that was asked for in a pause is running.
    pub fn is_asking(&self) -> bool {
        self.state().asking
    }

    pub fn paused(&self) -> Option<Paused> {
        self.paused.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn show(&self, p: Option<Paused>) {
        *self.paused.lock().unwrap_or_else(|e| e.into_inner()) = p;
    }

    /// Whether somebody is still at the other side: if not, it does not stop.
    pub fn listens(&self) -> bool {
        !self.state().gone
    }

    /// How it is, for the window of the run.
    pub fn now(&self) -> Now {
        match () {
            _ if self.paused().is_some() => Now::Paused,
            _ if self.state().window => Now::Pausing,
            _ => Now::Runs,
        }
    }

    /// The button of that window: whoever is at the other side sees the same pause as if it were theirs, and either of both can go on.
    pub fn turn(&self) {
        let paused = self.paused().is_some();
        let mut s = self.state();
        if paused {
            s.orders.push_back(Order::Go);
        } else {
            s.window = !s.window;
            s.mode = if s.window { Mode::Into } else { Mode::Go };
        }
        self.signal.notify_all();
    }

    /// A line of the input; `None`, that it has ended.
    pub fn tell(&self, line: Option<&str>) {
        let mut s = self.state();
        match line.map(order) {
            None => s.gone = true,
            // These two also count while it runs.
            Some(Some(Order::Breaks(b))) => s.breaks = b,
            Some(Some(Order::Pause)) => s.mode = Mode::Into,
            Some(Some(o)) => s.orders.push_back(o),
            Some(None) => {}
        }
        self.signal.notify_all();
    }
}

/// Takes orders from the standard input. It waits for the first one, that says where to stop: a run must not go past a place before knowing it.
pub fn open() {
    let all = CURRENT.get_or_init(|| Arc::new(Debugger::new())).clone();
    let (first, known) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            all.tell(Some(&line));
            let _ = first.send(());
        }
        all.tell(None);
        let _ = first.send(());
    });
    let _ = known.recv();
}

/// Text for a variable, with the type of what it had.
pub fn typed(before: &Value, text: &str) -> Result<Value, String> {
    let bad = |what: &str| format!("'{text}' is not {what}");
    Ok(match before {
        Value::Bool(_) => Value::Bool(match text.trim().to_lowercase().as_str() { "true" | "sí" | "si" => true, "false" | "no" => false, _ => return Err(bad("True or False")) }),
        Value::Int(_) => Value::Int(text.trim().parse().map_err(|_| bad("a whole number"))?),
        Value::Float(_) => Value::Float(openguitest_formats::objects::decimal(text).ok_or_else(|| bad("a number"))?),
        Value::Date(_) | Value::Obj(_) | Value::List(_) => return Err("that value can only be changed by evaluating code".into()),
        Value::Empty | Value::Null | Value::Str(_) => Value::str(text),
    })
}

pub fn shown(scope: &'static str, name: &str, v: &Value) -> Shown {
    let kind = match v {
        Value::Empty | Value::Null => "empty",
        Value::Bool(_) => "yes or no",
        Value::Int(_) => "whole number",
        Value::Float(_) => "number",
        Value::Date(_) => "date",
        Value::Str(_) => "text",
        Value::List(_) => "list",
        Value::Obj(_) => "object",
    };
    Shown { scope, name: name.into(), kind, value: v.text().chars().take(2000).collect() }
}

/// Whether it may stop at a place, before knowing how deep it is. What has been asked for in a pause does not stop.
pub fn may_stop(rt: &Runtime, at: &Place) -> bool {
    rt.debug.as_ref().is_some_and(|d| {
        let s = d.state();
        !s.asking && !s.gone && (s.mode != Mode::Go || s.breaks.contains(at) || s.to.as_ref() == Some(at))
    })
}

/// A run that is stopped. Whoever makes it says what there is to see and answers what is asked for.
pub struct Pause {
    debugger: Arc<Debugger>,
    depth: usize,
    begun: Instant,
    pub answer: Option<(String, String, bool)>,
}

/// What to do in a pause.
pub enum Next {
    End(Res<()>),
    Set(String, String, String),
    Eval(String),
    /// Everything has to be shown again.
    Again,
}

impl Pause {
    /// It stops before a step or a line, if it has to.
    pub fn begin(rt: &Runtime, at: impl FnOnce() -> Place, quiet: bool) -> Option<Pause> {
        let d = rt.debug.as_ref()?;
        let mut s = d.state();
        if s.asking || s.gone {
            return None;
        }
        let (at, depth) = (at(), rt.log.steps.borrow().len() + rt.calls.borrow().len());
        let told = s.breaks.contains(&at) || s.to.as_ref() == Some(&at);
        let stops = told || !quiet && match s.mode {
            Mode::Go => false,
            Mode::Into => true,
            Mode::Over(n) => depth <= n,
            Mode::Out(n) => depth < n,
        };
        if !stops {
            return None;
        }
        s.to = None;
        s.orders.clear();
        drop(s);
        Some(Pause { debugger: d.clone(), depth, begun: Instant::now(), answer: None })
    }

    /// What is calculated each time.
    pub fn watched(&self) -> Vec<String> {
        self.debugger.state().watched.clone()
    }

    /// While something is calculated, it does not stop inside.
    pub fn asking(&self, yes: bool) {
        self.debugger.state().asking = yes;
    }

    pub fn watch(name: &str, v: Res<Value>) -> Shown {
        match v {
            Ok(v) => shown("watch", name, &v),
            Err(Flow::Error(e)) => Shown { scope: "watch", name: name.into(), kind: "error", value: e },
            Err(_) => shown("watch", name, &Value::Empty),
        }
    }

    /// What the code that was asked for gives.
    pub fn answered(&mut self, code: String, v: Res<Value>) -> Res<()> {
        self.answer = Some(match v {
            Ok(v) => (code, shown("", "", &v).value, false),
            Err(Flow::Error(e)) => (code, e, true),
            Err(e @ Flow::Stop { .. }) => return Err(e),
            Err(_) => (code, String::new(), false),
        });
        Ok(())
    }

    /// Shows how it is and waits for an order.
    pub fn next(&self, rt: &Runtime, values: Vec<Shown>) -> Next {
        let d = &self.debugger;
        let mut stack: Vec<_> = rt.log.steps.borrow().iter().map(|(t, p)| (t.clone(), Ok(p.clone()))).collect();
        stack.extend(rt.calls.borrow().iter().map(|(r, line, _)| (r.clone(), Err(*line))));
        let turn = {
            let mut s = d.state();
            s.turn += 1;
            s.turn
        };
        status::action(|| "paused".into());
        d.show(Some(Paused { turn, stack, values, answer: self.answer.clone() }));
        let mut s = d.state();
        let o = loop {
            if s.gone {
                return Next::End(Err(Flow::Stop { all: true }));
            }
            if let Some(o) = s.orders.pop_front() {
                break o;
            }
            // The buttons of its window do not go through here.
            if rt.log.hold.stops() {
                drop(s);
                return Next::End(rt.over());
            }
            s = d.signal.wait_timeout(s, std::time::Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
        };
        s.mode = match o {
            Order::Go => Mode::Go,
            Order::Into => Mode::Into,
            Order::Over => Mode::Over(self.depth),
            Order::Out => Mode::Out(self.depth),
            Order::To(p) => {
                s.to = Some(p);
                Mode::Go
            }
            Order::Set(kind, name, text) => return Next::Set(kind, name, text),
            Order::Eval(code) => return Next::Eval(code),
            Order::Watch(w) => {
                s.watched = w;
                return Next::Again;
            }
            Order::Breaks(_) | Order::Pause => return Next::Again,
        };
        Next::End(Ok(()))
    }

    /// It goes on. The time that somebody looks at it is not of the test.
    pub fn end(self, rt: &Runtime) {
        let time = self.begun.elapsed();
        rt.log.longer(time);
        self.debugger.show(None);
        let window = std::mem::take(&mut self.debugger.state().window);
        if window {
            rt.log.paused(time);
        }
    }
}

/// Before a step or a line. `quiet`, it does nothing: it stops there only when it has been told to.
pub fn before(rt: &Runtime, at: impl FnOnce() -> Place, quiet: bool, scope: &mut dyn Scope) -> Res<()> {
    let Some(mut p) = Pause::begin(rt, at, quiet) else { return Ok(()) };
    let done = loop {
        p.asking(true);
        let mut values: Vec<Shown> = p.watched().iter().map(|w| Pause::watch(w, scope.eval(w))).collect();
        p.asking(false);
        values.extend(scope.values());
        match p.next(rt, values) {
            Next::End(done) => break done,
            Next::Set(kind, name, text) => p.answer = scope.set(&kind, &name, &text).err().map(|e| (name, e, true)),
            Next::Eval(code) => {
                p.asking(true);
                let v = scope.eval(&code);
                p.asking(false);
                if let Err(e) = p.answered(code, v) {
                    break Err(e);
                }
            }
            Next::Again => {}
        }
    };
    p.end(rt);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_are_understood() {
        assert_eq!(order("breaks\tstep|Login|4/1\tline|Tools|33\tnothing\r"), Some(Order::Breaks(vec![Place::Step("login".into(), vec![4, 1]), Place::Line("tools".into(), 33)])));
        assert_eq!(order("set\tvariable\tName\ta\\tb\\\\c\\nd"), Some(Order::Set("variable".into(), "Name".into(), "a\tb\\c\nd".into())));
        assert_eq!(order("watch\ta + 1\tb"), Some(Order::Watch(vec!["a + 1".into(), "b".into()])));
        assert_eq!((order("over"), order("to\tstep|A|x"), order("else")), (Some(Order::Over), None, None));
    }

    #[test]
    fn a_text_takes_the_type_of_what_there_was() {
        assert!(matches!(typed(&Value::Int(1), " 7 "), Ok(Value::Int(7))) && matches!(typed(&Value::Bool(true), "no"), Ok(Value::Bool(false))));
        assert!(matches!(typed(&Value::Float(1.0), "2,5"), Ok(Value::Float(f)) if f == 2.5) && typed(&Value::Int(1), "x").is_err());
    }
}
