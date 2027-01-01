//! Where the rows of a variable come from: the window that asks for one of the four places that TestComplete knows, with what each one needs.

use super::*;
use openguitest_studio::keyword::{Csv, Data, Origin};
use openguitest_studio::rows;

/// The window, while it is open. What is typed for a place stays there when another one is looked at.
pub(super) struct AskingData {
    file: PathBuf,
    /// The variable that is changed, or a new one.
    index: Option<usize>,
    kind: usize,
    /// The file with the data.
    path: String,
    csv: Csv,
    sheet: String,
    header: bool,
    connection: String,
    table: String,
    query: String,
    /// What the file has, for what it was when it was looked at: its sheets and its columns.
    seen: Option<(String, Seen)>,
    error: Option<String>,
    /// The window that makes a file with made-up rows, over this one.
    pub(super) making: Option<invent_ui::Making>,
}

/// The sheets; the columns and the first rows.
type Seen = (Vec<String>, Result<(Vec<String>, Vec<Vec<String>>), String>);

/// The rows of the file that are shown.
const ROWS: usize = 50;
/// Those of a variable that are shown.
const MOST: usize = 300;

const KINDS: [(&str, &str); 4] = [
    (n!("Excel sheet"), n!("The rows of a sheet of an Excel file")),
    (n!("CSV file"), n!("The rows of a text file with separators")),
    (n!("Database table"), n!("All the rows of a table or a view")),
    (n!("Database query"), n!("What a query to a database gives")),
];

const SEPARATORS: [(&str, &str); 4] = [(",", n!("comma")), (";", n!("semicolon")), ("\t", n!("tab")), ("|", n!("vertical bar"))];

impl AskingData {
    pub(super) fn new(file: &Path, index: Option<usize>, data: Option<&Data>) -> AskingData {
        let mut a = AskingData {
            file: file.into(), index, kind: 0, path: data.map(|d| d.file.clone()).unwrap_or_default(), csv: Csv { separators: ",".into(), united: false, quote: Some('"'), header: true },
            sheet: String::new(), header: true, connection: String::new(), table: String::new(), query: String::new(), seen: None, error: None, making: None,
        };
        match data.map(|d| d.from.clone()) {
            Some(Origin::Csv(c)) => (a.kind, a.csv) = (1, c),
            Some(Origin::Sheet { name, header }) => (a.sheet, a.header) = (name, header),
            Some(Origin::Table { connection, name }) => (a.kind, a.connection, a.table) = (2, connection, name),
            Some(Origin::Query { connection, text }) => (a.kind, a.connection, a.query) = (3, connection, text.replace("\r\n", "\n")),
            _ => {}
        }
        a
    }

    fn data(&self) -> Data {
        let from = match self.kind {
            0 => Origin::Sheet { name: self.sheet.clone(), header: self.header },
            1 => Origin::Csv(self.csv.clone()),
            2 => Origin::Table { connection: self.connection.trim().into(), name: self.table.trim().into() },
            _ => Origin::Query { connection: self.connection.trim().into(), text: self.query.trim().into() },
        };
        Data { file: if self.kind < 2 { self.path.trim().into() } else { String::new() }, from, more: vec![] }
    }

    /// What is missing before it can be used.
    fn ready(&self) -> bool {
        let there = |t: &str| !t.trim().is_empty();
        match self.kind {
            0 => there(&self.path) && there(&self.sheet),
            1 => there(&self.path),
            2 => there(&self.connection) && there(&self.table),
            _ => there(&self.connection) && there(&self.query),
        }
    }

    /// Looks at the file again when something of what is asked has changed.
    fn look_at(&mut self, home: Option<&Path>) {
        let now = format!("{:?}", self.data());
        if self.kind > 1 || self.seen.as_ref().is_some_and(|s| s.0 == now) {
            return;
        }
        let path = place(&self.path, home);
        let mut sheets = vec![];
        if self.kind == 0 && path.is_file() {
            sheets = rows::sheets(&path).unwrap_or_default();
            if !sheets.iter().any(|s| s.eq_ignore_ascii_case(&self.sheet)) {
                self.sheet = sheets.first().cloned().unwrap_or_default();
            }
        }
        let columns = if self.path.trim().is_empty() { Ok((vec![], vec![])) } else { rows::first(&path, &self.data(), ROWS) };
        self.seen = Some((format!("{:?}", self.data()), (sheets, columns)));
    }
}

/// Where a file of data is. As in TestComplete, one that does not say its drive begins in the folder of the file that has the variable.
fn place(path: &str, home: Option<&Path>) -> PathBuf {
    let path = PathBuf::from(openguitest_studio::apps::expanded(path.trim(), None));
    if path.is_absolute() { path } else { home.map_or(path.clone(), |h| h.join(&path)) }
}

/// The first rows of a file, under the names of its columns.
pub(super) fn shown(ui: &mut Ui, columns: &[String], rows: &[Vec<String>]) {
    egui::ScrollArea::both().id_salt("rows").max_height(170.0).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new("rows").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
            for c in columns {
                ui.label(RichText::new(c).small().strong());
            }
            ui.end_row();
            for r in rows {
                for i in 0..columns.len() {
                    let text = r.get(i).map(String::as_str).unwrap_or_default();
                    // A long one, or one of several lines, is only begun.
                    let line = text.lines().next().unwrap_or_default();
                    let short: String = line.chars().take(40).collect();
                    let whole = short.len() == text.len();
                    let cell = ui.label(RichText::new(if whole { short } else { format!("{short}…") }).small());
                    if !whole {
                        cell.on_hover_text(text);
                    }
                }
                ui.end_row();
            }
        });
    });
}

impl Studio {
    /// The columns that some data have, when they can be known without asking a database: `People.Name`, `People.Age`…
    pub(super) fn known_columns(&self, list: &[openguitest_studio::keyword::Declared], of: Source) -> Vec<String> {
        let home = self.data_home();
        list.iter().filter_map(|d| {
            let named = |names: Vec<String>| names.into_iter().map(|name| Column { of, variable: d.field.name.clone(), name }.to_string()).collect::<Vec<_>>();
            if let Some(t) = &d.inside {
                return Some(named(t.columns.clone()));
            }
            let data = d.data.as_ref()?;
            let path = place(&data.file, home.as_deref());
            let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let key = format!("{data:?}{changed:?}");
            let names = self.columns_seen.borrow_mut().entry(key).or_insert_with(|| rows::columns(&path, data).unwrap_or_default()).clone();
            Some(named(names))
        }).flatten().collect()
    }

    /// The folder of the test that is seen.
    fn data_home(&self) -> Option<PathBuf> {
        self.test.as_ref()?.0.parent().map(Into::into)
    }

    /// The rows that a variable has inside. They are only seen.
    pub(super) fn rows_window(&mut self, ctx: &egui::Context) {
        let Some((file, i)) = self.seeing_rows.clone() else { return };
        let Some((name, t)) = self.session.declared(&file, true).and_then(|l| l.get(i)).and_then(|d| Some((d.field.name.clone(), d.inside.as_ref()?))) else {
            self.seeing_rows = None;
            return;
        };
        let rows: Vec<Vec<String>> = t.rows.iter().take(MOST).map(|r| r.iter().map(openguitest_studio::keyword::Cell::shown).collect()).collect();
        let wrong = t.wrong.clone();
        let (columns, more) = (t.columns.clone(), t.rows.len().saturating_sub(MOST));
        let head = dialog_ui::Head { icon: icon::TABLE, shade: look().good, title: &name, about: t!("The rows are in the variable, and here they are only seen: they are changed in TestComplete") };
        let mut close = false;
        let (_, leave) = dialog_ui::dialog(ctx, "rows", 620.0, head, |ui| {
            shown(ui, &columns, &rows);
            if let Some(why) = &wrong {
                ui.add(egui::Label::new(RichText::new(tf!("The table is not right: {}", why)).color(look().bad)).wrap());
            }
            if more > 0 {
                dialog_ui::note(ui, &tf!("And {} more", plan_ui::count(more, t!("row"), t!("rows"))));
            }
            dialog_ui::foot(ui, |_| {}, |ui| close = ui.add(dialog_ui::other(t!("Close¦button"))).clicked());
        });
        if close || leave {
            self.seeing_rows = None;
        }
    }

    pub(super) fn data_window(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.asking_data.take() else { return };
        let home = a.file.parent().map(Path::to_path_buf);
        if let Some(making) = a.making.take() {
            match making.window(ctx, home.as_deref().unwrap_or(Path::new(""))) {
                Ok(made) => if let Some(f) = made {
                    a.path = self.session.data_path(&a.file, &f);
                    a.csv = Csv { separators: ",".into(), united: false, quote: Some('"'), header: true };
                },
                Err(on) => a.making = Some(on),
            }
            self.asking_data = Some(a);
            return;
        }
        a.look_at(home.as_deref());
        let (mut accept, mut cancel) = (false, false);
        let head = dialog_ui::Head { icon: icon::TABLE, shade: look().good, title: if a.index.is_some() { t!("Where the data come from") } else { t!("Variable with data") }, about: t!("Its rows feed a \"Data-Driven Loop\": the steps inside of it take their values from the columns") };
        let (_, leave) = dialog_ui::dialog(ctx, "data", 620.0, head, |ui| {
            let wide = |ui: &mut Ui, text: &mut String, hint: &str| ui.add(TextEdit::singleline(text).hint_text(hint).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
            ui.horizontal_wrapped(|ui| {
                for (i, (name, does)) in KINDS.iter().enumerate() {
                    if ui.selectable_label(a.kind == i, t!(name)).on_hover_text(t!(does)).clicked() {
                        (a.kind, a.error) = (i, None);
                    }
                }
            });
            if a.kind < 2 {
                dialog_ui::label(ui, t!("File"));
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(t!("Browse…")).clicked() {
                            let kinds: &[(&str, &str)] = if a.kind == 0 { &[("Excel", "xlsx"), ("Excel 97", "xls")] } else { &[("CSV", "csv"), (t!("Text"), "txt")] };
                            if let Some(f) = files::choose_existing(t!("File with the data"), kinds, home.as_deref()).into_iter().next() {
                                a.path = self.session.data_path(&a.file, &f);
                                if let Some(s) = (a.kind == 1).then(|| openguitest_studio::xml::read_text(&f).ok()).flatten() {
                                    a.csv.separators = rows::separator_of(&s).to_string();
                                }
                            }
                        }
                        wide(ui, &mut a.path, "");
                    });
                });
            }
            match a.kind {
                0 => {
                    dialog_ui::label(ui, t!("Sheet"));
                    let sheets = a.seen.as_ref().map(|s| s.1.0.clone()).unwrap_or_default();
                    ComboBox::from_id_salt("sheet").selected_text(a.sheet.trim_end_matches('$')).width(300.0).show_ui(ui, |ui| {
                        for s in sheets {
                            let name = s.trim_end_matches('$').to_string();
                            ui.selectable_value(&mut a.sheet, s, name);
                        }
                    });
                    ui.add_space(8.0);
                    ui.checkbox(&mut a.header, t!("The first row has the names of the columns"));
                }
                1 => {
                    dialog_ui::label(ui, t!("Separator"));
                    let now = SEPARATORS.iter().find(|s| s.0 == a.csv.separators).map_or(a.csv.separators.clone(), |s| t!(s.1).into());
                    ComboBox::from_id_salt("separator").selected_text(now).width(200.0).show_ui(ui, |ui| {
                        for (s, name) in SEPARATORS {
                            ui.selectable_value(&mut a.csv.separators, s.into(), t!(name));
                        }
                    });
                    ui.add_space(8.0);
                    ui.checkbox(&mut a.csv.header, t!("The first row has the names of the columns"));
                    ui.checkbox(&mut a.csv.united, t!("Several separators together are only one"));
                    let mut quoted = a.csv.quote.is_some();
                    if ui.checkbox(&mut quoted, t!("The texts can be between quotes")).changed() {
                        a.csv.quote = quoted.then_some('"');
                    }
                }
                _ => {
                    dialog_ui::label(ui, t!("Connection string"));
                    ui.add(TextEdit::multiline(&mut a.connection).hint_text("Provider=…;Data Source=…").desired_rows(2).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
                    if a.kind == 2 {
                        dialog_ui::label(ui, t!("Table or view"));
                        wide(ui, &mut a.table, "");
                    } else {
                        dialog_ui::label(ui, t!("Query"));
                        ui.add(TextEdit::multiline(&mut a.query).hint_text("SELECT … FROM …").font(egui::TextStyle::Monospace).desired_rows(5).margin(Margin::symmetric(8, 7)).desired_width(f32::INFINITY));
                    }
                    dialog_ui::note(ui, t!("It is stored in the test as it is written, also a password. The provider has to be installed, and be of 64 bits for the runner"));
                }
            }
            if let Some((_, (_, columns))) = a.seen.as_ref().filter(|_| a.kind < 2) {
                match columns {
                    Ok((c, _)) if c.is_empty() => {}
                    Ok((c, rows)) => {
                        dialog_ui::label(ui, t!("First rows"));
                        shown(ui, c, rows);
                    }
                    Err(e) => drop(ui.label(RichText::new(e).small().color(look().warn))),
                }
            }
            if let Some(e) = &a.error {
                ui.add_space(6.0);
                ui.label(RichText::new(e).color(look().bad));
            }
            let ready = a.ready();
            let mut make = false;
            dialog_ui::foot(ui, |ui| if a.kind == 1 {
                make = ui.add(dialog_ui::other(t!("Make them up…"))).on_hover_text(t!("Creates a file with made-up rows: names, dates, numbers, codes…")).clicked();
            }, |ui| {
                accept = ui.add_enabled(ready, dialog_ui::main(if a.index.is_some() { t!("Accept") } else { t!("Add") })).clicked();
                cancel = ui.add(dialog_ui::other(t!("Cancel"))).clicked();
            });
            if make {
                let folder = home.as_deref().unwrap_or(Path::new(""));
                let name = std::iter::once("Data".to_string()).chain((2..).map(|n| format!("Data{n}"))).find(|n| !folder.join(format!("{n}.csv")).exists()).unwrap();
                a.making = Some(invent_ui::Making::new(name));
            }
        });
        if accept {
            let done = match a.index {
                Some(i) => self.session.set_data(&a.file, i, &a.data()),
                None => self.session.add_data(&a.file, &a.data()).map(|_| self.declared_row = self.session.declared(&a.file, true).map_or(0, |l| l.len().saturating_sub(1))),
            };
            match done {
                Ok(()) => self.message = None,
                Err(e) => {
                    a.error = Some(e);
                    self.asking_data = Some(a);
                }
            }
        } else if !cancel && !leave {
            self.asking_data = Some(a);
        }
    }
}
