//! The other side of `DLL`: it loads the libraries and calls them, in a program of its own, so that one that fails does not take the run with it. The same code goes in `library32.exe` and,
//! for those of 64 bits, in the runner. The questions and the answers go through the standard input and output, each one with its length before.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cell::Cell;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, Ordering};

/// What it says when it is ready. What there may be before does not count.
pub const READY: [u8; 8] = *b"\x01OGTLIB\x02";

/// What is asked for: a library by its path, a function by its name, a call, and what a routine of the script has given while a call waits for it.
pub const LOAD: u8 = 1;
pub const FIND: u8 = 2;
pub const CALL: u8 = 3;
pub const RETURN: u8 = 4;

/// What comes first in what it says: whether it is the answer, or a function that is under way calls a routine of the script.
pub const ANSWER: u8 = 0;
pub const CALLS: u8 = 1;

/// The arguments of a call: a number, a place of a block, a text that is only for this call, a structure that goes whole, a text of OLE, a variant, where one of these or a number is, and a routine of the script.
pub const NUMBER: u8 = 1;
pub const PLACE: u8 = 2;
pub const TEXT: u8 = 3;
pub const WHOLE: u8 = 4;
pub const OLE_TEXT: u8 = 5;
pub const VARIANT: u8 = 6;
pub const REFERENCE: u8 = 7;
pub const ROUTINE: u8 = 8;

/// What a function gives.
pub const NOTHING: u8 = 0;
pub const INTEGER: u8 = 1;
pub const SINGLE: u8 = 2;
pub const DOUBLE: u8 = 3;
pub const WIDE: u8 = 4;
pub const NARROW: u8 = 5;
pub const OF_OLE: u8 = 6;
pub const ANY: u8 = 7;

/// What a routine of the script takes: what fits in four bytes, in eight, a number with decimals of each size, a text, and a structure by its place.
pub const FOUR: u8 = 1;
pub const EIGHT: u8 = 2;
pub const FEW_DECIMALS: u8 = 3;
pub const DECIMALS: u8 = 4;
pub const WIDE_TEXT: u8 = 5;
pub const NARROW_TEXT: u8 = 6;
pub const RECORD: u8 = 7;

/// What there is in a pointer of a block: a text of its own, a place of another block, or a number that is a text for whoever reads it.
pub const OWN_TEXT: u8 = 0;
pub const LINK: u8 = 1;
pub const OTHER_TEXT: u8 = 2;

/// How many things a function may take. The ones that it does not take do no harm in 64 bits: who calls cleans up.
pub const MOST: usize = 16;

#[cfg_attr(target_arch = "x86", link(name = "kernel32", kind = "raw-dylib", import_name_type = "undecorated"))]
#[cfg_attr(not(target_arch = "x86"), link(name = "kernel32"))]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> usize;
    fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
    fn SetErrorMode(mode: u32) -> u32;
    fn ReadFile(file: usize, to: *mut u8, size: u32, done: *mut u32, over: usize) -> i32;
    fn WriteFile(file: usize, from: *const u8, size: u32, done: *mut u32, over: usize) -> i32;
    fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(library: usize, name: *const u8) -> usize;
    fn GetLastError() -> u32;
    fn SetLastError(code: u32);
    fn IsBadReadPtr(p: *const c_void, size: usize) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn GetCurrentThreadId() -> u32;
    fn VirtualAlloc(at: usize, size: usize, how: u32, protection: u32) -> usize;
    fn VirtualFree(at: usize, size: usize, how: u32) -> i32;
}

#[cfg_attr(target_arch = "x86", link(name = "oleaut32", kind = "raw-dylib", import_name_type = "undecorated"))]
#[cfg_attr(not(target_arch = "x86"), link(name = "oleaut32", kind = "raw-dylib"))]
unsafe extern "system" {
    fn SysAllocStringLen(from: *const u16, count: u32) -> *mut u16;
    fn SysStringLen(text: *const u16) -> u32;
    fn SysFreeString(text: *const u16);
    fn VariantClear(v: *mut u8) -> i32;
    fn VariantCopyInd(to: *mut Variant, from: *const Variant) -> i32;
    fn SafeArrayGetDim(list: *const c_void) -> u32;
    fn SafeArrayGetVartype(list: *const c_void, kind: *mut u16) -> i32;
    fn SafeArrayGetLBound(list: *const c_void, which: u32, out: *mut i32) -> i32;
    fn SafeArrayGetUBound(list: *const c_void, which: u32, out: *mut i32) -> i32;
    fn SafeArrayGetElement(list: *const c_void, at: *const i32, out: *mut c_void) -> i32;
    fn SafeArrayPutElement(list: *mut c_void, at: *const i32, value: *const c_void) -> i32;
    fn SafeArrayCreateVector(kind: u16, from: i32, count: u32) -> *mut c_void;
}

pub fn end(code: u32) -> ! {
    unsafe { ExitProcess(code) }
}

// ---- what goes and comes ---------------------------------------------------------------------------

pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    /// Less than what is asked for is as nothing: who writes and who reads are of the same version.
    fn take(&mut self, n: usize) -> &'a [u8] {
        let (one, rest) = self.0.split_at(n.min(self.0.len()));
        self.0 = rest;
        one
    }
    fn number<const N: usize>(&mut self) -> [u8; N] {
        self.take(N).try_into().unwrap_or([0; N])
    }
    pub fn u8(&mut self) -> u8 {
        self.number::<1>()[0]
    }
    pub fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.number())
    }
    pub fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.number())
    }
    pub fn bytes(&mut self) -> &'a [u8] {
        let n = self.u32() as usize;
        self.take(n)
    }
}

#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn u8(&mut self, n: u8) {
        self.0.push(n);
    }
    pub fn u32(&mut self, n: u32) {
        self.0.extend_from_slice(&n.to_le_bytes());
    }
    pub fn u64(&mut self, n: u64) {
        self.0.extend_from_slice(&n.to_le_bytes());
    }
    pub fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.0.extend_from_slice(b);
    }
}

// ---- memory ----------------------------------------------------------------------------------------

/// In eights, so that everything is where a library expects it, and with zeros after it.
struct Room {
    data: Vec<u64>,
    size: usize,
}

impl Room {
    fn new(bytes: &[u8], size: usize) -> Room {
        let size = size.max(bytes.len());
        let mut r = Room { data: alloc::vec![0; size.div_ceil(8) + 1], size };
        r.fill(bytes);
        r
    }
    fn start(&mut self) -> *mut u8 {
        self.data.as_mut_ptr().cast()
    }
    fn fill(&mut self, bytes: &[u8]) {
        let n = bytes.len().min(self.size);
        // SAFETY: it has that room.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), self.start(), n) };
    }
    fn all(&self) -> &[u8] {
        // SAFETY: the same.
        unsafe { core::slice::from_raw_parts(self.data.as_ptr().cast(), self.size) }
    }
    fn pointer(&self, at: usize) -> usize {
        let mut out = [0; size_of::<usize>()];
        out.copy_from_slice(&self.all()[at..at + size_of::<usize>()]);
        usize::from_le_bytes(out)
    }
}

/// A structure or a text of the script. It stays in the same place while the script has it: a library may keep where it is.
struct Block {
    room: Room,
    texts: BTreeMap<u32, Room>,
}

/// The text that there is somewhere, without its zero.
pub fn text_at(p: usize, wide: bool) -> Vec<u8> {
    let (step, mut out) = (if wide { 2 } else { 1 }, Vec::new());
    // SAFETY: each letter is looked at only when Windows says that it can be read.
    unsafe {
        while p != 0 && out.len() < 1 << 20 && IsBadReadPtr((p + out.len()) as *const c_void, step) == 0 {
            let one = core::slice::from_raw_parts((p + out.len()) as *const u8, step);
            if one.iter().all(|b| *b == 0) {
                break;
            }
            out.extend_from_slice(one);
        }
    }
    out
}

// ---- what there is of OLE --------------------------------------------------------------------------

/// A `VARIANT`: what it is, and from its byte 8 what it has, that in 64 bits may take 16.
#[repr(C)]
pub struct Variant {
    kind: u16,
    /// What a decimal has goes from here.
    rest: [u16; 3],
    value: [usize; 2],
}

/// In 32 bits it is also aligned in eights where it is made here, that does no harm.
impl Variant {
    pub fn new() -> Variant {
        Variant { kind: 0, rest: [0; 3], value: [0; 2] }
    }
}

impl Default for Variant {
    fn default() -> Variant {
        Variant::new()
    }
}

impl Drop for Variant {
    fn drop(&mut self) {
        unsafe { VariantClear((&raw mut *self).cast()) };
    }
}

const OLE_STRING: u16 = 8;
const DECIMAL: u16 = 14;
const SOME: u16 = 12;
const LIST: u16 = 0x2000;
/// One that cannot go to another program.
const REFUSED: u16 = 0xffff;
const PLAIN: [u16; 15] = [2, 3, 4, 5, 6, 7, 10, 11, 16, 17, 18, 19, 20, 21, 22];

/// A text of OLE, that may be nothing, and that may have zeros inside.
fn say_text(p: *const u16, w: &mut Writer) {
    w.u8((!p.is_null()).into());
    if !p.is_null() {
        // SAFETY: it says how long it is.
        w.bytes(unsafe { core::slice::from_raw_parts(p.cast(), SysStringLen(p) as usize * 2) });
    }
}

fn hear_text(r: &mut Reader) -> *mut u16 {
    if r.u8() == 0 {
        return core::ptr::null_mut();
    }
    let letters: Vec<u16> = r.bytes().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    unsafe { SysAllocStringLen(letters.as_ptr(), letters.len() as u32) }
}

/// Writes a variant. An object, or a list of several dimensions, is only for the program that has it: then it says what it is.
///
/// # Safety
/// It has to be a `VARIANT`.
pub unsafe fn say_variant(p: *const Variant, w: &mut Writer) {
    let mut own = Variant::new();
    // One that says where another one is.
    let v = if unsafe { VariantCopyInd(&mut own, p) } < 0 { unsafe { &*p } } else { &own };
    match v.kind {
        0 | 1 => w.u32(v.kind.into()),
        OLE_STRING => {
            w.u32(v.kind.into());
            say_text(v.value[0] as *const u16, w);
        }
        DECIMAL => {
            w.u32(v.kind.into());
            w.0.extend_from_slice(unsafe { core::slice::from_raw_parts((&raw const *v).cast(), 16) });
        }
        k if PLAIN.contains(&k) || k == 23 => {
            w.u32(k.into());
            w.u64(unsafe { (&raw const v.value).cast::<u64>().read_unaligned() });
        }
        // An object that is nothing.
        9 | 13 if v.value[0] == 0 => w.u32(0),
        k if k & LIST != 0 => {
            let (list, mut of, mut from, mut to) = (v.value[0] as *const c_void, 0, 0, -1);
            let known = !list.is_null() && unsafe { SafeArrayGetDim(list) == 1 && SafeArrayGetVartype(list, &mut of) >= 0 && SafeArrayGetLBound(list, 1, &mut from) >= 0 && SafeArrayGetUBound(list, 1, &mut to) >= 0 };
            // An element of another kind may be bigger than a variant.
            if !known || !PLAIN.contains(&of) && ![8, 9, SOME, 13, DECIMAL, 23].contains(&of) {
                w.u32(REFUSED.into());
                w.u32(k.into());
                return;
            }
            w.u32(LIST.into());
            let count = (i64::from(to) - i64::from(from) + 1).max(0) as u32;
            w.u32(count);
            for i in 0..count {
                let mut one = Variant::new();
                let at = from + i as i32;
                unsafe {
                    let place: *mut c_void = if of == SOME || of == DECIMAL { (&raw mut one).cast() } else { (&raw mut one.value).cast() };
                    let got = SafeArrayGetElement(list, &at, place) >= 0;
                    if of != SOME {
                        one.kind = if got { of } else { 0 };
                    }
                    say_variant(&one, w);
                }
            }
        }
        k => {
            w.u32(REFUSED.into());
            w.u32(k.into());
        }
    }
}

/// Reads one in the place of another that has nothing. The error is what it was, when it could not come.
pub fn hear_variant(r: &mut Reader, to: &mut Variant) -> Result<(), u16> {
    match r.u32() as u16 {
        k @ (0 | 1) => to.kind = k,
        OLE_STRING => {
            to.value[0] = hear_text(r) as usize;
            to.kind = OLE_STRING;
        }
        DECIMAL => {
            // SAFETY: the 16 bytes are inside in both sizes.
            unsafe { core::ptr::copy_nonoverlapping(r.take(16).as_ptr(), (&raw mut *to).cast(), 16) };
            to.kind = DECIMAL;
        }
        LIST => {
            let count = r.u32();
            let list = unsafe { SafeArrayCreateVector(SOME, 0, count) };
            to.value[0] = list as usize;
            to.kind = LIST | SOME;
            let mut wrong = Ok(());
            for i in 0..count as i32 {
                let mut one = Variant::new();
                wrong = wrong.and(hear_variant(r, &mut one));
                unsafe { SafeArrayPutElement(list, &i, (&raw const one).cast()) };
            }
            return wrong;
        }
        REFUSED => return Err(r.u32() as u16),
        k => {
            unsafe { (&raw mut to.value).cast::<u64>().write_unaligned(r.u64()) };
            to.kind = k;
        }
    }
    Ok(())
}

// ---- the routines of the script --------------------------------------------------------------------

/// Who does what a routine says: with its number and what it is given, and it says what it gives.
pub type Does = unsafe fn(*const c_void, u32, &[u64]) -> u64;

/// Something that a library calls as a function, and that is done by somebody else.
pub struct Hook {
    who: *const c_void,
    does: Does,
    number: u32,
    /// In 32 bits, how many words there are in the stack; in 64, how many things it takes.
    count: u32,
    decimals: u8,
    /// Where it is called.
    pub code: usize,
}

impl Hook {
    /// It has to stay where it is while a library may call it.
    pub fn new(who: *const c_void, does: Does, number: u32, count: u32, decimals: u8) -> Option<alloc::boxed::Box<Hook>> {
        let mut own = alloc::boxed::Box::new(Hook { who, does, number, count, decimals, code: 0 });
        let me = (&raw const *own) as usize;
        let mut code: Vec<u8> = Vec::new();
        #[cfg(target_arch = "x86_64")]
        {
            // mov r10, me; mov rax, arrive; jmp rax
            code.extend_from_slice(&[0x49, 0xba]);
            code.extend_from_slice(&me.to_le_bytes());
            code.extend_from_slice(&[0x48, 0xb8]);
            code.extend_from_slice(&(arrive as *const () as usize).to_le_bytes());
            code.extend_from_slice(&[0xff, 0xe0]);
        }
        #[cfg(target_arch = "x86")]
        {
            // mov eax, me; mov edx, arrive; call edx; ret count * 4
            code.push(0xb8);
            code.extend_from_slice(&me.to_le_bytes());
            code.push(0xba);
            code.extend_from_slice(&(arrive as *const () as usize).to_le_bytes());
            code.extend_from_slice(&[0xff, 0xd2, 0xc2]);
            code.extend_from_slice(&((count * 4) as u16).to_le_bytes());
        }
        // MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE
        let place = unsafe { VirtualAlloc(0, code.len(), 0x3000, 0x40) };
        if place == 0 {
            return None;
        }
        unsafe { core::ptr::copy_nonoverlapping(code.as_ptr(), place as *mut u8, code.len()) };
        own.code = place;
        Some(own)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // MEM_RELEASE
        unsafe { VirtualFree(self.code, 0, 0x8000) };
    }
}

unsafe extern "C" fn arrived(hook: *const Hook, stack: *const usize, decimals: *const u64) -> u64 {
    let h = unsafe { &*hook };
    let all: Vec<u64> = (0..h.count as usize).map(|i| unsafe { if i < 4 && h.decimals & 1 << i != 0 && !decimals.is_null() { *decimals.add(i) } else { *stack.add(i) as u64 } }).collect();
    unsafe { (h.does)(h.who, h.number, &all) }
}

/// The first four come in the processor, each one in one of two places: all of them are left together.
#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
unsafe extern "C" fn arrive() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx", "mov [rsp + 16], rdx", "mov [rsp + 24], r8", "mov [rsp + 32], r9", "lea rdx, [rsp + 8]",
        "sub rsp, 72", "movsd [rsp + 32], xmm0", "movsd [rsp + 40], xmm1", "movsd [rsp + 48], xmm2", "movsd [rsp + 56], xmm3", "lea r8, [rsp + 32]",
        "mov rcx, r10", "call {arrived}", "add rsp, 72", "ret",
        arrived = sym arrived,
    )
}

/// All of them are in the stack, after the two places to go back to.
#[cfg(target_arch = "x86")]
#[unsafe(naked)]
unsafe extern "C" fn arrive() {
    core::arch::naked_asm!(
        "push ebp", "mov ebp, esp", "lea ecx, [ebp + 12]", "push 0", "push ecx", "push eax", "call {arrived}", "add esp, 12", "pop ebp", "ret",
        arrived = sym arrived,
    )
}

// ---- calling ---------------------------------------------------------------------------------------

/// Calls a function: what it gives as a whole number and with decimals.
///
/// # Safety
/// It has to take that.
#[cfg(target_arch = "x86_64")]
pub unsafe fn enter(at: *const c_void, words: &[u64; MOST], decimals: [bool; 4], gives: u8) -> (u64, f64) {
    trait Given: Copy {
        fn given(v: u64) -> Self;
    }
    impl Given for u64 {
        fn given(v: u64) -> u64 {
            v
        }
    }
    impl Given for f64 {
        fn given(v: u64) -> f64 {
            f64::from_bits(v)
        }
    }
    // Only the first four may go in the place of the decimals, that is another one of the processor.
    unsafe fn one<A: Given, B: Given, C: Given, D: Given, R>(at: *const c_void, v: &[u64; MOST]) -> R {
        type Of<A, B, C, D, R> = unsafe extern "system" fn(A, B, C, D, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) -> R;
        unsafe {
            let f = core::mem::transmute::<*const c_void, Of<A, B, C, D, R>>(at);
            f(A::given(v[0]), B::given(v[1]), C::given(v[2]), D::given(v[3]), v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12], v[13], v[14], v[15])
        }
    }
    unsafe fn with<R>(at: *const c_void, v: &[u64; MOST], decimals: [bool; 4]) -> R {
        macro_rules! ask {
            ([$($t:ty),*] $first:expr $(, $rest:expr)*) => { if $first { ask!([$($t,)* f64] $($rest),*) } else { ask!([$($t,)* u64] $($rest),*) } };
            ([$a:ty, $b:ty, $c:ty, $d:ty]) => { unsafe { one::<$a, $b, $c, $d, R>(at, v) } };
        }
        ask!([] decimals[0], decimals[1], decimals[2], decimals[3])
    }
    unsafe {
        match gives {
            DOUBLE => (0, with::<f64>(at, words, decimals)),
            SINGLE => (0, f32::from_bits(with::<f64>(at, words, decimals).to_bits() as u32).into()),
            _ => (with::<u64>(at, words, decimals), 0.0),
        }
    }
}

/// In 32 bits all of it goes in the stack, and it is left as it was whoever has to clean it: both ways of calling are the same here.
#[cfg(target_arch = "x86")]
#[unsafe(naked)]
unsafe extern "C" fn enter(at: *const c_void, words: *const u32, count: u32, out: *mut u64, decimals: u32) {
    core::arch::naked_asm!(
        "push ebp", "mov ebp, esp", "push esi", "push edi", "push ebx",
        "mov ecx, [ebp + 16]", "mov esi, [ebp + 12]", "lea edx, [ecx * 4]", "sub esp, edx", "mov edi, esp", "cld", "rep movsd",
        "call dword ptr [ebp + 8]",
        "mov ecx, [ebp + 20]", "cmp dword ptr [ebp + 24], 0", "jne 2f",
        "mov [ecx], eax", "mov [ecx + 4], edx", "jmp 3f",
        "2:", "fstp qword ptr [ecx]",
        "3:", "lea esp, [ebp - 12]", "pop ebx", "pop edi", "pop esi", "pop ebp", "ret",
    )
}

/// The blocks that a call has, and their pointers: the block, where it is in it, what it was, the block and the place where it goes, and what it had.
type Held = (Vec<u64>, Vec<(u64, u32, u8, u64, u32, usize)>);

struct Host {
    from: usize,
    to: usize,
    thread: u32,
    blocks: BTreeMap<u64, Block>,
    /// Those of the calls that are under way: a routine of the script may do others.
    under: Vec<Held>,
    /// What the script no longer has, but a call may.
    left: Vec<u64>,
    /// Each routine of the script, what it takes and whether it has been made. They stay: a library may keep where they are.
    routines: BTreeMap<u32, (Vec<(u8, u32)>, alloc::boxed::Box<Hook>)>,
    /// A routine that was called when nobody was waiting, or from another thread.
    lost: AtomicBool,
    /// The runner is no longer there.
    alone: Cell<bool>,
}

/// What is only for one call, and what goes out of it.
#[allow(dead_code, reason = "some are only here to last as long as the call")]
enum Kept {
    Room(Room),
    Text(*mut u16),
    /// A variant that goes as it is.
    Variant(alloc::boxed::Box<Variant>),
    /// Where something is, that comes back.
    Bytes(Room),
    TextAt(alloc::boxed::Box<*mut u16>),
    VariantAt(alloc::boxed::Box<Variant>),
}

impl Host {
    fn place(&mut self, id: u64, at: u32) -> usize {
        self.blocks.get_mut(&id).map_or(0, |b| b.room.start() as usize + at as usize)
    }

    fn take_blocks(&mut self, r: &mut Reader) -> Held {
        // First all of them, because one may say where another one is.
        let mut pointers: Vec<(u64, u32, u8, u64, u32, usize)> = Vec::new();
        let mut order = Vec::new();
        for _ in 0..r.u32() {
            let (id, bytes) = (r.u64(), r.bytes());
            order.push(id);
            let block = self.blocks.entry(id).or_insert_with(|| Block { room: Room::new(bytes, 0), texts: BTreeMap::new() });
            block.room.fill(bytes);
            for _ in 0..r.u32() {
                let (at, sort) = (r.u32(), r.u8());
                let (mut other, mut there) = (0, 0);
                match sort {
                    OWN_TEXT => {
                        let text = r.bytes();
                        // The same one stays where it was.
                        if block.texts.get(&at).is_none_or(|t| t.all() != text) {
                            block.texts.insert(at, Room::new(text, 0));
                        }
                    }
                    LINK => (other, there) = (r.u64(), r.u32()),
                    _ => {}
                }
                pointers.push((id, at, sort, other, there, 0));
            }
        }
        for p in &mut pointers {
            let to = match p.2 {
                OWN_TEXT => self.blocks.get_mut(&p.0).and_then(|b| b.texts.get_mut(&p.1)).map(|t| t.start() as usize),
                LINK => Some(self.place(p.3, p.4)),
                _ => None,
            };
            let Some(block) = self.blocks.get_mut(&p.0) else { continue };
            if let Some(to) = to {
                // SAFETY: the runner says places that are inside.
                unsafe { block.room.start().add(p.1 as usize).cast::<usize>().write_unaligned(to) };
            }
            p.5 = block.room.pointer(p.1 as usize);
        }
        (order, pointers)
    }

    fn say_blocks(&self, (order, pointers): &Held, w: &mut Writer) {
        for id in order {
            let Some(b) = self.blocks.get(id) else { continue };
            w.bytes(b.room.all());
            for p in pointers.iter().filter(|p| p.0 == *id) {
                let now = b.room.pointer(p.1 as usize);
                w.u8((now != p.5).into());
                if now != p.5 && p.2 != LINK {
                    // Who asked knows whether it is of one byte or of two: both are given.
                    w.bytes(&text_at(now, true));
                    w.bytes(&text_at(now, false));
                }
            }
        }
    }
}

/// A routine of the script that a library calls: it is asked to the runner, that may ask for other things before it answers.
unsafe fn called(host: *const c_void, number: u32, given: &[u64]) -> u64 {
    let host = host as *mut Host;
    let failed = unsafe { GetLastError() };
    // SAFETY: only what does not change is looked at before knowing that it is the thread that waits.
    let (thread, lost) = unsafe { ((*host).thread, &(*host).lost) };
    if unsafe { GetCurrentThreadId() } != thread {
        lost.store(true, Ordering::Relaxed);
        return 0;
    }
    let mut w = Writer::default();
    let (from, to, records) = {
        // SAFETY: the call that waits does not touch it meanwhile.
        let h = unsafe { &mut *host };
        let Some(held) = h.under.last() else {
            lost.store(true, Ordering::Relaxed);
            return 0;
        };
        if h.alone.get() {
            return 0;
        }
        w.u8(CALLS);
        w.u32(number);
        let mut records = Vec::new();
        let takes = h.routines.get(&number).map_or(&[][..], |r| &r.0);
        let mut words = given.iter().copied();
        w.u32(takes.len() as u32);
        for (sort, size) in takes {
            let mut v = words.next().unwrap_or(0);
            if cfg!(target_arch = "x86") && [EIGHT, DECIMALS].contains(sort) {
                v |= words.next().unwrap_or(0) << 32;
            }
            w.u64(v);
            match *sort {
                WIDE_TEXT | NARROW_TEXT => w.bytes(&text_at(v as usize, *sort == WIDE_TEXT)),
                RECORD => {
                    let there = v != 0 && unsafe { IsBadReadPtr(v as *const c_void, *size as usize) } == 0;
                    // SAFETY: Windows says that it can be read.
                    w.bytes(if there { unsafe { core::slice::from_raw_parts(v as *const u8, *size as usize) } } else { &[] });
                    records.push((v as usize, *size as usize));
                    continue;
                }
                _ => {}
            }
            records.push((0, 0));
        }
        h.say_blocks(held, &mut w);
        (h.from, h.to, records)
    };
    let mut gives = 0;
    let mut next = Some(w);
    loop {
        let question = next.take().filter(|w| write(to, &(w.0.len() as u32).to_le_bytes()) && write(to, &w.0)).and_then(|_| hear(from));
        let Some(question) = question else {
            unsafe { (*host).alone.set(true) };
            break;
        };
        if question.first() != Some(&RETURN) {
            next = Some(unsafe { answer(host, &question) });
            continue;
        }
        let mut r = Reader(&question[1..]);
        gives = r.u64();
        for (at, size) in &records {
            let bytes = r.bytes();
            // Only what the routine has changed.
            if *size > 0 && bytes.len() == *size {
                unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), *at as *mut u8, *size) };
            }
        }
        let h = unsafe { &mut *host };
        let held = h.take_blocks(&mut r);
        if let Some(last) = h.under.last_mut() {
            *last = held;
        }
        break;
    }
    unsafe { SetLastError(failed) };
    gives
}

/// # Safety
/// `host` is only used by this thread, and by what the function calls while this waits for it.
unsafe fn call(host: *mut Host, r: &mut Reader) -> Writer {
    let (at, gives, failed) = (r.u64() as usize as *const c_void, r.u8(), r.u32());
    let h = unsafe { &mut *host };
    for _ in 0..r.u32() {
        h.left.push(r.u64());
    }
    if h.under.is_empty() {
        for id in core::mem::take(&mut h.left) {
            h.blocks.remove(&id);
        }
    }
    let held = h.take_blocks(r);
    h.under.push(held);
    // What is only for this call.
    let mut kept: Vec<Kept> = Vec::new();
    // A variant does not fit in what a function gives: it says before all the others where it has to be left.
    let mut whole_one = Variant::new();
    #[cfg(target_arch = "x86_64")]
    let (mut words, mut decimals, mut n) = ([0u64; MOST], [false; 4], 0);
    #[cfg(target_arch = "x86")]
    let mut words: Vec<u32> = Vec::new();
    let mut before = gives == ANY;
    for _ in 0..r.u32() + u32::from(before) {
        const POINTER: u8 = size_of::<usize>() as u8;
        let (value, size, decimal) = if core::mem::take(&mut before) { (&raw mut whole_one as u64, POINTER, false) } else { match r.u8() {
            NUMBER => (r.u64(), r.u8(), r.u8() != 0),
            PLACE => {
                let (id, at) = (r.u64(), r.u32());
                (h.place(id, at) as u64, POINTER, false)
            }
            TEXT => {
                let bytes = r.bytes();
                let mut room = Room::new(bytes, r.u32() as usize);
                let at = room.start() as u64;
                kept.push(Kept::Room(room));
                (at, POINTER, false)
            }
            OLE_TEXT => {
                let text = hear_text(r);
                kept.push(Kept::Text(text));
                (text as u64, POINTER, false)
            }
            VARIANT => {
                let mut one = alloc::boxed::Box::new(Variant::new());
                let _ = hear_variant(r, &mut one);
                let at = &raw mut *one;
                kept.push(Kept::Variant(one));
                #[cfg(target_arch = "x86")]
                {
                    words.extend((0..4).map(|i| unsafe { *at.cast::<u32>().add(i) }));
                    continue;
                }
                #[cfg(target_arch = "x86_64")]
                (at as u64, 8, false)
            }
            REFERENCE => {
                let (one, at) = match r.u8() {
                    OLE_TEXT => {
                        let mut one = alloc::boxed::Box::new(hear_text(r));
                        let at = &raw mut *one as u64;
                        (Kept::TextAt(one), at)
                    }
                    VARIANT => {
                        let mut one = alloc::boxed::Box::new(Variant::new());
                        let _ = hear_variant(r, &mut one);
                        let at = &raw mut *one as u64;
                        (Kept::VariantAt(one), at)
                    }
                    _ => {
                        let mut room = Room::new(r.bytes(), 0);
                        let at = room.start() as u64;
                        (Kept::Bytes(room), at)
                    }
                };
                kept.push(one);
                (at, POINTER, false)
            }
            ROUTINE => {
                let (number, decimals) = (r.u32(), r.u8());
                let takes: Vec<(u8, u32)> = (0..r.u32()).map(|_| (r.u8(), r.u32())).collect();
                let count = takes.iter().map(|t| if cfg!(target_arch = "x86") && [EIGHT, DECIMALS].contains(&t.0) { 2 } else { 1 }).sum();
                if !h.routines.contains_key(&number) && let Some(hook) = Hook::new(host as *const c_void, called, number, count, decimals) {
                    h.routines.insert(number, (takes, hook));
                }
                (h.routines.get(&number).map_or(0, |r| r.1.code as u64), POINTER, false)
            }
            _ => {
                let bytes = r.bytes();
                #[cfg(target_arch = "x86")]
                {
                    words.extend(bytes.chunks(4).map(|c| c.iter().rev().fold(0u32, |n, b| n << 8 | u32::from(*b))));
                    continue;
                }
                // The small ones go as a number, and of the others only where they are.
                #[cfg(target_arch = "x86_64")]
                if [1, 2, 4, 8].contains(&bytes.len()) {
                    (bytes.iter().rev().fold(0, |n, b| n << 8 | u64::from(*b)), 8, false)
                } else {
                    let mut room = Room::new(bytes, 0);
                    let at = room.start() as u64;
                    kept.push(Kept::Room(room));
                    (at, 8, false)
                }
            }
        } };
        #[cfg(target_arch = "x86_64")]
        {
            let _ = size;
            if n < MOST {
                words[n] = value;
                if n < 4 {
                    decimals[n] = decimal;
                }
                n += 1;
            }
        }
        #[cfg(target_arch = "x86")]
        {
            let _ = decimal;
            words.push(value as u32);
            if size == 8 {
                words.push((value >> 32) as u32);
            }
        }
    }
    // SAFETY: the script says what it takes. From here to the end of the function a routine may use the host.
    let (whole, decimal, failed) = unsafe {
        SetLastError(failed);
        #[cfg(target_arch = "x86_64")]
        let (whole, decimal) = enter(at, &words, decimals, gives);
        #[cfg(target_arch = "x86")]
        let (whole, decimal) = {
            let mut out = 0u64;
            let decimals = gives == SINGLE || gives == DOUBLE;
            enter(at, words.as_ptr(), words.len() as u32, &mut out, decimals.into());
            if decimals { (0, f64::from_bits(out)) } else { (out, 0.0) }
        };
        (whole, decimal, GetLastError())
    };
    let h = unsafe { &mut *host };
    let held = h.under.pop().unwrap_or_default();
    let mut w = Writer::default();
    w.u8(ANSWER);
    w.u32(failed);
    w.u8(h.lost.swap(false, Ordering::Relaxed).into());
    w.u64(whole);
    w.u64(decimal.to_bits());
    match gives {
        // It may be inside of what was given to it.
        WIDE | NARROW => w.bytes(&text_at(whole as usize, gives == WIDE)),
        // It is of who asked for it.
        OF_OLE => {
            say_text(whole as usize as *const u16, &mut w);
            unsafe { SysFreeString(whole as usize as *const u16) };
        }
        ANY => unsafe { say_variant(&whole_one, &mut w) },
        _ => {}
    }
    h.say_blocks(&held, &mut w);
    for k in kept {
        match k {
            Kept::Text(t) => unsafe { SysFreeString(t) },
            Kept::Bytes(room) => w.bytes(room.all()),
            Kept::TextAt(t) => {
                say_text(*t, &mut w);
                unsafe { SysFreeString(*t) };
            }
            Kept::VariantAt(v) => unsafe { say_variant(&*v, &mut w) },
            Kept::Room(_) | Kept::Variant(_) => {}
        }
    }
    w
}

/// # Safety
/// That of `call`.
unsafe fn answer(host: *mut Host, question: &[u8]) -> Writer {
    let mut r = Reader(question);
    let mut w = Writer::default();
    match r.u8() {
        LOAD => {
            let mut path: Vec<u16> = r.bytes().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            // LOAD_WITH_ALTERED_SEARCH_PATH: what it needs is looked for next to it. Only with a whole path.
            let whole = path.contains(&u16::from(b':')) || path.starts_with(&[u16::from(b'\\'); 2]);
            path.push(0);
            let library = unsafe { LoadLibraryExW(path.as_ptr(), core::ptr::null_mut(), if whole { 8 } else { 0 }) };
            w.u8(ANSWER);
            w.u64(library as usize as u64);
            w.u32(if library.is_null() { unsafe { GetLastError() } } else { 0 });
        }
        FIND => {
            let library = r.u64() as usize;
            let mut name = r.bytes().to_vec();
            name.push(0);
            w.u8(ANSWER);
            w.u64(unsafe { GetProcAddress(library, name.as_ptr()) } as u64);
        }
        _ => return unsafe { call(host, &mut r) },
    }
    w
}

/// The next question, or nothing when the other side has closed.
fn hear(from: usize) -> Option<Vec<u8>> {
    let mut size = [0; 4];
    if !read(from, &mut size) {
        return None;
    }
    let mut question = alloc::vec![0; u32::from_le_bytes(size) as usize];
    read(from, &mut question).then_some(question)
}

fn read(file: usize, mut to: &mut [u8]) -> bool {
    while !to.is_empty() {
        let mut n = 0;
        if unsafe { ReadFile(file, to.as_mut_ptr(), to.len() as u32, &mut n, 0) } == 0 || n == 0 {
            return false;
        }
        to = &mut to[n as usize..];
    }
    true
}

fn write(file: usize, mut from: &[u8]) -> bool {
    while !from.is_empty() {
        let mut n = 0;
        if unsafe { WriteFile(file, from.as_ptr(), from.len() as u32, &mut n, 0) } == 0 {
            return false;
        }
        from = &from[n as usize..];
    }
    true
}

/// Until the runner closes its side.
pub fn serve() -> ! {
    // STD_INPUT_HANDLE and STD_OUTPUT_HANDLE. What a library writes does not go there.
    let (from, to) = unsafe {
        let both = (GetStdHandle(-10i32 as u32), GetStdHandle(-11i32 as u32));
        SetStdHandle(-10i32 as u32, core::ptr::null_mut());
        SetStdHandle(-11i32 as u32, core::ptr::null_mut());
        // Nobody would answer the windows of Windows about what fails.
        SetErrorMode(0x8003);
        both
    };
    end(if attend(from, to) { 0 } else { 2 })
}

/// Hears and answers in some files until the other side closes them. Whether it could begin.
pub fn attend(from: usize, to: usize) -> bool {
    let mut host = Host { from, to, thread: unsafe { GetCurrentThreadId() }, blocks: BTreeMap::new(), under: Vec::new(), left: Vec::new(), routines: BTreeMap::new(), lost: AtomicBool::new(false), alone: Cell::new(false) };
    let host = &raw mut host;
    if !write(to, &READY) {
        return false;
    }
    while let Some(question) = hear(from) {
        // SAFETY: it is of this thread, and it lives until the end.
        let answer = unsafe { answer(host, &question) }.0;
        if !write(to, &(answer.len() as u32).to_le_bytes()) || !write(to, &answer) {
            break;
        }
    }
    true
}
