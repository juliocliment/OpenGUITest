//! Pictures of a run. They are written as they are taken, by another thread: with one for each step there may be thousands,
//! and compressing one takes longer than taking it.

use crate::screen::{Picture, Seen};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Sender, SyncSender, channel, sync_channel};
use std::time::{Duration, Instant};

enum Work {
    Write(PathBuf, Arc<Picture>),
    /// Everything before it is already in its file.
    Tell(Sender<()>),
}

pub struct Shots {
    folder: PathBuf,
    send: SyncSender<Work>,
    /// The last one, its file and when it was taken. Without a time, something has been done since then.
    last: Option<(Arc<Picture>, String, Option<Instant>)>,
    /// How the measures of the screen are in the last one.
    seen: Option<Seen>,
}

/// Several checks one after another see the same.
const SAME: Duration = Duration::from_millis(300);

impl Shots {
    pub fn new(folder: &Path) -> Shots {
        // Few waiting: each one is several megabytes.
        let (send, receive) = sync_channel(8);
        std::thread::spawn(move || {
            for work in receive {
                match work {
                    Work::Write(file, picture) => {
                        let written = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&file, picture.png().unwrap_or_default()));
                        if let Err(e) = written {
                            eprintln!("warning: {}: {e}", file.display());
                        }
                    }
                    Work::Tell(done) => drop(done),
                }
            }
        });
        Shots { folder: folder.into(), send, last: None, seen: None }
    }

    /// The file with how the program is seen now: `name`, or that of the one before when nothing has changed.
    pub fn take(&mut self, name: String, now: bool, capture: impl FnOnce() -> Option<Seen>) -> Option<String> {
        self.taken(name, now, capture)
    }

    /// Where a point of the screen is in the last one.
    pub fn inside(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        self.seen.as_ref().map(|s| s.inside(x, y))
    }

    fn taken(&mut self, name: String, now: bool, capture: impl FnOnce() -> Option<Seen>) -> Option<String> {
        if let Some((_, file, Some(at))) = self.last.as_ref().filter(|_| !now) {
            if at.elapsed() < SAME {
                return Some(file.clone());
            }
        }
        let mut seen = capture()?;
        // Its measures stay here, and its pixels go to be written.
        let empty = Picture { left: seen.picture.left, top: seen.picture.top, width: 0, height: 0, rgb: vec![] };
        let picture = Arc::new(std::mem::replace(&mut seen.picture, empty));
        self.seen = Some(seen);
        let at = Some(Instant::now());
        if let Some((before, file, taken)) = self.last.as_mut().filter(|l| (l.0.left, l.0.top, l.0.width, l.0.height) == (picture.left, picture.top, picture.width, picture.height) && l.0.rgb == picture.rgb) {
            (*before, *taken) = (picture, at);
            return Some(file.clone());
        }
        self.send.send(Work::Write(self.folder.join(&name), picture.clone())).ok()?;
        self.last = Some((picture, name.clone(), at));
        Some(name)
    }

    /// One that somebody asks for, in its own file. Gives where it is.
    pub fn keep(&self, name: &str, picture: Picture) -> Option<PathBuf> {
        let file = self.folder.join(name);
        self.send.send(Work::Write(file.clone(), Arc::new(picture))).ok().map(|()| file)
    }

    /// The program is going to change.
    pub fn stale(&mut self) {
        if let Some(l) = &mut self.last {
            l.2 = None;
        }
    }

    pub fn wait(&self) {
        let (done, all) = channel();
        if self.send.send(Work::Tell(done)).is_ok() {
            let _ = all.recv();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_the_same_is_written_once() {
        let folder = std::env::temp_dir().join(format!("openguitest-shots-{}", std::process::id()));
        let of = |shade: u8| move || Some(Seen::plain(Picture { left: 0, top: 0, width: 2, height: 1, rgb: vec![shade; 6] }));
        let mut s = Shots::new(&folder);
        assert_eq!(s.take("p/1.png".into(), false, of(1)).as_deref(), Some("p/1.png"));
        // At once, it is not even taken.
        assert_eq!(s.take("p/2.png".into(), false, || panic!()).as_deref(), Some("p/1.png"));
        // After an action it is, and it only counts when something has changed.
        s.stale();
        assert_eq!(s.take("p/3.png".into(), false, of(1)).as_deref(), Some("p/1.png"));
        assert_eq!(s.take("p/4.png".into(), true, of(2)).as_deref(), Some("p/4.png"));
        assert_eq!(s.take("p/5.png".into(), true, || None), None);
        s.wait();
        let mut files: Vec<_> = std::fs::read_dir(folder.join("p")).unwrap().flatten().map(|f| f.file_name().into_string().unwrap()).collect();
        files.sort();
        assert_eq!(files, ["1.png", "4.png"]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
