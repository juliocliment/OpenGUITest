//! `Utils.Timers`, `Utils.Enumerator` and `Utils.CreateStubObject`. A timer calls a routine every so often: here there is only one thing at a time, so it is done between two lines or
//! two steps, and while something is waited for, as in TestComplete.

use crate::host::{arg, text};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct Timer {
    name: RefCell<String>,
    routine: RefCell<String>,
    every: Cell<i64>,
    on: Cell<bool>,
    next: Cell<Instant>,
}

/// Those of a test.
#[derive(Default)]
pub struct Timers {
    all: RefCell<Vec<Rc<Timer>>>,
    /// One is being answered: the others wait.
    busy: Cell<bool>,
}

impl Timers {
    pub fn forget(&self) {
        self.all.borrow_mut().clear();
    }

    /// Until the next one, when there is some.
    pub fn next(&self) -> Option<Duration> {
        if self.busy.get() {
            return None;
        }
        let now = Instant::now();
        self.all.borrow().iter().filter(|t| t.on.get() && t.every.get() > 0).map(|t| t.next.get().saturating_duration_since(now)).min()
    }
}

/// Calls those whose time has come.
pub fn answer(rt: &Runtime) -> Res<()> {
    let timers = &rt.timers;
    if timers.busy.get() || timers.all.borrow().is_empty() || !timers.next().is_some_and(|n| n.is_zero()) {
        return Ok(());
    }
    timers.busy.set(true);
    let now = Instant::now();
    let due: Vec<Rc<Timer>> = timers.all.borrow().iter().filter(|t| t.on.get() && t.every.get() > 0 && t.next.get() <= now).cloned().collect();
    let mut done = Ok(());
    for t in due {
        let path = t.routine.borrow().clone();
        let found = path.rsplit_once('.').and_then(|(unit, name)| rt.find_routine(Some(unit), name));
        // One that is not there is not called, and nothing is said, as in TestComplete.
        done = match found.map(|r| rt.call(&r, vec![])) {
            Some(Err(Flow::Error(m))) => {
                rt.note(Level::Error, format!("the timer that calls {path}: {m}"), "");
                Ok(())
            }
            Some(Err(stop @ Flow::Stop { .. })) => Err(stop),
            _ => Ok(()),
        };
        // From now: those that have been lost while something else was done are not made up for.
        t.next.set(Instant::now() + Duration::from_millis(t.every.get().max(1) as u64));
        if done.is_err() {
            break;
        }
    }
    timers.busy.set(false);
    done
}

struct List;

impl Object for List {
    fn describe(&self) -> String {
        "Utils.Timers".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let all = &rt.timers.all;
        // By its place or by its name.
        let which = || {
            let wanted = text(a, 0);
            let all = all.borrow();
            let found = wanted.parse::<usize>().ok().filter(|i| *i < all.len()).or_else(|| all.iter().position(|t| !wanted.is_empty() && t.name.borrow().eq_ignore_ascii_case(&wanted)));
            if found.is_none() {
                rt.note(Level::Error, format!("Invalid timer name or index: \"{wanted}\""), "");
            }
            found
        };
        Ok(match name.to_ascii_lowercase().as_str() {
            "add" => {
                if a.len() < 3 {
                    return fail("Wrong number of parameters or invalid property assignment");
                }
                let every = arg(a, 0).to_int()?;
                let t = Rc::new(Timer { name: Default::default(), routine: RefCell::new(text(a, 1)), every: Cell::new(every), on: Cell::new(arg(a, 2).truthy()?), next: Cell::new(Instant::now() + Duration::from_millis(every.max(0) as u64)) });
                all.borrow_mut().push(t.clone());
                Value::obj(One(t))
            }
            "count" => Value::Int(all.borrow().len() as i64),
            "items" => match which() {
                Some(i) => Value::obj(One(all.borrow()[i].clone())),
                None => Value::obj(crate::absent::Absent::new(format!("Utils.Timers.Items({})", text(a, 0)))),
            },
            "delete" => {
                if let Some(i) = which() {
                    all.borrow_mut().remove(i);
                }
                Value::Empty
            }
            "clear" => {
                rt.timers.forget();
                Value::Empty
            }
            _ => return fail(format!("Utils.Timers has no '{name}'")),
        })
    }
}

struct One(Rc<Timer>);

impl Object for One {
    fn describe(&self) -> String {
        format!("timer {}", self.0.routine.borrow())
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(self.0.name.borrow().clone()),
            "timerproc" => Value::str(self.0.routine.borrow().clone()),
            "interval" => Value::Int(self.0.every.get()),
            "enabled" => Value::Bool(self.0.on.get()),
            _ => return fail(format!("a timer has no '{name}'")),
        })
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        match name.to_ascii_lowercase().as_str() {
            "name" => *self.0.name.borrow_mut() = value.text(),
            "timerproc" => *self.0.routine.borrow_mut() = value.text(),
            "interval" => self.0.every.set(value.to_int()?),
            "enabled" => self.0.on.set(value.truthy()?),
            _ => return fail(format!("a timer has no '{name}'")),
        }
        // It begins to count again.
        self.0.next.set(Instant::now() + Duration::from_millis(self.0.every.get().max(0) as u64));
        Ok(())
    }
}

/// An object that has whatever is asked of it, and does nothing. As a value it is nothing.
struct Stub;

impl Object for Stub {
    fn describe(&self) -> String {
        String::new()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn is_absent(&self) -> bool {
        true
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        Ok(if name.eq_ignore_ascii_case("exists") { Value::Bool(false) } else { Value::obj(Stub) })
    }
    fn assign(&self, _rt: &Runtime, _name: &str, _a: &[Value], _value: Value) -> Res<()> {
        Ok(())
    }
}

/// What a collection of Windows, or one of here, has, one after another.
struct Enumerator {
    all: Vec<Value>,
    at: Cell<usize>,
}

impl Object for Enumerator {
    fn describe(&self) -> String {
        "enumerator".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "atend" => Value::Bool(self.at.get() >= self.all.len()),
            "item" => self.all.get(self.at.get()).cloned().ok_or_else(|| Flow::Error("'Item' is null or not an object".into()))?,
            "movenext" => {
                self.at.set((self.at.get() + 1).min(self.all.len()));
                Value::Empty
            }
            "movefirst" => {
                self.at.set(0);
                Value::Empty
            }
            _ => return fail(format!("an enumerator has no '{name}'")),
        })
    }
}

/// `Utils.…`, but for what has to do with pictures.
pub fn utils(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    Some(match low {
        "timers" => Ok(Value::obj(List)),
        // It has whatever is asked of it, and does nothing.
        "createstubobject" => Ok(Value::obj(Stub)),
        "enumerator" => (|| {
            let nothing = || Flow::Error("Object not a collection".into());
            let Value::Obj(o) = arg(a, 0) else { return Err(nothing()) };
            let all = match crate::com::each(&o) {
                Some(all) => all?,
                // One of here: by its places.
                None => {
                    let n = o.invoke(rt, "Count", &[]).and_then(|n| n.to_int()).map_err(|_| nothing())?;
                    (0..n).map(|i| o.invoke(rt, "Item", &[Value::Int(i)])).collect::<Res<_>>()?
                }
            };
            Ok(Value::obj(Enumerator { all, at: Cell::new(0) }))
        })(),
        _ => return None,
    })
}
