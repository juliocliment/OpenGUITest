//! Running the tests, following a run and finding out what failed in it. The runner does it, in the same way as for Studio: the runs of both are seen in both.

use super::suites::{chosen, entries, projects, step_path, told_line, told_step};
use super::tools::{Answer, Content, Desk, Given, PROJECT, SKIP, Tool, page, text};
use super::{Host, Level as May, Ran};
use crate::log::{self, Past};
use crate::runner::{self, End};
use crate::session::Session;
use crate::suite::{ListKind, Target};
use crate::trace::{Line, TestResult};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const RUN: (&str, &str, &str) = ("run", "string", "Which one: its name in runs. Without it, the last one");
const WAIT: (&str, &str, &str) = ("wait", "integer", "Seconds to wait for it to end before answering, 50 at most");
const PICTURES: (&str, &str, &str) = ("pictures", "boolean", "Also how the application was seen at the first errors");

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "run", title: n!("Run tests"), needs: May::Run, required: 0,
        takes: &[
            PROJECT,
            ("tests", "string[]", "Only these ones, by their name in the plan (Test, or Group / Test; also a whole Group), in the order of the plan. Or some that are not in the plan: a keyword test, or Unit.Routine. Without it, all the plan"),
            ("from", "string", "With only one test: the step where it begins, as 4/1. What the steps before calculated is not there"),
            ("to", "string", "With only one test: the last step that is done"),
            ("stop_at", "string[]", "Where it stops before doing it, to look at the values with debug: Test 4/1, or Unit:12 for a line of a script"),
            ("step_by_step", "boolean", "It stops at its first step, to go on with debug"),
            WAIT,
        ],
        call: run,
        about: "Runs the open suite, a project or some tests, in Studio, and says how it goes. What is not saved does not run. The tests do all that they say with the application, that is seen in the screen. The application has to be open, unless one of the tests opens it.",
    },
    Tool {
        name: "run_status", title: n!("Follow a run"), needs: May::Read, required: 0,
        takes: &[WAIT, ("after", "integer", "Also the messages of the log after that number; 0, all of them"), ("picture", "boolean", "Also how the application is seen now")], call: status,
        about: "The run in progress, whoever began it: test, action, results so far and errors. When the last one of Studio has ended, how it went.",
    },
    Tool {
        name: "run_stop", title: n!("Stop a run"), needs: May::Run, required: 0, takes: &[], call: stop,
        about: "Stops the run that you began. What the tests have opened stays open.",
    },
    Tool {
        name: "debug", title: n!("Go on step by step"), needs: May::Run, required: 0, call: debug,
        takes: &[
            ("do", "string", "over (this step), into (what it calls), out (of what was called), go (until the next stop) or pause (stop as soon as it can). Without it, only how it is"), ("to", "string", "Go on up to there: Test 4/1, or Unit:12"),
            ("stop_at", "string[]", "Other places where it stops, in the place of those of before"), ("eval", "string", "An expression or some code, that is done there. In DelphiScript, whatever the language of the project is: texts between single quotes, and + to join them"),
            ("set", "string", "The variable or parameter that gets value"), ("value", "string", "Its new value"),
        ],
        about: "A run of yours that is stopped: where it is, its values, and how it goes on. A run stops with stop_at or step_by_step of run, or with do=pause.",
    },
    Tool {
        name: "runs", title: n!("Runs of before"), needs: May::Read, required: 0, takes: &[SKIP], call: runs,
        about: "The runs of a suite and of its projects, the last one first, also those of Studio and of TestComplete.",
    },
    Tool {
        name: "failures", title: n!("What failed in a run"), needs: May::Read, required: 0, takes: &[RUN, PICTURES, SKIP], call: failures,
        about: "Each error of a run: its test, the step where it was and what that step says now, the messages just before and its picture.",
    },
    Tool {
        name: "read_log", title: n!("Read the log of a run"), needs: May::Read, required: 0,
        takes: &[RUN, ("test", "string", "Only that test. Without it, the tests of the run and how they went"), ("details", "boolean", "Also what each message has below, such as the whole name of its control"), PICTURES, SKIP], call: read_log,
        about: "The log of a run: its tests, or all the messages of one.",
    },
];

/// What the runner has to be told to run some tests.
fn wanted(session: &Session, project: Option<usize>, tests: &[&str]) -> Result<Vec<String>, String> {
    let all = projects(session);
    if let Some(p) = project.map(|p| &all[p]).filter(|p| !p.enabled) {
        return Err(format!("{} is disabled in the suite: its .mds can be run by itself", p.name));
    }
    let some: Vec<_> = all.iter().enumerate().filter(|(i, p)| p.enabled && project.is_none_or(|x| x == *i)).map(|x| x.1).collect();
    let mut homes: Vec<&str> = project.map(|p| all[p].name.as_str()).into_iter().collect();
    let (mut exact, mut items) = (vec![], vec![]);
    for t in tests {
        // In the plan: the whole name, a group, or only its last part.
        let mut found: Vec<(&str, String)> = vec![];
        for p in &some {
            let plan: Vec<String> = entries(p).into_iter().filter(|e| e.2).map(|e| e.0).collect();
            let low = t.to_lowercase();
            let whole = plan.iter().any(|n| n.to_lowercase() == low || n.to_lowercase().starts_with(&format!("{low} / ")));
            if whole {
                found.push((&p.name, t.to_string()));
            } else {
                found.extend(plan.iter().filter(|n| n.to_lowercase().ends_with(&format!(" / {low}"))).map(|n| (p.name.as_str(), n.clone())));
            }
        }
        if found.is_empty() {
            for p in &some {
                let routine = t.split_once('.').and_then(|(u, r)| Some((p.files(ListKind::Scripts).iter().find(|s| s.name.eq_ignore_ascii_case(u))?, r)));
                // One that is disabled in the plan may have another name there.
                let planned = || entries(p).into_iter().find(|e| e.0.eq_ignore_ascii_case(t)).and_then(|e| if let Some(Target::Keyword(k)) = p.target(e.1) { Some(k) } else { None });
                if let Some(k) = p.keyword(t).or_else(planned) {
                    items.push(format!("KeywordTests|{}", k.name));
                    found.push((&p.name, String::new()));
                } else if let Some((s, r)) = routine {
                    items.push(format!("Script|{}|{r}", s.name));
                    found.push((&p.name, String::new()));
                }
            }
        }
        match &found[..] {
            [] => return Err(format!("there is no test {t} in the enabled projects: suite_overview says those of each one")),
            [(home, name)] => {
                if !name.is_empty() {
                    exact.push(name.clone());
                }
                if !homes.contains(home) {
                    homes.push(home);
                }
            }
            more => return Err(format!("{t} is several tests: {}. Give project, or its whole name", more.iter().map(|(p, n)| if n.is_empty() { p.to_string() } else { format!("{n} of {p}") }).collect::<Vec<_>>().join(", "))),
        }
    }
    if !exact.is_empty() && !items.is_empty() {
        return Err("those of the plan and those that are not in it have to be run apart".into());
    }
    // The runner takes the names in each one of the projects.
    if homes.len() > 1 {
        return Err(format!("these tests are of several projects ({}): run them apart", homes.join(", ")));
    }
    let named = |option: &'static str, list: Vec<String>| list.into_iter().flat_map(move |v| [option.to_string(), v]);
    Ok(named("--project", homes.iter().map(|h| h.to_string()).collect()).chain(named("--exact", exact)).chain(named("--item", items)).collect())
}

fn run(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = &desk.look.session;
    let suite = session.suite.as_ref().ok_or("no suite is open")?;
    desk.reaches(&suite.path, true)?;
    let tests = given.list("tests");
    let mut options = wanted(session, chosen(session, given)?, &tests)?;
    for (name, option) in [("from", "--from"), ("to", "--to")] {
        if let Some(step) = given.text(name) {
            step_path(step)?;
            if tests.len() != 1 {
                return Err(format!("{name} is for only one test"));
            }
            options.extend([option.into(), step.into()]);
        }
    }
    let project = options.iter().position(|o| o == "--project").and_then(|i| projects(session).iter().position(|p| p.name == options[i + 1]));
    let title = match (project.map(|p| projects(session)[p].name.as_str()), &tests[..]) {
        (None, _) => suite.name.clone(),
        (Some(p), []) => format!("{p}, {}", suite.name),
        (Some(p), some) => format!("{}, {p}", some.join(", ")),
    };
    // The map belongs to whoever edits the suite: running does not change it. And what has to be run again, whoever asks for it knows what has to be open before.
    options.extend(["--keep-map", "--no-retry"].map(Into::into));
    options.extend(session.settings.agents.options.iter().cloned());
    let mut first = vec![stops(&given.list("stop_at"))?];
    if given.is("step_by_step") {
        first.push("pause".into());
    }
    desk.host.run(options, project, title, first)?;
    told(desk.host, given.number("wait").unwrap_or(20), None, false, true)
}

fn status(desk: Desk, given: &Given) -> Answer {
    told(desk.host, given.number("wait").unwrap_or(0), given.number("after"), given.is("picture"), false)
}

/// Waits for the end of the run, if it is asked for, and tells how it goes. `own_only`: that of Studio, that has just begun, and not the one that may be in its way.
fn told(host: &dyn Host, wait: u64, after: Option<u64>, picture: bool, own_only: bool) -> Answer {
    // Less than what the programs of the agents wait for a tool.
    let until = Instant::now() + Duration::from_secs(wait.min(50));
    let (port, own) = loop {
        let (port, own) = host.ran()?;
        if own_only && let Some((own, end)) = own.as_ref().and_then(|r| Some((r, r.end.as_ref()?))) {
            return ending(own, end);
        }
        let live = now(port);
        let runs = own.as_ref().is_some_and(|r| r.end.is_none()) || live.is_some();
        if !runs || Instant::now() >= until || live.is_some_and(|v| v["paused"].is_object()) {
            break (port, own);
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let Some(v) = now(port) else {
        return match own {
            None => text("Nothing is running."),
            Some(own) => match &own.end {
                Some(end) => ending(&own, end),
                None if own.begun => text("Between two tests: run_status in some seconds."),
                None => text("It is starting: run_status in some seconds."),
            },
        };
    };
    let mut out = vec![live(&v)];
    // What went wrong, and all the rest from where it was left.
    let errors = runner::told(port, "/log?level=error").map(|l| messages(&l)).unwrap_or_default();
    if !errors.is_empty() {
        out.push(format!("Errors so far:\n{}", page(&errors, errors.len().saturating_sub(20)).trim_end()));
    }
    if let Some(l) = after.and_then(|n| runner::told(port, &format!("/log?after={n}"))) {
        let all = messages(&l);
        out.push(format!("Messages, up to {}:\n{}", l["last"], if all.is_empty() { "none".into() } else { page(&all, all.len().saturating_sub(200)) }));
    }
    let mut out = vec![Content::Text(out.join("\n"))];
    if picture {
        out.push(runner::picture_file(port).map_or_else(|| Content::Text("The application has no windows now.".into()), Content::Picture));
    }
    Ok(out)
}

/// How the run in progress is, if there is one.
fn now(port: u16) -> Option<Value> {
    runner::told(port, "/status").filter(|v| v["ended"] != true)
}

fn live(v: &Value) -> String {
    let said = |k: &str| v[k].as_str().unwrap_or("");
    let seconds = |k: &str| v[k].as_f64().unwrap_or(0.0);
    let mut out = format!(
        "Running {}, test {} of {}: {} ({:.0} s of {:.0} in all)\nNow, for {:.0} s: {}\nSo far: {} right, {} with errors",
        said("suite"), v["number"], v["total"], said("test"), seconds("test_seconds"), seconds("total_seconds"), seconds("action_seconds"), said("action"), v["passed"], v["failed"]
    );
    let failed: Vec<&str> = v["finished"].as_array().into_iter().flatten().filter(|f| f["errors"] != 0).filter_map(|f| f["test"].as_str()).collect();
    if !failed.is_empty() {
        out += &format!(": {}", failed.join(", "));
    }
    if v["held"] == true {
        out += "\nIt is paused in its window: the person has to let it go on";
    }
    if v["paused"].is_object() {
        out += &halt(&v["paused"]);
    }
    if let Some(pid) = v["app_pid"].as_u64().filter(|p| *p != 0) {
        out += &format!("\nApplication: {}, process {pid}", said("app"));
    }
    out
}

/// Where a run is stopped, and what there is.
fn halt(p: &Value) -> String {
    let said = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let list = |k: &str| p[k].as_array().map(Vec::as_slice).unwrap_or_default();
    let place = |h: &Value| match h["step"].as_array() {
        Some(at) => format!("{} {}", said(h, "test"), at.iter().map(Value::to_string).collect::<Vec<_>>().join("/")),
        None => format!("{}, line {}", said(h, "routine"), h["line"]),
    };
    let mut out = format!("\nIt is stopped before {}. debug goes on", list("stack").iter().map(place).collect::<Vec<_>>().join(" > "));
    for v in list("values") {
        let value: String = said(v, "value").chars().take(300).collect();
        out += &format!("\n  {} {} ({}) = {value}", said(v, "scope"), said(v, "name"), said(v, "type"));
    }
    out
}

/// A place where a run stops, as the runner takes it: `Test 4/1` or `Unit:12`.
fn stop_place(text: &str) -> Result<String, String> {
    let wrong = || format!("{text} is not a place to stop: Test 4/1, or Unit:12");
    let named = |n: &str| Some(n.trim().to_string()).filter(|n| !n.is_empty() && !n.contains(['|', '\t', '\n'])).ok_or_else(wrong);
    if let Some((unit, line)) = text.rsplit_once(':') {
        return Ok(format!("line|{}|{}", named(unit)?, line.trim().parse::<u32>().map_err(|_| wrong())?));
    }
    let (test, step) = text.trim().rsplit_once(' ').ok_or_else(wrong)?;
    step_path(step).map_err(|_| wrong())?;
    // The runner knows it by its own name, without its groups.
    Ok(format!("step|{}|{step}", named(test.rsplit(" / ").next().unwrap_or(test))?))
}

fn stops(all: &[&str]) -> Result<String, String> {
    Ok(std::iter::once(Ok("breaks".to_string())).chain(all.iter().map(|t| stop_place(t))).collect::<Result<Vec<_>, _>>()?.join("\t"))
}

fn debug(desk: Desk, given: &Given) -> Answer {
    let (port, own) = desk.host.ran()?;
    if !own.is_some_and(|r| r.end.is_none() && r.agent) {
        return Err("no run that an agent began is in progress".into());
    }
    let paused = || now(port).map(|v| v["paused"].clone()).filter(Value::is_object);
    let escaped = |t: &str| t.replace('\\', "\\\\").replace('\t', "\\t").replace("\r\n", "\\n").replace('\n', "\\n");
    if given.value("stop_at").is_array() {
        desk.host.tell(stops(&given.list("stop_at"))?)?;
    }
    let how = match (given.text("do"), given.text("to")) {
        (_, Some(to)) => Some(format!("to\t{}", stop_place(to)?)),
        (Some(d @ ("over" | "into" | "out" | "go" | "pause")), None) => Some(d.to_string()),
        (Some(d), None) => return Err(format!("{d} is not one of over, into, out, go or pause")),
        (None, None) => None,
    };
    let halted = paused();
    if halted.is_none() && how.as_deref() != Some("pause") {
        return Err("it is not stopped now: do=pause stops it, and run_status says how it goes".into());
    }
    let mut out = vec![];
    // First what is asked there, and then it goes on.
    for (order, asked) in [
        given.text("set").map(|n| {
            let scope = halted.iter().flat_map(|h| h["values"].as_array()).flatten().find(|v| v["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(n))).and_then(|v| v["scope"].as_str()).unwrap_or("variable");
            (format!("set\t{scope}\t{n}\t{}", escaped(given.raw("value"))), false)
        }),
        given.text("eval").map(|c| (format!("eval\t{}", escaped(c)), true)),
    ].into_iter().flatten() {
        let before = paused().map(|p| p["answer"].clone());
        desk.host.tell(order)?;
        // The same question may have the same answer: then nothing changes.
        let until = Instant::now() + Duration::from_secs(if asked { 30 } else { 2 });
        let begun = Instant::now();
        let mut last = Value::Null;
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
            let Some(p) = paused() else { continue };
            last = p["answer"].clone();
            let same = Some(&last) == before.as_ref();
            if !last.is_null() && (!same || begun.elapsed() > Duration::from_secs(2)) {
                break;
            }
        }
        if !last.is_null() && (asked || last["error"] == true) {
            out.push(format!("{}{}", if last["error"] == true { "Error: " } else { "= " }, last["said"].as_str().unwrap_or("")));
        }
    }
    if let Some(how) = how {
        let turn = paused().map(|p| p["turn"].clone());
        desk.host.tell(how)?;
        // A step may take long: then it is followed as any run.
        let until = Instant::now() + Duration::from_secs(40);
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
            let ended = desk.host.ran()?.1.is_none_or(|r| r.end.is_some());
            if ended || paused().is_some_and(|p| Some(&p["turn"]) != turn.as_ref()) {
                break;
            }
        }
    }
    let Answer::Ok(more) = told(desk.host, 0, None, false, false) else { return told(desk.host, 0, None, false, false) };
    let mut all: Vec<Content> = out.into_iter().map(Content::Text).collect();
    all.extend(more);
    Ok(all)
}

fn messages(l: &Value) -> Vec<String> {
    l["messages"].as_array().into_iter().flatten().map(|m| {
        let said = |k: &str| m[k].as_str().unwrap_or("");
        let steps: Vec<String> = m["steps"].as_array().into_iter().flatten().map(|s| {
            let at: Vec<String> = s["step"].as_array().into_iter().flatten().map(Value::to_string).collect();
            format!("{} {}", s["test"].as_str().unwrap_or(""), at.join("/"))
        }).collect();
        let place = if steps.is_empty() { String::new() } else { format!("  (step {})", steps.join(" > ")) };
        format!("{} [{}] {}: {}{place}", m["number"], said("test"), said("level"), said("text"))
    }).collect()
}

/// How a run that began in Studio ended.
fn ending(own: &Ran, end: &End) -> Answer {
    let name = own.results.file_name().unwrap_or_default().to_string_lossy();
    match end {
        End::Busy(why) => Err(format!("it has not run, because there is another run: {why}")),
        // Its last lines say why it could not.
        End::Failed(why) => Err(format!("{} could not run: {why}\n{}", own.title, own.output[own.output.len().saturating_sub(15)..].join("\n"))),
        End::Stopped => text(format!("{} was stopped.", own.title)),
        End::Done(right) => {
            let tests = log::tests(&own.results).map_err(|e| format!("it ended, but its results cannot be read: {e}"))?;
            let mut out = vec![format!("{} has ended, {}. Run {name} of {}", own.title, if *right { "without errors" } else { "with errors" }, own.suite.display())];
            out.extend(summary(&own.results, &tests));
            if !right {
                out.push("failures says what each error was.".into());
            }
            text(page(&out, 0))
        }
    }
}

/// The tests of a run, in a line each one.
fn summary(folder: &Path, tests: &[TestResult]) -> Vec<String> {
    tests.iter().zip(log::again(folder, tests)).map(|(t, again)| {
        let how = match t.errors().len() {
            _ if t.skipped => "not run".into(),
            0 => "right".into(),
            1 => "1 error".to_string(),
            n => format!("{n} errors"),
        };
        let again = again.map(|a| if a.good { "; right when it was repeated: it is unstable" } else { "; it failed again when it was repeated" }).unwrap_or("");
        format!("  {} · {}: {how}, {:.1} s{again}", t.project, t.name, t.seconds)
    }).collect()
}

fn stop(desk: Desk, _: &Given) -> Answer {
    match desk.host.ran()?.1 {
        Some(own) if own.end.is_none() && own.agent => {
            desk.host.stop()?;
            // It ends by itself, and writes what it had done.
            let until = Instant::now() + Duration::from_secs(20);
            while Instant::now() < until && desk.host.ran()?.1.is_some_and(|r| r.end.is_none()) {
                std::thread::sleep(Duration::from_millis(100));
            }
            let ended = desk.host.ran()?.1.is_none_or(|r| r.end.is_some());
            text(if ended { format!("{} is stopped.", own.title) } else { format!("{} is ending: run_status says when it has. Another run_stop closes it at once, without its log.", own.title) })
        }
        _ => Err("no run that an agent began is in progress. That of a person is only stopped by them".into()),
    }
}

/// All the runs that belong to a suite.
fn past(session: &Session) -> Vec<Past> {
    let Some(suite) = &session.suite else { return vec![] };
    let files: Vec<&Path> = suite.projects.iter().map(|p| p.path.as_path()).collect();
    log::all_runs(&suite.path.with_file_name("Log"), &suite.path, &files)
}

fn name_of(p: &Past) -> String {
    p.folder.file_name().unwrap_or_default().to_string_lossy().into()
}

/// The one that is given, or the last one.
fn one(desk: Desk, given: &Given) -> Result<(Session, Past), String> {
    desk.has_suite()?;
    let session = desk.look.session;
    let mut all = past(&session);
    let at = match given.text("run") {
        Some(name) => all.iter().position(|p| name_of(p).eq_ignore_ascii_case(name)).ok_or_else(|| format!("there is no run {name}: runs says which ones there are"))?,
        None if all.is_empty() => return Err("this suite has not been run yet".into()),
        None => 0,
    };
    Ok((session, all.swap_remove(at)))
}

fn heading(p: &Past) -> String {
    let of = p.of_project().unwrap_or(&p.suite);
    let skipped = if p.skipped > 0 { format!(", {} not run", p.skipped) } else { String::new() };
    format!("{}  {of}, {}: {} tests, {} with errors{skipped}{}", name_of(p), p.when(), p.tests, p.failed, if p.testcomplete { ", of TestComplete" } else { "" })
}

fn runs(desk: Desk, given: &Given) -> Answer {
    desk.has_suite()?;
    let session = desk.look.session;
    let all: Vec<String> = past(&session).iter().map(heading).collect();
    if all.is_empty() {
        return text("This suite has not been run yet.");
    }
    text(page(&all, given.skip()))
}

fn message(l: &Line) -> String {
    format!("{:8.2} {}{}: {}", l.seconds, "  ".repeat(l.depth), l.level.to_lowercase(), l.text.replace("\r\n", "\n").replace('\n', "\n           "))
}

/// The pictures of some messages, the first ones: each one takes room from the agent.
fn pictures<'a>(folder: &Path, lines: impl Iterator<Item = &'a Line>) -> Vec<Content> {
    const MOST: usize = 3;
    const BIGGEST: u64 = 4 << 20;
    // What a log says is not a reason to read any file.
    let home = std::fs::canonicalize(folder).ok();
    let mut seen: Vec<PathBuf> = vec![];
    for f in lines.filter_map(|l| l.picture.as_ref()).filter_map(|p| std::fs::canonicalize(folder.join(p)).ok()) {
        if home.as_ref().is_some_and(|h| f.starts_with(h)) && !seen.contains(&f) && f.metadata().is_ok_and(|m| m.len() <= BIGGEST) {
            seen.push(f);
        }
    }
    seen.iter().take(MOST).filter_map(|f| std::fs::read(f).ok()).filter(|b| b.starts_with(b"\x89PNG")).map(Content::Picture).collect()
}

fn failures(desk: Desk, given: &Given) -> Answer {
    /// How many messages before an error are told.
    const BEFORE: usize = 3;
    let (session, p) = one(desk, given)?;
    let tests = log::tests(&p.folder)?;
    let mut out = vec![heading(&p)];
    for t in tests.iter().filter(|t| !t.errors().is_empty()) {
        out.push(format!("── {} · {}: {} errors", t.project, t.name, t.errors().len()));
        let mut from = 0;
        for i in t.errors() {
            let l = &t.log[i];
            // Those that have not been told with the one before.
            out.extend(t.log[from.max(i.saturating_sub(BEFORE))..i].iter().filter(|l| l.level != "Error").map(|l| message(&Line { text: l.text.lines().next().unwrap_or("").into(), ..l.clone() })));
            from = i + 1;
            out.push(message(l));
            if let Some((test, path)) = &l.step {
                let said = told_step(&session, &t.project, test, path).map(|s| format!(": {s}")).unwrap_or_default();
                out.push(format!("           at step {} of {test}{said}", super::suites::at(path)));
            }
            if let Some(said) = l.code.as_ref().and_then(|(key, line)| told_line(&session, &t.project, key, *line)) {
                out.push(format!("           at {said}"));
            }
            if let Some(shot) = &l.picture {
                out.push(format!("           picture: {}", p.folder.join(shot).display()));
            }
        }
    }
    let skipped: Vec<String> = tests.iter().filter(|t| t.skipped).map(|t| format!("{} · {}", t.project, t.name)).collect();
    let last = tests.iter().rfind(|t| !t.skipped && !t.errors().is_empty());
    if out.len() == 1 {
        out.push("No test had errors.".into());
    }
    if !skipped.is_empty() {
        out.push(format!("Not run: {}", skipped.join(", ")));
        if let Some(t) = last {
            out.push(format!("The last one with errors was {} · {}. What stops the others is On error, of the test in the plan, of its project or of the suite; a limit of time; or somebody. read_log of it says how it ended.", t.project, t.name));
        }
    }
    let mut all = vec![Content::Text(page(&out, given.skip()))];
    if given.is("pictures") {
        all.extend(pictures(&p.folder, tests.iter().flat_map(|t| &t.log).filter(|l| l.level == "Error")));
    }
    Ok(all)
}

fn read_log(desk: Desk, given: &Given) -> Answer {
    let (_, p) = one(desk, given)?;
    let tests = log::tests(&p.folder)?;
    let mut out = vec![heading(&p)];
    let Some(name) = given.text("test") else {
        out.extend(summary(&p.folder, &tests));
        return text(page(&out, given.skip()));
    };
    let low = name.to_lowercase();
    let found: Vec<&TestResult> = tests.iter().filter(|t| t.name.to_lowercase() == low || t.name.to_lowercase().ends_with(&format!(" / {low}"))).collect();
    if found.is_empty() {
        return Err(format!("{name} is not in that run. There are: {}", tests.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    for t in &found {
        out.push(format!("── {} · {}{}", t.project, t.name, if t.skipped { ": not run" } else { "" }));
        out.extend(t.log.iter().map(|l| match l.text.split_once("\n\n") {
            // That of an error may say why.
            Some((said, _)) if !given.is("details") && l.level != "Error" => message(&Line { text: said.into(), ..l.clone() }),
            _ => message(l),
        }));
    }
    let mut all = vec![Content::Text(page(&out, given.skip()))];
    if given.is("pictures") {
        all.extend(pictures(&p.folder, found.iter().flat_map(|t| &t.log)));
    }
    Ok(all)
}
