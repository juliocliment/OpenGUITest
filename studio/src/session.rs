//! What is open and what has been changed: everything the window does, without the window.

use crate::edit::{self, Steps, Type};
use crate::apps;
use crate::keyword::{Csv, Data, Declared, Field, Format, KeywordTest, Kind, ObjectCheck, Origin, Source};
use crate::settings::Settings;
use crate::languages::Language;
use crate::lists;
use crate::mapping;
use crate::properties;
use crate::regions::{self, Stored};
use crate::script;
use crate::table::{self, Table};
use crate::suite::{self, ListKind, Listed, Listing, Project, Suite, file_id};
use crate::xml::{Doc, Edit, SaveError};
#[path = "session_db.rs"]
pub mod databases;
#[path = "session_objects.rs"]
pub mod objects;
#[path = "session_near.rs"]
pub mod near;
#[path = "session_remove.rs"]
pub mod remove;
#[path = "session_convert.rs"]
mod session_convert;
#[path = "session_scenarios.rs"]
pub mod scenarios;
#[path = "session_disk.rs"]
pub mod disk;
#[path = "session_events.rs"]
pub mod answers;
#[path = "session_files.rs"]
pub mod files;
#[path = "session_map.rs"]
pub mod map;
#[path = "session_images.rs"]
pub mod pictures;
#[path = "session_replace.rs"]
pub mod replace;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Where a value is, so that it can be found again after the file changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Place {
    /// A value of a step: file, step and position.
    Step(PathBuf, Vec<usize>, usize),
    Parameter(PathBuf, usize),
    Variable(PathBuf, usize),
    /// Name and description of a parameter or a variable (`true`), and whether a parameter is optional.
    DeclaredName(PathBuf, bool, usize),
    DeclaredNote(PathBuf, bool, usize),
    Optional(PathBuf, usize),
    /// Whether TestComplete keeps the value of a variable of a project or of a suite.
    Kept(PathBuf, usize),
    /// Tags of a test.
    Tags(PathBuf),
    /// Control of a table, and one of its cells: row and column.
    TableObject(PathBuf),
    /// A value of a program: list, program and which one.
    App(PathBuf, usize, usize),
    /// Folder and file of a program, together.
    AppPath(PathBuf, usize),
    Cell(PathBuf, usize, usize),
    /// Whether a project of the suite runs.
    ProjectEnabled(usize),
    /// Whether the suite stops when it fails.
    ProjectStops(usize),
    /// One of the settings of a project: file and position.
    Property(PathBuf, usize),
    /// Name of an entry of a project.
    ItemName(usize, Vec<usize>),
    /// Whether an entry of a project runs: position of the project and of the entry.
    ItemEnabled(usize, Vec<usize>),
    /// The longest time of an entry of the plan, or of a project in its suite.
    ItemLimit(usize, Vec<usize>),
    /// How many times an entry of the plan runs, what is done when it fails, and its description.
    ItemTimes(usize, Vec<usize>),
    ItemFailing(usize, Vec<usize>),
    ItemNote(usize, Vec<usize>),
    ProjectLimit(usize),
    /// What the suite says of a project.
    ProjectNote(usize),
    ItemParameter(usize, Vec<usize>, usize),
}

#[derive(Clone)]
struct Open {
    doc: Doc,
    /// Contents of a keyword test or of a table; the ones of a project are in the suite.
    test: Option<KeywordTest>,
    table: Option<Table>,
}

#[derive(Default)]
pub struct Session {
    pub settings: Settings,
    pub suite: Option<Suite>,
    files: HashMap<PathBuf, Open>,
    /// Files touched by each change, in order: undoing follows it whatever the file.
    done: Vec<Vec<PathBuf>>,
    undone: Vec<Vec<PathBuf>>,
    /// Goes up with each change: what was found before may be in another place.
    pub version: u64,
    /// What `locked` already knows.
    known: RefCell<HashMap<PathBuf, bool>>,
    /// The program of each map.
    mains: RefCell<HashMap<PathBuf, Vec<String>>>,
    /// Files to be thrown away when all is saved, and the project that had each one: if it has it again then, it stays.
    leaving: Vec<(PathBuf, PathBuf)>,
    /// Those that go to the Recycle Bin, and are not just deleted, if they are taken away when saving.
    binned: std::collections::HashSet<PathBuf>,
    /// A list that goes away with what it names, that goes to the Recycle Bin too if it has really gone when all is saved.
    emptied: Vec<(PathBuf, Vec<PathBuf>, PathBuf)>,
}

/// The defaults of the parameters of each test, by its file and their names in lower case.
pub type Defaults = HashMap<PathBuf, HashMap<String, String>>;

/// Sends some files, or folders, to the Recycle Bin of Windows. It asks before deleting what the Recycle Bin does not take, such as that of a network.
pub(crate) fn recycle(files: &[PathBuf]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW};
    if files.is_empty() {
        return Ok(());
    }
    // A list, that ends with another zero.
    let from: Vec<u16> = files.iter().flat_map(|f| f.as_os_str().encode_wide().chain([0])).chain([0]).collect();
    let mut order = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: from.as_ptr(), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING) as u16, ..unsafe { std::mem::zeroed() } };
    let code = unsafe { SHFileOperationW(&mut order) };
    if code != 0 || order.fAnyOperationsAborted != 0 { Err(tf!("Windows gives the error {code}"; code = code)) } else { Ok(()) }
}

/// A test or a script that uses something.
#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    pub name: String,
    pub file: PathBuf,
    /// Of a test.
    pub steps: Vec<Vec<usize>>,
    /// Of a script, from 1.
    pub lines: Vec<usize>,
}

/// What has been added to a project with a test.
#[derive(Debug, Default)]
pub struct Added {
    /// The test itself is the first one.
    pub tests: Vec<Listed>,
    pub scripts: Vec<Listed>,
    pub tables: Vec<Listed>,
    /// The project has no list of scripts where to put some of them.
    pub without_place: bool,
}

/// Why something was not saved.
#[derive(Debug, PartialEq)]
pub enum Problem {
    ChangedOnDisk(PathBuf),
    Other(String),
}

fn stem(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into()
}

/// A picture to be stored. TestComplete keeps them in this format.
fn picture_bytes(file: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(file).map_err(|e| tf!("{} cannot be read: {e}", file.display(); e = e))?;
    crate::runner::decode(&bytes).ok_or_else(|| tf!("{} is not a .png picture that can be read", file.display()))?;
    Ok(bytes)
}

fn steps_text(n: usize) -> String {
    if n == 1 { t!("one step").into() } else { tf!("{n} steps"; n = n) }
}

/// Code with another name for a variable of these tests: `KeywordTests.Test.Variables.Name`.
fn recoded(code: &str, tests: &[String], group: &str, old: &str, new: &str) -> String {
    let mut out = code.to_string();
    for t in tests {
        let head = format!("KeywordTests.{t}.{group}.");
        let written = format!("{head}{old}").to_ascii_lowercase();
        let low = out.to_ascii_lowercase();
        let mut from = 0;
        let mut done = String::new();
        for (i, m) in low.match_indices(&written) {
            let end = i + m.len();
            let before = low[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
            if before || low[end..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            done.push_str(&out[from..i + head.len()]);
            done.push_str(new);
            from = end;
        }
        done.push_str(&out[from..]);
        out = done;
    }
    out
}

/// A new identifier, like `{5BB0E3C1-…}`.
/// Something of another project, for one that did not have it: TestComplete gives it another key in each project, and does not
/// open a suite with the same one twice.
fn with_own_key(mut new: Listed) -> Listed {
    new.key = new_id();
    new
}

/// The first names of a list, and how many more there are.
pub fn some_of(names: &[String]) -> String {
    match names.len() {
        0..=4 => names.join(", "),
        n => tf!("{} and {} more", names[..3].join(", "), n - 3),
    }
}

pub fn new_id() -> String {
    let mut g = windows_sys::core::GUID::from_u128(0);
    // It only fails without an operating system behind.
    unsafe { windows_sys::Win32::System::Com::CoCreateGuid(&mut g) };
    let d = g.data4;
    format!("{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}", g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7])
}

/// Whether a file is an XML that can be read.
fn right_xml(file: &Path) -> Result<(), String> {
    let text = crate::xml::read_text(file)?;
    if !text.contains('\0') {
        roxmltree::Document::parse_with_options(&text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| tf!("{} is not a right XML: {}", file.display(), e))?;
    }
    Ok(())
}

/// How a program is called in a list, from the name of its file: only with what a name can have.
fn program_name(file: &str) -> String {
    let base: String = file.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if base.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') { base } else { format!("App_{base}") }
}

type Reading = (PathBuf, std::thread::JoinHandle<Result<Suite, String>>);

/// The suite that is being read while the window opens.
static READING: std::sync::Mutex<Option<Reading>> = std::sync::Mutex::new(None);

/// Begins to read a suite that is going to be opened at once: meanwhile, the window is made.
pub fn read_before(path: &Path) {
    let own = path.to_path_buf();
    let reading = std::thread::spawn(move || Suite::load(&own));
    *READING.lock().unwrap_or_else(|e| e.into_inner()) = Some((path.into(), reading));
}

/// What was being read, only once and when it is this one.
fn before(path: &Path) -> Option<Result<Suite, String>> {
    let (own, reading) = READING.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    if own == path { reading.join().ok() } else { None }
}

/// Puts a list in a `Stores`, with its key.
type PutList = fn(&Doc, &str, &Path) -> Result<Vec<Edit>, String>;

/// A new list of what is kept, with nothing, and how it is put in `Stores`.
fn kept_list(what: Stored) -> (String, PutList) {
    match what {
        Stored::Picture => (lists::new_regions(), lists::add_regions),
        Stored::File => (lists::new_files_list(), lists::add_files_list),
        Stored::Xml => (lists::new_xmls_list(), lists::add_xmls_list),
        Stored::Db => (lists::new_databases_list(), lists::add_databases_list),
        Stored::Object => (lists::new_objects_list(), lists::add_objects_list),
    }
}

/// File name and folder of a program for a list. The variables are asked once: Studio has those of when it was opened.
fn placed_program(list: &Path, home: Option<&Path>, program: &Path, used: apps::Root) -> (String, String) {
    static ALL: std::sync::OnceLock<Vec<(String, PathBuf)>> = std::sync::OnceLock::new();
    let near = home.map_or_else(|| apps::written(program, used), |h| apps::written_near(list, h, program, used));
    if !apps::fixed(&near.1) {
        return near;
    }
    apps::shortened(program, ALL.get_or_init(|| apps::folder_variables(crate::settings::windows_variables()))).unwrap_or(near)
}

impl Session {
    pub fn new(settings: Settings) -> Session {
        Session { settings, ..Session::default() }
    }

    /// As it is now, to look at it from another thread.
    pub fn copy(&self) -> Session {
        Session { settings: self.settings.clone(), suite: self.suite.clone(), files: self.files.clone(), version: self.version, ..Session::default() }
    }

    /// Opens a suite and forgets everything else, saved or not.
    pub fn open_suite(&mut self, path: &Path) -> Result<(), String> {
        let suite = match before(path) {
            Some(read) => read,
            None => Suite::load(path),
        }?;
        self.files.clear();
        self.done.clear();
        self.undone.clear();
        self.leaving.clear();
        self.binned.clear();
        self.emptied.clear();
        self.known.borrow_mut().clear();
        self.suite = Some(suite);
        Ok(())
    }

    /// Whether Windows keeps this file from being changed.
    pub fn read_only(&self, path: &Path) -> bool {
        path.metadata().is_ok_and(|m| m.permissions().readonly())
    }

    /// The same, remembered: for showing it all the time without asking the disk.
    pub fn locked(&self, path: &Path) -> bool {
        *self.known.borrow_mut().entry(path.into()).or_insert_with(|| self.read_only(path))
    }

    /// Name of the program that a project tests: the one of the settings; if they do not say it, one that it opens, or that another
    /// project of the suite opens, and that is in its map; and, without any, the one with more controls in the map.
    pub fn program(&self, p: usize) -> Option<String> {
        if self.settings.program.is_some() {
            return self.settings.program.clone();
        }
        let all = &self.suite.as_ref()?.projects;
        let map = all.get(p)?.maps.last()?;
        let mut mains = self.mains.borrow_mut();
        let known = mains.entry(file_id(map)).or_insert_with(|| match self.files.get(&file_id(map)) {
            Some(open) => mapping::programs(&open.doc),
            None => Doc::open(map).map(|d| mapping::programs(&d)).unwrap_or_default(),
        });
        // Only one whose controls are known can be the one.
        let of = |list: &[Project]| known.iter().find(|n| list.iter().any(|x| self::map::opens(x, n))).cloned();
        // With nothing in the map yet, the first one that is opened.
        let opened = |list: &[Project]| map::programs_of(list).into_iter().next();
        of(&all[p..=p]).or_else(|| of(all)).or_else(|| known.first().cloned()).or_else(|| opened(&all[p..=p])).or_else(|| opened(all))
    }

    pub fn open_test(&mut self, path: &Path) -> Result<(), String> {
        if let Some(open) = self.files.get(&file_id(path)) {
            return if open.doc.is_empty() { Err(t!("that test no longer exists").into()) } else { Ok(()) };
        }
        let doc = Doc::open(path)?;
        let test = Some(KeywordTest::read(&doc).map_err(|e| format!("{}: {e}", path.display()))?);
        self.files.insert(file_id(path), Open { doc, test, table: None });
        Ok(())
    }

    pub fn test(&self, path: &Path) -> Option<&KeywordTest> {
        self.files.get(&file_id(path))?.test.as_ref()
    }

    fn file_of(&self, place: &Place) -> Option<PathBuf> {
        match place {
            Place::DeclaredName(f, ..) | Place::DeclaredNote(f, ..) | Place::Optional(f, _) | Place::Kept(f, _) | Place::Tags(f) => Some(f.clone()),
            Place::Step(f, ..) | Place::Parameter(f, _) | Place::Variable(f, _) | Place::TableObject(f) | Place::Cell(f, ..) | Place::App(f, ..) | Place::AppPath(f, _) | Place::Property(f, _) => Some(f.clone()),
            Place::ProjectEnabled(_) | Place::ProjectStops(_) | Place::ProjectLimit(_) | Place::ProjectNote(_) => Some(self.suite.as_ref()?.path.clone()),
            Place::ItemName(p, _) | Place::ItemEnabled(p, _) | Place::ItemLimit(p, _) | Place::ItemTimes(p, _) | Place::ItemFailing(p, _) | Place::ItemNote(p, _) | Place::ItemParameter(p, ..) => Some(self.suite.as_ref()?.projects.get(*p)?.path.clone()),
        }
    }

    pub fn field(&self, place: &Place) -> Option<&Field> {
        let item = |p: &usize, path: &[usize]| self.suite.as_ref()?.projects.get(*p)?.item(path);
        match place {
            Place::Step(f, path, i) => self.test(f)?.step(path)?.fields.get(*i),
            Place::Parameter(f, i) => Some(&self.test(f)?.parameters.get(*i)?.field),
            Place::Variable(f, i) => Some(&self.declared(f, true)?.get(*i)?.field),
            Place::DeclaredName(f, v, i) => Some(&self.declared(f, *v)?.get(*i)?.name),
            Place::DeclaredNote(f, v, i) => Some(&self.declared(f, *v)?.get(*i)?.note),
            Place::Optional(f, i) => self.test(f)?.parameters.get(*i)?.optional.as_ref(),
            Place::Kept(f, i) => self.declared(f, true)?.get(*i)?.kept.as_ref(),
            Place::Tags(f) => Some(&self.test(f)?.tag_list),
            Place::TableObject(f) => self.table(f)?.object.as_ref(),
            Place::App(f, i, n) => self.programs(f)?.get(*i)?.fields.get(*n),
            Place::AppPath(f, i) => self.programs(f)?.get(*i)?.whole.as_ref(),
            // Not an attribute: they are changed apart.
            Place::Cell(..) => None,
            Place::ProjectEnabled(p) => self.suite.as_ref()?.projects.get(*p)?.enabled_field.as_ref(),
            Place::ProjectStops(p) => self.suite.as_ref()?.projects.get(*p)?.stops_field.as_ref(),
            Place::Property(f, i) => Some(&self.suite.as_ref()?.projects.get(self.project_at(f)?)?.properties.get(*i)?.field),
            Place::ItemName(p, path) => item(p, path)?.label.as_ref(),
            Place::ItemEnabled(p, path) => item(p, path)?.enabled.as_ref(),
            Place::ItemLimit(p, path) => item(p, path)?.limit.as_ref(),
            Place::ItemTimes(p, path) => item(p, path)?.times.as_ref(),
            Place::ItemFailing(p, path) => item(p, path)?.failing.as_ref(),
            Place::ItemNote(p, path) => item(p, path)?.note.as_ref(),
            Place::ProjectLimit(p) => self.suite.as_ref()?.projects.get(*p)?.limit_field.as_ref(),
            Place::ProjectNote(p) => self.suite.as_ref()?.projects.get(*p)?.note_field.as_ref(),
            Place::ItemParameter(p, path, i) => item(p, path)?.parameters.get(*i),
        }
    }

    /// The value of a password, that is written as `secrets` does.
    pub fn is_secret(&self, place: &Place) -> bool {
        matches!(place, Place::Variable(file, i) if self.declared(file, true).and_then(|l| l.get(*i)).is_some_and(|d| d.secret))
    }

    /// Changes a value in memory. Nothing reaches the disk until it is saved.
    pub fn set(&mut self, place: &Place, value: &str) -> Result<(), String> {
        if let Place::Cell(file, r, c) = place {
            let same = self.table(file).and_then(|t| t.rows.get(*r)?.get(*c)).is_some_and(|c| c.text == value);
            return if same { Ok(()) } else { self.edit_table(file, |d, _| table::set_cell(d, *r, *c, value)) };
        }
        let tags = if matches!(place, Place::Tags(_)) { openguitest_formats::tags::written(value)? } else { String::new() };
        let value = if matches!(place, Place::Tags(_)) { &tags } else { value };
        let field = self.field(place).ok_or(t!("that value is no longer there"))?;
        if field.value == value {
            return Ok(());
        }
        if matches!(place, Place::ItemLimit(..) | Place::ProjectLimit(_)) && value.parse::<u32>().is_err() {
            return Err(t!("the longest time is a number of minutes, and 0 is without it").into());
        }
        if matches!(place, Place::ItemTimes(..)) && !value.parse::<u32>().is_ok_and(|n| n > 0) {
            return Err(t!("it has to be 1 or more").into());
        }
        if matches!(place, Place::ItemFailing(..)) && !field.choices.iter().any(|c| c.0 == value) {
            return Err(tf!("it has to be one of these: {}", field.choices.iter().map(|c| format!("{} {}", c.0, c.1)).collect::<Vec<_>>().join(", ")));
        }
        if self.is_secret(place) && openguitest_formats::secrets::read(value).is_none() {
            return Err(t!("it is a password, and it cannot be left in view").into());
        }
        if let Place::DeclaredName(file, variable, i) = place {
            return self.rename_declared(file, *variable, *i, value).map(drop);
        }
        if let Place::App(file, i, regions::NAME) = place {
            if suite::has_extension(file, "tcRegions") || suite::has_extension(file, "tcFiles") || suite::has_extension(file, "tcXmls") || suite::has_extension(file, "tcDB") || suite::has_extension(file, "tcObjects") {
                return self.rename_region(file, *i, value);
            }
        }
        if let Place::App(file, i, n) = place {
            match *n {
                apps::NAME => {
                    let taken: Vec<&str> = self.programs(file).unwrap_or_default().iter().enumerate().filter(|(k, _)| k != i).map(|(_, e)| e.name.as_str()).collect();
                    apps::check_name(&taken, value)?;
                }
                apps::PROGRAM if value.trim().is_empty() => return Err(t!("the program is missing").into()),
                _ if field.name == "count" && value.trim().parse::<u32>().is_ok_and(|n| n == 0) => return Err(t!("it has to be 1 or more").into()),
                _ => {}
            }
        }
        let mut edits = field.set(value)?;
        let file = self.file_of(place).ok_or(t!("that file is no longer there"))?;
        if !self.files.contains_key(&file_id(&file)) {
            // The positions are those of when the suite was opened, and it may have changed since then.
            self.open_list(&file)?;
            return self.set(place, value);
        }
        if let Place::Step(_, path, _) = place {
            edits.extend(self.jumps_to(&file, path, value)?);
        }
        if let Place::AppPath(_, i) = place {
            let app = self.programs(&file).and_then(|l| l.get(*i)).ok_or(t!("that program is no longer there"))?;
            let edits = apps::set_whole(&app.fields, value)?;
            return self.apply(vec![(file, edits)]);
        }
        if let Place::Property(_, i) = place {
            // There may be another one that goes with it.
            let property = self.project_at(&file).and_then(|p| self.suite.as_ref()?.projects[p].properties.get(*i)).ok_or(t!("that setting is no longer there"))?;
            let edits = properties::set(self.doc(&file)?, property, value)?;
            return self.apply(vec![(file, edits)]);
        }
        self.apply(vec![(file, edits)])
    }

    /// The steps that jump to a label, when it is a label that gets another name. With two that are called the same, they stay with the other one.
    fn jumps_to(&self, file: &Path, path: &[usize], new: &str) -> Result<Vec<Edit>, String> {
        let Some(test) = self.test(file) else { return Ok(vec![]) };
        let Some(Kind::Label(old)) = test.step(path).map(|s| &s.kind) else { return Ok(vec![]) };
        let is = |n: &str| n.trim().eq_ignore_ascii_case(old.trim());
        let (mut same, mut jumps) = (0, vec![]);
        test.visit(&mut |s| match &s.kind {
            Kind::Label(l) if is(l) => same += 1,
            Kind::GoTo(l) if is(l) => jumps.extend(s.fields.iter().find(|f| f.name == "LabelName").cloned()),
            _ => {}
        });
        if same > 1 {
            return Ok(vec![]);
        }
        Ok(jumps.iter().map(|f| f.set(new)).collect::<Result<Vec<_>, _>>()?.concat())
    }

    /// Opens a suite, a project or a list of tests to change it. Tests are open since they are shown.
    fn open_list(&mut self, file: &Path) -> Result<(), String> {
        let id = file_id(file);
        if !self.files.contains_key(&id) {
            let doc = Doc::open(file)?;
            self.files.insert(id.clone(), Open { doc, test: None, table: None });
            self.refresh(&id);
        }
        Ok(())
    }

    /// Several changes that are undone together, or none if something fails.
    pub fn as_one<T>(&mut self, change: impl FnOnce(&mut Session) -> Result<T, String>) -> Result<T, String> {
        let before = self.done.len();
        let made = change(self);
        if made.is_ok() {
            let all: Vec<PathBuf> = self.done.drain(before.min(self.done.len())..).flatten().collect();
            if !all.is_empty() {
                self.done.push(all);
            }
        } else {
            while self.done.len() > before {
                self.undo();
                self.undone.pop();
            }
        }
        made
    }

    /// Changes one or several files as a single step to undo. If one of them fails, none changes.
    fn apply(&mut self, changes: Vec<(PathBuf, Vec<Edit>)>) -> Result<(), String> {
        for (file, _) in &changes {
            if self.read_only(file) {
                return Err(tf!("{} is read-only", file.display()));
            }
        }
        let mut touched: Vec<PathBuf> = Vec::new();
        for (file, edits) in changes {
            let id = file_id(&file);
            let doc = &mut self.files.get_mut(&id).ok_or(t!("that file is not open"))?.doc;
            match doc.apply(edits) {
                Ok(false) => {}
                Ok(true) => {
                    self.refresh(&id);
                    touched.push(id);
                }
                Err(e) => {
                    for id in &touched {
                        self.files.get_mut(id).unwrap().doc.undo();
                        self.refresh(id);
                    }
                    return Err(e);
                }
            }
        }
        if !touched.is_empty() {
            self.done.push(touched);
            self.version += 1;
            self.undone.clear();
        }
        Ok(())
    }

    fn doc(&self, file: &Path) -> Result<&Doc, String> {
        self.files.get(&file_id(file)).map(|f| &f.doc).ok_or_else(|| t!("that file is not open").into())
    }

    /// Takes a value from another place: a variable, an expression...
    pub fn assign(&mut self, place: &Place, source: Source, value: &str) -> Result<(), String> {
        let edits = self.field(place).ok_or(t!("that value is no longer there"))?.assign(source, value)?;
        let file = self.file_of(place).ok_or(t!("that file is no longer there"))?;
        self.apply(vec![(file, edits)])
    }

    pub fn copy_steps(&self, file: &Path, steps: &Steps) -> Result<String, String> {
        edit::copy(self.doc(file)?, steps)
    }

    /// Puts some steps inside a new group. Returns where it is.
    pub fn group_steps(&mut self, file: &Path, steps: &Steps, name: &str) -> Result<Vec<usize>, String> {
        let edits = edit::group(self.doc(file)?, steps, name)?;
        self.apply(vec![(file.into(), edits)])?;
        Ok([&steps.parent[..], &[steps.range.start]].concat())
    }

    /// Puts some steps inside of a new one, as it is when it is created. Returns where it is.
    pub fn wrap_steps(&mut self, file: &Path, steps: &Steps, text: &str) -> Result<Vec<usize>, String> {
        let text = self.in_language(file, text);
        let edits = edit::wrap(self.doc(file)?, steps, &text)?;
        self.apply(vec![(file.into(), edits)])?;
        Ok([&steps.parent[..], &[steps.range.start]].concat())
    }

    /// Takes a group out, without what it has. Returns where that is now.
    pub fn ungroup_steps(&mut self, file: &Path, path: &[usize]) -> Result<Steps, String> {
        let (edits, count) = edit::ungroup(self.doc(file)?, path)?;
        self.apply(vec![(file.into(), edits)])?;
        let (last, parent) = path.split_last().ok_or(t!("that step is no longer there"))?;
        Ok(Steps { parent: parent.into(), range: *last..last + count })
    }

    /// Returns where the new steps are.
    pub fn insert_steps(&mut self, file: &Path, parent: &[usize], index: usize, text: &str) -> Result<Steps, String> {
        let text = &self.in_language(file, text);
        let edits = edit::insert(self.doc(file)?, parent, index, text)?;
        self.apply(vec![(file.into(), edits)])?;
        Ok(Steps { parent: parent.into(), range: index..index + edit::count(text)? })
    }

    /// A new step comes in DelphiScript: what it says of its code has to be of the language of its project.
    fn in_language(&self, file: &Path, text: &str) -> String {
        let language = self.suite.iter().flat_map(|s| &s.projects).find(|p| p.keywords.iter().any(|k| suite::file_id(&k.path) == suite::file_id(file))).and_then(|p| p.language);
        text.replace(Language::id(None), Language::id(language))
    }

    pub fn remove_steps(&mut self, file: &Path, steps: &Steps) -> Result<(), String> {
        let edits = edit::remove(self.doc(file)?, steps)?;
        self.apply(vec![(file.into(), edits)])
    }

    pub fn move_steps(&mut self, file: &Path, steps: &Steps, parent: &[usize], index: usize) -> Result<Steps, String> {
        let (edits, now) = edit::relocate(self.doc(file)?, steps, parent, index)?;
        self.apply(vec![(file.into(), edits)])?;
        Ok(now)
    }

    pub fn disable_steps(&mut self, file: &Path, steps: &Steps, disabled: bool) -> Result<(), String> {
        let edits = edit::set_disabled(self.doc(file)?, steps, disabled)?;
        self.apply(vec![(file.into(), edits)])
    }

    pub fn set_wait(&mut self, file: &Path, path: &[usize], ms: &str) -> Result<(), String> {
        let edits = edit::set_wait(self.doc(file)?, path, ms)?;
        self.apply(vec![(file.into(), edits)])
    }

    /// Another operation for a step on an object, by its identifier in `steps::MENU`.
    pub fn set_method(&mut self, file: &Path, path: &[usize], id: &str) -> Result<(), String> {
        let object = self.test(file).and_then(|t| t.step(path)).and_then(|s| s.field("Object")).map(|f| f.value.clone());
        self.change_step(file, path, &crate::steps::create(id, &crate::steps::Near { object, ..Default::default() })?)
    }

    /// Another kind of step in the place of one.
    pub fn replace_step(&mut self, file: &Path, path: &[usize], fresh: &str) -> Result<(), String> {
        let edits = edit::replace(self.doc(file)?, path, &self.in_language(file, fresh))?;
        self.apply(vec![(file.into(), edits)])
    }

    /// What a new step does, in the place of one of the same kind: another routine or another test, with what both have in common.
    pub fn change_step(&mut self, file: &Path, path: &[usize], fresh: &str) -> Result<(), String> {
        let edits = edit::set_method(self.doc(file)?, path, &self.in_language(file, fresh))?;
        self.apply(vec![(file.into(), edits)])
    }

    pub fn set_check(&mut self, file: &Path, path: &[usize], check: ObjectCheck) -> Result<(), String> {
        let edits = edit::set_check(self.doc(file)?, path, check)?;
        self.apply(vec![(file.into(), edits)])
    }

    pub fn add_comparison(&mut self, file: &Path, path: &[usize]) -> Result<(), String> {
        let edits = edit::add_comparison(self.doc(file)?, path)?;
        self.apply(vec![(file.into(), edits)])
    }

    pub fn add_argument(&mut self, file: &Path, path: &[usize], name: &str) -> Result<(), String> {
        let edits = edit::add_argument(self.doc(file)?, path, name)?;
        self.apply(vec![(file.into(), edits)])
    }

    pub fn remove_argument(&mut self, file: &Path, path: &[usize], name: &str) -> Result<(), String> {
        let edits = edit::remove_argument(self.doc(file)?, path, name)?;
        self.apply(vec![(file.into(), edits)])
    }

    pub fn remove_comparison(&mut self, file: &Path, path: &[usize], index: usize) -> Result<(), String> {
        let edits = edit::remove_comparison(self.doc(file)?, path, index)?;
        self.apply(vec![(file.into(), edits)])
    }

    pub fn add_variable(&mut self, file: &Path, name: &str, kind: Type) -> Result<(), String> {
        self.open_declaring(file)?;
        let edits = edit::add_variable(self.doc(file)?, name, kind, &new_id())?;
        self.apply(vec![(file.into(), edits)])
    }

    /// A variable that goes through the rows of a CSV file. Its name.
    pub fn add_csv(&mut self, file: &Path, csv: &Path) -> Result<String, String> {
        self.open_declaring(file)?;
        let text = crate::xml::read_text(csv)?;
        let head = text.lines().next().unwrap_or("");
        // The one that is more times in the names of the columns.
        let separator = [',', ';', '\t'].into_iter().max_by_key(|s| (head.matches(*s).count(), *s == ',')).unwrap_or(',');
        let own = Csv { separators: separator.to_string(), united: false, quote: Some('"'), header: true };
        let csv = self.data_path(file, csv);
        self.add_data(file, &Data { file: csv, from: Origin::Csv(own), more: vec![] })
    }

    /// A file of data as it is written: from the one that has the variable when both are of the same project, so that they can be taken to another place.
    pub fn data_path(&self, own: &Path, data: &Path) -> String {
        let home = self.suite.iter().flat_map(|s| &s.projects).find(|p| [&p.path].into_iter().chain(p.keywords.iter().map(|k| &k.path)).any(|f| file_id(f) == file_id(own))).and_then(|p| p.path.parent());
        if home.is_some_and(|h| data.starts_with(h)) { lists::relative(own, data) } else { data.display().to_string() }
    }

    /// A variable with the rows of a file or of a database, called as the file, the sheet or the table. Returns its name.
    pub fn add_data(&mut self, file: &Path, data: &Data) -> Result<String, String> {
        self.open_declaring(file)?;
        let called = match &data.from {
            Origin::Table { name, .. } => name.clone(),
            Origin::Query { .. } => "Query".into(),
            _ => stem(Path::new(&data.file)),
        };
        let base: String = called.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
        let base = if base.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') { base } else { format!("Data_{base}") };
        let taken = |n: &String| self.declared(file, true).unwrap_or_default().iter().any(|d| d.field.name.eq_ignore_ascii_case(n));
        let name = std::iter::once(base.clone()).chain((1..).map(|n| format!("{base}{n}"))).find(|n| !taken(n)).unwrap();
        let edits = edit::add_data(self.doc(file)?, &name, data, &new_id())?;
        self.apply(vec![(file.into(), edits)])?;
        Ok(name)
    }

    /// Another place for the rows of one of the variables.
    pub fn set_data(&mut self, file: &Path, index: usize, data: &Data) -> Result<(), String> {
        self.open_declaring(file)?;
        let edits = edit::set_data(self.doc(file)?, index, data)?;
        self.apply(vec![(file.into(), edits)])
    }

    /// Other columns and rows for a variable that has them inside. Each one says which one it was, if it was there.
    pub fn set_rows(&mut self, file: &Path, index: usize, columns: &[(Option<usize>, String)], rows: &[(Option<usize>, Vec<crate::keyword::Cell>)]) -> Result<(), String> {
        self.open_declaring(file)?;
        let edits = edit::set_rows(self.doc(file)?, index, columns, rows)?;
        self.apply(vec![(file.into(), edits)])
    }

    /// Something else for a step on a process: another method, or a property.
    pub fn set_process_action(&mut self, file: &Path, path: &[usize], action: &str) -> Result<(), String> {
        let name = self.test(file).and_then(|t| t.step(path)).and_then(|s| s.field("Process")).map(|f| f.value.clone()).unwrap_or_default();
        self.change_step(file, path, &crate::steps::of_process(&name, action)?)
    }

    /// The same for a step on a control that is found by its picture.
    pub fn set_image_action(&mut self, file: &Path, path: &[usize], action: &str) -> Result<(), String> {
        let step = self.test(file).and_then(|t| t.step(path));
        let of = |name: &str| step.and_then(|s| s.field(name)).map(|f| f.value.clone()).unwrap_or_default();
        let fresh = crate::steps::of_image(&of("ImageSet"), &of("Image"), action)?;
        self.change_step(file, path, &fresh)
    }

    /// The same for a step on a text that is read.
    pub fn set_ocr_action(&mut self, file: &Path, path: &[usize], action: &str) -> Result<(), String> {
        let object = self.test(file).and_then(|t| t.step(path)).and_then(|s| s.field("Object")).map(|f| f.value.clone()).unwrap_or_default();
        self.change_step(file, path, &crate::steps::of_ocr(&object, action)?)
    }

    /// Another method for a `Call Object Method`, of its object or of another one. Without `member`, the same when that object has it.
    pub fn set_call(&mut self, file: &Path, path: &[usize], object: Option<&str>, member: Option<&str>) -> Result<(), String> {
        let step = self.test(file).and_then(|t| t.step(path)).ok_or(t!("that step is no longer there"))?;
        let at = step.fields.iter().position(|f| f.name == "Object").ok_or(t!("malformed step"))?;
        let Kind::Action { method, .. } = &step.kind else { return Err(t!("malformed step").into()) };
        let on = object.unwrap_or(&step.fields[at].value).to_string();
        let all = crate::steps::members_of(&on);
        let name = match member {
            Some(m) => m,
            None => all.iter().find(|m| m.name.eq_ignore_ascii_case(method)).or(all.first()).map(|m| m.name).ok_or(t!("unknown step"))?,
        };
        let fresh = crate::steps::call_member(&on, name)?;
        self.as_one(|s| {
            s.change_step(file, path, &fresh)?;
            let Some(object) = object else { return Ok(()) };
            // The object goes on being the one that it had: now it is another one.
            let at = s.test(file).and_then(|t| t.step(path)).and_then(|x| x.fields.iter().position(|f| f.name == "Object")).ok_or(t!("malformed step"))?;
            s.set(&Place::Step(file.into(), path.to_vec(), at), object)
        })
    }

    /// Something else for what a step looks for: what the step `id` does, or only whether it is there.
    pub fn set_found_action(&mut self, file: &Path, path: &[usize], id: Option<&str>) -> Result<(), String> {
        let object = self.test(file).and_then(|t| t.step(path)).and_then(|s| s.field("Object")).map(|f| f.value.clone()).unwrap_or_default();
        self.change_step(file, path, &crate::steps::found(id, &object)?)
    }

    /// Only the variables that nobody uses can go.
    pub fn remove_variable(&mut self, file: &Path, index: usize) -> Result<(), String> {
        self.open_declaring(file)?;
        if self.is_suite(file) {
            let name = self.declared_name(file, true, index)?;
            if let Some(user) = self.uses_of_suite_variable(&name).first() {
                return Err(tf!("the variable {name} is used in {}", user.name; name = name));
            }
            let edits = edit::remove_variable(self.doc(file)?, index)?;
            return self.apply(vec![(file.into(), edits)]);
        }
        if let Some(p) = self.project_at(file) {
            let name = self.declared_name(file, true, index)?;
            if let Some(user) = self.uses_of_variable(p, &name).first() {
                return Err(tf!("the variable {name} is used in {}", user.name; name = name));
            }
            let edits = edit::remove_variable(self.doc(file)?, index)?;
            return self.apply(vec![(file.into(), edits)]);
        }
        let name = self.test(file).and_then(|t| t.variables.get(index)).ok_or(t!("that variable is no longer there"))?.field.name.clone();
        let here = self.test(file).map_or(0, |t| t.uses(&name, "Variables"));
        if here > 0 {
            return Err(tf!("the variable {name} is used in {}", steps_text(here); name = name));
        }
        for test in self.names(file) {
            if let Some(o) = self.written_elsewhere(file, &format!("KeywordTests.{test}.Variables.{name}")).first() {
                return Err(tf!("the variable {name} is used in {o}"; name = name, o = o));
            }
        }
        let edits = edit::remove_variable(self.doc(file)?, index)?;
        self.apply(vec![(file.into(), edits)])
    }

    /// Projects that have this test, with its key in each one.
    fn listings(&self, file: &Path) -> Vec<Listing> {
        let id = file_id(file);
        self.suite.iter().flat_map(|s| s.listings.get(&id)).flatten().cloned().collect()
    }

    /// Names of a test in the projects that have it: nearly always, the one of its file.
    fn names(&self, file: &Path) -> Vec<String> {
        let mut out: Vec<String> = self.listings(file).into_iter().map(|l| l.name).collect();
        out.push(stem(file));
        out.sort();
        out.dedup();
        out
    }

    /// Adds a parameter to a test and to the lists of tests of all its projects.
    pub fn add_parameter(&mut self, file: &Path, name: &str, kind: Type) -> Result<(), String> {
        let mut changes = vec![(file.to_path_buf(), edit::add_parameter(self.doc(file)?, name, kind)?)];
        for Listing { project, key, .. } in self.listings(file) {
            self.open_list(&project)?;
            let edits = edit::add_item_parameter(self.doc(&project)?, &key, name.trim(), kind)?;
            if !edits.is_empty() {
                changes.push((project, edits));
            }
        }
        self.apply(changes)
    }

    /// Only the parameters that nobody uses or gives can go.
    pub fn remove_parameter(&mut self, file: &Path, index: usize) -> Result<(), String> {
        let name = self.test(file).and_then(|t| t.parameters.get(index)).ok_or(t!("that parameter is no longer there"))?.field.name.clone();
        let here = self.test(file).map_or(0, |t| t.uses(&name, "Parameters"));
        if here > 0 {
            return Err(tf!("the parameter {name} is used in {}", steps_text(here); name = name));
        }
        let names = self.names(file);
        let given = self.others(file).into_iter().find(|(_, t)| {
            let mut found = false;
            t.visit(&mut |s| found |= matches!(&s.kind, Kind::Keyword(k) if names.iter().any(|n| n.eq_ignore_ascii_case(k))) && s.field(&name).is_some());
            found
        });
        if let Some((test, _)) = given {
            return Err(tf!("{} gives a value to the parameter {name}", stem(&test); name = name));
        }
        let mut changes = vec![(file.to_path_buf(), edit::remove_parameter(self.doc(file)?, index)?)];
        for Listing { project, key, .. } in self.listings(file) {
            self.open_list(&project)?;
            let edits = edit::remove_item_parameter(self.doc(&project)?, &key, &name)?;
            if !edits.is_empty() {
                changes.push((project, edits));
            }
        }
        self.apply(changes)
    }

    /// Position of a project of the suite, by its file.
    pub fn project_at(&self, file: &Path) -> Option<usize> {
        let id = file_id(file);
        self.suite.as_ref()?.projects.iter().position(|p| file_id(&p.path) == id)
    }

    pub fn is_suite(&self, file: &Path) -> bool {
        self.suite.as_ref().is_some_and(|s| file_id(&s.path) == file_id(file))
    }

    /// Variables or parameters of a test. A project and a suite have variables too.
    pub fn declared(&self, file: &Path, variable: bool) -> Option<&[Declared]> {
        match self.test(file) {
            Some(t) => Some(if variable { &t.variables[..] } else { &t.parameters[..] }),
            None if variable && self.is_suite(file) => Some(&self.suite.as_ref()?.variables[..]),
            None => Some(&self.suite.as_ref()?.projects[self.project_at(file).filter(|_| variable)?].variables[..]),
        }
    }

    fn declared_name(&self, file: &Path, variable: bool, index: usize) -> Result<String, String> {
        Ok(self.declared(file, variable).and_then(|l| l.get(index)).ok_or(t!("it is no longer there"))?.field.name.clone())
    }

    /// The same change in every project that runs a test, with its key in each one.
    fn in_projects(&mut self, file: &Path, changes: &mut Vec<(PathBuf, Vec<Edit>)>, f: impl Fn(&Doc, &str) -> Result<Vec<Edit>, String>) -> Result<(), String> {
        for Listing { project, key, .. } in self.listings(file) {
            self.open_list(&project)?;
            let edits = f(self.doc(&project)?, &key)?;
            if !edits.is_empty() {
                changes.push((project, edits));
            }
        }
        Ok(())
    }

    /// Another name for a variable or a parameter: also in the steps of its test, in what the projects run and in the
    /// tests that give it a value. Gives how many files have changed besides its own.
    pub fn rename_declared(&mut self, file: &Path, variable: bool, index: usize, new: &str) -> Result<usize, String> {
        let (old, new) = (self.declared_name(file, variable, index)?, new.trim().to_string());
        if old == new {
            return Ok(0);
        }
        self.open_declaring(file)?;
        if let Some(p) = self.project_at(file) {
            return self.rename_project_variable(p, index, &old, &new);
        }
        if self.is_suite(file) {
            return self.rename_suite_variable(index, &old, &new);
        }
        let mut own = edit::rename_declared(self.doc(file)?, variable, index, &new)?;
        let names = self.names(file);
        let group = if variable { "Variables" } else { "Parameters" };
        // From a script, or from the code of another test, it is not changed here: it would be easy to spoil it.
        if !old.eq_ignore_ascii_case(&new) {
            for test in &names {
                if let Some(o) = self.written_elsewhere(file, &format!("KeywordTests.{test}.{group}.{old}")).first() {
                    return Err(tf!("{old} is used in the code of {o}: change it there first"; old = old, o = o));
                }
            }
        }
        let format = if variable { Format::Variable } else { Format::Parameter };
        let mut wrong = None;
        let test = self.test(file).ok_or(t!("that test is no longer open"))?;
        test.visit(&mut |s| {
            for f in &s.fields {
                let changed = match f.format {
                    Format::Code | Format::Snippet => Some(recoded(&f.value, &names, group, &old, &new)).filter(|n| *n != f.value),
                    Format::Column if variable && f.is_local() && f.variable().is_some_and(|v| v.eq_ignore_ascii_case(&old)) => Some(f.with_variable(&new)),
                    other if other == format && f.is_local() && f.value.eq_ignore_ascii_case(&old) => Some(new.clone()),
                    _ => None,
                };
                match changed.map(|c| f.set(&c)) {
                    Some(Ok(edits)) => own.extend(edits),
                    Some(Err(e)) => wrong = Some(e),
                    None => {}
                }
            }
        });
        if let Some(e) = wrong {
            return Err(e);
        }
        let mut changes = vec![(file.to_path_buf(), own)];
        if !variable {
            self.in_projects(file, &mut changes, |d, key| edit::rename_item_parameter(d, key, &old, &new))?;
            for f in self.callers(file, &old) {
                self.open_test(&f)?;
                let edits = edit::rename_argument(self.doc(&f)?, &names, &old, &new)?;
                if !edits.is_empty() {
                    changes.push((f, edits));
                }
            }
        }
        let others = changes.len() - 1;
        self.apply(changes)?;
        Ok(others)
    }

    /// Tests that give a value to a parameter of another one.
    pub fn callers(&self, file: &Path, parameter: &str) -> Vec<PathBuf> {
        let names = self.names(file);
        self.others(file).into_iter().filter(|(_, t)| {
            let mut found = false;
            t.visit(&mut |s| found |= matches!(&s.kind, Kind::Keyword(k) if names.iter().any(|n| n.eq_ignore_ascii_case(k))) && s.field(parameter).is_some());
            found
        }).map(|(f, _)| f).collect()
    }

    /// Another kind, with the same value when it can be.
    pub fn retype_declared(&mut self, file: &Path, variable: bool, index: usize, kind: Type) -> Result<(), String> {
        self.open_declaring(file)?;
        let d = self.declared(file, variable).and_then(|l| l.get(index)).ok_or(t!("it is no longer there"))?;
        if d.secret {
            return Err(t!("it is a password: remove it and add another variable").into());
        }
        let (name, value) = (d.field.name.clone(), d.field.value.clone());
        let edits = if variable { edit::retype_variable(self.doc(file)?, index, kind, &value)? } else { edit::retype_parameter(self.doc(file)?, index, kind, &value)? };
        let mut changes = vec![(file.to_path_buf(), edits)];
        if !variable {
            self.in_projects(file, &mut changes, |d, key| edit::retype_item_parameter(d, key, &name, kind))?;
        }
        self.apply(changes)
    }

    /// Takes a variable or a parameter one place up or down.
    pub fn move_declared(&mut self, file: &Path, variable: bool, index: usize, up: bool) -> Result<(), String> {
        self.open_declaring(file)?;
        let count = self.declared(file, variable).map_or(0, <[_]>::len);
        let first = if up { index.checked_sub(1) } else { Some(index).filter(|i| i + 1 < count) };
        let Some(first) = first else { return Ok(()) };
        let mut changes = vec![(file.to_path_buf(), edit::swap_declared(self.doc(file)?, variable, first)?)];
        if !variable {
            let (a, b) = (self.declared_name(file, false, first)?, self.declared_name(file, false, first + 1)?);
            self.in_projects(file, &mut changes, |d, key| edit::swap_item_parameters(d, key, &a, &b))?;
        }
        self.apply(changes)
    }

    /// The other tests of all the projects, as they are now.
    fn others(&self, file: &Path) -> Vec<(PathBuf, KeywordTest)> {
        let own = file_id(file);
        let all = self.suite.iter().flat_map(|s| s.listings.keys()).filter(|f| **f != own);
        all.filter_map(|f| {
            let test = match self.files.get(f) {
                Some(open) => open.test.clone()?,
                None => KeywordTest::read(&Doc::open(f).ok()?).ok()?,
            };
            Some((f.clone(), test))
        }).collect()
    }

    /// Steps of all the tests that name an object, or something of it. In the order of the names of the tests.
    pub fn uses_of(&self, code: &str) -> Vec<(PathBuf, Vec<Vec<usize>>)> {
        let code = code.to_lowercase();
        let has = |text: &str| {
            let text = text.to_lowercase();
            text.match_indices(&code).any(|(i, m)| !text[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        };
        fn walk(steps: &[crate::keyword::Step], at: &[usize], has: &dyn Fn(&str) -> bool, out: &mut Vec<Vec<usize>>) {
            for (i, s) in steps.iter().enumerate() {
                let path = [at, &[i]].concat();
                if s.fields.iter().any(|f| has(&f.value)) {
                    out.push(path.clone());
                }
                walk(&s.children, &path, has, out);
            }
        }
        let mut out: Vec<_> = self.others(Path::new("")).into_iter().filter_map(|(file, test)| {
            let mut steps = Vec::new();
            walk(&test.steps, &[], &has, &mut steps);
            (!steps.is_empty()).then_some((file, steps))
        }).collect();
        out.sort_by_key(|(f, _)| stem(f));
        out
    }

    /// Tests and scripts where a name is written.
    fn written_elsewhere(&self, file: &Path, name: &str) -> Vec<String> {
        let name = name.to_lowercase();
        let has = |text: &str| {
            let text = text.to_lowercase();
            text.match_indices(&name).any(|(i, m)| !text[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        };
        let tests = self.others(file).into_iter().filter(|(_, t)| {
            let mut found = false;
            t.visit(&mut |s| found |= s.fields.iter().any(|f| has(&f.value)));
            found
        }).map(|(f, _)| stem(&f));
        let scripts = self.suite.iter().flat_map(|s| &s.projects).flat_map(|p| &p.scripts)
            .filter(|s| crate::steps::read_script(&s.path).is_ok_and(|t| has(&t))).map(|s| s.name.clone());
        tests.chain(scripts).collect()
    }

    /// Reads again what a file contains after changing it.
    fn refresh(&mut self, id: &Path) {
        let Some(open) = self.files.get_mut(id) else { return };
        if open.doc.is_empty() {
            (open.test, open.table) = (None, None);
            return;
        }
        if crate::languages::is_script(id) || suite::has_extension(id, "feature") {
            return;
        }
        if id.extension().is_some_and(|e| e == "tctbl") {
            open.table = Table::read(&open.doc).ok();
            return;
        }
        if id.extension().is_some_and(|e| e == "tckdtest") {
            open.test = KeywordTest::read(&open.doc).ok();
            return;
        }
        if id.extension().is_some_and(|e| e == "tctas" || e == "tcax" || e == "tcregions" || e == "tcfiles" || e == "tcxmls" || e == "tcdb" || e == "tcobjects" || e == "tctestcases" || e == "tcir") {
            for x in self.suite.iter_mut().flat_map(|s| &mut s.projects).flat_map(|p| &mut p.extras).filter(|x| file_id(&x.path) == id) {
                x.entries = suite::extra_entries(x.kind, &open.doc);
            }
            return;
        }
        // A set of the image repository: what it has now.
        if id.extension().is_some_and(|e| e == "tciris") {
            for e in self.suite.iter_mut().flat_map(|s| &mut s.projects).flat_map(|p| &mut p.extras).flat_map(|x| &mut x.entries).filter(|e| e.file.as_ref().is_some_and(|f| file_id(f) == id)) {
                e.inside = openguitest_formats::images::items(&open.doc).into_iter().map(|i| i.name).collect();
            }
            return;
        }
        if let Some(suite) = &mut self.suite {
            if file_id(&suite.path) == id {
                suite.arrange(&open.doc);
                return;
            }
            if id.extension().is_some_and(|e| e == "tckdt" || e == "tcscript" || e == "tctbls") {
                suite.relist(&open.doc);
                return;
            }
        }
        for p in self.suite.iter_mut().flat_map(|s| &mut s.projects).filter(|p| file_id(&p.path) == id) {
            p.items = suite::items(&open.doc);
            p.language = suite::language(&open.doc);
            p.variables = suite::variables(&open.doc);
            p.properties = properties::all(&open.doc);
        }
        // The same with its first program, and with its map of names.
        let own: Vec<_> = self.suite.iter().flat_map(|s| &s.projects).enumerate().filter(|(_, p)| file_id(&p.path) == id).map(|(i, p)| (i, self.list_now(&p.path))).collect();
        for (i, parts) in own {
            let of = |extension: &str| parts.iter().map(|l| l.path.clone()).filter(|f| suite::has_extension(f, extension)).collect::<Vec<_>>();
            let now = [(suite::ExtraKind::Apps, "tcTAs"), (suite::ExtraKind::Events, "tcAX"), (suite::ExtraKind::Scenarios, "tcTestCases"), (suite::ExtraKind::Images, "tcIR")].map(|(kind, extension)| (kind, of(extension).into_iter().map(|path| {
                let entries = match self.files.get(&file_id(&path)) {
                    Some(open) => suite::extra_entries(kind, &open.doc),
                    None => Doc::open(&path).map(|d| suite::extra_entries(kind, &d)).unwrap_or_default(),
                };
                suite::Extra { kind, path, entries }
            }).collect::<Vec<_>>()));
            let lists = [(ListKind::Keywords, "tcKDT"), (ListKind::Scripts, "tcScript")].map(|(kind, extension)| (kind, of(extension).into_iter().next().map(|l| (self.list_now(&l), l))));
            for (kind, list) in lists {
                self.suite.as_mut().unwrap().put_list(i, kind, list);
            }
            let p = &mut self.suite.as_mut().unwrap().projects[i];
            p.maps = of("tcNM");
            // In their place: what is chosen in the tree is known by it.
            for (kind, all) in now {
                if p.extras.iter().filter(|x| x.kind == kind).count() != all.len() {
                    p.extras.retain(|x| x.kind != kind);
                    p.extras.extend(all);
                }
            }
        }
        // Its first table brings a list that was not there, and undoing it takes the list away.
        let stores = id.extension().is_some_and(|e| e == "tcstores");
        let near = |p: &Project| file_id(&p.path) == id || stores && p.path.parent().is_some_and(|h| id.starts_with(file_id(h)));
        let found: Vec<_> = self.suite.iter().flat_map(|s| &s.projects).enumerate().filter(|(_, p)| near(p)).map(|(i, p)| (i, self.tables_of(&p.path))).collect();
        for (i, tables) in found {
            // The same with its first picture, and with its first file.
            for (kind, what) in [(suite::ExtraKind::Regions, Stored::Picture), (suite::ExtraKind::Files, Stored::File), (suite::ExtraKind::Xml, Stored::Xml), (suite::ExtraKind::Db, Stored::Db), (suite::ExtraKind::Objects, Stored::Object)] {
                let now = self.stored_of(&self.suite.as_ref().unwrap().projects[i].path, what).map(|path| {
                    let entries = match self.files.get(&file_id(&path)) {
                        Some(open) => suite::extra_entries(kind, &open.doc),
                        None => Doc::open(&path).map(|d| suite::extra_entries(kind, &d)).unwrap_or_default(),
                    };
                    suite::Extra { kind, path, entries }
                });
                let p = &mut self.suite.as_mut().unwrap().projects[i];
                let had = p.extras.iter().find(|x| x.kind == kind).map(|x| file_id(&x.path));
                if had != now.as_ref().map(|x| file_id(&x.path)) {
                    p.extras.retain(|x| x.kind != kind);
                    p.extras.extend(now);
                }
            }
            let p = &mut self.suite.as_mut().unwrap().projects[i];
            let had = p.list(ListKind::Tables).map(|l| file_id(l));
            if had != tables.as_ref().map(|t| file_id(&t.0)) {
                p.lists.retain(|l| l.0 != ListKind::Tables);
                (p.lists.extend(tables.iter().map(|t| (ListKind::Tables, t.0.clone()))), p.tables = tables.map(|t| t.1).unwrap_or_default());
            }
        }
    }

    /// How many changes can be undone.
    pub fn changes(&self) -> usize {
        self.done.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Files of the change that would be undone, or done again.
    pub fn last_change(&self, undone: bool) -> &[PathBuf] {
        if undone { &self.undone } else { &self.done }.last().map_or(&[], |f| &f[..])
    }

    /// Returns the file that changed.
    pub fn undo(&mut self) -> Option<PathBuf> {
        let files = self.done.pop()?;
        for id in &files {
            self.files.get_mut(id)?.doc.undo();
            self.refresh(id);
        }
        self.undone.push(files.clone());
        self.version += 1;
        files.into_iter().next()
    }

    pub fn redo(&mut self) -> Option<PathBuf> {
        let files = self.undone.pop()?;
        for id in &files {
            self.files.get_mut(id)?.doc.redo();
            self.refresh(id);
        }
        self.done.push(files.clone());
        self.version += 1;
        files.into_iter().next()
    }

    pub fn is_modified(&self, path: &Path) -> bool {
        self.files.get(&file_id(path)).is_some_and(|f| f.doc.modified())
    }

    pub fn modified(&self) -> Vec<PathBuf> {
        let mut out: Vec<_> = self.files.values().filter(|f| f.doc.modified()).map(|f| f.doc.path.clone()).collect();
        out.sort();
        out
    }

    /// Saves everything changed, or stops at the first problem. Returns how many files were written.
    pub fn save_all(&mut self) -> Result<usize, Problem> {
        let files = self.modified();
        for f in &files {
            self.save(f, false)?;
        }
        self.throw_away().map_err(Problem::Other)?;
        Ok(files.len())
    }

    pub fn save(&mut self, path: &Path, overwrite: bool) -> Result<(), Problem> {
        if self.read_only(path) {
            return Err(Problem::Other(tf!("{} is read-only", path.display())));
        }
        let id = file_id(path);
        let Some(open) = self.files.get_mut(&id) else { return Ok(()) };
        // What somebody else has changed is asked about first, below.
        if open.doc.is_empty() && self.binned.contains(&id) && std::fs::read(path).is_ok_and(|now| overwrite || open.doc.is_saved_as(&now)) {
            recycle(&[open.doc.path().to_path_buf()]).map_err(|e| Problem::Other(tf!("{} could not be sent to the Recycle Bin: {e}", path.display(); e = e)))?;
        }
        open.doc.save(overwrite).map_err(|e| match e {
            SaveError::ChangedOnDisk => Problem::ChangedOnDisk(path.into()),
            SaveError::Other(e) => Problem::Other(e),
        })
    }

    /// Name of a test as it is written: the paths that identify the files are in lower case.
    fn test_name(&self, file: &Path) -> String {
        self.listings(file).into_iter().next().map_or_else(|| stem(file), |l| l.name)
    }

    // ---- scripts and tables -----------------------------------------------------------------

    pub fn open_script(&mut self, path: &Path) -> Result<(), String> {
        if self.files.get(&file_id(path)).is_some_and(|f| f.doc.is_empty()) {
            return Err(t!("that script no longer exists").into());
        }
        self.open_list(path)
    }

    /// Text of a script, with `\n` as its line breaks.
    pub fn script(&self, path: &Path) -> Option<String> {
        self.files.get(&file_id(path)).filter(|f| !f.doc.is_empty()).map(|f| f.doc.plain())
    }

    /// How the lines of a script end in its file: in the box they are all the same.
    pub fn ends_of_lines(&self, path: &Path) -> &'static str {
        match self.files.get(&file_id(path)).map(|f| f.doc.new_line()) {
            Some("\n") => "LF",
            _ => "CRLF",
        }
    }

    /// Changes a script. Only the stretch that differs is touched.
    pub fn set_script(&mut self, path: &Path, text: &str) -> Result<(), String> {
        let edits = self.doc(path)?.retype(text);
        self.apply(vec![(path.into(), edits)])
    }

    /// Text of any script, as it is now here or in the disk.
    /// A test as it is now: the one being changed, or that of the disk.
    pub fn test_now(&self, path: &Path) -> Option<KeywordTest> {
        match self.files.get(&file_id(path)) {
            Some(open) => open.test.clone(),
            None => KeywordTest::read(&Doc::open(path).ok()?).ok(),
        }
    }

    pub(crate) fn table_now(&self, path: &Path) -> Option<Table> {
        match self.files.get(&file_id(path)) {
            Some(open) => open.table.clone(),
            None => Table::read(&Doc::open(path).ok()?).ok(),
        }
    }

    pub fn script_text(&self, path: &Path) -> Option<String> {
        self.script(path).or_else(|| crate::steps::read_script(path).ok())
    }

    /// The other scripts of a project, read, by their names in lower case.
    pub fn units(&self, project: usize) -> HashMap<String, crate::syntax::Unit> {
        let scripts = self.project(project).map(|p| p.scripts.clone()).unwrap_or_default();
        scripts.iter().filter_map(|s| Some((s.name.to_lowercase(), crate::languages::unit(&s.path, &s.name, &self.script_text(&s.path)?).ok()?))).collect()
    }

    /// Who calls a routine: steps of the tests, and lines of the scripts of the suite.
    pub fn uses_of_routine(&self, unit: &str, routine: &str) -> Vec<Use> {
        let mut out = Vec::new();
        let written = format!("{unit}.{routine}").to_lowercase();
        for (file, test) in self.others(Path::new("")) {
            fn walk(steps: &[crate::keyword::Step], at: &[usize], fits: &dyn Fn(&crate::keyword::Step) -> bool, out: &mut Vec<Vec<usize>>) {
                for (i, s) in steps.iter().enumerate() {
                    let path = [at, &[i]].concat();
                    if fits(s) {
                        out.push(path.clone());
                    }
                    walk(&s.children, &path, fits, out);
                }
            }
            let fits = |s: &crate::keyword::Step| match &s.kind {
                Kind::Script { unit: u, routine: r } if u.eq_ignore_ascii_case(unit) && r.eq_ignore_ascii_case(routine) => true,
                _ => s.fields.iter().filter(|f| matches!(f.format, Format::Code | Format::Snippet)).any(|f| {
                    let code = f.value.to_lowercase();
                    code.match_indices(&written).any(|(i, m)| !code[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
                }),
            };
            let mut steps = Vec::new();
            walk(&test.steps, &[], &fits, &mut steps);
            if !steps.is_empty() {
                out.push(Use { name: self.test_name(&file), file, steps, lines: vec![] });
            }
        }
        let mut seen = Vec::new();
        for s in self.suite.iter().flat_map(|s| &s.projects).flat_map(|p| &p.scripts) {
            if seen.contains(&file_id(&s.path)) {
                continue;
            }
            seen.push(file_id(&s.path));
            let Some(text) = self.script_text(&s.path) else { continue };
            let own = s.name.eq_ignore_ascii_case(unit) || crate::languages::unit(&s.path, &s.name, &text).is_ok_and(|u| u.uses.iter().any(|u| u.eq_ignore_ascii_case(unit)));
            let lines = script::calls(Language::of(&s.path), &text, unit, routine, own);
            if !lines.is_empty() {
                out.push(Use { name: s.name.clone(), file: s.path.clone(), steps: vec![], lines });
            }
        }
        // What it answers has neither steps nor lines.
        for p in self.suite.iter().flat_map(|s| &s.projects) {
            let script = p.scripts.iter().find(|s| s.name.eq_ignore_ascii_case(unit));
            if let Some((list, events)) = script.and_then(|s| self.answered_by(p, &s.path, Some(routine))) {
                out.push(Use { name: format!("{} · {}", p.name, events.join(", ")), file: list, steps: vec![], lines: vec![] });
            }
        }
        out.sort_by_key(|u| (u.lines.is_empty(), u.name.to_lowercase()));
        out
    }

    pub fn open_table(&mut self, path: &Path) -> Result<(), String> {
        self.open_list(path)?;
        let open = self.files.get_mut(&file_id(path)).filter(|f| !f.doc.is_empty()).ok_or(t!("that table no longer exists"))?;
        open.table = Some(Table::read(&open.doc)?);
        Ok(())
    }

    pub fn table(&self, path: &Path) -> Option<&Table> {
        self.files.get(&file_id(path))?.table.as_ref()
    }

    /// Changes a table with one of the functions of `table`.
    pub fn edit_table(&mut self, path: &Path, change: impl FnOnce(&Doc, &Table) -> Result<Vec<Edit>, String>) -> Result<(), String> {
        let table = self.table(path).ok_or(t!("that table is not open"))?;
        let edits = change(self.doc(path)?, table)?;
        self.apply(vec![(path.into(), edits)])
    }

    /// Steps that compare with a table.
    pub fn uses_of_table(&self, name: &str) -> Vec<Use> {
        let mut out = Vec::new();
        for (file, test) in self.others(Path::new("")) {
            fn walk(steps: &[crate::keyword::Step], at: &[usize], name: &str, out: &mut Vec<Vec<usize>>) {
                for (i, s) in steps.iter().enumerate() {
                    let path = [at, &[i]].concat();
                    if matches!(&s.kind, Kind::CheckTable(t) if t.eq_ignore_ascii_case(name)) {
                        out.push(path.clone());
                    }
                    walk(&s.children, &path, name, out);
                }
            }
            let mut steps = Vec::new();
            walk(&test.steps, &[], name, &mut steps);
            if !steps.is_empty() {
                out.push(Use { name: self.test_name(&file), file, steps, lines: vec![] });
            }
        }
        out.sort_by_key(|u| u.name.to_lowercase());
        out
    }

    // ---- programs ---------------------------------------------------------------------------

    /// Programs of a `.tcTAs`.
    pub fn programs(&self, file: &Path) -> Option<&[suite::Entry]> {
        let id = file_id(file);
        self.suite.as_ref()?.projects.iter().flat_map(|p| &p.extras).find(|x| file_id(&x.path) == id).map(|x| &x.entries[..])
    }

    fn edit_programs(&mut self, file: &Path, change: impl FnOnce(&Doc) -> Result<Vec<Edit>, String>) -> Result<(), String> {
        self.open_list(file)?;
        let edits = change(self.doc(file)?)?;
        self.apply(vec![(file.into(), edits)])
    }

    /// A name like this one that no program of the list has.
    fn free_name(&self, file: &Path, name: &str) -> String {
        let taken = |n: &str| self.programs(file).unwrap_or_default().iter().any(|e| e.name.eq_ignore_ascii_case(n));
        let base = program_name(name);
        std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}_{n}"))).find(|n| !taken(n)).unwrap()
    }

    /// Adds a program to a project, that gets its list of programs when it has none. Returns the list.
    pub fn add_program_to(&mut self, p: usize, program: &Path) -> Result<PathBuf, String> {
        if !program.is_absolute() || program.file_name().is_none() {
            return Err(t!("choose the file of the program").into());
        }
        let project = self.project(p)?;
        if let Some(list) = project.extras.iter().find(|x| x.kind == suite::ExtraKind::Apps).map(|x| x.path.clone()) {
            self.add_program(&list, program)?;
            return Ok(list);
        }
        let own = project.path.clone();
        let list = self.place_of_extra(p, suite::ExtraKind::Apps)?;
        let key = new_id();
        let mut doc = Doc::create(&list);
        doc.apply(vec![Edit { range: 0..0, text: crate::create::programs(&key) }])?;
        let (exe, folder) = placed_program(&list, own.parent(), program, None);
        doc.apply(apps::add(&doc, &self.free_name(&list, &stem(program)), &exe, &folder, &new_id())?)?;
        self.open_list(&own)?;
        let edits = lists::add_apps(self.doc(&own)?, &key, &list)?;
        self.apply_new(&[(list.clone(), doc.text().to_string())], vec![(own, edits)])?;
        Ok(list)
    }

    /// The same, with one that is already in the disk.
    pub fn add_map(&mut self, p: usize, file: &Path) -> Result<(), String> {
        let project = self.project(p)?;
        if !project.maps.is_empty() {
            return Err(tf!("the project {} already has a name mapping", project.name));
        }
        if self.files.get(&file_id(file)).is_some_and(|f| f.doc.is_empty()) {
            return Err(t!("it is no longer there").into());
        }
        let own = project.path.clone();
        self.open_list(&own)?;
        let edits = lists::add_map(self.doc(&own)?, &new_id(), &stem(file), file)?;
        self.apply(vec![(own, edits)])
    }

    /// Takes a whole part out of a project: its map of names, its programs, its scripts, its `Stores` or one of the lists of these. With `file`, its file goes to the
    /// Recycle Bin when the suite is saved, and also what it names, as long as it is in its folder.
    pub fn remove_whole(&mut self, p: usize, part: &Path, file: bool) -> Result<(), String> {
        let own = self.project_file(p)?;
        // In the project, or in its `Stores`.
        let stores = self.list_now(&own).into_iter().map(|l| l.path).filter(|f| suite::has_extension(f, "tcStores"));
        let holder = std::iter::once(own.clone()).chain(stores).find_map(|h| Some((self.list_now(&h).into_iter().find(|l| file_id(&l.path) == file_id(part))?.key, h)));
        let (key, holder) = holder.ok_or(t!("it is no longer there"))?;
        self.open_list(&holder)?;
        let mut changes = vec![(holder.clone(), lists::remove_file(self.doc(&holder)?, &key)?)];
        if file {
            let inside = self.files_inside(part);
            self.open_list(part)?;
            changes.push((part.into(), self.doc(part)?.removal()));
            self.binned.insert(file_id(part));
            self.emptied.push((part.into(), inside, own));
        }
        self.apply(changes)
    }

    /// The files that a part of a project names and that are in its folder, also those of the lists that it has inside. Not the programs of `TestedApps`.
    pub fn files_inside(&self, part: &Path) -> Vec<PathBuf> {
        let mut out = self.named_files(part);
        let home = part.parent().map(file_id).unwrap_or_default();
        out.retain(|f| file_id(f).starts_with(&home) && f.is_file());
        out
    }

    fn named_files(&self, part: &Path) -> Vec<PathBuf> {
        let is = |e: &str| suite::has_extension(part, e);
        if is("tcStores") {
            return self.list_now(part).into_iter().flat_map(|l| { let mut all = self.named_files(&l.path); all.push(l.path); all }).collect();
        }
        if is("tcKDT") || is("tcScript") || is("tcTbls") {
            return self.list_now(part).into_iter().map(|l| l.path).collect();
        }
        let kind = [("tcTestCases", suite::ExtraKind::Scenarios), ("tcRegions", suite::ExtraKind::Regions), ("tcFiles", suite::ExtraKind::Files), ("tcXmls", suite::ExtraKind::Xml), ("tcDB", suite::ExtraKind::Db), ("tcObjects", suite::ExtraKind::Objects), ("tcIR", suite::ExtraKind::Images)].into_iter().find(|k| is(k.0));
        let Some((_, kind)) = kind else { return vec![] };
        let entries = match self.files.get(&file_id(part)) {
            Some(open) if open.doc.is_empty() => vec![],
            Some(open) => suite::extra_entries(kind, &open.doc),
            None => Doc::open(part).map(|d| suite::extra_entries(kind, &d)).unwrap_or_default(),
        };
        entries.into_iter().filter_map(|e| e.file).flat_map(|f| match kind {
            suite::ExtraKind::Xml => vec![crate::xmls::document(&f), f],
            suite::ExtraKind::Db => vec![crate::dbtable::data(&f), f],
            // The pictures of the set, too.
            suite::ExtraKind::Images => Doc::open(&f).map(|d| openguitest_formats::images::items(&d)).unwrap_or_default().into_iter().flat_map(|i| i.looks).map(|l| l.file).chain([f]).collect(),
            _ => vec![f],
        }).collect()
    }

    /// Entries of the plan, tests and scripts that use something of a part of a project, that will fail without it.
    pub fn users_of_whole(&self, p: usize, part: &Path) -> Vec<String> {
        let Ok(project) = self.project(p) else { return vec![] };
        let mut out: Vec<String> = Vec::new();
        let is = |e: &str| suite::has_extension(part, e);
        if is("tcNM") {
            return self.users_of_map(p);
        } else if is("tcStores") {
            out.extend(self.list_now(part).iter().flat_map(|l| self.users_of_whole(p, &l.path)));
        } else if is("tcKDT") || is("tcScript") {
            project.each_item(&mut |_, item, _| {
                let used = match project.target(item) { Some(suite::Target::Keyword(_)) => is("tcKDT"), Some(suite::Target::Routine(..)) => is("tcScript"), _ => false };
                out.extend(used.then(|| item.name.clone()));
            });
            let calls = |s: &crate::keyword::Step| if is("tcKDT") { matches!(s.kind, Kind::Keyword(_)) } else { matches!(s.kind, Kind::Script { .. }) };
            // The tests that go away with their list do not count.
            for k in project.keywords.iter().filter(|_| is("tcScript")) {
                let mut found = false;
                if let Some(t) = self.test_now(&k.path) {
                    t.visit(&mut |s| found |= calls(s));
                }
                out.extend(found.then(|| k.name.clone()));
            }
        } else {
            let extra = project.extras.iter().find(|x| file_id(&x.path) == file_id(part));
            let group = match extra.map(|x| x.kind) {
                Some(suite::ExtraKind::Apps) => "testedapps",
                Some(suite::ExtraKind::Regions) => "regions",
                Some(suite::ExtraKind::Files) => "files",
                Some(suite::ExtraKind::Xml) => "xml",
                Some(suite::ExtraKind::Db) => "dbtables",
                Some(suite::ExtraKind::Objects) => "objects",
                Some(suite::ExtraKind::Images) => "imagerepository",
                Some(suite::ExtraKind::Events) => return vec![],
                Some(suite::ExtraKind::Scenarios) => {
                    project.each_item(&mut |_, item, _| out.extend(matches!(project.target(item), Some(suite::Target::Scenarios(..))).then(|| item.name.clone())));
                    return out;
                }
                None => "tables",
            };
            let names: Vec<&str> = extra.map_or_else(|| project.tables.iter().map(|t| t.name.as_str()).collect(), |x| x.entries.iter().map(|e| e.name.as_str()).collect());
            out = self.uses_in(p, group, &names).into_iter().flatten().map(|u| u.name).collect();
        }
        out.sort_by_key(|n| n.to_lowercase());
        out.dedup();
        out
    }

    /// Where the map of names of a project can be: next to it, next to its suite, or with those of others.
    pub fn folders_of_maps(&self, p: usize, near: &[near::Item]) -> Vec<PathBuf> {
        let Ok(project) = self.project(p) else { return vec![] };
        let near = near.iter().map(|m| m.1.clone());
        let suite = self.suite.iter().map(|s| s.path.clone());
        let mut seen = std::collections::HashSet::new();
        std::iter::once(project.path.clone()).chain(suite).chain(near).filter_map(|f| f.parent().map(Path::to_path_buf)).filter(|f| seen.insert(file_id(f))).collect()
    }

    /// Tests, scripts and tables of a project that name something of its map.
    pub fn users_of_map(&self, p: usize) -> Vec<String> {
        let Ok(project) = self.project(p) else { return vec![] };
        let all = project.keywords.iter().chain(&project.scripts).chain(&project.tables);
        all.filter(|l| self.text_now(&l.path).is_some_and(|t| {
            let t = t.to_lowercase();
            t.contains("aliases.") || t.contains("namemapping.")
        })).map(|l| l.name.clone()).collect()
    }

    /// Gives a map of names to a project that has none.
    pub fn create_map(&mut self, p: usize, name: &str, folder: &Path) -> Result<PathBuf, String> {
        let name = crate::create::valid_file_name(name)?.to_string();
        let project = self.project(p)?;
        if !project.maps.is_empty() {
            return Err(tf!("the project {} already has a name mapping", project.name));
        }
        let own = project.path.clone();
        let map = folder.join(format!("{name}.tcNM"));
        self.free_file(&map)?;
        self.open_list(&own)?;
        let edits = lists::add_map(self.doc(&own)?, &new_id(), &name, &map)?;
        self.apply_new(&[(map.clone(), crate::create::map(&mut new_id))], vec![(own, edits)])?;
        Ok(map)
    }

    /// Adds a program, that takes its name from its file.
    pub fn add_program(&mut self, file: &Path, program: &Path) -> Result<(), String> {
        let name = self.free_name(file, &stem(program));
        let (exe, folder) = self.written_program(file, program);
        self.edit_programs(file, |d| apps::add(d, &name, &exe, &folder, &new_id()))
    }

    /// How the path of a program is written in a list: from the variable of the others, from the project or from one of Windows.
    fn written_program(&self, file: &Path, program: &Path) -> (String, String) {
        let used = self.programs(file).and_then(|l| apps::used_variable(l.iter().map(|e| e.fields[apps::FOLDER].value.as_str())));
        let used = used.as_ref().map(|(v, f)| (v.as_str(), f.as_path()));
        let home = self.suite.iter().flat_map(|s| &s.projects).find(|p| p.extras.iter().any(|x| suite::file_id(&x.path) == suite::file_id(file))).and_then(|p| p.path.parent()).map(Path::to_path_buf);
        placed_program(file, home.as_deref(), program, used)
    }

    /// The path of a program with a variable, when it is a fixed one that can be written so: it is worth also in other computers.
    pub fn shorter_program(&self, file: &Path, index: usize) -> Option<String> {
        let app = self.programs(file)?.get(index)?;
        let folder = app.fields[apps::FOLDER].value.as_str();
        let (exe, short) = self.written_program(file, &Path::new(folder).join(&app.fields[apps::PROGRAM].value));
        (apps::fixed(folder) && short.starts_with('%')).then(|| format!("{short}{exe}"))
    }

    pub fn copy_program(&mut self, file: &Path, index: usize) -> Result<(), String> {
        let name = self.programs(file).and_then(|l| l.get(index)).ok_or(t!("that program is no longer there"))?.name.clone();
        let name = self.free_name(file, &name);
        self.edit_programs(file, |d| apps::duplicate(d, index, &name, &new_id()))
    }

    pub fn remove_program(&mut self, file: &Path, index: usize) -> Result<(), String> {
        self.edit_programs(file, |d| apps::remove(d, index))
    }

    // ---- pictures ---------------------------------------------------------------------------

    /// Puts a picture in a project, that gets its list when it has none, and copies its file next to the others. The copy is there
    /// at once, and the list when it is saved. Returns the list and the name of the picture.
    pub fn add_region(&mut self, p: usize, picture: &Path) -> Result<(PathBuf, String), String> {
        picture_bytes(picture)?;
        self.add_stored(p, Stored::Picture, picture)
    }

    /// The same with a file of any kind, to compare others with it.
    pub fn add_file(&mut self, p: usize, file: &Path) -> Result<(PathBuf, String), String> {
        self.add_stored(p, Stored::File, file)
    }

    /// An XML document to compare others with, that is copied. It has to be right: with another one nothing could be compared.
    pub fn add_xml(&mut self, p: usize, file: &Path) -> Result<(PathBuf, String), String> {
        right_xml(file)?;
        self.add_stored(p, Stored::Xml, file)
    }

    /// The text of a PDF, to compare that of others with: as TestComplete, only it is kept, and not the PDF.
    pub fn add_pdf(&mut self, p: usize, pdf: &Path) -> Result<(PathBuf, String), String> {
        let content = openguitest_formats::pdf::Pdf::open(pdf)?.content();
        if content.entries.is_empty() {
            return Err(tf!("{} has no text that can be read: it may be a picture", pdf.display()));
        }
        // It is copied from there, as any other one.
        let folder = std::env::temp_dir().join(format!("openguitest-pdf-{}", std::process::id()));
        let half = folder.join(format!("{}.json", stem(pdf)));
        std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&half, content.stored())).map_err(|e| format!("{}: {e}", half.display()))?;
        let done = self.add_stored(p, Stored::File, &half);
        let _ = std::fs::remove_dir_all(&folder);
        done
    }

    /// The text of a PDF that a file of the project keeps, as it is now, saved or not.
    pub fn pdf_text(&self, file: &Path) -> Option<openguitest_formats::pdf::Content> {
        suite::has_extension(file, "json").then(|| openguitest_formats::pdf::Content::read(&self.text_now(file)?)).flatten()
    }

    /// Whether one of its texts is not compared.
    pub fn ignore_text(&mut self, file: &Path, index: usize, on: bool) -> Result<(), String> {
        let mut content = self.pdf_text(file).ok_or(t!("it is no longer there"))?;
        content.entries.get_mut(index).ok_or(t!("it is no longer there"))?.ignored = on;
        self.open_list(file)?;
        let edits = self.doc(file)?.retype(&content.stored());
        self.apply(vec![(file.into(), edits)])
    }

    /// How an XML document is compared, as it is now, saved or not.
    pub fn xml_options(&self, checkpoint: &Path) -> Vec<Field> {
        match self.files.get(&file_id(checkpoint)) {
            Some(open) => openguitest_formats::xmls::fields(&open.doc),
            None => Doc::open(checkpoint).map(|d| openguitest_formats::xmls::fields(&d)).unwrap_or_default(),
        }
    }

    pub fn set_xml_option(&mut self, checkpoint: &Path, option: usize, on: bool) -> Result<(), String> {
        self.open_list(checkpoint)?;
        let edits = self.xml_options(checkpoint).get(option).ok_or(t!("that value is no longer there"))?.set(if on { "True" } else { "False" })?;
        self.apply(vec![(checkpoint.into(), edits)])
    }

    /// Those of the controls of the image repository, `Set.Control`.
    pub fn uses_of_images(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>> {
        self.uses_in(p, "imagerepository", names)
    }

    pub fn uses_of_xmls(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>> {
        self.uses_in(p, "xml", names)
    }

    /// Where a list of a project goes when nobody says another place: next to it or in its `Stores`, and where there is no other one.
    pub fn place_of_extra(&self, p: usize, kind: suite::ExtraKind) -> Result<PathBuf, String> {
        let own = &self.project(p)?.path;
        let stores = self.place_of_stores(own);
        Ok(self.free_list(&match kind {
            suite::ExtraKind::Apps => own.with_file_name("TestedApps").join("TestedApps.tcTAs"),
            suite::ExtraKind::Events => own.with_file_name("Events").join("Events.tcAX"),
            suite::ExtraKind::Scenarios => own.with_file_name("Scenarios").join("Scenarios.tcTestCases"),
            suite::ExtraKind::Images => own.with_file_name("ImageRepository").join("ImageRepository.tcIR"),
            suite::ExtraKind::Regions => stores.join("Regions.tcRegions"),
            suite::ExtraKind::Files => stores.join("Files.tcFiles"),
            suite::ExtraKind::Xml => stores.join("XML").join("XML.tcXmls"),
            suite::ExtraKind::Db => stores.join("DBTables").join("DBTables.tcDB"),
            suite::ExtraKind::Objects => stores.join("Objects.tcObjects"),
        }))
    }

    /// Gives a project one of its lists, with nothing yet: its programs, its events, its scenarios or one of `Stores`. In a folder or, without it, in its place.
    /// Returns it, also when it was there.
    pub fn create_extra(&mut self, p: usize, kind: suite::ExtraKind, folder: Option<&Path>) -> Result<PathBuf, String> {
        let project = self.project(p)?;
        if let Some(x) = project.extras.iter().find(|x| x.kind == kind) {
            return Ok(x.path.clone());
        }
        let own = project.path.clone();
        let mut list = self.place_of_extra(p, kind)?;
        if let Some(folder) = folder {
            let wrong = |c: std::path::Component| matches!(c, std::path::Component::Normal(n) if n.to_string_lossy().contains(['<', '>', ':', '"', '|', '?', '*']));
            if !folder.is_absolute() || folder.components().any(wrong) || folder.ancestors().any(Path::is_file) {
                return Err(t!("write the whole path of the folder").into());
            }
            list = folder.join(list.file_name().unwrap_or_default());
        }
        self.free_file(&list)?;
        let stored = match kind {
            suite::ExtraKind::Regions => Some(Stored::Picture),
            suite::ExtraKind::Files => Some(Stored::File),
            suite::ExtraKind::Xml => Some(Stored::Xml),
            suite::ExtraKind::Db => Some(Stored::Db),
            suite::ExtraKind::Objects => Some(Stored::Object),
            _ => None,
        };
        let (new, changes) = if let Some(what) = stored {
            let (text, add) = kept_list(what);
            self.list_in_stores(&own, &list, text, &|_| Ok(vec![]), add)?
        } else {
            self.open_list(&own)?;
            let (key, doc) = (new_id(), self.doc(&own)?);
            let (text, edits) = match kind {
                suite::ExtraKind::Apps => (crate::create::programs(&key), lists::add_apps(doc, &key, &list)?),
                suite::ExtraKind::Events => (openguitest_formats::events::new_list(&key), lists::add_events(doc, &key, &list)?),
                suite::ExtraKind::Images => (openguitest_formats::images::new_repository(&key), lists::add_images(doc, &key, &list)?),
                _ => (openguitest_formats::gherkin::EMPTY_LIST.into(), lists::add_scenarios(doc, &key, &list)?),
            };
            (vec![(list.clone(), text)], vec![(own, edits)])
        };
        if let Some((f, _)) = changes.iter().find(|c| self.read_only(&c.0)) {
            return Err(tf!("{} is read-only", f.display()));
        }
        self.apply_new(&new, changes)?;
        Ok(list)
    }

    fn add_stored(&mut self, p: usize, what: Stored, source: &Path) -> Result<(PathBuf, String), String> {
        if !source.is_file() {
            return Err(tf!("{} is not a file", source.display()));
        }
        let project = self.project(p)?;
        let own = project.path.clone();
        let there = project.extras.iter().find(|x| x.kind == match what { Stored::File => suite::ExtraKind::Files, Stored::Xml => suite::ExtraKind::Xml, Stored::Db => suite::ExtraKind::Db, Stored::Object => suite::ExtraKind::Objects, Stored::Picture => suite::ExtraKind::Regions }).map(|x| x.path.clone());
        let xml = what == Stored::Xml;
        // Those of XML have a folder for the list, and another one for each of them.
        let stores = if xml { self.place_of_stores(&own).join(what.list()) } else { self.place_of_stores(&own) };
        let list = there.clone().unwrap_or_else(|| self.free_list(&stores.join(format!("{}.{}", what.list(), what.extension()))));
        let folder = if xml { list.with_file_name("") } else { list.with_extension("") };
        let (name, file) = {
            let all = self.programs(&list).unwrap_or_default();
            let base: String = stem(source).chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
            let base = if base.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') { base } else { format!("{}_{base}", what.list().trim_end_matches('s')) };
            // An object with that name could not be used from the scripts.
            let base = if what == Stored::Object && openguitest_formats::objects::check_name(&base).is_err() { format!("Object_{base}") } else { base };
            let extension = source.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy()));
            // One that is already in the folder, and of no picture of the list, is taken as it is.
            let free = |n: &String| {
                let f = if xml { folder.join(n).join(format!("{n}.xml")) } else { folder.join(format!("{n}{extension}")) };
                let taken = all.iter().any(|e| e.name.eq_ignore_ascii_case(n) || e.file.as_ref().is_some_and(|x| file_id(x) == file_id(&f)));
                !taken && (file_id(&f) == file_id(source) || !f.exists())
            };
            let name = std::iter::once(base.clone()).chain((1..).map(|n| format!("{base}{n}"))).find(free).unwrap();
            let file = if xml { folder.join(&name).join(format!("{name}.xml")) } else { folder.join(format!("{name}{extension}")) };
            (name, file)
        };
        let checkpoint = file.with_extension("tcXmlCheckpoint");
        let way = lists::relative(&list, if xml { &checkpoint } else { &file });
        let (mut new, changes) = if there.is_some() {
            self.open_list(&list)?;
            (vec![], vec![(list.clone(), regions::add(self.doc(&list)?, &name, &way, &new_id())?)])
        } else {
            let (text, add) = kept_list(what);
            self.list_in_stores(&own, &list, text, &|d| regions::add(d, &name, &way, &new_id()), add)?
        };
        if let Some((f, _)) = changes.iter().find(|c| self.read_only(&c.0)) {
            return Err(tf!("{} is read-only", f.display()));
        }
        if file_id(&file) != file_id(source) {
            std::fs::create_dir_all(file.parent().unwrap_or(&folder)).and_then(|_| std::fs::copy(source, &file)).map_err(|e| tf!("it could not be copied: {e}"; e = e))?;
        }
        if xml {
            // Before the list that names it.
            new.insert(0, (checkpoint, openguitest_formats::xmls::new_checkpoint(source)));
        }
        self.apply_new(&new, changes)?;
        Ok((list, name))
    }

    /// Another picture in the file of one of the list, that may have been missing. At once: it cannot be undone.
    pub fn replace_region(&mut self, list: &Path, index: usize, picture: &Path) -> Result<(), String> {
        let file = self.programs(list).and_then(|l| l.get(index)?.file.clone()).ok_or(t!("that picture has no file"))?;
        let bytes = picture_bytes(picture)?;
        if self.read_only(&file) {
            return Err(tf!("{} is read-only", file.display()));
        }
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new(""))).and_then(|_| std::fs::write(&file, bytes)).map_err(|e| tf!("the picture could not be written: {e}"; e = e))?;
        // What was known of it is no longer so.
        self.version += 1;
        Ok(())
    }

    /// Another file in the place of one that is kept, or of the document of an XML one: those that use it, and how it is compared, stay. At once, and the old one goes
    /// to the Recycle Bin.
    pub fn replace_stored(&mut self, list: &Path, index: usize, source: &Path) -> Result<(), String> {
        let kept = self.programs(list).and_then(|l| l.get(index)?.file.clone()).ok_or(t!("it is no longer there"))?;
        let xml = Stored::of_list(list) == Stored::Xml;
        let file = if xml { openguitest_formats::xmls::document(&kept) } else { kept };
        let ending = |f: &Path| f.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase());
        if ending(&file) != ending(source) {
            return Err(tf!("it has to be another .{}: to compare with another kind of file, add it to the list", ending(&file)));
        }
        if file_id(&file) == file_id(source) {
            return Err(t!("it is the same file").into());
        }
        if xml {
            right_xml(source)?;
        }
        if self.read_only(&file) {
            return Err(tf!("{} is read-only", file.display()));
        }
        if self.files.get(&file_id(&file)).is_some_and(|f| f.doc.modified()) {
            return Err(tf!("{} has changes: save them first", file.display()));
        }
        // Read before touching the old one.
        let data = std::fs::read(source).map_err(|e| format!("{}: {e}", source.display()))?;
        if file.is_file() {
            recycle(std::slice::from_ref(&file)).map_err(|e| tf!("{} could not be sent to the Recycle Bin: {e}", file.display(); e = e))?;
        }
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new(""))).and_then(|()| std::fs::write(&file, data)).map_err(|e| tf!("it could not be copied: {e}"; e = e))?;
        self.files.remove(&file_id(&file));
        self.known.borrow_mut().clear();
        self.version += 1;
        Ok(())
    }

    /// Takes it out of the list. Its file stays, so that it can be undone.
    pub fn remove_region(&mut self, list: &Path, index: usize) -> Result<(), String> {
        self.edit_programs(list, |d| regions::remove(d, index))
    }

    /// Another name, also in the steps that compare with it. Its file is called as before.
    fn rename_region(&mut self, list: &Path, index: usize, new: &str) -> Result<(), String> {
        let what = Stored::of_list(list);
        let new = lists::valid_name(match what { Stored::File => t!("file"), Stored::Xml => t!("document"), Stored::Db => t!("table"), Stored::Object => t!("object"), Stored::Picture => t!("picture") }, new)?.to_string();
        if what == Stored::Object {
            openguitest_formats::objects::check_name(&new)?;
        }
        let all = self.programs(list).ok_or(t!("that list is no longer there"))?;
        let entry = all.get(index).ok_or(t!("it is no longer there"))?;
        let (old, field) = (entry.name.clone(), entry.fields.first().ok_or(t!("it cannot be changed"))?.clone());
        if all.iter().enumerate().any(|(i, e)| i != index && e.name.eq_ignore_ascii_case(&new)) {
            return Err(if what == Stored::Db { tf!("there is already a table called {name}"; name = new) } else if what == Stored::File { tf!("there is already a file called {new}"; new = new) } else if what == Stored::Xml { tf!("there is already a document called {new}"; new = new) } else if what == Stored::Object { tf!("there is already an object called {name}"; name = new) } else { tf!("there is already a picture called {new}"; new = new) });
        }
        if !self.files.contains_key(&file_id(list)) {
            self.open_list(list)?;
            return self.rename_region(list, index, &new);
        }
        let id = file_id(list);
        let p = self.suite.as_ref().and_then(|s| s.projects.iter().position(|p| p.extras.iter().any(|x| file_id(&x.path) == id))).ok_or(t!("that project is no longer there"))?;
        let kept = entry.file.clone();
        let mut changes = vec![(list.to_path_buf(), field.set(&new)?)];
        if let Some(file) = kept.filter(|_| what == Stored::Db) {
            // Its data say its name too.
            if let Ok(t) = self.database(&file) {
                changes.push(self.database_edits(&file, &crate::dbtable::DbTable { name: new.clone(), ..t })?);
            }
        }
        for u in self.uses_in(p, &what.list().to_lowercase(), &[&old]).remove(0) {
            if !u.lines.is_empty() {
                return Err(tf!("the script {} names {old}: change it there first", u.name; old = old));
            }
            let users = self.suite.as_ref().map(|s| s.users(&u.file)).unwrap_or_default();
            if users.len() > 1 {
                return Err(tf!("{} uses it and belongs to several projects ({}): in the others it would still be called {old}", u.name, users.join(", "); old = old));
            }
            self.open_test(&u.file)?;
            let edits = regions::rename_in_test(what, self.doc(&u.file)?, &old, &new)?;
            let steps = edits.len();
            if steps < u.steps.len() {
                return Err(tf!("{} names {old} in a parameter or in code: change it there first", u.name; old = old));
            }
            changes.push((u.file, edits));
        }
        self.apply(changes)
    }

    pub fn uses_of_files(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>> {
        self.uses_in(p, "files", names)
    }

    pub fn uses_of_regions(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>> {
        self.uses_in(p, "regions", names)
    }

    /// Steps and scripts of a project that name one of its programs.
    pub fn uses_of_programs(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>> {
        self.uses_in(p, "testedapps", names)
    }

    fn uses_in(&self, p: usize, group: &str, names: &[&str]) -> Vec<Vec<Use>> {
        let Some(project) = self.suite.as_ref().and_then(|s| s.projects.get(p)) else { return names.iter().map(|_| vec![]).collect() };
        let tests: Vec<(PathBuf, KeywordTest)> = project.keywords.iter().filter_map(|k| Some((file_id(&k.path), self.test_now(&k.path)?))).collect();
        let scripts: Vec<(&Listed, String)> = project.scripts.iter().map(|s| (s, self.script_text(&s.path).unwrap_or_default())).collect();
        names.iter().map(|n| self.named_in(group, n, &tests, &scripts)).collect()
    }

    /// `group` is how scripts call the list, in lower case.
    fn named_in(&self, group: &str, name: &str, tests: &[(PathBuf, KeywordTest)], scripts: &[(&Listed, String)]) -> Vec<Use> {
        let written = format!("{group}.{}", name.to_lowercase());
        // Also between quotes: `TestedApps.Items['X']`, or given to a routine that opens it.
        let quoted = [format!("'{}'", name.to_lowercase()), format!("\"{}\"", name.to_lowercase())];
        let has = |text: &str| {
            let text = text.to_lowercase();
            quoted.iter().any(|q| text.contains(q)) || text.match_indices(&written).any(|(i, m)| !text[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        };
        // By its name in a step, in code, or given to a routine that opens it.
        let fits = |s: &crate::keyword::Step| match &s.kind {
            Kind::RunApp(n) => group == "testedapps" && n.eq_ignore_ascii_case(name),
            Kind::CheckTable(n) if group == "tables" => n.eq_ignore_ascii_case(name),
            Kind::CheckPicture(n) if group == "regions" => n.eq_ignore_ascii_case(name),
            Kind::CheckFile(n) | Kind::CheckExcel(n) | Kind::CheckPdf(n) if group == "files" => n.eq_ignore_ascii_case(name),
            Kind::CheckXml(n) if group == "xml" => n.eq_ignore_ascii_case(name),
            Kind::CheckDb(n) if group == "dbtables" => n.eq_ignore_ascii_case(name),
            // A whole set, or one of its controls.
            Kind::Image { set, item, .. } if group == "imagerepository" => set.eq_ignore_ascii_case(name) || format!("{set}.{item}").eq_ignore_ascii_case(name),
            Kind::Script { .. } => s.fields.iter().any(|f| f.format == Format::Text && f.value.eq_ignore_ascii_case(name) || has(&f.value)),
            _ => s.fields.iter().any(|f| matches!(f.format, Format::Code | Format::Snippet) && has(&f.value)),
        };
        fn walk(steps: &[crate::keyword::Step], at: &[usize], fits: &dyn Fn(&crate::keyword::Step) -> bool, out: &mut Vec<Vec<usize>>) {
            for (i, s) in steps.iter().enumerate() {
                let path = [at, &[i]].concat();
                if fits(s) {
                    out.push(path.clone());
                }
                walk(&s.children, &path, fits, out);
            }
        }
        let mut out = Vec::new();
        for (file, test) in tests {
            let mut steps = Vec::new();
            walk(&test.steps, &[], &fits, &mut steps);
            if !steps.is_empty() {
                out.push(Use { name: self.test_name(file), file: file.clone(), steps, lines: vec![] });
            }
        }
        for (s, text) in scripts {
            let lines: Vec<usize> = text.lines().enumerate().filter(|(_, l)| has(l)).map(|(i, _)| i + 1).collect();
            if !lines.is_empty() {
                out.push(Use { name: s.name.clone(), file: s.path.clone(), steps: vec![], lines });
            }
        }
        out.sort_by_key(|u| u.name.to_lowercase());
        out
    }

    /// Other settings, without losing anything.
    /// What is remembered of the disk may have changed.
    pub fn look_again(&self) {
        self.known.borrow_mut().clear();
    }

    pub fn use_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.known.borrow_mut().clear();
    }

    // ---- lists of tests and of projects -----------------------------------------------------

    fn project(&self, p: usize) -> Result<&Project, String> {
        self.suite.as_ref().and_then(|s| s.projects.get(p)).ok_or_else(|| t!("that project is no longer there").into())
    }

    /// File of a project, open to be changed.
    fn project_file(&mut self, p: usize) -> Result<PathBuf, String> {
        let file = self.project(p)?.path.clone();
        self.open_list(&file)?;
        Ok(file)
    }

    pub fn move_items(&mut self, p: usize, items: &Steps, parent: &[usize], index: usize) -> Result<Steps, String> {
        let file = self.project_file(p)?;
        let (edits, now) = lists::move_items(self.doc(&file)?, items, parent, index)?;
        self.apply(vec![(file, edits)])?;
        Ok(now)
    }

    /// Takes entries out of the list. The tests stay in the project.
    pub fn remove_items(&mut self, p: usize, items: &Steps) -> Result<(), String> {
        let file = self.project_file(p)?;
        let edits = lists::remove_items(self.doc(&file)?, items)?;
        self.apply(vec![(file, edits)])
    }

    /// Repeats entries right after them: they run the same tests.
    pub fn repeat_items(&mut self, p: usize, items: &Steps) -> Result<Steps, String> {
        let file = self.project_file(p)?;
        let text = lists::with_new_ids(&lists::copy_items(self.doc(&file)?, items)?, new_id);
        let edits = lists::insert_items(self.doc(&file)?, &items.parent, items.range.end, &text)?;
        self.apply(vec![(file, edits)])?;
        Ok(Steps { parent: items.parent.clone(), range: items.range.end..items.range.end + items.range.len() })
    }

    pub fn add_group(&mut self, p: usize, parent: &[usize], index: usize, name: &str) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err(t!("the name of the group is missing").into());
        }
        let file = self.project_file(p)?;
        let edits = lists::insert_items(self.doc(&file)?, parent, index, &lists::new_group(name.trim(), &new_id()))?;
        self.apply(vec![(file, edits)])
    }

    /// An entry that runs all the tests with some tags, or other ones for one that there is already.
    pub fn put_tagged(&mut self, p: usize, at: (&[usize], usize), old: Option<&[usize]>, text: &str) -> Result<(), String> {
        let file = self.project_file(p)?;
        let edits = match old {
            Some(path) => lists::with_tags(self.doc(&file)?, path, text)?,
            None => lists::insert_items(self.doc(&file)?, at.0, at.1, &lists::new_tagged(&new_id(), text)?)?,
        };
        self.apply(vec![(file, edits)])
    }

    /// The tests, the routines and the scenarios of a project that some tags choose, by their names. To ask for many, `tagged::Tagged`: this one reads all of them each time.
    pub fn with_tags(&self, project: &suite::Project, text: &str) -> Result<Vec<String>, String> {
        crate::tagged::Tagged::new(self, project).with(text).map(|all| all.to_vec())
    }

    /// Edits that add an entry for a test to the list of a project.
    fn item_edits(&self, file: &Path, name: &str, key: &str, test: &KeywordTest, at: (&[usize], usize)) -> Result<Vec<Edit>, String> {
        lists::insert_items(self.doc(file)?, at.0, at.1, &lists::new_item(name, &new_id(), key, &test.parameters))
    }

    /// List of keyword tests of a project, open to be changed.
    fn list_file(&mut self, p: usize) -> Result<PathBuf, String> {
        let project = self.project(p)?;
        let file = match project.list(ListKind::Keywords) {
            Some(l) => l.clone(),
            None => self.new_list(p, ListKind::Keywords)?,
        };
        self.open_list(&file)?;
        Ok(file)
    }

    /// Folders where the tests of a project are, the most used first.
    pub fn test_folders(&self, p: usize) -> Vec<PathBuf> {
        let Ok(project) = self.project(p) else { return vec![] };
        let mut count: Vec<(PathBuf, usize)> = Vec::new();
        let own = project.list(ListKind::Keywords).cloned().or_else(|| self.place_of_list(project, ListKind::Keywords)).into_iter().filter_map(|l| l.parent().map(Path::to_path_buf)).map(|f| (f, 0));
        for (f, n) in project.keywords.iter().filter_map(|k| k.path.parent()).map(|f| (f.to_path_buf(), 1)).chain(own) {
            match count.iter_mut().find(|(g, _)| file_id(g) == file_id(&f)) {
                Some((_, m)) => *m += n,
                None => count.push((f, n)),
            }
        }
        count.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        count.into_iter().map(|c| c.0).collect()
    }

    /// Creates a keyword test, empty or as a copy of another one, in a project. `at` is where it goes in the list
    /// of tests; without it, only other tests can use it. Returns its file.
    pub fn create_test(&mut self, p: usize, name: &str, folder: &Path, copy_of: Option<&Path>, at: Option<(&[usize], usize)>) -> Result<PathBuf, String> {
        self.as_one(|s| s.create_test_in(p, name, folder, copy_of, at))
    }

    fn create_test_in(&mut self, p: usize, name: &str, folder: &Path, copy_of: Option<&Path>, at: Option<(&[usize], usize)>) -> Result<PathBuf, String> {
        let name = lists::valid_test_name(name)?.to_string();
        let path = folder.join(format!("{name}.tcKDTest"));
        if self.project(p)?.keyword(&name).is_some() {
            return Err(tf!("the project already has a test called {name}"; name = name));
        }
        let gone = self.files.get(&file_id(&path)).is_none_or(|f| f.doc.is_empty());
        if path.exists() || !gone {
            return Err(tf!("{} already exists", path.display()));
        }
        if !folder.is_dir() && self.project(p)?.list(ListKind::Keywords).is_some() {
            return Err(tf!("the folder {} does not exist", folder.display()));
        }
        let text = match copy_of {
            Some(original) => {
                self.open_test(original)?;
                lists::copy_test(self.doc(original)?, &stem(original), &name, new_id)?
            }
            None => lists::new_test(new_id),
        };
        let list = self.list_file(p)?;
        let project = self.project_file(p)?;
        // What it declares is needed for the list, before it is a file of the session.
        let mut new = Doc::create(&path);
        new.apply(vec![Edit { range: 0..0, text: text.clone() }])?;
        let test = KeywordTest::read(&new)?;
        let key = new_id();
        let mut changes = vec![(path.clone(), vec![Edit { range: 0..0, text }]), (list.clone(), lists::add_file(self.doc(&list)?, &name, &key, &path)?)];
        if let Some(at) = at {
            changes.push((project.clone(), self.item_edits(&project, &name, &key, &test, at)?));
        }
        let id = file_id(&path);
        self.files.entry(id.clone()).or_insert_with(|| Open { doc: Doc::create(&path), test: None, table: None });
        if let Err(e) = self.apply(changes) {
            self.files.remove(&id);
            return Err(e);
        }
        Ok(path)
    }

    /// Every keyword test next to the suite: name and file.
    pub fn all_tests(&self) -> Vec<(String, PathBuf)> {
        let list = self.suite.iter().flat_map(|s| &s.listings).filter_map(|(file, l)| Some((l.first()?.name.clone(), file.clone())));
        let mut out: Vec<_> = list.collect();
        out.sort_by_key(|(n, _)| n.to_lowercase());
        out
    }

    /// Puts in the list of a project a test that exists. When the project does not have it, it is added with the
    /// tests, scripts and tables that it uses and that the project does not have either.
    pub fn add_test(&mut self, p: usize, test: &Path, at: Option<(&[usize], usize)>) -> Result<Added, String> {
        self.as_one(|s| s.add_test_in(p, test, at))
    }

    fn add_test_in(&mut self, p: usize, test: &Path, at: Option<(&[usize], usize)>) -> Result<Added, String> {
        self.list_file(p)?;
        let project_file = self.project_file(p)?;
        let mut added = Added::default();
        let mut pending = vec![test.to_path_buf()];
        while let Some(file) = pending.pop() {
            let id = file_id(&file);
            if self.project(p)?.keywords.iter().chain(&added.tests).any(|k| file_id(&k.path) == id) {
                continue;
            }
            // What it needs is looked for in a project that has it.
            let suite = self.suite.as_ref().ok_or(t!("no suite is open"))?;
            let from = suite.listings.get(&id).and_then(|l| l.first());
            // One that is in no project comes alone: nobody knows where what it uses is.
            let mut source = match from {
                Some(from) => Project::load(&from.project, true),
                None => self.project(p)?.clone(),
            };
            // What it has now, saved or not.
            if let Some(p) = suite.projects.iter().find(|p| from.is_some_and(|f| file_id(&p.path) == file_id(&f.project))) {
                (source.keywords, source.scripts, source.tables) = (p.keywords.clone(), p.scripts.clone(), p.tables.clone());
            }
            let loose = || Listed { name: stem(&file), key: new_id(), path: file.clone(), folder: vec![] };
            let own = source.keywords.iter().find(|k| file_id(&k.path) == id).cloned().unwrap_or_else(loose);
            if let Some(other) = self.project(p)?.keyword(&own.name) {
                return Err(tf!("the project already has another test called {}: {}", own.name, other.path.display()));
            }
            self.open_test(&own.path)?;
            let test = self.test(&own.path).ok_or(t!("that test cannot be read"))?.clone();
            added.tests.push(with_own_key(own));
            let (mut units, mut tables) = (Vec::new(), Vec::new());
            test.visit(&mut |s| {
                match &s.kind {
                    Kind::Keyword(k) => pending.extend(source.keyword(k).map(|k| k.path.clone())),
                    Kind::Script { unit, .. } => units.push(unit.clone()),
                    Kind::CheckTable(name) => tables.push(name.clone()),
                    _ => {}
                }
                // «Unit.Routine(…)» in an expression.
                for f in s.fields.iter().filter(|f| matches!(f.format, Format::Code | Format::Snippet)) {
                    let code = f.value.to_lowercase();
                    units.extend(source.scripts.iter().filter(|u| code.contains(&format!("{}.", u.name.to_lowercase()))).map(|u| u.name.clone()));
                }
            });
            while let Some(unit) = units.pop() {
                let has = |l: &Listed| l.name.eq_ignore_ascii_case(&unit);
                if self.project(p)?.scripts.iter().chain(&added.scripts).any(has) {
                    continue;
                }
                let Some(script) = source.scripts.iter().find(|s| has(s)) else { continue };
                // A script uses others.
                let text = self.script_text(&script.path).unwrap_or_default();
                units.extend(crate::languages::unit(&script.path, &script.name, &text).map(|u| u.uses).unwrap_or_default());
                added.scripts.push(with_own_key(script.clone()));
            }
            for table in tables {
                let has = |l: &Listed| l.name.eq_ignore_ascii_case(&table);
                if self.project(p)?.tables.iter().chain(&added.tables).any(has) {
                    continue;
                }
                if let Some(t) = source.tables.iter().find(|t| has(t)) {
                    added.tables.push(with_own_key(t.clone()));
                }
            }
        }
        let (fresh, mut changes) = if added.tables.is_empty() { Default::default() } else { self.list_tables(p, &added.tables)? };
        for (kind, new) in [(ListKind::Keywords, &added.tests), (ListKind::Scripts, &added.scripts)] {
            if new.is_empty() {
                continue;
            }
            match self.project(p)?.list(kind).cloned() {
                Some(list) => {
                    self.open_list(&list)?;
                    changes.push((list.clone(), lists::add_files(self.doc(&list)?, new)?));
                }
                None => added.without_place = true,
            }
        }
        if let Some(at) = at {
            let id = file_id(test);
            let item = self.project(p)?.keywords.iter().chain(&added.tests).find(|k| file_id(&k.path) == id).ok_or(t!("that test is no longer there"))?.clone();
            self.open_test(&item.path)?;
            let test = self.test(&item.path).ok_or(t!("that test cannot be read"))?;
            let edits = self.item_edits(&project_file, &item.name, &item.key, test, at)?;
            // It may have to change already, for its first table.
            match changes.iter_mut().find(|c| file_id(&c.0) == file_id(&project_file)) {
                Some(c) => c.1.extend(edits),
                None => changes.push((project_file.clone(), edits)),
            }
        }
        self.apply_new(&fresh, changes)?;
        Ok(added)
    }

    /// Takes a test out of a project and of its plan. 
    pub fn remove_test(&mut self, p: usize, index: usize) -> Result<(), String> {
        let project = self.project(p)?;
        let test = project.keywords.get(index).ok_or(t!("that test is no longer there"))?.clone();
        let entries = project.entries_of(&test);
        let list = self.list_file(p)?;
        let mut changes = vec![(list.clone(), lists::remove_file(self.doc(&list)?, &test.key)?)];
        if !entries.is_empty() {
            let plan = self.project_file(p)?;
            changes.push((plan.clone(), lists::remove_entries(self.doc(&plan)?, &entries)?));
        }
        self.apply(changes)
    }

    /// The files that had to go, once everything is saved: those that have come back to a project stay. What could not be done is said.
    fn throw_away(&mut self) -> Result<(), String> {
        for (list, files, project) in std::mem::take(&mut self.emptied) {
            // It may have come back since then.
            if self.files.get(&file_id(&list)).is_some_and(|o| o.doc.is_empty()) {
                self.leaving.extend(files.into_iter().map(|f| (f, project.clone())));
            }
        }
        for (file, project) in std::mem::take(&mut self.leaving) {
            if file.is_file() && !self.still_has(&project, &file) {
                recycle(std::slice::from_ref(&file)).map_err(|e| tf!("{} could not be sent to the Recycle Bin: {e}", file.display(); e = e))?;
            }
        }
        Ok(())
    }

    /// File of the suite, open to be changed.
    fn suite_file(&mut self) -> Result<PathBuf, String> {
        let file = self.suite.as_ref().ok_or(t!("no suite is open"))?.path.clone();
        self.open_list(&file)?;
        Ok(file)
    }

    /// Puts a project before the one at `to`.
    pub fn move_project(&mut self, from: usize, to: usize) -> Result<(), String> {
        let file = self.suite_file()?;
        let edits = lists::move_project(self.doc(&file)?, from, to)?;
        self.apply(vec![(file, edits)])
    }

    pub fn add_project(&mut self, project: &Path) -> Result<(), String> {
        let file = self.suite_file()?;
        if self.suite.iter().flat_map(|s| &s.projects).any(|p| file_id(&p.path) == file_id(project)) {
            return Err(t!("the suite already has that project").into());
        }
        let own: Vec<_> = self.suite.iter().flat_map(|s| &s.projects).map(|p| p.path.as_path()).collect();
        if let Some((other, names)) = self.same_keys(project, &own).into_iter().next() {
            return Err(tf!("{} and {} have items with the same key, and TestComplete does not open a suite like that: {}", stem(project), stem(&own[other]), some_of(&names)));
        }
        let key = suite::project_key(&file, project).unwrap_or_else(new_id);
        let edits = lists::add_project(self.doc(&file)?, &stem(project), &key, project)?;
        self.apply(vec![(file, edits)])
    }

    /// Elements of a project whose key is also in some of the others: which one, and their names. TestComplete does not open
    /// a suite with them.
    pub fn same_keys(&self, project: &Path, others: &[&Path]) -> Vec<(usize, Vec<String>)> {
        let keys = |p: &Path| suite::keys(p, &|f| self.text_now(f));
        let own = keys(project);
        others.iter().enumerate().filter_map(|(i, other)| {
            let theirs: std::collections::HashSet<String> = keys(other).into_iter().map(|k| k.0).collect();
            let names: Vec<String> = own.iter().filter(|k| theirs.contains(&k.0)).map(|k| k.1.clone()).collect();
            (!names.is_empty()).then_some((i, names))
        }).collect()
    }

    /// Takes a project out of the suite. Its files stay.
    pub fn remove_project(&mut self, index: usize) -> Result<(), String> {
        let file = self.suite_file()?;
        let edits = lists::remove_project(self.doc(&file)?, index)?;
        self.apply(vec![(file, edits)])
    }

    /// Reads a file again from the disk, losing its changes.
    pub fn reload(&mut self, path: &Path) -> Result<(), String> {
        let id = file_id(path);
        let doc = Doc::open(path)?;
        let Some(open) = self.files.get_mut(&id) else { return Ok(()) };
        if open.test.is_some() {
            open.test = Some(KeywordTest::read(&doc)?);
        }
        if open.table.is_some() {
            open.table = Some(Table::read(&doc)?);
        }
        open.doc = doc;
        self.version += 1;
        for history in [&mut self.done, &mut self.undone] {
            history.iter_mut().for_each(|files| files.retain(|f| *f != id));
            history.retain(|files| !files.is_empty());
        }
        self.refresh(&id);
        Ok(())
    }
}
