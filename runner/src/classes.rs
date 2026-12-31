//! `JavaClasses`: the classes of Java that the project has chosen in its page `Java Bridge`. They are in a Java of its own, with `agent/java/Classes.java`, that the runner opens the first time
//! that a script asks for one. What is asked is in `net.rs`, as for `dotNET`; here is that program.

use crate::agent::Val;
use crate::pdf;
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Res, Value, fail};
use openguitest_formats::properties::Java;
use std::cell::RefCell;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

/// What it says when it is ready.
const READY: [u8; 8] = *b"\x01OGTJAV\x02";
const MISSING: &str = "JavaClasses needs Java 8 or later, that is not in this computer or is not found: it can be said where it is with 'java' in runner.ini, or with --java";
const GONE: &str = "JavaClasses: the Java of the scripts has ended, and what it had is lost";

/// That Java, open.
pub struct Link {
    child: Child,
    to: Option<Box<dyn Write>>,
    from: Receiver<Vec<u8>>,
}

impl Drop for Link {
    fn drop(&mut self) {
        // It ends by itself when nobody is at the other side.
        self.to = None;
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

impl Link {
    fn open(java: &Path) -> Result<Link, String> {
        const NO_WINDOW: u32 = 0x0800_0000;
        let jar = crate::parts::find("agent.jar")?;
        let mut child = Command::new(java).arg("-cp").arg(jar).arg("Classes").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().map_err(|e| format!("{}: {e}", java.display()))?;
        crate::library::tie(&child);
        let (to, mut out) = (child.stdin.take().ok_or("it has no input")?, child.stdout.take().ok_or("it has no output")?);
        let (send, from) = channel();
        std::thread::spawn(move || {
            let mut seen = [0u8; 8];
            while seen != READY {
                let mut one = [0];
                if out.read_exact(&mut one).is_err() {
                    return;
                }
                seen.rotate_left(1);
                seen[7] = one[0];
            }
            // That it is ready is its first answer.
            let _ = send.send(vec![]);
            let mut size = [0; 4];
            while out.read_exact(&mut size).is_ok() {
                let mut answer = vec![0; u32::from_le_bytes(size) as usize];
                if out.read_exact(&mut answer).is_err() || send.send(answer).is_err() {
                    return;
                }
            }
        });
        Ok(Link { child, to: Some(Box::new(to)), from })
    }

    /// The next thing that it says, for as long as the test may last.
    fn hear(&mut self, rt: Option<&Runtime>) -> Res<Vec<u8>> {
        loop {
            match self.from.recv_timeout(Duration::from_millis(100)) {
                Ok(answer) => return Ok(answer),
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(Err(e)) = rt.map(Runtime::over) {
                        let _ = self.child.kill();
                        self.to = None;
                        return Err(e);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.to = None;
                    return fail(GONE);
                }
            }
        }
    }

    pub fn ask(&mut self, rt: Option<&Runtime>, request: &Val) -> Res<Val> {
        let sent = self.to.as_mut().is_some_and(|to| to.write_all(&crate::agent::framed(request)).and_then(|()| to.flush()).is_ok());
        if !sent {
            return fail(GONE);
        }
        let answer = self.hear(rt)?;
        crate::agent::parsed(&answer).ok_or_else(|| Flow::Error("the answer of Java is not valid".into()))
    }
}

struct Open {
    /// Those of the project that asked for them, and where they are looked for.
    java: Java,
    dir: PathBuf,
    link: Rc<RefCell<Link>>,
    root: i32,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// The java.exe that is said, by its file or by its folder, or the first one that there is: that of JAVA_HOME, the one that is installed or that of the PATH.
fn found(wanted: Option<&str>) -> Result<PathBuf, String> {
    let inside = |f: &Path| [f.to_path_buf(), f.join(r"bin\java.exe"), f.join("java.exe")].into_iter().find(|f| f.is_file());
    if let Some(w) = wanted {
        return inside(Path::new(w)).ok_or_else(|| format!("JavaClasses: there is no Java in {w}"));
    }
    let installed = ["JDK", "JRE", "Java Development Kit", "Java Runtime Environment"].into_iter().filter_map(|k| {
        let key = format!(r"SOFTWARE\JavaSoft\{k}");
        let version = crate::python::registry(HKEY_LOCAL_MACHINE, &key, "CurrentVersion")?;
        crate::python::registry(HKEY_LOCAL_MACHINE, &format!(r"{key}\{version}"), "JavaHome").map(PathBuf::from)
    });
    let path = std::env::var_os("PATH").unwrap_or_default();
    let all = std::env::var_os("JAVA_HOME").map(PathBuf::from).into_iter().chain(installed).chain(std::env::split_paths(&path));
    all.filter(|f| f.is_absolute()).find_map(|f| inside(&f)).ok_or_else(|| MISSING.into())
}

/// Opens it if it is not, with the classes of the project, and gives the number of all of them.
fn opened(rt: &Runtime) -> Res<(Rc<RefCell<Link>>, i32)> {
    let java = &rt.project.java;
    let known = OPEN.with_borrow(|o| o.as_ref().filter(|o| o.java == *java && o.dir == rt.project.dir && o.link.borrow().to.is_some()).map(|o| (o.link.clone(), o.root)));
    if let Some(k) = known {
        return Ok(k);
    }
    OPEN.set(None);
    let program = found(rt.config.settings.java.as_deref()).map_err(Flow::Error)?;
    let mut link = Link::open(&program).map_err(Flow::Error)?;
    link.hear(Some(rt)).map_err(|e| if let Flow::Error(_) = e { Flow::Error(format!("JavaClasses: {} does not start. It has to be Java 8 or later", program.display())) } else { e })?;
    let texts = |l: Vec<String>| Val::List(l.into_iter().map(Val::Str).collect());
    // Those that are not a whole path are from the folder of the project.
    let paths = java.paths.iter().map(|p| rt.project.dir.join(p).to_string_lossy().into_owned()).collect();
    let said = link.ask(Some(rt), &Val::List(vec![Val::Int(crate::net::OPEN.into()), Val::Int(0), Val::Str(String::new()), Val::Str(String::new()), Val::List(vec![texts(java.classes.clone()), texts(paths)])]))?;
    let Some([Val::Int(0), Val::List(all)]) = said.list().get(..2) else { return fail(format!("JavaClasses: {}", said.list().get(1).map_or("Java did not answer", Val::str))) };
    for w in all.get(1).map_or(&[][..], Val::list) {
        rt.log.add(Level::Warning, format!("Java Bridge: {}", w.str()), "");
    }
    let (link, root) = (Rc::new(RefCell::new(link)), all.first().map_or(0, Val::int) as i32);
    OPEN.set(Some(Open { java: java.clone(), dir: rt.project.dir.clone(), link: link.clone(), root }));
    Ok((link, root))
}

/// `JavaClasses.java_util`. The text of a PDF is read also without Java, with the classes of PDFBox that do it: when they cannot be reached, they are those of `pdf.rs`.
pub fn call(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
    let own = name.to_ascii_lowercase().starts_with("org_apache_pdfbox");
    if rt.project.java.classes.is_empty() {
        return if own { pdf::java(name) } else { fail(format!("JavaClasses.{name} is not there: the project has no class in its page Java Bridge")) };
    }
    match opened(rt) {
        Err(Flow::Error(_)) if own => pdf::java(name),
        Err(e) => Err(e),
        Ok((link, root)) => crate::net::of_java(rt, link, root, name, a).or_else(|e| match e {
            Flow::Error(m) if own && m.starts_with("Undeclared identifier") => pdf::java(name),
            Flow::Error(m) if m.starts_with("Undeclared identifier") => fail(format!("{m}. The classes of JavaClasses are those of the page Java Bridge of the project")),
            e => Err(e),
        }),
    }
}

/// Ends it, that has its files open.
#[cfg(test)]
pub fn close() {
    OPEN.set(None);
}

/// All of them, for who asks for its members.
pub fn root(rt: &Runtime) -> Res<(Rc<RefCell<Link>>, i32)> {
    if rt.project.java.classes.is_empty() {
        return fail("the project has no class in its page Java Bridge");
    }
    opened(rt)
}
