//! Editing steps in the window: selection, menus, dragging, and the lists of objects, tests and routines.

use super::*;
use openguitest_studio::health;
use eframe::egui::{Event, Rect, vec2};

/// What can be done with the selected steps, or next to them.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Action {
    /// Runs the test of the step.
    Run,
    /// Only from the chosen step, or only the chosen ones (`true`), in the program that is open.
    Part(bool),
    /// A run stops there, or not any more.
    Stop,
    /// Choose what to add.
    Pick,
    Add(&'static str),
    AddTest,
    AddRoutine,
    Duplicate,
    Copy,
    Cut,
    Paste,
    Remove,
    Disable(bool),
    Up,
    Down,
    /// Into the step above.
    Into,
    /// Out of the step they are in.
    Out,
    /// Inside a new group.
    Group,
    /// Inside another new step, by its identifier.
    Wrap(&'static str),
    /// The group goes, and what it has stays.
    Ungroup,
    /// With the object of the step.
    Object(See),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum See {
    /// Points at it on the screen.
    Light,
    CopyName,
    InMap,
    InProgram,
}

/// Steps that have others inside.
pub(super) fn contains(kind: &Kind) -> bool {
    openguitest_studio::edit::holds(kind)
}

/// The steps that can be added: identifier, name, what it does and how it is added. The operations of an object, that are chosen in the step, go
/// after all of them, for who looks for one by its name.
pub(super) fn addable() -> Vec<(&'static str, &'static str, &'static str, Action)> {
    let action = |id| match id { "test" => Action::AddTest, "routine" => Action::AddRoutine, _ => Action::Add(id) };
    steps::KINDS.iter().map(|(id, name, does)| (*id, *name, t!(does), action(*id))).chain(steps::methods().map(|o| ("operation", steps::named(o), t!(o.2), Action::Add(o.0)))).collect()
}

/// Of those, the ones that have these words. Without any, only the kinds of step.
pub(super) fn offered(search: &str) -> Vec<(&'static str, &'static str, &'static str, Action)> {
    let words: Vec<String> = folded(search).split_whitespace().map(Into::into).collect();
    let fits = |t: String| words.iter().all(|w| t.contains(w.as_str()));
    addable().into_iter().filter(|(id, name, does, _)| if words.is_empty() { *id != "operation" } else { fits(folded(&format!("{name} {does}"))) }).collect()
}

/// The process of a program, by its file.
fn name_of_program(file: &str) -> String {
    let name = file.rsplit(['\\', '/']).next().unwrap_or("");
    name.rsplit_once('.').map_or(name, |n| n.0).into()
}

/// Name of a part of the form of a step.
fn section(ui: &mut Ui, name: &str) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).font(FontId::new(13.0, theme::bold())).color(look().accent));
        let rect = ui.available_rect_before_wrap();
        ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1.0, look().line));
    });
    ui.add_space(4.0);
}

/// Icon and colour of one of `addable`, as those of its steps.
pub(super) fn kind_look(id: &str) -> (&'static str, Color32) {
    match id {
        "click" | "operation" => (icon::MOUSE, color(Category::Action)),
        "menu" => (icon::LIST, color(Category::Action)),
        "call" => (icon::CODE, color(Category::Action)),
        "close-process" => (icon::STOP, color(Category::Action)),
        "run-app" => (icon::PLAY, color(Category::Action)),
        "image" => (icon::PICTURE, color(Category::Action)),
        "test" => (icon::TEST, color(Category::Call)),
        "run-tags" => (icon::TEST, color(Category::Call)),
        "routine" | "code" => (icon::CODE, color(Category::Call)),
        "check-property" | "compare" => (icon::DONE, color(Category::Check)),
        "check-table" => (icon::TABLE, color(Category::Check)),
        "check-picture" => (icon::PICTURE, color(Category::Check)),
        "check-db" => (icon::TABLE, color(Category::Check)),
        "check-file" | "check-xml" | "check-pdf" | "compare-files" => (icon::PAGE, color(Category::Check)),
        "check-excel" => (icon::TABLE, color(Category::Check)),
        "compare-pictures" => (icon::PICTURE, color(Category::Check)),
        "counter-check" => (icon::TIMER, color(Category::Check)),
        "find-object" => (icon::SEARCH, color(Category::Action)),
        "label" => (icon::TAG, color(Category::Flow)),
        "go-to" => (icon::RIGHT, color(Category::Flow)),
        "group-time" => (icon::TIMER, color(Category::Flow)),
        "load-file" | "save-file" | "pdf-text" => (icon::PAGE, color(Category::Data)),
        "request" => (icon::OUT, color(Category::Data)),
        "excel-read" | "excel-write" | "excel-row" => (icon::TABLE, color(Category::Data)),
        "screenshot" => (icon::PICTURE, look().dim),
        "try" | "catch" | "finally" => (icon::SHIELD, color(Category::Flow)),
        "if" | "if-object" | "else" => (icon::QUESTION, color(Category::Flow)),
        "while" | "for" | "data-loop" => (icon::REPEAT, color(Category::Flow)),
        "stop" | "return" => (icon::STOP, color(Category::Flow)),
        "set-variable" => (icon::TAG, color(Category::Data)),
        "delay" | "counter-start" | "counter-value" => (icon::TIMER, color(Category::Data)),
        "message" | "log-attributes" | "push-indicator" | "pop-indicator" => (icon::INFO, look().dim),
        "group" => (icon::GROUP, look().accent),
        "open-folder" | "close-folder" => (icon::FOLDER, look().dim),
        _ => (icon::COMMENT, look().dim),
    }
}

/// The steps that others can be put inside of, with the chosen ones.
pub(super) const WRAPPERS: [&str; 7] = ["if", "if-object", "while", "for", "data-loop", "try", "group-time"];

/// `object`, whether the step has one. `change`, when the test can be changed: whether the step is disabled, and whether there is
/// something to paste.
pub(super) fn step_menu(ui: &mut Ui, object: bool, change: Option<(bool, bool, bool)>) -> Option<Action> {
    let mut out = None;
    if object {
        for (symbol, name, hint, see) in [
            (icon::LIGHT, t!("Highlight on the screen"), t!("Points out where the control is, with the application open"), See::Light),
            (icon::COPY, t!("Copy the full name"), "", See::CopyName),
            (icon::CONTROL, t!("See in the name mapping"), t!("How it is recognised and where it is used"), See::InMap),
            (icon::POINTER, t!("See in the open application"), t!("Its properties and methods, with the values of now"), See::InProgram),
        ] {
            let r = ui.add(theme::button(symbol, name));
            if if hint.is_empty() { r } else { r.on_hover_text(hint) }.clicked() {
                out = Some(Action::Object(see));
                ui.close();
            }
        }
    }
    if object {
        ui.separator();
    }
    if ui.add(Button::new(t!("Set or remove a breakpoint")).shortcut_text("F9")).on_hover_text(t!("The run stops before this step")).clicked() {
        out = Some(Action::Stop);
        ui.close();
    }
    let Some((disabled, copied, group)) = change else { return out };
    ui.separator();
    if ui.add(Button::new(t!("Add below…")).shortcut_text(t!("Insert"))).clicked() {
        out = Some(Action::Pick);
        ui.close();
    }
    if ui.add(Button::new(t!("Run this test")).shortcut_text("F5")).clicked() {
        out = Some(Action::Run);
        ui.close();
    }
    for (name, keys, only) in run_ui::PARTS {
        if ui.add(Button::new(tf!("Run {}", t!(name).to_lowercase())).shortcut_text(t!(keys))).on_hover_text(t!("With the application already open and at the right point")).clicked() {
            out = Some(Action::Part(only));
            ui.close();
        }
    }
    ui.separator();
    for (name, keys, action, on) in [
        (t!("Copy"), "Ctrl+C", Action::Copy, true),
        (t!("Cut"), "Ctrl+X", Action::Cut, true),
        (t!("Paste below"), "Ctrl+V", Action::Paste, copied),
        (t!("Duplicate"), "Ctrl+D", Action::Duplicate, true),
        (if disabled { t!("Enable") } else { t!("Disable") }, "Ctrl+E", Action::Disable(!disabled), true),
        (t!("Put inside the step above"), "Alt+→", Action::Into, true),
        (t!("Take out"), "Alt+←", Action::Out, true),
        (t!("Group¦verb"), "Ctrl+G", Action::Group, true),
        (t!("Undo the group"), t!("Ctrl+Shift+G"), Action::Ungroup, group),
        (t!("Delete"), t!("Del"), Action::Remove, true),
    ] {
        let grouping = matches!(action, Action::Group);
        if ui.add_enabled(on, Button::new(name).shortcut_text(keys)).clicked() {
            out = Some(action);
            ui.close();
        }
        if grouping {
            ui.menu_button(t!("Put inside of a new one"), |ui| {
                for id in WRAPPERS {
                    let Some((_, name, about)) = steps::KINDS.iter().find(|k| k.0 == id) else { continue };
                    if ui.button(*name).on_hover_text(t!(about)).clicked() {
                        out = Some(Action::Wrap(id));
                        ui.close();
                    }
                }
            });
        }
    }
    out
}

/// A place in a list of paths after steps come (`by` > 0) or go (`by` < 0) at `at`.
fn shifted(path: &[usize], parent: &[usize], at: usize, by: isize) -> Vec<usize> {
    let mut out = path.to_vec();
    if path.len() > parent.len() && path.starts_with(parent) && path[parent.len()] >= at {
        out[parent.len()] = path[parent.len()].saturating_add_signed(by);
    }
    out
}

impl Studio {
    /// The selected steps: `step`, and up to `anchor` when there are several.
    pub(super) fn selection(&self) -> Option<Steps> {
        let mut out = Steps::one(self.step.as_ref()?)?;
        if let Some(a) = self.anchor {
            out.range = out.range.start.min(a)..out.range.end.max(a + 1);
        }
        Some(out)
    }

    fn select(&mut self, steps: &Steps) {
        self.step = Some([&steps.parent[..], &[steps.range.start]].concat());
        self.anchor = (steps.range.len() > 1).then_some(steps.range.end - 1);
        self.follow = true;
    }

    fn siblings(&self, file: &Path, parent: &[usize]) -> usize {
        self.session.test(file).map_or(0, |t| if parent.is_empty() { t.steps.len() } else { t.step(parent).map_or(0, |s| s.children.len()) })
    }

    /// Right below the selection, as it is seen: inside a step that has others, unless it is folded.
    fn below(&self, file: &Path, beside: bool) -> (Vec<usize>, usize) {
        let Some(s) = self.selection() else { return (vec![], self.siblings(file, &[])) };
        let path = [&s.parent[..], &[s.range.end - 1]].concat();
        let open = s.range.len() == 1 && !self.folded.contains(&path);
        if !beside && open && self.session.test(file).and_then(|t| t.step(&path)).is_some_and(|s| contains(&s.kind)) {
            return (path, 0);
        }
        (s.parent, s.range.end)
    }

    pub(super) fn insert(&mut self, file: &Path, text: &str, beside: bool) -> Result<(), String> {
        let (parent, index) = self.drop_at.take().unwrap_or_else(|| self.below(file, beside));
        let now = self.session.insert_steps(file, &parent, index, text)?;
        for d in &mut self.drafts {
            if let Place::Step(f, path, _) = &mut d.place && f == file {
                *path = shifted(path, &parent, index, now.range.len() as isize);
            }
        }
        self.folded = self.folded.iter().map(|f| shifted(f, &parent, index, now.range.len() as isize)).collect();
        self.search.clear();
        self.select(&now);
        self.stand_out(file, now.range.clone().map(|i| [&now.parent[..], &[i]].concat()).collect());
        let first = [&now.parent[..], &[now.range.start]].concat();
        if let Some(id) = self.session.test(file).and_then(|t| t.step(&first)).and_then(|s| steps::kind_of(&s.kind)) {
            self.recent.use_operation(id);
        }
        Ok(())
    }

    pub(super) fn remove(&mut self, file: &Path, steps: &Steps) -> Result<(), String> {
        self.session.remove_steps(file, steps)?;
        self.folded = self.folded.iter().filter(|f| !steps.contain(f)).map(|f| shifted(f, &steps.parent, steps.range.end, -(steps.range.len() as isize))).collect();
        // The one that takes its place, or the last one, or the parent.
        let left = self.siblings(file, &steps.parent);
        self.anchor = None;
        self.step = match left {
            0 => Some(steps.parent.clone()).filter(|p| !p.is_empty()),
            n => Some([&steps.parent[..], &[steps.range.start.min(n - 1)]].concat()),
        };
        Ok(())
    }

    fn relocate(&mut self, file: &Path, steps: &Steps, parent: &[usize], index: usize) -> Result<(), String> {
        let now = self.session.move_steps(file, steps, parent, index)?;
        if now != *steps {
            let level = steps.parent.len();
            let count = steps.range.len() as isize;
            let (own, others): (Vec<_>, Vec<_>) = self.folded.drain().partition(|f| steps.contain(f));
            let others = others.iter().map(|f| shifted(f, &steps.parent, steps.range.end, -count)).map(|f| shifted(&f, &now.parent, now.range.start, count));
            let own = own.iter().map(|f| [&now.parent[..], &[f[level] - steps.range.start + now.range.start], &f[level + 1..]].concat());
            self.folded = others.collect::<Vec<_>>().into_iter().chain(own).collect();
        }
        self.select(&now);
        Ok(())
    }

    /// New steps do not have to wait for what is half typed in others: it goes with its step. What moves, takes out or copies them does.
    pub(super) fn ready_to(&mut self, action: &Action) -> bool {
        match action {
            Action::Pick | Action::Add(_) | Action::AddTest | Action::AddRoutine | Action::Paste | Action::Object(_) => self.set_aside(),
            _ => self.commit(),
        }
    }

    pub(super) fn run(&mut self, ctx: &egui::Context, action: Action) {
        let Some((file, _)) = self.test.clone() else { return };
        self.message = None;
        if let Err(e) = self.act(ctx, &file, action) {
            self.message = Some((false, e));
        }
    }

    /// A new step. That of a box of WinForms goes as TestComplete wants it.
    pub(super) fn new_step(&self, id: &str, near: &steps::Near) -> Result<String, String> {
        let project = self.test.as_ref().map_or(0, |t| t.1);
        match near.object.as_deref().filter(|o| id == "check-box" && self.session.is_forms(project, o)) {
            Some(o) => steps::state_of_box(o, true, self.session.language_of(project)),
            None => steps::create(id, near),
        }
    }

    fn act(&mut self, ctx: &egui::Context, file: &Path, action: Action) -> Result<(), String> {
        let selected = self.selection();
        let need = || selected.clone().ok_or_else(|| t!("choose a step first").to_string());
        match action {
            Action::Object(see) => {
                let step = self.step.as_ref().and_then(|p| self.session.test(file)?.step(p));
                let code = step.and_then(|s| s.field("Object")).map(|o| o.value.trim().to_string()).ok_or(t!("that step has no object"))?;
                let project = self.test.as_ref().map_or(0, |t| t.1);
                match see {
                    See::Light => self.light(ctx, project, &code, inspect_ui::Seek::Point),
                    See::InProgram => self.light(ctx, project, &code, inspect_ui::Seek::Choose),
                    See::InMap => self.inspect_alias(&code),
                    See::CopyName => {
                        ctx.copy_text(code.clone());
                        self.message = Some((true, tf!("Copied: {code}"; code = code)));
                    }
                }
                Ok(())
            }
            Action::Run => {
                self.run_chosen();
                Ok(())
            }
            Action::Part(only) => self.run_part(only),
            Action::Stop => {
                self.toggle_stop_here();
                Ok(())
            }
            Action::Pick => {
                self.picker = Some(Picker::new(Choice::Step));
                Ok(())
            }
            // Several that are chosen are what goes in it.
            Action::Add("group") if self.anchor.is_some() && self.drop_at.is_none() => self.act(ctx, file, Action::Group),
            // It is compared with one that there is now.
            Action::Add("check-pdf") => match files::choose_pdf(t!("PDF whose text is right"), self.session.home().as_deref()) {
                Some(pdf) => self.add_pdf_step(file, &pdf),
                None => Ok(()),
            },
            Action::Add(id) => {
                let near = self.near(file);
                let text = self.new_step(id, &near)?;
                self.insert(file, &text, ["else", "catch", "finally"].contains(&id))?;
                if id == "group" {
                    self.name_group(file);
                }
                Ok(())
            }
            Action::AddTest | Action::AddRoutine => {
                self.picker = Some(Picker::new(if action == Action::AddTest { Choice::Test } else { Choice::Routine }));
                Ok(())
            }
            Action::Duplicate => {
                let text = self.session.copy_steps(file, &need()?)?;
                self.insert(file, &text, true)
            }
            Action::Copy | Action::Cut => {
                let steps = need()?;
                self.copied = self.session.copy_steps(file, &steps)?;
                // Also to another window, or to a text editor.
                ctx.copy_text(self.copied.clone());
                if action == Action::Cut { self.remove(file, &steps) } else { Ok(()) }
            }
            Action::Paste => {
                let text = self.copied.clone();
                self.insert(file, &text, false)?;
                let project = self.test.as_ref().map_or(0, |t| t.1);
                let come = self.session.bring_names(project, Some(file), &text);
                self.names_came(come);
                Ok(())
            }
            Action::Remove => self.remove(file, &need()?),
            Action::Disable(off) => self.session.disable_steps(file, &need()?, off),
            Action::Up => {
                let s = need()?;
                match s.range.start {
                    0 => Ok(()),
                    n => self.relocate(file, &s, &s.parent, n - 1),
                }
            }
            Action::Down => {
                let s = need()?;
                if s.range.end < self.siblings(file, &s.parent) { self.relocate(file, &s, &s.parent, s.range.end + 1) } else { Ok(()) }
            }
            Action::Into => {
                let s = need()?;
                let above = [&s.parent[..], &[s.range.start.wrapping_sub(1)]].concat();
                if !self.session.test(file).and_then(|t| t.step(&above)).is_some_and(|a| contains(&a.kind)) {
                    return Err(t!("the step above cannot have others inside").into());
                }
                self.folded.remove(&above);
                let end = self.siblings(file, &above);
                self.relocate(file, &s, &above, end)
            }
            Action::Group | Action::Wrap(_) => {
                let s = need()?;
                let path = if let Action::Wrap(id) = action {
                    let text = steps::create(id, &self.near(file))?;
                    self.session.wrap_steps(file, &s, &text)?
                } else {
                    self.session.group_steps(file, &s, t!("Group"))?
                };
                let (from, many) = (s.range.start, s.range.len());
                self.folded = self.folded.iter().map(|f| match f.strip_prefix(&s.parent[..]) {
                    Some([i, rest @ ..]) if s.range.contains(i) => [&path[..], &[i - from], rest].concat(),
                    Some([i, rest @ ..]) if *i >= s.range.end => [&s.parent[..], &[i + 1 - many], rest].concat(),
                    _ => f.clone(),
                }).collect();
                (self.step, self.anchor, self.follow) = (Some(path), None, true);
                if matches!(action, Action::Group) {
                    self.name_group(file);
                }
                Ok(())
            }
            Action::Ungroup => {
                let path = self.step.clone().ok_or(t!("choose a step first"))?;
                let now = self.session.ungroup_steps(file, &path)?;
                let (at, many) = (now.range.start, now.range.len());
                self.folded = self.folded.iter().filter(|f| **f != path).map(|f| match f.strip_prefix(&now.parent[..]) {
                    Some([i, inside, rest @ ..]) if *i == at => [&now.parent[..], &[at + inside], rest].concat(),
                    Some([i, rest @ ..]) if *i > at => [&now.parent[..], &[i + many - 1], rest].concat(),
                    _ => f.clone(),
                }).collect();
                if many > 0 {
                    self.select(&now);
                } else {
                    let left = self.siblings(file, &now.parent);
                    (self.step, self.anchor) = (left.checked_sub(1).map(|last| [&now.parent[..], &[at.min(last)]].concat()), None);
                }
                Ok(())
            }
            Action::Out => {
                let s = need()?;
                match s.parent.split_last() {
                    None => Ok(()),
                    Some((last, parent)) => self.relocate(file, &s, parent, last + 1),
                }
            }
        }
    }

    /// The name of the chosen group, to be written.
    fn name_group(&mut self, file: &Path) {
        if let Some(path) = self.step.clone().filter(|_| !self.values_are_folded()) {
            self.fresh_name = Some(Place::Step(file.into(), path, 0));
        }
    }

    /// What has entered in the map with a change is undone with it, and is said.
    pub(super) fn names_came(&mut self, come: Result<(Vec<String>, Vec<String>), String>) {
        let said = match come {
            Ok((added, left)) => {
                if !added.is_empty() {
                    self.session.join_last();
                    self.catalog = None;
                }
                let more = plan_ui::count(added.len(), t!("control added to the name mapping"), t!("controls added to the name mapping"));
                match (added.is_empty(), left.is_empty()) {
                    (true, true) => return,
                    (_, true) => (true, more),
                    (true, false) => (false, tf!("Not added to the name mapping: {}", left.join("; "))),
                    _ => (false, tf!("{more}. Not added: {}", left.join("; "); more = more)),
                }
            }
            Err(e) => (false, tf!("The controls were not added to the name mapping: {e}"; e = e)),
        };
        self.message = Some(match self.message.take() {
            Some((good, before)) => (good && said.0, format!("{before}. {}", said.1)),
            None => said,
        });
    }

    /// Below the object of a step: when it is not in the map, and how to put it there.
    pub(super) fn unmapped_note(&mut self, ui: &mut Ui, code: &str, locked: bool) {
        let code = code.trim();
        let Some(map) = self.known().map(|c| &c.map) else { return };
        // Without its program it is a problem, and it is said as such.
        if map.has(code) || openguitest_studio::namemap::names_in(code) != [code] || map.longest(code).is_none() {
            return;
        }
        let mut add = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(t!("It is not in the name mapping: it is looked for by its name")).small().color(look().warn));
            add = !locked && ui.link(RichText::new(t!("Add it")).small()).on_hover_text(t!("From the map of another project or, if not, from the open application")).clicked();
        });
        let Some((file, project)) = self.test.clone().filter(|_| add && self.set_aside()) else { return };
        self.message = None;
        match self.session.bring_names(project, Some(&file), code) {
            Ok((added, _)) if added.iter().any(|a| a.eq_ignore_ascii_case(code)) => {
                self.catalog = None;
                self.message = Some((true, tf!("{code} added to the name mapping"; code = code)));
            }
            Ok((added, _)) => {
                if !added.is_empty() {
                    self.catalog = None;
                }
                self.light(&ui.ctx().clone(), project, code, inspect_ui::Seek::Map);
            }
            Err(e) => self.message = Some((false, e)),
        }
    }

    /// Opens the list of steps to add, also for the captures.
    pub fn pick_step(&mut self, ctx: &egui::Context) {
        self.run(ctx, Action::Pick);
    }

    pub(super) fn step_keys(&mut self, ctx: &egui::Context, pressed: &impl Fn(Modifiers, Key) -> bool) {
        let Some((file, _)) = self.test.clone() else { return };
        let mut action = None;
        // With the tree clicked last, what changes the chosen step is not for it.
        let of_tree = self.in_tree.as_ref().is_some_and(|(_, test, step)| (test, step) == (&self.test, &self.step));
        if self.step.is_some() && !of_tree {
            let disabled = self.step.as_ref().and_then(|p| self.session.test(&file)?.step(p)).is_some_and(|s| s.disabled);
            for (m, k, a) in [
                (Modifiers::NONE, Key::Delete, Action::Remove), (Modifiers::CTRL, Key::D, Action::Duplicate), (Modifiers::CTRL, Key::E, Action::Disable(!disabled)),
                (Modifiers::ALT, Key::ArrowUp, Action::Up), (Modifiers::ALT, Key::ArrowDown, Action::Down),
                (Modifiers::CTRL | Modifiers::SHIFT, Key::G, Action::Ungroup), (Modifiers::CTRL, Key::G, Action::Group), (Modifiers::ALT, Key::ArrowRight, Action::Into), (Modifiers::ALT, Key::ArrowLeft, Action::Out),
            ] {
                if pressed(m, k) {
                    action = Some(a);
                }
            }
        }
        if pressed(Modifiers::NONE, Key::Insert) {
            action = Some(Action::Pick);
        }
        // These three do not arrive as keys.
        for e in ctx.input(|i| i.events.clone()) {
            match e {
                Event::Copy if self.step.is_some() && !of_tree => action = Some(Action::Copy),
                Event::Cut if self.step.is_some() && !of_tree => action = Some(Action::Cut),
                Event::Paste(text) => {
                    self.copied = text.replace("\r\n", "\n");
                    action = Some(Action::Paste);
                }
                _ => {}
            }
        }
        let Some(a) = action.filter(|a| self.ready_to(a)) else { return };
        if a != Action::Copy && self.session.locked(&file) {
            self.message = Some((false, t!("This test is read-only").into()));
            return;
        }
        self.run(ctx, a);
    }

    /// What can be done with the steps, and looking for them. Running and recording are in the bar at the top.
    pub(super) fn step_bar(&mut self, ui: &mut Ui, file: &Path, locked: bool) {
        let mut action = None;
        let step = self.step.as_ref().and_then(|p| self.session.test(file)?.step(p));
        let (some, disabled) = (step.is_some(), step.is_some_and(|s| s.disabled));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if !locked {
                if ui.add(Button::new((theme::symbol(icon::ADD, 13.0, look().text), t!("Add step")))).on_hover_text(t!("Insert. It goes below the chosen one")).clicked() {
                    action = Some(Action::Pick);
                }
                for (symbol, name, keys, a) in [
                    (icon::COPY, t!("Duplicate"), "Ctrl+D", Action::Duplicate),
                    (icon::UP, t!("Up"), t!("Alt+↑, or drag"), Action::Up),
                    (icon::DOWN, t!("Down"), t!("Alt+↓, or drag"), Action::Down),
                    (if disabled { icon::DONE } else { icon::DISABLE }, if disabled { t!("Enable") } else { t!("Disable") }, "Ctrl+E", Action::Disable(!disabled)),
                    (icon::GROUP, t!("Group¦verb"), t!("Ctrl+G. With several chosen, all of them"), Action::Group),
                    (icon::DELETE, t!("Delete"), t!("Del"), Action::Remove),
                ] {
                    if theme::tool(ui, symbol, name, keys, some) {
                        action = Some(a);
                    }
                }
                ui.separator();
            }
            if theme::tool(ui, if self.recent.phrases { icon::COLUMNS } else { icon::LIST }, if self.recent.phrases { t!("See the steps in columns") } else { t!("See the steps in sentences") }, "", true) {
                self.recent.phrases = !self.recent.phrases;
                self.recent.save();
            }
            if theme::tool(ui, icon::UNFOLD, t!("Unfold everything"), "", !self.folded.is_empty()) {
                self.folded.clear();
            }
            if theme::tool(ui, icon::FOLD, t!("Fold everything"), "", true) {
                self.fold_all(file);
            }
            // Narrower, nothing would be read in it.
            if ui.available_width() < 60.0 {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(TextEdit::singleline(&mut self.search).id(find_box("steps")).hint_text(t!("Search in the steps")).background_color(look().field_over_back).desired_width(ui.available_width().min(280.0))).on_hover_text("Ctrl+F");
            });
        });
        if let Some(a) = action.filter(|a| self.ready_to(a)) {
            self.run(ui.ctx(), a);
        }
    }

    pub(super) fn fold_all(&mut self, file: &Path) {
        fn walk(steps: &[Step], at: &[usize], out: &mut HashSet<Vec<usize>>) {
            for (i, s) in steps.iter().enumerate().filter(|(_, s)| !s.children.is_empty()) {
                let path = [at, &[i]].concat();
                walk(&s.children, &path, out);
                out.insert(path);
            }
        }
        let mut all = HashSet::new();
        if let Some(t) = self.session.test(file) {
            walk(&t.steps, &[], &mut all);
        }
        self.folded = all;
    }

    /// Shows where the selection would go and takes it there when the button is released.
    pub(super) fn drag(&mut self, ui: &mut Ui, visible: &[(Vec<usize>, Rect, bool)]) {
        let (pointer, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        let (Some(p), Some(s), Some((file, _))) = (pointer, self.selection(), self.test.clone()) else {
            self.dragging = false;
            return;
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let area = ui.clip_rect();
        // Close to an edge, the list moves.
        let push = if p.y < area.top() + ROW { ROW / 2.0 } else if p.y > area.bottom() - ROW { -ROW / 2.0 } else { 0.0 };
        if push != 0.0 {
            ui.scroll_with_delta(vec2(0.0, push));
            ui.ctx().request_repaint();
        }
        let target = palette_ui::target_at(visible, p).filter(|(parent, ..)| !s.contain(parent));
        if let Some(t) = &target {
            palette_ui::paint_target(ui, t);
        }
        if !down {
            self.dragging = false;
            if let Some((parent, index, ..)) = target {
                if let Err(e) = self.relocate(&file, &s, &parent, index) {
                    self.message = Some((false, e));
                }
            }
        }
    }

    // ---- what a new step takes from the others ----------------------------------------------

    pub(super) fn catalog(&mut self) -> Option<&Catalog> {
        let project = self.session.suite.as_ref()?.projects.get(self.test.as_ref()?.1)?;
        if self.catalog.as_ref().is_none_or(|(p, _)| *p != project.path) {
            self.catalog = Some((project.path.clone(), self.session.catalog(project)));
        }
        self.catalog.as_ref().map(|c| &c.1)
    }

    /// The names of the project of the test, if they have been read.
    fn known(&self) -> Option<&Catalog> {
        let project = self.session.suite.as_ref()?.projects.get(self.test.as_ref()?.1)?;
        self.catalog.as_ref().filter(|(p, _)| *p == project.path).map(|c| &c.1)
    }

    /// The object of the closest step above the selection (or the first of the test), the first variable and the first table.
    fn near(&mut self, file: &Path) -> steps::Near {
        let mut objects = Vec::new();
        fn walk(steps: &[Step], at: &mut Vec<usize>, until: Option<&Vec<usize>>, out: &mut Vec<String>) -> bool {
            for (i, s) in steps.iter().enumerate() {
                at.push(i);
                let object = s.fields.iter().find(|f| f.name == "Object" && f.format == Format::Code);
                out.extend(object.map(|f| f.value.clone()));
                let stop = Some(&*at) == until || walk(&s.children, at, until, out);
                at.pop();
                if stop {
                    return true;
                }
            }
            false
        }
        let variable = self.session.test(file).and_then(|t| {
            walk(&t.steps, &mut Vec::new(), self.step.as_ref(), &mut objects);
            t.variables.first().map(|v| v.field.name.clone())
        });
        let object = objects.pop().or_else(|| {
            // Nothing above: the first one of the test.
            let mut first = None;
            self.session.test(file)?.visit(&mut |s| {
                first = first.take().or_else(|| s.fields.iter().find(|f| f.name == "Object" && f.format == Format::Code).map(|f| f.value.clone()));
            });
            first
        });
        // That of its first program or, without them, the one of the object.
        let app = self.session.suite.as_ref().and_then(|s| s.projects.get(self.test.as_ref()?.1)?.extras.iter().find(|x| x.kind == suite::ExtraKind::Apps)?.entries.first()?.fields.get(openguitest_studio::apps::PROGRAM).map(|f| f.value.clone()));
        let process = app.as_deref().map(name_of_program).or_else(|| object.as_deref()?.strip_prefix("Aliases.")?.split('.').next().map(Into::into)).filter(|n: &String| !n.is_empty());
        let (mut labels, mut rows) = (Vec::new(), None);
        if let Some(t) = self.session.test(file) {
            t.visit(&mut |s| if let Kind::Label(l) = &s.kind { labels.push(l.clone()) });
            rows = t.variables.iter().find(|v| v.data.is_some() || v.kind == "Table").map(|v| v.field.name.clone());
        }
        let new_label = (1..).map(|n| format!("Label{n}")).find(|n| !labels.iter().any(|l| l.eq_ignore_ascii_case(n)));
        let image = self.test.as_ref().map(|t| t.1).and_then(|p| self.image_sets(p).into_iter().find_map(|(set, items)| Some((set, items.into_iter().next()?.name))));
        steps::Near { image, rows, new_label, label: labels.into_iter().next(), xml: self.xml_names().into_iter().next(), database: self.database_names().into_iter().next(), file: self.file_names().into_iter().next(), pdf: self.pdf_names().into_iter().next(), process, object, variable, table: self.catalog().and_then(|c| c.tables.first().cloned()), picture: self.picture_names().into_iter().next(), app: self.app_names().into_iter().next() }
    }

    /// Something that will not work when the test runs, or that may not.
    pub(super) fn problem(&self, file: &Path, path: &[usize]) -> Option<(health::Level, String)> {
        let half = self.drafts.iter().find(|d| matches!(&d.place, Place::Step(f, p, _) if f == file && p == path));
        if let Some(e) = half.and_then(|d| d.error.as_ref()) {
            return Some((health::Level::Error, tf!("A value is not valid: {e}"; e = e)));
        }
        let test = self.session.test(file)?;
        if test.step(path)?.disabled {
            return None;
        }
        let project = self.session.suite.as_ref()?.projects.get(self.test.as_ref()?.1)?;
        health::of_step(project, self.known(), test, path).into_iter().min_by_key(|p| p.0)
    }

    // ---- lists ------------------------------------------------------------------------------

    pub(super) fn picking(&mut self, ctx: &egui::Context) {
        let Some(mut picker) = self.picker.take() else { return };
        if let Choice::Object(place) = &picker.choice {
            let place = place.clone();
            return self.picking_object(ctx, picker, place);
        }
        // The choices for the lists of tests do not need one open.
        let (file, project) = self.test.clone().unwrap_or_default();
        // Text to show, and what identifies it.
        let all: Vec<String> = match picker.choice {
            Choice::Object(_) => vec![],
            Choice::Routine => self.catalog().map(|c| c.routines.iter().map(|r| r.signature()).collect()).unwrap_or_default(),
            Choice::Step => addable().into_iter().map(|(id, name, does, _)| format!("{name}\t{does}\t{id}")).collect(),
            Choice::Test => {
                let mut names: Vec<_> = self.session.suite.iter().flat_map(|s| s.projects.get(project)).flat_map(|p| &p.keywords).map(|k| k.name.clone()).collect();
                names.sort_by_key(|n| n.to_lowercase());
                names
            }
        };
        let title = match picker.choice {
            Choice::Object(_) => t!("Choose an object of the name mapping"),
            Choice::Step => t!("Add a step"),
            Choice::Test => t!("Do another test"),
            Choice::Routine => t!("Run a script routine"),
        };
        let symbol = match picker.choice {
            Choice::Object(_) => icon::CONTROL,
            Choice::Test => icon::TEST,
            Choice::Routine => icon::CODE,
            // Each one has that of its group.
            Choice::Step => "",
        };
        let mut chosen = None;
        let (width, about) = (if picker.choice == Choice::Step { 520.0 } else { 780.0 }, t!("↑ ↓ to move, Enter to choose, Esc to leave"));
        let head = dialog_ui::Head { icon: if symbol.is_empty() { icon::ADD } else { symbol }, shade: look().accent, title, about };
        let (_, leave) = dialog_ui::dialog(ctx, "picker", width, head, |ui| {
            // Before the box, that would move its cursor.
            let by = ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as isize - i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as isize);
            let r = ui.add(TextEdit::singleline(&mut picker.search).hint_text(t!("Search: several words, in any order")).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
            if std::mem::take(&mut picker.fresh) {
                r.request_focus();
            }
            if r.changed() {
                picker.at = 0;
            }
            let words: Vec<String> = folded(&picker.search).split_whitespace().map(Into::into).collect();
            let found: Vec<(usize, &String)> = all.iter().enumerate().filter(|(_, t)| {
                // The operations of an object, only for who looks for one. What identifies it is not a text.
                if words.is_empty() && t.ends_with("\toperation") {
                    return false;
                }
                let t = folded(t.rsplit_once('\t').map_or(t, |x| x.0));
                words.iter().all(|w| t.contains(w))
            }).collect();
            picker.at = picker.at.saturating_add_signed(by).min(found.len().saturating_sub(1));
            ui.label(RichText::new(tf!("{} of {}", found.len(), all.len())).small().color(look().dim));
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().max_height(480.0).auto_shrink([false, false]).show_rows(ui, ROW, found.len(), |ui, range| {
                if by != 0 {
                    theme::show_row(ui, picker.at, range.start);
                }
                for (n, (i, t)) in found.iter().enumerate().skip(range.start).take(range.len()) {
                    let mut line = Line::default();
                    let (name, rest) = t.split_once('\t').unwrap_or((t, ""));
                    let (does, id) = rest.split_once('\t').unwrap_or((rest, ""));
                    line.plain(name, look().text);
                    if !does.is_empty() {
                        line.small(&format!("   {does}"), look().dim);
                    }
                    if theme::row(ui, Row { selected: n == picker.at, ..if id.is_empty() { Row::flat(symbol, look().accent, line) } else { Row::flat(kind_look(id).0, kind_look(id).1, line) } }).response.clicked() {
                        chosen = Some(*i);
                    }
                }
            });
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                chosen = found.get(picker.at).map(|f| f.0);
            }
        });
        if let Some(i) = chosen {
            self.message = None;
            let done = match &picker.choice {
                // It may open another list: its own messages are said there.
                Choice::Step => {
                    self.run(ctx, addable().swap_remove(i).3);
                    Ok(())
                }
                Choice::Object(place) => self.session.set(place, &all[i]),
                Choice::Test => self.call_test(&file, project, &all[i], picker.instead),
                Choice::Routine => match self.catalog().and_then(|c| c.routines.get(i)).map(steps::call_routine) {
                    Some(text) if picker.instead => self.instead(&file, &text),
                    Some(text) => self.insert(&file, &text, false),
                    None => Ok(()),
                },
            };
            if let Err(e) = done {
                self.message = Some((false, e));
            }
        } else if !leave {
            self.picker = Some(picker);
        } else {
            self.drop_at = None;
        }
    }

    /// In the place of the chosen step: with what both have in common when they are of the same kind.
    fn instead(&mut self, file: &Path, text: &str) -> Result<(), String> {
        let path = self.step.clone().ok_or(t!("choose a step first"))?;
        self.session.change_step(file, &path, text).or_else(|_| self.session.replace_step(file, &path, text))
    }

    /// A step that compares a PDF with the text that it has now, that goes to the files of the project.
    pub(super) fn add_pdf_step(&mut self, file: &Path, pdf: &Path) -> Result<(), String> {
        let project = self.test.as_ref().map_or(0, |t| t.1);
        let (_, name) = self.rearrange(|s| s.session.add_pdf(project, pdf))?;
        let text = steps::create("check-pdf", &steps::Near { pdf: Some(name.clone()), ..Default::default() })?;
        let text = text.replacen("ValueValue=\"\"", &format!("ValueValue=\"{}\"", openguitest_studio::xml::escape(&pdf.display().to_string())), 1);
        self.insert(file, &text, false)?;
        self.message = Some((true, tf!("Its text is in Files, as {name}. There it can be chosen what is not compared"; name = name)));
        Ok(())
    }

    fn call_test(&mut self, file: &Path, project: usize, name: &str, instead: bool) -> Result<(), String> {
        let test = self.session.suite.as_ref().and_then(|s| s.projects.get(project)).and_then(|p| p.keyword(name)).ok_or(t!("that test is no longer there"))?.clone();
        if file_id(&test.path) == file_id(file) {
            return Err(t!("a test cannot call itself").into());
        }
        // Its parameters as they are now, saved or not.
        self.session.open_test(&test.path)?;
        let text = steps::call_test(&test.name, self.session.test(&test.path).map_or(&[][..], |t| &t.parameters));
        if instead { self.instead(file, &text) } else { self.insert(file, &text, false) }
    }

    // ---- values -----------------------------------------------------------------------------

    /// All that a step is: its kind and, depending on it, the object, what it does and with which values.
    pub(super) fn step_form(&mut self, ui: &mut Ui, file: &Path, project: usize, path: &[usize], step: &Step) {
        let locked = self.session.locked(file);
        let place = |i: usize| Place::Step(file.into(), path.into(), i);
        let at = |name: &str| step.fields.iter().position(|f| f.name.eq_ignore_ascii_case(name));
        // With what it works, and how that is called.
        let first = |title: &'static str| (!step.fields.is_empty()).then_some((0, title));
        let main = at("Object").map(|i| (i, t!("Object"))).or_else(|| match &step.kind {
            Kind::SetVariable(_) | Kind::DataLoop(_) => first("Variable"),
            Kind::Label(_) | Kind::GoTo(_) => first(t!("Label")),
            Kind::CheckTable(_) | Kind::CheckDb(_) => first(t!("Table")),
            Kind::CheckPicture(_) | Kind::Image { .. } => first(t!("Picture")),
            Kind::RunApp(_) | Kind::Process { .. } => first(t!("Program")),
            Kind::CheckFile(_) | Kind::CheckExcel(_) | Kind::CheckPdf(_) => first(t!("File")),
            Kind::CheckXml(_) => first("XML"),
            Kind::CheckOcr => at("SearchArea").map(|i| (i, t!("Object"))),
            Kind::CompareProperty => at("Property").map(|i| (i, t!("Object"))),
            Kind::For => at("Loop Variable").map(|i| (i, "Variable")),
            _ => None,
        });
        let mut done: Option<Setting> = None;
        ui.add_space(6.0);
        section(ui, t!("Kind of action"));
        self.step_kind(ui, file, step, locked, &mut done);
        // ---- the object
        if let Some((i, title)) = main {
            section(ui, title);
            self.labelled(ui, &describe::label(step, &step.fields[i]), &step.fields[i], &place(i));
            // Only the steps that look for something on the screen wait for it.
            if !locked && (title == t!("Object") || step.wait.is_some()) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t!("Wait for the object")).color(look().dim));
                    let seconds = |ms: &str| ms.parse::<f64>().map_or(ms.to_string(), |n| openguitest_studio::lang::decimals(format!("{} s", n / 1000.0)));
                    let current = step.wait.as_deref().map_or(t!("that of the project").into(), seconds);
                    ComboBox::from_id_salt("wait").selected_text(current).show_ui(ui, |ui| {
                        for ms in ["", "1000", "5000", "10000", "30000", "60000", "120000"] {
                            let text = if ms.is_empty() { t!("that of the project").into() } else { seconds(ms) };
                            if ui.selectable_label(step.wait.as_deref().unwrap_or("") == ms, text).clicked() {
                                done = Some(Setting::Wait(ms));
                            }
                        }
                    });
                });
            }
        }
        // ---- what it does
        if self.step_operation(ui, project, step, locked, &mut done) {
            return;
        }
        // ---- its values
        let rest: Vec<usize> = (0..step.fields.len()).filter(|i| main.is_none_or(|m| m.0 != *i)).collect();
        if !rest.is_empty() || step.cond.is_some() {
            section(ui, match &step.kind {
                Kind::If | Kind::While => t!("Condition"),
                Kind::Comment | Kind::Group | Kind::Message(_) | Kind::PushFolder => t!("Text"),
                Kind::Code => t!("Code"),
                Kind::Keyword(_) | Kind::Script { .. } => t!("Parameters"),
                _ if rest.len() == 1 => t!("Value"),
                _ => t!("Values"),
            });
        }
        let called = if let Kind::Keyword(name) = &step.kind {
            self.defaults.follow(&self.session, ui.ctx(), Session::defaults);
            self.projects().get(project).and_then(|p| p.keywords.iter().find(|k| k.name.eq_ignore_ascii_case(name))).map(|k| k.path.clone())
        } else {
            None
        };
        if called.is_some() && !rest.is_empty() {
            ui.label(RichText::new(t!("* Default value")).small().color(look().dim)).on_hover_text(t!("The one that the parameter has in the test itself"));
        }
        for i in rest {
            let f = &step.fields[i];
            // Those of another test, with the default that it has now and not when the step was made.
            let default = called.as_ref().and_then(|t| self.default_of(t, &f.name));
            let mut own = f.clone();
            if let Some(d) = &default {
                own.default = Some(if same_value(d, &f.value) { f.value.clone() } else { d.clone() });
            }
            self.labelled_or(ui, &describe::label(step, f), &own, &place(i), default.as_deref());
            if f.name == "Value" && f.format == Format::Int && matches!(step.kind, Kind::CheckProperty | Kind::CompareProperty) {
                // TestComplete turns what is on the screen into the kind of what is expected.
                ui.label(RichText::new(t!("It is a whole number: the decimals on the screen do not count. For them to count, change it to a decimal")).small().color(look().dim));
            }
        }
        // As many headers and columns as are needed.
        if let Kind::FindObject { .. } = step.kind && !locked {
            use openguitest_studio::keyword::WHERE;
            ui.horizontal_wrapped(|ui| {
                let r = ui.add(TextEdit::singleline(&mut self.new_header).hint_text(t!("Name of a property")).desired_width(150.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if (ui.add_enabled(!self.new_header.trim().is_empty(), Button::new(t!("Look also at it"))).clicked() || enter) && !self.new_header.trim().is_empty() {
                    done = Some(Setting::Given(format!("{WHERE}{}", std::mem::take(&mut self.new_header).trim())));
                }
                for f in step.fields.iter().filter(|f| f.name.starts_with(WHERE)) {
                    if ui.button(tf!("Remove {}", &f.name[WHERE.len()..])).clicked() {
                        done = Some(Setting::Taken(f.name.clone()));
                    }
                }
            });
        }
        if !locked && matches!(step.kind, Kind::Request | Kind::ExcelRow) {
            let own = |n: &str| if step.kind == Kind::Request { n.starts_with("Header:") } else { n.starts_with("Column") };
            ui.horizontal_wrapped(|ui| {
                if step.kind == Kind::Request {
                    let r = ui.add(TextEdit::singleline(&mut self.new_header).hint_text(t!("Name of a header")).desired_width(150.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if (ui.add_enabled(!self.new_header.trim().is_empty(), Button::new(t!("Add header"))).clicked() || enter) && !self.new_header.trim().is_empty() {
                        done = Some(Setting::Given(format!("Header:{}", std::mem::take(&mut self.new_header).trim())));
                    }
                } else if ui.button(t!("Add column")).clicked() {
                    // The one after the last, with one letter: a row that is written by hand has no more.
                    let last = step.fields.iter().filter_map(|f| f.name.strip_prefix("Column")).filter_map(|c| c.bytes().next().filter(|_| c.len() == 1)).max();
                    let next = last.map_or(b'A', |l| l.to_ascii_uppercase() + 1);
                    if next <= b'Z' {
                        done = Some(Setting::Given(format!("Column{}", next as char)));
                    }
                }
                for f in step.fields.iter().filter(|f| own(&f.name)) {
                    if ui.button(tf!("Remove {}", describe::label(step, f))).clicked() {
                        done = Some(Setting::Taken(f.name.clone()));
                    }
                }
            });
        }
        if let Some(cond) = step.cond.as_ref().filter(|_| !locked) {
            ui.horizontal_wrapped(|ui| {
                if ui.button(t!("Add comparison")).clicked() {
                    done = Some(Setting::More);
                }
                if let openguitest_studio::keyword::Cond::Group { items, .. } = cond {
                    for i in 0..if items.len() > 1 { items.len() } else { 0 } {
                        if ui.button(tf!("Remove number {}", i + 1)).clicked() {
                            done = Some(Setting::Less(i));
                        }
                    }
                }
            });
        }
        if let Some(d) = done.filter(|_| self.commit()) {
            self.message = None;
            let result = match d {
                Setting::Check(c) => self.session.set_check(file, path, c),
                Setting::More => self.session.add_comparison(file, path),
                Setting::Given(name) => self.session.add_argument(file, path, &name),
                Setting::Taken(name) => self.session.remove_argument(file, path, &name),
                Setting::Less(i) => self.session.remove_comparison(file, path, i),
                Setting::Wait(ms) => self.session.set_wait(file, path, ms),
                Setting::Method(id) => self.session.set_method(file, path, id),
                Setting::OfImage(action) => self.session.set_image_action(file, path, action),
                Setting::OfOcr(action) => self.session.set_ocr_action(file, path, action),
                Setting::OfProcess(action) => self.session.set_process_action(file, path, action),
                Setting::Found(id) => self.session.set_found_action(file, path, id),
                Setting::Called(object, member) => self.session.set_call(file, path, object, member),
                Setting::Kind("test") | Setting::Another(true) => {
                    self.picker = Some(Picker { instead: true, ..Picker::new(Choice::Test) });
                    Ok(())
                }
                Setting::Kind("routine") | Setting::Another(false) => {
                    self.picker = Some(Picker { instead: true, ..Picker::new(Choice::Routine) });
                    Ok(())
                }
                Setting::Kind(id) => {
                    let mut near = self.near(file);
                    near.object = step.field("Object").map(|f| f.value.clone()).or(near.object);
                    self.new_step(id, &near).and_then(|text| self.session.replace_step(file, path, &text))
                }
            };
            if let Err(e) = result {
                self.message = Some((false, e));
            }
        }
    }

    /// What the step is. It is not in the columns: it says which ones of the other parts there are.
    fn step_kind(&mut self, ui: &mut Ui, _file: &Path, step: &Step, locked: bool, done: &mut Option<Setting>) {
        let now = steps::kind_of(&step.kind);
        let name = steps::KINDS.iter().find(|k| Some(k.0) == now).map_or(t!("Other"), |k| k.1);
        ui.add_enabled_ui(!locked && now.is_some(), |ui| {
            ComboBox::from_id_salt("kind").selected_text(name).width(ui.available_width()).height(800.0).show_ui(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                // In two columns, to see all of them at once.
                let all: Vec<_> = steps::groups().collect();
                ui.horizontal_top(|ui| {
                    for part in [&all[..3], &all[3..]] {
                        ui.vertical(|ui| {
                            ui.set_width(200.0);
                            for (group, kinds) in part {
                                ui.add_space(3.0);
                                ui.label(RichText::new(*group).font(FontId::new(12.0, theme::bold())).color(look().accent));
                                for (id, name, does) in kinds {
                                    if ui.selectable_label(Some(*id) == now, *name).on_hover_text(t!(does)).clicked() && Some(*id) != now {
                                        *done = Some(Setting::Kind(id));
                                        ui.close();
                                    }
                                }
                            }
                        });
                    }
                });
            });
        });
    }

    /// What it does with it, when there is something to choose. Whether something else has been opened.
    fn step_operation(&mut self, ui: &mut Ui, project: usize, step: &Step, locked: bool, done: &mut Option<Setting>) -> bool {
        let list = |ui: &mut Ui, current: &str, items: &mut dyn Iterator<Item = (Setting, &'static str, &'static str)>, done: &mut Option<Setting>| {
            ui.add_enabled_ui(!locked, |ui| {
                ComboBox::from_id_salt("operation").selected_text(current).width(ui.available_width()).height(660.0).show_ui(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                    for (setting, name, does) in items {
                        let text = if does.is_empty() { name.to_string() } else { format!("{name}   ·   {does}") };
                        if ui.selectable_label(name.eq_ignore_ascii_case(current), text).clicked() && !name.eq_ignore_ascii_case(current) {
                            *done = Some(setting);
                        }
                    }
                });
            });
        };
        match &step.kind {
            Kind::Action { method, property: true, .. } => {
                section(ui, t!("Operation"));
                ui.label(RichText::new(tf!("Give a value to {method}"; method = method)).color(look().text));
            }
            Kind::Action { method, call: true, .. } => {
                let object = step.field("Object").map(|f| f.value.trim_end_matches(';')).unwrap_or_default();
                // Below the object, that is written above: a control or a process is not one of these.
                let known = steps::callable().into_iter().find(|o| o.eq_ignore_ascii_case(object)).unwrap_or(t!("One of the scripts: aqDateTime, Log…"));
                ui.push_id("called", |ui| list(ui, known, &mut steps::callable().into_iter().map(|o| (Setting::Called(Some(o), None), o, "")), done));
                section(ui, t!("Operation"));
                let members = steps::members_of(object);
                ui.add_enabled_ui(!locked, |ui| {
                    ComboBox::from_id_salt("operation").selected_text(method.as_str()).width(ui.available_width()).height(660.0).show_ui(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for m in &members {
                            let now = m.name.eq_ignore_ascii_case(method);
                            if ui.selectable_label(now, m.signature()).clicked() && !now {
                                *done = Some(Setting::Called(None, Some(m.name)));
                            }
                        }
                    });
                });
            }
            Kind::Action { method, .. } => {
                section(ui, t!("Operation"));
                list(ui, method, &mut steps::methods().map(|o| (Setting::Method(o.0), steps::named(o), t!(o.2))), done);
            }
            Kind::Process { action, .. } => {
                section(ui, t!("Operation"));
                list(ui, action, &mut steps::OF_PROCESS.iter().map(|o| (Setting::OfProcess(o.0), o.0, t!(o.2))), done);
            }
            Kind::Image { set, item, action } => {
                section(ui, t!("Operation"));
                list(ui, action, &mut steps::OF_IMAGE.iter().map(|o| (Setting::OfImage(o.0), o.0, t!(o.2).split('¦').next().unwrap_or(""))), done);
                let extra = self.projects().get(project).and_then(|p| p.extras.iter().position(|x| x.kind == suite::ExtraKind::Images));
                if let Some(e) = extra.filter(|_| ui.add(theme::button(icon::PICTURE, t!("See the picture"))).clicked()) {
                    let at = self.image_sets(project).iter().enumerate().find_map(|(s, x)| Some((s, x.1.iter().position(|i| x.0.eq_ignore_ascii_case(set) && i.name.eq_ignore_ascii_case(item))?)));
                    self.choose(Chosen::Extra(project, e));
                    self.images.go(at.unwrap_or_default());
                    return true;
                }
            }
            Kind::Ocr { action } => {
                section(ui, t!("Operation"));
                list(ui, action, &mut steps::OF_OCR.iter().map(|o| (Setting::OfOcr(o.0), o.0, t!(o.2).split('¦').next().unwrap_or(""))), done);
            }
            Kind::FindObject { action, .. } => {
                section(ui, t!("Operation"));
                let exists = std::iter::once((Setting::Found(None), "Exists", t!("Only whether it is there")));
                list(ui, action, &mut exists.chain(steps::methods().map(|o| (Setting::Found(Some(o.0)), steps::named(o), t!(o.2)))), done);
            }
            Kind::Message(kind) => {
                section(ui, t!("Operation"));
                // As TestComplete numbers them.
                const KINDS: [(&str, &str, &str); 4] = [("message", "Message", n!("Write in the log¦menu")), ("error", "Error", n!("Give an error")), ("warning", "Warning", n!("Give a warning")), ("event", "Event", n!("Write an event"))];
                list(ui, KINDS.get(usize::from(*kind)).map_or("Message", |k| k.1), &mut KINDS.iter().map(|k| (Setting::Method(k.0), k.1, t!(k.2))), done);
            }
            Kind::IfObject(check) => {
                section(ui, t!("It is met if the object"));
                const CHECKS: [(ObjectCheck, &str); 6] = [(ObjectCheck::Visible, n!("is visible¦option")), (ObjectCheck::NotVisible, n!("is not visible¦option")), (ObjectCheck::Exists, n!("exists")), (ObjectCheck::NotExists, n!("does not exist")), (ObjectCheck::Enabled, n!("is enabled¦option")), (ObjectCheck::Disabled, n!("is disabled¦option"))];
                let now = CHECKS.iter().find(|(c, _)| c == check).map_or(t!("something else"), |(_, t)| t!(t));
                list(ui, now, &mut CHECKS.iter().map(|(c, t)| (Setting::Check(*c), t!(t), "")), done);
            }
            Kind::Keyword(name) => {
                section(ui, "Test");
                ui.label(RichText::new(name).color(look().strong));
                let mut open = false;
                ui.horizontal(|ui| {
                    open = ui.add(theme::button(icon::TEST, t!("Open that test"))).clicked();
                    if !locked && ui.button(t!("Choose another…")).clicked() {
                        *done = Some(Setting::Another(true));
                    }
                });
                if open {
                    self.open_called(project, name);
                    return true;
                }
            }
            Kind::Script { unit, routine } => {
                section(ui, t!("Routine"));
                ui.label(RichText::new(format!("{unit}.{routine}")).color(look().strong));
                let mut open = false;
                ui.horizontal(|ui| {
                    open = ui.add(theme::button(icon::CODE, t!("Open the routine"))).clicked();
                    if !locked && ui.button(t!("Choose another…¦fem")).clicked() {
                        *done = Some(Setting::Another(false));
                    }
                });
                if open {
                    self.open_routine(project, unit, routine);
                    return true;
                }
            }
            Kind::RunApp(name) => {
                let extra = self.session.suite.as_ref().and_then(|s| s.projects.get(project)?.extras.iter().position(|x| x.kind == suite::ExtraKind::Apps));
                if let Some(e) = extra.filter(|_| ui.add(theme::button(icon::APPS, t!("See the program"))).clicked()) {
                    let row = self.session.suite.as_ref().and_then(|s| s.projects.get(project)?.extras.get(e)?.entries.iter().position(|x| x.name.eq_ignore_ascii_case(name)));
                    self.choose(Chosen::Extra(project, e));
                    self.app_row = row.unwrap_or(0);
                    return true;
                }
            }
            Kind::CheckPicture(name) => {
                let extra = self.session.suite.as_ref().and_then(|s| s.projects.get(project)?.extras.iter().position(|x| x.kind == suite::ExtraKind::Regions));
                if let Some(e) = extra.filter(|_| ui.add(theme::button(icon::PICTURE, t!("See the picture"))).clicked()) {
                    let row = self.session.suite.as_ref().and_then(|s| s.projects.get(project)?.extras.get(e)?.entries.iter().position(|x| x.name.eq_ignore_ascii_case(name)));
                    self.choose(Chosen::Extra(project, e));
                    self.regions.choose(row.unwrap_or(0));
                    return true;
                }
            }
            Kind::CheckDb(name) => {
                let found = self.projects().get(project).and_then(|p| {
                    let e = p.extras.iter().position(|x| x.kind == suite::ExtraKind::Db)?;
                    Some((e, p.extras[e].entries.iter().position(|x| x.name.eq_ignore_ascii_case(name))?))
                });
                if let Some((e, i)) = found.filter(|_| ui.add(theme::button(icon::TABLE, t!("See its rows"))).clicked()) {
                    self.choose(Chosen::Extra(project, e));
                    self.see_stored(project, e, i);
                    return true;
                }
            }
            Kind::CheckTable(name) => {
                if ui.add(theme::button(icon::TABLE, t!("Open the table"))).clicked() {
                    self.open_table_named(project, name);
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    /// List of the places a value can come from.
    pub(super) fn sources(&mut self, ui: &mut Ui, place: &Place, f: &Field) {
        let Some(now) = f.source() else {
            ui.label(RichText::new(short(f)).small().color(look().faint)).on_hover_text(describe::format_name(f.format));
            return;
        };
        // While one is being chosen, the file still says what it did.
        let now = self.awaited(ui.ctx(), place).unwrap_or(now);
        let mut picked = None;
        let button = Button::new(RichText::new(letters(now)).small().color(if matches!(now, Source::Parameter | Source::Variable | Source::ProjectVariable | Source::SuiteVariable | Source::Code | Source::LastResult | Source::Column) { look().violet } else { look().dim }));
        let r = ui.push_id((place, "source"), |ui| egui::containers::menu::MenuButton::from_button(button.min_size(vec2(58.0, 22.0))).ui(ui, |ui| {
            ui.label(RichText::new(t!("Where the value comes from")).small().color(look().dim));
            for s in f.sources() {
                if ui.selectable_label(s == now, source_name(s)).clicked() {
                    picked = Some(s).filter(|s| *s != now);
                    ui.close();
                }
            }
        }).0).inner;
        r.on_hover_text(tf!("It is {}. Click to change where it comes from", source_name(now)));
        if let Some(s) = picked.filter(|_| self.set_aside()) {
            self.message = None;
            self.awaiting = None;
            if f.source() == Some(s) {
                return;
            }
            // Which one is chosen in its box; only with the same name in another place there is nothing to ask.
            if let Some(names) = self.names_from(place, s) && !(f.format == Format::Variable && names.iter().any(|n| n.eq_ignore_ascii_case(&f.value))) {
                self.awaiting = Some(Awaiting { place: place.clone(), source: s, version: self.session.version, seen: ui.ctx().cumulative_pass_nr() });
                return;
            }
            if let Err(e) = self.first_value(place, f, s).and_then(|v| self.session.assign(place, s, &v)) {
                self.message = Some((false, e));
            } else {
                self.drafts.retain(|d| d.place != *place);
            }
        }
    }

    /// The names that there are to choose, for the places where a value has a name.
    fn names_from(&self, place: &Place, source: Source) -> Option<Vec<String>> {
        let suite = self.session.suite.as_ref();
        let project = match place { Place::ItemParameter(p, ..) => Some(*p), _ => self.test.as_ref().map(|t| t.1) };
        let test = if let Place::Step(file, ..) = place { self.session.test(file) } else { None };
        let list = match source {
            Source::ProjectVariable => project.and_then(|p| suite?.projects.get(p)).map(|p| &p.variables),
            Source::SuiteVariable => suite.map(|s| &s.variables),
            Source::Variable => test.map(|t| &t.variables),
            Source::Parameter => test.map(|t| &t.parameters),
            _ => return None,
        };
        Some(list.into_iter().flatten().map(|d| d.field.name.clone()).collect())
    }

    /// The place that has been chosen for a value, while it is not said which of its variables. It is forgotten when it is no longer seen, or
    /// something changes.
    fn awaited(&mut self, ctx: &egui::Context, place: &Place) -> Option<Source> {
        let now = ctx.cumulative_pass_nr();
        let a = self.awaiting.as_mut().filter(|a| a.place == *place)?;
        if a.version != self.session.version || now > a.seen + 2 {
            self.awaiting = None;
            return None;
        }
        a.seen = now;
        Some(a.source)
    }

    /// The box to choose a variable, when a value is going to take one. Whether it is there.
    pub(super) fn awaiting_box(&mut self, ui: &mut Ui, place: &Place, width: f32) -> bool {
        let Some(source) = self.awaited(ui.ctx(), place) else { return false };
        let names = self.names_from(place, source).unwrap_or_default();
        let parameter = source == Source::Parameter;
        let quiet = |t: &str| RichText::new(t).italics().color(look().dim);
        let said = match (names.is_empty(), parameter) { (true, false) => t!("no variables"), (true, true) => t!("no parameters"), (false, false) => t!("choose a variable"), (false, true) => t!("choose a parameter") };
        let (mut picked, mut add, mut leave) = (None, false, false);
        ui.horizontal(|ui| {
            ComboBox::from_id_salt((place, "awaiting")).selected_text(quiet(said)).truncate().width((width.min(ui.available_width()) - 30.0).min(360.0)).show_ui(ui, |ui| {
                for name in &names {
                    if ui.selectable_label(false, name).clicked() {
                        picked = Some(name.clone());
                    }
                }
                if names.is_empty() {
                    ui.label(quiet(said));
                }
                ui.separator();
                add = ui.selectable_label(false, t!("Add one…")).clicked();
            });
            leave = theme::small_tool(ui, icon::CLOSE, t!("Leave it as it was"), true);
        });
        if leave || add || picked.is_some() {
            self.awaiting = None;
        }
        if let Some(name) = picked {
            match self.session.assign(place, source, &name) {
                Ok(()) => self.drafts.retain(|d| d.place != *place),
                Err(e) => self.message = Some((false, e)),
            }
        }
        if add && self.set_aside() {
            match (source, place) {
                (Source::ProjectVariable, Place::ItemParameter(p, ..)) => self.choose(Chosen::Project(*p)),
                (Source::ProjectVariable, _) => if let Some(p) = self.test.as_ref().map(|t| t.1) { self.choose(Chosen::Project(p)) },
                (Source::SuiteVariable, _) => self.choose(Chosen::Suite),
                _ => {}
            }
            self.side = if parameter { declared_ui::Side::Parameters } else { declared_ui::Side::Variables };
        }
        true
    }

    /// What a value starts with when it comes from another place: the same one if it is possible.
    pub(super) fn first_value(&mut self, place: &Place, f: &Field, source: Source) -> Result<String, String> {
        let old = f.value.clone();
        let known = |list: &[openguitest_studio::keyword::Declared]| {
            list.iter().find(|d| d.field.name.eq_ignore_ascii_case(&old)).or(list.first()).map(|d| d.field.name.clone())
        };
        if let Place::ItemParameter(p, ..) = place {
            let suite = self.session.suite.as_ref();
            // One with the name of the parameter, if there is any, is the most likely one.
            let named = |list: &[openguitest_studio::keyword::Declared]| list.iter().find(|d| d.field.name.eq_ignore_ascii_case(&f.name)).map(|d| d.field.name.clone()).or_else(|| known(list));
            let default = f.default.clone().unwrap_or_default();
            return Ok(match source {
                Source::ProjectVariable => named(suite.and_then(|s| s.projects.get(*p)).map_or(&[], |p| &p.variables)).ok_or(t!("the project has no variables: add one in its \"Variables\" tab"))?,
                Source::SuiteVariable => named(suite.map_or(&[], |s| &s.variables)).ok_or(t!("the suite has no variables: add one in its \"Variables\" tab"))?,
                Source::Int => if default.trim().parse::<i64>().is_ok() { default } else { "0".into() },
                Source::Float => if default.trim().replace(',', ".").parse::<f64>().is_ok() { default.trim().replace('.', ",") } else { "0".into() },
                Source::Bool => if default.eq_ignore_ascii_case("true") { "True".into() } else { "False".into() },
                _ => default,
            });
        }
        let Place::Step(file, ..) = place else { return Ok(old) };
        let test = self.session.test(file).ok_or(t!("that test is no longer open"))?;
        let suite = self.session.suite.as_ref();
        Ok(match source {
            Source::ProjectVariable => known(suite.and_then(|s| s.projects.get(self.test.as_ref()?.1)).map_or(&[], |p| &p.variables)).ok_or(t!("the project has no variables: add one in its \"Variables\" tab"))?,
            Source::SuiteVariable => known(suite.map_or(&[], |s| &s.variables)).ok_or(t!("the suite has no variables: add one in its \"Variables\" tab"))?,
            Source::Parameter => known(&test.parameters).ok_or(t!("the test has no parameters: add one in the \"Parameters\" tab"))?,
            Source::Variable => known(&test.variables).ok_or(t!("the test has no variables: add one in the \"Variables\" tab"))?,
            Source::Int => if old.trim().parse::<i64>().is_ok() { old } else { "0".into() },
            Source::Float => if old.trim().parse::<f64>().is_ok() { old.trim().into() } else { "0".into() },
            Source::Bool => if old == "False" { old } else { "True".into() },
            Source::Object | Source::Property if f.format == Format::Code && old.starts_with("Aliases") => old,
            Source::Object | Source::Property => self.near(file).object.unwrap_or("Aliases".into()),
            Source::Code => match f.format {
                Format::Text => openguitest_studio::languages::quoted(f.language, &old.replace(|c: char| c.is_control(), " ")),
                Format::Int | Format::Float | Format::Bool | Format::Code => old,
                _ => openguitest_studio::languages::quoted(f.language, ""),
            },
            Source::Text | Source::File => old,
            Source::Column => {
                let project = suite.and_then(|s| s.projects.get(self.test.as_ref()?.1));
                let lists = [(&test.variables[..], Source::Variable), (project.map_or(&[][..], |p| &p.variables), Source::ProjectVariable), (suite.map_or(&[][..], |s| &s.variables), Source::SuiteVariable)];
                let some = lists.iter().find_map(|(l, of)| self.known_columns(l, *of).into_iter().next()
                    // Those of a database are not known: its name has to be typed.
                    .or_else(|| l.iter().find(|d| d.data.is_some()).map(|d| Column { of: *of, variable: d.field.name.clone(), name: "Column".into() }.to_string())));
                some.ok_or(t!("the test has no variables with data: add one in the \"Variables\" tab"))?
            }
            Source::LastResult | Source::Empty => String::new(),
        })
    }
}

enum Setting {
    Check(ObjectCheck),
    /// Another operation, by its identifier, or another kind of step.
    Method(&'static str),
    Kind(&'static str),
    /// What is asked to a process, and what is done with what has been found.
    OfProcess(&'static str),
    OfImage(&'static str),
    OfOcr(&'static str),
    Found(Option<&'static str>),
    /// The object and the method of a call.
    Called(Option<&'static str>, Option<&'static str>),
    /// Another test (`true`) or another routine.
    Another(bool),
    More,
    Less(usize),
    /// Another value, or one less, by its name.
    Given(String),
    Taken(String),
    Wait(&'static str),
}

/// What a value is, in a few letters.
pub(super) fn short(f: &Field) -> &'static str {
    // Without one, it cannot come from another place.
    f.source().map_or("", letters)
}

fn letters(source: Source) -> &'static str {
    match source {
        Source::Text => "abc",
        Source::Int => "123",
        Source::Float => "1,5",
        Source::Bool => t!("yes/no"),
        Source::Parameter => t!("param."),
        Source::Variable => "var.",
        Source::ProjectVariable => t!("v. proj."),
        Source::SuiteVariable => t!("v. suite"),
        Source::Object => t!("object"),
        Source::Property => "prop.",
        Source::Code => "expr.",
        Source::LastResult => t!("last"),
        Source::Column => "col.",
        Source::File => t!("file"),
        Source::Empty => t!("empty"),
    }
}

fn source_name(s: Source) -> &'static str {
    match s {
        Source::Text => t!("text"),
        Source::Int => t!("whole number"),
        Source::Float => "decimal",
        Source::Bool => t!("yes/no"),
        Source::Parameter => t!("parameter"),
        Source::Variable => "variable",
        Source::ProjectVariable => t!("project variable"),
        Source::SuiteVariable => t!("suite variable"),
        Source::Object => t!("object"),
        Source::Property => t!("property"),
        Source::Code => t!("expression"),
        Source::LastResult => t!("last result"),
        Source::Column => t!("column of some data"),
        Source::File => t!("name of a file"),
        Source::Empty => t!("no value"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_steps_follow_the_changes() {
        assert_eq!(shifted(&[1, 4, 2], &[1], 3, 2), [1, 6, 2]);
        assert_eq!(shifted(&[1, 2], &[1], 3, 2), [1, 2]);
        assert_eq!(shifted(&[2, 4], &[1], 0, 2), [2, 4]);
        assert_eq!(shifted(&[5], &[], 5, -3), [2]);
    }
}
