//! Where the rows of a variable come from: the window that asks for one of the four places that TestComplete knows, with what each one needs.

use super::*;
use openguitest_studio::keyword::{Cell, Csv, Data, Origin};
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

/// The rows of a variable that has them inside, while they are changed.
#[derive(Default)]
pub(super) struct Rows {
    pub file: PathBuf,
    pub index: usize,
    /// Of the session when they were read.
    version: Option<u64>,
    columns: Vec<(Option<usize>, String)>,
    /// Each one: which one it was, what it had and what is typed.
    rows: Vec<(Option<usize>, Vec<Cell>, Vec<String>)>,
    error: Option<String>,
}

const KINDS: [(&str, &str); 4] = [
    (n!("Excel sheet"), n!("The rows of a sheet of an Excel file")),
    (n!("CSV file"), n!("The rows of a text file with separators")),
    (n!("Database table"), n!("All the rows of a table or a view")),
    (n!("Database query"), n!("What a query to a database gives")),
];

const SEPARATORS: [(&str, &str); 4] = [(",", n!("comma")), (";", n!("semicolon")), ("\t", n!("tab")), ("|", n!("vertical bar"))];

impl Rows {
    pub fn of(file: &Path, index: usize) -> Rows {
        Rows { file: file.into(), index, ..Default::default() }
    }
}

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

    /// The rows that a variable has inside, to change them.
    pub(super) fn rows_window(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.seeing_rows.take() else { return };
        let Some((name, t)) = self.session.declared(&r.file, true).and_then(|l| l.get(r.index)).and_then(|d| Some((d.field.name.clone(), d.inside.as_ref()?))) else { return };
        if r.version != Some(self.session.version) {
            (r.version, r.columns) = (Some(self.session.version), t.columns.iter().cloned().enumerate().map(|(i, c)| (Some(i), c)).collect());
            r.rows = t.rows.iter().enumerate().map(|(i, c)| (Some(i), c.clone(), c.iter().map(Cell::shown).collect())).collect();
        }
        let wrong = t.wrong.clone();
        // Those of an older version are only converted whole.
        let locked = self.session.locked(&r.file) || wrong.is_some() || !t.editable;
        let about = if locked { t!("The rows are in the variable, and here they are only seen") } else { t!("The rows are in the variable: what is changed here goes to the loops that use it") };
        let head = dialog_ui::Head { icon: icon::TABLE, shade: look().good, title: &name, about };
        let (mut close, mut accept, mut drop_row, mut drop_column) = (false, false, None, None);
        let (_, leave) = dialog_ui::dialog(ctx, "rows", 860.0, head, |ui| {
            const NUMBER: f32 = 42.0;
            const WIDE: f32 = 150.0;
            let (n, high) = (r.columns.len(), ROW + 4.0);
            egui::ScrollArea::horizontal().id_salt("rows across").auto_shrink([false, true]).show(ui, |ui| {
                ui.set_min_width(NUMBER + n as f32 * (WIDE + 6.0) + 30.0);
                ui.horizontal(|ui| {
                    ui.add_space(NUMBER);
                    for (i, (_, c)) in r.columns.iter_mut().enumerate() {
                        let b = ui.add_enabled(!locked, TextEdit::singleline(c).font(FontId::new(14.0, theme::bold())).desired_width(WIDE - 8.0));
                        b.on_hover_text(t!("Name of the column. With the right button it is removed")).context_menu(|ui| {
                            if ui.add_enabled(!locked && n > 1, Button::new(t!("Remove the column"))).clicked() {
                                drop_column = Some(i);
                                ui.close();
                            }
                        });
                    }
                });
                egui::ScrollArea::vertical().id_salt("rows down").max_height(360.0).auto_shrink([false, true]).show_rows(ui, high, r.rows.len(), |ui, range| {
                    for i in range {
                        ui.horizontal(|ui| {
                            ui.add_sized([NUMBER - 22.0, high], egui::Label::new(RichText::new(i.to_string()).small().color(look().faint)));
                            if theme::small_tool(ui, icon::CLOSE, &tf!("Remove the row {}", i), !locked) {
                                drop_row = Some(i);
                            }
                            for (c, text) in r.rows[i].2.iter_mut().enumerate() {
                                ui.push_id((i, c), |ui| ui.add_enabled(!locked, TextEdit::singleline(text).desired_width(WIDE - 8.0)));
                            }
                        });
                    }
                });
            });
            if !locked {
                ui.horizontal(|ui| {
                    if ui.add(theme::button(icon::ADD, t!("Row"))).clicked() {
                        r.rows.push((None, vec![Cell::Text(String::new()); n], vec![String::new(); n]));
                    }
                    if ui.add(theme::button(icon::ADD, t!("Column¦new"))).clicked() {
                        let free = (n..).map(|i| format!("Column{i}")).find(|f| !r.columns.iter().any(|c| c.1.eq_ignore_ascii_case(f))).unwrap();
                        r.columns.push((None, free));
                        for (_, cells, texts) in &mut r.rows {
                            cells.push(Cell::Text(String::new()));
                            texts.push(String::new());
                        }
                    }
                });
            }
            if let Some(why) = wrong.as_ref().map(|w| tf!("The table is not right: {}", w)).or(r.error.clone()) {
                ui.add(egui::Label::new(RichText::new(why).color(look().bad)).wrap());
            }
            dialog_ui::foot(ui, |_| {}, |ui| {
                if !locked {
                    accept = ui.add(dialog_ui::main(t!("Accept"))).clicked();
                }
                close = ui.add(dialog_ui::other(if locked { t!("Close¦button") } else { t!("Cancel") })).clicked();
            });
        });
        if let Some(i) = drop_row {
            r.rows.remove(i);
        }
        if let Some(i) = drop_column {
            r.columns.remove(i);
            for (_, cells, texts) in &mut r.rows {
                (cells.remove(i), texts.remove(i));
            }
        }
        if accept {
            // A new cell is as the others of its column, when it can be.
            let like = |c: usize| r.rows.iter().filter(|x| x.0.is_some()).filter_map(|x| x.1.get(c)).find(|x| matches!(x, Cell::Int(_) | Cell::Float(_) | Cell::Bool(_))).cloned();
            let rows: Vec<(Option<usize>, Vec<Cell>)> = r.rows.iter().map(|(was, cells, texts)| (*was, cells.iter().zip(texts).enumerate().map(|(i, (c, t))| match like(i).filter(|_| was.is_none() && !t.is_empty()) {
                Some(l) => l.with(t),
                None => c.with(t),
            }).collect())).collect();
            match self.session.set_rows(&r.file, r.index, &r.columns, &rows) {
                Ok(()) => {
                    self.catalog = None;
                    return self.message = Some((true, t!("Rows changed. It has to be saved").into()));
                }
                Err(e) => r.error = Some(e),
            }
        }
        if !close && !leave {
            self.seeing_rows = Some(r);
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
                    theme::check(ui, &mut a.header, t!("The first row has the names of the columns"));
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
                    theme::check(ui, &mut a.csv.header, t!("The first row has the names of the columns"));
                    theme::check(ui, &mut a.csv.united, t!("Several separators together are only one"));
                    let mut quoted = a.csv.quote.is_some();
                    if theme::check(ui, &mut quoted, t!("The texts can be between quotes")).changed() {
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
