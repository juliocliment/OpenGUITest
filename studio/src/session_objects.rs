//! The controls that a project keeps with their properties, see `openguitest_formats::objects`.

use super::*;
use openguitest_formats::objects::{self, Kept, Spot};

impl Session {
    /// One of them, as it is now, saved or not. `file` is its file in the list.
    pub fn object(&self, file: &Path) -> Result<Kept, String> {
        match self.files.get(&file_id(file)) {
            Some(open) => objects::read(&open.doc),
            None => objects::open(file),
        }
    }

    /// Whether a control of one, or one of its properties, is compared.
    pub fn select_in_object(&mut self, file: &Path, spot: Spot, on: bool) -> Result<(), String> {
        self.open_list(file)?;
        let edits = objects::select(self.doc(file)?, spot, on)?;
        self.apply(vec![(file.into(), edits)])
    }

    /// Another value for a property of one, by hand.
    pub fn set_in_object(&mut self, file: &Path, spot: Spot, value: &str) -> Result<(), String> {
        let kept = self.object(file)?;
        let p = spot.1.and_then(|i| kept.at(&spot.0)?.properties.get(i)).ok_or(t!("that value is no longer there"))?;
        objects::check_value(p, value)?;
        self.open_list(file)?;
        let edits = objects::set_values(self.doc(file)?, &[(spot, value.into())])?;
        self.apply(vec![(file.into(), edits)])
    }

    /// Puts in one of them what the same control has now: what is compared, and how, stays. Returns how many values are others.
    pub fn renew_object(&mut self, file: &Path, now: &Kept) -> Result<usize, String> {
        let new = objects::renewed(&self.object(file)?, now)?;
        self.open_list(file)?;
        let edits = objects::renew(self.doc(file)?, &new)?;
        // Those whose value is another one: a change may take more than one edit.
        let old = self.object(file)?;
        let count = new.iter().filter(|n| n.spot.1.and_then(|i| old.at(&n.spot.0)?.properties.get(i)).is_some_and(|p| p.value != n.value)).count();
        self.apply(vec![(file.into(), edits)])?;
        Ok(count)
    }

    /// A name for a new one that no other has: that of its control, `WinFormsObject("save")`, when it can be.
    pub fn free_object_name(&self, p: usize, kept: &Kept) -> String {
        let inside = objects::parts(&kept.name).and_then(|p| p.1.into_iter().next()).unwrap_or_default();
        let base: String = inside.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
        let base = if base.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && objects::check_name(&base).is_ok() { base } else { format!("Object_{base}").trim_end_matches('_').to_string() };
        let taken = |n: &str| self.project(p).is_ok_and(|x| x.extras.iter().filter(|x| x.kind == suite::ExtraKind::Objects).flat_map(|x| &x.entries).any(|e| e.name.eq_ignore_ascii_case(n)));
        std::iter::once(base.clone()).chain((1..).map(|n| format!("{base}{n}"))).find(|n| !taken(n)).unwrap()
    }

    /// A file of one of them, that is copied. It has to be right: with another one nothing could be compared.
    pub fn add_object_file(&mut self, p: usize, file: &Path) -> Result<(PathBuf, String), String> {
        objects::open(file)?;
        self.add_stored(p, Stored::Object, file)
    }

    /// Keeps a control in a project, that gets its list when it has none: its file and its place in the list are undone together. Returns the list and the name.
    pub fn add_object(&mut self, p: usize, name: &str, kept: &Kept) -> Result<(PathBuf, String), String> {
        let name = lists::valid_name(t!("object"), name)?.to_string();
        objects::check_name(&name)?;
        let kept = kept.chosen().filter(|k| k.compared() > 0 || k.count() > 1).ok_or(t!("nothing is chosen to be compared"))?;
        let project = self.project(p)?;
        let own = project.path.clone();
        let there = project.extras.iter().find(|x| x.kind == suite::ExtraKind::Objects).map(|x| (x.path.clone(), x.entries.iter().any(|e| e.name.eq_ignore_ascii_case(&name))));
        if there.as_ref().is_some_and(|t| t.1) {
            return Err(tf!("there is already an object called {name}"; name = name));
        }
        let list = match &there {
            Some(t) => t.0.clone(),
            None => self.place_of_extra(p, suite::ExtraKind::Objects)?,
        };
        let file = list.with_extension("").join(format!("{name}.tcObject"));
        self.free_file(&file)?;
        let way = lists::relative(&list, &file);
        let (mut files, changes) = if there.is_some() {
            self.open_list(&list)?;
            (vec![], vec![(list.clone(), regions::add(self.doc(&list)?, &name, &way, &new_id())?)])
        } else {
            self.list_in_stores(&own, &list, lists::new_objects_list(), &|d| regions::add(d, &name, &way, &new_id()), lists::add_objects_list)?
        };
        if let Some((f, _)) = changes.iter().find(|c| self.read_only(&c.0)) {
            return Err(tf!("{} is read-only", f.display()));
        }
        // Before the list that names it.
        files.insert(0, (file, objects::written(&kept, objects::STORED)));
        self.apply_new(&files, changes)?;
        Ok((list, name))
    }

    pub fn uses_of_objects(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>> {
        self.uses_in(p, "objects", names)
    }
}
