//! Files, folders and the rest of the helpers of TestComplete whose name begins with `aq`, as its documentation says that they work. Those that
//! change the computer are left out on purpose: its clock, its language, starting it again.

use crate::host::{arg, io, matches_pattern, readable, text, writable};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use crate::{app, dates};
use std::cell::{Cell, RefCell};
use std::os::windows::fs::{FileTimesExt, MetadataExt};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, GetDiskFreeSpaceExW, GetDriveTypeW, GetShortPathNameW, GetVolumeInformationW, SetFileAttributesW};
use windows::Win32::NetworkManagement::WNet::{CONNECT_UPDATE_PROFILE, NET_CONNECT_FLAGS, NETRESOURCEW, RESOURCETYPE_DISK, WNetAddConnection2W, WNetCancelConnection2W};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime, TzSpecificLocalTimeToSystemTime};
use windows::core::HSTRING;

/// `check` says which ones are missing without running anything.
pub use openguitest_formats::members::HELPERS as MEMBERS;

/// Whether one of those objects has a member. Nothing for the other objects.
pub fn has(object: &str, member: &str) -> Option<bool> {
    let all = MEMBERS.iter().find(|m| m.0.eq_ignore_ascii_case(object))?.1;
    // Some are written there in other ways, as any function.
    Some(all.split_whitespace().any(|m| m.eq_ignore_ascii_case(member)))
}

fn int(a: &[Value], i: usize) -> Res<i64> {
    arg(a, i).to_int()
}

fn yes(a: &[Value], i: usize, default: bool) -> Res<bool> {
    a.get(i).filter(|v| !v.is_empty()).map_or(Ok(default), Value::truthy)
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Says why something has not been done, as TestComplete: the test goes on, with a `False`.
fn done(rt: &Runtime, r: std::io::Result<()>, what: &str) -> bool {
    r.inspect_err(|e| rt.note(Level::Message, format!("{what}: {e}"), "")).is_ok()
}

/// The code of Windows of what has gone wrong, or 0.
fn code(r: std::io::Result<()>) -> Value {
    Value::Int(r.map_or_else(|e| e.raw_os_error().unwrap_or(1).into(), |_| 0))
}

// ---- dates of the files ---------------------------------------------------------------------------

/// In the time of here, as a date.
fn date(t: std::io::Result<SystemTime>) -> Value {
    let Ok(since) = t.map_err(drop).and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).map_err(drop)) else { return Value::Empty };
    // Hundreds of nanoseconds from 1601.
    let ticks = since.as_nanos() as u64 / 100 + 116_444_736_000_000_000;
    let (file, mut utc, mut here) = (FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 }, SYSTEMTIME::default(), SYSTEMTIME::default());
    if unsafe { FileTimeToSystemTime(&file, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut here).is_err() } {
        return Value::Empty;
    }
    Value::Date(dates::encode(dates::Parts { year: here.wYear.into(), month: here.wMonth.into(), day: here.wDay.into(), hour: here.wHour.into(), minute: here.wMinute.into(), second: here.wSecond.into() }))
}

/// A time of Windows, in that of here, with the difference that there is today, also for one of summer: as TestComplete says it.
pub fn local_date(t: FILETIME) -> f64 {
    let (mut here, mut parts) = (FILETIME::default(), SYSTEMTIME::default());
    if unsafe { windows::Win32::Storage::FileSystem::FileTimeToLocalFileTime(&t, &mut here).is_err() || FileTimeToSystemTime(&here, &mut parts).is_err() } {
        return 0.0;
    }
    dates::encode(dates::Parts { year: parts.wYear.into(), month: parts.wMonth.into(), day: parts.wDay.into(), hour: parts.wHour.into(), minute: parts.wMinute.into(), second: parts.wSecond.into() })
}

fn moment(d: f64) -> Res<SystemTime> {
    let p = dates::decode(d);
    let here = SYSTEMTIME { wYear: p.year as u16, wMonth: p.month as u16, wDay: p.day as u16, wHour: p.hour as u16, wMinute: p.minute as u16, wSecond: p.second as u16, ..Default::default() };
    let (mut utc, mut file) = (SYSTEMTIME::default(), FILETIME::default());
    unsafe { TzSpecificLocalTimeToSystemTime(None, &here, &mut utc).and_then(|_| SystemTimeToFileTime(&utc, &mut file)) }.map_err(|e| Flow::Error(format!("invalid date: {e}")))?;
    let ticks = u64::from(file.dwHighDateTime) << 32 | u64::from(file.dwLowDateTime);
    let since = ticks.checked_sub(116_444_736_000_000_000).ok_or_else(|| Flow::Error("date before 1970".into()))?;
    Ok(SystemTime::UNIX_EPOCH + std::time::Duration::from_nanos(since * 100))
}

fn set_time(path: &Path, which: &str, t: SystemTime) -> std::io::Result<()> {
    let times = std::fs::FileTimes::new();
    let times = if which.contains("creation") { times.set_created(t) } else if which.contains("access") { times.set_accessed(t) } else { times.set_modified(t) };
    std::fs::File::options().write(true).open(path)?.set_times(times)
}

fn set_attributes(path: &Path, n: i64) -> std::io::Result<()> {
    unsafe { SetFileAttributesW(&HSTRING::from(path), FILE_FLAGS_AND_ATTRIBUTES(n as u32)) }.map_err(|e| std::io::Error::from_raw_os_error(e.code().0 & 0xffff))
}

// ---- copying, moving and deleting -----------------------------------------------------------------

/// What there is with that name, that may have wildcards: files, or folders. Also what a test has written, when it goes to another place.
fn found(rt: &Runtime, pattern: &str, folders: bool, inside: bool) -> Vec<PathBuf> {
    let clean = pattern.trim_end_matches('\\');
    let (home, wanted) = clean.rsplit_once('\\').unwrap_or((".", clean));
    let mut homes = vec![PathBuf::from(format!("{home}\\"))];
    if let Ok(w) = writable(rt, &format!("{home}\\{wanted}")) {
        homes.insert(0, w.parent().map(Path::to_path_buf).unwrap_or_default());
    }
    homes.dedup();
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let mut left: Vec<(String, PathBuf)> = homes.into_iter().map(|h| (String::new(), h)).collect();
    while !left.is_empty() {
        let (at, home) = left.remove(0);
        for f in std::fs::read_dir(&home).into_iter().flatten().flatten().map(|e| e.path()) {
            let relative = format!("{at}\\{}", name_of(&f)).to_lowercase();
            if f.is_dir() == folders && matches_pattern(wanted, &name_of(&f)) && !out.iter().any(|o| o.0 == relative) {
                out.push((relative.clone(), f.clone()));
            }
            if inside && f.is_dir() {
                left.push((relative, f));
            }
        }
    }
    out.sort();
    out.into_iter().map(|o| o.1).collect()
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?.path();
        let target = to.join(name_of(&f));
        if f.is_dir() { copy_folder(&f, &target)? } else { std::fs::copy(&f, &target).map(drop)? }
    }
    Ok(())
}

/// Copies or moves files, or folders, with the rules of TestComplete. When something is already called so, the new one is `Copy of ...`, unless it is
/// said that it goes over it.
fn transfer(rt: &Runtime, a: &[Value], folders: bool, moving: bool) -> Res<Value> {
    let (from, to, rename) = (text(a, 0), text(a, 1), yes(a, 2, true)?);
    let several = from.contains(['*', '?']);
    let all = if several { found(rt, &from, folders, false) } else { Some(readable(rt, from.trim_end_matches('\\'))).filter(|f| if folders { f.is_dir() } else { f.is_file() }).into_iter().collect() };
    if all.is_empty() {
        if !several {
            rt.note(Level::Message, format!("{from}: does not exist"), "");
        }
        return Ok(Value::Bool(several));
    }
    let into = several || to.ends_with(['\\', '/']) || readable(rt, &to).is_dir();
    let mut right = true;
    for f in all {
        let mut target = writable(rt, &if into { format!("{}\\{}", to.trim_end_matches(['\\', '/']), name_of(&f)) } else { to.clone() })?;
        let own = name_of(&target);
        let mut n = 1;
        while rename && target.exists() {
            target = target.with_file_name(if n == 1 { format!("Copy of {own}") } else { format!("Copy ({n}) of {own}") });
            n += 1;
        }
        let result = target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| if folders { copy_folder(&f, &target) } else { std::fs::copy(&f, &target).map(drop) }).and_then(|_| {
            // Only what is where a test may write: the rest is copied, and stays.
            let own = writable(rt, &f.to_string_lossy()).is_ok_and(|w| w == f);
            match (moving && own && f != target, folders) {
                (false, _) => Ok(()),
                (_, true) => std::fs::remove_dir_all(&f),
                _ => std::fs::remove_file(&f),
            }
        });
        right &= done(rt, result, &f.to_string_lossy());
    }
    Ok(Value::Bool(right))
}

fn delete_folder(rt: &Runtime, path: &str, full: bool) -> Res<Value> {
    let own = writable(rt, path.trim_end_matches('\\'))?;
    let all = if path.contains(['*', '?']) { found(rt, &own.to_string_lossy(), true, false) } else { vec![own] };
    Ok(Value::Bool(!all.is_empty() && all.iter().map(|f| done(rt, if full { std::fs::remove_dir_all(f) } else { std::fs::remove_dir(f) }, &f.to_string_lossy())).fold(true, |x, y| x && y)))
}

/// The way from a folder to a file.
fn relative(from: &str, to: &str) -> Res<String> {
    let parts = |p: &str| Path::new(p.trim_end_matches('\\')).components().map(|c| c.as_os_str().to_string_lossy().into_owned()).filter(|c| c != "\\").collect::<Vec<_>>();
    let (a, b) = (parts(from), parts(to));
    let same = a.iter().zip(&b).take_while(|(x, y)| x.eq_ignore_ascii_case(y)).count();
    if same == 0 {
        return fail("Failed to get the relative path.");
    }
    // What is inside begins with a point.
    let up = if a.len() == same { vec![".".to_string()] } else { vec!["..".to_string(); a.len() - same] };
    Ok([&up[..], &b[same..]].concat().join("\\"))
}

// ---- texts ----------------------------------------------------------------------------------------

pub const ANSI: i64 = 20;
pub const UNICODE: i64 = 21;
pub const UTF8: i64 = 22;

/// What Windows writes from 0x80 to 0x9f in its western code page.
const WESTERN: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";

/// A text in the western code page of Windows.
pub fn from_ansi(bytes: &[u8]) -> String {
    bytes.iter().map(|b| if (0x80..0xa0).contains(b) { WESTERN.chars().nth(usize::from(b - 0x80)).unwrap_or('?') } else { char::from(*b) }).collect()
}

pub fn encoded(text: &str, coding: i64) -> Vec<u8> {
    match coding {
        ANSI => text.chars().map(|c| match (WESTERN.chars().position(|w| w == c), u32::from(c)) { (Some(i), _) => 0x80 + i as u8, (_, n @ 0..=0xff) => n as u8, _ => b'?' }).collect(),
        UNICODE => [0xff, 0xfe].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
        _ => [0xef, 0xbb, 0xbf].into_iter().chain(text.bytes()).collect(),
    }
}

/// The same, with the coding that a script gives: one without its mark that is said to be of ANSI is read so, though it is not.
fn read_as(path: &Path, coding: i64) -> Res<String> {
    if coding == ANSI {
        let bytes = std::fs::read(path).map_err(|_| Flow::Error("Unable to open the file.".into()))?;
        if !bytes.starts_with(&[0xff, 0xfe]) && !bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
            return Ok(from_ansi(&bytes));
        }
    }
    read(path)
}

pub fn read(path: &Path) -> Res<String> {
    let bytes = io(std::fs::read(path), &path.to_string_lossy())?;
    if let Some(wide) = bytes.strip_prefix(&[0xff, 0xfe]) {
        return Ok(String::from_utf16_lossy(&wide.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>()));
    }
    crate::project::read_text(path).map_err(Flow::Error)
}

struct TextFile {
    path: PathBuf,
    text: RefCell<Vec<char>>,
    at: Cell<usize>,
    /// Only when it is open to be written.
    coding: Option<i64>,
}

impl TextFile {
    /// Where a line begins, and where it ends without its break.
    fn line(&self, n: usize) -> Option<(usize, usize)> {
        let t = self.text.borrow();
        let start = if n == 0 { 0 } else { t.iter().enumerate().filter(|(_, c)| **c == '\n').nth(n - 1)?.0 + 1 };
        let end = t[start..].iter().position(|c| *c == '\n').map_or(t.len(), |i| start + i);
        Some((start, if end > start && t.get(end - 1) == Some(&'\r') && end < t.len() { end - 1 } else { end }))
    }

    fn here(&self) -> usize {
        self.text.borrow()[..self.at.get()].iter().filter(|c| **c == '\n').count()
    }

    fn lines(&self) -> usize {
        let t = self.text.borrow();
        t.iter().filter(|c| **c == '\n').count() + usize::from(t.last().is_some_and(|c| *c != '\n'))
    }

    /// Moves, when there is such a place.
    fn go(&self, to: i64) -> Value {
        let there = (0..=self.text.borrow().len() as i64).contains(&to);
        if there {
            self.at.set(to as usize);
        }
        Value::Bool(there)
    }

    fn write(&self, text: &str) -> Res<Value> {
        let Some(coding) = self.coding else { return fail(format!("{} is open only for reading", self.path.display())) };
        let new: Vec<char> = text.chars().collect();
        let mut t = self.text.borrow_mut();
        let (at, end) = (self.at.get(), (self.at.get() + new.len()).min(t.len()));
        self.at.set(at + new.len());
        t.splice(at..end, new);
        io(std::fs::write(&self.path, encoded(&t.iter().collect::<String>(), coding)), &self.path.to_string_lossy())?;
        Ok(Value::Bool(true))
    }

    fn take(&self, to: usize) -> Value {
        let from = self.at.replace(to);
        Value::str(self.text.borrow()[from..to].iter().collect::<String>())
    }
}

impl Object for TextFile {
    fn describe(&self) -> String {
        "text file".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        let n = value.to_int()?;
        let to = match name.to_ascii_lowercase().as_str() {
            "cursor" => n,
            "line" => self.line(n.max(0) as usize).map_or(-1, |l| l.0 as i64),
            "column" => self.line(self.here()).filter(|l| l.0 as i64 + n <= l.1 as i64).map_or(-1, |l| l.0 as i64 + n),
            _ => return fail(format!("{}: '{name}' cannot be assigned", self.describe())),
        };
        if self.go(to).truthy()? { Ok(()) } else { fail("that position is not in the file") }
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let (at, size) = (self.at.get(), self.text.borrow().len());
        let (start, end) = self.line(self.here()).unwrap_or((at, at));
        Ok(match name.to_ascii_lowercase().as_str() {
            "isendoffile" => Value::Bool(at >= size),
            "isendofline" => Value::Bool(at >= end),
            "readline" => {
                let next = self.line(self.here() + 1).map_or(size, |l| l.0);
                let line = self.take(end.max(at));
                self.at.set(next);
                line
            }
            "readall" => self.take(size),
            "readstring" => self.take((at + int(a, 0)?.max(0) as usize).min(size)),
            "readtosymbol" => {
                let wanted: Vec<char> = text(a, 0).chars().collect();
                let place = if wanted.is_empty() { None } else { self.text.borrow()[at..].windows(wanted.len()).position(|w| w == wanted) };
                place.map_or(Value::str(""), |i| self.take(at + i))
            }
            "linescount" => Value::Int(self.lines() as i64),
            "linelength" => match self.line(int(a, 0)?.max(0) as usize) {
                Some((from, to)) => Value::Int((to - from) as i64),
                None => return fail("the file does not have that line"),
            },
            "filelength" => Value::Int(size as i64),
            "cursor" => Value::Int(at as i64),
            "line" => Value::Int(self.here() as i64),
            "column" => Value::Int(if at > end { -1 } else { (at - start) as i64 }),
            "setposition" => match self.line(int(a, 0)?.max(0) as usize) {
                Some((from, to)) if (0..=(to - from) as i64).contains(&int(a, 1)?) => self.go(from as i64 + int(a, 1)?),
                _ => Value::Bool(false),
            },
            "skip" => self.go(at as i64 + int(a, 0)?),
            "skipline" => match usize::try_from(self.here() as i64 + int(a, 0)?).ok().and_then(|n| self.line(n)) {
                Some((from, _)) => self.go(from as i64),
                None => Value::Bool(false),
            },
            "skipspaces" => {
                let n = self.text.borrow()[at..].iter().take_while(|c| c.is_whitespace() || c.is_control()).count();
                self.at.set(at + n);
                Value::Bool(n > 0)
            }
            "write" => self.write(&text(a, 0))?,
            "writeline" => self.write(&format!("{}\r\n", text(a, 0)))?,
            "writeblanklines" => self.write(&"\r\n".repeat(int(a, 0)?.max(0) as usize))?,
            "close" => Value::Empty,
            _ => return fail(format!("a text file has no '{name}'")),
        })
    }
}

fn open_text(rt: &Runtime, path: &str, access: i64, coding: i64, over: bool) -> Res<Value> {
    if access == 11 {
        let path = readable(rt, path);
        let text = read_as(&path, coding)?.chars().collect();
        return Ok(Value::obj(TextFile { path, text: RefCell::new(text), at: Cell::new(0), coding: None }));
    }
    let (from, to) = (readable(rt, path), writable(rt, path)?);
    if !over && !from.is_file() {
        return fail(format!("{path}: does not exist"));
    }
    let text: Vec<char> = if over { vec![] } else { read_as(&from, coding)?.chars().collect() };
    let at = text.len();
    let file = TextFile { path: to, text: RefCell::new(text), at: Cell::new(at), coding: Some(coding) };
    if over {
        file.write("")?;
    }
    Ok(Value::obj(file))
}

// ---- what is said of a file, a folder or a drive --------------------------------------------------

/// Several objects, to go through them one by one.
struct Items {
    all: Vec<Rc<dyn Object>>,
    at: Cell<usize>,
}

fn items(all: Vec<Rc<dyn Object>>) -> Value {
    Value::obj(Items { all, at: Cell::new(0) })
}

/// Nothing when there are none, as TestComplete.
fn or_nothing(all: Vec<PathBuf>, folders: bool) -> Value {
    if all.is_empty() { Value::Empty } else { items(entries(all, folders)) }
}

fn entries(all: Vec<PathBuf>, folder: bool) -> Vec<Rc<dyn Object>> {
    all.into_iter().map(|path| Rc::new(Entry { path, folder }) as Rc<dyn Object>).collect()
}

impl Object for Items {
    fn describe(&self) -> String {
        "list of files".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let get = |i: usize| self.all.get(i).map(|o| Value::Obj(o.clone())).ok_or_else(|| Flow::Error("there are no more items".into()));
        match name.to_ascii_lowercase().as_str() {
            "count" => Ok(Value::Int(self.all.len() as i64)),
            "hasnext" => Ok(Value::Bool(self.at.get() < self.all.len())),
            "next" => get(self.at.replace(self.at.get() + 1)),
            "item" => get(int(a, 0)? as usize),
            "reset" => {
                self.at.set(0);
                Ok(Value::Empty)
            }
            "skip" => {
                self.at.set(self.at.get() + int(a, 0)?.max(0) as usize);
                get(self.at.get())
            }
            _ => fail(format!("a list of files has no '{name}'")),
        }
    }
}

/// A file or a folder.
struct Entry {
    path: PathBuf,
    folder: bool,
}

fn size_of(folder: &Path) -> u64 {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| if f.path().is_dir() { size_of(&f.path()) } else { f.metadata().map_or(0, |m| m.len()) }).sum()
}

fn short(path: &str) -> Res<String> {
    let mut out = [0u16; 1024];
    let n = unsafe { GetShortPathNameW(&HSTRING::from(path), Some(&mut out)) } as usize;
    if n == 0 || n > out.len() { fail(format!("{path}: does not exist")) } else { Ok(String::from_utf16_lossy(&out[..n])) }
}

impl Object for Entry {
    fn describe(&self) -> String {
        self.path.to_string_lossy().into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn assign(&self, rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        if !name.eq_ignore_ascii_case("attributes") {
            return fail(format!("{}: '{name}' cannot be assigned", self.describe()));
        }
        io(set_attributes(&writable(rt, &self.describe())?, value.to_int()?), &self.describe())
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let path = self.describe();
        let data = || io(self.path.metadata(), &path);
        let low = name.to_ascii_lowercase();
        // The same as the methods of `aqFile`, with this one before the rest.
        let with = |more: &[Value]| [&[Value::str(&path)], more].concat();
        Ok(match low.as_str() {
            "name" => Value::str(name_of(&self.path)),
            "namewithoutextension" if !self.folder => Value::str(self.path.file_stem().unwrap_or_default().to_string_lossy()),
            "path" => Value::str(&path),
            "exists" => Value::Bool(self.path.exists()),
            "size" => Value::Int(if self.folder { size_of(&self.path) } else { self.path.metadata().map_or(0, |m| m.len()) } as i64),
            "attributes" => Value::Int(data()?.file_attributes().into()),
            "datecreated" => date(data()?.created()),
            "datelastaccessed" => date(data()?.accessed()),
            "datelastmodified" => date(data()?.modified()),
            "shortpath" => Value::str(short(&path)?),
            "shortname" => Value::str(name_of(Path::new(&short(&path)?))),
            "drive" => drive(&path)?,
            "parentfolder" => self.path.parent().map_or(Value::Empty, |p| Value::obj(Entry { path: p.into(), folder: true })),
            "files" if self.folder => items(entries(found(rt, &format!("{path}\\*"), false, false), false)),
            "subfolders" if self.folder => items(entries(found(rt, &format!("{path}\\*"), true, false), true)),
            "isrootfolder" if self.folder => Value::Bool(self.path.parent().is_none()),
            "setattributes" if self.folder => code(set_attributes(&writable(rt, &path)?, int(a, 0)?)),
            "copy" | "move" | "rename" => transfer(rt, &with(a), self.folder, low != "copy")?,
            "delete" if self.folder => delete_folder(rt, &path, yes(a, 0, false)?)?,
            "versioninfo" if !self.folder => crate::binary::version(&self.path),
            "certificateinfo" if !self.folder => crate::binary::certificate(&self.path),
            "compare" | "delete" | "opentextfile" | "openbinaryfile" | "readwholetextfile" | "writetotextfile" | "setcreationtime" | "setlastaccesstime" | "setlastwritetime" | "setfileattributes" if !self.folder =>
                file(rt, &low, &with(a)).unwrap_or_else(|| fail(format!("a file has no '{name}'")))?,
            _ => return fail(format!("{} has no '{name}'", if self.folder { "a folder" } else { "a file" })),
        })
    }
}

struct Drive(String);

fn drive(path: &str) -> Res<Value> {
    match path.get(..2).filter(|p| p.ends_with(':')).or(Some(path).filter(|p| p.len() == 1 && p.as_bytes()[0].is_ascii_alphabetic())) {
        Some(p) => Ok(Value::obj(Drive(format!("{}:", p[..1].to_uppercase())))),
        None => fail(format!("'{path}' does not say any drive")),
    }
}

impl Object for Drive {
    fn describe(&self) -> String {
        self.0.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let root = HSTRING::from(format!("{}\\", self.0));
        let (mut free, mut total, mut serial, mut system) = (0u64, 0u64, 0u32, [0u16; 64]);
        let low = name.to_ascii_lowercase();
        if ["freespace", "totalsize"].contains(&low.as_str()) {
            unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None) }.map_err(|e| Flow::Error(format!("{}: {e}", self.0)))?;
        }
        if ["filesystem", "serialnumber"].contains(&low.as_str()) {
            unsafe { GetVolumeInformationW(&root, None, Some(&mut serial), None, None, Some(&mut system)) }.map_err(|e| Flow::Error(format!("{}: {e}", self.0)))?;
        }
        Ok(match low.as_str() {
            "driveletter" => Value::str(&self.0),
            "drivetype" => Value::Int(unsafe { GetDriveTypeW(&root) }.into()),
            "freespace" => Value::Int(free as i64),
            "totalsize" => Value::Int(total as i64),
            "serialnumber" => Value::Int(serial.into()),
            "filesystem" => Value::str(String::from_utf16_lossy(&system).trim_end_matches('\0')),
            "files" | "folders" => items(entries(found(rt, &format!("{}\\*", self.0), low == "folders", false), low == "folders")),
            _ => return fail(format!("a drive has no '{name}'")),
        })
    }
}

// ---- the objects ----------------------------------------------------------------------------------

/// `aqFile`
pub fn file(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    // The program may be writing it.
    app::finish(rt);
    let path = text(a, 0);
    let run = || -> Res<Value> {
        let data = || readable(rt, &path).metadata().map_err(|_| Flow::Error("Unable to open the file.".into()));
        Ok(match name {
            "fawrite" => Value::Int(10),
            "faread" => Value::Int(11),
            "fareadwrite" => Value::Int(12),
            "ctansi" => Value::Int(ANSI),
            "ctunicode" => Value::Int(UNICODE),
            "ctutf8" => Value::Int(UTF8),
            // Also a folder, as TestComplete.
            "exists" => Value::Bool(readable(rt, &path).exists()),
            // One that is not there is as if it had been deleted.
            "delete" => {
                let own = writable(rt, &path)?;
                Value::Bool(!own.exists() || std::fs::remove_file(own).is_ok())
            }
            "openbinaryfile" => crate::binary::open(rt, &path, a.get(1).map_or(Ok(11), Value::to_int)?, yes(a, 2, false)?)?,
            "opentextfile" => open_text(rt, &path, a.get(1).map_or(Ok(11), Value::to_int)?, a.get(2).map_or(Ok(UTF8), Value::to_int)?, yes(a, 3, false)?)?,
            "readwholetextfile" => Value::str(read_as(&readable(rt, &path), a.get(1).map_or(Ok(UTF8), Value::to_int)?)?),
            "writetotextfile" => {
                let (over, there) = (yes(a, 3, false)?, readable(rt, &path).is_file());
                if !over && !there || over && !writable(rt, &path)?.parent().is_none_or(|f| f.as_os_str().is_empty() || f.is_dir()) {
                    return Ok(Value::Bool(false));
                }
                let Value::Obj(f) = open_text(rt, &path, 10, a.get(2).map_or(Ok(UTF8), Value::to_int)?, over)? else { unreachable!() };
                f.invoke(rt, "Write", &[arg(a, 1)])?
            }
            "create" => code(std::fs::File::create_new(writable(rt, &path)?).map(drop)),
            "compare" => {
                let bytes = |p: &str| std::fs::read(readable(rt, p)).map_err(|_| Flow::Error("Unable to open the file.".into()));
                Value::Bool(bytes(&path)? == bytes(&text(a, 1))?)
            }
            "copy" => transfer(rt, a, false, false)?,
            "move" | "rename" => transfer(rt, a, false, true)?,
            "getsize" => Value::Int(data()?.len() as i64),
            "getfileattributes" => Value::Int(data()?.file_attributes().into()),
            "setfileattributes" => code(set_attributes(&writable(rt, &path)?, int(a, 1)?)),
            "getcreationtime" => date(data()?.created()),
            "getlastaccesstime" => date(data()?.accessed()),
            "getlastwritetime" => date(data()?.modified()),
            "setcreationtime" | "setlastaccesstime" | "setlastwritetime" => {
                let t = moment(crate::host::date_of(&arg(a, 1))?)?;
                Value::Bool(done(rt, set_time(&writable(rt, &path)?, name, t), &path))
            }
            _ => return Err(Flow::Continue),
        })
    };
    known(run())
}

/// `aqFileSystem`
pub fn file_system(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    app::finish(rt);
    let path = text(a, 0);
    let straight = path.replace('/', "\\");
    let p = Path::new(&path);
    let run = || -> Res<Value> {
        Ok(match name {
            "fareadonly" => Value::Int(1),
            "fahidden" => Value::Int(2),
            "fasystem" => Value::Int(4),
            "faarchive" => Value::Int(32),
            "fanormal" => Value::Int(128),
            "fatemporary" => Value::Int(256),
            "fadirectory" => Value::Int(16),
            "fadevice" => Value::Int(64),
            "fasparsefile" => Value::Int(512),
            "fareparsepoint" => Value::Int(1024),
            "facompressed" => Value::Int(2048),
            "faencrypted" => Value::Int(16384),
            "favirtual" => Value::Int(65536),
            // The number of the error of Windows, or 0. It is not kept for the next time that somebody signs in unless it is said so.
            "mapnetworkdrive" => {
                if rt.config.settings.away.network {
                    return fail("MapNetworkDrive: the tests must not reach other computers");
                }
                let wide = |t: String| HSTRING::from(t);
                let (local, remote, user, password) = (wide(path.clone()), wide(text(a, 1)), a.get(2).filter(|v| !v.is_empty()).map(|v| wide(v.text())), a.get(3).filter(|v| !v.is_empty()).map(|v| wide(v.text())));
                let of = |t: &HSTRING| windows::core::PWSTR(t.as_ptr().cast_mut());
                let what = NETRESOURCEW { dwType: RESOURCETYPE_DISK, lpLocalName: of(&local), lpRemoteName: of(&remote), ..Default::default() };
                let or_null = |t: &Option<HSTRING>| t.as_ref().map_or(windows::core::PCWSTR::null(), |t| windows::core::PCWSTR(t.as_ptr()));
                Value::Int(unsafe { WNetAddConnection2W(&what, or_null(&password), or_null(&user), if yes(a, 4, false)? { CONNECT_UPDATE_PROFILE } else { NET_CONNECT_FLAGS(0) }) }.0.into())
            }
            "disconnectnetworkdrive" => Value::Int(unsafe { WNetCancelConnection2W(&HSTRING::from(&path), if yes(a, 2, false)? { CONNECT_UPDATE_PROFILE } else { NET_CONNECT_FLAGS(0) }, yes(a, 1, false)?) }.0.into()),
            "faoffline" => Value::Int(4096),
            "fanotcontentindexed" => Value::Int(8192),
            "fattrset" => Value::Int(0),
            "fattrinvert" => Value::Int(1),
            "fattrfree" => Value::Int(2),
            "exists" => Value::Bool(readable(rt, &path).exists()),
            // Nothing is this folder.
            "includetrailingbackslash" if path.is_empty() => Value::str(".\\"),
            "includetrailingbackslash" => Value::str(format!("{}\\", path.trim_end_matches('\\'))),
            "excludetrailingbackslash" => Value::str(path.trim_end_matches('\\')),
            // `.git` is all extension.
            "getfileextension" => Value::str(name_of(p).rsplit_once('.').map_or("", |n| n.1)),
            "getfilename" => Value::str(if straight.ends_with('\\') { String::new() } else { name_of(p) }),
            "getfilenamewithoutextension" => Value::str(p.file_stem().unwrap_or_default().to_string_lossy()),
            // What Windows does not take in a name, and a `/` without a drive, are wrong. A name without a folder is in the current one; an empty one, in that above it.
            "getfilefolder" if path.strip_prefix(r"\\?\").unwrap_or(&path).char_indices().any(|(i, c)| matches!(c, '*' | '?' | '"' | '<' | '>' | '|') || c == ':' && i != 1)
                || path.contains('/') && path.get(1..2) != Some(":") && !path.starts_with(['/', '\\']) => return fail("Wrong file path."),
            "getfilefolder" if path.len() == 2 && path.ends_with(':') => Value::str(format!("{path}\\")),
            "getfilefolder" if path.is_empty() => Value::str(format!("{}\\", io(std::env::current_dir(), "current folder")?.parent().map_or_else(String::new, |p| p.to_string_lossy().trim_end_matches('\\').to_string()))),
            "getfilefolder" => Value::str(match straight.rfind('\\') {
                Some(i) => straight[..=i].to_string(),
                None => format!("{}\\", io(std::env::current_dir(), "current folder")?.to_string_lossy().trim_end_matches('\\')),
            }),
            // Without one, that of the current folder. One of a network has none.
            "getfiledrive" => {
                let whole = if p.components().next().is_some_and(|c| matches!(c, Component::Prefix(_))) { p.to_path_buf() } else { io(std::env::current_dir(), "current folder")? };
                Value::str(match whole.components().next() { Some(Component::Prefix(x)) if !whole.as_os_str().to_string_lossy().starts_with("\\\\") => x.as_os_str().to_string_lossy().into_owned(), _ => String::new() })
            }
            "expandfilename" | "expanduncfilename" => Value::str(io(std::path::absolute(p), &path)?.to_string_lossy()),
            "getrelativepath" => Value::str(relative(&path, &text(a, 1))?),
            "getshortpathname" => Value::str(short(&readable(rt, &path).to_string_lossy())?),
            "getcurrentfolder" => Value::str(io(std::env::current_dir(), "current folder")?.to_string_lossy()),
            "setcurrentfolder" => Value::Bool(std::env::set_current_dir(p).is_ok()),
            "createtempfilename" => {
                let folder = a.get(1).filter(|v| !v.is_empty()).map_or_else(|| std::env::temp_dir().to_string_lossy().into_owned(), Value::text);
                let extension = if path.is_empty() { "tmp" } else { &path };
                let id = std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), std::time::Instant::now());
                Value::str(format!("{}\\{id:016x}.{extension}", folder.trim_end_matches('\\')))
            }
            // One that is not there is as if it had been deleted.
            "deletefile" => Value::Bool(found(rt, &writable(rt, &path)?.to_string_lossy(), false, false).iter().map(|f| done(rt, std::fs::remove_file(f), &f.to_string_lossy())).fold(true, |x, y| x && y)),
            "deletefolder" => delete_folder(rt, &path, yes(a, 1, false)?)?,
            "copyfile" => transfer(rt, a, false, false)?,
            "movefile" | "renamefile" => transfer(rt, a, false, true)?,
            "copyfolder" => transfer(rt, a, true, false)?,
            "movefolder" | "renamefolder" => transfer(rt, a, true, true)?,
            "createfolder" => {
                // Only the last one, and the number of the error of Windows when it was there already or the one that has to have it is not.
                let own = writable(rt, &path)?;
                code(std::fs::create_dir(own))
            }
            "findfiles" | "findfolders" => {
                let folders = name == "findfolders";
                or_nothing(found(rt, &format!("{}\\{}", path.trim_end_matches('\\'), text(a, 1)), folders, yes(a, 2, false)?), folders)
            }
            "getfileinfo" | "getfolderinfo" => {
                let (folder, clean) = (name == "getfolderinfo", path.trim_end_matches('\\'));
                let there = readable(rt, if clean.ends_with(':') { &path } else { clean });
                if !(if folder { there.is_dir() } else { there.is_file() }) {
                    return fail(if folder { "Unable to open the folder." } else { "The specified file does not exist." });
                }
                Value::obj(Entry { path: there, folder })
            }
            "getdriveinfo" => drive(&path)?,
            "drives" => items((b'A'..=b'Z').map(|l| format!("{}:", l as char)).filter(|d| Path::new(&format!("{d}\\")).exists()).map(|d| Rc::new(Drive(d)) as Rc<dyn Object>).collect()),
            "checkattributes" => Value::Bool(i64::from(io(readable(rt, &path).metadata(), &path)?.file_attributes()) & int(a, 1)? == int(a, 1)?),
            "changeattributes" => {
                let own = writable(rt, &path)?;
                let (now, n) = (i64::from(io(own.metadata(), &path)?.file_attributes()), int(a, 1)?);
                let new = match int(a, 2)? { 0 => now & !128 | n, 1 => now ^ n, 2 => now & !n, _ => return fail("unknown action for the attributes") };
                code(set_attributes(&own, if new == 0 { 128 } else { new }))
            }
            _ => return Err(Flow::Continue),
        })
    };
    known(run())
}

fn known(r: Res<Value>) -> Option<Res<Value>> {
    match r {
        Err(Flow::Continue) => None,
        r => Some(r),
    }
}

/// `aqEnvironment`, `aqUtils`, `aqPerformance` and `aqTestCase`.
pub fn other(rt: &Runtime, object: &str, name: &str, a: &[Value]) -> Option<Res<Value>> {
    let counter = |i: usize| a.get(i).filter(|v| !v.is_empty()).map_or("DefaultCounter".into(), Value::text);
    let passed = |c: &str| rt.counters.borrow().get(&c.to_lowercase()).map(|t| t.elapsed().as_millis() as i64).ok_or_else(|| Flow::Error(format!("the counter '{c}' is not running")));
    let run = || -> Res<Value> {
        Ok(match (object, name) {
            ("aqenvironment", "getwinplatform") => Value::Int(2),
            ("aqenvironment", "getwinmajorversion" | "getwinminorversion" | "getwinversionbuild") => {
                let v = windows::System::Profile::AnalyticsInfo::VersionInfo().and_then(|v| v.DeviceFamilyVersion()).map_err(|e| Flow::Error(e.to_string()))?;
                let v: u64 = v.to_string().parse().unwrap_or(0);
                Value::Int((v >> if name.contains("major") { 48 } else if name.contains("minor") { 32 } else { 16 } & 0xffff) as i64)
            }
            ("aqenvironment", "getwinadditionalinfo") => Value::str(""),
            // With eight digits: that of the keyboard and that of the language. A window that is not there has none.
            ("aqenvironment", "getkeyboardlayout") => {
                use windows::Win32::UI::{Input::KeyboardAndMouse::GetKeyboardLayout, WindowsAndMessaging::GetWindowThreadProcessId};
                let thread = unsafe { GetWindowThreadProcessId(windows::Win32::Foundation::HWND(int(a, 0)? as isize as *mut _), None) };
                let of = if thread == 0 { 0xffff } else { unsafe { GetKeyboardLayout(thread) }.0 as usize as u32 };
                Value::str(format!("{of:08x}"))
            }
            ("aqenvironment", "setkeyboardlayout") => Value::Bool(layout(int(a, 0)?, int(a, 1)?)),
            // Those of TestComplete, that are not here.
            ("aqenvironment", "isplugininstalled" | "isscriptextensioninstalled") => Value::Bool(false),
            ("aqenvironment", "getlocaleinfo") => match locale(int(a, 0)?, int(a, 1)?) {
                Some(t) => Value::str(t),
                None => return fail("The requested information about the locale cannot be obtained."),
            },
            // `LOCALE_SLANGUAGE` of the one of the system.
            ("aqenvironment", "languagefornonunicodeprograms") => Value::str(locale(unsafe { windows::Win32::Globalization::GetSystemDefaultLCID() }.into(), 2).unwrap_or_default()),
            ("aqutils", "isvalidident") => {
                let t = text(a, 0);
                Value::Bool(!t.is_empty() && !t.starts_with(|c: char| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            }
            ("aqutils", "syserrormessage") => Value::str(windows::core::HRESULT::from_win32(int(a, 0)? as u32).message().trim_end()),
            ("aqutils", "win32check") => if arg(a, 0).truthy()? { Value::Bool(true) } else { return fail("A call to an OS function failed.") },
            // By its name or by its number. TestComplete looks among those of 32 bits unless it is said so.
            ("aqutils", "getcomserverpath") => {
                let name = text(a, 0);
                let base = if yes(a, 1, false)? { "CLSID" } else { "WOW6432Node\\CLSID" };
                let read = |key: String| crate::machine::class_value(&key);
                let id = if name.starts_with('{') { Some(name) } else { read(format!("{name}\\CLSID")) };
                let found = id.and_then(|id| read(format!("{base}\\{id}\\InprocServer32")).or_else(|| read(format!("{base}\\{id}\\LocalServer32"))));
                Value::str(found.unwrap_or_default())
            }
            // Nobody is listening.
            ("aqutils", "beep") => Value::Empty,
            ("aqperformance", "start") => {
                let c = counter(0);
                let before = rt.counters.borrow_mut().insert(c.to_lowercase(), std::time::Instant::now()).is_some();
                if before && yes(a, 1, true)? {
                    rt.log.as_testcomplete(|| Some(format!("The performance counter '{c}' was started earlier.")));
                    rt.note(Level::Warning, format!("the counter '{c}' was already running: it starts again"), "");
                }
                Value::Empty
            }
            ("aqperformance", "value") => Value::Int(passed(&counter(0))?),
            ("aqperformance", "check") => {
                let (most, c) = (int(a, 0)?, counter(2));
                let (now, what) = (passed(&c)?, a.get(1).map(Value::text).filter(|t| !t.is_empty()).unwrap_or(most.to_string()));
                let right = now <= most;
                rt.log.as_testcomplete(|| Some(format!("The checkpoint '{what}' for the performance counter '{c}' {}.", if right { "passed" } else { "failed" })));
                rt.note(if right { Level::Checkpoint } else { Level::Error }, format!("{what}: {now} ms in the counter '{c}', of {most} at most"), "");
                Value::Bool(right)
            }
            // In the log, a folder with that name.
            ("aqtestcase", "begin") => {
                rt.begin_own_case(&text(a, 0))?;
                rt.log.as_testcomplete(|| Some(format!("Test case: {}", text(a, 0))));
                rt.log.as_case();
                rt.open_folder(&text(a, 0), "");
                Value::Empty
            }
            ("aqtestcase", "end") => {
                rt.end_case();
                rt.close_folder();
                Value::Empty
            }
            ("aqtestcase", "currenttestcase") => Value::obj(TestCase(rt.log.results.borrow().last().map(|r| r.name.clone()).unwrap_or_default())),
            _ => return Err(Flow::Continue),
        })
    };
    known(run())
}

/// What Windows knows of a language and its country, by the numbers of both.
/// Asks the windows of a process to use another keyboard, among those that this user has. Says whether there is one of that language.
fn layout(process: i64, language: i64) -> bool {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::{Input::KeyboardAndMouse::{GetKeyboardLayoutList, HKL}, WindowsAndMessaging::{PostMessageW, WM_INPUTLANGCHANGEREQUEST}};
    let mut all = [HKL::default(); 64];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut all)) }.clamp(0, 64) as usize;
    let Some(one) = all[..n].iter().find(|k| k.0 as usize as i64 & 0xffff == language) else { return false };
    let windows = crate::app::windows_of_number(process as u32);
    windows.iter().filter(|h| unsafe { PostMessageW(Some(**h), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(one.0 as isize)) }.is_ok()).count() > 0
}

fn locale(which: i64, what: i64) -> Option<String> {
    let mut out = [0u16; 512];
    let n = unsafe { windows::Win32::Globalization::GetLocaleInfoW(u32::try_from(which).ok()?, u32::try_from(what).ok()?, Some(&mut out)) };
    (n > 0).then(|| String::from_utf16_lossy(&out[..n as usize]).trim_end_matches('\0').to_string())
}

struct TestCase(String);

impl Object for TestCase {
    fn describe(&self) -> String {
        self.0.clone()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        if name.eq_ignore_ascii_case("name") { Ok(Value::str(&self.0)) } else { fail(format!("a test has no '{name}'")) }
    }
}

/// `aqObject`, except for its checks.
pub fn object(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    let run = || -> Res<Value> {
        let of = || match arg(a, 0) { Value::Obj(o) => Ok(o), _ => fail(format!("aqObject.{name}: it is not an object")) };
        Ok(match name {
            "emptyvariant" => Value::Empty,
            "emptyobject" => Value::Null,
            "saveobjectsnapshottofile" => Value::Bool(crate::snapshot::save(rt, a)?),
            "getproperties" | "getmethods" | "getfields" => {
                use crate::listed::{Kind, list};
                list(rt, &of()?, match name { "getproperties" => Kind::Property, "getmethods" => Kind::Method, _ => Kind::Field })?
            }
            "getpropertyvalue" | "callmethod" => crate::absent::asked(rt, &of()?, &text(a, 1), a.get(2..).unwrap_or(&[]))?,
            "issupported" => Value::Bool(crate::app::supports(rt, &of()?, &text(a, 1))?),
            "setpropertyvalue" => {
                let (value, before) = a.get(2..).and_then(|r| r.split_last()).ok_or_else(|| Flow::Error("aqObject.SetPropertyValue: the value is missing".into()))?;
                crate::absent::assigned(rt, &of()?, &text(a, 1), before, value.clone())?;
                Value::Bool(true)
            }
            // The numbers of the variants of Windows.
            "getvartype" => Value::Int(match arg(a, 0) {
                Value::Empty => 0, Value::Null => 1, Value::Int(n) if i32::try_from(n).is_ok() => 3, Value::Int(_) => 20, Value::Float(_) => 5, Value::Date(_) => 7, Value::Str(_) => 8, Value::Obj(_) => 9,
                Value::Bool(_) => 11, Value::List(_) => 0x200c,
            }),
            // None of the objects of here has any: `Events` answers those of a test.
            "getevents" => items(vec![]),
            "raiseevent" => Value::Bool(false),
            _ => match VARIANTS.iter().find(|v| v.0 == name) {
                Some(v) => Value::Int(v.1),
                None => return Err(Flow::Continue),
            },
        })
    };
    known(run())
}

/// `aqObject.varInteger` and the like: the kinds of values of Windows.
const VARIANTS: [(&str, i64); 21] = [
    ("varempty", 0), ("varnull", 1), ("varsmallint", 2), ("varinteger", 3), ("varsingle", 4), ("vardouble", 5), ("varcurrency", 6), ("vardate", 7), ("varolestr", 8), ("vardispatch", 9), ("varerror", 10), ("varboolean", 11),
    ("varvariant", 12), ("varunknown", 13), ("varshortint", 16), ("varbyte", 17), ("varword", 18), ("varlongword", 19), ("varint64", 20), ("vararray", 8192), ("varbyref", 16384),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ways_between_folders() {
        assert_eq!(relative(r"C:\a\b\", r"C:\a\c\x.txt").unwrap(), r"..\c\x.txt");
        assert_eq!(relative(r"C:\a", r"C:\A\x.txt").unwrap(), r".\x.txt");
        assert!(relative(r"C:\a", r"D:\x.txt").is_err());
    }

    #[test]
    fn texts_in_each_code() {
        assert_eq!(encoded("a€ñ★", ANSI), [b'a', 0x80, 0xf1, b'?']);
        assert_eq!(encoded("ñ", UNICODE), [0xff, 0xfe, 0xf1, 0]);
        assert_eq!(encoded("ñ", UTF8), [0xef, 0xbb, 0xbf, 0xc3, 0xb1]);
        // In winter and in summer.
        for d in [46000.5, 46200.25] {
            let Value::Date(back) = date(Ok(moment(d).unwrap())) else { panic!() };
            assert!((back - d).abs() < 1e-6);
        }
    }
}
