//! Text of a PDF, page by page, and what the scripts ask for it: `PDF.ConvertToText`, and the classes of PDFBox that reach through `JavaClasses`.
//! Two documents made in the same way give the same text: it is for comparing them, and for looking for something in them.

use crate::host::readable;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::{Cell, RefCell};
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
        own.extend(d.iter().filter(|(k, _)| *k == "Resources" || *k == "Contents").map(|(k, v)| (k.clone(), v.clone())));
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

    /// Text of a page, from 0. `paragraph`, what goes after each one, besides its new line.
    pub fn text(&self, page: usize, paragraph: &str) -> String {
        let Some(p) = self.pages.get(page) else { return String::new() };
        let page = Item::Dict(p.clone());
        let content = match self.of(&page, "Contents") {
            Some(Item::List(l)) => l.iter().flat_map(|c| [self.bytes(&self.real(c)), vec![b'\n']].concat()).collect(),
            Some(c) => self.bytes(&c),
            None => vec![],
        };
        let mut w = Writer { pdf: self, fonts: HashMap::new(), pieces: vec![] };
        w.run(&content, &self.of(&page, "Resources").unwrap_or(Item::Null), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0);
        lines(&w.pieces, paragraph)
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

struct Document(Rc<Pdf>);

impl Object for Document {
    fn describe(&self) -> String {
        "documento PDF".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "getnumberofpages" => Ok(Value::Int(self.0.len() as i64)),
            "close" => Ok(Value::Empty),
            _ => fail(format!("'{name}' is not implemented for a PDF document")),
        }
    }
}

/// `PDFTextStripper`.
#[derive(Default)]
struct Stripper {
    from: Cell<i64>,
    to: Cell<Option<i64>>,
    paragraph: RefCell<String>,
}

impl Object for Stripper {
    fn describe(&self) -> String {
        "text of a PDF".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let first = a.first().cloned().unwrap_or(Value::Empty);
        match name.to_ascii_lowercase().as_str() {
            "setstartpage" => self.from.set(first.to_int()?),
            "setendpage" => self.to.set(Some(first.to_int()?)),
            "setparagraphend" => *self.paragraph.borrow_mut() = first.text(),
            // The order is always that of the document.
            "setsortbyposition" => {}
            // The variants of a method carry a number: `getText_2`.
            n if n == "gettext" || n.starts_with("gettext_") => {
                let Value::Obj(o) = &first else { return fail("getText needs a document") };
                let d = o.as_any().downcast_ref::<Document>().ok_or_else(|| Flow::Error("getText needs a document".into()))?;
                let (from, to) = (self.from.get().max(1), self.to.get().unwrap_or(i64::MAX).min(d.0.len() as i64));
                return Ok(Value::str((from..=to).map(|p| d.0.text(p as usize - 1, &self.paragraph.borrow())).collect::<String>()));
            }
            _ => return fail(format!("'{name}' is not implemented for PDFTextStripper")),
        }
        Ok(Value::Empty)
    }
}

/// `JavaClasses.org_apache_pdfbox_…`: a package, or one of its classes.
struct Class(String);

impl Object for Class {
    fn describe(&self) -> String {
        format!("JavaClasses.{}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        if self.0.ends_with(".PDDocument") && low.starts_with("load") {
            let path = readable(rt, &a.first().cloned().unwrap_or(Value::Empty).text());
            return Pdf::open(&path).map(|p| Value::obj(Document(Rc::new(p)))).map_err(Flow::Error);
        }
        if self.0.ends_with(".PDFTextStripper") && low.starts_with("newinstance") {
            return Ok(Value::obj(Stripper::default()));
        }
        match name {
            "PDDocument" | "PDFTextStripper" => Ok(Value::obj(Class(format!("{}.{name}", self.0)))),
            _ => fail(format!("JavaClasses.{}.{name} is not implemented: of Java, only the text of a PDF is read, with PDFBox", self.0)),
        }
    }
}

/// `JavaClasses.<package>`.
pub fn java(name: &str) -> Res<Value> {
    if name.to_ascii_lowercase().starts_with("org_apache_pdfbox") {
        return Ok(Value::obj(Class(name.into())));
    }
    fail(format!("JavaClasses.{name} is not implemented: of Java, only the text of a PDF is read, with PDFBox"))
}

/// `PDF.ConvertToText(file)`.
pub fn convert(rt: &Runtime, file: &str) -> Res<Value> {
    let pdf = Pdf::open(&readable(rt, file)).map_err(Flow::Error)?;
    Ok(Value::str((0..pdf.len()).map(|p| pdf.text(p, "")).collect::<String>()))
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

    /// The text of a file, to look at it.
    #[test]
    #[ignore = "needs OPENGUITEST_PDF, a file"]
    fn a_real_one() {
        let p = Pdf::open(Path::new(&std::env::var("OPENGUITEST_PDF").unwrap())).unwrap();
        println!("{} pages", p.len());
        (0..p.len()).for_each(|i| println!("{}", p.text(i, " ¶")));
    }
}
