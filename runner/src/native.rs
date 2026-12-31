//! `Win32API` and `DLL`: the functions of Windows, with their constants and their structures, and those of any other library, once the script says what they take and what
//! they give. Those of Windows are called from here, because many of them are about the program that calls them; the others are in a program of their own: see `library`.

use crate::host::{arg, text};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use crate::library::{Given, Library as Loaded, One, Went, as_variant, host};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use windows::Win32::Foundation::{GetLastError, SetLastError, WIN32_ERROR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{HSTRING, PCSTR};

/// What something is for a library. The letters are those of `win32.txt`.
#[derive(Clone)]
pub enum Kind {
    /// A whole number: how many bytes, and whether it has a sign.
    Int(usize, bool),
    /// Yes or no, in so many bytes, and the number that yes is.
    Bool(usize, i64),
    Single,
    Double,
    Date,
    Pointer,
    /// A text that ends in zero, of two bytes for each letter or of one. When it is to be filled, there is room.
    Text { wide: bool, filled: bool },
    Struct(Rc<Layout>),
    Array(usize, Box<Kind>),
    /// A number with four decimals.
    Currency,
    /// A text of OLE.
    Ole,
    Variant,
    /// Where one of the others is.
    Reference(Box<Kind>),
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
            Kind::Int(n, _) | Kind::Bool(n, _) => *n,
            Kind::Single => 4,
            Kind::Double | Kind::Date | Kind::Pointer | Kind::Text { .. } | Kind::Currency | Kind::Ole | Kind::Reference(_) => 8,
            Kind::Variant => return (24, 8),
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
            'o' => Kind::Bool(4, 1),
            'z' => Kind::Bool(1, 1),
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
    /// By the number that `DefineType` gives, from `OWN_TYPES`.
    numbers: Vec<Rc<Layout>>,
    libraries: HashMap<String, HashMap<String, Function>>,
}

thread_local! {
    static DEFINED: RefCell<Defined> = RefCell::default();
    static FAILED: Cell<u32> = const { Cell::new(0) };
    static FIRST: Cell<bool> = const { Cell::new(false) };
    static LONGEST: Cell<i64> = const { Cell::new(1024) };
    static CLEARED: Cell<bool> = const { Cell::new(true) };
}

/// `vt_i4` and the like. Those that Windows does not have, from 100, are only known here.
pub const TYPES: [(&str, i64); 30] = [
    ("vt_i2", 2), ("vt_i4", 3), ("vt_r4", 4), ("vt_r8", 5), ("vt_date", 7), ("vt_bstr", 8), ("vt_bool", 11), ("vt_b4", 11), ("vt_variant", 12), ("vt_i1", 16), ("vt_ui1", 17), ("vt_ui2", 18), ("vt_ui4", 19),
    ("vt_i8", 20), ("vt_ui8", 21), ("vt_int", 22), ("vt_uint", 23), ("vt_void", 24), ("vt_ptr", 26), ("vt_lpstr", 30), ("vt_lpwstr", 31), ("vt_b1", 100),
    ("vt_empty", 0), ("vt_cy", 6), ("vt_dispatch", 9), ("vt_error", 10), ("vt_hresult", 25), ("vt_clsid", 72), ("vt_b2", 101), ("vt_byref", BY_REFERENCE),
];
const BY_REFERENCE: i64 = 0x4000;
const OWN_TYPES: i64 = 0x400;

fn kind_of(v: &Value) -> Res<Kind> {
    if v.is_text() {
        return structure(&v.text()).map(Kind::Struct).ok_or_else(|| Flow::Error(format!("the type '{}' is not defined", v.text())));
    }
    Ok(match v.to_int()? {
        n if n >= OWN_TYPES && n & BY_REFERENCE != 0 => match kind_of(&Value::Int(n & !BY_REFERENCE))? {
            // Without anything, or with something that may be anywhere: only a place.
            Kind::Void | Kind::Pointer => Kind::Pointer,
            Kind::Reference(_) | Kind::Text { .. } => return fail("vt_byref with vt_ptr or with a text is not implemented"),
            k => Kind::Reference(Box::new(k)),
        },
        n if n >= OWN_TYPES => Kind::Struct(DEFINED.with_borrow(|d| d.numbers.get((n - OWN_TYPES) as usize).cloned()).ok_or_else(|| Flow::Error(format!("the type {n} is not known")))?),
        0 | 24 => Kind::Void,
        6 => Kind::Currency,
        8 => Kind::Ole,
        12 => Kind::Variant,
        2 => Kind::Int(2, true),
        3 | 10 | 22 => Kind::Int(4, true),
        4 => Kind::Single,
        5 => Kind::Double,
        7 => Kind::Date,
        11 => Kind::Bool(4, -1),
        16 => Kind::Int(1, true),
        17 => Kind::Int(1, false),
        18 => Kind::Int(2, false),
        19 | 23 => Kind::Int(4, false),
        20 => Kind::Int(8, true),
        21 => Kind::Int(8, false),
        26 => Kind::Pointer,
        30 => Kind::Text { wide: false, filled: true },
        31 => Kind::Text { wide: true, filled: true },
        100 => Kind::Bool(1, -1),
        101 => Kind::Bool(2, -1),
        9 => return fail("vt_dispatch is not implemented: an object cannot go to the program where the libraries are"),
        25 => return fail("vt_hresult cannot be used: it is vt_ui4"),
        72 => return fail("vt_clsid is not implemented"),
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
        Kind::Int(..) | Kind::Pointer | Kind::Reference(_) => Value::Int(i64::from_le_bytes(memory.read(at))),
        Kind::Currency => Value::Float(i64::from_le_bytes(memory.read(at)) as f64 / 10_000.0),
        Kind::Bool(n, _) => Value::Bool(memory.all(at, *n).iter().any(|b| *b != 0)),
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
        // They are never a part of a structure: see `define`.
        Kind::Void | Kind::Ole | Kind::Variant => Value::Empty,
    }
}

fn put(memory: &Rc<Memory>, kind: &Kind, at: usize, v: &Value) -> Res<()> {
    match kind {
        Kind::Int(n, _) => memory.write(at, &whole(v)?.to_le_bytes()[..*n]),
        Kind::Bool(n, yes) => memory.write(at, &(i64::from(v.truthy()?) * yes).to_le_bytes()[..*n]),
        Kind::Currency => memory.write(at, &currency(v)?.to_le_bytes()),
        Kind::Single => memory.write(at, &(v.to_float()? as f32).to_le_bytes()),
        Kind::Double | Kind::Date => memory.write(at, &v.to_float()?.to_le_bytes()),
        Kind::Text { wide, .. } if v.is_text() => {
            memory.keep_text(at, bytes_of(&v.text(), *wide, 0));
        }
        Kind::Text { .. } | Kind::Pointer | Kind::Reference(_) => {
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
        Kind::Void | Kind::Ole | Kind::Variant => {}
    }
    Ok(())
}

fn whole(v: &Value) -> Res<i64> {
    match v { Value::Empty | Value::Null => Ok(0), v => v.to_int() }
}

fn currency(v: &Value) -> Res<i64> {
    Ok(if v.is_empty() { 0 } else { (v.to_float()? * 10_000.0).round() as i64 })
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
    match gives { Kind::Single => host::SINGLE, Kind::Double | Kind::Date => host::DOUBLE, Kind::Text { wide, .. } => if *wide { host::WIDE } else { host::NARROW }, Kind::Void => host::NOTHING, Kind::Ole => host::OF_OLE, Kind::Variant => host::ANY, _ => host::INTEGER }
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
            Kind::Bool(..) => (!given.is_empty() && given.truthy()?).into(),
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
            _ => return fail("a parameter cannot be of that type"),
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
        Kind::Int(..) | Kind::Pointer | Kind::Reference(_) => Value::Int(got as i64),
        Kind::Currency => Value::Float(got as i64 as f64 / 10_000.0),
        Kind::Bool(1, _) => Value::Bool(got as u8 != 0),
        Kind::Bool(2, _) => Value::Bool(got as u16 != 0),
        Kind::Bool(..) => Value::Bool(got as u32 != 0),
        Kind::Single | Kind::Double => Value::Float(decimal),
        Kind::Date => Value::Date(decimal),
        Kind::Text { wide, .. } => Value::str(text_of(said, *wide)),
        Kind::Struct(_) | Kind::Array(..) | Kind::Ole | Kind::Variant | Kind::Void => Value::Empty,
    }
}

/// One of a library, that is in another program.
fn call_there(rt: &Runtime, library: &Loaded, name: &str, at: u64, of: &Function, args: &[Value]) -> Res<Value> {
    if args.len() != of.takes.len() {
        return fail(" Wrong number of parameters or invalid property assignment");
    }
    // The variant that a function gives takes the place of one.
    let most = MOST - usize::from(matches!(of.gives, Kind::Variant));
    if of.takes.len() > most {
        return fail(format!("a function with more than {most} parameters is not implemented"));
    }
    let number = |v: &Value| if v.is_empty() { Ok(0.0) } else { v.to_float() };
    let mut given = vec![];
    for (kind, v) in of.takes.iter().zip(args) {
        given.push(match kind {
            Kind::Int(n, _) => Given::Number(whole(v)? as u64, if *n == 8 { 8 } else { 4 }, false),
            Kind::Bool(_, yes) => Given::Number((i64::from(!v.is_empty() && v.truthy()?) * yes) as u64, 4, false),
            Kind::Currency => Given::Number(currency(v)? as u64, 8, false),
            Kind::Single => Given::Number((number(v)? as f32).to_bits().into(), 4, true),
            Kind::Double | Kind::Date => Given::Number(number(v)?.to_bits(), 8, true),
            Kind::Pointer if let Some(r) = routine(v) => Given::Routine(r),
            Kind::Ole => Given::One(ole(v)?),
            Kind::Variant => Given::One(One::Variant(as_variant(v)?)),
            Kind::Reference(k) => by_reference(k, v, library.narrow)?,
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
    let ended = library.call(rt, name, at, wanted(&of.gives), FAILED.get(), &given)?;
    FAILED.set(ended.failed);
    // What goes out by reference comes back to the variable, in the languages that can do it.
    let mut back = vec![];
    let told = of.takes.iter().zip(&given).zip(args).enumerate().filter_map(|(i, ((k, g), v))| if let (Kind::Reference(k), Given::Reference(o)) = (k, g) { Some((i, k, o, v)) } else { None });
    for ((i, kind, before, v), now) in told.zip(ended.out) {
        match now {
            Went::Bytes(b) if !v.is_empty() && matches!(before, One::Bytes(o) if *o == b) => {}
            Went::Bytes(b) => {
                let m = Memory::new(kind.size().0.max(8), None);
                m.write_wide(0, &b);
                back.push((i, get(&m, kind, 0)));
            }
            Went::Value(v) => back.push((i, v)),
        }
    }
    rt.given_back.replace(back);
    if let Some(v) = ended.ole {
        return Ok(v);
    }
    // A place of a library of 32 bits is half as long: what comes with it is nothing.
    let got = if library.narrow && matches!(of.gives, Kind::Pointer | Kind::Reference(_)) { ended.whole & 0xffff_ffff } else { ended.whole };
    Ok(given_back(&of.gives, got, ended.decimal, &ended.said))
}

fn ole(v: &Value) -> Res<One> {
    Ok(One::Ole(match v {
        Value::Empty | Value::Null => None,
        Value::Obj(_) | Value::List(_) => return fail("a vt_bstr has to be a text"),
        v => Some(v.text().encode_utf16().flat_map(u16::to_le_bytes).collect()),
    }))
}

/// Where a value is. One of `DLL.New` is already somewhere, and the library writes in it; of any other, the library has a copy.
fn by_reference(kind: &Kind, v: &Value, narrow: bool) -> Res<Given> {
    if let Some((m, at)) = place(v) {
        return Ok(Given::Place(m, at));
    }
    Ok(match kind {
        _ if matches!(v, Value::Null) => Given::Pointer(0),
        Kind::Struct(l) => match v {
            Value::Empty | Value::Int(0) => Given::Pointer(0),
            _ => return fail(format!("it has to be a {}", l.name)),
        },
        Kind::Ole => Given::Reference(ole(v)?),
        Kind::Variant => Given::Reference(One::Variant(as_variant(v)?)),
        k => {
            let m = Memory::new(k.size().0, None);
            put(&m, k, 0, if v.is_empty() { &Value::Int(0) } else { v })?;
            Given::Reference(One::Bytes(m.all(0, if narrow && matches!(k, Kind::Pointer) { 4 } else { k.size().0 })))
        }
    })
}

// ---- the routines that a library calls -------------------------------------------------------------

enum Target {
    /// `Unit.Routine`.
    Named(String),
    /// A function that a script has given.
    Given(Rc<dyn Object>),
}

/// A routine of the script that a function of a library calls: `DLL.Callback("Unit.Routine", vt_ptr, vt_ptr, vt_b4)`, with what it takes and, at the end, what it gives. TestComplete has nothing like it.
pub struct Routine {
    pub number: u32,
    pub takes: Vec<Kind>,
    gives: Kind,
    target: Target,
}

impl Object for Routine {
    fn describe(&self) -> String {
        match &self.target { Target::Named(n) => format!("routine {n}"), Target::Given(_) => "routine of the script".into() }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        fail(format!("Undeclared identifier: {name}"))
    }
}

/// The one that `DLL.Callback` has given.
fn routine(v: &Value) -> Option<Rc<Routine>> {
    let Value::Obj(o) = v else { return None };
    let r = o.as_any().downcast_ref::<Routine>()?;
    let target = match &r.target { Target::Named(n) => Target::Named(n.clone()), Target::Given(o) => Target::Given(o.clone()) };
    Some(Rc::new(Routine { number: r.number, takes: r.takes.clone(), gives: r.gives.clone(), target }))
}

fn found_routine(rt: &Runtime, name: &str) -> Res<Rc<crate::syntax::Routine>> {
    let r = match name.rsplit_once('.') { Some((unit, name)) => rt.find_routine(Some(unit), name), None => rt.find_routine(None, name) };
    r.ok_or_else(|| Flow::Error(format!("the routine '{name}' does not exist")))
}

impl Routine {
    fn new(rt: &Runtime, target: &Value, takes: Vec<Kind>, gives: Kind) -> Res<Routine> {
        static LAST: AtomicU32 = AtomicU32::new(1);
        let texts = |k: &Kind| if let Kind::Reference(k) = k && let Kind::Struct(l) = &**k { has_texts(l) } else { false };
        if takes.iter().any(|k| matches!(k, Kind::Struct(_) | Kind::Array(..) | Kind::Variant | Kind::Void) || matches!(k, Kind::Reference(k) if matches!(**k, Kind::Variant)) || texts(k)) {
            return fail("a routine that is called back cannot take a variant, a structure that goes whole or one with texts");
        }
        if !matches!(gives, Kind::Int(..) | Kind::Bool(..) | Kind::Pointer | Kind::Void) {
            return fail("a routine that is called back can only give a whole number, yes or no, or nothing");
        }
        if takes.len() > MOST {
            return fail(format!("a routine that is called back with more than {MOST} parameters is not implemented"));
        }
        let target = match target {
            Value::Str(name) => {
                found_routine(rt, name)?;
                Target::Named(name.to_string())
            }
            Value::Obj(o) if o.as_any().downcast_ref::<crate::com::ComObject>().is_some_and(|c| c.of_script()) => Target::Given(o.clone()),
            _ => return fail("a routine that is called back is given by its name, \"Unit.Routine\", or as a function in JavaScript, JScript and VBScript"),
        };
        Ok(Routine { number: LAST.fetch_add(1, Ordering::Relaxed), takes, gives, target })
    }

    /// Runs it with what a library has given: each thing as it comes and, of a text or of a structure, what there is where it says. Gives its value and, of the structures that it has changed, their bytes.
    pub fn does(&self, rt: &Runtime, given: &[(u64, Vec<u8>)], narrow: bool) -> Res<(u64, Vec<Vec<u8>>)> {
        rt.over()?;
        let mut records = vec![];
        let mut args = vec![];
        for (kind, (word, bytes)) in self.takes.iter().zip(given) {
            let mut record = None;
            args.push(match kind {
                Kind::Single => Value::Float(f32::from_bits(*word as u32).into()),
                Kind::Double | Kind::Date => given_back(kind, 0, f64::from_bits(*word), &[]),
                // Many functions give a number in the place of a text: MAKEINTRESOURCE.
                Kind::Text { .. } | Kind::Ole if (1..0x10000).contains(word) => Value::Int(*word as i64),
                Kind::Text { wide, .. } => Value::str(text_of(bytes, *wide)),
                Kind::Ole => Value::str(text_of(bytes, true)),
                Kind::Reference(k) if let Kind::Struct(l) = &**k => {
                    if bytes.is_empty() {
                        Value::Null
                    } else {
                        let m = Memory::new(l.size, Some((l.clone(), 1)));
                        crate::library::read_whole(&m, bytes, narrow)?;
                        record = Some((m.clone(), bytes));
                        Value::obj(Record { of: l.clone(), memory: m, at: 0, count: 1 })
                    }
                }
                k => given_back(k, *word, 0.0, &[]),
            });
            records.push(record);
        }
        let v = match &self.target {
            Target::Named(name) => rt.call(&*found_routine(rt, name)?, args)?,
            Target::Given(o) => match o.as_any().downcast_ref::<crate::com::ComObject>() {
                Some(f) => f.apply(&args)?,
                None => Value::Empty,
            },
        };
        // What the script asked to stop is not an error of the function.
        rt.over()?;
        let gives = match &self.gives {
            Kind::Void => 0,
            // Always 1: there are functions of Windows that stop with any other thing.
            Kind::Bool(..) => (!v.is_empty() && v.truthy()?).into(),
            _ => whole(&v)? as u64,
        };
        let back = records.into_iter().map(|r| match r {
            Some((m, before)) => crate::library::write_whole(&m, narrow).map(|now| if now == *before { vec![] } else { now }),
            None => Ok(vec![]),
        }).collect::<Res<Vec<_>>>()?;
        Ok((gives, back))
    }
}

fn has_texts(l: &Layout) -> bool {
    fn inside(k: &Kind) -> bool {
        match k { Kind::Text { .. } => true, Kind::Struct(l) => has_texts(l), Kind::Array(_, k) => inside(k), _ => false }
    }
    l.fields.iter().any(|f| inside(&f.1))
}

/// One that a function of Windows calls, from here.
struct Here<'a> {
    rt: &'a Runtime,
    routine: Rc<Routine>,
    thread: u32,
    /// The first thing that has gone wrong: until the function ends, the routine is not run again.
    wrong: RefCell<Option<Flow>>,
}

unsafe fn answered(who: *const c_void, _: u32, words: &[u64]) -> u64 {
    // SAFETY: it lasts as long as the function that calls it.
    let me = unsafe { &*who.cast::<Here>() };
    if unsafe { windows::Win32::System::Threading::GetCurrentThreadId() } != me.thread || me.wrong.borrow().is_some() {
        return 0;
    }
    FAILED.set(unsafe { GetLastError() }.0);
    let size = |k: &Kind| if let Kind::Reference(k) = k && let Kind::Struct(l) = &**k { l.size } else { 0 };
    let given: Vec<(u64, Vec<u8>)> = me.routine.takes.iter().zip(words).map(|(k, w)| (*w, match k {
        Kind::Text { wide, .. } => host::text_at(*w as usize, *wide),
        Kind::Reference(_) if *w != 0 && size(k) > 0 => unsafe { std::slice::from_raw_parts(*w as *const u8, size(k)) }.to_vec(),
        _ => vec![],
    })).collect();
    let gives = match me.routine.does(me.rt, &given, false) {
        Ok((gives, records)) => {
            for (b, w) in records.iter().zip(words).filter(|r| !r.0.is_empty()) {
                // SAFETY: it is what the function has given, with its size.
                unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), *w as *mut u8, b.len()) };
            }
            gives
        }
        Err(e) => {
            me.wrong.replace(Some(e));
            0
        }
    };
    unsafe { SetLastError(WIN32_ERROR(FAILED.get())) };
    gives
}

/// What the routines that the functions of Windows call take, after what they give, as `win32.txt` writes it. The structures, by their place.
const CALLED: [(&str, &str); 23] = [
    ("callwindowproc", "ppIpp"), ("dialogboxindirectparam", "ppIpp"), ("dialogboxparam", "ppIpp"), ("drawstate", "opppii"), ("enumcalendarinfo", "ow"), ("enumchildwindows", "opp"), ("enumdateformats", "ow"),
    ("enumenhmetafile", "ipppip"), ("enumfontfamilies", "i{LOGFONT}{TEXTMETRIC}Ip"), ("enumfontfamiliesex", "i{LOGFONT}{TEXTMETRIC}Ip"), ("enumfonts", "i{LOGFONT}{TEXTMETRIC}Ip"), ("enummetafile", "ipppip"),
    ("enumobjects", "ipp"), ("enumprops", "opwp"), ("enumpropsex", "opwpp"), ("enumresourcelanguages", "opwwHp"), ("enumresourcenames", "opwwp"), ("enumresourcetypes", "opwp"), ("enumsystemcodepages", "ow"),
    ("enumsystemlocales", "ow"), ("enumthreadwindows", "opp"), ("enumtimeformats", "ow"), ("enumwindows", "opp"),
];

/// Calls one of Windows that calls a routine of the script, if it has been given one.
fn call_with(rt: &Runtime, name: &str, at: *const c_void, takes: &[Kind], gives: &Kind, kinds_of: &str, a: &[Value]) -> Res<Value> {
    // Those that take a routine have no structures by their name.
    let place = Some(kinds_of).filter(|k| !k.contains('{')).and_then(|k| k.chars().skip(1).position(|c| c == 'c')).filter(|i| a.get(*i).is_some_and(|v| v.is_text() || matches!(v, Value::Obj(_))));
    let Some(i) = place.filter(|_| a.len() == takes.len()) else { return call(at, takes, gives, a) };
    let Some((_, takes_of)) = CALLED.iter().find(|c| c.0.eq_ignore_ascii_case(name)) else {
        return fail("a routine of the script cannot be given to it: it would be called when the function has already ended, or from another thread");
    };
    let own = match routine(&a[i]) {
        Some(r) => r,
        None => {
            let mut all: Vec<Kind> = kinds(takes_of).ok_or_else(|| Flow::Error("what its routine takes is not known".into()))?.into_iter().map(|k| if matches!(k, Kind::Struct(_)) { Kind::Reference(Box::new(k)) } else { k }).collect();
            let gives = all.remove(0);
            Rc::new(Routine::new(rt, &a[i], all, gives)?)
        }
    };
    let decimals = own.takes.iter().take(4).enumerate().filter(|(_, k)| matches!(k, Kind::Single | Kind::Double | Kind::Date)).fold(0, |n, (i, _)| n | 1 << i);
    let count = own.takes.len() as u32;
    let here = Here { rt, routine: own, thread: unsafe { windows::Win32::System::Threading::GetCurrentThreadId() }, wrong: RefCell::new(None) };
    // Only while the function runs: none of these keeps it.
    let hook = host::Hook::new((&raw const here).cast(), answered, 0, count, decimals).ok_or_else(|| Flow::Error("there is no memory for the routine".into()))?;
    let mut a = a.to_vec();
    a[i] = Value::Int(hook.code as i64);
    let done = call(at, takes, gives, &a);
    drop(hook);
    match here.wrong.into_inner() { Some(e) => Err(e), None => done }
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
        return call_with(rt, name, at, &takes, &gives, kind, a).map_err(|e| if let Flow::Error(m) = e && !m.starts_with(' ') { Flow::Error(format!("{own}\r\n{m}")) } else { fail::<()>(" Wrong number of parameters or invalid property assignment").unwrap_err() });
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
                // A structure by its number always goes by its place, with vt_byref or without it; by its name, that TestComplete does not have, whole.
                let mut takes = a.get(1..).unwrap_or(&[]).iter().map(|v| kind_of(v).map(|k| if matches!(k, Kind::Struct(_)) && !v.is_text() { Kind::Reference(Box::new(k)) } else { k })).collect::<Res<Vec<_>>>()?;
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

/// What `DLL.DefineEnvironment` gives: the same as `DLL`, for the libraries of 32 bits or for those of 64.
struct Environment(bool);

impl Object for Environment {
    fn describe(&self) -> String {
        format!("libraries of {} bits", if self.0 { 32 } else { 64 })
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        if low.starts_with("defineenvironment") {
            return fail(format!("Undeclared identifier: {name}"));
        }
        let before = FIRST.replace(self.0);
        let done = dll(rt, &low, a);
        FIRST.set(before);
        done.unwrap_or_else(|| fail(format!("Undeclared identifier: {name}")))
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
            let kind = match kind {
                Kind::Void => return fail("a field cannot be of that type"),
                Kind::Ole | Kind::Variant => return fail("a structure with a vt_bstr or a vt_variant is not implemented"),
                // What it says where it is, is one of `DLL.New`.
                Kind::Reference(_) => Kind::Pointer,
                k => k,
            };
            let (own, needs) = (kind.size().0, kind.size().1.min(pack));
            size = size.next_multiple_of(needs);
            fields.push((name.text(), kind, size));
            (size, align) = (size + own, align.max(needs));
        }
        let layout = Layout { name: text(a, 0), size: size.next_multiple_of(align), align, fields, narrow: OnceCell::new() };
        let layout = Rc::new(layout);
        Ok(Value::Int(DEFINED.with_borrow_mut(|d| {
            d.types.insert(text(a, 0).to_ascii_lowercase(), layout.clone());
            d.numbers.push(layout);
            OWN_TYPES + d.numbers.len() as i64 - 1
        })))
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
            Value::obj(Environment(n))
        }),
        "callback" => (|| {
            let mut takes = a.get(1..).unwrap_or(&[]).iter().map(|v| kind_of(v).map(|k| if matches!(k, Kind::Struct(_)) { Kind::Reference(Box::new(k)) } else { k })).collect::<Res<Vec<_>>>()?;
            let gives = takes.pop().ok_or_else(|| Flow::Error("Callback: what it gives is missing".into()))?;
            Routine::new(rt, &arg(a, 0), takes, gives).map(Value::obj)
        })(),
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
