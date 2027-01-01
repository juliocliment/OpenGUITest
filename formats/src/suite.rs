//! Suites (`.pjs`) and projects (`.mds`): what they contain and the files behind each part.

use crate::around::around;
use crate::keyword::{self, Declared, Field, Format};
use crate::properties::{self, Property};
use crate::xml::{Doc, Edit};
use roxmltree::Node;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Suite {
    pub path: PathBuf,
    pub name: String,
    /// Those that its projects share.
    pub variables: Vec<Declared>,
    pub projects: Vec<Project>,
    /// Projects that have each keyword test, among all those next to the suite, and the key of the test in each one.
    pub listings: BTreeMap<PathBuf, Vec<Listing>>,
    /// Project of each list of tests.
    pub owners: BTreeMap<PathBuf, PathBuf>,
}

/// What a list of a project has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListKind {
    Keywords,
    Scripts,
    Tables,
}

#[derive(Clone)]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
    /// That of its scripts and of the code of its tests. Nothing is DelphiScript.
    pub language: Option<crate::languages::Language>,
    pub enabled: bool,
    /// Where the suite says it.
    pub enabled_field: Option<Field>,
    /// Whether the suite stops when it fails, for TestComplete.
    pub stops_field: Option<Field>,
    /// Its longest time in the suite, in minutes.
    pub limit_field: Option<Field>,
    /// What the suite says of it.
    pub note_field: Option<Field>,
    pub items: Vec<TestItem>,
    pub variables: Vec<Declared>,
    pub properties: Vec<Property>,
    pub keywords: Vec<Listed>,
    pub scripts: Vec<Listed>,
    pub tables: Vec<Listed>,
    /// Name mapping files.
    pub maps: Vec<PathBuf>,
    /// What is only shown: applications, events, and the other stores.
    pub extras: Vec<Extra>,
    /// Files with the lists of what it has.
    pub lists: Vec<(ListKind, PathBuf)>,
    /// What could not be read.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExtraKind {
    /// Programs that the tests open by their name.
    Apps,
    Events,
    Regions,
    Files,
    /// XML documents to compare others with.
    Xml,
    /// Rows of databases, see `dbtable`.
    Db,
    /// Controls with their properties, see `objects`.
    Objects,
    /// Files with scenarios, see `gherkin`.
    Scenarios,
    /// Sets of pictures of controls, see `images`.
    Images,
}

/// A part of a project that is shown as it is.
#[derive(Clone)]
pub struct Extra {
    pub kind: ExtraKind,
    pub path: PathBuf,
    pub entries: Vec<Entry>,
}

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    /// Of a program or a picture: see `apps` and `regions`.
    pub fields: Vec<Field>,
    /// Of a program: its folder and its file, together.
    pub whole: Option<Field>,
    /// File that it keeps.
    pub file: Option<PathBuf>,
    /// Of a program: whether it is opened with all the others.
    pub launch: bool,
    /// How a program is opened: `apps::SIMPLE` or another way.
    pub mode: String,
    /// Of a set of the image repository: the names of its controls.
    pub inside: Vec<String>,
}

/// A file listed in a `.tcKDT`, a `.tcScript` or a `.tcTbls`.
#[derive(Debug, Clone)]
pub struct Listed {
    pub name: String,
    pub key: String,
    pub path: PathBuf,
    /// Folders that it is in, from the outside: they only exist in the list.
    pub folder: Vec<String>,
}

/// A project that has a keyword test, and how it calls it.
#[derive(Clone)]
pub struct Listing {
    pub project: PathBuf,
    pub key: String,
    pub name: String,
}

/// An entry of the list of tests of a project.
#[derive(Clone)]
pub struct TestItem {
    pub name: String,
    /// Identifier of the entry in the file.
    pub key: String,
    pub group: bool,
    /// Times that it runs.
    pub count: u32,
    /// The same, what is done when it fails and its description, to change them.
    pub times: Option<Field>,
    pub failing: Option<Field>,
    pub note: Option<Field>,
    /// TestComplete takes it for a test case, unless it is told not to.
    pub case: bool,
    /// Its longest time, in minutes; 0, without it.
    pub timeout: u64,
    pub limit: Option<Field>,
    /// Test it runs, as TestComplete writes it.
    pub moniker: String,
    pub label: Option<Field>,
    pub enabled: Option<Field>,
    /// What to do when it fails, as a position in the choices of «On error» of its project; 3 is what the project says.
    pub on_error: Option<u32>,
    /// The same, when a script or a step breaks; 2, only that test ends.
    pub on_exception: u32,
    pub description: String,
    pub parameters: Vec<Field>,
    pub children: Vec<TestItem>,
}

pub enum Target<'a> {
    Keyword(&'a Listed),
    Routine(&'a Listed, &'a str),
    /// All those that fit a tag; without it, those of the expression of its parameter.
    Tags(&'a str),
    /// A file with scenarios, by its name, and one of them; without it, all of them.
    Scenarios(&'a str, Option<&'a str>),
}

impl TestItem {
    /// The tags or the expression with which it chooses its tests, when it does; nothing if a variable gives them.
    pub fn tags(&self) -> Option<&str> {
        let tag = crate::tags::of_entry(&self.moniker)?;
        if !tag.is_empty() {
            return Some(tag);
        }
        let given = self.parameters.iter().find(|f| f.name.eq_ignore_ascii_case(crate::tags::EXPRESSION));
        given.map_or(Some(""), |f| (f.format != Format::Variable).then_some(&f.value))
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.as_ref().is_some_and(|f| f.value == "True")
    }
}

fn child<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(tag))
}

pub(crate) fn resolve(base: &Path, relative: &str) -> PathBuf {
    // TestComplete writes the whole path of what is in another disk.
    if Path::new(relative).is_absolute() {
        return std::path::absolute(relative).unwrap_or_else(|_| relative.into());
    }
    let mut out = base.parent().unwrap_or(Path::new("")).to_path_buf();
    for part in relative.split(['\\', '/']) {
        match part {
            "." | "" => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    out
}

/// The same file can be written with different capitals.
pub fn file_id(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().to_lowercase())
}

fn stem(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into()
}

pub fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

/// Files of a list, as it is in the disk.
pub fn listed(path: &Path) -> Result<Vec<Listed>, String> {
    Ok(list_of(&Doc::open(path)?))
}

fn folders(n: Node) -> Vec<String> {
    let mut out: Vec<String> = n.ancestors().filter(|a| a.has_tag_name("folder")).filter_map(|a| a.attribute("name")).map(Into::into).collect();
    out.reverse();
    out
}

fn extra(kind: ExtraKind, path: &Path) -> Result<Extra, String> {
    Ok(Extra { kind, path: path.into(), entries: extra_entries(kind, &Doc::open(path)?) })
}

/// What there is in one of the parts that are not lists of files.
pub fn extra_entries(kind: ExtraKind, doc: &Doc) -> Vec<Entry> {
    let path = &doc.path;
    if kind == ExtraKind::Scenarios {
        let all = crate::gherkin::listed(path, doc.text()).unwrap_or_default();
        return all.into_iter().map(|(name, file)| Entry { name, fields: vec![], whole: None, file: Some(file), launch: false, inside: vec![], mode: String::new() }).collect();
    }
    if kind == ExtraKind::Images {
        return crate::images::sets(doc).into_iter().map(|(name, file)| {
            let inside = Doc::open(&file).map(|d| crate::images::items(&d)).unwrap_or_default().into_iter().map(|i| i.name).collect();
            Entry { name, fields: vec![], whole: None, file: Some(file), launch: false, inside, mode: String::new() }
        }).collect();
    }
    if kind == ExtraKind::Events {
        return crate::events::names(&crate::events::of(doc)).into_iter().map(|name| Entry { name, fields: vec![], whole: None, file: None, launch: false, inside: vec![], mode: String::new() }).collect();
    }
    doc.read(|root, offset| {
        child(root, "children").into_iter().flat_map(|c| c.children()).filter(|n| n.has_tag_name("child")).filter_map(|n| match kind {
            ExtraKind::Apps => {
                let fields = crate::apps::fields(n, offset)?;
                Some(Entry { name: fields[crate::apps::NAME].value.clone(), whole: Some(crate::apps::whole(&fields)), fields, file: None, launch: crate::apps::launched(n), inside: vec![], mode: crate::apps::mode(n) })
            }
            // They are read below.
            ExtraKind::Events | ExtraKind::Scenarios | ExtraKind::Images => None,
            ExtraKind::Xml | ExtraKind::Db => {
                let fields = crate::keyword::Field::attribute(n, offset, "name", "name", crate::keyword::Format::Text).into_iter().collect();
                Some(Entry { name: n.attribute("name")?.into(), fields, whole: None, file: Some(resolve(path, n.attribute("path")?)), launch: false, inside: vec![], mode: String::new() })
            }
            ExtraKind::Regions | ExtraKind::Files | ExtraKind::Objects => {
                let file = child(n, "data").and_then(|d| d.attribute("FileName")).map(|f| resolve(path, f));
                let fields = crate::regions::fields(n, offset).unwrap_or_default();
                Some(Entry { name: n.attribute("name")?.into(), fields, whole: None, file, launch: false, inside: vec![], mode: String::new() })
            }
        }).collect()
    })
}

/// Where the path of an item is: in itself or, as TestComplete 11 wrote it, in its `data`.
pub(crate) fn placed<'a, 'b>(n: Node<'a, 'b>) -> Node<'a, 'b> {
    if n.has_attribute("path") { n } else { child(n, "data").filter(|d| d.has_attribute("path")).unwrap_or(n) }
}

/// Files of a list.
pub fn list_of(doc: &Doc) -> Vec<Listed> {
    doc.read(|root, _| {
        root.descendants().filter(|n| n.has_tag_name("child")).filter_map(|n| {
            Some(Listed { name: n.attribute("name")?.into(), key: n.attribute("key")?.to_uppercase(), path: resolve(&doc.path, placed(n).attribute("path")?), folder: folders(n) })
        }).collect()
    })
}

impl Suite {
    /// Names of the projects that have a test.
    pub fn users(&self, test: &Path) -> Vec<String> {
        let mut out: Vec<String> = self.listings.get(&file_id(test)).into_iter().flatten().map(|l| stem(&l.project)).collect();
        out.dedup();
        out
    }

    pub fn load(path: &Path) -> Result<Suite, String> {
        let mut suite = Suite { path: path.into(), name: stem(path), variables: vec![], projects: vec![], listings: BTreeMap::new(), owners: BTreeMap::new() };
        (suite.listings, suite.owners) = listings(path);
        suite.arrange(&Doc::open(path)?);
        Ok(suite)
    }

    /// Puts the projects as the file of the suite says now. Those already read are not read again.
    pub fn arrange(&mut self, doc: &Doc) {
        self.variables = variables(doc);
        let order = order(doc);
        let mut known = std::mem::take(&mut self.projects);
        for Placed { path: file, enabled: field, stops, limit, note, .. } in order {
            let enabled = field.as_ref().is_some_and(|f| f.value == "True");
            let mut p = match known.iter().position(|p| file_id(&p.path) == file_id(&file)) {
                Some(i) => known.swap_remove(i),
                None => Project::load(&file, enabled),
            };
            (p.enabled, p.enabled_field, p.stops_field, p.limit_field, p.note_field) = (enabled, field, stops, limit, note);
            self.projects.push(p);
        }
    }

    /// Reads again a list of a project that has changed.
    /// The list of keyword tests, or of scripts, of a project, when it is another one or it has gone.
    pub fn put_list(&mut self, project: usize, kind: ListKind, list: Option<(Vec<Listed>, PathBuf)>) {
        let p = &mut self.projects[project];
        if p.list(kind).map(|l| file_id(l)) == list.as_ref().map(|l| file_id(&l.1)) {
            return;
        }
        p.lists.retain(|l| l.0 != kind);
        let (files, path) = list.map_or((vec![], None), |l| (l.0, Some(l.1)));
        p.lists.extend(path.map(|l| (kind, l)));
        if kind == ListKind::Scripts {
            return p.scripts = files;
        }
        p.keywords = files.clone();
        let own = p.path.clone();
        self.listings.values_mut().for_each(|l| l.retain(|l| l.project != own));
        for t in files {
            self.listings.entry(file_id(&t.path)).or_default().push(Listing { project: own.clone(), key: t.key, name: t.name });
        }
    }

    pub fn relist(&mut self, doc: &Doc) {
        let id = file_id(&doc.path);
        let tests = list_of(doc);
        let kind = |p: &Project| p.lists.iter().find(|(_, l)| file_id(l) == id).map(|l| l.0);
        let mut owner = None;
        for p in &mut self.projects {
            match kind(p) {
                Some(ListKind::Keywords) => {
                    p.keywords = tests.clone();
                    owner = Some(p.path.clone());
                }
                Some(ListKind::Scripts) => p.scripts = tests.clone(),
                Some(ListKind::Tables) => p.tables = tests.clone(),
                None => {}
            }
        }
        // Also the lists of projects that are not in the suite.
        let Some(project) = owner.or_else(|| self.owners.get(&id).cloned()) else { return };
        for l in self.listings.values_mut() {
            l.retain(|l| l.project != project);
        }
        for t in tests {
            self.listings.entry(file_id(&t.path)).or_default().push(Listing { project: project.clone(), key: t.key, name: t.name });
        }
        self.listings.retain(|_, l| !l.is_empty());
    }
}

/// A project in the list of a suite.
pub struct Placed {
    pub path: PathBuf,
    /// Where the file says whether it runs, and whether the suite stops when it fails.
    pub enabled: Option<Field>,
    pub stops: Option<Field>,
    /// Its longest time, in minutes; 0, without it.
    pub timeout: u64,
    pub limit: Option<Field>,
    pub description: String,
    pub note: Option<Field>,
}

/// `timeout` of an entry: the longest that it can take.
fn minutes(n: Node) -> u64 {
    n.attribute("timeout").and_then(|t| t.parse().ok()).unwrap_or(0)
}

/// Projects of a suite in the order they run.
pub fn order(doc: &Doc) -> Vec<Placed> {
    doc.read(|root, offset| {
        let files: HashMap<&str, PathBuf> = child(root, "children").into_iter().flat_map(|c| c.descendants())
            // They may be inside folders of the suite.
            .filter(|c| c.has_tag_name("child")).filter_map(|c| Some((c.attribute("key")?, resolve(&doc.path, placed(c).attribute("path")?)))).collect();
        root.descendants().filter(|n| n.has_tag_name("testItem")).filter_map(|n| {
            let field = |name: &str| Field::attribute(n, offset, name, name, Format::Bool);
            Some(Placed { path: files.get(n.attribute("key")?)?.clone(), enabled: field("enabled"), stops: field("stopOnError"), timeout: minutes(n), limit: Field::attribute(n, offset, "timeout", "timeout", Format::Int), description: n.attribute("description").unwrap_or("").into(), note: Field::attribute(n, offset, "description", "description", Format::Text) })
        }).collect()
    })
}

/// The lists of tests, scripts and tables of a project, without reading the rest of it.
pub fn lists_of(project: &Path) -> Vec<(ListKind, PathBuf)> {
    let kind = |f: &Path| [("tcKDT", ListKind::Keywords), ("tcScript", ListKind::Scripts), ("tcTbls", ListKind::Tables)].into_iter().find(|k| has_extension(f, k.0)).map(|k| k.1);
    parts(project).unwrap_or_default().into_iter().flat_map(|part| {
        if has_extension(&part, "tcStores") {
            return listed(&part).unwrap_or_default().into_iter().filter(|l| has_extension(&l.path, "tcTbls")).map(|l| (ListKind::Tables, l.path)).collect::<Vec<_>>();
        }
        kind(&part).filter(|k| *k != ListKind::Tables).map(|k| (k, part)).into_iter().collect()
    }).collect()
}

/// All the files that a project names, those of its lists and what they have, without the programs that it opens.
pub fn files_of(project: &Path) -> Vec<PathBuf> {
    let (mut out, mut pending): (Vec<PathBuf>, Vec<PathBuf>) = (vec![], vec![project.into()]);
    while let Some(f) = pending.pop() {
        let is = |e: &[&str]| e.iter().any(|e| has_extension(&f, e));
        let inside: Vec<PathBuf> = if is(&["mds", "tcKDT", "tcScript", "tcStores", "tcTbls"]) {
            listed(&f).unwrap_or_default().into_iter().map(|l| l.path).collect()
        } else {
            let kind = [("tcRegions", ExtraKind::Regions), ("tcFiles", ExtraKind::Files), ("tcXmls", ExtraKind::Xml), ("tcDB", ExtraKind::Db), ("tcObjects", ExtraKind::Objects), ("tcTestCases", ExtraKind::Scenarios), ("tcIR", ExtraKind::Images)].into_iter().find(|k| has_extension(&f, k.0));
            let Some((_, kind)) = kind else { continue };
            let entries = Doc::open(&f).map(|d| extra_entries(kind, &d)).unwrap_or_default();
            entries.into_iter().filter_map(|e| e.file).flat_map(|f| match kind {
                ExtraKind::Xml => vec![crate::xmls::document(&f), f],
                ExtraKind::Db => vec![crate::dbtable::data(&f), f],
                ExtraKind::Images => Doc::open(&f).map(|d| crate::images::items(&d)).unwrap_or_default().into_iter().flat_map(|i| i.looks).map(|l| l.file).chain([f]).collect(),
                _ => vec![f],
            }).collect()
        };
        for f in inside {
            if !out.contains(&f) {
                out.push(f.clone());
                pending.push(f);
            }
        }
    }
    out
}

/// Every project near a suite: those that are around it, and those that it names wherever they are.
pub fn projects_near(suite: &Path) -> Vec<PathBuf> {
    let mut out = listed(suite).unwrap_or_default().into_iter().map(|l| l.path).filter(|p| p.is_file()).collect::<Vec<_>>();
    out.extend(around(suite).projects);
    out.sort();
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(file_id(p)));
    out
}

/// Keys of what a project is made of, with the name of each thing: its lists, and what is in them. `text` gives what a file
/// has now. TestComplete wants them different in the whole suite, also when two projects share a file.
pub fn keys(project: &Path, text: &dyn Fn(&Path) -> Option<String>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut pending = vec![(project.to_path_buf(), String::new())];
    let mut seen = std::collections::HashSet::new();
    while let Some((file, place)) = pending.pop() {
        let lists = ["mds", "tcKDT", "tcScript", "tcStores", "tcTbls", "tcTAs", "tcAX"].iter().any(|e| has_extension(&file, e));
        if !lists || !seen.insert(file_id(&file)) {
            continue;
        }
        let Some(text) = text(&file) else { continue };
        let Ok(xml) = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')) else { continue };
        for n in xml.root_element().descendants().filter(|n| n.has_tag_name("child")) {
            let Some(key) = n.attribute("key") else { continue };
            let name = n.attribute("name").or_else(|| child(n, "config")?.attribute("nodeName")).unwrap_or("?");
            let name = if place.is_empty() { name.to_string() } else { format!("{place} | {name}") };
            if let Some(way) = placed(n).attribute("path") {
                pending.push((resolve(&file, way), name.clone()));
            }
            out.push((key.to_uppercase(), name));
        }
    }
    out
}

/// Key that other suites give to a project.
pub fn project_key(suite: &Path, project: &Path) -> Option<String> {
    siblings(suite).iter().filter_map(|s| listed(s).ok()).flatten().find(|l| file_id(&l.path) == file_id(project)).map(|l| l.key)
}

/// Suites near this one, itself included.
pub fn siblings(suite: &Path) -> Vec<PathBuf> {
    around(suite).suites
}

/// The suites to begin with, that are in `examples`, next to the programs: each one in its folder.
pub fn examples(programs: &Path) -> Vec<PathBuf> {
    let inside = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect::<Vec<_>>();
    let mut out: Vec<PathBuf> = inside(&programs.join("examples")).iter().flat_map(|f| inside(f)).filter(|f| has_extension(f, "pjs") && f.is_file()).collect();
    out.sort();
    out
}

/// Suites that have a project, among those that are near it.
pub fn suites_with(project: &Path) -> Vec<PathBuf> {
    let id = file_id(project);
    siblings(project).into_iter().filter(|s| listed(s).is_ok_and(|l| l.iter().any(|l| file_id(&l.path) == id))).collect()
}

/// The project that has a file: a test, a script or a table. It is looked for in the folders above it, the nearest first: a project has its own ones inside.
pub fn project_with(file: &Path) -> Option<PathBuf> {
    let id = file_id(file);
    let has = |project: &PathBuf| parts(project).is_ok_and(|all| all.iter().any(|p| listed(p).is_ok_and(|l| l.iter().any(|l| file_id(&l.path) == id))));
    let above = file.ancestors().skip(1).take(6).find_map(|folder| {
        let mut all: Vec<PathBuf> = std::fs::read_dir(folder).ok()?.flatten().map(|f| f.path()).filter(|p| has_extension(p, "mds")).collect();
        all.sort();
        all.into_iter().find(has)
    });
    // One of another folder, that this project shares.
    above.or_else(|| around(file).projects.into_iter().find(has))
}

/// Projects of each test, and the one of each list of tests.
fn listings(suite: &Path) -> (BTreeMap<PathBuf, Vec<Listing>>, BTreeMap<PathBuf, PathBuf>) {
    let (mut out, mut owners) = (BTreeMap::<PathBuf, Vec<Listing>>::new(), BTreeMap::new());
    for project in projects_near(suite) {
        let Ok(parts) = parts(&project) else { continue };
        for part in parts.iter().filter(|p| has_extension(p, "tcKDT")) {
            owners.insert(file_id(part), project.clone());
            for test in listed(part).unwrap_or_default() {
                out.entry(file_id(&test.path)).or_default().push(Listing { project: project.clone(), key: test.key, name: test.name });
            }
        }
    }
    (out, owners)
}

fn parts(project: &Path) -> Result<Vec<PathBuf>, String> {
    Ok(listed(project)?.into_iter().map(|l| l.path).collect())
}

/// Variables of a project or of a suite.
pub fn variables(doc: &Doc) -> Vec<Declared> {
    doc.read(|root, offset| child(root, "variables").map(|v| keyword::variables(v, offset)).unwrap_or_default())
}

/// Entries of the list of tests of a `.mds`.
pub fn items(doc: &Doc) -> Vec<TestItem> {
    doc.read(|root, offset| child(root, "testItems").map(|n| test_items(n, offset)).unwrap_or_default())
}

fn test_items(parent: Node, offset: usize) -> Vec<TestItem> {
    let nodes = child(parent, "children").into_iter().flat_map(|c| c.children()).filter(|n| n.has_tag_name("testItem"));
    nodes.map(|n| {
        let parameters = child(n, "testParameters").into_iter().flat_map(|p| p.children()).filter(|p| p.is_element());
        TestItem {
            name: n.attribute("name").unwrap_or("").into(),
            key: n.attribute("key").unwrap_or("").into(),
            group: n.attribute("group") == Some("True"),
            count: n.attribute("count").and_then(|c| c.parse().ok()).unwrap_or(1),
            times: Field::attribute(n, offset, "count", "count", Format::Int),
            failing: Field::attribute(n, offset, "stopOnError", "On error", Format::Text).map(|mut f| {
                f.choices = ["Continue running", "Stop project", "Stop current item", t!("What the project says")].iter().enumerate().map(|(i, c)| (i.to_string(), c.to_string())).collect();
                f
            }),
            note: Field::attribute(n, offset, "description", "description", Format::Text),
            timeout: minutes(n),
            limit: Field::attribute(n, offset, "timeout", "timeout", Format::Int),
            case: n.attribute("testCase") != Some("False"),
            moniker: n.attribute("testMoniker").unwrap_or("").into(),
            label: Field::attribute(n, offset, "name", "name", Format::Text),
            enabled: Field::attribute(n, offset, "enabled", "enabled", Format::Bool),
            on_error: n.attribute("stopOnError").and_then(|v| v.parse().ok()).filter(|v| *v < 3),
            on_exception: n.attribute("stopOnException").and_then(|v| v.parse().ok()).unwrap_or(2),
            description: n.attribute("description").unwrap_or("").into(),
            parameters: parameters.filter_map(|p| Field::planned(p, offset)).collect(),
            children: test_items(n, offset),
        }
    }).collect()
}

/// The language of a project.
pub fn language(doc: &Doc) -> Option<crate::languages::Language> {
    doc.read(|root, _| root.children().find(|n| n.has_tag_name("config")).and_then(|c| crate::languages::Language::of_id(c.attribute("language")?)))
}

/// Another language for a project.
pub fn with_language(doc: &Doc, language: Option<crate::languages::Language>) -> Result<Vec<Edit>, String> {
    let place = doc.read(|root, offset| root.children().find(|n| n.has_tag_name("config")).and_then(|c| c.attribute_node("language")).map(|a| a.range_value()).map(|r| r.start + offset..r.end + offset));
    let range = place.ok_or(t!("the project does not say its language"))?;
    Ok(vec![Edit { range, text: crate::languages::Language::id(language).into() }])
}

impl Project {
    pub fn load(path: &Path, enabled: bool) -> Project {
        let mut p = Project { name: stem(path), path: path.into(), language: None, enabled, enabled_field: None, stops_field: None, limit_field: None, note_field: None, items: vec![], variables: vec![], properties: vec![], keywords: vec![], scripts: vec![], tables: vec![], maps: vec![], extras: vec![], lists: vec![], problems: vec![] };
        match Doc::open(path) {
            Ok(doc) => {
                p.items = items(&doc);
                p.language = language(&doc);
                p.variables = variables(&doc);
                p.properties = properties::all(&doc);
            }
            Err(e) => p.problems.push(e),
        }
        for part in parts(path).unwrap_or_default() {
            if has_extension(&part, "tcNM") {
                p.maps.push(part);
            } else if has_extension(&part, "tcKDT") {
                p.lists.push((ListKind::Keywords, part));
            } else if has_extension(&part, "tcScript") {
                p.lists.push((ListKind::Scripts, part));
            } else if has_extension(&part, "tcTAs") {
                p.add_extra(ExtraKind::Apps, &part);
            } else if has_extension(&part, "tcAX") {
                p.add_extra(ExtraKind::Events, &part);
            } else if has_extension(&part, "tcTestCases") {
                p.add_extra(ExtraKind::Scenarios, &part);
            } else if has_extension(&part, "tcIR") {
                p.add_extra(ExtraKind::Images, &part);
            } else if has_extension(&part, "tcStores") {
                let stores = listed(&part).unwrap_or_default();
                for l in &stores {
                    if has_extension(&l.path, "tcRegions") {
                        p.add_extra(ExtraKind::Regions, &l.path);
                    } else if has_extension(&l.path, "tcFiles") {
                        p.add_extra(ExtraKind::Files, &l.path);
                    } else if has_extension(&l.path, "tcXmls") {
                        p.add_extra(ExtraKind::Xml, &l.path);
                    } else if has_extension(&l.path, "tcDB") {
                        p.add_extra(ExtraKind::Db, &l.path);
                    } else if has_extension(&l.path, "tcObjects") {
                        p.add_extra(ExtraKind::Objects, &l.path);
                    }
                }
                p.lists.extend(stores.into_iter().filter(|l| has_extension(&l.path, "tcTbls")).map(|l| (ListKind::Tables, l.path)));
            }
        }
        for (kind, list) in &p.lists {
            match (listed(list), kind) {
                (Ok(l), ListKind::Keywords) => p.keywords = l,
                (Ok(l), ListKind::Scripts) => p.scripts = l,
                (Ok(l), ListKind::Tables) => p.tables = l,
                (Err(e), _) => p.problems.push(e),
            }
        }
        p
    }

    fn add_extra(&mut self, kind: ExtraKind, path: &Path) {
        match extra(kind, path) {
            Ok(e) => self.extras.push(e),
            Err(e) => self.problems.push(e),
        }
    }

    /// Entries of the list of tests that run a keyword test, by their positions.
    pub fn entries_of(&self, test: &Listed) -> Vec<Vec<usize>> {
        let mut out = Vec::new();
        self.each_item(&mut |path, item, _| {
            if matches!(self.target(item), Some(Target::Keyword(k)) if k.key == test.key) {
                out.push(path.to_vec());
            }
        });
        out
    }

    /// Every entry, with its place and whether it runs: it is enabled, and so are its groups.
    pub fn each_item(&self, f: &mut impl FnMut(&[usize], &TestItem, bool)) {
        fn walk(items: &[TestItem], at: &mut Vec<usize>, on: bool, f: &mut impl FnMut(&[usize], &TestItem, bool)) {
            for (i, item) in items.iter().enumerate() {
                at.push(i);
                let on = on && item.is_enabled();
                f(at, item, on);
                walk(&item.children, at, on, f);
                at.pop();
            }
        }
        walk(&self.items, &mut Vec::new(), true, f);
    }

    /// Entries that run, and all of them. The groups do not count.
    pub fn plan_size(&self) -> (usize, usize) {
        let (mut on, mut all) = (0, 0);
        self.each_item(&mut |_, item, runs| {
            if !item.group {
                all += 1;
                on += usize::from(runs);
            }
        });
        (on, all)
    }

    pub fn keyword(&self, name: &str) -> Option<&Listed> {
        self.keywords.iter().find(|k| k.name.eq_ignore_ascii_case(name))
    }

    /// Files of one of its lists.
    pub fn files(&self, kind: ListKind) -> &[Listed] {
        match kind {
            ListKind::Keywords => &self.keywords,
            ListKind::Scripts => &self.scripts,
            ListKind::Tables => &self.tables,
        }
    }

    /// File with one of its lists.
    pub fn list(&self, kind: ListKind) -> Option<&PathBuf> {
        self.lists.iter().find(|l| l.0 == kind).map(|l| &l.1)
    }

    /// What an entry runs: a keyword test, or a routine of a script.
    pub fn target<'a>(&'a self, item: &'a TestItem) -> Option<Target<'a>> {
        self.target_of(&item.moniker)
    }

    /// The same, as TestComplete writes it: also what answers an event.
    pub fn target_of<'a>(&'a self, moniker: &'a str) -> Option<Target<'a>> {
        if let Some(tag) = crate::tags::of_entry(moniker) {
            return Some(Target::Tags(tag));
        }
        if let Some((feature, one)) = crate::gherkin::of_entry(moniker) {
            let known = |x: &Extra| x.kind == ExtraKind::Scenarios && x.entries.iter().any(|e| e.name.eq_ignore_ascii_case(feature));
            return self.extras.iter().any(known).then_some(Target::Scenarios(feature, one));
        }
        let (start, end) = (moniker.find('{')?, moniker.find('}')?);
        let key = moniker.get(start..=end)?.to_uppercase();
        if moniker.starts_with("KDT\\") {
            return self.keywords.iter().find(|k| k.key == key).map(Target::Keyword);
        }
        self.scripts.iter().find(|s| s.key == key).map(|s| Target::Routine(s, &moniker[end + 1..]))
    }

    /// The entry at a path of positions.
    pub fn item(&self, path: &[usize]) -> Option<&TestItem> {
        let (first, rest) = path.split_first()?;
        rest.iter().try_fold(self.items.get(*first)?, |s, i| s.children.get(*i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_in_folders_of_the_suite_count() {
        let mut doc = Doc::create(Path::new(r"C:\w\S.pjs"));
        let text = r#"<Root>
	<children>
		<folder name="Out">
			<folder name="In">
				<child name="A" key="{A}" path="A\A.mds" />
			</folder>
		</folder>
		<folder name="Empty" />
		<child name="B" key="{B}" path="B\B.mds" />
	</children>
	<testItems>
		<children>
			<testItem key="{B}" enabled="True" />
			<testItem key="{A}" enabled="False" />
		</children>
	</testItems>
</Root>"#;
        let edits = doc.retype(text);
        doc.apply(edits).unwrap();
        let found: Vec<_> = order(&doc).into_iter().map(|p| (p.path, p.enabled.unwrap().value)).collect();
        assert_eq!(found, [(PathBuf::from(r"C:\w\B\B.mds"), "True".to_string()), (PathBuf::from(r"C:\w\A\A.mds"), "False".to_string())]);
    }
}
