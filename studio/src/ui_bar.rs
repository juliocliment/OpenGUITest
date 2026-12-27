//! The bar below the menus: what is open, saving, what is going to run or how it goes, and the panels.

use super::*;
use eframe::egui::{CornerRadius, Rect, Response, Sense, Stroke, pos2, vec2};
use openguitest_studio::runner::Status;

const HEIGHT: f32 = 28.0;

/// A name that does not push the others out of the bar.
fn short(name: &str, most: usize) -> String {
    if name.chars().count() <= most { name.into() } else { name.chars().take(most - 1).chain(['…']).collect() }
}

/// Projects that belong to several suites: which one is going to be opened.
pub(super) struct Which {
    project: PathBuf,
    suites: Vec<PathBuf>,
}

impl Studio {
    pub(super) fn top(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let suite = self.session.suite.is_some();
            if theme::flat(ui, false, |ui| ui.add(theme::button(icon::OPEN, t!("Open")).min_size(vec2(0.0, HEIGHT)))).on_hover_text(t!("A suite or a project · Ctrl+O")).clicked() {
                self.choose_suite();
            }
            if suite {
                self.suite_button(ui);
                if theme::tool(ui, icon::CLOSE, t!("Close the suite"), "", true) {
                    self.request(Next::CloseSuite);
                }
            }
            ui.separator();
            let changed = self.session.modified().len();
            let pending = changed > 0 || self.typing.is_some() || self.script_changed();
            let name = if changed > 1 { tf!("Save the {changed} files"; changed = changed) } else { t!("Save").into() };
            if theme::tool_with_count(ui, icon::SAVE, t!("Save"), &name, "Ctrl+S", pending, false, (changed.max(pending.into()), look().accent)) {
                self.save = true;
            }
            if theme::tool(ui, icon::UNDO, t!("Undo"), "Ctrl+Z", self.session.can_undo()) && self.commit() {
                self.travel(true);
            }
            if theme::tool(ui, icon::REDO, t!("Redo"), "Ctrl+Y", self.session.can_redo()) && self.commit() {
                self.travel(false);
            }
            if suite {
                ui.separator();
                self.play_button(ui);
                ui.separator();
                self.inspector_button(ui);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.panel_buttons(ui);
                ui.separator();
                let status = self.running.status.clone().filter(|s| !s.ended);
                if status.is_some() || self.busy() {
                    self.progress(ui, status);
                } else if suite {
                    self.find_button(ui);
                }
            });
        });
    }

    /// The controls of the open program: in a tab, or in a small window over everything.
    fn inspector_button(&mut self, ui: &mut Ui) {
        let r = theme::flat(ui, self.chosen == Some(Chosen::Live), |ui| ui.add(Button::new((theme::symbol(icon::STOP, 14.0, Color32::TRANSPARENT), "Inspector")).min_size(vec2(0.0, HEIGHT))));
        theme::paint_target(ui.painter(), pos2(r.rect.left() + ui.spacing().button_padding.x + 7.0, r.rect.center().y), look().accent);
        if r.on_hover_text(t!("The controls of the open application: what they are, their properties and their methods")).clicked() {
            self.choose(Chosen::Live);
        }
        if theme::tool_with_count(ui, icon::OUT, t!("Inspector in its window"), t!("The inspector in a small window, always in view"), "", true, self.spying(), (0, look().text)) {
            self.toggle_spy();
        }
    }

    fn suite_button(&mut self, ui: &mut Ui) {
        let Some((path, name)) = self.session.suite.as_ref().map(|s| (s.path.clone(), s.name.clone())) else { return };
        let mut next = None;
        let id = file_id(&path);
        let r = ui.menu_button((theme::symbol(icon::SUITE, 14.0, look().accent), RichText::new(short(&name, 28)).color(look().strong), theme::symbol(icon::MORE, 9.0, look().dim)), |ui| {
            ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                let mut list = |ui: &mut Ui, title: &str, suites: Vec<&PathBuf>| {
                    if !suites.is_empty() {
                        ui.label(RichText::new(title).small().color(look().dim));
                    }
                    for s in suites {
                        let here = file_id(s) == id;
                        if menu_ui::entry_of(ui, if here { icon::TICK } else { "" }, &name_of(s), "", true).on_hover_text(s.display().to_string()).clicked() {
                            next = Some(s.clone()).filter(|_| !here);
                            ui.close();
                        }
                    }
                };
                let near: HashSet<PathBuf> = self.suites.iter().map(|s| file_id(s)).collect();
                list(ui, t!("Near this one"), self.suites.iter().collect());
                list(ui, t!("Recent"), self.recent.suites.iter().filter(|s| !near.contains(&file_id(s))).collect());
            });
        });
        r.response.on_hover_text(path.display().to_string());
        if let Some(s) = next {
            self.request(Next::Open(s));
        }
    }

    // ---- opening ----

    /// Opens a suite, or a project inside its suite.
    pub(super) fn open_file(&mut self, file: PathBuf) {
        if !suite::has_extension(&file, "mds") {
            return self.request(Next::Open(file));
        }
        if self.project_at(&file).is_some() {
            return self.show_project(&file);
        }
        let mut suites = suite::suites_with(&file);
        match suites.len() {
            0 => self.message = Some((false, tf!("No suite of its folder has the project {}: open a suite and add it", name_of(&file)))),
            1 => self.request(Next::Project(suites.remove(0), file)),
            _ => self.which = Some(Which { project: file, suites }),
        }
    }

    fn project_at(&self, file: &Path) -> Option<usize> {
        let id = file_id(file);
        self.session.suite.as_ref()?.projects.iter().position(|p| file_id(&p.path) == id)
    }

    pub(super) fn show_project(&mut self, file: &Path) {
        if let Some(p) = self.project_at(file) {
            self.open_nodes.insert(Node::Project(p));
            self.choose(Chosen::Project(p));
        }
    }

    /// Asks from which suite a project is opened.
    pub(super) fn which_suite(&mut self, ctx: &egui::Context) {
        let Some(which) = self.which.take() else { return };
        let mut next = None;
        let mut cancel = false;
        let title = tf!("Open {}", name_of(&which.project));
        let about = tf!("It is in {} suites. From which one should it be opened?", which.suites.len());
        let (_, leave) = dialog_ui::dialog(ctx, "which", 460.0, dialog_ui::Head { icon: icon::PROJECT, shade: look().warn, title: &title, about: &about }, |ui| {
            Frame::new().fill(look().back).corner_radius(6.0).inner_margin(Margin::symmetric(6, 6)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().max_height(12.0 * ROW).auto_shrink([false, true]).show(ui, |ui| {
                    for s in &which.suites {
                        let mut line = Line::default();
                        line.plain(&name_of(s), look().text);
                        if theme::row(ui, Row::flat(icon::SUITE, look().accent, line)).response.on_hover_text(s.display().to_string()).clicked() {
                            next = Some(s.clone());
                        }
                    }
                });
            });
            dialog_ui::foot(ui, |_| {}, |ui| cancel = ui.add(dialog_ui::other(t!("Cancel"))).clicked());
        });
        match next {
            Some(s) => self.request(Next::Project(s, which.project)),
            None if leave || cancel => {}
            None => self.which = Some(which),
        }
    }

    // ---- running ----

    /// What the button runs: the last suite, project or test that was opened. A script, a table or an auxiliary test do not run
    /// by themselves: what was there before stays, and it is usually what uses them.
    pub(super) fn target(&mut self) -> Option<Chosen> {
        let runs = match &self.chosen {
            Some(c @ (Chosen::Item(..) | Chosen::Keyword(..))) => self.names_of(c).is_some(),
            Some(Chosen::Suite | Chosen::Project(_)) => true,
            _ => false,
        };
        if runs {
            self.last_opened = self.chosen_identity();
        }
        self.session.suite.as_ref()?;
        self.last_opened.as_ref().and_then(|i| self.chosen_at(i)).or(Some(Chosen::Suite))
    }

    /// How it is called, and what it is.
    fn target_name(&self, target: &Chosen) -> (String, &'static str) {
        let suite = self.session.suite.as_ref();
        match target {
            Chosen::Project(p) => (suite.and_then(|s| s.projects.get(*p)).map(|p| p.name.clone()).unwrap_or_default(), t!("the project")),
            Chosen::Item(..) | Chosen::Keyword(..) => (self.names_of(target).and_then(|n| n.1.last().cloned()).unwrap_or_default(), t!("the test")),
            _ => (suite.map(|s| s.name.clone()).unwrap_or_default(), t!("the whole suite")),
        }
    }

    fn play_button(&mut self, ui: &mut Ui) {
        if self.busy() {
            if self.halted().is_some() {
                self.go_on_buttons(ui);
            } else if theme::tool(ui, icon::PAUSE, t!("Pause: it stops at the next step"), "", true) {
                self.pause_run();
            }
            let red = look().bad;
            let stop = Button::new((theme::symbol(icon::STOP, 13.0, red), RichText::new(t!("Stop")).color(red))).fill(red.gamma_multiply(0.14)).stroke(Stroke::NONE).min_size(vec2(0.0, HEIGHT));
            if ui.add(stop).on_hover_text(t!("Shift+F5. Stops the run and closes the application of the tests")).clicked() {
                self.stop_run();
            }
            return;
        }
        let Some(target) = self.target() else { return };
        let (name, what) = self.target_name(&target);
        let green = look().good;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            let w = &mut ui.visuals_mut().widgets;
            for (part, strength) in [(&mut w.inactive, 0.14), (&mut w.hovered, 0.26), (&mut w.active, 0.36), (&mut w.open, 0.26)] {
                (part.weak_bg_fill, part.bg_stroke) = (green.gamma_multiply(strength), Stroke::NONE);
            }
            let play = Button::new((theme::symbol(icon::PLAY, 13.0, green), RichText::new(short(&name, 34)).color(look().strong))).corner_radius(CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 }).min_size(vec2(0.0, HEIGHT));
            let r = ui.add(play);
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", t!("Run the last thing opened").to_string())), r.rect));
            if r.on_hover_text(tf!("Run {what}{} · F5", if target == Chosen::Suite { String::new() } else { format!(" {name}") }; what = what)).clicked() {
                self.run_this(&target);
            }
            let more = Button::new(theme::symbol(icon::MORE, 9.0, look().text)).corner_radius(CornerRadius { nw: 0, sw: 0, ne: 5, se: 5 }).min_size(vec2(20.0, HEIGHT));
            let mut done = None;
            let (r, _) = egui::containers::menu::MenuButton::from_button(more).ui(ui, |ui| self.runs_menu(ui, &mut done));
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", t!("What to run and how").to_string())), r.rect));
            r.on_hover_text(t!("What to run and how"));
            if let Some(d) = done {
                self.menu_done(ui.ctx(), d);
            }
        });
    }

    /// How the run goes, also one that was not begun here. It opens its panel.
    fn progress(&mut self, ui: &mut Ui, status: Option<Status>) {
        let s = status.unwrap_or_default();
        let (rect, r) = ui.allocate_exact_size(vec2((ui.available_width() - 6.0).max(60.0), HEIGHT), Sense::click());
        if r.hovered() {
            ui.painter().rect_filled(rect, 5.0, look().raised);
        }
        let painter = ui.painter_at(rect);
        let font = FontId::proportional(13.0);
        let mut left = rect.left() + 10.0;
        let mut right = rect.right() - 10.0;
        let say = |x: f32, text: String, shade: Color32, align: egui::Align2| painter.text(pos2(x, rect.center().y), align, text, font.clone(), shade).width() + 12.0;
        const LEFT: egui::Align2 = egui::Align2::LEFT_CENTER;
        if s.total == 0 {
            say(left, t!("Starting…").into(), look().dim, LEFT);
        } else {
            let so_far = if self.busy() { tf!("{} of {}", s.number, s.total) } else { tf!("Application in use: {} · {} of {}", s.suite, s.number, s.total) };
            left += say(left, so_far, look().text, LEFT);
            if s.failed > 0 {
                right -= say(right, plan_ui::count(s.failed, t!("failure"), t!("failures")), look().bad, egui::Align2::RIGHT_CENTER);
            }
            // With room, also the name of the test.
            if right - left > 420.0 {
                left += say(left, short(&s.test, 34), look().dim, LEFT);
            }
            if right - left > 30.0 {
                let bar = Rect::from_min_max(pos2(left, rect.center().y - 3.0), pos2(right, rect.center().y + 3.0));
                painter.rect_filled(bar, 3.0, look().line);
                // The failed ones after those that went well.
                for (n, shade) in [(s.passed + s.failed, look().bad), (s.passed, look().good)] {
                    let end = bar.left() + bar.width() * (n as f32 / s.total as f32).min(1.0);
                    painter.rect_filled(Rect::from_min_max(bar.min, pos2(end, bar.bottom())), 3.0, shade);
                }
            }
        }
        if r.on_hover_text(t!("Show or hide the run")).clicked() {
            self.running.shown = !self.running.shown;
        }
    }

    // ---- the right and the middle ----

    /// From the right to the left.
    fn panel_buttons(&mut self, ui: &mut Ui) {
        let suite = self.session.suite.is_some();
        let (symbol, name) = if self.is_light() { (icon::MOON, t!("Dark theme")) } else { (icon::SUN, t!("Light theme")) };
        if theme::tool(ui, symbol, name, "", true) {
            self.recent.light = Some(!self.is_light());
            self.recent.save();
        }
        if theme::tool_with_count(ui, icon::ACTIVITY, t!("Run¦noun"), t!("Run: follow the one in progress"), "", true, self.running.shown, (0, look().text)) {
            self.running.shown = !self.running.shown;
        }
        let n = self.health.errors();
        let said = match n {
            None => t!("Problems: looking…").to_string(),
            Some(0) => t!("Problems: none in what the suite runs").into(),
            Some(n) => tf!("{} in what the suite runs", plan_ui::count(n, t!("problem"), t!("problems"))),
        };
        if theme::tool_with_count(ui, icon::WARNING, t!("Problems"), if suite { &said } else { t!("Problems of the suite") }, "", suite, self.health.shown, (n.unwrap_or(0), look().warn)) {
            self.toggle_health();
        }
    }

    /// It looks like the box that it opens.
    fn find_button(&mut self, ui: &mut Ui) {
        let room = ui.available_width() - 6.0;
        let width = if room > 260.0 { room.clamp(240.0, 440.0) } else { 34.0 };
        // In the middle of what is left.
        ui.add_space(((room - width) / 2.0).max(0.0));
        let (rect, r) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::click());
        paint_box(ui, rect, &r);
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", t!("Go to").to_string())), rect));
        if r.on_hover_text(t!("Go to a project, test, script, table, routine or object · Ctrl+P")).clicked() {
            self.open_finder();
        }
    }
}

fn paint_box(ui: &Ui, rect: Rect, r: &Response) {
    let p = ui.painter_at(rect);
    p.rect(rect, 5.0, look().back, Stroke::new(1.0, if r.hovered() { look().accent } else { look().line }), egui::StrokeKind::Inside);
    if rect.width() < 100.0 {
        theme::paint_symbol(&p, rect.center(), icon::SEARCH, 13.0, look().dim);
        return;
    }
    theme::paint_symbol(&p, pos2(rect.left() + 16.0, rect.center().y), icon::SEARCH, 12.0, look().dim);
    p.text(pos2(rect.left() + 32.0, rect.center().y), egui::Align2::LEFT_CENTER, t!("Go to a test, script, object…"), FontId::proportional(13.0), look().dim);
    p.text(pos2(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, "Ctrl+P", FontId::proportional(11.5), look().faint);
}
