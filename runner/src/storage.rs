//! `Storages`: values that are kept in an INI file, in one of XML, in a binary one or in the registry of Windows, in sections one inside of another. The files are those of
//! TestComplete, byte by byte: what one writes the other reads.

use crate::aq::{encoded, from_ansi};
use crate::host::{arg, readable, text, writable};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PWSTR};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Ini,
    Xml,
    Binary,
}

#[derive(Default)]
struct Section {
    name: String,
    options: Vec<(String, Value)>,
    sections: Vec<Rc<RefCell<Section>>>,
}

type Shared = Rc<RefCell<Section>>;

/// A section of a file, or all of it.
struct Kept {
    kind: Kind,
    path: String,
    root: Shared,
    own: Shared,
}

/// As a number of the language of Windows: with a comma.
fn written(v: &Value) -> String {
    match v {
        Value::Float(f) => crate::value::Value::Float(*f).text().replace('.', ","),
        v => v.text(),
    }
}

/// A text as a value of the kind of another one: in an INI file only that says what it is.
fn typed(text: &str, like: &Value) -> Value {
    // The comma is of the decimals: `1,234` is not a thousand.
    let number = || Some(text).filter(|t| !t.split_once(',').is_some_and(|(_, after)| after.contains('.'))).and_then(crate::value::parse_float).or_else(|| openguitest_formats::objects::decimal(text).filter(|n| !n.is_finite()));
    match like {
        // Half a number goes to the even one.
        Value::Int(_) => number().filter(|n| n.is_finite()).map_or(like.clone(), |n| Value::Int(n.round_ties_even() as i64)),
        Value::Float(_) => number().map_or(like.clone(), Value::Float),
        Value::Bool(_) => match text.trim().to_lowercase().as_str() {
            "y" | "yes" | "true" | "1" | "-1" => Value::Bool(true),
            "n" | "no" | "false" | "0" => Value::Bool(false),
            _ => like.clone(),
        },
        Value::Date(_) => crate::dates::parse(text).map_or(like.clone(), Value::Date),
        _ => Value::str(text),
    }
}

impl Section {
    fn new(name: &str) -> Shared {
        Rc::new(RefCell::new(Section { name: name.into(), ..Default::default() }))
    }

    fn option(&self, name: &str) -> Option<usize> {
        self.options.iter().position(|o| o.0.eq_ignore_ascii_case(name))
    }

    fn put(&mut self, name: &str, v: Value) {
        match self.option(name) {
            Some(i) => self.options[i].1 = v,
            None => self.options.push((name.into(), v)),
        }
    }

    fn inside(&self, name: &str) -> Option<Shared> {
        self.sections.iter().find(|s| s.borrow().name.eq_ignore_ascii_case(name)).cloned()
    }

    fn enter(own: &Shared, name: &str) -> Shared {
        let found = own.borrow().inside(name);
        found.unwrap_or_else(|| {
            let new = Section::new(name);
            own.borrow_mut().sections.push(new.clone());
            new
        })
    }
}

fn read_ini(bytes: &[u8]) -> Shared {
    let root = Section::new("Root");
    let mut now: Option<Shared> = None;
    for line in from_ansi(bytes).lines() {
        if let Some(name) = line.trim().strip_prefix('[').and_then(|l| l.split(']').next()) {
            now = Some(if name.eq_ignore_ascii_case("Root") { root.clone() } else { name.split('.').fold(root.clone(), |at, n| Section::enter(&at, n)) });
        } else if let (Some(s), Some((k, v))) = (&now, line.split_once('=').filter(|_| !line.trim_start().starts_with(';'))) {
            s.borrow_mut().put(k, Value::str(v));
        }
    }
    root
}

fn write_ini(root: &Shared) -> Vec<u8> {
    fn one(s: &Section, name: &str, out: &mut String) {
        // A line between one and the next.
        *out += &format!("{}[{name}]\r\n", if out.is_empty() { "" } else { "\r\n" });
        s.options.iter().for_each(|(k, v)| *out += &format!("{k}={}\r\n", if let Value::Bool(b) = v { if *b { "Y" } else { "N" }.into() } else { written(v) }));
    }
    fn walk(s: &Section, at: &str, out: &mut String) {
        for i in &s.sections {
            let i = i.borrow();
            let name = if at.is_empty() { i.name.clone() } else { format!("{at}.{}", i.name) };
            one(&i, &name, out);
            walk(&i, &name, out);
        }
    }
    let (mut out, root) = (String::new(), root.borrow());
    walk(&root, "", &mut out);
    if !root.options.is_empty() {
        one(&root, "Root", &mut out);
    }
    encoded(&out, crate::aq::ANSI)
}

const VARIANTS: [(&str, u32); 6] = [("varOleStr", 8), ("varInteger", 3), ("varBoolean", 11), ("varDouble", 5), ("varDate", 7), ("varInt64", 20)];

fn variant(v: &Value) -> (&'static str, u32) {
    VARIANTS[match v { Value::Int(n) if i32::try_from(*n).is_ok() => 1, Value::Int(_) => 5, Value::Bool(_) => 2, Value::Float(_) => 3, Value::Date(_) => 4, _ => 0 }]
}

fn read_xml(bytes: &[u8]) -> Option<Shared> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_lowercase();
    let text = if head.contains("iso-8859-1") { from_ansi(bytes) } else { String::from_utf8(bytes.to_vec()).ok()? };
    let doc = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    fn walk(n: roxmltree::Node) -> Shared {
        let s = Section::new(n.tag_name().name());
        for c in n.children().filter(roxmltree::Node::is_element) {
            let (name, value) = (c.tag_name().name(), c.text().unwrap_or(""));
            match c.attribute("VarType") {
                Some(kind) => {
                    let like = match kind { "varOleStr" | "varString" => Value::Empty, "varBoolean" => Value::Bool(false), "varDouble" | "varSingle" | "varCurrency" => Value::Float(0.0), "varDate" => Value::Date(0.0), _ => Value::Int(0) };
                    s.borrow_mut().put(name, typed(value, &like));
                }
                None => {
                    let inner = walk(c);
                    s.borrow_mut().sections.push(inner);
                }
            }
        }
        s
    }
    Some(walk(doc.root_element()))
}

fn write_xml(root: &Shared) -> Vec<u8> {
    fn walk(s: &Section, deep: usize, out: &mut String) {
        let space = "  ".repeat(deep);
        *out += &format!("{space}<{}>\r\n", s.name);
        for (k, v) in &s.options {
            let value = if let Value::Bool(b) = v { if *b { "-1" } else { "0" }.into() } else { written(v) };
            *out += &format!("{space}  <{k} VarType=\"{}\"><![CDATA[{}]]></{k}>\r\n", variant(v).0, value.replace("]]>", "]]]]><![CDATA[>"));
        }
        s.sections.iter().for_each(|i| walk(&i.borrow(), deep + 1, out));
        *out += &format!("{space}</{}>\r\n", s.name);
    }
    let mut out = String::new();
    walk(&root.borrow(), 1, &mut out);
    // What does not fit there is written in another way, that says so.
    let fits = out.chars().all(|c| u32::from(c) < 0x100);
    let head = |e: &str| format!("<?xml version = \"1.0\" encoding=\"{e}\"?>\r\n");
    if fits { encoded(&(head("ISO-8859-1") + &out), crate::aq::ANSI) } else { (head("UTF-8") + &out).into_bytes() }
}

/// How each file begins.
const MARK: u32 = 123_456;

fn write_binary(root: &Shared) -> Vec<u8> {
    fn text(t: &str, out: &mut Vec<u8>) {
        let bytes = encoded(t, crate::aq::ANSI);
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
    }
    fn walk(s: &Section, name: &str, out: &mut Vec<u8>) {
        text(name, out);
        out.extend((s.options.len() as u32).to_le_bytes());
        for (k, v) in &s.options {
            text(k, out);
            out.extend(variant(v).1.to_le_bytes());
            match v {
                Value::Int(n) => if let Ok(n) = i32::try_from(*n) { out.extend(n.to_le_bytes()) } else { out.extend(n.to_le_bytes()) },
                Value::Bool(b) => out.push(u8::from(*b)),
                Value::Float(f) | Value::Date(f) => out.extend(f.to_le_bytes()),
                v => text(&v.text(), out),
            }
        }
        out.extend((s.sections.len() as u32).to_le_bytes());
        for i in &s.sections {
            let i = i.borrow();
            walk(&i, &i.name, out);
        }
    }
    let mut out = MARK.to_le_bytes().to_vec();
    walk(&root.borrow(), "", &mut out);
    out
}

fn read_binary(bytes: &[u8]) -> Option<Shared> {
    struct All<'a>(&'a [u8]);
    impl All<'_> {
        fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
            let (one, rest) = self.0.split_first_chunk::<N>()?;
            self.0 = rest;
            Some(*one)
        }
        fn number(&mut self) -> Option<u32> {
            self.take::<4>().map(u32::from_le_bytes)
        }
        fn text(&mut self) -> Option<String> {
            let n = self.number()? as usize;
            let (one, rest) = self.0.split_at_checked(n)?;
            self.0 = rest;
            Some(from_ansi(one))
        }
        fn section(&mut self, deep: usize) -> Option<Shared> {
            let s = Section::new(&self.text()?);
            for _ in 0..self.number()? {
                let name = self.text()?;
                let v = match self.number()? {
                    3 => Value::Int(i32::from_le_bytes(self.take()?).into()),
                    20 => Value::Int(i64::from_le_bytes(self.take()?)),
                    11 => Value::Bool(self.take::<1>()?[0] != 0),
                    5 => Value::Float(f64::from_le_bytes(self.take()?)),
                    7 => Value::Date(f64::from_le_bytes(self.take()?)),
                    8 => Value::str(self.text()?),
                    _ => return None,
                };
                s.borrow_mut().put(&name, v);
            }
            for _ in 0..self.number()? {
                let inner = if deep < 200 { self.section(deep + 1)? } else { return None };
                s.borrow_mut().sections.push(inner);
            }
            Some(s)
        }
    }
    let mut all = All(bytes);
    (all.number()? == MARK).then(|| all.section(0)).flatten()
}

fn save(kind: Kind, root: &Shared, rt: &Runtime, path: &str) -> Res<Value> {
    let data = match kind { Kind::Ini => write_ini(root), Kind::Xml => write_xml(root), Kind::Binary => write_binary(root) };
    let done = writable(rt, path).ok().filter(|_| !path.is_empty()).is_some_and(|f| std::fs::write(f, data).is_ok());
    if done { Ok(Value::Empty) } else { fail(format!("An error occurred while creating the \"{path}\" file")) }
}

fn lines(all: impl Iterator<Item = String>) -> Value {
    Value::str(all.map(|n| n + "\r\n").collect::<String>())
}

fn place(n: &Value, count: usize) -> Res<usize> {
    let n = n.to_int()?;
    usize::try_from(n).ok().filter(|i| *i < count).ok_or_else(|| Flow::Error(format!("The index is out of bounds ({n}).")))
}

impl Object for Kept {
    fn describe(&self) -> String {
        format!("storage {}", self.path)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let named = text(a, 0);
        // In XML each name is a tag.
        let tag = |n: &str| {
            let right = n.starts_with(|c: char| c.is_alphabetic() || c == '_') && n.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
            if self.kind == Kind::Xml && !right { fail("Incorrect tag name. A tag name can include only letters, digits, hyphens, underscores and periods.") } else { Ok(()) }
        };
        let of = |s: Shared| Value::obj(Kept { kind: self.kind, path: self.path.clone(), root: self.root.clone(), own: s });
        let read = |v: &Value, like: &Value| match v {
            // One of an INI file is a text until it is said what it is for.
            v if self.kind == Kind::Ini => typed(&if let Value::Bool(b) = v { if *b { "Y" } else { "N" }.into() } else { written(v) }, like),
            v => v.clone(),
        };
        // What is given is kept as a value of a file.
        let plain = |v: Value| if matches!(v, Value::Obj(_) | Value::List(_) | Value::Empty | Value::Null) { Value::str(v.text()) } else { v };
        let (options, sections) = (self.own.borrow().options.len(), self.own.borrow().sections.len());
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(&self.own.borrow().name),
            "optioncount" => Value::Int(options as i64),
            "sectioncount" => Value::Int(sections as i64),
            "optionexists" => Value::Bool(self.own.borrow().option(&named).is_some()),
            "subsectionexists" => Value::Bool(self.own.borrow().inside(&named).is_some()),
            "getoption" => {
                let own = self.own.borrow();
                own.option(&named).map_or_else(|| arg(a, 1), |i| read(&own.options[i].1, &arg(a, 1)))
            }
            "getoptionbyindex" => {
                let v = self.own.borrow().options[place(&arg(a, 0), options)?].1.clone();
                // By its number, a text does not make one of what is not.
                if arg(a, 1).is_text() { v } else { read(&v, &arg(a, 1)) }
            }
            "getoptionname" => Value::str(&self.own.borrow().options[place(&arg(a, 0), options)?].0),
            "getoptionnames" => lines(self.own.borrow().options.iter().map(|o| o.0.clone())),
            "getsectionname" => Value::str(&self.own.borrow().sections[place(&arg(a, 0), sections)?].borrow().name),
            "getsectionnames" => lines(self.own.borrow().sections.iter().map(|s| s.borrow().name.clone())),
            "getsubsection" => {
                tag(&named)?;
                of(Section::enter(&self.own, &named))
            }
            "getsubsectionbyindex" => of(self.own.borrow().sections[place(&arg(a, 0), sections)?].clone()),
            "setoption" => {
                tag(&named)?;
                self.own.borrow_mut().put(&named, plain(arg(a, 1)));
                Value::Empty
            }
            "setoptionbyindex" => {
                let i = place(&arg(a, 0), options)?;
                self.own.borrow_mut().options[i].1 = plain(arg(a, 1));
                Value::Empty
            }
            "removeoption" => {
                self.own.borrow_mut().options.retain(|o| !o.0.eq_ignore_ascii_case(&named));
                Value::Empty
            }
            "removeoptionbyindex" => {
                let i = place(&arg(a, 0), options)?;
                self.own.borrow_mut().options.remove(i);
                Value::Empty
            }
            "deletesubsection" => {
                self.own.borrow_mut().sections.retain(|s| !s.borrow().name.eq_ignore_ascii_case(&named));
                Value::Empty
            }
            "deletesubsectionbyindex" => {
                let i = place(&arg(a, 0), sections)?;
                self.own.borrow_mut().sections.remove(i);
                Value::Empty
            }
            "clear" => {
                let mut own = self.own.borrow_mut();
                own.options.clear();
                own.sections.clear();
                Value::Empty
            }
            "save" => save(self.kind, &self.root, rt, &self.path)?,
            "saveas" => save(self.kind, &self.root, rt, &named)?,
            _ => return fail(format!("a storage has no '{name}'")),
        })
    }
}

// ---- the registry ---------------------------------------------------------------------------------

/// A key of the registry. Everything is done there at once.
struct Registry {
    root: HKEY,
    path: String,
    /// 64 bits: a program of 32, as TestComplete usually is, has some keys of its own.
    wide: bool,
    locked: bool,
}

/// The roots, with the numbers that Windows gives them.
pub const ROOTS: [(&str, i64); 5] = [("HKEY_CLASSES_ROOT", 0x8000_0000), ("HKEY_CURRENT_USER", 0x8000_0001), ("HKEY_LOCAL_MACHINE", 0x8000_0002), ("HKEY_USERS", 0x8000_0003), ("HKEY_CURRENT_CONFIG", 0x8000_0005)];

struct Open(HKEY);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: it is open, and nobody else closes it.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl Registry {
    fn view(&self) -> REG_SAM_FLAGS {
        if self.wide { KEY_WOW64_64KEY } else { KEY_WOW64_32KEY }
    }

    fn open(&self) -> Option<Open> {
        let mut key = HKEY::default();
        (unsafe { RegOpenKeyExW(self.root, &HSTRING::from(&self.path), None, KEY_READ | self.view(), &mut key) } == ERROR_SUCCESS).then_some(Open(key))
    }

    fn make(&self) -> Option<Open> {
        let mut key = HKEY::default();
        let made = !self.locked && unsafe { RegCreateKeyExW(self.root, &HSTRING::from(&self.path), None, None, REG_OPTION_NON_VOLATILE, KEY_READ | KEY_WRITE | self.view(), None, &mut key, None) } == ERROR_SUCCESS;
        made.then_some(Open(key))
    }

    fn names(&self, sections: bool) -> Vec<String> {
        let Some(key) = self.open() else { return vec![] };
        let mut out = Vec::new();
        loop {
            let mut name = vec![0u16; 16384];
            let mut long = name.len() as u32;
            let at = PWSTR(name.as_mut_ptr());
            let done = unsafe { if sections { RegEnumKeyExW(key.0, out.len() as u32, Some(at), &mut long, None, None, None, None) } else { RegEnumValueW(key.0, out.len() as u32, Some(at), &mut long, None, None, None, None) } };
            if done != ERROR_SUCCESS {
                return out;
            }
            out.push(String::from_utf16_lossy(&name[..long as usize]));
        }
    }

    fn value(&self, name: &str, like: &Value) -> Option<Value> {
        let key = self.open()?;
        let (name, mut kind, mut size) = (HSTRING::from(name), REG_VALUE_TYPE::default(), 0);
        let ask = |kind: &mut REG_VALUE_TYPE, data: Option<*mut u8>, size: &mut u32| unsafe { RegQueryValueExW(key.0, &name, None, Some(kind), data, Some(size)) } == ERROR_SUCCESS;
        if !ask(&mut kind, None, &mut size) {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if !ask(&mut kind, Some(data.as_mut_ptr()), &mut size) {
            return None;
        }
        data.truncate(size as usize);
        Some(match kind {
            REG_DWORD => Value::Int(i32::from_le_bytes(data.try_into().ok()?).into()),
            REG_QWORD => Value::Int(i64::from_le_bytes(data.try_into().ok()?)),
            REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ => {
                let units: Vec<u16> = data.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
                Value::str(String::from_utf16_lossy(&units).trim_end_matches('\0').replace('\0', "\r\n"))
            }
            // Numbers with decimals and dates are only their bytes: what is asked for says it.
            _ => match (like, <[u8; 8]>::try_from(data)) {
                (Value::Float(_), Ok(b)) => Value::Float(f64::from_le_bytes(b)),
                (Value::Date(_), Ok(b)) => Value::Date(f64::from_le_bytes(b)),
                _ => like.clone(),
            },
        })
    }

    fn put(&self, name: &str, v: &Value) -> bool {
        let Some(key) = self.make() else { return false };
        let (kind, data) = match v {
            Value::Int(n) if i32::try_from(*n).is_ok() => (REG_DWORD, (*n as i32).to_le_bytes().to_vec()),
            Value::Int(n) => (REG_QWORD, n.to_le_bytes().to_vec()),
            Value::Bool(b) => (REG_DWORD, u32::from(*b).to_le_bytes().to_vec()),
            Value::Float(f) | Value::Date(f) => (REG_BINARY, f.to_le_bytes().to_vec()),
            v => (REG_SZ, v.text().encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()),
        };
        unsafe { RegSetValueExW(key.0, &HSTRING::from(name), None, kind, Some(&data)) == ERROR_SUCCESS }
    }

    fn inside(&self, name: &str) -> Registry {
        Registry { root: self.root, path: format!("{}\\{name}", self.path), wide: self.wide, locked: self.locked }
    }

    /// Only below the key of the script: with an empty name it would be all of it.
    fn delete(&self, name: &str) {
        if let Some(key) = self.make().filter(|_| !name.is_empty()) {
            let _ = unsafe { RegDeleteTreeW(key.0, &HSTRING::from(name)) };
        }
    }

    fn remove(&self, name: &str) {
        if let Some(key) = self.make() {
            let _ = unsafe { RegDeleteValueW(key.0, &HSTRING::from(name)) };
        }
    }
}

impl Object for Registry {
    fn describe(&self) -> String {
        format!("registry {}", self.path)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let named = text(a, 0);
        let nth = |sections: bool| {
            let mut all = self.names(sections);
            place(&arg(a, 0), all.len()).map(|i| all.swap_remove(i))
        };
        let put = |name: &str| if self.put(name, &arg(a, 1)) { Ok(Value::Empty) } else { fail(format!("Failed to set data for '{name}'")) };
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(&self.path),
            "optioncount" => Value::Int(self.names(false).len() as i64),
            "sectioncount" => Value::Int(self.names(true).len() as i64),
            "optionexists" => Value::Bool(self.names(false).iter().any(|n| n.eq_ignore_ascii_case(&named))),
            "subsectionexists" => Value::Bool(self.names(true).iter().any(|n| n.eq_ignore_ascii_case(&named))),
            "getoption" => self.value(&named, &arg(a, 1)).unwrap_or_else(|| arg(a, 1)),
            "getoptionbyindex" => self.value(&nth(false)?, &arg(a, 1)).unwrap_or_else(|| arg(a, 1)),
            "getoptionname" => Value::str(nth(false)?),
            "getoptionnames" => lines(self.names(false).into_iter()),
            "getsectionname" => Value::str(nth(true)?),
            "getsectionnames" => lines(self.names(true).into_iter()),
            "getsubsection" => Value::obj(self.inside(&named)),
            "getsubsectionbyindex" => Value::obj(self.inside(&nth(true)?)),
            "setoption" => put(&named)?,
            "setoptionbyindex" => put(&nth(false)?)?,
            "removeoption" => {
                self.remove(&named);
                Value::Empty
            }
            "removeoptionbyindex" => {
                self.remove(&nth(false)?);
                Value::Empty
            }
            "deletesubsection" => {
                self.delete(&named);
                Value::Empty
            }
            "deletesubsectionbyindex" => {
                self.delete(&nth(true)?);
                Value::Empty
            }
            "clear" => {
                self.names(true).iter().for_each(|n| self.delete(n));
                self.names(false).iter().for_each(|n| self.remove(n));
                Value::Empty
            }
            _ => return fail(format!("a storage of the registry has no '{name}'")),
        })
    }
}

/// `Storages.…`
pub fn storages(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    let path = text(a, 0);
    let file = |kind: Kind| -> Res<Value> {
        let from = readable(rt, &path);
        let wrong = || Flow::Error(format!("Unable to open the  file \"{path}\" because its format is not supported or it holds wrong data."));
        let new = || Section::new(if kind == Kind::Xml { "XMLStorage" } else { "Root" });
        let root = match std::fs::read(&from) {
            Ok(b) if !b.is_empty() => match kind { Kind::Ini => Some(read_ini(&b)), Kind::Xml => read_xml(&b), Kind::Binary => read_binary(&b) }.ok_or_else(wrong)?,
            _ => new(),
        };
        Ok(Value::obj(Kept { kind, path: path.clone(), own: root.clone(), root }))
    };
    Some(match low {
        "ini" => file(Kind::Ini),
        "xml" => file(Kind::Xml),
        "binary" => file(Kind::Binary),
        "registry" => (|| {
            let number = |i: usize, other: i64| a.get(i).filter(|v| !v.is_empty()).map_or(Ok(other), Value::to_int);
            let (root, wide) = (number(1, ROOTS[1].1)? & 0xffff_ffff, number(2, 0)? == 1);
            let Some((name, _)) = ROOTS.iter().find(|r| r.1 == root) else { return fail("that root of the registry is not known") };
            let locked = a.get(3).filter(|v| !v.is_empty()).map_or(Ok(false), Value::truthy)? || rt.config.settings.away.files.is_some();
            // Windows gives them as places, with their sign.
            let r = Registry { root: HKEY(root as i32 as isize as *mut _), path: path.clone(), wide, locked };
            let there = if locked { r.open() } else { r.make() };
            if there.is_none() {
                return fail(format!("Unable to open the  registry key {name}\\{path}{}.\r\nPerhaps, it does not exist.", if locked { " in read-only mode" } else { "" }));
            }
            Ok(Value::obj(r))
        })(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decimal_is_not_taken_for_thousands() {
        for n in [1.234, 12.345, 123.456, -1.234, 1234.5, 0.0465307291666667, 1e20, 1.5] {
            let text = written(&Value::Float(n));
            assert!(matches!(typed(&text, &Value::Float(0.0)), Value::Float(back) if (back - n).abs() <= 1e-14 * n.abs()), "{n}: {text}");
        }
        // What is not written so is not a number: the value that is given for when there is none.
        assert!(matches!(typed("1,234.5", &Value::Float(7.0)), Value::Float(7.0)));
    }

    #[test]
    fn a_file_goes_and_comes_back() {
        let root = Section::new("XMLStorage");
        for (k, v) in [("s", Value::str("ñ ]]> x")), ("i", Value::Int(-7)), ("l", Value::Int(5_000_000_000)), ("b", Value::Bool(true)), ("f", Value::Float(1.5)), ("t", Value::Float(1.234)), ("n", Value::Float(-f64::NAN)), ("e", Value::Float(f64::NEG_INFINITY)), ("d", Value::Date(43832.0))] {
            root.borrow_mut().put(k, v);
        }
        Section::enter(&Section::enter(&root, "One"), "Two").borrow_mut().put("deep", Value::Int(1));
        for back in [read_xml(&write_xml(&root)).unwrap(), read_binary(&write_binary(&root)).unwrap()] {
            let back = back.borrow();
            assert!(back.options.iter().zip(&root.borrow().options).all(|(a, b)| a.0 == b.0 && std::mem::discriminant(&a.1) == std::mem::discriminant(&b.1) && a.1.text() == b.1.text()), "{:?}", back.options);
            assert_eq!(back.inside("one").unwrap().borrow().inside("two").unwrap().borrow().options.len(), 1);
        }
        assert!(read_binary(&write_binary(&root)[..40]).is_none() && read_binary(b"none").is_none() && read_xml(b"<a>").is_none());
        // As TestComplete 15.86 wrote them.
        let one = Section::new("");
        one.borrow_mut().put("b", Value::Bool(true));
        one.borrow_mut().put("s", Value::str("ñ€"));
        assert_eq!(write_binary(&one), [&[0x40, 0xe2, 1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, b'b', 0x0b, 0, 0, 0, 1, 1, 0, 0, 0, b's', 8, 0, 0, 0, 2, 0, 0, 0, 0xf1, 0x80][..], &[0; 4]].concat());
    }
}
