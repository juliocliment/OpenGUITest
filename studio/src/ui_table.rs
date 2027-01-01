//! Editor of expected tables.

use super::*;
use eframe::egui::{Align2, Id, Rect, Sense, Stroke, pos2, vec2};
use openguitest_studio::session::Use;
use openguitest_studio::table::{self, Cell, Table};

pub(super) struct TableView {
    pub(super) file: PathBuf,
    /// Name with which the project knows it: the one that the steps write.
    name: String,
    pub(super) cell: (usize, usize),
    /// The box of the cell has to take the focus.
    fresh: bool,
    uses: Option<Vec<Use>>,
}

enum Change {
    Add,
    Copy,
    Remove,
    Up,
    Down,
    RemoveColumn,
    Key(bool),
    Ignored(bool),
    Partial(bool),
}

fn many(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Width of each column, by what it has.
fn widths(t: &Table) -> Vec<f32> {
    (0..t.columns.len()).map(|c| {
        let longest = t.rows.iter().map(|r| r[c].text.chars().count()).chain([t.columns[c].name.chars().count() + 4]).max().unwrap_or(0);
        (longest as f32 * 7.4 + 22.0).clamp(64.0, 420.0)
    }).collect()
}

impl Studio {
    pub(super) fn show_table(&mut self, project: usize, file: &Path) {
        let name = self.session.suite.as_ref().and_then(|s| s.projects.get(project)?.tables.iter().find(|t| file_id(&t.path) == file_id(file))).map_or_else(|| name_of(file), |t| t.name.clone());
        match self.session.open_table(file) {
            Ok(()) => self.table = Some(TableView { file: file.into(), name, cell: (0, 0), fresh: false, uses: None }),
            Err(e) => self.message = Some((false, e)),
        }
    }

    pub(super) fn open_table_named(&mut self, project: usize, name: &str) {
        let found = self.session.suite.as_ref().and_then(|s| s.projects.get(project)?.tables.iter().position(|t| t.name.eq_ignore_ascii_case(name)));
        match found {
            Some(i) => {
                self.choose(Chosen::Part(project, ListKind::Tables, i));
            }
            None => self.message = Some((false, tf!("The project does not have the table {name}"; name = name))),
        }
    }

    pub(super) fn table_view(&mut self, ui: &mut Ui) {
        let Some(v) = &self.table else { return };
        let (file, name) = (v.file.clone(), v.name.clone());
        let Some(t) = self.session.table(&file) else {
            self.table = None;
            return;
        };
        let about = format!("{} · {}{}", many(t.rows.len(), t!("row")), many(t.columns.len(), t!("column")), if t.partial { t!(" · the control can have more rows") } else { "" });
        heading(ui, icon::TABLE, look().good, &name, self.session.is_modified(&file), if t.old { "" } else { &about }, |ui| {
            if !t.old {
                beside(ui, &about, look().dim);
            }
        });
        if t.old {
            ui.label(RichText::new(t!("It is in an old format that cannot be read here")).color(look().warn));
            return;
        }
        if t.is_empty() {
            ui.label(RichText::new(t!("It has nothing: neither columns nor rows")).color(look().dim));
            return;
        }
        let locked = self.session.locked(&file);
        let mut change = None;
        if !locked {
            let some = !t.rows.is_empty();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if ui.add(theme::button(icon::ADD, t!("Add row"))).clicked() {
                    change = Some(Change::Add);
                }
                for (symbol, text, c) in [(icon::COPY, t!("Duplicate row"), Change::Copy), (icon::UP, t!("Move row up"), Change::Up), (icon::DOWN, t!("Move row down"), Change::Down), (icon::DELETE, t!("Remove row"), Change::Remove)] {
                    if theme::tool(ui, symbol, text, "", some) {
                        change = Some(c);
                    }
                }
            });
        }
        self.table_cells(ui, &file, locked);
        if let Some(c) = change {
            self.change_table(&file, c);
        }
    }

    fn table_cells(&mut self, ui: &mut Ui, file: &Path, locked: bool) {
        const HEAD: f32 = 30.0;
        const GUTTER: f32 = 44.0;
        let Some(t) = self.session.table(file).cloned() else { return };
        let Some(v) = &mut self.table else { return };
        v.cell = (v.cell.0.min(t.rows.len().saturating_sub(1)), v.cell.1.min(t.columns.len().saturating_sub(1)));
        let (cell, fresh) = (v.cell, std::mem::take(&mut v.fresh));
        let widths = widths(&t);
        let left: Vec<f32> = widths.iter().scan(GUTTER, |x, w| { let at = *x; *x += w; Some(at) }).collect();
        let total = vec2(GUTTER + widths.iter().sum::<f32>(), HEAD + t.rows.len() as f32 * ROW);
        let mut chosen = None;
        ScrollArea::both().id_salt(file).auto_shrink(false).show(ui, |ui| {
            let (all, response) = ui.allocate_exact_size(total, Sense::click());
            let painter = ui.painter_at(ui.clip_rect());
            let clip = ui.clip_rect();
            let text = |r: Rect, t: &str, color: Color32, font: FontId| {
                let mut line = Line::default();
                line.add(t, font, color);
                line.0.wrap = egui::text::TextWrapping { max_width: r.width() - 12.0, max_rows: 1, break_anywhere: true, ..Default::default() };
                let g = painter.layout_job(line.0);
                painter.galley(pos2(r.left() + 7.0, r.center().y - g.size().y / 2.0), g, color);
            };
            for (r, row) in t.rows.iter().enumerate() {
                let y = all.top() + HEAD + r as f32 * ROW;
                if y + ROW < clip.top() || y > clip.bottom() {
                    continue;
                }
                painter.text(pos2(all.left() + GUTTER - 10.0, y + ROW / 2.0), Align2::RIGHT_CENTER, r, FontId::proportional(12.0), look().faint);
                for (c, cell_now) in row.iter().enumerate() {
                    let rect = Rect::from_min_size(pos2(all.left() + left[c], y), vec2(widths[c], ROW));
                    let selected = cell == (r, c);
                    painter.rect_filled(rect, 0.0, if selected { look().selected } else if r % 2 == 0 { look().panel } else { look().back });
                    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, look().line), egui::StrokeKind::Inside);
                    if cell_now.ignored {
                        // It is not compared: crossed out, and not only dimmed.
                        if !selected {
                            painter.rect_filled(rect.shrink(1.0), 0.0, look().raised);
                        }
                        text(rect, &tf!("{} (any)", cell_now.text), look().dim, FontId::new(13.0, theme::bold()));
                    } else if !(selected && !locked) {
                        text(rect, &cell_now.text, if cell_now.kind == "String" { look().text } else { look().code }, FontId::proportional(14.0));
                    }
                }
            }
            // The names stay when the rows go up.
            let top = all.top().max(clip.top());
            for (c, column) in t.columns.iter().enumerate() {
                let rect = Rect::from_min_size(pos2(all.left() + left[c], top), vec2(widths[c], HEAD));
                painter.rect_filled(rect, 0.0, look().raised);
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0, look().line), egui::StrokeKind::Inside);
                text(rect, &if column.key { tf!("{} · key", column.name) } else { column.name.clone() }, if column.key { look().warn } else { look().strong }, FontId::new(14.0, theme::bold()));
            }
            if let Some(p) = response.interact_pointer_pos().filter(|p| response.clicked() && p.y > top + HEAD) {
                let r = ((p.y - all.top() - HEAD) / ROW) as usize;
                let c = left.iter().rposition(|x| p.x >= all.left() + x);
                chosen = c.filter(|c| r < t.rows.len() && p.x < all.left() + left[*c] + widths[*c]).map(|c| (r, c));
            }
            // The box of the chosen cell, over it.
            let y = all.top() + HEAD + cell.0 as f32 * ROW;
            let now = t.rows.get(cell.0).and_then(|r| r.get(cell.1));
            if let Some(now) = now.filter(|c| !locked && !c.ignored && y >= top + HEAD - 1.0) {
                let rect = Rect::from_min_size(pos2(all.left() + left[cell.1], y), vec2(widths[cell.1], ROW));
                let place = Place::Cell(file.into(), cell.0, cell.1);
                let mine = self.typing.as_ref().filter(|t| t.place == place);
                let (mut typed, error) = mine.map_or_else(|| (now.text.clone(), None), |t| (t.text.clone(), t.error.clone()));
                let id = Id::unique(("cell", file, cell));
                let edit = TextEdit::singleline(&mut typed).id(id).font(FontId::proportional(14.0)).margin(Margin::symmetric(6, 3)).background_color(look().selected).text_color(if error.is_some() { look().bad } else { look().strong });
                let r = ui.put(rect, edit);
                if fresh {
                    r.request_focus();
                }
                if r.changed() {
                    self.typing = Some(Typing { place: place.clone(), text: typed, error: None });
                }
                if r.lost_focus() {
                    let (esc, enter, tab) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter), i.key_pressed(Key::Tab)));
                    if esc && self.typing.as_ref().is_some_and(|t| t.place == place) {
                        self.typing = None;
                        self.message = None;
                    }
                    // As in a spreadsheet.
                    if enter && cell.0 + 1 < t.rows.len() {
                        chosen = chosen.or(Some((cell.0 + 1, cell.1)));
                    } else if tab {
                        chosen = chosen.or(Some(if cell.1 + 1 < t.columns.len() { (cell.0, cell.1 + 1) } else { ((cell.0 + 1).min(t.rows.len() - 1), 0) }));
                    }
                    if !esc && self.typing.as_ref().is_some_and(|t| t.place == place) && !self.commit() {
                        chosen = None;
                    }
                }
            }
        });
        if let Some(to) = chosen.filter(|_| self.commit()) {
            if let Some(v) = &mut self.table {
                v.cell = to;
                v.fresh = true;
            }
        }
    }

    fn change_table(&mut self, file: &Path, change: Change) {
        if !self.commit() {
            return;
        }
        self.message = None;
        let Some((r, c)) = self.table.as_ref().map(|v| v.cell) else { return };
        let rows = self.session.table(file).map_or(0, |t| t.rows.len());
        let mut to = r;
        let done = self.session.edit_table(file, |doc, t| match change {
            Change::Add => {
                to = r + 1;
                let empty = vec![Cell { text: String::new(), kind: "String".into(), ignored: false }; t.columns.len()];
                table::insert_row(doc, (r + 1).min(rows), &empty)
            }
            Change::Copy => {
                to = r + 1;
                table::insert_row(doc, r + 1, t.rows.get(r).ok_or(t!("the table has no rows"))?)
            }
            Change::Remove => table::remove_row(doc, r),
            Change::Up if r > 0 => {
                to = r - 1;
                table::move_row(doc, r, r - 1)
            }
            Change::Down if r + 1 < rows => {
                to = r + 1;
                table::move_row(doc, r, r + 2)
            }
            Change::Up | Change::Down => Ok(vec![]),
            Change::RemoveColumn => table::remove_column(doc, c),
            Change::Key(on) => table::set_key(doc, c, on),
            Change::Ignored(on) => table::set_ignored(doc, r, c, on),
            Change::Partial(on) => table::set_partial(doc, on),
        });
        match (done, &mut self.table) {
            (Ok(()), Some(v)) => v.cell.0 = to,
            (Err(e), _) => self.message = Some((false, e)),
            _ => {}
        }
    }

    pub(super) fn table_side(&mut self, ui: &mut Ui) {
        let Some(v) = &self.table else { return };
        let (file, name, (r, c)) = (v.file.clone(), v.name.clone(), v.cell);
        let Some(t) = self.session.table(&file).filter(|t| !t.old && !t.is_empty()).cloned() else { return };
        let editable = !self.session.locked(&file);
        let (mut change, mut remove_column) = (None, false);
        ui.label(RichText::new(t!("Control to compare with")).small().color(look().dim));
        let place = Place::TableObject(file.clone());
        self.input(ui, &place, f32::INFINITY);
        ui.horizontal(|ui| {
            if editable {
                self.aim_button(ui, inspect_ui::To::Object(place.clone()), "");
            }
            if let Some(o) = &t.object {
                if theme::tool(ui, icon::LOOK, t!("See in the inspector"), t!("How it is recognised and where it is used"), true) {
                    self.inspect_alias(&o.value);
                }
            }
            if theme::tool(ui, icon::SEARCH, t!("Search"), t!("Choose an object of the name mapping"), editable) && self.commit() {
                self.picker = Some(Picker::new(Choice::Object(place.clone())));
            }
        });
        ui.add_space(8.0);
        self.failed_side(ui, &file);
        self.bring_buttons(ui, &file, &t, editable);
        ui.add_space(8.0);
        let mut check = |ui: &mut Ui, on: bool, text: &str, hint: &str, make: fn(bool) -> Change| {
            let mut now = on;
            if ui.add_enabled(editable, theme::Check::new(&mut now, text)).on_hover_text(hint).changed() {
                change = Some(make(now));
            }
        };
        check(ui, t.partial, t!("The control can have more rows"), t!("Only the first ones are compared, as many as the table has"), Change::Partial);
        if let (Some(column), Some(cell)) = (t.columns.get(c), t.rows.get(r).and_then(|x| x.get(c))) {
            ui.add_space(10.0);
            ui.label(RichText::new(tf!("Column {}", column.name)).color(look().strong));
            check(ui, column.key, t!("It is a key"), t!("Rows are matched by what the key columns have, and not by their order"), Change::Key);
            if ui.add_enabled(editable, theme::button(icon::DELETE, t!("Remove column"))).clicked() {
                remove_column = true;
            }
            ui.add_space(10.0);
            ui.label(RichText::new(tf!("Cell of row {r}"; r = r)).color(look().strong));
            let kind = match cell.kind.as_str() {
                "String" => t!("text"),
                "Integer" => t!("whole number"),
                "Double" => t!("decimal, with a point"),
                "Date" => t!("date, such as 2026-12-31"),
                other => other,
            };
            ui.label(RichText::new(tf!("Type: {kind}"; kind = kind)).small().color(look().dim));
            check(ui, cell.ignored, t!("Anything will do"), t!("This cell is not compared"), Change::Ignored);
        }
        ui.add_space(10.0);
        if ui.button(t!("Who uses it¦picture")).clicked() {
            let uses = self.session.uses_of_table(&name);
            if let Some(v) = &mut self.table {
                v.uses = Some(uses);
            }
        }
        let mut go = None;
        if let Some(uses) = self.table.as_ref().and_then(|v| v.uses.as_ref()) {
            if uses.is_empty() {
                ui.label(RichText::new(t!("No keyword test. Scripts are not looked at")).small().color(look().dim));
            }
            for u in uses {
                let mut line = Line::default();
                line.plain(&u.name, look().text).small(&format!("   {}", if u.steps.len() == 1 { t!("1 step").into() } else { tf!("{} steps¦usage", u.steps.len()) }), look().faint);
                if theme::row(ui, Row::flat(icon::TEST, look().accent, line)).response.clicked() {
                    go = Some(u.clone());
                }
            }
        }
        if let Some(x) = change.or(remove_column.then_some(Change::RemoveColumn)) {
            self.change_table(&file, x);
        }
        if let Some(u) = go.filter(|_| self.commit()) {
            self.go_to_use(&u);
        }
    }
}
