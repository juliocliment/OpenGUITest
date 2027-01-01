//! Expected tables (`.tcTbl`): what a grid or a list had to have. As in `edit.rs`, whole lines move, and a
//! cell changes only its text.

use crate::edit::{Lines, child, dedented, elements, indented, read};
use crate::keyword::{Field, Format};
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;
use std::ops::Range;

type P<T> = Result<T, String>;

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// Name, or the number of the column when it has none.
    pub name: String,
    /// Rows are matched by what these columns have, and not by their order.
    pub key: bool,
    /// Column of the control it was taken from: a table may leave some out.
    pub at: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    /// `String`, `Integer`, `Double` or `Date`.
    pub kind: String,
    /// It may have anything.
    pub ignored: bool,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    /// Control that it is compared with.
    pub object: Option<Field>,
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Cell>>,
    /// Only the first rows are compared, and the control may have more.
    pub partial: bool,
    /// Written by an older version, all together: it can be read, but not changed.
    pub old: bool,
}

const IGNORED: &str = "NotToCompare";

/// Columns without a name are called by their number.
fn short(name: &str) -> String {
    name.strip_prefix("[Unnamed column ").and_then(|n| n.strip_suffix(']')).map_or(name, |n| n).to_string()
}

/// Column of the control that a column of the table came from.
fn position(name: &str, i: usize) -> usize {
    name.strip_prefix("[Unnamed column ").and_then(|n| n.strip_suffix(']')).and_then(|n| n.parse().ok()).unwrap_or(i)
}

/// Tables of older versions: everything in one hexadecimal text.
fn old_table(text: &str) -> Option<Table> {
    struct Bytes<'a>(&'a [u8]);
    impl Bytes<'_> {
        fn take(&mut self, n: usize) -> Option<&[u8]> {
            let (head, tail) = self.0.split_at_checked(n)?;
            self.0 = tail;
            Some(head)
        }
        fn number(&mut self) -> Option<usize> {
            Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
        }
        fn text(&mut self) -> Option<String> {
            let n = self.number()?;
            let units: Vec<u16> = self.take(n)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16(&units).ok()
        }
    }
    let bytes: Vec<u8> = (0..text.len() / 2).map(|i| u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()).collect::<Option<_>>()?;
    let mut b = Bytes(&bytes);
    b.take(4)?;
    let name = b.text()?;
    b.take(4)?;
    let object = b.text()?;
    // The object again, and the most rows to compare.
    b.take(9)?;
    b.text()?;
    let most = b.number()?;
    let mut columns = Vec::new();
    for i in 0..b.number()? {
        let name = b.text()?;
        let key = b.take(2)?[0] != 0;
        columns.push(Column { at: position(&name, i), name: short(&name), key });
    }
    let mut rows = Vec::new();
    for _ in 0..b.number()? {
        let mut row = Vec::new();
        for _ in 0..b.number()? {
            // Only texts (8) are known.
            if b.take(3)? != [1, 8, 0] {
                return None;
            }
            row.push(Cell { text: b.text()?, kind: "String".into(), ignored: false });
        }
        rows.push(row);
    }
    let mut field = Field::missing("Object");
    field.value = object;
    Some(Table { name, object: Some(field), columns, partial: most != 0x7fff_ffff, rows, old: true })
}

impl Table {
    /// Whether there is nothing in it, not even its columns: there is nothing to change, nor to compare with.
    pub fn is_empty(&self) -> bool {
        !self.old && self.columns.is_empty() && self.rows.is_empty() && self.object.is_none()
    }

    pub fn read(doc: &Doc) -> P<Table> {
        doc.read(|root, offset| {
            if let Some(old) = child(root, "tableData") {
                return old_table(old.attribute("value").unwrap_or("")).ok_or(t!("old table that is not understood").into());
            }
            // One that TestComplete made and has nothing yet.
            if root.has_tag_name("Root") && elements(root).next().is_none() {
                return Ok(Table { name: String::new(), object: None, columns: vec![], rows: vec![], partial: false, old: false });
            }
            let t = child(root, "Table").ok_or(t!("it is not a table"))?;
            let inside = |tag: &str| child(t, tag).into_iter().flat_map(elements).collect::<Vec<_>>();
            Ok(Table {
                name: t.attribute("Name").unwrap_or("").into(),
                object: child(t, "Source").and_then(|s| Field::attribute(s, offset, "Object", "Object", Format::Code)),
                columns: inside("Columns").iter().enumerate().map(|(i, c)| {
                    let name = c.text().unwrap_or("");
                    Column { name: short(name), key: c.attribute("IsKey") == Some("True"), at: position(name, i) }
                }).collect(),
                rows: inside("Rows").iter().map(|r| elements(*r).map(|c| Cell {
                    text: c.text().unwrap_or("").into(), kind: c.attribute("Type").unwrap_or("String").into(), ignored: c.attribute("CompareStyle") == Some(IGNORED),
                }).collect()).collect(),
                partial: child(t, "Rows").is_some_and(|r| r.has_attribute("SpecifedRowsCount")),
                old: false,
            })
        })
    }
}

fn list<'a, 'b>(root: Node<'a, 'b>, tag: &str) -> P<Node<'a, 'b>> {
    child(root, "Table").and_then(|t| child(t, tag)).ok_or(t!("table with an unknown form").into())
}

fn cell<'a, 'b>(root: Node<'a, 'b>, row: usize, column: usize) -> P<Node<'a, 'b>> {
    elements(list(root, "Rows")?).nth(row).and_then(|r| elements(r).nth(column)).ok_or(t!("that cell is no longer there").into())
}

/// Between the tags of an element with text.
fn inside(lines: &Lines, n: Node) -> Range<usize> {
    let (start, end) = (n.range().start + lines.offset, n.range().end + lines.offset);
    let open = lines.text[start..end].find('>').map_or(end, |i| start + i + 1);
    open..lines.text[open..end].rfind("</").map_or(open, |i| open + i)
}

/// Whether a text is good for a cell of this kind.
fn fits(kind: &str, text: &str) -> bool {
    match kind {
        "Integer" => text.parse::<i64>().is_ok(),
        "Double" => text.parse::<f64>().is_ok(),
        // `2040-12-31T23:59:59.000Z`
        "Date" => text.len() > 10 && text.as_bytes()[10] == b'T' && text.bytes().take(10).enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }),
        _ => true,
    }
}

/// Kind of a cell when someone writes in it: TestComplete makes it an integer when it is one, whatever it was. One with zeros
/// before, or too long, is left as a text, that is compared as it is written.
fn typed(kind: &str, text: &str) -> &'static str {
    if text.parse::<i32>().is_ok_and(|n| n.to_string() == text) {
        return "Integer";
    }
    match kind {
        "Double" if fits(kind, text) => "Double",
        "Date" if fits(kind, text) => "Date",
        _ => "String",
    }
}

pub fn set_cell(doc: &Doc, row: usize, column: usize, text: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let c = cell(root, row, column)?;
        let mut edits = vec![Edit { range: inside(lines, c), text: escape(text) }];
        if let Some(a) = c.attribute_node("Type").filter(|_| c.text().unwrap_or("") != text) {
            let kind = typed(a.value(), text);
            if kind != a.value() {
                edits.push(Edit { range: a.range_value().start + lines.offset..a.range_value().end + lines.offset, text: kind.into() });
            }
        }
        Ok(edits)
    })
}

/// Adds or takes out the first attribute of an element.
fn flag(lines: &Lines, n: Node, name: &str, value: &str, on: bool) -> Vec<Edit> {
    let at = n.range().start + lines.offset + 1 + n.tag_name().name().len();
    match (n.attribute_node(name), on) {
        (Some(a), false) => vec![Edit { range: a.range().start + lines.offset - 1..a.range().end + lines.offset, text: String::new() }],
        (Some(a), true) => vec![Edit { range: a.range_value().start + lines.offset..a.range_value().end + lines.offset, text: value.into() }],
        (None, true) => vec![Edit { range: at..at, text: format!(" {name}=\"{value}\"") }],
        (None, false) => vec![],
    }
}

/// Whether a cell may have anything.
pub fn set_ignored(doc: &Doc, row: usize, column: usize, ignored: bool) -> P<Vec<Edit>> {
    read(doc, |root, lines| Ok(flag(lines, cell(root, row, column)?, "CompareStyle", IGNORED, ignored)))
}

/// Whether the rows are matched by a column.
pub fn set_key(doc: &Doc, column: usize, key: bool) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let c = elements(list(root, "Columns")?).nth(column).ok_or(t!("that column is no longer there"))?;
        Ok(flag(lines, c, "IsKey", "True", key))
    })
}

/// The number of rows that is written when only the first ones are compared.
fn count(lines: &Lines, rows: Node, n: Option<usize>) -> Vec<Edit> {
    match n {
        Some(n) => flag(lines, rows, "SpecifedRowsCount", &n.to_string(), true),
        None => flag(lines, rows, "SpecifedRowsCount", "", false),
    }
}

/// Text of a new table of empty cells, as TestComplete writes one.
pub fn new_table(name: &str, object: &str, (columns, rows): (usize, usize)) -> P<String> {
    if !(1..=200).contains(&columns) || !(1..=1000).contains(&rows) {
        return Err(t!("a table has from 1 to 200 columns and from 1 to 1000 rows").into());
    }
    let columns_text: String = (0..columns).map(|i| format!("\t\t\t<Column>[Unnamed column {i}]</Column>\n")).collect();
    let row = format!("\t\t\t<Row>\n{}\t\t\t</Row>\n", "\t\t\t\t<Cell Type=\"String\"></Cell>\n".repeat(columns));
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Root signature=\"{{F1D3EE30-C2A8-4AFF-801C-1D39E2C902F0}}\" version=\"15.0\">\n\t<Table Name=\"{}\">\n\t\t<Source Object=\"{}\" />\n\
         \t\t<Columns>\n{columns_text}\t\t</Columns>\n\t\t<Rows>\n{}\t\t</Rows>\n\t</Table>\n</Root>\n",
        escape(name), escape(object.trim()), row.repeat(rows)
    );
    Ok(text.replace('\n', "\r\n"))
}

/// Whether only these rows are compared, and the control may have more.
pub fn set_partial(doc: &Doc, partial: bool) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let rows = list(root, "Rows")?;
        Ok(count(lines, rows, partial.then(|| elements(rows).count())))
    })
}

fn written_cell(c: &Cell) -> String {
    format!("<Cell{} Type=\"{}\">{}</Cell>", if c.ignored { format!(" CompareStyle=\"{IGNORED}\"") } else { String::new() }, c.kind, escape(&c.text))
}

fn written(cells: &[Cell]) -> String {
    format!("<Row>\n{}</Row>", cells.iter().map(|c| format!("\t{}\n", written_cell(c))).collect::<String>())
}

/// Puts a row before the one at `index`, or at the end.
pub fn insert_row(doc: &Doc, index: usize, cells: &[Cell]) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let (rows, columns) = (list(root, "Rows")?, elements(list(root, "Columns")?).count());
        if cells.len() != columns {
            return Err(tf!("the row has {} cells and the table, {columns} columns", cells.len(); columns = columns));
        }
        let mut edits = if rows.has_attribute("SpecifedRowsCount") { count(lines, rows, Some(elements(rows).count() + 1)) } else { vec![] };
        let (depth, end) = (lines.depth(rows), doc.new_line());
        let text = indented(&written(cells), depth + 1, end);
        if elements(rows).next().is_some() {
            let at = elements(rows).nth(index).map_or_else(|| lines.closing(rows), |r| lines.of(r).start);
            edits.push(Edit { range: at..at, text });
        } else {
            let close = rows.range().end + lines.offset - " />".len();
            edits.push(Edit { range: close..lines.of(rows).end, text: format!(">{end}{text}{}", indented("</Rows>", depth, end)) });
        }
        Ok(edits)
    })
}

pub fn remove_row(doc: &Doc, index: usize) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let rows = list(root, "Rows")?;
        let all: Vec<_> = elements(rows).collect();
        let r = all.get(index).ok_or(t!("that row is no longer there"))?;
        if all.len() == 1 {
            return Err(t!("a table needs at least one row").into());
        }
        let mut edits = if rows.has_attribute("SpecifedRowsCount") { count(lines, rows, Some(all.len() - 1)) } else { vec![] };
        edits.push(Edit { range: lines.of(*r), text: String::new() });
        Ok(edits)
    })
}

/// Takes a row to another place, given as it is before moving it.
pub fn move_row(doc: &Doc, from: usize, to: usize) -> P<Vec<Edit>> {
    if (from..=from + 1).contains(&to) {
        return Ok(vec![]);
    }
    read(doc, |root, lines| {
        let rows = list(root, "Rows")?;
        let r = elements(rows).nth(from).ok_or(t!("that row is no longer there"))?;
        let text = indented(&dedented(&lines.text[lines.of(r)], lines.depth(r)), lines.depth(r), doc.new_line());
        let at = elements(rows).nth(to).map_or_else(|| lines.closing(rows), |n| lines.of(n).start);
        Ok(vec![Edit { range: at..at, text }, Edit { range: lines.of(r), text: String::new() }])
    })
}

/// Stops looking at a column. Those that stay keep their numbers, so they are still the same ones.
pub fn remove_column(doc: &Doc, index: usize) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let columns: Vec<_> = elements(list(root, "Columns")?).collect();
        let c = columns.get(index).ok_or(t!("that column is no longer there"))?;
        if columns.len() == 1 {
            return Err(t!("a table needs at least one column").into());
        }
        let cells = elements(list(root, "Rows")?).filter_map(|r| elements(r).nth(index));
        Ok(std::iter::once(*c).chain(cells).map(|n| Edit { range: lines.of(n), text: String::new() }).collect())
    })
}

/// What changes in a table with what the control has now.
#[derive(Debug, Default)]
pub struct Brought {
    pub edits: Vec<Edit>,
    /// Cells of the rows that stay.
    pub cells: usize,
    pub added: usize,
    pub removed: usize,
    /// Rows whose key the control does not have now: they stay as they were.
    pub missing: usize,
}

impl Cell {
    fn text(text: &str) -> Cell {
        Cell { text: text.into(), kind: "String".into(), ignored: false }
    }

    /// Whether it is what a control shows, as when they are compared.
    pub fn is(&self, shown: &str) -> bool {
        // As the program writes them: `1.234,50`, and also `1.234`, but not `1.5`.
        let number = |t: &str| {
            let t = t.trim();
            let mut groups = t.trim_start_matches(['-', '+']).split('.');
            let first = groups.next().is_some_and(|g| (1..=3).contains(&g.len()));
            let thousands = t.contains('.') && first && groups.all(|g| g.len() == 3);
            if t.contains(',') || thousands { t.replace('.', "").replace(',', ".").parse::<f64>().ok() } else { t.parse().ok() }
        };
        self.ignored || self.text == shown || match self.kind.as_str() {
            "Integer" | "Double" => self.text.parse().ok().zip(number(shown)).is_some_and(|(a, b): (f64, f64)| (a - b).abs() < 1e-9),
            // `2040-12-31T23:59:59.000Z` is shown as `31/12/2040 23:59:59`.
            "Date" => self.text.split_once('T').is_some_and(|(day, time)| {
                let day: Vec<&str> = day.split('-').rev().collect();
                shown == format!("{} {}", day.join("/"), time.get(..8).unwrap_or(""))
            }),
            _ => false,
        }
    }

    /// The same cell with what the control shows. Its kind stays when it can.
    fn with(&self, shown: &str) -> Cell {
        if self.is(shown) {
            return self.clone();
        }
        let kind = if self.kind != "Date" && fits(&self.kind, shown) { self.kind.clone() } else { "String".into() };
        Cell { text: shown.into(), kind, ignored: false }
    }
}

/// A text that cannot be written in a table.
fn writable(rows: &[Vec<String>]) -> P<()> {
    let bad = |t: &String| t.chars().any(|c| (c < ' ' && !"\t\r\n".contains(c)) || "\u{fffe}\u{ffff}".contains(c));
    match rows.iter().enumerate().find_map(|(r, row)| Some((r, row.iter().position(bad)?))) {
        Some((r, c)) => Err(tf!("the cell at row {r}, column {c}, has a character that cannot be stored in a table"; r = r, c = c)),
        None => Ok(()),
    }
}

/// What a grid or a list has, with all its columns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    /// Their names: empty, or missing, for those that have none.
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Text of a table with what a control has.
pub fn table_with(name: &str, object: &str, shown: &Shown, partial: bool) -> P<String> {
    let rows = &shown.rows;
    let columns = rows.first().ok_or(t!("the control has no rows"))?.len();
    if rows.iter().any(|r| r.len() != columns) {
        return Err(t!("the rows of the control do not all have the same columns").into());
    }
    writable(rows)?;
    writable(std::slice::from_ref(&shown.columns))?;
    let mut doc = Doc::create(std::path::Path::new(name));
    doc.apply(vec![Edit { range: 0..0, text: new_table(name, object, (columns, 1))? }])?;
    let table = Table { partial, ..Table::read(&doc)? };
    if partial {
        let edits = set_partial(&doc, true)?;
        doc.apply(edits)?;
    }
    let edits = bring(&doc, &table, shown, true)?.edits;
    doc.apply(edits)?;
    // As TestComplete writes the ones with a name.
    let named = doc.read(|root, offset| -> P<Vec<Edit>> {
        let all = elements(list(root, "Columns")?).zip(&shown.columns).filter(|(_, n)| !n.trim().is_empty());
        Ok(all.map(|(c, n)| Edit { range: c.range().start + offset..c.range().end + offset, text: format!("<Column>{}</Column>", escape(n)) }).collect::<Vec<_>>())
    })?;
    doc.apply(named)?;
    Ok(doc.text().to_string())
}

/// Column of the control for each one of the table, and the names that have changed. Those with a name are looked for by it;
/// in a table with all the columns, such as one of dates, the name may have changed.
fn places(table: &Table, control: &Shown) -> P<(Vec<usize>, Vec<(usize, String)>)> {
    let (mut places, mut names) = (Vec::new(), Vec::new());
    let known = control.columns.iter().any(|n| !n.trim().is_empty());
    let same = control.columns.len() == table.columns.len();
    for (i, c) in table.columns.iter().enumerate() {
        let named = c.name != c.at.to_string();
        if !known || !named || control.columns.get(c.at).is_some_and(|n| *n == c.name) {
            places.push(c.at);
        } else if let Some(at) = control.columns.iter().position(|n| *n == c.name) {
            places.push(at);
        } else if same && !control.columns[i].trim().is_empty() {
            places.push(i);
            names.push((i, control.columns[i].clone()));
        } else {
            return Err(tf!("the control does not have the column '{}' now", c.name));
        }
    }
    Ok((places, names))
}

/// Puts what the control has now, given with all its columns. Only the rows that the table looks at: those with the same
/// key or, in one that has only the first ones, as many as it has; with `whole`, all of them. Cells that may have
/// anything, and those that are the same, stay.
pub fn bring(doc: &Doc, table: &Table, control: &Shown, whole: bool) -> P<Brought> {
    let (places, names) = places(table, control)?;
    let shown = &control.rows;
    let width = places.iter().map(|c| c + 1).max().unwrap_or(0);
    if let Some(r) = shown.iter().find(|r| r.len() < width) {
        return Err(tf!("the control has {} columns and the table looks up to {width}", r.len(); width = width));
    }
    let shown: Vec<Vec<String>> = shown.iter().map(|r| places.iter().map(|c| r[*c].clone()).collect()).collect();
    writable(&shown)?;
    let keys: Vec<usize> = (0..table.columns.len()).filter(|c| table.columns[*c].key).collect();
    let mut out = Brought::default();
    // Which row of the table each new one comes from, and what it will have.
    let mut rows: Vec<(Option<usize>, Vec<Cell>)> = Vec::new();
    let now = |old: usize, texts: &[String]| table.rows[old].iter().zip(texts).map(|(c, t)| c.with(t)).collect::<Vec<_>>();
    let alike = |old: &[Cell], texts: &[String]| keys.iter().all(|&k| old[k].is(&texts[k]));
    if whole || keys.is_empty() {
        // A column that is not looked at in any row, is not either in those that enter.
        let ignored: Vec<bool> = (0..table.columns.len()).map(|c| !table.rows.is_empty() && table.rows.iter().all(|r| r[c].ignored)).collect();
        let most = if table.partial && !whole { table.rows.len() } else { usize::MAX };
        let mut used = vec![false; table.rows.len()];
        for (i, texts) in shown.iter().take(most).enumerate() {
            let old = if keys.is_empty() { Some(i).filter(|i| *i < table.rows.len()) } else { (0..table.rows.len()).find(|&o| !used[o] && alike(&table.rows[o], texts)) };
            rows.push((old, match old {
                Some(o) => {
                    used[o] = true;
                    now(o, texts)
                }
                None => texts.iter().zip(&ignored).map(|(t, i)| Cell { ignored: *i, ..Cell::text(t) }).collect(),
            }));
        }
        out.removed = used.iter().filter(|u| !**u).count();
    } else {
        for (i, old) in table.rows.iter().enumerate() {
            let found = shown.iter().find(|r| alike(old, r));
            out.missing += usize::from(found.is_none());
            rows.push((Some(i), found.map_or_else(|| old.clone(), |r| now(i, r))));
        }
    }
    if rows.is_empty() {
        return Err(t!("the control has no rows").into());
    }
    out.added = rows.iter().filter(|r| r.0.is_none()).count();
    out.cells = rows.iter().filter_map(|(old, row)| Some(table.rows[(*old)?].iter().zip(row).filter(|(a, b)| a != b).count())).sum();
    let in_place = rows.len() == table.rows.len() && rows.iter().enumerate().all(|(i, r)| r.0 == Some(i));
    out.edits = if in_place {
        read(doc, |root, lines| {
            let mut edits = Vec::new();
            for (r, row) in rows.iter().enumerate() {
                for (c, new) in row.1.iter().enumerate().filter(|(c, new)| **new != table.rows[r][*c]) {
                    let n = cell(root, r, c)?;
                    edits.push(if new.kind == table.rows[r][c].kind {
                        Edit { range: inside(lines, n), text: escape(&new.text) }
                    } else {
                        Edit { range: n.range().start + lines.offset..n.range().end + lines.offset, text: written_cell(new) }
                    });
                }
            }
            Ok(edits)
        })?
    } else {
        read(doc, |root, lines| {
            let list = list(root, "Rows")?;
            let all: Vec<_> = elements(list).collect();
            let (first, last) = (all.first().ok_or(t!("table without rows"))?, all[all.len() - 1]);
            let text = rows.iter().map(|r| written(&r.1)).collect::<Vec<_>>().join("\n");
            let mut edits = if table.partial { count(lines, list, Some(rows.len())) } else { vec![] };
            edits.push(Edit { range: lines.of(*first).start..lines.of(last).end, text: indented(&text, lines.depth(*first), doc.new_line()) });
            Ok(edits)
        })?
    };
    if !names.is_empty() {
        out.edits.extend(read(doc, |root, lines| {
            let columns: Vec<_> = elements(list(root, "Columns")?).collect();
            Ok(names.iter().map(|(c, name)| Edit { range: inside(lines, columns[*c]), text: escape(name) }).collect::<Vec<_>>())
        })?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(r: &[&[&str]]) -> Vec<Vec<String>> {
        r.iter().map(|r| r.iter().map(|t| t.to_string()).collect()).collect()
    }

    fn shown(r: &[&[&str]]) -> Shown {
        Shown { columns: vec![], rows: rows(r) }
    }

    fn doc(text: &str) -> Doc {
        let mut d = Doc::create(std::path::Path::new("t.tcTbl"));
        d.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap();
        d
    }

    fn brought(d: &mut Doc, r: &[&[&str]], whole: bool) -> (Brought, Vec<Vec<String>>) {
        let t = Table::read(d).unwrap();
        let mut b = bring(d, &t, &shown(r), whole).unwrap();
        d.apply(std::mem::take(&mut b.edits)).unwrap();
        (b, Table::read(d).unwrap().rows.iter().map(|r| r.iter().map(|c| c.text.clone()).collect()).collect())
    }

    /// As TestComplete leaves one that was made and never filled.
    #[test]
    fn a_table_can_have_nothing() {
        let d = doc("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{F1D3EE30-C2A8-4AFF-801C-1D39E2C902F0}\" version=\"14.0\" />\r\n");
        let t = Table::read(&d).unwrap();
        assert!(t.is_empty() && set_cell(&d, 0, 0, "x").is_err() && insert_row(&d, 0, &[]).is_err());
        assert!(Table::read(&doc("<Root><Other /></Root>")).is_err() && Table::read(&doc("<Other />")).is_err());
    }

    #[test]
    fn a_table_is_made_from_a_control() {
        let control = shown(&[&["a  b", "<1>"], &["", "x\r\ny"]]);
        let text = table_with("T", "Aliases.APP.F.Grid", &control, false).unwrap();
        let t = Table::read(&doc(&text)).unwrap();
        assert_eq!((t.name.as_str(), t.object.unwrap().value.as_str(), t.partial), ("T", "Aliases.APP.F.Grid", false));
        assert_eq!(t.rows.iter().map(|r| r.iter().map(|c| c.text.clone()).collect::<Vec<_>>()).collect::<Vec<_>>(), control.rows);
        assert!(!text.replace("\r\n", "").contains('\n'));
        assert!(table_with("T", "A", &control, true).unwrap().contains("SpecifedRowsCount=\"2\""));
        assert!(table_with("T", "A", &shown(&[]), false).is_err() && table_with("T", "A", &shown(&[&["\u{1}"]]), false).is_err());
    }

    #[test]
    fn a_cell_takes_the_kind_of_what_is_written() {
        let text = include_str!("../tests/fixture/Prices.tcTbl");
        // From, to, and how it is written: as TestComplete 15.86 for the first two.
        for (row, column, new, written) in [
            (0, 0, "3", "<Cell Type=\"Integer\">3</Cell>"), (1, 1, "testssss", "<Cell CompareStyle=\"NotToCompare\" Type=\"String\">testssss</Cell>"),
            (0, 0, "007", "<Cell Type=\"String\">007</Cell>"), (0, 0, "34612345678", "<Cell Type=\"String\">34612345678</Cell>"),
            (0, 1, "doce", "<Cell Type=\"String\">doce</Cell>"), (0, 1, "-5", "<Cell Type=\"Integer\">-5</Cell>"), (0, 0, "Uno", "<Cell Type=\"String\">Uno</Cell>"),
        ] {
            let mut d = doc(text);
            let edits = set_cell(&d, row, column, new).unwrap();
            d.apply(edits).unwrap();
            assert!(d.text().contains(written), "{new}: {}", d.text());
        }
        let numbers = text.replace("Type=\"Integer\">10", "Type=\"Double\">1.5").replace("Type=\"String\">Uno", "Type=\"Date\">2040-12-31T23:59:59.000Z");
        for (column, new, kind) in [(1, "2.5", "Double"), (1, "2", "Integer"), (1, "dos", "String"), (0, "2041-12-31T23:59:59.000Z", "Date"), (0, "mañana", "String")] {
            let mut d = doc(&numbers);
            let edits = set_cell(&d, 0, column, new).unwrap();
            d.apply(edits).unwrap();
            assert_eq!(Table::read(&d).unwrap().rows[0][column], Cell { text: new.into(), kind: kind.into(), ignored: false });
        }
    }

    #[test]
    fn a_table_is_brought_up_to_date() {
        let text = include_str!("../tests/fixture/Prices.tcTbl");
        // Only the first two rows are looked at. A cell that may have anything stays, and a number written in another way too.
        let mut d = doc(text);
        let (b, now) = brought(&mut d, &[&["Dos", "10,0"], &["", "z"], &["more", "3"]], false);
        assert_eq!((b.cells, b.added, b.removed, b.missing), (1, 0, 0, 0));
        assert_eq!(now, rows(&[&["Dos", "10"], &["", "x"]]));
        assert_eq!(d.text(), text.replace("Uno", "Dos"));
        // All of them. What is not a number any more is a text.
        let (b, now) = brought(&mut d, &[&["Dos", "ten"], &["", "z"], &["more", "3"]], true);
        assert_eq!((b.cells, b.added), (1, 1));
        assert_eq!(now, rows(&[&["Dos", "ten"], &["", "x"], &["more", "3"]]));
        assert!(d.text().contains("SpecifedRowsCount=\"3\"") && d.text().contains("<Cell Type=\"String\">ten</Cell>"));
        // By their key, whatever their order; the one that is not there stays.
        let mut d = doc(text);
        let edits = set_key(&d, 0, true).unwrap();
        d.apply(edits).unwrap();
        let (b, now) = brought(&mut d, &[&["Cero", "1"], &["Uno", "12"]], false);
        assert_eq!((b.cells, b.added, b.missing), (1, 0, 1));
        assert_eq!(now, rows(&[&["Uno", "12"], &["", "x"]]));
        let (b, now) = brought(&mut d, &[&["Cero", "1"], &["Uno", "13"]], true);
        assert_eq!((b.cells, b.added, b.removed), (1, 1, 1));
        assert_eq!(now, rows(&[&["Cero", "1"], &["Uno", "13"]]));
        let t = Table::read(&d).unwrap();
        assert!(bring(&d, &t, &shown(&[&["Uno"]]), false).is_err() && bring(&d, &t, &shown(&[]), true).is_err());
    }

    #[test]
    fn columns_have_the_names_of_the_control() {
        let control = |names: &[&str], r: &[&[&str]]| Shown { columns: names.iter().map(|n| n.to_string()).collect(), rows: rows(r) };
        let text = table_with("T", "A", &control(&["11/01", "", "A & B"], &[&["1", "2", "3"]]), false).unwrap();
        assert!(text.contains("<Column>11/01</Column>") && text.contains(">[Unnamed column 1]<") && text.contains("<Column>A &amp; B</Column>"));
        let mut d = doc(&text);
        // Without knowing the names, and with the same ones, nothing changes.
        let t = Table::read(&d).unwrap();
        assert!(bring(&d, &t, &shown(&[&["1", "2", "3"]]), false).unwrap().edits.is_empty());
        // Other names, as many as before: they enter.
        let edits = bring(&d, &t, &control(&["12/01", "", "A & B"], &[&["1", "2", "3"]]), false).unwrap().edits;
        d.apply(edits).unwrap();
        assert_eq!(d.text(), text.replace("11/01", "12/01"));
        // Looked for by its name when the table has only some of them.
        let edits = remove_column(&d, 0).unwrap();
        d.apply(edits).unwrap();
        let t = Table::read(&d).unwrap();
        let b = bring(&d, &t, &control(&["x", "", "y", "A & B"], &[&["1", "2", "3", "4"]]), false).unwrap();
        d.apply(b.edits).unwrap();
        assert_eq!(Table::read(&d).unwrap().rows[0].iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["2", "4"]);
        assert!(bring(&d, &t, &control(&["x", "", "y", "z"], &[&["1", "2", "3", "4"]]), false).is_err());
    }
}
