//! The image repository of a project, see `images`: its sets, the controls of each one and their pictures, that are made with the first one.

use super::*;
use openguitest_formats::images::{self, Item};

impl Session {
    /// The controls of a set, as they are now, saved or not.
    pub fn image_items(&self, set: &Path) -> Vec<Item> {
        match self.files.get(&file_id(set)) {
            Some(open) if open.doc.is_empty() => vec![],
            Some(open) => images::items(&open.doc),
            None => Doc::open(set).map(|d| images::items(&d)).unwrap_or_default(),
        }
    }

    /// The sets of a project, with their controls.
    pub fn image_sets(&self, project: &suite::Project) -> Vec<(String, Vec<Item>)> {
        let sets = project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Images).flat_map(|x| &x.entries);
        sets.map(|e| (e.name.clone(), e.file.as_deref().map(|f| self.image_items(f)).unwrap_or_default())).collect()
    }

    fn image_set(&self, p: usize, name: &str) -> Option<PathBuf> {
        let project = self.project(p).ok()?;
        project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Images).flat_map(|x| &x.entries).find(|e| e.name.eq_ignore_ascii_case(name))?.file.clone()
    }

    fn known_set(&self, p: usize, name: &str) -> Result<PathBuf, String> {
        self.image_set(p, name).ok_or(t!("that set is no longer there").into())
    }

    fn edit_set(&mut self, set: &Path, change: impl FnOnce(&Doc) -> Result<Vec<Edit>, String>) -> Result<(), String> {
        self.open_list(set)?;
        let edits = change(self.doc(set)?)?;
        self.apply(vec![(set.into(), edits)])
    }

    /// Whether a control can be called so in a set, and how its name is written.
    fn free_image(&self, set: &Path, name: &str, except: Option<usize>) -> Result<String, String> {
        let name = lists::valid_name(t!("picture"), name)?;
        let taken = self.image_items(set).iter().enumerate().any(|(i, x)| Some(i) != except && x.name.eq_ignore_ascii_case(name));
        if taken { Err(tf!("there is already a picture called {new}"; new = name)) } else { Ok(name.into()) }
    }

    /// Puts a control in a set by its picture, a `.png`, of which only an area is looked for. The repository and the set are made when they are not there. The picture is
    /// in its folder at once, and the lists when they are saved. Returns the places of the set and of the control.
    pub fn add_image(&mut self, p: usize, set: &str, name: &str, png: &[u8], area: [usize; 4]) -> Result<(usize, usize), String> {
        let (width, height, _) = crate::runner::decode(png).ok_or(t!("it is not a .png picture that can be read"))?;
        let [x, y, w, h] = area;
        if w == 0 || h == 0 || x + w > width || y + h > height {
            return Err(t!("choose which part of the picture is looked for").into());
        }
        let set = lists::valid_name(t!("set"), set)?.to_string();
        self.as_one(|s| {
            let repository = s.create_extra(p, suite::ExtraKind::Images, None)?;
            let file = match s.image_set(p, &set) {
                Some(f) => f,
                None => {
                    let file = repository.with_file_name(format!("{set}.tcIRIS"));
                    s.free_file(&file)?;
                    s.open_list(&repository)?;
                    let key = new_id();
                    let edits = images::add_set(s.doc(&repository)?, &key, &file)?;
                    s.apply_new(&[(file.clone(), images::new_set(&key, &set))], vec![(repository, edits)])?;
                    file
                }
            };
            let name = s.free_image(&file, name, None)?;
            if s.read_only(&file) {
                return Err(tf!("{} is read-only", file.display()));
            }
            let data = file.with_file_name("Data");
            let picture = std::iter::once(name.clone()).chain((1..).map(|n| format!("{name}{n}"))).map(|n| data.join(format!("{n}.png"))).find(|f| !f.exists()).unwrap();
            s.edit_set(&file, |d| images::add(d, &name, &new_id(), &picture, (width, height), area))?;
            std::fs::create_dir_all(&data).and_then(|()| std::fs::write(&picture, png)).map_err(|e| tf!("the picture could not be written: {e}"; e = e))
        })?;
        let sets = self.image_sets(self.project(p)?);
        let at = sets.iter().position(|x| x.0.eq_ignore_ascii_case(&set)).unwrap_or(0);
        Ok((at, sets.get(at).map_or(0, |x| x.1.len().saturating_sub(1))))
    }

    /// Another picture of a control that is already there: any of them is it. Its place among them.
    pub fn add_look(&mut self, p: usize, set: &str, index: usize, png: &[u8], area: [usize; 4]) -> Result<usize, String> {
        let (width, height, _) = crate::runner::decode(png).ok_or(t!("it is not a .png picture that can be read"))?;
        let [x, y, w, h] = area;
        if w == 0 || h == 0 || x + w > width || y + h > height {
            return Err(t!("choose which part of the picture is looked for").into());
        }
        let file = self.known_set(p, set)?;
        if self.read_only(&file) {
            return Err(tf!("{} is read-only", file.display()));
        }
        let item = self.image_items(&file).into_iter().nth(index).ok_or(t!("it is no longer there"))?;
        let data = file.with_file_name("Data");
        let picture = (1..).map(|n| data.join(format!("{}{n}.png", item.name))).find(|f| !f.exists()).unwrap();
        self.as_one(|s| {
            s.edit_set(&file, |d| images::add_look(d, index, &picture, area))?;
            std::fs::create_dir_all(&data).and_then(|()| std::fs::write(&picture, png)).map_err(|e| tf!("the picture could not be written: {e}"; e = e))
        })?;
        Ok(item.looks.len())
    }

    /// Takes one of the pictures of a control out. It stays in the disk.
    pub fn remove_look(&mut self, p: usize, set: &str, index: usize, look: usize) -> Result<(), String> {
        let file = self.known_set(p, set)?;
        let item = self.image_items(&file).into_iter().nth(index).ok_or(t!("it is no longer there"))?;
        // The first one of those that stay.
        let first = item.looks.get(usize::from(look == 0));
        let composite = first.is_some_and(|l| std::fs::read(&l.file).ok().and_then(|png| crate::runner::decode(&png)).is_none_or(|(w, h, _)| l.area != [0, 0, w, h]));
        self.edit_set(&file, |d| images::remove_look(d, index, look, composite))
    }

    /// Takes a control out of its set. Its picture stays in the disk.
    pub fn remove_image(&mut self, p: usize, set: &str, index: usize) -> Result<(), String> {
        let file = self.known_set(p, set)?;
        self.edit_set(&file, |d| images::remove(d, index))
    }

    /// Takes a set out of the repository.
    pub(super) fn remove_image_set(&mut self, repository: &Path, index: usize) -> Result<(), String> {
        self.edit_set(repository, |d| images::remove_set(d, index))
    }

    pub fn tolerate_image(&mut self, p: usize, set: &str, (index, look): (usize, usize), pixels: i64, colour: i64) -> Result<(), String> {
        let file = self.known_set(p, set)?;
        self.edit_set(&file, |d| images::tolerate(d, index, look, pixels, colour))
    }

    /// Another part of one of its pictures is looked for.
    pub fn choose_part(&mut self, p: usize, set: &str, (index, look): (usize, usize), size: (usize, usize), area: [usize; 4]) -> Result<(), String> {
        let file = self.known_set(p, set)?;
        self.edit_set(&file, |d| images::choose(d, index, look, size, area))
    }

    /// Another name for a control, also in the steps that use it. Its picture is called as before.
    pub fn rename_image(&mut self, p: usize, set: &str, index: usize, new: &str) -> Result<(), String> {
        let file = self.known_set(p, set)?;
        let new = self.free_image(&file, new, Some(index))?;
        let old = self.image_items(&file).get(index).ok_or(t!("it is no longer there"))?.name.clone();
        if old == new {
            return Ok(());
        }
        self.open_list(&file)?;
        let mut changes = vec![(file.clone(), images::rename(self.doc(&file)?, index, &new)?)];
        for u in self.uses_of_images(p, &[&format!("{set}.{old}")]).remove(0) {
            if !u.lines.is_empty() {
                return Err(tf!("the script {} names {old}: change it there first", u.name; old = old));
            }
            let users = self.suite.as_ref().map(|s| s.users(&u.file)).unwrap_or_default();
            if users.len() > 1 {
                return Err(tf!("{} uses it and belongs to several projects ({}): in the others it would still be called {old}", u.name, users.join(", "); old = old));
            }
            self.open_test(&u.file)?;
            let edits = images::rename_in_test(self.doc(&u.file)?, set, &old, &new)?;
            if edits.len() < u.steps.len() {
                return Err(tf!("{} names {old} in a parameter or in code: change it there first", u.name; old = old));
            }
            changes.push((u.file, edits));
        }
        self.apply(changes)
    }
}
