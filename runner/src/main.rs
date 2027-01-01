//! Runs TestComplete suites against the program without TestComplete or TestExecute.
// The program is called as the product.
#![allow(non_snake_case)]

extern crate alloc;

mod absent;
mod again;
mod agent;
mod api;
mod apart;
mod app;
mod aq;
mod atl;
mod binary;
mod chakra;
mod classes;
mod clr;
mod clipboard;
mod backtrack;
mod check;
mod com;
mod compat;
mod data;
mod databases;
mod dataset;
mod dates;
mod debug;
mod engine;
mod events;
mod export;
mod steps;
mod snapshot;
mod objects;
mod stack;
mod storage;
mod stores;
mod tested;
mod timers;
mod workbook;
mod xmlcheck;
mod filling;
mod format;
mod guard;
mod hold;
mod host;
mod inspect;
mod java;
mod jvm;
mod kept;
mod keyword;
mod limit;
mod listed;
mod overlay;
mod machine;
mod library;
mod native;
mod net;
mod page;
mod packer;
mod parts;
mod pictures;
mod alike;
mod images;
mod ocr;
mod pdf;
mod pixels;
mod plan;
mod process;
mod python;
mod regexpr;
mod project;
mod record;
mod report;
mod runtime;
mod screen;
mod secret;
mod settings;
mod shots;
mod spreadsheet;
mod status;
mod tclog;
#[cfg(test)]
mod tests;
mod said;
mod scenarios;
mod turn;
mod uia;
mod value;
mod wmi;

use openguitest_formats::syntax;
use project::{Project, SuiteItem, Target, load_suite};
use report::{Level, Log};
use runtime::{Config, Runtime};
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
use value::{Flow, Res, Value, fail};

const HELP: &str = "\
Usage: OpenGUITestRunner, and:
  check <suite.pjs | project.mds>...      Reads everything and says what is missing, without opening the program
  list  <suite.pjs | project.mds>         Tests that would run, in order
  run   <suite.pjs | project.mds>         Runs the tests, and nothing else
  open  <project.mds> <program>           Opens a program of TestedApps
  convert <suite.pjs | project.mds> <folder>  Copies to a new folder a suite of an older TestComplete, in the format of now, and says what
                                                 it could not convert and what is missing. The original does not change
  logs  <suite.pjs | project.mds>...      Puts again its runs in the list of TestComplete, that may have lost them
  export <folder of a run> <file>         Takes a run to another format, by the ending of the file: html (all in one file), pdf,
                                                 mht, htmlx, tclogx, xml (JUnit) or txt
  tree  <process> [--all]                 Controls of an open program (with --all, the hidden ones too)
  try   <project.mds> <process> <code>...  Runs loose DelphiScript in an open program
  inspect <process>                       For other programs: controls and properties, in JSON lines
  calls <process>                         What a program that does not answer is doing
  java <process>                          Which Java a program uses, and what its windows are made with
  python [python.exe]                     Which Python runs the scripts of Python, and its version
  syntax <js | sj | svb | py | scs | scpp> Says what is not right in the script that it reads, without running it

The program is opened by the tests, if they say so, or by whoever runs them: a test that needs it and does not find it fails.
A suite can be given only by its name: it is looked for around the current folder, or in --suites.

What runs:
  --suites <folder>     Where to look for a suite when only its name is given, instead of around the current folder
  --project <name>      Only that project of the suite (it can be repeated)
  --test <text>         Only the tests whose name contains it (it can be repeated)
  --exact <name>        Only that test, or those of that group, by its whole name (\"Group / Test\")
  --skip <text>         Without the tests whose name contains it (it can be repeated)
  --whole <text>        The projects whose name contains it run whole even with --test (it can be repeated)
  --item <path>         Instead of the plan of the project, that test, that routine or those scenarios: \"KeywordTests|Name\",
                        \"Script|Unit|Routine\", \"Scenarios|Feature\" or \"Scenarios|Feature|Name\". With their parameters at their defaults (it can be repeated)
  --tags <expression>   Instead of the plan of the project, the tests and the routines with those tags:
                        \"@fast and not (@web or @slow)\"
  --variable <n=value>  Value of a variable of the projects during the run: user=john. If they do not have it, they do during
                        the run (it can be repeated)
  --suite-variable <n=value>  The same, of the suite
  --from <step>         Begins a test at that step, as 4/1 (the 1 inside the 4, counting from 0), without looking at the
                        conditions of those that contain it. Only one test has to be chosen, with --project and --exact
  --to <step>           Ends the test at that step, included
  --attach <process>    The program that is used, when several are open with the same name
  --debug               Stops where it is told, through the standard input, and lets go step by step and see and change the
                        values. The editor uses it; its orders are in runner/src/debug.rs
  --no-retry            Does not run them again (default)
  --retry               At the end runs again the tests with errors, with what opened the program, and says which
                        ones are unstable

How:
  --settings <whose>    Settings that are followed: project (default), those of each project and its suite, as TestComplete:
                        when something fails, pause between actions and windows that are unexpected or in the way; own,
                        without pauses and without closing any window
  --on-error <what>     Instead of what each project says, at the first error: suite stops the whole run; project skips the
                        rest of its project; test leaves only that test; continue stops nothing
  --close-windows       When a test fails, closes the windows that it leaves open, so that they are not in the way of the next
  --keep-windows        Leaves them as they are (default)
  --fill-map            At the end of each project, adds to its map of names the controls that the tests have used and were not
                        there (default)
  --keep-map            Does not change the maps of names
  --any-scale           A picture of the image repository that is not on the screen is looked for as it would be with another
                        scale of Windows, 100 to 200 % (default)
  --same-scale          Only as it was taken, as TestComplete
  --heal                A control that is not as the map of names says is looked for by what is most like it, with a warning
  --no-heal             It is not (default)
  --max-test <minutes>  Longest time for a test; after it, it fails and the next one runs (0, without limit, default)
  --max-run <seconds>   Longest time for the whole run; after it, the test in progress fails and nothing else runs (0, without
                        limit, default)
  --wait <seconds>      Longest wait for each control, instead of the one of each project (10 in those that do not say it)
  --python <file>       The python.exe that runs the scripts of Python. Without it, the last one that is installed
  --java <folder>       The Java, 8 or later, that has the classes of JavaClasses. Without it, that of JAVA_HOME, the one that
                        is installed or that of the PATH
  --patience <times>    Multiplies the waits in slow computers, like a node of Jenkins (1; for example, 3)
  --pace <ms>           The least that each click, key or order lasts, so that it can be seen (400). What the program takes
                        counts: a slow one does not wait for anything else. 0, as fast as it can. Not for --input physical
  --input <mode>        direct (default): sends the clicks and the keys to the program, and the computer is free.
                        physical: uses the real mouse and keyboard. The computer cannot be touched: moving the mouse, or the
                        Pause key, stops the run
  --cpu <percentage>    Leaves the program only that part of a core, to imitate a slow computer

Results:
  --results <folder>    Where to leave them (by default, in the Log folder of the suite, or of the project when only one
                        runs; one for each run)
  --formats <list>      Which ones: tclog (in the Log folder of the suite, as TestComplete), log, html, junit, tclogx, htmlx,
                        testexecute (the last two) or all, separated by commas (default, tclog,html,junit)
  --export-log <file>   Also the log as TestExecute gives it: .tclogx, .htmlx or .mht (it can be repeated)
  --export-summary <file>
                        Also a short summary in JUnit, as that of /ExportSummary of TestComplete: each project, its tests and
                        their errors
  --no-summary          Without its summary in the exported .htmlx or .mht
  --pictures <when>     Pictures of the program: errors (default), the first ones of each test; log, in everything that is
                        written in it; steps, also before each click, key or text
  --window <where>      Status window: top-right, top-left, bottom-right, bottom-left, x,y or no.
                        With Ctrl pressed it can be dragged, and it stays there for the next time
  --quiet               Without the status window (for Jenkins)

To leave alone the computer of whoever runs them. Nothing of this is done unless it is asked for:
  --printers <list>     The program only prints in those printers, separated by commas: what it sends to another goes to the last
  --hold-documents      The documents and the pages that the program opens with other programs are written down, without opening them
  --files <folder>      What the tests write out of the folder of the program goes to this one
  --only-local          The tests do not reach databases nor services of other computers

When there is another run:
  --no-wait             Does not wait for its turn: ends with the code 3
  --calm <seconds>      With --no-wait, only begins if there is none during that time

Ends with 0 when everything goes well, 1 when a test fails, 2 when it could not run and 3 when there was another run.
What the command line says goes first; then, conf\\runner.ini, next to the program; and then, the default.
";

/// Options without a value.
pub const FLAGS: [&str; 16] = ["--debug", "--close-windows", "--keep-windows", "--quiet", "--no-wait", "--retry", "--no-retry", "--hold-documents", "--only-local", "--fill-map", "--keep-map", "--no-summary", "--any-scale", "--same-scale", "--heal", "--no-heal"];

#[derive(Default)]
struct Options {
    files: Vec<PathBuf>,
    suites: Option<String>,
    projects: Vec<String>,
    tests: Vec<String>,
    whole: Vec<String>,
    exact: Vec<String>,
    export: Vec<PathBuf>,
    /// Where the summary in JUnit goes, and whether the exported logs go without theirs.
    summary: Vec<PathBuf>,
    no_summary: bool,
    skip: Vec<String>,
    /// Tests and routines that are not in the plan, by their path.
    items: Vec<String>,
    tags: Option<openguitest_formats::tags::Wanted>,
    variables: Vec<(String, String)>,
    suite_variables: Vec<(String, String)>,
    /// Without saying it, next to the suite.
    results: Option<PathBuf>,
    wait: Option<Duration>,
    /// `None`: what the settings say.
    on_error: Option<settings::OnError>,
    formats: Option<settings::Formats>,
    pictures: Option<settings::Pictures>,
    follow: Option<settings::Follow>,
    longest: Option<u64>,
    whole_run: Option<u64>,
    python: Option<String>,
    java: Option<String>,
    patience: Option<f64>,
    pace: Option<std::time::Duration>,
    physical: Option<bool>,
    processor: Option<u32>,
    place: Option<settings::Place>,
    quiet: bool,
    no_wait: bool,
    calm: u64,
    retry: bool,
    no_retry: bool,
    close_windows: bool,
    keep_windows: bool,
    fill_map: bool,
    keep_map: bool,
    any_scale: bool,
    same_scale: bool,
    heal: bool,
    no_heal: bool,
    printers: Option<Vec<String>>,
    hold_documents: bool,
    work: Option<PathBuf>,
    only_local: bool,
    attach: Option<u32>,
    debug: bool,
    from: Vec<usize>,
    to: Vec<usize>,
}

/// `4/1`: the step 1 inside the step 4, from 0, as the report gives them.
fn parse_step(text: &str) -> Result<Vec<usize>, String> {
    text.split('/').map(|n| n.trim().parse().map_err(|_| format!("'{text}' is not the position of a step, such as 4/1"))).collect()
}

fn shown_step(at: &[usize]) -> String {
    at.iter().map(usize::to_string).collect::<Vec<_>>().join("/")
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut o = Options::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            // Whole and with the bars of Windows: the tests give it to dialogs and to other programs. One without extension is a name to look for.
            let file = PathBuf::from(a);
            o.files.push(if file.extension().is_some() { std::path::absolute(&file).unwrap_or(file) } else { file });
            continue;
        }
        // Each one is in the help.
        if !HELP.lines().any(|l| l.trim_start().split(' ').next() == Some(a)) {
            return Err(format!("unknown option {a}"));
        }
        if let Some(i) = FLAGS.iter().position(|f| f == a) {
            *[&mut o.debug, &mut o.close_windows, &mut o.keep_windows, &mut o.quiet, &mut o.no_wait, &mut o.retry, &mut o.no_retry, &mut o.hold_documents, &mut o.only_local, &mut o.fill_map, &mut o.keep_map, &mut o.no_summary, &mut o.any_scale, &mut o.same_scale, &mut o.heal, &mut o.no_heal][i] = true;
            continue;
        }
        let v = it.next().ok_or(format!("the value of {a} is missing"))?;
        match a.as_str() {
            "--attach" => o.attach = Some(v.parse().map_err(|_| "--attach needs the number of the process".to_string())?),
            "--from" => o.from = parse_step(v)?,
            "--to" => o.to = parse_step(v)?,
            "--suites" => o.suites = Some(v.clone()),
            "--printers" => o.printers = Some(settings::parse_list(v)),
            "--files" => o.work = settings::parse_folder(v)?,
            "--project" => o.projects.push(v.to_lowercase()),
            "--test" => o.tests.push(v.to_lowercase()),
            "--exact" => o.exact.push(v.to_lowercase()),
            "--export-log" => o.export.push(v.into()),
            "--export-summary" => o.summary.push(v.into()),
            "--whole" => o.whole.push(v.to_lowercase()),
            "--skip" => o.skip.push(v.to_lowercase()),
            "--item" => o.items.push(v.clone()),
            "--tags" => o.tags = Some(openguitest_formats::tags::Wanted::read(v)?),
            "--variable" => o.variables.push(project::given_variable(v)?),
            "--suite-variable" => o.suite_variables.push(project::given_variable(v)?),
            "--results" => o.results = Some(v.into()),
            "--window" => o.place = Some(v.parse()?),
            "--calm" => o.calm = v.parse().map_err(|_| "--calm needs the seconds".to_string())?,
            "--input" => o.physical = Some(settings::parse_input(v)?),
            "--python" => o.python = Some(v.clone()),
            "--java" => o.java = Some(v.clone()),
            "--patience" => o.patience = Some(settings::parse_patience(v)?),
            "--pace" => o.pace = Some(settings::parse_pace(v)?),
            "--cpu" => o.processor = Some(v.parse().ok().filter(|n| (5..=100).contains(n)).ok_or("--cpu needs a number between 5 and 100")?),
            "--max-test" => o.longest = Some(v.parse().map_err(|_| "--max-test needs the minutes".to_string())?),
            "--max-run" => o.whole_run = Some(v.parse().map_err(|_| "--max-run needs the seconds".to_string())?),
            "--formats" => o.formats = Some(v.parse()?),
            "--settings" => o.follow = Some(v.parse()?),
            "--pictures" => o.pictures = Some(v.parse()?),
            "--on-error" => o.on_error = Some(v.parse()?),
            "--wait" => o.wait = Some(settings::parse_wait(&v)?),
            _ => return Err(format!("unknown option {a}")),
        }
    }
    if o.files.is_empty() {
        return Err("the suite or the project is missing".into());
    }
    if o.files.iter().any(|f| f.extension().is_none()) {
        let folder = o.suites.clone().map_or_else(|| settings::Settings::load().map(|s| s.suites), |s| Ok(Some(s)))?;
        let folder = folder.map(|f| settings::expanded(&f));
        for f in o.files.iter_mut().filter(|f| f.extension().is_none()) {
            *f = match &folder {
                Some(folder) => suite_named(f, folder)?,
                None => suite_around(f, &std::env::current_dir().map_err(|e| e.to_string())?)?,
            };
        }
    }
    // The current folder is going to be that of each project.
    let here = o.files.iter_mut().chain(&mut o.export).chain(&mut o.summary).chain(o.results.iter_mut()).chain(o.work.iter_mut());
    for f in here {
        *f = std::path::absolute(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok(o)
}

/// The suite of that name, around the folder from which it is run.
fn suite_around(name: &Path, from: &Path) -> Result<PathBuf, String> {
    let same = |p: &PathBuf| p.file_stem().is_some_and(|s| s.eq_ignore_ascii_case(name.as_os_str()));
    openguitest_formats::around::suites_from(from).into_iter().find(same).ok_or_else(|| format!("the suite {} was not found near {}: give its file, or say where to look for it with --suites", name.display(), from.display()))
}

/// The suite of that name, in the folder of the suites.
fn suite_named(name: &Path, suites: &Path) -> Result<PathBuf, String> {
    let folder = suites.join(name);
    let mut found: Vec<_> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pjs"))).collect();
    found.sort();
    found.into_iter().next().ok_or_else(|| format!("the suite {} was not found in {}", name.display(), folder.display()))
}

/// The settings of a run: what the order says goes before what the file says.
fn settings_of(o: &Options) -> Result<settings::Settings, String> {
    let mut s = settings::Settings::load()?;
    s.python = o.python.clone().or(s.python.take());
    s.java = o.java.clone().or(s.java.take());
    s.patience = o.patience.unwrap_or(s.patience);
    s.pace = o.pace.unwrap_or(s.pace);
    s.processor = o.processor;
    s.close_windows = o.close_windows || s.close_windows && !o.keep_windows;
    s.fill_map = o.fill_map || s.fill_map && !o.keep_map;
    s.any_scale = o.any_scale || s.any_scale && !o.same_scale;
    s.heal = o.heal || s.heal && !o.no_heal;
    s.on_error = o.on_error.or(s.on_error);
    s.retry = o.retry || s.retry && !o.no_retry;
    s.physical = o.physical.unwrap_or(s.physical);
    s.follow = o.follow.unwrap_or(s.follow);
    s.formats = o.formats.unwrap_or(s.formats);
    s.pictures = o.pictures.unwrap_or(s.pictures);
    s.longest = o.longest.unwrap_or(s.longest);
    s.whole = o.whole_run.unwrap_or(s.whole);
    s.place = o.place.unwrap_or(s.place);
    s.away.printers = o.printers.clone().unwrap_or(s.away.printers);
    s.away.documents |= o.hold_documents;
    s.away.files = o.work.clone().or(s.away.files);
    s.away.network |= o.only_local;
    Ok(s)
}

pub fn projects_of(file: &Path) -> Result<Vec<SuiteItem>, String> {
    let suite = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("pjs"));
    if suite { load_suite(file) } else { Ok(vec![SuiteItem { suite: None, project: file.into(), enabled: true, stops: false, timeout: 0, description: String::new() }]) }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if compat::is_order(&args) {
        return like_testexecute(&args);
    }
    let done = match args.first().map(String::as_str) {
        Some(library::ORDER) => library::host::serve(),
        Some("check") => options(&args[1..]).and_then(|o| check::run(&o.files)),
        Some("list") => options(&args[1..]).and_then(|o| list(&o)),
        Some("convert") => convert(&args[1..]),
        Some("logs") => options(&args[1..]).and_then(|o| logs(&o.files)),
        Some("tree") => tree(&args[1..]),
        Some("try") => try_code(&args[1..]),
        Some("calls") => calls(&args[1..]),
        Some("syntax") => syntax(args.get(1)),
        Some("rows") => databases::read_again(),
        Some("python") => python::found(args.get(1).map(String::as_str)).map(|p| {
            println!("{p}");
            true
        }),
        Some("java") => args.get(1).ok_or_else(|| "the program is missing: its name or its process number".into()).and_then(|p| java::tell(p)),
        Some("inspect") if args.get(1).and_then(|p| p.parse().ok()).is_some_and(java::seen_inside) => {
            attached(args.get(1), Project::empty(), true).and_then(|rt| app::fx_look::serve(&rt, args[1].parse().unwrap_or(0)))
        }
        Some("inspect") if args.get(1).and_then(|p| p.parse().ok()).is_some_and(uia::suits) => uia::serve(args[1].parse().unwrap_or(0)),
        Some("inspect") => attached(args.get(1), Project::empty(), true).and_then(|rt| inspect::serve(&rt)),
        Some("export") => match &args[1..] {
            [run, file, more @ ..] if more.is_empty() || more[0] == "--messages" => {
                let messages = if more.is_empty() { Ok(String::new()) } else { std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string()) };
                messages.and_then(|m| export::export(Path::new(run), Path::new(file), &m)).map(|_| true)
            }
            _ => Err("the folder of the run and the file to write are missing".into()),
        },
        Some("open") => open_one(&args[1..]),
        Some("help" | "--help" | "-h" | "/?") => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Some("run") => options(&args[1..]).and_then(|o| run(&o)),
        _ => {
            print!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(if e == turn::BUSY { 3 } else { 2 })
        }
    }
}

/// Converts a copy of an old suite, and says what has been done. It is right when nothing is missing in the copy.
fn convert(args: &[String]) -> Result<bool, String> {
    let [from, to] = args else { return Err("the suite or the project, and the folder for the copy, are missing".into()) };
    let report = openguitest_formats::convert::convert(Path::new(from), Path::new(to), &mut tclog::new_id)?;
    println!("{}: {} files, {} converted", report.written.display(), report.files, report.converted.len());
    for (title, lines) in report.told() {
        println!("\n{title}: {}", lines.len());
        lines.iter().for_each(|l| println!("  {l}"));
    }
    Ok(report.whole())
}

/// Says what the engine of its language does not understand of a script that comes through the standard input: its line, a tabulator and why. Nothing when it is right.
fn syntax(ending: Option<&String>) -> Result<bool, String> {
    let name = format!("x.{}", ending.map_or("", String::as_str));
    let language = openguitest_formats::languages::Language::of(Path::new(&name)).ok_or("the ending of the file is missing: js, sj, svb, py, scs or scpp")?.engine();
    let text = std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
    let found = engine::syntax(language, text.trim_start_matches('\u{feff}'));
    if let Some((line, why)) = &found {
        println!("{line}\t{}", why.replace(['\r', '\n', '\t'], " "));
    }
    Ok(found.is_none())
}

/// Opens a program of a project by hand, as a test would, but never while something runs. What is said last is what happened.
fn open_one(args: &[String]) -> Result<bool, String> {
    let [project, name] = args else { return Err("the project and the name of the program are missing".into()) };
    let settings = settings::Settings::load()?;
    let project = Project::load(Path::new(project))?;
    let file = project.apps.borrow().iter().find(|a| a.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("the project does not have the program {name}"))?.file.clone();
    let _turn = turn::Turn::take(false, Duration::ZERO)?;
    let config = Config { auto_wait: Cell::new(Duration::from_secs(5)), playback: None, settings };
    let rt = Runtime::new(project, config, Log::new(false));
    match app::run_tested_app(&rt, name, Some(1), true) {
        Ok(_) => {}
        Err(Flow::Error(e)) => return Err(e),
        Err(_) => return Err(format!("{file} could not be opened")),
    }
    let agent = rt.agent.borrow_mut().take();
    match agent {
        Some(a) if a.wait(Duration::from_millis(1500)) => Err(format!("{file} closed as soon as it was opened")),
        Some(a) => {
            println!("{file} open (process {})", a.pid);
            Ok(true)
        }
        None => {
            println!("{file} open");
            Ok(true)
        }
    }
}

fn like_testexecute(args: &[String]) -> ExitCode {
    let mut error_log = None;
    let done = compat::translate(args).and_then(|o| {
        error_log = o.error_log;
        o.ignored.iter().for_each(|i| eprintln!("warning: {i}"));
        run(&options(&o.args)?)
    });
    match done {
        // As TestExecute with its /Timeout.
        Ok(_) if CUT.load(std::sync::atomic::Ordering::Relaxed) => ExitCode::from(4),
        Ok(true) if status::with(|s| s.warnings) == Some(0) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(1),
        Ok(false) => ExitCode::from(2),
        Err(e) => {
            eprintln!("{e}");
            if let Some(f) = error_log {
                let _ = std::fs::write(f, e);
            }
            ExitCode::from(3)
        }
    }
}

/// Enabled projects of the files, filtered by name.
fn selected(o: &Options) -> Result<Vec<PathBuf>, String> {
    Ok(chosen(o)?.into_iter().map(|i| i.project).collect())
}

fn chosen(o: &Options) -> Result<Vec<SuiteItem>, String> {
    let mut out = Vec::new();
    for f in &o.files {
        for i in projects_of(f)?.into_iter().filter(|i| i.enabled) {
            let name = i.project.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            if o.projects.is_empty() || o.projects.contains(&name) {
                out.push(i);
            }
        }
    }
    Ok(out)
}

/// A project with what has to run of it: its plan, or what is asked for instead.
fn load(o: &Options, path: &Path) -> Result<Project, String> {
    let mut p = Project::load(path)?;
    if !o.items.is_empty() || o.tags.is_some() {
        // All the scenarios of a file: they are chosen one by one.
        let whole = |l: &project::Loose| l.path.starts_with("Scenarios|") && l.path.matches('|').count() == 1;
        let named = o.items.iter().filter_map(|n| p.loose.iter().find(|l| l.path.eq_ignore_ascii_case(n)));
        let tagged = p.loose.iter().filter(|l| l.needs.is_none() && !whole(l) && o.tags.as_ref().is_some_and(|t| t.fits(&l.tags)) && !o.items.iter().any(|n| l.path.eq_ignore_ascii_case(n)));
        p.items = named.chain(tagged).map(|l| l.item.clone()).collect();
        p.chosen = o.tags.clone().filter(|_| o.items.is_empty());
    }
    Ok(p)
}

/// What is wrong in what has been asked for, before anything runs.
fn look_over(o: &Options) -> Result<(), String> {
    let chosen = chosen(o)?;
    let projects = chosen.iter().map(|i| Project::load(&i.project)).collect::<Result<Vec<_>, _>>()?;
    for n in &o.items {
        let having: Vec<_> = projects.iter().filter_map(|p| Some((p, p.loose.iter().find(|l| l.path.eq_ignore_ascii_case(n))?))).collect();
        match &having[..] {
            [] => return Err(format!("there is no {n}: it has to be KeywordTests|Name, Script|Unit|Routine, Scenarios|Feature or Scenarios|Feature|Scenario, of an enabled project")),
            [(_, l)] => if let Some(needed) = &l.needs {
                return Err(format!("{n} cannot be run alone: it needs the parameter {needed}"));
            },
            all => return Err(format!("{n} is in several projects ({}): choose one with --project", all.iter().map(|(p, _)| p.name.as_str()).collect::<Vec<_>>().join(", "))),
        }
    }
    if let Some(t) = &o.tags {
        let found: Vec<_> = projects.iter().flat_map(|p| &p.loose).filter(|l| t.fits(&l.tags)).collect();
        if let Some(l) = found.iter().find(|l| l.needs.is_some() && !l.tags.is_empty()) {
            return Err(format!("{} cannot be run by its tags: it needs the parameter {}", l.path, l.needs.as_deref().unwrap_or("")));
        }
        if found.iter().all(|l| l.needs.is_some()) {
            return Err("no test and no routine have those tags".into());
        }
    }
    for p in &projects {
        let mut all = p.variables.iter().map(|(n, v)| (n.to_lowercase(), v.clone())).collect();
        o.variables.iter().try_for_each(|(n, v)| project::put_variable(&mut all, n, v))?;
    }
    suites(o, &chosen).map(|_| ())
}

type Suites = std::collections::HashMap<Option<PathBuf>, std::rc::Rc<project::Suite>>;

/// The suites of the projects, with the values that are given for their variables.
fn suites(o: &Options, chosen: &[SuiteItem]) -> Result<Suites, String> {
    let mut out = Suites::new();
    for i in chosen {
        if out.contains_key(&i.suite) {
            continue;
        }
        let suite = i.suite.as_ref().map_or_else(|| Ok(project::Suite::default()), |f| project::Suite::load(f))?;
        if let Some(f) = &i.suite {
            *suite.keeper.borrow_mut() = kept::Keeper::begin(f, true, &suite.kept, &mut suite.variables.borrow_mut());
        }
        o.suite_variables.iter().try_for_each(|(n, v)| project::put_variable(&mut suite.variables.borrow_mut(), n, v))?;
        suite.keeper.borrow_mut().given(o.suite_variables.iter().map(|v| v.0.clone()), &suite.variables.borrow());
        out.insert(i.suite.clone(), suite.into());
    }
    Ok(out)
}

fn wanted(o: &Options, project: &str, name: &str) -> bool {
    let (project, name) = (project.to_lowercase(), name.to_lowercase());
    let whole = o.whole.iter().any(|w| project.contains(w));
    let exact = |n: &String| name == *n || name.starts_with(&format!("{n} / "));
    (o.exact.is_empty() || whole || o.exact.iter().any(exact)) && (o.tests.is_empty() || whole || o.tests.iter().any(|t| name.contains(t))) && !o.skip.iter().any(|t| name.contains(t))
}

fn list(o: &Options) -> Result<bool, String> {
    look_over(o)?;
    for path in selected(o)? {
        let p = load(o, &path)?;
        println!("{}", p.name);
        for (name, _) in p.runnable().iter().filter(|(n, _)| wanted(o, &p.name, n)) {
            println!("  {name}");
        }
    }
    Ok(true)
}

fn attached(pid: Option<&String>, project: Project, quiet: bool) -> Result<Runtime, String> {
    let settings = settings::Settings::load()?;
    let pid = pid.ok_or("the process number of the application is missing")?.parse().map_err(|_| "invalid process number")?;
    let agent = agent::Agent::attach(pid)?;
    let _ = std::env::set_current_dir(&project.dir);
    let config = Config { auto_wait: Cell::new(Duration::from_secs(5)), playback: None, settings };
    let rt = Runtime::new(project, config, Log::new(quiet));
    *rt.agent.borrow_mut() = Some(agent);
    Ok(rt)
}

/// For writing and debugging tests: runs each snippet and prints its value.
fn try_code(args: &[String]) -> Result<bool, String> {
    let [project, pid, code @ ..] = args else { return Err("the project and the process are missing".into()) };
    let rt = attached(Some(pid), Project::load(Path::new(project))?, false)?;
    let mut ok = true;
    for c in code {
        match rt.run_snippet(&syntax::parse_snippet(c)?) {
            Ok(v) => println!("{c}  =>  {v:?}"),
            Err(e) => {
                ok = false;
                println!("{c}  =>  {e:?}");
            }
        }
    }
    Ok(ok)
}

/// What the program is doing, a hundred looks: how many times each list of Windows functions was seen.
fn calls(args: &[String]) -> Result<bool, String> {
    let pid = args.first().and_then(|p| p.parse().ok()).ok_or("the process number of the application is missing")?;
    let mut agent = agent::Agent::attach(pid)?;
    let mut seen = std::collections::BTreeMap::new();
    for _ in 0..100 {
        let waits = agent.ask(vec![agent::Val::Str("waiting".into())]).map(|v| v.str().to_string()).unwrap_or_default();
        let list = match agent.ask(vec![agent::Val::Str("calls".into())]) {
            Ok(v) => v.list().iter().map(|c| c.str().to_string()).collect::<Vec<_>>().join(" ← "),
            Err(e) => format!("{e:?}"),
        };
        *seen.entry(format!("[{waits}] {list}")).or_insert(0) += 1;
        std::thread::sleep(Duration::from_millis(20));
    }
    seen.iter().for_each(|(k, n)| println!("{n:4}  {k}"));
    Ok(true)
}

fn tree(args: &[String]) -> Result<bool, String> {
    let pid = args.first().and_then(|p| p.parse().ok()).ok_or("the process number of the application is missing")?;
    app::tree(&mut agent::Agent::attach(pid)?, args.iter().any(|a| a == "--all"))?;
    Ok(true)
}

/// How a run, or the repetition of some of its tests, has gone.
struct Passed {
    right: bool,
    failed: Vec<again::Failed>,
    /// The positions of those that have run.
    ran: BTreeSet<usize>,
}

/// The last run has been cut because of its longest time.
static CUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A whole run.
fn run(o: &Options) -> Result<bool, String> {
    let settings = settings_of(o)?;
    if settings.physical {
        app::hand::available()?;
    }
    // Before asking for the turn: a wrong name is told at once.
    look_over(o)?;
    let _turn = turn::Turn::take(!o.no_wait, Duration::from_secs(o.calm))?;
    let _awake = turn::Awake::keep();
    status::begin(0);
    api::open();
    if o.debug {
        debug::open();
    }
    if !o.quiet {
        // With the real mouse they would be in its way, and there moving it already stops the run.
        overlay::open(settings.place, !settings.physical);
    }
    let done = passes(o, &settings);
    // Only where the run has been kept.
    if let Some(of) = log_of(o).filter(|f| f.with_file_name("Log").is_dir()) {
        if tclog::open_in_testcomplete(&of) {
            println!("TestComplete has {} open: to see this run there, close it, execute \"OpenGUITestRunner logs\" with it and open it again.", of.display());
        } else if let Err(e) = tclog::relist(&of) {
            println!("{e}");
        }
    }
    status::with(|s| s.ended = true);
    done
}

/// What the log is of: the suite or, when only one of its projects has been chosen, that project. It is kept next to it.
fn log_of(o: &Options) -> Option<PathBuf> {
    let file = o.files.first()?;
    if o.projects.is_empty() {
        return Some(file.clone());
    }
    match &selected(o).ok()?[..] {
        [one] => Some(one.clone()),
        _ => Some(file.clone()),
    }
}

/// Puts in the lists of TestComplete the runs that are not there.
fn logs(files: &[PathBuf]) -> Result<bool, String> {
    for f in files {
        if tclog::open_in_testcomplete(f) {
            return Err(format!("TestComplete has {} open: close it there first, or it will remove these runs from its list again", f.display()));
        }
        println!("{}: {}", f.display(), match tclog::relist(f)? {
            0 => "no run is missing in the list of TestComplete".into(),
            1 => "one run added again to the list of TestComplete".into(),
            n => format!("{n} runs added again to the list of TestComplete"),
        });
    }
    Ok(true)
}

/// All the tests and, when it is asked for, those that failed again.
fn passes(o: &Options, settings: &settings::Settings) -> Result<bool, String> {
    let of = log_of(o);
    let results = o.results.clone().unwrap_or_else(|| of.as_ref().map_or_else(|| "results".into(), |s| s.with_file_name("Log").join(tclog::stamp(dates::now()))));
    status::results(&results);
    // From here: waiting for the turn does not count.
    let limit = (settings.whole > 0).then(|| std::time::Instant::now() + Duration::from_secs(settings.whole));
    let Passed { right, failed, .. } = pass(o, settings, None, &results, limit)?;
    let (mut stable, mut unstable, mut unknown) = (Vec::new(), Vec::new(), Vec::new());
    for f in failed.iter().filter(|_| settings.retry) {
        if limit.is_some_and(|t| std::time::Instant::now() > t) {
            println!("\nThe time of the run is over: nothing else is repeated");
            break;
        }
        if hold::shared().aborted() {
            break;
        }
        println!("\n══ Repeating {}", f.name);
        let folder: String = f.name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        let again = pass(o, settings, Some(&f.again), &results.join("repeated").join(format!("{}-{folder}", f.at + 1)), limit)?;
        match f.verdict(&again.failed, &again.ran) {
            again::Verdict::Stable => stable.push(&f.name),
            again::Verdict::Unstable => unstable.push(&f.name),
            again::Verdict::Unknown => unknown.push(&f.name),
        }
    }
    for (list, title) in [(stable, "They fail again when repeated"), (unstable, "Unstable, right when repeated"), (unknown, "Not repeated: what goes before them stopped the run")] {
        if !list.is_empty() {
            println!("\n{title}:");
            list.iter().for_each(|n| println!("  {n}"));
        }
    }
    Ok(right)
}

/// The position in the whole run of each test of a project that was chosen, by its place in the plan. `from` is that of the first one.
fn places(o: &Options, p: &Project, from: usize) -> HashMap<usize, usize> {
    p.runnable().iter().enumerate().filter(|(_, (n, _))| wanted(o, &p.name, n)).map(|(i, _)| i).zip(from..).collect()
}

/// Runs the tests, or only those in some positions, and says whether all went right and which did not.
fn pass(o: &Options, settings: &settings::Settings, only: Option<&BTreeSet<usize>>, results: &Path, limit: Option<std::time::Instant>) -> Result<Passed, String> {
    let mut log = Log::new(false);
    log.limit.set(limit);
    log.hold = hold::shared();
    let mut open_app: Option<agent::Agent> = None;
    let follow = settings.follow == settings::Follow::Projects;
    let paths = chosen(o)?;
    // Shared by the projects: what one leaves in them, the next one finds.
    let shared = suites(o, &paths)?;
    let suite = o.files[0].file_stem().unwrap_or_default().to_string_lossy().to_string();
    let (mut total, mut at) = (0, 0);
    for p in &paths {
        let p = load(o, &p.project)?;
        let places = places(o, &p, at);
        total += p.turns().iter().filter(|t| places.get(&t.at).is_some_and(|at| only.is_none_or(|o| o.contains(at)))).count();
        at += places.len();
    }
    if total != 1 && !(o.from.is_empty() && o.to.is_empty()) {
        return Err(format!("--from and --to are for a single test, and {total} are chosen"));
    }
    if let Some(pid) = o.attach {
        let mut agent = agent::Agent::attach(pid)?;
        agent.keep_away(&settings.away);
        open_app = Some(agent);
    }
    status::begin(total);
    log.total.set(total);
    if let Some(a) = &open_app {
        status::app(a.pid, &a.name);
    }
    if settings.physical {
        println!("With the real mouse and keyboard: moving the mouse, or the Pause key, stops the run");
    }
    let how = [
        Some(if follow { "With the settings of each project" } else { "With the settings of the runner" }.to_string()),
        settings.physical.then(|| "With the real mouse and keyboard".to_string()),
        settings.processor.map(|n| format!("The application, with {n} % of a core")),
        (!o.from.is_empty()).then(|| format!("From step {}", shown_step(&o.from))),
        (!o.to.is_empty()).then(|| format!("To step {}", shown_step(&o.to))),
        (settings.patience > 1.0).then(|| format!("Waits multiplied by {}", settings.patience)),
        (!settings.away.printers.is_empty()).then(|| format!("Only prints on {}", settings.away.printers.join(", "))),
        settings.away.documents.then(|| "Without opening documents or pages".to_string()),
        settings.away.files.as_ref().map(|f| format!("What is written out of the application, in {}", f.display())),
        settings.away.network.then(|| "The tests, without leaving this computer".to_string()),
    ];
    *log.how.borrow_mut() = how.into_iter().flatten().collect::<Vec<_>>().join(". ");
    let formats = settings.formats;
    log.formats.set(formats);
    if formats.html || formats.junit || formats.htmlx || formats.tclog || !o.export.is_empty() {
        log.keep_pictures(settings.pictures, results);
    }
    if let Some(of) = log_of(o).filter(|_| formats.tclog && only.is_none()) {
        *log.keeper.borrow_mut() = Some(tclog::Keeper::new(&of, results));
    }
    let longest = settings.longest;
    // Nothing else runs in the suite.
    let mut over = false;
    // Position of the test in progress, what failed with what it needs to be repeated, and those that have run.
    let (mut next, mut again, mut ran) = (0, again::Again::default(), BTreeSet::new());
    for SuiteItem { suite: of, project: path, stops, timeout, .. } in paths {
        let project = load(o, &path)?;
        let playback = follow.then(|| if settings.on_error.is_some() { project.playback.chosen() } else { project.playback });
        for p in &project.problems {
            eprintln!("warning: {p}");
        }
        let name = project.name.clone();
        let wait = o.wait.or(project.wait).unwrap_or(settings.wait);
        let config = Config { auto_wait: Cell::new(wait), playback, settings: settings.clone() };
        // As in TestComplete, what a script or a step says without its drive begins there.
        let _ = std::env::set_current_dir(&project.dir);
        let mut rt = Runtime::new(project, config, log);
        rt.suite = shared[&of].clone();
        let mut keeper = kept::Keeper::begin(&path, false, &rt.project.kept, &mut rt.variables.borrow_mut());
        o.variables.iter().try_for_each(|(n, v)| project::put_variable(&mut rt.variables.borrow_mut(), n, v))?;
        keeper.given(o.variables.iter().map(|v| v.0.clone()), &rt.variables.borrow());
        // The program stays open from one project to the next, as in a TestExecute run.
        *rt.agent.borrow_mut() = open_app.take();
        // What the plan gives, when the settings of the projects are followed.
        let minutes = |n: u64| (n > 0).then(|| std::time::Instant::now() + Duration::from_secs(n * 60));
        rt.log.project.set(minutes(timeout).filter(|_| follow));
        // Nothing else runs in this project.
        let mut stop = over;
        again.project(next);
        let mut failed = false;
        // The time of a group counts from its first test.
        let mut begun = BTreeSet::new();
        rt.log.groups.borrow_mut().clear();
        let places = places(o, &rt.project, next);
        next += places.len();
        // Those that have run or have been said not to, that may have more turns; and those that do not run again.
        let (mut passed, mut halted) = (BTreeSet::new(), BTreeSet::new());
        for project::Turn { at, name: test, item, within, times } in rt.project.turns() {
            let Some(&at) = places.get(&at).filter(|at| !halted.contains(*at)) else { continue };
            if only.is_some_and(|o| !o.contains(&at)) {
                continue;
            }
            // Also when it ends between two tests.
            stop |= rt.log.hold.aborted() && !rt.log.hold.stops();
            if rt.log.expired() {
                CUT.store(true, std::sync::atomic::Ordering::Relaxed);
                (over, stop) = (true, true);
            }
            if stop {
                if passed.insert(at) {
                    rt.log.skipped.borrow_mut().push((name.clone(), test.clone()));
                }
                continue;
            }
            passed.insert(at);
            rt.log.groups.borrow_mut().retain(|g| within.iter().any(|w| w.0 == g.0));
            for (group, n) in within.iter().filter(|_| follow) {
                if begun.insert(*group) {
                    rt.log.groups.borrow_mut().extend(minutes(*n).map(|end| (*group, end)));
                }
            }
            let open = |rt: &Runtime| rt.agent.borrow().as_ref().filter(|a| a.alive()).map(|a| (a.pid, a.born()));
            let before = open(&rt);
            again.begin(at, agent::now(), before);
            ran.insert(at);
            let on_error = settings.on_error.or(playback.map(|p| item.on_error.unwrap_or(p.on_error))).unwrap_or_default();
            // In TestComplete, what stops the project stops the test too.
            rt.log.stops.set(matches!(on_error, settings::OnError::Test | settings::OnError::Suite) || on_error == settings::OnError::Project && settings.on_error.is_none() && follow);
            rt.log.told_to_stop.set(rt.log.stops.get() && settings.on_error.is_none() && follow);
            rt.only_test.set(on_error == settings::OnError::Test);
            let mut source = rt.project.source_of(item);
            *rt.now.borrow_mut() = plan::place(&rt.project.items, item).map(|path| {
                source.turn = plan::turn(&rt.project.items, &path, &times);
                plan::Now { path, times }
            });
            println!("\n── ({}/{total}) {name} · {test}", rt.log.results.borrow().len() + 1);
            // Saved test by test: a run that is cut keeps what it did.
            let _ = rt.log.save(results, &suite);
            rt.log.start_from(&name, &test, source);
            rt.log.until.set(minutes(longest));
            rt.log.item.set(minutes(item.timeout).filter(|_| follow));
            status::test(&format!("{suite} · {name}"), &item.name);
            match rt.begin_test(&item.name, item.case && !matches!(rt.project.target(&item.moniker), Some(Target::Scenarios(..) | Target::Tags(_)))).and_then(|_| execute(&rt, item, keyword::Part { from: &o.from, to: &o.to })) {
                Ok(_) | Err(Flow::Exit | Flow::Break | Flow::Continue | Flow::Jump(_)) => {}
                Err(Flow::Error(m)) => {
                    absent::as_testcomplete(&rt, &m);
                    rt.log.add(Level::Error, m, "");
                }
                Err(Flow::Stop { all }) => over |= all,
            }
            // Its last error was the last thing that it did.
            if rt.log.stopping() {
                rt.log.stopped_by_error();
            }
            app::finish(&rt);
            over |= rt.end_test();
            rt.keyword_frames.borrow_mut().clear();
            app::note_held(&rt);
            // When nothing else runs they are not in the way of anybody, and they say what has happened.
            if settings.close_windows && on_error != settings::OnError::Suite && rt.log.results.borrow().last().is_some_and(|r| r.count(Level::Error) > 0) {
                app::close_leftovers(&rt);
            }
            // A test that changed the longest wait must not leave it for the next one.
            rt.config.auto_wait.set(wait);
            let cut = rt.log.expired();
            if cut {
                CUT.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            let errors = rt.log.finish();
            status::result(errors);
            println!("── {}", if errors == 0 { "right".into() } else { format!("{errors} errors") });
            failed |= errors > 0;
            over |= errors > 0 && on_error == settings::OnError::Suite;
            stop |= over || errors > 0 && on_error == settings::OnError::Project;
            again.end(at, before, open(&rt), (errors > 0).then(|| format!("{name} · {test}")));
            stop |= rt.events.closed.get();
            if cut {
                (over, stop) = (true, true);
            }
            // It does not run any more times.
            if rt.events.cut.get() {
                halted.insert(at);
            }
        }
        // It is the suite that says whether the other projects run after one that fails.
        over |= failed && stops && follow && settings.on_error.is_none();
        again.finish(next, rt.agent.borrow().as_ref().filter(|a| a.alive()).map(|a| (a.pid, a.born())));
        for said in filling::fill(&rt) {
            println!("name mapping: {said}");
        }
        // However it has gone. Those of the suite too: the next project may not end.
        keeper.end(&rt.variables.borrow());
        rt.suite.keeper.borrow_mut().end(&rt.suite.variables.borrow());
        open_app = rt.agent.borrow_mut().take();
        log = rt.log;
    }
    if let Some(s) = open_app.filter(|s| s.alive()) {
        println!("\n{} is still open (process {}).", s.name, s.pid);
    }
    let title = o.files[0].file_stem().unwrap_or_default().to_string_lossy().to_string();
    log.save(results, &title).map_err(|e| format!("{}: {e}", results.display()))?;
    let named = |kind: &str| results.join(format!("{title}.{kind}"));
    // Only the whole run: a repetition must not take its place.
    let mut export = if only.is_none() { o.export.clone() } else { vec![] };
    export.extend([(formats.tclogx, "tclogx"), (formats.htmlx, "htmlx")].into_iter().filter(|(yes, _)| *yes).map(|(_, kind)| named(kind)));
    for f in &export {
        tclog::export(&log, &title, f, results, !o.no_summary)?;
    }
    for f in o.summary.iter().filter(|_| only.is_none()) {
        std::fs::write(f, report::short(&log.results.borrow(), &title)).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    if !(formats.html || formats.junit) {
        // Those of the other formats are inside of them.
        log.drop_pictures(results);
    }
    let page = if formats.html { results.join("report.html") } else { results.to_path_buf() };
    let results = log.results.borrow();
    status::with(|s| s.warnings = results.iter().map(|r| r.count(Level::Warning)).sum());
    let failed = results.iter().filter(|r| r.count(Level::Error) > 0).count();
    let skipped = log.skipped.borrow().len();
    let skipped = if skipped > 0 { format!(", {skipped} not run") } else { String::new() };
    println!("\n{} tests, {failed} with errors{skipped}. Result: {}", results.len(), page.display());
    let cut = CUT.load(std::sync::atomic::Ordering::Relaxed);
    if cut {
        println!("The run went over its longest time and was cut");
    }
    if log.hold.aborted() {
        println!("The run was {}", hold::ABORTED);
    }
    Ok(Passed { right: failed == 0 && !results.is_empty() && !cut, failed: again.failed, ran })
}

fn execute(rt: &Runtime, item: &project::TestItem, part: keyword::Part) -> Res<Value> {
    match rt.project.target(&item.moniker) {
        Some(Target::Keyword(name)) => {
            let test = rt.project.keywords[&name.to_lowercase()].clone();
            keyword::run_part(rt, &name, keyword::planned(rt, &test, &item.params), part)
        }
        Some(Target::Routine(..)) if !(part.from.is_empty() && part.to.is_empty()) => fail("it is a script: it can only be run whole"),
        Some(Target::Routine(unit, name)) => {
            let r = rt.find_routine(Some(&unit), &name).ok_or_else(|| Flow::Error(format!("{unit}.{name} does not exist")))?;
            rt.call(&r, item.params.iter().map(|(_, a)| keyword::from_plan(rt, a)).collect())
        }
        Some(Target::Scenarios(..)) if !(part.from.is_empty() && part.to.is_empty()) => fail("they are scenarios: they can only be run whole"),
        Some(Target::Scenarios(feature, one)) => scenarios::run(rt, &feature, one.as_deref()).map(|()| Value::Empty),
        Some(Target::Tags(_)) if !(part.from.is_empty() && part.to.is_empty()) => fail("it runs several tests: only one of them can be begun in a step"),
        Some(Target::Tags(tag)) => {
            let given = item.params.iter().find(|(n, _)| n.eq_ignore_ascii_case(openguitest_formats::tags::EXPRESSION)).map(|(_, a)| keyword::from_plan(rt, a).text());
            keyword::tagged_entry(rt, &if tag.is_empty() { given.unwrap_or_default() } else { tag }).map(|()| Value::Empty)
        }
        None => fail(format!("what '{}' runs was not found", item.name)),
    }
}
