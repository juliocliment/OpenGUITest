//! Text of a PDF: page by page, or each text with its place, that is what `PDF Checkpoint` keeps and compares.
//! Two documents made in the same way give the same text: it is for comparing them, and for looking for something in them.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Null,
    Number(f64),
    Name(String),
    Text(Vec<u8>),
    List(Vec<Item>),
    Dict(HashMap<String, Item>),
    Ref(u32),
    /// Its dictionary, and where its bytes are.
    Stream(HashMap<String, Item>, Vec<u8>),
    /// `obj`, `endobj`, `Tj`... and `true` and `false`.
    Word(String),
}

struct Lexer<'a> {
    s: &'a [u8],
    i: usize,
}

fn is_space(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}

fn is_mark(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

impl Lexer<'_> {
    fn at(&self, i: usize) -> u8 {
        self.s.get(i).copied().unwrap_or(0)
    }

    fn skip(&mut self) {
        while self.i < self.s.len() {
            match self.at(self.i) {
                c if is_space(c) => self.i += 1,
                b'%' => while self.i < self.s.len() && !matches!(self.at(self.i), 10 | 13) { self.i += 1 },
                _ => return,
            }
        }
    }

    fn word(&mut self) -> String {
        let from = self.i;
        while self.i < self.s.len() && !is_space(self.at(self.i)) && !is_mark(self.at(self.i)) {
            self.i += 1;
        }
        String::from_utf8_lossy(&self.s[from..self.i]).into_owned()
    }

    fn text(&mut self) -> Vec<u8> {
        let (mut out, mut depth) = (Vec::new(), 1);
        self.i += 1;
        while self.i < self.s.len() {
            let c = self.at(self.i);
            self.i += 1;
            match c {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                b'\\' => {
                    let e = self.at(self.i);
                    self.i += 1;
                    match e {
                        b'n' => out.push(10),
                        b'r' => out.push(13),
                        b't' => out.push(9),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        13 => self.i += usize::from(self.at(self.i) == 10),
                        10 => {}
                        b'0'..=b'7' => {
                            let mut n = u32::from(e - b'0');
                            for _ in 0..2 {
                                if !matches!(self.at(self.i), b'0'..=b'7') {
                                    break;
                                }
                                n = n * 8 + u32::from(self.at(self.i) - b'0');
                                self.i += 1;
                            }
                            out.push(n as u8);
                        }
                        e => out.push(e),
                    }
                    continue;
                }
                _ => {}
            }
            out.push(c);
        }
        out
    }

    fn hex(&mut self) -> Vec<u8> {
        self.i += 1;
        let mut digits = Vec::new();
        while self.i < self.s.len() && self.at(self.i) != b'>' {
            digits.extend((self.at(self.i) as char).to_digit(16));
            self.i += 1;
        }
        self.i += 1;
        digits.chunks(2).map(|d| (d[0] * 16 + d.get(1).copied().unwrap_or(0)) as u8).collect()
    }

    fn next(&mut self) -> Option<Item> {
        self.skip();
        if self.i >= self.s.len() {
            return None;
        }
        Some(match self.at(self.i) {
            b'(' => Item::Text(self.text()),
            b'<' if self.at(self.i + 1) == b'<' => {
                self.i += 2;
                let mut out = HashMap::new();
                loop {
                    self.skip();
                    if self.i >= self.s.len() {
                        break;
                    }
                    if self.at(self.i) == b'>' {
                        self.i += 2;
                        break;
                    }
                    let Some(Item::Name(k)) = self.next() else { continue };
                    let v = self.value()?;
                    out.insert(k, v);
                }
                Item::Dict(out)
            }
            b'<' => Item::Text(self.hex()),
            b'[' => {
                self.i += 1;
                let mut out = Vec::new();
                loop {
                    self.skip();
                    if self.i >= self.s.len() || self.at(self.i) == b']' {
                        self.i += 1;
                        break;
                    }
                    out.push(self.value()?);
                }
                Item::List(out)
            }
            b'/' => {
                self.i += 1;
                let raw = self.word();
                // `#20`: a byte.
                let mut name = String::new();
                let mut rest = raw.as_str();
                while let Some(p) = rest.find('#') {
                    name.push_str(&rest[..p]);
                    match rest.get(p + 1..p + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                        Some(b) => {
                            name.push(b as char);
                            rest = &rest[p + 3..];
                        }
                        None => {
                            name.push('#');
                            rest = &rest[p + 1..];
                        }
                    }
                }
                Item::Name(name + rest)
            }
            c if is_mark(c) => {
                self.i += 1;
                Item::Null
            }
            _ => {
                let w = self.word();
                match w.parse::<f64>() {
                    Ok(n) if w.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) => Item::Number(n),
                    _ if w == "null" => Item::Null,
                    _ => Item::Word(w),
                }
            }
        })
    }

    /// One that may be a reference: `12 0 R`.
    fn value(&mut self) -> Option<Item> {
        let v = self.next()?;
        if let Item::Number(n) = v {
            let back = self.i;
            if n >= 0.0 && n.fract() == 0.0 && matches!(self.next(), Some(Item::Number(_))) && self.next() == Some(Item::Word("R".into())) {
                return Some(Item::Ref(n as u32));
            }
            self.i = back;
        }
        Some(v)
    }
}

pub struct Pdf {
    objects: HashMap<u32, Item>,
    /// Those of each page, with what it takes from what contains it.
    pages: Vec<HashMap<String, Item>>,
}

fn find(s: &[u8], what: &[u8], from: usize) -> Option<usize> {
    s.get(from..)?.windows(what.len()).position(|w| w == what).map(|p| p + from)
}

fn inflated(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    // What there is until a mistake is still good.
    let _ = flate2::read::ZlibDecoder::new(raw).read_to_end(&mut out);
    out
}

impl Pdf {
    pub fn open(path: &Path) -> Result<Pdf, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Pdf::read(&bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn read(s: &[u8]) -> Result<Pdf, String> {
        if find(&s[..s.len().min(1024)], b"%PDF", 0).is_none() {
            return Err("it is not a PDF".into());
        }
        let mut objects: HashMap<u32, Item> = HashMap::new();
        // All those that are in the file, one after the other: the last one with a number is the good one.
        let mut from = 0;
        while let Some(at) = find(s, b" obj", from) {
            from = at + 4;
            let digits = |end: usize| (0..end).rev().take_while(|i| s[*i].is_ascii_digit()).last().unwrap_or(end);
            let generation = digits(at);
            if generation == at || generation == 0 {
                continue;
            }
            let number_end = generation - 1;
            let number = digits(number_end);
            let Some(n) = std::str::from_utf8(&s[number..number_end]).ok().and_then(|t| t.parse().ok()) else { continue };
            let mut l = Lexer { s, i: from };
            let Some(v) = l.value() else { continue };
            from = l.i.max(from);
            let v = match v {
                Item::Dict(d) => {
                    l.skip();
                    if s[l.i..].starts_with(b"stream") {
                        let mut begin = l.i + 6;
                        begin += usize::from(l.at(begin) == 13);
                        begin += usize::from(l.at(begin) == 10);
                        let end = match d.get("Length") {
                            Some(Item::Number(n)) if find(&s[..s.len().min(begin + *n as usize + 40)], b"endstream", begin + *n as usize).is_some() => begin + *n as usize,
                            _ => find(s, b"endstream", begin).unwrap_or(s.len()),
                        };
                        from = end;
                        Item::Stream(d, s[begin..end].to_vec())
                    } else {
                        Item::Dict(d)
                    }
                }
                v => v,
            };
            objects.insert(n, v);
        }
        if find(s, b"/Encrypt", 0).is_some() {
            return Err("it is encrypted, and cannot be read".into());
        }
        let mut pdf = Pdf { objects, pages: vec![] };
        // Objects inside of others.
        let packed: Vec<Item> = pdf.objects.values().filter(|o| pdf.kind(o) == "ObjStm").cloned().collect();
        for p in packed {
            let (Some(first), Some(n)) = (pdf.number(&p, "First"), pdf.number(&p, "N")) else { continue };
            let all = pdf.bytes(&p);
            let mut head = Lexer { s: &all, i: 0 };
            let places: Vec<(u32, usize)> = (0..n as usize).filter_map(|_| match (head.next()?, head.next()?) {
                (Item::Number(o), Item::Number(at)) => Some((o as u32, at as usize)),
                _ => None,
            }).collect();
            for (o, at) in places {
                if let Some(v) = (Lexer { s: &all, i: first as usize + at }).value() {
                    pdf.objects.entry(o).or_insert(v);
                }
            }
        }
        let root = pdf.objects.values().find(|o| pdf.kind(o) == "Catalog").and_then(|c| pdf.of(c, "Pages")).ok_or("it has no pages")?;
        let mut pages = Vec::new();
        pdf.walk(&root, &HashMap::new(), 0, &mut pages);
        pdf.pages = pages;
        Ok(pdf)
    }

    fn walk(&self, node: &Item, above: &HashMap<String, Item>, depth: usize, out: &mut Vec<HashMap<String, Item>>) {
        let Item::Dict(d) = node else { return };
        let mut own = above.clone();
        own.extend(d.iter().filter(|(k, _)| ["Resources", "Contents", "MediaBox", "CropBox"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())));
        match self.of(node, "Kids") {
            Some(Item::List(kids)) if depth < 50 => kids.iter().for_each(|k| self.walk(&self.real(k), &own, depth + 1, out)),
            _ => out.push(own),
        }
    }

    /// What a reference is of.
    fn real(&self, v: &Item) -> Item {
        let mut v = v;
        for _ in 0..20 {
            let Item::Ref(n) = v else { break };
            v = self.objects.get(n).unwrap_or(&Item::Null);
        }
        v.clone()
    }

    fn of(&self, v: &Item, key: &str) -> Option<Item> {
        match v {
            Item::Dict(d) | Item::Stream(d, _) => d.get(key).map(|x| self.real(x)),
            _ => None,
        }
    }

    fn kind(&self, v: &Item) -> String {
        match self.of(v, "Type") { Some(Item::Name(n)) => n, _ => String::new() }
    }

    fn number(&self, v: &Item, key: &str) -> Option<f64> {
        match self.of(v, key) { Some(Item::Number(n)) => Some(n), _ => None }
    }

    /// The bytes of a stream, as they were before they were pressed. Nothing when it is in another way, as pictures are.
    fn bytes(&self, v: &Item) -> Vec<u8> {
        let Item::Stream(_, raw) = v else { return vec![] };
        let filters = match self.of(v, "Filter") { Some(Item::List(l)) => l, Some(f @ Item::Name(_)) => vec![f], _ => vec![] };
        let mut out = raw.clone();
        for f in filters {
            out = match self.real(&f) {
                Item::Name(n) if n == "FlateDecode" || n == "Fl" => inflated(&out),
                Item::Name(n) if n == "ASCIIHexDecode" || n == "AHx" => Lexer { s: &[b"<", &out[..]].concat(), i: 0 }.hex(),
                _ => return vec![],
            };
        }
        out
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// Text of a page, from 0, as PDFBox gives it. `paragraph`, what goes after each one, besides its new line.
    pub fn text(&self, page: usize, paragraph: &str) -> String {
        lines(&self.pieces(page), paragraph)
    }

    fn pieces(&self, page: usize) -> Vec<Piece> {
        let Some(p) = self.pages.get(page) else { return vec![] };
        let page = Item::Dict(p.clone());
        let content = match self.of(&page, "Contents") {
            Some(Item::List(l)) => l.iter().flat_map(|c| [self.bytes(&self.real(c)), vec![b'\n']].concat()).collect(),
            Some(c) => self.bytes(&c),
            None => vec![],
        };
        let mut w = Writer { pdf: self, fonts: HashMap::new(), pieces: vec![] };
        w.run(&content, &self.of(&page, "Resources").unwrap_or(Item::Null), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0);
        w.pieces
    }

    /// Where a page begins, at its left and below, and what it measures.
    fn frame(&self, page: usize) -> [f64; 4] {
        let list = self.pages.get(page).map(|p| Item::Dict(p.clone())).and_then(|p| self.of(&p, "CropBox").or_else(|| self.of(&p, "MediaBox")));
        let Some(Item::List(l)) = list else { return [0.0, 0.0, 612.0, 792.0] };
        let n: Vec<f64> = l.iter().filter_map(|v| if let Item::Number(n) = self.real(v) { Some(n) } else { None }).collect();
        if let [a, b, c, d] = n[..] { [a.min(c), b.min(d), (c - a).abs(), (d - b).abs()] } else { [0.0, 0.0, 612.0, 792.0] }
    }

    /// Its texts as TestComplete takes them apart: each one with its place, from the top and to the right.
    pub fn content(&self) -> Content {
        let mut out = Content::default();
        for page in 0..self.len() {
            let [left, below, width, height] = self.frame(page);
            out.pages.push((width.round() as i64, height.round() as i64));
            let mut all: Vec<Piece> = Vec::new();
            for p in self.pieces(page).into_iter().filter(|p| !p.text.is_empty()) {
                if let Some(l) = all.last_mut() {
                    let tall = l.size.max(p.size).max(1.0);
                    let gap = p.x - l.end;
                    if (l.y - p.y).abs() < 0.5 && gap > -tall && gap < tall {
                        if gap > tall * 0.22 && !l.text.ends_with(' ') && !p.text.starts_with(' ') {
                            l.text.push(' ');
                        }
                        l.text += &p.text;
                        l.end = p.end;
                        continue;
                    }
                }
                all.push(p);
            }
            let mut found: Vec<Entry> = all.into_iter().filter(|p| !p.text.trim().is_empty())
                .map(|p| Entry { page: page as i64 + 1, text: p.text.trim().into(), x: (p.x - left) as i64, y: (below + height - p.y) as i64, ignored: false }).collect();
            found.sort_by_key(|e| (e.y, e.x));
            out.entries.extend(found);
        }
        out
    }
}

/// A text of a PDF, with its page from 1 and its place in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub page: i64,
    pub text: String,
    pub x: i64,
    pub y: i64,
    /// It is not compared, and neither is what there is in its place.
    pub ignored: bool,
}

/// What a PDF says: what `PDF Checkpoint` keeps, and compares with another one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    /// What each page measures, in points.
    pub pages: Vec<(i64, i64)>,
    pub entries: Vec<Entry>,
}

/// A text in JSON. With `plain`, in the characters that any alphabet has, as TestComplete writes its files.
fn quoted(text: &str, plain: bool) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' | '/' => out.extend(['\\', c]),
            c if c < ' ' || plain && !c.is_ascii() => c.encode_utf16(&mut [0; 2]).iter().for_each(|n| out += &format!("\\u{n:04X}")),
            c => out.push(c),
        }
    }
    out + "\""
}

impl Content {
    /// Its texts, one in each line: what `PDF to Text` leaves.
    pub fn text(&self) -> String {
        self.entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// As `PDF Checkpoint` keeps it in its file.
    pub fn stored(&self) -> String {
        let pages: Vec<_> = self.pages.iter().enumerate().map(|(i, (w, h))| format!("{{\"page\":{},\"width\":{w},\"height\":{h}}}", i + 1)).collect();
        let all: Vec<_> = self.entries.iter().map(|e| format!("{{\"page\":{},\"text\":{},\"x\":{},\"y\":{},\"ignored\":{}}}", e.page, quoted(&e.text, true), e.x, e.y, e.ignored)).collect();
        format!("\u{feff}{{\"pages\":[{}],\"entries\":[{}]}}", pages.join(","), all.join(","))
    }

    /// As `PDF.GetTextContent` gives it.
    pub fn given(&self) -> String {
        let pages: Vec<_> = self.pages.iter().enumerate().map(|(i, (w, h))| format!("{{\"height\":{h},\"page\":{},\"width\":{w}}}", i + 1)).collect();
        let all: Vec<_> = self.entries.iter().map(|e| format!("{{\"ignored\":{},\"page\":{},\"text\":{},\"x\":{},\"y\":{}}}", e.ignored, e.page, quoted(&e.text, false), e.x, e.y)).collect();
        format!("{{\"entries\":[{}],\"pages\":[{}]}}", all.join(","), pages.join(","))
    }

    /// What there is in the file of a checkpoint.
    pub fn read(text: &str) -> Option<Content> {
        let json: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        // They may have decimals.
        let n = |v: &serde_json::Value, name: &str| v[name].as_f64().map(|n| n as i64);
        Some(Content {
            pages: json["pages"].as_array()?.iter().map(|p| Some((n(p, "width")?, n(p, "height")?))).collect::<Option<_>>()?,
            entries: json["entries"].as_array()?.iter().map(|e| Some(Entry { page: n(e, "page")?, text: e["text"].as_str()?.into(), x: n(e, "x")?, y: n(e, "y")?, ignored: e["ignored"].as_bool().unwrap_or(false) })).collect::<Option<_>>()?,
        })
    }

    /// What another PDF says, to be kept in the place of this one: what is ignored here goes on being so.
    pub fn renewed(&self, other: &Content) -> Content {
        let mut new = other.clone();
        for e in &mut new.entries {
            e.ignored = self.entries.iter().any(|o| o.ignored && o.page == e.page && (o.x - e.x).abs() <= 1 && (o.y - e.y).abs() <= 1);
        }
        new
    }

    /// What another PDF has in another way: with other pages, only that. A point of difference in a place does not count: it depends on how it is
    /// measured. What is ignored is so with whatever there is in its place.
    pub fn differences(&self, other: &Content) -> Vec<String> {
        if self.pages.len() != other.pages.len() {
            return vec![tf!("it has {} pages instead of {}", other.pages.len(), self.pages.len())];
        }
        let near = |a: &Entry, b: &Entry| a.page == b.page && (a.x - b.x).abs() <= 1 && (a.y - b.y).abs() <= 1;
        let mut left: Vec<&Entry> = other.entries.iter().collect();
        let mut lost = Vec::new();
        for e in self.entries.iter().filter(|e| !e.ignored) {
            match left.iter().position(|o| near(e, o) && o.text == e.text) {
                Some(i) => drop(left.remove(i)),
                None => lost.push(e),
            }
        }
        for e in self.entries.iter().filter(|e| e.ignored) {
            if let Some(i) = left.iter().position(|o| near(e, o)) {
                left.remove(i);
            }
        }
        let place = |e: &Entry| tf!("page {}, ({}, {})", e.page, e.x, e.y);
        let mut out: Vec<(i64, i64, i64, String)> = Vec::new();
        // First those that are somewhere else: a line more moves the next ones, and they still say the same.
        lost.retain(|e| {
            let Some(i) = left.iter().position(|o| o.text == e.text) else { return true };
            out.push((e.page, e.y, e.x, tf!("{}: '{}' is now in {}", place(e), e.text, place(left.remove(i)))));
            false
        });
        for e in lost {
            let said = match left.iter().position(|o| near(e, o)) {
                Some(i) => tf!("{}: it says '{}' instead of '{}'", place(e), left.remove(i).text, e.text),
                None => tf!("{}: '{}' is missing", place(e), e.text),
            };
            out.push((e.page, e.y, e.x, said));
        }
        out.extend(left.into_iter().map(|e| (e.page, e.y, e.x, tf!("{}: '{}' was not there", place(e), e.text))));
        out.sort();
        out.into_iter().map(|o| o.3).collect()
    }
}

type Matrix = [f64; 6];

fn times(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// How a font says its characters, and what each one takes, in thousandths.
#[derive(Default)]
struct Font {
    /// Bytes of each code.
    size: usize,
    unicode: HashMap<u32, String>,
    widths: HashMap<u32, f64>,
    usual: f64,
}

/// A text, where it begins and ends, and its height.
#[derive(Clone)]
struct Piece {
    text: String,
    x: f64,
    end: f64,
    y: f64,
    size: f64,
}

struct Writer<'a> {
    pdf: &'a Pdf,
    fonts: HashMap<String, Rc<Font>>,
    pieces: Vec<Piece>,
}

/// A byte in the usual alphabet of Windows.
fn latin(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    if (0x80..0xa0).contains(&b) { HIGH[usize::from(b - 0x80)] } else { b as char }
}

/// Character of a glyph by its name, of those that change an alphabet.
fn glyph(name: &str) -> Option<String> {
    const NAMES: &str = "space:  exclam:! quotedbl:\" numbersign:# dollar:$ percent:% ampersand:& quotesingle:' quoteright:’ quoteleft:‘ parenleft:( parenright:) asterisk:* plus:+ comma:, hyphen:- minus:− period:. slash:/ zero:0 one:1 two:2 three:3 four:4 five:5 six:6 seven:7 eight:8 nine:9 colon:: semicolon:; less:< equal:= greater:> question:? at:@ bracketleft:[ backslash:\\ bracketright:] underscore:_ braceleft:{ bar:| braceright:} aacute:á eacute:é iacute:í oacute:ó uacute:ú Aacute:Á Eacute:É Iacute:Í Oacute:Ó Uacute:Ú ntilde:ñ Ntilde:Ñ udieresis:ü Udieresis:Ü ccedilla:ç Ccedilla:Ç agrave:à egrave:è ograve:ò Euro:€ ordmasculine:º ordfeminine:ª degree:° questiondown:¿ exclamdown:¡ periodcentered:· endash:– emdash:— bullet:• quotedblleft:“ quotedblright:” fi:fi fl:fl";
    if name.len() == 1 {
        return Some(name.into());
    }
    if let Some(h) = name.strip_prefix("uni").and_then(|h| u32::from_str_radix(h.get(..4)?, 16).ok()) {
        return char::from_u32(h).map(String::from);
    }
    NAMES.split(' ').filter(|n| !n.is_empty()).find_map(|n| n.split_once(':').filter(|(k, _)| *k == name)).map(|(_, v)| if v.is_empty() { " ".into() } else { v.into() })
}

fn code(b: &[u8]) -> u32 {
    b.iter().fold(0, |n, b| n << 8 | u32::from(*b))
}

fn utf16(b: &[u8]) -> String {
    String::from_utf16_lossy(&b.chunks(2).map(|p| code(p) as u16).collect::<Vec<_>>())
}

impl Font {
    fn new(pdf: &Pdf, font: &Item) -> Font {
        let mut f = Font { size: 1, usual: 500.0, ..Default::default() };
        if pdf.of(font, "Subtype") == Some(Item::Name("Type0".into())) {
            f.size = 2;
            f.usual = 1000.0;
            if let Some(Item::List(d)) = pdf.of(font, "DescendantFonts") {
                let inner = d.first().map_or(Item::Null, |d| pdf.real(d));
                f.usual = pdf.number(&inner, "DW").unwrap_or(1000.0);
                if let Some(Item::List(w)) = pdf.of(&inner, "W") {
                    let w: Vec<Item> = w.iter().map(|x| pdf.real(x)).collect();
                    let mut i = 0;
                    while i + 1 < w.len() {
                        match (&w[i], &w[i + 1], w.get(i + 2)) {
                            (Item::Number(from), Item::List(l), _) => {
                                f.widths.extend(l.iter().enumerate().filter_map(|(k, v)| if let Item::Number(n) = v { Some((*from as u32 + k as u32, *n)) } else { None }));
                                i += 2;
                            }
                            (Item::Number(from), Item::Number(to), Some(Item::Number(n))) => {
                                f.widths.extend((*from as u32..=(*to as u32).min(*from as u32 + 70000)).map(|c| (c, *n)));
                                i += 3;
                            }
                            _ => break,
                        }
                    }
                }
            }
        } else {
            f.unicode = (1..=255u8).map(|b| (u32::from(b), latin(b).to_string())).collect();
            if let Some(Item::List(l)) = pdf.of(font, "Encoding").and_then(|e| pdf.of(&e, "Differences")) {
                let mut at = 0;
                for x in l {
                    match pdf.real(&x) {
                        Item::Number(n) => at = n as u32,
                        Item::Name(n) => {
                            if let Some(t) = glyph(&n) {
                                f.unicode.insert(at, t);
                            }
                            at += 1;
                        }
                        _ => {}
                    }
                }
            }
            if let (Some(Item::List(l)), Some(first)) = (pdf.of(font, "Widths"), pdf.number(font, "FirstChar")) {
                f.widths = l.iter().enumerate().filter_map(|(k, v)| if let Item::Number(n) = pdf.real(v) { Some((first as u32 + k as u32, n)) } else { None }).collect();
            }
        }
        if let Some(map) = pdf.of(font, "ToUnicode") {
            f.map(&pdf.bytes(&map));
        }
        f
    }

    /// Table from the codes to their characters.
    fn map(&mut self, s: &[u8]) {
        let mut l = Lexer { s, i: 0 };
        let mut held: Vec<Item> = Vec::new();
        while let Some(x) = l.next() {
            let Item::Word(w) = &x else {
                held.push(x);
                continue;
            };
            match w.as_str() {
                "endcodespacerange" => {
                    if let Some(Item::Text(t)) = held.last() {
                        self.size = t.len().max(1);
                    }
                }
                "endbfchar" => for p in held.chunks(2) {
                    if let [Item::Text(c), Item::Text(t)] = p {
                        self.unicode.insert(code(c), utf16(t));
                    }
                },
                "endbfrange" => for p in held.chunks(3) {
                    match p {
                        [Item::Text(a), Item::Text(b), Item::Text(t)] => {
                            let (a, b) = (code(a), code(b));
                            let mut units: Vec<u16> = t.chunks(2).map(|p| code(p) as u16).collect();
                            for c in a..=b.min(a + 0xffff) {
                                self.unicode.insert(c, String::from_utf16_lossy(&units));
                                if let Some(u) = units.last_mut() {
                                    *u = u.wrapping_add(1);
                                }
                            }
                        }
                        [Item::Text(a), _, Item::List(all)] => for (i, t) in all.iter().enumerate() {
                            if let Item::Text(t) = t {
                                self.unicode.insert(code(a) + i as u32, utf16(t));
                            }
                        },
                        _ => {}
                    }
                },
                _ => {}
            }
            held.clear();
        }
    }
}

impl Writer<'_> {
    fn font(&mut self, resources: &Item, name: &str) -> Rc<Font> {
        let at = self.pdf.of(resources, "Font").and_then(|f| if let Item::Dict(d) = f { d.get(name).cloned() } else { None }).unwrap_or(Item::Null);
        let key = format!("{at:?}");
        if let Some(f) = self.fonts.get(&key) {
            return f.clone();
        }
        let f = Rc::new(Font::new(self.pdf, &self.pdf.real(&at)));
        self.fonts.insert(key, f.clone());
        f
    }

    fn run(&mut self, content: &[u8], resources: &Item, start: Matrix, depth: usize) {
        const ONE: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let mut l = Lexer { s: content, i: 0 };
        let mut held: Vec<Item> = Vec::new();
        let (mut now, mut kept) = (start, vec![]);
        let (mut text, mut line) = (ONE, ONE);
        let (mut font, mut size, mut leading, mut apart, mut words, mut scale) = (Rc::new(Font { size: 1, usual: 500.0, ..Default::default() }), 1.0, 0.0, 0.0, 0.0, 1.0);
        while let Some(x) = l.next() {
            let Item::Word(w) = x else {
                held.push(x);
                continue;
            };
            let n = |i: usize| if let Some(Item::Number(n)) = held.get(i) { *n } else { 0.0 };
            let mut show: Vec<Item> = Vec::new();
            match w.as_str() {
                "q" => kept.push(now),
                "Q" => now = kept.pop().unwrap_or(now),
                "cm" => now = times([n(0), n(1), n(2), n(3), n(4), n(5)], now),
                "BT" => (text, line) = (ONE, ONE),
                "Tf" => {
                    if let Some(Item::Name(f)) = held.first() {
                        font = self.font(resources, f);
                    }
                    size = n(1);
                }
                "TL" => leading = n(0),
                "Tc" => apart = n(0),
                "Tw" => words = n(0),
                "Tz" => scale = n(0) / 100.0,
                "Td" | "TD" => {
                    if w == "TD" {
                        leading = -n(1);
                    }
                    line = times([1.0, 0.0, 0.0, 1.0, n(0), n(1)], line);
                    text = line;
                }
                "Tm" => {
                    line = [n(0), n(1), n(2), n(3), n(4), n(5)];
                    text = line;
                }
                "T*" | "'" | "\"" => {
                    if w == "\"" {
                        (words, apart) = (n(0), n(1));
                    }
                    line = times([1.0, 0.0, 0.0, 1.0, 0.0, -leading], line);
                    text = line;
                    show.extend(held.last().filter(|_| w != "T*").cloned());
                }
                "Tj" => show.extend(held.first().cloned()),
                "TJ" => if let Some(Item::List(all)) = held.first() { show = all.clone() },
                "Do" => {
                    let form = held.first().and_then(|n| if let Item::Name(n) = n { self.pdf.of(&self.pdf.of(resources, "XObject")?, n) } else { None });
                    if let Some(f) = form.filter(|f| depth < 8 && self.pdf.of(f, "Subtype") == Some(Item::Name("Form".into()))) {
                        let own = match self.pdf.of(&f, "Matrix") {
                            Some(Item::List(m)) if m.len() == 6 => std::array::from_fn(|i| if let Item::Number(n) = m[i] { n } else { 0.0 }),
                            _ => ONE,
                        };
                        let inner = self.pdf.of(&f, "Resources").unwrap_or_else(|| resources.clone());
                        self.run(&self.pdf.bytes(&f), &inner, times(own, now), depth + 1);
                    }
                }
                _ => {}
            }
            for s in show {
                match s {
                    Item::Number(k) => text = times([1.0, 0.0, 0.0, 1.0, -k / 1000.0 * size * scale, 0.0], text),
                    Item::Text(t) => {
                        let begin = times(text, now);
                        let (mut said, mut wide) = (String::new(), 0.0);
                        for c in t.chunks(font.size) {
                            let c = code(c);
                            let one = font.unicode.get(&c).cloned().unwrap_or_default();
                            wide += (font.widths.get(&c).copied().unwrap_or(font.usual) / 1000.0 * size + apart + if c == 32 && font.size == 1 { words } else { 0.0 }) * scale;
                            said += &one;
                        }
                        text = times([1.0, 0.0, 0.0, 1.0, wide, 0.0], text);
                        let end = times(text, now);
                        let height = size.abs() * (begin[2].hypot(begin[3]));
                        self.pieces.push(Piece { text: said, x: begin[4], end: end[4], y: begin[5], size: height });
                    }
                    _ => {}
                }
            }
            held.clear();
        }
    }
}

/// The pieces in the order in which they are written, with a space where there is room for one and a new line where the height changes.
fn lines(pieces: &[Piece], paragraph: &str) -> String {
    let mut out = String::new();
    let mut last: Option<&Piece> = None;
    for p in pieces.iter().filter(|p| !p.text.is_empty()) {
        if let Some(l) = last {
            let tall = l.size.max(p.size).max(1.0);
            let (down, gap) = ((l.y - p.y).abs(), p.x - l.end);
            if down > tall * 0.5 {
                // Further than a line from the one before, or to another column: it is another paragraph.
                out += if down > tall * 1.6 || p.y > l.y { paragraph } else { "" };
                out += "\r\n";
            } else if gap > tall * 0.22 && !out.ends_with(' ') && !p.text.starts_with(' ') || gap < -tall {
                out.push(' ');
            }
        }
        out += &p.text;
        last = Some(p);
    }
    if last.is_some() {
        out += paragraph;
        out += "\r\n";
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_comes_out_in_its_lines() {
        let content = "BT /F 10 Tf 50 700 Td (Hola) Tj 40 0 Td (mundo \\(1\\)) Tj 0 -12 Td [(Se) -20 (gunda) -600 (l\\355nea)] TJ 0 -40 Td <0102> Tj ET";
        let map = "1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfrange <01> <02> <00D1> endbfrange";
        let pdf = format!(
            "%PDF-1.4\n1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj\n2 0 obj <</Type /Pages /Kids [3 0 R] /Resources <</Font <</F 5 0 R>>>>>> endobj\n3 0 obj <</Type /Page /Contents 4 0 R>> endobj\n4 0 obj <</Length {}>> stream\n{content}\nendstream endobj\n5 0 obj <</Type /Font /Subtype /TrueType /ToUnicode 6 0 R>> endobj\n6 0 obj <</Length 7 0 R>> stream\n{map}\nendstream endobj\n",
            content.len()
        );
        let p = Pdf::read(pdf.as_bytes()).unwrap();
        assert_eq!((p.len(), p.text(0, "|").as_str()), (1, "Hola mundo (1)\r\nSegunda línea|\r\nÑÒ|\r\n"));
        assert!(Pdf::read(b"nothing").is_err());
    }

    fn sample(lines: &[(i64, i64, &str)]) -> Content {
        Content { pages: vec![(612, 792)], entries: lines.iter().map(|(x, y, t)| Entry { page: 1, text: t.to_string(), x: *x, y: *y, ignored: false }).collect() }
    }

    /// As TestComplete 15.86 takes them apart, writes them and compares them.
    #[test]
    fn the_texts_have_their_place() {
        let content = "BT /F 10 Tf 50.6 700 Td (Item) Tj 200 0 Td (Price) Tj -200 -20.5 Td (Pen) Tj 20 0 Td (cil) Tj 180 0 Td (0,50 \\200) Tj ET BT /F 10 Tf 300 710 Td (a/b) Tj ET";
        let pdf = format!(
            "%PDF-1.4\n1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj\n2 0 obj <</Type /Pages /Kids [3 0 R] /MediaBox [0 0 500 800] /Resources <</Font <</F 5 0 R>>>>>> endobj\n3 0 obj <</Type /Page /Contents 4 0 R>> endobj\n4 0 obj <</Length {}>> stream\n{content}\nendstream endobj\n5 0 obj <</Type /Font /Subtype /TrueType /FirstChar 32 /Widths [{}]>> endobj\n",
            content.len(), "600 ".repeat(200)
        );
        let c = Pdf::read(pdf.as_bytes()).unwrap().content();
        assert_eq!(c.text(), "a/b\nItem\nPrice\nPencil\n0,50 €");
        assert_eq!((c.pages[0], c.entries[1].x, c.entries[1].y, c.entries[3].y), ((500, 800), 50, 100, 120));
        assert!(c.stored().starts_with("\u{feff}{\"pages\":[{\"page\":1,\"width\":500,\"height\":800}],\"entries\":[{\"page\":1,\"text\":\"a\\/b\",\"x\":300,\"y\":90,\"ignored\":false}"));
        assert!(c.stored().contains("0,50 \\u20AC") && c.given().contains("{\"ignored\":false,\"page\":1,\"text\":\"0,50 €\",") && c.given().ends_with("],\"pages\":[{\"height\":800,\"page\":1,\"width\":500}]}"));
        assert_eq!(Content::read(&c.stored()), Some(c));
        assert!(Content::read("{}").is_none() && Content::read("<Root/>").is_none());
    }

    #[test]
    fn two_pdf_are_compared_by_their_texts() {
        let mut one = sample(&[(10, 10, "Title"), (10, 30, "Total"), (90, 30, "12"), (10, 50, "Today")]);
        assert!(one.differences(&sample(&[(11, 9, "Title"), (10, 30, "Total"), (90, 30, "12"), (10, 50, "Today")])).is_empty());
        let other = sample(&[(10, 10, "Title"), (10, 33, "Total"), (90, 30, "13"), (10, 50, "Tomorrow"), (10, 70, "More")]);
        assert_eq!(one.differences(&other).len(), 4);
        let more = sample(&[(10, 10, "Title"), (10, 30, "New"), (10, 50, "Total"), (90, 50, "12"), (10, 70, "Today")]);
        assert_eq!(one.differences(&more).iter().filter(|d| d.contains("is now in")).count(), 3);
        assert!(one.differences(&more)[0].contains("'New' was not there") || one.differences(&more)[1].contains("'New' was not there"));
        // What is ignored, with whatever there is there.
        one.entries[3].ignored = true;
        assert_eq!(one.differences(&other).len(), 3);
        assert_eq!(one.differences(&sample(&[(10, 10, "Title"), (10, 30, "Total"), (90, 30, "12")])), Vec::<String>::new());
        assert_eq!(one.renewed(&other).entries.iter().map(|e| (e.text.as_str(), e.ignored)).collect::<Vec<_>>(), [("Title", false), ("Total", false), ("13", false), ("Tomorrow", true), ("More", false)]);
        let mut two = other.clone();
        two.pages.push((612, 792));
        assert_eq!(one.differences(&two).len(), 1);
    }

    /// The text of a file, to look at it.
    #[test]
    #[ignore = "needs OPENGUITEST_PDF, a file"]
    fn a_real_one() {
        let p = Pdf::open(Path::new(&std::env::var("OPENGUITEST_PDF").unwrap())).unwrap();
        println!("{} pages", p.len());
        (0..p.len()).for_each(|i| println!("{}", p.text(i, " ¶")));
    }
}
