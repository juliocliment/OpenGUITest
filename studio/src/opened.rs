//! A program that is opened to talk with it by its input and its output: the runner. A part of this same program can take its place, that hears and says the same: with it,
//! what is around the runner is tested without opening anything.

use std::ffi::{OsStr, OsString};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

const NO_WINDOW: u32 = 0x0800_0000;

/// What the one that takes the place of a program has: what it was asked for, its input and its two outputs.
pub struct Talk {
    pub args: Vec<String>,
    pub input: Box<dyn BufRead + Send>,
    pub output: Box<dyn Write + Send>,
    pub errors: Box<dyn Write + Send>,
    gone: Arc<AtomicBool>,
}

impl Talk {
    /// Somebody has ended it, and nobody hears it any more.
    pub fn is_over(&self) -> bool {
        self.gone.load(Ordering::Relaxed)
    }
}

/// Gives the code with which it ends.
pub type Player = Arc<dyn Fn(Talk) -> i32 + Send + Sync>;

static PLAYERS: Mutex<Vec<(PathBuf, Player)>> = Mutex::new(Vec::new());

/// Something of this program does as the runner of a folder, for the tests.
pub fn play(folder: &Path, player: impl Fn(Talk) -> i32 + Send + Sync + 'static) {
    let mut all = PLAYERS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|p| p.0 != folder);
    all.push((folder.into(), Arc::new(player)));
}

pub(crate) fn player(folder: &Path) -> Option<Player> {
    PLAYERS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|p| p.0 == folder).map(|p| p.1.clone())
}

#[derive(Clone)]
enum What {
    Program(PathBuf),
    Player(Player),
}

/// What is going to be opened, and with what.
#[derive(Clone)]
pub struct Order {
    what: What,
    args: Vec<OsString>,
}

impl Order {
    pub fn new(program: impl Into<PathBuf>) -> Order {
        Order { what: What::Program(program.into()), args: vec![] }
    }

    pub fn played(player: Player) -> Order {
        Order { what: What::Player(player), args: vec![] }
    }

    pub fn arg(mut self, a: impl AsRef<OsStr>) -> Order {
        self.args.push(a.as_ref().into());
        self
    }

    pub fn args<T: AsRef<OsStr>>(mut self, all: impl IntoIterator<Item = T>) -> Order {
        self.args.extend(all.into_iter().map(|a| a.as_ref().to_os_string()));
        self
    }

    /// Without a window, and with its input and its outputs for whoever opens it.
    pub fn open(self) -> io::Result<Opened> {
        match self.what {
            What::Program(p) => {
                let mut c = Command::new(p).args(self.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(NO_WINDOW).spawn()?;
                let (input, output, errors) = (c.stdin.take(), c.stdout.take(), c.stderr.take());
                Ok(Opened {
                    input: input.map(|i| Box::new(i) as _), output: output.map(|o| Box::new(o) as _), errors: errors.map(|e| Box::new(e) as _), way: Way::Program(c),
                })
            }
            What::Player(p) => {
                let ((hears, input), (output, says), (errors, complains)) = (io::pipe()?, io::pipe()?, io::pipe()?);
                let gone = Arc::new(AtomicBool::new(false));
                let args = self.args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
                let talk = Talk { args, input: Box::new(BufReader::new(hears)), output: Box::new(says), errors: Box::new(complains), gone: gone.clone() };
                let (send, ended) = channel();
                std::thread::spawn(move || {
                    let _ = send.send(p(talk));
                });
                Ok(Opened { input: Some(Box::new(input)), output: Some(Box::new(output)), errors: Some(Box::new(errors)), way: Way::Player { ended, gone, code: None } })
            }
        }
    }

    /// Opens it with something in its input, and waits until it ends.
    pub fn ask(self, text: &str) -> io::Result<Said> {
        self.open()?.finish(text)
    }
}

/// What it has said at the end.
pub struct Said {
    /// Nothing, when somebody ended it.
    pub code: Option<i32>,
    pub output: String,
    pub errors: String,
}

impl Said {
    pub fn is_right(&self) -> bool {
        self.code == Some(0)
    }
}

enum Way {
    Program(Child),
    Player { ended: Receiver<i32>, gone: Arc<AtomicBool>, code: Option<i32> },
}

pub struct Opened {
    pub input: Option<Box<dyn Write + Send>>,
    pub output: Option<Box<dyn Read + Send>>,
    pub errors: Option<Box<dyn Read + Send>>,
    way: Way,
}

impl Opened {
    /// The code with which it has ended, when it has.
    pub fn code(&mut self) -> Option<i32> {
        match &mut self.way {
            Way::Program(c) => c.try_wait().ok().flatten().map(|s| s.code().unwrap_or(1)),
            Way::Player { ended, code, .. } => {
                if code.is_none() {
                    *code = match ended.try_recv() {
                        Ok(c) => Some(c),
                        // It broke.
                        Err(TryRecvError::Disconnected) => Some(101),
                        Err(TryRecvError::Empty) => None,
                    };
                }
                *code
            }
        }
    }

    pub fn end(&mut self) {
        match &mut self.way {
            Way::Program(c) => drop(c.kill()),
            Way::Player { gone, code, .. } => {
                gone.store(true, Ordering::Relaxed);
                code.get_or_insert(1);
            }
        }
    }

    /// Gives it a text and waits until it ends. One that does not want it may have ended before: what it has said is what matters.
    pub fn finish(mut self, text: &str) -> io::Result<Said> {
        let read = |from: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
            let mut all = vec![];
            let _ = from.map(|mut f| f.read_to_end(&mut all));
            String::from_utf8_lossy(&all).into_owned()
        });
        let (output, errors) = (read(self.output.take()), read(self.errors.take()));
        if let Some(mut i) = self.input.take() {
            let _ = i.write_all(text.as_bytes());
        }
        let code = match &mut self.way {
            Way::Program(c) => c.wait()?.code(),
            Way::Player { ended, .. } => Some(ended.recv().unwrap_or(101)),
        };
        Ok(Said { code, output: output.join().unwrap_or_default(), errors: errors.join().unwrap_or_default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_the_program_does_as_another_one() {
        let echo = |mut t: Talk| {
            let mut all = String::new();
            t.input.read_to_string(&mut all).unwrap();
            writeln!(t.output, "{} {}", t.args.join("+"), all.len()).unwrap();
            writeln!(t.errors, "wrong").unwrap();
            3
        };
        let order = Order::played(Arc::new(echo)).arg("a").args(["b", "c d"]);
        let said = order.clone().ask("12345").unwrap();
        assert_eq!((said.code, said.is_right(), said.output.as_str(), said.errors.as_str()), (Some(3), false, "a+b+c d 5\n", "wrong\n"));
        // It is ended before it does by itself, and it knows it.
        let waits = |t: Talk| {
            while !t.is_over() {
                std::thread::yield_now();
            }
            0
        };
        let mut o = Order::played(Arc::new(waits)).open().unwrap();
        assert_eq!(o.code(), None);
        o.end();
        assert_eq!(o.code(), Some(1));
        assert!(Order::new("there is no such program.exe").open().is_err());
        // Each folder has its own.
        let folder = Path::new("a folder of the tests of `opened`");
        assert!(player(folder).is_none());
        play(folder, |_| 7);
        assert_eq!(Order::played(player(folder).unwrap()).ask("").unwrap().code, Some(7));
    }

    #[test]
    #[ignore = "opens other programs"]
    fn another_program_is_heard_and_ended() {
        let said = Order::new("findstr.exe").arg("b").ask("abc\nxyz\n").unwrap();
        assert_eq!((said.code, said.output.trim(), said.errors.as_str()), (Some(0), "abc", ""));
        let mut o = Order::new("findstr.exe").arg("b").open().unwrap();
        assert_eq!(o.code(), None);
        o.end();
        while o.code().is_none() {
            std::thread::yield_now();
        }
        assert_eq!(o.code(), Some(1));
    }
}
