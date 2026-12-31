//! Who called whom when a message is written: the routines, with what they were given, and the keyword tests, as TestComplete says them. The scripts of JavaScript and of Python
//! say theirs without what they were given, also as there. Those of VBScript, only the names too, and it is measured (`engine::here`); those of JScript say nothing in TestComplete either.

use crate::project::Op;
use crate::report::Called;
use crate::runtime::Runtime;
use crate::value::Value;
use openguitest_formats::languages::Language;

/// Where a message that is told with an event comes from, the last one first, and whether it says it: `Log.CallStackSettings`.
pub fn of(rt: &Runtime, event: &str) -> (Vec<Called>, bool) {
    let kind = match event {
        "OnLogPicture" => "image",
        other => other.strip_prefix("OnLog").unwrap_or(""),
    };
    let option = format!("enablestackon{}", kind.to_ascii_lowercase());
    let says = rt.options.borrow().get(&option).map_or(option == "enablestackonerror", |v| matches!(v, Value::Bool(true)));
    crate::engine::here(rt);
    let mut from = now(rt);
    // Without the line of the last one nothing can be said.
    let known = from.first().is_some_and(|c| c.line != u32::MAX);
    from.iter_mut().filter(|c| c.line == u32::MAX).for_each(|c| c.line = 0);
    if known { (from, says) } else { (vec![], false) }
}

fn now(rt: &Runtime) -> Vec<Called> {
    let calls = rt.calls.borrow();
    let key = |keys: &std::collections::HashMap<String, String>, name: &str| keys.iter().find(|k| k.1.eq_ignore_ascii_case(name)).map_or(String::new(), |k| k.0.clone());
    let language = |unit: &str| rt.project.units.get(&unit.to_lowercase()).and_then(|u| u.foreign.as_ref()).map(|f| f.language);
    let script = |unit: &str, line: u32, text: String| Called { key: key(&rt.project.unit_keys, unit), unit: unit.into(), line: line.checked_sub(1).unwrap_or(u32::MAX), text };
    let routines = |some: &[(String, u32, Vec<Value>)]| -> Vec<Called> {
        some.iter().rev().map(|(name, line, given)| {
            let (unit, routine) = name.split_once('.').unwrap_or((name, ""));
            let given = if language(unit).is_none() && !given.is_empty() { format!("({})", given.iter().map(said).collect::<Vec<_>>().join(",")) } else { String::new() };
            script(unit, *line, format!("{routine}{given}"))
        }).collect()
    };
    // Those of JavaScript and of Python are only known by their engines, that say all of them at once.
    let own = match calls.last().and_then(|c| language(c.0.split('.').next().unwrap_or(""))) {
        Some(Language::JavaScript) => crate::chakra::stack(rt),
        Some(Language::Python) => crate::python::stack(),
        _ => vec![],
    };
    let mut inside: Vec<Called> = own.into_iter().map(|(unit, line, name)| script(&unit, line, name)).collect();
    let steps = rt.log.steps.borrow();
    let before = rt.before_tests.borrow();
    let mut out: Vec<Called> = Vec::new();
    let mut end = calls.len();
    for (i, (test, at)) in steps.iter().enumerate().rev() {
        let begun = before.get(i).copied().unwrap_or(0).min(end);
        out.extend(if inside.is_empty() { routines(&calls[begun..end]) } else { std::mem::take(&mut inside) });
        end = begun;
        let line = rt.project.keywords.get(&test.to_lowercase()).map_or(0, |t| order(&t.ops, at));
        out.push(Called { key: key(&rt.project.keyword_keys, test), unit: test.clone(), line, text: format!("{test}()") });
    }
    out.extend(if inside.is_empty() { routines(&calls[..end]) } else { inside });
    out
}

/// The place of a step among all of the test, with those inside of the others, from 0.
fn order(ops: &[Op], at: &[usize]) -> u32 {
    fn all(ops: &[Op]) -> u32 {
        ops.iter().map(|o| 1 + all(&o.children)).sum()
    }
    let Some((first, rest)) = at.split_first() else { return 0 };
    let before = all(&ops[..(*first).min(ops.len())]);
    match ops.get(*first).filter(|_| !rest.is_empty()) {
        Some(o) => before + 1 + order(&o.children, rest),
        None => before,
    }
}

/// What a routine was given, as TestComplete writes it.
fn said(v: &Value) -> String {
    match v {
        Value::Str(s) => format!("'{s}'"),
        Value::List(_) => "{...}".into(),
        Value::Empty => "Unassigned".into(),
        Value::Obj(o) if o.is_absent() => "Unassigned".into(),
        // There, where it is in its memory.
        Value::Obj(o) => format!("${:08X}", std::rc::Rc::as_ptr(o).cast::<()>() as usize as u32),
        other => other.text(),
    }
}
