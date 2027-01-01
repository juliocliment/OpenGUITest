//! The window that adds something: new, or that already exists. It is always the same one, and what it offers, and what is chosen when it opens,
//! depend on where it is asked for.

use super::*;
use eframe::egui::vec2;
use lists_ui::{Asking, Change};
use openguitest_studio::session::near::{Item, Near, Search};
use openguitest_studio::suite::ExtraKind;

/// What can be created, as TestComplete calls it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum New {
    Suite,
    Project,
    Test,
    Script,
    Table,
    App,
    Region,
    File,
    Xml,
    Db,
    Object,
    Map,
    Events,
    Scenarios,
    Images,
}

impl New {
    /// Its icon, its colour, its name, what it is, and how the first one is called.
    pub fn about(self) -> (&'static str, Color32, &'static str, &'static str, &'static str) {
        match self {
            New::Suite => (icon::SUITE, look().accent, "Project Suite", t!("Several projects that run in order"), "Suite"),
            New::Project => (icon::PROJECT, look().warn, "Project", t!("A project, with its plan, its name mapping and its programs"), "Project"),
            New::Test => (icon::TEST, look().accent, "Keyword Test", t!("A test made of steps, which are added, dragged or recorded"), "Test"),
            New::Script => (icon::CODE, look().violet, "Script Unit", t!("A script with routines, in the language of the project"), "Unit"),
            New::Table => (icon::TABLE, look().good, "Table", t!("A table with what there has to be in a grid or a list"), "Table"),
            New::App => (icon::APPS, look().accent, "Tested Application", t!("A program that the tests open: the tested one, or another one that is needed"), ""),
            New::Region => (icon::PICTURE, look().accent, "Region", t!("A .png picture to compare the screen with"), ""),
            New::File => (icon::PAGE, look().accent, "File", t!("A file of any kind to compare others with"), ""),
            New::Xml => (icon::CODE, look().accent, "XML", t!("An XML document to compare others with, node by node"), ""),
            New::Db => (icon::TABLE, look().good, "DB Table", t!("The rows of a database, to compare them with what it has later"), "DBTable"),
            New::Object => (icon::CONTROL, look().accent, "Object", t!("A control with its properties, to compare that of the application with it. It is stored from the inspector, or taken from a file"), ""),
            New::Map => (icon::CONTROL, look().accent, "Name Mapping", t!("The name mapping: how the controls that the tests use are recognised"), "NameMapping"),
            New::Events => (icon::ACT, look().accent, "Events", t!("A test or a routine that is called when something happens while it runs: a test begins, an error is written…"), ""),
            New::Scenarios => (icon::LIST, look().good, "Scenarios", t!("Tests in Gherkin, in the words of whoever uses the program: Given, When, Then. The functions of the scripts do each step"), ""),
            New::Images => (icon::PICTURE, look().accent, "Image Repository", t!("Controls that are found on the screen by their picture, when they cannot be recognised in another way"), ""),
        }
    }

    /// The list of the project in which it goes, that is made with the first one or empty.
    pub fn list(self) -> Option<(&'static str, ExtraKind)> {
        Some(match self {
            New::App => ("TestedApps", ExtraKind::Apps),
            New::Region => ("Stores > Regions", ExtraKind::Regions),
            New::File => ("Stores > Files", ExtraKind::Files),
            New::Xml => ("Stores > XML", ExtraKind::Xml),
            New::Db => ("Stores > DBTables", ExtraKind::Db),
            New::Object => ("Stores > Objects", ExtraKind::Objects),
            New::Events => ("Events", ExtraKind::Events),
            New::Scenarios => ("Scenarios", ExtraKind::Scenarios),
            New::Images => ("ImageRepository", ExtraKind::Images),
            _ => return None,
        })
    }

    /// Those whose list is made here, and what goes in it is always a file that is already there.
    fn is_file(self) -> bool {
        matches!(self, New::App | New::Region | New::File | New::Xml | New::Object)
    }

    /// Those that are only made here, without anything to choose of what already exists.
    fn only_new(self) -> bool {
        matches!(self, New::Db | New::Events | New::Scenarios | New::Images)
    }
}

#[cfg(test)]
thread_local! {
    /// The tests wait for what is looked for, but for those of what is seen meanwhile.
    pub(super) static SLOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The two sides of the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    New,
    Old,
}

/// The window, from where it has been opened, and what is chosen in it.
pub(super) struct Adding {
    node: Node,
    pub kinds: Vec<New>,
    pub now: New,
    pub side: Side,
    /// The name that it gave. Another one has been typed when it is not this one.
    given: String,
    /// Why nothing new of this kind can be made here.
    refused: Option<String>,
    /// What there is around of each kind, looked for when it is seen.
    found: HashMap<New, Search>,
    /// It has been opened on what already exists, that may be nothing: then it is something new.
    unsure: bool,
    search: String,
    at: usize,
    fresh: bool,
    pub marked: Vec<PathBuf>,
    /// The row with the cursor: it is the one that is taken without any marked.
    pointed: Option<PathBuf>,
    /// The tests go to the plan too.
    pub plan: bool,
    error: Option<String>,
}

impl Studio {
    /// What can be created in a place of the tree.
    pub(super) fn new_in(&self, node: &Node) -> Vec<New> {
        let Some(p) = lists_ui::project_of(node) else { return if *node == Node::Suite { vec![New::Project] } else { vec![] } };
        let Some(project) = self.projects().get(p) else { return vec![] };
        let kind = |e: &usize| project.extras.get(*e).map(|x| x.kind);
        match node {
            Node::Project(_) => self.new_in_project(p),
            Node::Tests(_) | Node::Folder(..) | Node::Item(..) | Node::Keyword(..) => vec![New::Test],
            Node::Parts(_, ListKind::Scripts) => vec![New::Script],
            Node::Parts(..) => vec![New::Table],
            Node::Stores(_) => vec![New::Table, New::Region, New::File, New::Xml, New::Db, New::Object],
            Node::Extra(_, e) if kind(e) == Some(ExtraKind::Apps) => vec![New::App],
            Node::Extra(_, e) if kind(e) == Some(ExtraKind::Regions) => vec![New::Region],
            Node::Extra(_, e) if kind(e) == Some(ExtraKind::Files) => vec![New::File],
            Node::Extra(_, e) if kind(e) == Some(ExtraKind::Xml) => vec![New::Xml],
            Node::Extra(_, e) if kind(e) == Some(ExtraKind::Db) => vec![New::Db],
            Node::Extra(_, e) if kind(e) == Some(ExtraKind::Objects) => vec![New::Object],
            Node::Extra(_, e) if kind(e) == Some(ExtraKind::Scenarios) && project.language.is_some() => vec![New::Scenarios],
            _ => vec![],
        }
    }

    fn new_in_project(&self, p: usize) -> Vec<New> {
        let Some(project) = self.projects().get(p) else { return vec![] };
        let mut out = vec![New::Test, New::Script, New::Table, New::App, New::Region, New::File, New::Xml, New::Db, New::Object];
        // Only what it does not have: there is one for the whole project.
        if !self.has_list(p, ExtraKind::Events) {
            out.push(New::Events);
        }
        // TestComplete does not have them in DelphiScript.
        if project.language.is_some() {
            out.push(New::Scenarios);
        }
        if !self.has_list(p, ExtraKind::Images) {
            out.push(New::Images);
        }
        if project.maps.is_empty() {
            out.push(New::Map);
        }
        out
    }

    /// Opens the window for a place of the tree. With `all`, with everything that its project can have, and what is being seen chosen.
    pub(super) fn add_in(&mut self, node: &Node, all: bool, side: Option<Side>) {
        let kinds = self.kinds_in(node, all);
        let seen = match &self.chosen {
            Some(Chosen::Part(_, ListKind::Scripts, _)) => Some(New::Script),
            Some(Chosen::Part(..)) => Some(New::Table),
            Some(Chosen::Extra(p, e)) => match self.projects().get(*p).and_then(|p| p.extras.get(*e)).map(|x| x.kind) {
                Some(ExtraKind::Apps) => Some(New::App),
                Some(ExtraKind::Regions) => Some(New::Region),
                Some(ExtraKind::Files) => Some(New::File),
                Some(ExtraKind::Xml) => Some(New::Xml),
                Some(ExtraKind::Db) => Some(New::Db),
                Some(ExtraKind::Objects) => Some(New::Object),
                Some(ExtraKind::Scenarios) => Some(New::Scenarios),
                _ => None,
            },
            _ => None,
        };
        let first = seen.filter(|k| all && kinds.contains(k)).or(kinds.first().copied());
        if let Some(kind) = first {
            self.add(node.clone(), kinds, kind, side);
        }
    }

    /// The same, with one of the things chosen. Without a side, on the one that is usually wanted.
    pub(super) fn add(&mut self, node: Node, kinds: Vec<New>, kind: New, side: Option<Side>) {
        self.message = None;
        let plan = matches!(node, Node::Project(_) | Node::Item(..));
        let mut a = Adding { node, kinds, now: kind, side: Side::New, given: String::new(), refused: None, found: HashMap::new(), search: String::new(), at: 0, fresh: true, marked: vec![], pointed: None, plan, error: None, unsure: false };
        self.asking = self.begin(&mut a, None);
        a.side = side.unwrap_or(match kind {
            // The projects are usually there already.
            New::Project => Side::Old,
            // The list is made first; with it, what the others have is at hand.
            k if self.only_old(&a.node, k) => Side::Old,
            _ => Side::New,
        });
        a.unsure = side.is_none() && kind == New::Project;
        self.creating = Some(a);
    }

    /// The list is already there, and there is only one in each project: only what goes in it can be added.
    fn only_old(&self, node: &Node, kind: New) -> bool {
        kind.is_file() && lists_ui::project_of(node).is_some_and(|p| kind.list().is_some_and(|l| self.has_list(p, l.1)))
    }

    /// The window with something that is made from another one.
    pub(super) fn add_copy(&mut self, node: &Node, kind: New, asking: Asking) {
        self.add(node.clone(), vec![kind], kind, Some(Side::New));
        if let Some(a) = &mut self.creating {
            a.given = asking.name().to_string();
        }
        self.asking = Some(asking);
    }

    /// What is asked for to make one of the chosen kind, with a name that has been typed or one that is free.
    fn begin(&self, a: &mut Adding, typed: Option<String>) -> Option<Asking> {
        a.given = self.free_new_name(a.now, lists_ui::project_of(&a.node));
        a.refused = None;
        // The empty lists have no name.
        self.lists_asking(&a.node, a.now, typed.filter(|_| a.now.list().is_none() || !a.given.is_empty()).unwrap_or_else(|| a.given.clone())).map_err(|e| a.refused = Some(e)).ok()
    }

    /// Looks apart for what there is around of the chosen kind and is not here yet, and takes what has come.
    fn look_around(&self, ctx: &egui::Context, a: &mut Adding, asking: &mut Option<Asking>) {
        // The folders of the other maps are offered for a new one.
        if a.side == Side::New && a.now != New::Map {
            return;
        }
        let what = match a.now {
            New::Suite => Near::Suites,
            New::Project => Near::Projects,
            New::App => Near::Programs,
            New::Region => Near::Pictures,
            New::Map => Near::Maps,
            kind => match list_of(kind) {
                Some(k) => Near::Parts(k),
                None => return,
            },
        };
        let p = lists_ui::project_of(&a.node);
        let search = a.found.entry(a.now).or_insert_with(|| {
            let mut known: Vec<Item> = vec![];
            if a.now == New::Suite {
                // The one that is open is already here.
                let own = self.session.suite.as_ref().map(|s| file_id(&s.path));
                known.extend(self.recent.suites.iter().chain(&self.offered).chain(&self.examples).filter(|f| own != Some(file_id(f))).map(|f| (name_of(f), f.clone())));
            }
            let ctx = ctx.clone();
            self.session.near(p, what, known, move || ctx.request_repaint())
        });
        #[cfg(test)]
        if !SLOW.get() {
            search.wait();
        }
        let news = search.take();
        if let (Some(Asking::Map { project, folder, folders, .. }), true) = (asking, news || search.is_over()) {
            // The one that is chosen stays where it is.
            let chosen = folders.get(*folder).cloned();
            for f in self.session.folders_of_maps(*project, search.all()) {
                if !folders.iter().any(|x| file_id(x) == file_id(&f)) {
                    folders.push(f);
                }
            }
            *folder = chosen.and_then(|c| folders.iter().position(|f| *f == c)).unwrap_or(0);
        }
        if news && a.at > 0 {
            // What comes later may go before.
            a.at = a.pointed.as_ref().and_then(|p| search.all().iter().position(|x| x.1 == *p)).filter(|_| a.search.is_empty()).unwrap_or(a.at);
        }
        if a.unsure && search.is_over() {
            a.unsure = false;
            if search.all().is_empty() {
                (a.side, a.fresh) = (Side::New, true);
            }
        }
    }

    /// `Test1`, or the first one that is free.
    fn free_new_name(&self, kind: New, p: Option<usize>) -> String {
        // The list is made once, and then its files.
        let feature = kind == New::Scenarios && p.is_some_and(|p| self.has_list(p, ExtraKind::Scenarios));
        let base = if feature { "Feature" } else { kind.about().4 };
        let project = p.and_then(|p| self.projects().get(p));
        let of = |list: fn(&Project) -> Vec<&str>| project.map(list).unwrap_or_default();
        // One that was taken out of the list is still on the disk.
        let on_disk = |n: &str| feature && project.is_some_and(|p| p.extras.iter().any(|x| x.kind == ExtraKind::Scenarios && x.path.with_file_name(format!("{n}.feature")).exists()));
        let taken: Vec<&str> = match kind {
            New::Suite | New::App | New::Region | New::File | New::Xml | New::Object | New::Events | New::Images => vec![],
            New::Scenarios => of(|p| p.extras.iter().filter(|x| x.kind == ExtraKind::Scenarios).flat_map(|x| &x.entries).map(|e| e.name.as_str()).collect()),
            New::Map => return base.into(),
            New::Db => of(|p| p.extras.iter().filter(|x| x.kind == ExtraKind::Db).flat_map(|x| &x.entries).map(|e| e.name.as_str()).collect()),
            New::Project => self.projects().iter().map(|p| p.name.as_str()).collect(),
            New::Test => of(|p| p.keywords.iter().map(|k| k.name.as_str()).collect()),
            New::Script => of(|p| p.scripts.iter().map(|k| k.name.as_str()).collect()),
            New::Table => of(|p| p.tables.iter().map(|k| k.name.as_str()).collect()),
        };
        if base.is_empty() { String::new() } else { (1..).map(|n| format!("{base}{n}")).find(|n| !on_disk(n) && !taken.iter().any(|t| t.eq_ignore_ascii_case(n))).unwrap() }
    }

    pub(super) fn adding_window(&mut self, ctx: &egui::Context, mut a: Adding, mut asking: Option<Asking>) {
        self.look_around(ctx, &mut a, &mut asking);
        let suite = a.now == New::Suite;
        let title = match lists_ui::project_of(&a.node).and_then(|p| self.projects().get(p)) {
            _ if suite => t!("Open or create a suite").to_string(),
            Some(p) => tf!("Add to {}", p.name),
            None => t!("Add to the suite").into(),
        };
        let (symbol, shade, _, about, _) = a.now.about();
        let high = (ctx.content_rect().height() - 250.0).clamp(250.0, 430.0);
        let (mut accept, mut cancel, mut disk, mut one, mut kind, mut side) = (false, false, false, None, None, None);
        let (_, leave) = dialog_ui::dialog(ctx, "new", 1000.0, dialog_ui::Head { icon: symbol, shade, title: &title, about }, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(vec2(190.0, high), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(190.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    kind = kinds_column(ui, &a, &|k| self.why_not(&a, k));
                });
                let line = ui.cursor().left() + 9.0;
                ui.painter().vline(line, ui.cursor().top()..=ui.cursor().top() + high, egui::Stroke::new(1.0, look().line));
                ui.add_space(20.0);
                let width = ui.available_width();
                ui.allocate_ui_with_layout(vec2(width, high), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(width);
                    ui.set_min_height(high);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if !a.now.only_new() && !self.only_old(&a.node, a.now) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 18.0;
                            for (s, name) in [(Side::New, if suite { t!("New¦fem") } else { t!("New") }), (Side::Old, t!("Existing"))] {
                                if theme::under_tab(ui, name, a.side == s) && a.side != s {
                                    side = Some(s);
                                }
                            }
                        });
                        let y = ui.cursor().top();
                        ui.painter().hline(ui.max_rect().x_range(), y, egui::Stroke::new(1.0, look().line));
                        ui.add_space(12.0);
                    }
                    let left = high - (ui.cursor().top() - ui.min_rect().top());
                    match (a.side, &mut asking) {
                        (Side::New, Some(asking)) => {
                            ScrollArea::vertical().id_salt("new form").max_height(left).auto_shrink([false, false]).show(ui, |ui| {
                                ui.set_width(ui.available_width() - 4.0);
                                let given = &mut a.given;
                                accept |= self.form(ui, asking, Some(given));
                            });
                        }
                        (Side::New, None) => {
                            ui.label(RichText::new(a.refused.clone().unwrap_or_default()).color(look().warn));
                        }
                        (Side::Old, _) => (accept, one, disk) = self.old_side(ui, &mut a, left),
                    }
                });
            });
            dialog_ui::foot(ui, |_| {}, |ui| {
                let (text, on) = match (a.side, a.marked.len()) {
                    (Side::New, _) => (t!("Create").to_string(), asking.is_some()),
                    (Side::Old, _) if suite => (t!("Open").into(), true),
                    (Side::Old, 0) => (t!("Add").into(), true),
                    (Side::Old, n) => (tf!("Add ({n})"; n = n), true),
                };
                accept |= ui.add_enabled(on, dialog_ui::main(&text)).clicked();
                cancel |= ui.add(dialog_ui::other(t!("Cancel"))).clicked();
            });
        });
        if let Some(s) = side {
            (a.side, a.fresh, a.error) = (s, true, None);
            a.unsure = false;
            if let Some(asking) = &mut asking {
                asking.refresh();
            }
        }
        if let Some(k) = kind {
            let typed = asking.as_ref().map(|q| q.name().to_string()).filter(|n| *n != a.given && !n.is_empty() && !asking.as_ref().is_some_and(Asking::is_copy));
            a.now = k;
            if self.only_old(&a.node, k) {
                a.side = Side::Old;
            } else if k.only_new() {
                a.side = Side::New;
            }
            (a.search, a.at, a.fresh, a.error) = (String::new(), 0, true, None);
            asking = self.begin(&mut a, typed);
        }
        if (accept || one.is_some()) && a.side == Side::New {
            let done = asking.as_ref().map(|q| self.create_asked(q));
            match done {
                Some(Ok(said)) => return self.message = Some((true, said)),
                Some(Err(e)) => asking.iter_mut().for_each(|q| q.fail(e.clone())),
                None => {}
            }
        } else if accept || one.is_some() || disk {
            let files = match one {
                Some(f) => vec![f],
                None if disk => self.from_disk(&a),
                None if a.marked.is_empty() => a.pointed.iter().cloned().collect(),
                None => a.marked.clone(),
            };
            if suite && !files.is_empty() {
                return self.open_file(files[0].clone());
            }
            if !files.is_empty() {
                let as_file = matches!(a.now, New::File | New::Xml | New::Object) && (disk || a.marked.is_empty());
                let added = match lists_ui::project_of(&a.node).filter(|_| as_file) {
                    Some(p) => self.add_file(p, &files[0], a.now).map_err(|e| (0, e)),
                    None => self.add_existing(&a.node, &files, a.plan),
                };
                match added {
                    Ok(()) => return,
                    Err((n, e)) => {
                        // What has entered is not there any more.
                        a.marked.retain(|f| !files[..n].contains(f));
                        a.found.clear();
                        a.error = Some(e);
                    }
                }
            }
        }
        if !cancel && !leave {
            (self.creating, self.asking) = (Some(a), asking);
        }
    }

    /// Why something cannot be added from where the window has been opened, and where it can.
    pub(super) fn why_not(&self, a: &Adding, kind: New) -> String {
        let own = lists_ui::project_of(&a.node).and_then(|p| self.projects().get(p));
        let what = singular(kind);
        match (kind, own) {
            (New::Suite, _) => t!("A suite does not go inside another one: it is opened or created in the File menu").into(),
            // From the window of the suites.
            (New::Project, _) if a.now == New::Suite && self.session.suite.is_none() => t!("A suite has to be opened or created first: the project goes inside it").into(),
            (New::Project, _) if a.now == New::Suite => t!("A project is added to the open suite, with its \"+\" in the tree").into(),
            (New::Project, _) => t!("A project does not go inside another one: it is added with the \"+\" of the suite").into(),
            (New::Map, Some(p)) if !p.maps.is_empty() => tf!("There can only be one name mapping in each project, and {} already has its own", p.name),
            (New::Events | New::Images, Some(p)) if kind.list().is_some_and(|l| p.extras.iter().any(|x| x.kind == l.1)) => tf!("There can only be one {} in each project, and {} already has its own", kind.about().2, p.name),
            (New::Scenarios, Some(p)) if p.language.is_none() => t!("TestComplete does not have scenarios in the projects of DelphiScript").into(),
            (_, Some(p)) => tf!("Only {} can be added here. To add {what}, use the \"+\" of {}", singular(a.now), p.name; what = what),
            _ if self.session.suite.is_none() => tf!("A suite with a project has to be opened or created first: {what} goes inside it"; what = what),
            _ if self.projects().is_empty() => tf!("A project has to be added first: {what} goes inside it"; what = what),
            _ => tf!("To add {what}, use the \"+\" of the project where it goes"; what = what),
        }
    }

    /// What there already is, to mark one or several. Whether it is accepted, one that is wanted alone, and whether it is in another place.
    fn old_side(&self, ui: &mut Ui, a: &mut Adding, high: f32) -> (bool, Option<PathBuf>, bool) {
        let (mut accept, mut one, mut disk) = (false, None, false);
        let top = ui.cursor().top();
        // Before the box, that would move its cursor.
        let by = ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as isize - i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as isize);
        let r = ui.horizontal(|ui| {
            let r = ui.add(TextEdit::singleline(&mut a.search).hint_text(t!("Search by name or folder, or paste a path")).margin(Margin::symmetric(8, 7)).desired_width(ui.available_width() - 156.0));
            disk = ui.add(theme::button(icon::OPEN, t!("Choose from disk…"))).clicked();
            r
        }).inner;
        if std::mem::take(&mut a.fresh) {
            r.request_focus();
        }
        if r.changed() {
            (a.at, a.error) = (0, None);
        }
        let home = self.session.home().unwrap_or_default();
        let way = |f: &Path| f.strip_prefix(&home).unwrap_or(f).display().to_string();
        let words: Vec<String> = folded(&a.search).split_whitespace().map(Into::into).collect();
        // A whole path is that file, wherever it is.
        let typed = PathBuf::from(a.search.trim().trim_matches('"'));
        let whole = typed.is_absolute() && typed.is_file() && (a.now == New::File || extensions(a.now).iter().any(|e| suite::has_extension(&typed, e)));
        let suite = a.now == New::Suite;
        let (all, over) = a.found.get(&a.now).map_or((vec![], true), |s| (s.all().to_vec(), s.is_over()));
        let found: Vec<(String, PathBuf)> = if whole { vec![(name_of(&typed), typed)] } else {
            all.iter().filter(|(name, f)| {
                let t = folded(&format!("{name} {}", way(f)));
                words.iter().all(|w| t.contains(w))
            }).cloned().collect()
        };
        a.at = a.at.saturating_add_signed(by).min(found.len().saturating_sub(1));
        ui.add_space(4.0);
        let what = match a.now {
            New::Suite => t!("recent, nearby and examples").into(),
            New::Project => tf!("in {} that the suite does not have", home.display()),
            _ => tf!("that other projects of {} have and this one does not", home.display()),
        };
        ui.add(egui::Label::new(RichText::new(if !over && all.is_empty() { t!("Looking for what there is around…").into() } else if !over { tf!("{} so far. Looking for more…", found.len()) } else if found.is_empty() && all.is_empty() { t!("There is none nearby. Choose it from disk").into() } else { tf!("{} of {}, {what}", found.len(), all.len().max(found.len()); what = what) }).small().color(look().dim)).truncate());
        let test = a.now == New::Test;
        // Room for what goes below.
        let below = if test { 34.0 } else { 0.0 } + if a.error.is_some() { 24.0 } else { 0.0 };
        let left = (high - (ui.cursor().top() - top) - below).max(ROW * 3.0);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().id_salt("already there").max_height(left).auto_shrink([false, false]).show_rows(ui, ROW, found.len(), |ui, range| {
                if by != 0 {
                    theme::show_row(ui, a.at, range.start);
                }
                let (symbol, shade, ..) = a.now.about();
                // The names have the room of the longest one, and the paths begin all in the same place.
                let mut longest: Vec<&str> = all.iter().chain(&found).map(|x| x.0.as_str()).collect();
                longest.sort_unstable_by_key(|n| std::cmp::Reverse(n.chars().count()));
                let painter = ui.painter().clone();
                let size = |t: &str, font: f32| painter.layout_no_wrap(t.to_string(), FontId::proportional(font), look().dim).size().x;
                let names = longest.iter().take(20).map(|n| size(n, 14.0)).fold(120.0, f32::max);
                let whole = ui.available_width();
                let start = (names + if suite { 27.0 } else { 55.0 } + 16.0).min(whole * 0.65);
                for (n, (name, file)) in found.iter().enumerate().skip(range.start).take(range.len()) {
                    let mut line = Line::default();
                    line.plain(name, look().text);
                    let mut path = Line::default();
                    // Its folder: the file is called as it is.
                    let shown = file.parent().filter(|f| **f != home && file.file_stem().is_some_and(|s| s.eq_ignore_ascii_case(name.as_str()))).map_or_else(|| way(file), way);
                    // Those that come with the program say so.
                    let kind = if suite && self.examples.iter().any(|e| file_id(e) == file_id(file)) { format!("{} · ", t!("Example")) } else { String::new() };
                    path.small(&kind, look().accent);
                    path.small(&plan_ui::end_of_path(&shown, |t| size(t, 12.0) <= whole - start - 14.0 - size(&kind, 12.0)), look().dim);
                    let on = a.marked.contains(file);
                    let done = theme::row(ui, Row { check: (!suite).then_some(on), selected: n == a.at, cells: vec![(start, path)], ..Row::flat(symbol, shade, line) });
                    if done.response.double_clicked() {
                        one = Some(file.clone());
                    } else if done.response.clicked() {
                        a.at = n;
                        if !suite {
                            if on { a.marked.retain(|f| f != file) } else { a.marked.push(file.clone()) }
                        }
                    }
                    done.response.on_hover_text(file.display().to_string());
                }
            });
        });
        if let Some(e) = &a.error {
            ui.add(egui::Label::new(RichText::new(e).color(look().bad)).truncate()).on_hover_text(e);
        }
        if test {
            ui.add_space(6.0);
            theme::check(ui, &mut a.plan, t!("Add them to the execution plan too")).on_hover_text(t!("If not checked, only other tests can use them"));
        }
        accept |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        a.pointed = found.get(a.at).map(|f| f.1.clone());
        (accept, one, disk)
    }

    /// Any other file, of the chosen kind.
    fn from_disk(&self, a: &Adding) -> Vec<PathBuf> {
        let p = lists_ui::project_of(&a.node);
        let near = |f: Option<&Path>| f.and_then(Path::parent).map(Path::to_path_buf);
        let folder = match (a.now, p) {
            (New::Suite, _) => return files::choose_suite(near(self.session.suite.as_ref().map(|s| s.path.as_path()).or(self.recent.suites.first().map(PathBuf::as_path))).as_deref()).into_iter().collect(),
            (New::App, _) => return files::choose_program(near(a.found.get(&New::App).and_then(|l| l.all().first()).map(|x| x.1.as_path())).as_deref()).into_iter().collect(),
            (New::File, _) => return files::choose_any(t!("Add a file"), self.session.home().as_deref()).into_iter().collect(),
            (New::Xml, _) => return files::choose_existing(t!("Add an XML document"), &[("XML", "xml")], self.session.home().as_deref()).into_iter().take(1).collect(),
            (New::Object, _) => return files::choose_existing(t!("Add an object"), &[(t!("Stored objects"), "tcObject")], self.session.home().as_deref()).into_iter().take(1).collect(),
            (New::Region, _) => return files::choose_picture(t!("Add a picture"), self.session.home().as_deref()).into_iter().collect(),
            (New::Script, Some(p)) => self.session.folders_of(p, ListKind::Scripts).into_iter().next(),
            (New::Table, Some(p)) => self.session.folders_of(p, ListKind::Tables).into_iter().next(),
            (_, Some(p)) => self.session.test_folders(p).into_iter().next(),
            _ => self.session.home(),
        };
        let name = match a.now {
            New::Project => t!("Projects"),
            New::Test => "Keyword tests",
            New::Script => t!("Scripts"),
            New::Table => t!("Tables"),
            _ => t!("Name mappings"),
        };
        files::choose_existing(t!("Add"), &[(name, extensions(a.now)[0])], folder.filter(|f| f.is_dir()).as_deref())
    }

    /// The other buttons of a row of the tree: a project is run, and the logs are deleted, all from their list and not one by one.
    pub(super) fn row_buttons(&self, ui: &mut Ui, node: &Node, row: egui::Rect) -> Option<Change> {
        match node {
            Node::Project(p) if !self.busy() => {
                let name = tf!("Run {}", self.projects().get(*p).map_or("", |p| &p.name));
                theme::place_tool(ui, row, 1, icon::PLAY, look().good, &name).then_some(Change::Run)
            }
            Node::Logs if !self.past.is_empty() => theme::place_tool(ui, row, 1, icon::DELETE, look().dim, t!("Delete logs…")).then_some(Change::Erase),
            _ => None,
        }
    }

    /// How many buttons the two of them put at the end of a row: its name leaves their room.
    pub(super) fn buttons_of(&self, node: &Node) -> u8 {
        let locked = self.session.suite.as_ref().is_none_or(|s| self.session.locked(&s.path));
        match node {
            // The one to run is the second one, whether the other one is there or not.
            Node::Project(_) if !self.busy() => 2,
            Node::Logs if !self.past.is_empty() => 2,
            Node::Suite | Node::Project(_) if !locked => 1,
            _ => 0,
        }
    }

    /// The `+` at the end of a row of the tree. Whether it has been pressed.
    pub(super) fn new_button(&self, ui: &mut Ui, node: &Node, row: egui::Rect) -> bool {
        // Only where everything that there can be is offered.
        let name = match node {
            Node::Suite => t!("Add to the suite").to_string(),
            Node::Project(p) => tf!("Add to {}", self.projects().get(*p).map_or("", |p| &p.name)),
            _ => return false,
        };
        let locked = self.session.suite.as_ref().is_none_or(|s| self.session.locked(&s.path));
        !locked && theme::end_tool(ui, row, icon::ADD, &name)
    }

    /// `Añadir`, in the menu of a place of the tree: what it is, when there is only one thing.
    pub(super) fn add_menu(&self, ui: &mut Ui, node: &Node, all: bool) -> Option<Change> {
        let mut out = None;
        let mut entry = |ui: &mut Ui, symbol: &str, name: &str, c: Change| {
            if ui.add(Button::new((theme::symbol(symbol, 13.0, look().text), name))).clicked() {
                out = Some(c);
                ui.close();
            }
        };
        let name = match (&self.kinds_in(node, all)[..], node) {
            ([], _) => None,
            ([_], Node::Item(..)) => Some(t!("Add a test below…").to_string()),
            ([one], _) => Some(tf!("Add {}…", singular(*one))),
            _ => Some(t!("Add…").into()),
        };
        if let Some(name) = name {
            entry(ui, icon::ADD, &name, if all { Change::NewAny } else { Change::New });
        }
        if all && lists_ui::project_of(node).is_some() || matches!(node, Node::Project(_) | Node::Tests(_) | Node::Item(..)) {
            entry(ui, icon::FOLDER, t!("New group…"), Change::NewGroup);
            entry(ui, icon::TAG, t!("Tests with some tags…"), Change::Tagged);
        }
        out
    }

    /// What there can be in a place of the tree or, with `all`, in its project.
    fn kinds_in(&self, node: &Node, all: bool) -> Vec<New> {
        match lists_ui::project_of(node) {
            Some(p) if all => self.new_in_project(p),
            _ => self.new_in(node),
        }
    }

    /// Files that already exist, each one by what it is. How many have entered, and why not the next one, when one cannot.
    pub(super) fn add_existing(&mut self, node: &Node, files: &[PathBuf], plan: bool) -> Result<(), (usize, String)> {
        self.message = None;
        let p = lists_ui::project_of(node);
        let mut at = self.below_node(node);
        for (n, file) in files.iter().enumerate() {
            let is = |extension: &str| suite::has_extension(file, extension);
            let done = match p {
                None if is("mds") => self.rearrange(|s| s.session.add_project(file)).map(|_| {
                    if let Some(p) = self.projects().iter().position(|p| file_id(&p.path) == file_id(file)) {
                        self.choose(Chosen::Project(p));
                    }
                }),
                Some(p) if is("tcKDTest") => self.list_test(p, file, plan.then(|| at.clone())).map(|_| at.1 += 1),
                Some(p) if openguitest_studio::languages::is_script(file) => self.add_part(p, ListKind::Scripts, file),
                Some(p) if is("tcTbl") => self.add_part(p, ListKind::Tables, file),
                Some(p) if is("tcNM") => self.rearrange(|s| s.session.add_map(p, file)).map(|_| {
                    self.catalog = None;
                    self.choose(Chosen::Map(p));
                }),
                Some(p) if extensions(New::App).iter().any(|e| is(e)) => self.rearrange(|s| s.session.add_program_to(p, file)).map(|list| self.show_added_program(p, &list)),
                Some(p) if is("png") => self.rearrange(|s| s.session.add_region(p, file)).map(|(list, _)| {
                    if let Some(e) = self.projects()[p].extras.iter().position(|x| file_id(&x.path) == file_id(&list)) {
                        self.choose(Chosen::Extra(p, e));
                        self.regions.choose(self.projects()[p].extras[e].entries.len().saturating_sub(1));
                    }
                }),
                _ => Err(t!("it cannot be added here").into()),
            };
            if let Err(e) = done {
                let before = if n > 0 { tf!("{n} of {} added. ", files.len(); n = n) } else { String::new() };
                return Err((n, format!("{before}{}: {e}", name_of(file))));
            }
        }
        if self.message.is_none() {
            self.message = Some((true, if files.len() == 1 { tf!("{} added. It has to be saved", name_of(&files[0])) } else { tf!("{} items added. They have to be saved", files.len()) }));
        }
        Ok(())
    }

    /// Any file, or an XML document, to compare others with it.
    pub(super) fn add_file(&mut self, p: usize, file: &Path, kind: New) -> Result<(), String> {
        self.message = None;
        let (list, name) = self.rearrange(|s| match kind {
            New::Xml => s.session.add_xml(p, file),
            New::Object => s.session.add_object_file(p, file),
            _ => s.session.add_file(p, file),
        })?;
        if let Some(e) = self.projects()[p].extras.iter().position(|x| file_id(&x.path) == file_id(&list)) {
            self.choose(Chosen::Extra(p, e));
        }
        self.message = Some((true, tf!("{name} added. The list has to be saved"; name = name)));
        Ok(())
    }

    fn add_part(&mut self, p: usize, kind: ListKind, file: &Path) -> Result<(), String> {
        self.rearrange(|s| s.session.add_part(p, kind, file))?;
        self.catalog = None;
        if let Some(i) = self.projects()[p].files(kind).iter().position(|l| file_id(&l.path) == file_id(file)) {
            self.choose(Chosen::Part(p, kind, i));
        }
        Ok(())
    }
}

/// All the kinds, at the left, with how many are marked of each one. Those that cannot be added here are dimmed. The one that has been chosen, when it
/// is another.
fn kinds_column(ui: &mut Ui, a: &Adding, why_not: &dyn Fn(New) -> String) -> Option<New> {
    /// Of the line between two groups.
    const GAP: f32 = 9.0;
    let mut out = None;
    let all = [New::Suite, New::Project, New::Test, New::Script, New::Table, New::App, New::Region, New::File, New::Xml, New::Db, New::Object, New::Map, New::Events, New::Scenarios, New::Images];
    // All of them are seen, also in a low window.
    let high = ((ui.available_height() - 2.0 * GAP) / all.len() as f32 - ui.spacing().item_spacing.y).floor().clamp(18.0, 33.0);
    for kind in all {
        // What goes around, what is made every day and the rest.
        if matches!(kind, New::Test | New::Region) {
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), GAP - ui.spacing().item_spacing.y), egui::Sense::hover());
            ui.painter().hline(line.x_range().shrink(6.0), line.center().y, egui::Stroke::new(1.0, look().line));
        }
        let (symbol, shade, name, about, _) = kind.about();
        let (on, now) = (a.kinds.contains(&kind), kind == a.now);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), high), if on { egui::Sense::click() } else { egui::Sense::hover() });
        if now || on && r.hovered() {
            ui.painter().rect_filled(rect, 5.0, if now { look().selected } else { look().hover });
        }
        theme::paint_symbol(ui.painter(), rect.left_center() + vec2(18.0, 0.0), symbol, 15.0, if on { shade } else { look().off });
        ui.painter().text(rect.left_center() + vec2(36.0, 0.0), egui::Align2::LEFT_CENTER, name, FontId::proportional(14.0), if now { look().strong } else if on { look().text } else { look().off });
        let marked = a.marked.iter().filter(|f| on && extensions(kind).iter().any(|e| suite::has_extension(f, e))).count();
        if marked > 0 {
            ui.painter().text(rect.right_center() - vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, marked, FontId::new(12.0, theme::bold()), look().accent);
        }
        let why = if on { about.to_string() } else { why_not(kind) };
        if r.on_hover_text(why).clicked() && !now {
            out = Some(kind);
        }
    }
    out
}

/// Extensions of the files of each kind.
fn extensions(kind: New) -> &'static [&'static str] {
    match kind {
        New::Suite => &["pjs", "mds"],
        New::Project => &["mds"],
        New::Test => &["tcKDTest"],
        New::Script => &["sd", "js", "sj", "svb", "py", "scs", "scpp"],
        New::Table => &["tcTbl"],
        New::App => &["exe", "bat", "cmd"],
        New::Region => &["png"],
        // Any of them.
        New::File => &[],
        New::Xml => &["xml"],
        New::Object => &["tcObject"],
        New::Map => &["tcNM"],
        New::Db | New::Events | New::Scenarios | New::Images => &[],
    }
}

fn list_of(kind: New) -> Option<ListKind> {
    match kind {
        New::Test => Some(ListKind::Keywords),
        New::Script => Some(ListKind::Scripts),
        New::Table => Some(ListKind::Tables),
        _ => None,
    }
}

fn singular(kind: New) -> &'static str {
    match kind {
        New::Suite => t!("a suite"),
        New::Project => t!("a project"),
        New::Test => t!("a test"),
        New::Script => t!("a script"),
        New::Table => t!("a table"),
        New::App => t!("a program"),
        New::Region => t!("a picture"),
        New::File => t!("a file"),
        New::Xml => t!("an XML document"),
        New::Map => t!("a name mapping"),
        New::Db => t!("the rows of a database"),
        New::Object => t!("an object"),
        New::Events => t!("the events"),
        New::Scenarios => t!("the scenarios"),
        New::Images => t!("the image repository"),
    }
}
