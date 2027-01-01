//! What runs: the projects of the suite, the entries of a project, and the parts that are only shown.

use super::*;
use super::columns_ui::Fixed;
use openguitest_studio::suite::ExtraKind;

/// Room for the number of a row, and for each box.
const NUMBER: f32 = 44.0;
const BOX: f32 = 92.0;

/// What is inside of `Stores`.
pub(super) fn in_stores(kind: ExtraKind) -> bool {
    matches!(kind, ExtraKind::Regions | ExtraKind::Files | ExtraKind::Xml | ExtraKind::Db | ExtraKind::Objects)
}

pub(super) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub(super) fn extra_name(kind: ExtraKind) -> (&'static str, &'static str) {
    match kind {
        ExtraKind::Apps => ("TestedApps", icon::APPS),
        ExtraKind::Events => ("Events", icon::ACT),
        ExtraKind::Regions => ("Regions", icon::PICTURE),
        ExtraKind::Files => ("Files", icon::PAGE),
        ExtraKind::Xml => ("XML", icon::CODE),
        ExtraKind::Db => ("DBTables", icon::TABLE),
        ExtraKind::Objects => ("Objects", icon::CONTROL),
        ExtraKind::Scenarios => ("Scenarios", icon::LIST),
        ExtraKind::Images => ("ImageRepository", icon::PICTURE),
    }
}

/// The same as `duty`, with its longest time when it has one: otherwise it would not be known why it is cut.
fn limited(p: &Project) -> String {
    match p.limit_field.as_ref().map_or("", |f| f.value.trim()) {
        "" | "0" => duty(p),
        minutes => tf!("{}, {minutes} min at most", duty(p); minutes = minutes),
    }
}

/// What the suite says of it, and its file.
fn noted(p: &Project) -> String {
    let path = p.path.display().to_string();
    match p.note_field.as_ref().map_or("", |f| f.value.trim()) {
        "" => path,
        note => format!("{note}\n\n{path}"),
    }
}

/// What a project does in a suite.
fn duty(p: &Project) -> String {
    let (on, all) = p.plan_size();
    match all {
        0 => t!("without tests in its plan").into(),
        _ if on == all => count(all, "test", "tests"),
        1 => t!("0 of 1 test").into(),
        _ => tf!("{on} of {all} tests"; on = on, all = all),
    }
}

/// A path, or only its end when it does not fit: the beginning is the same for all of them.
pub(super) fn end_of_path(whole: &str, fits: impl Fn(&str) -> bool) -> String {
    let mut shown = whole.to_string();
    let mut from = 0;
    while !fits(&shown) {
        let Some(i) = whole[from..].find(['\\', '/']) else { break };
        from += i + 1;
        shown = format!("…\\{}", &whole[from..]);
    }
    shown
}

impl Studio {
    /// The projects, in the order in which they run.
    pub(super) fn suite_view(&mut self, ui: &mut Ui) {
        let Some(suite) = &self.session.suite else { return };
        let on = suite.projects.iter().filter(|p| p.enabled).count();
        let projects = count(suite.projects.len(), t!("project"), t!("projects"));
        let about = if on == 1 { tf!("{} · 1 runs", projects) } else { tf!("{} · {on} run", projects; on = on) };
        let modified = self.session.is_modified(&suite.path);
        heading(ui, icon::SUITE, look().accent, &suite.name, modified, &about, |ui| {
            beside(ui, &about, look().dim);
        });
        let locked = self.session.locked(&suite.path);
        let mut action = None;
        ui.horizontal(|ui| {
            if !locked && ui.add(theme::button(icon::ADD, t!("Add a project…"))).clicked() {
                action = Some((Node::Suite, lists_ui::Change::Existing));
            }
            ui.add(egui::Label::new(RichText::new(t!("They run in this order. Drag one to move it")).small().color(look().dim)).truncate());
        });
        ui.add_space(2.0);
        // By what they have; of where they are, the end is enough.
        let usual = {
            let room = ui.available_width() - ui.spacing().scroll.bar_width - ui.spacing().scroll.bar_inner_margin - NUMBER - 2.0 * BOX;
            let place = |p: &Project| width_of(ui, &p.path.display().to_string()) + width_of(ui, &limited(p)) + 40.0;
            let names = suite.projects.iter().map(|p| width_of(ui, &p.name) * 1.08 + 50.0).fold(0.0, f32::max);
            let places = suite.projects.iter().map(place).fold(0.0, f32::max);
            columns_ui::by_content(room, &[names, places], &[170.0, 120.0])
        };
        let mut parts = columns_ui::parts(&self.recent.suite_columns, &usual);
        let (starts, moved) = columns_ui::head(ui, "suite", &[
            Fixed { name: "", hint: "", width: NUMBER }, Fixed { name: t!("Runs"), hint: t!("Enabled: it runs with the suite"), width: BOX },
            Fixed { name: t!("Stop on failure"), hint: t!("Stop on error: if it fails, the projects below do not run"), width: BOX },
        ], &[(t!("Name"), ""), (t!("Location"), "")], &mut parts);
        let rows: Vec<TreeRow> = suite.projects.iter().enumerate().map(|(p, project)| {
            let mut line = Line::default();
            line.strong(&project.name, if project.enabled { look().strong } else { look().dim });
            if self.session.is_modified(&project.path) {
                line.strong("  ●", look().accent);
            }
            let bad = !project.problems.is_empty();
            TreeRow {
                node: Node::Project(p), depth: 0, fold: None, line, icon: icon::PROJECT, mark: if bad { look().bad } else if project.enabled { look().warn } else { look().faint },
                hint: if bad { project.problems.join("\n") } else { noted(project) }, check: Some(project.enabled), right: limited(project), tag: None,
                second: Some(project.stops_field.as_ref().is_some_and(|f| f.value == "True")), cells: {
                    let mut place = Line::default();
                    let width = |t: &str| ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(14.0), look().dim).size().x;
                    let room = ui.available_width() - starts[0] - 34.0 - width(&limited(project));
                    place.plain(&end_of_path(&project.path.display().to_string(), |t| width(t) <= room), look().dim);
                    vec![(starts[0], place)]
                },
            }
        }).collect();
        if rows.is_empty() {
            ui.label(RichText::new(t!("The suite has no projects")).color(look().dim));
        }
        let done = self.plan_rows(ui, "suite", rows, locked);
        if moved {
            self.recent.suite_columns = parts;
        }
        if let Some(Node::Project(p)) = done.second.filter(|_| self.set_aside()) {
            let place = Place::ProjectStops(p);
            let on = self.session.field(&place).is_some_and(|f| f.value == "True");
            if let Err(e) = self.set(&place, if on { "False" } else { "True" }) {
                self.message = Some((false, e));
            }
        }
        if let Some(node) = done.choose {
            self.choose_node(&node, done.fix);
        }
        if let Some((n, a)) = action.or(done.action).filter(|_| self.set_aside()) {
            self.change_list(&n, a);
        }
    }

    /// The entries of a project, in the order in which they run. Not all its keyword tests are here: others call some of them.
    pub(super) fn plan_view(&mut self, ui: &mut Ui, p: usize) {
        self.defaults.follow(&self.session, ui.ctx(), Session::defaults);
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let (on, all) = project.plan_size();
        let helpers = project.keywords.iter().filter(|k| project.entries_of(k).is_empty()).count();
        let modified = self.session.is_modified(&project.path);
        let about = if on == 1 { tf!("1 of {all} runs"; all = all) } else { tf!("{on} of {all} run"; on = on, all = all) };
        heading(ui, icon::PROJECT, look().warn, &project.name, modified, &about, |ui| {
            beside(ui, &about, look().dim).map(|r| r.on_hover_text(match helpers {
                0 => t!("All its keyword tests are here").into(),
                n => tf!("It also has {}: others call them, and they are in KeywordTests", count(n, t!("auxiliary test"), t!("auxiliary tests"))),
            }));
            if !project.enabled {
                beside(ui, t!("Disabled in the suite"), look().warn);
            }
        });
        let locked = self.session.locked(&project.path);
        let mut action = None;
        if !locked {
            self.plan_bar(ui, p, &mut action);
        }
        ui.add_space(2.0);
        // By what they have, until somebody moves them.
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let mut rows = Vec::new();
        self.item_rows(p, project, &project.items, &[], true, &[0.0; 2], &mut rows);
        let usual = {
            let room = ui.available_width() - ui.spacing().scroll.bar_width - ui.spacing().scroll.bar_inner_margin - BOX - 6.0;
            let cells = |i: usize| columns_ui::widest(ui, rows.iter().filter_map(|r| Some((12.0, &r.cells.get(i)?.1))));
            let names = columns_ui::widest(ui, rows.iter().map(|r| (theme::before_name(r.depth) + 6.0, &r.line)));
            let title = |t: &str| width_of(ui, t) + 8.0;
            // What goes before a name, as how deep it is, is not of the text: the two of them have the same room to be read.
            let before = (theme::before_name(rows.iter().map(|r| r.depth).max().unwrap_or(0)) + 6.0).min(room / 3.0).max(0.0);
            let texts = columns_ui::by_content(room - before, &[names - before, cells(0), cells(1)], &[90.0, 90.0, title(t!("Parameters"))]);
            texts.iter().map(|at| (at * (room - before) + before) / room.max(1.0)).collect::<Vec<_>>()
        };
        let mut parts = columns_ui::parts(&self.recent.plan_columns, &usual);
        let (starts, moved) = columns_ui::head(ui, "plan", &[Fixed { name: t!("Runs"), hint: t!("A group that is not checked does not run what it has inside either"), width: BOX + 6.0 }],
            &[(t!("Name"), ""), (t!("What it runs"), t!("Execution entity: the keyword test or the routine")), (t!("Parameters"), t!("The values that it receives: they are changed on the right"))], &mut parts);
        if moved {
            self.recent.plan_columns = parts;
        }
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        for r in &mut rows {
            r.cells.iter_mut().zip(&starts).for_each(|(c, at)| c.0 = *at);
        }
        if rows.is_empty() {
            ui.label(RichText::new(match project.keywords.len() {
                0 => t!("This project has no tests").into(),
                n => tf!("This project runs nothing by itself. It has {}, which others use", count(n, t!("auxiliary test"), t!("auxiliary tests"))),
            }).color(look().dim));
        }
        let done = self.plan_rows(ui, "plan", rows, locked);
        if let Some(n) = done.fold {
            if !self.open_nodes.remove(&n) {
                self.open_nodes.insert(n);
            }
        }
        if let Some(Node::Item(p, path)) = done.choose {
            self.choose(Chosen::Item(p, path.clone()));
            if done.fix {
                self.open_item(p, &path);
            }
        }
        if let Some((n, a)) = action.or(done.action).filter(|_| self.set_aside()) {
            self.change_list(&n, a);
        }
    }

    fn plan_bar(&mut self, ui: &mut Ui, p: usize, action: &mut Option<(Node, lists_ui::Change)>) {
        use lists_ui::Change;
        let node = match &self.chosen {
            Some(Chosen::Item(q, path)) if *q == p => Node::Item(p, path.clone()),
            _ => Node::Project(p),
        };
        let item = match &node {
            Node::Item(_, path) => self.session.suite.as_ref().and_then(|s| s.projects.get(p)?.item(path)),
            _ => None,
        };
        let (some, on) = (item.is_some(), item.is_none_or(|i| i.is_enabled()));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            self.list_menu(ui);
            if theme::tool(ui, icon::PLAY, if some { t!("Run what is chosen") } else { t!("Run the project") }, "F5", !self.busy()) {
                *action = Some((node.clone(), Change::Run));
            }
            for (symbol, name, change) in [
                (icon::COPY, t!("Repeat in the list"), Change::Repeat), (icon::UP, t!("Up"), Change::Up), (icon::DOWN, t!("Down"), Change::Down),
                (if on { icon::DISABLE } else { icon::DONE }, if on { t!("Disable") } else { t!("Enable") }, Change::Toggle), (icon::DELETE, t!("Remove from the list"), Change::Remove),
            ] {
                if theme::tool(ui, symbol, name, "", some) {
                    *action = Some((node.clone(), change));
                }
            }
            ui.add_space(8.0);
            ui.add(egui::Label::new(RichText::new(t!("Double-click to open a test")).small().color(look().dim)).truncate());
        });
    }

    fn plan_rows(&mut self, ui: &mut Ui, id: &str, rows: Vec<TreeRow>, locked: bool) -> PlanDone {
        let mut out = PlanDone::default();
        let mut visible = Vec::new();
        let at = rows.iter().position(|r| self.is_chosen(&r.node)).filter(|_| std::mem::take(&mut self.follow_plan));
        ui.spacing_mut().item_spacing.y = 0.0;
        let total = rows.len();
        ScrollArea::vertical().id_salt(id).auto_shrink(false).show_rows(ui, ROW, total, |ui, range| {
            if let Some(at) = at {
                theme::show_row(ui, at, range.start);
            }
            for (n, r) in rows.into_iter().enumerate().skip(range.start).take(range.len()) {
                let selected = matches!(r.node, Node::Item(..)) && self.is_chosen(&r.node);
                let done = theme::row(ui, Row {
                    depth: r.depth, fold: r.fold, selected, mark: r.mark, icon: r.icon, line: r.line, check: r.check, right: r.right, second: r.second, cells: r.cells, wide: BOX,
                    tight: id == "suite", number: (id == "suite").then_some(n + 1), ..Default::default()
                });
                // Where it would go is painted below the names, after the boxes.
                let mut names = done.response.rect;
                names.min.x += if id == "suite" { NUMBER + 2.0 * BOX } else { BOX + 6.0 } - 34.0;
                visible.push((r.node.clone(), names));
                if !locked {
                    if done.response.drag_started() {
                        self.moving = Some(r.node.clone());
                    }
                }
                let node = r.node.clone();
                done.response.context_menu(|ui| out.action = out.action.take().or(self.node_menu(ui, &node)));
                if done.check_clicked && !locked {
                    out.action = Some((r.node, lists_ui::Change::Toggle));
                } else if done.second_clicked && !locked {
                    out.second = Some(r.node);
                } else if done.fold_clicked {
                    out.fold = Some(r.node);
                } else if done.response.clicked() {
                    out.fix = done.response.double_clicked();
                    out.choose = Some(r.node);
                }
                let hint = done.hint(r.hint);
                if !hint.is_empty() {
                    done.response.on_hover_text_at_pointer(hint);
                }
            }
        });
        if self.moving.is_some() {
            self.drag_node(ui, &visible);
        }
        out
    }

    /// Opens what an entry of the list runs.
    pub(super) fn open_item(&mut self, p: usize, path: &[usize]) {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let Some(item) = project.item(path) else { return };
        let to = match project.target(item) {
            Some(Target::Keyword(k)) => project.keywords.iter().position(|x| x.key == k.key).map(|i| Ok(Chosen::Keyword(p, i))),
            Some(Target::Routine(s, routine)) => Some(Err((s.name.clone(), routine.to_string()))),
            Some(Target::Scenarios(feature, one)) => {
                let (feature, one) = (feature.to_string(), one.map(String::from));
                return self.see_scenario(p, &feature, one.as_deref());
            }
            Some(Target::Tags(_)) => return self.change_list(&Node::Item(p, path.to_vec()), lists_ui::Change::Retag),
            None => None,
        };
        match to {
            Some(Ok(test)) => self.choose(test),
            Some(Err((unit, routine))) => self.open_routine(p, &unit, routine.trim_start_matches(['\\', '.'])),
            None if item.group => {}
            None => self.message = Some((false, tf!("The test that {} runs was not found", item.name))),
        }
    }

    /// At the right of a project: whether it runs, and what it has.
    pub(super) fn project_side(&mut self, ui: &mut Ui, p: usize) {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        ui.label(RichText::new(t!("Project")).small().color(look().dim));
        ui.label(RichText::new(&project.name).font(FontId::new(15.0, theme::bold())).color(look().strong));
        let mut on = project.enabled;
        let locked = self.session.suite.as_ref().is_none_or(|s| self.session.locked(&s.path));
        let changed = ui.add_enabled(!locked, egui::Checkbox::new(&mut on, t!("It runs with the suite"))).changed();
        if project.limit_field.is_some() {
            self.limit_box(ui, &Place::ProjectLimit(p), t!("For the whole project, when it runs with its suite. 0, without it"));
        }
        if self.session.field(&Place::ProjectNote(p)).is_some() {
            ui.add_space(4.0);
            ui.label(t!("Description"));
            self.input(ui, &Place::ProjectNote(p), f32::INFINITY);
        }
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        ui.add_space(6.0);
        let helpers = project.keywords.iter().filter(|k| project.entries_of(k).is_empty()).count();
        egui::Grid::new("project counts").num_columns(2).spacing([18.0, 4.0]).show(ui, |ui| {
            for (what, n) in [("Keyword tests", project.keywords.len()), (t!("   of them, auxiliary"), helpers), ("Scripts", project.scripts.len()), (t!("Tables"), project.tables.len())] {
                ui.label(RichText::new(what).color(look().dim));
                ui.label(n.to_string());
                ui.end_row();
            }
        });
        for problem in &project.problems {
            ui.label(RichText::new(problem).color(look().bad));
        }
        let mut see = false;
        for (list, one, many) in [(&project.keywords, t!("unused keyword test"), t!("unused keyword tests")), (&project.scripts, t!("unused script"), t!("unused scripts")), (&project.tables, t!("unused table"), t!("unused tables"))] {
            let idle = list.iter().filter(|l| self.idle.value.contains(&(p, file_id(&l.path)))).count();
            see |= idle > 0 && ui.link(count(idle, one, many)).on_hover_text(t!("They are not in its plan and no other test or script of it uses them. Click to see them in the tree")).clicked();
        }
        let events = project.extras.iter().find(|x| x.kind == ExtraKind::Events).is_none() && !self.session.locked(&project.path)
            && ui.link(t!("Answer its events…")).on_hover_text(t!("A test or a routine that is called when something happens while it runs: a test begins, an error is written…")).clicked();
        // TestComplete does not have them in DelphiScript.
        let scenarios = project.language.is_some() && project.extras.iter().all(|x| x.kind != ExtraKind::Scenarios) && !self.session.locked(&project.path)
            && ui.link(t!("Write scenarios…")).on_hover_text(t!("Tests in Gherkin, in the words of whoever uses the program: Given, When, Then. The functions of the scripts do each step")).clicked();
        ui.add_space(8.0);
        ui.label(RichText::new(t!("Click a test of the list to see and change the values with which it runs")).small().color(look().dim));
        if scenarios && self.set_aside() {
            return self.open_scenarios(p);
        }
        if events && self.set_aside() {
            return self.open_events(p);
        }
        if see {
            self.filter = t!(IDLE).into();
        }
        if changed && self.set_aside() {
            self.change_list(&Node::Project(p), lists_ui::Change::Toggle);
        }
    }

    /// The same, of a script or a table.
    pub(super) fn part_idle_said(&self, l: &suite::Listed, project: &str) -> String {
        tf!("Nobody uses it in {project}: no step of its tests or other script names it{}", self.others_with(l, project); project = project)
    }

    /// The other projects of the suite that have a file.
    fn others_with(&self, l: &suite::Listed, project: &str) -> String {
        let mut others = self.session.suite.as_ref().map(|s| s.users(&l.path)).unwrap_or_default();
        // The folder of the suites is only gone through for the tests.
        let id = file_id(&l.path);
        let has = |p: &&Project| p.scripts.iter().chain(&p.tables).any(|x| file_id(&x.path) == id);
        others.extend(self.session.suite.iter().flat_map(|s| &s.projects).filter(has).map(|p| p.name.clone()));
        others.retain(|o| o != project);
        if others.is_empty() { String::new() } else { tf!(". {1} {0} it too", if others.len() > 1 { t!("have") } else { t!("has") }, others.join(", ")) }
    }

    /// Of a test that nobody uses in a project, and whether others have it.
    pub(super) fn idle_said(&self, k: &suite::Listed, project: &str) -> String {
        tf!("Nobody uses it in {project}: it is not in its plan, and no other test or script calls it{}", self.others_with(k, project); project = project)
    }

    /// Below the values of a test: where it runs, or that it only helps others.
    pub(super) fn planned_side(&mut self, ui: &mut Ui, p: usize, i: usize) {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let Some(test) = project.keywords.get(i) else { return };
        ui.label(RichText::new(tf!("In the plan of {}", project.name)).small().color(look().dim));
        let places = project.entries_of(test);
        if places.is_empty() {
            let idle = self.idle.value.contains(&(p, file_id(&test.path)));
            if idle {
                ui.label(RichText::new(self.idle_said(test, &project.name)).color(look().warn));
            } else {
                ui.label(t!("It is auxiliary: it does not run by itself, other tests call it"));
            }
            return;
        }
        let mut go = None;
        for path in &places {
            let Some(item) = project.item(path) else { continue };
            let on = (1..=path.len()).all(|n| project.item(&path[..n]).is_some_and(|i| i.is_enabled()));
            let mut line = Line::default();
            line.plain(&item.name, if on { look().text } else { look().faint });
            if !on {
                line.small(t!("   disabled"), look().faint);
            }
            if theme::row(ui, Row::flat(icon::PROJECT, if on { look().warn } else { look().faint }, line)).response.on_hover_text(t!("See it in the plan, with the values with which it runs")).clicked() {
                go = Some(path.clone());
            }
        }
        if let Some(path) = go {
            self.choose(Chosen::Item(p, path));
        }
    }
}

#[derive(Default)]
struct PlanDone {
    choose: Option<Node>,
    fix: bool,
    fold: Option<Node>,
    /// The one whose second box has been pressed.
    second: Option<Node>,
    action: Option<(Node, lists_ui::Change)>,
}
