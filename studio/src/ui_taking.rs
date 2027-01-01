//! Tables brought from a control of the program that is open: new ones, and those that exist, up to date.

use super::*;
use super::lists_ui::Asking;
use openguitest_studio::mapping;
use openguitest_studio::namemap::Map;
use openguitest_studio::table::{self, Shown, Table};

/// Rows of a new table: longer ones are of no use to compare.
const MOST: usize = 1000;

/// What is being read of the program, and what for.
pub(super) enum Taking {
    /// A new table with what a control has.
    New { alias: String, chain: Result<Vec<mapping::Control>, String> },
    /// A table that exists. First, the control has to be found.
    Again { file: PathBuf, alias: String, map: Box<Map>, whole: bool, found: bool },
}

/// What a control has, for the window that asks for the name of the new table.
pub(super) struct Taken {
    shown: Shown,
    chain: Result<Vec<mapping::Control>, String>,
    /// Also the step that compares it, in the test that is open.
    step: bool,
}

impl Studio {
    /// Asks for what the control chosen in the inspector has.
    pub(super) fn table_from(&mut self, object: u64, alias: &str, chain: Result<Vec<mapping::Control>, String>) {
        self.table_name = self.table_name.take().filter(|n| n.0 == object);
        self.taking = Some(Taking::New { alias: alias.into(), chain });
        self.ask_rows(object);
    }

    pub(super) fn bring_buttons(&mut self, ui: &mut Ui, file: &Path, t: &Table, editable: bool) {
        let alias = t.object.as_ref().map(|o| o.value.trim().to_string()).unwrap_or_default();
        let some = t.partial || t.columns.iter().any(|c| c.key);
        let on = editable && self.taking.is_none() && !alias.is_empty();
        let mut bring = None;
        ui.horizontal_wrapped(|ui| {
            let why = if editable { t!("The control is missing, or the application is being read") } else { t!("It is read-only") };
            let hint = if some { t!("Puts what the control has now in the rows that the table already looks at. Open first the window of the control in the application") } else { t!("Puts what the control has now. Open first the window of the control in the application") };
            if ui.add_enabled(on, theme::button(icon::REPEAT, t!("Update from the application"))).on_hover_text(hint).on_disabled_hover_text(why).clicked() {
                bring = Some(false);
            }
            if some && ui.add_enabled(on, Button::new(t!("Bring all the rows"))).on_hover_text(t!("Also those that the table does not look at. Removes the ones that the control no longer has")).on_disabled_hover_text(why).clicked() {
                bring = Some(true);
            }
        });
        if let Some(whole) = bring.filter(|_| self.commit()) {
            self.bring_table(ui.ctx(), file, &alias, whole);
        }
    }

    fn bring_table(&mut self, ctx: &egui::Context, file: &Path, alias: &str, whole: bool) {
        self.message = None;
        let project = match self.chosen { Some(Chosen::Part(p, ..)) => self.session.suite.as_ref().and_then(|s| s.projects.get(p)), _ => None };
        let Some(map) = project.map(|p| self.session.catalog(p).map) else { return };
        if !map.objects.iter().any(|o| o.alias.eq_ignore_ascii_case(alias)) {
            self.message = Some((false, tf!("The name mapping of the project does not have {alias}"; alias = alias)));
            return;
        }
        self.taking = Some(Taking::Again { file: file.into(), alias: alias.into(), map: Box::new(map), whole, found: false });
        if !self.read_program(ctx) {
            let why = self.inspector_said().unwrap_or(t!("The application cannot be read").into());
            self.taking_failed(&why);
        }
    }

    pub(super) fn taking_failed(&mut self, why: &str) {
        match self.taking.take() {
            // Where the button is.
            Some(Taking::Again { .. }) => self.message = Some((false, why.into())),
            Some(Taking::New { .. }) => self.inspector_says(why.into()),
            None => {}
        }
    }

    /// The controls have come: which one is that of the table.
    pub(super) fn find_table_control(&mut self) {
        let Some(Taking::Again { alias, map, found, .. }) = &self.taking else { return };
        if *found {
            return;
        }
        match self.called(map, alias)[..] {
            [object] => {
                if let Some(Taking::Again { found, .. }) = &mut self.taking {
                    *found = true;
                }
                self.ask_rows(object);
            }
            [] => {
                let why = tf!("{alias} is not seen in the application now: open its window or its tab and try again"; alias = alias);
                self.taking_failed(&why);
            }
            _ => {
                let why = tf!("{alias} fits several of the controls that are seen now: leave only its own open"; alias = alias);
                self.taking_failed(&why);
            }
        }
    }

    /// What the control has.
    pub(super) fn rows_read(&mut self, shown: Shown) {
        match self.taking.take() {
            None => {}
            Some(Taking::Again { file, whole, .. }) => {
                self.bring_into(&file, &shown, whole);
            }
            Some(Taking::New { alias, chain }) => {
                if let Err(e) = self.name_table(alias, chain, shown) {
                    self.inspector_says(e);
                    return;
                }
            }
        }
    }

    /// Changes a table with what a control has, or had, and says how much.
    pub(super) fn bring_into(&mut self, file: &Path, shown: &Shown, whole: bool) {
        let mut said = String::new();
        let done = self.session.edit_table(file, |doc, t| {
            let b = table::bring(doc, t, shown, whole)?;
            let parts = [
                (b.cells, plan_ui::count(b.cells, t!("cell changes"), t!("cells change"))),
                (b.added, plan_ui::count(b.added, t!("row comes in"), t!("rows come in"))),
                (b.removed, plan_ui::count(b.removed, t!("row goes"), t!("rows go"))),
                (b.missing, plan_ui::count(b.missing, t!("row is not in the control and stays as it was"), t!("rows are not in the control and stay as they were"))),
            ];
            let parts: Vec<String> = parts.into_iter().filter(|p| p.0 > 0).map(|p| p.1).collect();
            said = if parts.is_empty() { t!("The table already has the same as the control").into() } else { parts.join(", ") };
            if !b.edits.is_empty() {
                said += t!(". It has to be saved");
            }
            Ok(b.edits)
        });
        self.message = Some(match done {
            Ok(()) => (true, said),
            Err(e) => (false, e),
        });
    }

    fn name_table(&mut self, alias: String, chain: Result<Vec<mapping::Control>, String>, shown: Shown) -> Result<(), String> {
        let columns = shown.rows.first().ok_or(t!("The control has no rows now"))?.len();
        let suite = self.session.suite.as_ref().ok_or(t!("no suite is open"))?;
        // The same one whose map gives the name of the control.
        let p = self.inspected_project().ok_or(t!("the suite has no projects"))?;
        let project = &suite.projects[p];
        let folders = self.session.folders_of(p, ListKind::Tables);
        if folders.is_empty() {
            return Err(tf!("The project {} has no tables in Stores", project.name));
        }
        // As TestComplete calls them: like the control, with a number when there is one already.
        let base = alias.rsplit('.').next().unwrap_or(t!("Table")).to_string();
        let has = |n: &str| project.tables.iter().any(|t| t.name.eq_ignore_ascii_case(n));
        let name = if has(&base) { (1..).map(|i| format!("{base}{i}")).find(|n| !has(n)).unwrap() } else { base };
        let name = self.table_name.take().map(|n| n.1).filter(|n| !has(n)).unwrap_or(name);
        let step = self.test_open().is_some();
        self.asking = Some(Asking::Part {
            project: p, kind: ListKind::Tables, language: None, copy_of: None, name, folder: 0, folders, object: alias, size: (columns, shown.rows.len().min(MOST)), taken: Some(Taken { shown, chain, step }), fresh: true, error: None,
        });
        Ok(())
    }

    /// The test that is open, when it can be changed.
    fn test_open(&self) -> Option<PathBuf> {
        self.beside().map(|t| t.0).filter(|f| !self.session.locked(f))
    }

    /// In the window of a new table, what there is to choose when it comes from a control.
    pub(super) fn taken_choices(&self, ui: &mut Ui, project: usize, object: &str, size: &mut (usize, usize), t: &mut Taken) {
        ui.add_space(4.0);
        ui.label(RichText::new(object).monospace().color(look().text));
        let name = self.session.suite.as_ref().and_then(|s| s.projects.get(project)).map(|p| p.name.as_str()).unwrap_or_default();
        ui.label(RichText::new(tf!("{} · project {name}", plan_ui::count(size.0, t!("column"), t!("columns")); name = name)).small().color(look().dim));
        ui.horizontal(|ui| {
            ui.label(t!("Rows"));
            ui.add_enabled(t.shown.rows.len() > 1, egui::DragValue::new(&mut size.1).range(1..=t.shown.rows.len().min(MOST)));
            ui.label(RichText::new(tf!("of {}", t.shown.rows.len())).color(look().dim));
        });
        if size.1 < t.shown.rows.len() {
            ui.label(RichText::new(t!("Only these first ones will be compared: the control can have more")).small().color(look().dim));
        }
        if let Some(test) = self.test_open() {
            theme::check(ui, &mut t.step, tf!("Add to {} the step that compares it", name_of(&test))).on_hover_text(t!("Below the chosen step"));
        }
    }

    /// Creates the table, puts its control in the map if it was not there, and adds its step: all of it undone at once.
    pub(super) fn keep_taken(&mut self, p: usize, name: &str, folder: &Path, object: &str, rows: usize, t: &Taken) -> Result<String, String> {
        let all = &t.shown.rows;
        let shown = Shown { columns: t.shown.columns.clone(), rows: all[..rows.min(all.len())].to_vec() };
        let file = self.rearrange(|s| s.session.create_table_with(p, name, folder, object, &shown, shown.rows.len() < all.len()))?;
        let mut said = t!("Table created").to_string();
        let test = self.test_open();
        self.load_map();
        if !self.objects().iter().any(|o| o.alias.eq_ignore_ascii_case(object)) {
            match t.chain.as_ref().map_err(Clone::clone).and_then(|c| self.session.map_control(p, None, c, test.as_deref())) {
                Ok((_, some, left)) => {
                    if some {
                        self.session.join_last();
                        said += t!(", with its control in the name mapping");
                    }
                    if !left.is_empty() {
                        said += &format!(" ({})", left.join("; "));
                    }
                }
                Err(e) => said += &tf!(", but its control did not enter the name mapping: {e}"; e = e),
            }
        }
        self.catalog = None;
        if let Some(test) = test.filter(|_| t.step) {
            let near = steps::Near { table: Some(name_of(&file)), ..Default::default() };
            match steps::create("check-table", &near).and_then(|text| self.on_test(|s| s.insert(&test, &text, false))) {
                Ok(()) => {
                    self.session.join_last();
                    said += &tf!(", and its step in {}", name_of(&test));
                }
                Err(e) => said += &tf!(", but not its step: {e}"; e = e),
            }
        }
        let i = self.session.suite.as_ref().and_then(|s| s.projects.get(p)?.tables.iter().position(|l| file_id(&l.path) == file_id(&file)));
        if let Some(i) = i {
            self.choose(Chosen::Part(p, ListKind::Tables, i));
            self.fix_tab();
        }
        Ok(said + t!(". It has to be saved"))
    }
}
