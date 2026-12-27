//! Writes cells in `.xlsx` files, without Excel: the four Excel steps. Only what changes is touched; the rest of the file is copied as it is.

use crate::spreadsheet::{Sheet, reference, unzip};
use crate::value::Value;
use roxmltree::{Document, Node};
use std::path::Path;

type P<T> = Result<T, String>;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const SHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// `Sheet1!B2` or `'My sheet'!B2`: its sheet, that has to be said, its row and its column, from 1.
pub fn place(cell: &str) -> P<(String, usize, usize)> {
    let (sheet, at) = cell.rsplit_once('!').map(|(s, c)| (s.trim(), c)).filter(|s| !s.0.is_empty()).ok_or_else(|| format!("'{cell}' is not a cell: it has to be as Sheet1!B2"))?;
    let at = at.trim().replace('$', "");
    let known = !at.starts_with(|c: char| c.is_ascii_digit()) && at.chars().all(|c| c.is_ascii_alphanumeric());
    let (row, column) = Some(&at).filter(|_| known).and_then(|a| reference(a)).filter(|(r, c)| (1..=1_048_576).contains(r) && (1..=16_384).contains(c)).ok_or_else(|| format!("'{cell}' is not a cell: it has to be as Sheet1!B2"))?;
    let sheet = sheet.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).map_or(sheet.to_string(), |s| s.replace("''", "'"));
    Ok((sheet, row, column))
}

/// `28` -> `AB`
fn letters(mut column: usize) -> String {
    let mut out = String::new();
    while column > 0 {
        out.insert(0, (b'A' + ((column - 1) % 26) as u8) as char);
        column = (column - 1) / 26;
    }
    out
}

/// Number of a column by its letters.
pub fn column(letters: &str) -> Option<usize> {
    let known = !letters.is_empty() && letters.len() < 4 && letters.bytes().all(|b| b.is_ascii_alphabetic());
    known.then(|| reference(&format!("{letters}1"))).flatten().map(|r| r.1)
}

/// The sheet that is said or, without a name, the first one. The case of its name counts, as in TestComplete.
pub fn find<'a>(all: &'a [Sheet], name: Option<&str>) -> P<&'a Sheet> {
    match name {
        None => all.first().ok_or_else(|| "the workbook has no sheets".into()),
        Some(n) => all.iter().find(|s| s.name == n).ok_or_else(|| format!("the workbook has no sheet '{n}'")),
    }
}

/// Row after the last one with something, and first one of a sheet that has nothing.
pub fn next_row(sheet: Option<&Sheet>) -> usize {
    sheet.and_then(|s| s.cells.iter().filter(|(_, v)| !v.text().is_empty()).map(|(k, _)| k.0).max()).map_or(1, |r| r + 1)
}

struct Book {
    files: Vec<(String, Vec<u8>)>,
}

impl Book {
    fn new(sheet: &str) -> Book {
        let own = |n: &str, t: String| (n.to_string(), t.into_bytes());
        Book { files: vec![
            own("[Content_Types].xml", format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"{SHEET}\"/></Types>")),
            own("_rels/.rels", format!("{HEAD}<Relationships xmlns=\"{PACKAGE}\"><Relationship Id=\"rId1\" Type=\"{RELATIONS}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
            own("xl/workbook.xml", format!("{HEAD}<workbook xmlns=\"{MAIN}\" xmlns:r=\"{RELATIONS}\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>", escape(sheet))),
            own("xl/_rels/workbook.xml.rels", format!("{HEAD}<Relationships xmlns=\"{PACKAGE}\"><Relationship Id=\"rId1\" Type=\"{RELATIONS}/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>")),
            own("xl/worksheets/sheet1.xml", empty_sheet()),
        ] }
    }

    fn text(&self, name: &str) -> P<String> {
        let f = self.files.iter().find(|f| f.0 == name).ok_or_else(|| format!("the workbook has no {name}"))?;
        String::from_utf8(f.1.clone()).map(|t| t.trim_start_matches('\u{feff}').to_string()).map_err(|_| format!("{name} is not in UTF-8"))
    }

    fn put(&mut self, name: &str, text: String) {
        match self.files.iter_mut().find(|f| f.0 == name) {
            Some(f) => f.1 = text.into_bytes(),
            None => self.files.push((name.into(), text.into_bytes())),
        }
    }

    /// File of a sheet, that is made when it is not there and `make` says so.
    fn sheet(&mut self, name: Option<&str>, make: bool) -> P<String> {
        let (book, links) = (self.text("xl/workbook.xml")?, self.text("xl/_rels/workbook.xml.rels")?);
        let (book_xml, links_xml) = (parse(&book)?, parse(&links)?);
        let sheets: Vec<Node> = book_xml.descendants().filter(|n| n.tag_name().name() == "sheet").collect();
        let found = match name {
            None => sheets.first(),
            Some(n) => sheets.iter().find(|s| s.attribute("name").is_some_and(|x| x.eq_ignore_ascii_case(n))),
        };
        if let Some(s) = found {
            let id = s.attributes().find(|a| a.name() == "id" && a.namespace().is_some()).map(|a| a.value()).unwrap_or("");
            let target = links_xml.descendants().find(|r| r.attribute("Id") == Some(id)).and_then(|r| r.attribute("Target")).ok_or("the workbook does not say where its sheet is")?;
            return Ok(target.strip_prefix('/').map_or_else(|| format!("xl/{target}"), String::from));
        }
        let Some(name) = name.filter(|_| make) else { return Err(name.map_or("the workbook has no sheets".into(), |n| format!("the workbook has no sheet '{n}'"))) };
        if name.is_empty() || name.chars().count() > 31 || name.contains(['[', ']', ':', '*', '?', '/', '\\']) {
            return Err(format!("a sheet cannot be called '{name}'"));
        }
        let n = (1..).find(|n| !self.files.iter().any(|f| f.0.eq_ignore_ascii_case(&format!("xl/worksheets/sheet{n}.xml")))).unwrap();
        let id = (1..).map(|n| format!("rId{n}")).find(|i| !links_xml.descendants().any(|r| r.attribute("Id") == Some(i))).unwrap();
        let number = sheets.iter().filter_map(|s| s.attribute("sheetId")?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
        let list = book_xml.descendants().find(|n| n.tag_name().name() == "sheets").ok_or("the workbook has no list of sheets")?;
        // The prefix of the relationships may be another one: it is said again.
        let one = format!("<{}sheet xmlns:rel=\"{RELATIONS}\" name=\"{}\" sheetId=\"{number}\" rel:id=\"{id}\"/>", prefix(list), escape(name));
        let book = inside(&book, list, &one);
        let links = inside(&links, links_xml.root_element(), &format!("<{}Relationship Id=\"{id}\" Type=\"{RELATIONS}/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>", prefix(links_xml.root_element())));
        let types = self.text("[Content_Types].xml")?;
        let types_xml = parse(&types)?;
        let types = inside(&types, types_xml.root_element(), &format!("<{}Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"{SHEET}\"/>", prefix(types_xml.root_element())));
        self.put("xl/workbook.xml", book);
        self.put("xl/_rels/workbook.xml.rels", links);
        self.put("[Content_Types].xml", types);
        let file = format!("xl/worksheets/sheet{n}.xml");
        self.put(&file, empty_sheet());
        Ok(file)
    }

    /// Excel says that a file is broken when its order of calculation names a cell that is no longer a formula. Without it, it makes it again.
    fn forget_order(&mut self) -> P<()> {
        self.files.retain(|f| f.0 != "xl/calcChain.xml");
        for (file, attribute) in [("xl/_rels/workbook.xml.rels", "Target"), ("[Content_Types].xml", "PartName")] {
            let text = self.text(file)?;
            let gone = parse(&text)?.descendants().find(|n| n.attribute(attribute).is_some_and(|v| v.ends_with("calcChain.xml"))).map(|n| n.range());
            if let Some(r) = gone {
                self.put(file, format!("{}{}", &text[..r.start], &text[r.end..]));
            }
        }
        Ok(())
    }

    /// The results of the formulas may depend on what has changed: Excel calculates them when it opens the file.
    fn calculate_again(&mut self) -> P<()> {
        let has = |f: &(String, Vec<u8>)| f.0.starts_with("xl/worksheets/") && String::from_utf8_lossy(&f.1).contains("<f") | String::from_utf8_lossy(&f.1).contains(":f>");
        if !self.files.iter().any(has) {
            return Ok(());
        }
        let text = self.text("xl/workbook.xml")?;
        let xml = parse(&text)?;
        let named = |n: &str| xml.root_element().children().find(|c| c.tag_name().name() == n);
        let new = match named("calcPr") {
            Some(c) if c.attribute("fullCalcOnLoad").is_some() => return Ok(()),
            Some(c) => {
                let at = c.range().start + 1 + prefix(c).len() + "calcPr".len();
                format!("{} fullCalcOnLoad=\"1\"{}", &text[..at], &text[at..])
            }
            None => {
                let after = ["definedNames", "externalReferences", "functionGroups", "sheets"].iter().find_map(|n| named(n)).ok_or("the workbook has no list of sheets")?;
                format!("{}<{}calcPr fullCalcOnLoad=\"1\"/>{}", &text[..after.range().end], prefix(after), &text[after.range().end..])
            }
        };
        self.put("xl/workbook.xml", new);
        Ok(())
    }
}

fn empty_sheet() -> String {
    format!("{HEAD}<worksheet xmlns=\"{MAIN}\"><sheetData/></worksheet>")
}

fn escape(t: &str) -> String {
    crate::report::esc(t)
}

fn parse(text: &str) -> P<Document<'_>> {
    Document::parse(text).map_err(|e| format!("the workbook is not understood: {e}"))
}

/// `x:` of `<x:row>`, or nothing.
fn prefix(n: Node) -> String {
    let text = &n.document().input_text()[n.range()];
    let name: String = text[1..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '>' | '/')).collect();
    name.split_once(':').map_or(String::new(), |(p, _)| format!("{p}:"))
}

/// Something at the end of an element, also of one that has nothing.
fn inside(text: &str, n: Node, new: &str) -> String {
    let r = n.range();
    let whole = &text[r.clone()];
    if whole.ends_with("/>") && !whole.contains("</") {
        let name: String = whole[1..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '>' | '/')).collect();
        return format!("{}{}>{new}</{name}>{}", &text[..r.start], whole[..whole.len() - 2].trim_end(), &text[r.end..]);
    }
    let at = r.start + whole.rfind("</").unwrap_or(whole.len());
    format!("{}{new}{}", &text[..at], &text[at..])
}

/// A cell as it is written, with the format that it had.
fn written(prefix: &str, row: usize, column: usize, style: Option<&str>, v: &Value) -> String {
    let style = style.map_or(String::new(), |s| format!(" s=\"{}\"", escape(s)));
    let (kind, inside) = match v {
        Value::Empty | Value::Null => ("", String::new()),
        Value::Int(n) => ("", format!("<{prefix}v>{n}</{prefix}v>")),
        Value::Float(n) => ("", format!("<{prefix}v>{n}</{prefix}v>")),
        Value::Bool(b) => (" t=\"b\"", format!("<{prefix}v>{}</{prefix}v>", if *b { 1 } else { 0 })),
        v => (" t=\"inlineStr\"", format!("<{prefix}is><{prefix}t xml:space=\"preserve\">{}</{prefix}t></{prefix}is>", escape(&v.text()))),
    };
    format!("<{prefix}c r=\"{}{row}\"{style}{kind}>{inside}</{prefix}c>", letters(column))
}

/// The text of a sheet with another value in a cell, and whether there was a formula.
fn with_cell(text: &str, row: usize, column: usize, v: &Value) -> P<(String, bool)> {
    let xml = parse(text)?;
    let data = xml.descendants().find(|n| n.tag_name().name() == "sheetData").ok_or("the sheet has no data")?;
    let p = prefix(data);
    // One that does not say its place is the next one.
    let mut at = 0;
    for r in data.children().filter(|n| n.tag_name().name() == "row") {
        at = r.attribute("r").and_then(|r| r.parse().ok()).unwrap_or(at + 1);
        if at < row {
            continue;
        }
        if at > row {
            let new = format!("<{p}row r=\"{row}\">{}</{p}row>", written(&p, row, column, None, v));
            return Ok((format!("{}{new}{}", &text[..r.range().start], &text[r.range().start..]), false));
        }
        let mut here = 0;
        for c in r.children().filter(|n| n.tag_name().name() == "c") {
            here = c.attribute("r").and_then(reference).map_or(here + 1, |x| x.1);
            if here < column {
                continue;
            }
            let (range, style, formula) = if here == column { (c.range(), c.attribute("s"), c.children().any(|n| n.tag_name().name() == "f")) } else { (c.range().start..c.range().start, None, false) };
            return Ok((format!("{}{}{}", &text[..range.start], written(&p, row, column, style, v), &text[range.end..]), formula));
        }
        return Ok((inside(text, r, &written(&p, row, column, None, v)), false));
    }
    Ok((inside(text, data, &format!("<{p}row r=\"{row}\">{}</{p}row>", written(&p, row, column, None, v))), false))
}

/// Writes some cells of a sheet, by their row and column. `from` is the file as it is, and `to`, where it is left: a new one when it is not there. With
/// `make`, the sheet too.
pub fn write(from: &Path, to: &Path, sheet: Option<&str>, cells: &[(usize, usize, Value)], make: bool) -> P<()> {
    let mut book = if from.is_file() {
        let bytes = std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
        let mut files: Vec<_> = Some(&bytes).filter(|b| b.starts_with(b"PK")).and_then(|b| unzip(b)).ok_or_else(|| format!("{}: only .xlsx files without a password can be written", from.display()))?.into_iter().collect();
        // The list of what there is goes first, as those who read it expect.
        files.sort_by_key(|f| (f.0 != "[Content_Types].xml", f.0.clone()));
        Book { files }
    } else {
        if !to.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx")) {
            return Err(format!("{}: only .xlsx files can be made", to.display()));
        }
        Book::new(sheet.unwrap_or("Sheet1"))
    };
    let file = book.sheet(sheet, make)?;
    let (mut text, mut formula) = (book.text(&file)?, false);
    for (row, column, v) in cells {
        let (new, had) = with_cell(&text, *row, *column, v)?;
        (text, formula) = (new, formula | had);
    }
    book.put(&file, text);
    if formula {
        book.forget_order()?;
    }
    book.calculate_again()?;
    // Whole or not at all: another file takes its place.
    let part = to.with_extension("xlsx.part");
    std::fs::write(&part, crate::tclog::zip(&book.files)).and_then(|_| std::fs::rename(&part, to)).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("{}: it could not be written: {e}", to.display())
    })
}

/// What is not the same in two workbooks, cell by cell. The formats do not count.
pub fn differences(stored: &[Sheet], actual: &[Sheet]) -> Vec<String> {
    let mut out = Vec::new();
    for s in stored {
        let Some(other) = actual.iter().find(|a| a.name.eq_ignore_ascii_case(&s.name)) else {
            out.push(format!("the sheet {} is missing", s.name));
            continue;
        };
        let places: std::collections::BTreeSet<_> = s.cells.keys().chain(other.cells.keys()).collect();
        for (r, c) in places {
            let (a, b) = (s.value(*r, *c).text(), other.value(*r, *c).text());
            if a != b {
                out.push(format!("{}!{}{r}: it has '{b}' instead of '{a}'", s.name, letters(*c)));
            }
        }
    }
    out.extend(actual.iter().filter(|a| !stored.iter().any(|s| s.name.eq_ignore_ascii_case(&a.name))).map(|a| format!("the sheet {} was not there", a.name)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spreadsheet::read;

    #[test]
    fn places_and_letters() {
        assert_eq!(place("Sheet1!B2"), Ok(("Sheet1".into(), 2, 2)));
        assert_eq!(place("'My ''own'' one'!$AB$10"), Ok(("My 'own' one".into(), 10, 28)));
        assert_eq!(place("S!c3"), Ok(("S".into(), 3, 3)));
        assert!(["Sheet1", "S!B", "S!2", "S!B0", "", "S!B-2", "S!XFE1", "B2", "!B2"].iter().all(|c| place(c).is_err()));
        assert_eq!((letters(1), letters(26), letters(27), letters(16_384), column("ab"), column("1")), ("A".into(), "Z".into(), "AA".into(), "XFD".into(), Some(28), None));
    }

    #[test]
    fn cells_are_written_without_touching_the_rest() {
        let folder = std::env::temp_dir().join(format!("openguitest-book-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("new.xlsx");
        let text = |s: &str| Value::str(s);
        // A new one, and more things in it, in any order.
        write(&file, &file, Some("Data"), &[(2, 2, text(" a & <b> ")), (1, 1, Value::Int(7)), (2, 1, Value::Float(1.5)), (2, 28, Value::Bool(true)), (2, 3, Value::Empty)], false).unwrap();
        write(&file, &file, Some("data"), &[(2, 2, text("other")), (5, 1, text("last"))], false).unwrap();
        let all = read(&file).unwrap();
        let said = |s: &Sheet| s.cells.iter().map(|((r, c), v)| format!("{r},{c}={}", v.text().replace(',', "."))).collect::<Vec<_>>().join(" ");
        assert_eq!((all.len(), all[0].name.as_str(), said(&all[0])), (1, "Data", "1,1=7 2,1=1.5 2,2=other 2,3= 2,28=True 5,1=last".into()));
        assert_eq!((next_row(all.first()), next_row(None)), (6, 1));
        // Another sheet, only when it is asked for.
        assert!(write(&file, &file, Some("More"), &[(1, 1, text("x"))], false).unwrap_err().contains("no sheet 'More'"));
        write(&file, &file, Some("More & more"), &[(1, 1, text("x"))], true).unwrap();
        assert!(write(&file, &file, Some("a/b"), &[], true).is_err());
        let now = read(&file).unwrap();
        assert_eq!((now.len(), now[1].name.as_str(), said(&now[1])), (2, "More & more", "1,1=x".into()));
        assert_eq!(differences(&all, &now), ["the sheet More & more was not there"]);
        write(&file, &file, None, &[(1, 1, Value::Int(8))], false).unwrap();
        assert_eq!(differences(&all, &read(&file).unwrap()[..1]), ["Data!A1: it has '8' instead of '7'"]);
        assert!(write(&folder.join("no.xls"), &folder.join("no.xls"), None, &[], true).is_err() && !folder.join("new.xlsx.part").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_formula_that_goes_leaves_the_order_and_the_format() {
        let sheet = "<x:worksheet xmlns:x=\"u\"><x:sheetData><x:row r=\"1\"><x:c r=\"A1\" s=\"4\"><x:f>B1</x:f><x:v>2</x:v></x:c><x:c r=\"C1\"/></x:row><x:row r=\"9\"/></x:sheetData></x:worksheet>";
        let (now, formula) = with_cell(sheet, 1, 1, &Value::Int(3)).unwrap();
        assert!(formula && now.contains("<x:c r=\"A1\" s=\"4\"><x:v>3</x:v></x:c><x:c r=\"C1\"/>"), "{now}");
        let (now, formula) = with_cell(&now, 1, 2, &Value::Int(5)).unwrap();
        assert!(!formula && now.contains("</x:c><x:c r=\"B1\"><x:v>5</x:v></x:c><x:c r=\"C1\"/>"), "{now}");
        let (now, _) = with_cell(&now, 4, 1, &Value::Int(6)).unwrap();
        let (now, _) = with_cell(&now, 9, 1, &Value::Int(7)).unwrap();
        assert!(now.contains("<x:row r=\"4\"><x:c r=\"A4\"><x:v>6</x:v></x:c></x:row><x:row r=\"9\"><x:c r=\"A9\"><x:v>7</x:v></x:c></x:row></x:sheetData>"), "{now}");
        let mut book = Book::new("S");
        book.put("xl/calcChain.xml", "<c/>".into());
        let rels = book.text("xl/_rels/workbook.xml.rels").unwrap().replace("</Relationships>", "<Relationship Id=\"rId9\" Type=\"t\" Target=\"calcChain.xml\"/></Relationships>");
        book.put("xl/_rels/workbook.xml.rels", rels);
        book.put("xl/worksheets/sheet1.xml", sheet.into());
        book.forget_order().unwrap();
        book.calculate_again().unwrap();
        assert!(!book.files.iter().any(|f| f.0.contains("calc")) && !book.text("xl/_rels/workbook.xml.rels").unwrap().contains("calc"));
        assert!(book.text("xl/workbook.xml").unwrap().contains("</sheets><calcPr fullCalcOnLoad=\"1\"/></workbook>"));
    }
}
