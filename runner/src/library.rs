//! The libraries of the scripts, each kind in a program of its own: `library32.exe` for those of 32 bits, and another runner for those of 64. What they are asked is in `host`. Here is how
//! it goes and comes: a structure does not measure the same in both, and what it points to has to go with it.

use crate::host::text;
use crate::native::{Kind, Layout, Memory};
use crate::runtime::Runtime;
use crate::value::{Flow, Res, Value, fail};
use host::{Reader, Writer};
use std::cell::{Cell, RefCell};
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

#[path = "../../library/src/host.rs"]
pub mod host;

/// With this order the runner is where the libraries of 64 bits are loaded.
pub const ORDER: &str = "--library";

/// One of those programs, open.
struct Open {
    /// Nothing, when it is a part of this program: in the tests, where nothing else is opened.
    child: Option<Child>,
    to: Option<Box<dyn Write>>,
    from: Receiver<Vec<u8>>,
    /// It is another one each time that it is opened: what was loaded in the one before is not there.
    number: u64,
}

thread_local! {
    /// That of 64 bits and that of 32.
    static OPEN: RefCell<[Option<Open>; 2]> = const { RefCell::new([None, None]) };
    static LAST: Cell<u64> = const { Cell::new(0) };
    /// What the script no longer has, for each one.
    static LEFT: RefCell<[Vec<u64>; 2]> = const { RefCell::new([Vec::new(), Vec::new()]) };
}

/// A structure or a text is no longer used.
pub fn leave(id: u64) {
    // While the program closes there is nobody to say it to.
    let _ = LEFT.try_with(|l| l.borrow_mut().iter_mut().for_each(|l| l.push(id)));
}

impl Drop for Open {
    fn drop(&mut self) {
        // Without anybody at the other side it ends, and its libraries say goodbye; one that does not want to does not stay.
        self.to = None;
        let Some(child) = &mut self.child else { return };
        for _ in 0..50 {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
    }
}

/// It ends when the runner does, however it ends.
fn tie(child: &Child) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::*;
    static JOB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        CreateJobObjectW(None, None).ok().filter(|j| SetInformationJobObject(*j, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32).is_ok()).map_or(0, |j| j.0 as usize)
    });
    if job != 0 {
        let _ = unsafe { AssignProcessToJobObject(HANDLE(job as *mut _), HANDLE(child.as_raw_handle())) };
    }
}

fn start(narrow: bool) -> Result<Open, String> {
    #[cfg(test)]
    if !narrow && !tests::APART.get() {
        let ((hears, to), (from, says)) = (std::io::pipe().map_err(|e| e.to_string())?, std::io::pipe().map_err(|e| e.to_string())?);
        std::thread::spawn(move || host::attend(hears.as_raw_handle() as usize, says.as_raw_handle() as usize));
        return Ok(talk(None, Box::new(to), from));
    }
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut order = if narrow {
        let file = own.with_file_name("library32.exe");
        // Cargo leaves the tests some folders below.
        #[cfg(test)]
        let file = own.ancestors().map(|f| f.join("library32.exe")).find(|f| f.is_file()).unwrap_or(file);
        if !file.is_file() {
            return Err(format!("{} is missing: it goes next to the runner, for the libraries of 32 bits", file.display()));
        }
        Command::new(file)
    } else {
        let mut c = Command::new(&own);
        // The program of the tests does it with one of them.
        if cfg!(test) { c.args(["library::tests::where_the_libraries_are", "--exact", "--ignored", "--nocapture"]) } else { c.arg(ORDER) };
        c
    };
    const NO_WINDOW: u32 = 0x0800_0000;
    let mut child = order.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().map_err(|e| e.to_string())?;
    tie(&child);
    let (to, out) = (child.stdin.take().ok_or("it has no input")?, child.stdout.take().ok_or("it has no output")?);
    Ok(talk(Some(child), Box::new(to), out))
}

fn talk(child: Option<Child>, to: Box<dyn Write>, mut out: impl Read + Send + 'static) -> Open {
    let (send, from) = channel();
    std::thread::spawn(move || {
        // Up to when it is ready.
        let mut seen = [0u8; 8];
        while seen != host::READY {
            let mut one = [0];
            if out.read_exact(&mut one).is_err() {
                return;
            }
            seen.rotate_left(1);
            seen[7] = one[0];
        }
        let mut size = [0; 4];
        while out.read_exact(&mut size).is_ok() {
            let mut answer = vec![0; u32::from_le_bytes(size) as usize];
            if out.read_exact(&mut answer).is_err() || send.send(answer).is_err() {
                return;
            }
        }
    });
    LAST.set(LAST.get() + 1);
    Open { child, to: Some(to), from, number: LAST.get() }
}

/// Asks one of them, that is opened if it is not, and waits for its answer for as long as the test may last. Gives also which one has answered.
fn ask(rt: &Runtime, narrow: bool, question: Writer, what: &str) -> Res<(Vec<u8>, u64)> {
    let own = usize::from(narrow);
    let mut open = match OPEN.with_borrow_mut(|o| o[own].take()) {
        Some(o) => o,
        None => start(narrow).map_err(Flow::Error)?,
    };
    let sent = open.to.as_mut().is_some_and(|to| to.write_all(&(question.0.len() as u32).to_le_bytes()).and_then(|()| to.write_all(&question.0)).and_then(|()| to.flush()).is_ok());
    loop {
        let came = if sent { open.from.recv_timeout(Duration::from_millis(100)) } else { Err(RecvTimeoutError::Disconnected) };
        match came {
            Ok(answer) => {
                let number = open.number;
                OPEN.with_borrow_mut(|o| o[own] = Some(open));
                return Ok((answer, number));
            }
            // It may be a window that waits for somebody.
            Err(RecvTimeoutError::Timeout) => {
                if let Err(e) = rt.over() {
                    let _ = open.child.as_mut().map(Child::kill);
                    return Err(e);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                let code = open.child.as_mut().and_then(|c| c.wait().ok()).and_then(|s| s.code()).unwrap_or(0) as u32;
                // The next one that is opened knows nothing of what has gone.
                LEFT.with_borrow_mut(|l| l[own].clear());
                return fail(format!("{what}: the library has failed and what it had is lost (code 0x{code:08X}). What it takes and what it gives may not be as they are defined"));
            }
        }
    }
}

// ---- the structures --------------------------------------------------------------------------------

/// How much a kind of thing measures there, and in what it is aligned.
fn measure(k: &Kind, narrow: bool) -> Option<(usize, usize)> {
    Some(match k {
        Kind::Pointer | Kind::Text { .. } if narrow => (4, 4),
        Kind::Struct(l) if narrow => {
            let l = there(l)?;
            (l.size, l.align)
        }
        Kind::Array(n, k) => {
            let (size, align) = measure(k, narrow)?;
            (size * n, align)
        }
        k => k.size(),
    })
}

/// The structure as a library of 32 bits has it. Nothing when some of its parts share their place: how they are there is not known.
fn there(l: &Rc<Layout>) -> Option<Rc<Layout>> {
    l.narrow.get_or_init(|| {
        let put = |pack: usize, narrow: bool| {
            let (mut size, mut align, mut places) = (0usize, 1, vec![]);
            for (_, k, _) in &l.fields {
                let (own, needs) = measure(k, narrow)?;
                let needs = needs.min(pack);
                size = size.next_multiple_of(needs);
                places.push(size);
                (size, align) = (size + own, align.max(needs));
            }
            Some((size.next_multiple_of(align), align, places))
        };
        // As it is here with one of these alignments, it is there with the same one.
        let pack = [8, 4, 2, 1].into_iter().find(|p| put(*p, false).is_some_and(|(size, _, places)| size == l.size && places.iter().zip(&l.fields).all(|(a, f)| *a == f.2)))?;
        let (size, align, places) = put(pack, true)?;
        let fields = l.fields.iter().zip(places).map(|((n, k, _), at)| (n.clone(), k.clone(), at)).collect();
        Some(Rc::new(Layout { name: l.name.clone(), size, align, fields, narrow: Default::default() }))
    }).clone()
}

/// A part of a structure that has nothing inside: where it is here, where it is there and what it is.
enum Leaf {
    Bytes(usize),
    Pointer,
    Text(bool),
}

fn leaves(k: &Kind, here: usize, other: usize, narrow: bool, out: &mut Vec<(usize, usize, Leaf)>) -> Option<()> {
    match k {
        Kind::Pointer => out.push((here, other, Leaf::Pointer)),
        Kind::Text { wide, .. } => out.push((here, other, Leaf::Text(*wide))),
        Kind::Struct(l) => {
            let far = if narrow { there(l)? } else { l.clone() };
            for ((_, k, a), (_, _, b)) in l.fields.iter().zip(&far.fields) {
                leaves(k, here + a, other + b, narrow, out)?;
            }
        }
        Kind::Array(n, k) => {
            let (own, far) = (k.size().0, measure(k, narrow)?.0);
            for i in 0..*n {
                leaves(k, here + i * own, other + i * far, narrow, out)?;
            }
        }
        Kind::Void => {}
        k => out.push((here, other, Leaf::Bytes(k.size().0))),
    }
    Some(())
}

/// The parts of all that a block has, and how long it is there.
fn parts(m: &Memory, narrow: bool) -> Res<(Vec<(usize, usize, Leaf)>, usize)> {
    let Some((l, count)) = &m.of else { return Ok((vec![(0, 0, Leaf::Bytes(m.size))], m.size)) };
    let (mut out, kind) = (vec![], Kind::Array(*count, Box::new(Kind::Struct(l.clone()))));
    let size = leaves(&kind, 0, 0, narrow, &mut out).and_then(|()| measure(&kind, narrow)).ok_or_else(|| Flow::Error(format!("{} has parts that share their place: it cannot be given to a library of 32 bits", l.name)))?.0;
    // The parts that share their place go once: all of them have the same bytes.
    Ok((out, size))
}

/// The bytes of a block for there, and those of its parts that are pointers.
fn packed(m: &Memory, narrow: bool) -> Res<(Vec<u8>, Vec<(usize, usize, bool, u8)>)> {
    let (parts, size) = parts(m, narrow)?;
    let (mut bytes, mut pointers) = (vec![0; size], vec![]);
    for (here, other, leaf) in &parts {
        match leaf {
            Leaf::Bytes(n) => bytes[*other..other + n].copy_from_slice(&m.all(*here, *n)),
            Leaf::Pointer | Leaf::Text(_) => {
                let n = if narrow { 4 } else { 8 };
                bytes[*other..other + n].copy_from_slice(&m.all(*here, n));
                let (text, link) = (m.texts.borrow().contains_key(here), m.links.borrow().contains_key(here));
                let sort = if text { host::OWN_TEXT } else if link { host::LINK } else { host::OTHER_TEXT };
                if text || link || matches!(leaf, Leaf::Text(_)) {
                    pointers.push((*here, *other, matches!(leaf, Leaf::Text(true)), sort));
                }
            }
        }
    }
    Ok((bytes, pointers))
}

/// What is given to a function.
pub enum Given {
    /// With its size: 4 or 8 bytes. As another program, nothing here is a place there.
    Number(u64, usize, bool),
    Pointer(u64),
    Place(Rc<Memory>, usize),
    /// With room for so many bytes.
    Text(Vec<u8>, usize),
    Whole(Rc<Memory>, usize, Rc<Layout>),
}

/// The structure, the texts and the structures that it says where they are, and so on.
fn with_all(m: &Rc<Memory>, out: &mut Vec<Rc<Memory>>) {
    if !out.iter().any(|o| o.id == m.id) {
        out.push(m.clone());
        let links: Vec<_> = m.links.borrow().values().map(|l| l.0.clone()).collect();
        links.iter().for_each(|l| with_all(l, out));
    }
}

/// Where a place of a block is there.
fn moved(m: &Memory, at: usize, narrow: bool) -> Res<usize> {
    match (&m.of, narrow) {
        // The beginning of one of several.
        (Some((l, _)), true) if at.is_multiple_of(l.size.max(1)) => Ok(at / l.size.max(1) * measure(&Kind::Struct(l.clone()), true).map_or(0, |s| s.0)),
        (Some(_), true) => {
            let (parts, _) = parts(m, true)?;
            parts.iter().find(|p| p.0 == at).map(|p| p.1).ok_or_else(|| Flow::Error("that part of the structure cannot be given to a library of 32 bits".into()))
        }
        _ => Ok(at),
    }
}

// ---- the libraries ---------------------------------------------------------------------------------

/// A library that a script has loaded. If what has it fails, it is loaded again when it is needed.
pub struct Library {
    path: String,
    pub narrow: bool,
    /// The program that has it, its number there and where its functions are.
    now: Cell<(u64, u64)>,
    found: RefCell<std::collections::HashMap<String, u64>>,
}

const OTHER_BITS: u32 = 193;

impl Library {
    /// Of 64 bits or of 32: it is seen when it is loaded. `first` says which one is tried before, as those of Windows are in both.
    pub fn load(rt: &Runtime, path: &str, first: bool) -> Res<Library> {
        let of = |narrow: bool| Library { path: path.into(), narrow, now: Cell::default(), found: RefCell::default() };
        let one = of(first);
        let mut failed = one.open(rt)?;
        if failed == OTHER_BITS {
            let other = of(!first);
            failed = other.open(rt)?;
            if failed == 0 {
                return Ok(other);
            }
        }
        if failed == 0 {
            return Ok(one);
        }
        fail(format!("Unable to load the {path} library.\r\n{}", windows::core::HRESULT::from_win32(failed).message()))
    }

    /// The error of Windows, or zero.
    fn open(&self, rt: &Runtime) -> Res<u32> {
        let mut w = Writer::default();
        w.u8(host::LOAD);
        w.bytes(&self.path.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
        let (answer, number) = ask(rt, self.narrow, w, &self.path)?;
        let mut r = Reader(&answer);
        self.now.set((number, r.u64()));
        self.found.borrow_mut().clear();
        Ok(r.u32())
    }

    /// Whether it is where it was.
    fn ready(&self, rt: &Runtime) -> Res<()> {
        let there = OPEN.with_borrow(|o| o[usize::from(self.narrow)].as_ref().map(|o| o.number));
        if there == Some(self.now.get().0) {
            return Ok(());
        }
        match self.open(rt)? {
            0 => Ok(()),
            e => fail(format!("Unable to load the {} library.\r\n{}", self.path, windows::core::HRESULT::from_win32(e).message())),
        }
    }

    /// Where a function is, or nothing when it does not have it.
    pub fn find(&self, rt: &Runtime, name: &str) -> Res<Option<u64>> {
        self.ready(rt)?;
        let known = self.found.borrow().get(name).copied();
        if let Some(at) = known {
            return Ok(Some(at).filter(|a| *a != 0));
        }
        let mut w = Writer::default();
        w.u8(host::FIND);
        w.u64(self.now.get().1);
        w.bytes(name.as_bytes());
        let at = Reader(&ask(rt, self.narrow, w, &self.path)?.0).u64();
        self.found.borrow_mut().insert(name.into(), at);
        Ok(Some(at).filter(|a| *a != 0))
    }

    /// Calls it: what it gives as a number, with decimals and as a text, and the error of Windows that it has left.
    pub fn call(&self, rt: &Runtime, name: &str, at: u64, gives: u8, failed: u32, args: &[Given]) -> Res<(u64, f64, Vec<u8>, u32)> {
        let narrow = self.narrow;
        let mut all = vec![];
        for g in args {
            if let Given::Place(m, _) = g {
                with_all(m, &mut all);
            }
        }
        let mut w = Writer::default();
        w.u8(host::CALL);
        w.u64(at);
        w.u8(gives);
        w.u32(failed);
        let left = LEFT.with_borrow_mut(|l| std::mem::take(&mut l[usize::from(narrow)]));
        w.u32(left.len() as u32);
        left.iter().for_each(|id| w.u64(*id));
        w.u32(all.len() as u32);
        let mut sent = vec![];
        for m in &all {
            let (bytes, pointers) = packed(m, narrow)?;
            w.u64(m.id);
            w.bytes(&bytes);
            w.u32(pointers.len() as u32);
            for (here, other, _, sort) in &pointers {
                w.u32(*other as u32);
                w.u8(*sort);
                match *sort {
                    host::OWN_TEXT => w.bytes(&m.texts.borrow()[here]),
                    host::LINK => {
                        let (to, at) = m.links.borrow()[here].clone();
                        w.u64(to.id);
                        w.u32(moved(&to, at, narrow)? as u32);
                    }
                    _ => {}
                }
            }
            sent.push(pointers);
        }
        w.u32(args.len() as u32);
        for g in args {
            match g {
                Given::Number(..) | Given::Pointer(_) => {
                    let (v, size, decimal) = match g { Given::Number(v, size, d) => (*v, *size, *d), Given::Pointer(v) => (*v, if narrow { 4 } else { 8 }, false), _ => (0, 4, false) };
                    w.u8(host::NUMBER);
                    w.u64(v);
                    w.u8(size as u8);
                    w.u8(decimal.into());
                }
                Given::Place(m, at) => {
                    w.u8(host::PLACE);
                    w.u64(m.id);
                    w.u32(moved(m, *at, narrow)? as u32);
                }
                Given::Text(bytes, room) => {
                    w.u8(host::TEXT);
                    w.bytes(bytes);
                    w.u32(*room as u32);
                }
                Given::Whole(m, at, l) => {
                    let one = Memory::new(l.size, Some((l.clone(), 1)));
                    one.write(0, &m.all(*at, l.size));
                    let (bytes, pointers) = packed(&one, narrow)?;
                    if m.texts.borrow().keys().chain(m.links.borrow().keys()).any(|k| (*at..at + l.size).contains(k)) || pointers.iter().any(|p| p.3 != host::OTHER_TEXT) {
                        return fail(format!("a {} with texts inside is not implemented to be given whole", l.name));
                    }
                    w.u8(host::WHOLE);
                    w.bytes(&bytes);
                }
            }
        }
        let answer = ask(rt, narrow, w, &format!("{}.{name}", self.path))?.0;
        let mut r = Reader(&answer);
        let (failed, whole, decimal, said) = (r.u32(), r.u64(), f64::from_bits(r.u64()), r.bytes().to_vec());
        for (m, pointers) in all.iter().zip(sent) {
            let bytes = r.bytes();
            let mut changed = vec![];
            for (here, _, wide, sort) in pointers {
                let is = r.u8() != 0;
                let texts = if is && sort != host::LINK { Some((r.bytes(), r.bytes())) } else { None };
                changed.push((here, is, texts.map(|t| if wide { t.0 } else { t.1 }.to_vec()), wide));
            }
            for (here, other, leaf) in &parts(m, narrow)?.0 {
                let n = match leaf { Leaf::Bytes(n) => *n, _ if narrow => 4, _ => 8 };
                let Some(new) = bytes.get(*other..other + n) else { continue };
                match changed.iter().find(|c| c.0 == *here) {
                    // Ours is not where theirs was.
                    Some((_, false, ..)) if m.texts.borrow().contains_key(here) || m.links.borrow().contains_key(here) => {}
                    Some((_, true, text, wide)) => {
                        m.texts.borrow_mut().remove(here);
                        m.links.borrow_mut().remove(here);
                        let is_text = matches!(leaf, Leaf::Text(_));
                        match text.as_ref().filter(|_| is_text && new.iter().any(|b| *b != 0)) {
                            Some(t) => m.keep_text(*here, t.iter().copied().chain(std::iter::repeat_n(0, if *wide { 2 } else { 1 })).collect()),
                            None => m.write_wide(*here, new),
                        }
                    }
                    _ if matches!(leaf, Leaf::Bytes(_)) => m.write(*here, new),
                    _ => m.write_wide(*here, new),
                }
            }
        }
        Ok((whole, decimal, said, failed))
    }
}

/// Whether the first libraries that are tried are those of 32 bits, as the script says it.
pub fn environment(a: &[Value]) -> Res<bool> {
    a.first().filter(|v| !v.is_empty()).map_or(Ok(false), Value::truthy)
}

/// The same, as a library is: what its file says.
pub fn environment_of(rt: &Runtime, a: &[Value]) -> Res<bool> {
    let path = text(a, 0);
    let file = crate::host::readable(rt, &path);
    let data = std::fs::read(&file).map_err(|e| Flow::Error(format!("{path}: {e}")))?;
    let at = data.get(0x3c..0x40).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    match data.get(at..at + 6) {
        // IMAGE_FILE_MACHINE_I386
        Some([b'P', b'E', 0, 0, a, b]) => Ok(u16::from_le_bytes([*a, *b]) == 0x14c),
        _ => fail(format!("{path} is not a library")),
    }
}

#[cfg(test)]
pub mod tests {
    thread_local! {
        /// The libraries are loaded in another program, as out of the tests.
        pub static APART: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Not a test: the others open this program again to load the libraries in it.
    #[test]
    #[ignore = "the other tests open it"]
    fn where_the_libraries_are() {
        if std::env::args().any(|a| a.ends_with("where_the_libraries_are")) {
            super::host::serve();
        }
    }
}
