//! The scenarios of a project: its files, what is written in one of them, and the steps that no function answers.

use super::*;
use openguitest_studio::gherkin::{self, Feature, Unanswered};
use openguitest_studio::runner::Scope;
use openguitest_studio::suite::ExtraKind;

/// Room for what is said of the file, at its right.
const SIDE: f32 = 340.0;

#[derive(Default)]
pub(super) struct Scenarios {
    /// The name of the one that is going to be made.
    pub(super) typed: String,
    /// What has been read of the files of a list, with the changes that there were.
    read: Option<(PathBuf, u64, Vec<Read>)>,
    /// The functions of the scripts, of the same moment.
    functions: Vec<(String, gherkin::Written)>,
}

#[derive(Clone)]
struct Read {
    name: String,
    file: PathBuf,
    feature: Result<Feature, String>,
    left: Vec<Unanswered>,
}

enum Act {
    New,
    Existing,
    See(usize),
    Remove(usize),
    Plan(usize, Option<String>),
    Go(usize),
    Write(PathBuf, Vec<usize>),
    /// A script for the functions, that is not there.
    Script,
    Open(String),
    /// The unit and the line of a function.
    Function(String, usize),
    /// All the scenarios of the file, or one of them.
    Run(usize, Option<String>),
}

/// The words of Gherkin, the comments, the tags and the values, each one with its colour.
pub(super) fn coloured(text: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut add = |t: &str, color: Color32| if !t.is_empty() { job.append(t, 0.0, egui::TextFormat { font_id: FontId::monospace(13.5), color, ..Default::default() }) };
    let language = gherkin::language_of(text);
    let mut long = false;
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        let lead = line.len() - start.len();
        if start.starts_with("\"\"\"") || start.starts_with("```") {
            long = !long;
            add(line, look().value);
        } else if long {
            add(line, look().value);
        } else if start.starts_with('#') {
            add(line, look().comment);
        } else if start.starts_with('@') {
            add(line, look().warn);
        } else {
            let end = lead + gherkin::keyword_of(language, start).map_or(0, |k| k.0);
            add(&line[..end], look().keyword);
            let mut rest = &line[end..];
            while let Some(from) = rest.find(['"', '<']) {
                let close = if rest[from..].starts_with('"') { '"' } else { '>' };
                let Some(to) = rest[from + 1..].find(close).map(|e| from + e + 2) else { break };
                add(&rest[..from], look().text);
                add(&rest[from..to], look().value);
                rest = &rest[to..];
            }
            add(rest, look().text);
        }
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

impl Studio {
    /// Makes the list of a project that does not have it, and shows it.
    pub(super) fn open_scenarios(&mut self, p: usize) {
        self.message = None;
        if let Err(e) = self.rearrange(|s| s.session.create_scenarios(p)) {
            self.message = Some((false, e));
            return;
        }
        if let Some(e) = self.scenarios_at(p) {
            self.choose(Chosen::Extra(p, e));
        }
    }

    pub(super) fn scenarios_at(&self, p: usize) -> Option<usize> {
        self.projects().get(p)?.extras.iter().position(|x| x.kind == ExtraKind::Scenarios)
    }

    /// Shows what an entry of the plan runs.
    pub(super) fn see_scenario(&mut self, p: usize, feature: &str, one: Option<&str>) {
        let Some(e) = self.scenarios_at(p) else { return };
        let Some((i, file)) = self.projects()[p].extras[e].entries.iter().enumerate().find(|(_, x)| x.name.eq_ignore_ascii_case(feature)).and_then(|(i, x)| Some((i, x.file.clone()?))) else { return };
        self.see_stored(p, e, i);
        let line = one.and_then(|n| self.session.feature(&file).ok()?.scenarios.iter().find(|s| s.name == n).map(|s| s.line));
        self.stored.go = line.map(|l| (file, l));
    }

    pub(super) fn are_scenarios(&self, p: usize, e: usize) -> bool {
        self.projects().get(p).and_then(|x| x.extras.get(e)).is_some_and(|x| x.kind == ExtraKind::Scenarios)
    }

    /// The file of scenarios that is being seen.
    pub(super) fn feature_seen(&self) -> Option<PathBuf> {
        let (Some(Chosen::Extra(p, e)), Some((q, f, i))) = (&self.chosen, self.stored_at) else { return None };
        ((p, e) == (&q, &f) && self.are_scenarios(q, f)).then(|| self.projects()[q].extras[f].entries.get(i)?.file.clone())?
    }

    /// After going to the scenarios of a project: one of its files, or all of them.
    pub(super) fn land(&mut self) {
        let going = self.going.take();
        if let Some(Chosen::Extra(p, e)) = self.chosen && self.are_scenarios(p, e) {
            self.stored_at = going.filter(|g| (g.0, g.1) == (p, e));
        }
    }

    /// Before going to a tab: its file, when it is one of scenarios. Nothing if it is no longer in the list.
    pub(super) fn head_for(&mut self, chosen: &Chosen, feature: Option<&Path>) {
        let Chosen::Extra(p, e) = *chosen else { return };
        let at = feature.and_then(|f| self.projects().get(p)?.extras.get(e)?.entries.iter().position(|x| x.file.as_ref().is_some_and(|x| file_id(x) == f)));
        self.going = at.map(|i| (p, e, i));
    }

    /// One of the files of a list, and one of its lines.
    pub(super) fn see_line_of_scenarios(&mut self, p: usize, e: usize, file: &Path, line: Option<usize>) {
        let Some(i) = self.projects()[p].extras[e].entries.iter().position(|x| x.file.as_ref().is_some_and(|f| file_id(f) == file_id(file))) else { return };
        self.see_stored(p, e, i);
        self.stored.go = line.map(|l| (file.into(), l));
    }

    pub(super) fn scenarios_view(&mut self, ui: &mut Ui, p: usize, e: usize) {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let Some(extra) = project.extras.get(e) else { return };
        let (list, version) = (extra.path.clone(), self.session.version);
        if self.scenarios.read.as_ref().is_none_or(|r| r.0 != list || r.1 != version) {
            let functions = self.session.functions(project);
            let all = extra.entries.iter().map(|x| {
                let file = x.file.clone().unwrap_or_default();
                let feature = self.session.feature(&file);
                let left = feature.as_ref().map(|f| gherkin::unanswered(&functions, f)).unwrap_or_default();
                Read { name: x.name.clone(), file, feature, left }
            }).collect();
            self.scenarios.read = Some((list.clone(), version, all));
            self.scenarios.functions = functions;
        }
        let all = self.scenarios.read.as_ref().map(|r| r.2.clone()).unwrap_or_default();
        let (locked, modified) = (self.session.locked(&list), self.session.is_modified(&list));
        let only = self.stored_at.filter(|s| (s.0, s.1) == (p, e) && s.2 < all.len()).map(|s| s.2);
        let about = match only.map(|i| &all[i]) {
            None => plan_ui::count(all.len(), t!("file"), t!("files")),
            Some(r) => r.feature.as_ref().map(|f| plan_ui::count(f.scenarios.len(), t!("scenario"), t!("scenarios"))).unwrap_or_default(),
        };
        let (name, modified) = only.map_or(("Scenarios", modified), |i| (all[i].name.as_str(), self.session.is_modified(&all[i].file)));
        heading(ui, icon::LIST, look().accent, name, modified, &about, |ui| {
            beside(ui, &about, look().dim).map(|r| r.on_hover_text(t!("Tests written in Gherkin")));
        });
        let act = match only {
            Some(i) => self.scenario_file(ui, p, &all[i], i),
            None => self.scenario_files(ui, &list, &all, locked),
        };
        if let Some(act) = act {
            self.scenario_act(p, e, &all, only, act);
        }
    }

    /// All the files, and what is missing in each one.
    fn scenario_files(&mut self, ui: &mut Ui, list: &Path, all: &[Read], locked: bool) -> Option<Act> {
        let mut act = None;
        if !locked {
            ui.horizontal(|ui| {
                let r = ui.add(TextEdit::singleline(&mut self.scenarios.typed).hint_text(t!("Name of the new one")).desired_width(220.0));
                let there = !self.scenarios.typed.trim().is_empty();
                let entered = there && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.add_enabled(there, theme::button(icon::ADD, t!("Create"))).clicked() || entered {
                    act = Some(Act::New);
                }
                if ui.add(theme::button(icon::OPEN, t!("Add one that exists…"))).on_hover_text(t!("A .feature file. It is copied next to the others")).clicked() {
                    act = Some(Act::Existing);
                }
            });
            ui.add_space(8.0);
        }
        ScrollArea::vertical().id_salt(("scenarios", list)).auto_shrink(false).show(ui, |ui| {
            if all.is_empty() {
                ui.label(RichText::new(t!("There are no scenarios yet")).color(look().dim));
            }
            for (i, r) in all.iter().enumerate() {
                Frame::new().fill(look().panel).corner_radius(6.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if ui.link(RichText::new(&r.name).font(FontId::new(16.0, theme::bold()))).on_hover_text(r.file.display().to_string()).clicked() {
                            act = Some(Act::See(i));
                        }
                        if let Ok(f) = &r.feature {
                            ui.label(RichText::new(plan_ui::count(f.scenarios.len(), t!("scenario"), t!("scenarios"))).color(look().dim));
                        }
                        if locked {
                            return;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(theme::button(icon::CLOSE, t!("Remove…"))).on_hover_text(t!("It is taken out of the project. Its file stays on the disk")).clicked() {
                                act = Some(Act::Remove(i));
                            }
                            if ui.add(theme::button(icon::ADD, t!("To the plan"))).on_hover_text(t!("All its scenarios, as an entry of the execution plan")).clicked() {
                                act = Some(Act::Plan(i, None));
                            }
                        });
                    });
                    match &r.feature {
                        Err(e) => drop(ui.label(RichText::new(e).color(look().bad))),
                        Ok(f) => {
                            if f.name != r.name {
                                ui.label(&f.name);
                            }
                            if !r.left.is_empty() {
                                ui.label(RichText::new(left_said(&r.left)).color(look().warn));
                            }
                        }
                    }
                });
                ui.add_space(6.0);
            }
        });
        act
    }

    /// One of the files: its text, and at its right what it has and what it lacks.
    fn scenario_file(&mut self, ui: &mut Ui, p: usize, r: &Read, i: usize) -> Option<Act> {
        let (mut act, mut back) = (None, false);
        ui.horizontal(|ui| {
            if ui.add(theme::button(icon::LEFT, t!("All of them"))).clicked() {
                back = true;
            }
            let Ok(feature) = &r.feature else { return };
            ui.add_space(12.0);
            // As in TestComplete, by where the cursor is.
            let line = document_ui::cursor_line(ui.ctx(), &r.file, &self.session.script_text(&r.file).unwrap_or_default());
            let one = feature.scenarios.iter().rfind(|s| s.line <= line).filter(|s| !s.name.is_empty());
            if ui.add(theme::button(icon::PLAY, if one.is_some() { t!("Run this scenario") } else { t!("Run this file") })).on_hover_text(t!("The scenario where the cursor is or, out of all of them, the whole file")).clicked() {
                act = Some(Act::Run(i, one.map(|s| s.name.clone())));
            }
            let function = Session::step_at(feature, line).and_then(|s| self.session.function_of(&self.scenarios.functions, &s));
            if ui.add_enabled(function.is_some(), theme::button(icon::CODE, t!("Go to its function"))).on_hover_text(t!("The one that does the step where the cursor is")).clicked() {
                act = function.map(|(unit, line)| Act::Function(unit, line));
            }
        });
        if back && self.commit_document() && let Some(all) = self.chosen.clone() {
            self.choose(all);
            return None;
        }
        ui.add_space(6.0);
        let project = &self.projects()[p];
        let (language, planned) = (project.language, !self.session.locked(&project.path));
        // The script that already has some goes first: the new ones belong there.
        let own = self.scenarios.functions.first().map(|f| f.0.clone());
        let script = own.and_then(|n| project.scripts.iter().find(|s| s.name == n)).or(project.scripts.first()).map(|s| (s.name.clone(), s.path.clone()));
        let room = ui.available_size();
        let side = SIDE.min(room.x * 0.45);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(room.x - side - 14.0, room.y), Layout::top_down(Align::Min), |ui| self.document_view(ui, &r.file));
            ui.allocate_ui_with_layout(egui::vec2(side, room.y), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt(("scenario side", &r.file)).auto_shrink(false).show(ui, |ui| {
                    let feature = match &r.feature {
                        Ok(f) => f,
                        Err(e) => return drop(ui.label(RichText::new(e).color(look().bad))),
                    };
                    if !r.left.is_empty() {
                        ui.label(RichText::new(left_said(&r.left)).color(look().warn));
                        for u in &r.left {
                            let hint = if u.functions == 0 { t!("No function of the scripts answers it").to_string() } else { tf!("{n} functions answer it: there has to be only one"; n = u.functions) };
                            if ui.add(egui::Label::new(u.step.written()).truncate().sense(egui::Sense::click())).on_hover_text(hint).clicked() {
                                act = Some(Act::Go(u.step.line));
                            }
                        }
                        let missing: Vec<usize> = r.left.iter().filter(|u| u.functions == 0).map(|u| u.step.line).collect();
                        if language.is_none() {
                            ui.label(RichText::new(t!("TestComplete does not have scenarios in DelphiScript: the project has to be of another language")).color(look().warn));
                        } else if let Some((name, path)) = script.as_ref().filter(|_| !missing.is_empty()) {
                            if ui.add(theme::button(icon::CODE, &tf!("Write their functions in {name}"; name = name))).on_hover_text(t!("One for each step, that only says that it is not done yet")).clicked() {
                                act = Some(Act::Write(path.clone(), missing));
                            }
                        } else if !missing.is_empty() && ui.add(theme::button(icon::CODE, t!("Create a script for them"))).clicked() {
                            act = Some(Act::Script);
                        }
                        ui.add_space(10.0);
                    } else if let Some((name, _)) = script.as_ref().filter(|_| !feature.scenarios.is_empty()) {
                        if ui.link(tf!("All its steps have a function: see {name}"; name = name)).clicked() {
                            act = Some(Act::Open(name.clone()));
                        }
                        ui.add_space(10.0);
                    }
                    for s in &feature.scenarios {
                        ui.horizontal(|ui| {
                            if theme::small_tool(ui, icon::PLAY, t!("Run it"), true) {
                                act = Some(Act::Run(i, Some(s.name.clone())));
                            }
                            if planned && theme::small_tool(ui, icon::ADD, t!("Add to the execution plan"), true) {
                                act = Some(Act::Plan(i, Some(s.name.clone())));
                            }
                            let name = RichText::new(if s.name.is_empty() { t!("without a name") } else { &s.name }).color(look().strong);
                            let tags = feature.tags_of(s).iter().map(|t| format!("@{t}")).collect::<Vec<_>>().join(" ");
                            let r = ui.add(egui::Label::new(name).truncate().sense(egui::Sense::click()));
                            if (if tags.is_empty() { r } else { r.on_hover_text(tags) }).clicked() {
                                act = Some(Act::Go(s.line));
                            }
                        });
                    }
                });
            });
        });
        act
    }

    fn scenario_act(&mut self, p: usize, e: usize, all: &[Read], only: Option<usize>, act: Act) {
        if !self.commit_document() {
            return;
        }
        self.message = None;
        let now = only.and_then(|i| all.get(i));
        let done: Result<Option<String>, String> = match act {
            Act::See(i) => {
                self.see_stored(p, e, i);
                Ok(None)
            }
            Act::Go(line) => {
                self.stored.go = now.map(|r| (r.file.clone(), line));
                Ok(None)
            }
            Act::Open(name) => {
                self.open_routine(p, &name, "");
                Ok(None)
            }
            Act::Function(unit, line) => {
                self.open_line(p, &unit, line);
                Ok(None)
            }
            Act::Run(i, one) => {
                let title = tf!("Only {}", one.as_deref().unwrap_or(&all[i].name));
                if self.busy() {
                    Err(t!("There is already a run in progress: stop it first").into())
                } else {
                    self.start_run(Scope::Scenarios(p, all[i].name.clone(), one), title);
                    return;
                }
            }
            Act::New => {
                let name = self.scenarios.typed.trim().to_string();
                self.rearrange(|s| s.session.add_feature(p, &name, None)).map(|_| {
                    self.scenarios.typed.clear();
                    self.see_stored(p, e, all.len());
                    None
                })
            }
            Act::Existing => {
                let files = files::choose_existing(t!("Add scenarios"), &[("Gherkin", "feature")], self.session.home().as_deref());
                files.iter().try_for_each(|f| self.rearrange(|s| s.session.add_feature(p, &name_of(f), Some(f))).map(drop)).map(|()| None)
            }
            Act::Remove(i) => return self.ask_to_remove(Node::Stored(p, e, i)),
            Act::Plan(i, one) => self.rearrange(|s| s.session.plan_scenario(p, &all[i].name, one.as_deref())).map(|()| Some(tf!("{} added to the plan", one.as_deref().unwrap_or(&all[i].name)))),
            Act::Write(script, lines) => match now {
                Some(r) => self.rearrange(|s| s.session.write_functions(&script, &r.file, &lines)).map(|n| Some(if n == 1 { tf!("1 function written in {}. It has to be filled in", name_of(&script)) } else { tf!("{n} functions written in {}. They have to be filled in", name_of(&script); n = n) })),
                None => Ok(None),
            },
            Act::Script => {
                let language = self.projects()[p].language;
                let folder = self.session.folders_of(p, ListKind::Scripts).into_iter().next();
                match folder {
                    Some(f) => self.rearrange(|s| s.session.create_script_in(p, "StepDefinitions", &f, language)).map(|_| None),
                    None => Err(t!("it is no longer there").into()),
                }
            }
        };
        match done {
            Ok(said) => self.message = said.map(|s| (true, s)),
            Err(e) => self.message = Some((false, e)),
        }
    }
}

fn left_said(left: &[Unanswered]) -> String {
    let (none, many) = (left.iter().filter(|u| u.functions == 0).count(), left.iter().filter(|u| u.functions > 0).count());
    let mut out = Vec::new();
    if none > 0 {
        out.push(plan_ui::count(none, t!("step without a function"), t!("steps without a function")));
    }
    if many > 0 {
        out.push(plan_ui::count(many, t!("step with several functions"), t!("steps with several functions")));
    }
    out.join(", ")
}
