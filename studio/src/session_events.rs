//! Events of the projects: what answers each one.

use super::*;
use crate::events::{self, Control, Handler};

/// `27/12/2026 14:23:35`.
fn made() -> String {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!("{:02}/{:02}/{:04} {:02}:{:02}:{:02}", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond)
}

/// What a test or a routine is called in the events: its name, and its key.
pub type By = (String, String);

pub fn by_test(test: &Listed) -> By {
    (test.name.clone(), format!("KDT\\{}", test.key))
}

pub fn by_routine(script: &Listed, routine: &str) -> By {
    (routine.into(), format!("{}{routine}", script.key))
}

fn list_of(project: &Project) -> Option<PathBuf> {
    project.extras.iter().find(|x| x.kind == suite::ExtraKind::Events).map(|x| x.path.clone())
}

impl Session {
    /// The events of a project as they are now, saved or not. One without a list has none.
    pub fn events_of(&self, project: &Project) -> Vec<Control> {
        let Some(list) = list_of(project) else { return vec![] };
        match self.files.get(&file_id(&list)) {
            Some(open) => events::of(&open.doc),
            None => Doc::open(&list).map(|d| events::of(&d)).unwrap_or_default(),
        }
    }

    /// Gives a project its list, with nothing yet.
    pub fn create_events(&mut self, p: usize) -> Result<(), String> {
        let project = self.project(p)?;
        if list_of(project).is_some() {
            return Ok(());
        }
        let own = project.path.clone();
        let list = self.free_list(&own.with_file_name("Events").join("Events.tcAX"));
        self.free_file(&list)?;
        let key = new_id();
        self.open_list(&own)?;
        let edits = lists::add_events(self.doc(&own)?, &key, &list)?;
        self.apply_new(&[(list, events::new_list(&key))], vec![(own, edits)])
    }

    fn answered(&mut self, p: usize, event: &str, by: Option<&By>) -> Result<(PathBuf, Vec<Edit>), String> {
        let list = list_of(self.project(p)?).ok_or(t!("it is no longer there"))?;
        self.open_list(&list)?;
        let edits = events::answer(self.doc(&list)?, event, by.map(|b| (b.0.as_str(), b.1.as_str())), &made(), &mut new_id)?;
        Ok((list, edits))
    }

    /// Puts events in the list of a project, still without an answer.
    pub fn add_events(&mut self, p: usize, events: &[&str]) -> Result<(), String> {
        let list = list_of(self.project(p)?).ok_or(t!("it is no longer there"))?;
        self.open_list(&list)?;
        let edits = events::add(self.doc(&list)?, events, &made(), &mut new_id)?;
        self.apply(vec![(list, edits)])
    }

    /// Takes an event out of the list, with its answer. The test or the routine stays.
    pub fn remove_event(&mut self, p: usize, event: &str) -> Result<(), String> {
        let list = list_of(self.project(p)?).ok_or(t!("it is no longer there"))?;
        self.open_list(&list)?;
        let edits = events::remove(self.doc(&list)?, event)?;
        self.apply(vec![(list, edits)])
    }

    /// What answers an event from now on, or nothing.
    pub fn answer(&mut self, p: usize, event: &str, by: Option<&By>) -> Result<(), String> {
        let change = self.answered(p, event, by)?;
        self.apply(vec![change])
    }

    /// Writes a new routine at the end of a script for an event, and it is what answers it. Its name.
    pub fn answer_with_new(&mut self, p: usize, event: &str, script: usize) -> Result<String, String> {
        let unit = self.project(p)?.scripts.get(script).ok_or(t!("it is no longer there"))?.clone();
        let list = list_of(self.project(p)?).ok_or(t!("it is no longer there"))?;
        self.open_list(&list)?;
        self.open_script(&unit.path)?;
        let what = events::find(event).ok_or(t!("it is no longer there"))?;
        let control = events::control_of(self.doc(&list)?, event);
        let text = self.script(&unit.path).unwrap_or_default();
        // One with that name may be there from before: it is of somebody.
        let taken = |n: &str| crate::syntax::parse_unit(&unit.name, &text).map_or_else(|_| text.to_lowercase().contains(&n.to_lowercase()), |u| u.routines.iter().any(|r| r.name.eq_ignore_ascii_case(n)) || u.globals.iter().any(|g| g.name.eq_ignore_ascii_case(n)));
        let (base, code) = events::routine(&control, what);
        let name = std::iter::once(base.clone()).chain((1..).map(|n| format!("{base}{n}"))).find(|n| !taken(n)).unwrap();
        let before = text.trim_end();
        let whole = format!("{before}{}{}", if before.is_empty() { "" } else { "\n\n" }, code.replacen(&base, &name, 1));
        let written = (unit.path.clone(), self.doc(&unit.path)?.retype(&whole));
        let change = self.answered(p, event, Some(&by_routine(&unit, &name)))?;
        self.apply(vec![written, change])?;
        Ok(name)
    }

    /// Whether what answers an event is still in the project.
    pub fn answers(&self, project: &Project, h: &Handler, routines: &[crate::steps::Routine]) -> bool {
        match project.target_of(&h.moniker) {
            Some(suite::Target::Keyword(_)) => true,
            Some(suite::Target::Routine(s, r)) => routines.iter().any(|x| x.unit.eq_ignore_ascii_case(&s.name) && x.name.eq_ignore_ascii_case(r)),
            Some(suite::Target::Tags(_)) | None => false,
        }
    }

    /// Events that a test, a script or one of its routines answers, with their list.
    pub(super) fn answered_by(&self, project: &Project, file: &Path, routine: Option<&str>) -> Option<(PathBuf, Vec<String>)> {
        let id = file_id(file);
        let of = |h: &Handler| match project.target_of(&h.moniker) {
            Some(suite::Target::Keyword(k)) => file_id(&k.path) == id,
            Some(suite::Target::Routine(s, r)) => file_id(&s.path) == id && routine.is_none_or(|n| n.eq_ignore_ascii_case(r)),
            Some(suite::Target::Tags(_)) | None => false,
        };
        let events: Vec<String> = self.events_of(project).into_iter().flat_map(|c| c.handlers).filter(|h| of(h)).map(|h| h.event).collect();
        (!events.is_empty()).then(|| list_of(project).map(|l| (l, events)))?
    }
}
