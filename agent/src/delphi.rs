//! Run-time type information of Delphi 10.2 (Win32): members of an object by name.

use core::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use crate::asm::{self, Call};
use crate::protocol::Val;
use crate::win;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

type P = usize;
pub type R<T> = Result<T, String>;

unsafe fn u8_(p: P) -> u8 {
    unsafe { *(p as *const u8) }
}
unsafe fn u16_(p: P) -> usize {
    unsafe { (p as *const u16).read_unaligned() as usize }
}
unsafe fn u32_(p: P) -> usize {
    unsafe { (p as *const u32).read_unaligned() as usize }
}
/// End of a short string.
unsafe fn after(p: P) -> P {
    unsafe { p + 1 + u8_(p) as usize }
}
unsafe fn short(p: P) -> String {
    let bytes = unsafe { core::slice::from_raw_parts((p + 1) as *const u8, u8_(p) as usize) };
    String::from_utf8_lossy(bytes).into_owned()
}
unsafe fn named(p: P, name: &str) -> bool {
    let bytes = unsafe { core::slice::from_raw_parts((p + 1) as *const u8, u8_(p) as usize) };
    bytes.eq_ignore_ascii_case(name.as_bytes())
}

// Offsets from the virtual method table.
const VMT_SELF: P = 88;
const VMT_TYPE_INFO: P = 72;
const VMT_FIELDS: P = 68;
const VMT_METHODS: P = 64;
const VMT_NAME: P = 56;
const VMT_PARENT: P = 48;

// TTypeKind
const INTEGER: u8 = 1;
const CHAR: u8 = 2;
const ENUM: u8 = 3;
const FLOAT: u8 = 4;
const SET: u8 = 6;
const CLASS: u8 = 7;
const WCHAR: u8 = 9;
const LSTRING: u8 = 10;
const WSTRING: u8 = 11;
const VARIANT: u8 = 12;
const RECORD: u8 = 14;
const INT64: u8 = 16;
const USTRING: u8 = 18;
const POINTER: u8 = 20;

/// Memory already known to be readable while a request is attended: asking Windows is slow, and going
/// through all the controls asks tens of thousands of times. Only the main thread uses it.
struct Known(core::cell::UnsafeCell<([(P, P); 64], usize)>);
unsafe impl Sync for Known {}
static KNOWN: Known = Known(core::cell::UnsafeCell::new(([(0, 0); 64], 0)));

/// For each request: between two of them the program may have freed any of it.
pub fn forget() {
    unsafe { *KNOWN.0.get() = ([(0, 0); 64], 0) };
}

fn readable(p: P, len: usize) -> bool {
    let (ranges, next) = unsafe { &mut *KNOWN.0.get() };
    if ranges.iter().any(|(from, to)| *from <= p && p + len <= *to) {
        return true;
    }
    let ok = asked(p, len);
    if let Some(range) = ok {
        ranges[*next % 64] = range;
        *next += 1;
    }
    ok.is_some()
}

/// The readable memory where that is, when it is.
fn asked(p: P, len: usize) -> Option<(P, P)> {
    let mut m = win::MemoryInfo::default();
    let known = unsafe { win::VirtualQuery(p, &mut m, size_of::<win::MemoryInfo>()) } != 0;
    // Committed, and neither "no access" nor a guard page.
    (known && m.state == 0x1000 && m.protect & 0x101 == 0 && p + len <= m.base + m.size).then_some((m.base, m.base + m.size))
}

pub fn is_object(o: P) -> bool {
    if o < 0x10000 || o % 4 != 0 || !readable(o, 4) {
        return false;
    }
    unsafe {
        let vmt = u32_(o);
        vmt > 0x10000 && readable(vmt - VMT_SELF, VMT_SELF) && u32_(vmt - VMT_SELF) == vmt
    }
}

fn check(o: P) -> R<P> {
    if is_object(o) { Ok(unsafe { u32_(o) }) } else { Err("the object does not exist any more".into()) }
}

fn parent(vmt: P) -> Option<P> {
    unsafe {
        let p = u32_(vmt - VMT_PARENT);
        (p != 0).then(|| u32_(p))
    }
}

fn ancestry(vmt: P) -> impl Iterator<Item = P> {
    core::iter::successors(Some(vmt), |v| parent(*v))
}

pub fn class_name(o: P) -> R<String> {
    let vmt = check(o)?;
    Ok(unsafe { short(u32_(vmt - VMT_NAME)) })
}

pub fn inherits(o: P, class: &str) -> bool {
    check(o).is_ok_and(|v| ancestry(v).any(|v| unsafe { named(u32_(v - VMT_NAME), class) }))
}

struct Param {
    flags: u8,
    kind: P,
    at: usize,
    name: P,
}

struct Method {
    code: P,
    virtual_index: i16,
    result: P,
    params: Vec<Param>,
    stack: usize,
}

enum Member {
    Property(P),
    Field { kind: P, offset: usize },
    Indexed { read: Option<Method>, write: Option<Method> },
    Method(Method),
}

unsafe fn method_entries(vmt: P) -> (P, usize) {
    unsafe {
        let table = u32_(vmt - VMT_METHODS);
        if table == 0 {
            return (0, 0);
        }
        let mut p = table + 2;
        for _ in 0..u16_(table) {
            p += u16_(p);
        }
        (p + 2, u16_(p))
    }
}

unsafe fn method(entry: P) -> Option<Method> {
    unsafe {
        let (e, virtual_index) = (u32_(entry), u16_(entry + 6) as u16 as i16);
        let tail = after(e + 6);
        if tail >= e + u16_(e) || u8_(tail + 1) != 0 {
            // No signature, or not the register convention.
            return None;
        }
        let (result, stack, count) = (u32_(tail + 2), u16_(tail + 6), u8_(tail + 8));
        let (mut p, mut params) = (tail + 9, Vec::new());
        for _ in 0..count {
            params.push(Param { flags: u8_(p), kind: u32_(p + 1), at: u16_(p + 5), name: p + 7 });
            p = after(p + 7);
            p += u16_(p);
        }
        Some(Method { code: u32_(e + 2), virtual_index, result, params, stack: stack.saturating_sub(8) / 4 })
    }
}

unsafe fn find_in(vmt: P, name: &str) -> Option<Member> {
    unsafe {
        let info = u32_(vmt - VMT_TYPE_INFO);
        if info != 0 {
            let mut p = after(after(info + 1) + 10);
            let n = u16_(p);
            p += 2;
            for _ in 0..n {
                if named(p + 26, name) {
                    return Some(Member::Property(p));
                }
                p = after(p + 26);
            }
            let n = u16_(p);
            p += 2;
            for _ in 0..n {
                let info = u32_(p + 1);
                if named(info + 26, name) {
                    return Some(Member::Property(info));
                }
                p += 5;
                p += u16_(p);
            }
            p += u16_(p);
            let n = u16_(p);
            p += 2;
            for _ in 0..n {
                if named(p + 5, name) {
                    let (first, count) = method_entries(vmt);
                    let at = |i: usize| if i < count { method(first + 8 * i) } else { None };
                    return Some(Member::Indexed { read: at(u16_(p + 1)), write: at(u16_(p + 3)) });
                }
                p = after(p + 5);
                p += u16_(p);
            }
        }
        let fields = u32_(vmt - VMT_FIELDS);
        if fields != 0 {
            let mut p = fields + 6;
            for _ in 0..u16_(fields) {
                if named(p + 6, name) {
                    // Published fields are always components.
                    return Some(Member::Field { kind: 0, offset: u32_(p) });
                }
                p = after(p + 6);
            }
            let n = u16_(p);
            p += 2;
            for _ in 0..n {
                if named(p + 9, name) {
                    return Some(Member::Field { kind: u32_(p + 1), offset: u32_(p + 5) });
                }
                p = after(p + 9);
                p += u16_(p);
            }
        }
        let (first, count) = method_entries(vmt);
        for i in 0..count {
            let entry = first + 8 * i;
            if named(u32_(entry) + 6, name) {
                return method(entry).map(Member::Method);
            }
        }
        None
    }
}

/// Everything an object has, its own class first: `[kind, class, name, type, writable, [[name, type,
/// by reference], ...], result]`. The same tables as `find_in`, from beginning to end.
pub fn members(o: P) -> R<Vec<Val>> {
    unsafe fn type_name(pp: P) -> Val {
        Val::Str(if pp == 0 || unsafe { type_of(pp) } == 0 { String::new() } else { unsafe { short(type_of(pp) + 1) } })
    }
    unsafe fn signature(m: Option<&Method>) -> (Val, Val) {
        let Some(m) = m else { return (Val::List(Vec::new()), Val::Str(String::new())) };
        // Self is the first one, and 0x40 the result.
        let params = m.params.iter().skip(1).filter(|p| p.flags & 0x40 == 0)
            .map(|p| unsafe { Val::List(alloc::vec![Val::Str(short(p.name)), type_name(p.kind), Val::Bool(p.flags & 0x21 != 0)]) }).collect();
        (Val::List(params), unsafe { type_name(m.result) })
    }
    let mut out: Vec<Val> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for vmt in ancestry(check(o)?) {
        unsafe {
            let class = short(u32_(vmt - VMT_NAME));
            let mut add = |kind: &str, name: P, of: Val, writable: bool, (params, result): (Val, Val)| {
                let name = short(name);
                let key = name.to_ascii_lowercase();
                if !seen.contains(&key) {
                    seen.push(key);
                    out.push(Val::List(alloc::vec![Val::Str(kind.into()), Val::Str(class.clone()), Val::Str(name), of, Val::Bool(writable), params, result]));
                }
            };
            let (first, count) = method_entries(vmt);
            let info = u32_(vmt - VMT_TYPE_INFO);
            if info != 0 {
                let mut p = after(after(info + 1) + 10);
                let n = u16_(p);
                p += 2;
                for _ in 0..n {
                    add("property", p + 26, type_name(u32_(p)), u32_(p + 8) != 0, signature(None));
                    p = after(p + 26);
                }
                let n = u16_(p);
                p += 2;
                for _ in 0..n {
                    let info = u32_(p + 1);
                    add("property", info + 26, type_name(u32_(info)), u32_(info + 8) != 0, signature(None));
                    p += 5;
                    p += u16_(p);
                }
                p += u16_(p);
                let n = u16_(p);
                p += 2;
                for _ in 0..n {
                    let at = |i: usize| if i < count { method(first + 8 * i) } else { None };
                    let read = at(u16_(p + 1));
                    let (params, result) = signature(read.as_ref());
                    add("indexed", p + 5, result.clone(), at(u16_(p + 3)).is_some(), (params, result));
                    p = after(p + 5);
                    p += u16_(p);
                }
            }
            let fields = u32_(vmt - VMT_FIELDS);
            if fields != 0 {
                let mut p = fields + 6;
                for _ in 0..u16_(fields) {
                    add("field", p + 6, Val::Str(String::new()), true, signature(None));
                    p = after(p + 6);
                }
                let n = u16_(p);
                p += 2;
                for _ in 0..n {
                    add("field", p + 9, type_name(u32_(p + 1)), true, signature(None));
                    p = after(p + 9);
                    p += u16_(p);
                }
            }
            for i in 0..count {
                let entry = first + 8 * i;
                add("method", u32_(entry) + 6, Val::Str(String::new()), false, signature(method(entry).as_ref()));
            }
        }
    }
    Ok(out)
}

fn find(o: P, name: &str) -> R<Option<Member>> {
    let vmt = check(o)?;
    Ok(ancestry(vmt).find_map(|v| unsafe { find_in(v, name) }))
}

/// `property`, `field`, `indexed` or `method`, as in `members`; empty when there is none.
pub fn kind(o: P, name: &str) -> R<&'static str> {
    Ok(match find(o, name)? {
        Some(Member::Property(_)) => "property",
        Some(Member::Field { .. }) => "field",
        Some(Member::Indexed { .. }) => "indexed",
        Some(Member::Method(_)) => "method",
        None => "",
    })
}

/// Pointer to a type, from the pointer to pointer stored in the tables.
unsafe fn type_of(pp: P) -> P {
    if pp == 0 { 0 } else { unsafe { u32_(pp) } }
}
unsafe fn kind_of(t: P) -> u8 {
    if t == 0 { CLASS } else { unsafe { u8_(t) } }
}

unsafe fn wide(p: P, len: usize) -> String {
    String::from_utf16_lossy(unsafe { core::slice::from_raw_parts(p as *const u16, len) })
}

unsafe fn wide_until_zero(p: P) -> String {
    unsafe {
        if p == 0 {
            return String::new();
        }
        let len = (0..65536).find(|i| u16_(p + i * 2) == 0).unwrap_or(0);
        wide(p, len)
    }
}

unsafe fn ansi(p: P, len: usize) -> String {
    unsafe { core::slice::from_raw_parts(p as *const u8, len) }.iter().map(|&b| b as char).collect()
}

unsafe fn from_variant(v: P) -> Val {
    unsafe {
        match u16_(v) {
            0 | 1 => Val::Nil,
            2 => Val::Int((u16_(v + 8) as u16 as i16).into()),
            3 | 0x16 => Val::Int((u32_(v + 8) as i32).into()),
            5 => Val::Float(((v + 8) as *const f64).read_unaligned()),
            7 => Val::Date(((v + 8) as *const f64).read_unaligned()),
            0xb => Val::Bool(u16_(v + 8) != 0),
            0x100 => Val::Str(ansi_or_empty(u32_(v + 8))),
            0x102 => Val::Str(string_or_empty(u32_(v + 8))),
            _ => {
                let mut out = [0u32; 4];
                let p = out.as_mut_ptr() as P;
                if win::VariantChangeType(p as *mut u8, v as *const u8, 0, 8) < 0 {
                    return Val::Nil;
                }
                let s = string_or_empty(out[2] as P);
                win::VariantClear(p as *mut u8);
                Val::Str(s)
            }
        }
    }
}

/// UnicodeString and WideString keep their length before the characters, in different units.
unsafe fn string_or_empty(p: P) -> String {
    if p == 0 { String::new() } else { unsafe { wide(p, u32_(p - 4)) } }
}
unsafe fn bstr_or_empty(p: P) -> String {
    if p == 0 { String::new() } else { unsafe { wide(p, u32_(p - 4) / 2) } }
}
unsafe fn ansi_or_empty(p: P) -> String {
    if p == 0 { String::new() } else { unsafe { ansi(p, u32_(p - 4)) } }
}

/// Bytes of an ordinal type, from its TOrdType.
unsafe fn ordinal_size(t: P) -> usize {
    match unsafe { u8_(after(t + 1)) } {
        0 | 1 => 1,
        2 | 3 => 2,
        _ => 4,
    }
}

unsafe fn ordinal(t: P, raw: usize) -> Val {
    unsafe {
        let raw = match ordinal_size(t) {
            1 => raw & 0xff,
            2 => raw & 0xffff,
            _ => raw,
        };
        if kind_of(t) == ENUM && named(t + 1, "Boolean") {
            return Val::Bool(raw != 0);
        }
        Val::Int(match u8_(after(t + 1)) {
            0 => i64::from(raw as u8 as i8),
            2 => i64::from(raw as u16 as i16),
            4 => i64::from(raw as i32),
            _ => raw as i64,
        })
    }
}

unsafe fn is_date(t: P) -> bool {
    unsafe { named(t + 1, "TDateTime") || named(t + 1, "TDate") || named(t + 1, "TTime") }
}

/// Value stored in memory: fields, and results returned through a pointer.
unsafe fn load(t: P, at: P) -> R<Val> {
    unsafe {
        Ok(match kind_of(t) {
            INTEGER | CHAR | ENUM | WCHAR => ordinal(t, match ordinal_size(t) {
                1 => u8_(at) as usize,
                2 => u16_(at),
                _ => u32_(at),
            }),
            SET => Val::Int(match ordinal_size(t) { 1 => u8_(at).into(), 2 => u16_(at) as i64, _ => u32_(at) as i64 }),
            CLASS => match u32_(at) {
                0 => Val::Nil,
                o => Val::Obj(o as u32),
            },
            FLOAT => {
                let f = match u8_(after(t + 1)) {
                    0 => f64::from((at as *const f32).read_unaligned()),
                    1 => (at as *const f64).read_unaligned(),
                    4 => (at as *const i64).read_unaligned() as f64 / 10000.0,
                    _ => return Err("type Extended not implemented".into()),
                };
                if is_date(t) { Val::Date(f) } else { Val::Float(f) }
            }
            INT64 => Val::Int((at as *const i64).read_unaligned()),
            USTRING => Val::Str(string_or_empty(u32_(at))),
            WSTRING => Val::Str(bstr_or_empty(u32_(at))),
            LSTRING => Val::Str(ansi_or_empty(u32_(at))),
            VARIANT => from_variant(at),
            // Pointers to text (TControl.FText); the others only as a number.
            POINTER if named(t + 1, "PWideChar") || named(t + 1, "PChar") => Val::Str(wide_until_zero(u32_(at))),
            POINTER => Val::Int(u32_(at) as i64),
            RECORD => {
                // Points and rectangles: a list of integers.
                let size = u32_(after(t + 1));
                if size > 16 || size % 4 != 0 {
                    return Err("record not implemented".into());
                }
                Val::List((0..size / 4).map(|i| Val::Int((u32_(at + i * 4) as i32).into())).collect())
            }
            k => return Err(format!("type {k} not implemented")),
        })
    }
}

/// Types whose result is written where a hidden last parameter points.
unsafe fn by_reference(t: P) -> bool {
    unsafe {
        match kind_of(t) {
            USTRING | WSTRING | LSTRING | VARIANT => true,
            RECORD => u32_(after(t + 1)) > 4,
            _ => false,
        }
    }
}

/// Constant UnicodeString: its reference count of -1 makes Delphi copy it instead of owning it.
struct Text(Vec<u32>);

impl Text {
    fn new(s: &str) -> Text {
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut w = Vec::with_capacity(4 + units.len() / 2);
        w.extend([0x0002_04B0, u32::MAX, units.len() as u32]);
        for pair in units.chunks(2) {
            w.push(u32::from(pair[0]) | u32::from(pair.get(1).copied().unwrap_or(0)) << 16);
        }
        w.push(0);
        Text(w)
    }
    fn pointer(&self) -> P {
        if self.0[2] == 0 { 0 } else { self.0.as_ptr() as P + 12 }
    }
}

/// Words that represent a value as a parameter. `keep` owns the memory they point to.
unsafe fn words(t: P, v: &Val, keep: &mut Vec<Text>) -> R<Vec<usize>> {
    unsafe {
        Ok(match kind_of(t) {
            INTEGER | CHAR | ENUM | SET | WCHAR | CLASS => alloc::vec![v.int() as usize],
            USTRING => {
                let Val::Str(s) = v else { return Err("a text was expected".into()) };
                keep.push(Text::new(s));
                alloc::vec![keep.last().unwrap().pointer()]
            }
            FLOAT => {
                let f = match v {
                    Val::Float(f) | Val::Date(f) => *f,
                    other => other.int() as f64,
                };
                match u8_(after(t + 1)) {
                    0 => alloc::vec![(f as f32).to_bits() as usize],
                    1 => alloc::vec![f.to_bits() as u32 as usize, (f.to_bits() >> 32) as usize],
                    _ => return Err("number in a format that is not supported".into()),
                }
            }
            k => return Err(format!("parameter of type {k} not implemented")),
        })
    }
}

fn failure((code, object): (u32, usize)) -> String {
    if code == asm::DELPHI_EXCEPTION && is_object(object) {
        // Exception.FMessage is the first field.
        return format!("{}: {}", class_name(object).unwrap_or_default(), unsafe { string_or_empty(u32_(object + 4)) });
    }
    format!("exception {code:#010X} inside the application")
}

unsafe fn call(c: &mut Call) -> R<()> {
    let done = unsafe { asm::invoke(c) }.map_err(failure);
    // What has just run may have freed memory.
    forget();
    done
}

/// Frees what a result owns, except Delphi strings: their memory manager is not reachable from
/// here, so each text read leaks a few bytes in the process under test.
unsafe fn release(t: P, at: P) {
    unsafe {
        match kind_of(t) {
            VARIANT if !matches!(u16_(at), 0x100 | 0x102) => {
                win::VariantClear(at as *mut u8);
            }
            WSTRING => win::SysFreeString(u32_(at) as *const u16),
            _ => {}
        }
    }
}

unsafe fn result(t: P, c: &Call, buffer: P) -> R<Val> {
    unsafe {
        if by_reference(t) {
            let v = load(t, buffer);
            release(t, buffer);
            return v;
        }
        Ok(match kind_of(t) {
            FLOAT => {
                // Currency comes back scaled.
                let f = if u8_(after(t + 1)) == 4 { c.out_float / 10000.0 } else { c.out_float };
                if is_date(t) { Val::Date(f) } else { Val::Float(f) }
            }
            INT64 => Val::Int((c.out_eax as u64 | (c.out_edx as u64) << 32) as i64),
            CLASS => if c.out_eax == 0 { Val::Nil } else { Val::Obj(c.out_eax as u32) },
            INTEGER | CHAR | ENUM | WCHAR => ordinal(t, c.out_eax),
            _ => load(t, &c.out_eax as *const usize as P)?,
        })
    }
}

unsafe fn invoke(o: P, m: &Method, args: &[Val]) -> R<Val> {
    unsafe {
        let t = type_of(m.result);
        // A method of the class, as ClassName, gets the class instead of the object.
        let of_object = m.params.first().is_none_or(|p| p.kind != 0 && kind_of(type_of(p.kind)) == CLASS);
        let me = if of_object { o } else { check(o)? };
        let (mut regs, mut stack, mut keep) = ([me, 0, 0], alloc::vec![0usize; m.stack], Vec::new());
        let mut buffer = [0u32; 4];
        let mut args = args.iter();
        // The first parameter is Self, and a result by reference is the last one.
        for p in m.params.iter().skip(1) {
            let w = if p.flags & 0x40 != 0 {
                alloc::vec![buffer.as_mut_ptr() as usize]
            } else if p.flags & 1 != 0 {
                return Err("parameters by reference not implemented".into());
            } else {
                words(type_of(p.kind), args.next().ok_or("there are parameters missing")?, &mut keep)?
            };
            if p.at < 3 {
                regs[p.at] = w[0];
                continue;
            }
            for (i, word) in w.iter().enumerate() {
                // Offset 8 is the last word pushed.
                let slot = m.stack.checked_sub(1 + (p.at - 8) / 4 + i).ok_or("invalid signature")?;
                stack[slot] = *word;
            }
        }
        if args.next().is_some() {
            return Err("there are too many parameters".into());
        }
        let code = if m.virtual_index >= 0 { u32_(u32_(o) + m.virtual_index as usize * 4) } else { m.code };
        let float = usize::from(t != 0 && kind_of(t) == FLOAT);
        let mut c = Call {
            code, eax: regs[0], edx: regs[1], ecx: regs[2], stack: stack.as_ptr(), count: stack.len(),
            out_eax: 0, out_edx: 0, float, pad: 0, out_float: 0.0,
        };
        call(&mut c)?;
        if t == 0 { Ok(Val::Nil) } else { result(t, &c, buffer.as_ptr() as P) }
    }
}

/// Accessor of a property: field offset, virtual method or address.
enum Access {
    Field(P),
    Code(P),
}

unsafe fn access(o: P, raw: usize) -> Access {
    match raw >> 24 {
        0xff => Access::Field(o + (raw & 0xff_ffff)),
        0xfe => Access::Code(unsafe { u32_(u32_(o) + (raw & 0xffff)) }),
        _ => Access::Code(raw),
    }
}

const NO_INDEX: usize = 0x8000_0000;

unsafe fn get_property(o: P, p: P) -> R<Val> {
    unsafe {
        let (t, getter, index) = (type_of(u32_(p)), u32_(p + 4), u32_(p + 16));
        if getter == 0 {
            return Err("the property is write-only".into());
        }
        match access(o, getter) {
            Access::Field(at) => load(t, at),
            Access::Code(code) => {
                let mut buffer = [0u32; 4];
                let mut rest = Vec::new();
                if index != NO_INDEX {
                    rest.push(index);
                }
                if by_reference(t) {
                    rest.push(buffer.as_mut_ptr() as usize);
                }
                let at = |i: usize| rest.get(i).copied().unwrap_or(0);
                let mut c = Call {
                    code, eax: o, edx: at(0), ecx: at(1), stack: core::ptr::null(), count: 0, out_eax: 0, out_edx: 0,
                    float: usize::from(kind_of(t) == FLOAT), pad: 0, out_float: 0.0,
                };
                call(&mut c)?;
                result(t, &c, buffer.as_ptr() as P)
            }
        }
    }
}

unsafe fn store(t: P, at: P, w: &[usize]) -> R<()> {
    unsafe {
        match kind_of(t) {
            INTEGER | CHAR | ENUM | SET | WCHAR => match ordinal_size(t) {
                1 => *(at as *mut u8) = w[0] as u8,
                2 => (at as *mut u16).write_unaligned(w[0] as u16),
                _ => (at as *mut u32).write_unaligned(w[0] as u32),
            },
            FLOAT => w.iter().enumerate().for_each(|(i, x)| ((at + i * 4) as *mut u32).write_unaligned(*x as u32)),
            _ => return Err("that field cannot be written directly".into()),
        }
        Ok(())
    }
}

unsafe fn set_property(o: P, p: P, v: &Val) -> R<()> {
    unsafe {
        let (t, setter, index) = (type_of(u32_(p)), u32_(p + 8), u32_(p + 16));
        if setter == 0 {
            return Err("the property is read-only".into());
        }
        let mut keep = Vec::new();
        let w = words(t, v, &mut keep)?;
        match access(o, setter) {
            Access::Field(at) => store(t, at, &w),
            Access::Code(code) => {
                let on_stack = kind_of(t) == FLOAT;
                let mut regs = Vec::new();
                if index != NO_INDEX {
                    regs.push(index);
                }
                if !on_stack {
                    regs.push(w[0]);
                }
                let stack: Vec<usize> = if on_stack { w.iter().rev().copied().collect() } else { Vec::new() };
                let at = |i: usize| regs.get(i).copied().unwrap_or(0);
                let mut c = Call {
                    code, eax: o, edx: at(0), ecx: at(1), stack: stack.as_ptr(), count: stack.len(), out_eax: 0, out_edx: 0,
                    float: 0, pad: 0, out_float: 0.0,
                };
                call(&mut c)
            }
        }
    }
}

fn missing(o: P, name: &str) -> String {
    format!("{} has no '{name}'", class_name(o).unwrap_or_default())
}

/// Reads an indexed property many times, looking for it only once.
pub fn get_many(o: P, name: &str, indexes: impl Iterator<Item = Vec<Val>>) -> R<Vec<Val>> {
    match find(o, name)? {
        Some(Member::Indexed { read: Some(m), .. }) => indexes.map(|i| unsafe { invoke(o, &m, &i) }).collect(),
        _ => Err(missing(o, name)),
    }
}

/// Reads a property or field, or calls a method.
pub fn get(o: P, name: &str, args: &[Val]) -> R<Val> {
    unsafe {
        let mut found = find(o, name)?;
        // Text and Caption are the same thing in the VCL, but each control publishes only one.
        if found.is_none() && args.is_empty() && inherits(o, "TControl") {
            found = match name {
                n if n.eq_ignore_ascii_case("Text") => find(o, "Caption")?,
                n if n.eq_ignore_ascii_case("Caption") => find(o, "Text")?,
                _ => None,
            };
        }
        let plain = match found.ok_or_else(|| missing(o, name))? {
            Member::Property(p) => get_property(o, p)?,
            Member::Field { kind, offset } => load(type_of(kind), o + offset)?,
            Member::Indexed { read: Some(m), .. } => return invoke(o, &m, args),
            Member::Indexed { .. } => return Err(format!("'{name}' cannot be read")),
            Member::Method(m) => return invoke(o, &m, args),
        };
        if args.is_empty() {
            return Ok(plain);
        }
        // Default array property: Lines[0], Items[2].
        let Val::Obj(inner) = plain else { return Err(format!("'{name}' does not take indexes")) };
        // TestComplete leaves out the index of a list of texts: `Items(0).Text` is all of them.
        if inherits(inner as P, "TStrings") {
            return Ok(plain);
        }
        default_item(inner as P, args)
    }
}

pub fn default_item(o: P, args: &[Val]) -> R<Val> {
    for name in ["Strings", "Items", "Cells", "Components"] {
        if matches!(find(o, name)?, Some(Member::Indexed { read: Some(_), .. })) {
            return get(o, name, args);
        }
    }
    Err(missing(o, "property with an index"))
}

pub fn set(o: P, name: &str, args: &[Val], v: &Val) -> R<()> {
    unsafe {
        match find(o, name)?.ok_or_else(|| missing(o, name))? {
            Member::Property(p) if args.is_empty() => set_property(o, p, v),
            Member::Field { kind, offset } if args.is_empty() && kind != 0 => {
                let mut keep = Vec::new();
                let w = words(type_of(kind), v, &mut keep)?;
                store(type_of(kind), o + offset, &w)
            }
            Member::Indexed { write: Some(m), .. } => {
                let mut all = args.to_vec();
                all.push(v.clone());
                invoke(o, &m, &all).map(|_| ())
            }
            _ => Err(format!("'{name}' cannot be assigned")),
        }
    }
}

/// Object kept in a property or field. Never through a method: looking for something must not do
/// anything, and a control has methods called Click or Close.
pub fn object(o: P, name: &str) -> Option<P> {
    if !matches!(find(o, name), Ok(Some(Member::Property(_) | Member::Field { .. }))) {
        return None;
    }
    match get(o, name, &[]) {
        Ok(Val::Obj(x)) if is_object(x as P) => Some(x as P),
        _ => None,
    }
}

/// Where some fields are, which is the same in every control: looking for them by their name is what
/// takes the time when going through the thousands of controls of a program. 0 until they are known.
static NAME: AtomicUsize = AtomicUsize::new(0);
static CONTROLS: AtomicUsize = AtomicUsize::new(0);
static WINDOWED: AtomicUsize = AtomicUsize::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);
static ITEMS: AtomicUsize = AtomicUsize::new(0);

fn field(known: &AtomicUsize, o: P, name: &str) -> Option<usize> {
    if known.load(SeqCst) == 0 {
        if let Ok(Some(Member::Field { offset, .. })) = find(o, name) {
            known.store(offset, SeqCst);
        }
    }
    Some(known.load(SeqCst)).filter(|n| *n != 0)
}

/// What a list of controls has, or `None` when it is not as expected.
unsafe fn listed(o: P, known: &AtomicUsize, name: &str) -> Option<Vec<P>> {
    unsafe {
        let at = o + field(known, o, name)?;
        if !readable(at, 4) {
            return None;
        }
        let list = u32_(at);
        // It is made with the first control.
        if list == 0 {
            return Some(Vec::new());
        }
        if !is_object(list) {
            return None;
        }
        // The classic list and the generic one.
        let (count, items) = (field(&COUNT, list, "FCount")?, field(&ITEMS, list, "FList").or_else(|| field(&ITEMS, list, "FItems"))?);
        if !readable(list + count, 4) || !readable(list + items, 4) {
            return None;
        }
        let (n, first) = (u32_(list + count), u32_(list + items));
        if n == 0 {
            return Some(Vec::new());
        }
        (n < 10_000 && readable(first, n * 4)).then(|| (0..n).map(|i| u32_(first + i * 4)).filter(|c| is_object(*c)).collect())
    }
}

pub fn name(o: P) -> String {
    if inherits(o, "TComponent") {
        if let Some(at) = field(&NAME, o, "FName").map(|n| o + n).filter(|at| readable(*at, 4)) {
            return unsafe { string_or_empty(u32_(at)) };
        }
    }
    match get(o, "Name", &[]) {
        Ok(Val::Str(s)) => s,
        _ => String::new(),
    }
}

/// Child controls of a container.
pub fn controls(o: P) -> Vec<P> {
    if !inherits(o, "TWinControl") {
        return Vec::new();
    }
    // In the order of the `Controls` property.
    if let (Some(mut all), Some(windowed)) = unsafe { (listed(o, &CONTROLS, "FControls"), listed(o, &WINDOWED, "FWinControls")) } {
        all.extend(windowed);
        return all;
    }
    // No form has so many: more than that is something that was read wrong.
    let n = get(o, "ControlCount", &[]).map(|v| v.int()).unwrap_or(0);
    let n = if n > 10_000 { 0 } else { n };
    (0..n).filter_map(|i| match get(o, "Controls", &[Val::Int(i)]) {
        Ok(Val::Obj(c)) => Some(c as P),
        _ => None,
    }).collect()
}

/// Window of a control, without creating it as the `Handle` property would.
pub fn window(o: P) -> usize {
    if !inherits(o, "TWinControl") {
        return 0;
    }
    get(o, "FHandle", &[]).map(|v| v.int() as usize).unwrap_or(0)
}
