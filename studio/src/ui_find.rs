//! `Ctrl+P`: going to anything of the suite by its name.

use super::*;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// Something slow to know of the suite, looked at apart so that the window does not wait. It is known for some changes: after
/// others, it is looked at again when one stops.
#[derive(Default)]
pub(super) struct Behind<T> {
    pub value: T,
    pub version: Option<u64>,
    /// A later change, and since when.
    changed: Option<(u64, Instant)>,
    work: Option<(u64, Receiver<T>, std::thread::JoinHandle<()>)>,
}

impl<T: Send + 'static> Behind<T> {
    const PAUSE: Duration = Duration::from_millis(700);

    /// Every frame while it is needed. Says whether it has just been known.
    pub fn follow(&mut self, session: &Session, ctx: &egui::Context, look: fn(&Session) -> T) -> bool {
        // In the tests at once: what is seen, and where, cannot depend on when it comes.
        #[cfg(test)]
        if self.version != Some(session.version) {
            (self.value, self.version) = (look(session), Some(session.version));
            return true;
        }
        let mut news = false;
        if let Some((version, answer, _)) = &self.work {
            match answer.try_recv() {
                Ok(v) => {
                    (self.value, self.version, news) = (v, Some(*version), true);
                    self.work = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return false,
                // It could not end: this version is not looked at again.
                Err(_) => {
                    self.version = Some(*version);
                    self.work = None;
                }
            }
        }
        let now = session.version;
        if self.version == Some(now) {
            self.changed = None;
            return news;
        }
        if self.version.is_some() {
            let since = match self.changed {
                Some((v, since)) if v == now => since,
                _ => self.changed.insert((now, Instant::now())).1,
            };
            if since.elapsed() < Self::PAUSE {
                ctx.request_repaint_after(Self::PAUSE);
                return news;
            }
        }
        let (send, receive) = channel();
        let (copy, ctx) = (session.copy(), ctx.clone());
        let thread = std::thread::spawn(move || {
            let _ = send.send(look(&copy));
            ctx.request_repaint();
        });
        self.work = Some((now, receive, thread));
        news
    }

    /// Waits for what is being looked at, that is taken in the next frame.
    #[cfg(test)]
    pub fn wait_and_keep(&mut self) {
        while self.work.as_ref().is_some_and(|w| !w.2.is_finished()) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Until nothing is reading the files.
    #[cfg(test)]
    pub fn wait(&mut self) {
        if let Some((.., thread)) = self.work.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    Project,
    Test,
    Script,
    Table,
    Routine,
    Object,
    Scenario,
    /// What is in one of the other lists of a project: a file, a picture, a program…
    Stored,
}

impl What {
    fn look(self) -> (&'static str, Color32, &'static str) {
        match self {
            What::Project => (icon::PROJECT, look().warn, t!("project")),
            What::Test => (icon::TEST, look().accent, "test"),
            What::Script => (icon::CODE, look().violet, "script"),
            What::Table => (icon::TABLE, look().good, t!("table")),
            What::Routine => (icon::CODE, look().violet, t!("routine")),
            What::Object => (icon::CONTROL, look().accent, t!("object")),
            What::Scenario => (icon::LIST, look().good, t!("scenario")),
            What::Stored => (icon::PAGE, look().accent, ""),
        }
    }
}

pub(super) struct Named {
    what: What,
    name: String,
    /// The name as it is looked for.
    plain: String,
    /// Of its project.
    project: PathBuf,
    of: String,
    file: PathBuf,
}

impl Named {
    fn new(what: What, name: &str, project: &Project, file: &Path) -> Named {
        Named { what, name: name.into(), plain: folded(name), project: project.path.clone(), of: project.name.clone(), file: file.into() }
    }

    /// How well it fits, the best first; nothing when it does not. The end of a name is what it is: before, its unit or what
    /// contains it.
    fn fits(&self, words: &[String], whole: &str) -> Option<usize> {
        if !words.iter().all(|w| self.plain.contains(w.as_str())) {
            return None;
        }
        let end = self.plain.rsplit('.').next().unwrap_or(&self.plain);
        Some(if end == whole || self.plain == whole { 0 } else if end.starts_with(whole) || self.plain.starts_with(whole) { 1 } else if words.iter().all(|w| end.contains(w.as_str())) { 2 } else { 3 })
    }
}

/// Projects, tests, scripts and tables. The same file is in several projects: once, better where it runs.
fn files_of(session: &Session) -> Vec<Named> {
    let projects = || session.suite.iter().flat_map(|s| &s.projects);
    let mut out: Vec<Named> = projects().map(|p| Named::new(What::Project, &p.name, p, &p.path)).collect();
    for (what, kind) in [(What::Test, ListKind::Keywords), (What::Script, ListKind::Scripts), (What::Table, ListKind::Tables)] {
        let mut seen: HashMap<PathBuf, (usize, bool)> = HashMap::new();
        for p in projects() {
            for f in p.files(kind) {
                let runs = kind == ListKind::Keywords && !p.entries_of(f).is_empty();
                let new = Named::new(what, &f.name, p, &f.path);
                match seen.get(&file_id(&f.path)) {
                    None => {
                        seen.insert(file_id(&f.path), (out.len(), runs));
                        out.push(new);
                    }
                    Some(&(i, false)) if runs => {
                        out[i] = new;
                        seen.insert(file_id(&f.path), (i, true));
                    }
                    _ => {}
                }
            }
        }
    }
    out.extend(stored_of(session));
    out
}

/// What is in the other lists of the projects: `Feature`, `Regions.Logo`. Their kind goes before, as in the scripts.
fn stored_of(session: &Session) -> Vec<Named> {
    session.suite.iter().flat_map(|s| &s.projects).flat_map(|p| p.extras.iter().flat_map(move |x| {
        let feature = x.kind == suite::ExtraKind::Scenarios;
        x.entries.iter().filter(move |_| x.kind != suite::ExtraKind::Events).map(move |e| {
            let name = if feature { e.name.clone() } else { format!("{}.{}", plan_ui::extra_name(x.kind).0, e.name) };
            Named::new(if feature { What::Scenario } else { What::Stored }, &name, p, &x.path)
        })
    })).collect()
}

/// Routines and objects: everything has to be read.
fn insides_of(session: &Session) -> Vec<Named> {
    let (mut routines, mut objects) = (Vec::new(), Vec::new());
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let used = session.programs_used();
    for (i, p) in session.suite.iter().flat_map(|s| &s.projects).enumerate() {
        let new = |file: &Path, seen: &HashSet<PathBuf>| !seen.contains(&file_id(file));
        let scripts: HashMap<String, PathBuf> = p.scripts.iter().filter(|s| new(&s.path, &seen)).map(|s| (s.name.to_lowercase(), s.path.clone())).collect();
        let map = p.maps.last().filter(|m| new(m, &seen));
        if scripts.is_empty() && map.is_none() {
            continue;
        }
        let catalog = session.catalog(p);
        routines.extend(catalog.routines.iter().filter_map(|r| Some(Named::new(What::Routine, &format!("{}.{}", r.unit, r.name), p, scripts.get(&r.unit.to_lowercase())?))));
        if let Some(m) = map {
            let aside = session.aside(i, &catalog.map, &used);
            objects.extend(catalog.map.objects.iter().filter(|o| o.alias.split('.').nth(1).is_none_or(|n| !aside.contains(&n.to_lowercase()))).map(|o| Named::new(What::Object, &o.alias, p, m)));
            seen.insert(file_id(m));
        }
        seen.extend(scripts.values().map(|s| file_id(s)));
    }
    routines.extend(objects);
    // Each scenario, after its file.
    for p in session.suite.iter().flat_map(|s| &s.projects) {
        for x in p.extras.iter().filter(|x| x.kind == suite::ExtraKind::Scenarios) {
            for e in &x.entries {
                let feature = e.file.as_ref().and_then(|f| session.feature(f).ok()).unwrap_or_default();
                routines.extend(feature.scenarios.iter().filter(|s| !s.name.is_empty()).map(|s| Named::new(What::Scenario, &format!("{}.{}", e.name, s.name), p, &x.path)));
            }
        }
    }
    routines
}

pub(super) struct Finder {
    pub search: String,
    at: usize,
    fresh: bool,
    files: Vec<Named>,
    version: u64,
}

impl Studio {
    pub(super) fn open_finder(&mut self) {
        if self.session.suite.is_some() && self.set_aside() {
            self.finder = Some(Finder { search: String::new(), at: 0, fresh: true, files: files_of(&self.session), version: self.session.version });
        }
    }

    pub(super) fn finding(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.finder.take() else { return };
        self.insides.follow(&self.session, ctx, insides_of);
        if f.version != self.session.version {
            (f.files, f.version) = (files_of(&self.session), self.session.version);
        }
        let whole = folded(f.search.trim());
        let words: Vec<String> = whole.split_whitespace().map(Into::into).collect();
        // Without anything written, what is in the tree.
        let inside = if words.is_empty() { &[][..] } else { &self.insides.value[..] };
        let mut found: Vec<(usize, &Named)> = f.files.iter().chain(inside).filter_map(|n| Some((n.fits(&words, &whole)?, n))).collect();
        if !words.is_empty() {
            found.sort_by_key(|x| (x.0, x.1.what as usize, x.1.name.len()));
        }
        let several = self.session.suite.as_ref().is_some_and(|s| s.projects.len() > 1);
        let mut chosen = None;
        let head = dialog_ui::Head { icon: icon::SEARCH, shade: look().accent, title: t!("Go to…"), about: t!("Everything that the suite has: tests, scripts, routines, objects, scenarios, files… ↑ ↓ to move, Enter to go") };
        let (_, leave) = dialog_ui::dialog(ctx, "finder", 780.0, head, |ui| {
            // Before the box, that would move its cursor.
            let by = ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as isize - i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as isize);
            let r = ui.add(TextEdit::singleline(&mut f.search).hint_text(t!("Part of the name: several words, in any order")).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
            if std::mem::take(&mut f.fresh) {
                r.request_focus();
            }
            f.at = if r.changed() { 0 } else { f.at.saturating_add_signed(by).min(found.len().saturating_sub(1)) };
            let reading = self.insides.version.is_none();
            ui.label(RichText::new(format!("{}{}", plan_ui::count(found.len(), t!("result"), t!("results")), if reading { t!(" · reading routines and objects…") } else { "" })).small().color(look().dim));
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().max_height(480.0).auto_shrink([false, false]).show_rows(ui, ROW, found.len(), |ui, range| {
                if by != 0 {
                    theme::show_row(ui, f.at, range.start);
                }
                for (n, (_, x)) in found.iter().enumerate().skip(range.start).take(range.len()) {
                    let (symbol, shade, kind) = x.what.look();
                    let mut line = Line::default();
                    // What it is, and before it, where it is.
                    let (before, end) = x.name.rfind('.').filter(|_| matches!(x.what, What::Routine | What::Object | What::Stored)).or_else(|| x.name.find('.').filter(|_| x.what == What::Scenario)).map_or(("", &x.name[..]), |i| x.name.split_at(i + 1));
                    line.plain(before, look().dim).plain(end, look().strong);
                    let right = if several && x.what != What::Project { if kind.is_empty() { x.of.clone() } else { format!("{kind} · {}", x.of) } } else { kind.into() };
                    if theme::row(ui, Row { selected: n == f.at, right, ..Row::flat(symbol, shade, line) }).response.clicked() {
                        chosen = Some(n);
                    }
                }
            });
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                chosen = Some(f.at);
            }
        });
        match chosen.and_then(|n| found.get(n)) {
            Some((_, x)) => {
                let (what, name, project, file) = (x.what, x.name.clone(), x.project.clone(), x.file.clone());
                self.go_to_named(what, &name, &project, &file);
            }
            None if leave => {}
            None => self.finder = Some(f),
        }
    }

    fn go_to_named(&mut self, what: What, name: &str, project: &Path, file: &Path) {
        self.message = None;
        let Some(p) = self.session.suite.as_ref().and_then(|s| s.projects.iter().position(|x| x.path == project)) else { return };
        let at = |kind: ListKind| self.session.suite.as_ref().and_then(|s| s.projects[p].files(kind).iter().position(|f| f.path == file));
        match what {
            What::Project => self.show_project(file),
            What::Test => {
                if let Some(i) = at(ListKind::Keywords) {
                    self.choose(Chosen::Keyword(p, i));
                }
            }
            What::Script | What::Table => {
                let kind = if what == What::Script { ListKind::Scripts } else { ListKind::Tables };
                if let Some(i) = at(kind) {
                    self.choose(Chosen::Part(p, kind, i));
                }
            }
            What::Routine => {
                let (unit, routine) = name.split_once('.').unwrap_or((name, ""));
                self.open_routine(p, unit, routine);
            }
            What::Scenario => {
                let feature = self.projects()[p].extras.iter().flat_map(|x| &x.entries).map(|e| e.name.clone()).filter(|e| name == e || name.strip_prefix(e.as_str()).is_some_and(|r| r.starts_with('.'))).max_by_key(String::len);
                if let Some(f) = feature {
                    self.see_scenario(p, &f, name.get(f.len() + 1..));
                }
            }
            What::Stored => {
                let found = self.projects()[p].extras.iter().enumerate().find(|(_, x)| x.path == file).and_then(|(e, x)| {
                    let own = name.strip_prefix(plan_ui::extra_name(x.kind).0)?.strip_prefix('.')?;
                    Some((e, x.kind, x.entries.iter().position(|e| e.name == own)?))
                });
                if let Some((e, kind, i)) = found {
                    self.choose(Chosen::Extra(p, e));
                    if kind == suite::ExtraKind::Apps { self.app_row = i } else { self.see_stored(p, e, i) }
                }
            }
            What::Object => {
                self.choose(Chosen::Map(p));
                if self.chosen == Some(Chosen::Map(p)) {
                    self.inspect_alias(name);
                }
            }
        }
    }
}
