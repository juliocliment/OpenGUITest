//! What there is around the suite that can be added to it. It may be a lot: it is looked for apart, and comes little by little.

use super::*;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Near {
    Suites,
    /// Those that the suite does not have.
    Projects,
    /// The programs of other projects that are in this computer.
    Programs,
    /// The files next to the pictures of the project that are not in its list.
    Pictures,
    Maps,
    /// Tests, scripts or tables of other projects.
    Parts(ListKind),
}

/// Its name and its file.
pub type Item = (String, PathBuf);

/// What has been found so far.
pub struct Search {
    what: Near,
    /// With the place of the project where each one was.
    found: Vec<(usize, Item)>,
    all: Vec<Item>,
    from: Option<Receiver<(usize, Vec<Item>)>>,
}

/// How many projects are looked at before saying what they have.
const EACH: usize = 12;

impl Search {
    /// All that is known now, each file once.
    pub fn all(&self) -> &[Item] {
        &self.all
    }

    pub fn is_over(&self) -> bool {
        self.from.is_none()
    }

    /// Takes what has come since the last time. Whether there is something.
    pub fn take(&mut self) -> bool {
        let before = self.found.len();
        while let Some(from) = &self.from {
            match from.try_recv() {
                Ok((place, items)) => self.found.extend(items.into_iter().map(|i| (place, i))),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.from = None,
            }
        }
        let news = self.found.len() > before;
        if news {
            self.arrange();
        }
        news
    }

    /// Until it is over.
    pub fn wait(&mut self) {
        if let Some(from) = self.from.take() {
            self.found.extend(from.iter().flat_map(|(place, items)| items.into_iter().map(move |i| (place, i))));
            self.arrange();
        }
    }

    /// The order does not depend on who came first.
    fn arrange(&mut self) {
        self.found.sort_by_key(|f| f.0);
        let mut seen = HashSet::new();
        self.all = self.found.iter().filter(|f| seen.insert(file_id(&f.1.1))).map(|f| f.1.clone()).collect();
        if !matches!(self.what, Near::Suites | Near::Projects | Near::Maps) {
            self.all.sort_by_key(|i| i.0.to_lowercase());
        }
    }
}

impl Session {
    /// Begins to look for something, with what is already known. `wake` is called when there is something more, and at the end.
    pub fn near(&self, p: Option<usize>, what: Near, known: Vec<Item>, wake: impl Fn() + Send + Sync + 'static) -> Search {
        let (send, receive) = channel();
        let (session, wake) = (self.copy(), Arc::new(wake));
        let mut out = Search { what, found: known.into_iter().map(|i| (0, i)).collect(), all: vec![], from: Some(receive) };
        out.arrange();
        std::thread::spawn(move || {
            session.look_near(p, what, &|place, items| {
                let heard = items.is_empty() || send.send((place + 1, items)).is_ok();
                wake();
                heard
            });
            drop(send);
            wake();
        });
        out
    }

    /// `found` says whether somebody is still waiting for it.
    fn look_near(&self, p: Option<usize>, what: Near, found: &(dyn Fn(usize, Vec<Item>) -> bool + Sync)) {
        let Some(suite) = &self.suite else { return };
        let named = |f: PathBuf| (stem(&f), f);
        match what {
            Near::Suites => {
                let id = file_id(&suite.path);
                found(0, suite::siblings(&suite.path).into_iter().filter(|s| file_id(s) != id).map(named).collect());
            }
            Near::Projects => drop(found(0, self.projects_near().into_iter().map(named).collect())),
            Near::Pictures => drop(found(0, p.map(|p| self.pictures_near(p)).unwrap_or_default())),
            Near::Programs | Near::Maps | Near::Parts(_) => {
                let own: HashSet<PathBuf> = match p.and_then(|p| self.project(p).ok()) {
                    Some(project) => match what {
                        Near::Parts(kind) => project.files(kind).iter().map(|l| file_id(&l.path)).collect(),
                        _ => self.items_of(&project.path, what).iter().map(|i| file_id(&i.1)).collect(),
                    },
                    None => return,
                };
                let projects = suite::projects_near(&suite.path);
                let next = AtomicUsize::new(0);
                let workers = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 6));
                std::thread::scope(|scope| {
                    for session in (0..workers).map(|_| self.copy()) {
                        let (projects, next, own) = (&projects, &next, &own);
                        scope.spawn(move || {
                            loop {
                                let at = next.fetch_add(EACH, Ordering::Relaxed);
                                let some = projects.iter().enumerate().skip(at).take(EACH);
                                if at >= projects.len() || !some.into_iter().all(|(i, f)| {
                                    let items = session.items_of(f, what).into_iter().filter(|x| !own.contains(&file_id(&x.1)) && x.1.is_file()).collect::<Vec<_>>();
                                    items.is_empty() || found(i, items)
                                }) {
                                    return;
                                }
                            }
                        });
                    }
                });
            }
        }
    }

    /// Those of a project, wherever it is. Only the files that say it are read.
    fn items_of(&self, project: &Path, what: Near) -> Vec<Item> {
        let parts = |extension: &str| suite::listed(project).unwrap_or_default().into_iter().map(|l| l.path).filter(|f| suite::has_extension(f, extension)).collect::<Vec<_>>();
        match what {
            Near::Maps => parts("tcNM").into_iter().map(|f| (stem(&f), f)).collect(),
            Near::Programs => parts("tcTAs").iter().filter_map(|list| {
                let entries = suite::extra_entries(suite::ExtraKind::Apps, &Doc::open(list).ok()?);
                Some(entries.into_iter().map(|e| {
                    let field = |i: usize| e.fields.get(i).map_or("", |f| f.value.as_str());
                    (e.name.clone(), crate::apps::located(list, project.parent(), field(crate::apps::FOLDER), field(crate::apps::PROGRAM), None))
                }).collect::<Vec<_>>())
            }).flatten().collect(),
            Near::Parts(kind) => self.belonging(project).lists.into_iter().filter(|l| l.0 == kind).flat_map(|l| l.2).map(|l| (l.name, l.path)).collect(),
            Near::Suites | Near::Projects | Near::Pictures => vec![],
        }
    }
}
