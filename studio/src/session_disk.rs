//! What other programs change in the files of the suite while it is open: it is read again, unless there is something here to lose.

use super::*;
use std::time::SystemTime;

/// When each file was written, and its size. Nothing for one that is not there.
pub type Stamps = HashMap<PathBuf, Option<(SystemTime, u64)>>;

/// It asks the disk: it is for another thread.
pub fn stamps(files: Vec<PathBuf>) -> Stamps {
    files.into_iter().map(|f| {
        let seen = f.metadata().ok().filter(|m| m.is_file()).and_then(|m| Some((m.modified().ok()?, m.len())));
        (f, seen)
    }).collect()
}

/// What has been done with a file that has changed.
#[derive(Debug, PartialEq)]
pub enum Outside {
    /// It says the same as here: it may have been saved from here.
    Same,
    Read,
    /// There are changes here without saving: somebody has to say which ones are lost.
    Conflict,
    Gone,
}

impl Session {
    /// Files of the suite that may change outside, with the ones that are open.
    pub fn watched(&self) -> Vec<PathBuf> {
        let Some(suite) = &self.suite else { return vec![] };
        let mut out: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut add = |f: &Path| {
            out.entry(file_id(f)).or_insert_with(|| f.into());
        };
        add(&suite.path);
        for p in &suite.projects {
            add(&p.path);
            p.maps.iter().chain(p.lists.iter().map(|l| &l.1)).chain(p.extras.iter().map(|x| &x.path)).for_each(|f| add(f));
            p.keywords.iter().chain(&p.scripts).chain(&p.tables).for_each(|l| add(&l.path));
            // It is not in what is known of a project.
            self.list_now(&p.path).iter().filter(|l| suite::has_extension(&l.path, "tcStores")).for_each(|l| add(&l.path));
        }
        self.files.values().for_each(|f| add(f.doc.path()));
        out.into_values().collect()
    }

    /// A file has changed outside. An error is that it cannot be read now, maybe because it is still being written.
    pub fn changed_outside(&mut self, path: &Path) -> Result<Outside, String> {
        let id = file_id(path);
        if let Some(open) = self.files.get(&id) {
            match std::fs::read(path) {
                // One that has been made here and is waiting to be saved was never there.
                Err(_) if open.doc.modified() => return Ok(Outside::Same),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Outside::Gone),
                Err(e) => return Err(format!("{}: {e}", path.display())),
                Ok(now) if open.doc.is_saved_as(&now) => return Ok(Outside::Same),
                Ok(_) if open.doc.modified() => return Ok(Outside::Conflict),
                Ok(_) => {}
            }
            self.reload(path)?;
        } else if !path.is_file() {
            self.version += 1;
            return Ok(Outside::Gone);
        } else if ["pjs", "mds", "tcKDT", "tcScript", "tcTbls", "tcStores", "tcTAs", "tcRegions", "tcFiles", "tcObjects"].iter().any(|e| suite::has_extension(path, e)) {
            // What is known of the suite comes from them.
            self.open_list(path)?;
        }
        if suite::has_extension(path, "tcNM") {
            self.mains.borrow_mut().clear();
        }
        self.version += 1;
        Ok(Outside::Read)
    }
}
