//! `Objects`: controls that are kept with their properties and compared with those of the program. What cannot be read is never the same.

use crate::app;
use crate::host::{arg, text};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::objects::{self as files, Fresh, Kept, Property, STORED, open, pair, parts, renew, sort, written};
use openguitest_formats::regions::Stored;
use openguitest_formats::xml::Doc;
use std::cell::OnceCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

const ARGUMENTS: &str = "Wrong number of parameters or invalid property assignment";
const TYPES: &str = "Type mismatch";

/// A control of the program, seen as one that is kept: how it is called, what it says of itself and what it has inside.
pub trait Live: Sized {
    fn read(&self, name: &str) -> Res<Value>;
    fn inside(&self) -> Res<Vec<(String, Self)>>;
    /// The one that a name leads to, when it is not among those with their names: `Window("Edit", "", 1)`.
    fn called(&self, name: &str) -> Res<Option<Self>>;
}

/// A control of a program, with what is asked only once while it is read.
pub struct Control<'a> {
    rt: &'a Runtime,
    pub object: Rc<dyn Object>,
    /// Whether it is of WinForms or of WPF.
    pub net: bool,
    /// The same control as its program of .NET has it, or why it is not known.
    own: OnceCell<Result<Option<Rc<dyn Object>>, String>>,
}

impl<'a> Control<'a> {
    pub fn new(rt: &'a Runtime, object: Rc<dyn Object>) -> Control<'a> {
        Control { rt, net: app::is_net(rt, &object), object, own: OnceCell::new() }
    }

    /// A property as its program of .NET has it. What the accessibility calls in the same way may be something else: there `Text` is the name of the control. Nothing
    /// when it is not of .NET, or when it does not have it.
    pub fn own(&self, name: &str) -> Res<Option<Value>> {
        if !self.net {
            return Ok(None);
        }
        if self.own.get().is_none() {
            let found = match app::own_in_net(self.rt, &self.object) {
                Err(Flow::Error(why)) => Err(why),
                other => Ok(other?),
            };
            let _ = self.own.set(found);
        }
        match self.own.get().unwrap() {
            // Without it, those are not known; the rest is told by the accessibility too.
            Err(why) if ["text", "value", "caption", "left", "top"].contains(&name.to_ascii_lowercase().as_str()) => fail(why.as_str()),
            Err(_) | Ok(None) => Ok(None),
            Ok(Some(own)) => match own.invoke(self.rt, name, &[]) {
                Err(Flow::Error(m)) if m.starts_with("Undeclared identifier") => Ok(None),
                done => done.map(Some),
            },
        }
    }
}

impl Live for Control<'_> {
    /// A property as it is compared: what .NET gives as an object that has a value is that value.
    fn read(&self, name: &str) -> Res<Value> {
        let (rt, o) = (self.rt, &self.object);
        if app::does_something(name) {
            return fail(format!("'{name}' is an action, and not a property"));
        }
        let low = name.to_ascii_lowercase();
        let now = match low.as_str() {
            "name" => Value::str(called(rt, o)?),
            "fullname" => Value::str(app::written_path(rt, o)?),
            // Here one that is not in the map says how it is told from others in the run.
            "mappedname" if !app::is_mapped(&**o) => Value::str(""),
            // Those that `inside` gives.
            "childcount" if self.net => Value::Int(self.inside()?.len() as i64),
            _ if self.net && !OF_TESTCOMPLETE.contains(&low.as_str()) && !is_added(name) => match self.own(name)? {
                Some(v) => v,
                None => o.invoke(rt, name, &[])?,
            },
            _ => o.invoke(rt, name, &[])?,
        };
        Ok(match now {
            Value::Obj(v) if !app::of_program(&*v) && !v.is_absent() => match v.invoke(rt, "OleValue", &[]) {
                Ok(inside) => inside,
                Err(Flow::Error(_)) => Value::Obj(v),
                Err(e) => return Err(e),
            },
            v => v,
        })
    }
    /// From the second one with the same name, with its number.
    fn inside(&self) -> Res<Vec<(String, Self)>> {
        let mut out: Vec<(String, Self)> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for i in app::children_of(self.rt, &self.object)? {
            let name = called(self.rt, &i)?;
            // The cells, the items and the arrows of a control of .NET, that the accessibility has, are not controls for TestComplete.
            if self.net && name.starts_with("UIAObject(") {
                continue;
            }
            // Those of WinForms already say it.
            let before = seen.iter().filter(|s| **s == name).count();
            seen.push(name.clone());
            out.push((if before == 0 { name } else { name.strip_suffix(')').map_or(name.clone(), |n| format!("{n}, {})", before + 1)) }, Control::new(self.rt, i)));
        }
        Ok(out)
    }
    fn called(&self, name: &str) -> Res<Option<Self>> {
        let Some((method, args)) = parts(name) else { return Ok(None) };
        if !method.eq_ignore_ascii_case("Window") {
            return Ok(None);
        }
        let args: Vec<Value> = args.into_iter().map(|a| a.parse().map(Value::Int).unwrap_or_else(|_| Value::str(a))).collect();
        match self.object.invoke(self.rt, method, &args)? {
            Value::Obj(o) if !o.is_absent() => Ok(Some(Control::new(self.rt, o))),
            _ => Ok(None),
        }
    }
}

/// What TestComplete itself says of a control of .NET, whatever its program calls so.
const OF_TESTCOMPLETE: [&str; 11] = ["enabled", "exists", "handle", "id", "index", "screenleft", "screentop", "visible", "visibleonscreen", "wndcaption", "wndclass"];

/// `wText`, `wState`: those that it adds.
fn is_added(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next() == Some('w') && letters.next().is_some_and(char::is_uppercase)
}

/// How TestComplete calls a control from the one that contains it.
pub fn called(rt: &Runtime, o: &Rc<dyn Object>) -> Res<String> {
    app::written_name(rt, o)
}

/// Something that is not as it was.
#[derive(Debug, PartialEq)]
pub struct Difference {
    /// The control, from the outer one: nothing when it is that one.
    pub object: String,
    /// The property. Without it, the control is not there.
    pub property: Option<String>,
    pub stored: String,
    /// What it has now, or why it is not known.
    pub now: Result<String, String>,
}

impl Difference {
    fn said(&self, whole: &str) -> String {
        let at = if self.object.is_empty() { whole } else { &self.object };
        match (&self.property, &self.now) {
            (None, Err(why)) => format!("{at}: {why}"),
            (None, Ok(_)) => format!("{at} does not exist"),
            (Some(p), Ok(now)) => format!("{at}.{p} is \"{now}\" and should be \"{}\"", self.stored),
            (Some(p), Err(why)) => format!("{at}.{p} cannot be read, and should be \"{}\": {why}", self.stored),
        }
    }
}

/// Whether a value is the one that was stored, by the type that it had.
fn same(p: &Property, now: &Value) -> bool {
    match (p.sort.as_str(), now) {
        (sort::OBJECT, _) | (_, Value::Obj(_)) => false,
        (sort::INTEGER | sort::DECIMAL, Value::Int(_) | Value::Float(_)) => match (files::decimal(&p.value), now.number()) {
            // What is written has fifteen digits. A measure that is not set, in WPF, is not a number, and it is the same as another one that is not.
            (Some(a), Some(b)) => a == b || a.is_nan() && b.is_nan() || a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-14 * a.abs().max(b.abs()),
            _ => false,
        },
        _ => p.value == now.text(),
    }
}

/// The controls of the program that stand for those that are kept, in the same order: each one is used once.
fn paired<L: Live>(kept: &[Kept], live: &L) -> Res<Vec<Option<L>>> {
    if kept.is_empty() {
        return Ok(vec![]);
    }
    let (names, live_ones): (Vec<String>, Vec<L>) = live.inside()?.into_iter().unzip();
    let mut left: Vec<Option<L>> = live_ones.into_iter().map(Some).collect();
    pair(kept, &names).into_iter().zip(kept).map(|(at, k)| match at.and_then(|i| left[i].take()) {
        Some(l) => Ok(Some(l)),
        None => live.called(&k.name),
    }).collect()
}

/// Whether something of a control is compared: itself, that has to be there, or one inside.
fn is_wanted(k: &Kept) -> bool {
    k.selected || k.children.iter().any(is_wanted)
}

/// What is not the same, of what is compared. An error is that of the run, and not of reading something.
pub fn differences<L: Live>(kept: &Kept, live: &L) -> Res<Vec<Difference>> {
    fn look<L: Live>(k: &Kept, live: &L, at: &str, out: &mut Vec<Difference>) -> Res<()> {
        for p in k.properties.iter().filter(|p| k.selected && p.selected) {
            let now = match live.read(&p.name) {
                Ok(_) if p.sort == sort::OBJECT => Err("it was an object, and objects are not compared".into()),
                Ok(v) if same(p, &v) => continue,
                Ok(v) => Ok(v.text()),
                Err(Flow::Error(why)) => Err(why),
                Err(e) => return Err(e),
            };
            out.push(Difference { object: at.into(), property: Some(p.name.clone()), stored: p.value.clone(), now });
        }
        // One in which nothing is compared does not have to be there.
        if !k.children.iter().any(is_wanted) {
            return Ok(());
        }
        let found = match paired(&k.children, live) {
            Ok(f) => f,
            Err(Flow::Error(why)) => {
                out.push(Difference { object: at.into(), property: None, stored: String::new(), now: Err(format!("what it has inside cannot be read: {why}")) });
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        for (c, live) in k.children.iter().zip(found).filter(|x| is_wanted(x.0)) {
            let at = if at.is_empty() { c.name.clone() } else { format!("{at}.{}", c.name) };
            match live {
                Some(l) => look(c, &l, &at, out)?,
                None => out.push(Difference { object: at, property: None, stored: String::new(), now: Ok(String::new()) }),
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    look(kept, live, "", &mut out)?;
    Ok(out)
}

/// The values that everything that is kept has now, to keep them instead. Something that is compared and cannot be read is an error.
pub fn values_now<L: Live>(kept: &Kept, live: &L) -> Res<Vec<Fresh>> {
    fn look<L: Live>(k: &Kept, live: &L, at: &[usize], out: &mut Vec<Fresh>) -> Res<()> {
        for (i, p) in k.properties.iter().enumerate().filter(|(_, p)| p.sort != sort::OBJECT) {
            match live.read(&p.name) {
                Ok(Value::Obj(_)) if k.selected && p.selected => return fail(format!("{}.{} is an object now", k.name, p.name)),
                Ok(Value::Obj(_)) => {}
                Ok(v) => out.push(Fresh::new((at.to_vec(), Some(i)), p, v.text(), crate::snapshot::valued(&v).0)),
                Err(Flow::Error(why)) if k.selected && p.selected => return fail(format!("{}.{} cannot be read: {why}", k.name, p.name)),
                Err(Flow::Error(_)) => {}
                Err(e) => return Err(e),
            }
        }
        for (i, (c, live)) in k.children.iter().zip(paired(&k.children, live)?).enumerate() {
            match live {
                Some(l) => look(c, &l, &[at, &[i]].concat(), out)?,
                None if c.selected || c.compared() > 0 => return fail(format!("{} does not exist", c.name)),
                None => {}
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    look(kept, live, &[], &mut out)?;
    Ok(out)
}

/// Whether a control is there now, without waiting for it.
fn there(rt: &Runtime, o: &Rc<dyn Object>) -> Res<bool> {
    if o.is_absent() {
        return Ok(false);
    }
    let wait = rt.config.auto_wait.replace(std::time::Duration::ZERO);
    let found = o.invoke(rt, "Exists", &[]);
    rt.config.auto_wait.set(wait);
    Ok(matches!(found?, Value::Bool(true)))
}

/// `Objects.Name`, as it was when it was asked for: what is stored later with that name does not change it, as in TestComplete.
struct Item {
    name: String,
    kept: Rc<Kept>,
}

/// One of those that are inside, with what leads to it.
struct Inner(Rc<Kept>, Vec<usize>);

struct Said(Property);

/// One of the project, by its name.
pub fn one(rt: &Runtime, name: &str) -> Res<Value> {
    let Some((name, file)) = rt.kept_object(name) else { return fail(format!("There is no item named \"{name}\".")) };
    let kept = open(&file).map_err(Flow::Error)?;
    Ok(Value::obj(Item { name, kept: Rc::new(kept) }))
}

/// What the kept ones have, the outer one and those inside.
fn member(all: &Rc<Kept>, at: &[usize], what: &str, name: &str, a: &[Value]) -> Res<Value> {
    let Some(k) = all.at(at) else { return fail("it is no longer there") };
    let inner = |i: usize| Value::obj(Inner(all.clone(), [at, &[i]].concat()));
    let index = |n: usize| -> Res<usize> {
        let i = arg(a, 0).to_int()?;
        usize::try_from(i).ok().filter(|i| *i < n).ok_or_else(|| Flow::Error(format!("List index out of bounds ({i})")))
    };
    let named = |n: &str| n.eq_ignore_ascii_case(&text(a, 0));
    Ok(match name.to_ascii_lowercase().as_str() {
        "name" => Value::str(&k.name),
        "childcount" => Value::Int(k.children.len() as i64),
        "children" => inner(index(k.children.len())?),
        "childbyname" => match k.children.iter().position(|c| named(&c.name)) {
            Some(i) => inner(i),
            None => return fail(format!("There is no child object named \"{}\".", text(a, 0))),
        },
        "propertycount" => Value::Int(k.properties.len() as i64),
        "properties" => Value::obj(Said(k.properties[index(k.properties.len())?].clone())),
        "propertybyname" => match k.properties.iter().find(|p| named(&p.name)) {
            Some(p) => Value::obj(Said(p.clone())),
            None => return fail(format!("There is no property named \"{}\".", text(a, 0))),
        },
        _ => return fail(format!("{what} has no '{name}'")),
    })
}

impl Object for Item {
    fn describe(&self) -> String {
        format!("Objects.{}", self.name)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        if name.eq_ignore_ascii_case("check") { check(rt, &self.name, &self.kept, a) } else { member(&self.kept, &[], "a stored object", name, a) }
    }
}

impl Object for Inner {
    fn describe(&self) -> String {
        self.0.at(&self.1).map(|k| k.name.clone()).unwrap_or_default()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        member(&self.0, &self.1, "a control of a stored object", name, a)
    }
}

impl Object for Said {
    fn describe(&self) -> String {
        self.0.name.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let v = &self.0.value;
        Ok(match (name.to_ascii_lowercase().as_str(), self.0.sort.as_str()) {
            ("name", _) => Value::str(&self.0.name),
            ("value", sort::BOOLEAN) if v == "True" || v == "False" => Value::Bool(v == "True"),
            ("value", sort::INTEGER) if let Ok(n) = v.parse() => Value::Int(n),
            ("value", sort::INTEGER | sort::DECIMAL) if let Some(n) = files::decimal(v) => Value::Float(n),
            ("value", _) => Value::str(v),
            _ => return fail(format!("a property of a stored object has no '{name}'")),
        })
    }
}

/// Which one of these objects something is, to list what it has. Nothing when it is none of them.
pub fn listed(o: &dyn Object) -> Option<&'static str> {
    let a = o.as_any();
    if a.is::<Item>() { Some("StoredObject") } else if a.is::<Inner>() { Some("KeptObject") } else if a.is::<Said>() { Some("KeptProperty") } else { None }
}

/// The control given as a parameter, once it is there, and whether it is.
fn given(rt: &Runtime, v: &Value) -> Res<(Rc<dyn Object>, bool)> {
    let Value::Obj(o) = v else { return fail(TYPES) };
    let found = match app::arrived(rt, o) {
        Ok(o) => o,
        Err(Flow::Error(_)) => return Ok((o.clone(), false)),
        Err(e) => return Err(e),
    };
    if !found.is_absent() && !app::of_program(&*found) {
        return fail(TYPES);
    }
    let is = there(rt, &found)?;
    Ok((found, is))
}

/// `Objects.Name.Check(object)`: again until it is the same, or until the longest wait is over.
fn check(rt: &Runtime, name: &str, kept: &Kept, a: &[Value]) -> Res<Value> {
    let [v] = a else { return fail(ARGUMENTS) };
    if !matches!(v, Value::Obj(_)) {
        return fail(TYPES);
    }
    if kept.compared() == 0 && !kept.children.iter().any(is_wanted) {
        rt.log.as_testcomplete(|| Some(crate::said::stored("object", name, false)));
        return no(rt, format!("object {name}: nothing of it is chosen to be compared"), String::new());
    }
    let begun = Instant::now();
    crate::status::action(|| format!("Objects.{name} · comparing it"));
    let (whom, mut is) = given(rt, v)?;
    let limit = rt.config.patient(rt.config.auto_wait.get());
    let found = loop {
        rt.over()?;
        // Again from the beginning: it may be another one with the same name.
        let found = if is { Some(differences(kept, &Control::new(rt, whom.clone()))?) } else { None };
        if found.as_ref().is_some_and(Vec::is_empty) || begun.elapsed() >= limit || rt.log.late() {
            // It may have gone while it was being read: then it is not that its properties are others.
            break if there(rt, &whom)? { found } else { None };
        }
        std::thread::sleep(Duration::from_millis(100));
        is = there(rt, &whom)?;
    };
    let right = found.as_ref().is_some_and(Vec::is_empty);
    rt.log.as_testcomplete(|| Some(crate::said::stored("object", name, right)));
    match found {
        Some(d) if d.is_empty() => rt.note(Level::Checkpoint, format!("object {name}: right"), ""),
        Some(d) => {
            let all: Vec<String> = d.iter().map(|d| d.said(&kept.name)).collect();
            let more = if all.len() > 5 { format!("; and {} more", all.len() - 5) } else { String::new() };
            rt.note(Level::Error, format!("object {name}: it is not the same: {}{more}", all.iter().take(5).cloned().collect::<Vec<_>>().join("; ")), all.join("\n"));
        }
        None => rt.note(Level::Error, format!("object {name}: {} does not exist, and it cannot be compared", whom.describe()), ""),
    }
    Ok(Value::Bool(right))
}

/// `Objects` in the scripts.
pub fn called_by_script(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
    let low = name.to_ascii_lowercase();
    match low.as_str() {
        "compare" => return compare(rt, a),
        "save" => return save(rt, a),
        "update" => return update(rt, a),
        "storedobject" => return one(rt, &text(a, 0)),
        // Its parameters are not known.
        "load" => return fail("Objects.Load is not implemented"),
        _ => {}
    }
    crate::stores::files(rt, Stored::Object, &low, a).unwrap_or_else(|| one(rt, name))
}

/// Something that could not be done, and that the test goes on after.
fn no(rt: &Runtime, why: impl Into<String>, detail: String) -> Res<Value> {
    rt.note(Level::Error, why, detail);
    Ok(Value::Bool(false))
}

/// The object and the name of an item, that go in that order.
fn both(rt: &Runtime, a: &[Value]) -> Res<(Rc<dyn Object>, bool, String)> {
    if !matches!(arg(a, 0), Value::Obj(_)) || !arg(a, 1).is_text() {
        return fail(TYPES);
    }
    let (o, is) = given(rt, &arg(a, 0))?;
    Ok((o, is, text(a, 1)))
}

fn known(rt: &Runtime, name: &str) -> Res<Option<(PathBuf, Kept)>> {
    let Some((_, file)) = rt.kept_object(name) else { return Ok(None) };
    let kept = open(&file).map_err(Flow::Error)?;
    Ok(Some((file, kept)))
}

/// `Objects.Compare(object, name)`: whether it is the same now. That it is not is only a warning.
fn compare(rt: &Runtime, a: &[Value]) -> Res<Value> {
    let (o, is, name) = both(rt, a)?;
    let Some((_, kept)) = known(rt, &name)? else { return no(rt, format!("There is no item named \"{name}\"."), String::new()) };
    if !is {
        return no(rt, format!("object {name}: {} does not exist, and it cannot be compared", o.describe()), String::new());
    }
    if kept.compared() == 0 && !kept.children.iter().any(is_wanted) {
        return no(rt, format!("object {name}: nothing of it is chosen to be compared"), String::new());
    }
    let found = differences(&kept, &Control::new(rt, o))?;
    if !found.is_empty() {
        rt.note(Level::Warning, "Objects.Compare error", found.iter().map(|d| d.said(&kept.name)).collect::<Vec<_>>().join("\n"));
    }
    Ok(Value::Bool(found.is_empty()))
}

/// `Objects.Save(object, name, those that are wanted, those that are not, with what is inside, folder)`.
fn save(rt: &Runtime, a: &[Value]) -> Res<Value> {
    let (o, is, name) = both(rt, a)?;
    let names = |i: usize| text(a, i).split([';', ',', '\n', '|']).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect::<Vec<_>>();
    let (wanted, not) = (names(2), names(3));
    if !wanted.is_empty() && !not.is_empty() {
        return no(rt, "Either the \"PropNames\" or the \"ExceptedPropNames\" parameter must be empty.", String::new());
    }
    let name = openguitest_formats::lists::valid_name("object", &name).map_err(Flow::Error)?.to_string();
    openguitest_formats::objects::check_name(&name).map_err(Flow::Error)?;
    if !is {
        return no(rt, format!("object {name}: {} does not exist, and it cannot be stored", o.describe()), String::new());
    }
    let whole = a.get(4).filter(|v| !v.is_empty()).map_or(Ok(false), Value::truthy)?;
    let has = |all: &[String], n: &str| all.iter().any(|w| w.eq_ignore_ascii_case(n));
    let chosen = |n: &str| if wanted.is_empty() { !has(&not, n) } else { has(&wanted, n) };
    let kept = match crate::snapshot::stored(rt, &Control::new(rt, o.clone()), called(rt, &o)?, whole, &chosen, &wanted) {
        Err(Flow::Error(why)) => return no(rt, format!("object {name}: it could not be stored"), why),
        other => other?,
    };
    // One of them may be only of what is inside.
    fn any_has(k: &Kept, name: &str) -> bool {
        k.properties.iter().any(|p| p.name.eq_ignore_ascii_case(name)) || k.children.iter().any(|c| any_has(c, name))
    }
    let missing: Vec<&String> = wanted.iter().filter(|w| !any_has(&kept, w)).collect();
    if !missing.is_empty() {
        return no(rt, format!("object {name}: it could not be stored, because these properties cannot be read: {}", missing.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(", ")), String::new());
    }
    crate::stores::keep_object(rt, &name, &text(a, 5), &written(&kept, STORED))?;
    Ok(Value::Bool(true))
}

/// `Objects.Update(object, name)`: the same properties, with what they have now.
fn update(rt: &Runtime, a: &[Value]) -> Res<Value> {
    let (o, is, name) = both(rt, a)?;
    let Some((file, kept)) = known(rt, &name)? else { return no(rt, format!("There is no item named \"{name}\"."), String::new()) };
    if !is {
        return no(rt, format!("object {name}: {} does not exist, and it cannot be updated", o.describe()), String::new());
    }
    let new = match values_now(&kept, &Control::new(rt, o)) {
        Err(Flow::Error(why)) => return no(rt, format!("object {name}: it could not be updated, and stays as it was"), why),
        other => other?,
    };
    let mut doc = Doc::open(&file).map_err(Flow::Error)?;
    if let Err(why) = renew(&doc, &new).and_then(|e| doc.apply(e)) {
        return no(rt, format!("object {name}: it could not be updated, and stays as it was"), why);
    }
    crate::stores::renew_object(&file, rt, &name, doc.text())?;
    Ok(Value::Bool(true))
}
