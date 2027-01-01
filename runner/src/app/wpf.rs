//! What a window of WPF has, as its program sees it: the accessibility does not show its panels, and TestComplete does. Each thing is asked from inside (`nodes`, in
//! `agent/net/Door.cs`), with what contains it, its place among those of its type and its text.

use super::seen::{Control, element};
use super::*;
use crate::uia::last_part;

/// One thing of a window.
#[derive(Clone)]
pub(super) struct Node {
    id: i32,
    /// What contains it: 0 for what the window shows.
    parent: i32,
    /// What the accessibility calls it by, 0 when it does not have it.
    peers: [i32; 2],
    kind: String,
    place: i64,
    name: String,
    text: String,
    window: isize,
}

/// All of them, of all the windows of the program, each one before what it has.
pub(super) fn nodes(rt: &Runtime) -> Res<Vec<Node>> {
    let pid = rt.agent.borrow().as_ref().map_or(0, |a| a.pid);
    let windows: Vec<Val> = windows_of_process(pid).into_iter().filter(|h| window_class(*h).starts_with("HwndWrapper[")).map(|h| Val::Int(h.0 as i64)).collect();
    if windows.is_empty() {
        return Ok(vec![]);
    }
    let link = rt.agent.borrow_mut().as_mut().ok_or(Trouble::Gone).and_then(Agent::inside_net).map_err(trouble)?;
    let said = link.borrow_mut().ask(vec![s("nodes"), Val::List(windows)]).map_err(trouble)?;
    let number = |v: &Val| v.int() as i32;
    Ok(said.list().chunks_exact(9).map(|p| Node {
        id: number(&p[0]), parent: number(&p[1]), peers: [number(&p[2]), number(&p[3])], kind: p[4].str().into(), place: p[5].int(), name: p[6].str().into(), text: p[7].str().into(), window: p[8].int() as isize,
    }).collect())
}

impl Node {
    /// `WPFObject("save")`, or its class, its text and its place, also when it is the only one.
    pub(super) fn written(&self) -> String {
        if self.name.is_empty() { format!("WPFObject(\"{}\", \"{}\", {})", last_part(&self.kind), self.text, self.place) } else { format!("WPFObject(\"{}\")", self.name) }
    }

    fn is(&self, a: &[Value]) -> Res<bool> {
        let text = |i: usize| a.get(i).map(Value::text).unwrap_or_default();
        Ok(if a.len() < 2 { !self.name.is_empty() && matches_pattern(&text(0), &self.name) } else {
            matches_pattern(&text(0), last_part(&self.kind)) && matches_pattern(&text(1), &self.text) && a.get(2).map_or(Ok(true), |n| n.to_int().map(|n| n == self.place))?
        })
    }
}

/// How the window itself is called, `HwndSource: MainForm`: by the name of what it shows or, without one, by its title.
fn source(root: &Node) -> String {
    format!("HwndSource: {}", if root.name.is_empty() { &root.text } else { &root.name })
}

/// The one of a control that the accessibility has.
fn node_of<'a>(rt: &Runtime, all: &'a [Node], n: u32) -> Option<&'a Node> {
    let e = element(rt, n).ok()?;
    if let Some(h) = crate::uia::window_of(&e) {
        return all.iter().find(|x| x.parent == 0 && x.window == h.0 as isize);
    }
    let own = rt.seen.borrow().as_ref()?.identity(&e).last().copied()?;
    all.iter().find(|x| x.peers.contains(&own))
}

/// How TestComplete calls each one that the accessibility has, with what it calls it by.
pub(super) fn called(rt: &Runtime) -> Res<Vec<(Vec<i32>, String)>> {
    Ok(nodes(rt)?.iter().map(|x| (x.peers.iter().copied().filter(|p| *p != 0).collect(), x.written())).collect())
}

/// How many levels one is below another, or nothing when it is not inside of it.
fn below(all: &[Node], node: &Node, above: i32) -> Option<usize> {
    let (mut at, mut deep) = (node, 1);
    while at.parent != above {
        at = all.iter().find(|x| x.id == at.parent)?;
        deep += 1;
    }
    Some(deep)
}

/// The object of one: a control, when the accessibility has it.
fn object(rt: &Runtime, node: &Node) -> Res<Value> {
    if let Some(n) = seen::of_peer(rt, node.window, node.parent == 0, &node.peers)? {
        return Ok(Value::obj(Control(n)));
    }
    // The accessibility only has those that it has been asked for.
    let node = nodes(rt)?.into_iter().find(|x| x.id == node.id).unwrap_or_else(|| node.clone());
    Ok(match seen::of_peer(rt, node.window, node.parent == 0, &node.peers)? {
        Some(n) => Value::obj(Control(n)),
        None => Value::obj(Inner { id: node.id, window: node.window, label: node.written() }),
    })
}

/// Where something is looked for.
pub(super) enum From {
    Process,
    Control(u32),
    Inner(i32),
}

/// `WPFObject('StackPanel', '', 1)`, `WPFObject('left')`, `WPFObject('HwndSource: MainForm')`: what is nearer goes first, and of those, the first one.
pub(super) fn child(rt: &Runtime, from: From, a: &[Value]) -> Res<Option<Value>> {
    let all = nodes(rt)?;
    let wanted = a.first().map(Value::text).unwrap_or_default();
    if let (From::Process, 1) = (&from, a.len()) && let Some(root) = all.iter().find(|x| x.parent == 0 && matches_pattern(&wanted, &source(x))) {
        return object(rt, root).map(Some);
    }
    let above = match from {
        From::Process => 0,
        From::Control(n) => match node_of(rt, &all, n) { Some(x) => x.id, None => return Ok(None) },
        From::Inner(id) => id,
    };
    let mut best: Option<(usize, &Node)> = None;
    for x in &all {
        // Here the window and what it shows are the same one.
        let itself = x.id == above && x.parent == 0;
        if x.is(a)? && let Some(deep) = if itself { Some(0) } else { below(&all, x, above) } && best.is_none_or(|b| deep < b.0) {
            best = Some((deep, x));
        }
    }
    best.map(|b| object(rt, b.1)).transpose()
}

/// What is directly inside with that name, `Form.save`. Capitals do not matter.
pub(super) fn named(rt: &Runtime, from: From, name: &str) -> Res<Option<Value>> {
    let all = nodes(rt)?;
    let above = match from {
        From::Process => return Ok(None),
        From::Control(n) => match node_of(rt, &all, n) {
            // The window of WPF and what it shows are the same one.
            Some(x) if x.parent == 0 && x.name.eq_ignore_ascii_case(name) => return Ok(Some(Value::obj(Control(n)))),
            Some(x) => x.id,
            None => return Ok(None),
        },
        From::Inner(id) => id,
    };
    all.iter().find(|x| x.parent == above && x.name.eq_ignore_ascii_case(name)).map(|x| object(rt, x)).transpose()
}

/// How TestComplete reaches a control from the process, each part as it writes it. Nothing for what comes from a template, that is not an object there.
pub(super) fn path(rt: &Runtime, n: u32) -> Option<Vec<String>> {
    let all = nodes(rt).ok()?;
    let node = node_of(rt, &all, n)?;
    // The window is the one that is a window; what it shows has the same place here.
    if node.parent == 0 { Some(vec![format!("WPFObject(\"{}\")", source(node))]) } else { Some(path_to(&all, node)) }
}

fn path_to(all: &[Node], node: &Node) -> Vec<String> {
    let mut out = vec![node.written()];
    let mut at = node;
    while let Some(up) = all.iter().find(|x| x.id == at.parent) {
        out.insert(0, up.written());
        at = up;
    }
    out.insert(0, format!("WPFObject(\"{}\")", source(at)));
    out
}

/// A panel, or anything else that the accessibility does not show. It is not clicked nor typed in: it has what its program gives it and what it contains.
pub(super) struct Inner {
    id: i32,
    window: isize,
    label: String,
}

impl Inner {
    pub(super) fn from(&self) -> From {
        From::Inner(self.id)
    }

    fn children(&self, rt: &Runtime) -> Res<Vec<Rc<dyn Object>>> {
        let all = nodes(rt)?;
        all.iter().filter(|x| x.parent == self.id).map(|x| object(rt, x)).filter_map(|o| match o { Ok(Value::Obj(o)) => Some(Ok(o)), Ok(_) => None, Err(e) => Some(Err(e)) }).collect()
    }
}

impl Object for Inner {
    fn describe(&self) -> String {
        self.label.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        finish(rt);
        let low = name.to_ascii_lowercase();
        let all = nodes(rt)?;
        let Some(node) = all.iter().find(|x| x.id == self.id) else {
            return if low == "exists" { Ok(Value::Bool(false)) } else { lost(rt, &self.label, format!("{} does not exist", self.label)) };
        };
        Ok(match low.as_str() {
            "exists" => Value::Bool(true),
            "name" => Value::str(node.written()),
            "fullname" => Value::str(format!("Sys.{}.{}", in_its_quotes(&written_process(&process_of_window(rt), rt.agent.borrow().as_ref().map_or(0, |a| a.pid))), path_to(&all, node).join("."))),
            "clrclassname" => Value::str(last_part(&node.kind)),
            "clrfullclassname" => Value::str(&node.kind),
            "wpfcontrolname" => Value::str(&node.name),
            "wpfcontroltext" => Value::str(&node.text),
            "wpfcontrolordinalno" | "wpfcontrolindex" => Value::Int(node.place),
            "waitproperty" => {
                let [property, wanted, ..] = a else { return fail("WaitProperty needs a property and a value") };
                let limit = Instant::now() + a.get(2).map(Value::to_int).transpose()?.filter(|t| *t >= 0).map_or(rt.config.patient(rt.config.auto_wait.get()), |t| Duration::from_millis(t as u64));
                loop {
                    if self.invoke(rt, &property.text(), &[]).is_ok_and(|v| v.same(wanted)) {
                        return Ok(Value::Bool(true));
                    }
                    if Instant::now() >= limit {
                        return Ok(Value::Bool(false));
                    }
                    rt.over()?;
                    pause();
                }
            }
            "wpfobject" => child(rt, self.from(), a)?.unwrap_or_else(|| not_yet(Asked::Inner(self.id, self.window), &low, a)),
            low if AWAITED.contains(&low) => awaited(rt, self, low, a)?,
            "childcount" => Value::Int(self.children(rt)?.len() as i64),
            "child" => {
                let i = a.first().map_or(Ok(0), Value::to_int)?;
                usize::try_from(i).ok().and_then(|i| self.children(rt).map(|mut all| (i < all.len()).then(|| all.swap_remove(i))).transpose()).transpose()?.map_or_else(|| missing(format!("{}.Child({i})", self.label)), Value::Obj)
            }
            "find" | "findchild" => looking::looked(rt, "findchildex", a, || None, || self.children(rt)).unwrap_or(Ok(Value::Empty))?,
            "findall" | "findallchildren" | "findex" | "findchildex" => looking::looked(rt, &low, a, || None, || self.children(rt)).unwrap_or(Ok(Value::Empty))?,
            _ => {
                let link = rt.agent.borrow_mut().as_mut().ok_or(Trouble::Gone).and_then(Agent::inside_net).map_err(trouble)?;
                let none = || format!("{} has no '{name}'", self.label);
                let Some(own) = crate::net::control(&link, self.window, &[self.id], "WPF node")? else { return fail(none()) };
                return own.invoke(rt, name, a).map_err(|e| match e {
                    Flow::Error(m) if m.starts_with("Undeclared identifier") => Flow::Error(none()),
                    e => e,
                });
            }
        })
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        let link = rt.agent.borrow_mut().as_mut().ok_or(Trouble::Gone).and_then(Agent::inside_net).map_err(trouble)?;
        let own = crate::net::control(&link, self.window, &[self.id], "WPF node")?.ok_or_else(|| Flow::Error(format!("{} does not exist", self.label)))?;
        own.assign(rt, name, a, value)
    }
}

/// The name of the program that is being used.
fn process_of_window(rt: &Runtime) -> String {
    let pid = rt.agent.borrow().as_ref().map_or(0, |a| a.pid);
    process::all().into_iter().find(|p| p.0 == pid).map(|p| process::name_of(&p.1).to_string()).unwrap_or_default()
}

/// One of them, asked for something again.
pub(super) fn again(rt: &Runtime, id: i32, window: isize, name: &str, a: &[Value]) -> Res<Value> {
    Inner { id, window, label: String::new() }.invoke(rt, name, a)
}
