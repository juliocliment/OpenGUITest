//! `Win32API` and `DLL`: the functions of Windows, with their constants and their structures, and those of any other library, once the script says what they take and what
//! they give. Those of Windows are called from here, because many of them are about the program that calls them; the others are in a program of their own: see `library`.

use crate::host::{arg, text};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use crate::library::{Given, Library as Loaded, host};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use windows::Win32::Foundation::{GetLastError, SetLastError, WIN32_ERROR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{HSTRING, PCSTR};

/// What something is for a library. The letters are those of `win32.txt`.
#[derive(Clone)]
pub enum Kind {
    /// A whole number: how many bytes, and whether it has a sign.
    Int(usize, bool),
    /// Yes or no, in so many bytes.
    Bool(usize),
    Single,
    Double,
    Date,
    Pointer,
    /// A text that ends in zero, of two bytes for each letter or of one. When it is to be filled, there is room.
    Text { wide: bool, filled: bool },
    Struct(Rc<Layout>),
    Array(usize, Box<Kind>),
    Void,
}

pub struct Layout {
    pub name: String,
    pub size: usize,
    pub align: usize,
    pub fields: Vec<(String, Kind, usize)>,
    /// As it is in a library of 32 bits.
    pub narrow: OnceCell<Option<Rc<Layout>>>,
}

impl Kind {
    pub fn size(&self) -> (usize, usize) {
        let n = match self {
            Kind::Int(n, _) | Kind::Bool(n) => *n,
            Kind::Single => 4,
            Kind::Double | Kind::Date | Kind::Pointer | Kind::Text { .. } => 8,
            Kind::Struct(l) => return (l.size, l.align),
            Kind::Array(n, k) => return (k.size().0 * n, k.size().1),
            Kind::Void => return (0, 1),
        };
        (n, n)
    }
}

// ---- what Windows has ------------------------------------------------------------------------------

#[derive(Default)]
struct Known {
    constants: HashMap<String, &'static str>,
    functions: HashMap<String, &'static str>,
    structures: HashMap<String, &'static str>,
}

fn known() -> &'static Known {
    static ALL: OnceLock<Known> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Known::default();
        let mut part = 0;
        for l in openguitest_formats::members::WIN32.lines().skip(1) {
            match part {
                _ if l == "--" => part += 1,
                0 => {
                    let (name, value) = l.split_once('=').unwrap_or((l, "0"));
                    all.constants.insert(name.to_ascii_lowercase(), value);
                }
                1 => {
                    all.functions.insert(l.split(' ').next().unwrap_or(l).to_ascii_lowercase(), l);
                }
                _ => {
                    let mut parts = l.split(' ');
                    let name = parts.next().unwrap_or(l);
                    for n in parts.next().unwrap_or("").split('|').chain([name]).filter(|n| !n.is_empty()) {
                        all.structures.entry(n.to_ascii_lowercase()).or_insert(l);
                    }
                }
            }
        }
        all
    })
}

/// Whether a member of `Win32API` is only read.
pub fn is_constant(name: &str) -> bool {
    known().constants.contains_key(&name.to_ascii_lowercase())
}

pub fn has(name: &str) -> bool {
    let (k, name) = (known(), name.to_ascii_lowercase());
    k.constants.contains_key(&name) || k.functions.contains_key(&name) || k.structures.contains_key(&name)
}

fn structure(name: &str) -> Option<Rc<Layout>> {
    let own = DEFINED.with_borrow(|d| d.types.get(&name.to_ascii_lowercase()).cloned());
    if own.is_some() {
        return own;
    }
    let mut parts = known().structures.get(&name.to_ascii_lowercase())?.split(' ');
    let name = parts.next()?.to_string();
    let (_, size, align) = (parts.next()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let fields = parts.filter(|p| !p.is_empty()).map(|p| {
        let (name, rest) = p.split_once(':')?;
        let (kind, at) = rest.rsplit_once('@')?;
        Some((name.to_string(), kinds(kind)?.into_iter().next()?, at.parse().ok()?))
    }).collect::<Option<_>>()?;
    Some(Rc::new(Layout { name, size, align, fields, narrow: OnceCell::new() }))
}

/// Several kinds, one after another, as `win32.txt` writes them.
fn kinds(mut t: &str) -> Option<Vec<Kind>> {
    let mut out = Vec::new();
    while let Some(c) = t.chars().next() {
        t = &t[1..];
        out.push(match c {
            'b' => Kind::Int(1, true),
            'B' => Kind::Int(1, false),
            'h' => Kind::Int(2, true),
            'H' => Kind::Int(2, false),
            'i' => Kind::Int(4, true),
            'I' => Kind::Int(4, false),
            'l' => Kind::Int(8, true),
            'L' => Kind::Int(8, false),
            'f' => Kind::Single,
            'd' => Kind::Double,
            'o' => Kind::Bool(4),
            'z' => Kind::Bool(1),
            'p' | 'c' => Kind::Pointer,
            'w' | 'W' => Kind::Text { wide: true, filled: c == 'W' },
            's' | 'S' => Kind::Text { wide: false, filled: c == 'S' },
            'v' => Kind::Void,
            '{' => {
                let (name, rest) = t.split_once('}')?;
                t = rest;
                Kind::Struct(structure(name)?)
            }
            '[' => {
                let (n, rest) = t.split_once(']')?;
                let long = if rest.starts_with('{') { rest.find('}')? + 1 } else if rest.starts_with('[') { rest.len() } else { 1 };
                t = &rest[long..];
                Kind::Array(n.parse().ok()?, Box::new(kinds(&rest[..long])?.into_iter().next()?))
            }
            _ => return None,
        });
    }
    Some(out)
}

// ---- what a script defines -------------------------------------------------------------------------

/// A function of a library: how it is called there, what it takes and what it gives.
#[derive(Clone)]
struct Function {
    real: String,
    takes: Vec<Kind>,
    gives: Kind,
}

#[derive(Default)]
struct Defined {
    types: HashMap<String, Rc<Layout>>,
    libraries: HashMap<String, HashMap<String, Function>>,
}

thread_local! {
    static DEFINED: RefCell<Defined> = RefCell::default();
    static FAILED: Cell<u32> = const { Cell::new(0) };
    static FIRST: Cell<bool> = const { Cell::new(false) };
    static LONGEST: Cell<i64> = const { Cell::new(1024) };
    static CLEARED: Cell<bool> = const { Cell::new(true) };
}

/// `vt_i4` and the like.
pub const TYPES: [(&str, i64); 22] = [
    ("vt_i2", 2), ("vt_i4", 3), ("vt_r4", 4), ("vt_r8", 5), ("vt_date", 7), ("vt_bstr", 8), ("vt_bool", 11), ("vt_b4", 11), ("vt_variant", 12), ("vt_i1", 16), ("vt_ui1", 17), ("vt_ui2", 18), ("vt_ui4", 19),
    ("vt_i8", 20), ("vt_ui8", 21), ("vt_int", 22), ("vt_uint", 23), ("vt_void", 24), ("vt_ptr", 26), ("vt_lpstr", 30), ("vt_lpwstr", 31), ("vt_b1", 100),
];

fn kind_of(v: &Value) -> Res<Kind> {
    if v.is_text() {
        return structure(&v.text()).map(Kind::Struct).ok_or_else(|| Flow::Error(format!("the type '{}' is not defined", v.text())));
    }
    Ok(match v.to_int()? {
        2 => Kind::Int(2, true),
        3 | 22 => Kind::Int(4, true),
        4 => Kind::Single,
        5 => Kind::Double,
        7 => Kind::Date,
        11 => Kind::Bool(4),
        16 => Kind::Int(1, true),
        17 => Kind::Int(1, false),
        18 => Kind::Int(2, false),
        19 | 23 => Kind::Int(4, false),
        20 => Kind::Int(8, true),
        21 => Kind::Int(8, false),
        24 => Kind::Void,
        26 => Kind::Pointer,
        30 => Kind::Text { wide: false, filled: true },
        31 => Kind::Text { wide: true, filled: true },
        100 => Kind::Bool(1),
        8 => return fail("vt_bstr is not implemented"),
        12 => return fail("vt_variant is not implemented"),
        n => return fail(format!("the type {n} is not known")),
    })
}

// ---- the memory ------------------------------------------------------------------------------------

/// Where a structure or a text is. It does not move while somebody has it.
pub struct Memory {
    /// How a library knows it.
    pub id: u64,
    /// In eights, so that everything is where a library expects it.
    data: RefCell<Vec<u64>>,
    pub size: usize,
    /// What it is, and how many there are; a text is only its bytes.
    pub of: Option<(Rc<Layout>, usize)>,
    /// The texts and the structures that its pointers go to.
    pub texts: RefCell<HashMap<usize, Vec<u8>>>,
    pub links: RefCell<HashMap<usize, (Rc<Memory>, usize)>>,
}

impl Drop for Memory {
    fn drop(&mut self) {
        crate::library::leave(self.id);
    }
}

impl Memory {
    pub fn new(size: usize, of: Option<(Rc<Layout>, usize)>) -> Rc<Memory> {
        static LAST: AtomicU64 = AtomicU64::new(1);
        Rc::new(Memory { id: LAST.fetch_add(1, Ordering::Relaxed), data: RefCell::new(vec![0; size.div_ceil(8).max(1)]), size, of, texts: RefCell::default(), links: RefCell::default() })
    }

    /// A text of its own in one of its pointers.
    pub fn keep_text(&self, at: usize, bytes: Vec<u8>) {
        self.links.borrow_mut().remove(&at);
        self.write(at, &(bytes.as_ptr() as usize).to_le_bytes());
        self.texts.borrow_mut().insert(at, bytes);
    }

    /// A number in the place of a pointer, that may come with only four bytes.
    pub fn write_wide(&self, at: usize, bytes: &[u8]) {
        let mut all = [0; 8];
        all[..bytes.len().min(8)].copy_from_slice(&bytes[..bytes.len().min(8)]);
        self.write(at, &all);
    }

    fn start(&self) -> *mut u8 {
        self.data.borrow_mut().as_mut_ptr().cast()
    }

    fn read<const N: usize>(&self, at: usize) -> [u8; N] {
        assert!(at + N <= self.size);
        // SAFETY: it is inside, and a library writes in it only while it is called.
        unsafe { self.start().add(at).cast::<[u8; N]>().read_unaligned() }
    }

    pub fn write(&self, at: usize, bytes: &[u8]) {
        assert!(at + bytes.len() <= self.size);
        // SAFETY: the same.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.start().add(at), bytes.len()) }
    }

    pub fn all(&self, at: usize, size: usize) -> Vec<u8> {
        (at..at + size).map(|i| self.read::<1>(i)[0]).collect()
    }
}

/// The bytes of a text with its zero, and at least so many letters of room.
fn bytes_of(t: &str, wide: bool, room: usize) -> Vec<u8> {
    let mut out = if wide { t.encode_utf16().flat_map(u16::to_le_bytes).collect() } else { crate::aq::encoded(t, crate::aq::ANSI) };
    let one = if wide { 2 } else { 1 };
    let long = (out.len() + one).max(room * one);
    out.resize(long, 0);
    out
}

fn text_of(bytes: &[u8], wide: bool) -> String {
    if wide {
        String::from_utf16_lossy(&bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>())
    } else {
        crate::aq::from_ansi(bytes.split(|b| *b == 0).next().unwrap_or_default())
    }
}

/// The text that a function has somewhere.
fn text_at(p: usize, wide: bool) -> Value {
    Value::str(text_of(&host::text_at(p, wide), wide))
}

/// A structure, or one that is inside of another.
struct Record {
    of: Rc<Layout>,
    memory: Rc<Memory>,
    at: usize,
    /// How many there are, when they were asked for together.
    count: usize,
}

fn get(memory: &Rc<Memory>, kind: &Kind, at: usize) -> Value {
    match kind {
        Kind::Int(1, s) => Value::Int(if *s { i64::from(memory.read::<1>(at)[0] as i8) } else { memory.read::<1>(at)[0].into() }),
        Kind::Int(2, s) => Value::Int(if *s { i16::from_le_bytes(memory.read(at)).into() } else { u16::from_le_bytes(memory.read(at)).into() }),
        Kind::Int(4, s) => Value::Int(if *s { i32::from_le_bytes(memory.read(at)).into() } else { u32::from_le_bytes(memory.read(at)).into() }),
        Kind::Int(..) | Kind::Pointer => Value::Int(i64::from_le_bytes(memory.read(at))),
        Kind::Bool(n) => Value::Bool(memory.all(at, *n).iter().any(|b| *b != 0)),
        Kind::Single => Value::Float(f32::from_le_bytes(memory.read(at)).into()),
        Kind::Double => Value::Float(f64::from_le_bytes(memory.read(at))),
        Kind::Date => Value::Date(f64::from_le_bytes(memory.read(at))),
        Kind::Text { wide, .. } => text_at(usize::from_le_bytes(memory.read(at)), *wide),
        Kind::Struct(l) => Value::obj(Record { of: l.clone(), memory: memory.clone(), at, count: 1 }),
        // Letters.
        Kind::Array(n, k) if matches!(**k, Kind::Int(2, false) | Kind::Int(1, true)) => {
            let wide = k.size().0 == 2;
            Value::str(text_of(&memory.all(at, n * k.size().0), wide))
        }
        Kind::Array(n, k) => Value::List(Rc::new((0..*n).map(|i| get(memory, k, at + i * k.size().0)).collect())),
        Kind::Void => Value::Empty,
    }
}

fn put(memory: &Rc<Memory>, kind: &Kind, at: usize, v: &Value) -> Res<()> {
    match kind {
        Kind::Int(n, _) => memory.write(at, &whole(v)?.to_le_bytes()[..*n]),
        Kind::Bool(n) => memory.write(at, &i64::from(v.truthy()?).to_le_bytes()[..*n]),
        Kind::Single => memory.write(at, &(v.to_float()? as f32).to_le_bytes()),
        Kind::Double | Kind::Date => memory.write(at, &v.to_float()?.to_le_bytes()),
        Kind::Text { wide, .. } if v.is_text() => {
            memory.keep_text(at, bytes_of(&v.text(), *wide, 0));
        }
        Kind::Text { .. } | Kind::Pointer => {
            memory.write(at, &pointer(v)?.to_le_bytes());
            memory.texts.borrow_mut().remove(&at);
            // Its place goes with it, that is another one in the library.
            let link = place(v);
            if let Some(link) = link { memory.links.borrow_mut().insert(at, link) } else { memory.links.borrow_mut().remove(&at) };
        }
        Kind::Struct(l) => match v {
            Value::Obj(o) if let Some(r) = o.as_any().downcast_ref::<Record>() && Rc::ptr_eq(&r.of, l) => {
                memory.write(at, &r.memory.all(r.at, l.size));
                // And its texts and what it says where it is.
                let inside = |k: &usize| (r.at..r.at + l.size).contains(k);
                let texts: Vec<_> = r.memory.texts.borrow().iter().filter(|t| inside(t.0)).map(|(k, t)| (k - r.at + at, t.clone())).collect();
                let links: Vec<_> = r.memory.links.borrow().iter().filter(|t| inside(t.0)).map(|(k, t)| (k - r.at + at, t.clone())).collect();
                for m in [at..at + l.size] {
                    memory.texts.borrow_mut().retain(|k, _| !m.contains(k));
                    memory.links.borrow_mut().retain(|k, _| !m.contains(k));
                }
                texts.into_iter().for_each(|(k, t)| memory.keep_text(k, t));
                memory.links.borrow_mut().extend(links);
            }
            _ => return fail(format!("it has to be a {}", l.name)),
        },
        Kind::Array(n, k) if matches!(**k, Kind::Int(2, false) | Kind::Int(1, true)) && v.is_text() => {
            let mut bytes = bytes_of(&v.text(), k.size().0 == 2, *n);
            let long = n * k.size().0;
            // The last letter is always the zero.
            bytes.truncate(long);
            bytes[long - k.size().0..].fill(0);
            memory.write(at, &bytes);
        }
        Kind::Array(n, k) => match v {
            Value::List(l) if l.len() <= *n => l.iter().enumerate().try_for_each(|(i, v)| put(memory, k, at + i * k.size().0, v))?,
            _ => return fail(format!("it has to be a list of {n} or less")),
        },
        Kind::Void => {}
    }
    Ok(())
}

fn whole(v: &Value) -> Res<i64> {
    match v { Value::Empty | Value::Null => Ok(0), v => v.to_int() }
}

/// The block of a structure or of a text with room, and its place in it.
fn place(v: &Value) -> Option<(Rc<Memory>, usize)> {
    let Value::Obj(o) = v else { return None };
    let record = o.as_any().downcast_ref::<Record>().map(|r| (r.memory.clone(), r.at));
    record.or_else(|| o.as_any().downcast_ref::<Letters>().map(|l| (l.memory.clone(), 0)))
}

/// Where something is: a structure, a text with room or a number that already says it.
fn pointer(v: &Value) -> Res<usize> {
    match v {
        Value::Obj(o) => {
            if let Some(r) = o.as_any().downcast_ref::<Record>() { Ok(r.memory.start() as usize + r.at) } else if let Some(r) = o.as_any().downcast_ref::<Letters>() { Ok(r.memory.start() as usize) } else { fail(format!("{} cannot be given to a library", o.describe())) }
        }
        v => whole(v).map(|n| n as usize),
    }
}

impl Object for Record {
    fn describe(&self) -> String {
        self.of.name.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn has(&self, name: &str) -> bool {
        self.of.fields.iter().any(|f| f.0.eq_ignore_ascii_case(name))
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        if let Some((_, kind, at)) = self.of.fields.iter().find(|f| f.0.eq_ignore_ascii_case(name)) {
            let v = get(&self.memory, kind, self.at + at);
            return match (v, a.first()) {
                (Value::List(l), Some(i)) => usize::try_from(i.to_int()?).ok().and_then(|i| l.get(i).cloned()).ok_or_else(|| Flow::Error("List index out of bounds".into())),
                (v, _) => Ok(v),
            };
        }
        match name.to_ascii_lowercase().as_str() {
            "count" => Ok(Value::Int(self.count as i64)),
            "item" => {
                let i = arg(a, 0).to_int()?;
                match usize::try_from(i).ok().filter(|i| *i < self.count) {
                    Some(i) => Ok(Value::obj(Record { of: self.of.clone(), memory: self.memory.clone(), at: self.at + i * self.of.size, count: 1 })),
                    None => fail(format!("List index out of bounds ({i})")),
                }
            }
            _ => fail(format!("Undeclared identifier: {name}")),
        }
    }
    fn assign(&self, _rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        let Some((_, kind, at)) = self.of.fields.iter().find(|f| f.0.eq_ignore_ascii_case(name)) else { return fail(format!("Undeclared identifier: {name}")) };
        match (kind, a.first()) {
            (Kind::Array(n, k), Some(i)) => match usize::try_from(i.to_int()?).ok().filter(|i| i < n) {
                Some(i) => put(&self.memory, k, self.at + at + i * k.size().0, &value),
                None => fail("List index out of bounds"),
            },
            _ => put(&self.memory, kind, self.at + at, &value),
        }
    }
}

/// `DLL.New('LPWSTR', 256)`: room for a text.
struct Letters {
    memory: Rc<Memory>,
    wide: bool,
    count: usize,
}

impl Letters {
    fn one(&self) -> usize {
        if self.wide { 2 } else { 1 }
    }

    fn place(&self, a: &[Value]) -> Res<usize> {
        let i = arg(a, 0).to_int()?;
        usize::try_from(i).ok().filter(|i| *i < self.count).ok_or_else(|| Flow::Error(format!("List index out of bounds ({i})")))
    }
}

impl Object for Letters {
    fn describe(&self) -> String {
        if self.wide { "LPWSTR" } else { "LPSTR" }.into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "text" => Ok(Value::str(text_of(&self.memory.all(0, self.memory.size), self.wide))),
            "count" => Ok(Value::Int(self.count as i64)),
            "item" => {
                let i = self.place(a)? * self.one();
                Ok(Value::str(text_of(&self.memory.all(i, self.one()), self.wide)))
            }
            _ => fail(format!("Undeclared identifier: {name}")),
        }
    }
    fn assign(&self, _rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        match name.to_ascii_lowercase().as_str() {
            "text" => {
                let mut bytes = bytes_of(&value.text(), self.wide, self.count);
                bytes.truncate(self.count * self.one());
                self.memory.write(0, &bytes);
            }
            "item" => {
                let bytes = bytes_of(&value.text(), self.wide, 1);
                self.memory.write(self.place(a)? * self.one(), &bytes[..self.one()]);
            }
            _ => return fail(format!("Undeclared identifier: {name}")),
        }
        Ok(())
    }
}

// ---- calling ---------------------------------------------------------------------------------------

use host::MOST;

/// How what a function gives is asked for.
fn wanted(gives: &Kind) -> u8 {
    match gives { Kind::Single => host::SINGLE, Kind::Double | Kind::Date => host::DOUBLE, Kind::Text { wide, .. } => if *wide { host::WIDE } else { host::NARROW }, Kind::Void => host::NOTHING, _ => host::INTEGER }
}

/// One of Windows, from here.
fn call(at: *const c_void, takes: &[Kind], gives: &Kind, args: &[Value]) -> Res<Value> {
    if args.len() != takes.len() {
        return fail(" Wrong number of parameters or invalid property assignment");
    }
    if takes.len() > MOST {
        return fail(format!("a function with more than {MOST} parameters is not implemented"));
    }
    let (mut v, mut decimals, mut texts) = ([0u64; MOST], [false; 4], Vec::new());
    for (i, (kind, given)) in takes.iter().zip(args).enumerate() {
        v[i] = match kind {
            Kind::Int(..) => whole(given)? as u64,
            Kind::Bool(_) => (!given.is_empty() && given.truthy()?).into(),
            Kind::Single | Kind::Double | Kind::Date => {
                if let Some(d) = decimals.get_mut(i) {
                    *d = true;
                }
                let n = if given.is_empty() { 0.0 } else { given.to_float()? };
                if matches!(kind, Kind::Single) { (n as f32).to_bits().into() } else { n.to_bits() }
            }
            // A variable without anything in it, where a text is to be written, is room for it.
            Kind::Text { .. } | Kind::Pointer if given.is_text() || matches!((kind, given), (Kind::Text { filled: true, .. }, Value::Empty)) => {
                let (wide, filled) = if let Kind::Text { wide, filled } = kind { (*wide, *filled) } else { (true, true) };
                // One that is to be filled has room for any text of Windows, whatever its length says.
                let bytes = bytes_of(&given.text(), wide, if filled { 32768.max(LONGEST.get().clamp(0, 1 << 24) as usize) } else { 0 });
                // In eights, that is how the long ones are looked at.
                let mut kept = vec![0u64; bytes.len().div_ceil(8) + 1];
                // SAFETY: it has at least that room.
                unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), kept.as_mut_ptr().cast(), bytes.len()) };
                texts.push(kept);
                texts.last().unwrap().as_ptr() as u64
            }
            Kind::Text { .. } | Kind::Pointer => pointer(given)? as u64,
            Kind::Struct(l) => match given {
                Value::Obj(o) if let Some(r) = o.as_any().downcast_ref::<Record>() && r.of.name == l.name => {
                    // The small ones go as a number, and of the others only their place.
                    if [1, 2, 4, 8].contains(&l.size) { r.memory.all(r.at, l.size).iter().rev().fold(0, |n, b| n << 8 | u64::from(*b)) } else { pointer(given)? as u64 }
                }
                _ => return fail(format!("it has to be a {}", l.name)),
            },
            Kind::Array(..) | Kind::Void => return fail("a parameter cannot be of that type"),
        };
    }
    // SAFETY: the script, or the table of Windows, says what it takes.
    // In real pixels, as the places of the controls are said.
    let (got, decimal) = crate::screen::real(|| unsafe {
        SetLastError(WIN32_ERROR(FAILED.get()));
        let out = host::enter(at, &v, decimals, wanted(gives));
        FAILED.set(GetLastError().0);
        out
    });
    let said = if let Kind::Text { wide, .. } = gives { host::text_at(got as usize, *wide) } else { vec![] };
    // What it gives may be inside of what was given to it.
    drop(texts);
    Ok(given_back(gives, got, decimal, &said))
}

fn given_back(gives: &Kind, got: u64, decimal: f64, said: &[u8]) -> Value {
    match gives {
        Kind::Int(1, s) => Value::Int(if *s { (got as i8).into() } else { (got as u8).into() }),
        Kind::Int(2, s) => Value::Int(if *s { (got as i16).into() } else { (got as u16).into() }),
        Kind::Int(4, s) => Value::Int(if *s { (got as i32).into() } else { (got as u32).into() }),
        Kind::Int(..) | Kind::Pointer => Value::Int(got as i64),
        Kind::Bool(1) => Value::Bool(got as u8 != 0),
        Kind::Bool(_) => Value::Bool(got as u32 != 0),
        Kind::Single | Kind::Double => Value::Float(decimal),
        Kind::Date => Value::Date(decimal),
        Kind::Text { wide, .. } => Value::str(text_of(said, *wide)),
        Kind::Struct(_) | Kind::Array(..) | Kind::Void => Value::Empty,
    }
}

/// One of a library, that is in another program.
fn call_there(rt: &Runtime, library: &Loaded, name: &str, at: u64, of: &Function, args: &[Value]) -> Res<Value> {
    if args.len() != of.takes.len() {
        return fail(" Wrong number of parameters or invalid property assignment");
    }
    if of.takes.len() > MOST {
        return fail(format!("a function with more than {MOST} parameters is not implemented"));
    }
    let number = |v: &Value| if v.is_empty() { Ok(0.0) } else { v.to_float() };
    let mut given = vec![];
    for (kind, v) in of.takes.iter().zip(args) {
        given.push(match kind {
            Kind::Int(n, _) => Given::Number(whole(v)? as u64, if *n == 8 { 8 } else { 4 }, false),
            Kind::Bool(_) => Given::Number((!v.is_empty() && v.truthy()?).into(), 4, false),
            Kind::Single => Given::Number((number(v)? as f32).to_bits().into(), 4, true),
            Kind::Double | Kind::Date => Given::Number(number(v)?.to_bits(), 8, true),
            Kind::Text { .. } | Kind::Pointer if v.is_text() || matches!((kind, v), (Kind::Text { .. }, Value::Empty)) => {
                let wide = !matches!(kind, Kind::Text { wide: false, .. });
                let bytes = bytes_of(&v.text(), wide, 0);
                Given::Text(bytes, 65536.max(2 * LONGEST.get().clamp(0, 1 << 24) as usize))
            }
            Kind::Text { .. } | Kind::Pointer => match place(v) {
                Some((m, at)) => Given::Place(m, at),
                None => Given::Pointer(pointer(v)? as u64),
            },
            Kind::Struct(l) => match v {
                Value::Obj(o) if let Some(r) = o.as_any().downcast_ref::<Record>() && r.of.name == l.name => Given::Whole(r.memory.clone(), r.at, r.of.clone()),
                _ => return fail(format!("it has to be a {}", l.name)),
            },
            Kind::Array(..) | Kind::Void => return fail("a parameter cannot be of that type"),
        });
    }
    let (got, decimal, said, failed) = library.call(rt, name, at, wanted(&of.gives), FAILED.get(), &given)?;
    FAILED.set(failed);
    // A place of a library of 32 bits is half as long: what comes with it is nothing.
    let got = if library.narrow && matches!(of.gives, Kind::Pointer) { got & 0xffff_ffff } else { got };
    Ok(given_back(&of.gives, got, decimal, &said))
}

fn load(path: &str) -> Result<windows::Win32::Foundation::HMODULE, windows::core::Error> {
    // It stays: what a script keeps of it has to be there.
    unsafe { LoadLibraryW(&HSTRING::from(path)) }
}

fn found(library: windows::Win32::Foundation::HMODULE, name: &str) -> Option<*const c_void> {
    let name = std::ffi::CString::new(name).ok()?;
    unsafe { GetProcAddress(library, PCSTR(name.as_ptr().cast())) }.map(|f| f as *const c_void)
}

/// They would end this program, or the session, with the tests half done.
const REFUSED: [&str; 7] = ["exitprocess", "exitthread", "exitwindowsex", "initiatesystemshutdown", "initiatesystemshutdownex", "fatalexit", "fatalappexit"];

/// `Win32API.…`
pub fn win32(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
    let low = name.to_ascii_lowercase();
    let all = known();
    if let Some(v) = all.constants.get(&low) {
        return Ok(v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).map_or_else(|| Value::Int(v.parse().unwrap_or(0)), Value::str));
    }
    if REFUSED.contains(&low.as_str()) {
        return fail(format!("Win32API.{name} is not called: it would end the run with the tests half done"));
    }
    // Between a function and the next one this program uses many others.
    match low.as_str() {
        "getlasterror" if a.is_empty() => return Ok(Value::Int(FAILED.get().into())),
        "setlasterror" if a.len() == 1 => {
            FAILED.set(whole(&a[0])? as u32);
            return Ok(Value::Empty);
        }
        _ => {}
    }
    if let Some(l) = all.functions.get(&low) {
        let parts: Vec<&str> = l.split(' ').collect();
        let [own, library, ending, kind] = parts[..] else { return fail(format!("Win32API.{name} is not known")) };
        let Some(mut takes) = kinds(kind).filter(|k| !k.is_empty()) else { return fail(format!("Win32API.{name} is not implemented")) };
        let gives = takes.remove(0);
        let at = load(&format!("{library}.dll")).ok().and_then(|l| found(l, &format!("{own}{ending}"))).ok_or_else(|| Flow::Error(format!("this Windows does not have {own}")))?;
        crate::app::finish(rt);
        return call(at, &takes, &gives, a).map_err(|e| if let Flow::Error(m) = e && !m.starts_with(' ') { Flow::Error(format!("{own}\r\n{m}")) } else { fail::<()>(" Wrong number of parameters or invalid property assignment").unwrap_err() });
    }
    match structure(name) {
        Some(l) => Ok(new(l, 1)),
        None => fail(format!("Undeclared identifier: {name}")),
    }
}

fn new(l: Rc<Layout>, count: usize) -> Value {
    Value::obj(Record { memory: Memory::new(l.size * count, Some((l.clone(), count))), of: l, at: 0, count })
}

/// `DLL.DefineDLL('user32')`: where its functions are said.
struct Definition(String);

/// `DLL.Load('user32.dll')`.
struct Library {
    name: String,
    of: Loaded,
}

struct Options;

impl Object for Options {
    fn describe(&self) -> String {
        "DLL.Options".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "stringparametermaxlength" => Ok(Value::Int(LONGEST.get())),
            "clearsettingsbeforeeachrun" => Ok(Value::Bool(CLEARED.get())),
            _ => fail(format!("Undeclared identifier: {name}")),
        }
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        match name.to_ascii_lowercase().as_str() {
            "stringparametermaxlength" => LONGEST.set(value.to_int()?),
            "clearsettingsbeforeeachrun" => CLEARED.set(value.truthy()?),
            _ => return fail(format!("Undeclared identifier: {name}")),
        }
        Ok(())
    }
}

impl Object for Definition {
    fn describe(&self) -> String {
        format!("definition of {}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let key = |i: usize| text(a, i).to_ascii_lowercase();
        let own = |f: Function, name: String| DEFINED.with_borrow_mut(|d| d.libraries.entry(self.0.to_ascii_lowercase()).or_default().insert(name, f));
        match name.to_ascii_lowercase().as_str() {
            "dllnickname" => return Ok(Value::str(&self.0)),
            // The last one is what it gives.
            "defineproc" => {
                let mut takes = a.get(1..).unwrap_or(&[]).iter().map(kind_of).collect::<Res<Vec<_>>>()?;
                let gives = takes.pop().ok_or_else(|| Flow::Error("DefineProc: what it gives is missing".into()))?;
                if matches!(gives, Kind::Struct(_)) {
                    return fail("a function that gives a structure is not implemented");
                }
                own(Function { real: text(a, 0), takes, gives }, key(0));
            }
            "definealias" => {
                let of = DEFINED.with_borrow(|d| d.libraries.get(&self.0.to_ascii_lowercase()).and_then(|l| l.get(&key(1)).cloned()));
                own(of.ok_or_else(|| Flow::Error(format!("the function '{}' is not defined", text(a, 1))))?, key(0));
            }
            _ => return fail(format!("Undeclared identifier: {name}")),
        }
        Ok(Value::Empty)
    }
}

impl Object for Library {
    fn describe(&self) -> String {
        self.name.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let of = DEFINED.with_borrow(|d| d.libraries.get(&self.name.to_ascii_lowercase()).and_then(|l| l.get(&name.to_ascii_lowercase()).cloned()));
        let none = || Flow::Error(format!("Undeclared identifier: {name}"));
        let of = of.ok_or_else(none)?;
        crate::app::finish(rt);
        let at = self.of.find(rt, &of.real)?.ok_or_else(none)?;
        call_there(rt, &self.of, name, at, &of, a)
    }
}

/// `DLL.…`
pub fn dll(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    let define = |from: usize, pack: usize| -> Res<Value> {
        let (mut fields, mut size, mut align) = (vec![], 0usize, 1);
        for pair in a.get(from..).unwrap_or(&[]).chunks(2) {
            let [kind, name] = pair else { return fail("each field needs its type and its name") };
            let kind = kind_of(kind)?;
            if matches!(kind, Kind::Void) {
                return fail("a field cannot be of that type");
            }
            let (own, needs) = (kind.size().0, kind.size().1.min(pack));
            size = size.next_multiple_of(needs);
            fields.push((name.text(), kind, size));
            (size, align) = (size + own, align.max(needs));
        }
        let layout = Layout { name: text(a, 0), size: size.next_multiple_of(align), align, fields, narrow: OnceCell::new() };
        DEFINED.with_borrow_mut(|d| d.types.insert(text(a, 0).to_ascii_lowercase(), Rc::new(layout)));
        Ok(Value::Empty)
    };
    Some(match low {
        "options" => Ok(Value::obj(Options)),
        "definedll" => {
            DEFINED.with_borrow_mut(|d| d.libraries.entry(text(a, 0).to_ascii_lowercase()).or_default().len());
            Ok(Value::obj(Definition(text(a, 0))))
        }
        "definetype" => define(1, 8),
        "definetypewithalignment" => arg(a, 1).to_int().and_then(|n| if [1, 2, 4, 8].contains(&n) { define(2, n as usize) } else { fail("the alignment has to be 1, 2, 4 or 8") }),
        // Of a library that is in both, as those of Windows, which one is loaded.
        "defineenvironment" | "defineenvironmentbydll" => if low == "defineenvironment" { crate::library::environment(a) } else { crate::library::environment_of(rt, a) }.map(|n| {
            FIRST.set(n);
            Value::Empty
        }),
        "load" => {
            let path = text(a, 0);
            let nick = a.get(1).filter(|n| !n.is_empty()).map(Value::text).unwrap_or_else(|| std::path::Path::new(&path).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned()));
            // One of the project is said as any other file; one of Windows, only by its name.
            let own = if path.contains(['\\', '/']) { crate::host::readable(rt, &path).to_string_lossy().into_owned() } else { path.clone() };
            Loaded::load(rt, &own, FIRST.get()).map(|of| Value::obj(Library { name: nick, of }))
        }
        "new" => (|| {
            let (name, count) = (text(a, 0), a.get(1).filter(|n| !n.is_empty()).map_or(Ok(1), Value::to_int)?);
            let Some(count) = usize::try_from(count).ok().filter(|n| (1..=1 << 24).contains(n)) else { return fail(format!("DLL.New: {count} is not how many there can be")) };
            match name.to_ascii_uppercase().as_str() {
                n @ ("LPWSTR" | "LPSTR") => {
                    let wide = n == "LPWSTR";
                    // One more, always zero, whatever is written in it.
                    Ok(Value::obj(Letters { memory: Memory::new((count + 1) * if wide { 2 } else { 1 }, None), wide, count }))
                }
                _ => structure(&name).filter(|l| l.size.saturating_mul(count) <= 1 << 28).map(|l| new(l, count)).ok_or_else(|| Flow::Error(format!("the type '{name}' is not defined"))),
            }
        })(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_windows_has_is_understood() {
        let k = known();
        assert!(k.constants.len() > 5500 && k.functions.len() > 900 && k.structures.len() > 1000, "{} {} {}", k.constants.len(), k.functions.len(), k.structures.len());
        for l in k.functions.values() {
            assert!(kinds(l.rsplit(' ').next().unwrap()).is_some_and(|k| (1..=MOST).contains(&k.len())), "{l}");
        }
        for n in k.structures.keys() {
            let l = structure(n).unwrap_or_else(|| panic!("{n}"));
            assert!(l.fields.iter().all(|(_, k, at)| at + k.size().0 <= l.size), "{n}");
        }
        assert!(k.constants.values().all(|v| v.starts_with('"') || v.parse::<i64>().is_ok()));
    }

    /// The sizes that Windows gives them.
    #[test]
    fn structures_measure_what_those_of_windows() {
        use windows::Win32::{Foundation as f, UI::WindowsAndMessaging as w};
        for (name, size) in [("tagPOINT", size_of::<f::POINT>()), ("TRect", size_of::<f::RECT>()), ("GUITHREADINFO", size_of::<w::GUITHREADINFO>()), ("WNDCLASS", size_of::<w::WNDCLASSW>()), ("TMenuItemInfo", size_of::<w::MENUITEMINFOW>()), ("MSG", size_of::<w::MSG>())] {
            assert_eq!(structure(name).map(|l| l.size), Some(size), "{name}");
        }
    }

    extern "system" fn mixed(a: f64, b: i32, c: f32, d: f64, e: i64) -> f64 {
        a + f64::from(b) * 10.0 + f64::from(c) * 100.0 + d * 1000.0 + e as f64 * 10000.0
    }

    extern "system" fn single(a: i32, b: f32) -> f32 {
        a as f32 + b
    }

    #[test]
    fn decimals_go_where_they_have_to() {
        let v = |a: &[f64]| a.iter().map(|n| Value::Float(*n)).collect::<Vec<_>>();
        let done = call(mixed as *const c_void, &kinds("difdl").unwrap(), &Kind::Double, &v(&[1.5, 2.0, 0.5, 3.0, 4.0]));
        assert!(matches!(done, Ok(Value::Float(43071.5))));
        assert!(matches!(call(single as *const c_void, &kinds("if").unwrap(), &Kind::Single, &v(&[2.0, 0.25])), Ok(Value::Float(2.25))));
    }
}
