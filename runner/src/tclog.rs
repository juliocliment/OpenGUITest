//! The log as TestComplete keeps it, in the `Log` folder of the suite (`Keeper`), so that it is seen there and here in the
//! same way; and those that the TestComplete/TestExecute plugin of Jenkins reads (versions 14.10 and later):
//!   .tclogx  a ZIP with `Description.tcLog`, the totals, and `Summary.dat`, the projects and tests
//!   .htmlx   a ZIP with the page it shows, `index.htm`, and its pictures
//!   .mht     the same page and its pictures, in a single file that a browser opens

use crate::report::{Counted, Entry, Level, Link, Log, Source, TestResult};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Status of a test: right, with warnings, with errors.
fn status(r: &TestResult) -> usize {
    if r.count(Level::Error) > 0 { 2 } else { usize::from(r.count(Level::Warning) > 0) }
}

fn state_of(c: &Counted) -> usize {
    if !c.errors.is_empty() { 2 } else { usize::from(!c.warnings.is_empty()) }
}

/// These files have no state for it, and leaving it out or right would hide it: with a warning.
fn not_run((project, name): &(String, String), why: &str) -> TestResult {
    let warning = Entry { level: Level::Warning, text: format!("not run: {why}"), said: None, detail: String::new(), depth: 0, at: 0.0, steps: vec![], picture: None, mark: None, table: None, new: None, link: None, id: 0, look: Default::default(), drawn: false, from: vec![], stacked: false, also: vec![] };
    TestResult { project: project.clone(), name: name.clone(), source: Source::default(), begun: crate::dates::now(), seconds: 0.0, entries: vec![warning], cases: None }
}

/// The attributes of these files keep line breaks as references.
fn attribute(s: &str) -> String {
    crate::report::esc(s).replace('\n', "&#10;")
}

fn prp(name: &str, kind: char, value: impl std::fmt::Display) -> String {
    format!("<Prp name=\"{name}\" type=\"{kind}\" value=\"{}\"/>", attribute(&value.to_string()))
}

fn node(name: &str, inside: &str) -> String {
    format!("<Node name=\"{name}\">{inside}</Node>")
}

fn document(inside: &str) -> Vec<u8> {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<Nodes version=\"1\">{}</Nodes>\n", node("root", inside)).into_bytes()
}

fn total(results: &[TestResult], level: Level) -> usize {
    results.iter().map(|r| r.count(level)).sum()
}

pub fn description(results: &[TestResult], title: &str) -> Vec<u8> {
    let start = results.first().map_or_else(crate::dates::now, |r| r.begun);
    let stop = results.last().map_or(start, |r| r.begun + r.seconds / 86400.0);
    let env = |n: &str| std::env::var(n).unwrap_or_default();
    let worst = results.iter().map(status).max().unwrap_or(0);
    document(&[
        prp("root logdata name", 'S', title),
        prp("test type", 'S', title),
        prp("computer name", 'S', env("COMPUTERNAME")),
        prp("user name", 'S', env("USERNAME")),
        prp("start time", 'D', start),
        prp("stop time", 'D', stop),
        prp("test count", 'I', results.len()),
        prp("error count", 'I', total(results, Level::Error)),
        prp("warning count", 'I', total(results, Level::Warning)),
        prp("status", 'I', worst),
        prp("completed", 'B', -1),
    ].concat())
}

fn messages<'a>(list: impl Iterator<Item = &'a String>, name: &str) -> String {
    let nodes: String = list.enumerate().map(|(i, e)| node(&format!("{name}{}", i + 1), &prp("msg", 'S', e))).collect();
    if nodes.is_empty() { nodes } else { node(&format!("{name}s"), &nodes) }
}

fn summary(results: &[TestResult]) -> Vec<u8> {
    let all = crate::report::counted(results);
    let mut projects: Vec<(&str, Vec<&Counted>, f64, f64)> = Vec::new();
    for r in results {
        match projects.last_mut().filter(|p| p.0 == r.project) {
            Some(p) => p.3 += r.seconds,
            None => projects.push((&r.project, vec![], r.begun, r.seconds)),
        }
    }
    for c in &all {
        projects.iter_mut().rfind(|p| p.0 == c.project && c.begun >= p.2 - 1e-6).into_iter().for_each(|p| p.1.push(c));
    }
    let ms = |s: f64| (s * 1000.0).round() as i64;
    // The plugin goes through the nodes from the last one to the first.
    let nodes: String = projects.iter().enumerate().rev().map(|(i, (name, tests, begun, seconds))| {
        let inside: String = tests.iter().enumerate().rev().map(|(i, r)| {
            let mut t = prp("name", 'S', &r.name) + &prp("status", 'I', state_of(r)) + &prp("duration", 'I', ms(r.seconds));
            t += &messages(r.errors.iter().map(|e| &e.0), "error");
            t += &messages(r.warnings.iter(), "warning");
            node(&format!("test{}", i + 1), &t)
        }).collect();
        let mut p = prp("name", 'S', name) + &prp("starttime", 'D', begun);
        p += &prp("duration", 'I', ms(*seconds));
        p += &prp("failedtests", 'I', tests.iter().filter(|t| state_of(t) == 2).count());
        node(&format!("project{}", i + 1), &(p + &node("tests", &inside)))
    }).collect();
    document(&node("projects", &nodes))
}

/// `folder` is that of the results, with the pictures.
pub fn export(log: &Log, title: &str, file: &Path, folder: &Path, summed: bool) -> Result<(), String> {
    let mut results = log.results.borrow().clone();
    let skipped = log.skipped.borrow();
    let why = crate::report::why_not_run(&results);
    results.extend(skipped.iter().map(|s| not_run(s, why)));
    let entries = match file.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("tclogx") => vec![("Description.tcLog".to_string(), description(&results, title)), ("Summary.dat".into(), summary(&results))],
        Some("htmlx") => crate::report::page(&log.results.borrow(), &skipped, title, folder, summed),
        Some("mht") => {
            let all = crate::report::page(&log.results.borrow(), &skipped, title, folder, summed);
            return std::fs::write(file, crate::report::web_archive(&all)).map_err(|e| format!("{}: {e}", file.display()));
        }
        _ => return Err(format!("{}: only .tclogx, .htmlx and .mht are exported", file.display())),
    };
    std::fs::write(file, zip(&entries)).map_err(|e| format!("{}: {e}", file.display()))
}

/// How these files begin.
const FORM: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<!DOCTYPE Nodes [\n\n<!ENTITY % NameValue \"CDATA\">\n<!ENTITY % PropType \"(I|S|D|L|H|B)\">\n<!ENTITY % VersionValue \"CDATA\">\n\n\
    <!ELEMENT Prp (#PCDATA)>\n<!ELEMENT Node (Node|Prp)*>\n<!ELEMENT Nodes (Node)+>\n\n<!ATTLIST Nodes version CDATA \"1\">\n\n<!ATTLIST Node name CDATA #REQUIRED>\n\n\
    <!ATTLIST Prp name CDATA #REQUIRED>\n<!ATTLIST Prp type CDATA #REQUIRED>\n<!ATTLIST Prp value CDATA #REQUIRED>\n]>\n";

const NOTHING: &str = "{00000000-0000-0000-0000-000000000000}";
/// What keeps the messages of a test, the list of a project and that of a suite.
const TEST_DATA: &str = "{C0A16E40-A745-4685-B1CC-65EC03A4C819}";
const PROJECT_DATA: &str = "{3C2D055F-BB04-4602-B7BD-12A5B73FEE7A}";
const SUITE_DATA: &str = "{623EF11B-E16D-4344-B390-BFEB7563192C}";

fn file(inside: &str) -> String {
    format!("{FORM}<Nodes version=\"1\">{}</Nodes>\n", node("root", inside))
}

pub fn new_id() -> String {
    let half = || std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), std::time::Instant::now());
    let (a, b) = (half(), half());
    format!("{{{:08X}-{:04X}-4{:03X}-{:04X}-{:012X}}}", a >> 32, a >> 16 & 0xFFFF, a & 0xFFF, 0x8000 | b >> 48 & 0x3FFF, b & 0xFFFF_FFFF_FFFF)
}

/// Folder of a run, as TestComplete calls it: `25_12_2026_15_38_36_751`.
pub fn stamp(date: f64) -> String {
    let all = (date * 86_400_000.0).round() as i64;
    let (seconds, ms) = (all / 1000, all % 1000);
    let iso: Vec<String> = crate::dates::iso(seconds as f64 / 86_400.0).split(['-', 'T', ':']).map(String::from).collect();
    // The hour and the thousandths, without zeros before.
    format!("{}_{}_{}_{}_{}_{}_{ms}", iso[2], iso[1], iso[0], seconds / 3600 % 24, iso[4], iso[5].get(..2).unwrap_or("00"))
}

struct Project {
    name: String,
    key: String,
    id: String,
    /// Positions of its tests in the results.
    tests: Vec<usize>,
}

/// A project, or a group of its tests, while what it has is being put in the tree.
struct Open {
    /// Of a group, with those that it is in: `Group / Inner`. Nothing in the project.
    path: String,
    at: usize,
    id: String,
    owner: String,
    tests: Vec<usize>,
    rows: String,
    children: Vec<String>,
}

/// The name of a test with those of its groups, and which of its times it is.
fn whole(r: &TestResult) -> &str {
    if r.source.turn.is_empty() { &r.name } else { &r.source.turn }
}

/// How the log of a test that has others inside is called: it is there with theirs, below its name.
fn own_log(r: &TestResult) -> String {
    let label = &r.source.label;
    match (label.strip_prefix("Script\\").and_then(|l| l.split_once(" - ")), label.strip_prefix("KeywordTests - ")) {
        (Some((unit, routine)), _) => format!("Script Test Log [{unit}\\{routine}]"),
        (_, Some(test)) => format!("Keyword Test Log [{test}]"),
        _ => format!("Test Log [{label}]"),
    }
}

/// Whether it is something that TestComplete does not have: the folder of a called test or of a group of steps, or that a property has been changed.
fn only_here(e: &Entry) -> bool {
    matches!(e.level, Level::Folder | Level::Event) && e.said.as_deref() == Some("")
}

/// What goes before the sentence of this program, when the message is the one of TestComplete. The editor looks for it.
const OWN: &str = "OpenGUITest: ";

/// Writes a run in the `Log` folder of a suite while it goes on, and in the list that TestComplete shows.
pub struct Keeper {
    /// `Suite.pjs`, or `Project.mds` when only that one runs.
    suite: PathBuf,
    whole: bool,
    folder: PathBuf,
    key: String,
    /// Key of the suite, and that of its log.
    of: String,
    id: String,
    begun: f64,
    /// File of each test. Those that have ended are not written again.
    tests: Vec<String>,
    /// That of each group, by its first test and its path.
    groups: HashMap<(usize, String), String>,
    /// Of the test that is being written: the keys of what it runs, and who called whom in its messages, with the place of its key.
    units: Vec<String>,
    calls: Vec<(usize, crate::report::Called)>,
    pictures: HashMap<String, String>,
    files: usize,
    done: usize,
}

impl Keeper {
    /// `results` is where the rest of the run is left: when it is already in the `Log` folder, everything stays together.
    pub fn new(suite: &Path, results: &Path) -> Keeper {
        let (home, begun) = (suite.with_file_name("Log"), crate::dates::now());
        let same = |a: &Path, b: &Path| std::path::absolute(a).ok().zip(std::path::absolute(b).ok()).is_some_and(|(a, b)| a.as_os_str().eq_ignore_ascii_case(b.as_os_str()));
        let together = results.parent().is_some_and(|p| same(p, &home));
        let of = key_of(suite);
        Keeper {
            whole: suite.extension().is_some_and(|e| e.eq_ignore_ascii_case("pjs")), suite: suite.into(), folder: if together { results.into() } else { home.join(stamp(begun)) }, key: new_id(), of: of.unwrap_or_else(|| NOTHING.into()), id: new_id(), begun,
            tests: vec![], units: vec![], calls: vec![], groups: HashMap::new(), pictures: HashMap::new(), files: 0, done: 0,
        }
    }

    /// All that it has written, to take it to another place.
    pub fn files(&self) -> Vec<(String, Vec<u8>)> {
        let all = std::fs::read_dir(&self.folder).into_iter().flatten().flatten();
        all.filter_map(|f| Some((f.file_name().to_string_lossy().into_owned(), std::fs::read(f.path()).ok()?))).collect()
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn title(&self) -> String {
        self.suite.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// A picture of the results, with the name that it has here: the same file, when the disk lets it.
    fn picture(&mut self, name: &str, results: &Path, action: bool) -> String {
        if let Some(known) = self.pictures.get(name) {
            return known.clone();
        }
        let own = format!("{}{}.png", if action { "visImage" } else { "Picture" }, self.pictures.len());
        let (from, to) = (results.join(name), self.folder.join(&own));
        if std::fs::hard_link(&from, &to).is_err() {
            let _ = std::fs::copy(&from, &to);
        }
        self.pictures.insert(name.into(), own.clone());
        own
    }

    /// A file of the results, next to the log and called as those of TestComplete.
    fn file(&mut self, name: &str, results: &Path) -> String {
        let own = format!("File{}{}", self.files, Path::new(name).extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy())));
        self.files += 1;
        let (from, to) = (results.join(name), self.folder.join(&own));
        // Another program may change the first one: it is a copy.
        let _ = std::fs::copy(from, to);
        own
    }

    fn message(&mut self, r: &TestResult, i: usize, owner: Option<usize>, results: &Path) -> String {
        let e: &Entry = &r.entries[i];
        // Those that only TestComplete writes take a number too: its log is read in the order of the numbers.
        let number = |id: usize| id + r.entries.iter().filter(|x| x.id < id).map(|x| x.also.len()).sum::<usize>();
        let seen = e.picture.as_ref().map(|p| self.picture(p, results, e.mark.is_some()));
        let level = if e.level == Level::Folder {
            // A folder looks as the worst that it has.
            let inside = r.entries[i + 1..].iter().take_while(|x| x.depth > e.depth);
            inside.map(|x| match x.level { Level::Error => 3, Level::Warning => 2, _ => 0 }).max().filter(|n| *n > 0).unwrap_or(if e.look.case { 8 } else { 0 })
        } else {
            match e.level { _ if e.link.is_some() => 5, Level::Message if e.drawn => 4, Level::Event => 1, Level::Warning => 2, Level::Error => 3, Level::Checkpoint => 7, _ => 0 }
        };
        let when = r.begun + e.at / 86400.0;
        let link = match &e.link {
            Some(Link::File(f)) => self.file(f, results),
            Some(Link::To(to)) => to.clone(),
            None => String::new(),
        };
        let mut out = String::new();
        // With what was done and where, that is drawn on the picture.
        if let (Some(m), Some(p)) = (&e.mark, &seen) {
            let (x, y) = m.point.unwrap_or((-1, -1));
            let object = e.detail.split("Object:\n").nth(1).and_then(|d| d.lines().next()).unwrap_or("");
            out += &node("visualizer", &node("current", &[
                prp("storage file name", 'S', ""), prp("version", 'I', 2), prp("kind", 'I', 0), prp("need update", 'B', 0), prp("line #", 'I', 1), prp("signature", 'S', "{87B03792-E854-4F5D-9F33-165F1F874209}"),
                prp("image file name", 'S', p), prp("rect color", 'I', 255), prp("datetime", 'D', when), prp("object name", 'S', object),
                prp("object left", 'I', m.area[0]), prp("object top", 'I', m.area[1]), prp("object right", 'I', m.area[2]), prp("object bottom", 'I', m.area[3]), prp("click point x", 'I', x), prp("click point y", 'I', y),
            ].concat()));
        }
        // Its sentence, and below the one of this program, that says on what.
        let (text, remarks) = match &e.said {
            Some(s) => (s, format!("{OWN}{}{}{}", e.text, if e.detail.is_empty() { "" } else { "\n\n" }, e.detail)),
            None => (&e.text, e.detail.clone()),
        };
        let alone = seen.filter(|_| e.mark.is_none()).unwrap_or_default();
        out += &[
            prp("linkmessage", 'S', if let Some(Link::To(to)) = &e.link { to } else { "" }), prp("picture", 'S', &alone), prp("message", 'S', text), prp("remarks", 'S', &remarks), prp("link", 'S', &link), prp("unit id", 'I', e.from.first().map_or(-1, |c| self.units.iter().position(|u| *u == c.key).unwrap_or(0) as i64)), prp("child index", 'I', -1),
            prp("priority", 'I', e.look.priority), prp("owner id", 'I', owner.map_or(-1, |o| number(r.entries[o].id) as i64)), prp("type", 'I', level), prp("pictype", 'I', if alone.is_empty() || level == 4 { 0 } else { 2 }), prp("as html", 'B', 0),
            prp("date", 'D', when), prp("id", 'I', number(e.id)), prp("line no", 'I', e.from.first().map_or(-1, |c| i64::from(c.line))),
        ].concat();
        if e.stacked && !e.from.is_empty() {
            out += &(prp("stack beginning", 'I', self.calls.len()) + &prp("stack end", 'I', self.calls.len() + e.from.len() - 1));
            self.calls.extend(e.from.iter().map(|c| (self.units.iter().position(|u| *u == c.key).unwrap_or(0), c.clone())));
        }
        // Only what somebody has chosen.
        if e.look.style != 0 {
            out += &prp("style", 'I', e.look.style);
        }
        for (name, colour) in [("bkcolor", e.look.back), ("color", e.look.font)] {
            out += &colour.map_or(String::new(), |c| prp(name, 'I', c));
        }
        let mut out = node(&format!("message {}", number(e.id)), &out);
        for (k, (text, detail)) in e.also.iter().enumerate() {
            let id = number(e.id) + 1 + k;
            out += &node(&format!("message {id}"), &[
                prp("linkmessage", 'S', ""), prp("picture", 'S', ""), prp("message", 'S', text), prp("remarks", 'S', detail), prp("link", 'S', ""), prp("unit id", 'I', e.from.first().map_or(-1, |c| self.units.iter().position(|u| *u == c.key).unwrap_or(0) as i64)),
                prp("child index", 'I', -1), prp("priority", 'I', 300), prp("owner id", 'I', owner.map_or(-1, |o| number(r.entries[o].id) as i64)), prp("type", 'I', 3), prp("pictype", 'I', 0), prp("as html", 'B', 0),
                prp("date", 'D', when), prp("id", 'I', id), prp("line no", 'I', e.from.first().map_or(-1, |c| i64::from(c.line))),
            ].concat());
        }
        out
    }

    fn test(&mut self, r: &TestResult, results: &Path) -> String {
        // The one that is opened from a message.
        let unit = r.source.test.trim_start_matches("KDT\\").split_inclusive('}').next().unwrap_or("");
        let unit = unit.trim_start_matches("KDT\\");
        self.units = vec![unit.to_string()];
        for c in r.entries.iter().flat_map(|e| &e.from) {
            if !self.units.contains(&c.key) {
                self.units.push(c.key.clone());
            }
        }
        let mut open: Vec<usize> = Vec::new();
        let mut inside = String::new();
        for (i, e) in r.entries.iter().enumerate() {
            while open.last().is_some_and(|o| r.entries[*o].depth >= e.depth) {
                open.pop();
            }
            // What is inside goes next to the rest.
            if !only_here(e) {
                let owner = open.iter().rev().copied().find(|o| !only_here(&r.entries[*o]));
                inside += &self.message(r, i, owner, results);
            }
            if e.level == Level::Folder {
                open.push(i);
            }
        }
        let units: String = self.units.iter().enumerate().map(|(i, u)| prp(&format!("unit {i}"), 'S', if u.is_empty() { NOTHING } else { u })).collect();
        let calls: String = std::mem::take(&mut self.calls).iter().enumerate().map(|(i, (unit, c))| node(&format!("item {i}"), &(prp("line no", 'I', c.line) + &prp("stacktext", 'S', &c.text) + &prp("unit id", 'I', unit)))).collect();
        file(&(node("units", &units) + &node("child data", "") + &calls + &node("stack", "") + &inside + &prp("status", 'I', status(r))))
    }

    /// Everything that is known now. The files of the tests that have ended are already there.
    pub fn write(&mut self, all: &[TestResult], skipped: &[(String, String)], results: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        while self.tests.len() < all.len() {
            self.tests.push(new_id());
        }
        for (i, r) in all.iter().enumerate().skip(self.done) {
            let text = self.test(r, results);
            std::fs::write(self.folder.join(&self.tests[i]), text)?;
        }
        self.done = all.len();
        let mut projects: Vec<Project> = Vec::new();
        for (i, r) in all.iter().enumerate() {
            if projects.last().is_none_or(|p| p.name != r.project) {
                let key = if r.source.project.is_empty() { new_id() } else { r.source.project.clone() };
                projects.push(Project { name: r.project.clone(), key, id: new_id(), tests: vec![] });
            }
            projects.last_mut().unwrap().tests.push(i);
        }
        let end = |r: &TestResult| r.begun + r.seconds / 86400.0;
        let named = |r: &TestResult| {
            let name = whole(r).rsplit(" / ").next().unwrap_or_default();
            if r.source.label.is_empty() { name.to_string() } else { format!("{name} [{}]", r.source.label) }
        };
        let row = |i: usize, name: &str, details: &str, (from, to): (f64, f64), status: usize, whole: bool, why: &str| node(&format!("row{i}"), &[
            prp("status", 'I', status), prp("index", 'I', i), prp("ownerid", 'I', -1), prp("details", 'S', details), prp("name", 'S', name), prp("extended message", 'S', why),
            prp("testdata item", 'B', if whole { -1 } else { 0 }), prp("start time", 'D', from), prp("end time", 'D', to),
        ].concat());
        let item = |i: usize, name: &str, (id, owner): (&str, &str), test: &str, (key, data): (&str, &str), status: usize, children: &[&String]| {
            let inside: String = children.iter().enumerate().map(|(n, c)| prp(&format!("child {n}"), 'S', c)).collect();
            node(&format!("item {i}"), &(node("children", &inside) + &[
                prp("persistentdatakey", 'S', data), prp("test", 'S', test), prp("filename", 'S', id), prp("status", 'I', status), prp("projectkey", 'S', key), prp("moniker", 'S', id), prp("name", 'S', name), prp("ownermoniker", 'S', owner),
            ].concat()))
        };
        let worst = |list: &[usize]| list.iter().map(|t| status(&all[*t])).max().unwrap_or(0);
        let total = all.iter().map(status).max().unwrap_or(0);
        let stop = all.last().map_or(self.begun, end);
        let title = self.title();
        // Without a suite, its place is that of the project.
        if let Some(p) = projects.first_mut().filter(|_| !self.whole) {
            p.id = self.id.clone();
        }
        let ids: Vec<&String> = projects.iter().map(|p| &p.id).collect();
        let mut tree = if self.whole { vec![item(0, &title, (&self.id, ""), &self.of, (NOTHING, SUITE_DATA), total, &ids)] } else { vec![] };
        let why = format!("The run stopped because {}: {} not run.", match crate::report::why_not_run(all) { "another test failed before" => "a test failed", why => why }, skipped.len());
        let mut rows = String::new();
        for (n, p) in projects.iter().enumerate() {
            let state = worst(&p.tests);
            // The place of the project, before those of what it has.
            let at = tree.len();
            tree.push(String::new());
            // What is open: the project and the groups that contain the test, each one with its path, its place in the tree and what it has.
            let mut open = vec![Open { path: String::new(), at, id: p.id.clone(), owner: if self.whole { self.id.clone() } else { String::new() }, tests: vec![], rows: String::new(), children: vec![] }];
            let close = |open: &mut Vec<Open>, tree: &mut Vec<String>| -> std::io::Result<()> {
                let g = open.pop().unwrap();
                let (first, last) = (&all[g.tests[0]], &all[*g.tests.last().unwrap()]);
                let name = g.path.rsplit(" / ").next().unwrap_or_default().to_string();
                std::fs::write(self.folder.join(&g.id), file(&node("log data", &g.rows)))?;
                tree[g.at] = item(g.at, &name, (&g.id, &g.owner), &p.key, (&p.key, PROJECT_DATA), worst(&g.tests), &g.children.iter().collect::<Vec<_>>());
                let above = open.last_mut().unwrap();
                above.rows += &row(above.children.len(), &name, &g.id, (first.begun, end(last)), worst(&g.tests), false, "");
                above.children.push(g.id);
                above.tests.extend(g.tests);
                Ok(())
            };
            for (k, t) in p.tests.iter().enumerate() {
                let r = &all[*t];
                let has_others = p.tests.get(k + 1).is_some_and(|n| whole(&all[*n]).strip_prefix(whole(r)).is_some_and(|more| more.starts_with(" / ")));
                let groups = if has_others { whole(r) } else { whole(r).rsplit_once(" / ").map_or("", |n| n.0) };
                let name = if has_others { own_log(r) } else { named(r) };
                while open.len() > 1 && !(groups == open.last().unwrap().path || groups.strip_prefix(&open.last().unwrap().path).is_some_and(|more| more.starts_with(" / "))) {
                    close(&mut open, &mut tree)?;
                }
                while open.last().unwrap().path != groups {
                    let above = open.last().unwrap();
                    let done = if above.path.is_empty() { 0 } else { above.path.len() + 3 };
                    let path = groups[done..].find(" / ").map_or(groups, |n| &groups[..done + n]).to_string();
                    let id = self.groups.entry((*t, path.clone())).or_insert_with(new_id).clone();
                    let next = Open { path, at: tree.len(), id, owner: above.id.clone(), tests: vec![], rows: String::new(), children: vec![] };
                    tree.push(String::new());
                    open.push(next);
                }
                let own = open.last_mut().unwrap();
                let test = if r.source.test.is_empty() { NOTHING } else { &r.source.test };
                tree.push(item(tree.len(), &name, (&self.tests[*t], &own.id), test, (&p.key, TEST_DATA), status(r), &[]));
                own.rows += &row(own.children.len(), &name, &self.tests[*t], (r.begun, end(r)), status(r), false, "");
                own.children.push(self.tests[*t].clone());
                own.tests.push(*t);
            }
            while open.len() > 1 {
                close(&mut open, &mut tree)?;
            }
            let Open { rows: mut list, children, owner, .. } = open.pop().unwrap();
            tree[at] = item(at, &p.name, (&p.id, &owner), &p.key, (&p.key, PROJECT_DATA), state, &children.iter().collect::<Vec<_>>());
            if !self.whole && !skipped.is_empty() {
                list += &row(children.len(), "The run stopped.", "", (stop, stop), 2, false, &why);
            }
            std::fs::write(self.folder.join(&p.id), file(&node("log data", &list)))?;
            let (first, last) = (&all[p.tests[0]], &all[*p.tests.last().unwrap()]);
            rows += &row(n, &p.name, &p.id, (first.begun, end(last)), state, true, "");
        }
        if !skipped.is_empty() {
            rows += &row(projects.len(), "The run stopped.", "", (stop, stop), 2, false, &why);
        }
        if self.whole {
            std::fs::write(self.folder.join(&self.id), file(&node("log data", &rows)))?;
        }
        std::fs::write(self.folder.join("RootLogData.dat"), file(&tree.concat()))?;
        std::fs::write(self.folder.join("Summary.dat"), file(&self.summary(all, skipped, stop)))?;
        let env = |n: &str| std::env::var(n).unwrap_or_default();
        std::fs::write(self.folder.join("Description.tcLog"), file(&[
            prp("root file name", 'S', "RootLogData.dat"), prp("completed", 'B', if total == 2 { 0 } else { -1 }), prp("root logdata name", 'S', &title), prp("warning count", 'I', total_of(all, Level::Warning)), prp("user name", 'S', env("USERNAME")),
            prp("computer name", 'S', env("COMPUTERNAME")), prp("status", 'I', total), prp("stop time", 'D', stop), prp("error count", 'I', total_of(all, Level::Error) + all.iter().flat_map(|r| &r.entries).map(|e| e.also.len()).sum::<usize>()), prp("start time", 'D', self.begun), prp("test type", 'S', &title),
        ].concat()))?;
        self.list(total)
    }

    fn summary(&self, all: &[TestResult], skipped: &[(String, String)], stop: f64) -> String {
        let ms = |s: f64| (s * 1000.0).round() as i64;
        let mut projects: Vec<(&str, Vec<String>, [usize; 3], f64, f64)> = Vec::new();
        let every = crate::report::counted(all);
        // Also those that have run and do not count.
        for r in all {
            match projects.iter_mut().find(|p| p.0 == r.project) {
                Some(p) => p.4 += r.seconds,
                None => projects.push((&r.project, vec![], [0; 3], r.begun, r.seconds)),
            }
        }
        let rest = skipped.iter().map(|(p, n)| (p.as_str(), n.as_str(), None));
        for (project, name, r) in every.iter().map(|c| (c.project, c.name.as_str(), Some(c))).chain(rest) {
            let at = projects.iter().position(|p| p.0 == project).unwrap_or_else(|| {
                projects.push((project, vec![], [0; 3], r.map_or(stop, |r| r.begun), 0.0));
                projects.len() - 1
            });
            let p = &mut projects[at];
            let state = r.map_or(3, state_of);
            if state > 0 {
                // With warnings, with errors and not run.
                p.2[state - 1] += 1;
            }
            let seconds = r.map_or(0.0, |r| r.seconds);
            let said = |list: Vec<&String>, name: &str| node(&format!("{name}s"), &list.into_iter().enumerate().map(|(i, e)| node(&format!("{name}{i}"), &prp("msg", 'S', e))).collect::<String>());
            let (warnings, errors) = (r.into_iter().flat_map(|r| &r.warnings).collect(), r.into_iter().flat_map(|r| r.errors.iter().map(|e| &e.0).chain(&r.also)).collect());
            let n = p.1.len();
            p.1.push(node(&format!("test{n}"), &[
                said(warnings, "warning"), said(errors, "error"), prp("status", 'I', state), prp("starttime", 'D', r.map_or(stop, |r| r.begun)), prp("duration", 'I', ms(seconds)),
                prp("name", 'S', name.rsplit(" / ").next().unwrap_or(name)), prp("durationwithoutchildren", 'I', ms(seconds)),
            ].concat()));
        }
        let sum = |i: usize| projects.iter().map(|p| p.2[i]).sum::<usize>();
        let inside: String = projects.iter().enumerate().map(|(i, p)| node(&format!("project{i}"), &(node("tests", &p.1.concat()) + &[
            prp("incompletedtests", 'I', p.2[2]), prp("warningtests", 'I', p.2[0]), prp("failedtests", 'I', p.2[1]), prp("starttime", 'D', p.3), prp("duration", 'I', ms(p.4)), prp("name", 'S', p.0), prp("loadtests", 'I', 0),
        ].concat()))).collect();
        let title = self.title();
        node("projects", &inside) + &[
            prp("warningtests", 'I', sum(0)), prp("failedtests", 'I', sum(1)), prp("tests", 'I', every.len() + skipped.len()), prp("successtestwithretries", 'I', 0), prp("testname", 'S', &title), prp("incompletedtests", 'I', sum(2)),
            prp("executionstatus", 'I', all.iter().map(status).max().unwrap_or(0)), prp("host", 'S', std::env::var("COMPUTERNAME").unwrap_or_default()), prp("warningtestwithretries", 'I', 0), prp("user", 'S', std::env::var("USERNAME").unwrap_or_default()),
            prp("name", 'S', &title), prp("starttime", 'D', self.begun), prp("stop", 'D', stop), prp("loadtests", 'I', 0), prp("key", 'S', &self.of),
        ].concat()
    }

    /// Puts it in the list of the suite, that is what TestComplete shows. What there was stays as it is.
    fn list(&self, status: usize) -> std::io::Result<()> {
        let name = self.folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        enlist(&self.suite, &self.folder.with_file_name(""), &[Kept { name, key: self.key.clone(), title: self.title(), begun: self.begun.to_string(), status: status.to_string() }])
    }
}

/// A run in the `Log` folder, as the list says it.
struct Kept {
    /// Name of its folder.
    name: String,
    key: String,
    title: String,
    begun: String,
    status: String,
}

fn enlist(suite: &Path, home: &Path, runs: &[Kept]) -> std::io::Result<()> {
    let list = home.join(format!("{}.tcLogs", suite.file_name().unwrap_or_default().to_string_lossy()));
    // The list of a project is of another kind than that of a suite.
    let of_project = suite.extension().is_some_and(|e| e.eq_ignore_ascii_case("mds"));
    let signature = if of_project { "{681DCC69-A39F-4C4D-8E7D-B2D9362FAF4F}" } else { "{6511DB44-2372-47B8-8349-ADA0DB4D9E14}" };
    let before = match std::fs::read(&list) {
        Ok(b) => String::from_utf8(b).map_err(std::io::Error::other)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => file(&(node("folders", "") + &node("logs", "") + &prp("signature", 'S', signature) + &prp("version", 'S', "11.0"))),
        Err(e) => return Err(e),
    };
    let mut after = before.clone();
    for r in runs {
        let entry = |i: usize| node(&format!("log idx={i:04}"), &[
            prp("caption", 'S', ""), prp("datetime", 'D', &r.begun), prp("description", 'S', ""), prp("key", 'S', &r.key), prp("nameofroot", 'S', &r.title),
            prp("relpath", 'S', format!("{}\\Description.tcLog", r.name)), prp("status", 'I', &r.status),
        ].concat());
        after = with_entry(&after, &r.key, entry).ok_or_else(|| std::io::Error::other(format!("{}: the list of logs is not understood", list.display())))?;
    }
    if after == before {
        return Ok(());
    }
    // Whole or not at all: TestComplete may have it open.
    let half = list.with_extension("tcLogs.tmp");
    std::fs::write(&half, after)?;
    std::fs::rename(&half, &list).inspect_err(|_| drop(std::fs::remove_file(&half)))
}

/// Last value with that name in one of these files.
fn last(text: &str, name: &str) -> Option<String> {
    let at = text.rfind(&format!("<Prp name=\"{name}\""))?;
    let value = text[at..].split_once(" value=\"")?.1;
    Some(value[..value.find('"')?].to_string())
}

/// Puts again in the list of a suite, or a project, the runs of this program that are in its `Log` folder and that the list has lost:
/// TestComplete writes it as it had it in memory when it runs something, or when it closes a suite that was open meanwhile. Those of TestComplete
/// are not touched: whoever took them out did it there. Returns how many.
pub fn relist(suite: &Path) -> Result<usize, String> {
    let home = suite.with_file_name("Log");
    let fail = |e: std::io::Error| format!("{}: {e}", home.display());
    // A project does not say its key: its runs do not have it either.
    let of = key_of(suite).unwrap_or_else(|| NOTHING.into());
    let title = suite.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let list = std::fs::read_to_string(home.join(format!("{}.tcLogs", suite.file_name().unwrap_or_default().to_string_lossy()))).unwrap_or_default().to_lowercase();
    let Ok(all) = std::fs::read_dir(&home) else { return Ok(0) };
    let mut lost: Vec<Kept> = all.filter_map(|d| {
        let folder = d.ok()?.path();
        let name = folder.file_name()?.to_string_lossy().into_owned();
        if list.contains(&format!("value=\"{}\\description.tclog\"", name.to_lowercase())) {
            return None;
        }
        let said = std::fs::read_to_string(folder.join("Description.tcLog")).ok()?;
        // TestComplete writes each value in its line. In the same folder there may be runs of the suite and of a project.
        let own = said.contains("<Nodes version=\"1\"><Node name=\"root\"><Prp ");
        let same = last(&std::fs::read_to_string(folder.join("Summary.dat")).ok()?, "key")?.eq_ignore_ascii_case(&of);
        (own && same && last(&said, "root logdata name")?.eq_ignore_ascii_case(&openguitest_formats::xml::escape(&title))).then_some(())?;
        Some(Kept { name, key: new_id(), title: title.clone(), begun: last(&said, "start time")?, status: last(&said, "status")? })
    }).collect();
    lost.sort_by(|a, b| a.begun.parse::<f64>().unwrap_or(0.0).total_cmp(&b.begun.parse().unwrap_or(0.0)));
    enlist(suite, &home, &lost).map_err(fail)?;
    Ok(lost.len())
}

/// The key of a suite or a project.
fn key_of(suite: &Path) -> Option<String> {
    let text = crate::project::read_text(suite).ok()?;
    let xml = roxmltree::Document::parse_with_options(&text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).ok()?;
    xml.root_element().attribute("key").map(String::from)
}

/// Whether TestComplete has a suite open, by the title of its window: it will lose from its list what is put there meanwhile.
pub fn open_in_testcomplete(suite: &Path) -> bool {
    let path = std::path::absolute(suite).unwrap_or(suite.into()).to_string_lossy().to_lowercase();
    crate::process::find("TestComplete").is_some_and(|pid| crate::screen::windows(pid).iter().any(|w| w.title.to_lowercase().contains(&path)))
}

fn total_of(all: &[TestResult], level: Level) -> usize {
    total(all, level)
}

/// The list with that entry, in its place if it was there and at the end if not.
fn with_entry(text: &str, key: &str, entry: impl Fn(usize) -> String) -> Option<String> {
    let logs = text.find("<Node name=\"logs\"")?;
    let tag = logs + text[logs..].find('>')? + 1;
    if text[..tag].ends_with("/>") {
        return Some(format!("{}<Node name=\"logs\">{}</Node>{}", &text[..logs], entry(0), &text[tag..]));
    }
    // Each entry has only values inside.
    let (mut at, mut used) = (tag, HashSet::new());
    while let Some(i) = text[at..].find('<').map(|i| at + i).filter(|i| text[*i..].starts_with("<Node name=\"log idx=")) {
        let end = i + text[i..].find("</Node>")? + 7;
        let number: usize = text[i + 20..].split('"').next()?.parse().ok()?;
        if text[i..end].contains(key) {
            return Some(format!("{}{}{}", &text[..i], entry(number), &text[end..]));
        }
        used.insert(number);
        at = end;
    }
    let next = used.iter().max().map_or(0, |m| m + 1);
    Some(format!("{}{}{}", &text[..at], entry(next), &text[at..]))
}

fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |c, b| {
        (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })
    })
}

/// ZIP without compression.
pub fn zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    packed(entries, false)
}

/// The same, with its files made smaller when it is asked for.
pub fn packed(entries: &[(String, Vec<u8>)], smaller: bool) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let at = out.len() as u32;
        let kept: std::borrow::Cow<[u8]> = if smaller {
            let mut to = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            let _ = std::io::Write::write_all(&mut to, data);
            to.finish().unwrap_or_default().into()
        } else { data.into() };
        let mut common = Vec::new();
        // Version 2.0, names in UTF-8, stored or deflated, 1980-01-01.
        for n in [20u16, 0x800, if smaller { 8 } else { 0 }, 0, 0x21] {
            common.extend(n.to_le_bytes());
        }
        for n in [crc(data), kept.len() as u32, data.len() as u32] {
            common.extend(n.to_le_bytes());
        }
        common.extend((name.len() as u16).to_le_bytes());
        common.extend(0u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(&kept[..]);
        directory.extend(b"PK\x01\x02");
        directory.extend(20u16.to_le_bytes());
        directory.extend(&common);
        directory.extend([0u8; 10]);
        directory.extend(at.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let (at, count) = (out.len() as u32, entries.len() as u16);
    let size = directory.len() as u32;
    out.extend(directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum() {
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
    }

    /// Follows the steps of the plugin: names of the nodes, mandatory numbers and status codes.
    #[test]
    fn summary_has_what_the_plugin_reads() {
        let log = Log::new(true);
        for (project, test, level) in [("A", "one", Level::Message), ("A", "two", Level::Warning), ("B", "three", Level::Error)] {
            log.start(project, test);
            log.add(level, "a \"b\" <c>\nd", "");
            log.finish();
        }
        let results = log.results.borrow();
        let text = String::from_utf8(summary(&results)).unwrap();
        let doc = roxmltree::Document::parse(&text).unwrap();
        let named = |n: roxmltree::Node<'_, '_>, name: &str| n.children().find(|c| c.attribute("name") == Some(name)).unwrap().id();
        let get = |id| doc.get_node(id).unwrap();
        assert_eq!(doc.root_element().attribute("version"), Some("1"));
        let projects = get(named(get(named(doc.root_element(), "root")), "projects"));
        let found: Vec<_> = projects.children().rev().map(|p| {
            let value = |n: roxmltree::Node, k: &str| get(named(n, k)).attribute("value").unwrap().to_string();
            assert!(value(p, "duration").parse::<i32>().is_ok() && value(p, "starttime").parse::<f64>().is_ok());
            let tests = get(named(p, "tests")).children().rev().map(|t| value(t, "name") + &value(t, "status")).collect::<Vec<_>>();
            (value(p, "name"), value(p, "failedtests"), tests.join(","))
        }).collect();
        assert_eq!(found, [("A".into(), "0".into(), "one0,two1".into()), ("B".to_string(), "1".to_string(), "three2".to_string())]);
        assert!(doc.descendants().any(|n| n.attribute("name") == Some("msg") && n.attribute("value") == Some("a \"b\" <c>\nd")));
    }

    #[test]
    fn a_run_goes_to_the_log_of_the_suite() {
        let home = std::env::temp_dir().join(format!("openguitest-keeper-{}", std::process::id())).join("S");
        std::fs::create_dir_all(home.join("out/pictures")).unwrap();
        let suite = home.join("S.pjs");
        std::fs::write(&suite, "<?xml version=\"1.0\"?><Root key=\"{5}\"/>").unwrap();
        for n in ["0-0", "0-2"] {
            std::fs::write(home.join(format!("out/pictures/{n}.png")), n).unwrap();
        }
        let log = Log::new(true);
        log.formats.set("log".parse().unwrap());
        let keeper = Keeper::new(&suite, &home.join("out"));
        let folder = keeper.folder().to_path_buf();
        assert_eq!(folder.parent().unwrap(), home.join("Log"));
        *log.keeper.borrow_mut() = Some(keeper);
        let source = Source { project: "{A}".into(), test: "KDT\\{9}".into(), label: "KeywordTests - One".into(), ..Default::default() };
        log.start_from("A & B", "G / first", source);
        // Also without a picture in each step.
        log.action(|| crate::report::Action { text: "X.Click".into(), detail: "At the point (3, 4)\n\nObject:\nAliases.X\n(Sys)".into(), mark: None, said: Some("The window was clicked.".into()) });
        log.push_folder("Inside");
        log.add(Level::Error, "bad \"one\"", "");
        log.pop_folder();
        log.push_own("Other");
        log.add(Level::Message, "said by the other", "");
        log.pop_folder();
        log.add(Level::Checkpoint, "good", "");
        log.finish();
        {
            let mut all = log.results.borrow_mut();
            let e = &mut all[0].entries;
            (e[0].picture, e[0].mark) = (Some("pictures/0-0.png".into()), Some(crate::report::Mark { area: [1, 2, 30, 40], point: Some((5, 6)) }));
            e[2].picture = Some("pictures/0-2.png".into());
        }
        log.save(&home.join("out"), "S").unwrap();
        log.start("C", "second");
        log.finish();
        log.skipped.borrow_mut().push(("C".into(), "third".into()));
        log.save(&home.join("out"), "S").unwrap();
        let read = |f: &Path| {
            let text = std::fs::read_to_string(f).unwrap();
            // The form at the beginning, that has parts that this reader does not know.
            text[text.find("]>").unwrap() + 2..].to_string()
        };
        // Its sentence, and the one of this program with the rest.
        let said = std::fs::read_dir(&folder).unwrap().filter_map(|f| std::fs::read_to_string(f.unwrap().path()).ok()).find(|t| t.contains("The window was clicked.")).unwrap();
        assert!(said.contains("value=\"OpenGUITest: X.Click") && !said.contains("name=\"message\" type=\"S\" value=\"X.Click"), "{said}");
        // What a called test says, without a folder of its own.
        assert!(said.contains("said by the other") && said.contains("value=\"Inside\"") && !said.contains("value=\"Other\""), "{said}");
        let list = read(&home.join("Log/S.pjs.tcLogs"));
        assert!(list.contains("{6511DB44-"));
        assert!(list.matches("log idx=").count() == 1 && list.contains(&format!("{}\\Description.tcLog", folder.file_name().unwrap().to_string_lossy())), "{list}");
        // Another run goes after it.
        assert!(with_entry(&list, "{other}", |i| format!("[{i}]")).unwrap().contains("</Node>[1]</Node>"));
        assert_eq!(with_entry("<Node name=\"logs\"/>x", "k", |i| i.to_string()).unwrap(), "<Node name=\"logs\">0</Node>x");
        // TestComplete has written its list without it: it is put again, once.
        assert_eq!(relist(&suite), Ok(0));
        std::fs::write(home.join("Log/S.pjs.tcLogs"), file(&node("logs", ""))).unwrap();
        assert_eq!((relist(&suite), relist(&suite)), (Ok(1), Ok(0)));
        assert!(read(&home.join("Log/S.pjs.tcLogs")).contains(&format!("{}\\Description.tcLog", folder.file_name().unwrap().to_string_lossy())));
        // One of something else in the same folder is not of this suite, whether it says its key or not.
        std::fs::write(home.join("none.mds"), "<?xml version=\"1.0\"?><Root/>").unwrap();
        assert_eq!(relist(&home.join("none.mds")), Ok(0));
        std::fs::write(home.join("other.mds"), "<?xml version=\"1.0\"?><Root key=\"{8}\"/>").unwrap();
        assert_eq!(relist(&home.join("other.mds")), Ok(0));
        for f in std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_none_or(|e| e != "png")) {
            roxmltree::Document::parse(&read(&f)).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        }
        assert_eq!((std::fs::read(folder.join("visImage0.png")).unwrap(), std::fs::read(folder.join("Picture1.png")).unwrap()), (b"0-0".to_vec(), b"0-2".to_vec()));
        let tree = read(&folder.join("RootLogData.dat"));
        assert!(tree.matches("name=\"item ").count() == 6 && tree.contains("first [KeywordTests - One]") && tree.contains("value=\"{5}\"") && tree.contains("A &amp; B"), "{tree}");
        assert!(read(&folder.join("Summary.dat")).contains("name=\"incompletedtests\" type=\"I\" value=\"1\""));
        // When the results are already there, everything is in the same folder.
        assert_eq!(Keeper::new(&suite, &home.join("Log").join("1")).folder(), home.join("Log").join("1"));
        std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }

    /// The groups are in the tree and each one has its page, also those inside of others, and one that is there twice.
    #[test]
    fn groups_go_to_the_log() {
        let home = std::env::temp_dir().join(format!("openguitest-groups-{}", std::process::id())).join("S");
        std::fs::create_dir_all(home.join("out")).unwrap();
        let suite = home.join("S.pjs");
        std::fs::write(&suite, "<?xml version=\"1.0\"?><Root key=\"{5}\"/>").unwrap();
        let log = Log::new(true);
        log.formats.set("log".parse().unwrap());
        let keeper = Keeper::new(&suite, &home.join("out"));
        let folder = keeper.folder().to_path_buf();
        *log.keeper.borrow_mut() = Some(keeper);
        // The last one is repeated, with what it has inside.
        for (name, wrong, turn) in [("G / a", false, ""), ("G / In / b", true, ""), ("c", false, ""), ("G / d", false, ""), ("Gone", false, "Gone < Iteration 1 >"), ("Gone / e", false, "Gone < Iteration 1 > / e"), ("Gone / e", false, "Gone < Iteration 2 > / e")] {
            log.start_from("P", name, Source { turn: turn.into(), label: if name == "Gone" { "Script\\U - R" } else { "" }.into(), ..Default::default() });
            if wrong {
                log.add(Level::Error, "bad", "");
            }
            log.finish();
            log.save(&home.join("out"), "S").unwrap();
        }
        let read = |f: &str| { let t = std::fs::read_to_string(folder.join(f)).unwrap(); t[t.find("]>").unwrap() + 2..].to_string() };
        let tree = read("RootLogData.dat");
        let doc = roxmltree::Document::parse(&tree).unwrap();
        let of = |n: roxmltree::Node, k: &str| n.children().find(|c| c.attribute("name") == Some(k)).and_then(|c| c.attribute("value")).unwrap_or_default().to_string();
        let items: Vec<_> = doc.descendants().filter(|n| n.attribute("name").is_some_and(|a| a.starts_with("item "))).collect();
        let named = |id: &str| items.iter().find(|n| of(**n, "moniker") == id).map_or(String::new(), |n| of(*n, "name"));
        let found: Vec<_> = items.iter().map(|n| {
            let kids = n.children().find(|c| c.attribute("name") == Some("children")).unwrap();
            let kids: Vec<_> = kids.children().filter_map(|c| c.attribute("value")).map(named).collect();
            format!("{}<{} {} {}", of(*n, "name"), named(&of(*n, "ownermoniker")), of(*n, "status"), kids.join(","))
        }).collect();
        assert_eq!(found, ["S< 2 P", "P<S 2 G,c,G,Gone < Iteration 1 >,Gone < Iteration 2 >", "G<P 2 a,In", "a<G 0 ", "In<G 2 b", "b<In 2 ", "c<P 0 ", "G<P 0 d", "d<G 0 ", "Gone < Iteration 1 ><P 0 Script Test Log [U\\R],e", "Script Test Log [U\\R]<Gone < Iteration 1 > 0 ", "e<Gone < Iteration 1 > 0 ", "Gone < Iteration 2 ><P 0 e", "e<Gone < Iteration 2 > 0 "]);
        for n in items.iter().filter(|n| of(**n, "name") == "G") {
            assert!(read(&of(*n, "filename")).contains("name=\"row0\""));
        }
        std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_run_of_one_project_goes_to_its_log() {
        let home = std::env::temp_dir().join(format!("openguitest-keeper-project-{}", std::process::id())).join("P");
        std::fs::create_dir_all(&home).unwrap();
        let project = home.join("P.mds");
        std::fs::write(&project, "<?xml version=\"1.0\"?><Root key=\"{7}\"/>").unwrap();
        let log = Log::new(true);
        log.formats.set("log".parse().unwrap());
        let keeper = Keeper::new(&project, &home.join("out"));
        let folder = keeper.folder().to_path_buf();
        assert_eq!(folder.parent().unwrap(), home.join("Log"));
        *log.keeper.borrow_mut() = Some(keeper);
        log.start_from("P", "first", Source { project: "{7}".into(), test: "KDT\\{9}".into(), label: "KeywordTests - One".into(), ..Default::default() });
        log.add(Level::Message, "loose", "");
        log.finish();
        log.skipped.borrow_mut().push(("P".into(), "second".into()));
        log.save(&home.join("out"), "S").unwrap();
        let read = |f: &Path| {
            let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            text[text.find("]>").unwrap() + 2..].to_string()
        };
        assert!(read(&home.join("Log/P.mds.tcLogs")).contains("log idx="));
        assert!(read(&home.join("Log/P.mds.tcLogs")).contains("{681DCC69-"));
        // The project is what everything is in, and its messages are where it says.
        let tree = read(&folder.join("RootLogData.dat"));
        let doc = roxmltree::Document::parse(&tree).unwrap();
        let items: Vec<_> = doc.descendants().filter(|n| n.attribute("name").is_some_and(|n| n.starts_with("item "))).collect();
        let value = |n: &roxmltree::Node, name: &str| n.children().find(|p| p.attribute("name") == Some(name)).and_then(|p| p.attribute("value")).unwrap_or_default().to_string();
        assert_eq!(items.len(), 2, "{tree}");
        assert_eq!((value(&items[0], "name"), value(&items[0], "ownermoniker"), value(&items[0], "projectkey")), ("P".into(), String::new(), "{7}".into()));
        assert_eq!(value(&items[1], "ownermoniker"), value(&items[0], "moniker"));
        let rows = read(&folder.join(value(&items[0], "filename")));
        assert!(rows.contains("first") && rows.contains("1 not run"), "{rows}");
        // Nobody knows where its message comes from: no unit and no line, as there, and not the first ones.
        let logs: String = std::fs::read_dir(&folder).unwrap().filter_map(|f| std::fs::read_to_string(f.unwrap().path()).ok()).collect();
        assert!(logs.contains(&prp("line no", 'I', -1)) && logs.contains(&prp("unit id", 'I', -1)), "{logs}");
        std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }

    /// What only TestComplete writes: in its log, after the error that it is of and with a number of its own, and not in what is counted here.
    #[test]
    fn what_stops_the_run_is_the_last_error_of_its_log() {
        let home = std::env::temp_dir().join(format!("openguitest-stopped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("out")).unwrap();
        let suite = home.join("S.pjs");
        std::fs::write(&suite, "<?xml version=\"1.0\"?><Root key=\"{6511DB44-0000-0000-0000-000000000000}\"/>").unwrap();
        let mut rt = crate::tests::runtime_of(&[("U.sd", "procedure f; begin try Log.Message('a'); Log.Error('b'); Log.Message('c'); finally Log.Message('end'); end; end;")]);
        rt.log = Log::new(true);
        rt.log.formats.set("log".parse().unwrap());
        let keeper = Keeper::new(&suite, &home.join("out"));
        let folder = keeper.folder().to_path_buf();
        *rt.log.keeper.borrow_mut() = Some(keeper);
        for told in [true, false] {
            rt.log.start("P", if told { "first" } else { "second" });
            (rt.log.stops.set(true), rt.log.told_to_stop.set(told));
            assert!(matches!(rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]), Err(crate::value::Flow::Stop { all: false })));
            assert_eq!(rt.log.finish(), 1);
            rt.log.save(&home.join("out"), "S").unwrap();
        }
        let said: Vec<String> = std::fs::read_dir(&folder).unwrap().filter_map(|f| std::fs::read_to_string(f.unwrap().path()).ok()).filter(|t| t.contains(crate::said::STOPPED) && t.contains("name=\"message 0\"")).collect();
        assert!(said.len() == 1 && said[0].contains("name=\"message 3\"") && !said[0].contains("name=\"message 4\""), "{said:?}");
        assert_eq!(rt.log.results.borrow().iter().map(|r| r.entries.len()).collect::<Vec<_>>(), [3, 3]);
        // After what the test does to leave everything as it was, and after the others of its kind.
        assert_eq!(rt.log.results.borrow()[0].entries[2].also.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), [crate::said::STOPPED]);
        rt.log.start("P", "window");
        rt.log.told_to_stop.set(true);
        rt.log.add(Level::Error, "a window", "");
        (rt.log.stopping(), rt.log.stopped_by_error());
        rt.log.also(rt.log.written.get().unwrap(), &[(crate::said::NOT_CLOSED, String::new()), (crate::said::PREVENTED, String::new())]);
        rt.log.finish();
        assert_eq!(rt.log.results.borrow_mut().pop().unwrap().entries[0].also.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), [crate::said::NOT_CLOSED, crate::said::PREVENTED, crate::said::STOPPED]);
        // One that is not there, by its own name; here, whole.
        let why = crate::absent::lost::<()>(&rt, "Aliases.Shop.Main.save", "Aliases.Shop.Main.save does not exist".into()).unwrap_err();
        let crate::value::Flow::Error(why) = why else { panic!() };
        crate::absent::as_testcomplete(&rt, &why);
        rt.log.add(Level::Error, why, "");
        let all = rt.log.results.borrow();
        let last = all[1].entries.last().unwrap();
        assert_eq!((last.text.as_str(), last.said.as_deref()), ("Aliases.Shop.Main.save does not exist", Some("The object \"save\" does not exist.")));
        drop(all);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn folders_are_called_as_those_of_testcomplete() {
        assert_eq!((stamp(46381.6518142477), stamp(46125.4106450694)), ("25_12_2026_15_38_36_751".into(), "13_04_2026_9_51_19_734".into()));
    }
}
