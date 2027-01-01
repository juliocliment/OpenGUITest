//! Changing what a search has found. What is a name of something else (a test, a routine, a table) is not touched here:
//! it has its own way to be renamed, that follows it everywhere.

use super::*;
use crate::{describe, gherkin};
use crate::search::{self, Group, Of, Query, Spot};
use std::ops::Range;

/// A text and the part of it that is looked at.
pub type Marked = (String, Range<usize>);

/// Something that would change in the place of a result.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// Which value it is, when there may be several.
    pub what: String,
    pub before: Marked,
    pub after: Marked,
}

/// What would happen with a result, or why it stays.
pub type Fate = Result<Vec<Change>, String>;

#[derive(Debug, Default, PartialEq)]
pub struct Replaced {
    pub places: usize,
    pub files: usize,
    /// What has not changed, and why.
    pub failed: Vec<String>,
}

/// How to change it in the file.
enum Way {
    Field(Box<Field>),
    /// A line of a script or of a file of scenarios, from 0.
    Line(usize),
    Cell(usize, usize),
    /// The routine that a step runs, of this script.
    Routine(String),
}

struct Target {
    what: String,
    value: String,
    way: Way,
}

const A_NAME: &str = n!("it is a name: open it and change it with F2");

/// What a file has now, read once for all its results.
enum Contents {
    Test(Box<KeywordTest>),
    Script(Vec<String>),
    Table(Table),
    /// The lines of a file of scenarios, and those with a scenario that a plan runs by its name, from 0.
    Scenarios(Vec<String>, Vec<usize>),
    Other,
}

fn of_field(what: String, f: &Field) -> Target {
    Target { what, value: f.value.clone(), way: Way::Field(Box::new(f.clone())) }
}

impl Session {
    fn contents(&self, g: &Group) -> Result<Contents, String> {
        Ok(match g.of {
            Of::List(ListKind::Keywords, _) => Contents::Test(Box::new(self.test_now(&g.file).ok_or(t!("it cannot be read¦reason"))?)),
            Of::List(ListKind::Scripts, _) => Contents::Script(self.script_text(&g.file).ok_or(t!("it cannot be read¦reason"))?.lines().map(Into::into).collect()),
            Of::List(ListKind::Tables, _) => Contents::Table(self.table_now(&g.file).ok_or(t!("it cannot be read¦reason"))?),
            Of::Scenarios(..) => {
                let text = self.script_text(&g.file).ok_or(t!("it cannot be read¦reason"))?;
                Contents::Scenarios(text.lines().map(Into::into).collect(), self.planned_scenarios(&g.file, &text))
            }
            Of::Plan | Of::Programs(_) | Of::Regions(_) | Of::Files(_) | Of::Events(_) => Contents::Other,
        })
    }

    /// The lines with the scenarios of a file that the plans of the suite run by their name, from 0.
    fn planned_scenarios(&self, file: &Path, text: &str) -> Vec<usize> {
        let Ok(read) = gherkin::Feature::read(text) else { return vec![] };
        let (id, mut out) = (file_id(file), Vec::new());
        for project in self.suite.iter().flat_map(|s| &s.projects) {
            let entries = project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Scenarios).flat_map(|x| &x.entries);
            let Some(own) = entries.into_iter().find(|e| e.file.as_ref().is_some_and(|f| file_id(f) == id)) else { continue };
            project.each_item(&mut |_, item, _| if let Some(suite::Target::Scenarios(feature, Some(one))) = project.target(item) && feature.eq_ignore_ascii_case(&own.name) {
                out.extend(read.scenarios.iter().filter(|s| s.name == one).map(|s| s.line - 1));
            });
        }
        out
    }

    /// Values in the place of a result, whether they have the text or not.
    fn targets(&self, g: &Group, spot: &Spot, now: &Contents) -> Result<Vec<Target>, String> {
        const GONE: &str = n!("it is no longer there: search again");
        let id = file_id(&g.file);
        let project = || self.suite.iter().flat_map(|s| &s.projects).find(|p| file_id(&p.path) == id).ok_or(t!(GONE));
        Ok(match (spot, now) {
            (Spot::Name, _) => return Err(t!(A_NAME).into()),
            (Spot::Step(path, _), Contents::Test(t)) => {
                let s = t.step(path).ok_or(t!(GONE))?;
                let mut out: Vec<Target> = s.fields.iter().map(|f| of_field(describe::label(s, f), f)).collect();
                if let Kind::Script { unit, routine } = &s.kind {
                    out.insert(0, Target { what: t!("Routine").into(), value: routine.clone(), way: Way::Routine(unit.clone()) });
                }
                out
            }
            (Spot::Declared(variable, i), Contents::Test(t)) => {
                let d = if *variable { &t.variables } else { &t.parameters }.get(*i).ok_or(t!(GONE))?;
                let mut out = vec![of_field(tf!("Description of {}", d.field.name), &d.note)];
                if !d.secret {
                    out.insert(0, of_field(tf!("Value of {}", d.field.name), &d.field));
                }
                out
            }
            (Spot::Line(n), Contents::Script(lines) | Contents::Scenarios(lines, _)) => vec![Target { what: String::new(), value: lines.get(n - 1).ok_or(t!(GONE))?.clone(), way: Way::Line(n - 1) }],
            (_, Contents::Table(t)) if t.old => return Err(t!("it is a table of version 14: it cannot be changed").into()),
            (Spot::Cell(r, c), Contents::Table(t)) => {
                let cell = t.rows.get(*r).and_then(|row| row.get(*c)).ok_or(t!(GONE))?;
                vec![Target { what: String::new(), value: cell.text.clone(), way: Way::Cell(*r, *c) }]
            }
            (Spot::Control, Contents::Table(t)) => t.object.iter().map(|o| of_field("Control".into(), o)).collect(),
            (Spot::Item(path), _) => {
                let item = project()?.item(path).ok_or(t!(GONE))?;
                item.label.iter().map(|l| of_field(t!("Name in the plan").into(), l)).chain(item.parameters.iter().map(|f| of_field(f.name.clone(), f))).collect()
            }
            (Spot::Program(i), _) => {
                let app = self.programs(&g.file).and_then(|l| l.get(*i)).ok_or(t!(GONE))?;
                app.fields.iter().skip(apps::PROGRAM).map(|f| of_field(f.name.clone(), f)).collect()
            }
            _ => return Err(t!(GONE).into()),
        })
    }

    /// A script has a routine, or gets it when the same is replaced in it.
    fn will_have(&self, q: &Query, with: &str, g: &Group, unit: &str, routine: &str) -> Result<(), String> {
        let script = self.suite.as_ref().and_then(|s| s.projects.get(g.project)?.scripts.iter().find(|s| s.name.eq_ignore_ascii_case(unit)));
        let text = script.and_then(|s| self.script_text(&s.path)).ok_or(tf!("the project does not have the script {unit}"; unit = unit))?;
        let path = script.map(|s| s.path.clone()).unwrap_or_default();
        let has = |text: &str| {
            let all = if crate::languages::Language::of(&path).is_some() { crate::languages::places(&path, text) } else { crate::script::routines(text) };
            all.iter().any(|r| r.name.eq_ignore_ascii_case(routine))
        };
        // Only the lines with it: it is much quicker than all the script for each step.
        let there = has(&text) || text.lines().filter(|l| q.find(l).is_some()).any(|l| has(&q.replaced(l, with)));
        if there { Ok(()) } else { Err(tf!("the script {unit} does not have, and will not have, the routine {routine}"; unit = unit, routine = routine)) }
    }

    /// The name of a variable, a parameter or a table in a step: the new one has to exist.
    fn exists(&self, g: &Group, f: &Field, new: &str, now: &Contents) -> Result<(), String> {
        let Contents::Test(t) = now else { return Ok(()) };
        // Of a column, only its variable.
        let column = (f.format == Format::Column).then(|| crate::keyword::Column::read(new));
        if let Some(None) = column {
            return Err(t!("it has to be a variable with data and one of its columns, as People.Name").into());
        }
        let new = column.flatten().map_or(new.to_string(), |c| c.variable);
        let is = |n: &str| n.eq_ignore_ascii_case(new.trim());
        let project = self.suite.as_ref().and_then(|s| s.projects.get(g.project));
        let (what, there) = match f.format {
            Format::Variable | Format::Column if f.of_suite => (t!("in the suite any variable"), self.suite.as_ref().is_some_and(|s| s.variables.iter().any(|v| is(&v.field.name)))),
            Format::Variable | Format::Column if f.of_project => (t!("in the project any variable"), project.is_some_and(|p| p.variables.iter().any(|v| is(&v.field.name)))),
            Format::Variable | Format::Column => (t!("in the test any variable"), t.variables.iter().any(|v| is(&v.field.name))),
            Format::Parameter => (t!("in the test any parameter"), t.parameters.iter().any(|v| is(&v.field.name))),
            Format::Text if f.name == "Checkpoint" => (t!("in the project any table"), project.is_some_and(|p| p.tables.iter().any(|v| is(&v.name)))),
            _ => return Ok(()),
        };
        if there { Ok(()) } else { Err(tf!("there is not {what} called {new}"; what = what, new = new)) }
    }

    /// What would change in the place of a result, with its edits for those that are not lines.
    fn fate(&self, q: &Query, with: &str, g: &Group, spot: &Spot, now: &Contents) -> Result<Vec<(Change, Target, String)>, String> {
        let mut out = Vec::new();
        // What cannot be changed does not stop the other values of the same place.
        let mut wrong = None;
        for t in self.targets(g, spot, now)? {
            let found = q.all(&t.value);
            let Some(first) = found.first().cloned() else { continue };
            let new = q.replaced(&t.value, with);
            if new == t.value {
                continue;
            }
            let good = match &t.way {
                Way::Field(f) => self.exists(g, f, &new, now).and_then(|_| f.set(&new).map(drop).map_err(|e| tf!("'{}': {}", new.trim(), e))),
                Way::Routine(unit) => self.will_have(q, with, g, unit, &new),
                // The plan runs a scenario by its name: with another one, its entry would run nothing.
                Way::Line(n) if matches!(now, Contents::Scenarios(_, planned) if planned.contains(n)) => Err(t!("the execution plan runs this scenario by its name").into()),
                Way::Cell(..) | Way::Line(_) => Ok(()),
            };
            if let Err(e) = good {
                wrong = wrong.or(Some(e));
                continue;
            }
            // An empty program or folder is not the same as one without changes.
            if matches!(spot, Spot::Program(_)) && new.trim().is_empty() {
                return Err(t!("a program cannot be left without that value").into());
            }
            let marked = |text: &str, r: Range<usize>| {
                let h = search::hit(spot.clone(), text, r);
                (h.text, h.found)
            };
            let change = Change { what: t.what.clone(), before: marked(&t.value, first.clone()), after: marked(&new, first.start..first.start + with.len()) };
            out.push((change, t, new));
        }
        if out.is_empty() {
            if let Some(e) = wrong {
                return Err(e);
            }
            // Found in what the step does, and not in one of its values.
            let step = if let (Spot::Step(path, _), Contents::Test(t)) = (spot, now) { t.step(path) } else { None };
            return Err(match step {
                _ if with == q.text => t!("it would stay the same").into(),
                Some(s) if matches!(&s.kind, Kind::Action { method, .. } if q.find(method).is_some()) => t!("it is what the step does, which is not changed here").into(),
                Some(s) if !search::names(s).iter().any(|n| q.find(n).is_some()) => t!("it is in the description or in a value with a name, which are not changed here").into(),
                _ => t!(A_NAME).into(),
            });
        }
        Ok(out)
    }

    /// What replacing would do with each result of a file.
    pub fn preview(&self, q: &Query, with: &str, g: &Group) -> Vec<Fate> {
        match self.contents(g) {
            Ok(now) => g.hits.iter().map(|h| self.fate(q, with, g, &h.spot, &now).map(|l| l.into_iter().map(|c| c.0).collect())).collect(),
            Err(e) => vec![Err(e); g.hits.len()],
        }
    }

    /// Changes the chosen results of each file, all of it as a single step to undo. `seen` is what the preview said: what is
    /// not like that any more is not touched.
    pub fn replace(&mut self, q: &Query, with: &str, chosen: &[(&Group, Vec<(Spot, Vec<Change>)>)]) -> Result<Replaced, String> {
        let mut out = Replaced::default();
        let mut changes: Vec<(PathBuf, Vec<Edit>)> = Vec::new();
        for (g, seen) in chosen {
            match g.of {
                Of::List(ListKind::Keywords, _) => self.open_test(&g.file)?,
                Of::List(ListKind::Tables, _) => self.open_table(&g.file)?,
                Of::List(ListKind::Scripts, _) | Of::Scenarios(..) => self.open_script(&g.file)?,
                Of::Plan | Of::Programs(_) | Of::Regions(_) | Of::Files(_) | Of::Events(_) => self.open_list(&g.file)?,
            }
            let now = self.contents(g)?;
            let doc = self.doc(&g.file)?;
            let (mut edits, mut places, mut lines) = (Vec::new(), 0, HashMap::new());
            for (spot, said) in seen {
                let done = self.fate(q, with, g, spot, &now).and_then(|l| {
                    if l.iter().map(|c| &c.0).ne(said) {
                        return Err(t!("it has changed since it was searched").into());
                    }
                    let mut own = Vec::new();
                    for (_, t, new) in l {
                        match t.way {
                            Way::Field(f) => own.extend(f.set(&new)?),
                            Way::Cell(r, c) => own.extend(table::set_cell(doc, r, c, &new)?),
                            Way::Routine(_) => own.extend(match spot {
                                Spot::Step(path, _) => edit::set_routine(doc, path, &new)?,
                                _ => vec![],
                            }),
                            Way::Line(n) => drop(lines.insert(n, new)),
                        }
                    }
                    Ok(own)
                });
                match done {
                    Ok(own) => {
                        edits.extend(own);
                        places += 1;
                    }
                    Err(e) => out.failed.push(format!("{}: {e}", g.name)),
                }
            }
            if !lines.is_empty() {
                let old = doc.plain();
                let text = old.split('\n').enumerate().map(|(n, l)| lines.get(&n).map_or(l, |x| x.as_str())).collect::<Vec<_>>().join("\n");
                // What could be read has to be read after it.
                if let Of::Scenarios(..) = g.of {
                    if let (Ok(_), Err(e)) = (gherkin::Feature::read(&old), gherkin::Feature::read(&text)) {
                        out.failed.push(tf!("the scenarios of {} do not change, because they could no longer be read: {e}", g.name; e = e));
                        continue;
                    }
                } else if let (Ok(_), Err(e)) = (crate::syntax::parse_unit(&g.name, &old), crate::syntax::parse_unit(&g.name, &text)) {
                    out.failed.push(tf!("the script {} does not change, because it could no longer be read: {e}", g.name; e = e));
                    continue;
                }
                edits = doc.retype(&text);
            }
            if !edits.is_empty() {
                out.places += places;
                out.files += 1;
                changes.push((g.file.clone(), edits));
            }
        }
        self.apply(changes)?;
        Ok(out)
    }

    /// Projects that have each file, and how many of them are not in the suite: what they have is not looked at.
    pub fn sharers(&self, groups: &[Group]) -> Vec<(usize, usize)> {
        let own: Vec<PathBuf> = self.suite.iter().flat_map(|s| &s.projects).map(|p| file_id(&p.path)).collect();
        let mut of: HashMap<PathBuf, (usize, usize)> = HashMap::new();
        for b in if groups.is_empty() { vec![] } else { self.belongings() } {
            let outside = usize::from(!own.contains(&file_id(&b.project)));
            for l in b.lists.iter().flat_map(|l| &l.2) {
                let n = of.entry(file_id(&l.path)).or_default();
                *n = (n.0 + 1, n.1 + outside);
            }
        }
        groups.iter().map(|g| of.get(&file_id(&g.file)).copied().unwrap_or_default()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_of_a_text_is_replaced() {
        let q = |text: &str, whole, exact| Query { text: text.into(), whole, exact };
        assert_eq!(q("a", false, false).replaced("Ábaco a", "xa"), "xabxaco xa");
        assert_eq!(q("a", true, true).replaced("a ab a_ (a)", "b"), "b ab a_ (b)");
        assert_eq!(q("aa", false, true).replaced("aaaa a", ""), " a");
    }
}
