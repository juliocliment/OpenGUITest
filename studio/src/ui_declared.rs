//! The tabs below a test, as in TestComplete: its steps, its variables and its parameters.

use super::*;
use eframe::egui::{Stroke, vec2};
use openguitest_formats::secrets;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) enum Side {
    #[default]
    Steps,
    Variables,
    Parameters,
    /// Of a project.
    Properties,
}

enum Do {
    Add,
    /// The window of the data, for a new variable or for one that already is.
    Data(Option<usize>),
    Up,
    Down,
    Remove,
    Type(usize, Type),
    Uses(String),
}

const ROW_HEIGHT: f32 = 30.0;

fn type_name(t: Type) -> &'static str {
    match t {
        Type::Text => t!("text"),
        Type::Int => t!("whole number"),
        Type::Float => "decimal",
        Type::Bool => t!("yes/no"),
    }
}

/// Width of each column: number, name, kind, optional or kept, value, description and uses. `marked`, whether there is the fourth one.
fn widths(room: f32, marked: bool) -> [f32; 7] {
    const NUMBER: f32 = 34.0;
    const KIND: f32 = 106.0;
    const USES: f32 = 74.0;
    let optional = if marked { 72.0 } else { 0.0 };
    let left = (room - NUMBER - KIND - USES - optional - 6.0 * 6.0).max(240.0);
    [NUMBER, left * 0.36, KIND, optional, left * 0.30, left * 0.34, USES]
}

impl Studio {
    /// Shows a tab, for the captures.
    pub fn show_side(&mut self, name: &str) {
        self.follow = false;
        self.side = match name {
            "variables" => Side::Variables,
            "properties" => Side::Properties,
            _ => Side::Parameters,
        };
    }

    /// The tabs themselves.
    pub(super) fn sides(&mut self, ui: &mut Ui) {
        let test = self.test.as_ref().and_then(|(f, _)| self.session.test(f));
        let project = match &self.chosen {
            Some(Chosen::Project(p) | Chosen::Item(p, _)) => self.session.suite.as_ref().and_then(|s| s.projects.get(*p)),
            _ => None,
        };
        let suite = self.session.suite.as_ref().filter(|_| self.chosen == Some(Chosen::Suite));
        let list = match (test, project) {
            (Some(t), _) => vec![
                (Side::Steps, icon::LIST, t!("Steps").to_string()),
                (Side::Variables, icon::TAG, format!("Variables ({})", t.variables.len())),
                (Side::Parameters, icon::SLIDERS, tf!("Parameters ({})", t.parameters.len())),
            ],
            (_, Some(p)) => vec![
                (Side::Steps, icon::LIST, t!("Execution plan").to_string()),
                (Side::Variables, icon::TAG, format!("Variables ({})", p.variables.len())),
                (Side::Properties, icon::SLIDERS, t!("Properties").to_string()),
            ],
            _ => match suite {
                Some(s) => vec![(Side::Steps, icon::LIST, t!("Projects of the suite").to_string()), (Side::Variables, icon::TAG, format!("Variables ({})", s.variables.len()))],
                None => return,
            },
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let shown: Vec<_> = list.iter().map(|(side, symbol, name)| (*symbol, name.clone(), self.side == *side)).collect();
            if let Some(i) = theme::sides(ui, &shown).filter(|_| self.set_aside()) {
                self.side = list[i].0;
                self.declared_row = 0;
                self.variable_uses = None;
            }
        });
    }

    /// A password is written, but never seen.
    fn password(&mut self, ui: &mut Ui, place: &Place, file: &Path, written: &str) {
        let known = secrets::read(written).is_some();
        let mut text = self.typing.as_ref().filter(|t| t.place == *place).map_or_else(String::new, |t| t.text.clone());
        let room = ui.available_width() - if known { 0.0 } else { 26.0 };
        let hint = RichText::new("••••••••").color(if known { look().strong } else { look().faint });
        let id = ui.make_persistent_id(place);
        let r = ui.add_enabled(!self.session.locked(file), TextEdit::singleline(&mut text).id(id).password(true).hint_text(hint).desired_width(room).background_color(look().field_over_back).text_color(look().strong));
        if r.changed() {
            self.typing = Some(Typing { place: place.clone(), text, error: None });
        }
        if !known {
            let (at, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
            theme::paint_symbol(ui.painter(), at.center(), icon::WARNING, 14.0, look().warn);
            ui.interact(at, id.with("why"), egui::Sense::hover()).on_hover_text(t!("It is not written as TestComplete 15 does, and cannot be read. Type it again to be able to run the tests that use it"));
        }
        if self.typing.as_ref().is_some_and(|t| t.place == *place) {
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                self.typing = None;
                self.message = None;
            } else if r.lost_focus() {
                self.set_aside();
            }
        }
        r.on_hover_text(t!("To change it, type the new one and Enter. It cannot be seen. It is stored in the project as TestComplete does"));
    }

    pub(super) fn project_variables(&mut self, ui: &mut Ui, p: usize) {
        let Some((name, file)) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)).map(|p| (p.name.clone(), p.path.clone())) else { return };
        heading(ui, icon::PROJECT, look().warn, &name, self.session.is_modified(&file), "", |_| {});
        self.declared_view(ui, &file, true);
    }

    pub(super) fn suite_variables(&mut self, ui: &mut Ui) {
        let Some((name, file)) = self.session.suite.as_ref().map(|s| (s.name.clone(), s.path.clone())) else { return };
        heading(ui, icon::SUITE, look().accent, &name, self.session.is_modified(&file), "", |_| {});
        self.declared_view(ui, &file, true);
    }

    /// Variables or parameters of a test, in a table where everything is changed in its place.
    pub(super) fn declared_view(&mut self, ui: &mut Ui, file: &Path, variable: bool) {
        let Some(list) = self.session.declared(file, variable) else { return };
        let group = if variable { "Variables" } else { "Parameters" };
        let of_suite = self.session.is_suite(file);
        let project = self.session.project_at(file);
        let rows: Vec<(String, &'static str, usize)> = match (self.session.test(file), project) {
            (Some(test), _) => list.iter().map(|d| (d.field.name.clone(), d.kind, test.uses(&d.field.name, group))).collect(),
            (_, p) if p.is_some() || of_suite => {
                // It takes reading all the tests of the project: only when it is entered, or its variables change.
                let names: Vec<String> = list.iter().map(|d| d.field.name.clone()).collect();
                if !self.variable_uses.as_ref().is_some_and(|u| u.0 == file && u.1 == names) {
                    let uses = names.iter().map(|n| p.map_or_else(|| self.session.uses_of_suite_variable(n), |p| self.session.uses_of_variable(p, n)).len()).collect();
                    self.variable_uses = Some((file.into(), names, uses));
                }
                let uses = self.variable_uses.as_ref().map_or(&[][..], |u| &u.2);
                list.iter().zip(uses).map(|(d, n)| (d.field.name.clone(), d.kind, *n)).collect()
            }
            _ => return,
        };
        // A table is not changed into something else.
        let tables: Vec<bool> = list.iter().map(|d| d.data.is_some() || d.inside.is_some()).collect();
        let inside: Vec<Option<[usize; 2]>> = list.iter().map(|d| d.inside.as_ref().map(|t| [t.rows.len(), t.columns.len()])).collect();
        let hidden: Vec<Option<String>> = list.iter().map(|d| d.secret.then(|| d.field.value.clone())).collect();
        self.declared_row = self.declared_row.min(rows.len().saturating_sub(1));
        let locked = self.session.locked(file);
        let mut done = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if !locked {
                if ui.add(theme::button(icon::ADD, if variable { t!("Add variable") } else { t!("Add parameter") })).clicked() {
                    done = Some(Do::Add);
                }
                if variable && self.session.test(file).is_some() && ui.add(theme::button(icon::TABLE, t!("Data…"))).on_hover_text(t!("A variable with the rows of a file or of a database, for a \"Data-Driven Loop\"")).clicked() {
                    done = Some(Do::Data(None));
                }
                let (at, some) = (self.declared_row, !rows.is_empty());
                for (symbol, name, on, d) in [
                    (icon::UP, t!("Up"), some && at > 0, Do::Up), (icon::DOWN, t!("Down"), some && at + 1 < rows.len(), Do::Down),
                    (icon::DELETE, if variable { t!("Remove the variable") } else { t!("Remove the parameter") }, some, Do::Remove),
                ] {
                    if theme::tool(ui, symbol, name, "", on) {
                        done = Some(d);
                    }
                }
                ui.add_space(8.0);
            }
            let hint = if of_suite { t!("Values that all the projects of the suite share, in the code: ProjectSuite.Variables.Name") } else if project.is_some() { t!("Values that all the tests of the project share") } else if variable { t!("Values that change while the test runs") } else { t!("What the test receives from whoever calls it, or from the plan of the project") };
            ui.add(egui::Label::new(RichText::new(hint).small().color(look().dim)).truncate());
        });
        ui.add_space(4.0);
        // Those of a test end with it.
        let kept = variable && self.session.test(file).is_none();
        let sizes = widths(ui.available_width() - 14.0, !variable || kept);
        let cell = |ui: &mut Ui, i: usize, add: &mut dyn FnMut(&mut Ui)| {
            if sizes[i] > 0.0 {
                ui.allocate_ui_with_layout(vec2(sizes[i], ROW_HEIGHT - 4.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_width(sizes[i]);
                    add(ui);
                });
            }
        };
        Frame::new().fill(look().raised).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (i, name) in ["", t!("Name"), t!("Type¦kind"), t!("Optional"), t!("Default value"), t!("Description"), t!("Used in")].iter().enumerate() {
                    let name = match i {
                        4 if variable => t!("Initial value"),
                        3 if kept => t!("Persistent"),
                        _ => name,
                    };
                    cell(ui, i, &mut |ui| {
                        ui.add_space(4.0);
                        ui.label(RichText::new(name).small().color(look().dim));
                    });
                }
            });
        });
        ScrollArea::vertical().id_salt((file, variable)).auto_shrink(false).show(ui, |ui| {
            if rows.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(if of_suite { t!("This suite has no variables") } else if project.is_some() { t!("This project has no variables") } else if variable { t!("This test has no variables") } else { t!("This test has no parameters") }).color(look().dim));
            }
            ui.spacing_mut().item_spacing.y = 4.0;
            for (i, (name, kind, uses)) in rows.iter().enumerate() {
                let value = if variable { Place::Variable(file.into(), i) } else { Place::Parameter(file.into(), i) };
                let area = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    cell(ui, 0, &mut |ui| {
                        if ui.add_sized([sizes[0], 24.0], Button::new(RichText::new((i + 1).to_string()).small().color(look().dim)).selected(self.declared_row == i).stroke(Stroke::NONE)).clicked() {
                            self.declared_row = i;
                        }
                    });
                    cell(ui, 1, &mut |ui| self.input(ui, &Place::DeclaredName(file.into(), variable, i), f32::INFINITY));
                    cell(ui, 2, &mut |ui| {
                        ui.add_enabled_ui(!locked && hidden[i].is_none() && !tables[i], |ui| {
                            ComboBox::from_id_salt(("kind", variable, i)).selected_text(*kind).width(sizes[2]).show_ui(ui, |ui| {
                                for t in Type::ALL {
                                    if ui.selectable_label(type_name(t) == *kind, type_name(t)).clicked() && type_name(t) != *kind {
                                        done = Some(Do::Type(i, t));
                                    }
                                }
                            });
                        });
                    });
                    cell(ui, 3, &mut |ui| {
                        let place = if kept { Place::Kept(file.into(), i) } else { Place::Optional(file.into(), i) };
                        let hint = if kept { t!("TestComplete keeps its last value in this computer, and the next run begins with it. Here each run begins with the initial value") } else { t!("Whoever calls the test may not give it a value: it uses the default one") };
                        let Some(mut on) = self.session.field(&place).map(|f| f.value == "True") else { return };
                        ui.add_space(18.0);
                        let r = ui.add_enabled(!locked, egui::Checkbox::without_text(&mut on)).on_hover_text(hint);
                        if r.changed() && self.commit() {
                            if let Err(e) = self.set(&place, if on { "True" } else { "False" }) {
                                self.message = Some((false, e));
                            }
                        }
                    });
                    cell(ui, 4, &mut |ui| match &hidden[i] {
                        Some(written) => self.password(ui, &value, file, written),
                        None if let Some([of_rows, of_columns]) = inside[i] => {
                            if of_columns > 0 && theme::tool(ui, icon::TABLE, t!("See its rows"), "", true) {
                                self.seeing_rows = Some((file.into(), i));
                            }
                            let size = format!("{}, {}", plan_ui::count(of_rows, t!("row"), t!("rows")), plan_ui::count(of_columns, t!("column"), t!("columns")));
                            ui.add(egui::Label::new(RichText::new(size).color(look().text)).truncate()).on_hover_text(t!("The rows are in the variable, and here they are only seen: they are changed in TestComplete"));
                        }
                        None => {
                            if tables[i] && !locked && theme::tool(ui, icon::EDIT, t!("Where the data come from"), "", true) {
                                done = Some(Do::Data(Some(i)));
                            }
                            self.input(ui, &value, f32::INFINITY);
                        }
                    });
                    cell(ui, 5, &mut |ui| self.input(ui, &Place::DeclaredNote(file.into(), variable, i), f32::INFINITY));
                    cell(ui, 6, &mut |ui| {
                        if *uses == 0 {
                            ui.label(RichText::new(t!("unused")).small().color(look().faint));
                        } else if ui.link(RichText::new(if project.is_some() || of_suite { plan_ui::count(*uses, t!("file"), t!("files")) } else { plan_ui::count(*uses, t!("step"), t!("steps")) }).small()).on_hover_text(t!("See where")).clicked() {
                            done = Some(Do::Uses(name.clone()));
                        }
                    });
                }).response.rect;
                // The one in which something is being typed is the chosen one.
                if ui.input(|x| x.pointer.any_pressed() && x.pointer.interact_pos().is_some_and(|p| area.contains(p))) {
                    self.declared_row = i;
                }
            }
        });
        if let Some(d) = done.filter(|_| self.commit()) {
            self.declared_done(ui.ctx(), file, variable, d);
        }
    }

    fn declared_done(&mut self, ctx: &egui::Context, file: &Path, variable: bool, what: Do) {
        self.message = None;
        let at = self.declared_row;
        let count = self.session.declared(file, variable).map_or(0, <[_]>::len);
        let result = match what {
            Do::Add => {
                let base = if variable { "Var" } else { "Param" };
                let taken = |n: &String| self.session.declared(file, variable).unwrap_or_default().iter().any(|d| d.field.name.eq_ignore_ascii_case(n));
                let name = (1..).map(|n| format!("{base}{n}")).find(|n| !taken(n)).unwrap();
                let done = if variable { self.session.add_variable(file, &name, Type::Text) } else { self.session.add_parameter(file, &name, Type::Text) };
                done.map(|_| {
                    self.declared_row = count;
                    // Ready to be given its name.
                    self.fresh_name = Some(Place::DeclaredName(file.into(), variable, count));
                    ctx.request_repaint();
                })
            }
            Do::Data(index) => {
                let data = index.and_then(|i| self.session.declared(file, variable)?.get(i)?.data.clone());
                // What is not understood would be lost.
                match data.as_ref().filter(|d| !d.more.is_empty() || d.from == openguitest_studio::keyword::Origin::Unknown) {
                    Some(d) => Err(tf!("The connection has something that Studio does not know, and that would be lost: {}", if d.more.is_empty() { t!("where its rows come from").into() } else { d.more.join(", ") })),
                    None => {
                        self.asking_data = Some(data_ui::AskingData::new(file, index, data.as_ref()));
                        Ok(())
                    }
                }
            }
            Do::Up => self.session.move_declared(file, variable, at, true).map(|_| self.declared_row = at.saturating_sub(1)),
            Do::Down => self.session.move_declared(file, variable, at, false).map(|_| self.declared_row = (at + 1).min(count.saturating_sub(1))),
            Do::Remove => if variable { self.session.remove_variable(file, at) } else { self.session.remove_parameter(file, at) }.map_err(|e| tf!("Not removed: {e}"; e = e)),
            Do::Type(i, t) => {
                let name = self.session.declared(file, variable).and_then(|l| l.get(i)).map(|d| d.field.name.clone()).unwrap_or_default();
                self.session.retype_declared(file, variable, i, t).map(|_| {
                    let given = if variable { vec![] } else { self.session.callers(file, &name) };
                    if !given.is_empty() {
                        let names = given.iter().map(|f| name_of(f)).collect::<Vec<_>>().join(", ");
                        self.message = Some((true, tf!("Changed. {} {} a value to {name}: check that it is still valid ({names})", plan_ui::count(given.len(), "test", "tests"), if given.len() == 1 { t!("gives") } else { t!("give") }; name = name, names = names)));
                    }
                })
            }
            Do::Uses(name) if self.session.project_at(file).is_some() || self.session.is_suite(file) => {
                self.search_for(&name);
                Ok(())
            }
            Do::Uses(name) => {
                self.side = Side::Steps;
                self.search = name;
                Ok(())
            }
        };
        if let Err(e) = result {
            self.message = Some((false, e));
        }
    }
}
