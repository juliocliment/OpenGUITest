//! Looking for a text in everything that a suite has: steps, scripts, tables, scenarios, what runs and programs.

use crate::describe;
use crate::keyword::{Kind, KeywordTest, Step};
use crate::session::Session;
use crate::suite::{ExtraKind, ListKind, TestItem, file_id};
use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Query {
    pub text: String,
    /// Not inside a longer word.
    pub whole: bool,
    /// Capitals and accents count.
    pub exact: bool,
}

/// Lower case and without accents, letter by letter: the positions are the same, counted in letters.
fn plain(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'á' | 'à' | 'ä' | 'â' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        c => c,
    }
}

impl Query {
    /// First place of a text where it is, in bytes.
    pub fn find(&self, text: &str) -> Option<Range<usize>> {
        self.places(text, 1).pop()
    }

    /// All the places, one after another.
    pub fn all(&self, text: &str) -> Vec<Range<usize>> {
        self.places(text, usize::MAX)
    }

    /// The text with something else in all of them.
    pub fn replaced(&self, text: &str, with: &str) -> String {
        let (mut out, mut at) = (String::with_capacity(text.len()), 0);
        for r in self.all(text) {
            out += &text[at..r.start];
            out += with;
            at = r.end;
        }
        out + &text[at..]
    }

    fn places(&self, text: &str, most: usize) -> Vec<Range<usize>> {
        let same = |c: char| if self.exact { c } else { plain(c) };
        let wanted: Vec<char> = self.text.chars().map(same).collect();
        if wanted.is_empty() {
            return vec![];
        }
        let all: Vec<(usize, char)> = text.char_indices().collect();
        let word = |i: Option<usize>| i.and_then(|i| all.get(i)).is_some_and(|(_, c)| c.is_alphanumeric() || *c == '_');
        let is = |i: usize| {
            wanted.iter().zip(&all[i..]).all(|(w, (_, c))| *w == same(*c)) && !(self.whole && (word(i.checked_sub(1)) || word(Some(i + wanted.len()))))
        };
        let (mut out, mut at) = (Vec::new(), 0);
        while at + wanted.len() <= all.len() && out.len() < most {
            if is(at) {
                out.push(all[at].0..all.get(at + wanted.len()).map_or(text.len(), |c| c.0));
                at += wanted.len();
            } else {
                at += 1;
            }
        }
        out
    }
}

/// Where something has been found, inside its file.
#[derive(Debug, Clone, PartialEq)]
pub enum Spot {
    /// The file itself has that name.
    Name,
    /// A step, and its number.
    Step(Vec<usize>, usize),
    /// A variable (`true`) or a parameter of a test, and its position.
    Declared(bool, usize),
    /// A line of a script or of a file of scenarios, from 1.
    Line(usize),
    Cell(usize, usize),
    /// The control of a table.
    Control,
    /// An entry of what a project runs.
    Item(Vec<usize>),
    Program(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub spot: Spot,
    /// What is read there, and the part that was looked for.
    pub text: String,
    pub found: Range<usize>,
}

/// What a group of results is of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Of {
    /// Position among the files of a list.
    List(ListKind, usize),
    /// What the project runs.
    Plan,
    /// Position among the other parts.
    Programs(usize),
    /// The same, of the pictures.
    Regions(usize),
    Files(usize),
    Events(usize),
    /// Position of the list of scenarios among the other parts, and of the file in it.
    Scenarios(usize, usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub project: usize,
    pub of: Of,
    pub name: String,
    pub file: PathBuf,
    pub hits: Vec<Hit>,
}

#[derive(Debug, Default)]
pub struct Results {
    pub groups: Vec<Group>,
    /// Files that could not be read.
    pub unread: usize,
    /// There were more than can be shown.
    pub cut: bool,
}

const MOST: usize = 5000;

/// Texts of a step that are not values of its own.
pub(crate) fn names(s: &Step) -> Vec<String> {
    match &s.kind {
        Kind::Action { method, .. } | Kind::Ocr { action: method } => vec![method.clone()],
        Kind::Image { set, item, action } => vec![format!("{item} [{set}]"), format!("{set}.{item}"), action.clone()],
        Kind::Script { unit, routine } => vec![format!("{unit}.{routine}")],
        Kind::Keyword(n) | Kind::SetVariable(n) | Kind::CheckTable(n) | Kind::CheckPicture(n) | Kind::CheckFile(n) | Kind::CheckXml(n) | Kind::CheckDb(n) | Kind::CheckExcel(n) | Kind::CheckPdf(n) | Kind::RunApp(n) | Kind::Process { name: n, .. } => vec![n.clone()],
        _ => vec![],
    }
}

/// One line around what was found.
pub(crate) fn hit(spot: Spot, text: &str, found: Range<usize>) -> Hit {
    const BEFORE: usize = 60;
    const AFTER: usize = 200;
    let start = text[..found.start].rfind('\n').map_or(0, |i| i + 1);
    let end = text[found.end..].find('\n').map_or(text.len(), |i| found.end + i);
    // Not from the beginning when it is far.
    let from = text[start..found.start].char_indices().rev().nth(BEFORE).map_or(start, |(i, _)| start + i);
    let to = text[found.end..end].char_indices().nth(AFTER).map_or(end, |(i, _)| found.end + i);
    let lead = if from > start { "…" } else { "" };
    let line = text[from..to].trim_end();
    let blank = if from > start { 0 } else { line.len() - line.trim_start().len() };
    let blank = blank.min(found.start - from);
    let at = found.start - from - blank + lead.len();
    let line = format!("{lead}{}", &line[blank..]);
    let last = (at + found.len()).min(line.len());
    Hit { spot, text: line, found: at.min(last)..last }
}

/// In the first of these texts that has it.
fn first(q: &Query, spot: Spot, texts: impl IntoIterator<Item = String>) -> Option<Hit> {
    texts.into_iter().find_map(|t| q.find(&t).map(|r| hit(spot.clone(), &t, r)))
}

fn in_lines(q: &Query, text: &str) -> Vec<Hit> {
    text.lines().enumerate().filter_map(|(n, l)| q.find(l).map(|r| hit(Spot::Line(n + 1), l, r))).collect()
}

fn in_test(q: &Query, test: &KeywordTest) -> Vec<Hit> {
    let mut out = Vec::new();
    let of = |list: &[crate::keyword::Declared], variable: bool| list.iter().cloned().enumerate().map(move |(i, d)| (Spot::Declared(variable, i), d)).collect::<Vec<_>>();
    for (spot, d) in of(&test.parameters, false).into_iter().chain(of(&test.variables, true)) {
        let said = if d.secret { d.field.name.clone() } else { format!("{} = {}", d.field.name, d.field.value) };
        out.extend(first(q, spot, [said, d.description.clone()]));
    }
    fn walk(q: &Query, steps: &[Step], at: &[usize], number: &mut usize, out: &mut Vec<Hit>) {
        for (i, s) in steps.iter().enumerate() {
            *number += 1;
            let path = [at, &[i]].concat();
            let spot = Spot::Step(path.clone(), *number);
            let has = |t: &str| q.find(t).is_some();
            let values = || s.fields.iter().flat_map(|f| [f.value.clone(), f.shown()]);
            let own = values().any(|v| has(&v)) || names(s).iter().any(|n| has(n)) || s.description.as_ref().is_some_and(|d| has(d));
            if own {
                // The whole step when it says it; if not, the value where it is.
                let labelled = s.fields.iter().map(|f| format!("{}: {}", describe::label(s, f), f.value));
                let texts = std::iter::once(describe::plain(&describe::step(s))).chain(names(s)).chain(s.description.clone()).chain(labelled);
                out.extend(first(q, spot, texts));
            }
            walk(q, &s.children, &path, number, out);
        }
    }
    walk(q, &test.steps, &[], &mut 0, &mut out);
    out
}

impl Session {
    /// Looks in the projects of the suite, as they are now, saved or not. A file of several projects is said once.
    pub fn search(&self, q: &Query) -> Results {
        let mut out = Results::default();
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut left = MOST;
        let mut add = |out: &mut Results, project: usize, of: Of, name: &str, file: PathBuf, mut hits: Vec<Hit>| {
            if hits.len() > left {
                hits.truncate(left);
                out.cut = true;
            }
            left -= hits.len();
            if !hits.is_empty() {
                out.groups.push(Group { project, of, name: name.into(), file, hits });
            }
        };
        for (p, project) in self.suite.iter().flat_map(|s| &s.projects).enumerate() {
            let mut hits = Vec::new();
            project.each_item(&mut |path, item: &TestItem, _| {
                let values = item.parameters.iter().map(|f| format!("{}: {} = {}", item.name, f.name, f.value));
                hits.extend(first(q, Spot::Item(path.to_vec()), std::iter::once(item.name.clone()).chain(values)));
            });
            add(&mut out, p, Of::Plan, &project.name, project.path.clone(), hits);
            for kind in [ListKind::Keywords, ListKind::Scripts, ListKind::Tables] {
                for (i, f) in project.files(kind).iter().enumerate().filter(|(_, f)| seen.insert(file_id(&f.path))) {
                    let mut hits: Vec<Hit> = first(q, Spot::Name, [f.name.clone()]).into_iter().collect();
                    let inside = match kind {
                        ListKind::Keywords => self.test_now(&f.path).map(|t| in_test(q, &t)),
                        ListKind::Scripts => self.script_text(&f.path).map(|text| in_lines(q, &text)),
                        ListKind::Tables => self.table_now(&f.path).map(|t| {
                            let object = t.object.as_ref().and_then(|o| first(q, Spot::Control, [o.value.clone()]));
                            let cells = t.rows.iter().enumerate().flat_map(|(r, row)| row.iter().enumerate().map(move |(c, cell)| (r, c, cell)));
                            object.into_iter().chain(cells.filter_map(|(r, c, cell)| first(q, Spot::Cell(r, c), [cell.text.clone()]))).collect()
                        }),
                    };
                    match inside {
                        Some(more) => hits.extend(more),
                        None => out.unread += 1,
                    }
                    add(&mut out, p, Of::List(kind, i), &f.name, f.path.clone(), hits);
                }
            }
            for (e, extra) in project.extras.iter().enumerate().filter(|(_, x)| x.kind == ExtraKind::Apps) {
                let hits = extra.entries.iter().enumerate().filter_map(|(i, a)| {
                    let values = a.fields.iter().skip(1).map(|f| format!("{}: {}", a.name, f.value));
                    first(q, Spot::Program(i), std::iter::once(a.name.clone()).chain(values))
                }).collect();
                add(&mut out, p, Of::Programs(e), "TestedApps", extra.path.clone(), hits);
            }
            for (e, extra) in project.extras.iter().enumerate().filter(|(_, x)| x.kind == ExtraKind::Scenarios) {
                for (i, f) in extra.entries.iter().enumerate() {
                    let Some(file) = f.file.as_ref().filter(|f| seen.insert(file_id(f))) else { continue };
                    let mut hits: Vec<Hit> = first(q, Spot::Name, [f.name.clone()]).into_iter().collect();
                    match self.script_text(file) {
                        Some(text) => hits.extend(in_lines(q, &text)),
                        None => out.unread += 1,
                    }
                    add(&mut out, p, Of::Scenarios(e, i), &f.name, file.clone(), hits);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_found_as_people_write_it() {
        let q = |text: &str, whole, exact| Query { text: text.into(), whole, exact };
        let says = |q: Query, t: &str| q.find(t).map(|r| t[r].to_string());
        assert_eq!(says(q("comprobacion", false, false), "La COMPROBACIÓN 1").as_deref(), Some("COMPROBACIÓN"));
        assert_eq!(says(q("comprobacion", false, true), "La COMPROBACIÓN 1"), None);
        // The first one that is a whole word, and not only the first one.
        let r = q("Wait", true, true).find("WaitObject Wait_1 xWait Wait.").unwrap();
        assert_eq!(r, 24..28);
        assert_eq!((says(q("", false, false), "x"), says(q("abc", false, false), "ab")), (None, None));
        assert_eq!(says(q("ß€", false, false), "aß€b").as_deref(), Some("ß€"));
    }

    #[test]
    fn a_result_is_one_line_with_its_place() {
        let q = Query { text: "aquí".into(), ..Default::default() };
        let of = |t: &str| {
            let h = hit(Spot::Name, t, q.find(t).unwrap());
            assert_eq!(&h.text[h.found.clone()], "aquí", "{h:?}");
            h.text
        };
        assert_eq!(of("uno\n   está aquí  \ntres"), "está aquí");
        assert_eq!(of("aquí"), "aquí");
        let long = of(&format!("{}aquí{}", "ñ".repeat(500), "é".repeat(500)));
        assert!(long.starts_with('…') && long.chars().count() < 280);
        // Spaces looked for are not cut.
        let q = Query { text: "  x".into(), ..Default::default() };
        let h = hit(Spot::Name, "  x", q.find("  x").unwrap());
        assert_eq!(&h.text[h.found], "  x");
    }
}
