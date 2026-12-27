//! The files of the suite are looked at now and then, in case another program changes them.

use super::*;
use openguitest_studio::session::disk::{Outside, Stamps, stamps};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

pub(super) struct Disk {
    /// The tests of the window write in the files on purpose.
    pub on: bool,
    pub pause: Duration,
    asked: Option<Instant>,
    answer: Option<Receiver<Stamps>>,
    /// The suite they are of, and how they were.
    known: Option<(PathBuf, Stamps)>,
    /// Those that have changes here too, and nobody has decided about.
    pub doubts: Vec<PathBuf>,
    /// How many times the files have been looked at.
    pub looks: u64,
}

impl Default for Disk {
    fn default() -> Disk {
        Disk { on: !cfg!(test), pause: Duration::from_secs(3), asked: None, answer: None, known: None, doubts: vec![], looks: 0 }
    }
}

/// With its extension: a suite and its project may be called the same.
fn named(f: &Path) -> String {
    f.file_name().unwrap_or_default().to_string_lossy().into()
}

impl Studio {
    /// Every frame.
    pub(super) fn follow_disk(&mut self, ctx: &egui::Context) {
        let Some(suite) = self.session.suite.as_ref().map(|s| s.path.clone()).filter(|_| self.disk.on) else {
            self.disk.known = None;
            self.disk.doubts.clear();
            return;
        };
        if self.ask.is_none() && let Some(file) = self.disk.doubts.pop() {
            // It may have been saved or undone meanwhile.
            if self.session.is_modified(&file) {
                self.ask = Some(Ask::Changed(file));
            }
        }
        if let Some(answer) = &self.disk.answer {
            match answer.try_recv() {
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.disk.answer = None,
                Ok(now) => {
                    self.disk.answer = None;
                    self.compare_disk(suite, now);
                }
            }
        }
        let gone = self.disk.asked.map_or(self.disk.pause, |a| a.elapsed());
        if gone < self.disk.pause {
            return ctx.request_repaint_after(self.disk.pause - gone);
        }
        let (send, answer) = channel();
        let (files, ctx) = (self.session.watched(), ctx.clone());
        let begun = std::thread::Builder::new().name("disk".into()).spawn(move || {
            let _ = send.send(stamps(files));
            ctx.request_repaint();
        });
        (self.disk.asked, self.disk.answer) = (Some(Instant::now()), begun.ok().map(|_| answer));
    }

    fn compare_disk(&mut self, suite: PathBuf, mut now: Stamps) {
        self.disk.looks += 1;
        let Some((_, mut before)) = self.disk.known.take().filter(|k| k.0 == suite) else {
            self.disk.known = Some((suite, now));
            return;
        };
        // One that was seen half written goes on changing while it is asked about: the answer is for what it has at the end.
        if let Some(Ask::Changed(f)) = &self.ask {
            if let Some(s) = now.get(f) {
                before.insert(f.clone(), *s);
            }
        }
        let mut changed: Vec<PathBuf> = now.iter().filter(|(f, s)| before.get(*f).is_some_and(|b| b != *s)).map(|(f, _)| f.clone()).collect();
        // Not while something is being written, or answered: they are seen again in the next look.
        if !changed.is_empty() && (self.typing.is_some() || self.ask.is_some() || !self.commit_script()) {
            self.disk.known = Some((suite, before));
            return;
        }
        // The lists go before what is in them, and the order is always the same.
        let rank = |f: &PathBuf| ["pjs", "mds"].iter().position(|e| suite::has_extension(f, e)).unwrap_or(2);
        changed.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.cmp(b)));
        let (mut read, mut gone) = (Vec::new(), Vec::new());
        let done = self.rearrange(|s| {
            for f in &changed {
                match s.session.changed_outside(f) {
                    Ok(Outside::Same) => {}
                    Ok(Outside::Read) => read.push(named(f)),
                    Ok(Outside::Gone) => gone.push(named(f)),
                    Ok(Outside::Conflict) => s.disk.doubts.push(f.clone()),
                    // It may be half written: it is tried again.
                    Err(_) => drop(now.insert(f.clone(), before.get(f).copied().flatten())),
                }
            }
            Ok(())
        });
        debug_assert!(done.is_ok());
        self.disk.known = Some((suite, now));
        if read.is_empty() && gone.is_empty() {
            return;
        }
        self.catalog = None;
        self.reread_script();
        // The chosen step may not be there any more.
        let there = |p: &Vec<usize>| self.test.as_ref().and_then(|t| self.session.test(&t.0)).is_some_and(|t| t.step(p).is_some());
        if self.step.as_ref().is_some_and(|p| !there(p)) {
            (self.step, self.anchor) = (None, None);
        }
        let said = |list: &[String], one: &str, many: &str| match list {
            [] => None,
            [f] => Some(format!("{f} {one}")),
            l => Some(tf!("{} files {many}", l.len(); many = many)),
        };
        let parts = [said(&read, t!("has changed on the disk: read again"), t!("have changed on the disk: read again")), said(&gone, t!("is no longer on the disk"), t!("are no longer on the disk"))];
        self.message = Some((gone.is_empty(), parts.into_iter().flatten().collect::<Vec<_>>().join(". ")));
    }
}
