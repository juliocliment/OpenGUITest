//! Suites of older versions in the format of now, that of TestComplete 15: those of TestComplete 11 or earlier, `<Nodes version="1">`, that cannot be read without this, and
//! those of 12 and 14, `<Root version="12.0">`, that are only brought up to date. They are never changed where they are: everything goes to a folder of its own, and
//! what is old is written there again.
//!
//! The rule of never writing an XML from a tree is for the files that are changed, where what is not understood has to stay. Here a new file is made from one in another
//! format, so nothing of its text can stay: what does not get to the new one is counted and said (see [`Report::lost`]).
//!
//! How each file ends was measured with TestComplete 15.86, that converts a suite when it opens and saves it.

mod map;
mod steps;

use crate::suite::{has_extension, resolve};
use crate::xml::{Edit, decode_hex, escape, is_old, splice};
use roxmltree::{Document, Node, NodeId};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

type P<T> = Result<T, String>;

/// What has been done. The files are as they are inside the folder of the suite.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Report {
    /// The suite or the project that was asked for, in its new place.
    pub written: PathBuf,
    /// How many files the copy has.
    pub files: usize,
    pub converted: Vec<PathBuf>,
    /// Those of them that TestComplete leaves as they are, and so nothing says that they are as it would write them.
    pub unproven: Vec<PathBuf>,
    /// The old ones that are copied as they were, and why.
    pub left: Vec<(PathBuf, String)>,
    /// What is not in the disk, and the file that names it.
    pub missing: Vec<(PathBuf, PathBuf)>,
    /// What is named and not copied, because it is out of the folder of the suite or in one of those of `skipped`, and the file that names it.
    pub outside: Vec<(PathBuf, PathBuf)>,
    /// Folders that are not copied: the logs, those of a version control, and links to other places.
    pub skipped: Vec<PathBuf>,
    /// Files with paths that led to the original, and now to the copy.
    pub pointed: Vec<PathBuf>,
    /// Files that still name the folder of the original, and how many times: scripts, steps, and some connections.
    pub written_in: Vec<(PathBuf, usize)>,
    /// Projects that do not say what to do with a window over the application.
    pub unsaid: Vec<PathBuf>,
    /// What the old files said and the new ones do not, how many times, and where.
    pub lost: BTreeMap<String, (usize, Vec<PathBuf>)>,
}

impl Report {
    /// Whether the copy has everything that the suite names, in the new format, and does not use the original.
    pub fn whole(&self) -> bool {
        self.left.is_empty() && self.missing.is_empty() && self.outside.is_empty() && self.written_in.is_empty()
    }

    /// What there is to say, by parts: the title of each one and its lines.
    pub fn told(&self) -> Vec<(String, Vec<String>)> {
        let named = |l: &[(PathBuf, PathBuf)]| l.iter().map(|(f, by)| tf!("{}, in {}", f.display(), by.display())).collect::<Vec<_>>();
        let lost = self.lost.iter().map(|(what, (times, files))| {
            let first = files.iter().take(3).map(|f| f.display().to_string()).collect::<Vec<_>>().join(", ");
            let files = if files.len() > 3 { format!("{first}…") } else { first };
            if *times == 1 { tf!("{}, in {}", what, files) } else { tf!("{} ({} times), in {}", what, times, files) }
        }).collect();
        let parts = [
            (t!("Converted"), self.converted.iter().map(|f| f.display().to_string()).collect()),
            (t!("Converted, but not compared with TestComplete, that leaves them as they were"), self.unproven.iter().map(|f| f.display().to_string()).collect()),
            (t!("Not converted: they are copied as they were"), self.left.iter().map(|(f, why)| format!("{}: {why}", f.display())).collect()),
            (t!("They are not in the disk"), named(&self.missing)),
            (t!("Not copied, because they are out of the folder or in one that is not: the copy may use the same ones"), named(&self.outside)),
            (t!("They name the folder of the original, in a script, a step or a connection: it is not changed, and the copy will use it"), self.written_in.iter().map(|(f, n)| if *n == 1 { f.display().to_string() } else { tf!("{} ({} times)", f.display(), n) }).collect()),
            (t!("Their paths led to the original, and now they lead to the copy"), self.pointed.iter().map(|f| f.display().to_string()).collect()),
            (t!("They do not say whether a window over the application is an error. Here it is not; TestComplete puts that it is when it opens them"), self.unsaid.iter().map(|f| f.display().to_string()).collect()),
            (t!("Folders that are not copied"), self.skipped.iter().map(|f| f.display().to_string()).collect()),
            (t!("What the new files do not have"), lost),
        ];
        parts.into_iter().filter(|p: &(&str, Vec<String>)| !p.1.is_empty()).map(|p| (p.0.to_string(), p.1)).collect()
    }
}

/// What a file becomes: its new text, and what is not in it.
#[derive(Debug, Default)]
pub struct Made {
    pub text: String,
    pub lost: Vec<String>,
    /// TestComplete does not convert it.
    pub unproven: bool,
}

/// Copies the folder of a suite or a project to another one, that is new or empty, with its old files converted.
pub fn convert(from: &Path, to: &Path, id: &mut dyn FnMut() -> String) -> P<Report> {
    let whole = |p: &Path| std::path::absolute(p).map_err(|e| format!("{}: {e}", p.display()));
    let (from, to) = (whole(from)?, whole(to)?);
    if !has_extension(&from, "pjs") && !has_extension(&from, "mds") || !from.is_file() {
        return Err(tf!("{}: it is not a suite (.pjs) nor a project (.mds)", from.display()));
    }
    let home = from.parent().unwrap_or(Path::new("")).to_path_buf();
    free(&home, &to)?;

    let mut report = Report { written: to.join(from.file_name().unwrap_or_default()), ..Report::default() };
    let mut files = vec![];
    walk(&home, Path::new(""), &mut files, &mut report.skipped)?;
    report.files = files.len();
    // Everything is made before anything is written.
    let mut made: BTreeMap<&PathBuf, String> = BTreeMap::new();
    for f in &files {
        let Some(text) = candidate(&home.join(f)) else { continue };
        match text.and_then(|t| file(f, &t, id)) {
            Ok(None) => {}
            Ok(Some(m)) => {
                if has_extension(f, "mds") && !m.text.contains("name=\"Playback_OverlappingWindow_IgnoreOverlappingWindow\"") {
                    report.unsaid.push(f.clone());
                }
                made.insert(f, m.text);
                report.converted.push(f.clone());
                if m.unproven {
                    report.unproven.push(f.clone());
                }
                for what in m.lost {
                    let (times, places) = report.lost.entry(what).or_default();
                    *times += 1;
                    if places.last() != Some(f) {
                        places.push(f.clone());
                    }
                }
            }
            Err(why) => report.left.push((f.clone(), why)),
        }
    }
    if report.converted.is_empty() && report.left.is_empty() {
        return Err(tf!("{}: there is nothing to convert, it is already in the format of now", from.display()));
    }
    named(&from, &home, &files, &mut report);
    // Nothing of the copy has to get to the original.
    for f in &files {
        let text = match made.get(f) {
            Some(t) => t.clone(),
            None => match candidate(&home.join(f)) {
                Some(Ok(t)) if !is_old(f, &t) => t,
                _ => continue,
            },
        };
        let (new, kept) = pointed(f, &text, &home, &to);
        if let Some(text) = new {
            made.insert(f, text);
            report.pointed.push(f.clone());
        }
        if kept > 0 {
            report.written_in.push((f.clone(), kept));
        }
    }
    // What is written in a script or in a step is of whoever wrote it: it is only said.
    for f in &files {
        if !crate::languages::is_script(f) && !has_extension(f, "feature") && candidate(&home.join(f)).is_none() {
            continue;
        }
        let times = match made.get(f) {
            Some(t) => named_in(t, &home).len(),
            None => std::fs::read(home.join(f)).map_or(0, |b| named_in(&String::from_utf8_lossy(&b), &home).len()),
        };
        match report.written_in.iter_mut().find(|w| w.0 == *f) {
            Some(w) => w.1 += times,
            None if times > 0 => report.written_in.push((f.clone(), times)),
            None => {}
        }
    }
    report.written_in.sort();

    for f in &files {
        let target = to.join(f);
        let done = std::fs::create_dir_all(target.parent().unwrap_or(&to)).and_then(|_| match made.get(f) {
            Some(text) => std::fs::write(&target, text),
            None => std::fs::copy(home.join(f), &target).map(drop),
        });
        done.map_err(|e| tf!("{}: {}. The copy is not complete", target.display(), e))?;
    }
    Ok(report)
}

/// Whether a folder can have the copy: it has nothing, and it is not inside what is copied.
fn free(home: &Path, to: &Path) -> P<()> {
    if std::fs::read_dir(to).is_ok_and(|mut d| d.next().is_some()) || to.is_file() {
        return Err(tf!("{}: it is not empty. The copy needs a new folder, or an empty one", to.display()));
    }
    // It may not exist yet: what counts is where it would be.
    let real = |p: &Path| p.ancestors().find_map(|a| Some(a.canonicalize().ok()?.join(p.strip_prefix(a).ok()?))).unwrap_or(p.into());
    let low = |p: PathBuf| PathBuf::from(p.to_string_lossy().to_lowercase());
    if low(real(to)).starts_with(low(real(home))) {
        return Err(tf!("{}: it is inside the folder that is copied", to.display()));
    }
    Ok(())
}

fn walk(home: &Path, inside: &Path, files: &mut Vec<PathBuf>, skipped: &mut Vec<PathBuf>) -> P<()> {
    let folder = home.join(inside);
    let wrong = |e: std::io::Error| format!("{}: {e}", folder.display());
    let mut all = std::fs::read_dir(&folder).map_err(wrong)?.collect::<Result<Vec<_>, _>>().map_err(wrong)?;
    all.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    for e in all {
        let path = inside.join(e.file_name());
        let is_folder = e.path().is_dir();
        if is_folder && (([".git", ".svn", ".hg"].iter().any(|n| e.file_name().eq_ignore_ascii_case(n)) || of_logs(home, &path)) || e.file_type().is_ok_and(|t| t.is_symlink())) {
            skipped.push(path);
        } else if is_folder {
            walk(home, &path, files, skipped)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

/// A folder with runs, or one of them, in the `Log` of a suite or of a project: they stay with the original. One where there is also something of a suite is copied.
fn of_logs(home: &Path, inside: &Path) -> bool {
    fn suite(folder: &Path) -> bool {
        std::fs::read_dir(folder).into_iter().flatten().flatten().any(|e| {
            let p = e.path();
            if p.is_dir() { suite(&p) } else { KNOWN.contains(&&*extension(&p)) || crate::languages::is_script(&p) }
        })
    }
    let folder = home.join(inside);
    let run = |e: &std::fs::DirEntry| has_extension(Path::new(&e.file_name()), "tcLogs") || e.file_name().eq_ignore_ascii_case("Description.tcLog");
    inside.components().any(|c| c.as_os_str().eq_ignore_ascii_case("Log")) && std::fs::read_dir(&folder).into_iter().flatten().flatten().any(|e| run(&e)) && !suite(&folder)
}

fn extension(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Those of the lists, the tests and the rest of a suite, that are known. The others of TestComplete only count when they are old.
const KNOWN: [&str; 21] = [
    "pjs", "mds", "tckdt", "tckdtest", "tcscript", "tcstores", "tcfiles", "tcregions", "tcobjects", "tcobject", "tctbls", "tctbl", "tcxmls", "tcxmlcheckpoint", "tcdb", "tcbtable", "tctas", "tcax", "tcnm", "tcllp", "tcllc",
];

/// What TestComplete writes next to a suite and is not of it: its logs, what each person has open, and the pictures of the steps.
const AROUND: [&str; 5] = ["tclog", "tclogs", "tcls", "tcvis", "tccfgextender"];

/// The text of a file that may have to be converted: one of those of TestComplete. The error is why it cannot be read.
fn candidate(path: &Path) -> Option<P<String>> {
    let e = extension(path);
    let known = KNOWN.contains(&&*e);
    // `Name.tcBTable.dbt` has the connection of a table of a database.
    if !known && !e.starts_with("tc") && e != "dbt" || AROUND.contains(&&*e) {
        return None;
    }
    let text = match std::fs::read(path) {
        // In UTF-16 it may also be right as UTF-8, with a zero in each character.
        Ok(b) => String::from_utf8(b).ok().filter(|t| !t.contains('\0')).ok_or_else(|| t!("it is not in UTF-8").to_string()),
        Err(e) => Err(e.to_string()),
    };
    (known || text.is_ok()).then_some(text)
}

/// Whether a file is of those that are converted.
pub fn is_old_file(path: &Path) -> bool {
    matches!(candidate(path), Some(Ok(t)) if is_old(path, &t))
}

/// Converting goes as deep as the file: no real one gets near this.
const DEEPEST: usize = 400;

fn shallow(xml: &Document) -> P<()> {
    let mut depths = HashMap::new();
    for n in xml.root().descendants() {
        let depth = n.parent().and_then(|p| depths.get(&p.id())).map_or(0, |d| d + 1);
        if depth > DEEPEST {
            return Err(tf!("it has more than {} levels", DEEPEST));
        }
        depths.insert(n.id(), depth);
    }
    Ok(())
}

/// The suite that has an old project, in its folder or in one of the two above.
pub fn suite_of(project: &Path) -> Option<PathBuf> {
    let same = crate::suite::file_id(project);
    let suites = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| has_extension(p, "pjs")).collect::<Vec<_>>();
    project.ancestors().skip(1).take(3).flat_map(suites).find(|s| references(s).iter().any(|r| crate::suite::file_id(r) == same))
}

/// What is not in the disk, or is out of the folder, of all that the suite reaches.
fn named(from: &Path, home: &Path, files: &[PathBuf], report: &mut Report) {
    let copied: HashSet<PathBuf> = files.iter().map(|f| crate::suite::file_id(f)).collect();
    let inside = |p: &Path| within(home, p);
    let (mut pending, mut seen) = (vec![from.to_path_buf()], HashSet::new());
    while let Some(f) = pending.pop() {
        for r in references(&f) {
            if !seen.insert(crate::suite::file_id(&r)) {
                continue;
            }
            let by = inside(&f).unwrap_or_else(|| f.clone());
            if !r.exists() {
                report.missing.push((inside(&r).unwrap_or_else(|| r.clone()), by));
            } else if !inside(&r).is_some_and(|i| copied.contains(&crate::suite::file_id(&i))) {
                report.outside.push((inside(&r).unwrap_or(r), by));
            } else {
                pending.push(r);
            }
        }
    }
    report.missing.sort();
    report.outside.sort();
}

/// Where a path is inside of a folder, whatever the size of its letters.
fn within(home: &Path, path: &Path) -> Option<PathBuf> {
    let (mut own, mut all) = (home.components(), path.components());
    loop {
        let Some(a) = own.next() else { return Some(all.as_path().into()) };
        if a.as_os_str().to_string_lossy().to_lowercase() != all.next()?.as_os_str().to_string_lossy().to_lowercase() {
            return None;
        }
    }
}

/// What a path of a file is, by where it is looked for.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// From the folder of the file that says it.
    File,
    /// From that folder or, when it is not there, from that of the project.
    Program,
    /// Inside of what says how to open a database.
    Connection,
}

fn way(n: Node, attribute: &str) -> Option<Way> {
    Some(match (n.tag_name().name(), attribute) {
        ("child" | "data", "path") | ("data" | "ConnectionInfo", "FileName") | ("Feature", "Path") | ("image", "imageFileName") => Way::File,
        ("param", "filePath" | "workFolder" | "jarFileName") => Way::Program,
        ("ConnectionInfo" | "Source", "ConnectionString") => Way::Connection,
        _ => return None,
    })
}

/// Whether a path goes out of the folder of the suite from a place inside of it, although it comes back.
fn leaves(from: &Path, path: &str) -> bool {
    let mut at = from.components().count() as i64;
    path.split(['\\', '/']).any(|p| {
        at += match p { ".." => -1, "." | "" => 0, _ => 1 };
        at < 0
    })
}

/// The text of a file, new or that was already right, with its paths to the copy: a whole one, or one that goes out of the folder and comes back, leads to the original.
/// Nothing, when there is none. And how many lead to it and cannot be changed.
fn pointed(f: &Path, text: &str, home: &Path, to: &Path) -> (Option<String>, usize) {
    let body = text.trim_start_matches('\u{feff}');
    let mark = text.len() - body.len();
    let Ok(xml) = Document::parse(body) else { return (None, 0) };
    let own = f.parent().unwrap_or(Path::new(""));
    let (mut edits, mut kept) = (vec![], 0);
    for (n, a) in xml.descendants().flat_map(|n| n.attributes().map(move |a| (n, a))) {
        let Some(way) = way(n, a.name()) else { continue };
        let value = a.value();
        let new = if way == Way::Connection {
            // One that is not whole begins in the folder where the program is, that is not known here.
            kept += value.split(';').filter_map(|p| p.split_once('=')).map(|(_, v)| v.trim().trim_matches(['"', '\''])).filter(|v| {
                !Path::new(v).is_absolute() && [Some(own), own.parent()].into_iter().flatten().any(|from| leaves(from, v) && within(home, &resolve(&home.join(from).join("x"), v)).is_some())
            }).count();
            Some(renamed(value, home, to)).filter(|v| v != value)
        } else if Path::new(value).is_absolute() {
            within(home, &resolve(f, value)).map(|inside| match way {
                Way::Program => {
                    let end = if value.ends_with(['\\', '/']) { "\\" } else { "" };
                    format!("{}{end}", to.join(inside).display().to_string().trim_end_matches('\\'))
                }
                _ => crate::lists::relative(&home.join(f), &home.join(inside)),
            })
        } else {
            let found = |from: &Path| Some((resolve(&home.join(from).join("x"), value), from.to_path_buf()));
            let second = own.parent().filter(|_| way == Way::Program).and_then(found);
            let first = found(own).filter(|f| f.0.exists() || !second.as_ref().is_some_and(|s| s.0.exists()));
            first.or(second).filter(|(_, from)| leaves(from, value)).and_then(|(path, from)| {
                let way = crate::lists::relative(&home.join(from).join("x"), &home.join(within(home, &path)?));
                Some(if value.ends_with(['\\', '/']) { if way.is_empty() { ".\\".into() } else { way + "\\" } } else { way })
            })
        };
        let r = a.range_value();
        edits.extend(new.map(|new| Edit { range: r.start + mark..r.end + mark, text: escape(&new) }));
    }
    ((!edits.is_empty()).then(|| splice(text, edits).0), kept)
}

/// Where a folder is named in a text, whatever its letters, its bars and how many: in a script they may be doubled.
fn named_in(text: &str, folder: &Path) -> Vec<std::ops::Range<usize>> {
    let folder: Vec<char> = folder.display().to_string().trim_end_matches('\\').to_lowercase().chars().collect();
    let same = |a: char, b: char| a == b || b == '\\' && a == '/' || a.to_lowercase().eq([b]);
    let mut out = vec![];
    let mut from = 0;
    while let Some(first) = folder.first().filter(|_| from < text.len()) {
        let Some(at) = text[from..].char_indices().find(|(_, c)| same(*c, *first)).map(|(i, _)| from + i) else { break };
        let (mut i, mut whole) = (at, true);
        for c in &folder {
            match text[i..].chars().next().filter(|t| same(*t, *c)) {
                Some(t) => i += t.len_utf8(),
                None => {
                    whole = false;
                    break;
                }
            }
            while *c == '\\' && i >= at + 3 && text[i..].starts_with(['\\', '/']) {
                i += 1;
            }
        }
        // `C:\Old2` is another folder.
        if whole && !text[i..].starts_with(|c: char| c.is_alphanumeric() || "_-.".contains(c)) {
            out.push(at..i);
            from = i;
        } else {
            from = at + text[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

fn renamed(text: &str, home: &Path, to: &Path) -> String {
    let (mut out, mut at) = (String::new(), 0);
    for r in named_in(text, home) {
        out.push_str(&text[at..r.start]);
        out.push_str(to.display().to_string().trim_end_matches('\\'));
        at = r.end;
    }
    out + &text[at..]
}

/// The files that one names, old or new.
fn references(path: &Path) -> Vec<PathBuf> {
    let Some(Ok(text)) = candidate(path) else { return vec![] };
    let body = without_types(&text);
    let Ok(xml) = Document::parse(&body) else { return vec![] };
    let at = |v: &str| (!v.is_empty() && !v.contains('%')).then(|| resolve(path, v));
    if !is_old(path, &text) {
        return xml.descendants().flat_map(|n| n.attributes().filter(move |a| way(n, a.name()) == Some(Way::File))).filter_map(|a| at(a.value())).collect();
    }
    let list = xml.descendants().filter(|n| n.attribute("name") == Some("item data"));
    list.flat_map(|n| n.children().filter(|p| matches!(p.attribute("name"), Some("relpath" | "storage" | "filename"))).filter_map(|p| p.attribute("value"))).filter_map(at).collect()
}

/// The text without what it says of its own format, that is always the same and the parser does not take.
fn without_types(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    match text.find("<!DOCTYPE").and_then(|a| Some((a, a + text[a..].find("]>")? + 2))) {
        Some((a, b)) => format!("{}{}", &text[..a], &text[b..]),
        None => text.into(),
    }
}

/// The new text of a file, by its extension; nothing when it is already right. The error is why it has to stay as it is.
pub fn file(path: &Path, text: &str, id: &mut dyn FnMut() -> String) -> P<Option<Made>> {
    if !is_old(path, text) {
        return match &*extension(path) {
            "tckdtest" => test(text, id),
            "tcnm" => map::numbered(text),
            _ => update(path, text),
        };
    }
    // One more kind is one more line here.
    let make: fn(Old, &mut dyn FnMut() -> String) -> P<El> = match &*extension(path) {
        "pjs" => suite,
        "mds" => project,
        "tckdtest" => steps::test,
        "tcnm" => map::oldest,
        "tcscript" => |r, _| Ok(list(r, "11.40", named_child)),
        "tckdt" | "tctbls" | "tcxmls" | "tcdb" => |r, _| Ok(list(r, "15.0", named_child)),
        "tcstores" => |r, _| Ok(list(r, "15.0", typed_child)),
        "tcfiles" | "tcregions" | "tcobjects" => |r, _| Ok(list(r, "15.0", stored_child)),
        "tctas" => |r, _| Ok(tree(r, program)),
        "tcax" => |r, _| Ok(tree(r, event_control)),
        "tcllp" | "tcllc" => return Err(t!("the low-level procedures are not supported").into()),
        _ => return Err(t!("the old files of this kind are not converted").into()),
    };
    let body = without_types(text);
    let xml = Document::parse(&body).map_err(|e| e.to_string())?;
    shallow(&xml)?;
    let (used, items, told) = (RefCell::default(), RefCell::default(), RefCell::default());
    let whole = Old { n: xml.root_element(), used: &used, items: &items, told: &told };
    let root = whole.node("root").ok_or_else(|| t!("it does not have what the old files have").to_string())?;
    root.read(&["version"]);
    let text = make(root, id)?.whole();
    let mut lost = told.take();
    root.lost("", &mut lost);
    // What is at any depth of a tree is told once.
    for l in &mut lost {
        for again in ["children/*/children/*", "child list/*/child list/*", "folders/*/folders/*"] {
            while l.contains(again) {
                *l = l.replace(again, &again[..again.len() / 2]);
            }
        }
    }
    Ok(Some(Made { text, lost, unproven: has_extension(path, "tcNM") }))
}

/// An element of a new file.
struct El {
    tag: String,
    attributes: Vec<(String, String)>,
    children: Vec<El>,
}

fn el(tag: &str, attributes: &[(&str, &str)], children: Vec<El>) -> El {
    El { tag: tag.into(), attributes: attributes.iter().map(|(a, v)| (a.to_string(), v.to_string())).collect(), children }
}

impl El {
    /// A copy of one that is already as now. Nothing of these files has a text inside: one that has it is not known.
    fn of(n: Node) -> P<El> {
        if n.children().any(|c| c.is_text() && !c.text().unwrap_or("").trim().is_empty()) {
            return Err(tf!("it has something that is not known: {}", n.tag_name().name()));
        }
        let children = n.children().filter(Node::is_element).map(El::of).collect::<P<Vec<_>>>()?;
        Ok(El { tag: n.tag_name().name().into(), attributes: n.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect(), children })
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|a| a.0 == name).map(|a| &*a.1)
    }

    fn set(&mut self, name: &str, value: &str) {
        match self.attributes.iter_mut().find(|a| a.0 == name) {
            Some(a) => a.1 = value.into(),
            None => self.attributes.push((name.into(), value.into())),
        }
    }

    fn drop(&mut self, names: &[&str]) {
        self.attributes.retain(|a| !names.contains(&&*a.0));
    }

    /// Takes the first one of those that it has inside with a name.
    fn pull(&mut self, tag: &str) -> Option<El> {
        self.children.iter().position(|c| c.tag == tag).map(|i| self.children.remove(i))
    }

    fn inside(&mut self, tag: &str) -> Option<&mut El> {
        self.children.iter_mut().find(|c| c.tag == tag)
    }

    /// The text of a file with this at its root.
    fn whole(&self) -> String {
        let mut text = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n");
        self.write(&mut text, 0);
        text
    }

    fn with(mut self, name: impl Into<String>, value: impl Into<String>) -> El {
        self.attributes.push((name.into(), value.into()));
        self
    }

    fn write(&self, out: &mut String, depth: usize) {
        let margin = "\t".repeat(depth);
        let _ = write!(out, "{margin}<{}", self.tag);
        for (a, v) in &self.attributes {
            let _ = write!(out, " {a}=\"{}\"", escape(v));
        }
        if self.children.is_empty() {
            out.push_str(" />\r\n");
            return;
        }
        out.push_str(">\r\n");
        self.children.iter().for_each(|c| c.write(out, depth + 1));
        let _ = write!(out, "{margin}</{}>\r\n", self.tag);
    }
}

/// What a property is worth, as the new files write it.
fn worth(p: Node) -> String {
    let v = p.attribute("value").unwrap_or("");
    match p.attribute("type") {
        Some("B") => if v == "0" { "False" } else { "True" }.into(),
        Some("H") => decode_hex(v).unwrap_or_else(|| v.trim().into()),
        _ => v.into(),
    }
}

/// A `Node` of an old file. What is read of it is written down, to know at the end what has not been.
#[derive(Clone, Copy)]
struct Old<'a> {
    n: Node<'a, 'a>,
    used: &'a RefCell<HashSet<NodeId>>,
    /// Those of a list, whose name says nothing.
    items: &'a RefCell<HashSet<NodeId>>,
    /// What has been read and does not get to the new file.
    told: &'a RefCell<Vec<String>>,
}

impl<'a> Old<'a> {
    fn of(&self, n: Node<'a, 'a>) -> Old<'a> {
        Old { n, ..*self }
    }

    fn name(&self) -> &'a str {
        self.n.attribute("name").unwrap_or("")
    }

    fn raw(&self, name: &str) -> Option<Node<'a, 'a>> {
        self.n.children().find(|c| c.has_tag_name("Prp") && c.attribute("name") == Some(name)).inspect(|c| {
            self.used.borrow_mut().insert(c.id());
        })
    }

    /// A property, as the new files write it: `True` and `False`, and the texts that were in hexadecimal as they are.
    fn prop(&self, name: &str) -> Option<String> {
        self.raw(name).map(worth)
    }

    /// Takes it whole, with what it has.
    fn swallow(&self) {
        self.used.borrow_mut().extend(self.n.descendants().map(|d| d.id()));
    }

    fn text(&self, name: &str) -> String {
        self.prop(name).unwrap_or_default()
    }

    fn or(&self, name: &str, other: &str) -> String {
        self.prop(name).unwrap_or_else(|| other.into())
    }

    /// What the new format says in another way, or always in the same one.
    fn read(&self, names: &[&str]) {
        for n in names {
            self.raw(n);
        }
    }

    fn nodes(&self) -> impl Iterator<Item = Old<'a>> + use<'a> {
        let me = *self;
        me.n.children().filter(|c| c.has_tag_name("Node")).map(move |c| me.of(c))
    }

    fn node(&self, name: &str) -> Option<Old<'a>> {
        self.nodes().find(|n| n.name() == name).inspect(|n| {
            self.used.borrow_mut().insert(n.n.id());
        })
    }

    fn take(&self) {
        self.used.borrow_mut().insert(self.n.id());
        self.items.borrow_mut().insert(self.n.id());
    }

    /// What a list has, in its order. The oldest ones do not say it: it is that of the file.
    fn list(&self) -> Vec<Old<'a>> {
        let mut all: Vec<_> = self.nodes().inspect(Old::take).map(|n| (n.text("index").parse::<usize>().unwrap_or(0), n)).collect();
        all.sort_by_key(|n| n.0);
        all.into_iter().map(|n| n.1).collect()
    }

    /// Those whose name is a number between two texts. In the file, 10 goes before 2.
    fn numbered(&self, before: &str, after: &str) -> Vec<Old<'a>> {
        let number = |n: &Old| n.name().strip_prefix(before)?.strip_suffix(after)?.parse::<usize>().ok();
        let mut all: Vec<_> = self.nodes().filter_map(|n| Some((number(&n)?, n))).collect();
        all.sort_by_key(|n| n.0);
        all.into_iter().map(|n| n.1).inspect(Old::take).collect()
    }

    /// The properties that nobody has read, by their path. An empty one has nothing to lose, and what is inside of something not read is told as one.
    fn lost(&self, path: &str, out: &mut Vec<String>) {
        let used = self.used.borrow();
        for c in self.n.children().filter(Node::is_element) {
            let own = if self.items.borrow().contains(&c.id()) { "*" } else { c.attribute("name").unwrap_or("") };
            let path = if path.is_empty() { own.to_string() } else { format!("{path}/{own}") };
            if c.has_tag_name("Prp") {
                let has = !c.attribute("value").unwrap_or("").trim().is_empty() || c.text().is_some_and(|t| !t.trim().is_empty());
                if has && !used.contains(&c.id()) {
                    out.push(path);
                }
            } else if used.contains(&c.id()) {
                self.of(c).lost(&path, out);
            } else {
                let value = c.children().find(|p| p.attribute("name") == Some("value")).and_then(|p| p.attribute("value"));
                let has = c.descendants().any(|p| p.has_tag_name("Prp") && !p.attribute("value").unwrap_or("").trim().is_empty());
                out.extend(has.then(|| value.map_or_else(|| path.clone(), |v| format!("{path} = {v}"))));
            }
        }
    }
}

/// What the parts of a project are called now, and who writes them. The oldest files do not say the second, and called some in another way.
const KINDS: [(&str, &str, &str); 14] = [
    ("{9252F941-DB23-4FCA-AA50-858B33BB4A19}", "Script", "Script"),
    ("{9576DAFD-0ADD-41A8-9897-C72F150AF6BB}", "Keyword Testing", "Keyword Testing"),
    ("{5DCBAC3B-D39C-497C-9BE8-744CBADD37AA}", "Name Mapping", "NameMapping"),
    ("{5238AF17-5FE2-48FF-8BCC-9803A975A4F4}", "Stores", "Stores"),
    ("{90D101C8-80C7-48D4-9055-2E451B9BCD75}", "Tested Applications", ""),
    ("{E7ABA87F-E873-4452-9921-6F4BAAEB2BCC}", "Events", ""),
    ("{2D89293F-6B07-4679-9906-EFAE4B1A433C}", "Low-Level Procedures Collection", "Low-Level Procedures Container"),
    ("{AA2F3067-5C9B-4CCF-89D4-1F93CE1C510F}", "Files", "Stores"),
    ("{30501691-969F-4007-923F-BA4459E51E6A}", "Objects", "Stores"),
    ("{DA6D7EF7-5B05-4735-AAF0-A85E47D47989}", "Regions", "Stores"),
    ("{70FC6ED0-A122-4A26-9B64-EDDBB2F11A49}", "Tables", "Stores"),
    ("{C3BE8E0F-FB1F-487B-9AE3-BCFEB91CBEFF}", "DB tables", "Stores"),
    ("{CCCFA5F5-AB3B-408F-95C9-61DE90C5FAD5}", "XML", "Stores"),
    ("{B205BEB2-E15D-463E-8F95-9AF50A3E8F46}", "Web Testing", "Web Checkpoints"),
];

/// The name of an item, that is that of its file, and its path.
fn place(item: Old) -> (String, String) {
    let data = item.node("item data");
    let path = data.and_then(|d| d.prop("relpath").or_else(|| d.prop("storage"))).unwrap_or_default();
    (Path::new(&path).file_stem().unwrap_or_default().to_string_lossy().into(), path)
}

/// A file of a list whose files are all of the same kind.
fn named_child(item: Old, key: &str) -> El {
    item.read(&["type", "typename", "pluginname"]);
    let (name, path) = place(item);
    el("child", &[("name", &name), ("key", key), ("path", &path)], vec![])
}

/// A file of a list in which each one is of its kind.
fn typed_child(item: Old, key: &str) -> El {
    let (name, path) = place(item);
    let (id, said, plugin) = (item.text("type"), item.text("typename"), item.text("pluginname"));
    let (kind, plugin) = KINDS.iter().find(|k| k.0 == id).map_or((&*said, &*plugin), |k| (k.1, k.2));
    el("child", &[("name", &name), ("key", key), ("type", kind), ("typeId", &id), ("pluginName", plugin), ("path", &path)], vec![])
}

/// A file, a picture or a control of the stores.
fn stored_child(item: Old, key: &str) -> El {
    item.read(&["type", "typename", "pluginname"]);
    let Some(d) = item.node("item data") else { return el("child", &[("name", item.name()), ("key", key)], vec![]) };
    d.read(&["version"]);
    d.node("settings").iter().for_each(|s| s.read(&["settingsversion"]));
    let caption = d.text("caption");
    let data = el("data", &[("signature", &d.text("signature")), ("version", "15.0"), ("caption", &caption), ("ID", &d.text("id")), ("FileName", &d.text("filename")), ("Update", &d.or("update", "False"))], vec![]);
    el("child", &[("name", &caption), ("key", key)], vec![data])
}

/// The list of what a file has, with its folders. They were apart, with the keys of what is in each one, and now they go before the rest, that TestComplete puts by name:
/// only the folders and what the stores keep follow the order that they had.
fn children(root: Old, child: fn(Old, &str) -> El) -> El {
    let mut rest: Vec<(String, El)> = root.node("child list").map_or(vec![], |l| l.list()).into_iter().map(|i| {
        let key = i.text("key");
        let made = child(i, &key);
        (key.to_uppercase(), made)
    }).collect();
    let mut all = root.node("folders").map_or(vec![], |f| folders(f, &mut rest));
    if rest.iter().all(|r| r.1.children.is_empty()) {
        rest.sort_by_key(|r| r.1.attributes.first().map(|a| in_order(&a.1)));
    }
    all.extend(rest.into_iter().map(|r| r.1));
    el("children", &[], all)
}

/// How Windows puts the names in order: first the signs, then the numbers and then the letters, whatever their size.
fn in_order(name: &str) -> Vec<(u8, char)> {
    name.to_lowercase().chars().map(|c| (if c.is_alphabetic() { 2 } else { u8::from(c.is_numeric()) }, c)).collect()
}

/// What TestComplete says of every folder.
const USUAL: &str = "A logical folder that is used to organize project items and elements.";

fn folders(all: Old, rest: &mut Vec<(String, El)>) -> Vec<El> {
    // The last versions put them one level below.
    let all = all.node("folders").filter(|f| f.raw("caption").is_none()).unwrap_or(all);
    all.list().into_iter().map(|f| {
        // TestComplete writes it, always the same: it is not of whoever made the folder.
        if f.n.children().any(|p| p.attribute("name") == Some("description") && p.attribute("value") == Some(USUAL)) {
            f.read(&["description"]);
        }
        let mut inside = f.node("folders").map_or(vec![], |i| folders(i, rest));
        if let Some(r) = f.node("references") {
            let mut put = |key: &str| {
                let found = rest.iter().position(|i| i.0 == key.to_uppercase());
                inside.extend(found.map(|i| rest.remove(i).1));
                found.is_some()
            };
            for one in r.list() {
                // It is not read when there is nothing with that key, so that it is said.
                let key = one.n.children().find(|p| p.attribute("name") == Some("key")).and_then(|p| p.attribute("value"));
                if key.is_some_and(&mut put) {
                    one.read(&["key"]);
                }
            }
            // The oldest ones, without a place of their own.
            for p in r.n.children().filter(|p| p.has_tag_name("Prp")) {
                if !put(p.attribute("name").unwrap_or("")) {
                    r.told.borrow_mut().push("folders/*/references/*".into());
                }
            }
        }
        let folder = el("folder", &[("name", &f.text("caption"))], inside);
        match f.text("moniker") {
            m if m.is_empty() => folder,
            m => folder.with("moniker", m),
        }
    }).collect()
}

/// A list of files: the scripts, the tests and the stores.
fn list(root: Old, version: &str, child: fn(Old, &str) -> El) -> El {
    root.node("settings").iter().for_each(|s| s.read(&["settingsversion"]));
    root.read(&["settingsversion"]);
    el("Root", &[("signature", &root.text("signature")), ("version", version)], vec![children(root, child)])
}

/// The programs and the events, that have what they say inside.
fn tree(root: Old, child: fn(Old) -> El) -> El {
    root.read(&["typename"]);
    let empty = |tag| el(tag, &[], vec![]);
    let config = root.node("config");
    let top = el("config", &[("nodeName", &config.map_or(String::new(), |c| c.text("node name")))], vec![]);
    let top = match config.and_then(|c| c.prop("tlbhistory")) {
        Some(h) => top.with("tlbHistory", h),
        None => top,
    };
    let all = root.node("child list").map_or(vec![], |l| {
        // What was taken away may still be there, after the last one.
        let count = l.prop("item count").and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
        l.nodes().take(count).inspect(Old::take).map(|i| {
            i.read(&["type", "typename"]);
            el("child", &[("key", &i.text("key"))], vec![child(i), empty("testData"), empty("data")])
        }).collect()
    });
    root.node("data");
    root.node("test data");
    root.node("folders").and_then(|f| f.node("folders"));
    el("Root", &[("signature", &root.text("signature")), ("version", "1400"), ("key", &root.text("key")), ("typeId", &root.text("type"))], vec![top, empty("testData"), empty("data"), el("children", &[], all)])
}

/// A program that the tests open. All the ways of opening it say the same of its parameters and its folder.
fn program(item: Old) -> El {
    let Some(c) = item.node("config") else { return el("config", &[], vec![]) };
    let modes = c.node("runmodeparams");
    let active = modes.map_or(String::new(), |m| m.text("activerunmode"));
    let mode = |name: &str| modes.and_then(|m| m.node(name));
    // The oldest ones have it out of the ways of opening it.
    let simple = |name: &str| mode("simple").and_then(|m| m.prop(name)).filter(|v| !v.is_empty()).or_else(|| c.prop(name)).unwrap_or_default();
    let (parameters, folder) = (simple("parameters"), simple("workfolder"));
    c.read(&["parameters", "workfolder"]);
    let way = |name: &str, key: &str| {
        let m = mode(key);
        let own = |n: &str, usual: &str| m.and_then(|m| m.prop(n)).unwrap_or_else(|| usual.into());
        el("param", &[("name", name), ("parameters", &own("parameters", &parameters)), ("workFolder", &own("workfolder", &folder))], vec![])
    };
    let with = |e: El, key: &str, more: &[(&str, &str, &str)]| more.iter().fold(e, |e, (new, old, usual)| e.with(*new, mode(key).and_then(|m| m.prop(old)).unwrap_or_else(|| usual.to_string())));
    // As Windows writes a folder.
    let windows = |folder: String| match folder.replace('/', "\\") {
        f if f.is_empty() || f.ends_with('\\') => f,
        f => f + "\\",
    };
    let ways = match &*active {
        "Java" => {
            let jar = mode("java").map_or(String::new(), |m| m.text("jarfilename"));
            let java = way("Java", "java").with("jvmExecutable", mode("java").map_or(String::new(), |m| m.text("jvmexecutable")));
            let java = java.with("runAsJar", if jar.is_empty() { "False" } else { "True" }).with("jarFileName", jar).with("entryPoint", "");
            vec![with(java, "java", &[("classPaths", "classpaths", ""), ("applicationArguments", "applicationarguments", "")]).with("options", "")]
        }
        "Simple" | "RunAs" | "Debug" | "Profile" => {
            let file = el("param", &[("name", "Simple"), ("fileName", &simple("filename")), ("filePath", &windows(simple("filepath"))), ("parameters", &parameters), ("workFolder", &folder)], vec![]);
            vec![
                with(way("RunAs", "runas"), "runas", &[("userName", "username", ""), ("password", "password", ""), ("domain", "domain", "")]),
                with(way("Profile", "profile"), "profile", &[
                    ("useProject", "useproject", "False"), ("projectFileName", "projectfilename", ""), ("overrideProfiler", "overrideprofiler", "False"), ("profilerName", "profilername", ""),
                    ("profileRunMode", "profilerunmode", "Silent"), ("AQtimeVersion", "aqtimeversion", "0"), ("forceRunMode", "forcerunmode", "False"),
                ]),
                way("Debug", "debug"),
                file,
            ]
        }
        // How it was opened is not known in the new format: the program stays in the list, and what it had is said.
        _ => vec![],
    };
    let own = |name: &str, usual: &str| c.or(name, usual);
    el("config", &[
        ("nodeName", &c.text("node name")), ("autorunOnRecording", &own("autorunonrecording", "False")), ("enabled", &own("enabled", "True")), ("count", &own("count", "1")),
        ("useFeaturedRuntimeObject", &own("usefeaturedruntimeobject", "False")), ("userChangeName", &own("userchangename", "False")),
    ], vec![el("runModeParams", &[("activeRunMode", &active)], ways)])
}

/// What can happen, and what answers to it.
fn event_control(item: Old) -> El {
    let Some(c) = item.node("config") else { return el("config", &[], vec![]) };
    c.read(&["eventinfocount", "handlerinfocount"]);
    let some = |tag: &str, n: &Old, names: &[(&str, &str)]| names.iter().fold(el(tag, &[], vec![]), |e, (new, old)| e.with(*new, n.text(old)));
    let mut all: Vec<El> = c.numbered("event", "info").iter().map(|e| some("eventInfo", e, &[
        ("infoTLBVer", "info_tlbver"), ("infoGUID", "info_guid"), ("infoID", "info_id"), ("infoControlName", "info_controlname"), ("infoEventName", "info_eventname"), ("infoEventRealName", "info_eventrealname"), ("infoDescription", "info_description"),
    ])).collect();
    all.extend(c.numbered("handler", "info").iter().map(|h| some("handlerInfo", h, &[
        ("handlerName", "handler_name"), ("handlerMoniker", "handler_moniker"), ("handlerEventName", "handler_eventname"), ("handlerRealIID", "handler_realiid"), ("handlerRealDispID", "handler_realdispid"),
    ])));
    let top = some("config", &c, &[
        ("nodeName", "node name"), ("lastOpenedTLB", "lastopenedtlb"), ("generatedCLSID", "generatedclsid"), ("generatedTLBKey", "generatedtlbkey"), ("generatedEventsKey", "generatedeventskey"), ("generatedTLBDesc", "generatedtlbdesc"),
    ]);
    El { children: all, ..top }
}

const NO_KEY: &str = "{00000000-0000-0000-0000-000000000000}";

fn keyed(root: Old, old: &str, new: &str) -> El {
    el(new, &[("key", &root.node(old).map_or(String::new(), |n| n.text("key")))], vec![])
}

/// The version control of a suite or a project.
fn control(root: Old) -> El {
    let n = root.node("scc");
    n.and_then(|n| n.node("data"));
    el("scc", &[("key", &n.map_or(NO_KEY.into(), |n| n.or("key", NO_KEY))), ("name", &n.map_or(String::new(), |n| n.text("name")))], vec![el("data", &[], vec![])])
}

fn suite(root: Old, _: &mut dyn FnMut() -> String) -> P<El> {
    let items = root.node("test data");
    let all = items.and_then(|i| i.node("child list")).map_or(vec![], |l| l.list()).into_iter().map(|i| {
        el("testItem", &[("key", &i.text("key")), ("enabled", &i.or("enabled", "True")), ("timeout", &i.or("timeout", "0")), ("stopOnError", &i.or("stoponerror", "False")), ("description", &i.text("description"))], vec![])
    }).collect();
    let items = el("testItems", &[("key", &items.map_or(String::new(), |i| i.text("key")))], vec![el("children", &[], all)]);
    let parts = vec![children(root, named_child), items, variables(root), keyed(root, "analysis", "analysis"), control(root)];
    Ok(el("Root", &[("signature", &root.text("signature")), ("version", "15.0"), ("key", &root.text("key"))], parts))
}

fn project(root: Old, id: &mut dyn FnMut() -> String) -> P<El> {
    let items = root.node("test data");
    let all = items.and_then(|i| i.node("child list")).map_or(vec![], |l| test_items(l));
    let items = el("testItems", &[("key", &items.map_or(String::new(), |i| i.text("key"))), ("version", "14")], vec![el("children", &[], all)]);
    let language = root.node("config").map_or(String::new(), |c| c.text("language"));
    let parts = vec![
        children(root, typed_child), el("config", &[("language", &language)], vec![]), items, variables(root), settings(root), keyed(root, "analysis", "analysis"), control(root),
        issues(root.node("issue tracking").and_then(|i| i.prop("key")).unwrap_or_else(id)),
    ];
    Ok(el("Root", &[("signature", &root.text("signature")), ("version", "15.0")], parts))
}

/// The tracking of issues of a project, with the template that TestComplete puts in all of them.
fn issues(key: String) -> El {
    let field = |id: &str, name: &str| el("Field", &[("ItemId", id), ("AliasIsRequired", "True"), ("DBFieldNameIsRequired", "False"), ("Value", ""), ("DBFieldName", ""), ("Alias", name)], vec![]);
    let fields = el("Fields", &[], vec![field("{CEA1ED6A-65C1-4FD4-A786-C39AFF85BE56}", "Subject"), field("{D9C510A1-602E-4E75-83F9-F81FEE0A7983}", "Description")]);
    let template = el("Template", &[
        ("Id", "{1EB17ADF-E4EB-404D-97DC-AD758A1E8C1D}"), ("ConnectionId", NO_KEY),
        ("Description", "This template is used by TestComplete's Log subsystem to post test results to an issue-tracking system. You can also use it at your desire."),
        ("Name", "CreateWorkItem"), ("IsSystem", "True"), ("ItemTypeName", ""), ("ProjectName", ""), ("IsEditing", "False"), ("ItemId", ""),
    ], vec![fields]);
    el("issueTracking", &[("key", &key)], vec![el("Templates", &[], vec![template])])
}

/// The plan of a project, with what is inside each one.
fn test_items(list: Old) -> Vec<El> {
    list.list().into_iter().map(|i| {
        // The oldest ones only said whether it stops: then it was the project that did.
        let stops = |name: &str| match &*i.or(name, "3") {
            "True" => "1".to_string(),
            "False" => "0".into(),
            n => n.into(),
        };
        let parameters = i.node("test parameters").map_or(vec![], |p| p.list()).iter().enumerate().map(|(n, p)| {
            let e = el(&format!("param{n}"), &[("name", &p.text("name")), ("type", &p.text("type")), ("localVarName", &p.text("localvarname"))], vec![]);
            [("varType", "vartype"), ("value", "value")].into_iter().fold(e, |e, (new, old)| match p.prop(old) {
                Some(v) => e.with(new, v),
                None => e,
            })
        }).collect();
        let inside = i.node("child list").map_or(vec![], |l| test_items(l));
        let mut parts = vec![el("testParameters", &[], parameters)];
        // Where it runs is not said of a group.
        if i.or("group", "False") == "False" {
            parts.push(el("environments", &[("activeCloud", "CBT")], vec![]));
        }
        parts.push(el("children", &[], inside));
        el("testItem", &[
            ("name", &i.text("name")), ("key", &i.text("key")), ("group", &i.or("group", "False")), ("parallel", "False"), ("enabled", &i.or("enabled", "True")), ("load", "False"), ("testMoniker", &i.text("test moniker")),
            ("count", &i.or("count", "1")), ("timeout", &i.or("timeout", "0")), ("stopOnError", &stops("stoponerror")), ("stopOnException", &stops("stoponexception")), ("description", &i.text("description")), ("tmsData", ""), ("testCase", "True"), ("lnID", NO_KEY),
        ], parts)
    }).collect()
}

/// The types of the variables, that were a GUID.
const TYPES: [(&str, &str); 8] = [
    ("{123F0C0F-44B4-4BAF-B0E6-F3F89FD873B5}", "String"),
    ("{88422C25-DDF4-4EA1-B7CC-95779A023F5D}", "Integer"),
    ("{8562FD50-0B6E-489C-95A2-9C144116BD78}", "Double"),
    ("{D25FDC80-E78F-4209-88B6-6FE2B0771206}", "Boolean"),
    ("{4AD4881B-176C-4C96-8288-FBBB7E3D1FE3}", "Table"),
    ("{8ECBD24A-6DA1-4476-A473-EE3A52F06A83}", "DB Table"),
    ("{B06407F3-6641-45A9-9692-DDE5B231F2CD}", "Password"),
    ("{F38B9AD1-7B22-410F-95FC-6D9420FDE947}", "Object"),
];

/// The variables of a suite or a project.
fn variables(root: Old) -> El {
    let Some(v) = root.node("variables") else { return el("variables", &[], vec![]) };
    v.read(&["version"]);
    let all: Vec<El> = v.numbered("datav", "").iter().flat_map(|d| d.numbered("var", "")).map(|v| {
        let id = v.text("type");
        let kind = TYPES.iter().find(|t| t.0 == id).map_or(&*id, |t| t.1);
        let e = el("Variable", &[("Name", &v.text("name")), ("Type", kind), ("Local", &v.or("local", "False"))], vec![]);
        let e = match v.text("descr") {
            d if d.is_empty() => e,
            d => e.with("Descr", d),
        };
        El { children: vec![v.node("defvalue").map_or_else(|| el("DefValue", &[], vec![]), |d| value(d, kind))], ..e }
    }).collect();
    let e = el("variables", &[("key", &v.text("key"))], vec![]);
    if all.is_empty() { e } else { El { children: vec![el("data", &[("Version", "4")], vec![el("Items", &[], all)])], ..e } }
}

/// The value of a variable. An empty text is not written.
fn value(d: Old, kind: &str) -> El {
    let e = el("DefValue", &[], vec![]);
    if kind == "Table" {
        // Only what there is, whatever it says of its size. What is out of that size is not of the table, and is told.
        let size = |name: &str| d.text(name).parse::<usize>().unwrap_or(0);
        let (high, wide) = (size("rowcount"), size("columncount"));
        let (mut names, mut cells) = (BTreeMap::new(), BTreeMap::<usize, BTreeMap<usize, String>>::new());
        for p in d.n.children().filter(|c| c.has_tag_name("Prp")) {
            let name = p.attribute("name").unwrap_or("");
            let cell = || name.strip_prefix("item")?.split_once('_').and_then(|(c, r)| Some((c.parse::<usize>().ok()?, r.parse::<usize>().ok()?)));
            if let Some(c) = name.strip_prefix("columnname").and_then(|c| c.parse::<usize>().ok()).filter(|c| *c < wide) {
                names.insert(c, worth(p));
            } else if let Some((c, r)) = cell().filter(|(c, r)| *c < wide && *r < high) {
                cells.entry(r).or_default().insert(c, worth(p));
            } else {
                continue;
            }
            d.used.borrow_mut().insert(p.id());
        }
        let given = |name: &str, all: BTreeMap<usize, String>| all.into_iter().filter(|c| !c.1.is_empty()).map(|(c, v)| (format!("{name}{c}"), v)).collect::<Vec<_>>();
        let names = El { attributes: given("ColumnName", names), ..el("Columns", &[], vec![]) };
        let rows = cells.into_iter().filter_map(|(r, cells)| {
            let cells = given("Cell", cells);
            (!cells.is_empty()).then(|| El { attributes: [("No".to_string(), r.to_string())].into_iter().chain(cells).collect(), ..el("Row", &[], vec![]) })
        });
        return El { children: [names].into_iter().chain(rows).collect(), ..e.with("RowCount", d.or("rowcount", "0")).with("ColumnCount", d.or("columncount", "0")) };
    }
    // Those of a password are as `secrets` writes them, in hexadecimal also now.
    let text = if kind == "Password" { d.raw("strvalue").and_then(|p| p.attribute("value")).map(|v| v.trim().to_string()) } else { d.prop("strvalue") };
    let e = match text {
        Some(t) if !t.is_empty() => e.with("StrValue", t),
        _ => e,
    };
    [("IntValue", "intvalue"), ("FloatValue", "floatvalue"), ("BoolValue", "boolvalue")].into_iter().fold(e, |e, (new, old)| match d.prop(old) {
        Some(v) => e.with(new, v),
        None => e,
    })
}

/// What each setting of a project is called now. Some had a name, in small letters, and the others a GUID; a few had both, in different versions. They come from
/// what TestComplete 15.86 made of a project with another value in each one, and of those that it converted. The two `IdentificationAttribute` always came out with the same
/// value: the second one is only in the files that also have the other settings of `HybridMobile`.
const SETTINGS: [(&str, &str); 117] = [
    ("agopenapp_extendedsilverlightobjecttree", "AgOpenApp_ExtendedSilverlightObjectTree"),
    ("applicationhangingprocessfiltermode", "ApplicationHangingProcessFilterMode"),
    ("{320dc39d-83ed-4733-9344-e10cc4693b30}", "ApplicationHangingProcessFilterMode"),
    ("applicationhangingprocesslist", "ApplicationHangingProcessList"),
    ("{320dc39d-83ee-4733-9344-e10cc4693b30}", "ApplicationHangingProcessList"),
    ("applicationhangingtimeout", "ApplicationHangingTimeout"),
    ("{e32c2846-b9f1-41ba-9eae-2c0e7d074034}", "ApplicationHangingTimeout"),
    ("clrbridge_preferredapartmentmodel", "CLRBridge_PreferredApartmentModel"),
    ("{232d5ba8-24b9-48e2-a769-17c0897a12f5}", "CLRBridge_PreferredApartmentModel"),
    ("clrbridge_preferredarchitecture", "CLRBridge_PreferredArchitecture"),
    ("{2762ddba-cde5-4025-94b1-3ceebbbc0a5e}", "CLRBridge_PreferredArchitecture"),
    ("clrbridge_selectedcomponents", "CLRBridge_SelectedComponents"),
    ("{46632085-553c-435a-ba14-02a15f420d8e}", "CLRBridge_SelectedComponents"),
    ("countprocessesofallusers", "CountProcessesOfAllUsers"),
    ("{72988e6f-e45c-46dc-8519-41fc9ba096b9}", "CountProcessesOfAllUsers"),
    ("{1db8307d-fa4b-43e7-8e11-9f8f41abd7e9}", "DbgServices_Active"),
    ("{d80391d4-892f-4cec-865e-b7facb3fac84}", "DbgServices_DepthShown"),
    ("{a4d0b1b0-14da-4afa-8afc-e82d0400e7e9}", "DbgServices_EnableEvents"),
    ("{c32b04f8-59f6-4f95-8e50-12818e0decc7}", "DbgServices_Priority"),
    ("{3e8baa4f-ea09-4dd1-bd8e-da765c8cf39b}", "DbgServices_UseExtendedDebugger"),
    ("draggingdelay", "DraggingDelay"),
    ("{c66145d3-15cc-47d3-8cd1-6a5744640405}", "DraggingDelay"),
    ("{fe195f25-7dc0-457f-9336-71ed39243753}", "General_CurrentImageFormat"),
    ("{3fc03b2f-1b76-433d-86ae-20b18b2ca600}", "General_DisableDWMBeforeCapturingImage"),
    ("{f544bc81-7a86-4230-b1fc-1b685211a0b4}", "General_ImageFormat"),
    ("{6be019a2-a836-4b31-84d9-f9de78869d51}", "General_ObjectTreeModel"),
    ("{24db98d6-5ef8-47bf-977e-c2fd2c5f5fb3}", "General_ProjectLogLocation"),
    ("{3eadafe2-0cd4-4b1e-a2a9-b184e94fdcc7}", "General_UnitsEncoding"),
    ("javabridge_classes", "JavaBridge_Classes"),
    ("javabridge_classpaths", "JavaBridge_ClassPaths"),
    ("javafxopenapp_donotrecognizejavafxstageasawtcomponent", "JavaFXOpenApp_DoNotRecognizeJavaFXStageAsAWTComponent"),
    ("{20826b68-9d7f-4dbe-a6fb-093f2b63dc4a}", "JavaFXOpenApp_DoNotRecognizeJavaFXStageAsAWTComponent"),
    ("javafxopenapp_exposedcustomnodes", "JavaFXOpenApp_ExposedCustomNodes"),
    ("{27307e35-97b3-440e-b43e-ac21665ebc46}", "JavaFXOpenApp_ExposedCustomNodes"),
    ("javafxopenapp_nodebyclassnamefilters", "JavaFXOpenApp_NodeByClassNameFilters"),
    ("javaopenapp_donotrecognizechildswtasparent", "JavaOpenApp_DoNotRecognizeChildSWTAsParent"),
    ("{2ef9cef1-65be-4be8-a30c-711c83257583}", "JavaOpenApp_DoNotRecognizeChildSWTAsParent"),
    ("keypressingdelay", "KeyPressingDelay"),
    ("{9a7d3139-5f96-4992-8797-53ed99204933}", "KeyPressingDelay"),
    ("mousemovementdelay", "MouseMovementDelay"),
    ("{66c9cfbe-fd85-4fe1-9ff3-f18cfc0e5846}", "MouseMovementDelay"),
    ("objectmapping_objects", "ObjectMapping_Objects"),
    ("{85cd048a-29ff-4abf-95a6-b915aea2c10d}", "OpenApps_ActivateSystemProcesses"),
    ("{9273e75a-1d1d-4f5f-9421-28a4bd60d485}", "OpenApps_DbgAgent_AdvancedExceptionHandling"),
    ("{ce0b0b5b-f813-482e-bbec-6e12a96d3b83}", "OpenApps_DbgAgent_CombineClassDefinitions"),
    ("{ae3f26d8-a5bd-4172-9f50-f2b9d1d03611}", "OpenApps_DbgAgent_EnableDebugAgent"),
    ("{3fc2a7b4-f4af-4807-8d37-c3ee096dd330}", "OpenApps_DbgAgent_StringLengthLimit"),
    ("{3b76535b-58ad-456c-837e-091a5c480f6c}", "OpenApps_DbgAgent_UseStaticLibs"),
    ("{42651a7c-4287-4c91-ae26-98cbd2ea9355}", "OpenApps_EnableMultipleNamesForObjects"),
    ("{829bc6ca-56d1-46a4-89b9-e15802964005}", "OpenApps_FlashFlex_InstallFlashInjector"),
    ("{d852bfd9-d446-4748-906f-1fa580d41304}", "OpenApps_FlashFlex_TrustedLocations"),
    ("{6f8262ce-7343-484e-81b4-8f04ea5533b0}", "OpenApps_HybridMobile_AccessPolicy"),
    ("{1fef5dc6-5f46-4cca-a31e-7c325204900b}", "OpenApps_HybridMobile_DynamicIdentifiers"),
    ("{08e45c74-68e0-4e05-913f-298de287e8ff}", "OpenApps_HybridMobile_IdentificationAttribute"),
    ("{fb1caf99-7fa6-447c-b963-d862ca8bff89}", "OpenApps_MethodInvokeTimeout"),
    ("{47a56f4f-f2d3-4697-bec8-632b29d5a344}", "OpenApps_MSAA_ListOfAcceptedWindows"),
    ("{3baa9083-ae46-48ce-bff4-a656decf8e2f}", "OpenApps_MSAA_TreeModel"),
    ("{ef65967b-5d67-41d0-9e90-1e07d7ece759}", "OpenApps_PriorityOfObjects"),
    ("{890c6d5a-4706-498e-a6ea-ca765851bb97}", "OpenApps_ProcessFilter_ProcessFilterMode"),
    ("{94ace9b9-2204-49e3-89a5-87766c9a615e}", "OpenApps_ProcessFilter_ProcessList"),
    ("{239ae5e0-d898-415d-8ecb-ebeb31d3f66f}", "OpenApps_UIA_ListOfAcceptedWindows"),
    ("{0bd6ae2e-e5d9-4ad0-9bf3-2483d329b22a}", "OpenApps_UseNativeObjectNames"),
    ("{74cc9f3b-2e52-4b16-844a-9ee33532b51e}", "OpenApps_Web_AddCommentsForWaitMethod"),
    ("{40b91e08-d498-460e-b175-0e9fb75cb271}", "OpenApps_Web_CSSTransitionForPagePicture"),
    ("{db42ceab-bfc4-40db-9f48-9197d35fb5e2}", "OpenApps_Web_ObjIdentification_DynamicIdentifiers"),
    ("{95e3327a-7433-4a00-9257-6e9a4b4f1795}", "OpenApps_Web_ObjIdentification_IdentificationAttribute"),
    ("{e47a2931-ee5d-42d2-8cb7-3796de597aa1}", "OpenApps_Web_RecordTestedHost"),
    ("{323facda-38e8-4c1b-b22c-99e0ab90eadc}", "OpenApps_Web_TestedHost"),
    ("{abe9c069-5d2d-4fba-b1b0-ff96c0f0b1f6}", "OpenApps_Web_TreeModel"),
    ("{33c0a94e-7f58-493c-bccc-91685352f9b4}", "OpenApps_Web_URLProcessing_DynamicParameters"),
    ("{bc2725ab-c90d-4761-beb2-abace30fe554}", "OpenApps_Web_URLProcessing_IgnoreDynamicURLParameters"),
    ("{7a29e7ff-985c-4095-9eec-261b86f6ab0f}", "OpenApps_Web_UseCSSPixels"),
    ("{0787aa13-4c49-418a-a688-b23be9f226f4}", "OpenApps_Web_UseLegacyWebTestingFeatures"),
    ("{5b70169c-3929-4b5f-bc46-0fd984becf45}", "OpenApps_Web_VirtBrowsers_AdvancedMode"),
    ("{acff4ef1-2d8d-4a5b-a55f-6f64df82662b}", "OpenApps_Web_VirtBrowsers_AutoLaunchWhenRecording"),
    ("{7a4ee551-25fe-4c1a-8967-fa26b3c27ad7}", "OpenApps_Web_VirtBrowsers_List"),
    ("{542b9fa0-35ea-4c4d-bf0b-661005cb94e9}", "OpenApps_Web_WebPageLoadingTimeout"),
    ("{4fd668cc-c8c3-46b4-a220-8dde5cd7a39f}", "OpenApps_WPF_CompositeControls"),
    ("{596ca0d0-27cb-40d3-baa5-bc1cecff25ac}", "OpenApps_WPF_ItemsTemplates"),
    ("{98c6a210-59ef-4cd6-aa7e-b41953dec74a}", "OpenApps_WPF_SimplifiedWPFObjectTree"),
    ("{3a4f97b3-d3d3-41e5-be37-c419b02d488a}", "PerformanceCounters_List"),
    ("{a2568cc8-7e8e-42c5-a87d-b69684a1e616}", "Playback_ErrHandling_ShowErrorDialog"),
    ("{15c8845f-53e4-4045-9800-74766abc4b34}", "Playback_Log_AutosaveInterval"),
    ("{e3ac1830-9216-4dc9-ab7b-884f3b0e9a48}", "Playback_Log_EventCount"),
    ("{0cc2421a-8395-402e-b303-80ae4d4658a4}", "Playback_Log_PostImageOnError"),
    ("{a892b59c-ec27-4abb-8305-4f885c9bc8ca}", "Playback_ObjectSearchStrategy"),
    ("{d5773345-4407-4a8a-ace6-0f0a9c8787c8}", "Playback_OverlappingWindow_IgnoreOverlappingWindow"),
    ("{9eb8e8e6-d2f2-4a8a-adfb-492e8c0eafef}", "Playback_Runtime_AutoWaitTimeout"),
    ("{2044dc7f-423e-4668-8114-68d23ae97ad6}", "Playback_Runtime_DelayBetweenEvents"),
    ("{c8f95d39-4ac0-4855-9d60-6e7e3bd87b30}", "Playback_Runtime_DisableMouse"),
    ("{2fcb2eb2-336e-4fd4-96a3-8710a73addd8}", "Playback_Runtime_MinimizeBeforePlayback"),
    ("{0be15905-46a9-40d6-9be2-892ec4aabbd4}", "Playback_Runtime_UseCaseSensitiveParameters"),
    ("{3ae91bbd-f37d-40e6-b49d-d2f1ef68e285}", "Playback_StopOnError"),
    ("{c3267834-69e4-4cd8-b16a-b60a9bb8a3b4}", "Playback_StopOnObjectRecognitionError"),
    ("{90fd1116-f071-44c8-ab72-f1916c2b3a1b}", "Playback_StopOnWarning"),
    ("{0def6033-13d4-4335-97e9-cc6f1fc04342}", "Playback_UnexpectedWndHandling_ClickOnFocusedControl"),
    ("{6ba39d6a-88c9-49b1-a310-a31f46136dfb}", "Playback_UnexpectedWndHandling_IgnoreUnexpectedWindow"),
    ("{bf9b6482-cea1-4402-ba61-9702404f1f12}", "Playback_UnexpectedWndHandling_PressEnter"),
    ("{7e9d3e8b-dff5-4737-a877-e94b6b932bcd}", "Playback_UnexpectedWndHandling_PressEsc"),
    ("{e5242a20-9b70-4540-aefd-7012791d3284}", "Playback_UnexpectedWndHandling_SendCloseCommand"),
    ("{18fd096e-e6b8-4d3d-9619-71670fc81d48}", "Playback_UnexpectedWndHandling_StopExecution"),
    ("recording_testedappsonly", "Recording_TestedAppsOnly"),
    ("recreateactivexobjects", "RecreateActiveXObjects"),
    ("{68212718-cfea-4320-8073-f44291b0439f}", "RecreateActiveXObjects"),
    ("runstandaloneserver", "RunStandaloneServer"),
    ("standaloneserveradditionaloptions", "StandaloneServerAdditionalOptions"),
    ("standaloneserverport", "StandaloneServerPort"),
    ("textrecognizer_acceptedwindows", "TextRecognizer_AcceptedWindows"),
    ("{3eddd87d-14fb-46fb-9609-cede76c0ced7}", "Visualizer_AutoUpdate"),
    ("{1398b0be-92b7-4650-a467-751b8faab738}", "Visualizer_AutoUpdateMode"),
    ("{f7c29680-06bb-4f85-b0e3-c06ae2282a66}", "Visualizer_BindToSCC"),
    ("{ef07b18f-c1b0-489e-84ef-a6a0a578c45c}", "Visualizer_CaptureStyle"),
    ("{c371f52c-2f81-459b-8a40-380aaa4fb590}", "Visualizer_DeleteAll"),
    ("{a383ba1a-68cf-40ae-9fcd-b3e554e9add7}", "Visualizer_PlaybackCollectMode"),
    ("{949057fa-cbdc-4a23-bb7f-9a25dcae8729}", "Visualizer_RecordingCollectMode"),
    ("{be6d588c-bdc7-42e0-8bae-3e3d8b0f7e83}", "Visualizer_UseDuringPlayback"),
    ("{45ae3709-5569-4f74-bd85-c222c71981ed}", "Visualizer_UseDuringRecording"),
];

/// Two lists of controls of WPF that have always been empty, so that it is not known which one is each. With something inside they are not carried.
const UNSURE: [&str; 2] = ["{4fd668cc-c8c3-46b4-a220-8dde5cd7a39f}", "{596ca0d0-27cb-40d3-baa5-bc1cecff25ac}"];

/// Settings that TestComplete 15 does not have: it leaves them out.
const GONE: [&str; 11] = [
    "namemapping_storecodecompletion", "{150facd9-4be5-404d-9b8f-284c440db921}", "{2716afc8-3e47-47d1-bfd3-966f08dd206c}", "{8cc5f790-8781-4403-a643-ddd0409d65f0}", "{8cdf6f51-4292-4bb1-a80b-e64519846014}",
    "{514928df-4020-463c-9796-ef236d7831c5}", "{ce44e748-e2ab-42c5-ab4c-e03d244313c2}", "{df56dcea-130b-4d36-8893-5fdc090afb17}", "{af49d9d4-83cd-4bea-bf27-8d70d88ac840}", "{2971301b-8289-4528-893e-5b7e49c390bb}",
    "{7e5b17aa-9dc0-4fbf-8b73-7fee4c44a315}",
];

/// What TestComplete puts at the end of the list of objects that were not there, in its order.
const OBJECTS: [&str; 9] = ["NativeSlObject", "NativeWebObject", "NativeTextObject", "NativeChromeObject", "NativeFirefoxObject", "NativeJavaFXObject", "NativeSAPObject", "NativeQtObject", "NativeWebDriverObject"];

/// What is left out of the settings.
fn gone() -> String {
    t!("settings that TestComplete 15 does not have, or has in another way").into()
}

/// A setting, already with its name, as it is now; the error is what has to be said when it does not get to the new file.
fn kept(id: &str, mut e: El, all: &mut Vec<El>) -> P<()> {
    let name = e.get("name").unwrap_or("").to_string();
    let count = |e: &El, tag: &str| e.children.iter().find(|c| c.tag == tag).map_or(0, |c| c.children.len());
    // TestComplete does not take the lists that had other columns, and puts its own.
    if GONE.contains(&id) || name == "OpenApps_Web_VirtBrowsers_List" && count(&e, "columns") != 10 || name == "ObjectMapping_Objects" && count(&e, "columns") != 4 {
        return Err(gone());
    }
    if name.starts_with('{') || UNSURE.contains(&id) && count(&e, "data") > 0 || all.iter().any(|a| a.get("name") == Some(&name)) {
        return Err(e.get("value").map_or_else(|| format!("settings/{id}"), |v| format!("settings/{id} = {v}")));
    }
    // There was a third choice, that is now another setting.
    if name.starts_with("Visualizer_") && name.ends_with("CollectMode") && count(&e, "data") == 3 {
        if e.get("rowIndex") == Some("2") {
            e.set("rowIndex", "1");
            all.push(el("setting", &[("name", &name.replace("CollectMode", "CaptureProperties")), ("type", "1"), ("value", "True")], vec![]));
        }
        if let Some(d) = e.inside("data") {
            d.children.truncate(2);
            d.children[1].set("val0", "Capture images");
        }
    }
    all.push(e);
    Ok(())
}

/// The settings of a project: those that it has, by their name. TestComplete puts the ones that are missing when it opens it, with their defaults.
fn settings(root: Old) -> El {
    let Some(n) = root.node("settings") else { return el("settings", &[], vec![]) };
    n.read(&["settingsversion"]);
    let mut all: Vec<El> = vec![];
    for s in n.nodes() {
        let name = SETTINGS.iter().find(|k| k.0 == s.name()).map_or(s.name(), |k| k.1);
        if GONE.contains(&name) {
            s.swallow();
            root.told.borrow_mut().push(gone());
            continue;
        }
        // One that cannot be read stays for the list of what is lost.
        let Some(e) = setting(s, name) else { continue };
        s.swallow();
        if let Err(what) = kept(s.name(), e, &mut all) {
            root.told.borrow_mut().push(what);
        }
    }
    el("settings", &[("key", &n.text("key"))], arranged(all))
}

/// Nothing, when it says that it has more than what there is.
fn setting(s: Old, name: &str) -> Option<El> {
    let all: HashMap<&str, Node> = s.n.children().filter(|c| c.has_tag_name("Prp")).map(|c| (c.attribute("name").unwrap_or(""), c)).collect();
    let text = |name: &str| all.get(name).map(|p| worth(*p)).unwrap_or_default();
    let kind = text("type");
    let e = el("setting", &[("name", name), ("type", &kind)], vec![]);
    if kind != "6" {
        return Some(e.with("value", text("value")));
    }
    let number = |name: &str| text(name).parse::<usize>().unwrap_or(0);
    let (columns, rows) = (number("colcount"), number("rowcount"));
    if columns > all.len() || rows > all.len() || columns * rows > 1_000_000 {
        return None;
    }
    let heads = (0..columns).map(|c| el("column", &[("type", &text(&format!("col{c}type"))), ("enabled", &text(&format!("col{c}enabled")))], vec![])).collect();
    let data: Vec<El> = (0..rows).map(|r| (0..columns).fold(el("row", &[], vec![]), |e, c| e.with(format!("val{c}"), text(&format!("val{c}x{r}"))))).collect();
    Some(El { children: vec![el("columns", &[], heads), el("data", &[], data)], ..e.with("rowIndex", text("rowindex")).with("colIndex", text("colindex")) })
}

/// What is done when something fails: the choices, and their numbers.
fn on_error(chosen: &str) -> El {
    let column = |kind: &str| el("column", &[("type", kind), ("enabled", "True")], vec![]);
    let rows = [("Continue running", "0"), ("Stop project", "1"), ("Stop current item", "2"), ("Stop and rerun current item", "4")].map(|(t, n)| el("row", &[("val0", t), ("val1", n)], vec![]));
    el("setting", &[("name", ON_ERROR), ("type", "6"), ("rowIndex", chosen), ("colIndex", "1")], vec![el("columns", &[], vec![column("5"), column("2")]), el("data", &[], rows.into())])
}

const ON_ERROR: &str = "Playback_ErrHandling_OnError";

/// The settings in their order, with what has changed in some: new choices, and others with another text.
fn arranged(mut all: Vec<El>) -> Vec<El> {
    for s in &mut all {
        let name = s.get("name").unwrap_or("").to_string();
        if name == ON_ERROR {
            *s = on_error(s.get("rowIndex").unwrap_or("0"));
        }
        let Some(data) = s.inside("data") else { continue };
        for a in data.children.iter_mut().flat_map(|r| &mut r.attributes) {
            if name.starts_with("Playback_ErrHandling_") && a.1 == "Stop test item" {
                a.1 = "Stop current item".into();
            } else if name == "ZFJ_InstanceType" {
                a.1 = a.1.replace("Zephyr for Jira", "Zephyr Squad");
            }
        }
        if name == "OpenApps_PriorityOfObjects" {
            data.children.retain(|r| r.get("val0") != Some("Unknown"));
            let missing: Vec<_> = OBJECTS.iter().filter(|o| data.children.iter().all(|r| r.get("val0") != Some(o))).collect();
            if !missing.is_empty() {
                data.children.extend(missing.into_iter().map(|o| el("row", &[("val0", o)], vec![])));
                let last = (data.children.len() - 1).to_string();
                s.set("rowIndex", &last);
            }
        }
    }
    // Before that choice there was only whether it stops.
    if all.iter().all(|s| s.get("name") != Some(ON_ERROR)) {
        let stops = all.iter().find(|s| s.get("name") == Some(STOP_ON_ERROR)).map(|s| s.get("value") == Some("True"));
        all.extend(stops.map(|s| on_error(if s { "1" } else { "0" })));
    }
    all.sort_by_key(|s| s.get("name").unwrap_or("").to_lowercase());
    all.insert(0, el("settingsVersion", &[("value", "15.86")], vec![]));
    all
}

const STOP_ON_ERROR: &str = "Playback_StopOnError";

/// A file of TestComplete 12 or 14, that only needs to be brought up to date. What is not known in it is copied as it is.
fn update(path: &Path, text: &str) -> P<Option<Made>> {
    let extension = extension(path);
    let wanted = match &*extension {
        "pjs" | "mds" | "tckdt" | "tcstores" | "tcfiles" | "tcregions" | "tcobjects" | "tctbls" | "tcdb" | "tcxmls" => "15.0",
        "tcscript" => "11.40",
        "tctas" | "tcax" => "1400",
        _ => return Ok(None),
    };
    let xml = Document::parse(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    shallow(&xml)?;
    let n = xml.root_element();
    let number = |v: Option<&str>| v.and_then(|v| v.parse::<f64>().ok());
    // That of the scripts did not change with its format.
    let older = number(n.attribute("version")).is_some_and(|v| v < number(Some(wanted)).unwrap_or(0.0)) || n.children().any(|c| c.has_tag_name("folders"));
    if !n.has_tag_name("Root") || !older {
        return Ok(None);
    }
    let (mut root, mut lost) = (El::of(n)?, vec![]);
    root.set("version", wanted);
    if wanted == "1400" {
        root.drop(&["type"]);
        root.inside("children").into_iter().flat_map(|c| &mut c.children).for_each(|c| c.drop(&["type", "typeId"]));
        if root.pull("folders").is_some_and(|f| !f.children.is_empty()) {
            lost.push("folders".into());
        }
        return Ok(Some(Made { text: root.whole(), lost, unproven: false }));
    }
    let typed = ["mds", "tcstores"].contains(&&*extension);
    let folders = root.pull("folders");
    if let Some(list) = root.inside("children") {
        list.children.iter_mut().for_each(|c| listed_now(c, typed, &mut lost));
        let mut first = folders.map_or(vec![], |f| f.children.into_iter().map(|f| folder_now(f, &mut list.children, &mut lost)).collect());
        first.append(&mut list.children);
        list.children = first;
    }
    // What a program of apart had here is not kept any more.
    if root.pull("extender").is_some_and(|e| !e.children.is_empty()) {
        lost.push("extender".into());
    }
    if let Some(v) = root.inside("variables") {
        let none = v.children.iter().all(|d| d.children.iter().all(|i| i.children.is_empty()));
        if none {
            v.children.clear();
        }
        for d in &mut v.children {
            match d.get("Version") {
                Some("3") => d.set("Version", "4"),
                Some("4") => continue,
                v => return Err(tf!("its variables are of a version that is not known: {}", v.unwrap_or(""))),
            }
            d.children.iter_mut().flat_map(|i| &mut i.children).for_each(|v| typed_now(v, &mut lost));
        }
    }
    let mut stops = false;
    if let Some(s) = root.inside("settings") {
        let mut all = vec![];
        for mut e in std::mem::take(&mut s.children) {
            if e.tag != "setting" {
                lost.extend((e.tag != "settingsVersion").then(|| format!("settings/{}", e.tag)));
                continue;
            }
            let id = e.get("name").unwrap_or("").to_lowercase();
            if let Some((_, name)) = SETTINGS.iter().find(|k| k.0 == id) {
                e.set("name", name);
            }
            lost.extend(kept(&id, e, &mut all).err());
        }
        s.children = arranged(all);
        stops = s.children.iter().any(|s| s.get("name") == Some(STOP_ON_ERROR) && s.get("value") == Some("True"));
    }
    if extension == "mds" {
        if let Some(items) = root.inside("testItems") {
            // In those of 12 what the project says was also 2.
            let project = items.get("version").is_none() && stops;
            items.set("version", "14");
            items.children.iter_mut().flat_map(|c| &mut c.children).for_each(|i| item_now(i, project));
        }
    }
    Ok(Some(Made { text: root.whole(), lost, unproven: false }))
}

/// An item of a list: its path was inside of it, and it said what it is also where all of them are the same.
fn listed_now(c: &mut El, typed: bool, lost: &mut Vec<String>) {
    if c.tag == "folder" {
        return c.children.iter_mut().for_each(|c| listed_now(c, typed, lost));
    }
    if !typed {
        c.drop(&["type", "typeId", "pluginName"]);
    }
    for d in c.children.iter_mut().filter(|d| d.tag == "data" && d.get("signature").is_some()) {
        d.set("version", "15.0");
    }
    if let Some(path) = c.inside("data").and_then(|d| d.get("path")).map(String::from) {
        if let Some(mut d) = c.pull("data") {
            d.drop(&["path"]);
            lost.extend(d.attributes.iter().map(|a| format!("children/*/data/{}", a.0)).chain(d.children.iter().map(|e| format!("children/*/data/{}", e.tag))));
        }
        c.set("path", &path);
    }
}

/// A folder of a list, with what it says by its key.
fn folder_now(mut f: El, rest: &mut Vec<El>, lost: &mut Vec<String>) -> El {
    lost.extend(f.attributes.iter().filter(|a| !["caption", "moniker"].contains(&&*a.0) && !a.1.is_empty() && !(a.0 == "description" && a.1 == USUAL)).map(|a| format!("folders/*/{}", a.0)));
    let mut inside: Vec<El> = f.pull("folders").map_or(vec![], |i| i.children).into_iter().map(|i| folder_now(i, rest, lost)).collect();
    for r in f.pull("references").map_or(vec![], |r| r.children) {
        let at = rest.iter().position(|c| c.get("key").is_some() && c.get("key") == r.get("key"));
        match at {
            Some(i) => inside.push(rest.remove(i)),
            None => lost.push("folders/*/references/*".into()),
        }
    }
    let folder = el("folder", &[("name", f.get("caption").unwrap_or(""))], inside);
    match f.get("moniker") {
        Some(m) if !m.is_empty() => folder.with("moniker", m),
        _ => folder,
    }
}

/// An entry of the plan, with what the later versions say of it.
fn item_now(i: &mut El, project: bool) {
    const ALL: [(&str, &str); 15] = [
        ("name", ""), ("key", ""), ("group", "False"), ("parallel", "False"), ("enabled", "True"), ("load", "False"), ("testMoniker", ""), ("count", "1"), ("timeout", "0"), ("stopOnError", "3"),
        ("stopOnException", "2"), ("description", ""), ("tmsData", ""), ("testCase", "True"), ("lnID", NO_KEY),
    ];
    if project && i.get("stopOnError") == Some("2") {
        i.set("stopOnError", "3");
    }
    let had = std::mem::take(&mut i.attributes);
    i.attributes = ALL.iter().map(|(n, usual)| (n.to_string(), had.iter().find(|a| a.0 == *n).map_or(usual.to_string(), |a| a.1.clone()))).collect();
    i.attributes.extend(had.into_iter().filter(|a| ALL.iter().all(|n| n.0 != a.0)));
    if i.inside("environments").is_none() && i.get("group") != Some("True") {
        let at = i.children.iter().position(|c| c.tag == "testParameters").map_or(0, |p| p + 1);
        i.children.insert(at, el("environments", &[("activeCloud", "CBT")], vec![]));
    }
    i.children.iter_mut().filter(|c| c.tag == "children").flat_map(|c| &mut c.children).for_each(|i| item_now(i, project));
}

/// A variable with its type by its name. Its texts were in hexadecimal.
fn typed_now(v: &mut El, lost: &mut Vec<String>) {
    let kind = v.get("Type").unwrap_or("").to_string();
    let Some((_, name)) = TYPES.iter().find(|t| t.0 == kind) else {
        if kind.starts_with('{') {
            lost.push(tf!("Variables/Type {}, that stays as it was", kind));
        }
        return;
    };
    v.set("Type", name);
    if !["String", "Table"].contains(name) {
        return;
    }
    fn texts(e: &mut El) {
        e.attributes.retain_mut(|a| {
            if is_text(&a.0) {
                a.1 = decode_hex(&a.1).unwrap_or_else(|| std::mem::take(&mut a.1));
            }
            !is_text(&a.0) || !a.1.is_empty()
        });
        e.children.iter_mut().for_each(texts);
    }
    v.children.iter_mut().for_each(texts);
}

/// The attributes of the value of a variable that were in hexadecimal.
fn is_text(name: &str) -> bool {
    name == "StrValue" || name.strip_prefix("Cell").is_some_and(|c| c.parse::<usize>().is_ok())
}

/// A keyword test of the last versions: it was already as now, but for a few things, so they are the only ones that change.
fn test(text: &str, id: &mut dyn FnMut() -> String) -> P<Option<Made>> {
    let body = text.trim_start_matches('\u{feff}');
    let xml = Document::parse(body).map_err(|e| e.to_string())?;
    shallow(&xml)?;
    let root = xml.root_element();
    // The ones of 11 and before say it with capitals.
    let said = |a: &str, old: &str| root.attribute_node(old).or_else(|| root.attribute_node(a));
    let (Some(signature), Some(version)) = (said("signature", "Signature"), said("version", "Version")) else { return Ok(None) };
    if version.value().parse::<f64>().is_ok_and(|v| v >= 15.0) {
        return Ok(None);
    }
    let child = |n: Node, tag: &str| n.children().find(|c| c.has_tag_name(tag)).map(|c| c.id()).and_then(|i| xml.get_node(i));
    let mut lost = vec![];
    let mut edits = vec![
        Edit { range: signature.range(), text: format!("signature=\"{}\"", escape(signature.value())) },
        Edit { range: version.range(), text: "version=\"15.0\"".into() },
    ];
    if let Some(end) = body.starts_with("<?xml").then(|| body.find("?>")).flatten() {
        edits.push(Edit { range: 0..end + 2, text: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".into() });
    }
    // Those of the first versions did not have a key.
    for tag in ["TestData", "Parameters"] {
        if let Some(n) = child(root, tag).filter(|n| !n.has_attribute("Key")) {
            let at = n.attribute_node("Description").map_or(n.range().start + 1 + tag.len(), |a| a.range().end);
            edits.push(Edit { range: at..at, text: format!(" Key=\"{}\"", id()) });
        }
    }
    // The pictures go by their name.
    if let Some(pictures) = ["TestData", "Data", "Extenders", "NodeBitmaps"].iter().try_fold(root, |n, tag| child(n, tag)) {
        let all: Vec<Node> = pictures.children().filter(|c| c.has_tag_name("Bitmap")).collect();
        let mut sorted = all.clone();
        sorted.sort_by_key(|b| in_order(b.attribute("Name").unwrap_or("")));
        edits.extend(all.iter().zip(&sorted).filter(|(a, b)| a != b).map(|(a, b)| Edit { range: a.range(), text: body[b.range()].into() }));
    }
    if let Some(v) = child(root, "Variables") {
        let all: Vec<Node> = v.descendants().filter(|n| n.has_tag_name("Variable")).collect();
        if all.is_empty() {
            // With its line, when there is nothing else in it.
            let (start, end) = (v.range().start, v.range().end);
            let line = body[..start].rfind('\n').map_or(0, |i| i + 1);
            let next = body[end..].find('\n').map_or(body.len(), |i| end + i + 1);
            let alone = body[line..start].trim().is_empty() && body[end..next].trim().is_empty();
            edits.push(Edit { range: if alone { line..next } else { start..end }, text: String::new() });
        } else if v.attribute("Version") == Some("3") {
            edits.extend(v.attribute_node("Version").map(|a| Edit { range: a.range_value(), text: "4".into() }));
            for n in all {
                typed(n, &mut edits, &mut lost);
            }
        } else if v.attribute("Version") != Some("4") {
            return Err(tf!("its variables are of a version that is not known: {}", v.attribute("Version").unwrap_or("")));
        }
    }
    edits.sort_by_key(|e| (e.range.start, e.range.end));
    if edits.windows(2).any(|w| w[0].range.end > w[1].range.start) {
        return Err(t!("it does not have the form of a keyword test").into());
    }
    let text = splice(body, edits).0.replace("\r\n", "\n").replace('\n', "\r\n");
    Document::parse(&text).map_err(|e| e.to_string())?;
    Ok(Some(Made { text, lost, unproven: false }))
}

/// A variable with its type by its name. Its texts were in hexadecimal.
fn typed(n: Node, edits: &mut Vec<Edit>, lost: &mut Vec<String>) {
    let Some(kind) = n.attribute_node("Type") else { return };
    let Some((_, name)) = TYPES.iter().find(|t| t.0 == kind.value()) else {
        if kind.value().starts_with('{') {
            lost.push(tf!("Variables/Type {}, that stays as it was", kind.value()));
        }
        return;
    };
    edits.push(Edit { range: kind.range_value(), text: name.to_string() });
    if !["String", "Table"].contains(name) {
        return;
    }
    for a in n.descendants().skip(1).flat_map(|d| d.attributes()) {
        if !is_text(a.name()) {
            continue;
        }
        match decode_hex(a.value()) {
            Some(t) => edits.push(Edit { range: a.range_value(), text: escape(&t) }),
            // An empty one is not written.
            None if a.value().trim().is_empty() => edits.push(Edit { range: a.range().start - 1..a.range().end, text: String::new() }),
            None => {}
        }
    }
}
