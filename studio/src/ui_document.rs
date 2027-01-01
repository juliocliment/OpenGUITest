//! What a stored file has inside: an XML by its nodes and as a text, the cells of a book or of a CSV, a picture, or a text. The XML and the texts are
//! changed here.

use super::*;
use openguitest_studio::nodes::{self, Node, Sort};
use openguitest_studio::{rows, runner, spreadsheet, suite};

/// Bigger ones are opened with their own program.
const MOST: u64 = 4 << 20;
const COLUMNS: usize = 60;

pub(super) struct Seen {
    file: PathBuf,
    /// The changes that there were when it was read.
    version: u64,
    kind: Kind,
    /// As it is in the box, and whether it has been typed there since.
    text: String,
    changed: bool,
    as_text: bool,
    /// The node that is chosen, those that are folded, and what is being typed of it.
    chosen: Vec<usize>,
    folded: HashSet<Vec<usize>>,
    typed: Option<(String, String)>,
    sheet: usize,
}

enum Kind {
    Xml(Result<Vec<Node>, String>),
    Text,
    /// Each one with its name: the letters of its columns are said when it is a book.
    Cells(Vec<(String, Vec<Vec<String>>)>, bool),
    Picture(egui::TextureHandle, [usize; 2]),
    /// Why it is not seen.
    Nothing(String),
}

fn read(ctx: &egui::Context, file: &Path, text: impl Fn() -> Option<String>) -> (Kind, String) {
    let nothing = |why: String| (Kind::Nothing(why), String::new());
    if suite::has_extension(file, "feature") {
        // A new one is not on the disk until it is saved.
        return text().map_or_else(|| nothing(t!("It cannot be read").into()), |t| (Kind::Text, t));
    }
    let size = match std::fs::metadata(file) {
        Ok(m) => m.len(),
        Err(e) => return nothing(e.to_string()),
    };
    if suite::has_extension(file, "xlsx") || suite::has_extension(file, "xlsm") || suite::has_extension(file, "xls") {
        return match spreadsheet::read(file) {
            Ok(all) => (Kind::Cells(all.iter().map(|s| (s.name.clone(), cells(s))).collect(), true), String::new()),
            Err(e) => nothing(e),
        };
    }
    if size > MOST {
        return nothing(tf!("It is too big to be seen here: {} MB", size >> 20));
    }
    let bytes = std::fs::read(file).unwrap_or_default();
    if bytes.starts_with(b"\x89PNG") {
        return match runner::decode(&bytes) {
            Some((w, h, p)) => (Kind::Picture(ctx.load_texture("stored", egui::ColorImage::from_rgba_unmultiplied([w, h], &p), egui::TextureOptions::LINEAR), [w, h]), String::new()),
            None => nothing(t!("The picture cannot be read").into()),
        };
    }
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return nothing(t!("It is not a text: it is opened with its own program").into());
    }
    let Some(text) = text() else { return nothing(t!("It cannot be read").into()) };
    let kind = if suite::has_extension(file, "xml") || text.trim_start_matches('\u{feff}').trim_start().starts_with("<?xml") {
        Kind::Xml(nodes::read(&text))
    } else if suite::has_extension(file, "csv") {
        Kind::Cells(vec![(String::new(), rows::fields(&text, &rows::separator_of(&text).to_string(), false, Some('"')))], false)
    } else {
        Kind::Text
    };
    (kind, text)
}

fn cells(s: &spreadsheet::Sheet) -> Vec<Vec<String>> {
    let (rows, columns) = s.cells.keys().fold((0, 0), |(r, c), k| (r.max(k.0), c.max(k.1)));
    (1..=rows).map(|r| (1..=columns.min(COLUMNS)).map(|c| s.cells.get(&(r, c)).map(shown).unwrap_or_default()).collect()).collect()
}

/// A date is seen as such, and not as its number.
fn shown(c: &spreadsheet::Cell) -> String {
    let spreadsheet::Cell::Date(n) = c else { return c.shown() };
    // Of the count of days that begins in the year 0, in March: the leap day is the last one.
    let days = n.floor() as i64 + 693_899;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let left = day - (365 * year + year / 4 - year / 100);
    let month = (5 * left + 2) / 153;
    let (d, m) = (left - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    let y = year + era * 400 + i64::from(m <= 2);
    let minutes = (n.fract() * 1440.0).round() as i64;
    let date = format!("{y:04}-{m:02}-{d:02}");
    if minutes == 0 { date } else { format!("{date} {:02}:{:02}", minutes / 60, minutes % 60) }
}

/// `A`, `B`… `AA`.
fn letters(mut n: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            return out;
        }
        n = n / 26 - 1;
    }
}

/// How each sort is called.
fn called(s: Sort) -> &'static str {
    match s {
        Sort::Element => t!("Element"),
        Sort::Attribute => t!("Attribute"),
        Sort::Text => t!("Text"),
        Sort::CData => "CDATA",
        Sort::Comment => t!("Comment"),
        Sort::Instruction => t!("Instruction"),
        Sort::Head => t!("Heading"),
    }
}

enum Act {
    Name(String),
    Value(String),
    Add(nodes::Place, Sort),
    Remove,
}

/// The box with the text of a file: its cursor is known by it.
fn text_box_id(file: &Path) -> egui::Id {
    egui::Id::unique(("text box", file))
}

/// The line where the cursor of the box of a file is, from 1.
pub(super) fn cursor_line(ctx: &egui::Context, file: &Path, text: &str) -> usize {
    let at = egui::text_edit::TextEditState::load(ctx, text_box_id(file)).and_then(|s| s.cursor.char_range()).map_or(0, |r| r.primary.index.0);
    text.chars().take(at).filter(|c| *c == '\n').count() + 1
}

impl Studio {
    /// Takes what has been typed in the text of a document.
    pub(super) fn commit_document(&mut self) -> bool {
        let Some(d) = self.stored.seen.as_mut().filter(|d| d.changed) else { return true };
        d.changed = false;
        let (file, text) = (d.file.clone(), d.text.clone());
        match self.session.open_script(&file).and_then(|_| self.session.set_script(&file, &text)) {
            Ok(()) => true,
            Err(e) => {
                self.message = Some((false, e));
                false
            }
        }
    }

    pub(super) fn document_view(&mut self, ui: &mut Ui, file: &Path) {
        let version = self.session.version;
        if self.stored.seen.as_ref().is_none_or(|d| d.file != file || d.version != version && !d.changed) {
            let (kind, text) = read(ui.ctx(), file, || self.session.script_text(file));
            match self.stored.seen.as_mut().filter(|d| d.file == file) {
                // The same one: what was unfolded and chosen stays.
                Some(d) => (d.version, d.kind, d.text, d.typed) = (version, kind, text, None),
                None => self.stored.seen = Some(Seen { file: file.into(), version, kind, text, changed: false, as_text: false, chosen: vec![], folded: HashSet::new(), typed: None, sheet: 0 }),
            }
        }
        let locked = self.session.locked(file);
        let Some(d) = &mut self.stored.seen else { return };
        let (tree, table) = (matches!(d.kind, Kind::Xml(_)), matches!(&d.kind, Kind::Cells(_, book) if !book));
        if tree || table {
            ui.horizontal(|ui| {
                for (as_text, name) in [(false, if tree { t!("Tree") } else { t!("Table") }), (true, t!("Text"))] {
                    if ui.selectable_label(d.as_text == as_text, name).clicked() {
                        d.as_text = as_text;
                    }
                }
            });
            ui.add_space(4.0);
        }
        let as_text = d.as_text;
        match &d.kind {
            Kind::Nothing(why) => {
                ui.label(RichText::new(why).color(look().dim));
            }
            Kind::Picture(t, [w, h]) => {
                ui.label(RichText::new(format!("{w}×{h}")).small().color(look().dim));
                let room = ui.available_size();
                let scale = (room.x / *w as f32).min(room.y / *h as f32).min(1.0 / ui.ctx().pixels_per_point() * 4.0).max(0.02);
                ui.add(egui::Image::new((t.id(), egui::vec2(*w as f32, *h as f32) * scale)));
            }
            Kind::Cells(all, book) if !as_text => {
                if all.len() > 1 {
                    let mut at = d.sheet;
                    ui.horizontal_wrapped(|ui| {
                        for (i, (name, _)) in all.iter().enumerate() {
                            if ui.selectable_label(at == i, name).clicked() {
                                at = i;
                            }
                        }
                    });
                    d.sheet = at;
                    ui.add_space(4.0);
                }
                if let Some((name, rows)) = all.get(d.sheet.min(all.len().saturating_sub(1))) {
                    table_of(ui, name, rows, *book);
                }
            }
            Kind::Xml(Err(e)) if !as_text => {
                ui.label(RichText::new(tf!("It is not a right document: {e}"; e = e)).color(look().warn));
                ui.label(RichText::new(t!("It can be corrected in its text")).color(look().dim));
            }
            Kind::Xml(Ok(_)) if !as_text => self.nodes_view(ui, file, locked),
            _ => self.text_box(ui, locked),
        }
    }

    fn text_box(&mut self, ui: &mut Ui, locked: bool) {
        let Some(d) = &mut self.stored.seen else { return };
        let xml = matches!(d.kind, Kind::Xml(_));
        let gherkin = suite::has_extension(&d.file, "feature");
        let id = text_box_id(&d.file);
        let go = self.stored.go.take_if(|g| g.0 == d.file).map(|g| g.1);
        if let Some(line) = go {
            // Its cursor goes there, and the box is moved to see it.
            let at = d.text.split('\n').take(line.saturating_sub(1)).map(|l| l.chars().count() + 1).sum::<usize>();
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(at))));
            state.store(ui.ctx(), id);
            ui.memory_mut(|m| m.request_focus(id));
        }
        let mut colours = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| ui.fonts_mut(|f| f.layout_job(if gherkin { scenarios_ui::coloured(text.as_str()) } else { coloured(text.as_str(), xml) }));
        // As high as there is room for, with the number of each line: it is how the errors say them.
        const NUMBERS: i8 = 46;
        let height = ui.text_style_height(&egui::TextStyle::Monospace);
        let rows = ((ui.available_height() - 24.0) / height).floor().max(8.0) as usize;
        let left = ScrollArea::both().id_salt(("text", &d.file)).auto_shrink(false).show(ui, |ui| {
            if let Some(line) = go {
                let top = ui.cursor().top() + ui.text_style_height(&egui::TextStyle::Monospace) * line as f32;
                ui.scroll_to_rect(egui::Rect::from_min_size(egui::pos2(ui.cursor().left(), top), egui::vec2(1.0, 20.0)), Some(Align::Center));
            }
            let margin = Margin { left: NUMBERS, ..Margin::symmetric(4, 2) };
            let out = TextEdit::multiline(&mut d.text).id(id).interactive(!locked).code_editor().layouter(&mut colours).background_color(look().field_over_back).margin(margin).desired_width(f32::INFINITY).desired_rows(rows).show(ui);
            let (mut line, mut begins, seen) = (1, true, ui.clip_rect());
            for row in &out.galley.rows {
                let at = out.galley_pos + row.pos.to_vec2();
                if begins && at.y + height > seen.top() && at.y < seen.bottom() {
                    ui.painter().text(egui::pos2(out.galley_pos.x - 10.0, at.y), egui::Align2::RIGHT_TOP, line.to_string(), FontId::monospace(11.0), look().faint);
                }
                begins = row.ends_with_newline;
                line += usize::from(begins);
            }
            let r = out.response;
            d.changed |= r.changed();
            r.lost_focus()
        }).inner;
        if left {
            self.commit_document();
        }
    }

    /// The document as a tree and, at its side, what is known of the chosen node.
    fn nodes_view(&mut self, ui: &mut Ui, file: &Path, locked: bool) {
        let mut act = None;
        let Some(d) = &mut self.stored.seen else { return };
        let Kind::Xml(Ok(all)) = &d.kind else { return };
        let mut rows: Vec<(Vec<usize>, usize, &Node, bool)> = Vec::new();
        fn walk<'a>(all: &'a [Node], at: &[usize], folded: &HashSet<Vec<usize>>, out: &mut Vec<(Vec<usize>, usize, &'a Node, bool)>) {
            for (i, n) in all.iter().enumerate() {
                let path = [at, &[i]].concat();
                let open = !folded.contains(&path);
                // One that only has a text says it in its own row.
                let inside = n.children.iter().any(|c| c.sort != Sort::Text || n.value.is_empty());
                out.push((path.clone(), at.len(), n, inside));
                if open && inside {
                    walk(&n.children, &path, folded, out);
                }
            }
        }
        walk(all, &[], &d.folded, &mut rows);
        let area = ui.available_rect_before_wrap();
        let middle = area.right() - (area.width() * 0.36).clamp(230.0, 460.0);
        let (mut fold, mut choose) = (None, None);
        ui.scope_builder(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(area.min, egui::pos2(middle - 14.0, area.bottom()))), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().id_salt(("nodes", file)).auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
                for (path, depth, n, inside) in &rows[range.start.min(rows.len())..range.end.min(rows.len())] {
                    let open = !d.folded.contains(path);
                    let done = theme::row(ui, Row { depth: *depth, fold: inside.then_some(open), selected: d.chosen == *path, mark: mark_of(n.sort), icon: if n.sort == Sort::Element { icon::CODE } else { "" }, line: said(n, !open), ..Default::default() });
                    if done.fold_clicked {
                        fold = Some(path.clone());
                    } else if done.response.clicked() {
                        choose = Some(path.clone());
                    }
                }
            });
        });
        ui.painter().vline(middle - 6.0, area.y_range(), egui::Stroke::new(1.0, look().line));
        let node = nodes::at(all, &d.chosen).cloned();
        if let Some(p) = fold {
            if !d.folded.remove(&p) {
                d.folded.insert(p);
            }
        }
        if let Some(p) = choose {
            (d.chosen, d.typed) = (p, None);
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(middle + 6.0, area.top()), area.max)), |ui| match &node {
            None => {
                ui.label(RichText::new(t!("Choose a node to see it and change it")).color(look().dim));
            }
            Some(n) => act = node_values(ui, n, &mut d.typed, locked),
        });
        let (Some(act), Some(n)) = (act, node) else { return };
        // What was typed in the text goes before.
        if !self.commit_document() {
            return;
        }
        let Some(d) = &mut self.stored.seen else { return };
        let path = d.chosen.clone();
        let edits = match &act {
            Act::Name(name) => nodes::rename(&d.text, &path, name.trim()),
            Act::Value(v) => nodes::set_value(&d.text, &path, v),
            Act::Add(place, sort) => nodes::add(&d.text, &path, *place, *sort),
            Act::Remove => nodes::remove(&d.text, &path),
        };
        match edits.and_then(|mut all| {
            all.sort_by_key(|e| std::cmp::Reverse(e.range.start));
            let mut text = d.text.clone();
            all.iter().for_each(|e| text.replace_range(e.range.clone(), &e.text));
            self.session.open_script(file)?;
            self.session.set_script(file, &text)
        }) {
            Err(e) => self.message = Some((false, tf!("It cannot be changed so: {e}"; e = e))),
            Ok(()) => {
                self.message = None;
                let Some(d) = &mut self.stored.seen else { return };
                match act {
                    Act::Remove => d.chosen = vec![],
                    // The new one is what is going to be written.
                    Act::Add(place, sort) => {
                        let last = d.chosen.last().copied().unwrap_or(0);
                        let own = n.children.iter().filter(|c| c.sort == Sort::Attribute).count();
                        match place {
                            nodes::Place::Before => {}
                            nodes::Place::After => *d.chosen.last_mut().unwrap() = last + 1,
                            nodes::Place::Inside => {
                                d.folded.remove(&path);
                                d.chosen.push(if sort == Sort::Attribute { own } else { n.children.len() });
                            }
                        }
                    }
                    _ => {}
                }
                d.typed = None;
            }
        }
    }
}

fn mark_of(s: Sort) -> Color32 {
    match s {
        Sort::Element => look().accent,
        Sort::Attribute => look().keyword,
        Sort::Comment => look().comment,
        Sort::Text | Sort::CData => look().value,
        Sort::Instruction | Sort::Head => look().faint,
    }
}

/// A node in one line.
fn said(n: &Node, folded: bool) -> Line {
    let mut l = Line::default();
    let short = |t: &str| t.chars().take(200).collect::<String>();
    match n.sort {
        Sort::Element => {
            l.strong(&n.name, look().strong);
            if folded {
                for a in n.children.iter().filter(|c| c.sort == Sort::Attribute) {
                    l.small(&format!("   {}=", a.name), look().dim).small(&short(&a.value), look().value);
                }
            }
            if !n.value.is_empty() {
                l.plain(&format!("   {}", short(&n.value)), look().value);
            }
        }
        Sort::Attribute => { l.plain(&n.name, look().keyword).plain(" = ", look().dim).plain(&short(&n.value), look().value); }
        Sort::Text => { l.plain(&short(&n.value), look().value); }
        Sort::CData => { l.small("CDATA   ", look().dim).plain(&short(&n.value), look().value); }
        Sort::Comment => { l.plain(&short(n.value.trim()), look().comment); }
        Sort::Instruction | Sort::Head => { l.plain(&n.name, look().dim).small(&format!("   {}", short(&n.value)), look().faint); }
    }
    l
}

fn node_values(ui: &mut Ui, n: &Node, typed: &mut Option<(String, String)>, locked: bool) -> Option<Act> {
    let mut act = None;
    ui.label(RichText::new(called(n.sort)).font(FontId::new(15.0, theme::bold())).color(look().strong));
    ui.add_space(4.0);
    let (name, value) = typed.get_or_insert_with(|| (n.name.clone(), n.value.clone()));
    let on = !locked && n.sort != Sort::Head;
    if matches!(n.sort, Sort::Element | Sort::Attribute | Sort::Instruction | Sort::Head) {
        ui.label(RichText::new(t!("Name")).small().color(look().dim));
        let r = ui.add_enabled(on, TextEdit::singleline(name).background_color(look().field_over_back).desired_width(f32::INFINITY));
        if r.lost_focus() && *name != n.name {
            act = Some(Act::Name(name.clone()));
        }
        ui.add_space(6.0);
    }
    // One with others inside has no text of its own.
    if n.sort != Sort::Element || !n.value.is_empty() || n.children.iter().all(|c| c.sort == Sort::Attribute) {
        ui.label(RichText::new(t!("Value")).small().color(look().dim));
        let r = ui.add_enabled(on, TextEdit::multiline(value).background_color(look().field_over_back).desired_width(f32::INFINITY).desired_rows(3));
        if r.lost_focus() && *value != n.value {
            act = Some(Act::Value(value.clone()));
        }
        ui.add_space(6.0);
    }
    if !on {
        return None;
    }
    ui.horizontal_wrapped(|ui| {
        for (place, title) in [(nodes::Place::Inside, t!("Add inside")), (nodes::Place::Before, t!("Add before")), (nodes::Place::After, t!("Add after"))] {
            let some: Vec<Sort> = [Sort::Element, Sort::Attribute, Sort::Text, Sort::Comment, Sort::CData, Sort::Instruction].into_iter().filter(|s| nodes::admits(n.sort, place, *s)).collect();
            if some.is_empty() {
                continue;
            }
            ui.menu_button(title, |ui| {
                for s in some {
                    if ui.button(called(s)).clicked() {
                        act = Some(Act::Add(place, s));
                        ui.close();
                    }
                }
            });
        }
        if ui.add(Button::new((theme::symbol(icon::DELETE, 13.0, look().bad), RichText::new(t!("Remove")).color(look().bad)))).clicked() {
            act = Some(Act::Remove);
        }
    });
    act
}

/// Rows and columns. The first row of a CSV has their names.
fn table_of(ui: &mut Ui, name: &str, rows: &[Vec<String>], book: bool) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0).min(COLUMNS);
    if columns == 0 {
        ui.label(RichText::new(t!("It is empty")).color(look().dim));
        return;
    }
    // As wide as what the first rows say.
    let widths: Vec<f32> = (0..columns).map(|c| rows.iter().take(200).filter_map(|r| r.get(c)).map(|t| t.chars().count().min(40)).max().unwrap_or(0) as f32 * 8.0 + 24.0).map(|w| w.max(48.0)).collect();
    let cell = |ui: &mut Ui, text: &str, width: f32, shade: Color32, strong: bool| {
        let (rect, r) = ui.allocate_exact_size(egui::vec2(width, ROW), egui::Sense::hover());
        let font = if strong { FontId::new(13.0, theme::bold()) } else { FontId::proportional(13.0) };
        ui.painter().with_clip_rect(rect.shrink2(egui::vec2(4.0, 0.0))).text(egui::pos2(rect.left() + 6.0, rect.center().y), egui::Align2::LEFT_CENTER, text.lines().next().unwrap_or(""), font, shade);
        ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, look().line));
        if text.chars().count() > 40 || text.contains('\n') {
            r.on_hover_text(text);
        }
    };
    let titled = !book && !rows.is_empty();
    ScrollArea::horizontal().id_salt(("cells", name)).auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.horizontal(|ui| {
            cell(ui, "", 52.0, look().faint, false);
            for (c, w) in widths.iter().enumerate() {
                let title = if titled { rows[0].get(c).cloned().unwrap_or_default() } else { letters(c) };
                cell(ui, &title, *w, look().dim, true);
            }
        });
        let from = usize::from(titled);
        ScrollArea::vertical().id_salt(("rows", name)).auto_shrink(false).show_rows(ui, ROW, rows.len() - from, |ui, range| {
            for r in range {
                ui.horizontal(|ui| {
                    cell(ui, &(r + 1).to_string(), 52.0, look().faint, false);
                    for (c, w) in widths.iter().enumerate() {
                        cell(ui, rows[r + from].get(c).map_or("", String::as_str), *w, look().text, false);
                    }
                });
            }
        });
    });
}

/// The colours of an XML. Any other text has only one.
fn coloured(text: &str, xml: bool) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut add = |t: &str, color: Color32| if !t.is_empty() { job.append(t, 0.0, egui::TextFormat { font_id: FontId::monospace(13.5), color, ..Default::default() }) };
    let mut rest = text;
    while xml && !rest.is_empty() {
        let Some(open) = rest.find('<') else { break };
        add(&rest[..open], look().value);
        rest = &rest[open..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(rest.len(), |e| e + 3);
            add(&rest[..end], look().comment);
            rest = &rest[end..];
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            let end = rest.find("]]>").map_or(rest.len(), |e| e + 3);
            add(&rest[..end], look().value);
            rest = &rest[end..];
            continue;
        }
        // The name, and then its attributes with their values.
        let end = rest.find('>').map_or(rest.len(), |e| e + 1);
        let tag = &rest[..end];
        let name = tag[1..].find(|c: char| c.is_whitespace() || c == '>').map_or(tag.len(), |e| e + 1);
        add(&tag[..name], look().strong);
        let mut inside = &tag[name..];
        while let Some(from) = inside.find('"') {
            let to = inside[from + 1..].find('"').map_or(inside.len(), |e| from + e + 2);
            add(&inside[..from], look().keyword);
            add(&inside[from..to], look().value);
            inside = &inside[to..];
        }
        add(inside, look().strong);
        rest = &rest[end..];
    }
    add(rest, look().text);
    job.wrap.max_width = f32::INFINITY;
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_said_as_excel_does() {
        let date = |n: f64| shown(&spreadsheet::Cell::Date(n));
        assert_eq!((date(46385.0), date(45351.5), date(1.0)), ("2026-12-29".into(), "2024-02-29 12:00".into(), "1899-12-31".into()));
        assert_eq!([0, 25, 26, 701, 702].map(letters), ["A", "Z", "AA", "ZZ", "AAA"]);
    }

    #[test]
    fn an_xml_keeps_all_its_text_with_colours() {
        for t in ["<?xml version=\"1.0\"?>\n<a b=\"1\"><!-- c --> t <c/></a>", "<a", "x < y", "<a b=\"", ""] {
            assert_eq!(coloured(t, true).text, t);
        }
    }
}
