//! What the tags of a project choose, ready to be asked many times: a plan can have a thousand entries that choose by them, and reading the tests, the scripts and the scenarios is what takes the time.

use crate::session::Session;
use crate::{script, suite};
use openguitest_formats::tags;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    static READ: Cell<usize> = const { Cell::new(0) };
}

/// How many files have been read to know their tags, in this thread: the tests look at it.
pub fn files_read() -> usize {
    READ.get()
}

type Chosen = Result<Rc<Vec<String>>, String>;

/// The tests, the routines and the scenarios of a project with their tags, as they were when they were read.
pub struct Tagged {
    all: Vec<(String, Vec<String>)>,
    /// What has been asked already, by its text.
    asked: RefCell<HashMap<String, Chosen>>,
}

impl Tagged {
    pub fn new(session: &Session, project: &suite::Project) -> Tagged {
        let read = || READ.set(READ.get() + 1);
        let mut all = Vec::new();
        for k in &project.keywords {
            read();
            all.extend(session.test_now(&k.path).map(|t| (k.name.clone(), t.tags)));
        }
        for s in &project.scripts {
            read();
            let text = session.script_text(&s.path).unwrap_or_default();
            let with = tags::of_script(&text);
            let of = |name: &str| with.iter().find(|t| t.0.eq_ignore_ascii_case(name)).map(|t| t.1.clone()).unwrap_or_default();
            all.extend(script::routines(&text).into_iter().map(|r| (format!("{}.{}", s.name, r.name), of(&r.name))));
        }
        for e in project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Scenarios).flat_map(|x| &x.entries) {
            read();
            let feature = e.file.as_ref().and_then(|f| session.feature(f).ok()).unwrap_or_default();
            all.extend(feature.scenarios.iter().map(|s| (format!("{}: {}", e.name, s.name), feature.tags_of(s))));
        }
        Tagged { all, asked: RefCell::default() }
    }

    /// Those that some tags choose, by their names: `Test`, `Unit.Routine` or `Feature: Scenario`. One that needs a value is said too, though it is left out when running.
    pub fn with(&self, text: &str) -> Chosen {
        if let Some(known) = self.asked.borrow().get(text) {
            return known.clone();
        }
        let chosen = tags::Wanted::read(text).map(|wanted| Rc::new(self.all.iter().filter(|(_, t)| wanted.fits(t)).map(|(n, _)| n.clone()).collect()));
        self.asked.borrow_mut().insert(text.into(), chosen.clone());
        chosen
    }
}
