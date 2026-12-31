//! Looking for something in the whole suite.

use super::*;
use openguitest_studio::script;
use openguitest_studio::search::{Group, Hit, Of, Query, Results, Spot};
use openguitest_studio::session::replace::Fate;

#[derive(Default)]
pub(super) struct Searching {
    pub shown: bool,
    query: Query,
    results: Results,
    /// What the results are of.
    done: Option<Query>,
    folded: HashSet<usize>,
    /// Group and result shown last.
    at: Option<(usize, usize)>,
    follow: bool,
    /// Also to put something else in the place of what is found.
    pub replacing: bool,
    with: String,
    /// Results that are left as they are.
    left: HashSet<(usize, usize)>,
    /// What would happen with each result, and with what text it was looked at.
    fates: Option<(String, Vec<Vec<Fate>>)>,
    /// Projects that have each file, and those that are not in the suite.
    sharers: Vec<(usize, usize)>,
    /// The changes that there were when it was looked for.
    version: u64,
}

/// A line of the results: a file, or something in it.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    File(usize),
    Hit(usize, usize),
}

pub(super) fn look_of(of: Of) -> (&'static str, Color32, &'static str) {
    match of {
        Of::List(ListKind::Keywords, _) => (icon::TEST, look().accent, "test"),
        Of::List(ListKind::Scripts, _) => (icon::CODE, look().violet, "script"),
        Of::List(ListKind::Tables, _) => (icon::TABLE, look().good, t!("table")),
        Of::Plan => (icon::PROJECT, look().warn, t!("execution plan")),
        Of::Programs(_) => (icon::APPS, look().accent, t!("programs")),
        Of::Regions(_) => (icon::PICTURE, look().accent, t!("pictures")),
        Of::Files(_) => (icon::PAGE, look().accent, t!("files")),
        Of::Events(_) => (icon::ACT, look().accent, t!("events")),
        Of::Scenarios(..) => (icon::LIST, look().accent, t!("scenarios")),
    }
}

fn place_of(h: &Hit) -> String {
    match &h.spot {
        Spot::Name => t!("name").into(),
        Spot::Step(_, n) => tf!("step {n}"; n = n),
        Spot::Declared(variable, _) => if *variable { "variable" } else { t!("parameter") }.into(),
        Spot::Control => "control".into(),
        Spot::Line(n) => tf!("line {n}¦place"; n = n),
        Spot::Cell(r, c) => tf!("row {r}, column {c}"; r = r, c = c),
        Spot::Item(_) => t!("entry").into(),
        Spot::Program(_) => t!("program").into(),
    }
}

#[cfg(test)]
impl Searching {
    /// Name of the file, place and what would happen, of each result.
    pub fn results_for_tests(&self) -> Vec<(String, Spot, Fate)> {
        let fates = &self.fates.as_ref().unwrap().1;
        self.results.groups.iter().zip(fates).flat_map(|(g, f)| g.hits.iter().zip(f).map(|(h, f)| (g.name.clone(), h.spot.clone(), f.clone()))).collect()
    }
}

/// What there is and what there would be.
fn paint_fate(line: &mut Line, hit: &Hit, fate: &Fate) {
    let marked = |line: &mut Line, (text, r): &(String, std::ops::Range<usize>), shade: Color32| {
        // The text around is only to know where it is: not all of it, so that both of them fit.
        let near = |s: &str, n: usize, end: bool| if s.chars().count() <= n { s.to_string() } else if end { format!("…{}", s.chars().skip(s.chars().count() - n).collect::<String>()) } else { format!("{}…", s.chars().take(n).collect::<String>()) };
        line.plain(&near(&text[..r.start], 24, true), look().dim).plain(&text[r.clone()], shade).plain(&near(&text[r.end..], 24, false), look().dim);
    };
    match fate.as_ref().ok().and_then(|c| Some((c.first()?, c.len()))) {
        Some((c, n)) => {
            if !c.what.is_empty() {
                line.small(&format!("{}:  ", c.what), look().faint);
            }
            marked(line, &c.before, look().bad);
            line.plain("   →   ", look().faint);
            marked(line, &c.after, look().good);
            if n > 1 {
                line.small(&tf!("   and {}", plan_ui::count(n - 1, t!("more value"), t!("more values"))), look().dim);
            }
        }
        None => drop(line.plain(&hit.text, look().faint)),
    }
}

impl Studio {
    /// Opens the panel, with its box ready to type in.
    pub(super) fn open_search(&mut self, ctx: &egui::Context) {
        if self.session.suite.is_some() {
            self.searching.shown = true;
            self.health.shown = false;
            ctx.memory_mut(|m| m.request_focus(find_box("suite")));
        }
    }

    fn look_everywhere(&mut self) {
        if !self.set_aside() || self.searching.query.text.is_empty() {
            return;
        }
        let q = self.searching.query.clone();
        self.searching.results = self.session.search(&q);
        self.searching.done = Some(q);
        self.searching.folded.clear();
        self.searching.at = None;
        self.searching.left.clear();
        self.searching.fates = None;
        self.searching.version = self.session.version;
    }

    /// Opens the panel to put something else where a text is.
    pub(super) fn open_replace(&mut self, ctx: &egui::Context) {
        self.searching.replacing = true;
        self.open_search(ctx);
    }

    /// The same, for the captures.
    pub fn replace_with(&mut self, text: &str) {
        self.searching.replacing = true;
        self.searching.with = text.into();
    }

    /// Before showing what would change: as things are now.
    fn look_again(&mut self) {
        if !self.searching.replacing || self.searching.done.is_none() {
            return;
        }
        if self.searching.version != self.session.version {
            // The last search again, and not what is in the box.
            let typed = std::mem::replace(&mut self.searching.query, self.searching.done.clone().unwrap_or_default());
            let folded = std::mem::take(&mut self.searching.folded);
            self.look_everywhere();
            (self.searching.query, self.searching.folded) = (typed, folded);
        }
        let s = &mut self.searching;
        if s.fates.as_ref().is_none_or(|f| f.0 != s.with) {
            let q = s.done.clone().unwrap_or_default();
            // They do not depend on what is typed.
            if s.fates.is_none() {
                s.sharers = self.session.sharers(&s.results.groups);
            }
            s.fates = Some((s.with.clone(), s.results.groups.iter().map(|g| self.session.preview(&q, &s.with, g)).collect()));
        }
    }

    /// Results that would change now.
    fn chosen_hits(&self) -> Vec<(usize, usize)> {
        let fates = self.searching.fates.iter().flat_map(|f| &f.1).enumerate();
        fates.flat_map(|(g, l)| l.iter().enumerate().filter(|(_, f)| f.is_ok()).map(move |(h, _)| (g, h))).filter(|x| !self.searching.left.contains(x)).collect()
    }

    fn replace_chosen(&mut self) {
        // What was being typed may change what there is.
        if !self.commit_all() {
            return;
        }
        let version = self.searching.version;
        self.look_again();
        if version != self.searching.version {
            self.message = Some((false, t!("Something has changed since it was searched: look again at what is going to be replaced").into()));
            return;
        }
        let (chosen, q) = (self.chosen_hits(), self.searching.done.clone().unwrap_or_default());
        let Some((with, fates)) = &self.searching.fates else { return };
        let groups: Vec<_> = self.searching.results.groups.iter().enumerate().filter_map(|(g, x)| {
            let own: Vec<_> = chosen.iter().filter(|c| c.0 == g).filter_map(|(_, h)| Some((x.hits[*h].spot.clone(), fates[g][*h].clone().ok()?))).collect();
            (!own.is_empty()).then_some((x, own))
        }).collect();
        let done = self.session.replace(&q, with, &groups);
        self.after_change();
        self.message = Some(match done {
            Err(e) => (false, tf!("Nothing was replaced: {e}"; e = e)),
            Ok(r) => {
                let said = tf!("Replaced in {} of {}. It has to be saved; Ctrl+Z undoes everything together", plan_ui::count(r.places, t!("place"), t!("places")), plan_ui::count(r.files, t!("file"), t!("files")));
                match r.failed.first() {
                    None => (true, said),
                    Some(f) => (false, tf!("{said}. {} not changed: {f}", r.failed.len(); said = said, f = f)),
                }
            }
        });
    }

    /// Looks for a text, also for the captures.
    pub fn search_for(&mut self, text: &str) {
        self.searching.shown = true;
        self.health.shown = false;
        self.searching.query.text = text.into();
        self.look_everywhere();
    }

    #[cfg(test)]
    pub(super) fn search_for_tests(&mut self, text: &str) -> &Results {
        self.search_for(text);
        &self.searching.results
    }

    pub(super) fn search_panel(&mut self, ui: &mut Ui) {
        let mut go = false;
        ui.horizontal(|ui| {
            ui.label(theme::symbol(icon::SEARCH, 14.0, look().accent));
            let r = ui.add(TextEdit::singleline(&mut self.searching.query.text).id(find_box("suite")).hint_text(t!("Search in the whole suite")).desired_width(300.0));
            go |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let before = self.searching.query.clone();
            let label = if self.searching.replacing { t!("Only search") } else { t!("Replace…") };
            if ui.button(label).on_hover_text(t!("Ctrl+Shift+H")).clicked() {
                self.searching.replacing ^= true;
            }
            ui.checkbox(&mut self.searching.query.whole, t!("Whole word"));
            ui.checkbox(&mut self.searching.query.exact, t!("Case and accents"));
            // With results on the screen, they follow the boxes.
            go |= before != self.searching.query && self.searching.done.is_some();
            go |= ui.add_enabled(!self.searching.query.text.is_empty(), Button::new(t!("Search"))).clicked();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::tool(ui, icon::CLOSE, t!("Close the search"), "Esc", true) {
                    self.searching.shown = false;
                }
                if let Some(done) = &self.searching.done {
                    let (r, n) = (&self.searching.results, self.searching.results.groups.iter().map(|g| g.hits.len()).sum::<usize>());
                    let mut said = if n == 0 { tf!("'{}' is not in the suite", done.text) } else { tf!("{} in {}", plan_ui::count(n, t!("result"), t!("results")), plan_ui::count(r.groups.len(), t!("place"), t!("places"))) };
                    if r.cut {
                        said += t!(", and there are more");
                    }
                    if r.unread > 0 {
                        said += &tf!(" · {} not read", plan_ui::count(r.unread, t!("file"), t!("files")));
                    }
                    ui.add(egui::Label::new(RichText::new(said).small().color(look().dim)).truncate());
                }
            });
        });
        if go {
            self.look_everywhere();
        }
        self.look_again();
        let locked = self.session.suite.as_ref().is_some_and(|s| self.session.locked(&s.path));
        let replacing = self.searching.replacing && self.searching.done.is_some();
        if self.searching.replacing {
            let chosen = self.chosen_hits();
            let all = self.searching.fates.iter().flat_map(|f| &f.1).flatten();
            let (can, cannot) = all.fold((0, 0), |n, f| if f.is_ok() { (n.0 + 1, n.1) } else { (n.0, n.1 + 1) });
            let mut now = false;
            ui.horizontal(|ui| {
                ui.label(theme::symbol(icon::EDIT, 14.0, look().accent));
                ui.add(TextEdit::singleline(&mut self.searching.with).id(find_box("with")).hint_text(t!("Replace with (empty, to remove it)")).desired_width(300.0));
                let same = self.searching.done.as_ref().is_some_and(|d| *d == self.searching.query);
                let text = tf!("Replace in {}", plan_ui::count(chosen.len(), t!("place"), t!("places")));
                let r = ui.add_enabled(!chosen.is_empty() && !locked && same, theme::main_button(icon::TICK, &text));
                now = r.clicked();
                if locked {
                    r.on_disabled_hover_text(t!("The suite is read-only"));
                } else if !same {
                    r.on_disabled_hover_text(t!("Search for that text first"));
                }
                if can > 0 && ui.button(if chosen.len() == can { t!("None") } else { t!("All") }).clicked() {
                    self.searching.left = if chosen.len() == can { chosen.iter().copied().collect() } else { HashSet::new() };
                }
                let scripts = self.searching.results.groups.iter().zip(&self.searching.sharers).enumerate().filter(|(g, (x, n))| matches!(x.of, Of::List(ListKind::Scripts, _)) && n.1 > 0 && chosen.iter().any(|c| c.0 == *g)).count();
                if scripts > 0 {
                    ui.label(theme::symbol(icon::WARNING, 13.0, look().warn));
                    ui.add(egui::Label::new(RichText::new(t!("There are scripts that other suites use too: what those have is not looked at")).small().color(look().warn)).truncate()).on_hover_text(t!("If the name of a routine is changed, the tests of projects that are not in this suite will go on calling it by the old one"));
                }
                if cannot > 0 {
                    ui.add(egui::Label::new(RichText::new(tf!("{} cannot be changed here: the reason is next to each one", plan_ui::count(cannot, t!("place"), t!("places")))).small().color(look().dim)).truncate());
                }
            });
            if now {
                self.replace_chosen();
            }
        }
        ui.add_space(4.0);
        let lines: Vec<Shown> = self.searching.results.groups.iter().enumerate().flat_map(|(g, x)| {
            let open = !self.searching.folded.contains(&g);
            std::iter::once(Shown::File(g)).chain((0..if open { x.hits.len() } else { 0 }).map(move |h| Shown::Hit(g, h)))
        }).collect();
        if lines.is_empty() {
            let text = if self.searching.done.is_some() { t!("Try with fewer letters, or without \"Whole word\"") } else { t!("Searches in the steps, scripts, tables, scenarios, plans and programs of all the projects of the suite") };
            ui.label(RichText::new(text).color(look().dim));
        }
        let at = self.searching.at;
        let row_at = lines.iter().position(|l| matches!(l, Shown::Hit(g, h) if at == Some((*g, *h)))).filter(|_| std::mem::take(&mut self.searching.follow));
        let (mut chosen, mut ticked) = (None, None);
        let fate = |g: usize, h: usize| self.searching.fates.as_ref().filter(|_| replacing)?.1.get(g)?.get(h);
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt("search results").auto_shrink(false).show_rows(ui, ROW, lines.len(), |ui, range| {
            if let Some(i) = row_at {
                theme::show_row(ui, i, range.start);
            }
            for l in &lines[range.start.min(lines.len())..range.end.min(lines.len())] {
                let row = match *l {
                    Shown::File(g) => {
                        let x = &self.searching.results.groups[g];
                        let (symbol, mark, what) = look_of(x.of);
                        let project = self.session.suite.as_ref().and_then(|s| s.projects.get(x.project)).map_or("", |p| &p.name);
                        let mut line = Line::default();
                        line.strong(&x.name, look().strong).small(&format!("   {what} · {project}"), look().faint);
                        let good: Vec<usize> = (0..x.hits.len()).filter(|h| fate(g, *h).is_some_and(|f| f.is_ok())).collect();
                        let check = (!good.is_empty()).then(|| good.iter().any(|h| !self.searching.left.contains(&(g, *h))));
                        let shared = self.searching.sharers.get(g).copied().filter(|n| replacing && n.0 > 1);
                        if let Some((all, outside)) = shared {
                            let far = if outside > 0 { tf!(", {outside} out of this suite"; outside = outside) } else { String::new() };
                            line.small(&tf!("   shared by {all} projects{far}"; all = all, far = far), if outside > 0 { look().warn } else { look().dim });
                        }
                        Row { fold: Some(!self.searching.folded.contains(&g)), mark, icon: symbol, line, check, right: x.hits.len().to_string(), ..Default::default() }
                    }
                    Shown::Hit(g, h) => {
                        let x = &self.searching.results.groups[g].hits[h];
                        let mut line = Line::default();
                        if let Some(f) = fate(g, h) {
                            let check = f.is_ok().then(|| !self.searching.left.contains(&(g, h)));
                            let right = if f.is_ok() { place_of(x) } else { format!("{}: {}", place_of(x), f.as_ref().unwrap_err()) };
                            paint_fate(&mut line, x, f);
                            let done = theme::row(ui, Row { depth: 1, selected: at == Some((g, h)), mark: look().line, line, check, right, ..Default::default() });
                            if done.check_clicked {
                                ticked = Some((g, Some(h)));
                            } else if done.response.clicked() {
                                chosen = Some(*l);
                            }
                            if let Ok(changes) = f {
                                done.response.on_hover_ui_at_pointer(|ui| changes.iter().for_each(|c| {
                                    ui.set_max_width(700.0);
                                    ui.label(RichText::new(&c.what).small().color(look().dim));
                                    ui.label(RichText::new(&c.before.0).color(look().bad));
                                    ui.label(RichText::new(&c.after.0).color(look().good));
                                }));
                            }
                            continue;
                        }
                        line.plain(&x.text[..x.found.start], look().dim).plain(&x.text[x.found.clone()], look().strong);
                        if let Some(s) = line.0.sections.last_mut() {
                            s.format.background = look().found;
                        }
                        line.plain(&x.text[x.found.end..], look().dim);
                        Row { depth: 1, selected: at == Some((g, h)), mark: look().line, line, right: place_of(x), ..Default::default() }
                    }
                };
                let done = theme::row(ui, row);
                if done.check_clicked {
                    ticked = if let Shown::File(g) = *l { Some((g, None)) } else { None };
                } else if done.fold_clicked || done.response.clicked() {
                    chosen = Some(*l);
                }
            }
        });
        match ticked {
            Some((g, Some(h))) => {
                if !self.searching.left.remove(&(g, h)) {
                    self.searching.left.insert((g, h));
                }
            }
            // All those of a file at once.
            Some((g, None)) => {
                let own: Vec<_> = (0..self.searching.results.groups[g].hits.len()).filter(|h| self.searching.fates.as_ref().is_some_and(|f| f.1[g][*h].is_ok())).map(|h| (g, h)).collect();
                if own.iter().any(|x| !self.searching.left.contains(x)) {
                    self.searching.left.extend(own);
                } else {
                    own.iter().for_each(|x| { self.searching.left.remove(x); });
                }
            }
            None => {}
        }
        match chosen {
            Some(Shown::File(g)) => {
                if !self.searching.folded.remove(&g) {
                    self.searching.folded.insert(g);
                }
            }
            Some(Shown::Hit(g, h)) => self.go_to_hit(g, h),
            None => {}
        }
    }

    /// The next result, or the one before.
    pub fn next_hit(&mut self, by: isize) {
        let all: Vec<(usize, usize)> = self.searching.results.groups.iter().enumerate().flat_map(|(g, x)| (0..x.hits.len()).map(move |h| (g, h))).collect();
        if all.is_empty() {
            return;
        }
        let now = self.searching.at.and_then(|a| all.iter().position(|x| *x == a));
        let to = now.map_or(if by > 0 { 0 } else { all.len() - 1 }, |i| (i as isize + by).rem_euclid(all.len() as isize) as usize);
        self.searching.folded.remove(&all[to].0);
        self.searching.follow = true;
        self.go_to_hit(all[to].0, all[to].1);
    }

    fn go_to_hit(&mut self, g: usize, h: usize) {
        let Some((group, hit)) = self.searching.results.groups.get(g).and_then(|x| Some((x.clone(), x.hits.get(h)?.clone()))) else { return };
        self.searching.at = Some((g, h));
        self.go_to_spot(&group, &hit.spot);
    }

    /// Shows a place of a file.
    pub(super) fn go_to_spot(&mut self, group: &Group, spot: &Spot) {
        // The lists may have changed since then: by its file, and not by its position.
        let Some(chosen) = self.chosen_of(group, spot) else {
            self.message = Some((false, tf!("{} is no longer there: search again", group.name)));
            return;
        };
        self.choose(chosen);
        if let Of::Scenarios(..) = group.of {
            self.see_line_of_scenarios(&group.file, if let Spot::Line(n) = spot { Some(*n) } else { None });
            return;
        }
        match spot.clone() {
            Spot::Step(path, _) => {
                let there = self.test.as_ref().and_then(|(f, _)| self.session.test(f)).is_some_and(|t| t.step(&path).is_some());
                if there {
                    // Its groups, open.
                    (1..path.len()).for_each(|n| { self.folded.remove(&path[..n].to_vec()); });
                    self.search.clear();
                    self.anchor = None;
                    self.step = Some(path);
                    self.follow = true;
                }
            }
            Spot::Line(n) => {
                if let Some(v) = &mut self.script {
                    v.go = Some(script::start_of_line(&v.text, n));
                }
            }
            Spot::Cell(r, c) => {
                if let Some(v) = &mut self.table {
                    v.cell = (r, c);
                }
            }
            Spot::Declared(variable, i) => {
                self.side = if variable { declared_ui::Side::Variables } else { declared_ui::Side::Parameters };
                self.declared_row = i;
            }
            Spot::Program(i) => {
                self.app_row = i;
                self.regions.choose(i);
            }
            Spot::Name | Spot::Control | Spot::Item(_) => {}
        }
    }

    fn chosen_of(&self, g: &Group, spot: &Spot) -> Option<Chosen> {
        let file = file_id(&g.file);
        let projects = || self.session.suite.iter().flat_map(|s| &s.projects).enumerate();
        // Better in the project where it was found.
        let ordered = || projects().filter(|(p, _)| *p == g.project).chain(projects().filter(|(p, _)| *p != g.project));
        match g.of {
            Of::Plan => {
                let (p, project) = projects().find(|(_, x)| file_id(&x.path) == file)?;
                Some(match spot {
                    Spot::Item(path) if project.item(path).is_some() => Chosen::Item(p, path.clone()),
                    _ => Chosen::Project(p),
                })
            }
            Of::List(kind, _) => ordered().find_map(|(p, x)| {
                let i = x.files(kind).iter().position(|f| file_id(&f.path) == file)?;
                Some(if kind == ListKind::Keywords { Chosen::Keyword(p, i) } else { Chosen::Part(p, kind, i) })
            }),
            Of::Scenarios(..) => ordered().find_map(|(p, x)| Some(Chosen::Extra(p, x.extras.iter().position(|e| e.kind == suite::ExtraKind::Scenarios && e.entries.iter().any(|f| f.file.as_ref().is_some_and(|f| file_id(f) == file)))?))),
            Of::Programs(_) | Of::Regions(_) | Of::Files(_) | Of::Events(_) => projects().find_map(|(p, x)| Some(Chosen::Extra(p, x.extras.iter().position(|e| file_id(&e.path) == file)?))),
        }
    }
}
