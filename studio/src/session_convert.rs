//! A keyword test made a routine of a script, see `to_script`.

use super::*;
use openguitest_formats::to_script;
use std::collections::HashMap;

impl Session {
    /// The names of the routines of a script, as it is now.
    pub fn routine_names(&self, script: &Path) -> Vec<String> {
        let unit = self.script_text(script).and_then(|t| crate::languages::unit(script, &stem(script), &t).ok());
        unit.map(|u| u.routines.iter().map(|r| r.name.to_string()).collect()).unwrap_or_default()
    }

    /// A name for a script that the project does not have: `Unit1`, as TestComplete calls it.
    pub fn free_unit(&self, p: usize) -> String {
        let taken = |n: &String| self.project(p).is_ok_and(|p| p.scripts.iter().any(|s| s.name.eq_ignore_ascii_case(n)));
        (1..).map(|n| format!("Unit{n}")).find(|n| !taken(n)).unwrap_or_default()
    }

    /// Writes a test as a routine at the end of a script, or of a new one when `script` is only a name. The test stays as it is, and so does the plan. The script, and
    /// what could not be written.
    pub fn convert(&mut self, p: usize, test: &Path, script: Result<&Path, &str>, name: &str) -> Result<(PathBuf, Vec<String>), String> {
        let name = name.trim();
        let valid = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(t!("the name can only have letters without accents, numbers and _, and cannot begin with a number").into());
        }
        if let Ok(f) = script {
            if self.routine_names(f).iter().any(|r| r.eq_ignore_ascii_case(name)) {
                return Err(tf!("{} already has a routine called {name}", stem(f); name = name));
            }
        }
        let language = self.project(p)?.language;
        let project = self.project(p)?.path.clone();
        self.as_one(|s| {
            s.open_test(test)?;
            let read = s.test(test).ok_or(t!("that test is no longer there"))?.clone();
            let mut tables = HashMap::new();
            for i in to_script::tables(&read) {
                let v = &read.variables[i];
                let new = s.copy_variable(test, i, &project)?;
                tables.insert(v.name.value.to_lowercase(), new);
            }
            let (file, now) = match script {
                Ok(f) => {
                    s.open_script(f)?;
                    (f.to_path_buf(), s.script(f).ok_or(t!("that script no longer exists"))?)
                }
                Err(called) => {
                    let folder = s.folders_of(p, ListKind::Scripts).into_iter().next().ok_or(t!("this project has no scripts"))?;
                    let f = s.create_script(p, called, &folder, None)?;
                    // Without the routine that a new one begins with.
                    let mark = if s.script(&f).is_some_and(|t| t.starts_with('\u{feff}')) { "\u{feff}" } else { "" };
                    (f, mark.to_string())
                }
            };
            let new = to_script::write(&read, &stem(test), name, &stem(&file), language, &tables);
            let text = to_script::joined(&now, language, &new)?;
            s.set_script(&file, &text)?;
            Ok((file, new.left))
        })
    }

    /// A variable with rows of a test, in its project too. Its name there, with a number when there was another one with the same.
    fn copy_variable(&mut self, test: &Path, index: usize, project: &Path) -> Result<String, String> {
        let old = self.declared(test, true).and_then(|l| l.get(index)).ok_or(t!("it is no longer there"))?;
        let (base, data) = (old.name.value.clone(), old.data.clone());
        self.open_declaring(project)?;
        let taken = |n: &String| self.declared(project, true).unwrap_or_default().iter().any(|d| d.field.name.eq_ignore_ascii_case(n));
        let name = std::iter::once(base.clone()).chain((1..).map(|n| format!("{base}{n}"))).find(|n| !taken(n)).unwrap_or_default();
        let written = edit::copied_variable(self.doc(test)?, index, &name)?;
        let edits = edit::put_copied(self.doc(project)?, &name, &written, &new_id())?;
        self.apply(vec![(project.into(), edits)])?;
        // Its file is written from the folder of who has it.
        if let Some(mut d) = data.filter(|d| !d.file.is_empty() && Path::new(&d.file).is_relative() && !d.file.starts_with('%')) {
            if !d.more.is_empty() {
                return Err(tf!("the rows of {base} have something that is not understood, and their file cannot be said from the project"; base = base));
            }
            let whole = test.parent().unwrap_or(Path::new("")).join(&d.file);
            d.file = lists::relative(project, &whole);
            let at = self.declared(project, true).and_then(|l| l.iter().position(|v| v.field.name == name)).ok_or(t!("it is no longer there"))?;
            self.set_data(project, at, &d)?;
        }
        Ok(name)
    }
}
