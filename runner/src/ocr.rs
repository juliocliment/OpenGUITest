//! `OCR`: the text of what is only drawn, as in a chart or a picture. TestComplete sends the picture to a service of its own; here it is read by Windows, in this
//! computer, so the words may not be the same. Its members are those of the documentation of TestComplete 15.86, and its constants have been asked for there.

use crate::absent::{Absent, asked, written};
use crate::app;
use crate::host::{arg, matches_pattern};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::screen::Picture;
use crate::value::{Flow, Object, Res, Value, fail};
use std::rc::Rc;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

pub const CONSTANTS: &[(&str, i64)] = &[
    ("spNone", -10), ("spNearestToCenter", -11), ("spLeftMost", -12), ("spRightMost", -13), ("spTopMost", -14), ("spBottomMost", -15), ("spLargest", -16), ("spSmallest", -17),
    ("toLeft", -18), ("toTop", -19), ("toRight", -20), ("toBottom", -21),
];

fn constant(name: &str) -> i64 {
    CONSTANTS.iter().find(|c| c.0 == name).map_or(0, |c| c.1)
}

/// Some text, and where it is in its picture.
#[derive(Debug, Clone, PartialEq)]
struct Block {
    text: String,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Block {
    fn middle(&self) -> (f64, f64) {
        ((self.left + self.right) / 2.0, (self.top + self.bottom) / 2.0)
    }

    fn area(&self) -> f64 {
        (self.right - self.left) * (self.bottom - self.top)
    }

    fn with(mut self, other: Block) -> Block {
        self.text = format!("{} {}", self.text, other.text);
        (self.left, self.top) = (self.left.min(other.left), self.top.min(other.top));
        (self.right, self.bottom) = (self.right.max(other.right), self.bottom.max(other.bottom));
        self
    }
}

/// The words of a line, in blocks: what is far apart, as two buttons in a row, is not the same text.
fn blocks_of(words: Vec<Block>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for w in words {
        match out.pop() {
            Some(last) if w.left - last.right < (last.bottom - last.top).max(w.bottom - w.top) * 1.2 => out.push(last.with(w)),
            last => out.extend(last.into_iter().chain([w])),
        }
    }
    out
}

/// From top to bottom and, those that are at the same height, from left to right.
fn in_order(all: Vec<Block>) -> Vec<Block> {
    rows_of(all).into_iter().flatten().collect()
}

/// The same, each height apart.
fn rows_of(mut all: Vec<Block>) -> Vec<Vec<Block>> {
    all.sort_by(|a, b| a.top.total_cmp(&b.top));
    let mut out: Vec<Vec<Block>> = Vec::new();
    for b in all {
        match out.last_mut() {
            Some(row) if b.middle().1 < row[0].bottom => row.push(b),
            _ => out.push(vec![b]),
        }
    }
    out.into_iter().map(|mut row| {
        row.sort_by(|a, b| a.left.total_cmp(&b.left));
        row
    }).collect()
}

/// The letters of the screen are small for who reads them: the picture is made so many times bigger.
fn enlarged(p: &Picture, times: usize) -> Vec<u8> {
    let (width, height) = (p.width * times, p.height * times);
    let mut out = Vec::with_capacity(width * height * 4);
    let place = |at: usize, whole: usize| {
        let at = ((at as f32 + 0.5) / times as f32 - 0.5).clamp(0.0, (whole - 1) as f32);
        (at as usize, (at as usize + 1).min(whole - 1), at.fract())
    };
    for y in 0..height {
        let (y0, y1, dy) = place(y, p.height);
        for x in 0..width {
            let (x0, x1, dx) = place(x, p.width);
            let dot = |x: usize, y: usize, c: usize| f32::from(p.rgb[(y * p.width + x) * 3 + c]);
            for c in [2, 1, 0] {
                let (above, below) = (dot(x0, y0, c) * (1.0 - dx) + dot(x1, y0, c) * dx, dot(x0, y1, c) * (1.0 - dx) + dot(x1, y1, c) * dx);
                out.push((above * (1.0 - dy) + below * dy).round() as u8);
            }
            out.push(255);
        }
    }
    out
}

fn read(p: &Picture) -> Result<Vec<Block>, String> {
    if p.width == 0 || p.height == 0 {
        return Ok(vec![]);
    }
    let most = OcrEngine::MaxImageDimension().map_err(|e| e.to_string())? as usize;
    let times = (1..=3).rev().find(|t| p.width.max(p.height) * t <= most && p.width * p.height * t * t <= 40_000_000).ok_or("the picture is too big to read its text")?;
    let (data, width, height) = (enlarged(p, times), (p.width * times) as i32, (p.height * times) as i32);
    // Apart: Windows answers later, and the thread of the tests is the one that attends to the scripts.
    let work = move || -> windows::core::Result<Option<Vec<Vec<Block>>>> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(&data)?;
        let picture = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, width, height)?;
        // In the languages of the user or, if it reads none of them, in one that it does.
        let engine = match OcrEngine::TryCreateFromUserProfileLanguages() {
            Ok(e) => e,
            Err(_) => match OcrEngine::AvailableRecognizerLanguages()?.into_iter().next() {
                Some(l) => OcrEngine::TryCreateFromLanguage(&l)?,
                None => return Ok(None),
            },
        };
        let mut lines = Vec::new();
        for line in engine.RecognizeAsync(&picture)?.join()?.Lines()? {
            let mut words = Vec::new();
            for w in line.Words()? {
                let (r, of) = (w.BoundingRect()?, |n: f32| f64::from(n) / times as f64);
                words.push(Block { text: w.Text()?.to_string(), left: of(r.X), top: of(r.Y), right: of(r.X + r.Width), bottom: of(r.Y + r.Height) });
            }
            lines.push(words);
        }
        Ok(Some(lines))
    };
    understood(std::thread::spawn(work).join())
}

/// The lines of words that Windows gives, in blocks, or why there are none.
fn understood(done: std::thread::Result<windows::core::Result<Option<Vec<Vec<Block>>>>>) -> Result<Vec<Block>, String> {
    match done {
        Ok(Ok(Some(lines))) => Ok(in_order(lines.into_iter().flat_map(blocks_of).collect())),
        Ok(Ok(None)) => Err("Windows has no language to read texts with: it is added in Settings, Time and language, Language, with its optical character recognition".into()),
        Ok(Err(e)) => Err(format!("Windows could not read the text: {}", e.message())),
        Err(_) => Err("Windows could not read the text".into()),
    }
}

/// The one that is wanted of several.
fn chosen(all: &[Block], how: i64, (width, height): (usize, usize)) -> Option<&Block> {
    let by = |value: &dyn Fn(&Block) -> f64| all.iter().min_by(|a, b| value(a).total_cmp(&value(b)));
    let is = |name: &str| how == constant(name);
    if is("spNearestToCenter") {
        let (x, y) = (width as f64 / 2.0, height as f64 / 2.0);
        by(&|b| (b.middle().0 - x).hypot(b.middle().1 - y))
    } else if is("spLeftMost") {
        by(&|b| b.left)
    } else if is("spRightMost") {
        by(&|b| -b.right)
    } else if is("spTopMost") {
        by(&|b| b.top)
    } else if is("spBottomMost") {
        by(&|b| -b.bottom)
    } else if is("spLargest") {
        by(&|b| -b.area())
    } else if is("spSmallest") {
        by(&Block::area)
    } else {
        all.first()
    }
}

/// Texts in rows and columns.
#[derive(Clone, Default, Debug)]
struct Table {
    /// Each row has all the columns: one that is empty has no text, and its place.
    rows: Vec<Vec<Block>>,
}

impl Table {
    fn bounds(&self) -> Block {
        let nothing = Block { text: String::new(), left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 };
        self.rows.iter().flatten().cloned().reduce(Block::with).map_or(nothing, |b| Block { text: String::new(), ..b })
    }

    /// Whether the first row has the names of the columns, when nobody says it: words over numbers.
    fn seems_headed(&self) -> bool {
        let digits = |t: &str| t.contains(|c: char| c.is_ascii_digit());
        let Some((first, rest)) = self.rows.split_first() else { return false };
        first.iter().all(|c| !digits(&c.text)) && (0..first.len()).any(|i| !first[i].text.is_empty() && rest.iter().any(|r| !r[i].text.is_empty()) && rest.iter().all(|r| r[i].text.is_empty() || digits(&r[i].text)))
    }
}

/// The tables that some texts make, from top to bottom: two rows or more, with two columns or more. The lines that may be drawn between them are not looked at: only where each text
/// is. Two of them side by side are one.
fn tables(blocks: &[Block]) -> Vec<Table> {
    let mut out = Vec::new();
    let mut run: Vec<Vec<Block>> = Vec::new();
    let height = |r: &[Block]| r.iter().map(|b| b.bottom - b.top).fold(0.0, f64::max);
    let (top, bottom) = (|r: &[Block]| r.iter().map(|b| b.top).fold(f64::MAX, f64::min), |r: &[Block]| r.iter().map(|b| b.bottom).fold(f64::MIN, f64::max));
    for row in rows_of(blocks.to_vec()) {
        if let Some(last) = run.last() {
            let gap = top(&row) - bottom(last);
            // As far apart as the others are, it is of the same one.
            let usual = run.len() > 1 && gap <= (top(last) - bottom(&run[run.len() - 2])) * 1.5;
            if gap > 3.0 * height(&row).max(height(last)) && !usual {
                out.extend(table(std::mem::take(&mut run)));
            }
        }
        // A title goes over several columns.
        let title = row.len() == 1 && run.iter().any(|r| r.iter().filter(|b| b.left < row[0].right && row[0].left < b.right).count() > 1);
        if title {
            out.extend(table(std::mem::take(&mut run)));
        } else {
            run.push(row);
        }
    }
    out.extend(table(run));
    out
}

fn table(mut rows: Vec<Vec<Block>>) -> Option<Table> {
    // What is alone before the first row, or after the last one, is not of it.
    let first = rows.iter().position(|r| r.len() > 1)?;
    let last = rows.iter().rposition(|r| r.len() > 1)?;
    rows = rows.drain(first..=last).collect();
    // The columns: the texts that are one over the other.
    let mut columns: Vec<(f64, f64)> = Vec::new();
    let mut all: Vec<&Block> = rows.iter().flatten().collect();
    all.sort_by(|a, b| a.left.total_cmp(&b.left));
    for b in all {
        match columns.last_mut().filter(|c| b.left < c.1) {
            Some(c) => c.1 = c.1.max(b.right),
            None => columns.push((b.left, b.right)),
        }
    }
    // The name of a column may be at one side and its numbers at the other one: two that no row has at once are the same.
    let mut i = 1;
    while i < columns.len() {
        let has = |r: &[Block], c: (f64, f64)| r.iter().any(|b| b.left >= c.0 && b.right <= c.1);
        if rows.iter().any(|r| has(r, columns[i - 1]) && has(r, columns[i])) {
            i += 1;
        } else {
            columns[i - 1].1 = columns[i].1;
            columns.remove(i);
        }
    }
    if rows.len() < 2 || columns.len() < 2 {
        return None;
    }
    let rows = rows.into_iter().map(|row| {
        let (top, bottom) = (row.iter().map(|b| b.top).fold(f64::MAX, f64::min), row.iter().map(|b| b.bottom).fold(f64::MIN, f64::max));
        columns.iter().map(|(left, right)| {
            let inside = row.iter().filter(|b| b.left >= *left && b.right <= *right).cloned().reduce(Block::with);
            inside.unwrap_or(Block { text: String::new(), left: *left, top, right: *right, bottom })
        }).collect()
    }).collect();
    Some(Table { rows })
}

/// `OCR.Recognize`: a control, or a picture.
pub fn call(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    (low == "recognize").then(|| {
        recognized(rt, &arg(a, 0)).map(Value::obj)
    })
}

/// What is read in a control, or in a picture.
fn recognized(rt: &Runtime, what: &Value) -> Res<Document> {
    // A picture is not used: only what is on the screen.
    let of = match what {
        Value::Obj(o) if !o.as_any().is::<crate::pictures::Taken>() => Some(o.clone()),
        _ => None,
    };
    #[cfg(test)]
    if let Some((lines, size)) = pretended::read(what) {
        return Ok(Document { of, blocks: understood(Ok(Ok(lines))).map_err(Flow::Error)?, size });
    }
    let picture = crate::pictures::given(rt, what)?.ok_or_else(|| Flow::Error(format!("OCR.Recognize needs a control or a picture, and '{}' is not one", what.text())))?;
    let blocks = read(&picture).map_err(Flow::Error)?;
    Ok(Document { of, blocks, size: (picture.width, picture.height) })
}

/// What a test says that is read in one object, without a window and without Windows. The others are looked at as always.
#[cfg(test)]
pub mod pretended {
    use super::{Block, Value};
    use std::cell::RefCell;

    /// Its lines, or nothing when Windows has no language to read with, and its size.
    type Read = (Option<Vec<Vec<Block>>>, (usize, usize));

    thread_local!(static READ: RefCell<Option<(String, Read)>> = const { RefCell::new(None) });

    /// From now on, these texts, each one with its left, its top, its width and its height, in the object that is called so, of this size. Without them, Windows cannot read.
    pub fn put(object: &str, texts: Option<&[(&str, [f64; 4])]>, size: (usize, usize)) {
        let lines = texts.map(|all| all.iter().map(|(t, [x, y, w, h])| vec![Block { text: t.to_string(), left: *x, top: *y, right: x + w, bottom: y + h }]).collect());
        READ.set(Some((object.into(), (lines, size))));
    }

    pub(super) fn read(what: &Value) -> Option<Read> {
        let Value::Obj(o) = what else { return None };
        READ.with_borrow(|r| r.as_ref().filter(|r| r.0 == o.describe()).map(|r| r.1.clone()))
    }
}

/// What can be done with a text that is read, in lower case.
pub const ACTIONS: [&str; 12] = ["click", "clickr", "clickm", "dblclick", "dblclickr", "hovermouse", "drag", "clicknextto", "sendkeys", "exists", "text", "bounds"];

/// The step `OCR Action`: a text, by its pattern and which one of several it is, and what is done with it. Whether it was there, or what was asked of it.
pub fn step(rt: &Runtime, object: Rc<dyn Object>, [wanted, how]: [Value; 2], action: &str, more: &[Value]) -> Res<Value> {
    if !ACTIONS.contains(&action.to_ascii_lowercase().as_str()) {
        return fail(format!("'{action}' is not implemented for a block of recognized text"));
    }
    let all = recognized(rt, &Value::Obj(object))?;
    let Some(block) = all.by_text(rt, &wanted.text(), &how)? else { return Ok(Value::Bool(false)) };
    let done = all.block(&block).invoke(rt, action, more)?;
    Ok(if done.is_empty() { Value::Bool(true) } else { done })
}

/// The step `OCR Checkpoint`: all that is read, as `CheckText` does.
pub fn check(rt: &Runtime, area: &Value, wanted: &str) -> Res<()> {
    recognized(rt, area).map(|d| d.check(rt, wanted))
}

/// Which one of several, when it is said: one of those that begin with `sp`. Another one is an error, that is said here.
fn preference(rt: &Runtime, how: &Value) -> Res<Option<i64>> {
    let how = if how.is_empty() { constant("spNone") } else { how.to_int()? };
    if CONSTANTS[..8].iter().any(|c| c.1 == how) {
        return Ok(Some(how));
    }
    rt.log.as_testcomplete(|| Some(format!("Invalid value of the selector parameter: {how}.")));
    rt.note(Level::Error, format!("{how} does not say which one of several"), "It has to be spNone, spNearestToCenter, spLeftMost, spRightMost, spTopMost, spBottomMost, spLargest or spSmallest.");
    Ok(None)
}

/// `OCRTextDocument`.
struct Document {
    of: Option<Rc<dyn Object>>,
    blocks: Vec<Block>,
    size: (usize, usize),
}

impl Document {
    fn text(&self) -> String {
        self.blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join("\n")
    }

    fn block(&self, block: &Block) -> TextBlock {
        TextBlock { of: self.of.clone(), block: block.clone(), size: self.size }
    }

    fn give(&self, block: &Block) -> Value {
        Value::obj(self.block(block))
    }

    /// The one with a text, or with its pattern. That there is none is said here, and that there are several, when nobody says which one.
    fn by_text(&self, rt: &Runtime, wanted: &str, how: &Value) -> Res<Option<Block>> {
        let Some(how) = preference(rt, how)? else { return Ok(None) };
        let all: Vec<Block> = self.blocks.iter().filter(|b| matches_pattern(wanted, &b.text)).cloned().collect();
        let one = chosen(&all, how, self.size).cloned();
        if one.is_none() {
            rt.log.as_testcomplete(|| Some(format!("The text '{wanted}' was not found.")));
            rt.note(Level::Error, format!("the text '{wanted}' has not been recognized"), format!("What has been read:\n{}", self.text()));
        } else if all.len() > 1 && how == constant("spNone") {
            rt.log.as_testcomplete(|| Some(format!("{} blocks were found by the text '{wanted}'. The first block was returned.", all.len())));
            rt.note(Level::Warning, format!("the text '{wanted}' is in {} places: the first one is used", all.len()), "The second value of BlockByText says which one, as spLeftMost or spLargest; in a step, Selected Preferences.");
        }
        Ok(one)
    }

    fn check(&self, rt: &Runtime, wanted: &str) {
        let text = self.text();
        let right = matches_pattern(wanted, &text);
        // In TestComplete an empty text and `*` are right then: so are they here, but not in silence.
        if self.blocks.is_empty() {
            rt.log.add(Level::Warning, "no text has been read", format!("It has been compared with '{wanted}'. Perhaps what is looked at has none, or it cannot be read."));
        }
        rt.log.as_testcomplete(|| Some(format!("The checkpoint '{wanted}' {}", if right { "passed." } else { "failed. See Additional Information for details." })));
        rt.note(if right { Level::Checkpoint } else { Level::Error }, format!("recognized text {} '{wanted}'", if right { "equal to" } else { "is not" }), text);
    }

    /// With or without a header, as the script says or as it seems.
    fn as_table(&self, table: Table, headed: Option<&Value>) -> Res<Value> {
        let headed = match headed.filter(|v| !v.is_empty()) {
            Some(v) => v.truthy()?,
            None => table.seems_headed(),
        };
        let bounds = table.bounds();
        let mut rows = table.rows;
        let header = (headed && !rows.is_empty()).then(|| rows.remove(0));
        Ok(Value::obj(Grid { of: Document { of: self.of.clone(), blocks: vec![], size: self.size }, rows, header, bounds }))
    }
}

impl Object for Document {
    fn describe(&self) -> String {
        "OCRTextDocument".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "fulltext" => Ok(Value::str(self.text())),
            "blockcount" => Ok(Value::Int(self.blocks.len() as i64)),
            "block" => {
                let i = arg(a, 0).to_int()?;
                usize::try_from(i).ok().and_then(|i| self.blocks.get(i)).map(|b| self.give(b)).ok_or_else(|| Flow::Error(format!("there is no block {i} of text: there are {}", self.blocks.len())))
            }
            "blockbytext" => {
                Ok(match self.by_text(rt, &arg(a, 0).text(), &arg(a, 1))? {
                    Some(b) => self.give(&b),
                    None => Value::obj(Absent::new(written("BlockByText", &a[..1.min(a.len())]))),
                })
            }
            // Without a table, an empty one.
            "astable" => self.as_table(tables(&self.blocks).into_iter().next().unwrap_or_default(), a.first()),
            "detecttable" => {
                let Some(how) = preference(rt, &arg(a, 0))? else { return self.as_table(Table::default(), a.get(1)) };
                let all = tables(&self.blocks);
                let places: Vec<Block> = all.iter().map(Table::bounds).collect();
                let one = chosen(&places, how, self.size).and_then(|b| places.iter().position(|p| p == b));
                if one.is_none() {
                    rt.note(Level::Error, "no table has been recognized", format!("What has been read:\n{}", self.text()));
                }
                self.as_table(one.map(|i| all[i].clone()).unwrap_or_default(), a.get(1))
            }
            "checktext" => {
                self.check(rt, &arg(a, 0).text());
                Ok(Value::Empty)
            }
            _ => fail(format!("'{name}' is not implemented for a recognized text")),
        }
    }
}

/// `OCRTable`. Its rows do not count the header.
struct Grid {
    of: Document,
    rows: Vec<Vec<Block>>,
    header: Option<Vec<Block>>,
    bounds: Block,
}

impl Object for Grid {
    fn describe(&self) -> String {
        "OCRTable".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let columns = self.rows.first().or(self.header.as_ref()).map_or(0, Vec::len);
        let at = |i: usize| arg(a, i).to_int();
        match name.to_ascii_lowercase().as_str() {
            "rowcount" => Ok(Value::Int(self.rows.len() as i64)),
            "columncount" => Ok(Value::Int(columns as i64)),
            "bounds" => Ok(Value::obj(Bounds(self.bounds.clone()))),
            "cell" => {
                let (row, column) = (at(0)?, at(1)?);
                let found = usize::try_from(row).ok().and_then(|r| self.rows.get(r)).zip(usize::try_from(column).ok()).and_then(|(r, c)| r.get(c));
                found.map(|b| self.of.give(b)).ok_or_else(|| Flow::Error(format!("there is no cell {row}, {column} in the table: it has {} rows and {columns} columns", self.rows.len())))
            }
            "column" => {
                let i = at(0)?;
                let Some(header) = &self.header else {
                    rt.note(Level::Error, "the table has no header", "It is asked for with the last value of AsTable or DetectTable.");
                    return Ok(Value::obj(Absent::new(written("Column", &a[..1.min(a.len())]))));
                };
                usize::try_from(i).ok().and_then(|i| header.get(i)).map(|b| self.of.give(b)).ok_or_else(|| Flow::Error(format!("there is no column {i} in the table: it has {columns}")))
            }
            _ => fail(format!("'{name}' is not implemented for a recognized table")),
        }
    }
}

/// `OCRTextBlock`.
struct TextBlock {
    of: Option<Rc<dyn Object>>,
    block: Block,
    size: (usize, usize),
}

impl TextBlock {
    /// Does something with the control in a point of the picture, as `Click(x, y)` does.
    fn act(&self, rt: &Runtime, name: &str, (x, y): (f64, f64), more: &[Value]) -> Res<()> {
        let Some(o) = &self.of else { return fail(format!("{name}: a picture is only read, and its text cannot be used")) };
        let (across, down) = app::scale_of(rt, o, self.size);
        let (x, y) = ((x * across).round() as i64, (y * down).round() as i64);
        let (o, x, y) = app::what_is_at(rt, o, x as i32, y as i32)?.map_or_else(|| (o.clone(), x, y), |(o, x, y)| (o, x.into(), y.into()));
        let given: Vec<Value> = [Value::Int(x), Value::Int(y)].into_iter().chain(more.iter().cloned()).collect();
        asked(rt, &o, name, &given).map(|_| ())
    }

    fn beside(&self, direction: &Value, offset: &Value) -> Res<(f64, f64)> {
        let (direction, offset, b, (x, y)) = (direction.to_int()?, offset.to_int()? as f64, &self.block, self.block.middle());
        match CONSTANTS[8..].iter().find(|c| c.1 == direction).map(|c| c.0) {
            Some("toLeft") => Ok((b.left - offset, y)),
            Some("toTop") => Ok((x, b.top - offset)),
            Some("toRight") => Ok((b.right + offset, y)),
            Some("toBottom") => Ok((x, b.bottom + offset)),
            _ => fail(format!("{direction} is not a direction: toLeft, toTop, toRight or toBottom")),
        }
    }
}

impl Object for TextBlock {
    fn describe(&self) -> String {
        format!("OCRTextBlock(\"{}\")", self.block.text)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let b = &self.block;
        match name.to_ascii_lowercase().as_str() {
            "text" => Ok(Value::str(b.text.clone())),
            "exists" => Ok(Value::Bool(true)),
            "bounds" => Ok(Value::obj(Bounds(b.clone()))),
            // With a point, it is one of the block.
            "hover" => self.invoke(rt, "HoverMouse", a),
            "click" | "clickr" | "clickm" | "dblclick" | "dblclickr" | "hovermouse" | "drag" => {
                let at = match (a.first().filter(|v| !v.is_empty()), a.get(1).filter(|v| !v.is_empty())) {
                    (Some(x), Some(y)) if x.to_int()? >= 0 && y.to_int()? >= 0 => (b.left + x.to_int()? as f64, b.top + y.to_int()? as f64),
                    _ => b.middle(),
                };
                self.act(rt, name, at, a.get(2..).unwrap_or_default()).map(|()| Value::Empty)
            }
            "clicknextto" => self.act(rt, "Click", self.beside(&arg(a, 0), &arg(a, 1))?, &[]).map(|()| Value::Empty),
            // What is clicked takes the keyboard.
            "sendkeys" => {
                self.act(rt, "Click", self.beside(&arg(a, 1), &arg(a, 2))?, &[])?;
                app::finish(rt);
                app::keys_to_focus(rt, &arg(a, 0).text()).map(|()| Value::Empty)
            }
            _ => fail(format!("'{name}' is not implemented for a block of recognized text")),
        }
    }
}

struct Bounds(Block);

impl Object for Bounds {
    fn describe(&self) -> String {
        "Bounds".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let b = &self.0;
        Ok(Value::Int(match name.to_ascii_lowercase().as_str() {
            "left" => b.left,
            "top" => b.top,
            "right" => b.right,
            "bottom" => b.bottom,
            "width" => b.right - b.left,
            "height" => b.bottom - b.top,
            _ => return fail(format!("Bounds has no '{name}'")),
        }.round() as i64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(text: &str, left: f64, top: f64, width: f64) -> Block {
        Block { text: text.into(), left, top, right: left + width, bottom: top + 10.0 }
    }

    #[test]
    fn what_is_far_apart_is_not_the_same_text() {
        let all = blocks_of(vec![block("Save", 0.0, 0.0, 30.0), block("as", 34.0, 0.0, 12.0), block("Cancel", 90.0, 1.0, 40.0)]);
        assert_eq!(all.iter().map(|b| (b.text.as_str(), b.right)).collect::<Vec<_>>(), [("Save as", 46.0), ("Cancel", 130.0)]);
        // Two at nearly the same height go from left to right.
        let texts = |all: Vec<Block>| in_order(all).into_iter().map(|b| b.text).collect::<Vec<_>>();
        assert_eq!(texts(vec![block("c", 0.0, 30.0, 9.0), block("b", 50.0, 0.0, 9.0), block("a", 0.0, 2.0, 9.0)]), ["a", "b", "c"]);
    }

    #[test]
    fn a_table_is_made_of_where_each_text_is() {
        let texts = |t: &Table| t.rows.iter().map(|r| r.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join("|")).collect::<Vec<_>>();
        // A title, the names at the left with their numbers at the right, an empty cell, and a line below.
        let all = [
            block("Orders of today", 0.0, 0.0, 160.0), block("Item", 0.0, 24.0, 30.0), block("Units", 100.0, 24.0, 30.0), block("Price", 160.0, 24.0, 30.0),
            block("Coffee", 0.0, 44.0, 40.0), block("12", 138.0, 44.0, 12.0), block("3.50", 200.0, 45.0, 20.0), block("Green tea", 0.0, 64.0, 60.0), block("4.00", 200.0, 64.0, 20.0),
            block("Milk", 0.0, 84.0, 25.0), block("7", 144.0, 84.0, 6.0), block("1.10", 200.0, 84.0, 20.0), block("Closed", 0.0, 160.0, 40.0),
        ];
        let found = tables(&all);
        assert_eq!(found.len(), 1);
        assert_eq!(texts(&found[0]), ["Item|Units|Price", "Coffee|12|3.50", "Green tea||4.00", "Milk|7|1.10"]);
        let b = found[0].bounds();
        assert!(found[0].seems_headed() && (b.left, b.top, b.right, b.bottom) == (0.0, 24.0, 220.0, 94.0));
        // An empty one has its place.
        assert_eq!((found[0].rows[2][1].left, found[0].rows[2][1].top, found[0].rows[2][1].right), (100.0, 64.0, 150.0));
        // Two of them, one far below; and what is not one.
        let row = |a: &str, b: &str, top: f64| [block(a, 0.0, top, 40.0), block(b, 90.0, top, 40.0)];
        let two = [row("a", "b", 0.0), row("c", "d", 20.0), row("e", "f", 120.0), row("g", "h", 140.0)].concat();
        assert_eq!(tables(&two).iter().map(texts).collect::<Vec<_>>(), [["a|b", "c|d"], ["e|f", "g|h"]]);
        assert!(!tables(&two)[0].seems_headed());
        assert!(tables(&[block("a", 0.0, 0.0, 30.0), block("b", 0.0, 20.0, 30.0)]).is_empty() && tables(&row("a", "b", 0.0)).is_empty() && tables(&[]).is_empty());
        // Rows with much room between them.
        let far = [row("a", "b", 0.0), row("c", "d", 38.0), row("e", "f", 76.0)].concat();
        assert_eq!(tables(&far).len(), 1);
    }

    #[test]
    fn one_of_several_is_chosen() {
        let all = [block("a", 0.0, 40.0, 10.0), block("b", 45.0, 45.0, 10.0), block("c", 80.0, 0.0, 20.0)];
        let one = |how: &str| chosen(&all, constant(how), (100, 100)).unwrap().text.clone();
        assert_eq!(["spNone", "spNearestToCenter", "spLeftMost", "spRightMost", "spTopMost", "spBottomMost", "spLargest"].map(one), ["a", "b", "a", "c", "c", "b", "c"]);
        assert_eq!(chosen(&[], -10, (1, 1)), None);
    }

    #[test]
    fn a_small_picture_is_made_bigger() {
        let p = Picture { left: 0, top: 0, width: 2, height: 1, rgb: vec![0, 0, 0, 90, 60, 30] };
        let big = enlarged(&p, 2);
        assert_eq!((big.len(), &big[..4], &big[12..16]), (4 * 2 * 4, &[0, 0, 0, 255][..], &[30, 60, 90, 255][..]));
    }
}
