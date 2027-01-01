//! The log of a run that has ended, and those of before.

use crate::tclog;
use crate::trace::{self, Line, Moment, TestResult};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A run, by what its results say at the beginning.
#[derive(Debug, Clone, PartialEq)]
pub struct Past {
    pub folder: PathBuf,
    pub suite: String,
    pub started: Option<Moment>,
    /// The projects that ran, in their order.
    pub projects: Vec<String>,
    /// When it ended.
    pub ended: SystemTime,
    pub tests: usize,
    pub failed: usize,
    pub skipped: usize,
    pub seconds: f64,
    /// Made by TestComplete, and not by the runner.
    pub testcomplete: bool,
    /// Version of the runner that made it. The first ones did not say it.
    pub version: Option<String>,
    /// The project that was run, when it was not the suite.
    pub project: Option<String>,
    /// The worst that there was: 2 an error, 1 a warning.
    pub status: u8,
    /// Its test, when it was only one.
    pub only: Option<String>,
}

/// How each keyword test went the last time that it ran, by its project and its name, in lower case: the worst that it had, and when it began. Only the
/// last runs are looked at, and the last one goes first.
pub type Results = HashMap<(String, String), (u8, SystemTime)>;

pub fn last_results(past: &[Past]) -> Results {
    const MOST: usize = 12;
    let mut out = Results::new();
    for p in past.iter().take(MOST) {
        // One that somebody stopped has not failed.
        let stopped = |t: &TestResult| t.log.iter().any(|l| l.level == "Error" && l.text.starts_with("aborted by the user"));
        for t in tests(&p.folder).unwrap_or_default().iter().filter(|t| !t.skipped && !stopped(t)) {
            // `KeywordTests - Name` says which one it is; its entry of the plan may have another name.
            let own = t.label.strip_prefix("KeywordTests").map(|l| l.trim_start_matches([' ', '-', '\\']));
            let name = own.unwrap_or_else(|| t.name.rsplit(" / ").next().unwrap_or(&t.name));
            let worst = if !t.errors().is_empty() { 2 } else if t.log.iter().any(|l| l.level == "Warning") { 1 } else { 0 };
            out.entry((t.project.to_lowercase(), name.to_lowercase())).or_insert((worst, p.ended));
        }
    }
    out
}

/// File with the results of a run, in its folder.
pub const RESULTS: &str = "junit.xml";

impl Past {
    /// Reads only the first lines: there may be many runs, and some logs are long. Those of before did not say there their projects.
    pub fn read(folder: &Path) -> Option<Past> {
        if folder.join(tclog::RESULTS).is_file() {
            let version = || head(&folder.join(RESULTS))?.get("runner").cloned();
            return tclog::past(folder).map(|p| Past { testcomplete: !folder.join(RESULTS).is_file(), version: version(), ..p });
        }
        let file = std::fs::File::open(folder.join(RESULTS)).ok()?;
        let ended = file.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
        let all = head(&folder.join(RESULTS))?;
        let said = |name: &str| all.get(name).cloned().unwrap_or_default();
        let number = |name: &str| said(name).parse().unwrap_or(0);
        let name = said("name");
        let projects = match all.get("projects") {
            Some(all) => all.split('|').filter(|p| !p.is_empty()).map(Into::into).collect(),
            None => projects_of(&folder.join(RESULTS), &name),
        };
        let started = Moment::parse(&said("timestamp")).or_else(|| Moment::parse(&folder.file_name()?.to_string_lossy()));
        let project = match &projects[..] { [one] => Some(one.clone()), _ => None };
        let status = if number("failures") > 0 { 2 } else { 0 };
        Some(Past { project, status, folder: folder.into(), suite: name, started, projects, ended, tests: number("tests"), failed: number("failures"), skipped: number("skipped"), seconds: said("time").parse().unwrap_or(0.0), testcomplete: false, version: all.get("runner").cloned(), only: (number("tests") == 1).then(|| only_of(&folder.join(RESULTS))).flatten() })
    }

    /// `24/12/2026 23:01:15`, in the time of here: when it began or, without knowing it, when it ended.
    pub fn when(&self) -> String {
        self.started.as_ref().map_or_else(|| self.finished(), Moment::text)
    }

    pub fn finished(&self) -> String {
        date(self.ended)
    }

    /// The project that was run. Nothing for a suite, or several.
    pub fn of_project(&self) -> Option<&str> {
        self.project.as_deref()
    }

    /// `24/12 23:01`
    pub fn short(&self) -> String {
        let all = self.when();
        all.get(..5).zip(all.get(10..16)).map_or(String::new(), |(day, time)| format!("{day}{time}"))
    }
}

/// What the results say at their beginning. Only that is read.
fn head(file: &Path) -> Option<HashMap<String, String>> {
    let mut head = Vec::new();
    std::fs::File::open(file).ok()?.take(8192).read_to_end(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    let tag = head.match_indices("<testsuite").map(|(i, _)| &head[i..]).find(|t| t["<testsuite".len()..].starts_with([' ', '>']))?;
    let tag = format!("{}/>", tag[..tag.find('>')?].trim_end_matches('/'));
    let xml = roxmltree::Document::parse(&tag).ok()?;
    Some(xml.root_element().attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect())
}

/// Names of the projects in the results of a suite, that go before those of their tests.
fn projects_of(file: &Path, suite: &str) -> Vec<String> {
    let text = std::fs::read(file).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let mut out: Vec<String> = Vec::new();
    for (i, _) in text.match_indices("<testcase classname=\"") {
        let class = text[i + 21..].split('"').next().unwrap_or("");
        let class = xml_text(class);
        let project = class.strip_prefix(suite).and_then(|c| c.strip_prefix('.')).unwrap_or(&class);
        if !out.iter().any(|p| p == project) {
            out.push(project.into());
        }
    }
    out
}

/// The name of the first test.
fn only_of(file: &Path) -> Option<String> {
    let mut head = Vec::new();
    std::fs::File::open(file).ok()?.take(8192).read_to_end(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    let case = &head[head.find("<testcase ")?..];
    let name = case[..case.find('>')?].split(" name=\"").nth(1)?.split('"').next()?;
    Some(xml_text(name)).filter(|n| !n.is_empty())
}

fn xml_text(raw: &str) -> String {
    raw.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// The tests of a run, whoever made it. Of those of the runner more is known: the step of each error, and what a table had.
pub fn tests(folder: &Path) -> Result<Vec<TestResult>, String> {
    if !folder.join(tclog::RESULTS).is_file() {
        return trace::read(&folder.join(RESULTS));
    }
    let mut out = tclog::read(folder)?;
    let own = trace::read(&folder.join(RESULTS)).unwrap_or_default();
    if own.len() == out.len() {
        for (t, o) in out.iter_mut().zip(own).filter(|(t, o)| t.skipped == o.skipped && t.project == o.project) {
            // With its groups, that are not said there.
            t.name = o.name.clone();
            for (l, x) in t.log.iter_mut().filter(|l| l.level == "Error").zip(o.log.into_iter().filter(|l| l.level == "Error")) {
                (l.step, l.table) = (x.step, x.table);
            }
        }
    }
    Ok(out)
}

/// Runs of a suite and of its projects: those whose results are in a folder and those that each one has next to it, the last one first.
pub fn all_runs(results: &Path, suite: &Path, projects: &[&Path]) -> Vec<Past> {
    let mut out = runs(results, &suite.file_stem().unwrap_or_default().to_string_lossy());
    let mut seen: Vec<PathBuf> = vec![results.into()];
    for (own, file) in std::iter::once((true, suite)).chain(projects.iter().map(|p| (false, *p))) {
        let beside = file.with_file_name("Log");
        let known = seen.contains(&beside);
        // A project may have a suite of its own in the same folder, with its runs.
        out.extend(std::fs::read_dir(&beside).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| f.is_dir()).filter_map(|f| Past::read(&f)).filter(|p| own || p.project.is_some()).filter(|_| !known));
        seen.push(beside);
    }
    out.sort_by(|a, b| b.ended.cmp(&a.ended).then_with(|| b.folder.cmp(&a.folder)));
    out
}

/// Sends some runs to the Recycle Bin, and takes them out of the lists that TestComplete shows. Only folders with the results of a run. How many went.
pub fn delete(folders: &[PathBuf]) -> Result<usize, String> {
    let runs: Vec<PathBuf> = folders.iter().filter(|f| Past::read(f).is_some()).cloned().collect();
    let done = crate::session::recycle(&runs);
    // Some may have gone though not all of them could.
    let gone: Vec<&PathBuf> = runs.iter().filter(|f| !f.exists()).collect();
    let homes: HashSet<&Path> = gone.iter().filter_map(|f| f.parent()).collect();
    for home in homes {
        let names: Vec<String> = gone.iter().filter(|f| f.parent() == Some(home)).filter_map(|f| Some(f.file_name()?.to_string_lossy().into_owned())).collect();
        for list in std::fs::read_dir(home).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("tcLogs"))) {
            let Ok(text) = std::fs::read_to_string(&list) else { continue };
            if let Some(now) = tclog::without(&text, &names) {
                // Whole or not at all: TestComplete may have it open.
                let half = list.with_extension("tcLogs.tmp");
                if std::fs::write(&half, now).and_then(|()| std::fs::rename(&half, &list)).is_err() {
                    let _ = std::fs::remove_file(&half);
                }
            }
        }
    }
    done.map(|()| gone.len())
}

/// Runs of a suite whose results are in a folder, the last one first.
pub fn runs(results: &Path, suite: &str) -> Vec<Past> {
    let folders = std::fs::read_dir(results).into_iter().flatten().flatten().map(|e| e.path());
    let mut out: Vec<Past> = folders.filter_map(|f| Past::read(&f)).filter(|p| p.suite.eq_ignore_ascii_case(suite)).collect();
    out.sort_by(|a, b| b.ended.cmp(&a.ended).then_with(|| b.folder.cmp(&a.folder)));
    out
}

/// A test that failed and was run again at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct Again {
    pub folder: PathBuf,
    /// It went well the second time: it cannot be trusted.
    pub good: bool,
}

/// How each test of a run went when it was repeated. Each repetition has its folder; the tests that open the program go before.
pub fn again(folder: &Path, tests: &[TestResult]) -> Vec<Option<Again>> {
    let mut out = vec![None; tests.len()];
    for f in std::fs::read_dir(folder.join("repeated")).into_iter().flatten().flatten().map(|e| e.path()) {
        let Some(last) = trace::read(&f.join(RESULTS)).ok().and_then(|mut r| r.pop()) else { continue };
        for (_, o) in tests.iter().zip(&mut out).filter(|(t, _)| t.project == last.project && t.name == last.name && !t.errors().is_empty()) {
            *o = Some(Again { folder: f.clone(), good: last.errors().is_empty() && !last.skipped });
        }
    }
    out
}

/// A date of TestComplete: days since the 30th of December of 1899, in the time of here.
pub(crate) fn local(days: f64) -> SystemTime {
    use windows_sys::Win32::{Foundation::FILETIME, System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime}};
    let ticks = ((days + 109_205.0) * 864e9).round() as u64;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut here, mut utc, mut out) = unsafe { (std::mem::zeroed(), std::mem::zeroed(), std::mem::zeroed::<FILETIME>()) };
    if unsafe { FileTimeToSystemTime(&file, &mut here) == 0 || TzSpecificLocalTimeToSystemTime(std::ptr::null(), &here, &mut utc) == 0 || SystemTimeToFileTime(&utc, &mut out) == 0 } {
        return UNIX_EPOCH;
    }
    let ticks = u64::from(out.dwHighDateTime) << 32 | u64::from(out.dwLowDateTime);
    UNIX_EPOCH + std::time::Duration::from_micros(ticks.saturating_sub(116_444_736_000_000_000) / 10)
}

/// `25/12/2026 17:08:46`, in the time of here.
pub fn date(at: SystemTime) -> String {
    use windows_sys::Win32::{Foundation::FILETIME, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    // From 1601, in tenths of a microsecond.
    let ticks = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64 * 10) + 116_444_736_000_000_000;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut t) = unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    if unsafe { FileTimeToSystemTime(&file, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut t) == 0 } {
        return String::new();
    }
    format!("{:02}/{:02}/{:04} {:02}:{:02}:{:02}", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond)
}

/// Kinds of message that can be hidden. The folders are seen when something in them is.
pub const KINDS: [&str; 5] = ["Error", "Warning", "Message", "Event", "Checkpoint"];

/// What is seen of the log of a test.
#[derive(Clone, PartialEq)]
pub struct Filter {
    pub kinds: [bool; KINDS.len()],
}

impl Default for Filter {
    fn default() -> Filter {
        Filter { kinds: [true; KINDS.len()] }
    }
}

impl Filter {
    fn lets(&self, l: &Line) -> bool {
        KINDS.iter().position(|k| *k == l.level).is_some_and(|i| self.kinds[i])
    }

    pub fn is_whole(&self) -> bool {
        self.kinds.iter().all(|k| *k)
    }
}

/// How the lines of a log are one inside another.
pub struct Outline {
    /// Folder that each line is in.
    parents: Vec<Option<usize>>,
    /// The worst thing in each folder: 2 an error, 1 a warning.
    pub worst: Vec<u8>,
}

impl Outline {
    pub fn new(log: &[Line]) -> Outline {
        let (mut parents, mut worst, mut open): (Vec<Option<usize>>, _, Vec<usize>) = (Vec::with_capacity(log.len()), vec![0; log.len()], vec![]);
        for (i, l) in log.iter().enumerate() {
            while open.last().is_some_and(|o| log[*o].depth >= l.depth) {
                open.pop();
            }
            parents.push(open.last().copied());
            let bad = match l.level.as_str() { "Error" => 2, "Warning" => 1, _ => 0 };
            for o in &open {
                worst[*o] = bad.max(worst[*o]);
            }
            if l.level == "Folder" {
                open.push(i);
            }
        }
        Outline { parents, worst }
    }

    /// Folders where nothing went wrong: they begin closed.
    pub fn quiet(&self, log: &[Line]) -> HashSet<usize> {
        (0..log.len()).filter(|i| log[*i].level == "Folder" && self.worst[*i] < 2).collect()
    }

    /// Folders that a line is in, the nearest first.
    pub fn above(&self, line: usize) -> Vec<usize> {
        std::iter::successors(self.parents.get(line).copied().flatten(), |i| self.parents[*i]).collect()
    }

    /// Lines to be shown. Looking for something, or without some kinds, everything that is left is seen, whatever is closed.
    pub fn shown(&self, log: &[Line], filter: &Filter, looking: Option<&dyn Fn(&Line) -> bool>, closed: &HashSet<usize>) -> Vec<usize> {
        if looking.is_none() && filter.is_whole() {
            let mut hidden = vec![false; log.len()];
            for i in 0..log.len() {
                hidden[i] = self.parents[i].is_some_and(|p| hidden[p] || closed.contains(&p));
            }
            return (0..log.len()).filter(|i| !hidden[*i]).collect();
        }
        let mut seen = vec![false; log.len()];
        for i in (0..log.len()).rev() {
            let l = &log[i];
            let wanted = if l.level == "Folder" { looking.is_some() && filter.is_whole() } else { filter.lets(l) };
            seen[i] |= wanted && looking.is_none_or(|f| f(l));
            if let Some(p) = self.parents[i].filter(|_| seen[i]) {
                seen[p] = true;
            }
        }
        (0..log.len()).filter(|i| seen[*i]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log() -> Vec<Line> {
        [(0, "Message", "start"), (0, "Folder", "Good"), (1, "Checkpoint", "one"), (0, "Folder", "Bad"), (1, "Folder", "Inner"), (2, "Error", "broken"), (1, "Warning", "slow"), (0, "Message", "end")]
            .map(|(depth, level, text)| Line { seconds: 0.0, depth, level: level.into(), text: text.into(), ..Line::default() }).to_vec()
    }

    #[test]
    fn folders_with_errors_begin_open() {
        let (log, all) = (log(), Filter::default());
        let o = Outline::new(&log);
        assert_eq!(o.worst, [0, 0, 0, 2, 2, 0, 0, 0]);
        let closed = o.quiet(&log);
        assert_eq!(o.shown(&log, &all, None, &closed), [0, 1, 3, 4, 5, 6, 7]);
        assert_eq!(o.shown(&log, &all, None, &HashSet::from([3])), [0, 1, 2, 3, 7]);
        assert_eq!(o.above(5), [4, 3]);
    }

    #[test]
    fn what_is_looked_for_is_seen_with_its_folders() {
        let log = log();
        let o = Outline::new(&log);
        let closed = HashSet::from([1, 3, 4]);
        let only = |kind: &str| Filter { kinds: KINDS.map(|k| k == kind) };
        assert_eq!(o.shown(&log, &only("Error"), None, &closed), [3, 4, 5]);
        assert_eq!(o.shown(&log, &Filter::default(), Some(&|l| l.text == "one"), &closed), [1, 2]);
        assert_eq!(o.shown(&log, &Filter::default(), Some(&|l| l.text == "Inner"), &closed), [3, 4]);
        assert!(o.shown(&log, &only("Error"), Some(&|l| l.text == "one"), &closed).is_empty());
    }

    #[test]
    fn a_run_is_known_by_its_first_lines() {
        let dir = std::env::temp_dir().join(format!("openguitest-log-{}", std::process::id()));
        for (name, text) in [
            ("a", r#"<?xml version="1.0"?><testsuite name="S &amp; T" tests="5" failures="2" errors="0" skipped="1" time="12.50"><testcase"#),
            ("b", r#"<testsuites><testsuite name="Other" tests="1"/></testsuites>"#), ("c", "nothing"),
        ] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            std::fs::write(dir.join(name).join(RESULTS), text).unwrap();
        }
        std::fs::create_dir_all(dir.join("empty")).unwrap();
        let found = runs(&dir, "s & t");
        assert_eq!(found.iter().map(|p| (p.tests, p.failed, p.skipped, p.seconds)).collect::<Vec<_>>(), [(5, 2, 1, 12.5)]);
        assert_eq!(runs(&dir, "other").len(), 1);
        // With what the runner says now, and with the name of the folder and the tests for those of before.
        std::fs::create_dir_all(dir.join("20261225-105330")).unwrap();
        std::fs::write(dir.join("20261225-105330").join(RESULTS), r#"<testsuite name="Old" tests="2"><testcase classname="Old.B &amp; C" name="x"/><testcase classname="Old.B &amp; C" name="y"/></testsuite>"#).unwrap();
        std::fs::write(dir.join("b").join(RESULTS), r#"<testsuite name="New" tests="1" timestamp="2026-12-25T10:53:59" projects="Open-A|B|C" runner="0.3.0-dev.2.a"/>"#).unwrap();
        let (old, new) = (&runs(&dir, "old")[0], &runs(&dir, "new")[0]);
        assert_eq!((old.when().as_str(), old.short().as_str(), old.of_project()), ("25/12/2026 10:53:30", "25/12 10:53", Some("B & C")));
        assert_eq!((new.when().as_str(), new.of_project()), ("25/12/2026 10:53:59", None));
        assert_eq!((old.version.as_deref(), new.version.as_deref()), (None, Some("0.3.0-dev.2.a")));
        assert_eq!(new.started.as_ref().unwrap().after(2.5), "10:54:01");
        assert!(found[0].when().len() == 19 && found[0].short().len() == 11, "{} {}", found[0].when(), found[0].short());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
