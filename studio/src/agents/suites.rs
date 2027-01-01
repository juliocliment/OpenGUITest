//! What Studio has open, and what a suite has: its projects, its tests, its scripts and its problems, as they are now, saved or not.

use super::Level as May;
use super::tools::{Answer, Content, Desk, Given, PROJECT, SKIP, Tool, page, text};
use crate::health::Level;
use crate::keyword::{Declared, Step};
use crate::languages::{self, Language};
use crate::search::{Of, Query, Spot};
use crate::session::Session;
use crate::suite::{Entry, ExtraKind, ListKind, Listed, Project, Target, TestItem, file_id, has_extension};
use crate::{apps, describe, runner, script};
use std::path::{Path, PathBuf};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "studio", title: n!("What is open"), needs: May::Read, required: 0, takes: &[], call: studio,
        about: "What the person has in front in Studio: the suite, the test and the step, what is not saved, and what you are allowed to do.",
    },
    Tool {
        name: "suites", title: n!("Find suites"), needs: May::Read, required: 0, takes: &[SKIP], call: find,
        about: "The suites that can be opened: those that have been opened in Studio and those of the folders of the settings.",
    },
    Tool {
        name: "open_suite", title: n!("Open a suite"), needs: May::Read, required: 1,
        takes: &[("suite", "string", "Path of the suite (.pjs) or the project (.mds), or its name")], call: open,
        about: "Opens another suite in Studio, in the place of the one that is open. The rest of the tools work with it.",
    },
    Tool {
        name: "show", title: n!("Show something in Studio"), needs: May::Read, required: 1,
        takes: &[("name", "string", "A test, Unit.Routine or a table"), ("step", "string", "Of a test, as 4/1")], call: show,
        about: "Puts a test, a routine or a table in front of the person in Studio, with a step chosen. To show something, not to read it.",
    },
    Tool {
        name: "suite_overview", title: n!("What a suite has"), needs: May::Read, required: 0, takes: &[PROJECT, SKIP], call: overview,
        about: "The projects of a suite. With a project, all of it: its plan (the tests that run, in order), its other tests, scripts, tables, applications and variables.",
    },
    Tool {
        name: "read_test", title: n!("Read a test"), needs: May::Read, required: 1,
        takes: &[("test", "string", "Its name, or the one that it has in the plan: Group / Test"), PROJECT, ("step", "string", "Only that step, as 4/1, and what is inside of it"), ("details", "boolean", "Also each value of each step, with its name: the whole name of the objects is there"), SKIP],
        call: read_test,
        about: "The steps of a keyword test, in sentences and with their numbers, its parameters and its variables. Also a file of Gherkin scenarios.",
    },
    Tool {
        name: "read_script", title: n!("Read a script"), needs: May::Read, required: 1,
        takes: &[("script", "string", "Unit, or Unit.Routine for only that one"), PROJECT, SKIP], call: read_script,
        about: "A script of a project, with the numbers of its lines.",
    },
    Tool {
        name: "read_table", title: n!("Read a table"), needs: May::Read, required: 1,
        takes: &[("table", "string", "Its name"), PROJECT, SKIP], call: read_table,
        about: "A stored table (Tables), that a test compares with a control: which control it is, and its cells. Those between brackets are not compared. Or the rows of a database that are kept (DBTables): where they come from, their keys and the rows.",
    },
    Tool {
        name: "read_object", title: n!("Read a stored object"), needs: May::Read, required: 1,
        takes: &[("object", "string", "Its name in Objects"), ("all", "boolean", "Also what is not compared"), PROJECT, SKIP], call: read_object,
        about: "A control that is kept in Stores > Objects, that a script or a step compares with one of the application (Objects.Name.Check): its properties with their values and what it has inside, by their places. Those between brackets are not compared.",
    },
    Tool {
        name: "read_file", title: n!("Read a file"), needs: May::Read, required: 1,
        takes: &[("file", "string", "Its name in Files or Regions, or its path, also from the folder of what uses it"), PROJECT, SKIP], call: read_file,
        about: "A file that the suite uses: the data of a CSV, what a test compares with, or a picture.",
    },
    Tool {
        name: "search", title: n!("Search a suite"), needs: May::Read, required: 1,
        takes: &[("text", "string", "What is looked for"), PROJECT, ("exact", "boolean", "Capitals and accents count"), ("whole", "boolean", "Not inside of a longer word"), SKIP], call: search,
        about: "Where a text is in a suite: steps, scripts, scenarios, tables, plans, variables and applications. For example, which tests use a control, a table or a routine.",
    },
    Tool {
        name: "check", title: n!("Check a suite"), needs: May::Read, required: 0,
        takes: &[PROJECT, ("warnings", "boolean", "Also what may work or not"), ("unused", "boolean", "Also in what nothing runs"), SKIP], call: check,
        about: "What would not work in a suite, without running it: names that do not exist, files that cannot be read, code that is wrong and what is not supported.",
    },
];

/// Where nothing of a suite is looked for: what is there grows by itself, and has many folders.
const SKIPPED: [&str; 4] = ["log", "node_modules", "target", "$recycle.bin"];

/// The suites inside of a folder. Not all of it when it is too big.
fn suites_in(top: &Path, out: &mut Vec<PathBuf>) {
    const DEEP: usize = 6;
    const MOST: usize = 5000;
    let (mut folders, mut count) = (vec![top.to_path_buf()], 0);
    for _ in 0..DEEP {
        let mut next = vec![];
        for e in folders.iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten() {
            let (Ok(kind), path, name) = (e.file_type(), e.path(), e.file_name().to_string_lossy().to_lowercase()) else { continue };
            if kind.is_file() && has_extension(&path, "pjs") {
                out.push(path);
            } else if kind.is_dir() && !name.starts_with('.') && !SKIPPED.contains(&name.as_str()) {
                next.push(path);
            }
        }
        count += next.len();
        if count > MOST {
            break;
        }
        folders = next;
    }
}

fn stem(file: &Path) -> String {
    file.file_stem().unwrap_or_default().to_string_lossy().into()
}

/// Those that can be opened.
fn suites(desk: &Desk) -> Vec<PathBuf> {
    let allowed = &desk.look.session.settings.agents;
    let mut out = desk.look.recent.clone();
    allowed.folders.iter().chain(&allowed.read_folders).for_each(|f| suites_in(f, &mut out));
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| seen.insert(std::fs::canonicalize(f).unwrap_or_else(|_| file_id(f))));
    out
}

fn suite_file(desk: &Desk, name: &str) -> Result<PathBuf, String> {
    let path = Path::new(name);
    if path.is_absolute() {
        return Ok(path.into());
    }
    let found: Vec<PathBuf> = suites(desk).into_iter().filter(|f| stem(f).eq_ignore_ascii_case(name) || f.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))).collect();
    match &found[..] {
        [one] => Ok(one.clone()),
        [] => Err(format!("there is no suite {name}: suites says which ones can be opened")),
        more => Err(format!("there are several suites called {name}: give the path of one{}", more.iter().take(30).map(|f| format!("\n{}", f.display())).collect::<String>())),
    }
}

fn studio(desk: Desk, _: &Given) -> Answer {
    let session = &desk.look.session;
    let mut out = vec![match &session.suite {
        Some(s) => format!("Open suite: {} — {}", s.name, s.path.display()),
        None => "No suite is open: suites says which ones there are, and open_suite opens one.".into(),
    }];
    out.extend(desk.look.seen.iter().cloned());
    let unsaved = session.modified();
    if !unsaved.is_empty() {
        out.push(format!("Not saved: {}. What runs is what is in the disk", unsaved.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join(", ")));
    }
    let free = session.suite.as_ref().is_none_or(|s| desk.reaches(&s.path, true).is_ok());
    let may: Vec<&str> = [(May::Run, "run its tests"), (May::Edit, "change it"), (May::Save, "save what you change")].into_iter().filter(|(l, _)| free && session.settings.agents.may(*l)).map(|x| x.1).collect();
    out.push(if may.is_empty() { "You can only read it.".into() } else { format!("You can read it, {}.", may.join(", ")) });
    if may.len() < 3 {
        out.push(if free { "The person can allow more in the settings of Studio, in Agents." } else { "It is in a folder where the agents can only read." }.into());
    }
    text(out.join("\n"))
}

fn open(desk: Desk, given: &Given) -> Answer {
    let file = suite_file(&desk, given.needed("suite")?)?;
    if !has_extension(&file, "pjs") && !has_extension(&file, "mds") {
        return Err(format!("{} is not a suite (.pjs) nor a project (.mds)", file.display()));
    }
    desk.reaches(&file, false)?;
    desk.host.open(&file)?;
    overview(Desk { host: desk.host, look: desk.host.look()? }, given)
}

fn show(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let name = given.needed("name")?;
    desk.host.show(name, given.text("step").map(step_path).transpose()?)?;
    text(format!("{name} is in front{}.", given.text("step").map(|s| format!(", with the step {s} chosen")).unwrap_or_default()))
}

pub fn projects(session: &Session) -> &[Project] {
    session.suite.as_ref().map(|s| &s.projects[..]).unwrap_or_default()
}

/// The position of the project that is given, if any.
pub fn chosen(session: &Session, given: &Given) -> Result<Option<usize>, String> {
    let Some(name) = given.text("project") else { return Ok(None) };
    let all = projects(session);
    let names = || all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
    all.iter().position(|p| p.name.eq_ignore_ascii_case(name)).map(Some).ok_or_else(|| format!("there is no project {name}. There are: {}", names()))
}

/// The entries of a plan, without its groups: their names, with those of their groups, and whether they run.
pub fn entries(project: &Project) -> Vec<(String, &TestItem, bool)> {
    fn walk<'a>(items: &'a [TestItem], within: &str, on: bool, out: &mut Vec<(String, &'a TestItem, bool)>) {
        for i in items {
            let (name, on) = (format!("{within}{}", i.name), on && i.is_enabled());
            if i.group {
                walk(&i.children, &format!("{name} / "), on, out);
            } else {
                out.push((name, i, on));
            }
        }
    }
    let mut out = vec![];
    walk(&project.items, "", true, &mut out);
    out
}

/// What an entry of a plan runs.
fn target(project: &Project, item: &TestItem) -> String {
    match project.target(item) {
        Some(Target::Keyword(k)) => format!("test {}", k.name),
        Some(Target::Routine(s, routine)) => format!("script {}.{routine}", s.name),
        Some(Target::Tags(t)) => format!("those with the tags {}", if t.is_empty() { item.tags().unwrap_or("") } else { t }),
        Some(Target::Scenarios(file, one)) => format!("scenarios {file}{}", one.map(|o| format!(", {o}")).unwrap_or_default()),
        None => "nothing that exists".into(),
    }
}

/// One thing of the lists of the projects by its name, and the project where it is. The same file in several projects is one.
pub fn listed<'a>(session: &'a Session, project: Option<usize>, kind: ListKind, name: &str, what: &str) -> Result<(usize, &'a Listed), String> {
    let mut found: Vec<(usize, &Listed)> = vec![];
    for (i, p) in projects(session).iter().enumerate().filter(|(i, _)| project.is_none_or(|p| p == *i)) {
        found.extend(p.files(kind).iter().filter(|l| l.name.eq_ignore_ascii_case(name)).map(|l| (i, l)));
    }
    let mut seen = vec![];
    found.retain(|(_, l)| {
        let id = file_id(&l.path);
        let new = !seen.contains(&id);
        seen.push(id);
        new
    });
    match &found[..] {
        [one] => Ok(*one),
        [] => Err(format!("there is no {what} {name}{}: suite_overview says those of each project", project.map(|p| format!(" in {}", projects(session)[p].name)).unwrap_or_default())),
        more => Err(format!("{name} is in several projects, and they are not the same: give project, one of {}", more.iter().map(|(p, _)| projects(session)[*p].name.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

pub fn at(path: &[usize]) -> String {
    path.iter().map(usize::to_string).collect::<Vec<_>>().join("/")
}

/// `4/1`, as it is written.
pub fn step_path(text: &str) -> Result<Vec<usize>, String> {
    text.split('/').map(|n| n.trim().parse().map_err(|_| format!("{text} is not a step: they are as 4 or 4/1"))).collect()
}

pub fn sentence(step: &Step) -> String {
    describe::plain(&describe::step(step)).replace("\r\n", " ").replace('\n', " ")
}

/// A step of a test by the name of the test, as the errors say it.
pub fn told_step(session: &Session, project: &str, test: &str, path: &[usize]) -> Option<String> {
    let p = projects(session).iter().find(|p| p.name.eq_ignore_ascii_case(project))?;
    session.test_now(&p.keyword(test)?.path)?.step(path).map(sentence)
}

/// A line of a script by the key of the script, as the errors say it.
pub fn told_line(session: &Session, project: &str, key: &str, line: usize) -> Option<String> {
    let p = projects(session).iter().find(|p| p.name.eq_ignore_ascii_case(project))?;
    let script = p.scripts.iter().find(|s| s.key.eq_ignore_ascii_case(key))?;
    let code = session.script_text(&script.path)?;
    Some(format!("line {line} of the script {}: {}", script.name, code.lines().nth(line.checked_sub(1)?)?.trim()))
}

fn tell_steps(steps: &[Step], within: &[usize], details: bool, out: &mut Vec<String>) {
    for (i, s) in steps.iter().enumerate() {
        tell_step(s, &[within, &[i]].concat(), details, out);
    }
}

pub fn tell_step(s: &Step, path: &[usize], details: bool, out: &mut Vec<String>) {
    let room = "  ".repeat(path.len() - 1);
    let mut line = format!("{room}{} {}", at(path), sentence(s));
    if s.disabled {
        line += "  [disabled]";
    }
    if let Some(w) = &s.wait {
        line += &format!("  [waits up to {w} ms]");
    }
    if let Some(d) = s.description.as_ref().filter(|d| !d.trim().is_empty()) {
        line += &format!("  — {}", d.replace(['\r', '\n'], " "));
    }
    out.push(line);
    if details {
        out.extend(s.fields.iter().filter(|f| !f.unset).map(|f| format!("{room}    {} = {}  ({})", if f.name.is_empty() { describe::label(s, f) } else { f.name.clone() }, f.shown().replace("\r\n", "\\n").replace('\n', "\\n"), describe::format_name(f.format))));
    }
    tell_steps(&s.children, path, details, out);
}

pub fn tell_declared(title: &str, list: &[Declared], out: &mut Vec<String>) {
    if list.is_empty() {
        return;
    }
    out.push(format!("{title}:"));
    for d in list {
        let value = match () {
            _ if d.secret => " (hidden)".into(),
            // Neither the connection: it may have a password.
            _ if d.data.is_some() => match d.data.as_ref().map(|x| x.file.as_str()) {
                Some(file) if !file.is_empty() => format!(", with the rows of {file}"),
                _ => ", with rows of a database".into(),
            },
            _ if let Some(why) = d.inside.as_ref().and_then(|t| t.wrong.as_ref()) => format!(", that is not right: {why}"),
            _ if let Some(t) = d.inside.as_ref().filter(|t| !t.columns.is_empty()) => format!(", with {} rows inside, that are only changed in TestComplete: {}", t.rows.len(), t.columns.join(", ")),
            _ if d.field.value.is_empty() => String::new(),
            _ => format!(" = {}", d.field.value.replace("\r\n", "\\n").replace('\n', "\\n")),
        };
        let about = if d.description.trim().is_empty() { String::new() } else { format!("  — {}", d.description.replace(['\r', '\n'], " ")) };
        out.push(format!("  {}: {}{value}{about}", d.field.name, d.kind));
    }
}

fn find(desk: Desk, given: &Given) -> Answer {
    let all: Vec<String> = suites(&desk).iter().map(|f| f.display().to_string()).collect();
    if all.is_empty() {
        return Err("no suite has been opened in Studio yet, and its settings have no folder for the agents".into());
    }
    text(page(&all, given.skip()))
}

fn overview(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = desk.look.session;
    let all = projects(&session);
    let suite = session.suite.as_ref().ok_or("no suite is open")?;
    let mut out = vec![format!("{} — {}", suite.name, suite.path.display())];
    // With only one project there is nothing to choose.
    let one = chosen(&session, given)?.or((all.len() == 1).then_some(0));
    if one.is_none() {
        tell_declared("Variables of the suite", &suite.variables, &mut out);
        out.push(format!("{} projects, in the order in which they run:", all.len()));
    }
    for (i, p) in all.iter().enumerate().filter(|(i, _)| one.is_none_or(|o| o == *i)) {
        let (on, plan) = p.plan_size();
        let mut line = format!("{}{}: {} scripts, {on} of the {plan} entries of its plan run, {} keyword tests, {} scripts, {} tables", p.name, if p.enabled { "" } else { " [disabled]" }, Language::called(p.language), p.keywords.len(), p.scripts.len(), p.tables.len());
        if let Some(program) = session.program(i) {
            line += &format!(", application {program}");
        }
        out.push(line);
        out.extend(p.problems.iter().map(|e| format!("  could not be read: {e}")));
        if one.is_some() {
            whole(p, &mut out);
        }
    }
    if one.is_none() {
        out.push("With project, all that one of them has.".into());
    }
    text(page(&out, given.skip()))
}

/// The entries of a plan, with what they run.
pub fn tell_plan(p: &Project, out: &mut Vec<String>) {
    for (name, item, on) in entries(p) {
        let mut line = format!("  {name}{} → {}", if on { "" } else { " [disabled]" }, target(p, item));
        if item.count > 1 {
            line += &format!(", {} times", item.count);
        }
        if let Some((_, what)) = item.failing.as_ref().filter(|_| item.on_error.is_some()).and_then(|f| f.choices.iter().find(|c| c.0 == f.value)) {
            line += &format!(", on error: {what}");
        }
        if !item.parameters.is_empty() {
            line += &format!(", with {}", item.parameters.iter().map(|f| format!("{}={}", f.name, f.shown())).collect::<Vec<_>>().join(", "));
        }
        out.push(line);
    }
    // One without anything inside runs nothing, but it is there.
    p.each_item(&mut |_, item, _| if item.group && item.children.is_empty() {
        out.push(format!("  {} (a group with nothing inside)", item.name));
    });
}

fn whole(p: &Project, out: &mut Vec<String>) {
    out.push(format!("File: {}", p.path.display()));
    out.push("Plan:".into());
    tell_plan(p, out);
    let plan = entries(p);
    let planned: Vec<&str> = plan.iter().filter_map(|(_, i, _)| if let Some(Target::Keyword(k)) = p.target(i) { Some(k.key.as_str()) } else { None }).collect();
    let mut list = |title: &str, names: Vec<String>| if !names.is_empty() { out.push(format!("{title}: {}", names.join(", "))) };
    list("Keyword tests that are not in the plan", p.keywords.iter().filter(|k| !planned.contains(&k.key.as_str())).map(|k| k.name.clone()).collect());
    list("Scripts", p.scripts.iter().map(|s| s.name.clone()).collect());
    list("Tables", p.tables.iter().map(|t| t.name.clone()).collect());
    for e in &p.extras {
        let title = match e.kind {
            ExtraKind::Apps => "Applications (TestedApps)",
            ExtraKind::Events => "Events",
            ExtraKind::Regions => "Pictures (Regions)",
            ExtraKind::Files => "Files",
            ExtraKind::Xml => "XML",
            ExtraKind::Db => "Database tables",
            ExtraKind::Objects => "Stored objects (Objects)",
            ExtraKind::Scenarios => "Scenarios",
            ExtraKind::Images => "Sets of the image repository (ImageRepository)",
        };
        list(title, e.entries.iter().map(|x| if e.kind == ExtraKind::Apps { tell_app(x) } else { x.name.clone() }).collect());
    }
    list("Name mapping", p.maps.iter().map(|m| m.display().to_string()).collect());
    list("Settings", p.properties.iter().map(|x| format!("{} = {}", x.known.name, x.field.shown())).collect());
    tell_declared("Variables of the project", &p.variables, out);
}

fn read_test(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = desk.look.session;
    let (project, name) = (chosen(&session, given)?, given.needed("test")?);
    let mut out = vec![];
    let some = projects(&session).iter().enumerate().filter(|(i, _)| project.is_none_or(|p| p == *i));
    // By its name in the plan, that may be another one than that of the test.
    let mut planned = some.clone().flat_map(|(i, p)| entries(p).into_iter().filter(|e| e.0.eq_ignore_ascii_case(name)).filter_map(|e| match p.target(e.1) {
        Some(Target::Keyword(k)) => Some((i, k)),
        _ => None,
    }).collect::<Vec<_>>());
    let (p, test) = match listed(&session, project, ListKind::Keywords, name, "test") {
        Ok(found) => found,
        Err(e) => match planned.next() {
            Some(found) => found,
            None => {
                let mut files = some.flat_map(|(_, p)| &p.extras).filter(|e| e.kind == ExtraKind::Scenarios).flat_map(|e| &e.entries).filter(|e| e.name.eq_ignore_ascii_case(name));
                let Some(file) = files.find_map(|e| e.file.as_ref()) else { return Err(e) };
                out.push(format!("Scenarios {name} — {}", file.display()));
                out.extend(openguitest_formats::xml::read_text(file)?.lines().enumerate().map(|(i, l)| format!("{:4} {l}", i + 1)));
                return text(page(&out, given.skip()));
            }
        },
    };
    let t = session.test_now(&test.path).ok_or_else(|| format!("{} cannot be read", test.path.display()))?;
    if let Some(step) = given.text("step") {
        let path = step_path(step)?;
        tell_step(t.step(&path).ok_or_else(|| format!("{} has no step {step}", test.name))?, &path, given.is("details"), &mut out);
        return text(page(&out, given.skip()));
    }
    out.push(format!("Test {} of {} — {}", test.name, projects(&session)[p].name, test.path.display()));
    if !t.tags.is_empty() {
        out.push(format!("Tags: {}", t.tags.join(", ")));
    }
    tell_declared("Parameters", &t.parameters, &mut out);
    tell_declared("Variables", &t.variables, &mut out);
    out.push(format!("Steps ({}):", t.count()));
    tell_steps(&t.steps, &[], given.is("details"), &mut out);
    text(page(&out, given.skip()))
}

/// The routines of a script, whatever its language is.
pub fn routines(file: &Path, code: &str) -> Vec<script::Place> {
    if Language::of(file).is_some() { languages::places(file, code) } else { script::routines(code) }
}

fn read_script(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = desk.look.session;
    let project = chosen(&session, given)?;
    let asked = given.needed("script")?;
    let (unit, routine) = asked.split_once('.').map_or((asked, None), |(u, r)| (u, Some(r)));
    let (p, file) = listed(&session, project, ListKind::Scripts, unit, "script")?;
    let code = session.script_text(&file.path).ok_or_else(|| format!("{} cannot be read", file.path.display()))?;
    let places = routines(&file.path, &code);
    let lines = match routine {
        None => 1..usize::MAX,
        Some(r) => {
            let place = places.iter().find(|p| p.name.eq_ignore_ascii_case(r))
                .ok_or_else(|| format!("{unit} has no routine {r}. It has: {}", places.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")))?;
            // Up to the next one, that begins in the line where this one ends.
            script::line_of(&code, place.range.start)..script::line_of(&code, place.range.end) + usize::from(place.range.end == code.len())
        }
    };
    let mut out = vec![format!("Script {} of {} — {}", file.name, projects(&session)[p].name, file.path.display())];
    if routine.is_none() {
        out.push(format!("Routines: {}", places.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    out.extend(code.lines().enumerate().map(|(i, l)| (i + 1, l)).filter(|(n, _)| lines.contains(n)).map(|(n, l)| format!("{n:4} {l}")));
    text(page(&out, given.skip()))
}

fn read_table(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let mut session = desk.look.session;
    let project = chosen(&session, given)?;
    let wanted = given.needed("table")?;
    let is_table = projects(&session).iter().enumerate().any(|(i, p)| project.is_none_or(|o| o == i) && p.files(ListKind::Tables).iter().any(|l| l.name.eq_ignore_ascii_case(wanted)));
    let of_database = projects(&session).iter().enumerate().filter(|(i, _)| project.is_none_or(|o| o == *i))
        .find_map(|(i, p)| p.extras.iter().filter(|x| x.kind == ExtraKind::Db).flat_map(|x| &x.entries).find(|e| e.name.eq_ignore_ascii_case(wanted)).and_then(|e| Some((i, e.name.clone(), e.file.clone()?))));
    if let Some((p, name, file)) = of_database.filter(|_| !is_table) {
        let mut out = vec![format!("Database table {name} of {} — {}", projects(&session)[p].name, file.display())];
        out.extend(tell_rows(&session.database(&file)?));
        return text(page(&out, given.skip()));
    }
    let (p, path, name) = {
        let (p, t) = listed(&session, project, ListKind::Tables, given.needed("table")?, "table")?;
        (p, t.path.clone(), t.name.clone())
    };
    let project = projects(&session)[p].name.clone();
    session.open_table(&path)?;
    let t = session.table(&path).ok_or("it cannot be read")?;
    let mut out = vec![format!("Table {name} of {project} — {}", path.display())];
    out.extend(tell_table(t));
    text(page(&out, given.skip()))
}

fn read_object(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = &desk.look.session;
    let project = chosen(session, given)?;
    let wanted = given.needed("object")?;
    let (p, name, file) = projects(session).iter().enumerate().filter(|(i, _)| project.is_none_or(|o| o == *i))
        .find_map(|(i, p)| p.extras.iter().filter(|x| x.kind == ExtraKind::Objects).flat_map(|x| &x.entries).find(|e| e.name.eq_ignore_ascii_case(wanted)).and_then(|e| Some((i, e.name.clone(), e.file.clone()?))))
        .ok_or_else(|| format!("there is no object {wanted}: suite_overview says what each project has"))?;
    let mut out = vec![format!("Object {name} of {} — {}", projects(session)[p].name, file.display())];
    out.extend(tell_object(&session.object(&file)?, given.is("all")));
    text(page(&out, given.skip()))
}

/// A stored control and what it has inside, each one with the place that leads to it: `1.0` is the first one inside of the second.
pub fn tell_object(kept: &crate::objects::Kept, all: bool) -> Vec<String> {
    fn walk(k: &crate::objects::Kept, place: &str, all: bool, out: &mut Vec<String>) {
        out.push(format!("{}{}", if place.is_empty() { String::new() } else { format!("{place}: ") }, if k.selected { k.name.clone() } else { format!("[{}]", k.name) }));
        out.extend(k.properties.iter().filter(|p| all || k.selected && p.selected).map(|p| {
            let said = format!("{} = {}", p.name, p.value.replace("\r\n", "\\n").replace('\n', "\\n"));
            if k.selected && p.selected { format!("    {said}") } else { format!("    [{said}]") }
        }));
        k.children.iter().enumerate().for_each(|(i, c)| walk(c, &if place.is_empty() { i.to_string() } else { format!("{place}.{i}") }, all, out));
    }
    let mut out = Vec::new();
    walk(kept, "", all, &mut out);
    let left = kept.count_of_properties() - kept.compared();
    if !all && left > 0 {
        out.push(format!("{left} more properties are not compared: all=true says them"));
    }
    out
}

pub fn tell_table(t: &crate::table::Table) -> Vec<String> {
    let mut out = vec![];
    if let Some(o) = &t.object {
        out.push(format!("Compared with {}{}", o.value, if t.partial { ", only its first rows" } else { "" }));
    }
    out.push(format!("Columns: {}", t.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(" | ")));
    out.extend(t.rows.iter().enumerate().map(|(i, row)| {
        format!("{i}: {}", row.iter().map(|c| if c.ignored { format!("[{}]", c.text) } else { c.text.clone() }).collect::<Vec<_>>().join(" | "))
    }));
    out
}

/// The rows of a database. How it is connected is not said: it may have a password.
fn tell_rows(t: &crate::dbtable::DbTable) -> Vec<String> {
    let mut out = vec![format!("From the {} {}", if t.query { "query" } else { "table" }, t.source)];
    if let Some(n) = t.only {
        out.push(format!("Only its first {n} rows are compared"));
    }
    out.push(format!("Columns: {}", t.columns.iter().map(|c| if c.key { format!("{} (key)", c.name) } else { c.name.clone() }).collect::<Vec<_>>().join(" | ")));
    out.extend(t.rows.iter().enumerate().map(|(i, r)| format!("{i}: {}", r.iter().map(|c| if c.sort == crate::dbtable::Sort::Null { "NULL" } else { c.text.as_str() }).collect::<Vec<_>>().join(" | "))));
    out
}

/// A program of TestedApps, and how it is opened.
pub fn tell_app(e: &Entry) -> String {
    let of = |i: usize| e.fields.get(i).map_or("", |f| f.value.as_str());
    let mut out = format!("{}: {}", e.name, e.whole.as_ref().map_or("", |f| f.value.as_str()));
    for (name, value) in [("parameters", of(apps::PARAMETERS)), ("in the folder", of(apps::WORK_FOLDER))] {
        if !value.is_empty() {
            out += &format!(", {name} {value}");
        }
    }
    out
}

/// Text in a page, with the pictures as they are.
fn read_file(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = &desk.look.session;
    let project = chosen(session, given)?;
    let name = given.needed("file")?;
    let kept = projects(session).iter().enumerate().filter(|(i, _)| project.is_none_or(|p| p == *i)).flat_map(|(_, p)| &p.extras).flat_map(|x| &x.entries).filter(|e| e.name.eq_ignore_ascii_case(name)).find_map(|e| e.file.clone());
    let file = match kept {
        Some(f) => f,
        // Next to what uses it: a test says the file of its data from its own folder.
        None if !Path::new(name).is_absolute() => {
            let own = |p: &Project| std::iter::once(&p.path).chain(p.lists.iter().map(|l| &l.1)).chain(p.keywords.iter().map(|k| &k.path)).chain(p.extras.iter().map(|x| &x.path)).filter_map(|f| f.parent().map(|d| d.join(name))).find(|f| f.is_file());
            projects(session).iter().enumerate().filter(|(i, _)| project.is_none_or(|p| p == *i)).find_map(|(_, p)| own(p)).ok_or_else(|| format!("there is no file {name} in Files, Regions nor next to the tests"))?
        }
        None => name.into(),
    };
    desk.near(&file)?;
    const MOST: u64 = 8 << 20;
    if file.metadata().is_ok_and(|m| m.len() > MOST) {
        return Err(format!("{} is too big to be read here", file.display()));
    }
    if has_extension(&file, "png") {
        return Ok(vec![Content::Picture(std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?)]);
    }
    let code = crate::xml::read_text(&file)?;
    if code.contains('\0') {
        return Err(format!("{} is not a text", file.display()));
    }
    let mut out = vec![file.display().to_string()];
    out.extend(code.lines().enumerate().map(|(i, l)| format!("{:4} {l}", i + 1)));
    text(page(&out, given.skip()))
}

/// Where something is inside of its file.
pub fn spot(s: &Spot) -> String {
    match s {
        Spot::Name => "its name".into(),
        Spot::Step(path, _) => format!("step {}", at(path)),
        Spot::Declared(true, i) => format!("variable {i}"),
        Spot::Declared(false, i) => format!("parameter {i}"),
        Spot::Line(n) => format!("line {n}"),
        Spot::Cell(row, column) => format!("row {row}, column {column}"),
        Spot::Control => "its control".into(),
        Spot::Item(path) => format!("entry {}", at(path)),
        Spot::Program(i) => format!("program {i}"),
    }
}

/// What a group of results is, with its project.
fn heading(session: &Session, project: usize, of: &Of, name: &str) -> String {
    let what = match of {
        Of::List(ListKind::Keywords, _) => "Test",
        Of::List(ListKind::Scripts, _) => "Script",
        Of::List(ListKind::Tables, _) => "Table",
        Of::Plan => "Plan of",
        Of::Programs(_) => "Applications:",
        Of::Regions(_) => "Pictures:",
        Of::Files(_) => "Files:",
        Of::Events(_) => "Events:",
        Of::Scenarios(..) => "Scenarios",
    };
    let project = projects(session).get(project).map_or("", |p| &p.name);
    if matches!(of, Of::Plan) { format!("Plan of {project}") } else { format!("{what} {name} ({project})") }
}

fn search(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = desk.look.session;
    let project = chosen(&session, given)?;
    let query = Query { text: given.needed("text")?.into(), whole: given.is("whole"), exact: given.is("exact") };
    let found = session.search(&query);
    let mut out = vec![];
    for g in found.groups.iter().filter(|g| project.is_none_or(|p| p == g.project)) {
        out.push(heading(&session, g.project, &g.of, &g.name));
        out.extend(g.hits.iter().map(|h| format!("  {}: {}", spot(&h.spot), h.text)));
    }
    if out.is_empty() {
        out.push("It is not there.".into());
    }
    if found.unread > 0 {
        out.push(format!("{} files could not be read.", found.unread));
    }
    if found.cut {
        out.push("There are more: look for something longer.".into());
    }
    text(page(&out, given.skip()))
}

fn check(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = desk.look.session;
    let project = chosen(&session, given)?;
    let sick = session.troubles();
    let (mut out, mut hidden, mut idle) = (vec![], 0, 0);
    for s in sick.iter().filter(|s| project.is_none_or(|p| p == s.project)) {
        if !s.runs && !given.is("unused") {
            idle += s.troubles.len();
            continue;
        }
        let shown: Vec<_> = s.troubles.iter().filter(|t| t.level == Level::Error || given.is("warnings")).collect();
        hidden += s.troubles.len() - shown.len();
        if shown.is_empty() {
            continue;
        }
        out.push(format!("{}{}", heading(&session, s.project, &s.of, &s.name), if s.runs { "" } else { " [nothing runs it]" }));
        for t in shown {
            let more = if t.more.is_empty() { String::new() } else { format!(" (and {} places more)", t.more.len()) };
            out.push(format!("  {}, {}: {}{more}", if t.level == Level::Error { "error" } else { "warning" }, spot(&t.spot), t.text));
        }
    }
    if out.is_empty() {
        out.push("Nothing is wrong.".into());
    }
    if hidden > 0 {
        out.push(format!("{hidden} warnings are not shown: warnings=true"));
    }
    if idle > 0 {
        out.push(format!("{idle} problems are in what nothing runs: unused=true"));
    }
    let suite = session.suite.as_ref().map(|s| s.path.clone()).unwrap_or_default();
    let file = project.map_or(suite, |p| projects(&session)[p].path.clone());
    out.extend(["".into(), if session.modified().is_empty() { "What the runner says:" } else { "What the runner says, of what is saved:" }.into()]);
    match runner::check(&session.settings, &file) {
        Ok(said) => out.extend(said.lines().filter(|l| !l.trim().is_empty()).map(Into::into)),
        Err(e) => out.push(format!("it could not be asked: {e}")),
    }
    text(page(&out, given.skip()))
}
