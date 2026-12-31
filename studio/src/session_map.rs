//! The name mappings of the projects: controls that a test needs and they do not have.

use super::*;
use crate::mapping::{Control, Entry, Mapped, Tree};
use crate::namemap::{self, Map};
use crate::steps::Catalog;

impl Session {
    /// Names that a project can use, as they are now, saved or not.
    pub fn catalog(&self, project: &Project) -> Catalog {
        Catalog::now(project, &|f| self.files.get(&file_id(f)).map(|o| Map::read(&o.doc)), &|f| self.script(f))
    }

    /// How a control would be called in a project, and what is missing for it.
    pub fn mapped(&self, p: usize, program: Option<&str>, chain: &[Control]) -> Result<Mapped, String> {
        let project = self.project(p)?;
        let map = project.maps.last().ok_or(tf!("the project {} has no name mapping", project.name))?;
        let program = program.map_or_else(|| self.program_of_map(p), |n| Ok(process_name(n)))?;
        match self.files.get(&file_id(map)) {
            Some(open) => mapping::add(&open.doc, &program, chain, new_id),
            None => mapping::add(&Doc::open(map)?, &program, chain, new_id),
        }
    }

    /// Puts a control in the map of a project, and in those of the other projects that have the same test: with only one of
    /// them, the test would fail in the others. Returns its alias, whether something has changed, and where it could not be.
    pub fn map_control(&mut self, p: usize, program: Option<&str>, chain: &[Control], test: Option<&Path>) -> Result<(String, bool, Vec<String>), String> {
        let own = self.project(p)?.path.clone();
        let program = program.map_or_else(|| self.program_of_map(p), |n| Ok(process_name(n)))?;
        let mut maps: Vec<(String, PathBuf)> = vec![(self.project(p)?.name.clone(), self.project(p)?.maps.last().ok_or(t!("the project has no name mapping"))?.clone())];
        for l in test.map(|t| self.listings(t)).unwrap_or_default() {
            if file_id(&l.project) != file_id(&own) {
                let other = Project::load(&l.project, true);
                maps.extend(other.maps.last().map(|m| (other.name.clone(), m.clone())));
            }
        }
        let mut seen: Vec<PathBuf> = Vec::new();
        maps.retain(|(_, m)| if seen.contains(&file_id(m)) { false } else { seen.push(file_id(m)); true });
        let (mut alias, mut changes, mut left) = (String::new(), Vec::new(), Vec::new());
        for (i, (name, map)) in maps.into_iter().enumerate() {
            let done = self.open_list(&map).and_then(|_| mapping::add(self.doc(&map)?, &program, chain, new_id));
            match done {
                Err(e) if i == 0 => return Err(e),
                Err(e) => left.push(tf!("in {name} it was not possible: {e}"; name = name, e = e)),
                Ok(m) if i > 0 && !m.alias.eq_ignore_ascii_case(&alias) => left.push(tf!("in {name} it would be called {}", m.alias; name = name)),
                Ok(m) => {
                    if i == 0 {
                        alias = m.alias;
                    }
                    if !m.edits.is_empty() {
                        changes.push((map, m.edits));
                    }
                }
            }
        }
        let some = !changes.is_empty();
        self.apply(changes)?;
        Ok((alias, some, left))
    }

    /// Takes to the map of a project how a run recognised a control that had changed. What it has now has to be what the run looked for.
    pub fn accept_healed(&mut self, p: usize, healed: &crate::healed::Healed) -> Result<(), String> {
        let map = self.project(p)?.maps.last().ok_or(t!("the project has no name mapping"))?.clone();
        self.open_list(&map)?;
        let edits = mapping::recognise(self.doc(&map)?, &healed.path, &healed.wanted, &healed.has)?;
        if edits.is_empty() { Ok(()) } else { self.apply(vec![(map, edits)]) }
    }

    /// The language of a project.
    pub fn language_of(&self, project: usize) -> Option<crate::languages::Language> {
        self.suite.as_ref()?.projects.get(project)?.language
    }

    /// Whether a name of the map is of a control of WinForms.
    pub fn is_forms(&self, project: usize, alias: &str) -> bool {
        let Some(p) = self.suite.as_ref().and_then(|s| s.projects.get(project)) else { return false };
        p.maps.iter().filter_map(|m| self.map_now(m)).any(|m| m.objects.iter().any(|o| o.alias.eq_ignore_ascii_case(alias) && o.criteria.iter().any(|(k, v)| k == "WinFormsControlName" || k == "FrameworkId" && v == "WinForm")))
    }

    /// The map of a file as it is now, saved or not.
    fn map_now(&self, file: &Path) -> Option<Map> {
        match self.files.get(&file_id(file)) {
            Some(open) => Some(Map::read(&open.doc)),
            None => Map::load(file).ok(),
        }
    }

    /// Brings to the map of a project, and to those of the others that have the same test, the names that a text uses and that only another
    /// project has: some steps, or a whole test, come from it. Returns those that have entered and those that could not, with their reason.
    pub fn bring_names(&mut self, p: usize, test: Option<&Path>, text: &str) -> Result<(Vec<String>, Vec<String>), String> {
        let used = namemap::names_in(text);
        let Some(own) = self.project(p)?.maps.last().cloned().filter(|_| !used.is_empty()) else { return Ok(Default::default()) };
        let program = self.program_of_map(p)?;
        let mut targets = vec![own];
        for l in test.map(|t| self.listings(t)).unwrap_or_default() {
            targets.extend(Project::load(&l.project, true).maps.last().cloned());
        }
        // From where they may come: the projects of the suite.
        let sources: Vec<PathBuf> = self.suite.iter().flat_map(|s| &s.projects).filter_map(|p| p.maps.last().cloned()).collect();
        let mut read: HashMap<PathBuf, Option<Map>> = HashMap::new();
        let (mut done, mut changes, mut added, mut left) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for target in targets {
            if done.contains(&file_id(&target)) {
                continue;
            }
            done.push(file_id(&target));
            let Some(now) = self.map_now(&target) else { continue };
            let mut wanted: Vec<(String, Vec<(String, String)>)> = Vec::new();
            for name in &used {
                let known = now.longest(name).map_or(0, |o| o.alias.len());
                if known == name.len() {
                    continue;
                }
                for s in sources.iter().filter(|s| !done.contains(&file_id(s))) {
                    let map = read.entry(file_id(s)).or_insert_with(|| self.map_now(s));
                    let Some(o) = map.as_ref().and_then(|m| m.longest(name)).filter(|o| o.alias.len() > known) else { continue };
                    if !wanted.iter().any(|w| w.0.eq_ignore_ascii_case(&o.alias)) {
                        match o.controls() {
                            Some(c) => wanted.push((o.alias.clone(), c)),
                            None => left.push(tf!("{} is not recognised by its class and its name", o.alias)),
                        }
                    }
                    break;
                }
            }
            if wanted.is_empty() {
                continue;
            }
            self.open_list(&target)?;
            let (mut tree, mut chosen) = (Vec::new(), std::collections::HashSet::new());
            for (_, chain) in &wanted {
                chosen.insert(planted(&mut tree, chain));
            }
            let only = |path: &[usize]| chosen.contains(path);
            let edits = mapping::update(self.doc(&target)?, &program, &tree, Some(&only), new_id)?.1;
            if !edits.is_empty() {
                changes.push((target, edits));
                for (alias, _) in wanted {
                    if !added.contains(&alias) {
                        added.push(alias);
                    }
                }
            }
        }
        if !changes.is_empty() {
            let own = changes[0].0.clone();
            self.apply(changes)?;
            // In the other map it may have been given another name by hand: here it goes by that of Delphi.
            let now = self.map_now(&own).unwrap_or_default();
            let (good, bad) = added.into_iter().partition(|a| now.has(a));
            added = good;
            left.extend(Vec::<String>::into_iter(bad).map(|a| tf!("{a} has another name in the application"; a = a)));
        }
        Ok((added, left))
    }

    /// Programs that the tests, the scripts and the tables of the suite name, in lower case: `Aliases.explorer` is `explorer`.
    pub fn programs_used(&self) -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        let mut seen = std::collections::HashSet::new();
        for p in self.suite.iter().flat_map(|s| &s.projects) {
            for l in p.keywords.iter().chain(&p.scripts).chain(&p.tables).filter(|l| seen.insert(file_id(&l.path))) {
                let names = self.text_now(&l.path).map(|t| namemap::names_in(&t)).unwrap_or_default();
                out.extend(names.iter().filter_map(|n| n.split('.').nth(1)).map(str::to_lowercase));
            }
        }
        out
    }

    /// The programs that the projects of the suite open, by their file, each one once.
    pub fn apps(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in self.suite.iter().flat_map(|s| &s.projects).flat_map(|p| &p.extras).filter(|x| x.kind == suite::ExtraKind::Apps).flat_map(|x| &x.entries) {
            let file = e.fields.get(apps::PROGRAM).map_or("", |f| f.value.as_str());
            if file.to_lowercase().ends_with(".exe") && !out.iter().any(|o| o.eq_ignore_ascii_case(file)) {
                out.push(file.into());
            }
        }
        out
    }

    /// Whether some project of the suite opens a program.
    pub fn opened(&self, program: &str) -> bool {
        self.suite.iter().flat_map(|s| &s.projects).any(|p| opens(p, program))
    }

    /// Programs of the map of a project that are out of place there: no project opens them and nothing names them. They come in while a
    /// test is recorded. As they are in the aliases, in lower case. `used` is what `programs_used` says.
    pub fn aside(&self, p: usize, map: &Map, used: &std::collections::HashSet<String>) -> std::collections::HashSet<String> {
        let tested = self.program(p);
        let all = || self.suite.iter().flat_map(|s| &s.projects);
        map.objects.iter().filter(|o| o.depth == 0).filter_map(|o| {
            let name = o.alias.split('.').nth(1)?.to_lowercase();
            let process = o.criteria.iter().find(|(k, _)| k == "ProcessName").map(|(_, v)| v.as_str())?;
            let own = tested.as_ref().is_some_and(|t| t.trim_end_matches(".exe").eq_ignore_ascii_case(process.trim_end_matches(".exe")));
            (!own && !used.contains(&name) && !all().any(|p| opens(p, process))).then_some(name)
        }).collect()
    }

    /// The names that some files use, as `bring_names` does with a text.
    pub fn bring_names_of(&mut self, p: usize, files: &[PathBuf]) -> Result<(Vec<String>, Vec<String>), String> {
        let text: String = files.iter().filter_map(|f| self.text_now(f)).collect::<Vec<_>>().join("\n");
        self.bring_names(p, files.first().map(PathBuf::as_path), &text)
    }

    /// Objects of a map, in lower case, that are not in any test, script or table of the folder of the suites, nor anything
    /// inside them.
    pub fn unused(&self, map: &Map) -> std::collections::HashSet<String> {
        self.not_named(map).0
    }

    /// The same, and the names of real objects that are used, `sys.app.form`, with those that contain them.
    fn not_named(&self, map: &Map) -> (std::collections::HashSet<String>, std::collections::HashSet<String>) {
        fn walk(folder: &Path, out: &mut Vec<PathBuf>) {
            for f in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()) {
                if f.is_dir() {
                    walk(&f, out);
                } else if f.extension().is_some_and(|e| ["tckdtest", "sd", "js", "sj", "svb", "py", "scs", "scpp", "tctbl", "mds"].iter().any(|k| e.eq_ignore_ascii_case(k))) {
                    out.push(f);
                }
            }
        }
        let mut files = Vec::new();
        if let Some(home) = self.home() {
            walk(&home, &mut files);
        }
        // And those of the projects that are somewhere else.
        let mut seen: std::collections::HashSet<PathBuf> = files.iter().map(|f| file_id(f)).collect();
        for b in self.belongings() {
            files.extend(std::iter::once(b.project).chain(b.lists.into_iter().flat_map(|l| l.2).map(|l| l.path)).filter(|f| seen.insert(file_id(f))));
        }
        let mut left: std::collections::HashSet<String> = map.objects.iter().map(|o| o.alias.to_lowercase()).collect();
        let mut reals = std::collections::HashSet::new();
        for f in files {
            let Some(text) = self.text_now(&f) else { continue };
            let text = text.to_lowercase();
            for (prefix, skip) in [("aliases.", 0), ("namemapping.sys.", "namemapping.".len())] {
                for (i, _) in text.match_indices(prefix) {
                    let end = text[i..].find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).map_or(text.len(), |n| i + n);
                    let mut name = &text[i + skip..end];
                    // With what contains it.
                    loop {
                        if skip == 0 { left.remove(name); } else { reals.insert(name.to_string()); }
                        match name.rfind('.') {
                            Some(dot) => name = &name[..dot],
                            None => break,
                        }
                    }
                }
            }
        }
        (left, reals)
    }

    /// Takes out of the map of a project the objects that nothing uses. The program that is tested always stays. Returns how many have gone.
    pub fn remove_unused(&mut self, p: usize) -> Result<usize, String> {
        let file = self.map_file(p)?;
        self.open_list(&file)?;
        let map = self.map_now(&file).ok_or(t!("the name mapping cannot be read"))?;
        let (mut gone, named) = self.not_named(&map);
        let tested = self.program(p).unwrap_or_default().to_lowercase();
        gone.retain(|g| !(g.split('.').count() == 2 && g.ends_with(&format!(".{tested}"))));
        let edits = mapping::remove(self.doc(&file)?, &gone, &named)?;
        self.apply(vec![(file, edits)])?;
        Ok(gone.len())
    }

    /// The maps that are open and have no changes are read again from the disk when they are needed. Whether there was some.
    pub fn forget_maps(&mut self) -> bool {
        let kept: std::collections::HashSet<&PathBuf> = self.done.iter().chain(&self.undone).flatten().collect();
        let all: Vec<PathBuf> = self.files.iter().filter(|(id, f)| id.extension().is_some_and(|e| e.eq_ignore_ascii_case("tcnm")) && !f.doc.modified() && !kept.contains(id)).map(|f| f.0.clone()).collect();
        all.iter().for_each(|f| { self.files.remove(f); });
        self.mains.borrow_mut().clear();
        self.version += 1;
        true
    }

    fn program_of_map(&self, p: usize) -> Result<String, String> {
        self.program(p).ok_or_else(|| t!("it is not known which program is tested: add it in TestedApps").into())
    }

    fn map_file(&self, p: usize) -> Result<PathBuf, String> {
        let project = self.project(p)?;
        Ok(project.maps.last().ok_or(tf!("the project {} has no name mapping", project.name))?.clone())
    }

    /// What the map of a project does not have of the controls of the program, or has in another way.
    pub fn compare_map(&mut self, p: usize, tree: &[Tree]) -> Result<Vec<Entry>, String> {
        let map = self.map_file(p)?;
        self.open_list(&map)?;
        mapping::update(self.doc(&map)?, &self.program_of_map(p)?, tree, None, new_id).map(|u| u.0)
    }

    /// Puts in the map the chosen controls, by their place in the tree, and what contains them. Gives how many.
    pub fn update_map(&mut self, p: usize, tree: &[Tree], chosen: &std::collections::HashSet<Vec<usize>>) -> Result<usize, String> {
        let map = self.map_file(p)?;
        self.open_list(&map)?;
        let only = |path: &[usize]| chosen.contains(path);
        let (entries, edits) = mapping::update(self.doc(&map)?, &self.program_of_map(p)?, tree, Some(&only), new_id)?;
        self.apply(vec![(map, edits)])?;
        Ok(entries.len())
    }

    /// The last two changes are undone together. Only when they are of different files.
    pub fn join_last(&mut self) {
        if let [.., a, b] = &self.done[..] {
            if !a.iter().any(|f| b.contains(f)) {
                let last = self.done.pop().unwrap();
                let before = self.done.last_mut().unwrap();
                // The first one is what is shown when it is undone.
                before.splice(0..0, last);
            }
        }
    }
}

/// As the maps call it.
fn process_name(program: &str) -> String {
    let end = program.len().saturating_sub(4);
    if program.is_char_boundary(end) && program[end..].eq_ignore_ascii_case(".exe") { program[..end].into() } else { program.into() }
}

/// Puts a control, with what contains it, in a tree. Returns its place.
fn planted(tree: &mut Vec<Tree>, chain: &[(String, String)]) -> Vec<usize> {
    let mut path = Vec::new();
    let mut level = tree;
    for (class, name) in chain {
        let i = level.iter().position(|t| t.control.name.eq_ignore_ascii_case(name) && t.control.class == *class).unwrap_or_else(|| {
            level.push(Tree { control: Control { class: class.clone(), name: name.clone() }, children: vec![] });
            level.len() - 1
        });
        path.push(i);
        level = &mut level[i].children;
    }
    path
}

/// The programs that some projects open, as the maps call them.
pub(super) fn programs_of(projects: &[Project]) -> Vec<String> {
    projects.iter().flat_map(|p| &p.extras).filter(|x| x.kind == suite::ExtraKind::Apps).flat_map(|x| &x.entries).filter_map(|e| {
        let file = e.fields.get(apps::PROGRAM)?.value.as_str();
        file.to_lowercase().ends_with(".exe").then(|| process_name(file))
    }).collect()
}

/// Whether a project opens a program from its `TestedApps`. They have consoles and scripts too: only an `.exe` counts.
pub(super) fn opens(project: &Project, program: &str) -> bool {
    let plain = |n: &str| n.to_lowercase().trim_end_matches(".exe").to_string();
    project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Apps).flat_map(|x| &x.entries).any(|e| {
        let file = e.fields.get(apps::PROGRAM).map_or("", |f| f.value.as_str());
        file.to_lowercase().ends_with(".exe") && plain(file) == plain(program)
    })
}
