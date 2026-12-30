//! The other side of `DLL`: it loads the libraries and calls them, in a program of its own, so that one that fails does not take the run with it. The same code goes in `library32.exe` and,
//! for those of 64 bits, in the runner. The questions and the answers go through the standard input and output, each one with its length before.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::ffi::c_void;

/// What it says when it is ready. What there may be before does not count.
pub const READY: [u8; 8] = *b"\x01OGTLIB\x02";

/// What is asked for: a library by its path, a function by its name, and a call.
pub const LOAD: u8 = 1;
pub const FIND: u8 = 2;
pub const CALL: u8 = 3;

/// The arguments of a call: a number, a place of a block, a text that is only for this call, and a structure that goes whole.
pub const NUMBER: u8 = 1;
pub const PLACE: u8 = 2;
pub const TEXT: u8 = 3;
pub const WHOLE: u8 = 4;

/// What a function gives.
pub const NOTHING: u8 = 0;
pub const INTEGER: u8 = 1;
pub const SINGLE: u8 = 2;
pub const DOUBLE: u8 = 3;
pub const WIDE: u8 = 4;
pub const NARROW: u8 = 5;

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

#[derive(Default)]
struct Host {
    blocks: BTreeMap<u64, Block>,
}

impl Host {
    fn place(&mut self, id: u64, at: u32) -> usize {
        self.blocks.get_mut(&id).map_or(0, |b| b.room.start() as usize + at as usize)
    }

    fn call(&mut self, r: &mut Reader) -> Writer {
        let (at, gives, failed) = (r.u64() as usize as *const c_void, r.u8(), r.u32());
        for _ in 0..r.u32() {
            let id = r.u64();
            self.blocks.remove(&id);
        }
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
        // What is only for this call.
        let mut kept: Vec<Room> = Vec::new();
        #[cfg(target_arch = "x86_64")]
        let (mut words, mut decimals, mut n) = ([0u64; MOST], [false; 4], 0);
        #[cfg(target_arch = "x86")]
        let mut words: Vec<u32> = Vec::new();
        for _ in 0..r.u32() {
            let (value, size, decimal) = match r.u8() {
                NUMBER => (r.u64(), r.u8(), r.u8() != 0),
                PLACE => {
                    let (id, at) = (r.u64(), r.u32());
                    (self.place(id, at) as u64, size_of::<usize>() as u8, false)
                }
                TEXT => {
                    let bytes = r.bytes();
                    kept.push(Room::new(bytes, r.u32() as usize));
                    (kept.last_mut().map_or(0, |k| k.start() as u64), size_of::<usize>() as u8, false)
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
                        kept.push(Room::new(bytes, 0));
                        (kept.last_mut().map_or(0, |k| k.start() as u64), 8, false)
                    }
                }
            };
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
        // SAFETY: the script says what it takes.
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
        let mut w = Writer::default();
        w.u32(failed);
        w.u64(whole);
        w.u64(decimal.to_bits());
        // It may be inside of what was given to it.
        w.bytes(&if gives == WIDE || gives == NARROW { text_at(whole as usize, gives == WIDE) } else { Vec::new() });
        for id in order {
            let Some(b) = self.blocks.get(&id) else { continue };
            w.bytes(b.room.all());
            for p in pointers.iter().filter(|p| p.0 == id) {
                let now = b.room.pointer(p.1 as usize);
                w.u8((now != p.5).into());
                if now != p.5 && p.2 != LINK {
                    // Who asked knows whether it is of one byte or of two: both are given.
                    w.bytes(&text_at(now, true));
                    w.bytes(&text_at(now, false));
                }
            }
        }
        w
    }

    fn answer(&mut self, question: &[u8]) -> Writer {
        let mut r = Reader(question);
        let mut w = Writer::default();
        match r.u8() {
            LOAD => {
                let mut path: Vec<u16> = r.bytes().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                // LOAD_WITH_ALTERED_SEARCH_PATH: what it needs is looked for next to it. Only with a whole path.
                let whole = path.contains(&u16::from(b':')) || path.starts_with(&[u16::from(b'\\'); 2]);
                path.push(0);
                let library = unsafe { LoadLibraryExW(path.as_ptr(), core::ptr::null_mut(), if whole { 8 } else { 0 }) };
                w.u64(library as usize as u64);
                w.u32(if library.is_null() { unsafe { GetLastError() } } else { 0 });
            }
            FIND => {
                let library = r.u64() as usize;
                let mut name = r.bytes().to_vec();
                name.push(0);
                w.u64(unsafe { GetProcAddress(library, name.as_ptr()) } as u64);
            }
            _ => return self.call(&mut r),
        }
        w
    }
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
    let mut host = Host::default();
    if !write(to, &READY) {
        return false;
    }
    let mut size = [0; 4];
    while read(from, &mut size) {
        let mut question = alloc::vec![0; u32::from_le_bytes(size) as usize];
        if !read(from, &mut question) {
            break;
        }
        let answer = host.answer(&question).0;
        if !write(to, &(answer.len() as u32).to_le_bytes()) || !write(to, &answer) {
            break;
        }
    }
    true
}
