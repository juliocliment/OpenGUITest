//! Files of the projects: other names for them, and new scripts and tables.

use super::*;
use crate::{create, rename};

/// The lists of a project, saved or not.
pub(super) struct Belongings {
    pub(super) project: PathBuf,
    pub(super) lists: Vec<(ListKind, PathBuf, Vec<Listed>)>,
}

impl Belongings {
    fn files(&self, kind: ListKind) -> impl Iterator<Item = &Listed> {
        self.lists.iter().filter(move |l| l.0 == kind).flat_map(|l| &l.2)
    }
}

/// Files to be made, with their text, and changes in others.
pub(super) type NewAndChanged = (Vec<(PathBuf, String)>, Vec<(PathBuf, Vec<Edit>)>);

/// What a file is, to say it.
pub fn kind_name(kind: ListKind) -> &'static str {
    match kind {
        ListKind::Keywords => "test",
        ListKind::Scripts => "script",
        ListKind::Tables => t!("table"),
    }
}

/// The parameters of the plan of a project that take a variable of the project, or of the suite.
fn given_by<'a>(project: &'a Project, name: &'a str, of_suite: bool) -> Vec<&'a Field> {
    fn walk<'a>(items: &'a [suite::TestItem], out: &mut Vec<&'a Field>) {
        for i in items {
            out.extend(&i.parameters);
            walk(&i.children, out);
        }
    }
    let mut all = Vec::new();
    walk(&project.items, &mut all);
    all.retain(|f| f.format == Format::Variable && f.of_suite == of_suite && f.value.eq_ignore_ascii_case(name));
    all
}

/// The plan of a project as one more of those that use a variable.
fn plan_that_uses(project: &Project, name: &str, of_suite: bool) -> Option<Listed> {
    (!given_by(project, name, of_suite).is_empty()).then(|| Listed { name: tf!("the plan of {}", project.name), key: String::new(), path: project.path.clone(), folder: vec![] })
}

/// Another name for that variable in the plan.
fn in_plan(project: &Project, old: &str, new: &str, of_suite: bool) -> Result<Vec<Edit>, String> {
    given_by(project, old, of_suite).into_iter().map(|f| f.set(new)).collect::<Result<Vec<_>, _>>().map(|e| e.concat())
}

impl Session {
    /// The lists of all the projects next to the suite: a file may be of several.
    pub(super) fn belongings(&self) -> Vec<Belongings> {
        let Some(suite) = &self.suite else { return vec![] };
        suite::projects_near(&suite.path).into_iter().map(|project| {
            let lists = Project::load(&project, true).lists.into_iter().map(|(kind, list)| {
                let files = match self.files.get(&file_id(&list)) {
                    Some(open) if !open.doc.is_empty() => suite::list_of(&open.doc),
                    _ => suite::listed(&list).unwrap_or_default(),
                };
                (kind, list, files)
            }).collect();
            let mut lists: Vec<_> = lists;
            // The list of tables may have been made here, and not be saved yet.
            if self.files.contains_key(&file_id(&project)) && !lists.iter().any(|l| l.0 == ListKind::Tables) {
                lists.extend(self.tables_of(&project).map(|(list, files)| (ListKind::Tables, list, files)));
            }
            Belongings { project, lists }
        }).collect()
    }

    /// Tests, scripts or tables that some project next to the suite has and this one does not, each one once: name and file.
    pub fn parts_near(&self, p: usize, kinds: &[ListKind]) -> Vec<(ListKind, String, PathBuf)> {
        let Ok(project) = self.project(p) else { return vec![] };
        let mut seen: std::collections::HashSet<PathBuf> = kinds.iter().flat_map(|k| project.files(*k)).map(|l| file_id(&l.path)).collect();
        let mut out = Vec::new();
        for b in self.belongings() {
            for (kind, _, files) in b.lists.into_iter().filter(|l| kinds.contains(&l.0)) {
                out.extend(files.into_iter().filter(|f| seen.insert(file_id(&f.path)) && f.path.is_file()).map(|f| (kind, f.name, f.path)));
            }
        }
        let place = |k: ListKind| kinds.iter().position(|x| *x == k);
        out.sort_by_key(|(k, name, _)| (place(*k), name.to_lowercase()));
        out
    }

    /// The folder that has the suite and what goes with it.
    pub fn home(&self) -> Option<PathBuf> {
        self.suite.as_ref().map(|s| crate::around::home(&s.path))
    }

    /// Programs that other projects next to the suite open and this one does not, that are in this computer.
    pub fn programs_near(&self, p: usize) -> Vec<(String, PathBuf)> {
        let of = |project: &Project| -> Vec<(String, PathBuf)> {
            project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Apps).flat_map(|x| x.entries.iter().map(move |e| (x, e))).map(|(x, e)| {
                let field = |i: usize| e.fields.get(i).map_or("", |f| f.value.as_str());
                (e.name.clone(), crate::apps::located(&x.path, project.path.parent(), field(crate::apps::FOLDER), field(crate::apps::PROGRAM), None))
            }).collect()
        };
        let (Some(suite), Ok(own)) = (&self.suite, self.project(p)) else { return vec![] };
        let mut seen: std::collections::HashSet<PathBuf> = of(own).iter().map(|x| file_id(&x.1)).collect();
        let mut out: Vec<_> = suite::projects_near(&suite.path).iter().flat_map(|f| of(&Project::load(f, true))).filter(|x| seen.insert(file_id(&x.1)) && x.1.is_file()).collect();
        out.sort_by_key(|x| x.0.to_lowercase());
        out
    }

    /// The maps of names of the projects next to the suite.
    pub fn maps_near(&self) -> Vec<(String, PathBuf)> {
        let Some(suite) = &self.suite else { return vec![] };
        let mut seen = std::collections::HashSet::new();
        suite::projects_near(&suite.path).iter().flat_map(|f| Project::load(f, true).maps).filter(|m| seen.insert(file_id(m)) && m.is_file()).map(|m| (stem(&m), m)).collect()
    }

    /// Projects next to the suite that are not in it.
    pub fn projects_near(&self) -> Vec<PathBuf> {
        let Some(suite) = &self.suite else { return vec![] };
        suite::projects_near(&suite.path).into_iter().filter(|f| !suite.projects.iter().any(|p| file_id(&p.path) == file_id(f))).collect()
    }

    /// What a list has now, saved or not.
    pub(super) fn list_now(&self, list: &Path) -> Vec<Listed> {
        match self.files.get(&file_id(list)) {
            Some(open) if open.doc.is_empty() => vec![],
            Some(open) => suite::list_of(&open.doc),
            None => suite::listed(list).unwrap_or_default(),
        }
    }

    /// The list of tables of a project, and what is in it, as its files are now.
    pub(super) fn tables_of(&self, project: &Path) -> Option<(PathBuf, Vec<Listed>)> {
        let inside = |list: &Path, extension: &str| self.list_now(list).into_iter().map(|l| l.path).find(|p| suite::has_extension(p, extension));
        let list = inside(&inside(project, "tcStores")?, "tcTbls")?;
        let gone = self.files.get(&file_id(&list)).is_some_and(|o| o.doc.is_empty());
        (!gone).then(|| (list.clone(), self.list_now(&list)))
    }

    /// Where the list of tables of a project is or, when it has none, where TestComplete would make it.
    fn place_of_tables(&self, project: &Project) -> PathBuf {
        if let Some(list) = project.list(ListKind::Tables) {
            return list.clone();
        }
        self.free_list(&self.place_of_stores(&project.path).join("Tables").join("Tables.tcTbls"))
    }

    /// Where a new list goes: one that was taken out of the project stays on the disk, and the new one goes to another folder. TestComplete does not open a list whose
    /// file has another name.
    pub(super) fn free_list(&self, list: &Path) -> PathBuf {
        let (name, file) = (stem(list), list.file_name().unwrap_or_default());
        let own = list.parent().unwrap_or(Path::new(""));
        // Most of them have a folder with their name; the others are loose in that of `Stores`.
        let beside = if own.file_name().is_some_and(|f| f.eq_ignore_ascii_case(&name)) { own.parent().unwrap_or(own) } else { own };
        std::iter::once(list.to_path_buf()).chain((2..1000).map(|n| beside.join(format!("{name}_{n}")).join(file))).find(|f| self.free_file(f).is_ok()).unwrap_or_else(|| list.into())
    }

    /// The same, of that of the keyword tests or the scripts.
    pub(super) fn place_of_list(&self, project: &Project, kind: ListKind) -> Option<PathBuf> {
        let (folder, name) = match kind { ListKind::Keywords => ("KeywordTests", "KeywordTests.tcKDT"), ListKind::Scripts => ("Script", "Script.tcScript"), ListKind::Tables => return None };
        Some(self.free_list(&project.path.with_file_name(folder).join(name)))
    }

    /// Gives a project the list of keyword tests, or of scripts, that it does not have.
    pub(super) fn new_list(&mut self, p: usize, kind: ListKind) -> Result<PathBuf, String> {
        let project = self.project(p)?;
        let (own, list, tests) = (project.path.clone(), self.place_of_list(project, kind).ok_or(t!("it is no longer there"))?, kind == ListKind::Keywords);
        self.open_list(&own)?;
        let edits = lists::add_tests_or_scripts(self.doc(&own)?, tests, &new_id(), &list)?;
        self.apply_new(&[(list.clone(), lists::new_tests_or_scripts(tests))], vec![(own, edits)])?;
        Ok(list)
    }

    /// The `Stores` of a project.
    pub fn stores_of(&self, p: usize) -> Option<PathBuf> {
        self.list_now(&self.project(p).ok()?.path).into_iter().map(|l| l.path).find(|f| suite::has_extension(f, "tcStores"))
    }

    /// Folder of the `Stores` of a project or, when it has none, where TestComplete would make it.
    pub(super) fn place_of_stores(&self, project: &Path) -> PathBuf {
        let stores = self.list_now(project).into_iter().map(|l| l.path).find(|p| suite::has_extension(p, "tcStores"));
        stores.as_deref().and_then(Path::parent).map_or_else(|| project.with_file_name("Stores"), Path::to_path_buf)
    }

    /// The list of pictures, or of files, of a project, as its files are now.
    pub(super) fn stored_of(&self, project: &Path, what: crate::regions::Stored) -> Option<PathBuf> {
        let inside = |list: &Path, extension: &str| self.list_now(list).into_iter().map(|l| l.path).find(|p| suite::has_extension(p, extension));
        let list = inside(&inside(project, "tcStores")?, what.extension())?;
        (!self.files.get(&file_id(&list)).is_some_and(|o| o.doc.is_empty())).then_some(list)
    }

    /// Pictures that are next to those of a project, and are not in its list.
    pub fn pictures_near(&self, p: usize) -> Vec<(String, PathBuf)> {
        let Ok(project) = self.project(p) else { return vec![] };
        let list = project.extras.iter().find(|x| x.kind == suite::ExtraKind::Regions);
        let folder = list.map_or_else(|| self.place_of_stores(&project.path).join("Regions"), |x| x.path.with_extension(""));
        let taken: std::collections::HashSet<PathBuf> = list.into_iter().flat_map(|x| &x.entries).filter_map(|e| e.file.as_deref().map(file_id)).collect();
        let files = std::fs::read_dir(folder).into_iter().flatten().filter_map(|f| Some(f.ok()?.path()));
        let mut out: Vec<_> = files.filter(|f| suite::has_extension(f, "png") && !taken.contains(&file_id(f))).map(|f| (stem(&f), f)).collect();
        out.sort_by_key(|x| x.0.to_lowercase());
        out
    }

    /// Puts tables in the list of a project. One that has no list, or not even `Stores`, gets them, as when TestComplete adds
    /// its first table. Returns the files that have to be made, and the other changes.
    pub(super) fn list_tables(&mut self, p: usize, tables: &[Listed]) -> Result<NewAndChanged, String> {
        let project = self.project(p)?;
        let (own, list, there) = (project.path.clone(), self.place_of_tables(project), project.list(ListKind::Tables).is_some());
        if there {
            self.open_list(&list)?;
            return Ok((vec![], vec![(list.clone(), lists::add_files(self.doc(&list)?, tables)?)]));
        }
        self.list_in_stores(&own, &list, lists::new_tables(), &|d| lists::add_files(d, tables), lists::add_tables)
    }

    /// A new list in the `Stores` of a project, that is made too when it is not there. `add` puts the list in it.
    pub(super) fn list_in_stores(&mut self, own: &Path, list: &Path, text: String, fill: &dyn Fn(&Doc) -> Result<Vec<Edit>, String>, add: fn(&Doc, &str, &Path) -> Result<Vec<Edit>, String>) -> Result<NewAndChanged, String> {
        let made = |file: &Path, text: String, edits: &dyn Fn(&Doc) -> Result<Vec<Edit>, String>| -> Result<(PathBuf, String), String> {
            self.free_file(file)?;
            let mut doc = Doc::create(file);
            doc.apply(vec![Edit { range: 0..0, text }])?;
            let edits = edits(&doc)?;
            doc.apply(edits)?;
            Ok((file.to_path_buf(), doc.text().to_string()))
        };
        let mut new = vec![made(list, text, fill)?];
        let stores = self.list_now(own).into_iter().map(|l| l.path).find(|f| suite::has_extension(f, "tcStores"));
        // What names the others goes last: when it is read, they are there.
        let last = match stores {
            Some(stores) => {
                self.open_list(&stores)?;
                (stores.clone(), add(self.doc(&stores)?, &new_id(), list)?)
            }
            None => {
                let stores = self.free_list(&own.with_file_name("Stores").join("Stores.tcStores"));
                new.push(made(&stores, lists::new_stores(), &|d| add(d, &new_id(), list))?);
                self.open_list(own)?;
                (own.to_path_buf(), lists::add_stores(self.doc(own)?, &new_id(), &stores)?)
            }
        };
        Ok((new, vec![last]))
    }

    /// Text of a file as it is now, to know whether it has to be opened.
    pub(crate) fn text_now(&self, path: &Path) -> Option<String> {
        match self.files.get(&file_id(path)) {
            Some(open) => Some(open.doc.text().to_string()),
            None => crate::xml::read_text(path).ok(),
        }
    }

    /// The whole text of a file that is open, or nothing when it has been taken away.
    #[doc(hidden)]
    pub fn text_for_tests(&self, path: &Path) -> Option<String> {
        self.files.get(&file_id(path)).filter(|f| !f.doc.is_empty()).map(|f| f.doc.text().to_string())
    }

    /// Whether a file can be made: neither in the disk nor waiting to be saved.
    pub(super) fn free_file(&self, path: &Path) -> Result<(), String> {
        // One that is waiting to be taken away leaves its place.
        match self.files.get(&file_id(path)) {
            Some(open) if open.doc.is_empty() => Ok(()),
            None if !path.exists() => Ok(()),
            _ => Err(tf!("{} already exists", path.display())),
        }
    }

    /// Puts files that did not exist, together with other changes, as a single step to undo.
    pub(super) fn apply_new(&mut self, new: &[(PathBuf, String)], others: Vec<(PathBuf, Vec<Edit>)>) -> Result<(), String> {
        let mut changes = Vec::new();
        let mut fresh = Vec::new();
        for (path, text) in new {
            let id = file_id(path);
            if !self.files.contains_key(&id) {
                self.files.insert(id.clone(), Open { doc: Doc::create(path), test: None, table: None });
                fresh.push(id.clone());
            }
            // It may be one that was taken away before.
            let old = self.files[&id].doc.text().len();
            changes.push((path.clone(), vec![Edit { range: 0..old, text: text.clone() }]));
        }
        changes.extend(others);
        self.apply(changes).inspect_err(|_| fresh.iter().for_each(|id| drop(self.files.remove(id))))
    }

    /// Gives another name to a test, a script or a table: to its file, in the projects that have it, and wherever it is
    /// used. Returns its new file and how many others change.
    pub fn rename_file(&mut self, kind: ListKind, file: &Path, new: &str) -> Result<(PathBuf, usize), String> {
        let new = lists::valid_name(kind_name(kind), new)?.to_string();
        let (id, all) = (file_id(file), self.belongings());
        let old = all.iter().flat_map(|b| b.files(kind)).find(|l| file_id(&l.path) == id).ok_or(t!("that file is not in any project"))?.name.clone();
        if old == new {
            return Ok((file.into(), 0));
        }
        if old.eq_ignore_ascii_case(&new) {
            return Err(t!("only the case of the name changes: for Windows it is the same").into());
        }
        let extension = file.extension().unwrap_or_default().to_string_lossy();
        let target = file.with_file_name(format!("{new}.{extension}"));
        self.free_file(&target)?;
        let (having, others): (Vec<_>, Vec<_>) = all.into_iter().partition(|b| b.files(kind).any(|l| file_id(&l.path) == id));
        if let Some(b) = having.iter().find(|b| b.files(kind).any(|l| l.name.eq_ignore_ascii_case(&new))) {
            return Err(tf!("the project {} already has {} {new}", stem(&b.project), if kind == ListKind::Tables { t!("a table called") } else { t!("another one called") }; new = new));
        }
        let mut changes: Vec<(PathBuf, Vec<Edit>)> = Vec::new();
        // Those that may use it are in its projects.
        let mut seen = vec![id.clone()];
        let low = old.to_lowercase();
        for (user, of) in having.iter().flat_map(|b| [ListKind::Keywords, ListKind::Scripts].into_iter().flat_map(|k| b.files(k).map(move |l| (l, k)))) {
            let user_id = file_id(&user.path);
            if seen.contains(&user_id) {
                continue;
            }
            seen.push(user_id.clone());
            if !self.text_now(&user.path).is_some_and(|t| t.to_lowercase().contains(&low)) {
                continue;
            }
            let edits = if of == ListKind::Keywords {
                self.open_test(&user.path)?;
                rename::in_test(self.doc(&user.path)?, self.test(&user.path).ok_or(t!("a test cannot be read"))?, kind, &old, &new)?
            } else {
                self.open_script(&user.path)?;
                let text = self.script(&user.path).unwrap_or_default();
                self.check_script(kind, &user.name, &text, &old)?;
                rename::in_code(&text, kind, &old, &new).map(|t| self.files[&user_id].doc.retype(&t)).unwrap_or_default()
            };
            if edits.is_empty() {
                continue;
            }
            // In another project, that name may be the one of another file.
            if let Some(b) = others.iter().find(|b| b.files(of).any(|l| file_id(&l.path) == user_id) && b.files(kind).any(|l| l.name.eq_ignore_ascii_case(&old))) {
                return Err(tf!("{} uses it, and is also in the project {}, where {old} is another file", user.name, stem(&b.project); old = old));
            }
            changes.push((user.path.clone(), edits));
        }
        for b in &having {
            for (k, list, files) in b.lists.iter().filter(|l| l.0 == kind) {
                let Some(entry) = files.iter().find(|l| file_id(&l.path) == id) else { continue };
                if changes.iter().all(|c| file_id(&c.0) != file_id(list)) {
                    self.open_list(list)?;
                    let name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    changes.push((list.clone(), rename::in_list(self.doc(list)?, &entry.key, &new, &name)?));
                }
                if *k == ListKind::Keywords {
                    self.open_list(&b.project)?;
                    let edits = rename::in_plan(self.doc(&b.project)?, &entry.key, &old, &new);
                    if !edits.is_empty() {
                        changes.push((b.project.clone(), edits));
                    }
                    // And in what it answers.
                    for events in self.list_now(&b.project).into_iter().map(|l| l.path).filter(|f| suite::has_extension(f, "tcAX") && (f.is_file() || self.files.contains_key(&file_id(f)))).collect::<Vec<_>>() {
                        self.open_list(&events)?;
                        let edits = crate::events::rename_test(self.doc(&events)?, &entry.key, &new);
                        if !edits.is_empty() {
                            changes.push((events, edits));
                        }
                    }
                }
            }
        }
        let text = self.renamed_text(kind, file, &old, &new)?;
        changes.push((file.into(), self.doc(file)?.removal()));
        let count = changes.len() - 1;
        self.apply_new(&[(target.clone(), text)], changes)?;
        Ok((target, count))
    }

    /// In a script, a name of its own that is like the one of a unit hides it: it is not known which one is meant.
    fn check_script(&self, kind: ListKind, name: &str, text: &str, old: &str) -> Result<(), String> {
        let hides = kind == ListKind::Scripts && crate::syntax::parse_unit(name, text).is_ok_and(|u| {
            let is = |n: &str| n.eq_ignore_ascii_case(old);
            u.globals.iter().any(|g| is(&g.name)) || u.routines.iter().any(|r| r.params.iter().any(|p| is(&p.name)) || r.locals.iter().any(|l| is(&l.name)))
        });
        // Without a use of the unit there is nothing to confuse.
        if hides && rename::in_code(text, kind, old, "_").is_some() {
            return Err(tf!("the script {name} has a variable or a parameter also called {old}: change it first"; name = name, old = old));
        }
        Ok(())
    }

    /// What the file has inside with its new name.
    fn renamed_text(&mut self, kind: ListKind, file: &Path, old: &str, new: &str) -> Result<String, String> {
        match kind {
            ListKind::Keywords => self.open_test(file)?,
            ListKind::Scripts => self.open_script(file)?,
            ListKind::Tables => self.open_list(file)?,
        }
        let doc = self.doc(file)?;
        let edits = match kind {
            ListKind::Keywords => rename::in_test(doc, self.test(file).ok_or(t!("that test cannot be read"))?, kind, old, new)?,
            ListKind::Scripts => {
                self.check_script(kind, old, &doc.plain(), old)?;
                rename::in_code(&doc.plain(), kind, old, new).map(|t| doc.retype(&t)).unwrap_or_default()
            }
            ListKind::Tables => rename::in_table(doc, old, new),
        };
        let mut copy = Doc::create(file);
        copy.apply(vec![Edit { range: 0..0, text: doc.text().into() }])?;
        copy.apply(edits)?;
        Ok(copy.text().into())
    }

    /// Folders where the files of a kind are, the most used first, and the one of their list.
    pub fn folders_of(&self, p: usize, kind: ListKind) -> Vec<PathBuf> {
        let Ok(project) = self.project(p) else { return vec![] };
        let mut count: Vec<(PathBuf, usize)> = Vec::new();
        // A project without tables may have them.
        let list = if kind == ListKind::Tables { Some(self.place_of_tables(project)) } else { project.list(kind).cloned().or_else(|| self.place_of_list(project, kind)) };
        let own = list.iter().filter_map(|l| l.parent()).map(|f| (f.to_path_buf(), 0));
        for (f, n) in project.files(kind).iter().filter_map(|k| k.path.parent()).map(|f| (f.to_path_buf(), 1)).chain(own) {
            match count.iter_mut().find(|(g, _)| file_id(g) == file_id(&f)) {
                Some((_, m)) => *m += n,
                None => count.push((f, n)),
            }
        }
        count.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        count.into_iter().map(|c| c.0).collect()
    }

    /// Creates a script or a table in a project, from its text. Returns its file.
    fn create_file(&mut self, p: usize, kind: ListKind, name: &str, folder: &Path, extension: &str, text: String) -> Result<PathBuf, String> {
        self.as_one(|s| s.create_file_in(p, kind, name, folder, extension, text))
    }

    fn create_file_in(&mut self, p: usize, kind: ListKind, name: &str, folder: &Path, extension: &str, text: String) -> Result<PathBuf, String> {
        let project = self.project(p)?;
        if project.files(kind).iter().any(|l| l.name.eq_ignore_ascii_case(name)) {
            return Err(tf!("the project already has {} called {name}", if kind == ListKind::Tables { t!("a table") } else { t!("a script") }; name = name));
        }
        let path = folder.join(format!("{name}.{extension}"));
        self.free_file(&path)?;
        let own = kind == ListKind::Scripts && project.list(kind).is_none() || kind == ListKind::Tables && self.place_of_tables(project).parent().is_some_and(|f| file_id(f) == file_id(folder));
        if !folder.is_dir() && !own {
            return Err(tf!("the folder {} does not exist", folder.display()));
        }
        let entry = Listed { name: name.into(), key: new_id(), path: path.clone(), folder: vec![] };
        let (mut new, changes) = if kind == ListKind::Tables {
            self.list_tables(p, &[entry])?
        } else {
            let list = match project.list(kind) {
                Some(l) => l.clone(),
                None => self.new_list(p, kind)?,
            };
            self.open_list(&list)?;
            (vec![], vec![(list.clone(), lists::add_files(self.doc(&list)?, &[entry])?)])
        };
        new.insert(0, (path.clone(), text));
        self.apply_new(&new, changes)?;
        Ok(path)
    }

    /// Puts in a project a script or a table that is already in the disk.
    pub fn add_part(&mut self, p: usize, kind: ListKind, file: &Path) -> Result<(), String> {
        self.as_one(|s| s.add_part_in(p, kind, file))
    }

    fn add_part_in(&mut self, p: usize, kind: ListKind, file: &Path) -> Result<(), String> {
        let project = self.project(p)?;
        let name = stem(file);
        if let Some(other) = project.files(kind).iter().find(|l| file_id(&l.path) == file_id(file) || l.name.eq_ignore_ascii_case(&name)) {
            return Err(if file_id(&other.path) == file_id(file) { tf!("the project already has {name}"; name = name) } else { tf!("the project already has another one called {name}: {}", other.path.display(); name = name) });
        }
        // TestComplete only admits those of the language of the project.
        if kind == ListKind::Scripts && Language::of(file) != project.language {
            return Err(tf!("the scripts of the project are of {}, and this one is of {}", Language::called(project.language), Language::called(Language::of(file))));
        }
        let read = if kind == ListKind::Tables { self.open_table(file).is_ok() && self.table(file).is_some() } else { self.script_text(file).is_some() };
        if !read {
            return Err(tf!("{} cannot be read", file.display()));
        }
        let entry = Listed { name, key: new_id(), path: file.to_path_buf(), folder: vec![] };
        let (new, changes) = if kind == ListKind::Tables {
            self.list_tables(p, &[entry])?
        } else {
            let project = self.project(p)?;
            let list = match project.list(kind) {
                Some(l) => l.clone(),
                None => self.new_list(p, kind)?,
            };
            self.open_list(&list)?;
            (vec![], vec![(list.clone(), lists::add_files(self.doc(&list)?, &[entry])?)])
        };
        self.apply_new(&new, changes)
    }

    /// Whether a project cannot change its language any more: it has scripts or tests, that are written in it.
    pub fn has_language(&self, p: usize) -> bool {
        self.project(p).is_ok_and(|p| !p.scripts.is_empty() || !p.keywords.is_empty())
    }

    /// Creates a script in a language. TestComplete only admits one in each project: a project that has nothing yet takes it.
    pub fn create_script_in(&mut self, p: usize, name: &str, folder: &Path, language: Option<Language>) -> Result<PathBuf, String> {
        let now = self.project(p)?.language;
        if now == language {
            return self.create_script(p, name, folder, None);
        }
        if self.has_language(p) {
            return Err(tf!("the scripts of the project are of {}, and this one is of {}", Language::called(now), Language::called(language)));
        }
        self.as_one(|s| {
            let file = s.project(p)?.path.clone();
            s.open_list(&file)?;
            let edits = suite::with_language(s.doc(&file)?, language)?;
            s.apply(vec![(file, edits)])?;
            s.create_script(p, name, folder, None)
        })
    }

    /// Creates a script with a routine to begin with, or as a copy of another one.
    pub fn create_script(&mut self, p: usize, name: &str, folder: &Path, copy_of: Option<&Path>) -> Result<PathBuf, String> {
        let name = lists::valid_name("script", name)?.to_string();
        let text = match copy_of {
            Some(f) => {
                self.open_script(f)?;
                self.renamed_text(ListKind::Scripts, f, &stem(f), &name)?
            }
            // As nearly all of them: with the mark of UTF-8 and the line breaks of Windows.
            None => Language::blank(self.project(p)?.language).into(),
        };
        self.create_file(p, ListKind::Scripts, &name, folder, Language::ending(self.project(p)?.language), text)
    }

    /// Creates a table: a copy of another one, or an empty one with these columns and rows.
    pub fn create_table(&mut self, p: usize, name: &str, folder: &Path, copy_of: Option<&Path>, object: &str, size: (usize, usize)) -> Result<PathBuf, String> {
        let name = lists::valid_name(t!("table"), name)?.to_string();
        let text = match copy_of {
            Some(f) => {
                self.open_table(f)?;
                self.renamed_text(ListKind::Tables, f, &stem(f), &name)?
            }
            None => table::new_table(&name, object, size)?,
        };
        self.create_file(p, ListKind::Tables, &name, folder, "tcTbl", text)
    }

    /// Creates a table with what a control has.
    pub fn create_table_with(&mut self, p: usize, name: &str, folder: &Path, object: &str, shown: &table::Shown, partial: bool) -> Result<PathBuf, String> {
        let name = lists::valid_name(t!("table"), name)?.to_string();
        let text = table::table_with(&name, object, shown, partial)?;
        self.create_file(p, ListKind::Tables, &name, folder, "tcTbl", text)
    }

    /// A project is not open until something of it changes; a test is, since it is shown.
    pub(super) fn open_declaring(&mut self, file: &Path) -> Result<(), String> {
        if self.project_at(file).is_some() || self.is_suite(file) { self.open_list(file) } else { Ok(()) }
    }

    /// The defaults of the parameters of each test, by its file and its name in lower case.
    pub fn defaults(&self) -> Defaults {
        let mut out = HashMap::new();
        for k in self.suite.iter().flat_map(|s| &s.projects).flat_map(|p| &p.keywords) {
            let id = file_id(&k.path);
            if !out.contains_key(&id) && let Some(t) = self.test_now(&k.path) {
                out.insert(id, t.parameters.iter().map(|d| (d.field.name.to_lowercase(), d.field.value.clone())).collect());
            }
        }
        out
    }

    /// How many steps of each kind the tests of the suite have.
    pub fn steps_used(&self) -> HashMap<&'static str, usize> {
        let (mut seen, mut out) = (std::collections::HashSet::new(), HashMap::new());
        for k in self.suite.iter().flat_map(|s| &s.projects).flat_map(|p| &p.keywords) {
            if seen.insert(file_id(&k.path)) && let Some(t) = self.test_now(&k.path) {
                crate::steps::count_kinds(&t, &mut out);
            }
        }
        out
    }

    /// Tests and scripts of a project that use one of its variables, and its plan.
    pub fn uses_of_variable(&self, p: usize, name: &str) -> Vec<Listed> {
        let Ok(project) = self.project(p) else { return vec![] };
        let low = name.to_lowercase();
        let named = |l: &&Listed| self.text_now(&l.path).is_some_and(|t| t.to_lowercase().contains(&low));
        let tests = project.keywords.iter().filter(named).filter(|k| self.test_now(&k.path).is_some_and(|t| rename::variable_in_test(&t, name, "_").is_ok_and(|e| !e.is_empty())));
        let scripts = project.scripts.iter().filter(named).filter(|s| self.script_text(&s.path).is_some_and(|t| rename::variable_in_code(&t, name, "_").is_some()));
        tests.chain(scripts).cloned().chain(plan_that_uses(project, name, false)).collect()
    }

    /// Tests and scripts of the projects of the suite that use one of its variables.
    pub fn uses_of_suite_variable(&self, name: &str) -> Vec<Listed> {
        let mut seen = std::collections::HashSet::new();
        let low = name.to_lowercase();
        let plans = self.suite.iter().flat_map(|s| &s.projects).filter_map(|p| plan_that_uses(p, name, true));
        self.suite.iter().flat_map(|s| &s.projects).flat_map(|p| p.keywords.iter().chain(&p.scripts)).filter(|l| {
            if !seen.insert(file_id(&l.path)) || !self.text_now(&l.path).is_some_and(|t| t.to_lowercase().contains(&low)) {
                return false;
            }
            if crate::languages::is_script(&l.path) {
                return self.script_text(&l.path).is_some_and(|t| rename::suite_variable_in_code(&t, name, "_").is_some());
            }
            let mut found = false;
            if let Some(t) = self.test_now(&l.path) {
                t.visit(&mut |s| found |= s.fields.iter().any(|f| f.of_suite && f.variable().is_some_and(|v| v.eq_ignore_ascii_case(name)) || matches!(f.format, Format::Code | Format::Snippet) && rename::suite_variable_in_code(&f.value, name, "_").is_some()));
            }
            found
        }).cloned().chain(plans).collect()
    }

    /// Another name for a variable of the suite, also where its projects use it. Not when one of them is in another suite, that has its own variables.
    pub(super) fn rename_suite_variable(&mut self, index: usize, old: &str, new: &str) -> Result<usize, String> {
        let own = self.suite.as_ref().ok_or(t!("no suite is open"))?.path.clone();
        let mut changes = vec![(own.clone(), edit::rename_declared(self.doc(&own)?, true, index, new)?)];
        let users = if old.eq_ignore_ascii_case(new) { vec![] } else { self.uses_of_suite_variable(old) };
        if !users.is_empty() {
            let belongings = self.belongings();
            for other in crate::around::around(&own).suites.iter().filter(|s| file_id(s) != file_id(&own)) {
                let projects: Vec<PathBuf> = suite::listed(other).unwrap_or_default().iter().map(|l| file_id(&l.path)).collect();
                let files = || belongings.iter().filter(|b| projects.contains(&file_id(&b.project))).flat_map(|b| &b.lists).flat_map(|l| &l.2);
                if let Some(u) = users.iter().find(|u| files().any(|l| file_id(&l.path) == file_id(&u.path))) {
                    return Err(tf!("{} uses {old}, and is also in the suite {}: changing it here would break it there", u.name, stem(other); old = old));
                }
            }
        }
        for u in &users {
            if let Some(p) = self.project_at(&u.path) {
                self.open_list(&u.path)?;
                let edits = in_plan(self.project(p)?, old, new, true)?;
                changes.push((u.path.clone(), edits));
                continue;
            }
            let edits = if crate::languages::is_script(&u.path) {
                self.open_script(&u.path)?;
                let text = self.script(&u.path).unwrap_or_default();
                rename::suite_variable_in_code(&text, old, new).map(|t| self.files[&file_id(&u.path)].doc.retype(&t)).unwrap_or_default()
            } else {
                self.open_test(&u.path)?;
                let (mut edits, mut wrong) = (Vec::new(), None);
                self.test(&u.path).ok_or(t!("a test cannot be read"))?.visit(&mut |s| {
                    for f in s.fields.iter().filter(|f| f.of_suite || matches!(f.format, Format::Code | Format::Snippet)) {
                        let now = if f.of_suite { f.value.eq_ignore_ascii_case(old).then(|| new.to_string()) } else { rename::suite_variable_in_code(&f.value, old, new) };
                        match now.map(|c| f.set(&c)) {
                            Some(Ok(e)) => edits.extend(e),
                            Some(Err(e)) => wrong = Some(e),
                            None => {}
                        }
                    }
                });
                if let Some(e) = wrong {
                    return Err(e);
                }
                edits
            };
            changes.push((u.path.clone(), edits));
        }
        self.apply(changes)?;
        Ok(users.len())
    }

    pub(super) fn rename_project_variable(&mut self, p: usize, index: usize, old: &str, new: &str) -> Result<usize, String> {
        let file = self.project(p)?.path.clone();
        let mut changes = vec![(file.clone(), edit::rename_declared(self.doc(&file)?, true, index, new)?)];
        let users = if old.eq_ignore_ascii_case(new) { vec![] } else { self.uses_of_variable(p, old) };
        if !users.is_empty() {
            // A shared test uses the variable of the project that runs it: all of them have to agree.
            let own = file_id(&file);
            for b in self.belongings().iter().filter(|b| file_id(&b.project) != own) {
                if let Some(u) = users.iter().find(|u| b.lists.iter().flat_map(|l| &l.2).any(|l| file_id(&l.path) == file_id(&u.path))) {
                    return Err(tf!("{} uses {old}, and is also in the project {}: changing it here would break it there", u.name, stem(&b.project); old = old));
                }
            }
        }
        for u in &users {
            if file_id(&u.path) == file_id(&file) {
                let more = in_plan(self.project(p)?, old, new, false)?;
                changes[0].1.extend(more);
                continue;
            }
            let script = crate::languages::is_script(&u.path);
            let edits = if script {
                self.open_script(&u.path)?;
                let text = self.script(&u.path).unwrap_or_default();
                rename::variable_in_code(&text, old, new).map(|t| self.files[&file_id(&u.path)].doc.retype(&t)).unwrap_or_default()
            } else {
                self.open_test(&u.path)?;
                rename::variable_in_test(self.test(&u.path).ok_or(t!("a test cannot be read"))?, old, new)?
            };
            changes.push((u.path.clone(), edits));
        }
        self.apply(changes)?;
        Ok(users.len())
    }

    /// Folder of a new project or suite with this name, that must not exist, and the name.
    fn new_folder(&self, home: Option<&Path>, name: &str) -> Result<(PathBuf, String), String> {
        let name = create::valid_file_name(name)?.to_string();
        let home = home.or_else(|| self.suite.as_ref().and_then(|s| s.path.parent()?.parent())).ok_or(t!("no suite is open"))?;
        if !home.is_absolute() {
            return Err(t!("type the whole folder, with its drive").into());
        }
        let folder = home.join(&name);
        if self.read_only(&folder) {
            return Err(tf!("{} is read-only", folder.display()));
        }
        if folder.exists() {
            return Err(tf!("{} already exists", folder.display()));
        }
        Ok((folder, name))
    }

    /// Writes all the files in a folder that does not exist, or none.
    fn write_new(folder: &Path, files: &[(PathBuf, String)]) -> Result<(), String> {
        let done = files.iter().try_for_each(|(file, text)| {
            std::fs::create_dir_all(file.parent().unwrap_or(folder)).and_then(|_| std::fs::write(file, text)).map_err(|e| format!("{}: {e}", file.display()))
        });
        done.inspect_err(|_| {
            // Everything in it has just been made here.
            let _ = std::fs::remove_dir_all(folder);
        })
    }

    /// Creates a project, and adds it at the end: like another one of the suite, without its tests nor its tables, or empty. Its folder
    /// is written now; that it is in the suite, when it is saved.
    pub fn create_project(&mut self, home: Option<&Path>, name: &str, like: Option<usize>) -> Result<PathBuf, String> {
        self.create_project_in(home, name, like, None)
    }

    /// The same, with the language of an empty one.
    pub fn create_project_in(&mut self, home: Option<&Path>, name: &str, like: Option<usize>, language: Option<Language>) -> Result<PathBuf, String> {
        let suite = self.suite.as_ref().ok_or(t!("no suite is open"))?.path.clone();
        if self.read_only(&suite) {
            return Err(tf!("{} is read-only", suite.display()));
        }
        let (folder, name) = self.new_folder(home, name)?;
        let text = |f: &Path| match self.files.get(&file_id(f)) {
            Some(open) => Ok(open.doc.text().to_string()),
            None => std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display())),
        };
        let files = match like {
            Some(p) => create::project(&self.project(p)?.path, &folder, &name, &text, &mut new_id)?,
            None => Self::blank_project(&folder, &name, language),
        };
        Self::write_new(&folder, &files)?;
        let file = files[0].0.clone();
        self.add_project(&file)?;
        Ok(file)
    }

    /// Creates a suite in a folder of its own, inside `home` or next to the one that is open: with some projects of this one, in its order,
    /// or with an empty one that has its name. It is written now.
    pub fn create_suite(&self, home: Option<&Path>, name: &str, projects: &[usize]) -> Result<PathBuf, String> {
        self.create_suite_in(home, name, projects, None)
    }

    /// The files of an empty project of a language.
    fn blank_project(folder: &Path, name: &str, language: Option<Language>) -> Vec<(PathBuf, String)> {
        let mut files = create::blank_project(folder, name, &mut new_id);
        files[0].1 = files[0].1.replace(Language::id(None), Language::id(language));
        files
    }

    /// The same, with the language of its empty project.
    pub fn create_suite_in(&self, home: Option<&Path>, name: &str, projects: &[usize], language: Option<Language>) -> Result<PathBuf, String> {
        let (folder, name) = self.new_folder(home, name)?;
        if projects.is_empty() {
            let file = folder.join(format!("{name}.pjs"));
            let mut files = Self::blank_project(&folder, &name, language);
            let mut doc = Doc::create(&file);
            doc.apply(vec![Edit { range: 0..0, text: create::blank_suite(&mut new_id) }])?;
            let edits = lists::add_project(&doc, &name, &new_id(), &files[0].0)?;
            doc.apply(edits)?;
            files.push((file.clone(), doc.text().to_string()));
            Self::write_new(&folder, &files)?;
            return Ok(file);
        }
        let from = self.suite.as_ref().ok_or(t!("no suite is open"))?;
        let file = folder.join(format!("{name}.pjs"));
        let now = std::fs::read_to_string(&from.path).map_err(|e| format!("{}: {e}", from.path.display()))?;
        let mut doc = Doc::create(&file);
        doc.apply(vec![Edit { range: 0..0, text: create::suite(&from.path, now, &mut new_id)? }])?;
        let mut before: Vec<&Path> = Vec::new();
        for p in projects {
            let project = self.project(*p)?;
            if let Some((other, names)) = self.same_keys(&project.path, &before).into_iter().next() {
                return Err(tf!("{} and {} have items with the same key, and TestComplete does not open a suite like that: {}", project.name, stem(before[other]), some_of(&names)));
            }
            before.push(&project.path);
            let key = suite::project_key(&from.path, &project.path).unwrap_or_else(new_id);
            let edits = lists::add_project(&doc, &project.name, &key, &project.path)?;
            doc.apply(edits)?;
        }
        Self::write_new(&folder, &[(file.clone(), doc.text().to_string())])?;
        Ok(file)
    }

    /// Takes a script or a table out of a project, when nothing in it uses it. The file stays.
    pub fn remove_part(&mut self, p: usize, kind: ListKind, index: usize) -> Result<(), String> {
        let project = self.project(p)?;
        let part = project.files(kind).get(index).ok_or(t!("it is no longer there"))?.clone();
        let list = project.list(kind).ok_or(t!("it is no longer there"))?.clone();
        if let Some((_, events)) = self.answered_by(project, &part.path, None) {
            return Err(tf!("{} answers {} in Events", part.name, events.join(", ")));
        }
        let (tests, scripts) = (project.keywords.clone(), project.scripts.clone());
        for t in tests {
            self.open_test(&t.path)?;
            if !rename::in_test(self.doc(&t.path)?, self.test(&t.path).ok_or(t!("a test cannot be read"))?, kind, &part.name, "_")?.is_empty() {
                return Err(tf!("{} uses {}", t.name, part.name));
            }
        }
        for s in scripts.iter().filter(|s| file_id(&s.path) != file_id(&part.path)) {
            if self.script_text(&s.path).is_some_and(|t| rename::in_code(&t, kind, &part.name, "_").is_some()) {
                return Err(tf!("the script {} uses {}", s.name, part.name));
            }
        }
        self.open_list(&list)?;
        let edits = lists::remove_file(self.doc(&list)?, &part.key)?;
        self.apply(vec![(list, edits)])
    }
}
