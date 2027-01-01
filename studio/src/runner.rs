//! Running tests with the runner and following them through its local API.
//!
//! Only one run fits in the computer, whoever started it.

use crate::settings::Settings;
use crate::opened::{self, Opened, Order};
use crate::suite::Suite;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PORT: u16 = 11437;
/// How the runner says that it is in another one, because some program has that.
const ELSEWHERE: &str = "status port: ";

/// What to run of a suite.
#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    Suite,
    /// Position of the project.
    Project(usize),
    /// Position of the project and names of the groups and the test.
    Test(usize, Vec<String>),
    /// A file with scenarios, or one of them, that may not be in the plan: its project, its name and that of the scenario.
    Scenarios(usize, String, Option<String>),
    /// A routine, that may not be in the plan either: its project, its script and its name.
    Routine(usize, String, String),
    /// A keyword test that is not in the plan, or that is disabled there: its project and its name.
    Keyword(usize, String),
    /// Steps of a test, in the program that is already open: its project and names, the first one and the last one, and the
    /// number of the process.
    Part { project: usize, names: Vec<String>, from: Vec<usize>, to: Option<Vec<usize>>, process: u32 },
}

impl Scope {
    /// Whole tests, and not something else.
    pub fn of_tests(&self) -> bool {
        !matches!(self, Scope::Part { .. })
    }
}

/// Options of the runner for a part of a suite.
pub fn options(suite: &Suite, scope: &Scope) -> Result<Vec<String>, String> {
    if let Scope::Part { project, names, from, to, process } = scope {
        let project = suite.projects.get(*project).ok_or(t!("that project is no longer there"))?;
        let at = |p: &[usize]| p.iter().map(usize::to_string).collect::<Vec<_>>().join("/");
        let mut out = vec!["--project".into(), project.name.clone(), "--exact".into(), names.join(" / "), "--attach".into(), process.to_string(), "--from".into(), at(from)];
        if let Some(to) = to {
            out.extend(["--to".into(), at(to)]);
        }
        return Ok(out);
    }
    let (Scope::Project(i) | Scope::Test(i, _) | Scope::Scenarios(i, ..) | Scope::Routine(i, ..) | Scope::Keyword(i, _)) = scope else { return Ok(vec![]) };
    let chosen = suite.projects.get(*i).ok_or(t!("that project is no longer there"))?;
    if !chosen.enabled {
        return Err(tf!("the project {} is disabled in the suite", chosen.name));
    }
    let mut out = vec!["--project".into(), chosen.name.clone()];
    if let Scope::Test(_, names) = scope {
        out.extend(["--exact".into(), names.join(" / ")]);
    }
    if let Scope::Scenarios(_, feature, one) = scope {
        out.extend(["--item".into(), format!("Scenarios|{feature}{}", one.as_ref().map_or(String::new(), |o| format!("|{o}")))]);
    }
    if let Scope::Keyword(_, name) = scope {
        out.extend(["--item".into(), format!("KeywordTests|{name}")]);
    }
    if let Scope::Routine(_, unit, routine) = scope {
        out.extend(["--item".into(), format!("Script|{unit}|{routine}")]);
    }
    Ok(out)
}

/// A place of the stack of a run that is stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum Here {
    /// Test and position of its step, from 0.
    Step(String, Vec<usize>),
    /// `Unit.Routine` and its line, from 1.
    Line(String, u32),
}

/// A value of a run that is stopped.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// `parameter`, `variable`, `project`, `local`, `last` or `watch`.
    pub scope: String,
    pub name: String,
    pub kind: String,
    pub value: String,
}

/// A run that is stopped between two steps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Halt {
    pub turn: u64,
    /// The last one is where it is.
    pub stack: Vec<Here>,
    pub values: Vec<Shown>,
    /// What was asked for, its answer and whether it is an error.
    pub answer: Option<(String, String, bool)>,
}

fn halt(v: &Value) -> Option<Halt> {
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let here = |h: &Value| match h["step"].as_array() {
        Some(p) => Here::Step(text(h, "test"), p.iter().map(|n| n.as_u64().unwrap_or(0) as usize).collect()),
        None => Here::Line(text(h, "routine"), h["line"].as_u64().unwrap_or(0) as u32),
    };
    let shown = |s: &Value| Shown { scope: text(s, "scope"), name: text(s, "name"), kind: text(s, "type"), value: text(s, "value") };
    let list = |k: &str| v[k].as_array().map(Vec::as_slice).unwrap_or_default();
    v.is_object().then(|| Halt {
        turn: v["turn"].as_u64().unwrap_or(0), stack: list("stack").iter().map(here).collect(), values: list("values").iter().map(shown).collect(),
        answer: v["answer"].is_object().then(|| (text(&v["answer"], "asked"), text(&v["answer"], "said"), v["answer"]["error"].as_bool().unwrap_or(false))),
    })
}

/// A run in progress, as the runner tells it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub ended: bool,
    pub suite: String,
    pub test: String,
    pub action: String,
    pub action_seconds: f64,
    pub total_seconds: f64,
    pub number: usize,
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    /// Tests that have finished: name, errors and seconds.
    pub finished: Vec<(String, usize, f64)>,
    pub recent: Vec<String>,
    /// Somebody has paused it in its window, without Studio: it is not known where it is, nor can it go on from here.
    pub held: bool,
    /// How it is, when it is stopped between two steps.
    pub paused: Option<Halt>,
}

/// What is said in some ports without asking anybody, for the tests: nothing, when it is empty.
static ANSWERS: Mutex<Vec<(u16, Arc<Mutex<String>>)>> = Mutex::new(Vec::new());

/// From now on, this is the status that there is in a port.
pub fn pretend(port: u16, status: Arc<Mutex<String>>) {
    let mut all = ANSWERS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|a| a.0 != port);
    all.push((port, status));
}

fn get(port: u16, path: &str) -> Option<Vec<u8>> {
    if let Some(a) = ANSWERS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|a| a.0 == port) {
        return Some(a.1.lock().unwrap_or_else(|e| e.into_inner()).clone().into_bytes()).filter(|a| !a.is_empty());
    }
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut c = TcpStream::connect_timeout(&address, Duration::from_millis(400)).ok()?;
    c.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
    // All at once: in pieces, whoever answers to the first one closes before getting the others.
    c.write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let mut all = Vec::new();
    c.read_to_end(&mut all).ok()?;
    let body = all.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    all.starts_with(b"HTTP/1.1 200").then(|| all.split_off(body))
}

/// What is running now, whoever started it.
pub fn status(port: u16) -> Option<Status> {
    let v: Value = serde_json::from_slice(&get(port, "/status")?).ok()?;
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let count = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    // Any other program can be in that port, and answer something.
    (v["program"] == openguitest_formats::NAME).then(|| Status {
        ended: v["ended"].as_bool().unwrap_or(false), suite: text(&v, "suite"), test: text(&v, "test"), action: text(&v, "action"),
        action_seconds: v["action_seconds"].as_f64().unwrap_or(0.0), total_seconds: v["total_seconds"].as_f64().unwrap_or(0.0),
        number: count("number"), total: count("total"), passed: count("passed"), failed: count("failed"),
        finished: list("finished").iter().map(|f| (text(f, "test"), f["errors"].as_u64().unwrap_or(0) as usize, f["seconds"].as_f64().unwrap_or(0.0))).collect(),
        held: v["held"].as_bool().unwrap_or(false),
        paused: halt(&v["paused"]),
        recent: list("recent").iter().filter_map(|l| l.as_str().map(Into::into)).collect(),
    })
}

/// What a run says at a path of its API, such as `/log?after=12`, whole. Nothing when there is none, or it is another program.
pub fn told(port: u16, path: &str) -> Option<Value> {
    serde_json::from_slice(&get(port, path)?).ok().filter(|v: &Value| v["program"] == openguitest_formats::NAME)
}

/// The picture of the program that is being tested, as a file.
pub fn picture_file(port: u16) -> Option<Vec<u8>> {
    get(port, "/picture").filter(|p| p.starts_with(b"\x89PNG"))
}

/// What the runner says of a suite without running it. It waits for it.
pub fn check(settings: &Settings, suite: &Path) -> Result<String, String> {
    let said = program(&settings.runner_folder())?.arg("check").arg(suite).ask("").map_err(|e| tf!("the runner cannot be opened: {e}"; e = e))?;
    // It ends with an error when something is missing, that is what is asked for.
    if said.output.trim().is_empty() { Err(said.errors.trim().into()) } else { Ok(said.output) }
}

/// Does some code of DelphiScript, one after another, in a program that is open, with the name mapping of a project. What the runner says of each one.
pub fn do_code(settings: &Settings, project: &Path, process: u32, code: &[String]) -> Result<String, String> {
    let said = program(&settings.runner_folder())?.arg("try").arg(project).arg(process.to_string()).args(code).ask("").map_err(|e| tf!("the runner cannot be opened: {e}"; e = e))?;
    if said.output.trim().is_empty() && !said.is_right() { Err(said.errors.trim().into()) } else { Ok(said.output) }
}

/// Width, height and RGBA pixels.
pub type Picture = (usize, usize, Vec<u8>);

/// How the program looks now.
pub fn picture(port: u16) -> Option<Picture> {
    decode(&get(port, "/picture")?)
}

pub fn decode(png: &[u8]) -> Option<Picture> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(info.buffer_size());
    let pixels = match info.color_type {
        png::ColorType::Rgba => pixels,
        png::ColorType::GrayscaleAlpha => pixels.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => return None,
    };
    Some((info.width as usize, info.height as usize, pixels))
}

#[derive(Debug, Clone, PartialEq)]
pub enum End {
    /// Whether every test went well.
    Done(bool),
    /// There was another run, and nothing was touched.
    Busy(String),
    Failed(String),
    Stopped,
}

/// A run started from here.
pub struct Run {
    /// `None` when there was another run.
    child: Option<Opened>,
    /// Where it takes orders.
    orders: Option<Box<dyn Write + Send>>,
    pub results: PathBuf,
    output: Arc<Mutex<Vec<String>>>,
    reader: Option<std::thread::JoinHandle<()>>,
    /// When it ended.
    gone: Option<Instant>,
    stopped: bool,
    /// When it was asked to end by itself, writing what it has.
    asked: Option<Instant>,
    pub end: Option<End>,
}

/// How long it has to end by itself before it is closed.
/// Closing the program and writing the results may take long.
const PATIENCE: Duration = Duration::from_secs(40);

/// Name of a folder for a run, as those of TestComplete.
fn stamp() -> String {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!("{:02}_{:02}_{:04}_{}_{:02}_{:02}_{}", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}

fn collect(from: impl std::io::Read, lines: &Mutex<Vec<String>>) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    while from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        lines.lock().unwrap().push(String::from_utf8_lossy(&line).trim_end().to_string());
        line.clear();
    }
}

/// The runner, in its folder.
pub const PROGRAM: &str = "OpenGUITestRunner.exe";

/// The runner of a folder, or a script, `runner.ps1`, that does the same.
pub(crate) fn program(folder: &Path) -> Result<Order, String> {
    if let Some(p) = opened::player(folder) {
        return Ok(Order::played(p));
    }
    let file = |name: &str| Some(folder.join(name)).filter(|f| f.is_file());
    if let Some(exe) = file(PROGRAM) {
        return Ok(Order::new(exe));
    }
    let script = file("runner.ps1").ok_or_else(|| tf!("the runner is not in {}", folder.display()))?;
    Ok(Order::new("powershell.exe").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(script))
}

impl Run {
    /// Starts a run. The runner gives up, without touching anything, when there is another one. `calm` is how
    /// many seconds it has to be free, and `first`, its first orders: it does not begin without them.
    pub fn start(settings: &Settings, suite: &Path, options: &[String], results: &Path, port: u16, calm: u32, first: &[String]) -> Result<Run, String> {
        let command = program(&settings.runner_folder())?;
        let results = results.join(stamp());
        std::fs::create_dir_all(&results).map_err(|e| format!("{}: {e}", results.display()))?;
        let output = Arc::new(Mutex::new(Vec::new()));
        if let Some(s) = status(port).filter(|s| !s.ended) {
            return Ok(Run { child: None, orders: None, results, output, reader: None, gone: None, stopped: false, asked: None, end: Some(End::Busy(tf!("{} is running", s.suite))) });
        }
        let mut child = command.arg("run").arg(suite).arg("--results").arg(&results).args(["--debug", "--no-wait", "--calm", &calm.to_string()]).args(options)
            .open().map_err(|e| tf!("the runner cannot be opened: {e}"; e = e))?;
        let (lines, out) = (output.clone(), child.output.take().ok_or(t!("without output"))?);
        // Why it could not run is told apart.
        let (said, errors) = (output.clone(), child.errors.take().ok_or(t!("without output"))?);
        let errors = std::thread::spawn(move || collect(errors, &said));
        let reader = std::thread::spawn(move || {
            collect(out, &lines);
            let _ = errors.join();
        });
        let orders = child.input.take();
        let mut run = Run { child: Some(child), orders, results, output, reader: Some(reader), gone: None, stopped: false, asked: None, end: None };
        first.iter().for_each(|o| run.tell(o));
        Ok(run)
    }

    /// Gives it an order. When it has already ended, nothing happens.
    pub fn tell(&mut self, order: &str) {
        if let Some(o) = &mut self.orders {
            let _ = o.write_all(format!("{order}\n").as_bytes()).and_then(|_| o.flush());
        }
    }

    pub fn output(&self) -> Vec<String> {
        self.output.lock().unwrap().clone()
    }

    /// Where its status is, when it is not in the usual port.
    pub fn port(&self) -> Option<u16> {
        self.output.lock().unwrap().iter().find_map(|l| l.strip_prefix(ELSEWHERE)?.split(' ').next()?.parse().ok())
    }

    /// Whether the launcher has found the way clear and begun.
    pub fn begun(&self) -> bool {
        self.output.lock().unwrap().iter().any(|l| l.starts_with("── "))
    }

    /// Looks whether it has ended.
    pub fn poll(&mut self) -> Option<&End> {
        if self.end.is_none() {
            if self.asked.is_some_and(|a| a.elapsed() > PATIENCE) {
                self.close();
            }
            if let Some(code) = self.child.as_mut().and_then(Opened::code) {
                let gone = *self.gone.get_or_insert_with(Instant::now);
                if let Some(r) = self.reader.take_if(|r| r.is_finished()) {
                    let _ = r.join();
                } else if self.reader.is_some() && gone.elapsed() < Duration::from_millis(700) {
                    // Its last lines are on the way. Not for ever: what the tests have opened
                    // keeps its output open too.
                    return None;
                }
                let last = || self.output().into_iter().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim_end_matches('.').to_string());
                self.end = Some(match code {
                    _ if self.stopped => End::Stopped,
                    0 => End::Done(true),
                    1 => End::Done(false),
                    3 => End::Busy(last().unwrap_or_default()),
                    _ => End::Failed(last().unwrap_or(t!("for an unknown reason").into())),
                });
            }
        }
        self.end.as_ref()
    }

    /// Stops the run: the runner ends it where it is and writes its results, as with the button of its window. The second time,
    /// when it does not answer or if it had not begun, it is closed.
    pub fn stop(&mut self) {
        self.stopped = true;
        if self.asked.is_some() || !self.begun() {
            return self.close();
        }
        self.asked = Some(Instant::now());
        self.tell("stop");
    }

    /// Whether it is ending, and has not done it yet.
    pub fn stopping(&self) -> bool {
        self.asked.is_some() && self.end.is_none()
    }

    fn close(&mut self) {
        self.asked = None;
        if let Some(c) = &mut self.child {
            c.end();
        }
    }
}

/// Asks the runner to open a program of a project. The answer is what it says at the end: it comes later, and
/// is an error when it has not been opened.
pub fn open_program(settings: &Settings, project: &Path, name: &str) -> Result<std::sync::mpsc::Receiver<Result<String, String>>, String> {
    let command = program(&settings.runner_folder())?.arg("open").arg(project).arg(name);
    let (send, answer) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("open".into()).spawn(move || {
        let last = |said: &str| said.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(String::from);
        let _ = send.send(match command.ask("") {
            Ok(o) if o.is_right() => Ok(last(&o.output).unwrap_or(t!("Open¦state").into())),
            Ok(o) => Err(last(&o.errors).unwrap_or(t!("for an unknown reason").into())),
            Err(e) => Err(tf!("the runner cannot be opened: {e}"; e = e)),
        });
    }).map_err(|e| e.to_string())?;
    Ok(answer)
}

/// Numbers of the processes of a program, with its extension or without it. Several programs may be called alike, as all those that are opened with
/// `java.exe`: when only some of them have windows that are seen, those are the ones.
pub fn processes_of(name: &str) -> Vec<u32> {
    let plain = |n: &str| n.to_lowercase().trim_end_matches(".exe").to_string();
    let own = crate::processes::pretended(&format!("{}.exe", plain(name)));
    if !own.is_empty() {
        return own.iter().map(|p| p.id).collect();
    }
    let all: Vec<u32> = processes().into_iter().filter(|p| plain(&p.1) == plain(name)).map(|p| p.0).collect();
    if all.len() < 2 {
        return all;
    }
    let seen = crate::processes::with_windows();
    let some: Vec<u32> = all.iter().copied().filter(|p| seen.contains(p)).collect();
    if some.is_empty() { all } else { some }
}

/// Every process: number and name.
fn processes() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut p: PROCESSENTRY32W = std::mem::zeroed();
        p.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all, &mut p);
        while more != 0 {
            let end = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(p.szExeFile.len());
            out.push((p.th32ProcessID, String::from_utf16_lossy(&p.szExeFile[..end])));
            more = Process32NextW(all, &mut p);
        }
        CloseHandle(all);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suite::Project;

    #[test]
    fn only_what_is_chosen_runs() {
        let project = |name: &str, enabled| Project::load(Path::new(&format!("{name}.mds")), enabled);
        let suite = Suite {
            path: "s.pjs".into(), name: "s".into(), listings: Default::default(), owners: Default::default(),
            variables: vec![], projects: vec![project("Open-A", false), project("Open-B", true), project("One", true)],
        };
        assert!(options(&suite, &Scope::Suite).unwrap().is_empty());
        assert_eq!(options(&suite, &Scope::Project(2)).unwrap(), ["--project", "One"]);
        assert_eq!(options(&suite, &Scope::Test(2, vec!["G".into(), "T".into()])).unwrap(), ["--project", "One", "--exact", "G / T"]);
        assert!(options(&suite, &Scope::Project(0)).is_err());
        assert_eq!(options(&suite, &Scope::Scenarios(2, "F".into(), Some("a b".into()))).unwrap(), ["--project", "One", "--item", "Scenarios|F|a b"]);
        assert_eq!(options(&suite, &Scope::Scenarios(2, "F".into(), None)).unwrap()[3], "Scenarios|F");
        assert_eq!(options(&suite, &Scope::Routine(2, "U".into(), "f".into())).unwrap()[2..], ["--item", "Script|U|f"]);
        assert_eq!(options(&suite, &Scope::Keyword(2, "T".into())).unwrap()[2..], ["--item", "KeywordTests|T"]);
        let part = Scope::Part { project: 2, names: vec!["G".into(), "T".into()], from: vec![4, 1], to: Some(vec![6]), process: 12 };
        assert_eq!(options(&suite, &part).unwrap(), ["--project", "One", "--exact", "G / T", "--attach", "12", "--from", "4/1", "--to", "6"]);
    }
}
