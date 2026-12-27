//! Reads the cells of Excel files, `.xlsx` and `.xls` (BIFF8), without Excel: what the scripts of the
//! tests need to compare two of them or to take data from one.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::Path;

/// What a cell has.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Int(i64),
    Float(f64),
    /// A number with the format of a date or of an hour: days since 1899-12-30.
    Date(f64),
    Bool(bool),
    Text(String),
}

impl Cell {
    fn text(t: impl Into<String>) -> Cell {
        Cell::Text(t.into())
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Cell::Empty) || matches!(self, Cell::Text(t) if t.is_empty())
    }

    /// As it is seen without a format.
    pub fn shown(&self) -> String {
        match self {
            Cell::Empty => String::new(),
            Cell::Int(n) => n.to_string(),
            Cell::Float(n) | Cell::Date(n) => n.to_string(),
            Cell::Bool(b) => if *b { "True" } else { "False" }.into(),
            Cell::Text(t) => t.clone(),
        }
    }
}

/// A sheet of a workbook.
#[derive(Debug, Default)]
pub struct Sheet {
    pub name: String,
    /// Row and column, from 1. Cells with only a format are there too, empty.
    pub cells: BTreeMap<(usize, usize), Cell>,
}

impl Sheet {
    pub fn value(&self, row: usize, column: usize) -> Cell {
        self.cells.get(&(row, column)).cloned().unwrap_or(Cell::Empty)
    }

    /// First and last row, first and last column, from 1: as `UsedRange`.
    pub fn used(&self) -> (usize, usize, usize, usize) {
        let rows = || self.cells.keys().map(|k| k.0);
        let columns = || self.cells.keys().map(|k| k.1);
        (rows().min().unwrap_or(1), rows().max().unwrap_or(1), columns().min().unwrap_or(1), columns().max().unwrap_or(1))
    }
}

fn number(n: f64) -> Cell {
    if n.fract() == 0.0 && n.abs() < 1e15 { Cell::Int(n as i64) } else { Cell::Float(n) }
}

/// Whether a format of Excel is of a date or of an hour: those that it has by itself, by their number, and the others by how they are written.
fn is_date(id: usize, code: Option<&str>) -> bool {
    let Some(code) = code else { return matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58) };
    let (mut quoted, mut colour, mut skip) = (false, false, false);
    // Only the first part: the others are for negative numbers and texts.
    code.chars().take_while(|c| *c != ';').any(|c| {
        if std::mem::take(&mut skip) {
            return false;
        }
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '\\' | '_' | '*' => skip = true,
            '[' => colour = true,
            ']' => colour = false,
            _ if colour => {}
            c => return "ydhms".contains(c.to_ascii_lowercase()),
        }
        false
    })
}

fn formatted(c: Cell, date: bool) -> Cell {
    match c {
        Cell::Int(n) if date => Cell::Date(n as f64),
        Cell::Float(n) if date => Cell::Date(n),
        c => c,
    }
}

/// The sheets of an Excel file, with what their cells have.
pub fn read(path: &Path) -> Result<Vec<Sheet>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let found = if bytes.starts_with(b"PK") { xlsx(&bytes) } else if bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) { xls(&bytes) } else { None };
    found.filter(|s| !s.is_empty()).ok_or_else(|| format!("{}: it is not an Excel file that is understood", path.display()))
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn f64_at(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

// ---- .xlsx: XML files in a ZIP

pub fn unzip(b: &[u8]) -> Option<HashMap<String, Vec<u8>>> {
    let end = b.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let (count, mut at) = (u16_at(b, end + 10)?, u32_at(b, end + 16)?);
    let mut out = HashMap::new();
    for _ in 0..count {
        let (method, size, name, extra, comment, local) =
            (u16_at(b, at + 10)?, u32_at(b, at + 20)?, u16_at(b, at + 28)?, u16_at(b, at + 30)?, u16_at(b, at + 32)?, u32_at(b, at + 42)?);
        let path = String::from_utf8_lossy(b.get(at + 46..at + 46 + name)?).into_owned();
        let data = local + 30 + u16_at(b, local + 26)? + u16_at(b, local + 28)?;
        let data = b.get(data..data + size)?;
        let mut plain = Vec::new();
        match method {
            0 => plain.extend(data),
            8 => { flate2::read::DeflateDecoder::new(data).read_to_end(&mut plain).ok()?; }
            _ => return None,
        }
        out.insert(path, plain);
        at += 46 + name + extra + comment;
    }
    Some(out)
}

/// `BC12` -> (12, 55)
pub fn reference(r: &str) -> Option<(usize, usize)> {
    let digits = r.find(|c: char| c.is_ascii_digit())?;
    let column = r[..digits].bytes().fold(0, |n, c| n * 26 + (c.to_ascii_uppercase() - b'A') as usize + 1);
    Some((r[digits..].parse().ok()?, column))
}

/// Text of an element, without the phonetic guides.
fn rich_text(n: roxmltree::Node) -> String {
    n.descendants().filter(|t| t.tag_name().name() == "t" && !t.ancestors().any(|a| a.tag_name().name() == "rPh")).filter_map(|t| t.text()).collect()
}

fn xlsx(b: &[u8]) -> Option<Vec<Sheet>> {
    let files = unzip(b)?;
    let text = |name: &str| files.get(name).map(|f| String::from_utf8_lossy(f).into_owned());
    let strings: Vec<String> = match text("xl/sharedStrings.xml") {
        Some(t) => roxmltree::Document::parse(&t).ok()?.root_element().children().filter(|n| n.tag_name().name() == "si").map(rich_text).collect(),
        None => vec![],
    };
    let styles = text("xl/styles.xml");
    let dates: Vec<bool> = styles.as_deref().and_then(|t| roxmltree::Document::parse(t).ok()).map_or_else(Vec::new, |d| {
        let own: HashMap<usize, &str> = d.descendants().filter(|n| n.tag_name().name() == "numFmt").filter_map(|n| Some((n.attribute("numFmtId")?.parse().ok()?, n.attribute("formatCode")?))).collect();
        d.descendants().find(|n| n.tag_name().name() == "cellXfs").into_iter().flat_map(|x| x.children()).filter(|n| n.tag_name().name() == "xf").map(|x| {
            let id = x.attribute("numFmtId").and_then(|i| i.parse().ok()).unwrap_or(0);
            is_date(id, own.get(&id).copied())
        }).collect()
    });
    let relations = text("xl/_rels/workbook.xml.rels")?;
    let relations = roxmltree::Document::parse(&relations).ok()?;
    let book = text("xl/workbook.xml")?;
    let book = roxmltree::Document::parse(&book).ok()?;
    let mut out = Vec::new();
    for s in book.descendants().filter(|n| n.tag_name().name() == "sheet") {
        let id = s.attributes().find(|a| a.name() == "id" && a.namespace().is_some())?.value();
        let target = relations.descendants().find(|r| r.attribute("Id") == Some(id))?.attribute("Target")?;
        let target = target.strip_prefix('/').map_or_else(|| format!("xl/{target}"), String::from);
        let Some(xml) = text(&target) else { continue };
        let xml = roxmltree::Document::parse(&xml).ok()?;
        let mut sheet = Sheet { name: s.attribute("name").unwrap_or("").into(), ..Default::default() };
        let mut next = (0, 0);
        for row in xml.descendants().filter(|n| n.tag_name().name() == "row") {
            next = (row.attribute("r").and_then(|r| r.parse().ok()).unwrap_or(next.0 + 1), 0);
            for c in row.children().filter(|n| n.tag_name().name() == "c") {
                next = c.attribute("r").and_then(reference).unwrap_or((next.0, next.1 + 1));
                let v = c.children().find(|n| n.tag_name().name() == "v").and_then(|v| v.text());
                let value = match (c.attribute("t").unwrap_or("n"), v) {
                    ("inlineStr", _) => Cell::text(rich_text(c)),
                    (_, None) => Cell::Empty,
                    ("s", Some(v)) => Cell::text(strings.get(v.trim().parse::<usize>().ok()?)?),
                    ("b", Some(v)) => Cell::Bool(v.trim() == "1"),
                    ("n", Some(v)) => formatted(number(v.trim().parse().ok()?), c.attribute("s").and_then(|s| s.parse::<usize>().ok()).and_then(|s| dates.get(s)).is_some_and(|d| *d)),
                    (_, Some(v)) => Cell::text(v),
                };
                sheet.cells.insert(next, value);
            }
        }
        out.push(sheet);
    }
    Some(out)
}

// ---- .xls: records in a stream of a compound file

fn stream(b: &[u8], wanted: &[&str]) -> Option<Vec<u8>> {
    let size = 1usize << u16_at(b, 30)?;
    let sector = |n: usize| b.get((n + 1) * size..((n + 2) * size).min(b.len()));
    let mut tables: Vec<usize> = (0..109).filter_map(|i| u32_at(b, 76 + i * 4)).filter(|n| *n < 0xffff_fffa).collect();
    let mut more = u32_at(b, 68)?;
    while more < 0xffff_fffa && tables.len() < 1 << 20 {
        let s = sector(more)?;
        tables.extend((0..size / 4 - 1).filter_map(|i| u32_at(s, i * 4)).filter(|n| *n < 0xffff_fffa));
        more = u32_at(s, size - 4)?;
    }
    let mut next = Vec::new();
    for t in tables {
        let s = sector(t)?;
        next.extend((0..size / 4).filter_map(|i| u32_at(s, i * 4)));
    }
    let chain = |first: usize, next: &[usize]| {
        let (mut n, mut out) = (first, Vec::new());
        while n < 0xffff_fffa && out.len() <= next.len() {
            out.push(n);
            n = next.get(n).copied().unwrap_or(0xffff_fffe);
        }
        out
    };
    let whole = |first: usize| -> Option<Vec<u8>> {
        let mut out = Vec::new();
        for n in chain(first, &next) {
            out.extend(sector(n)?);
        }
        Some(out)
    };
    let directory = whole(u32_at(b, 48)?)?;
    let entry = |test: &dyn Fn(&str, u8) -> bool| {
        directory.chunks_exact(128).find(|e| {
            let len = u16_at(e, 64).unwrap_or(0).saturating_sub(2).min(62);
            let name: Vec<u16> = e[..len].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            test(&String::from_utf16_lossy(&name), e[66])
        }).and_then(|e| Some((u32_at(e, 116)?, u32_at(e, 120)?)))
    };
    let (first, length) = entry(&|n, kind| kind == 2 && wanted.contains(&n))?;
    let mut data = if length >= u32_at(b, 56)? {
        whole(first)?
    } else {
        // Small streams live inside another one, in pieces of 64 bytes.
        let small = whole(entry(&|_, kind| kind == 5)?.0)?;
        let table = whole(u32_at(b, 60)?)?;
        let table: Vec<usize> = (0..table.len() / 4).filter_map(|i| u32_at(&table, i * 4)).collect();
        let mut out = Vec::new();
        for n in chain(first, &table) {
            out.extend(small.get(n * 64..((n + 1) * 64).min(small.len()))?);
        }
        out
    };
    data.truncate(length);
    Some(data)
}

/// Text of a record and of those that continue it. Each piece of a text split between two records
/// says again whether its characters take one byte or two.
struct Pieces<'a> {
    parts: Vec<&'a [u8]>,
    part: usize,
    at: usize,
}

impl Pieces<'_> {
    fn byte(&mut self) -> Option<u8> {
        while self.at >= self.parts.get(self.part)?.len() {
            self.part += 1;
            self.at = 0;
        }
        self.at += 1;
        Some(self.parts[self.part][self.at - 1])
    }

    fn number(&mut self, bytes: usize) -> Option<usize> {
        (0..bytes).try_fold(0, |n, i| Some(n | (self.byte()? as usize) << (8 * i)))
    }

    fn text(&mut self, length: usize) -> Option<String> {
        let flags = self.byte()?;
        let mut wide = flags & 1 != 0;
        let runs = if flags & 8 != 0 { self.number(2)? } else { 0 };
        let extra = if flags & 4 != 0 { self.number(4)? } else { 0 };
        let mut units = Vec::new();
        while units.len() < length {
            if self.at >= self.parts.get(self.part)?.len() {
                self.part += 1;
                self.at = 0;
                wide = self.byte()? & 1 != 0;
            }
            units.push(self.number(if wide { 2 } else { 1 })? as u16);
        }
        for _ in 0..runs * 4 + extra {
            self.byte()?;
        }
        Some(String::from_utf16_lossy(&units))
    }
}

/// Numbers in 30 bits: an integer or the high part of a real one, maybe divided by a hundred.
fn packed(n: usize) -> f64 {
    let v = if n & 2 != 0 { f64::from((n as u32 as i32) >> 2) } else { f64::from_bits(((n & 0xffff_fffc) as u64) << 32) };
    if n & 1 != 0 { v / 100.0 } else { v }
}

fn xls(b: &[u8]) -> Option<Vec<Sheet>> {
    let data = stream(b, &["Workbook", "Book"])?;
    let mut records = Vec::new();
    let mut at = 0;
    while let (Some(kind), Some(len)) = (u16_at(&data, at), u16_at(&data, at + 2)) {
        records.push((at, kind, data.get(at + 4..at + 4 + len)?));
        at += 4 + len;
    }
    // BIFF8 only: before Excel 97 texts were stored in another way.
    if u16_at(records.first()?.2, 0)? != 0x600 {
        return None;
    }
    let (mut strings, mut sheets) = (Vec::new(), Vec::new());
    let (mut formats, mut own) = (Vec::new(), HashMap::new());
    for (i, (_, kind, r)) in records.iter().enumerate() {
        match kind {
            // SST and its CONTINUE
            0xfc => {
                let mut parts = vec![*r];
                parts.extend(records[i + 1..].iter().take_while(|r| r.1 == 0x3c).map(|r| r.2));
                let mut p = Pieces { parts, part: 0, at: 4 };
                for _ in 0..p.number(4)? {
                    let length = p.number(2)?;
                    strings.push(p.text(length)?);
                }
            }
            // XF, one for each look of a cell, and FORMAT, those that somebody has written.
            0xe0 => formats.push(u16_at(r, 2)?),
            0x41e => {
                let mut p = Pieces { parts: vec![r], part: 0, at: 4 };
                own.insert(u16_at(r, 0)?, p.text(u16_at(r, 2)?)?);
            }
            // BOUNDSHEET; only those with cells
            0x85 if r.get(5) == Some(&0) => {
                let mut p = Pieces { parts: vec![r], part: 0, at: 7 };
                sheets.push((u32_at(r, 0)?, p.text(*r.get(6)? as usize)?));
            }
            _ => {}
        }
    }
    let dates: Vec<bool> = formats.iter().map(|id| is_date(*id, own.get(id).map(String::as_str))).collect();
    let dated = |c: Cell, r: &[u8], at: usize| formatted(c, u16_at(r, at).and_then(|i| dates.get(i)).is_some_and(|d| *d));
    let mut out = Vec::new();
    for (start, name) in sheets {
        let mut sheet = Sheet { name, ..Default::default() };
        let mut pending = None;
        for (_, kind, r) in records.iter().skip_while(|x| x.0 < start) {
            let cell = || Some((u16_at(r, 0)? + 1, u16_at(r, 2)? + 1));
            match kind {
                0x0a => break,
                // LABELSST, LABEL, NUMBER, RK, BOOLERR, BLANK
                0xfd => { sheet.cells.insert(cell()?, Cell::text(strings.get(u32_at(r, 6)?)?)); }
                0x204 => {
                    let mut p = Pieces { parts: vec![r], part: 0, at: 8 };
                    sheet.cells.insert(cell()?, Cell::text(p.text(u16_at(r, 6)?)?));
                }
                0x203 => { sheet.cells.insert(cell()?, dated(number(f64_at(r, 6)?), r, 4)); }
                0x27e => { sheet.cells.insert(cell()?, dated(number(packed(u32_at(r, 6)?)), r, 4)); }
                0x205 => { sheet.cells.insert(cell()?, if r.get(7) == Some(&0) { Cell::Bool(r[6] != 0) } else { Cell::text("#ERROR") }); }
                0x201 => { sheet.cells.insert(cell()?, Cell::Empty); }
                // MULRK and MULBLANK
                0xbd => {
                    let (row, first) = cell()?;
                    for i in 0..(r.len() - 6) / 6 {
                        sheet.cells.insert((row, first + i), dated(number(packed(u32_at(r, 6 + i * 6)?)), r, 4 + i * 6));
                    }
                }
                0xbe => {
                    let (row, first) = cell()?;
                    for i in 0..(r.len() - 6) / 2 {
                        sheet.cells.insert((row, first + i), Cell::Empty);
                    }
                }
                // FORMULA: its last result; a text comes in the next STRING.
                0x06 => {
                    let special = u16_at(r, 12)? == 0xffff;
                    let value = match (special, r[6]) {
                        (false, _) => dated(number(f64_at(r, 6)?), r, 4),
                        (true, 1) => Cell::Bool(r[8] != 0),
                        (true, 2) => Cell::text("#ERROR"),
                        _ => Cell::text(""),
                    };
                    if special && r[6] == 0 {
                        pending = Some(cell()?);
                    }
                    sheet.cells.insert(cell()?, value);
                }
                0x207 => {
                    if let Some(at) = pending.take() {
                        let mut p = Pieces { parts: vec![r], part: 0, at: 2 };
                        sheet.cells.insert(at, Cell::text(p.text(u16_at(r, 0)?)?));
                    }
                }
                _ => {}
            }
        }
        out.push(sheet);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_and_packed_numbers() {
        assert_eq!((reference("A1"), reference("BC12"), reference("7")), (Some((1, 1)), Some((12, 55)), Some((7, 0))));
        assert_eq!((packed(5 << 2 | 2), packed(1234 << 2 | 3), packed(0x3ff0_0000)), (5.0, 12.34, 1.0));
    }

    #[test]
    fn formats_of_dates() {
        assert!(is_date(14, None) && is_date(200, Some("dd/mm/yyyy")) && is_date(201, Some("[$-C0A]d mmm")) && is_date(202, Some("[h]:mm")));
        assert!(!is_date(0, None) && !is_date(4, None) && !is_date(200, Some("#,##0.00 \"days\"")) && !is_date(201, Some("[Red]0.0")) && !is_date(202, Some("0\\d;dd")) && !is_date(203, Some("General")));
    }

    #[test]
    fn texts_split_between_records() {
        // Three wide characters: one in the first record and two, narrow, in the next one.
        let mut p = Pieces { parts: vec![&[1, b'a', 0], &[0, b'b', b'c']], part: 0, at: 0 };
        assert_eq!(p.text(3).as_deref(), Some("abc"));
    }
}
