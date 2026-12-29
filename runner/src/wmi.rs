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

/// Goes through what a question gives, one after another.
fn each(rt: &Runtime, query: &str, mut what: impl FnMut(usize, &Rc<dyn Object>) -> Res<bool>) -> Res<()> {
    let Value::Obj(found) = service()?.invoke(rt, "ExecQuery", &[Value::str(query)])? else { return Ok(()) };
    for (i, one) in crate::com::each(&found).unwrap_or_else(|| Ok(vec![]))?.into_iter().enumerate() {
        rt.over()?;
        if let Value::Obj(o) = one && !what(i, &o)? {
            break;
        }
    }
    Ok(())
}

/// Writes in the log all that a question gives: a folder with one for each thing, by its name, and what is known of it. What is a number of bytes is said in megabytes.
fn post(rt: &Runtime, title: &str, query: &str, name: &str, known: &[(&str, &str)]) -> Res<Value> {
    rt.open_folder(title, "");
    let done = each(rt, query, |i, o| {
        let own = if name.is_empty() { format!("Processor #{}", i + 1) } else { o.invoke(rt, name, &[])?.text() };
        rt.open_folder(&own, "");
        for (said, property) in known {
            let v = o.invoke(rt, property, &[])?;
            let v = if said.ends_with("(MB)") && !v.is_empty() { Value::Float(v.number().unwrap_or(0.0) / 1_048_576.0) } else { v };
            rt.note(Level::Message, format!("{said}: {}", v.text()), "");
        }
        rt.close_folder();
        Ok(true)
    });
    rt.close_folder();
    done.map(|()| Value::Empty)
}

/// The last ones of the system, with its errors and its warnings as such.
fn events(rt: &Runtime) -> Res<Value> {
    rt.open_folder("System Events", "");
    let mut left = 50;
    let done = each(rt, "SELECT * FROM Win32_NTLogEvent WHERE Logfile = 'System'", |_, o| {
        rt.open_folder(&o.invoke(rt, "SourceName", &[])?.text(), "");
        for (said, property) in [("User", "User"), ("Category", "CategoryString")] {
            rt.note(Level::Message, format!("{said}: {}", o.invoke(rt, property, &[])?.text()), "");
        }
        let level = match o.invoke(rt, "EventType", &[])?.to_int()? { 1 => Level::Error, 2 => Level::Warning, _ => Level::Message };
        rt.note(level, "Message", o.invoke(rt, "Message", &[])?.text());
        rt.close_folder();
        left -= 1;
        Ok(left > 0)
    });
    rt.close_folder();
    done.map(|()| Value::Empty)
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
        "createprocess" => (|| {
            let command = text(0);
            let Value::Obj(service) = service().map(Value::Obj)? else { return Ok(Value::Null) };
            let Value::Obj(class) = service.invoke(rt, "Get", &[Value::str("Win32_Process")])? else { return Ok(Value::Null) };
            let of = |o: Value| if let Value::Obj(o) = o { Ok(o) } else { fail("WMI does not answer") };
            // With its parameters by their names: what it gives says the number of the process.
            let given = of(of(of(class.invoke(rt, "Methods_", &[])?)?.invoke(rt, "Item", &[Value::str("Create")])?)?.invoke(rt, "InParameters", &[])?)?;
            let given = of(given.invoke(rt, "SpawnInstance_", &[])?)?;
            given.assign(rt, "CommandLine", &[], Value::str(&command))?;
            let done = of(class.invoke(rt, "ExecMethod_", &[Value::str("Create"), Value::Obj(given)])?)?;
            let code = done.invoke(rt, "ReturnValue", &[])?.to_int()?;
            if code == 0 {
                rt.note(Level::Message, format!("The \"{command}\" process has been created successfully."), "");
                return done.invoke(rt, "ProcessId", &[]);
            }
            rt.note(Level::Error, format!("An error occurred while creating the \"{command}\" process. The error code is {code}."), "");
            Ok(Value::Null)
        })(),
        // Only this one, that is always there.
        "connecttocomputer" | "waitforcomputer" => (|| {
            let name = text(0);
            let own = std::env::var("COMPUTERNAME").unwrap_or_default();
            if !NAMES.iter().any(|n| n.eq_ignore_ascii_case(name.trim())) && !name.trim().eq_ignore_ascii_case(&own) {
                return fail("WMI only answers for this computer");
            }
            rt.note(Level::Message, format!("A connection to the \"{own}\" computer has been established successfully."), "");
            Ok(Value::Empty)
        })(),
        "postenvironmentvariableinfo" => post(rt, "Environment Variables", "SELECT * FROM Win32_Environment", "Name", &[("Value", "VariableValue"), ("User name", "UserName"), ("Description", "Description"), ("System variable", "SystemVariable")]),
        "postprocessorinfo" => post(rt, "Processors", "SELECT * FROM Win32_Processor", "", &[("Manufacturer", "Manufacturer"), ("Description", "Description"), ("Frequency", "MaxClockSpeed")]),
        "postdrivesinfo" => post(rt, "Logical Disks", "SELECT * FROM Win32_LogicalDisk", "Name", &[("Label", "VolumeName"), ("Size (MB)", "Size"), ("Free space (MB)", "FreeSpace")]),
        // As TestComplete, those that Windows Installer has put. Asking for them takes a while.
        "postinstalledappsinfo" => post(rt, "Installed Applications", "SELECT * FROM Win32_Product", "Name", &[("Vendor", "Vendor"), ("Version", "Version"), ("Description", "Description"), ("Location", "InstallLocation")]),
        "posteventsinfo" => events(rt),
        "restartcomputer" => fail("WMI.RestartComputer is not implemented: a test does not restart the computer"),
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
