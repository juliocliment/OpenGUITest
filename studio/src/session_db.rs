//! The rows of databases that a project keeps, see `dbtable`.

use super::*;
use crate::dbtable::{self, DbTable};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::Stdio;
use std::sync::mpsc::{Receiver, channel};

impl Session {
    /// One of them, as it is now, saved or not. `table` is its file in the list.
    pub fn database(&self, table: &Path) -> Result<DbTable, String> {
        match self.files.get(&file_id(&dbtable::data(table))) {
            Some(open) => DbTable::read(open.doc.text()),
            None => DbTable::open(table),
        }
    }

    pub fn set_database(&mut self, table: &Path, new: &DbTable) -> Result<(), String> {
        let edits = self.database_edits(table, new)?;
        self.apply(vec![edits])
    }

    /// The file with its data and what changes in it.
    pub(super) fn database_edits(&mut self, table: &Path, new: &DbTable) -> Result<(PathBuf, Vec<Edit>), String> {
        let data = dbtable::data(table);
        self.open_list(&data)?;
        let old = self.doc(&data)?.text().len();
        Ok((data, vec![Edit { range: 0..old, text: new.written() }]))
    }

    /// A new one, still without its data: its list and its name.
    pub fn add_database(&mut self, p: usize, new: &DbTable) -> Result<(PathBuf, String), String> {
        let project = self.project(p)?;
        let own = project.path.clone();
        let there = project.extras.iter().find(|x| x.kind == suite::ExtraKind::Db).map(|x| (x.path.clone(), x.entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>()));
        let name = lists::valid_name(t!("table"), &new.name)?.to_string();
        if there.iter().flat_map(|t| &t.1).any(|n| n.eq_ignore_ascii_case(&name)) {
            return Err(tf!("there is already a table called {name}"; name = name));
        }
        let list = there.as_ref().map_or_else(|| self.free_list(&self.place_of_stores(&own).join("DBTables").join("DBTables.tcDB")), |t| t.0.clone());
        let file = list.with_file_name(format!("{name}.tcBTable"));
        if file.exists() {
            return Err(tf!("{} already exists", file.display()));
        }
        let way = lists::relative(&list, &file);
        let (mut files, changes) = if there.is_some() {
            self.open_list(&list)?;
            (vec![], vec![(list.clone(), regions::add(self.doc(&list)?, &name, &way, &new_id())?)])
        } else {
            self.list_in_stores(&own, &list, lists::new_databases_list(), &|d| regions::add(d, &name, &way, &new_id()), lists::add_databases_list)?
        };
        if let Some((f, _)) = changes.iter().find(|c| self.read_only(&c.0)) {
            return Err(tf!("{} is read-only", f.display()));
        }
        let kept = DbTable { name: name.clone(), ..new.clone() };
        files.splice(0..0, [(dbtable::data(&file), kept.written()), (file, dbtable::new_table().into())]);
        self.apply_new(&files, changes)?;
        Ok((list, name))
    }

    pub fn uses_of_databases(&self, p: usize, names: &[&str]) -> Vec<Vec<Use>> {
        self.uses_in(p, "dbtables", names)
    }
}

/// Asks the runner for the data that a database has now. It may take long to be reached, and the answer comes apart.
pub fn read_again(settings: &crate::settings::Settings, t: &DbTable, wake: impl FnOnce() + Send + 'static) -> Result<Receiver<Result<DbTable, String>>, String> {
    let mut child = crate::runner::program(&settings.runner_folder())?.arg("rows").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(0x0800_0000)
        .spawn().map_err(|e| tf!("the runner cannot be opened: {e}"; e = e))?;
    let mut input = child.stdin.take().ok_or(t!("without output"))?;
    let (text, (send, answer)) = (t.written(), channel());
    std::thread::spawn(move || {
        // If it has gone, what it said is told.
        let _ = input.write_all(text.as_bytes());
        drop(input);
        let done = child.wait_with_output().map_err(|e| e.to_string()).and_then(|o| {
            if o.status.success() {
                return DbTable::read(&String::from_utf8_lossy(&o.stdout));
            }
            let said = String::from_utf8_lossy(&o.stderr);
            Err(said.lines().rfind(|l| !l.trim().is_empty()).unwrap_or(t!("the runner did not answer")).trim().trim_start_matches("Error: ").to_string())
        });
        let _ = send.send(done);
        wake();
    });
    Ok(answer)
}
