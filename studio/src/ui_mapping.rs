//! Bringing a name mapping up to date with the program that is open: what it has and the map does not know.

use super::*;
use openguitest_studio::inspect::Control;
use openguitest_studio::mapping::{self, Entry, News, Tree};

pub(super) struct Updating {
    /// The project whose map it is.
    project: PathBuf,
    /// The controls have been asked for and have not come yet.
    pub waiting: bool,
    /// Also what is hidden in the windows that are open: other tabs, panels that are not seen.
    pub hidden: bool,
    find: String,
    tree: Vec<Tree>,
    entries: Vec<Entry>,
    /// Those that do not enter.
    left: HashSet<Vec<usize>>,
    /// Those that are not seen now.
    dark: HashSet<Vec<usize>>,
    /// Next to another one with the same name and class.
    twins: usize,
}

/// The controls as the map wants them. Two that cannot be told apart are left out.
fn apart(list: Vec<Tree>, twins: &mut usize) -> Vec<Tree> {
    let all: Vec<mapping::Control> = list.iter().map(|t| t.control.clone()).collect();
    list.into_iter().map(|t| {
        let c = t.control;
        let same = |o: &&mapping::Control| o.name.eq_ignore_ascii_case(&c.name) && o.class == c.class;
        let twin = !c.name.is_empty() && all.iter().filter(same).count() > 1;
        *twins += usize::from(twin);
        // Its place stays, so that the positions are the same.
        let name = if twin { String::new() } else { c.name.clone() };
        Tree { control: mapping::Control { class: c.class.clone(), name }, children: if twin { vec![] } else { apart(t.children, twins) } }
    }).collect()
}

fn trees(list: &[Control]) -> Vec<Tree> {
    list.iter().map(|c| Tree { control: mapping::Control { class: c.class.clone(), name: c.name.clone() }, children: trees(&c.children) }).collect()
}

/// What is only to be looked at: a test seldom needs it.
fn is_decoration(class: &str) -> bool {
    let class = class.to_lowercase();
    ["label", "shape", "image", "bevel", "gradient"].iter().any(|k| class.contains(k))
}

impl Studio {
    /// Position of the project whose map is being seen, when it can be changed.
    fn map_shown(&self) -> Option<usize> {
        let suite = self.session.suite.as_ref()?;
        let p = self.session.project_at(&self.catalog.as_ref()?.0)?;
        (!self.session.locked(suite.projects.get(p)?.maps.last()?)).then_some(p)
    }

    pub(super) fn update_button(&mut self, ui: &mut Ui) {
        let on = self.map_shown().is_some() && !self.updating.as_ref().is_some_and(|u| u.waiting);
        let r = ui.add_enabled(on, theme::button(icon::REPEAT, t!("Update with the open application")));
        let r = r.on_hover_text(t!("Compares the map with what is seen now in the application. Open in it first the windows and tabs of interest"));
        if r.on_disabled_hover_text(t!("The map is read-only, or the application is being read")).clicked() {
            self.update_map(ui.ctx(), false);
        }
    }

    pub(super) fn update_map(&mut self, ctx: &egui::Context, hidden: bool) {
        let Some(project) = self.catalog.as_ref().map(|c| c.0.clone()) else { return };
        self.updating = Some(Updating { project, waiting: true, hidden, find: String::new(), tree: vec![], entries: vec![], left: HashSet::new(), dark: HashSet::new(), twins: 0 });
        if !self.read_program(ctx) {
            // Why, it is said where the other messages of the inspector.
            self.updating = None;
        }
    }

    /// The controls have come.
    pub(super) fn controls_read(&mut self, controls: &[Control]) {
        let Some(mut u) = self.updating.take_if(|u| u.waiting) else { return };
        u.waiting = false;
        u.tree = apart(mapping::arranged(trees(controls), &|c| self.has_window(&c.class)), &mut u.twins);
        let said = self.session.project_at(&u.project).ok_or(t!("that project is no longer there").to_string()).and_then(|p| self.session.compare_map(p, &u.tree));
        match said {
            Ok(e) if e.is_empty() => self.inspector_says(t!("The map is up to date with what is seen now in the application").into()),
            Ok(e) => {
                fn note(list: &[Control], out: &mut HashSet<(String, String)>) {
                    for c in list {
                        if !c.visible {
                            out.insert((c.name.clone(), c.class.clone()));
                        }
                        note(&c.children, out);
                    }
                }
                let dark: Vec<HashSet<(String, String)>> = controls.iter().map(|w| { let mut o = HashSet::new(); note(&w.children, &mut o); o }).collect();
                u.dark = e.iter().filter(|e| { let c = control_at(&u.tree, &e.path); e.path.len() > 1 && dark[e.path[0]].contains(&(c.name.clone(), c.class.clone())) }).map(|e| e.path.clone()).collect();
                u.left = e.iter().filter(|e| e.news == News::New && (u.dark.contains(&e.path) || is_decoration(&control_at(&u.tree, &e.path).class))).map(|e| e.path.clone()).collect();
                u.entries = e;
                self.updating = Some(u);
            }
            Err(e) => self.inspector_says(e),
        }
    }

    /// What would change in the map, to choose.
    pub(super) fn update_view(&mut self, ui: &mut Ui) {
        let Some(mut u) = self.updating.take() else { return };
        if u.waiting {
            let left = self.windows_left();
            ui.label(RichText::new(if u.hidden && left > 0 { tf!("Reading what is hidden. Left: {}", plan_ui::count(left, t!("window"), t!("windows"))) } else { t!("Reading the controls of the application…").into() }).color(look().dim));
            self.updating = Some(u);
            return;
        }
        let new = u.entries.iter().filter(|e| e.news == News::New).count();
        let changed = u.entries.len() - new;
        ui.label(RichText::new(t!("Update the name mapping")).font(FontId::new(18.0, theme::bold())).color(look().strong));
        let mut said = tf!("{} that the map does not have", plan_ui::count(new, "control", t!("controls")));
        if changed > 0 {
            said += &tf!(" and {} class", plan_ui::count(changed, t!("has changed"), t!("have changed")));
        }
        if u.twins > 0 {
            said += &tf!(". {} left out: they have another one next to them with the same name and class", plan_ui::count(u.twins, t!("is"), t!("are")));
        }
        ui.label(RichText::new(said).color(look().dim));
        ui.label(RichText::new(if u.hidden { t!("The hidden ones, and labels, shapes and images, are not checked at first. Nothing is removed from the map") } else { t!("Only what is visible now is looked at. What is not visible is not removed from the map. Labels, shapes and images are not checked at first") }).small().color(look().dim));
        ui.add_space(6.0);
        let chosen = u.entries.len() - u.entries.iter().filter(|e| u.left.contains(&e.path)).count();
        let (mut accept, mut cancel, mut again) = (false, false, false);
        ui.horizontal(|ui| {
            let text = tf!("Update {}", plan_ui::count(chosen, "control", t!("controls")));
            accept = ui.add_enabled(chosen > 0, theme::main_button(icon::TICK, &text)).clicked();
            if ui.button(if chosen == u.entries.len() { t!("None") } else { t!("All") }).clicked() {
                u.left = if chosen == u.entries.len() { u.entries.iter().map(|e| e.path.clone()).collect() } else { HashSet::new() };
            }
            cancel = ui.button(t!("Cancel")).clicked();
            if !u.hidden {
                again = ui.button(t!("Search what is hidden too")).on_hover_text(t!("Other tabs and panels of the open windows. In a big window it takes some seconds")).clicked();
            }
            ui.add(TextEdit::singleline(&mut u.find).hint_text(t!("Search in the list")).desired_width(180.0));
        });
        ui.add_space(4.0);
        // By windows: `None` is the name of one.
        let mut rows: Vec<(usize, Option<usize>)> = Vec::new();
        let wanted = u.find.trim().to_lowercase();
        for (i, e) in u.entries.iter().enumerate().filter(|(_, e)| wanted.is_empty() || e.alias.to_lowercase().contains(&wanted)) {
            if rows.last().is_none_or(|r| r.0 != e.path[0]) {
                rows.push((e.path[0], None));
            }
            rows.push((e.path[0], Some(i)));
        }
        let mut ticked = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt("map news").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            for (w, i) in &rows[range.start.min(rows.len())..range.end.min(rows.len())] {
                let mut line = Line::default();
                let row = match i {
                    None => {
                        let c = &u.tree[*w].control;
                        line.strong(if c.name.is_empty() { t!("(window without a name)") } else { &c.name }, look().strong).small(&format!("   {}", c.class), look().faint);
                        let on = u.entries.iter().any(|e| e.path[0] == *w && !u.left.contains(&e.path));
                        Row { check: Some(on), ..Row::flat(icon::CONTROL, look().accent, line) }
                    }
                    Some(i) => {
                        let e = &u.entries[*i];
                        // After the program and the window.
                        let name = e.alias.splitn(4, '.').nth(3).unwrap_or(&e.alias);
                        let class = &control_at(&u.tree, &e.path).class;
                        line.plain(name, look().text).small(&format!("   {class}"), look().faint);
                        let right = match &e.news { News::New if u.dark.contains(&e.path) => t!("new, hidden").to_string(), News::New => t!("new").to_string(), News::Class(old) => tf!("before, {old}"; old = old) };
                        Row { depth: 1, check: Some(!u.left.contains(&e.path)), mark: if e.news == News::New { look().good } else { look().warn }, right, line, tight: true, ..Default::default() }
                    }
                };
                let done = theme::row(ui, row);
                if done.check_clicked || done.response.clicked() {
                    ticked = Some((*w, *i));
                }
                if let Some(i) = i {
                    done.response.on_hover_text_at_pointer(&u.entries[*i].alias);
                }
            }
        });
        match ticked {
            Some((_, Some(i))) => {
                let path = u.entries[i].path.clone();
                if !u.left.remove(&path) {
                    u.left.insert(path);
                }
            }
            Some((w, None)) => {
                let own: Vec<_> = u.entries.iter().map(|e| e.path.clone()).filter(|p| p[0] == w).collect();
                if own.iter().any(|p| !u.left.contains(p)) { u.left.extend(own) } else { u.left.retain(|p| !own.contains(p)) }
            }
            None => {}
        }
        if cancel {
            return;
        }
        if again {
            return self.update_map(ui.ctx(), true);
        }
        if !accept {
            self.updating = Some(u);
            return;
        }
        let wanted: HashSet<Vec<usize>> = u.entries.iter().map(|e| e.path.clone()).filter(|p| !u.left.contains(p)).collect();
        let done = self.session.project_at(&u.project).ok_or(t!("that project is no longer there").to_string()).and_then(|p| self.session.update_map(p, &u.tree, &wanted));
        match done {
            Ok(n) => {
                self.catalog = None;
                self.map_changed();
                self.inspector_says(tf!("Map updated: {}. It has to be saved", plan_ui::count(n, "control", t!("controls"))));
            }
            Err(e) => {
                self.inspector_says(e);
                self.updating = Some(u);
            }
        }
    }
}

fn control_at<'a>(tree: &'a [Tree], path: &[usize]) -> &'a mapping::Control {
    let t = &tree[path[0]];
    if path.len() == 1 { &t.control } else { control_at(&t.children, &path[1..]) }
}
