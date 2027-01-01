//! Test log, printed while running and saved as HTML (for people) and JUnit XML (for CI).

use crate::page;
use crate::settings::Pictures;
use crate::shots::Shots;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Message,
    Event,
    Checkpoint,
    Warning,
    Error,
    Folder,
}

#[derive(Clone)]
pub struct Entry {
    pub level: Level,
    pub text: String,
    /// How TestComplete says it, for its log. Empty in a folder that it does not have: those of a called test and of a group of steps.
    pub said: Option<String>,
    pub detail: String,
    pub depth: usize,
    pub at: f64,
    /// Keyword tests in progress, the outermost first, and the position of the step in each one:
    /// an index per level, from 0. Only for errors.
    pub steps: Vec<(String, Vec<usize>)>,
    /// File with a picture of the program, from the folder of the results.
    pub picture: Option<String>,
    /// Where it was done, in the picture.
    pub mark: Option<Mark>,
    /// What a control had when it was not as its stored table, in JSON.
    pub table: Option<String>,
    /// What was compared with a stored picture, file or document, and is not the same: its kind of file and what it has.
    pub new: Option<(String, Vec<u8>)>,
    pub link: Option<Link>,
    /// Its number in the test, that a script uses to put others inside of a folder.
    pub id: usize,
    pub look: Look,
    /// It is only a picture: `Log.Picture`.
    pub drawn: bool,
    /// Who called whom, the last one first, and whether the message says it: otherwise only where it was written is known.
    pub from: Vec<Called>,
    pub stacked: bool,
    /// Errors that TestComplete writes after this one and here are not apart: their text and their detail. They are only in its log, and do not count as others.
    pub also: Vec<(String, String)>,
}

/// A routine or a keyword test in progress.
#[derive(Clone, Debug, PartialEq)]
pub struct Called {
    /// Its key in the project, and its name.
    pub key: String,
    pub unit: String,
    /// As TestComplete counts them: from 0, the lines and also the steps of a test.
    pub line: u32,
    /// `Name('one',2)`
    pub text: String,
}

/// `LogAttributes` and the priority of a message: how it is seen, as a script says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub priority: i64,
    /// As Windows writes them: red is the lowest byte.
    pub back: Option<i64>,
    pub font: Option<i64>,
    /// The sum of what it has: bold 1, italic 2, underlined 4, struck out 8.
    pub style: i64,
    /// The folder of a test case or of a scenario: in the log of TestComplete, with its own kind.
    pub case: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look { priority: 300, back: None, font: None, style: 0, case: false }
    }
}

/// What an entry points to.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// A file that is kept, from the folder of the results.
    File(String),
    /// An address or a path, as the test says it.
    To(String),
}

/// A control and the place where it is clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// Left, top, right and bottom.
    pub area: [i32; 4],
    pub point: Option<(i32, i32)>,
}

/// Something that is going to be done in the program.
#[derive(Default)]
pub struct Action {
    pub text: String,
    /// How it is done, and to what.
    pub detail: String,
    /// In the screen.
    pub mark: Option<Mark>,
    /// How TestComplete says it.
    pub said: Option<String>,
}

/// What a test is in its project, as TestComplete names it.
#[derive(Clone, Default)]
pub struct Source {
    pub project: String,
    /// `KDT\{key}`, or `{key}Routine`.
    pub test: String,
    /// `KeywordTests - Name`, or `Script\Unit - Routine`.
    pub label: String,
    /// Its groups and itself, `Group / Test`, when any of them runs several times: `Group < Iteration 1 > / Test`.
    pub turn: String,
}

/// Folder with the pictures.
pub const PICTURES: &str = "pictures";

/// The same, with the files that the tests leave with `Log.File`.
pub const FILES: &str = "files";

/// What has gone over its time.
pub enum Due {
    Run,
    /// A project, by what its suite says.
    Project,
    /// An entry of the plan, by what the plan says.
    Item,
    /// A group of the plan, that all it has inside shares.
    Group,
    Test,
}

/// Errors with a picture in each test: the first ones explain the rest.
const FIRST: usize = 3;

/// Pictures of a test at most: one that goes round without end must not fill the disk.
const MOST: usize = 1000;

#[derive(Clone)]
pub struct TestResult {
    pub project: String,
    pub name: String,
    pub source: Source,
    /// When it began, as an OLE date.
    pub begun: f64,
    pub seconds: f64,
    pub entries: Vec<Entry>,
    /// What counts as a test in the summary of TestComplete, in the order in which they ended: the entry of the plan, those that a script begins with `aqTestCase`, and
    /// the scenarios. Without a list, only the entry does.
    pub cases: Option<Vec<Case>>,
}

/// A test inside of an entry of the plan.
#[derive(Clone)]
pub struct Case {
    pub name: String,
    /// Its entries of the log.
    pub range: std::ops::Range<usize>,
    pub begun: f64,
    pub seconds: f64,
}

/// A test as the summary counts it.
pub struct Counted<'a> {
    pub project: &'a str,
    pub name: String,
    pub begun: f64,
    pub seconds: f64,
    /// As this program says them, and as TestComplete does.
    pub errors: Vec<(String, String)>,
    pub warnings: Vec<String>,
    /// Those that only TestComplete writes, `Entry::also`.
    pub also: Vec<String>,
}

/// The tests of a run, as TestComplete counts them. One that has others inside does not have their errors: it says that they failed.
pub fn counted(results: &[TestResult]) -> Vec<Counted<'_>> {
    let mut out = Vec::new();
    for r in results {
        let whole = [Case { name: r.name.clone(), range: 0..r.entries.len(), begun: r.begun, seconds: r.seconds }];
        let cases = r.cases.as_deref();
        let all = cases.unwrap_or(&whole);
        let failed = |c: &Case| r.entries[c.range.clone()].iter().any(|e| e.level == Level::Error);
        for (i, c) in all.iter().enumerate() {
            // Those that ended before it and began after it, but for those that are inside of another one.
            let inside: Vec<&Case> = all[..i].iter().filter(|x| x.range.start >= c.range.start && x.range.end <= c.range.end && x.begun >= c.begun).collect();
            let children: Vec<&Case> = inside.iter().copied().filter(|x| !inside.iter().any(|y| !std::ptr::eq(*x, *y) && y.range.start <= x.range.start && y.range.end >= x.range.end && !y.range.is_empty())).collect();
            // The entry goes without its groups.
            let mut one = Counted { project: &r.project, name: if cases.is_some() { c.name.clone() } else { r.name.rsplit(" / ").next().unwrap_or(&r.name).into() }, begun: c.begun, seconds: c.seconds, errors: vec![], warnings: vec![], also: vec![] };
            for (at, e) in r.entries.iter().enumerate().take(c.range.end).skip(c.range.start) {
                if let Some(child) = children.iter().find(|x| x.range.contains(&at)) {
                    if at == child.range.start && failed(child) {
                        let said = format!("The child test {} failed", child.name);
                        one.errors.push((said.clone(), said));
                    }
                    continue;
                }
                one.also.extend(e.also.iter().map(|a| a.0.clone()));
                match e.level {
                    Level::Error => one.errors.push((e.text.clone(), e.said.clone().unwrap_or_else(|| e.text.clone()))),
                    Level::Warning => one.warnings.push(e.text.clone()),
                    _ => {}
                }
            }
            out.push(one);
        }
    }
    out
}

impl TestResult {
    pub fn count(&self, level: Level) -> usize {
        self.entries.iter().filter(|e| e.level == level).count()
    }
}

pub struct Log {
    pub results: RefCell<Vec<TestResult>>,
    /// The folders that are open, by their numbers. The last one takes what is written.
    open: RefCell<Vec<usize>>,
    /// How the next message is seen, and the folder where it goes, when they are said.
    pub dress: Cell<Option<(Look, Option<usize>)>>,
    /// Between `LockEvents` and `UnlockEvents`: how many are kept for an error, and those.
    locked: RefCell<Option<(usize, Vec<Entry>)>>,
    started: Cell<Instant>,
    pub enabled: Cell<bool>,
    /// Where the run is, as in `Entry::steps`.
    pub steps: RefCell<Vec<(String, Vec<usize>)>>,
    /// Where an error happened that is on its way out of the test, to be written down there.
    failed: RefCell<Option<Vec<(String, Vec<usize>)>>>,
    /// How TestComplete says what is going to be written next.
    said: RefCell<Option<String>>,
    /// Where the next message comes from, and whether it says it.
    pub from: RefCell<Option<(Vec<Called>, bool)>>,
    new: RefCell<Option<(String, Vec<u8>)>>,
    /// A test ends at its first error.
    pub stops: Cell<bool>,
    stopping: Cell<bool>,
    /// The number of the last message that was going to be written, or nothing when it was not: the log is locked or off, or whoever answers its event has kept it out.
    pub written: Cell<Option<usize>>,
    /// It is the project what says that it ends, and not who runs it.
    pub told_to_stop: Cell<bool>,
    /// It has ended so.
    by_project: Cell<bool>,
    /// How many tests are going to run.
    pub total: Cell<usize>,
    /// What somebody asks of the run with the buttons of its window.
    pub hold: std::sync::Arc<crate::hold::Hold>,
    /// When the test in progress has to end.
    pub until: Cell<Option<Instant>>,
    /// When the whole run has to end, and whether it has been said.
    pub limit: Cell<Option<Instant>>,
    /// When the project in progress has to end, by what its suite says.
    pub project: Cell<Option<Instant>>,
    /// The same, of the entry of the plan in progress.
    pub item: Cell<Option<Instant>>,
    /// The same, of the groups that it is in: each one, once.
    pub groups: RefCell<Vec<(usize, Instant)>>,
    over: Cell<bool>,
    /// Project and test of those that did not run because another one failed.
    pub skipped: RefCell<Vec<(String, String)>>,
    pub formats: Cell<crate::settings::Formats>,
    /// Where it is written as TestComplete does.
    pub keeper: RefCell<Option<crate::tclog::Keeper>>,
    pictures: Cell<Pictures>,
    /// Without them, there is nowhere to leave the pictures.
    shots: RefCell<Option<Shots>>,
    /// The folder of the results, when something is kept there.
    folder: RefCell<Option<PathBuf>>,
    /// How they are run, when it is not as usual: with the real mouse, in a slow computer.
    pub how: RefCell<String>,
    /// The texts of `Indicator`, the last one is what is seen.
    pub indicator: RefCell<Vec<String>>,
    quiet: bool,
}

impl Log {
    pub fn new(quiet: bool) -> Log {
        Log { results: Default::default(), open: Default::default(), dress: Default::default(), locked: Default::default(), started: Cell::new(Instant::now()), enabled: Cell::new(true), steps: Default::default(), failed: Default::default(), said: Default::default(), from: Default::default(), new: Default::default(), stops: Cell::new(false), stopping: Cell::new(false), told_to_stop: Cell::new(false), by_project: Cell::new(false), written: Cell::new(None), total: Cell::new(0), hold: Default::default(), until: Cell::new(None), limit: Cell::new(None), project: Cell::new(None), item: Cell::new(None), groups: Default::default(), folder: Default::default(), over: Cell::new(false), skipped: Default::default(), formats: Default::default(), keeper: Default::default(), pictures: Default::default(), shots: Default::default(), how: Default::default(), indicator: Default::default(), quiet }
    }

    /// Changes the texts of the indicator, that the status window shows.
    pub fn point_out(&self, change: impl FnOnce(&mut Vec<String>)) -> crate::value::Value {
        let mut all = self.indicator.borrow_mut();
        change(&mut all);
        let now = all.last().cloned().unwrap_or_default();
        crate::status::with(|s| s.indicator = now);
        crate::value::Value::Empty
    }

    /// When there are pictures, and the folder of the results.
    pub fn keep_pictures(&self, when: Pictures, folder: &Path) {
        self.pictures.set(when);
        *self.shots.borrow_mut() = Some(Shots::new(folder));
        *self.folder.borrow_mut() = Some(folder.into());
    }

    /// Removes the pictures of this run, and nothing else that there may be in their folder.
    pub fn drop_pictures(&self, folder: &Path) {
        for p in self.results.borrow().iter().flat_map(|r| &r.entries).filter_map(|e| e.picture.as_ref()) {
            let _ = std::fs::remove_file(folder.join(p));
        }
        for f in self.results.borrow().iter().flat_map(|r| &r.entries).filter_map(|e| if let Some(Link::File(f)) = &e.link { Some(f) } else { None }) {
            let _ = std::fs::remove_file(folder.join(f));
        }
        for d in [PICTURES, FILES] {
            let _ = std::fs::remove_dir(folder.join(d));
        }
    }

    /// How TestComplete says what comes next, when its log is written.
    pub fn as_testcomplete(&self, said: impl FnOnce() -> Option<String>) {
        *self.said.borrow_mut() = if self.keeper.borrow().is_some() { said() } else { None };
    }

    /// Takes what `as_testcomplete` left, for what comes later.
    pub fn hold(&self) -> Option<String> {
        self.said.take()
    }

    /// Something is going to be done in the program and nothing is written: the last picture is not of now any more.
    pub fn quiet_action(&self) {
        self.written.set(None);
        if let Some(s) = &mut *self.shots.borrow_mut() {
            s.stale();
        }
    }

    /// Something that is going to be done in the program. It has its picture only when each step has it.
    pub fn action(&self, said: impl FnOnce() -> Action) {
        self.written.set(None);
        if self.enabled.get() {
            let said = said();
            self.as_testcomplete(|| said.said.clone());
            self.write(Level::Event, said.text, said.detail, said.mark, self.pictures.get() == Pictures::Steps);
        }
        if let Some(s) = &mut *self.shots.borrow_mut() {
            s.stale();
        }
    }

    /// The picture for the entry that is going to be the number `at` of the test in progress.
    fn picture(&self, level: Level, test: usize, r: &TestResult) -> Option<String> {
        let wanted = match self.pictures.get() {
            _ if level == Level::Folder => false,
            Pictures::Errors => level == Level::Error && r.count(Level::Error) < FIRST,
            _ => level == Level::Error && r.count(Level::Error) < FIRST || r.entries.iter().filter(|e| e.picture.is_some()).count() < MOST,
        };
        let mut shots = self.shots.borrow_mut();
        let shots = shots.as_mut().filter(|_| wanted)?;
        let pid = crate::status::with(|s| s.pid).filter(|p| *p != 0)?;
        shots.take(format!("{PICTURES}/{test}-{}.png", r.entries.len()), level == Level::Error, || crate::screen::capture(pid))
    }

    #[cfg(test)]
    pub fn start(&self, project: &str, name: &str) {
        self.start_from(project, name, Source::default());
    }

    pub fn start_from(&self, project: &str, name: &str, source: Source) {
        self.open.borrow_mut().clear();
        self.dress.take();
        self.locked.take();
        self.started.set(Instant::now());
        self.enabled.set(true);
        self.steps.borrow_mut().clear();
        self.failed.take();
        self.stopping.set(false);
        self.by_project.set(false);
        self.results.borrow_mut().push(TestResult { project: project.into(), name: name.into(), source, begun: crate::dates::now(), seconds: 0.0, entries: vec![], cases: None });
    }

    /// From now on, the tests that end are counted, and nothing else.
    pub fn count_cases(&self) {
        self.results.borrow_mut().last_mut().into_iter().for_each(|r| r.cases = Some(vec![]));
    }

    pub fn end_case(&self, name: &str, from: usize, begun: f64, seconds: f64) {
        if let Some(r) = self.results.borrow_mut().last_mut() {
            let range = from..r.entries.len();
            r.cases.get_or_insert_default().push(Case { name: name.into(), range, begun, seconds });
        }
    }

    /// Closes the test in progress and returns its number of errors.
    pub fn finish(&self) -> usize {
        let last = self.results.borrow().last().and_then(|r| r.entries.iter().map(|e| e.id).max());
        if let Some(id) = last.filter(|_| self.by_project.take()) {
            self.also(id, &[(crate::said::STOPPED, "The project, or the entry of the plan, stops at the first error (On error). To go on after one, choose Continue running there.".into())]);
        }
        let mut all = self.results.borrow_mut();
        let Some(r) = all.last_mut() else { return 0 };
        r.seconds = self.started.get().elapsed().as_secs_f64();
        r.count(Level::Error)
    }

    pub fn add(&self, level: Level, text: impl Into<String>, detail: impl Into<String>) {
        self.write(level, text.into(), detail.into(), None, true);
    }

    /// Where the next message goes: its position, and how deep. A folder may have been left before.
    fn place(&self, r: &TestResult, folder: Option<usize>) -> (usize, usize) {
        let find = |id: usize| r.entries.iter().rposition(|e| e.id == id && e.level == Level::Folder);
        let Some(i) = folder.and_then(find).or_else(|| self.open.borrow().iter().rev().find_map(|id| find(*id))) else { return (r.entries.len(), 0) };
        let depth = r.entries[i].depth;
        (r.entries[i + 1..].iter().position(|e| e.depth <= depth).map_or(r.entries.len(), |n| i + 1 + n), depth + 1)
    }

    /// Gives its position in the test, or nothing when it is not written.
    fn write(&self, level: Level, text: String, detail: String, mark: Option<Mark>, seen: bool) -> Option<usize> {
        self.written.set(None);
        let said = self.said.take();
        let new = self.new.take().filter(|_| level == Level::Error);
        let (from, stacked) = self.from.take().unwrap_or_default();
        let (look, folder) = self.dress.take().unwrap_or_default();
        if !self.enabled.get() {
            return None;
        }
        if matches!(level, Level::Error | Level::Warning) {
            // Those that were kept say how it got here.
            let kept = self.locked.borrow_mut().as_mut().map(|l| std::mem::take(&mut l.1)).unwrap_or_default();
            if let Some(r) = self.results.borrow_mut().last_mut() {
                for e in kept {
                    let (i, depth) = self.place(r, None);
                    r.entries.insert(i, Entry { id: r.entries.len(), depth, ..e });
                }
            }
        }
        let (at, depth) = self.results.borrow().last().map_or((0, 0), |r| self.place(r, folder));
        let entry = Entry { level, text, said, detail, look, depth, id: 0, drawn: false, from, stacked, at: self.started.get().elapsed().as_secs_f64(), picture: None, mark: None, table: None, new, link: None, also: vec![],
            steps: if level == Level::Error { self.failed.take().unwrap_or_else(|| self.steps.borrow().clone()) } else { vec![] } };
        if level == Level::Event && let Some((most, kept)) = &mut *self.locked.borrow_mut() {
            if *most > 0 {
                if kept.len() == *most {
                    kept.remove(0);
                }
                kept.push(entry);
            }
            return None;
        }
        crate::status::log(&entry);
        if level == Level::Error {
            crate::status::error();
        }
        if level == Level::Error && self.stops.get() {
            self.stopping.set(true);
        }
        if !self.quiet {
            println!("{}", line(&entry));
        }
        let mut results = self.results.borrow_mut();
        let test = results.len().saturating_sub(1);
        let r = results.last_mut()?;
        {
            let seen = seen.then(|| self.picture(level, test, r)).flatten();
            // In the measures of the picture, that are not always those of the screen.
            let inside = |x: i32, y: i32| self.shots.borrow().as_ref().and_then(|s| s.inside(x, y));
            let mark = mark.filter(|_| seen.is_some()).and_then(|m| {
                let ((left, top), (right, bottom)) = (inside(m.area[0], m.area[1])?, inside(m.area[2], m.area[3])?);
                Some(Mark { area: [left, top, right, bottom], point: m.point.and_then(|p| inside(p.0, p.1)) })
            });
            self.written.set(Some(r.entries.len()));
            r.entries.insert(at, Entry { picture: seen, mark, id: r.entries.len(), ..entry });
        }
        Some(at)
    }

    /// Changes a message that has just been written.
    fn with(&self, at: Option<usize>, change: impl FnOnce(&mut Entry)) {
        if let Some(e) = at.and_then(|i| self.results.borrow_mut().last_mut()?.entries.get_mut(i).map(|e| change(e))) {
            let () = e;
        }
    }

    /// What TestComplete writes besides a message: as errors, and only in its log.
    pub fn also(&self, id: usize, all: &[(&str, String)]) {
        if self.keeper.borrow().is_none() {
            return;
        }
        if let Some(e) = self.results.borrow_mut().last_mut().and_then(|r| r.entries.iter_mut().find(|e| e.id == id)) {
            e.also.extend(all.iter().map(|(t, d)| ((*t).to_string(), d.clone())));
        }
    }

    /// The test ends because of an error, and its project says so: TestComplete writes it when the test has ended, after what it does to leave everything as it was.
    pub fn stopped_by_error(&self) {
        self.by_project.set(self.told_to_stop.get());
    }

    /// What was written as done, in the message of that number, has not been done.
    pub fn was_not(&self, id: usize, text: &str, said: String) {
        let mut all = self.results.borrow_mut();
        let Some(e) = all.last_mut().and_then(|r| r.entries.iter_mut().find(|e| e.id == id)) else { return };
        e.level = Level::Message;
        e.text = text.into();
        e.said = e.said.is_some().then_some(said);
        if !self.quiet {
            println!("{}", line(e));
        }
    }

    /// What the next error has found in the place of something stored, to be able to keep it. One that is too big is not.
    pub fn found(&self, ending: &str, data: Vec<u8>) {
        *self.new.borrow_mut() = Some((ending.to_lowercase(), data)).filter(|n| n.1.len() <= 20 << 20);
    }

    /// An error of a table, with what the control had when it is known.
    pub fn add_table(&self, text: String, table: Option<String>) {
        let at = self.write(Level::Error, text, String::new(), None, true);
        self.with(at, |e| e.table = table);
    }

    /// A message with a picture that the test gives. It is kept whatever pictures there are of the run. Says where its file is, or nothing when
    /// this run keeps none.
    pub fn add_picture(&self, text: String, detail: String, picture: &crate::screen::Picture) -> String {
        self.keep_picture(Level::Message, text, detail, picture, true)
    }

    pub fn add_picture_as(&self, level: Level, text: String, detail: String, picture: &crate::screen::Picture) -> String {
        self.keep_picture(level, text, detail, picture, false)
    }

    fn keep_picture(&self, level: Level, text: String, detail: String, picture: &crate::screen::Picture, drawn: bool) -> String {
        if !self.enabled.get() {
            self.dress.take();
            return String::new();
        }
        let name = {
            let all = self.results.borrow();
            all.last().map(|r| format!("{PICTURES}/{}-{}.png", all.len() - 1, r.entries.len()))
        };
        let copy = || crate::screen::Picture { rgb: picture.rgb.clone(), ..*picture };
        let file = name.as_ref().and_then(|n| self.shots.borrow().as_ref()?.keep(n, copy()));
        let at = self.write(level, if text.is_empty() { "Picture".into() } else { text }, detail, None, false);
        self.with(at, |e| {
            e.drawn = drawn;
            e.picture = name.filter(|_| file.is_some());
        });
        file.map(|f| f.display().to_string()).unwrap_or_default()
    }

    /// Where the next file of the test would be kept, from the folder of the results and whole; nothing when this run keeps none.
    pub fn place_of(&self, source: &Path) -> Option<(String, PathBuf)> {
        let all = self.results.borrow();
        let extension = source.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy()));
        let name = format!("{FILES}/{}-{}{extension}", all.len().checked_sub(1)?, all.last()?.entries.len());
        let whole = self.folder.borrow().as_ref()?.join(&name);
        Some((name, whole))
    }

    /// A message that points to something.
    pub fn add_link(&self, text: String, detail: String, link: Option<Link>) {
        let at = self.write(Level::Message, text, detail, None, false);
        self.with(at, |e| e.link = link);
    }

    /// Whether the test in progress, or the whole run, has gone over its longest time, or somebody wants it to end.
    pub fn late(&self) -> bool {
        self.until.get().is_some_and(|t| Instant::now() > t) || self.expired() || self.hold.stops()
    }

    /// Whether the whole run has gone over its longest time.
    pub fn expired(&self) -> bool {
        self.limit.get().is_some_and(|t| Instant::now() > t)
    }

    /// What has gone over its time. Only once each: what the test does to clean up afterwards still runs.
    pub fn due(&self) -> Option<Due> {
        let gone = |t: &Cell<Option<Instant>>| t.get().is_some_and(|t| Instant::now() > t) && t.take().is_some();
        if self.expired() && !self.over.replace(true) {
            self.until.set(None);
            self.project.set(None);
            Some(Due::Run)
        } else if gone(&self.project) {
            Some(Due::Project)
        } else if gone(&self.item) {
            Some(Due::Item)
        } else if self.spent() {
            Some(Due::Group)
        } else if gone(&self.until) {
            Some(Due::Test)
        } else {
            None
        }
    }

    /// Whether a group has gone over its time.
    fn spent(&self) -> bool {
        let mut all = self.groups.borrow_mut();
        let late = all.iter().position(|g| Instant::now() > g.1);
        late.is_some_and(|i| all.remove(i).0 != usize::MAX)
    }

    /// Whether an error has to end the test. Once.
    pub fn stopping(&self) -> bool {
        self.stopping.replace(false)
    }

    /// Into a list of steps, one level deeper.
    pub fn enter(&self) {
        if let Some((_, at)) = self.steps.borrow_mut().last_mut() {
            at.push(0);
        }
    }

    pub fn step(&self, i: usize) {
        self.failed.take();
        if let Some(last) = self.steps.borrow_mut().last_mut().and_then(|(_, at)| at.last_mut()) {
            *last = i;
        }
    }

    pub fn leave(&self, by_error: bool) {
        if by_error && self.failed.borrow().is_none() {
            *self.failed.borrow_mut() = Some(self.steps.borrow().clone());
        }
        if let Some((_, at)) = self.steps.borrow_mut().last_mut() {
            at.pop();
        }
    }

    /// The next folder is that of a test case.
    pub fn as_case(&self) {
        self.dress.set(Some((Look { case: true, ..Look::default() }, None)));
    }

    pub fn push_folder(&self, name: &str) {
        let id = self.new_folder(name, "");
        self.enter_folder(id);
    }

    /// Its number. What is written does not go in it yet.
    pub fn new_folder(&self, name: &str, detail: &str) -> Option<usize> {
        let at = self.write(Level::Folder, name.into(), detail.into(), None, true)?;
        self.results.borrow().last().map(|r| r.entries[at].id)
    }

    /// One that is not there does not take anything, but it has to be left too.
    pub fn enter_folder(&self, id: Option<usize>) {
        self.open.borrow_mut().push(id.unwrap_or(usize::MAX));
    }

    /// What comes next has the highest priority, as TestComplete gives to some of its checkpoints.
    pub fn highest(&self) {
        self.dress.set(Some((Look { priority: 500, ..Look::default() }, None)));
    }

    /// `LockEvents`, with how many of them are kept; or nothing, `UnlockEvents`.
    pub fn lock_events(&self, keep: Option<usize>) {
        *self.locked.borrow_mut() = keep.map(|n| (n, vec![]));
    }

    /// How many messages of a kind there are in the test, or in one of its folders.
    pub fn how_many(&self, folder: Option<i64>, wanted: impl Fn(&Entry) -> bool) -> usize {
        let all = self.results.borrow();
        let Some(r) = all.last() else { return 0 };
        let own = |e: &&Entry| e.said.as_deref() != Some("") || e.level != Level::Folder;
        match folder {
            None => r.entries.iter().filter(own).filter(|e| wanted(e)).count(),
            Some(id) => r.entries.iter().position(|e| e.id as i64 == id && e.level == Level::Folder)
                .map_or(0, |i| r.entries[i + 1..].iter().take_while(|e| e.depth > r.entries[i].depth).filter(own).filter(|e| wanted(e)).count()),
        }
    }

    /// A folder that is only of this program, for a called test or a group of steps: TestComplete puts what is said there next to the rest.
    pub fn push_own(&self, test: &str) {
        *self.said.borrow_mut() = Some(String::new());
        self.push_folder(test);
    }

    pub fn pop_folder(&self) {
        self.open.borrow_mut().pop();
    }

    pub fn save(&self, folder: &Path, title: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        let (results, formats) = (self.results.borrow(), self.formats.get());
        if let Some(s) = &*self.shots.borrow() {
            s.wait();
        }
        for (t, r) in results.iter().enumerate().filter(|_| formats.junit) {
            for (i, table) in r.entries.iter().enumerate().filter_map(|(i, e)| Some((i, e.table.as_ref()?))) {
                std::fs::create_dir_all(folder.join("tables"))?;
                std::fs::write(folder.join(table_path(t, i)), table)?;
            }
            for (i, (ending, data)) in r.entries.iter().enumerate().filter_map(|(i, e)| Some((i, e.new.as_ref()?))) {
                std::fs::create_dir_all(folder.join("new"))?;
                std::fs::write(folder.join(new_path(t, i, ending)), data)?;
            }
        }
        let skipped = self.skipped.borrow();
        if formats.log {
            std::fs::write(folder.join("log.txt"), plain(&results, &skipped, self.total.get()))?;
        }
        if formats.html {
            std::fs::write(folder.join("report.html"), page::html(&results, &skipped, title, &self.how.borrow()))?;
            std::fs::write(folder.join("report.css"), page::style(results.len()))?;
        }
        if formats.junit {
            std::fs::write(folder.join("junit.xml"), junit(&results, &skipped, title, folder))?;
        }
        if let Some(k) = &mut *self.keeper.borrow_mut() {
            // The run does not depend on it.
            if let Err(e) = k.write(&results, &skipped, folder) {
                eprintln!("warning: the log cannot be kept in {}: {e}", k.folder().display());
            }
        }
        Ok(())
    }
}

fn line(e: &Entry) -> String {
    let mark = match e.level {
        Level::Message => " ",
        Level::Event => "·",
        Level::Checkpoint => "✓",
        Level::Warning => "!",
        Level::Error => "✗",
        Level::Folder => "▸",
    };
    format!("{:8.2}  {}{mark} {}", e.at, "  ".repeat(e.depth), e.text)
}

/// `Log.SaveResultsAs`: what there is until now, in the format of that number.
pub fn save_as(log: &Log, title: &str, to: &Path, format: i64, only_this: bool) -> std::io::Result<()> {
    let mut results = log.results.borrow().clone();
    if only_this {
        results = results.pop().into_iter().collect();
    }
    let folder = log.folder.borrow().clone().unwrap_or_default();
    let page = || page(&results, &[], title, &folder, true);
    let above = to.parent().unwrap_or(to);
    // As in TestComplete, it is not made.
    if !above.as_os_str().is_empty() && !above.is_dir() {
        return Err(std::io::Error::other(format!("the folder {} does not exist", above.display())));
    }
    match format {
        0 => {
            // A folder does too: then the file has the name of always.
            let file = if to.is_dir() || to.extension().is_none() { to.join("Description.tcLog") } else { to.into() };
            std::fs::create_dir_all(file.parent().unwrap_or(to))?;
            std::fs::write(file, crate::tclog::description(&results, title))
        }
        1 => page().into_iter().try_for_each(|(name, data)| {
            let file = to.join(name);
            std::fs::create_dir_all(file.parent().unwrap_or(to))?;
            std::fs::write(file, data)
        }),
        2 => std::fs::write(to, web_archive(&page())),
        3 => std::fs::write(to, crate::tclog::zip(&log.keeper.borrow().as_ref().map(|k| k.files()).unwrap_or_default())),
        4 => std::fs::write(to, crate::tclog::zip(&page())),
        5 => std::fs::write(to, junit(&results, &[], title, &folder)),
        _ => Err(std::io::Error::other("unknown format")),
    }
}

const CUT_SHORT: &str = "the run went over its longest time";

/// Why the others did not run: the last one that did says it.
pub fn why_not_run(results: &[TestResult]) -> &'static str {
    let aborted = results.last().is_some_and(|r| r.entries.iter().any(|e| e.level == Level::Error && e.text.contains(crate::hold::ABORTED)));
    if aborted { "the run was aborted by the user" } else if crate::CUT.load(std::sync::atomic::Ordering::Relaxed) { CUT_SHORT } else { "another test failed before" }
}

/// The same as on the console. `total`: how many were going to run, when it is known; one that is cut has fewer.
pub fn plain(results: &[TestResult], skipped: &[(String, String)], total: usize) -> String {
    let mut out = String::new();
    let total = total.max(results.len() + skipped.len());
    for (i, r) in results.iter().enumerate() {
        let errors = r.count(Level::Error);
        out += &format!("── ({}/{total}) {} · {}\n", i + 1, r.project, r.name);
        r.entries.iter().for_each(|e| out += &(line(e) + "\n"));
        out += &(if errors == 0 { "── right\n\n".to_string() } else { format!("── {errors} errors\n\n") });
    }
    for (i, (project, name)) in skipped.iter().enumerate() {
        out += &format!("── ({}/{total}) {project} · {name}\n── not run: {}\n\n", results.len() + i + 1, why_not_run(results));
    }
    out
}

/// The page and its pictures, to keep them together in another file. `folder` is where the pictures are.
pub fn page(results: &[TestResult], skipped: &[(String, String)], title: &str, folder: &Path, summed: bool) -> Vec<(String, Vec<u8>)> {
    // The same one may be in several places.
    let files: std::collections::BTreeSet<&String> = results.iter().flat_map(|r| &r.entries).flat_map(|e| [e.picture.as_ref(), if let Some(Link::File(f)) = &e.link { Some(f) } else { None }]).flatten().collect();
    let pictures = files.into_iter().filter_map(|f| Some((f.clone(), std::fs::read(folder.join(f)).ok()?)));
    let html = page::html(results, skipped, title, "");
    let html = if summed { html } else { page::without_summary(html) };
    [("index.htm".to_string(), html.into_bytes()), ("report.css".to_string(), page::style(results.len()).into_bytes())].into_iter().chain(pictures).collect()
}

/// A page and what it needs in a single file, as mail does it. The first one is the page. It has no address, or its own links would leave the file to go there; and the
/// others are called by their number, because without an address only that finds them.
pub fn web_archive(files: &[(String, Vec<u8>)]) -> String {
    const LIMIT: &str = "----=_OpenGUITest_0F1E2D3C4B5A";
    let mut out = format!("From: <OpenGUITest>\r\nSubject: Log of the run\r\nMIME-Version: 1.0\r\nContent-Type: multipart/related;\r\n\tboundary=\"{LIMIT}\";\r\n\ttype=\"text/html\"\r\n\r\nThis is a multi-part message in MIME format.\r\n");
    let mut page = files.first().map_or(String::new(), |f| crate::export::enlarging(&String::from_utf8_lossy(&f.1)));
    for link in crate::export::links(&page) {
        if let Some(i) = files.iter().skip(1).position(|f| f.0.replace('\\', "/") == crate::export::plain(&link)) {
            page = page.replace(&format!("=\"{link}\""), &format!("=\"cid:part{}@openguitest\"", i + 1));
        }
    }
    for (i, (name, data)) in files.iter().enumerate() {
        let kind = match Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
            Some("htm" | "html") => "text/html; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("txt" | "log" | "xml" | "json") => "text/plain; charset=utf-8",
            _ => "application/octet-stream",
        };
        let id = if i == 0 { String::new() } else { format!("Content-ID: <part{i}@openguitest>\r\n") };
        out += &format!("\r\n--{LIMIT}\r\nContent-Type: {kind}\r\nContent-Transfer-Encoding: base64\r\n{id}\r\n");
        let text = crate::steps::base64(if i == 0 { page.as_bytes() } else { data });
        for line in text.as_bytes().chunks(76) {
            out += std::str::from_utf8(line).unwrap_or("");
            out += "\r\n";
        }
    }
    out + &format!("\r\n--{LIMIT}--\r\n")
}

/// Escaped for HTML and XML. Control characters are not valid XML.
pub fn esc(s: &str) -> String {
    let clean: String = s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    clean.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// First line and not too long, for lists of failures.
fn summary(text: &str) -> String {
    let line = text.lines().next().unwrap_or("");
    let short: String = line.chars().take(200).collect();
    if short.len() < text.len() { short + "…" } else { short }
}

/// `Outer 2/0 > Inner 4`: for programs, from 0 and with "/"; for people, from 1 and with ".".
pub fn steps(list: &[(String, Vec<usize>)], first: usize, level: &str, then: &str) -> String {
    let one = |(test, at): &(String, Vec<usize>)| format!("{test} {}", at.iter().map(|i| (i + first).to_string()).collect::<Vec<_>>().join(level));
    list.iter().map(one).collect::<Vec<_>>().join(then)
}

fn new_path(test: usize, entry: usize, ending: &str) -> String {
    let dot = if ending.is_empty() { "" } else { "." };
    format!("new/{test}-{entry}{dot}{ending}")
}

fn table_path(test: usize, entry: usize) -> String {
    format!("tables/{test}-{entry}.json")
}

/// The summary that TestComplete makes with `/ExportSummary`: JUnit, with each project apart and only the errors. The tests that did not run are not in it.
pub fn short(results: &[TestResult], title: &str) -> String {
    let esc = |s: &str| esc(s).replace('\'', "&apos;");
    let failed = |all: &[&Counted]| all.iter().filter(|c| !c.errors.is_empty()).count();
    let every = counted(results);
    let mut projects: Vec<(&str, Vec<&Counted>, f64, f64)> = Vec::new();
    for r in results {
        match projects.iter_mut().find(|p| p.0 == r.project) {
            Some(p) => p.3 += r.seconds,
            None => projects.push((&r.project, every.iter().filter(|c| c.project == r.project).collect(), r.begun, r.seconds)),
        }
    }
    let all: Vec<&Counted> = every.iter().collect();
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"{}\" tests=\"{}\"  failures=\"{}\" errors=\"0\" time=\"{}\" >\n", esc(title), all.len(), failed(&all), results.iter().map(|r| r.seconds).sum::<f64>().round());
    let host = std::env::var("COMPUTERNAME").unwrap_or_default();
    for (name, tests, begun, seconds) in projects {
        out += &format!("  <testsuite name=\"{0}\" tests=\"{1}\" failures=\"{2}\" errors=\"0\" hostname=\"{3}\" time=\"{4}\" timestamp=\"{5}\">\n", esc(name), tests.len(), failed(&tests), esc(&host), seconds.round(), crate::dates::iso_here(begun));
        for t in tests {
            out += &format!("    <testcase name=\"{}\" time=\"{}\" classname=\"{}\">\n", esc(&t.name), t.seconds.round(), esc(name));
            for (_, said) in &t.errors {
                out += &format!("      <failure message=\"{}\"></failure>\n", esc(said));
            }
            out += "    </testcase>\n";
        }
        out += "  </testsuite>\n";
    }
    out + "</testsuites>\n"
}

/// JUnit as Jenkins and GitLab read it: every error of the test, its log, and the pictures as
/// attachments (Jenkins, with the "JUnit Attachments" plugin).
pub fn junit(results: &[TestResult], skipped: &[(String, String)], title: &str, folder: &Path) -> String {
    let failed = results.iter().filter(|r| r.count(Level::Error) > 0).count();
    let time: f64 = results.iter().map(|r| r.seconds).sum();
    let begun = |date: f64| format!(" timestamp=\"{}\"", crate::dates::iso(date));
    // To know what it was of without reading all of it.
    let mut projects: Vec<&str> = Vec::new();
    for p in results.iter().map(|r| r.project.as_str()).chain(skipped.iter().map(|s| s.0.as_str())) {
        if !projects.contains(&p) {
            projects.push(p);
        }
    }
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuite name=\"{0}\" tests=\"{1}\" failures=\"{failed}\" errors=\"0\" skipped=\"{2}\" time=\"{time:.2}\"{3} projects=\"{4}\" runner=\"{5}\">\n",
        esc(title), results.len() + skipped.len(), skipped.len(), results.first().map(|r| begun(r.begun)).unwrap_or_default(), esc(&projects.join("|")), env!("OPENGUITEST_VERSION")
    );
    for (t, r) in results.iter().enumerate() {
        out += &format!("  <testcase classname=\"{}.{}\" name=\"{}\" time=\"{:.2}\"{}>\n", esc(title), esc(&r.project), esc(&r.name), r.seconds, begun(r.begun));
        let errors: Vec<_> = r.entries.iter().enumerate().filter(|(_, e)| e.level == Level::Error).collect();
        if let Some((_, first)) = errors.first() {
            out += "    <properties>\n";
            for (i, (at, e)) in errors.iter().enumerate() {
                if !e.steps.is_empty() {
                    out += &format!("      <property name=\"error.{i}.steps\" value=\"{}\"/>\n", esc(&steps(&e.steps, 0, "/", " > ")));
                }
                if e.table.is_some() {
                    out += &format!("      <property name=\"error.{i}.table\" value=\"{}\"/>\n", table_path(t, *at));
                }
                if let Some((ending, _)) = &e.new {
                    out += &format!("      <property name=\"error.{i}.new\" value=\"{}\"/>\n", esc(&new_path(t, *at, ending)));
                }
            }
            out += "    </properties>\n";
            let all: Vec<_> = errors.iter().map(|(_, e)| esc(&e.text)).collect();
            out += &format!("    <failure message=\"{}\">{}</failure>\n", esc(&summary(&first.text)), all.join("\n"));
        }
        let mut log = String::new();
        for e in &r.entries {
            log += &format!("{:8.2}  {}{:?}: {}\n", e.at, "  ".repeat(e.depth), e.level, e.text);
            if let Some(p) = &e.picture {
                log += &format!("[[ATTACHMENT|{}]]\n", folder.join(p.replace('/', "\\")).display());
            }
            match &e.link {
                Some(Link::File(f)) => log += &format!("[[ATTACHMENT|{}]]\n", folder.join(f.replace('/', "\\")).display()),
                Some(Link::To(to)) => log += &format!("{to}\n"),
                None => {}
            }
        }
        out += &format!("    <system-out>{}</system-out>\n  </testcase>\n", esc(&log));
    }
    for (project, name) in skipped {
        out += &format!("  <testcase classname=\"{}.{}\" name=\"{}\" time=\"0\"><skipped message=\"not run: {}\"/></testcase>\n", esc(title), esc(project), esc(name), why_not_run(results));
    }
    out + "</testsuite>\n"
}

/// What a page can open: an address, or a file by its whole path. Anything else is only said.
pub fn address(to: &str) -> Option<String> {
    let low = to.to_ascii_lowercase();
    if ["http://", "https://", "file://"].iter().any(|p| low.starts_with(p)) {
        return Some(to.into());
    }
    Path::new(to).is_absolute().then(|| format!("file:///{}", to.replace('\\', "/").replace('%', "%25").replace('#', "%23").replace(' ', "%20")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_that_differs_keeps_what_the_control_had() {
        let log = Log::new(true);
        log.start("p", "t");
        log.add(Level::Message, "before", "");
        log.add(Level::Error, "another", "");
        log.add_table("differs".into(), Some("{}".into()));
        log.formats.set("junit".parse().unwrap());
        let folder = std::env::temp_dir().join(format!("openguitest-tables-{}", std::process::id()));
        log.save(&folder, "s").unwrap();
        let junit = std::fs::read_to_string(folder.join("junit.xml")).unwrap();
        assert!(junit.contains("name=\"error.1.table\" value=\"tables/0-2.json\"") && !junit.contains("error.0.table"));
        assert_eq!(std::fs::read_to_string(folder.join("tables/0-2.json")).unwrap(), "{}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn errors_say_the_step_where_they_happened() {
        let log = Log::new(true);
        log.start("p", "t");
        log.steps.borrow_mut().push(("Outer".into(), vec![]));
        log.enter();
        log.step(2);
        log.enter();
        log.step(3);
        log.add(Level::Error, "here", "");
        log.leave(true);
        log.leave(true);
        log.steps.borrow_mut().pop();
        log.add(Level::Error, "on its way out", "");
        let all = log.results.borrow();
        assert!(all[0].entries.iter().all(|e| steps(&e.steps, 0, "/", " > ") == "Outer 2/3"));
        assert!(junit(&all, &[("p".into(), "later".into())], "s", Path::new("x")).contains("name=\"error.1.steps\" value=\"Outer 2/3\""));
        let page = page::html(&all, &[], "s", "With the real mouse");
        assert!(page.contains("in Outer 3.4") && page.contains("<td>With the real mouse</td>"));
        assert!(plain(&all, &[("p".into(), "later".into())], 0).contains("✗ here\n") && plain(&all, &[], 0).contains("── 2 errors"));
        // Each one with its number: of all that there are, also of those that did not run or, when it was cut, of those that were going to.
        let text = plain(&all, &[("p".into(), "later".into())], 0);
        assert!(text.starts_with("── (1/2) ") && text.contains("── (2/2) p · later\n── not run") && plain(&all, &[], 7).starts_with("── (1/7) "), "{text}");
        let when = crate::dates::iso(all[0].begun);
        assert!(junit(&all, &[("q".into(), "later".into())], "s", Path::new("x")).contains(&format!("timestamp=\"{when}\" projects=\"p|q\" runner=\"{}\">", env!("OPENGUITEST_VERSION"))));
        assert!(junit(&all, &[("p".into(), "later".into())], "s", Path::new("x")).contains("tests=\"2\" failures=\"1\" errors=\"0\" skipped=\"1\""));
    }

    /// As TestComplete 15.86 wrote it for the same run.
    #[test]
    fn the_short_summary_is_that_of_testcomplete() {
        let log = Log::new(true);
        for (project, test, wrong) in [("Old", "One", &[][..]), ("New", "Outer / Two", &["bad <one>", "the 'b'"]), ("New", "Three", &[])] {
            log.start(project, test);
            log.add(Level::Warning, "careful", "");
            wrong.iter().for_each(|w| log.add(Level::Error, *w, ""));
            let mut all = log.results.borrow_mut();
            let last = all.last_mut().unwrap();
            (last.seconds, last.begun) = (1.6, 46384.5);
        }
        let said = short(&log.results.borrow(), "Asked");
        let here = crate::dates::iso_here(46384.5);
        assert!(here.starts_with("2026-12-28T12:00:00.000") && here.len() == 29, "{here}");
        let host = std::env::var("COMPUTERNAME").unwrap_or_default();
        assert_eq!(said, format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<testsuites name=\"Asked\" tests=\"3\"  failures=\"1\" errors=\"0\" time=\"5\" >
  <testsuite name=\"Old\" tests=\"1\" failures=\"0\" errors=\"0\" hostname=\"{host}\" time=\"2\" timestamp=\"{here}\">
    <testcase name=\"One\" time=\"2\" classname=\"Old\">
    </testcase>
  </testsuite>
  <testsuite name=\"New\" tests=\"2\" failures=\"1\" errors=\"0\" hostname=\"{host}\" time=\"3\" timestamp=\"{here}\">
    <testcase name=\"Two\" time=\"2\" classname=\"New\">
      <failure message=\"bad &lt;one&gt;\"></failure>
      <failure message=\"the &apos;b&apos;\"></failure>
    </testcase>
    <testcase name=\"Three\" time=\"2\" classname=\"New\">
    </testcase>
  </testsuite>
</testsuites>
"));
    }
}
