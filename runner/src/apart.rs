//! `Runner.CallObjectMethodAsync` and `SetObjectPropertyAsync`: what is asked to the program goes on there while the script does other things, as closing the window that it has opened.
//!
//! Only what is of the program itself is left behind. What TestComplete adds to its controls, as a click, does not wait for what it opens, and the other objects of the
//! scripts live in the runner: those have ended when the call is given back.

use crate::agent::{Agent, Trouble, Val};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Object, Res, Value, fail};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Who is doing it, with the number that it gave.
pub enum Inside {
    /// Its process.
    Delphi(u32),
    /// Its process.
    Java(u32),
    Net(crate::net::Link),
}

enum State {
    Running(Inside, i64),
    Done(Value),
    Failed(String),
}

/// What has been called without waiting for it.
struct Call {
    /// What was called, for the log.
    what: String,
    state: RefCell<State>,
}

/// Those of a run.
#[derive(Default)]
pub struct Calls {
    /// The member that is being asked for in this way, until it reaches the program.
    asked: RefCell<Option<String>>,
    begun: Cell<Option<(Inside, i64)>>,
    /// Those that a script may not have asked about.
    open: RefCell<Vec<Rc<Call>>>,
}

/// Whether a member that goes now to the program is the one that nobody waits for: then it has to be begun there, and told with `begun`.
pub fn wanted(rt: &Runtime, name: &str) -> bool {
    rt.apart.asked.borrow_mut().take_if(|n| n.eq_ignore_ascii_case(name)).is_some()
}

/// The program has begun it.
pub fn begun(rt: &Runtime, inside: Inside, number: &Val) {
    rt.unsettled.set(true);
    rt.apart.begun.set(Some((inside, number.int())));
}

/// Calls a method or, with a value, gives it to a property, without waiting for it.
pub fn call(rt: &Runtime, of: &Rc<dyn Object>, name: &str, args: &[Value], value: Option<Value>) -> Res<Value> {
    rt.apart.asked.replace(Some(name.into()));
    let done = match value {
        None => of.invoke(rt, name, args),
        Some(v) => of.assign(rt, name, args, v).map(|()| Value::Empty),
    };
    rt.apart.asked.take();
    let begun = rt.apart.begun.take();
    let state = match begun {
        Some((inside, number)) => State::Running(inside, number),
        None => State::Done(plain(done?)),
    };
    let open = matches!(state, State::Running(..));
    let call = Rc::new(Call { what: format!("{}.{name}", of.describe()), state: RefCell::new(state) });
    if open {
        rt.apart.open.borrow_mut().push(call.clone());
    }
    Ok(Value::Obj(call))
}

const CLOSED: &str = "the application was closed before it ended";

/// At the end of a test: what went wrong in a call that the script did not ask about. One that is still running is left there.
pub fn forget(rt: &Runtime) {
    let open = rt.apart.open.take();
    if !open.is_empty() {
        // The last one may have just begun.
        crate::app::finish(rt);
    }
    for call in open {
        call.look(rt);
        // One that closes the program does not get to say that it has ended: it is what it was called for.
        if let State::Failed(why) = &*call.state.borrow() && why != CLOSED {
            rt.log.add(Level::Error, format!("{}: {why}", call.what), "It was called without waiting for it, and the script did not ask how it ended.");
        }
    }
}

/// An object is not given, as in TestComplete.
fn plain(v: Value) -> Value {
    if matches!(v, Value::Obj(_)) { Value::Empty } else { v }
}

fn ask(rt: &Runtime, pid: u32, how: impl Fn(&mut Agent) -> Result<Val, Trouble>) -> Result<Val, Trouble> {
    if let Some(a) = rt.agent.borrow_mut().as_mut().filter(|a| a.pid == pid) {
        return how(a);
    }
    // The script is with another program now.
    how(&mut Agent::attach(pid).map_err(|_| Trouble::Gone)?)
}

impl Call {
    /// Asks the program, once, when it had not ended.
    fn look(&self, rt: &Runtime) {
        let mut state = self.state.borrow_mut();
        let State::Running(inside, number) = &*state else { return };
        let what = || vec![Val::Str("ended".into()), Val::Int(*number)];
        let said = match inside {
            Inside::Delphi(pid) => ask(rt, *pid, |a| a.ask(what())),
            Inside::Java(pid) => ask(rt, *pid, |a| a.ask_java(what())),
            Inside::Net(link) => link.borrow_mut().ask(what()),
        };
        let now = match (said, inside) {
            // It is asked again later.
            (Err(Trouble::Busy(_)), _) => return,
            (Err(Trouble::Gone), _) => State::Failed(CLOSED.into()),
            (Err(Trouble::Failed(why)), _) => State::Failed(why),
            (Ok(said), inside) => match (said.list(), inside) {
                ([Val::Bool(true), answer], Inside::Net(link)) => match crate::net::ended(link, answer) {
                    Ok(v) => State::Done(plain(v)),
                    Err(why) => State::Failed(why),
                },
                ([Val::Bool(true), v, why], _) if why.str().is_empty() => State::Done(plain(crate::app::to_value(v.clone()))),
                ([Val::Bool(true), _, why], _) => State::Failed(why.str().into()),
                _ => return,
            },
        };
        *state = now;
    }

    /// The same, for a script: what went wrong there is an error here.
    fn ended(&self, rt: &Runtime) -> Res<bool> {
        self.look(rt);
        match &*self.state.borrow() {
            State::Running(..) => Ok(false),
            State::Done(_) => Ok(true),
            State::Failed(why) => {
                // It is not said again at the end.
                rt.apart.open.borrow_mut().retain(|c| !std::ptr::eq(&**c, self));
                fail(format!("{}: {why}", self.what))
            }
        }
    }
}

impl Object for Call {
    fn describe(&self) -> String {
        "CallObjectMethodAsyncResult".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "completed" => self.ended(rt).map(Value::Bool),
            "returnvalue" => {
                self.ended(rt)?;
                Ok(if let State::Done(v) = &*self.state.borrow() { v.clone() } else { Value::Empty })
            }
            // In milliseconds; -1 is as long as it takes. When the time is over, the script goes on.
            "waitforcompletion" => {
                let most = a.first().map_or(Ok(-1), Value::to_int)?;
                let begun = Instant::now();
                while !self.ended(rt)? && (most < 0 || begun.elapsed() < Duration::from_millis(most as u64)) {
                    if rt.log.late() {
                        return fail(format!("{} has not ended", self.what));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(Value::Empty)
            }
            _ => fail(format!("{} has no '{name}'", self.describe())),
        }
    }
}
