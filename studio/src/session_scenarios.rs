//! The scenarios of a project, see `gherkin`: their files, the functions of the scripts that answer them, and their entries in the plan.

use super::*;
use crate::gherkin::{self, Answers, Feature, Pattern, Sort, Step, Written};

/// A step that nobody answers, or that several functions do.
#[derive(Debug, Clone, PartialEq)]
pub struct Unanswered {
    pub step: Step,
    /// How many functions answer it.
    pub functions: usize,
}

impl Session {
    /// One of its files, as it is now, saved or not.
    pub fn feature(&self, file: &Path) -> Result<Feature, String> {
        Feature::read(&self.script_text(file).ok_or(t!("it is no longer there"))?)
    }

    fn list_of_scenarios(&self, p: usize) -> Result<Option<PathBuf>, String> {
        Ok(self.project(p)?.extras.iter().find(|x| x.kind == suite::ExtraKind::Scenarios).map(|x| x.path.clone()))
    }

    /// Gives a project its list of files, with nothing yet.
    pub fn create_scenarios(&mut self, p: usize) -> Result<PathBuf, String> {
        self.create_extra(p, suite::ExtraKind::Scenarios, None)
    }

    /// A new file, with a scenario to begin with; or one that exists, that is copied when it is in another folder.
    pub fn add_feature(&mut self, p: usize, name: &str, from: Option<&Path>) -> Result<PathBuf, String> {
        let list = self.list_of_scenarios(p)?.ok_or(t!("it is no longer there"))?;
        let name = lists::valid_name(t!("file"), name)?.to_string();
        if self.project(p)?.extras.iter().filter(|x| x.kind == suite::ExtraKind::Scenarios).flat_map(|x| &x.entries).any(|e| e.name.eq_ignore_ascii_case(&name)) {
            return Err(tf!("there is already a file called {new}"; new = name));
        }
        let inside = |f: &&Path| f.parent().map(file_id) == list.parent().map(file_id);
        let file = from.filter(inside).map_or_else(|| list.with_file_name(format!("{name}.feature")), Path::to_path_buf);
        let text = match from {
            Some(f) => Some(crate::xml::read_text(f)?),
            None => Some(gherkin::new_feature(&name)),
        };
        if let Some(Err(e)) = text.as_deref().map(Feature::read) {
            return Err(e);
        }
        self.open_list(&list)?;
        let edits = gherkin::add(self.doc(&list)?, &file)?;
        if from.is_some_and(|f| inside(&f)) {
            self.apply(vec![(list, edits)])?;
        } else {
            self.free_file(&file)?;
            self.apply_new(&[(file.clone(), text.unwrap_or_default())], vec![(list, edits)])?;
        }
        Ok(file)
    }

    /// Takes a file out of the project. It stays on the disk.
    pub fn remove_feature(&mut self, p: usize, index: usize) -> Result<(), String> {
        let list = self.list_of_scenarios(p)?.ok_or(t!("it is no longer there"))?;
        self.open_list(&list)?;
        let edits = gherkin::remove(self.doc(&list)?, index)?;
        self.apply(vec![(list, edits)])
    }

    /// Puts a feature, or one of its scenarios, at the end of the plan.
    pub fn plan_scenario(&mut self, p: usize, feature: &str, one: Option<&str>) -> Result<(), String> {
        let at = self.project(p)?.items.len();
        let file = self.project_file(p)?;
        let edits = lists::insert_items(self.doc(&file)?, &[], at, &lists::new_scenario(&new_id(), feature, one))?;
        self.apply(vec![(file, edits)])
    }

    /// Whether a scenario can be run by its name: there is one, and only one.
    pub fn scenario_known(&self, project: &suite::Project, feature: &str, one: Option<&str>) -> bool {
        let file = project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Scenarios).flat_map(|x| &x.entries).find(|e| e.name.eq_ignore_ascii_case(feature)).and_then(|e| e.file.clone());
        let Some(read) = file.map(|f| self.feature(&f)) else { return false };
        // One that cannot be read is said by itself.
        read.map_or(true, |f| one.is_none_or(|n| f.scenarios.iter().filter(|s| s.name == n).count() == 1))
    }

    /// The functions of the scripts of a project that answer steps, with their unit.
    pub fn functions(&self, project: &suite::Project) -> Vec<(String, Written)> {
        let of = |s: &Listed| {
            let language = Language::of(&s.path)?;
            Some(gherkin::written(language, &self.script_text(&s.path)?).into_iter().map(|w| (s.name.clone(), w)).collect::<Vec<_>>())
        };
        project.scripts.iter().filter_map(of).flatten().collect()
    }

    /// The steps of a feature that have no function, or more than one.
    pub fn unanswered(&self, functions: &[(String, Written)], feature: &Feature) -> Vec<Unanswered> {
        let all: Vec<(Sort, Pattern)> = functions.iter().filter_map(|(_, w)| if let Answers::Step(s) = w.what { Some((s, Pattern::new(&w.text))) } else { None }).collect();
        let answers = |s: &Step| all.iter().filter(|(sort, p)| (*sort == s.sort || [*sort, s.sort].contains(&Sort::Any)) && p.fits(&s.text).is_some()).count();
        let mut out: Vec<Unanswered> = Vec::new();
        // With the values of the examples: the same step can have a function with some of them, and not with others.
        let steps = feature.scenarios.iter().flat_map(|s| feature.runs(s, &|_| true)).flat_map(|r| r.steps);
        let plain = feature.background.iter().chain(feature.scenarios.iter().filter(|s| s.outline && s.examples.is_empty()).flat_map(|s| &s.steps)).cloned();
        for step in steps.chain(plain) {
            let functions = answers(&step);
            if functions != 1 && !out.iter().any(|u| u.step.line == step.line) {
                out.push(Unanswered { step, functions });
            }
        }
        out.sort_by_key(|u| u.step.line);
        out
    }

    /// Where the only function that answers a step is: its unit and its line.
    pub fn function_of(&self, functions: &[(String, Written)], step: &Step) -> Option<(String, usize)> {
        let answers = |w: &Written| matches!(w.what, Answers::Step(s) if s == step.sort || [s, step.sort].contains(&Sort::Any)) && Pattern::new(&w.text).fits(&step.text).is_some();
        let mut found = functions.iter().filter(|(_, w)| answers(w));
        let first = found.next()?;
        found.next().is_none().then(|| (first.0.clone(), first.1.line))
    }

    /// The step that a line has. In an outline, with the values of its first example.
    pub fn step_at(feature: &Feature, line: usize) -> Option<Step> {
        let runs = feature.scenarios.iter().flat_map(|s| feature.runs(s, &|_| true)).flat_map(|r| r.steps);
        runs.chain(feature.background.iter().cloned()).find(|s| s.line == line)
    }

    /// Writes at the end of a script the functions that some steps of a feature lack. How many of them.
    pub fn write_functions(&mut self, script: &Path, file: &Path, lines: &[usize]) -> Result<usize, String> {
        let language = Language::of(script).ok_or(t!("TestComplete does not have scenarios in DelphiScript: the project has to be of another language"))?;
        let read = self.feature(file)?;
        // As they are written, with the names of their examples.
        let steps: Vec<&Step> = read.background.iter().chain(read.scenarios.iter().flat_map(|s| &s.steps)).filter(|s| lines.contains(&s.line)).collect();
        let new = gherkin::skeleton(language, &steps, "\n");
        self.open_script(script)?;
        let mut text = self.script(script).ok_or(t!("that script no longer exists"))?;
        let had = gherkin::written(language, &text).len();
        if !text.is_empty() {
            text = format!("{}\n\n", text.trim_end());
        }
        text.push_str(&new);
        self.set_script(script, &text)?;
        Ok(gherkin::written(language, &text).len() - had)
    }
}
