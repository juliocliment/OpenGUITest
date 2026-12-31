//! The applications that a suite tests: their controls, how the map calls them, and how they are seen. The runner looks inside, as for the inspector of Studio.

use super::suites::{chosen, projects};
use super::tools::{Answer, Content, Desk, Given, PROJECT, SKIP, Tool, page, text};
use super::{Done, Level as May};
use crate::inspect::{self, Control, Inspector, Member, MemberKind};
use crate::mapping;
use crate::processes;
use crate::runner;
use crate::session::Session;
use crate::suite::ExtraKind;
use crate::table::Shown;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const APP: (&str, &str, &str) = ("app", "string", "The program, by the name of its process or, when it is open several times, by the number of one. Without it, the one that the project tests");

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "apps", title: n!("Look at the programs"), needs: May::Read, required: 0, takes: &[], call: apps,
        about: "The programs of the suite, and which ones are open now.",
    },
    Tool {
        name: "app_controls", title: n!("Look at the controls"), needs: May::Read, required: 0, call: tree,
        takes: &[
            APP, ("find", "string", "Only those that have this text in their name, class, text or alias"), ("inside", "integer", "Only what is inside of this control, by its number"),
            ("hidden", "boolean", "Also those that are not seen. Only with inside: there may be thousands"), PROJECT, SKIP,
        ],
        about: "The controls of an open program: the number of each one, its class, its name, its text and, when the map has it, its alias, that is how a test names it.",
    },
    Tool {
        name: "app_control", title: n!("Look at a control"), needs: May::Read, required: 1, call: control,
        takes: &[
            ("control", "any", "Its number in app_controls, or its alias"), APP, ("property", "string", "Only the value of this one, as Text or Items.Count; or of some, separated by commas"), ("methods", "boolean", "Also what can be called"), ("find", "string", "Only the members with this text in their name"),
            ("rows", "boolean", "Of a grid or a list: what it has"), PROJECT, SKIP,
        ],
        about: "The properties of a control and their values, to know what to check or to use in a test. It only reads.",
    },
    Tool {
        name: "app_picture", title: n!("Look at the application"), needs: May::Read, required: 0, call: picture,
        takes: &[("control", "any", "Its number in app_controls, or its alias. Without it, the window in front"), APP, PROJECT], about: "How a program, or one of its controls, is seen now.",
    },
    Tool {
        name: "open_app", title: n!("Open a program"), needs: May::Run, required: 1, call: open,
        takes: &[("name", "string", "Of TestedApps"), PROJECT], about: "Opens a program of TestedApps, as a test would do.",
    },
    Tool {
        name: "app_do", title: n!("Use the application"), needs: May::Run, required: 1, call: act,
        takes: &[
            ("actions", "string[]", "One after another, as in the code of a test: Aliases.App.Form.name.SetText('Ann'), Aliases.App.Form.kind.ClickItem('One'), Aliases.App.Form.ok.ClickButton, Aliases.App.Form.box.wState := cbChecked, or Aliases.App.Form.total.Text to read it"),
            ("picture", "boolean", "Also how the application is seen afterwards"), APP, PROJECT,
        ],
        about: "Does something with the controls of an open program, without a test: to know how it behaves before writing one. It stops at the first that goes wrong.",
    },
    Tool {
        name: "map_control", title: n!("Add to the name mapping"), needs: May::Edit, required: 1, call: map,
        takes: &[("control", "integer", "Its number in app_controls"), APP, PROJECT], about: "Puts a control of an open program in the name mapping of a project, and says its alias, to use it in the steps.",
    },
    Tool {
        name: "read_map", title: n!("Read the name mapping"), needs: May::Read, required: 0, call: read_map,
        takes: &[("find", "string", "Only the aliases, or the values that recognise them, with this text"), ("criteria", "boolean", "Also how each one is recognised"), PROJECT, SKIP],
        about: "The aliases of the name mapping of a project: the names that its tests can use for the controls.",
    },
];

type P<T> = Result<T, String>;

/// A program that is being looked at. It is kept between two questions: its numbers are of this connection.
struct Held {
    process: u32,
    inspector: Inspector,
    used: Instant,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

/// How long one is kept without being asked anything: nobody else can look inside meanwhile.
const KEPT: Duration = Duration::from_secs(120);

/// Lets go of the program: a run needs it, or the inspector of the window.
pub fn release() {
    HELD.lock().unwrap_or_else(|e| e.into_inner()).take();
}

fn release_when_idle() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| drop(std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(5));
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if held.as_ref().is_some_and(|h| h.used.elapsed() > KEPT) {
            held.take();
        }
    })));
}

fn plain(name: &str) -> String {
    name.to_lowercase().trim_end_matches(".exe").to_string()
}

/// The programs of the suite: those that its projects open, and those that they test.
fn names(session: &Session) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let tested = (0..projects(session).len()).filter_map(|p| session.program(p));
    for n in tested.chain(session.apps()) {
        let n = if n.to_lowercase().ends_with(".exe") { n[..n.len() - 4].to_string() } else { n };
        if !out.iter().any(|o| plain(o) == plain(&n)) {
            out.push(n);
        }
    }
    out
}

/// The program that is asked for: its name and its process.
fn program(desk: &Desk, given: &Given) -> P<(String, u32)> {
    desk.has_suite()?;
    let session = &desk.look.session;
    let all = names(session);
    if let Some(id) = given.text("app").and_then(|a| a.parse::<u32>().ok()) {
        let name = all.iter().find(|n| runner::processes_of(n).contains(&id)).ok_or_else(|| format!("{id} is not a process of a program of the suite"))?;
        return Ok((name.clone(), id));
    }
    let name = match given.text("app") {
        // Only those of the suite: the rest of what is open is of the person.
        Some(a) => all.iter().find(|n| plain(n) == plain(a)).cloned().ok_or_else(|| format!("{a} is not a program of the suite: {}", all.join(", ")))?,
        None => match chosen(session, given)? {
            Some(p) => session.program(p).ok_or("the project does not say which program it tests: give app")?,
            // The one that is open, when there is only one.
            None => {
                let open: Vec<&String> = all.iter().filter(|n| !runner::processes_of(n).is_empty()).collect();
                match (&open[..], &all[..]) {
                    ([one], _) => one.to_string(),
                    ([], [one]) => one.clone(),
                    ([], _) => return Err(format!("no program of the suite is open: {}. open_app opens one, or a test that does it", all.join(", "))),
                    (more, _) => return Err(format!("several programs are open: {}. Give app", more.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(", "))),
                }
            }
        },
    };
    match &runner::processes_of(&name)[..] {
        [one] => Ok((name, *one)),
        [] => Err(format!("{name} is not open. open_app opens it, or a test that does it")),
        some => Err(format!("{name} is open several times: give the number of one in app ({}). For a run only one can be open", some.iter().map(u32::to_string).collect::<Vec<_>>().join(", "))),
    }
}

/// Asks a program something, and waits for its answer.
fn ask(desk: &Desk, process: u32, question: &Value) -> P<Value> {
    // How the runner says that the program has not attended.
    const BUSY: &str = "the application does not answer";
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if held.as_ref().is_none_or(|h| h.process != process) {
        // Only one can look inside, and a run needs it.
        *held = None;
        let (port, own) = desk.host.ran()?;
        if own.is_some_and(|r| r.end.is_none()) || runner::status(port).is_some_and(|s| !s.ended) {
            return Err("a run is in progress, and it is using the program: run_status with picture says how it is seen".into());
        }
        desk.host.leave_apps()?;
        let inspector = Inspector::attach(&desk.look.session.settings.runner_folder(), process, || {})?;
        *held = Some(Held { process, inspector, used: Instant::now() });
        release_when_idle();
    }
    let until = Instant::now() + Duration::from_secs(45);
    loop {
        let h = held.as_mut().ok_or("the program is not there any more")?;
        let number = h.inspector.ask(question.clone());
        let said = loop {
            match h.inspector.next() {
                Some((Some(n), said)) if n == number => break said,
                Some((None, said)) => {
                    *held = None;
                    return Err(said.err().unwrap_or_else(|| "the program has been closed".into()));
                }
                // An answer that nobody waits for any more.
                Some(_) => {}
                None if Instant::now() > until => {
                    *held = None;
                    return Err("the program does not answer: it is busy, or has a window that waits for somebody".into());
                }
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        };
        h.used = Instant::now();
        match said {
            Err(e) if e.starts_with(BUSY) && Instant::now() < until => std::thread::sleep(Duration::from_millis(300)),
            other => return other,
        }
    }
}

/// A control with those that contain it, from its window, and whether another one next to it is the same for the map.
struct Found<'a> {
    way: Vec<&'a Control>,
    twin: bool,
}

fn find(list: &[Control], object: u64) -> Option<Found<'_>> {
    list.iter().find_map(|c| {
        if c.object == object {
            let same = |o: &&Control| o.object != object && !c.in_map().1.is_empty() && o.in_map().1.eq_ignore_ascii_case(c.in_map().1) && o.in_map().0 == c.in_map().0;
            return Some(Found { way: vec![c], twin: list.iter().any(|o| same(&o)) });
        }
        let mut f = find(&c.children, object)?;
        f.way.insert(0, c);
        Some(f)
    })
}

fn chain(way: &[&Control]) -> Vec<mapping::Control> {
    way.iter().map(|c| c.in_map()).map(|(class, name)| mapping::Control { class: class.into(), name: name.into() }).collect()
}

/// The project whose map names the controls of a program: the one that is given, or the first one that tests it.
fn project_of(session: &Session, given: &Given, program: &str) -> P<usize> {
    if let Some(p) = chosen(session, given)? {
        return Ok(p);
    }
    let all = projects(session);
    let tests = |p: &usize| session.program(*p).is_some_and(|n| plain(&n) == plain(program));
    let opens = |p: &usize| all[*p].extras.iter().filter(|x| x.kind == ExtraKind::Apps).flat_map(|x| &x.entries).any(|e| plain(&e.name) == plain(program));
    (0..all.len()).find(tests).or_else(|| (0..all.len()).find(opens)).ok_or_else(|| "project is missing: the one whose name mapping has the controls".into())
}

fn walk<'a>(list: &'a [Control], way: &mut Vec<&'a Control>, each: &mut impl FnMut(&[&'a Control])) {
    for c in list {
        way.push(c);
        each(way);
        walk(&c.children, way, each);
        way.pop();
    }
}

/// What is seen of a program, or all that is inside of a control.
fn read_tree(desk: &Desk, process: u32, inside: Option<u64>, hidden: bool) -> P<Vec<Control>> {
    let question = match inside {
        Some(o) => json!({"do": "tree", "hidden": hidden, "object": o}),
        None => json!({"do": "tree", "hidden": false}),
    };
    Ok(inspect::controls(&ask(desk, process, &question)?))
}

/// The number of a control that is given by it or by its alias.
fn number(desk: &Desk, given: &Given, name: &str, process: u32) -> P<u64> {
    match given.value("control") {
        Value::Number(n) => n.as_u64().ok_or_else(|| "a control is a number of app_controls, or an alias".into()),
        Value::String(alias) => {
            let session = &desk.look.session;
            let p = project_of(session, given, name)?;
            let catalog = session.catalog(&projects(session)[p]);
            let (tree, mut found) = (read_tree(desk, process, None, false)?, None);
            let wanted = alias.trim();
            walk(&tree, &mut vec![], &mut |way| {
                if found.is_none() && catalog.map.alias_for(Some(name), &chain(way)).is_some_and(|a| a.eq_ignore_ascii_case(wanted)) {
                    found = way.last().map(|c| c.object);
                }
            });
            found.ok_or_else(|| format!("{wanted} is not seen now in {name}{}", if catalog.map.has(wanted) { "" } else { ", and the map does not have it" }))
        }
        _ => Err("control is missing: a number of app_controls, or an alias".into()),
    }
}

fn apps(desk: Desk, _: &Given) -> Answer {
    desk.has_suite()?;
    let session = &desk.look.session;
    let mut out = vec![];
    for n in names(session) {
        let open = runner::processes_of(&n);
        let how = match &open[..] {
            [] => "not open".into(),
            some => some.iter().map(|id| {
                let windows = processes::by_id(*id).map(|p| p.windows.join(", ")).unwrap_or_default();
                format!("open, process {id}{}", if windows.is_empty() { String::new() } else { format!(", with the windows: {windows}") })
            }).collect::<Vec<_>>().join("; "),
        };
        let testers: Vec<&str> = projects(session).iter().enumerate().filter(|(p, _)| session.program(*p).is_some_and(|x| plain(&x) == plain(&n))).map(|(_, p)| p.name.as_str()).collect();
        out.push(format!("{n}{}: {how}", if testers.is_empty() { String::new() } else { format!(" (tested by {})", testers.join(", ")) }));
    }
    if out.is_empty() {
        out.push("The suite does not open nor test any program.".into());
    }
    text(out.join("\n"))
}

fn tree(desk: Desk, given: &Given) -> Answer {
    let (name, process) = program(&desk, given)?;
    let inside = given.number("inside");
    if given.is("hidden") && inside.is_none() {
        return Err("hidden needs inside: the number of a control or of a window".into());
    }
    let session = &desk.look.session;
    // Without a map there are no aliases, but the controls are seen.
    let map = project_of(session, given, &name).map(|p| session.catalog(&projects(session)[p]).map).unwrap_or_default();
    let whole = read_tree(&desk, process, None, false)?;
    let part = inside.map(|o| read_tree(&desk, process, Some(o), given.is("hidden"))).transpose()?;
    let above = inside.and_then(|o| find(&whole, o)).map(|f| f.way).unwrap_or_default();
    let wanted = given.text("find").map(str::to_lowercase);
    let mut out = vec![];
    let mut way = above.clone();
    walk(part.as_ref().unwrap_or(&whole), &mut way, &mut |way| {
        let c = way[way.len() - 1];
        let alias = map.alias_for(Some(&name), &chain(way));
        if let Some(w) = &wanted {
            let has = |t: &str| t.to_lowercase().contains(w);
            if !(has(&c.name) || has(&c.class) || has(&c.text) || alias.is_some_and(has)) {
                return;
            }
        }
        let mut line = format!("{}{} {}", "  ".repeat(if wanted.is_some() { 0 } else { way.len() - 1 - above.len() }), c.object, c.class);
        if !c.name.is_empty() {
            line += &format!(" {}", c.name);
        }
        if !c.text.is_empty() && c.text != c.name {
            let short: String = c.text.replace(['\r', '\n'], " ").chars().take(80).collect();
            line += &format!(" '{short}'");
        }
        line += match (c.visible, c.enabled) { (false, _) => " [hidden]", (_, false) => " [disabled]", _ => "" };
        if let Some(a) = alias {
            line += &format!(" → {a}");
        }
        out.push(line);
    });
    if out.is_empty() {
        out.push(if wanted.is_some() { "Nothing that is seen has that." } else { "It has no controls that are seen." }.into());
    }
    text(page(&out, given.skip()))
}

fn tell_shown(shown: &Shown) -> Vec<String> {
    let mut out = vec![];
    if !shown.columns.is_empty() {
        out.push(format!("Columns: {}", shown.columns.join(" | ")));
    }
    out.extend(shown.rows.iter().enumerate().map(|(i, r)| format!("{i}: {}", r.join(" | "))));
    out
}

fn control(desk: Desk, given: &Given) -> Answer {
    let (name, process) = program(&desk, given)?;
    let object = number(&desk, given, &name, process)?;
    if given.is("rows") {
        let shown = inspect::rows(&ask(&desk, process, &json!({"do": "rows", "object": object}))?);
        if shown.rows.is_empty() {
            return Err("it has no rows, or it is not a grid nor a list that can be read".into());
        }
        return text(page(&tell_shown(&shown), given.skip()));
    }
    if let Some(some) = given.text("property") {
        let mut out = vec![];
        for p in some.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let v = ask(&desk, process, &json!({"do": "get", "object": object, "member": p})).map_err(|e| format!("{p}: {e}"))?;
            out.push(match (&v["value"], v["object"].as_u64()) {
                (Value::Null, Some(o)) => format!("{p} is another object, {o}"),
                (Value::Null, None) => format!("{p} is empty"),
                (v, _) => format!("{p} = {}", v.as_str().map_or_else(|| v.to_string(), Into::into)),
            });
        }
        return text(out.join("\n"));
    }
    let mut members = inspect::members(&ask(&desk, process, &json!({"do": "members", "object": object}))?);
    if let Some(w) = given.text("find").map(str::to_lowercase) {
        members.retain(|m| m.name.to_lowercase().contains(&w));
    }
    let (mut values, mut methods) = (vec![], vec![]);
    for m in &mut members {
        if m.value.is_none() && m.object.is_none() && m.is_added_value() {
            // One that needs something else, or that this control does not have, is left without it.
            m.value = ask(&desk, process, &json!({"do": "get", "object": object, "member": m.name})).ok().and_then(|v| v["value"].as_str().map(Into::into));
        }
        match m {
            Member { value: Some(v), .. } => {
                let short: String = v.replace("\r\n", "\\n").replace('\n', "\\n").chars().take(300).collect();
                values.push(format!("  {} = {short}{}", m.name, if m.writable { "" } else { "  (only read)" }));
            }
            Member { object: Some(o), .. } => values.push(format!("  {} → object {o}", m.name)),
            Member { kind: MemberKind::Property | MemberKind::Field, .. } => {}
            _ => methods.push(format!("  {}", m.signature())),
        }
    }
    let mut out = vec![format!("Control {object} of {name}. Its values:")];
    out.append(&mut values);
    if given.is("methods") {
        out.push("What can be called:".into());
        out.append(&mut methods);
    }
    text(page(&out, given.skip()))
}

/// A control of the open application, as it would be kept in `Objects`: with all that it has, and the usual ones chosen.
pub(super) fn stored(desk: &Desk, given: &Given, inside: bool) -> P<crate::objects::Kept> {
    let (name, process) = looked_at(desk, given)?;
    let object = number(desk, given, &name, process)?;
    let v = ask(desk, process, &json!({"do": "store", "object": object, "inside": inside}))?;
    crate::objects::from_text(v["file"].as_str().unwrap_or_default())
}

fn picture(desk: Desk, given: &Given) -> Answer {
    let (name, process) = program(&desk, given)?;
    let object = if given.value("control").is_null() {
        read_tree(&desk, process, None, false)?.first().map(|c| c.object).ok_or_else(|| format!("{name} has no window that is seen"))?
    } else {
        number(&desk, given, &name, process)?
    };
    let v = ask(&desk, process, &json!({"do": "picture", "object": object}))?;
    inspect::picture(&v).map(|p| vec![Content::Picture(p)]).ok_or_else(|| "it is not seen now".into())
}

fn open(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = &desk.look.session;
    let name = given.needed("name")?;
    let asked = chosen(session, given)?;
    let has = |p: &usize| projects(session)[*p].extras.iter().filter(|x| x.kind == ExtraKind::Apps).flat_map(|x| &x.entries).any(|e| e.name.eq_ignore_ascii_case(name));
    let p = (0..projects(session).len()).filter(|p| asked.is_none_or(|a| a == *p)).find(has).ok_or_else(|| format!("no project has a program called {name} in TestedApps"))?;
    let file = &projects(session)[p].path;
    desk.reaches(file, true).or_else(|_| desk.reaches(&session.suite.as_ref().ok_or("no suite is open")?.path, true))?;
    if session.is_modified(file) || projects(session)[p].extras.iter().any(|x| x.kind == ExtraKind::Apps && session.is_modified(&x.path)) {
        return Err("TestedApps is not saved, and what is in the disk is what is opened: save it first".into());
    }
    let answer = runner::open_program(&session.settings, file, name)?;
    text(answer.recv_timeout(Duration::from_secs(50)).map_err(|_| "the runner has not answered yet: apps says whether it is open")??)
}

/// An action on a control, as the runner takes it: only that. What a script does besides is for a test, that is seen and is kept.
fn action(text: &str) -> P<String> {
    let wrong = |why: &str| format!("{text}: {why}. An action is as Aliases.App.Form.name.SetText('Ann'), one in each text");
    let text_ = text.trim().trim_end_matches(';').trim();
    if !text_.to_lowercase().starts_with("aliases.") {
        return Err(wrong("it has to begin with Aliases."));
    }
    let (mut out, mut quote, mut depth, mut set) = (String::new(), None, 0i32, false);
    let all: Vec<char> = text_.chars().collect();
    let mut i = 0;
    while i < all.len() {
        let c = all[i];
        match quote {
            // Between any of both quotes, and as DelphiScript has it.
            Some(q) if c == q && all.get(i + 1) == Some(&q) => {
                out += if q == '\'' { "''" } else { "\"" };
                i += 1;
            }
            Some(q) if c == q => {
                quote = None;
                out.push('\'');
            }
            Some(_) if c == '\'' => out += "''",
            Some(_) => out.push(c),
            None => {
                match c {
                    '\'' | '"' => quote = Some(c),
                    '(' | '[' => depth += 1,
                    ')' | ']' => depth -= 1,
                    // Neither another object in what is given, nor a call.
                    '.' if (depth > 0 || set) && !all.get(i.wrapping_sub(1)).is_some_and(char::is_ascii_digit) => return Err(wrong("what is given can only be a text, a number or a constant")),
                    ':' if all.get(i + 1) == Some(&'=') && depth == 0 && !set => {
                        set = true;
                        out += ":=";
                        i += 2;
                        continue;
                    }
                    c if c.is_alphanumeric() || "_., -".contains(c) => {}
                    _ => return Err(wrong(&format!("{c} is not understood there"))),
                }
                if (depth > 1) || set && depth > 0 {
                    return Err(wrong("what is given can only be a text, a number or a constant"));
                }
                out.push(if c == '"' { '\'' } else { c });
            }
        }
        i += 1;
    }
    if quote.is_some() || depth != 0 { Err(wrong("it is not closed")) } else { Ok(out) }
}

fn act(desk: Desk, given: &Given) -> Answer {
    let actions = given.list("actions").into_iter().map(action).collect::<P<Vec<_>>>()?;
    if actions.is_empty() {
        return Err("actions is empty".into());
    }
    let (name, process) = program(&desk, given)?;
    let session = &desk.look.session;
    desk.reaches(&session.suite.as_ref().ok_or("no suite is open")?.path, true)?;
    let p = project_of(session, given, &name)?;
    let (port, own) = desk.host.ran()?;
    if own.is_some_and(|r| r.end.is_none()) || runner::status(port).is_some_and(|s| !s.ended) {
        return Err("a run is in progress, and it is using the program".into());
    }
    // Only one can look inside.
    release();
    desk.host.leave_apps()?;
    let file = projects(session)[p].path.clone();
    let mut out = vec![];
    if projects(session)[p].maps.last().is_some_and(|m| session.is_modified(m)) {
        out.push("The name mapping is not saved: the aliases are those that are saved.".to_string());
    }
    // One by one, to stop when something goes wrong.
    for (i, a) in actions.iter().enumerate() {
        let said = runner::do_code(&session.settings, &file, process, std::slice::from_ref(a))?;
        let wrong: Vec<&str> = said.lines().filter_map(|l| l.split_once('✗')).map(|l| l.1.trim()).collect();
        let value = said.lines().filter_map(|l| l.split_once("  =>  ")).map(|l| l.1.trim()).last().unwrap_or("");
        if !wrong.is_empty() || value.is_empty() {
            out.push(format!("{a}: it went wrong. {}", if wrong.is_empty() { said.trim().to_string() } else { wrong.join(" ") }));
            out.push(format!("{} of {} are done.", i, actions.len()));
            return Err(out.join("\n"));
        }
        out.push(if value == "(empty)" { format!("{a}: done") } else { format!("{a} = {value}") });
    }
    let mut all = vec![Content::Text(out.join("\n"))];
    if given.is("picture") {
        all.extend(picture(desk, given)?);
    }
    Ok(all)
}

/// How the map has to have a control: with those that contain it, and without the ones in the middle when it has no window of its own, as TestComplete does.
fn for_the_map(desk: &Desk, process: u32, object: u64) -> P<Vec<mapping::Control>> {
    let tree = read_tree(desk, process, None, false)?;
    let f = find(&tree, object).ok_or("that control is not seen now: ask for app_controls again")?;
    if f.twin {
        return Err("there is another control next to it with the same name and class, and they could not be told apart".into());
    }
    let own = f.way[f.way.len() - 1];
    let mut chain = chain(&f.way);
    if chain.len() > 2 && own.mapped.is_none() && own.children.is_empty() {
        // All those with a window have it.
        if ask(desk, process, &json!({"do": "get", "object": object, "member": "Showing"})).is_err() {
            chain.drain(1..chain.len() - 1);
        }
    }
    Ok(chain)
}

fn map(desk: Desk, given: &Given) -> Answer {
    let (name, process) = program(&desk, given)?;
    let object = given.number("control").ok_or("control is missing")?;
    let p = project_of(&desk.look.session, given, &name)?;
    let chain = for_the_map(&desk, process, object)?;
    let title = projects(&desk.look.session)[p].name.clone();
    // In .NET, one without a name is called as the number of its window.
    let number = chain.last().is_some_and(|c| c.name.len() > 3 && c.name.bytes().all(|b| b.is_ascii_digit()));
    let done = desk.host.change(Box::new(move |s| {
        let (alias, some, left) = s.map_control(p, Some(&name), &chain, None)?;
        let mut left = if left.is_empty() { String::new() } else { format!(" But {}", left.join("; ")) };
        if number {
            left += " But the program gives it no name, and that number is another one each time that it is opened: this alias will not work then. Better undo it, and use another control";
        }
        Ok(Done { said: if some { format!("{alias} is in the map of {title} now.{left}") } else { format!("The map of {title} had it already: {alias}") }, show: None })
    }))?;
    text(done.said)
}

/// The program of a control that is given to make something of it. A number is of the one that was looked at; an alias, of the one that the project tests.
fn looked_at(desk: &Desk, given: &Given) -> P<(String, u32)> {
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|h| h.process);
    match held.and_then(|id| Some((names(&desk.look.session).into_iter().find(|n| runner::processes_of(n).contains(&id))?, id))) {
        Some(known) => Ok(known),
        None if given.value("control").is_string() => program(desk, given),
        None => Err("ask for app_controls first: the number of a control is of the program that was looked at".into()),
    }
}

/// What a grid or a list has, and its alias in a project, to make a table of it.
pub fn rows(desk: &Desk, p: usize, given: &Given) -> P<(Shown, Option<String>)> {
    let (name, process) = looked_at(desk, given)?;
    let object = number(desk, given, &name, process)?;
    let shown = inspect::rows(&ask(desk, process, &json!({"do": "rows", "object": object}))?);
    let tree = read_tree(desk, process, None, false)?;
    let session = &desk.look.session;
    let alias = find(&tree, object).and_then(|f| session.catalog(&projects(session)[p]).map.alias_for(Some(&name), &chain(&f.way)).map(Into::into));
    if alias.is_none() {
        return Err("the name mapping of the project does not have that control: map_control puts it there".into());
    }
    Ok((shown, alias))
}

fn read_map(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = &desk.look.session;
    let p = super::edits::one_project(session, given)?;
    let project = &projects(session)[p];
    let file = project.maps.last().ok_or_else(|| format!("{} has no name mapping", project.name))?;
    let map = session.catalog(project).map;
    let wanted = given.text("find").map(str::to_lowercase);
    let has = |t: &str| wanted.as_ref().is_none_or(|w| t.to_lowercase().contains(w));
    let mut out = vec![format!("Name mapping of {} — {}", project.name, Path::new(file).display())];
    for o in map.objects.iter().filter(|o| has(&o.alias) || wanted.is_some() && o.criteria.iter().any(|c| has(&c.1))) {
        let how = if given.is("criteria") { format!("  [{}]", o.criteria.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")) } else { String::new() };
        out.push(format!("{}{how}", o.alias));
    }
    text(page(&out, given.skip()))
}
