//! Tabs of what is open, and going back to where one was.

use super::lists_ui::Identity;
use super::*;
use eframe::egui::{Rect, Sense, Stroke, pos2, vec2};

/// How something was being seen.
#[derive(Clone, Default)]
pub(super) struct View {
    step: Option<Vec<usize>>,
    folded: HashSet<Vec<usize>>,
    search: String,
    /// Place of the cursor and what was looked for in a script.
    cursor: usize,
    find: String,
    /// Lines of a script that are folded.
    folds: Vec<usize>,
    cell: (usize, usize),
    /// Test and line of a log.
    log: (Option<usize>, Option<usize>),
    side: super::declared_ui::Side,
}

#[derive(Clone)]
pub(super) struct Tab {
    /// The file is what makes a tab different from another; the same test may be several times in the lists.
    file: PathBuf,
    /// Its place in the tree.
    place: Identity,
    /// It is one of the files of its list, and not the list.
    feature: bool,
    name: String,
    /// To open it again another time; empty when it is not.
    saved: String,
    icon: &'static str,
    /// One that is not fixed gives its place to the next thing that is looked at.
    pub fixed: bool,
    view: View,
}

#[derive(Default)]
pub(super) struct Tabs {
    pub list: Vec<Tab>,
    back: Vec<Tab>,
    forward: Vec<Tab>,
    /// The current one has to be brought into view.
    follow: bool,
    /// Room that the bar had: with another one, the current tab may be out of it.
    width: f32,
}

enum Do {
    Show(usize),
    Fix(usize),
    Close(usize),
    CloseOthers(usize),
    CloseAll,
    /// Its file, in the folder where it is.
    Folder(usize),
    Back,
    Forward,
}

/// What the tab of the open program has instead of a file.
const LIVE: &str = "inspector";

/// Places to go back to that are kept.
const MOST: usize = 100;

impl Studio {
    /// File shown in the middle.
    fn shown_file(&self) -> Option<PathBuf> {
        let file = self.script.as_ref().map(|v| &v.file).or(self.table.as_ref().map(|v| &v.file)).or(self.test.as_ref().map(|t| &t.0));
        if self.chosen == Some(Chosen::Live) {
            return Some(LIVE.into());
        }
        let project = |p: &usize| self.session.suite.as_ref()?.projects.get(*p);
        if let Some(f) = self.feature_seen() {
            return Some(file_id(&f));
        }
        file.or_else(|| match self.chosen.as_ref()? {
            Chosen::Suite => Some(&self.session.suite.as_ref()?.path),
            Chosen::Project(p) | Chosen::Item(p, _) => Some(&project(p)?.path),
            Chosen::Extra(p, e) => Some(&project(p)?.extras.get(*e)?.path),
            Chosen::Log(folder) => Some(folder),
            Chosen::Map(p) => project(p)?.maps.last(),
            _ => None,
        }).map(|f| file_id(f))
    }

    fn current_tab(&self) -> Option<usize> {
        let file = self.shown_file()?;
        self.tabs.list.iter().position(|t| t.file == file)
    }

    /// Whether there is a tab of the inspector, seen or not.
    pub(super) fn inspector_open(&self) -> bool {
        self.tabs.list.iter().any(|t| matches!(t.place, Identity::Map(_) | Identity::Live))
    }

    /// The test that is being seen or, from the inspector, the one that was before: its file and its project.
    pub(super) fn beside(&self) -> Option<(PathBuf, usize)> {
        if self.test.is_some() || !matches!(self.chosen, Some(Chosen::Map(_) | Chosen::Live)) {
            return self.test.clone();
        }
        let file = self.inspecting.beside.as_ref()?;
        match self.place_of(self.tabs.list.iter().find(|t| t.file == *file)?)? {
            Chosen::Keyword(p, i) => Some((self.session.suite.as_ref()?.projects.get(p)?.keywords.get(i)?.path.clone(), p)),
            _ => None,
        }
    }

    /// Does something in the test that was being seen before the inspector, where it was, and leaves its tab with the result.
    pub(super) fn on_test<R>(&mut self, what: impl FnOnce(&mut Self) -> R) -> R {
        let Some(test) = self.beside().filter(|_| self.test.is_none()) else { return what(self) };
        let id = file_id(&test.0);
        let Some(i) = self.tabs.list.iter().position(|t| t.file == id) else { return what(self) };
        let view = &mut self.tabs.list[i].view;
        (self.test, self.step, self.folded) = (Some(test), view.step.take(), std::mem::take(&mut view.folded));
        let out = what(self);
        let (step, folded) = (self.step.take(), std::mem::take(&mut self.folded));
        (self.test, self.anchor) = (None, None);
        if let Some(t) = self.tabs.list.iter_mut().find(|t| t.file == id) {
            (t.view.step, t.view.folded) = (step, folded);
        }
        out
    }

    pub(super) fn has_tab(&self) -> bool {
        self.current_tab().is_some()
    }

    fn view(&self) -> View {
        View {
            step: self.step.clone(),
            folded: self.folded.clone(),
            search: self.search.clone(),
            cursor: self.script.as_ref().map_or(0, |v| v.cursor),
            find: self.script.as_ref().map(|v| v.find.clone()).unwrap_or_default(),
            folds: self.script.as_ref().map(|v| v.folded.clone()).unwrap_or_default(),
            cell: self.table.as_ref().map_or((0, 0), |v| v.cell),
            log: self.log.as_ref().map_or((None, None), |v| (v.test, v.line)),
            side: self.side,
        }
    }

    fn see_as(&mut self, view: View) {
        // What has changed meanwhile may not have it any more.
        let test = self.test.as_ref().and_then(|(f, _)| self.session.test(f));
        self.step = view.step.filter(|p| test.is_some_and(|t| t.step(p).is_some()));
        self.follow = self.step.is_some();
        self.folded = view.folded;
        self.side = view.side;
        // Coming back to a tab leaves it as it was.
        self.follow &= self.side == super::declared_ui::Side::Steps;
        self.search = view.search;
        if let Some(v) = &mut self.script {
            v.find = view.find;
            v.folded = view.folds;
            v.look();
            v.go = (0..=view.cursor.min(v.text.len())).rev().find(|i| v.text.is_char_boundary(*i)).filter(|i| *i > 0);
        }
        if let Some(v) = &mut self.table {
            v.cell = view.cell;
        }
        if let (Some(v), Some(Chosen::Log(_))) = (&mut self.log, &self.chosen) {
            v.see(view.log.0, view.log.1);
        }
    }

    /// Before showing something else: keeps how this one is seen, and gives it to be able to come back.
    pub(super) fn leave(&mut self) -> Option<Tab> {
        let i = self.current_tab()?;
        self.tabs.list[i].view = self.view();
        Some(self.tabs.list[i].clone())
    }

    /// After showing something: its tab, that may be there already. `from` is what was being seen.
    pub(super) fn arrive(&mut self, from: Option<Tab>) {
        let file = self.shown_file();
        if let Some(f) = from.filter(|f| Some(&f.file) != file.as_ref()) {
            self.tabs.back.push(f);
            if self.tabs.back.len() > MOST {
                self.tabs.back.remove(0);
            }
            self.tabs.forward.clear();
        }
        self.tabs.follow = true;
        let (Some(file), Some(place)) = (file, self.chosen_identity()) else { return };
        let Some((name, saved, icon)) = self.tab_look() else { return };
        if let Some(t) = self.tabs.list.iter_mut().find(|t| t.file == file) {
            (t.place, t.name) = (place, name);
            let view = t.view.clone();
            self.see_as(view);
        } else {
            // The inspector works with the test that was being seen: it does not take its place.
            let own = matches!(place, Identity::Map(_) | Identity::Live);
            let tab = Tab { feature: self.feature_seen().is_some(), file, place, name, saved, icon, fixed: own, view: View::default() };
            let session = &self.session;
            match self.tabs.list.iter().position(|t| !own && !t.fixed && !session.is_modified(&t.file)) {
                Some(i) => self.tabs.list[i] = tab,
                None => self.tabs.list.push(tab),
            }
        }
        self.note_tabs();
    }

    /// What is being seen goes on having its tab when the log of a run is opened. The one of another run gives its place to it.
    pub(super) fn keep_tab(&mut self) {
        if !matches!(self.chosen, Some(Chosen::Log(_))) && let Some(i) = self.current_tab() {
            self.tabs.list[i].fixed = true;
        }
    }

    fn tab_look(&self) -> Option<(String, String, &'static str)> {
        let project = |p: &usize| self.session.suite.as_ref()?.projects.get(*p);
        let (name, icon) = match self.chosen.as_ref()? {
            Chosen::Suite => (self.session.suite.as_ref()?.name.clone(), icon::SUITE),
            Chosen::Project(p) | Chosen::Item(p, _) => (project(p)?.name.clone(), icon::PROJECT),
            Chosen::Keyword(p, i) => (project(p)?.keywords.get(*i)?.name.clone(), icon::TEST),
            Chosen::Part(p, ListKind::Scripts, i) => (project(p)?.scripts.get(*i)?.name.clone(), icon::CODE),
            Chosen::Part(p, kind, i) => (project(p)?.files(*kind).get(*i)?.name.clone(), icon::TABLE),
            Chosen::Extra(..) if self.feature_seen().is_some() => (name_of(&self.feature_seen()?), icon::LIST),
            Chosen::Extra(p, e) => {
                let (name, icon) = plan_ui::extra_name(project(p)?.extras.get(*e)?.kind);
                (name.to_string(), icon)
            }
            Chosen::Log(folder) => (self.log_name(folder), icon::REPORT),
            Chosen::Map(p) => (name_of(project(p)?.maps.last()?), icon::CONTROL),
            Chosen::Live => (t!("Object inspector").into(), icon::POINTER),
        };
        // The scripts end in a point, as the routines begin; `@` is for what runs.
        let saved = match self.chosen.as_ref()? {
            Chosen::Suite => "@".into(),
            // The next time it will be an old one.
            Chosen::Log(_) | Chosen::Live => String::new(),
            Chosen::Project(_) | Chosen::Item(..) => format!("@{name}"),
            Chosen::Part(_, ListKind::Scripts, _) => format!("{name}."),
            Chosen::Extra(p, _) if self.feature_seen().is_some() => format!("@{}/Scenarios/{name}", project(p)?.name),
            Chosen::Extra(p, _) | Chosen::Map(p) => format!("@{}/{name}", project(p)?.name),
            _ => name.clone(),
        };
        Some((name, saved, icon))
    }

    /// Where a tab is now in the tree: a test taken out of the list may still be in the project.
    fn place_of(&self, tab: &Tab) -> Option<Chosen> {
        if tab.feature {
            let Chosen::Extra(p, e) = self.chosen_at(&tab.place)? else { return None };
            let there = self.projects()[p].extras[e].entries.iter().any(|x| x.file.as_ref().is_some_and(|f| file_id(f) == tab.file));
            return there.then_some(Chosen::Extra(p, e));
        }
        self.chosen_at(&tab.place).or_else(|| {
            let projects = self.session.suite.iter().flat_map(|s| &s.projects).enumerate();
            projects.into_iter().find_map(|(p, x)| Some(Chosen::Keyword(p, x.keywords.iter().position(|k| file_id(&k.path) == tab.file)?)))
        })
    }

    /// Without the tabs of what is no longer in the suite.
    pub(super) fn prune_tabs(&mut self) {
        let mut list = std::mem::take(&mut self.tabs.list);
        list.retain(|t| self.place_of(t).is_some());
        self.tabs.list = list;
    }

    /// Without the tabs of the logs that are no longer there, also when one of them is being seen.
    pub(super) fn close_logs(&mut self) {
        let gone = |t: &Tab| matches!(&t.place, Identity::Log(f) if !f.exists());
        self.tabs.back.retain(|t| !gone(t));
        self.tabs.forward.retain(|t| !gone(t));
        while let Some(i) = self.tabs.list.iter().position(gone) {
            let before = self.tabs.list.len();
            self.close_tab(i);
            if self.tabs.list.len() == before {
                break;
            }
        }
        // Closing the one that was seen goes to the others, and leaves it behind.
        self.tabs.back.retain(|t| !gone(t));
    }

    /// A file has another name now: its tab is still the same.
    pub(super) fn move_tab(&mut self, old: &Path, new: &Path) {
        let (old, new_id) = (file_id(old), file_id(new));
        for t in self.tabs.list.iter_mut().chain(&mut self.tabs.back).chain(&mut self.tabs.forward).filter(|t| t.file == old) {
            (t.file, t.name) = (new_id.clone(), name_of(new));
            t.saved = if t.saved.ends_with('.') { format!("{}.", t.name) } else { t.name.clone() };
            if let Identity::Keyword(_, f) | Identity::Part(_, _, f) = &mut t.place {
                f.clone_from(&new_id);
            }
        }
    }

    pub(super) fn show_tab(&mut self, i: usize) {
        if let Some((c, file)) = self.tabs.list.get(i).and_then(|t| Some((self.place_of(t)?, t.feature.then(|| t.file.clone())))) {
            self.head_for(&c, file.as_deref());
            self.choose(c);
        }
    }

    /// The tab of a file, if there is one that is not being seen. Its view is of before the change.
    pub(super) fn show_changed(&mut self, file: &Path) {
        let file = file_id(file);
        if self.shown_file().as_ref() == Some(&file) {
            return;
        }
        if let Some(i) = self.tabs.list.iter().position(|t| t.file == file) {
            self.tabs.list[i].view.folded.clear();
            self.show_tab(i);
        }
    }

    pub(super) fn fix_tab(&mut self) {
        if let Some(i) = self.current_tab() {
            self.tabs.list[i].fixed = true;
        }
    }

    pub(super) fn next_tab(&mut self, by: isize) {
        let n = self.tabs.list.len() as isize;
        if n > 0 {
            // From what has no tab, the first one or the last one.
            let from = self.current_tab().map_or(if by > 0 { -1 } else { n }, |i| i as isize);
            self.show_tab((from + by).rem_euclid(n) as usize);
        }
    }

    pub(super) fn close_current_tab(&mut self) {
        if let Some(i) = self.current_tab() {
            self.close_tab(i);
        }
    }

    /// The changes are not lost: they are of the suite, and are saved with the others.
    fn close_tab(&mut self, i: usize) {
        if !self.set_aside() {
            return;
        }
        if self.current_tab() != Some(i) {
            self.tabs.list.remove(i);
        } else {
            let from = self.leave();
            self.tabs.list.remove(i);
            match self.tabs.list.len() {
                0 => self.show_nothing(),
                n => {
                    let to = self.tabs.list[i.min(n - 1)].clone();
                    if let Some(c) = self.place_of(&to) {
                        self.head_for(&c, to.feature.then_some(&to.file));
                        self.put(c);
                        self.land();
                    }
                }
            }
            self.arrive(from);
        }
        self.note_tabs();
    }

    fn show_nothing(&mut self) {
        (self.script, self.table, self.chosen) = (None, None, None);
        self.show(None);
    }

    pub(super) fn can_travel(&self, back: bool) -> bool {
        !if back { &self.tabs.back } else { &self.tabs.forward }.is_empty()
    }

    /// To where one was before, or again to where one came back from.
    pub(super) fn go_back(&mut self, back: bool) {
        if !self.can_travel(back) || !self.set_aside() {
            return;
        }
        let from = self.leave();
        while let Some(to) = if back { self.tabs.back.pop() } else { self.tabs.forward.pop() } {
            // It may have been removed.
            let Some(place) = self.place_of(&to) else { continue };
            self.head_for(&place, to.feature.then_some(&to.file));
            self.put(place);
            self.land();
            self.arrive(None);
            self.see_as(to.view);
            break;
        }
        if let Some(f) = from {
            if back { self.tabs.forward.push(f) } else { self.tabs.back.push(f) }
        }
    }

    /// For the next time that the suite is opened.
    fn note_tabs(&mut self) {
        self.recent.tabs = self.tabs.list.iter().filter(|t| t.fixed && !t.saved.is_empty()).map(|t| t.saved.clone()).collect();
        self.recent.test = self.current_tab().map(|i| self.tabs.list[i].saved.clone()).filter(|s| !s.is_empty());
    }

    /// Opens again the tabs of another time.
    pub(super) fn reopen(&mut self, names: &[String], current: Option<&str>) {
        for n in names {
            self.go_to(n, None);
            self.fix_tab();
        }
        if let Some(n) = current {
            self.go_to(n, None);
        }
        // Some may have been removed since then, and nobody has gone anywhere yet.
        self.message = None;
        (self.tabs.back, self.tabs.forward) = (vec![], vec![]);
        self.note_tabs();
    }

    pub(super) fn tab_bar(&mut self, ui: &mut Ui) {
        let mut done = None;
        let current = self.current_tab();
        let mut changed = false;
        for t in &mut self.tabs.list {
            let fix = !t.fixed && self.session.is_modified(&t.file);
            t.fixed |= fix;
            changed |= fix;
        }
        if changed {
            self.note_tabs();
        }
        let width = std::mem::replace(&mut self.tabs.width, ui.available_width());
        let follow = std::mem::take(&mut self.tabs.follow) || width != self.tabs.width;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (symbol, name, keys, back) in [(icon::LEFT, t!("Back"), "Ctrl+Alt+←", true), (icon::RIGHT, t!("Forward"), "Ctrl+Alt+→", false)] {
                if theme::tool(ui, symbol, name, keys, self.can_travel(back)) {
                    done = Some(if back { Do::Back } else { Do::Forward });
                }
            }
            ui.add_space(4.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.tabs.list.len() > 1 {
                    ui.menu_button(theme::symbol(icon::MORE, 11.0, look().dim), |ui| {
                        for (i, t) in self.tabs.list.iter().enumerate() {
                            if ui.selectable_label(Some(i) == current, &t.name).clicked() {
                                done = Some(Do::Show(i));
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button(t!("Close all")).clicked() {
                            done = Some(Do::CloseAll);
                            ui.close();
                        }
                    }).response.on_hover_text(t!("Everything that is open"));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ScrollArea::horizontal().id_salt("tabs").auto_shrink([false, true]).scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, t) in self.tabs.list.iter().enumerate() {
                                let (r, what) = tab(ui, i, t, Some(i) == current, self.session.is_modified(&t.file));
                                if follow && Some(i) == current {
                                    r.scroll_to_me(None);
                                }
                                done = what.or(done.take());
                            }
                        });
                    });
                });
            });
        });
        match done {
            None => {}
            Some(Do::Show(i)) => self.show_tab(i),
            Some(Do::Fix(i)) => {
                self.tabs.list[i].fixed = true;
                self.note_tabs();
            }
            Some(Do::Close(i)) => self.close_tab(i),
            Some(Do::Folder(i)) => run_ui::show_in_folder(&self.tabs.list[i].file),
            Some(Do::CloseOthers(i)) => {
                self.show_tab(i);
                if self.current_tab() == Some(i) {
                    let one = self.tabs.list.swap_remove(i);
                    self.tabs.list = vec![one];
                    self.note_tabs();
                }
            }
            Some(Do::CloseAll) => {
                if self.set_aside() {
                    let from = self.leave();
                    self.tabs.list.clear();
                    self.show_nothing();
                    self.arrive(from);
                    self.note_tabs();
                }
            }
            Some(Do::Back) => self.go_back(true),
            Some(Do::Forward) => self.go_back(false),
        }
    }
}

const HEIGHT: f32 = 30.0;

/// Colour of what a tab has.
fn shade(symbol: &str) -> Color32 {
    match symbol {
        icon::SUITE | icon::TEST => look().accent,
        icon::PROJECT => look().warn,
        icon::CODE => look().violet,
        icon::TABLE => look().good,
        _ => look().dim,
    }
}

/// Paints a tab and says what has been asked for with it.
fn tab(ui: &mut Ui, i: usize, t: &Tab, current: bool, modified: bool) -> (egui::Response, Option<Do>) {
    let mut line = Line::default();
    line.plain(&t.name, if current { look().strong } else { look().dim });
    line.0.sections.iter_mut().for_each(|s| s.format.italics = !t.fixed);
    line.0.wrap = egui::text::TextWrapping { max_width: 170.0, max_rows: 1, break_anywhere: true, ..Default::default() };
    let text = ui.painter().layout_job(line.0);
    let (rect, r) = ui.allocate_exact_size(vec2(text.size().x + 62.0, HEIGHT), Sense::click());
    let cross = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), vec2(18.0, 18.0));
    let close = ui.interact(cross, r.id.with("close"), Sense::click());
    let over = r.hovered() || close.hovered();
    let painter = ui.painter_at(rect);
    if current || over {
        painter.rect_filled(rect, 0.0, if current { look().back } else { look().hover });
    }
    if current {
        painter.hline(rect.x_range(), rect.top() + 1.0, Stroke::new(2.0, look().accent));
    }
    painter.vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, look().line));
    theme::paint_symbol(&painter, pos2(rect.left() + 17.0, rect.center().y), t.icon, 13.0, if current { shade(t.icon) } else { look().dim });
    painter.galley(pos2(rect.left() + 30.0, rect.center().y - text.size().y / 2.0), text, look().text);
    if close.hovered() {
        painter.rect_filled(cross, 4.0, look().raised);
    }
    if over || current && !modified {
        theme::paint_symbol(&painter, cross.center(), icon::CLOSE, 9.0, if close.hovered() { look().strong } else { look().dim });
    } else if modified {
        painter.circle_filled(cross.center(), 4.0, look().accent);
    }
    let mut done = None;
    if close.clicked() || r.middle_clicked() {
        done = Some(Do::Close(i));
    } else if r.double_clicked() {
        done = Some(Do::Fix(i));
    } else if r.clicked() {
        done = Some(Do::Show(i));
    }
    close.on_hover_text(t!("Close · Ctrl+W"));
    r.context_menu(|ui| {
        for (name, keys, what, on) in [(t!("Close¦button"), "Ctrl+W", Do::Close(i), true), (t!("Close the others"), "", Do::CloseOthers(i), true), (t!("Close all"), "", Do::CloseAll, true), (t!("Keep open"), t!("Double click"), Do::Fix(i), !t.fixed), (t!("See its folder"), "", Do::Folder(i), t.file.is_file())] {
            if ui.add_enabled(on, Button::new(name).shortcut_text(keys)).clicked() {
                done = Some(what);
                ui.close();
            }
        }
    });
    let hint = if t.place == Identity::Live { t!("The controls that there are now in the application").into() } else if t.fixed { t.file.display().to_string() } else { tf!("{}\nIn italics: the next thing opened takes its place. Double-click to keep it open", t.file.display()) };
    (r.on_hover_text(hint), done)
}

#[cfg(test)]
impl Studio {
    /// Names of the tabs: `*` the current one, `~` the one that gives its place.
    pub(super) fn tabs_for_tests(&self) -> Vec<String> {
        self.tabs.list.iter().enumerate().map(|(i, t)| format!("{}{}{}", if self.current_tab() == Some(i) { "*" } else { "" }, if t.fixed { "" } else { "~" }, t.name)).collect()
    }
}
