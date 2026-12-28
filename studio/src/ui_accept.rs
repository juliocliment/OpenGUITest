//! From an error of a run to the test: what the program had becomes what the test expects.

use super::*;
use openguitest_studio::table::Shown;
use openguitest_studio::trace::{self, TestResult};

/// What the program had when a step failed, or why it cannot be accepted here.
pub(super) struct Offer {
    file: PathBuf,
    path: Vec<usize>,
    what: Result<What, String>,
}

#[derive(Clone)]
enum What {
    Value(Source, String),
    Table(String, Shown),
}

impl Studio {
    /// After going to the step of an error: whether what it had can be accepted.
    pub(super) fn offer_from(&mut self, result: &TestResult, line: usize, sure: bool) {
        self.offer = None;
        let (Some((file, project)), Some(path)) = (self.test.clone(), self.step.clone()) else { return };
        let Some(step) = self.session.test(&file).and_then(|t| t.step(&path)) else { return };
        let l = &result.log[line];
        let what = match &step.kind {
            Kind::CheckTable(name) => {
                let Some(shown) = l.table.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).map(|v| openguitest_studio::inspect::rows(&v)) else { return };
                let has = self.session.suite.as_ref().and_then(|s| s.projects.get(project)).is_some_and(|p| p.tables.iter().any(|t| t.name.eq_ignore_ascii_case(name)));
                if !has {
                    return;
                }
                Ok(What::Table(name.clone(), shown))
            }
            Kind::CheckProperty | Kind::CompareProperty => {
                let Some(r) = trace::refused(&l.text) else { return };
                let Some(value) = step.field("Value") else { return };
                let same = |a: &str| a.trim() == r.expected || a.trim().replace('.', ",") == r.expected;
                if !sure {
                    Err(t!("It is not certain that the error is of this step: there are other similar ones").into())
                } else if !matches!(r.condition.as_str(), "equal to" | "text that contains") {
                    return;
                } else if !matches!(value.source(), Some(Source::Text | Source::Int | Source::Float | Source::Bool)) {
                    Err(tf!("What it expects comes from {}: it has to be changed there", value.value))
                } else if !same(&value.value) {
                    Err(t!("The step no longer expects the same as in that run").into())
                } else if r.condition == "text that contains" && r.actual.trim().is_empty() {
                    Err(t!("It was empty in the run. Accepting it would leave the check without effect: any text contains it").into())
                } else {
                    Ok(What::Value(r.source, r.actual))
                }
            }
            _ => return,
        };
        self.offer = Some(Offer { file, path, what });
    }

    /// In the values of the step that failed.
    pub(super) fn offer_side(&mut self, ui: &mut Ui, file: &Path, path: &[usize]) {
        let Some(o) = self.offer.as_ref().filter(|o| file_id(&o.file) == file_id(file) && o.path == path) else { return };
        let locked = self.session.locked(file);
        let mut accept = false;
        let said = match &o.what {
            Ok(What::Value(_, v)) if v.is_empty() => t!("It was empty in the run").to_string(),
            Ok(What::Value(_, v)) => tf!("In the run it was '{v}'"; v = v),
            Ok(What::Table(_, s)) => tf!("In the run, the control had {}", plan_ui::count(s.rows.len(), t!("row"), t!("rows"))),
            Err(e) => e.clone(),
        };
        Frame::new().fill(look().notice).corner_radius(4.0).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(said).color(look().text));
            if let Ok(what) = &o.what {
                let (name, hint) = match what {
                    What::Value(..) => (t!("Accept the new value"), t!("The test will expect what there was in the run")),
                    What::Table(..) => (t!("Update the table with that"), t!("Puts in the table what the control had when it failed")),
                };
                accept = ui.add_enabled(!locked, theme::main_button(icon::TICK, name)).on_hover_text(hint).on_disabled_hover_text(t!("The test is read-only")).clicked();
            }
        });
        ui.add_space(6.0);
        if accept {
            self.accept_offer();
        }
    }

    pub(super) fn accept_offer(&mut self) {
        if !self.commit_all() {
            return;
        }
        let Some(o) = self.offer.take() else { return };
        let what = match o.what {
            Ok(w) => w,
            Err(e) => return self.message = Some((false, e)),
        };
        match what {
            What::Value(source, value) => {
                let place = self.session.test(&o.file).and_then(|t| t.step(&o.path)).and_then(|s| s.fields.iter().position(|f| f.name == "Value")).map(|i| Place::Step(o.file.clone(), o.path.clone(), i));
                let Some(place) = place else { return };
                let before = self.session.field(&place).map(|f| f.value.clone()).unwrap_or_default();
                let same = self.session.field(&place).and_then(|f| f.source()) == Some(source);
                let written = if source == Source::Float && !same { value.replace(',', ".") } else { value.clone() };
                let done = if same { self.session.field(&place).map(|f| f.from_edit(&written)).map_or(Ok(()), |v| self.session.set(&place, &v)) } else { self.session.assign(&place, source, &written) };
                // It changes for all of them.
                let users = self.session.suite.as_ref().map_or(0, |s| s.users(&o.file).len());
                let shared = if users > 1 { tf!(". {users} projects use this test"; users = users) } else { String::new() };
                self.message = Some(match done {
                    Ok(()) => (true, tf!("It now expects '{value}', and before, '{before}'{shared}. It has to be saved"; value = value, before = before, shared = shared)),
                    Err(e) => (false, e),
                });
            }
            What::Table(name, shown) => {
                let Some(p) = self.test.as_ref().map(|t| t.1) else { return };
                self.open_table_named(p, &name);
                let Some(file) = self.table.as_ref().map(|t| t.file.clone()) else { return };
                self.bring_into(&file, &shown, false);
                self.failed_table = Some((file, shown));
            }
        }
    }

    /// Beside a table that has just been changed with what its control had in a run.
    pub(super) fn failed_side(&mut self, ui: &mut Ui, file: &Path) {
        let Some((_, shown)) = self.failed_table.as_ref().filter(|f| file_id(&f.0) == file_id(file)) else { return };
        let mut bring = false;
        Frame::new().fill(look().notice).corner_radius(4.0).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tf!("When it failed, the control had {}", plan_ui::count(shown.rows.len(), t!("row"), t!("rows")))).color(look().text));
            bring = ui.button(t!("Put all those rows")).on_hover_text(t!("Also those that the table does not look at. Removes the ones that the control did not have")).clicked();
        });
        ui.add_space(8.0);
        if bring && self.set_aside() {
            let shown = shown_of(&self.failed_table);
            self.bring_into(file, &shown, true);
        }
    }
}

fn shown_of(f: &Option<(PathBuf, Shown)>) -> Shown {
    f.as_ref().map(|f| f.1.clone()).unwrap_or_default()
}
