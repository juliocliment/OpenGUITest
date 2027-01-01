//! Everything that would not work in a suite, before running it: names that do not exist, files that cannot be read, entries
//! with nothing to run.

use crate::keyword::{Declared, Format, KeywordTest, Kind, Step};
use crate::languages::{self, Language};
use crate::namemap::Map;
use crate::script::{self, Piece};
use crate::search::{Of, Spot};
use crate::session::{Session, some_of};
use crate::steps::Catalog;
use crate::tagged::Tagged;
use crate::suite::{ExtraKind, ListKind, Listed, Project, Target, TestItem, file_id};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// It fails when it runs.
    Error,
    /// It may work: it depends on the program, on a condition, or on something that cannot be known here.
    Warning,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trouble {
    pub spot: Spot,
    pub level: Level,
    pub text: String,
    /// Other places of the file with the same.
    pub more: Vec<Spot>,
}

fn declared(list: &[Declared], name: &str) -> bool {
    list.iter().any(|d| d.field.name.eq_ignore_ascii_case(name))
}

/// The variables that some code makes, in small letters: of the suite and of the project.
type Made<'a> = (&'a HashSet<String>, &'a HashSet<String>);

/// The same thing is said once in each file, with its places, and what is worse goes before.
fn once(all: Vec<Trouble>) -> Vec<Trouble> {
    let mut out: Vec<Trouble> = Vec::new();
    for t in all {
        match out.iter_mut().find(|o| o.text == t.text) {
            Some(o) => o.more.push(t.spot),
            None => out.push(t),
        }
    }
    out.sort_by_key(|t| t.level);
    out
}

/// What is wrong in a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Sick {
    pub project: usize,
    pub of: Of,
    pub name: String,
    pub file: PathBuf,
    /// Something that the suite runs gets to it. In a script or a table, always.
    pub runs: bool,
    pub troubles: Vec<Trouble>,
}

/// Members of a program that are not controls of it.
const OF_PROGRAM: [&str; 14] = [
    "vclobject", "window", "find", "findchild", "findall", "findallchildren", "close", "terminate", "exists", "waitproperty", "refresh", "waitwindow", "waitvclobject", "path",
];

/// Names of the map that a code uses and that are not there: `Aliases.APP.Form`. Only the program and its windows: what comes
/// after may be a member of the object.
pub fn unmapped(map: &Map, language: Option<Language>, code: &str) -> Vec<(Level, String)> {
    let pieces = languages::pieces_in(language, code);
    let word = |i: usize| pieces.get(i).filter(|p| p.1 == Piece::Name).map(|p| &code[p.0.clone()]);
    let dot = |i: usize| pieces.get(i).is_some_and(|p| &code[p.0.clone()] == ".");
    let mut out: Vec<(Level, String)> = Vec::new();
    for i in 0..pieces.len() {
        if !word(i).is_some_and(|w| w.eq_ignore_ascii_case("aliases")) || (i > 0 && dot(i - 1)) || !dot(i + 1) {
            continue;
        }
        let Some(program) = word(i + 2) else { continue };
        let mut alias = format!("Aliases.{program}");
        let mut level = Level::Error;
        if map.has(&alias) {
            // What begins so is of the language: `$set`, `__getprop__`.
            let Some(window) = word(i + 4).filter(|w| dot(i + 3) && !w.starts_with('$') && !w.starts_with("__")) else { continue };
            alias = format!("{alias}.{window}");
            if map.has(&alias) || OF_PROGRAM.contains(&window.to_lowercase().as_str()) {
                continue;
            }
            // The runner looks for it by its name.
            level = Level::Warning;
        }
        if !out.iter().any(|o| o.1.eq_ignore_ascii_case(&alias)) {
            out.push((level, alias));
        }
    }
    out
}

/// Whether a step may not run even if its test does: it is inside a condition, or in a loop that has one.
fn conditional(test: &KeywordTest, path: &[usize]) -> bool {
    (1..path.len()).any(|n| test.step(&path[..n]).is_some_and(|s| matches!(s.kind, Kind::If | Kind::IfObject(_) | Kind::Else | Kind::While)))
}

/// What a step needs and its project does not have. What only fails when a condition is met is a warning, and says so. `catalog` is that of the
/// project, when it has been read.
pub fn of_step(project: &Project, catalog: Option<&Catalog>, test: &KeywordTest, path: &[usize]) -> Vec<(Level, String)> {
    let mut out = missing(project, catalog, test, path);
    // An "Else", a "Catch" or a "Finally" in a wrong place is so whatever happens.
    let misplaced = test.step(path).is_some_and(|s| matches!(s.kind, Kind::Else | Kind::Catch | Kind::Finally));
    if !misplaced && conditional(test, path) {
        for (level, text) in out.iter_mut().filter(|p| p.0 == Level::Error) {
            *level = Level::Warning;
            text.push_str(t!(". It only fails if the condition that contains it is met"));
        }
    }
    out
}

/// The step before one, beside it and without the comments.
fn before<'a>(test: &'a KeywordTest, path: &[usize]) -> Option<&'a openguitest_formats::keyword::Step> {
    let (last, parent) = path.split_last()?;
    (0..*last).rev().filter_map(|i| test.step(&[parent, &[i]].concat())).find(|s| s.kind != Kind::Comment)
}

/// Why a file cannot be read: what Windows says or, when it is read, what is wrong in it.
fn why_not_read(file: &std::path::Path) -> String {
    let why = match crate::xml::read_text(file) {
        Err(_) if !file.exists() => t!("the file is not there").to_string(),
        Err(e) => e,
        Ok(text) => roxmltree::Document::parse(&text).err().map_or_else(|| t!("it is not what it says to be").into(), |e| e.to_string()),
    };
    tf!("It cannot be read: {why}"; why = why)
}

fn missing(project: &Project, catalog: Option<&Catalog>, test: &KeywordTest, path: &[usize]) -> Vec<(Level, String)> {
    let mut out = Vec::new();
    let Some(step) = test.step(path) else { return out };
    let entries = |kind: ExtraKind| project.extras.iter().filter(move |x| x.kind == kind).flat_map(|x| &x.entries);
    let mut wrong = |t: String| out.push((Level::Error, t));
    match &step.kind {
        Kind::GoTo(label) => {
            let mut there = false;
            test.visit(&mut |s| there |= matches!(&s.kind, Kind::Label(l) if l.trim().eq_ignore_ascii_case(label.trim())));
            if !there {
                wrong(tf!("The test does not have the label {label}"; label = label));
            }
        }
        Kind::DataLoop(name) if test.variables.iter().any(|v| v.field.name.eq_ignore_ascii_case(name) && v.data.is_none() && v.kind != "Table") => wrong(tf!("The variable {name} is not a table: it has no rows"; name = name)),
        Kind::Catch if !before(test, path).is_some_and(|s| s.kind == Kind::Try) => wrong(t!("This \"Catch\" does not have a \"Try\" just before").into()),
        Kind::Finally if !before(test, path).is_some_and(|s| matches!(s.kind, Kind::Try | Kind::Catch)) => wrong(t!("This \"Finally\" does not have a \"Try\" just before").into()),
        Kind::Else => {
            let before = before(test, path);
            if !before.is_some_and(|s| matches!(s.kind, Kind::If | Kind::IfObject(_))) {
                wrong(t!("This \"Else\" does not have an \"If\" just before").into());
            }
        }
        Kind::Keyword(name) if project.keyword(name).is_none() => wrong(tf!("The project {} does not have the test {name}", project.name; name = name)),
        // A text of the test, but the name of something of the project.
        Kind::CheckTable(name) if !project.tables.iter().any(|t| t.name.eq_ignore_ascii_case(name)) => wrong(tf!("The project does not have the table {name}"; name = name)),
        Kind::CheckPicture(name) if !entries(ExtraKind::Regions).any(|e| e.name.eq_ignore_ascii_case(name)) => wrong(tf!("The project does not have the picture {name}"; name = name)),
        Kind::CheckFile(name) | Kind::CheckExcel(name) | Kind::CheckPdf(name) if !entries(ExtraKind::Files).any(|e| e.name.eq_ignore_ascii_case(name)) => wrong(tf!("The project does not have the file {name}"; name = name)),
        Kind::Image { set, item, .. } => {
            if !entries(ExtraKind::Images).any(|e| e.name.eq_ignore_ascii_case(set) && e.inside.iter().any(|i| i.eq_ignore_ascii_case(item))) {
                wrong(tf!("The image repository does not have {name}"; name = format!("{set}.{item}")));
            }
        }
        Kind::CheckXml(name) if !entries(ExtraKind::Xml).any(|e| e.name.eq_ignore_ascii_case(name)) => wrong(tf!("The project does not have the XML document {name}"; name = name)),
        Kind::CheckDb(name) if !entries(ExtraKind::Db).any(|e| e.name.eq_ignore_ascii_case(name)) => wrong(tf!("The project does not have the rows of a database {name}"; name = name)),
        Kind::RunApp(name) if !entries(ExtraKind::Apps).any(|e| e.name.eq_ignore_ascii_case(name)) => wrong(tf!("The project does not have the program {name}"; name = name)),
        Kind::Script { unit, routine } => {
            if !project.scripts.iter().any(|s| s.name.eq_ignore_ascii_case(unit)) {
                wrong(tf!("The project does not have the script {unit}, with the routine {routine}"; unit = unit, routine = routine));
            }
            // With a script that cannot be read it is not possible to know.
            else if let Some(c) = catalog.filter(|c| c.problems.is_empty()) {
                match c.routines.iter().find(|r| r.unit.eq_ignore_ascii_case(unit) && r.name.eq_ignore_ascii_case(routine)) {
                    None => wrong(tf!("The project does not have the routine {unit}.{routine}"; unit = unit, routine = routine)),
                    Some(r) if step.arguments.len() > r.arity() => wrong(tf!("Too many parameters: {unit}.{routine} has {}, and the step gives it {}", r.arity(), step.arguments.len(); unit = unit, routine = routine)),
                    _ => {}
                }
            }
        }
        Kind::Tagged(tag) if tag.is_empty() => match step.field("Expression") {
            Some(f) if f.format == Format::Text && f.value.trim().is_empty() => out.push((Level::Warning, t!("Without tags, it runs all the tests and routines of the project").into())),
            Some(f) if f.format == Format::Text => if let Err(e) = openguitest_formats::tags::Wanted::read(&f.value) {
                wrong(e);
            },
            _ => {}
        },
        // With a state, those of WinForms do not know it there.
        Kind::Action { method, property: false, .. } if method.eq_ignore_ascii_case("ClickButton") && step.fields[step.arguments.clone()].iter().any(|a| a.format != Format::Empty) => {
            let object = step.field("Object").map(|f| f.value.trim()).unwrap_or_default();
            let of = catalog.and_then(|c| c.map.objects.iter().find(|o| o.alias.eq_ignore_ascii_case(object)));
            if of.is_some_and(|o| o.criteria.iter().any(|c| c.0 == "WinFormsControlName")) {
                out.push((Level::Warning, t!("In TestComplete, ClickButton of a check box of WinForms takes no state: it is its wState that has to be given").into()));
            }
        }
        _ => {}
    }
    for f in &step.fields {
        match f.format {
            Format::Parameter if !declared(&test.parameters, &f.value) => out.push((Level::Error, tf!("The test does not have the parameter {}", f.value))),
            Format::Variable | Format::Column if !f.of_suite => {
                let name = f.variable().unwrap_or_default();
                if f.of_project && !declared(&project.variables, &name) {
                    out.push((Level::Error, tf!("The project does not have the variable {}", name)));
                } else if f.is_local() && !declared(&test.variables, &name) {
                    out.push((Level::Error, tf!("The test does not have the variable {}", name)));
                }
            }
            Format::Text if matches!(&step.kind, Kind::Action { method, property: false, .. } if method.eq_ignore_ascii_case("Keys")) => {
                out.extend(crate::keys::typed(&f.value).1.into_iter().map(|w| (Level::Warning, w)));
            }
            Format::Code | Format::Snippet => {
                out.extend(crate::keys::wrong_in_code(f.language, &f.value).into_iter().map(|(_, w)| (Level::Warning, w)));
                if step.kind == Kind::Code && languages::assigns(f.language, &f.value) {
                    let text = if f.language == Some(Language::Python) { t!("It gives a value to something, and TestComplete does not take that in a code snippet of Python: there it has to be an expression") } else { t!("In a code snippet of VBScript, TestComplete only compares with =: it gives no value to anything") };
                    out.push((Level::Warning, text.into()));
                }
                if let Some(c) = catalog {
                    out.extend(unmapped(&c.map, f.language, &f.value).into_iter().map(|(l, a)| (l, said_unmapped(&a))));
                }
            }
            _ => {}
        }
    }
    out
}

fn said_unmapped(alias: &str) -> String {
    tf!("{alias} is not in the name mapping"; alias = alias)
}

/// Steps that run, with their number: a disabled one does not, nor what is inside.
fn running(steps: &[Step], at: &[usize], number: &mut usize, on: bool, out: &mut Vec<(Vec<usize>, usize)>) {
    for (i, s) in steps.iter().enumerate() {
        *number += 1;
        let path = [at, &[i]].concat();
        let on = on && !s.disabled;
        if on {
            out.push((path.clone(), *number));
        }
        running(&s.children, &path, number, on, out);
    }
}

/// Values that a step gives to a test that does not take them.
fn of_call(step: &Step, called: &KeywordTest, name: &str) -> Vec<String> {
    let own = &step.fields[step.arguments.clone()];
    own.iter().filter(|f| !called.parameters.iter().any(|p| p.field.name.eq_ignore_ascii_case(&f.name))).map(|f| tf!("The test {name} does not have the parameter {}", f.name; name = name)).collect()
}

/// What a test or a script names of its project, in lower case.
#[derive(Default)]
struct Named {
    tests: HashSet<String>,
    scripts: HashSet<String>,
    tables: HashSet<String>,
    /// Texts that may be the name of something: `Tables.Items('Prices')`, or a name given to a routine.
    texts: HashSet<String>,
}

impl Named {
    fn code(&mut self, language: Option<Language>, code: &str) {
        self.words(&crate::rename::words(language, code));
    }

    fn words(&mut self, words: &[crate::rename::Word]) {
        let text = |i: usize| words.get(i).map_or("", |w| w.text);
        let mut listed = false;
        for (i, w) in words.iter().enumerate() {
            let low = text(i).to_lowercase();
            match w.kind {
                Piece::Keyword => listed = low == "uses",
                Piece::Symbol if low == ";" => listed = false,
                Piece::Name if listed => { self.scripts.insert(low); }
                // What comes after a dot belongs to something else.
                Piece::Name if (i == 0 || text(i - 1) != ".") && text(i + 1) == "." => {
                    let member = text(i + 2).to_lowercase();
                    match low.as_str() {
                        "keywordtests" => { self.tests.insert(member); }
                        "tables" => { self.tables.insert(member); }
                        _ => { self.scripts.insert(low); }
                    }
                }
                Piece::Text => self.text(low.trim_matches(['\'', '"'])),
                _ => {}
            }
        }
    }

    fn text(&mut self, text: &str) {
        let low = text.to_lowercase();
        // `Runner.CallMethod('Unit.Routine')`
        if let Some((unit, _)) = low.split_once('.') {
            self.scripts.insert(unit.into());
        }
        self.texts.insert(low);
    }

    fn test(&mut self, t: &KeywordTest) {
        t.visit(&mut |s| {
            match &s.kind {
                Kind::Keyword(n) => { self.tests.insert(n.to_lowercase()); }
                Kind::Script { unit, .. } => { self.scripts.insert(unit.to_lowercase()); }
                Kind::CheckTable(n) => { self.tables.insert(n.to_lowercase()); }
                _ => {}
            }
            for f in &s.fields {
                match f.format {
                    Format::Code | Format::Snippet => self.code(f.language, &f.value),
                    Format::Text => self.text(&f.value),
                    _ => {}
                }
            }
        });
    }
}

impl Session {
    /// The tests, the scripts and the tables of each project that nobody uses in it: they are not in its plan, though disabled, and no other of its
    /// tests or scripts names them. By the place of the project and the file.
    pub fn idle_files(&self) -> HashSet<(usize, PathBuf)> {
        let mut out = HashSet::new();
        // The same file may be in several projects.
        let mut read: HashMap<PathBuf, Named> = HashMap::new();
        for (p, project) in self.suite.iter().flat_map(|s| &s.projects).enumerate() {
            for k in &project.keywords {
                read.entry(file_id(&k.path)).or_insert_with(|| {
                    let mut n = Named::default();
                    self.test_now(&k.path).iter().for_each(|t| n.test(t));
                    n
                });
            }
            for s in &project.scripts {
                read.entry(file_id(&s.path)).or_insert_with(|| {
                    let mut n = Named::default();
                    if let Some(t) = self.script_text(&s.path) {
                        n.code(Language::of(&s.path), &t);
                        // Those that it asks for: in the other languages it is a comment, `//USEUNIT`, or a text, `require("Unit")`.
                        if Language::of(&s.path).is_some() {
                            n.scripts.extend(languages::unit(&s.path, &s.name, &t).map(|u| u.uses).unwrap_or_default().into_iter().map(|u| u.to_lowercase()).chain(n.texts.iter().cloned().collect::<Vec<_>>()));
                        }
                    }
                    n
                });
            }
            let (mut tests, mut scripts): (HashSet<String>, HashSet<String>) = Default::default();
            let tagged = std::cell::LazyCell::new(|| Tagged::new(self, project));
            project.each_item(&mut |_, item: &TestItem, _| match project.target(item) {
                Some(Target::Keyword(k)) => drop(tests.insert(k.name.to_lowercase())),
                Some(Target::Routine(s, _)) => drop(scripts.insert(s.name.to_lowercase())),
                Some(Target::Tags(_)) => for n in item.tags().and_then(|t| tagged.with(t).ok()).iter().flat_map(|all| all.iter()) {
                    match n.split_once('.') {
                        Some((unit, _)) => drop(scripts.insert(unit.to_lowercase())),
                        None => drop(tests.insert(n.to_lowercase())),
                    }
                },
                Some(Target::Scenarios(..)) | None => {}
            });
            // Those with functions for the scenarios run with them.
            if project.extras.iter().any(|x| x.kind == ExtraKind::Scenarios) {
                scripts.extend(self.functions(project).into_iter().map(|f| f.0.to_lowercase()));
            }
            // What answers an event runs too.
            for h in self.events_of(project).iter().flat_map(|c| &c.handlers) {
                match project.target_of(&h.moniker) {
                    Some(Target::Keyword(k)) => drop(tests.insert(k.name.to_lowercase())),
                    Some(Target::Routine(s, _)) => drop(scripts.insert(s.name.to_lowercase())),
                    Some(Target::Tags(_) | Target::Scenarios(..)) | None => {}
                }
            }
            // Its own name, as in `KeywordTests.Own.Parameters`, is not a use.
            let named = |file: &PathBuf, has: &dyn Fn(&Named) -> bool| {
                let own = file_id(file);
                project.keywords.iter().chain(&project.scripts).map(|l| file_id(&l.path)).filter(|f| *f != own).any(|f| read.get(&f).is_some_and(has))
            };
            let mut idle = |list: &[Listed], used: &dyn Fn(&str, &Named) -> bool, also: &dyn Fn(&str) -> bool| {
                for l in list {
                    let name = l.name.to_lowercase();
                    if !also(&name) && !named(&l.path, &|n| used(&name, n)) {
                        out.insert((p, file_id(&l.path)));
                    }
                }
            };
            idle(&project.keywords, &|name, n| n.tests.contains(name), &|name| tests.contains(name));
            idle(&project.scripts, &|name, n| n.scripts.contains(name), &|name| scripts.contains(name));
            idle(&project.tables, &|name, n| n.tables.contains(name) || n.texts.contains(name), &|_| false);
        }
        out
    }

    /// Looks at all the projects of the suite as they are now, saved or not. What is the same in several projects is said once.
    pub fn troubles(&self) -> Vec<Sick> {
        let projects = self.suite.iter().flat_map(|s| &s.projects).enumerate().collect::<Vec<_>>();
        let files: Vec<_> = projects.iter().map(|(_, p)| p.path.as_path()).collect();
        // The variables that some code makes, of the suite and of each project: any other one may find them.
        let (mut made, mut own): (HashSet<String>, Vec<HashSet<String>>) = (HashSet::new(), vec![HashSet::new(); projects.len()]);
        for (p, l) in projects.iter().flat_map(|(i, p)| p.keywords.iter().chain(&p.scripts).map(|l| (*i, l))) {
            let script = languages::is_script(&l.path);
            let text = if script { self.script_text(&l.path) } else { self.text_now(&l.path) };
            let Some(t) = text.filter(|t| t.to_ascii_lowercase().contains("addvariable")) else { continue };
            let mut codes = Vec::new();
            if script {
                codes.push((Language::of(&l.path), t));
            } else if let Some(t) = self.test_now(&l.path) {
                t.visit(&mut |s| codes.extend(s.fields.iter().filter(|f| matches!(f.format, Format::Code | Format::Snippet)).map(|f| (f.language, f.value.clone()))));
            }
            for (language, code) in codes {
                for (suite, all) in [(true, &mut made), (false, &mut own[p])] {
                    all.extend(crate::rename::variables_of(suite, language, &code).1.into_iter().map(|n| n.to_lowercase()));
                }
            }
        }
        let mut out: Vec<Sick> = projects.iter().flat_map(|(p, project)| {
            // Said in the last one of the two.
            let same = self.same_keys(&project.path, &files[..*p]).into_iter().map(|(other, names)| {
                tf!("It has items with the same key as {}, and TestComplete does not open a suite like that: {}", projects[other].1.name, some_of(&names))
            }).collect();
            self.troubles_of(*p, project, same, (&made, &own[*p]))
        }).collect();
        let mut seen: HashMap<PathBuf, usize> = HashMap::new();
        let mut kept: Vec<Sick> = Vec::new();
        for s in out.drain(..) {
            match seen.get(&file_id(&s.file)).copied() {
                Some(i) if kept[i].troubles == s.troubles => kept[i].runs |= s.runs,
                _ => {
                    seen.insert(file_id(&s.file), kept.len());
                    kept.push(s);
                }
            }
        }
        // First the files with something that fails, in their order.
        kept.sort_by_key(|s| s.troubles[0].level);
        kept
    }

    /// The variables of the suite and of the project that a code uses and nobody makes: where, and what is said.
    fn lost_variables(&self, project: &Project, language: Option<Language>, code: &str, made: Made) -> Vec<(usize, String)> {
        let lost = |suite: bool, there: &[Declared], made: &HashSet<String>| -> Vec<(usize, String)> {
            crate::rename::variables_of(suite, language, code).0.into_iter().filter(|(_, n)| !made.contains(&n.to_lowercase()) && !declared(there, n)).collect()
        };
        let suite = lost(true, self.suite.as_ref().map_or(&[][..], |s| &s.variables), made.0).into_iter().map(|(at, n)| (at, tf!("The suite does not have the variable {n}: it will fail unless the command line gives it"; n = n)));
        let own = lost(false, &project.variables, made.1).into_iter().map(|(at, n)| (at, tf!("The project does not have the variable {n}: it will fail unless the command line gives it"; n = n)));
        suite.chain(own).collect()
    }

    fn troubles_of(&self, p: usize, project: &Project, same: Vec<String>, made: Made) -> Vec<Sick> {
        let mut out: Vec<Sick> = Vec::new();
        let mut add = |of: Of, name: &str, file: &PathBuf, runs: bool, troubles: Vec<Trouble>| {
            if !troubles.is_empty() {
                out.push(Sick { project: p, of, name: name.into(), file: file.clone(), runs, troubles: once(troubles) });
            }
        };
        let catalog = self.catalog(project);
        // What the project is made of, and what it runs.
        let mut plan: Vec<Trouble> = project.problems.iter().cloned().chain(same).map(|text| Trouble { spot: Spot::Name, level: Level::Error, text, more: vec![] }).collect();
        let mut run: HashSet<String> = HashSet::new();
        let mut featured: HashSet<String> = HashSet::new();
        // Read once, and only when something of the plan asks for them.
        let tagged = std::cell::LazyCell::new(|| Tagged::new(self, project));
        project.each_item(&mut |path, item: &TestItem, on| {
            let missing = match project.target(item) {
                Some(Target::Keyword(k)) => {
                    if on {
                        run.insert(k.name.to_lowercase());
                    }
                    None
                }
                Some(Target::Routine(s, r)) => {
                    let has = !catalog.problems.is_empty() || catalog.routines.iter().any(|x| x.unit.eq_ignore_ascii_case(&s.name) && x.name.eq_ignore_ascii_case(r));
                    (!has).then(|| tf!("{}: the script {} does not have the routine {r}", item.name, s.name; r = r))
                }
                Some(Target::Scenarios(f, one)) => {
                    if on {
                        featured.insert(f.to_lowercase());
                    }
                    (!self.scenario_known(project, f, one)).then(|| tf!("{}: there has to be one scenario with that name in {f}, and only one", item.name; f = f))
                }
                Some(Target::Tags(_)) => match item.tags().map(|t| (t, tagged.with(t))) {
                    Some((_, Err(e))) => Some(format!("{}: {e}", item.name)),
                    Some((t, Ok(all))) if all.is_empty() => Some(tf!("{}: no test of the project has the tags {t}", item.name; t = t)),
                    Some((_, Ok(all))) => {
                        if on {
                            run.extend(all.iter().map(|n| n.to_lowercase()));
                        }
                        None
                    }
                    None => None,
                },
                None if item.group || item.moniker.is_empty() => None,
                None => Some(tf!("{}: what it runs is no longer in the project", item.name)),
            };
            if let Some(text) = missing {
                plan.push(Trouble { spot: Spot::Item(path.to_vec()), level: Level::Error, text, more: vec![] });
            }
            // The test runs, with nothing in that parameter.
            for f in item.parameters.iter().filter(|f| f.format == Format::Variable) {
                let there = if f.of_suite { self.suite.as_ref().is_some_and(|s| declared(&s.variables, &f.value)) || made.0.contains(&f.value.to_lowercase()) } else { declared(&project.variables, &f.value) };
                if !there {
                    let text = if f.of_suite { tf!("{}: the suite does not have the variable {}, and {} will be empty", item.name, f.value, f.name) } else { tf!("{}: the project does not have the variable {}, and {} will be empty", item.name, f.value, f.name) };
                    plan.push(Trouble { spot: Spot::Item(path.to_vec()), level: Level::Warning, text, more: vec![] });
                }
            }
        });
        add(Of::Plan, &project.name, &project.path, project.enabled, plan);
        // What answers its events runs with it.
        if let Some((e, x)) = project.extras.iter().enumerate().find(|(_, x)| x.kind == ExtraKind::Events) {
            let mut lost = Vec::new();
            for h in self.events_of(project).into_iter().flat_map(|c| c.handlers) {
                if let Some(Target::Keyword(k)) = project.target_of(&h.moniker) {
                    run.insert(k.name.to_lowercase());
                }
                if catalog.problems.is_empty() && !self.answers(project, &h, &catalog.routines) {
                    lost.push(Trouble { spot: Spot::Name, level: Level::Error, text: tf!("{}, which answers {}, is no longer in the project", h.name, h.event), more: vec![] });
                }
            }
            add(Of::Events(e), "Events", &x.path, project.enabled, lost);
        }
        let tests: Vec<Option<KeywordTest>> = project.keywords.iter().map(|k| self.test_now(&k.path)).collect();
        // Those that run call others, that run too.
        let mut left: Vec<String> = run.iter().cloned().collect();
        while let Some(name) = left.pop() {
            let test = project.keywords.iter().position(|k| k.name.eq_ignore_ascii_case(&name)).and_then(|i| tests[i].as_ref());
            if let Some(t) = test {
                let mut steps = Vec::new();
                running(&t.steps, &[], &mut 0, true, &mut steps);
                for (path, _) in steps {
                    if let Some(Kind::Keyword(n)) = t.step(&path).map(|s| &s.kind) {
                        if run.insert(n.to_lowercase()) {
                            left.push(n.to_lowercase());
                        }
                    }
                }
            }
        }
        // The objects of `Stores` that are named and by whom, and those that something makes while it runs.
        let (mut naming, mut stored): (Vec<(String, String)>, Vec<Option<String>>) = Default::default();
        let of_code = |f: &openguitest_formats::keyword::Field| crate::objects::named(std::path::Path::new(&format!("a.{}", Language::ending(f.language))), &f.value);
        for (k, t) in project.keywords.iter().zip(&tests).filter_map(|(k, t)| Some((k, t.as_ref()?))) {
            t.visit(&mut |s| for n in s.fields.iter().filter(|f| matches!(f.format, Format::Code | Format::Snippet)).map(of_code) {
                naming.extend(n.used.into_iter().map(|(_, n)| (n, k.name.clone())));
                stored.extend(n.made);
            });
        }
        for (s, text) in project.scripts.iter().filter_map(|s| Some((s, self.script_text(&s.path)?))) {
            let n = crate::objects::named(&s.path, &text);
            naming.extend(n.used.into_iter().map(|(_, n)| (n, s.name.clone())));
            stored.extend(n.made);
        }
        naming.dedup();
        let objects: Vec<&str> = project.extras.iter().filter(|x| x.kind == ExtraKind::Objects).flat_map(|x| &x.entries).map(|e| e.name.as_str()).collect();
        // One whose name is only known when it runs may be any of them.
        let lost_object = |n: &str| crate::objects::is_missing(n, objects.iter().copied(), &stored) == Some(true);
        for (i, (k, test)) in project.keywords.iter().zip(&tests).enumerate() {
            let troubles = match test {
                None => vec![Trouble { spot: Spot::Name, level: Level::Error, text: why_not_read(&k.path), more: vec![] }],
                Some(t) => {
                    let mut steps = Vec::new();
                    running(&t.steps, &[], &mut 0, true, &mut steps);
                    steps.into_iter().flat_map(|(path, n)| {
                        let mut all = of_step(project, Some(&catalog), t, &path);
                        if let Some((s, Kind::Keyword(name))) = t.step(&path).map(|s| (s, &s.kind)) {
                            let called = project.keywords.iter().position(|k| k.name.eq_ignore_ascii_case(name)).and_then(|i| tests[i].as_ref());
                            all.extend(called.into_iter().flat_map(|c| of_call(s, c, name)).map(|t| (Level::Warning, t)));
                        }
                        all.extend(t.step(&path).into_iter().flat_map(|s| &s.fields).filter(|f| f.of_suite || matches!(f.format, Format::Code | Format::Snippet))
                            .flat_map(|f| if f.of_suite { self.lost_variables(project, None, &format!("ProjectSuite.Variables.{}", f.value), made) } else { self.lost_variables(project, f.language, &f.value, made) }).map(|(_, t)| (Level::Warning, t)));
                        let level = if conditional(t, &path) { Level::Warning } else { Level::Error };
                        all.extend(t.step(&path).into_iter().flat_map(|s| &s.fields).filter(|f| matches!(f.format, Format::Code | Format::Snippet)).flat_map(|f| of_code(f).used).filter(|(_, n)| lost_object(n))
                            .map(|(_, n)| (level, tf!("The project does not have the object {name}: what compares with it will fail"; name = n))));
                        all.into_iter().map(move |(level, text)| Trouble { spot: Spot::Step(path.clone(), n), level, text, more: vec![] })
                    }).collect()
                }
            };
            add(Of::List(ListKind::Keywords, i), &k.name, &k.path, project.enabled && run.contains(&k.name.to_lowercase()), troubles);
        }
        let units = self.units(p);
        for (i, s) in project.scripts.iter().enumerate() {
            let troubles = match self.script_text(&s.path) {
                None => vec![Trouble { spot: Spot::Name, level: Level::Error, text: why_not_read(&s.path), more: vec![] }],
                Some(text) => {
                    // Of the other languages, only their engine knows.
                    let said = match Language::of(&s.path) {
                        Some(l) => crate::engines::problems(&self.settings.runner_folder(), l, &text),
                        None => script::problems(&s.name, &text, &units),
                    };
                    let mut all: Vec<Trouble> = said.into_iter()
                        .map(|x| Trouble { spot: Spot::Line(x.line), level: if x.warning { Level::Warning } else { Level::Error }, text: x.text, more: vec![] }).collect();
                    // Names of the map, line by line: outside of the comments.
                    let pieces = languages::pieces(&s.path, &text);
                    let comment = |at: usize| pieces.binary_search_by(|(r, _)| if r.end <= at { std::cmp::Ordering::Less } else if r.start > at { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }).is_ok_and(|i| pieces[i].1 == Piece::Comment);
                    let mut start = 0;
                    for (n, l) in text.split_inclusive('\n').enumerate() {
                        let from = start + (l.len() - l.trim_start().len());
                        start += l.len();
                        if l.to_ascii_lowercase().contains("aliases.") && !comment(from) {
                            all.extend(unmapped(&catalog.map, Language::of(&s.path), l).into_iter().map(|(level, a)| Trouble { spot: Spot::Line(n + 1), level, text: said_unmapped(&a), more: vec![] }));
                        }
                    }
                    all.extend(self.lost_variables(project, Language::of(&s.path), &text, made).into_iter().map(|(at, t)| Trouble { spot: Spot::Line(script::line_of(&text, at)), level: Level::Warning, text: t, more: vec![] }));
                    all.extend(crate::objects::named(&s.path, &text).used.into_iter().filter(|(_, n)| lost_object(n)).map(|(at, n)| Trouble { spot: Spot::Line(script::line_of(&text, at)), level: Level::Warning, text: tf!("The project does not have the object {name}: what compares with it will fail"; name = n), more: vec![] }));
                    all.extend(languages::absent(&s.path, &text).into_iter().map(|(n, what)| Trouble { spot: Spot::Line(n), level: Level::Warning, text: tf!("{} of TestComplete is not here: when it is used, the test fails", what), more: vec![] }));
                    all.sort_by_key(|t| if let Spot::Line(n) = t.spot { n } else { 0 });
                    all
                }
            };
            add(Of::List(ListKind::Scripts, i), &s.name, &s.path, project.enabled, troubles);
        }
        for (i, t) in project.tables.iter().enumerate() {
            let troubles = match self.table_now(&t.path) {
                None => vec![Trouble { spot: Spot::Name, level: Level::Error, text: why_not_read(&t.path), more: vec![] }],
                Some(x) => x.object.iter().flat_map(|o| unmapped(&catalog.map, None, &o.value)).map(|(level, a)| Trouble { spot: Spot::Control, level, text: said_unmapped(&a), more: vec![] }).collect(),
            };
            add(Of::List(ListKind::Tables, i), &t.name, &t.path, project.enabled, troubles);
        }
        // What the steps that run compare with.
        let mut compared: HashMap<String, Vec<&str>> = HashMap::new();
        for (k, test) in project.keywords.iter().zip(&tests).filter(|(k, _)| run.contains(&k.name.to_lowercase())) {
            let Some(t) = test else { continue };
            let mut steps = Vec::new();
            running(&t.steps, &[], &mut 0, true, &mut steps);
            for (path, _) in steps {
                if let Some(Kind::CheckPicture(n) | Kind::CheckFile(n) | Kind::CheckExcel(n) | Kind::CheckPdf(n) | Kind::CheckXml(n) | Kind::CheckDb(n)) = t.step(&path).map(|s| &s.kind) {
                    let by = compared.entry(n.to_lowercase()).or_default();
                    if !by.contains(&k.name.as_str()) {
                        by.push(&k.name);
                    }
                }
            }
        }
        for (e, x) in project.extras.iter().enumerate().filter(|(_, x)| x.kind == ExtraKind::Images) {
            let troubles = self.image_sets(project).into_iter().enumerate().flat_map(|(i, (set, items))| items.into_iter().flat_map(|item| item.looks.into_iter().map(move |l| (item.name.clone(), l.file))).filter(|(_, f)| !f.is_file())
                .map(move |(item, _)| Trouble { spot: Spot::Program(i), level: Level::Warning, text: tf!("The file of the picture {} is missing. It will not be found on the screen", format!("{set}.{item}")), more: vec![] }).collect::<Vec<_>>()).collect();
            add(Of::Regions(e), "ImageRepository", &x.path, project.enabled, troubles);
        }
        for (e, x) in project.extras.iter().enumerate().filter(|(_, x)| matches!(x.kind, ExtraKind::Regions | ExtraKind::Files | ExtraKind::Xml)) {
            let (files, xml) = (x.kind != ExtraKind::Regions, x.kind == ExtraKind::Xml);
            let troubles = x.entries.iter().enumerate().filter(|(_, r)| !r.file.as_ref().is_some_and(|f| f.is_file() && (!xml || crate::xmls::document(f).is_file()))).map(|(i, r)| {
                let (level, used) = match compared.get(&r.name.to_lowercase()) {
                    Some(by) => (Level::Error, tf!("It will fail: {}", some_of(&by.iter().map(|b| b.to_string()).collect::<Vec<_>>()))),
                    None => (Level::Warning, t!("No step that runs uses it").into()),
                };
                Trouble { spot: Spot::Program(i), level, text: if files { tf!("The file {} is missing. {used}", r.name; used = used) } else { tf!("The file of the picture {} is missing. {used}", r.name; used = used) }, more: vec![] }
            }).collect();
            add(if files { Of::Files(e) } else { Of::Regions(e) }, if xml { "XML" } else if files { "Files" } else { "Regions" }, &x.path, project.enabled, troubles);
        }
        for (e, x) in project.extras.iter().enumerate().filter(|(_, x)| x.kind == ExtraKind::Objects) {
            let troubles = x.entries.iter().enumerate().filter_map(|(i, r)| {
                let file = r.file.as_deref()?;
                let there = self.text_now(file).is_some();
                let why = if there { self.object(file).err()? } else { String::new() };
                let users: Vec<String> = naming.iter().filter(|n| n.0.eq_ignore_ascii_case(&r.name)).map(|n| n.1.clone()).collect();
                let (level, used) = if users.is_empty() { (Level::Warning, t!("Nothing in this project names it").to_string()) } else { (Level::Error, tf!("It will fail: {}", some_of(&users))) };
                Some(Trouble { spot: Spot::Program(i), level, text: if there { tf!("The object {} cannot be compared: {why}. {used}", r.name; why = why, used = used) } else { tf!("The file {} is missing. {used}", r.name; used = used) }, more: vec![] })
            }).collect();
            add(Of::Files(e), "Objects", &x.path, project.enabled, troubles);
        }
        for (e, x) in project.extras.iter().enumerate().filter(|(_, x)| x.kind == ExtraKind::Scenarios) {
            let functions = crate::gherkin::Functions::new(&self.functions(project));
            let troubles = x.entries.iter().enumerate().filter_map(|(i, r)| {
                let (level, text) = match self.feature(r.file.as_ref()?) {
                    Err(e) => (Level::Error, format!("{}: {e}", r.name)),
                    Ok(f) => {
                        let left = functions.unanswered(&f);
                        let first = left.first()?;
                        let (line, step) = (first.step.line, first.step.written());
                        let text = if first.functions == 0 { tf!("{}: line {line}: no function answers «{step}»", r.name; line = line, step = step) } else { tf!("{}: line {line}: {n} functions answer «{step}»", r.name; line = line, n = first.functions, step = step) };
                        let text = if left.len() == 2 { tf!("{text}, and 1 step more"; text = text) } else if left.len() > 2 { tf!("{text}, and {n} steps more"; text = text, n = left.len() - 1) } else { text };
                        (if featured.contains(&r.name.to_lowercase()) { Level::Error } else { Level::Warning }, text)
                    }
                };
                Some(Trouble { spot: Spot::Program(i), level, text, more: vec![] })
            }).collect();
            add(Of::Files(e), "Scenarios", &x.path, project.enabled, troubles);
        }
        for (e, x) in project.extras.iter().enumerate().filter(|(_, x)| x.kind == ExtraKind::Db) {
            let troubles = x.entries.iter().enumerate().filter_map(|(i, r)| {
                let text = match self.database(r.file.as_deref()?) {
                    Ok(t) if !t.columns.is_empty() => return None,
                    Ok(_) => tf!("The data of {} have not been read yet", r.name),
                    Err(e) => tf!("The rows of {} cannot be read: {e}", r.name; e = e),
                };
                let level = if compared.contains_key(&r.name.to_lowercase()) { Level::Error } else { Level::Warning };
                Some(Trouble { spot: Spot::Program(i), level, text, more: vec![] })
            }).collect();
            add(Of::Files(e), "DBTables", &x.path, project.enabled, troubles);
        }
        out
    }
}
