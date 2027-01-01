//! What would not work in the suite: a list to go through.

use super::*;
use openguitest_studio::health::{Level, Sick, Trouble};
use openguitest_studio::search::{Group, Spot};

#[derive(Default)]
pub(super) struct Health {
    /// Looking at all of it takes up to half a second.
    pub known: find_ui::Behind<Vec<Sick>>,
    /// Also what nothing of the suite runs, and what may work.
    idle: bool,
    no_warnings: bool,
    folded: HashSet<PathBuf>,
    /// File and problem shown last.
    at: Option<(PathBuf, Trouble)>,
    follow: bool,
}

fn place_of(spot: &Spot) -> String {
    match spot {
        Spot::Step(_, n) => tf!("step {n}"; n = n),
        Spot::Line(n) => tf!("line {n}¦place"; n = n),
        Spot::Control => "control".into(),
        Spot::Item(_) => t!("execution plan¦place").into(),
        _ => String::new(),
    }
}

fn places_of(t: &Trouble) -> String {
    match t.more.len() {
        0 => place_of(&t.spot),
        n => tf!("{} and {n} more", place_of(&t.spot); n = n),
    }
}

impl Health {
    /// Those of a level, in what runs or in what does not.
    fn count(&self, level: Level, runs: bool) -> usize {
        self.known.value.iter().filter(|s| s.runs == runs).flat_map(|s| &s.troubles).filter(|t| t.level == level).count()
    }

    /// Those of what runs, when they are known.
    pub fn errors(&self) -> Option<usize> {
        self.known.version.map(|_| self.count(Level::Error, true))
    }

    fn wanted(&self) -> Vec<(&Sick, Vec<&Trouble>)> {
        let fits = |t: &&Trouble| t.level == Level::Error || !self.no_warnings;
        self.known.value.iter().filter(|s| s.runs || self.idle).map(|s| (s, s.troubles.iter().filter(fits).collect::<Vec<_>>())).filter(|x| !x.1.is_empty()).collect()
    }
}

impl Studio {
    pub fn toggle_health(&mut self) {
        if self.session.suite.is_some() {
            self.press_low(low_ui::Low::Problems);
        }
    }

    pub(super) fn health_panel(&mut self, ui: &mut Ui) {
        if self.health.known.version.is_none() {
            ui.label(RichText::new(t!("Looking for problems…")).color(look().dim));
            return;
        }
        let (errors, warnings) = (self.health.count(Level::Error, true), self.health.count(Level::Warning, true));
        let idle = self.health.count(Level::Error, false) + self.health.count(Level::Warning, false);
        ui.horizontal(|ui| {
            let (symbol, shade) = if errors > 0 { (icon::FAILED, look().bad) } else if warnings > 0 { (icon::WARNED, look().warn) } else { (icon::WELL, look().good) };
            ui.label(theme::symbol(symbol, 14.0, shade));
            let said = match (errors, warnings) {
                (0, 0) => t!("Nothing that the suite runs has problems").to_string(),
                (e, 0) => plan_ui::count(e, t!("problem"), t!("problems")),
                (e, w) => tf!("{} and {}", plan_ui::count(e, t!("problem"), t!("problems")), plan_ui::count(w, t!("warning"), t!("warnings"))),
            };
            ui.label(RichText::new(said).color(look().strong));
            ui.add_space(10.0);
            let mut warn = !self.health.no_warnings;
            theme::check(ui, &mut warn, t!("Warnings")).on_hover_text(t!("They may work, such as the objects that are not in the name mapping"));
            self.health.no_warnings = !warn;
            ui.add_enabled(idle > 0, theme::Check::new(&mut self.health.idle, tf!("Also what does not run ({idle})"; idle = idle))).on_hover_text(t!("Disabled tests and projects, or those that nothing of the execution plan reaches"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::tool(ui, icon::CLOSE, t!("Close the problems"), "", true) {
                    self.close_low();
                }
                ui.label(RichText::new(t!("F4 to go to the next one")).small().color(look().faint));
            });
        });
        ui.add_space(4.0);
        let wanted = self.health.wanted();
        if wanted.is_empty() {
            let hidden = errors + warnings + idle > 0;
            ui.label(RichText::new(if hidden { t!("Those that there are, are hidden by the check boxes above") } else { t!("No test, table, routine, variable, program or window of the name mapping is missing") }).color(look().dim));
            return;
        }
        let rows: Vec<(&Sick, Option<&Trouble>)> = wanted.iter().flat_map(|(s, l)| {
            let open = !self.health.folded.contains(&s.file);
            std::iter::once((*s, None)).chain(l.iter().filter(move |_| open).map(|t| (*s, Some(*t))))
        }).collect();
        let is_at = |s: &Sick, t: &Trouble| self.health.at.as_ref().is_some_and(|(f, x)| *f == s.file && x == t);
        let at = rows.iter().position(|(s, t)| t.is_some_and(|t| is_at(s, t))).filter(|_| self.health.follow);
        let mut chosen = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt("health").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            if let Some(i) = at {
                theme::show_row(ui, i, range.start);
            }
            for (s, t) in &rows[range.start.min(rows.len())..range.end.min(rows.len())] {
                let mut line = Line::default();
                let row = match t {
                    None => {
                        let (symbol, mark, what) = search_ui::look_of(s.of);
                        let project = self.session.suite.as_ref().and_then(|x| x.projects.get(s.project)).map_or("", |p| &p.name);
                        line.strong(&s.name, look().strong).small(&format!("   {what} · {project}{}", if s.runs { "" } else { t!(" · it does not run") }), look().faint);
                        let n = wanted.iter().find(|w| std::ptr::eq(w.0, *s)).map_or(0, |w| w.1.len());
                        Row { fold: Some(!self.health.folded.contains(&s.file)), mark, icon: symbol, line, right: n.to_string(), ..Default::default() }
                    }
                    Some(t) => {
                        let (icon, shade) = if t.level == Level::Error { (icon::FAILED, look().bad) } else { (icon::WARNED, look().warn) };
                        line.plain(&t.text, look().text);
                        Row { depth: 1, selected: is_at(s, t), mark: shade, icon, line, right: places_of(t), ..Default::default() }
                    }
                };
                let done = theme::row(ui, row);
                if done.fold_clicked || done.response.clicked() {
                    chosen = Some((s.file.clone(), t.cloned()));
                }
            }
        });
        self.health.follow = false;
        match chosen {
            Some((file, None)) => {
                if !self.health.folded.remove(&file) {
                    self.health.folded.insert(file);
                }
            }
            Some((file, Some(t))) => self.go_to_trouble(file, t),
            None => {}
        }
    }

    fn go_to_trouble(&mut self, file: PathBuf, t: Trouble) {
        let Some(s) = self.health.known.value.iter().find(|s| s.file == file && s.troubles.contains(&t)) else { return };
        let group = Group { project: s.project, of: s.of, name: s.name.clone(), file: file.clone(), hits: vec![] };
        self.health.at = Some((file, t.clone()));
        self.go_to_spot(&group, &t.spot);
    }

    /// The next problem or result, of what is being seen.
    pub(super) fn next_found(&mut self, by: isize) {
        if self.lows.found == Some(low_ui::Low::Problems) { self.next_trouble(by) } else { self.next_hit(by) }
    }

    fn next_trouble(&mut self, by: isize) {
        let all: Vec<(PathBuf, Trouble)> = self.health.wanted().into_iter().flat_map(|(s, l)| l.into_iter().map(|t| (s.file.clone(), t.clone())).collect::<Vec<_>>()).collect();
        if all.is_empty() {
            return;
        }
        let now = self.health.at.as_ref().and_then(|a| all.iter().position(|x| x == a));
        let to = now.map_or(if by > 0 { 0 } else { all.len() - 1 }, |i| (i as isize + by).rem_euclid(all.len() as isize) as usize);
        let (file, t) = all[to].clone();
        self.health.folded.remove(&file);
        self.health.follow = true;
        self.go_to_trouble(file, t);
    }
}
