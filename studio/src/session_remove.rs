//! Taking things out of a project or of the suite, with their files or without them: what goes, and who uses it.

use super::*;
use crate::rename;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};

/// Something of a project, that is known by its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goes {
    /// All the project, out of the suite.
    Project,
    /// An entry of the plan.
    Item(Vec<usize>),
    Test(usize),
    Part(ListKind, usize),
    /// A whole part, by its file: the name mapping, `Script`, `Stores`…
    Whole(PathBuf),
    /// What there is in one of the other parts: a program, an event, a picture, a file… The part, and its place in it.
    Entry(usize, usize),
}

/// Who uses something that is going to go.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub project: String,
    pub file: PathBuf,
    /// It is the project that loses it.
    pub own: bool,
    /// It is in the suite that is open.
    pub here: bool,
    /// The other suites that have it.
    pub suites: Vec<String>,
    /// Its tests, scripts and events that name it. With none, it only has it.
    pub uses: Vec<String>,
}

impl Session {
    /// Its name, as it is asked for.
    pub fn name_of_goes(&self, p: usize, goes: &Goes) -> Option<String> {
        let project = self.project(p).ok()?;
        Some(match goes {
            Goes::Project => project.name.clone(),
            Goes::Item(path) => project.item(path)?.name.clone(),
            Goes::Test(i) => project.keywords.get(*i)?.name.clone(),
            Goes::Part(kind, i) => project.files(*kind).get(*i)?.name.clone(),
            Goes::Whole(f) => stem(f),
            Goes::Entry(e, i) => project.extras.get(*e)?.entries.get(*i)?.name.clone(),
        })
    }

    /// The files that go with it when they are deleted too. The first one is its own.
    pub fn files_of_goes(&self, p: usize, goes: &Goes) -> Vec<PathBuf> {
        let Ok(project) = self.project(p) else { return vec![] };
        match goes {
            Goes::Item(_) => vec![],
            Goes::Test(i) => project.keywords.get(*i).map(|k| k.path.clone()).into_iter().collect(),
            Goes::Part(kind, i) => project.files(*kind).get(*i).map(|k| k.path.clone()).into_iter().collect(),
            Goes::Whole(f) => std::iter::once(f.clone()).chain(self.files_inside(f)).collect(),
            Goes::Entry(e, i) => {
                let Some((kind, Some(file))) = project.extras.get(*e).and_then(|x| Some((x.kind, x.entries.get(*i)?.file.clone()))) else { return vec![] };
                match kind {
                    // The program that is tested is not of the project.
                    suite::ExtraKind::Apps | suite::ExtraKind::Events => vec![],
                    suite::ExtraKind::Xml => vec![file.clone(), crate::xmls::document(&file)],
                    suite::ExtraKind::Db => vec![file.clone(), crate::dbtable::data(&file)],
                    // With its pictures, once each one: several controls may be in the same.
                    suite::ExtraKind::Images => {
                        let mut out = vec![file.clone()];
                        for l in self.image_items(&file).into_iter().flat_map(|i| i.looks) {
                            if !out.contains(&l.file) {
                                out.push(l.file);
                            }
                        }
                        out
                    }
                    _ => vec![file],
                }
            }
            Goes::Project => {
                let home = project.path.parent().map(file_id).unwrap_or_default();
                let inside = suite::files_of(&project.path).into_iter().filter(|f| file_id(f).starts_with(&home) && f.is_file());
                std::iter::once(project.path.clone()).chain(inside).collect()
            }
        }
    }

    /// What a file is in a project.
    fn goes_of(&self, p: usize, file: &Path) -> Option<Goes> {
        let project = self.project(p).ok()?;
        let id = file_id(file);
        let at = |l: &[Listed]| l.iter().position(|l| file_id(&l.path) == id);
        if let Some(i) = at(&project.keywords) {
            return Some(Goes::Test(i));
        }
        for kind in [ListKind::Scripts, ListKind::Tables] {
            if let Some(i) = at(project.files(kind)) {
                return Some(Goes::Part(kind, i));
            }
        }
        let entry = project.extras.iter().enumerate().find_map(|(e, x)| Some(Goes::Entry(e, x.entries.iter().position(|n| n.file.as_deref().is_some_and(|f| file_id(f) == id))?)));
        entry.or_else(|| suite::files_of(&project.path).iter().any(|f| file_id(f) == id).then(|| Goes::Whole(file.into())))
    }

    /// The tests, the scripts, the events and the plan of a project that name something of it, and that will fail without it.
    pub fn users_of(&self, p: usize, goes: &Goes) -> Vec<String> {
        let Ok(project) = self.project(p) else { return vec![] };
        let mut out: Vec<String> = Vec::new();
        let events = |file: &Path| self.answered_by(project, file, None).map(|e| e.1).unwrap_or_default().into_iter().map(|e| tf!("the event {}", e)).collect::<Vec<_>>();
        let planned = |has: &dyn Fn(&suite::Target) -> bool| {
            let mut found = false;
            project.each_item(&mut |_, item, _| found |= project.target(item).is_some_and(|t| has(&t)));
            found.then(|| t!("the execution plan").to_string())
        };
        match goes {
            Goes::Project | Goes::Item(_) => {}
            Goes::Test(i) => {
                // Its entries of the plan go with it.
                let Some(test) = project.keywords.get(*i) else { return vec![] };
                for k in project.keywords.iter().filter(|k| k.key != test.key) {
                    let mut calls = false;
                    if let Some(t) = self.test_now(&k.path) {
                        t.visit(&mut |s| calls |= matches!(&s.kind, Kind::Keyword(n) if n.eq_ignore_ascii_case(&test.name)));
                    }
                    out.extend(calls.then(|| k.name.clone()));
                }
                let own = format!("keywordtests.{}.", test.name.to_lowercase());
                out.extend(project.scripts.iter().filter(|s| self.script_text(&s.path).is_some_and(|t| t.to_lowercase().contains(&own))).map(|s| s.name.clone()));
                out.extend(events(&test.path));
            }
            Goes::Part(kind, i) => {
                let Some(part) = project.files(*kind).get(*i) else { return vec![] };
                let id = file_id(&part.path);
                out.extend(planned(&|t| matches!(t, suite::Target::Routine(s, _) if file_id(&s.path) == id)));
                for k in &project.keywords {
                    let doc = match self.files.get(&file_id(&k.path)) {
                        Some(open) => Some(open.doc.clone()),
                        None => Doc::open(&k.path).ok(),
                    };
                    let uses = doc.zip(self.test_now(&k.path)).and_then(|(d, t)| rename::in_test(&d, &t, *kind, &part.name, "_").ok()).is_some_and(|e| !e.is_empty());
                    out.extend(uses.then(|| k.name.clone()));
                }
                out.extend(project.scripts.iter().filter(|s| file_id(&s.path) != id && self.script_text(&s.path).is_some_and(|t| rename::in_script(crate::languages::Language::of(&s.path), &t, *kind, &part.name, "_", false).is_some())).map(|s| s.name.clone()));
                out.extend(events(&part.path));
            }
            Goes::Whole(f) => out = self.users_of_whole(p, f),
            Goes::Entry(e, i) => {
                let Some((kind, name)) = project.extras.get(*e).and_then(|x| Some((x.kind, x.entries.get(*i)?.name.clone()))) else { return vec![] };
                let group = match kind {
                    suite::ExtraKind::Apps => "testedapps",
                    suite::ExtraKind::Regions => "regions",
                    suite::ExtraKind::Files => "files",
                    suite::ExtraKind::Xml => "xml",
                    suite::ExtraKind::Db => "dbtables",
                    suite::ExtraKind::Objects => "objects",
                    suite::ExtraKind::Images => "imagerepository",
                    suite::ExtraKind::Events => return vec![],
                    suite::ExtraKind::Scenarios => return planned(&|t| matches!(t, suite::Target::Scenarios(f, _) if f.eq_ignore_ascii_case(&name))).into_iter().collect(),
                };
                out = self.uses_in(p, group, &[&name]).remove(0).into_iter().map(|u| u.name).collect();
            }
        }
        out.sort_by_key(|n| n.to_lowercase());
        out.dedup();
        out
    }

    /// Who uses something: in its project and, with `near`, that is when its files go too, also in the rest of the suite and in what is around.
    pub fn places_of(&self, p: usize, goes: &Goes, near: bool) -> Vec<Place> {
        let (Some(suite), Ok(project)) = (&self.suite, self.project(p)) else { return vec![] };
        let place = |file: &Path, here: bool, uses: Vec<String>| Place { project: stem(file), file: file.into(), own: file_id(file) == file_id(&project.path), here, suites: vec![], uses };
        let mut out: Vec<Place> = Vec::new();
        let uses = self.users_of(p, goes);
        if !uses.is_empty() {
            out.push(place(&project.path, true, uses));
        }
        if !near {
            return out;
        }
        let files: Vec<PathBuf> = self.files_of_goes(p, goes);
        let ids: HashSet<PathBuf> = files.iter().map(|f| file_id(f)).collect();
        let used = |session: &Session, p: usize| -> Vec<String> {
            let mut all: Vec<String> = Vec::new();
            for g in files.iter().filter_map(|f| session.goes_of(p, f)).filter(|g| !matches!(g, Goes::Whole(_))) {
                // Only the project that loses the test loses its entries of the plan: the others are left with them.
                if let (Goes::Test(i), Ok(project)) = (&g, session.project(p)) {
                    all.extend(project.keywords.get(*i).filter(|k| !project.entries_of(k).is_empty()).map(|_| t!("the execution plan").to_string()));
                }
                all.extend(session.users_of(p, &g));
            }
            all.sort_by_key(|n| n.to_lowercase());
            all.dedup();
            all
        };
        let has = |project: &Path| suite::files_of(project).iter().any(|f| ids.contains(&file_id(f)));
        let mut seen: HashSet<PathBuf> = HashSet::new();
        for (i, x) in suite.projects.iter().enumerate() {
            seen.insert(file_id(&x.path));
            if i != p && has(&x.path) {
                out.push(place(&x.path, true, used(self, i)));
            }
        }
        // Many projects are read, each one apart from the others.
        let others: Vec<PathBuf> = suite::projects_near(&suite.path).into_iter().filter(|f| !seen.contains(&file_id(f))).collect();
        let next = AtomicUsize::new(0);
        let mut found: Vec<usize> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 6))).map(|_| {
                scope.spawn(|| {
                    let mut own = Vec::new();
                    while let Some((i, f)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, others.get(i)?))) {
                        own.extend(has(f).then_some(i));
                    }
                    own
                })
            }).collect();
            workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
        });
        found.sort_unstable();
        for i in found {
            let apart = Suite { projects: vec![Project::load(&others[i], true)], variables: vec![], listings: Default::default(), owners: Default::default(), path: others[i].clone(), name: String::new() };
            let other = Session { settings: self.settings.clone(), suite: Some(apart), ..Session::default() };
            out.push(place(&others[i], false, used(&other, 0)));
        }
        // In which suites each one is, and those that have the project that goes.
        let own = file_id(&suite.path);
        let whole = *goes == Goes::Project;
        for s in suite::siblings(&suite.path).into_iter().filter(|s| file_id(s) != own) {
            let inside: HashSet<PathBuf> = suite::listed(&s).unwrap_or_default().iter().map(|l| file_id(&l.path)).collect();
            out.iter_mut().filter(|x| inside.contains(&file_id(&x.file))).for_each(|x| x.suites.push(stem(&s)));
            if whole && inside.contains(&file_id(&project.path)) {
                match out.iter_mut().find(|x| x.own) {
                    Some(x) => if !x.suites.contains(&stem(&s)) { x.suites.push(stem(&s)) },
                    None => out.push(Place { suites: vec![stem(&s)], ..place(&project.path, false, vec![]) }),
                }
            }
        }
        out
    }

    /// The same, looked for apart: it may take a while. `wake` is called when it is known.
    pub fn look_for_places(&self, p: usize, goes: &Goes, near: bool, wake: impl FnOnce() + Send + 'static) -> Receiver<Vec<Place>> {
        let (send, receive) = channel();
        let (session, goes) = (self.copy(), goes.clone());
        std::thread::spawn(move || {
            let _ = send.send(session.places_of(p, &goes, near));
            wake();
        });
        receive
    }

    /// Takes it out. With `files`, they go to the Recycle Bin when the suite is saved, although others have them: who asks has been told.
    pub fn take_out(&mut self, p: usize, goes: &Goes, files: bool) -> Result<(), String> {
        let project = self.project(p)?.path.clone();
        let gone = if files { self.files_of_goes(p, goes) } else { vec![] };
        match goes {
            Goes::Whole(f) => return self.remove_whole(p, f, files),
            Goes::Project => self.remove_project(p)?,
            Goes::Item(path) => self.remove_items(p, &Steps::one(path).ok_or(t!("that item is no longer there"))?)?,
            Goes::Test(i) => self.remove_test(p, *i)?,
            Goes::Part(kind, i) => self.remove_part(p, *kind, *i)?,
            Goes::Entry(e, i) => {
                let extra = self.project(p)?.extras.get(*e).ok_or(t!("it is no longer there"))?;
                let (list, kind) = (extra.path.clone(), extra.kind);
                let name = extra.entries.get(*i).ok_or(t!("it is no longer there"))?.name.clone();
                match kind {
                    suite::ExtraKind::Apps => self.remove_program(&list, *i)?,
                    suite::ExtraKind::Events => self.remove_event(p, &name)?,
                    suite::ExtraKind::Scenarios => self.remove_feature(p, *i)?,
                    suite::ExtraKind::Images => self.remove_image_set(&list, *i)?,
                    _ => self.remove_region(&list, *i)?,
                }
            }
        }
        self.leaving.extend(gone.into_iter().map(|f| (f, project.clone())));
        Ok(())
    }

    /// Whether a project of the suite has a file, once everything is saved: it has come back, or it never went.
    pub(super) fn still_has(&self, project: &Path, file: &Path) -> bool {
        let id = file_id(project);
        let there = self.suite.as_ref().is_some_and(|s| s.projects.iter().any(|p| file_id(&p.path) == id));
        there && (file_id(file) == id || suite::files_of(project).iter().any(|f| file_id(f) == file_id(file)))
    }
}
