//! The rows of databases to compare with: where they come from, which columns are looked at and what they have.

use super::*;
use openguitest_studio::dbtable::{Cell, DbTable, Sort};
use openguitest_studio::regions;
use openguitest_studio::session::{Use, databases::read_again};

/// Rows that are shown.
const SHOWN: usize = 200;

#[derive(Default)]
pub(super) struct Databases {
    uses: Option<(PathBuf, u64, Vec<Vec<Use>>)>,
    /// What is typed of the one that is seen, and what it was when it began.
    draft: Option<(PathBuf, DbTable, DbTable)>,
    /// The one whose data are being read, with where they come from.
    reading: Option<(PathBuf, std::sync::mpsc::Receiver<Result<DbTable, String>>)>,
    /// One that has just been made, whose data have to be read.
    wanted: Option<PathBuf>,
}

/// What is done with them, after they are drawn.
enum Do {
    Add,
    See(usize),
    Remove(usize),
    Go(Use),
    Keep(PathBuf, DbTable),
    Read(PathBuf, DbTable),
}

impl Studio {
    pub(super) fn databases_view(&mut self, ui: &mut Ui, p: usize, e: usize) {
        let Some(extra) = self.projects().get(p).and_then(|x| x.extras.get(e)) else { return };
        let list = extra.path.clone();
        let all: Vec<(String, PathBuf)> = extra.entries.iter().map(|x| (x.name.clone(), x.file.clone().unwrap_or_default())).collect();
        let (locked, modified, version) = (self.session.locked(&list), self.session.is_modified(&list), self.session.version);
        if self.databases.uses.as_ref().is_none_or(|u| u.0 != list || u.1 != version) {
            let names = all.iter().map(|x| x.0.as_str()).collect::<Vec<_>>();
            self.databases.uses = Some((list.clone(), version, self.session.uses_of_databases(p, &names)));
        }
        let uses = self.databases.uses.as_ref().map(|u| u.2.clone()).unwrap_or_default();
        let about = plan_ui::count(all.len(), t!("table"), t!("tables"));
        heading(ui, icon::TABLE, look().good, "DBTables", modified, &about, |ui| {
            beside(ui, &about, look().dim).map(|r| r.on_hover_text(t!("Rows of databases to compare them with what they have later")));
        });
        let only = self.stored_at.filter(|s| (s.0, s.1) == (p, e) && s.2 < all.len()).map(|s| s.2);
        let mut act = None;
        if only.is_some() {
            if ui.add(theme::button(icon::LEFT, t!("All of them"))).clicked() {
                self.stored_at = None;
            }
        } else if !locked && ui.add(theme::button(icon::ADD, t!("Add the rows of a database…"))).clicked() {
            act = Some(Do::Add);
        }
        ui.add_space(6.0);
        ScrollArea::vertical().id_salt(("databases", &list, only)).auto_shrink([false, false]).show(ui, |ui| {
            if all.is_empty() {
                ui.label(RichText::new(t!("This project has no rows of databases")).color(look().dim));
            }
            for (i, (name, file)) in all.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)) {
                let kept = self.session.database(file);
                Frame::new().fill(look().panel).corner_radius(6.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(theme::symbol(if kept.is_ok() { icon::TABLE } else { icon::WARNING }, 14.0, if kept.is_ok() { look().good } else { look().warn }));
                        self.input(ui, &Place::App(list.clone(), i, regions::NAME), 320.0);
                        if only.is_none() && theme::tool(ui, icon::LOOK, t!("See what it has"), "", true) {
                            act = Some(Do::See(i));
                        }
                        if !locked && theme::tool(ui, icon::DELETE, t!("Remove it from the list"), "", true) {
                            act = Some(Do::Remove(i));
                        }
                    });
                    match &kept {
                        Ok(t) => {
                            let size = tf!("{}, {}", plan_ui::count(t.rows.len(), t!("row"), t!("rows")), plan_ui::count(t.columns.len(), t!("column"), t!("columns")));
                            let from = t.source.lines().next().unwrap_or_default();
                            ui.add(egui::Label::new(RichText::new(if t.columns.is_empty() { tf!("{from}: its data have not been read yet"; from = from) } else { format!("{from}: {size}") }).small().color(if t.columns.is_empty() { look().warn } else { look().dim })).truncate());
                        }
                        Err(e) => drop(ui.label(RichText::new(e).small().color(look().warn))),
                    }
                    let users = uses.get(i).map(Vec::as_slice).unwrap_or_default();
                    if users.is_empty() {
                        ui.label(RichText::new(tf!("Nobody in this project: no step or script names {name}"; name = name)).small().color(look().faint));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for u in users {
                            if ui.link(RichText::new(&u.name).small()).on_hover_text(t!("Go there")).clicked() {
                                act = Some(Do::Go(u.clone()));
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                if let (Some(_), Ok(kept)) = (only, kept) {
                    self.database_form(ui, file, &kept, &mut act);
                }
            }
        });
        let Some(act) = act else { return };
        if !self.set_aside() {
            return;
        }
        self.message = None;
        let done = match act {
            Do::Add => {
                self.add(Node::Extra(p, e), vec![create_ui::New::Db], create_ui::New::Db, None);
                Ok(())
            }
            Do::See(i) => {
                self.see_stored(p, e, i);
                Ok(())
            }
            Do::Go(u) => {
                self.go_to_use(&u);
                Ok(())
            }
            Do::Remove(i) => {
                self.ask_to_remove(Node::Stored(p, e, i));
                Ok(())
            }
            Do::Keep(file, t) => self.session.set_database(&file, &t),
            Do::Read(file, t) => self.read_database(ui.ctx(), file, &t),
        };
        if let Err(e) = done {
            self.message = Some((false, e));
        }
    }

    /// Where the rows of one come from, its columns and its rows.
    fn database_form(&mut self, ui: &mut Ui, file: &Path, kept: &DbTable, act: &mut Option<Do>) {
        let locked = self.session.locked(&openguitest_studio::dbtable::data(file));
        let reading = self.databases.reading.as_ref().is_some_and(|r| r.0 == file);
        // What is typed stays until the table is changed in another way.
        if self.databases.draft.as_ref().is_none_or(|d| d.0 != file || d.1 != *kept) {
            self.databases.draft = Some((file.into(), kept.clone(), kept.clone()));
        }
        let Some((_, _, t)) = &mut self.databases.draft else { return };
        ui.add_enabled_ui(!locked && !reading, |ui| {
            source_boxes(ui, &mut t.connection, &mut t.query, &mut t.source);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let mut some = t.only.is_some();
                if theme::check(ui, &mut some, t!("Only the first rows")).changed() {
                    t.only = some.then_some(100);
                }
                if let Some(n) = &mut t.only {
                    ui.add(egui::DragValue::new(n).range(1..=1_000_000));
                }
            });
        });
        ui.add_space(8.0);
        let ready = !t.connection.trim().is_empty() && !t.source.trim().is_empty();
        ui.horizontal(|ui| {
            if ui.add_enabled(ready && !locked && !reading, theme::main_button(icon::REPEAT, t!("Read its data now"))).on_hover_text(t!("They take the place of the ones that are kept. The database is only read")).clicked() {
                *act = Some(Do::Read(file.into(), t.clone()));
            }
            if t != kept && !reading && ui.add_enabled(!locked, theme::button(icon::TICK, t!("Change it without reading"))).on_hover_text(t!("The rows stay as they are")).clicked() {
                *act = Some(Do::Keep(file.into(), t.clone()));
            }
            if reading {
                ui.spinner();
                ui.label(RichText::new(t!("Reading the database…")).color(look().dim));
            }
        });
        if kept.columns.is_empty() {
            return;
        }
        ui.add_space(12.0);
        ui.label(RichText::new(t!("Mark the columns that tell one row from another. Without any, the rows are compared in their order")).small().color(look().dim));
        ui.add_space(4.0);
        let numbers = kept.rows.len().min(SHOWN);
        ScrollArea::horizontal().id_salt("rows").show(ui, |ui| {
            egui::Grid::new("rows").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                for (i, c) in kept.columns.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let mut key = c.key;
                        if ui.add_enabled(!locked, theme::Check::new(&mut key, RichText::new(&c.name).strong())).on_hover_text(t!("It tells one row from another")).changed() {
                            let mut new = kept.clone();
                            new.columns[i].key = key;
                            *act = Some(Do::Keep(file.into(), new));
                        }
                        if kept.columns.len() > 1 && !locked && theme::tool(ui, icon::DELETE, t!("Do not compare this column"), "", true) {
                            let mut new = kept.clone();
                            new.columns.remove(i);
                            new.rows.iter_mut().filter(|r| i < r.len()).for_each(|r| drop(r.remove(i)));
                            *act = Some(Do::Keep(file.into(), new));
                        }
                    });
                }
                ui.end_row();
                for r in &kept.rows[..numbers] {
                    for i in 0..kept.columns.len() {
                        cell(ui, r.get(i));
                    }
                    ui.end_row();
                }
            });
        });
        if numbers < kept.rows.len() {
            ui.label(RichText::new(tf!("and {} more", kept.rows.len() - numbers)).small().color(look().dim));
        }
    }

    /// Begins to read the data of one, that may take long.
    pub(super) fn read_database(&mut self, ctx: &egui::Context, file: PathBuf, t: &DbTable) -> Result<(), String> {
        let ctx = ctx.clone();
        self.databases.reading = Some((file, read_again(&self.session.settings, t, move || ctx.request_repaint())?));
        Ok(())
    }

    /// Every frame: the data that have come.
    pub(super) fn follow_databases(&mut self, ctx: &egui::Context) {
        if let Some(file) = self.databases.wanted.take() {
            if let Err(e) = self.session.database(&file).and_then(|t| self.read_database(ctx, file, &t)) {
                self.message = Some((false, e));
            }
        }
        let Some((file, answer)) = &self.databases.reading else { return };
        let done = match answer.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err(t!("the runner did not answer").into()),
            Ok(r) => r,
        };
        let file = file.clone();
        self.databases.reading = None;
        self.message = Some(match done.and_then(|t| self.session.set_database(&file, &t).map(|()| t.rows.len())) {
            Ok(n) => (true, tf!("It has {}. It has to be saved", plan_ui::count(n, t!("row"), t!("rows")))),
            Err(e) => (false, tf!("Its data could not be read: {e}"; e = e)),
        });
    }

    /// A new one is made at once, and its data are read behind.
    pub(super) fn create_database(&mut self, p: usize, t: &DbTable) -> Result<(), String> {
        // Only its list, with nothing yet.
        if t.connection.trim().is_empty() && t.source.trim().is_empty() && !self.has_list(p, suite::ExtraKind::Db) {
            self.rearrange(|s| s.session.create_extra(p, suite::ExtraKind::Db, None))?;
            if let Some(e) = self.projects()[p].extras.iter().position(|x| x.kind == suite::ExtraKind::Db) {
                self.choose(Chosen::Extra(p, e));
            }
            return Ok(());
        }
        if t.connection.trim().is_empty() || t.source.trim().is_empty() {
            return Err(t!("the connection and the table or the query are missing").into());
        }
        let (list, name) = self.rearrange(|s| s.session.add_database(p, t))?;
        let found = self.projects().get(p).and_then(|x| {
            let e = x.extras.iter().position(|x| file_id(&x.path) == file_id(&list))?;
            let i = x.extras[e].entries.iter().position(|n| n.name == name)?;
            Some((e, i, x.extras[e].entries[i].file.clone()?))
        });
        if let Some((e, i, file)) = found {
            self.choose(Chosen::Extra(p, e));
            self.see_stored(p, e, i);
            self.databases.wanted = Some(file);
        }
        Ok(())
    }

    /// That of another one, that is usually the same.
    pub(super) fn last_connection(&self) -> String {
        let files = self.projects().iter().flat_map(|p| &p.extras).filter(|x| x.kind == suite::ExtraKind::Db).flat_map(|x| &x.entries).filter_map(|e| e.file.as_ref());
        files.filter_map(|f| self.session.database(f).ok()).map(|t| t.connection).last().unwrap_or_default()
    }

    pub(super) fn database_names(&self) -> Vec<String> {
        self.extra_names(suite::ExtraKind::Db)
    }
}

/// The connection, and the table or the query.
pub(super) fn source_boxes(ui: &mut Ui, connection: &mut String, query: &mut bool, source: &mut String) {
    dialog_ui::label(ui, t!("Connection string"));
    ui.add(TextEdit::multiline(connection).hint_text("Provider=…;Data Source=…").desired_rows(2).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.radio_value(query, false, t!("Table or view"));
        ui.radio_value(query, true, t!("Query"));
    });
    if *query {
        ui.add(TextEdit::multiline(source).hint_text("SELECT … FROM …").font(egui::TextStyle::Monospace).desired_rows(4).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
    } else {
        ui.add(TextEdit::singleline(source).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
    }
    dialog_ui::note(ui, t!("The connection is stored in the project as it is written, also a password. The provider has to be installed, and be of 64 bits for the runner"));
}

fn cell(ui: &mut Ui, c: Option<&Cell>) {
    let Some(c) = c else { return drop(ui.label("")) };
    if c.sort == Sort::Null {
        return drop(ui.label(RichText::new("Null").small().italics().color(look().faint)));
    }
    let text = c.shown();
    let short: String = text.lines().next().unwrap_or_default().chars().take(40).collect();
    let whole = short.len() == text.len();
    let r = ui.label(RichText::new(if whole { short } else { format!("{short}…") }).small());
    if !whole {
        r.on_hover_text(text);
    }
}
