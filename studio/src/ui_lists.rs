//! Creating and arranging tests, groups and projects in the tree.

use super::*;
use super::create_ui::{New, Side};
use super::taking_ui::Taken;
use eframe::egui::{Rect, Stroke, pos2, vec2};
use openguitest_studio::languages::Language;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Change {
    /// Some logs. It changes nothing in the suite.
    Erase,
    /// A log in another format, by its ending. It changes nothing either.
    Export(&'static str),
    /// Asks before `Remove`, as the key does.
    AskRemove,
    /// Runs it. It changes nothing.
    Run,
    /// Its file, in the folder where it is, and all that it has inside in the tree, seen or not. They change nothing either.
    Show,
    Unfold,
    Fold,
    NewTest,
    /// A new test with the steps of this one.
    CopyTest,
    /// The same steps as a routine of a script.
    ToScript,
    NewGroup,
    /// An entry that chooses its tests by their tags, and other tags for one of them.
    Tagged,
    Retag,
    /// The same test again in the list.
    Repeat,
    Up,
    Down,
    Toggle,
    /// Out of the list, or out of the project or the suite.
    Remove,
    /// Another name for a file, everywhere.
    Rename,
    /// A new script or table in the project.
    NewPart(ListKind),
    /// The same, with what this one has.
    CopyPart,
    NewProject,
    /// The window that adds things, with what can be in this place, or with all that its project can have.
    New,
    NewAny,
    /// The same, with what already exists.
    Existing,
}

/// What is needed to create something.
pub(super) enum Asking {
    Test { project: usize, copy_of: Option<PathBuf>, name: String, folder: usize, folders: Vec<PathBuf>, listed: bool, at: (Vec<usize>, usize), fresh: bool, error: Option<String> },
    Group { project: usize, name: String, at: (Vec<usize>, usize), fresh: bool, error: Option<String> },
    /// Its name is what it looks for. `old` is the entry that is changed.
    Tagged { project: usize, name: String, at: (Vec<usize>, usize), old: Option<Vec<usize>>, fresh: bool, error: Option<String> },
    Rename { project: usize, kind: ListKind, file: PathBuf, name: String, fresh: bool, error: Option<String> },
    Part { project: usize, kind: ListKind, language: Option<Language>, copy_of: Option<PathBuf>, name: String, folder: usize, folders: Vec<PathBuf>, object: String, size: (usize, usize), taken: Option<Taken>, fresh: bool, error: Option<String> },
    /// A test as a routine at the end of `into`, or of a script with that other name. They are those of the project.
    Script { project: usize, test: PathBuf, into: Option<PathBuf>, unit: String, name: String, fresh: bool, error: Option<String> },
    /// A project like another one of the suite, or empty.
    Project { like: Option<usize>, language: Option<Language>, home: String, name: String, fresh: bool, error: Option<String> },
    /// A suite with some of the projects of this one, or with an empty one.
    Suite { language: Option<Language>, name: String, home: String, projects: Vec<bool>, fresh: bool, error: Option<String> },
    /// The map of names of a project that has none.
    Map { project: usize, name: String, folder: usize, folders: Vec<PathBuf>, fresh: bool, error: Option<String> },
    /// One of the lists of a project, empty: its programs, its pictures, its files, its events… Only its folder is asked for.
    Kept { project: usize, kind: New, folder: String, name: String, fresh: bool, error: Option<String> },
    /// A file of scenarios, in the list that the project already has.
    Feature { project: usize, name: String, fresh: bool, error: Option<String> },
    /// The rows of a database.
    Rows { project: usize, name: String, connection: String, query: bool, source: String, fresh: bool, error: Option<String> },
}

impl Asking {
    /// What is wrong is said, and the name can be typed again.
    pub(super) fn fail(&mut self, why: String) {
        let (Asking::Test { error, fresh, .. } | Asking::Group { error, fresh, .. } | Asking::Tagged { error, fresh, .. } | Asking::Rename { error, fresh, .. } | Asking::Part { error, fresh, .. } | Asking::Project { error, fresh, .. } | Asking::Suite { error, fresh, .. } | Asking::Map { error, fresh, .. } | Asking::Rows { error, fresh, .. } | Asking::Kept { error, fresh, .. } | Asking::Feature { error, fresh, .. } | Asking::Script { error, fresh, .. }) = self;
        (*error, *fresh) = (Some(why), true);
    }

    /// Its box takes the focus again.
    pub(super) fn refresh(&mut self) {
        let (Asking::Test { fresh, .. } | Asking::Group { fresh, .. } | Asking::Tagged { fresh, .. } | Asking::Rename { fresh, .. } | Asking::Part { fresh, .. } | Asking::Project { fresh, .. } | Asking::Suite { fresh, .. } | Asking::Map { fresh, .. } | Asking::Rows { fresh, .. } | Asking::Kept { fresh, .. } | Asking::Feature { fresh, .. } | Asking::Script { fresh, .. }) = self;
        *fresh = true;
    }

    /// Whether it is made from another one: its name comes from it.
    pub(super) fn is_copy(&self) -> bool {
        matches!(self, Asking::Test { copy_of: Some(_), .. } | Asking::Part { copy_of: Some(_), .. })
    }

    pub fn name(&self) -> &str {
        let (Asking::Test { name, .. } | Asking::Group { name, .. } | Asking::Tagged { name, .. } | Asking::Rename { name, .. } | Asking::Part { name, .. } | Asking::Project { name, .. } | Asking::Suite { name, .. } | Asking::Map { name, .. } | Asking::Rows { name, .. } | Asking::Kept { name, .. } | Asking::Feature { name, .. } | Asking::Script { name, .. }) = self;
        name
    }
}

/// Who is who in the tree, whatever their positions.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Identity {
    Suite,
    Project(PathBuf),
    Item(PathBuf, String),
    Tests(PathBuf),
    Folder(PathBuf, Vec<String>),
    Stores(PathBuf),
    Map(PathBuf),
    Extra(PathBuf, PathBuf),
    Keyword(PathBuf, PathBuf),
    Parts(PathBuf, ListKind),
    Part(PathBuf, ListKind, PathBuf),
    Logs,
    LogsOf(String),
    Log(PathBuf),
    Live,
}

pub(super) struct Memory {
    open: Vec<Identity>,
    chosen: Option<Identity>,
    /// The file of scenarios that was being seen.
    feature: Option<PathBuf>,
    project: Option<PathBuf>,
}

impl Studio {
    pub(super) fn projects(&self) -> &[Project] {
        self.session.suite.as_ref().map_or(&[], |s| &s.projects)
    }

    fn identity(&self, node: &Node) -> Option<Identity> {
        let project = |p: &usize| self.projects().get(*p);
        Some(match node {
            Node::Project(p) => Identity::Project(file_id(&project(p)?.path)),
            Node::Suite => Identity::Suite,
            Node::Logs => Identity::Logs,
            Node::LogsOf(p) => Identity::LogsOf(p.clone()),
            Node::Live => Identity::Live,
            Node::Log(f) => Identity::Log(f.clone()),
            Node::Tests(p) => Identity::Tests(file_id(&project(p)?.path)),
            Node::Folder(p, f) => Identity::Folder(file_id(&project(p)?.path), f.clone()),
            Node::Stores(p) => Identity::Stores(file_id(&project(p)?.path)),
            Node::Map(p) => Identity::Map(file_id(&project(p)?.path)),
            Node::Extra(p, e) => Identity::Extra(file_id(&project(p)?.path), file_id(&project(p)?.extras.get(*e)?.path)),
            // It is known by what it is inside of.
            Node::Stored(..) => return None,
            Node::Item(p, path) => Identity::Item(file_id(&project(p)?.path), project(p)?.item(path)?.key.clone()),
            Node::Parts(p, k) => Identity::Parts(file_id(&project(p)?.path), *k),
            Node::Part(p, k, i) => Identity::Part(file_id(&project(p)?.path), *k, file_id(&project(p)?.files(*k).get(*i)?.path)),
            Node::Keyword(p, i) => Identity::Keyword(file_id(&project(p)?.path), file_id(&project(p)?.keywords.get(*i)?.path)),
        })
    }

    fn node(&self, identity: &Identity) -> Option<Node> {
        let position = |path: &PathBuf| self.projects().iter().position(|p| file_id(&p.path) == *path);
        fn find(items: &[TestItem], key: &str) -> Option<Vec<usize>> {
            items.iter().enumerate().find_map(|(i, item)| {
                if item.key == key { Some(vec![i]) } else { find(&item.children, key).map(|r| [&[i], &r[..]].concat()) }
            })
        }
        Some(match identity {
            Identity::Project(f) => Node::Project(position(f)?),
            Identity::Suite => Node::Suite,
            Identity::Logs => Node::Logs,
            Identity::LogsOf(p) => Node::LogsOf(p.clone()),
            Identity::Live => Node::Live,
            Identity::Log(f) => Node::Log(f.clone()),
            Identity::Tests(f) => Node::Tests(position(f)?),
            Identity::Folder(f, x) => Node::Folder(position(f)?, x.clone()),
            Identity::Stores(f) => Node::Stores(position(f)?),
            Identity::Map(f) => Node::Map(position(f)?),
            Identity::Extra(f, file) => {
                let p = position(f)?;
                Node::Extra(p, self.projects()[p].extras.iter().position(|e| file_id(&e.path) == *file)?)
            }
            Identity::Parts(f, k) => Node::Parts(position(f)?, *k),
            Identity::Part(f, k, file) => {
                let p = position(f)?;
                Node::Part(p, *k, self.projects()[p].files(*k).iter().position(|l| file_id(&l.path) == *file)?)
            }
            Identity::Item(f, key) => {
                let p = position(f)?;
                Node::Item(p, find(&self.projects()[p].items, key)?)
            }
            Identity::Keyword(f, test) => {
                let p = position(f)?;
                Node::Keyword(p, self.projects()[p].keywords.iter().position(|k| file_id(&k.path) == *test)?)
            }
        })
    }

    pub(super) fn chosen_identity(&self) -> Option<Identity> {
        self.identity(&match self.chosen.as_ref()? {
            Chosen::Suite => Node::Suite,
            Chosen::Project(p) => Node::Project(*p),
            Chosen::Item(p, path) => Node::Item(*p, path.clone()),
            Chosen::Keyword(p, i) => Node::Keyword(*p, *i),
            Chosen::Part(p, k, i) => Node::Part(*p, *k, *i),
            Chosen::Extra(p, e) => Node::Extra(*p, *e),
            Chosen::Log(f) => Node::Log(f.clone()),
            Chosen::Map(p) => Node::Map(*p),
            Chosen::Live => Node::Live,
        })
    }

    pub(super) fn chosen_at(&self, identity: &Identity) -> Option<Chosen> {
        match self.node(identity)? {
            Node::Suite => Some(Chosen::Suite),
            Node::Project(p) => Some(Chosen::Project(p)),
            Node::Extra(p, e) => Some(Chosen::Extra(p, e)),
            Node::Item(p, path) => Some(Chosen::Item(p, path)),
            Node::Keyword(p, i) => Some(Chosen::Keyword(p, i)),
            Node::Part(p, k, i) => Some(Chosen::Part(p, k, i)),
            Node::Log(f) => Some(Chosen::Log(f)),
            Node::Map(p) => Some(Chosen::Map(p)),
            Node::Live => Some(Chosen::Live),
            _ => None,
        }
    }

    /// What is open and chosen, before the positions change.
    pub(super) fn remember(&self) -> Memory {
        Memory {
            open: self.open_nodes.iter().filter_map(|n| self.identity(n)).collect(),
            chosen: self.chosen_identity(),
            feature: self.feature_seen().map(|f| file_id(&f)),
            project: self.test.as_ref().and_then(|t| self.projects().get(t.1)).map(|p| file_id(&p.path)),
        }
    }

    pub(super) fn recall(&mut self, m: Memory) {
        self.open_nodes = m.open.iter().filter_map(|i| self.node(i)).collect();
        self.chosen = m.chosen.and_then(|i| self.chosen_at(&i));
        // The others may have another place in their list.
        if let (Some(f), Some(c)) = (m.feature, self.chosen.clone()) {
            self.head_for(&c, Some(&f));
            self.land();
        }
        let project = m.project.and_then(|f| self.projects().iter().position(|p| file_id(&p.path) == f));
        self.test = self.test.take().and_then(|(f, _)| Some((f, project?))).filter(|(f, _)| self.session.test(f).is_some());
        if self.test.is_none() {
            self.step = None;
            self.anchor = None;
        }
        self.prune_tabs();
    }

    /// Changes the lists and keeps open and chosen what was.
    pub(super) fn rearrange<T>(&mut self, change: impl FnOnce(&mut Studio) -> Result<T, String>) -> Result<T, String> {
        let memory = self.remember();
        let done = change(self);
        self.recall(memory);
        done
    }

    /// The node on which the button of the tree acts: the one chosen, or the last project.
    pub(super) fn current_node(&self) -> Option<Node> {
        match &self.chosen {
            Some(Chosen::Item(p, path)) => Some(Node::Item(*p, path.clone())),
            // Below the first place where it runs.
            Some(Chosen::Keyword(p, i)) => {
                let project = self.projects().get(*p)?;
                Some(project.entries_of(project.keywords.get(*i)?).into_iter().next().map_or(Node::Project(*p), |path| Node::Item(*p, path)))
            }
            Some(Chosen::Project(p) | Chosen::Part(p, ..) | Chosen::Extra(p, _) | Chosen::Map(p)) => Some(Node::Project(*p)),
            Some(Chosen::Suite | Chosen::Log(_) | Chosen::Live) | None => None,
        }
    }

    pub(super) fn list_menu(&mut self, ui: &mut Ui) {
        let node = self.current_node();
        let mut change = None;
        let text = (theme::symbol(icon::ADD, 13.0, look().text), t!("Add"));
        match node.as_ref().and_then(|n| Some((n, self.projects().get(project_of(n)?)?))) {
            Some((n, p)) => {
                ui.menu_button(text, |ui| {
                    ui.label(RichText::new(tf!("In {}", p.name)).small().color(look().dim));
                    change = self.add_menu(ui, n, true);
                    ui.separator();
                    ui.label(RichText::new(t!("In the suite")).small().color(look().dim));
                    if ui.add(Button::new((theme::symbol(icon::PROJECT, 13.0, look().text), t!("Add a project…")))).clicked() {
                        change = Some(Change::New);
                        ui.close();
                    }
                });
            }
            // In the suite there is only one thing to add.
            None => change = ui.button(text).clicked().then_some(Change::New),
        }
        if let Some(c) = change.filter(|c| self.ready_for(c)) {
            // A project goes to the suite, whatever is being seen.
            let node = if c == Change::New { None } else { node };
            self.change_list(&node.unwrap_or(Node::Suite), c);
        }
    }

    pub(super) fn node_menu(&self, ui: &mut Ui, node: &Node) -> Option<(Node, Change)> {
        if let Node::Logs | Node::LogsOf(_) | Node::Log(_) = node {
            let folder = if let Node::Log(f) = node { f.clone() } else { self.run_setup().2 };
            if ui.button(t!("Open the folder")).clicked() {
                run_ui::open_outside(&folder);
                ui.close();
            }
            let mut kind = None;
            if let Node::Log(run) = node {
                ui.menu_button(t!("Export"), |ui| {
                    for (ending, name, about) in openguitest_studio::export::KINDS {
                        let can = openguitest_studio::export::can(run, ending);
                        let r = ui.add_enabled(can, Button::new(t!(name)).shortcut_text(format!(".{ending}")));
                        if r.on_hover_text(t!(about)).on_disabled_hover_text(t!("This run did not leave the log of TestComplete")).clicked() {
                            kind = Some(ending);
                            ui.close();
                        }
                    }
                });
            }
            if let Some(kind) = kind {
                return Some((node.clone(), Change::Export(kind)));
            }
            let some = !self.runs_of(node).is_empty();
            let name = if let Node::Log(_) = node { t!("Delete this log…") } else { t!("Delete logs…") };
            if ui.add_enabled(some, Button::new(name).shortcut_text(if let Node::Log(_) = node { t!("Del") } else { "" })).clicked() {
                ui.close();
                return Some((node.clone(), Change::Erase));
            }
            return None;
        }
        let mut out = None;
        let run = match node {
            Node::Suite => Some(t!("Run the whole suite")),
            Node::Project(_) => Some(t!("Run this project")),
            Node::Item(p, path) => self.projects().get(*p)?.item(path).map(|i| if i.group { t!("Run this group") } else { t!("Run this test") }),
            Node::Keyword(p, i) => {
                let project = self.projects().get(*p)?;
                // One that only helps others is not run.
                project.keywords.get(*i).filter(|k| !project.entries_of(k).is_empty()).map(|_| t!("Run this test"))
            }
            _ => None,
        };
        if let Some(name) = run {
            if ui.add_enabled(!self.busy(), Button::new((theme::symbol(icon::PLAY, 13.0, look().good), name)).shortcut_text(if *node == Node::Suite { "Ctrl+Alt+F5" } else { "F5" })).clicked() {
                out = Some((node.clone(), Change::Run));
                ui.close();
            }
            ui.separator();
        }
        if let Some(c) = self.seeing_menu(ui, node) {
            out = Some((node.clone(), c));
        }
        let file = match project_of(node).and_then(|p| self.projects().get(p)) {
            Some(p) => Some(p.path.clone()),
            None => self.session.suite.as_ref().map(|s| s.path.clone()),
        };
        if file.is_some_and(|f| self.session.locked(&f)) {
            ui.label(RichText::new(t!("Read-only: it cannot be changed")).small().color(look().dim));
            return out;
        }
        if !self.new_in(node).is_empty() {
            if let Some(c) = self.add_menu(ui, node, false) {
                out = Some((node.clone(), c));
            }
        }
        if *node == Node::Suite {
            return out;
        }
        let project = self.projects().get(project_of(node)?)?;
        let mut list: Vec<(&str, Change)> = Vec::new();
        match node {
            Node::Tests(_) | Node::Project(_) => {
                if matches!(node, Node::Project(_)) {
                    list.extend([(t!("Up"), Change::Up), (t!("Down"), Change::Down), (t!("New project like this one…"), Change::NewProject), (if project.enabled { t!("Disable in the suite") } else { t!("Enable in the suite") }, Change::Toggle), (t!("Remove from the suite"), Change::Remove)]);
                } else {
                    list.extend(self.whole(node).map(|_| (t!("Remove from the project…"), Change::AskRemove)));
                }
            }
            Node::Item(_, path) => {
                let item = project.item(path)?;
                if matches!(project.target(item), Some(Target::Keyword(_))) {
                    list.extend([(t!("New test with the same steps…"), Change::CopyTest), (t!("Convert to script…"), Change::ToScript)]);
                }
                if matches!(project.target(item), Some(Target::Tags(_))) {
                    list.push((t!("Change its tags…"), Change::Retag));
                }
                list.extend([
                    (t!("Repeat in the list"), Change::Repeat), (t!("Up"), Change::Up), (t!("Down"), Change::Down),
                    (if item.is_enabled() { t!("Disable") } else { t!("Enable") }, Change::Toggle), (t!("Remove from the list"), Change::Remove),
                ]);
            }
            Node::Stored(..) => list.push((t!("Remove from the project…"), Change::AskRemove)),
            Node::Part(_, kind, _) => list.extend([
                (t!("Rename…"), Change::Rename), (if *kind == ListKind::Tables { t!("New table like this one…") } else { t!("New script like this one…") }, Change::CopyPart), (t!("Remove from the project"), Change::Remove),
            ]),
            Node::Suite | Node::Logs | Node::LogsOf(_) | Node::Live | Node::Log(_) | Node::Folder(..) => {}
            Node::Map(_) | Node::Extra(..) | Node::Parts(..) | Node::Stores(_) => list.extend(self.whole(node).map(|_| (t!("Remove from the project…"), Change::AskRemove))),
            Node::Keyword(..) => list.extend([(t!("Rename…"), Change::Rename), (t!("Add to the execution plan"), Change::Repeat), (t!("New test with the same steps…"), Change::CopyTest), (t!("Convert to script…"), Change::ToScript), (t!("Remove from the project"), Change::Remove)]),
        }
        if list.is_empty() && self.new_in(node).is_empty() {
            ui.label(RichText::new(t!("Nothing to change here")).color(look().dim));
        }
        for (name, c) in list {
            if ui.button(name).clicked() {
                out = Some((node.clone(), c));
                ui.close();
            }
        }
        out
    }

    /// What only looks: it can be done with what is read-only too.
    fn seeing_menu(&self, ui: &mut Ui, node: &Node) -> Option<Change> {
        let (file, folds) = (self.where_is(node).is_some(), matches!(node, Node::Suite | Node::Project(_)));
        let mut out = None;
        for (on, name, change) in [(file, t!("See its folder"), Change::Show), (folds, t!("Unfold all"), Change::Unfold), (folds, t!("Fold all"), Change::Fold)] {
            if on && ui.button(name).clicked() {
                out = Some(change);
                ui.close();
            }
        }
        if file || folds {
            ui.separator();
        }
        out
    }

    /// The file of something of the tree, or of what an entry of the plan runs.
    pub(super) fn where_is(&self, node: &Node) -> Option<PathBuf> {
        let project = || self.projects().get(project_of(node)?);
        match node {
            Node::Suite => self.session.suite.as_ref().map(|s| s.path.clone()),
            Node::Project(_) => project().map(|p| p.path.clone()),
            Node::Keyword(_, i) => project()?.keywords.get(*i).map(|l| l.path.clone()),
            Node::Part(_, kind, i) => project()?.files(*kind).get(*i).map(|l| l.path.clone()),
            Node::Stored(_, e, i) => project()?.extras.get(*e)?.entries.get(*i)?.file.clone(),
            Node::Item(_, path) => match project()?.target(project()?.item(path)?)? {
                Target::Keyword(l) | Target::Routine(l, _) => Some(l.path.clone()),
                _ => None,
            },
            _ => self.whole(node).map(|w| w.0),
        }
    }

    /// All that can be folded in the tree, of the suite or of a project.
    fn foldable(&self, node: &Node) -> Vec<Node> {
        let mut out = vec![node.clone()];
        for (p, project) in self.projects().iter().enumerate().filter(|(p, _)| matches!(node, Node::Suite) || *node == Node::Project(*p)) {
            out.extend([Node::Project(p), Node::Tests(p), Node::Stores(p), Node::Parts(p, ListKind::Scripts), Node::Parts(p, ListKind::Tables)]);
            out.extend((0..project.extras.len()).map(|e| Node::Extra(p, e)));
            out.extend(project.keywords.iter().flat_map(|k| (1..=k.folder.len()).map(move |n| Node::Folder(p, k.folder[..n].to_vec()))));
        }
        out
    }

    /// Where something new goes: below an entry, or inside when it is an open group; at the end of a project.
    pub(super) fn below_node(&self, node: &Node) -> (Vec<usize>, usize) {
        match node {
            Node::Item(p, path) => {
                let group = self.projects().get(*p).and_then(|q| q.item(path)).is_some_and(|i| i.group);
                if group && self.open_nodes.contains(node) {
                    return (path.clone(), 0);
                }
                let (last, parent) = path.split_last().unwrap();
                (parent.to_vec(), last + 1)
            }
            other => (vec![], project_of(other).and_then(|p| self.projects().get(p)).map_or(0, |p| p.items.len())),
        }
    }

    /// What is half typed only stops what changes the file that it is in.
    pub(super) fn ready_for(&mut self, change: &Change) -> bool {
        if matches!(change, Change::Remove | Change::Rename | Change::CopyTest | Change::ToScript | Change::Run) { self.commit_all() } else { self.set_aside() }
    }

    /// The map of names or the list of programs of a node: what goes out of a project as a whole. With its name.
    pub(super) fn whole(&self, node: &Node) -> Option<(PathBuf, String)> {
        let project = self.projects().get(project_of(node)?)?;
        match node {
            Node::Map(_) => project.maps.last().map(|m| (m.clone(), name_of(m))),
            Node::Extra(_, e) => project.extras.get(*e).map(|x| (x.path.clone(), plan_ui::extra_name(x.kind).0.into())),
            Node::Tests(_) => project.list(ListKind::Keywords).map(|l| (l.clone(), "KeywordTests".into())),
            Node::Parts(_, kind) => project.list(*kind).map(|l| (l.clone(), if *kind == ListKind::Tables { "Tables" } else { "Script" }.into())),
            Node::Stores(p) => self.session.stores_of(*p).map(|l| (l, "Stores".into())),
            _ => None,
        }
    }

    pub(super) fn change_list(&mut self, node: &Node, change: Change) {
        self.message = None;
        if change == Change::Erase {
            return self.ask_to_erase(node.clone());
        }
        if let (Change::Export(kind), Node::Log(run)) = (change, node) {
            return self.ask_to_export(run, kind);
        }
        match change {
            Change::Show => {
                // One that has not been saved is not there yet.
                match self.where_is(node).filter(|f| f.exists()) {
                    Some(f) => run_ui::show_in_folder(&f),
                    None => self.message = Some((false, t!("It is not in the disk yet: it is when the changes are saved").into())),
                }
                return;
            }
            Change::Unfold => return self.open_nodes.extend(self.foldable(node)),
            Change::Fold => {
                // The suite stays open: without it there would be nothing to see.
                for n in self.foldable(node).iter().filter(|n| **n != Node::Suite) {
                    self.open_nodes.remove(n);
                }
                return;
            }
            _ => {}
        }
        if matches!(change, Change::AskRemove | Change::Remove) {
            return self.ask_to_remove(node.clone());
        }
        if let Err(e) = self.try_change(node, change) {
            self.message = Some((false, e));
        }
    }

    fn try_change(&mut self, node: &Node, change: Change) -> Result<(), String> {
        if change == Change::Run {
            let chosen = match node {
                Node::Suite => Chosen::Suite,
                Node::Project(p) => Chosen::Project(*p),
                Node::Item(p, path) => Chosen::Item(*p, path.clone()),
                Node::Keyword(p, i) => Chosen::Keyword(*p, *i),
                _ => return Ok(()),
            };
            self.run_this(&chosen);
            return Ok(());
        }
        // The window with its kinds, unless something is made from what there is.
        let kind = match change {
            Change::New | Change::NewAny | Change::Existing => {
                self.add_in(node, change == Change::NewAny, (change == Change::Existing).then_some(Side::Old));
                return Ok(());
            }
            Change::NewProject => Some((New::Project, vec![New::Project])),
            Change::NewTest => Some((New::Test, vec![])),
            Change::NewPart(ListKind::Tables) => Some((New::Table, vec![])),
            Change::NewPart(_) => Some((New::Script, vec![])),
            _ => None,
        };
        if let Some((kind, mut kinds)) = kind {
            if kinds.is_empty() {
                kinds = self.new_in(node);
            }
            self.add(node.clone(), kinds, kind, Some(Side::New));
            return Ok(());
        }
        let p = project_of(node).ok_or(t!("choose a project first"))?;
        let at = self.below_node(node);
        match change {
            Change::NewGroup => {
                self.asking = Some(Asking::Group { project: p, name: String::new(), at, fresh: true, error: None });
                return Ok(());
            }
            Change::Tagged => {
                self.asking = Some(Asking::Tagged { project: p, name: "@".into(), at, old: None, fresh: true, error: None });
                return Ok(());
            }
            Change::Retag => {
                let Node::Item(_, path) = node else { return Ok(()) };
                let now = self.projects()[p].item(path).and_then(|i| i.tags()).unwrap_or("@").to_string();
                self.asking = Some(Asking::Tagged { project: p, name: now, at, old: Some(path.clone()), fresh: true, error: None });
                return Ok(());
            }
            Change::Rename => {
                let (kind, file) = self.file_of_node(node).ok_or(t!("this cannot be renamed"))?;
                self.asking = Some(Asking::Rename { project: p, kind, name: name_of(&file), file, fresh: true, error: None });
                return Ok(());
            }
            Change::ToScript => {
                let listed = |p: usize, path: &Vec<usize>| {
                    let project = self.projects().get(p)?;
                    if let Target::Keyword(k) = project.target(project.item(path)?)? { Some(k.path.clone()) } else { None }
                };
                let test = match node {
                    Node::Item(p, path) => listed(*p, path),
                    _ => self.file_of_node(node).filter(|f| f.0 == ListKind::Keywords).map(|f| f.1),
                }.ok_or(t!("it is no longer there"))?;
                // As TestComplete: the first one is the one that is offered.
                let into = self.projects().get(p).and_then(|p| p.scripts.iter().find(|s| !self.session.read_only(&s.path))).map(|s| s.path.clone());
                let unit = self.session.free_unit(p);
                self.asking = Some(Asking::Script { project: p, name: name_of(&test), test, into, unit, fresh: true, error: None });
                return Ok(());
            }
            Change::CopyPart => {
                let (kind, of) = self.file_of_node(node).ok_or(t!("it is no longer there"))?;
                let asking = self.ask_for_part(p, kind, Some(of))?;
                self.add_copy(node, if kind == ListKind::Tables { New::Table } else { New::Script }, asking);
                return Ok(());
            }
            Change::CopyTest => {
                let asking = self.ask_for_test(node, p, true)?;
                self.add_copy(node, New::Test, asking);
                return Ok(());
            }
            _ => {}
        }
        match node {
            Node::Project(p) => {
                let (p, count) = (*p, self.projects().len());
                match change {
                    Change::Up if p > 0 => self.rearrange(|s| s.session.move_project(p, p - 1)),
                    Change::Down if p + 1 < count => self.rearrange(|s| s.session.move_project(p, p + 2)),
                    Change::Toggle => {
                        let value = if self.projects()[p].enabled { "False" } else { "True" };
                        self.session.set(&Place::ProjectEnabled(p), value)
                    }
                    _ => Ok(()),
                }
            }
            Node::Item(p, path) => {
                let (p, one) = (*p, Steps::one(path).ok_or(t!("that item is no longer there"))?);
                let (last, parent) = path.split_last().unwrap();
                let count = if parent.is_empty() { self.projects()[p].items.len() } else { self.projects()[p].item(parent).map_or(0, |i| i.children.len()) };
                match change {
                    Change::Up if *last > 0 => self.rearrange(|s| s.session.move_items(p, &one, parent, last - 1)).map(drop),
                    Change::Down if last + 1 < count => self.rearrange(|s| s.session.move_items(p, &one, parent, last + 2)).map(drop),
                    Change::Toggle => {
                        let on = self.projects()[p].item(path).is_some_and(|i| i.is_enabled());
                        self.session.set(&Place::ItemEnabled(p, path.clone()), if on { "False" } else { "True" })
                    }
                    Change::Repeat => self.rearrange(|s| s.session.repeat_items(p, &one)).map(|now| self.choose_item(p, now.parent, now.range.start)),
                    _ => Ok(()),
                }
            }
            Node::Keyword(p, i) => {
                let (p, i) = (*p, *i);
                match change {
                    Change::Repeat => {
                        let test = self.projects()[p].keywords[i].path.clone();
                        self.list_test(p, &test, Some(at))
                    }
                    _ => Ok(()),
                }
            }
            _ => Ok(()),
        }
    }

    /// Kind and file of what can have another name.
    fn file_of_node(&self, node: &Node) -> Option<(ListKind, PathBuf)> {
        let project = |p: &usize| self.projects().get(*p);
        match node {
            Node::Keyword(p, i) => Some((ListKind::Keywords, project(p)?.keywords.get(*i)?.path.clone())),
            Node::Part(p, kind, i) => Some((*kind, project(p)?.files(*kind).get(*i)?.path.clone())),
            _ => None,
        }
    }

    pub(super) fn ask_for_new_suite(&mut self) {
        self.add(Node::Suite, vec![New::Suite], New::Suite, Some(Side::New));
    }

    /// To open one or, if it is not there, to make it.
    pub(super) fn choose_suite(&mut self) {
        self.add(Node::Suite, vec![New::Suite], New::Suite, Some(Side::Old));
    }

    /// Where the suites are: next to the one that is open, or to the last ones.
    pub(super) fn home_of_suites(&self) -> String {
        let near = |s: &Path| Some(s.parent()?.parent()?.to_path_buf());
        let own = || std::env::var_os("USERPROFILE").map(|u| Path::new(&u).join("Documents"));
        self.session.suite.as_ref().and_then(|s| near(&s.path)).or_else(|| near(self.recent.suites.first()?)).or_else(own).unwrap_or_default().display().to_string()
    }

    /// The language to begin with: that of a project, or of the first one of the suite. Without any, one that TestComplete recommends.
    fn usual_language(&self, p: Option<usize>) -> Option<Language> {
        self.projects().get(p.unwrap_or(0)).map_or(Some(Language::JavaScript), |p| p.language)
    }

    /// What is asked for to create something in a place of the tree.
    pub(super) fn lists_asking(&self, node: &Node, kind: New, name: String) -> Result<Asking, String> {
        let p = project_of(node).ok_or(t!("choose a project first"));
        let (home, fresh, error) = (self.home_of_suites(), true, None);
        let mut out = match kind {
            New::Suite => Asking::Suite { language: self.usual_language(None), name: String::new(), home, projects: self.projects().iter().map(|_| false).collect(), fresh, error },
            New::Project => Asking::Project { like: project_of(node), language: self.usual_language(project_of(node)), home, name: String::new(), fresh, error },
            New::Test => self.ask_for_test(node, p?, false)?,
            New::Script => self.ask_for_part(p?, ListKind::Scripts, None)?,
            New::Table => self.ask_for_part(p?, ListKind::Tables, None)?,
            New::Scenarios if p.as_ref().is_ok_and(|p| self.has_list(*p, suite::ExtraKind::Scenarios)) => Asking::Feature { project: p?, name: String::new(), fresh, error },
            New::App | New::Region | New::File | New::Xml | New::Object | New::Events | New::Scenarios | New::Images => {
                let (project, extra) = (p?, kind.list().ok_or(t!("it cannot be added here"))?.1);
                let folder = self.session.place_of_extra(project, extra)?.parent().map(|f| f.display().to_string()).unwrap_or_default();
                Asking::Kept { project, kind, folder, name: String::new(), fresh, error }
            }
            New::Db => Asking::Rows { project: p?, name: String::new(), connection: self.last_connection(), query: false, source: String::new(), fresh, error },
            New::Map => {
                let project = p?;
                Asking::Map { project, name: String::new(), folder: 0, folders: self.session.folders_of_maps(project, &[]), fresh, error }
            }
        };
        let (Asking::Test { name: n, .. } | Asking::Group { name: n, .. } | Asking::Tagged { name: n, .. } | Asking::Rename { name: n, .. } | Asking::Part { name: n, .. } | Asking::Project { name: n, .. } | Asking::Suite { name: n, .. } | Asking::Map { name: n, .. } | Asking::Rows { name: n, .. } | Asking::Kept { name: n, .. } | Asking::Feature { name: n, .. } | Asking::Script { name: n, .. }) = &mut out;
        *n = name;
        Ok(out)
    }

    /// A script or a table, that may be made from another one.
    fn ask_for_part(&self, p: usize, kind: ListKind, of: Option<PathBuf>) -> Result<Asking, String> {
        let folders = self.session.folders_of(p, kind);
        if folders.is_empty() {
            return Err(t!("this project has no scripts").into());
        }
        let folder = of.as_ref().and_then(|f| folders.iter().position(|x| Some(file_id(x)) == f.parent().map(file_id))).unwrap_or(0);
        let name = of.as_ref().map(|f| tf!("{}_copy", name_of(f))).unwrap_or_default();
        Ok(Asking::Part { project: p, kind, language: self.projects().get(p).and_then(|p| p.language), copy_of: of, name, folder, folders, object: String::new(), size: (2, 1), taken: None, fresh: true, error: None })
    }

    /// A test, below a place of the tree. With the steps of the one that is there, for a copy.
    fn ask_for_test(&self, node: &Node, p: usize, copy: bool) -> Result<Asking, String> {
        let project = self.projects().get(p).ok_or(t!("that project is no longer there"))?;
        let of = match node {
            Node::Item(_, path) => project.item(path).and_then(|i| match project.target(i) {
                Some(Target::Keyword(k)) => Some(k.clone()),
                _ => None,
            }),
            Node::Keyword(_, i) => project.keywords.get(*i).cloned(),
            _ => None,
        };
        let listed = !matches!(node, Node::Keyword(..));
        let folders = self.session.test_folders(p);
        // Next to the test it is made from.
        let folder = of.as_ref().and_then(|k| folders.iter().position(|f| Some(file_id(f)) == k.path.parent().map(file_id))).unwrap_or(0);
        let copy_of = of.filter(|_| copy);
        let name = copy_of.as_ref().map(|k| tf!("{}_copy", k.name)).unwrap_or_default();
        Ok(Asking::Test { project: p, copy_of: copy_of.map(|k| k.path), name, folder, folders, listed, at: self.below_node(node), fresh: true, error: None })
    }

    /// Asks for another name for what is being seen.
    pub(super) fn rename_chosen(&mut self) {
        let node = match &self.chosen {
            Some(Chosen::Keyword(p, i)) => Node::Keyword(*p, *i),
            Some(Chosen::Part(p, k, i)) => Node::Part(*p, *k, *i),
            _ => return,
        };
        if self.commit_all() {
            match self.session.suite.as_ref().map(|s| s.path.clone()).filter(|s| self.session.locked(s)) {
                Some(f) => self.message = Some((false, tf!("{} is read-only", f.display()))),
                None => self.change_list(&node, Change::Rename),
            }
        }
    }

    fn choose_item(&mut self, p: usize, parent: Vec<usize>, index: usize) {
        self.choose(Chosen::Item(p, [&parent[..], &[index]].concat()));
    }

    /// Puts an existing test in a project, and in its list when it has a place, and says what else has had to be added.
    pub(super) fn list_test(&mut self, p: usize, test: &Path, at: Option<(Vec<usize>, usize)>) -> Result<(), String> {
        if at.is_none() && self.projects().get(p).is_some_and(|x| x.keywords.iter().any(|k| file_id(&k.path) == file_id(test))) {
            return Err(t!("the project already has it").into());
        }
        let added = self.rearrange(|s| s.session.add_test(p, test, at.as_ref().map(|a| (&a.0[..], a.1))))?;
        // Their names may be needed by the steps.
        self.catalog = None;
        match at {
            Some(at) => self.choose_item(p, at.0, at.1),
            None => if let Some(i) = self.projects()[p].keywords.iter().position(|k| file_id(&k.path) == file_id(test)) {
                self.choose(Chosen::Keyword(p, i));
            }
        }
        let names = |l: &[suite::Listed]| l.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ");
        let with: Vec<String> = [("tests", names(added.tests.get(1..).unwrap_or_default())), ("scripts", names(&added.scripts)), (t!("tables"), names(&added.tables))]
            .into_iter().filter(|(_, n)| !n.is_empty()).map(|(what, n)| format!("{what} {n}")).collect();
        if added.without_place {
            self.message = Some((false, t!("Added, but the project has no list of scripts: some of its steps are in red").into()));
        } else if !with.is_empty() {
            self.message = Some((true, tf!("Added with what it uses: {}", with.join("; "))));
        }
        let files: Vec<PathBuf> = std::iter::once(test.to_path_buf()).chain(added.tests.iter().chain(&added.scripts).map(|l| l.path.clone())).collect();
        let come = self.session.bring_names_of(p, &files);
        self.names_came(come);
        Ok(())
    }

    /// Shows where the entry or the project would go and takes it there when the button is released.
    pub(super) fn drag_node(&mut self, ui: &mut Ui, visible: &[(Node, Rect)]) {
        let (pointer, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        let (Some(at), Some(moving)) = (pointer, self.moving.clone()) else {
            self.moving = None;
            return;
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let area = ui.clip_rect();
        let push = if at.y < area.top() + ROW { ROW / 2.0 } else if at.y > area.bottom() - ROW { -ROW / 2.0 } else { 0.0 };
        if push != 0.0 {
            ui.scroll_with_delta(vec2(0.0, push));
            ui.ctx().request_repaint();
        }
        let row = visible.iter().find(|(_, r)| at.y >= r.top() && at.y < r.bottom());
        let half = row.is_some_and(|(_, r)| at.y < r.center().y);
        let line = |r: &Rect, top: bool, depth: usize| {
            let y = if top { r.top() } else { r.bottom() };
            Rect::from_min_max(pos2(r.left() + 34.0 + depth as f32 * 16.0, y), pos2(r.right(), y))
        };
        // Place, and what to paint.
        let target: Option<((Vec<usize>, usize), Rect, bool)> = match (&moving, row) {
            (Node::Project(_), Some((over, r))) => {
                let p = project_of(over).unwrap_or(0);
                let top = matches!(over, Node::Project(_)) && half;
                Some(((vec![], if top { p } else { p + 1 }), line(r, top, 0), false))
            }
            (Node::Item(p, own), Some((Node::Item(q, path), r))) if p == q => {
                let (last, parent) = path.split_last().unwrap();
                let group = self.projects().get(*p).and_then(|x| x.item(path)).is_some_and(|i| i.group);
                let part = (at.y - r.top()) / r.height();
                let place = if group && part > 0.3 { (path.clone(), 0) } else if half { (parent.to_vec(), *last) } else { (parent.to_vec(), last + 1) };
                let inside = group && part > 0.3;
                let mark = if inside { Rect::from_min_max(pos2(r.left() + 34.0 + path.len() as f32 * 16.0, r.top()), r.right_bottom()) } else { line(r, half, path.len() - 1) };
                Some((place, mark, inside)).filter(|(to, ..)| !to.0.starts_with(own))
            }
            _ => None,
        };
        if let Some((_, mark, inside)) = &target {
            let stroke = Stroke::new(2.0, look().accent);
            if *inside { ui.painter().rect_stroke(*mark, 4.0, stroke, egui::StrokeKind::Inside) } else { ui.painter().line_segment([mark.left_top(), mark.right_top()], stroke) };
        }
        if down {
            return;
        }
        self.moving = None;
        let Some(((parent, index), ..)) = target.filter(|_| self.set_aside()) else { return };
        self.message = None;
        let done = match moving {
            Node::Project(p) => self.rearrange(|s| s.session.move_project(p, index)),
            Node::Item(p, path) => {
                let one = Steps::one(&path).unwrap();
                let done = self.rearrange(|s| s.session.move_items(p, &one, &parent, index)).map(drop);
                self.open_nodes.insert(Node::Item(p, parent));
                done
            }
            _ => Ok(()),
        };
        if let Err(e) = done {
            self.message = Some((false, e));
        }
    }

    /// Window that asks for what a new test or a new group needs.
    pub(super) fn asked(&mut self, ctx: &egui::Context) {
        use dialog_ui::{Head, dialog, foot, main, other};
        if let Some(a) = self.creating.take() {
            let asking = self.asking.take();
            return self.adding_window(ctx, a, asking);
        }
        let Some(mut asking) = self.asking.take() else { return };
        let (mut accept, mut cancel) = (false, false);
        let title = match &asking {
            Asking::Test { copy_of: Some(_), .. } | Asking::Test { .. } => t!("New test").into(),
            Asking::Group { .. } => t!("New group").into(),
            Asking::Tagged { .. } => t!("Tests with some tags").into(),
            Asking::Rename { kind, .. } => tf!("Rename {}", match kind { ListKind::Keywords => t!("the test¦rename"), ListKind::Scripts => t!("the script¦rename"), ListKind::Tables => t!("the table¦rename") }),
            Asking::Script { .. } => t!("Convert to script").into(),
            Asking::Project { .. } => t!("New project").into(),
            Asking::Suite { .. } => t!("New suite").into(),
            Asking::Map { .. } => t!("New name mapping").into(),
            Asking::Rows { .. } => t!("New rows of a database").into(),
            Asking::Kept { kind, .. } => kind.about().2.into(),
            Asking::Feature { .. } => t!("New file of scenarios").into(),
            Asking::Part { kind, .. } => String::from(if *kind == ListKind::Tables { t!("New table") } else { t!("New script") }),
        };
        let about = match &asking {
            Asking::Test { copy_of: Some(f), .. } => tf!("With the steps of {}", name_of(f)),
            Asking::Part { copy_of: Some(f), .. } => tf!("Like {}", name_of(f)),
            Asking::Rename { file, .. } => tf!("It is now called {}", name_of(file)),
            Asking::Script { test, .. } => tf!("With the steps of {}", name_of(test)),
            Asking::Tagged { .. } => t!("One of them, or an expression: @fast and not @web").into(),
            _ => String::new(),
        };
        let (symbol, shade) = match &asking {
            Asking::Test { .. } | Asking::Rename { kind: ListKind::Keywords, .. } => (icon::TEST, look().accent),
            Asking::Group { .. } => (icon::FOLDER, look().accent),
            Asking::Tagged { .. } => (icon::TAG, look().good),
            Asking::Project { .. } => (icon::PROJECT, look().warn),
            Asking::Suite { .. } => (icon::SUITE, look().accent),
            Asking::Map { .. } => (icon::CONTROL, look().accent),
            Asking::Rows { .. } => (icon::TABLE, look().good),
            Asking::Kept { kind, .. } => (kind.about().0, kind.about().1),
            Asking::Feature { .. } => (icon::LIST, look().good),
            Asking::Part { kind: ListKind::Tables, .. } | Asking::Rename { kind: ListKind::Tables, .. } => (icon::TABLE, look().good),
            Asking::Part { .. } | Asking::Script { .. } | Asking::Rename { .. } => (icon::CODE, look().violet),
        };
        let (_, leave) = dialog(ctx, "new", 560.0, Head { icon: symbol, shade, title: &title, about: &about }, |ui| {
            accept |= self.form(ui, &mut asking, None);
            foot(ui, |_| {}, |ui| {
                accept |= ui.add(main(if matches!(asking, Asking::Rename { .. }) { t!("Rename") } else if matches!(asking, Asking::Script { .. }) { t!("Convert") } else if matches!(asking, Asking::Tagged { old: Some(_), .. }) { t!("Change") } else { t!("Create") })).clicked();
                cancel |= ui.add(other(t!("Cancel"))).clicked();
            });
        });
        if accept {
            match self.create_asked(&asking) {
                Ok(said) => return self.message = Some((true, said)),
                Err(e) => asking.fail(e),
            }
        }
        if !cancel && !leave {
            self.asking = Some(asking);
        }
    }

    /// The boxes of what is asked for. `given` is the name that the window gave, when it is the one that adds things. Whether `Intro` has been
    /// pressed in the name.
    pub(super) fn form(&mut self, ui: &mut Ui, asking: &mut Asking, given: Option<&mut String>) -> bool {
        use dialog_ui::{label, note};
        if let Asking::Kept { kind, folder, fresh, error, .. } = asking {
            return self.kept_form(ui, *kind, folder, fresh, error);
        }
        let tagged = if let Asking::Tagged { project, .. } = &*asking { Some(*project) } else { None };
        let script = matches!(asking, Asking::Script { .. });
        let (name, fresh, error) = match &mut *asking {
            Asking::Test { name, fresh, error, .. } | Asking::Group { name, fresh, error, .. } | Asking::Tagged { name, fresh, error, .. } | Asking::Rename { name, fresh, error, .. } | Asking::Part { name, fresh, error, .. } | Asking::Project { name, fresh, error, .. } | Asking::Suite { name, fresh, error, .. } | Asking::Map { name, fresh, error, .. } | Asking::Rows { name, fresh, error, .. } | Asking::Kept { name, fresh, error, .. } | Asking::Feature { name, fresh, error, .. } | Asking::Script { name, fresh, error, .. } => (name, fresh, error),
        };
        ui.label(RichText::new(if tagged.is_some() { t!("Tags") } else if script { t!("Name of the routine") } else { t!("Name") }).small().color(look().dim));
        let r = ui.add(TextEdit::singleline(name).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
        if std::mem::take(fresh) {
            r.request_focus();
            // The whole name, to write another one over it.
            if error.is_none() {
                let mut state = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(name.chars().count()))));
                state.store(ui.ctx(), r.id);
            }
        }
        if r.changed() {
            *error = None;
        }
        let accept = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        // Which ones they are, before accepting it.
        if let Some(project) = tagged.and_then(|p| self.projects().get(p)) {
            match self.tagged(project).with(name) {
                Ok(all) if name.trim() == "@" || name.trim().is_empty() => drop(all),
                Ok(all) if all.is_empty() => note(ui, t!("No test of the project has them")),
                Ok(all) => note(ui, &tf!("It runs {}: {}", plan_ui::count(all.len(), "test", "tests"), all.join(", "))),
                Err(_) => {}
            }
        }
        if let Some(e) = error {
            ui.label(RichText::new(&*e).color(look().bad));
        }
        if let Some(given) = given {
            self.start_from(ui, asking, given);
        }
        if let Asking::Part { project, kind: ListKind::Scripts, language, copy_of: None, .. } = &mut *asking {
            let fixed = self.session.has_language(*project);
            language_box(ui, language, fixed);
            if fixed {
                note(ui, &tf!("A project of TestComplete only admits scripts of one language, and this one has {}. For another one, create another project", Language::called(*language)));
            } else {
                note(ui, t!("It will be the language of the whole project: TestComplete only admits one in each project"));
            }
        }
        if let Asking::Project { like, language, home, .. } = &mut *asking {
            label(ui, t!("Start from"));
            let names: Vec<&str> = self.projects().iter().map(|p| p.name.as_str()).collect();
            let none = t!("Empty");
            ComboBox::from_id_salt("like").width(ui.available_width()).selected_text(like.and_then(|l| names.get(l).copied()).unwrap_or(none)).show_ui(ui, |ui| {
                ui.selectable_value(like, None, none);
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(like, Some(i), *n);
                }
            });
            if like.is_none() {
                language_box(ui, language, false);
            }
            label(ui, t!("Folder"));
            let near = PathBuf::from(&*home);
            with_button(ui, home, || files::choose_folder(t!("Folder where that of the project is created"), Some(&near)));
            note(ui, if like.is_some() {
                t!("It will have its settings, its name mapping, its programs and its scripts, without tests or tables. Its folder is created on the disk now; that it is in the suite, when saving")
            } else {
                t!("The tested program is added later, in its TestedApps. Its folder is created on the disk now; that it is in the suite, when saving")
            });
        }
        if let Asking::Suite { projects, home, language, .. } = &mut *asking {
            label(ui, t!("Folder"));
            let near = PathBuf::from(&*home);
            with_button(ui, home, || files::choose_folder(t!("Folder where that of the suite is created"), Some(&near)));
            if !projects.is_empty() {
                label(ui, t!("Projects of this suite that it will have too"));
                ScrollArea::vertical().id_salt("suite projects").max_height(260.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (p, on) in self.projects().iter().zip(projects.iter_mut()) {
                        theme::check(ui, on, &p.name);
                    }
                });
            }
            if !projects.contains(&true) {
                language_box(ui, language, false);
            }
            note(ui, if projects.contains(&true) { t!("It is created on the disk now, and opened") } else { t!("It begins with an empty project, with the same name. It is created on the disk now, and opened. The tested program is added later, in its TestedApps") });
        }
        if let Asking::Rows { project, connection, query, source, .. } = &mut *asking {
            databases_ui::source_boxes(ui, connection, query, source);
            if !self.has_list(*project, suite::ExtraKind::Db) {
                note(ui, &tf!("{list} is created in the project. Without a connection it is empty, and more can be added later"; list = "Stores > DBTables"));
            }
            note(ui, t!("Its data are read when it is created. The database is only read"));
        }
        if let Asking::Feature { .. } = &*asking {
            note(ui, t!("A .feature file, with a scenario to fill in. One that is already there is added from Scenarios"));
        }
        if let Asking::Script { project, into, unit, .. } = &mut *asking {
            label(ui, t!("Script"));
            let new = tf!("A new one: {unit}"; unit = unit);
            let now = into.as_ref().map_or(new.clone(), |f| name_of(f));
            ComboBox::from_id_salt("into").width(ui.available_width()).height(320.0).selected_text(now).show_ui(ui, |ui| {
                ui.selectable_value(into, None, new);
                for s in self.projects().get(*project).into_iter().flat_map(|p| &p.scripts) {
                    ui.add_enabled_ui(!self.session.locked(&s.path), |ui| ui.selectable_value(into, Some(s.path.clone()), &s.name));
                }
            });
            note(ui, t!("It goes at the end of the script. The test and the plan stay as they are. What no line of code can do is written as an error, with what it was"));
        }
        if let Asking::Rename { .. } = &*asking {
            note(ui, t!("It also changes in all the projects that have it and in the steps and scripts that use it. Everything is saved and undone together"));
        }
        if let Asking::Part { project, object, size, taken: Some(t), .. } = &mut *asking {
            self.taken_choices(ui, *project, object, size, t);
        } else if let Asking::Part { kind: ListKind::Tables, copy_of: None, object, size, .. } = &mut *asking {
            label(ui, t!("Control to compare with"));
            ui.add(TextEdit::singleline(object).margin(Margin::symmetric(8, 7)).hint_text("Aliases.…").font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                self.aim_button(ui, inspect_ui::To::Rows, t!("Drag"));
                ui.label(RichText::new(t!("to the grid or the list of the open application, and the table is made with the rows that it has")).small().color(look().dim));
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(t!("Columns"));
                ui.add(egui::DragValue::new(&mut size.0).range(1..=200));
                ui.add_space(12.0);
                ui.label(t!("Rows"));
                ui.add(egui::DragValue::new(&mut size.1).range(1..=1000));
            });
        }
        if let Asking::Test { folder, folders, .. } | Asking::Part { folder, folders, .. } | Asking::Map { folder, folders, .. } = &mut *asking {
            label(ui, t!("Folder of the file"));
            // Seen from the folder of the suites.
            let home = self.session.home().unwrap_or_default();
            let short = |f: &PathBuf| f.strip_prefix(&home).unwrap_or(f).display().to_string();
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("folder").width(ui.available_width() - 70.0).truncate().selected_text(folders.get(*folder).map(short).unwrap_or_default()).show_ui(ui, |ui| {
                    for (i, f) in folders.iter().enumerate() {
                        ui.selectable_value(folder, i, short(f));
                    }
                });
                // Another one, besides those that already have something.
                if ui.button(t!("Choose…")).clicked() {
                    if let Some(f) = files::choose_folder(t!("Folder of the file"), folders.get(*folder).map(PathBuf::as_path)) {
                        *folder = folders.iter().position(|x| file_id(x) == file_id(&f)).unwrap_or(folders.len());
                        if *folder == folders.len() {
                            folders.push(f);
                        }
                    }
                }
            });
        }
        if let Asking::Test { listed, .. } = &mut *asking {
            ui.add_space(10.0);
            theme::check(ui, listed, t!("Add it to the execution plan")).on_hover_text(t!("If not checked, only other tests can use it"));
        }
        accept
    }

    /// Only where it is kept: it is made empty, and what goes in it is added there.
    fn kept_form(&self, ui: &mut Ui, kind: New, folder: &mut String, fresh: &mut bool, error: &mut Option<String>) -> bool {
        use dialog_ui::note;
        let Some((list, _)) = kind.list() else { return false };
        ui.label(RichText::new(t!("Folder of the file")).small().color(look().dim));
        let (was, near) = (folder.clone(), PathBuf::from(folder.trim()));
        // The nearest one that is already there.
        let r = with_button(ui, folder, || files::choose_folder(t!("Folder of the file"), near.ancestors().find(|f| f.is_dir())));
        if std::mem::take(fresh) {
            r.request_focus();
        }
        if *folder != was {
            *error = None;
        }
        if let Some(e) = error {
            ui.label(RichText::new(&*e).color(look().bad));
        }
        note(ui, &match kind {
            New::Events => t!("Events is created empty. Which ones are answered, and by what, is chosen in it").to_string(),
            New::Scenarios => t!("Scenarios is created empty. Its files are written or added in it").into(),
            New::Images => t!("ImageRepository is created empty. Its pictures are taken in it").into(),
            New::App => t!("TestedApps is created empty. The programs are added in it").into(),
            _ => tf!("{list} is created empty. What it has is added in it"; list = list),
        });
        r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
    }

    pub(super) fn has_list(&self, p: usize, kind: suite::ExtraKind) -> bool {
        self.projects().get(p).is_some_and(|p| p.extras.iter().any(|x| x.kind == kind))
    }

    /// What has been asked for in `kept_form`, and it is shown to fill it.
    fn create_kept(&mut self, p: usize, kind: New, folder: &str) -> Result<String, String> {
        let (name, extra) = kind.list().ok_or(t!("it cannot be added here"))?;
        let folder = PathBuf::from(folder.trim().trim_matches('"').trim());
        self.rearrange(|s| s.session.create_extra(p, extra, Some(&folder)))?;
        if let Some(e) = self.projects().get(p).and_then(|x| x.extras.iter().position(|x| x.kind == extra)) {
            self.choose(Chosen::Extra(p, e));
        }
        Ok(tf!("{name} created. It has to be saved"; name = name))
    }

    /// Empty, or as another one of the project.
    fn start_from(&self, ui: &mut Ui, asking: &mut Asking, given: &mut String) {
        let (project, kind, copy_of, name, folder, folders) = match asking {
            Asking::Test { project, copy_of, name, folder, folders, .. } => (*project, ListKind::Keywords, copy_of, name, folder, folders),
            Asking::Part { project, kind, copy_of, name, folder, folders, taken: None, .. } => (*project, *kind, copy_of, name, folder, folders),
            _ => return,
        };
        let Some(project) = self.projects().get(project) else { return };
        let mut all: Vec<&suite::Listed> = project.files(kind).iter().collect();
        all.sort_by_key(|l| l.name.to_lowercase());
        dialog_ui::label(ui, t!("Start from"));
        let now = copy_of.as_ref().map_or(t!("Empty").to_string(), |f| name_of(f));
        let mut chosen = None;
        ComboBox::from_id_salt("from").width(ui.available_width()).height(320.0).selected_text(now).show_ui(ui, |ui| {
            if ui.selectable_label(copy_of.is_none(), t!("Empty")).clicked() {
                chosen = Some(None);
            }
            for l in all {
                if ui.selectable_label(copy_of.as_ref() == Some(&l.path), &l.name).clicked() {
                    chosen = Some(Some(l.path.clone()));
                }
            }
        });
        if let Some(from) = chosen {
            // The name follows what it is made from, until another one is typed.
            let fresh = from.as_ref().map(|f| tf!("{}_copy", name_of(f)));
            if let (true, Some(fresh)) = (*name == *given, fresh) {
                (*name, *given) = (fresh.clone(), fresh);
            }
            if let Some(i) = from.as_ref().and_then(|f| folders.iter().position(|x| Some(file_id(x)) == f.parent().map(file_id))) {
                *folder = i;
            }
            *copy_of = from;
        }
    }

    /// Makes what has been asked for, and says it.
    pub(super) fn create_asked(&mut self, asking: &Asking) -> Result<String, String> {
        let mut said = t!("Created. It has to be saved").to_string();
        let done = match asking {
            Asking::Project { like, language, home, name, .. } => {
                let (like, language) = (*like, *language);
                self.rearrange(|s| s.session.create_project_in(Some(Path::new(home.trim())), name, like, language)).map(|file| {
                    if let Some(p) = self.projects().iter().position(|x| file_id(&x.path) == file_id(&file)) {
                        self.choose(Chosen::Project(p));
                    }
                    said = t!("Project created. The suite has to be saved").into();
                })
            }
            Asking::Suite { name, home, projects, language, .. } => {
                let chosen: Vec<usize> = (0..projects.len()).filter(|p| projects[*p]).collect();
                self.session.create_suite_in(Some(Path::new(home.trim())), name, &chosen, *language).map(|file| {
                    self.request(Next::Open(file));
                    said = if chosen.is_empty() { t!("Suite created. Add the tested program in TestedApps") } else { t!("Suite created") }.into();
                })
            }
            Asking::Rows { project, name, connection, query, source, .. } => {
                let new = openguitest_studio::dbtable::DbTable { name: name.clone(), connection: connection.trim().into(), query: *query, source: source.trim().into(), ..Default::default() };
                self.create_database(*project, &new)
            }
            Asking::Kept { project, kind, folder, .. } => self.create_kept(*project, *kind, folder).map(|s| said = s),
            Asking::Feature { project, name, .. } => {
                let p = *project;
                self.rearrange(|s| s.session.add_feature(p, name, None)).map(|file| {
                    let list = self.projects()[p].extras.iter().enumerate().find(|x| x.1.kind == suite::ExtraKind::Scenarios);
                    let at = list.and_then(|(e, x)| Some((e, x.entries.iter().position(|f| f.file.as_ref().is_some_and(|f| file_id(f) == file_id(&file)))?)));
                    if let Some((e, i)) = at {
                        self.see_stored(p, e, i);
                    }
                })
            }
            Asking::Map { project, name, folder, folders, .. } => {
                let (p, folder) = (*project, folders.get(*folder).cloned().unwrap_or_default());
                self.rearrange(|s| s.session.create_map(p, name, &folder)).map(|_| {
                    self.catalog = None;
                    self.choose(Chosen::Map(p));
                })
            }
            Asking::Rename { project, kind, file, name, .. } => {
                let (p, kind, seen) = (*project, *kind, self.chosen.clone());
                let was = matches!(&seen, Some(Chosen::Keyword(..) | Chosen::Part(..))) && self.other_file().or(self.test.as_ref().map(|t| t.0.clone())).is_some_and(|f| file_id(&f) == file_id(file));
                self.rearrange(|s| {
                    let (new, others) = s.session.rename_file(kind, file, name)?;
                    if new != *file {
                        s.move_tab(file, &new);
                    }
                    Ok((new, others))
                }).map(|(new, others)| {
                    self.catalog = None;
                    said = match others {
                        0 => t!("It was already called that").into(),
                        n => tf!("It is called {}. It changes in {}. It has to be saved", name_of(&new), plan_ui::count(n, t!("more file"), t!("more files"))),
                    };
                    if was {
                        let project = &self.projects()[p];
                        let i = project.files(kind).iter().position(|l| file_id(&l.path) == file_id(&new));
                        if let Some(i) = i {
                            // It is the same thing: there is nowhere to go back to.
                            self.put(if kind == ListKind::Keywords { Chosen::Keyword(p, i) } else { Chosen::Part(p, kind, i) });
                            self.arrive(None);
                        }
                    }
                })
            }
            Asking::Part { project, name, folder, folders, object, size, taken: Some(t), .. } => {
                let folder = folders.get(*folder).cloned().unwrap_or_default();
                self.keep_taken(*project, name, &folder, object, size.1, t).map(|s| said = s)
            }
            Asking::Part { project, kind, language, copy_of, name, folder, folders, object, size, .. } => {
                let (p, kind, language) = (*project, *kind, *language);
                let folder = folders.get(*folder).cloned().unwrap_or_default();
                self.rearrange(|s| match kind {
                    ListKind::Tables => s.session.create_table(p, name, &folder, copy_of.as_deref(), object, *size),
                    _ if copy_of.is_none() => s.session.create_script_in(p, name, &folder, language),
                    _ => s.session.create_script(p, name, &folder, copy_of.as_deref()),
                }).map(|file| {
                    self.catalog = None;
                    if let Some(i) = self.projects()[p].files(kind).iter().position(|l| file_id(&l.path) == file_id(&file)) {
                        self.choose(Chosen::Part(p, kind, i));
                        self.fix_tab();
                    }
                })
            }
            Asking::Script { project, test, into, unit, name, .. } => {
                let p = *project;
                self.rearrange(|s| s.session.convert(p, test, into.as_deref().ok_or(unit.as_str()), name)).map(|(file, left)| {
                    self.catalog = None;
                    said = match left.len() {
                        0 => tf!("{name} is at the end of {}. It has to be saved", name_of(&file); name = name.trim()),
                        n => tf!("{name} is at the end of {}, without {n} things that could not be converted: {}. It has to be saved", name_of(&file), left.iter().take(3).map(|l| l.replace('\n', " ")).collect::<Vec<_>>().join("; "); name = name.trim(), n = n),
                    };
                    self.open_routine(p, &name_of(&file), name.trim());
                    self.fix_tab();
                })
            }
            Asking::Group { project, name, at, .. } => {
                let (p, at) = (*project, at.clone());
                self.rearrange(|s| s.session.add_group(p, &at.0, at.1, name)).map(|_| {
                    self.open_nodes.insert(Node::Item(p, [&at.0[..], &[at.1]].concat()));
                    self.choose_item(p, at.0, at.1);
                })
            }
            Asking::Tagged { project, name, at, old, .. } => {
                let (p, at) = (*project, at.clone());
                self.rearrange(|s| s.session.put_tagged(p, (&at.0, at.1), old.as_deref(), name)).map(|()| match old.as_deref().and_then(<[usize]>::split_last) {
                    Some((last, parent)) => self.choose_item(p, parent.to_vec(), *last),
                    None => self.choose_item(p, at.0, at.1),
                })
            }
            Asking::Test { project, copy_of, name, folder, folders, listed, at, .. } => {
                let (p, at) = (*project, at.clone());
                let place = listed.then_some((&at.0[..], at.1));
                let done = match folders.get(*folder) {
                    Some(f) => self.rearrange(|s| s.session.create_test(p, name, f, copy_of.as_deref(), place)),
                    None => Err(t!("the project has no folder of tests").into()),
                };
                done.map(|file| {
                    if copy_of.is_some() {
                        self.message = None;
                        let come = self.session.bring_names_of(p, std::slice::from_ref(&file));
                        self.names_came(come);
                    }
                    // To fill it.
                    if let Some(i) = self.projects()[p].keywords.iter().position(|k| file_id(&k.path) == file_id(&file)) {
                        self.choose(Chosen::Keyword(p, i));
                    }
                })
            }
        };
        done.map(|_| said)
    }
}

/// The language of what is created, with how the names of its scripts end. `fixed`, it is seen and cannot be changed.
fn language_box(ui: &mut Ui, language: &mut Option<Language>, fixed: bool) {
    let said = |l: Option<Language>| format!("{} (.{})", Language::called(l), Language::ending(l));
    dialog_ui::label(ui, t!("Language of the scripts"));
    ui.add_enabled_ui(!fixed, |ui| {
        ComboBox::from_id_salt("language").width(ui.available_width()).selected_text(said(*language)).show_ui(ui, |ui| {
            for l in Language::ALL {
                ui.selectable_value(language, l, said(l));
            }
        });
    });
    if language.is_none() && !fixed {
        ui.label(RichText::new(t!("TestComplete does not have scenarios in DelphiScript, and the language of a project cannot be changed later")).small().color(look().dim));
    }
}

/// A box with a button that chooses what goes in it.
pub(super) fn with_button(ui: &mut Ui, text: &mut String, choose: impl FnOnce() -> Option<PathBuf>) -> egui::Response {
    ui.horizontal(|ui| {
        let r = ui.add(TextEdit::singleline(text).margin(Margin::symmetric(8, 7)).desired_width(ui.available_width() - 70.0));
        if ui.button(t!("Choose…")).clicked() {
            if let Some(f) = choose() {
                *text = f.display().to_string();
            }
        }
        r
    }).inner
}

pub(super) fn project_of(node: &Node) -> Option<usize> {
    match node {
        Node::Suite | Node::Logs | Node::LogsOf(_) | Node::Live | Node::Log(_) => None,
        Node::Project(p) | Node::Tests(p) | Node::Folder(p, _) | Node::Item(p, _) | Node::Keyword(p, _) | Node::Parts(p, _) | Node::Part(p, ..) | Node::Stores(p) | Node::Map(p) | Node::Extra(p, _) | Node::Stored(p, ..) => Some(*p),
    }
}
