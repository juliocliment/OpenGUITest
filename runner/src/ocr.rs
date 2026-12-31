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
fn in_order(mut all: Vec<Block>) -> Vec<Block> {
    all.sort_by(|a, b| a.top.total_cmp(&b.top));
    let mut out: Vec<Vec<Block>> = Vec::new();
    for b in all {
        match out.last_mut() {
            Some(row) if b.middle().1 < row[0].bottom => row.push(b),
            _ => out.push(vec![b]),
        }
    }
    out.into_iter().flat_map(|mut row| {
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
    match std::thread::spawn(work).join() {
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

/// `OCR.Recognize`: a control, or a picture.
pub fn call(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    (low == "recognize").then(|| {
        let what = arg(a, 0);
        let picture = crate::pictures::given(rt, &what)?.ok_or_else(|| Flow::Error(format!("OCR.Recognize needs a control or a picture, and '{}' is not one", what.text())))?;
        let blocks = read(&picture).map_err(Flow::Error)?;
        // A picture is not used: only what is on the screen.
        let of = match &what {
            Value::Obj(o) if !o.as_any().is::<crate::pictures::Taken>() => Some(o.clone()),
            _ => None,
        };
        Ok(Value::obj(Document { of, blocks, size: (picture.width, picture.height) }))
    })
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

    fn give(&self, block: &Block) -> Value {
        Value::obj(TextBlock { of: self.of.clone(), block: block.clone(), size: self.size })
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
                let wanted = arg(a, 0).text();
                let how = a.get(1).filter(|v| !v.is_empty()).map_or(Ok(constant("spNone")), Value::to_int)?;
                let all: Vec<Block> = self.blocks.iter().filter(|b| matches_pattern(&wanted, &b.text)).cloned().collect();
                let Some(b) = chosen(&all, how, self.size) else {
                    rt.note(Level::Error, format!("the text '{wanted}' has not been recognized"), format!("What has been read:\n{}", self.text()));
                    return Ok(Value::obj(Absent(written("BlockByText", &a[..1.min(a.len())]))));
                };
                if all.len() > 1 && !CONSTANTS[1..8].iter().any(|c| c.1 == how) {
                    rt.note(Level::Warning, format!("the text '{wanted}' is in {} places: the first one is used", all.len()), "The second value of BlockByText says which one, as spLeftMost or spLargest.");
                }
                Ok(self.give(b))
            }
            "checktext" => {
                let (wanted, text) = (arg(a, 0).text(), self.text());
                let right = matches_pattern(&wanted, &text);
                rt.note(if right { Level::Checkpoint } else { Level::Error }, format!("recognized text {} '{wanted}'", if right { "equal to" } else { "is not" }), text);
                Ok(Value::Empty)
            }
            _ => fail(format!("'{name}' is not implemented for a recognized text")),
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
        // A program that adapts itself to the scale of the screen has more pixels than measures.
        let scale = |whole: usize, member: &str| match o.invoke(rt, member, &[]).ok().and_then(|v| v.to_int().ok()) {
            Some(n) if n > 0 && whole > 0 => n as f64 / whole as f64,
            _ => 1.0,
        };
        let (x, y) = ((x * scale(self.size.0, "Width")).round() as i64, (y * scale(self.size.1, "Height")).round() as i64);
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
            "click" | "clickr" | "clickm" | "dblclick" | "dblclickr" | "hovermouse" => {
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
