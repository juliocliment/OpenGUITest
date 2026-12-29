//! `WMI`: what Windows says of the computer. Only of this one: with another, nothing is asked.

use crate::com::ComObject;
use crate::host::arg;
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Object, Res, Value, fail};
use std::rc::Rc;
use std::time::{Duration, Instant};

const NAMES: [&str; 3] = [".", "localhost", "127.0.0.1"];

fn service() -> Res<Rc<dyn Object>> {
    let locator = ComObject::create("WbemScripting.SWbemLocator")?;
    let made = locator.get("ConnectServer", &[Value::str("."), Value::str(r"root\cimv2")])?;
    if let Value::Obj(o) = made { Ok(o) } else { fail("WMI does not answer") }
}

/// What it is in the first object that a question gives, when there is one.
fn first(rt: &Runtime, query: &str, property: &str) -> Res<Option<Value>> {
    let Value::Obj(found) = service()?.invoke(rt, "ExecQuery", &[Value::str(query)])? else { return Ok(None) };
    if found.invoke(rt, "Count", &[])?.to_int()? == 0 {
        return Ok(None);
    }
    let Value::Obj(one) = found.invoke(rt, "ItemIndex", &[Value::Int(0)])? else { return Ok(None) };
    one.invoke(rt, property, &[]).map(Some)
}

/// A text inside of a question.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\\', r"\\").replace('\'', r"\'"))
}

/// That of a service, by the name that Windows shows.
fn state(rt: &Runtime, name: &str) -> Res<Option<String>> {
    first(rt, &format!("SELECT State FROM Win32_Service WHERE DisplayName = {}", quoted(name)), "State").map(|s| s.map(|s| s.text()))
}

/// Until it is so, or its time is over. Whether it came to be.
fn wait(rt: &Runtime, time: &Value, mut so: impl FnMut() -> Res<bool>) -> Res<bool> {
    let end = Instant::now() + Duration::from_millis(time.to_int()?.max(0) as u64);
    loop {
        rt.over()?;
        if so()? {
            return Ok(true);
        }
        if Instant::now() >= end {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Whether a program is open, by the name of its file.
fn runs(rt: &Runtime, file: &str) -> Res<bool> {
    first(rt, &format!("SELECT Name FROM Win32_Process WHERE Name = {}", quoted(file)), "Name").map(|n| n.is_some())
}

pub fn call(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    let text = |i: usize| arg(a, i).text();
    let missed = |done: Res<bool>, what: String| done.map(|d| {
        if !d {
            rt.log.add(Level::Error, what, "");
        }
        Value::Empty
    });
    Some(match low {
        "computername" => Ok(Value::str(".")),
        "service" => service().map(Value::Obj),
        "processexists" => runs(rt, &text(0)).map(Value::Bool),
        "getservicestate" => state(rt, &text(0)).map(|s| Value::str(s.unwrap_or_default())),
        // Those of the system.
        "getenvironmentvariable" => first(rt, &format!("SELECT VariableValue FROM Win32_Environment WHERE SystemVariable = TRUE AND Name = {}", quoted(&text(0))), "VariableValue")
            .map(|v| Value::str(v.map(|v| v.text()).unwrap_or_default())),
        "waitforprocessexit" => missed(wait(rt, &arg(a, 1), || runs(rt, &text(0)).map(|r| !r)), format!("The \"{}\" process has not closed during the timeout period.", text(0))),
        "maxeventcount" => Ok(Value::Int(50)),
        "waitforservicestate" => missed(match state(rt, &text(0)) {
            Ok(None) => {
                rt.log.add(Level::Error, format!("The \"{}\" service is not registered.", text(0)), "");
                return Some(Ok(Value::Empty));
            }
            Err(e) => Err(e),
            Ok(_) => wait(rt, &arg(a, 2), || Ok(state(rt, &text(0))?.is_some_and(|s| s.eq_ignore_ascii_case(&text(1))))),
        }, format!("the service {} has not come to be '{}'", text(0), text(1))),
        _ => return None,
    })
}

pub fn assign(name: &str, value: &Value) -> Res<()> {
    let asked = value.text();
    if name.eq_ignore_ascii_case("ComputerName") && NAMES.iter().any(|n| n.eq_ignore_ascii_case(asked.trim())) {
        return Ok(());
    }
    if name.eq_ignore_ascii_case("ComputerName") { fail("WMI only answers for this computer: its ComputerName can only be '.'") } else { fail(format!("WMI.{name} cannot be given")) }
}
