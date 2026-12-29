//! Another name for a keyword test, a script or a table, everywhere it is named.

use crate::keyword::{Format, KeywordTest};
use crate::script::{Piece, pieces};
use crate::suite::ListKind;
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;

/// Code with the new name, or nothing when it does not name it. Texts and comments stay as they are.
pub fn in_code(code: &str, kind: ListKind, old: &str, new: &str) -> Option<String> {
    let said: Vec<_> = pieces(code).into_iter().filter(|p| p.1 != Piece::Comment).collect();
    let word = |i: usize| said.get(i).map_or("", |(r, _)| &code[r.clone()]);
    let mut uses = false;
    let (mut out, mut at) = (String::new(), 0);
    for (i, (r, piece)) in said.iter().enumerate() {
        match (piece, word(i)) {
            (Piece::Keyword, w) => uses = w.eq_ignore_ascii_case("uses"),
            (_, ";") => uses = false,
            _ => {}
        }
        if *piece != Piece::Name || !word(i).eq_ignore_ascii_case(old) {
            continue;
        }
        let member = i > 0 && word(i - 1) == ".";
        let of = |owner: &str| member && i > 1 && word(i - 2).eq_ignore_ascii_case(owner);
        let named = match kind {
            ListKind::Keywords => of("KeywordTests"),
            ListKind::Tables => of("Tables"),
            ListKind::Scripts => !member && (uses || word(i + 1) == "."),
        };
        if named {
            out += &code[at..r.start];
            out += new;
            at = r.end;
        }
    }
    (at > 0).then(|| out + &code[at..])
}

/// Code with another name for a variable of the project: `Project.Variables.Old`.
pub fn variable_in_code(code: &str, old: &str, new: &str) -> Option<String> {
    variable_of("Project", code, old, new)
}

fn variable_of(owner: &str, code: &str, old: &str, new: &str) -> Option<String> {
    renamed(code, &suite_like(owner, code), old, new)
}

/// The variables that a code names after `Project.Variables` or `ProjectSuite.Variables`: where, how, and whether it is in quotes, as in `VariableByName('x')`.
struct Said {
    at: std::ops::Range<usize>,
    name: String,
    /// The method that names it, in lower case.
    by: Option<String>,
}

fn suite_like(owner: &str, code: &str) -> Vec<Said> {
    let said: Vec<_> = pieces(code).into_iter().filter(|p| p.1 != Piece::Comment).collect();
    let word = |i: usize| said.get(i).map_or("", |(r, _)| &code[r.clone()]);
    let is = |i: usize, text: &str| word(i).eq_ignore_ascii_case(text);
    (4..said.len()).filter(|&i| said[i].1 == Piece::Name && is(i - 1, ".") && is(i - 2, "Variables") && is(i - 3, ".") && is(i - 4, owner) && !(i > 4 && is(i - 5, "."))).filter_map(|i| {
        if !crate::members::VARIABLES.split_whitespace().any(|m| is(i, m)) {
            return Some(Said { at: said[i].0.clone(), name: word(i).into(), by: None });
        }
        // Its first value, when it is a whole text.
        let text = word(i + 2);
        let quoted = is(i + 1, "(") && text.len() > 2 && text.starts_with(['\'', '"']) && [",", ")"].contains(&word(i + 3));
        let at = said.get(i + 2).filter(|_| quoted)?.0.clone();
        Some(Said { at: at.start + 1..at.end - 1, name: text[1..text.len() - 1].into(), by: Some(word(i).to_lowercase()) })
    }).collect()
}

fn renamed(code: &str, said: &[Said], old: &str, new: &str) -> Option<String> {
    let (mut out, mut at) = (String::new(), 0);
    for s in said.iter().filter(|s| s.name.eq_ignore_ascii_case(old)) {
        out += &code[at..s.at.start];
        out += new;
        at = s.at.end;
    }
    (at > 0).then(|| out + &code[at..])
}

/// Code with another name for a variable of the suite: `ProjectSuite.Variables.Old`, or `VariableByName('Old')`.
pub fn suite_variable_in_code(code: &str, old: &str, new: &str) -> Option<String> {
    variable_of("ProjectSuite", code, old, new)
}

/// The variables of the suite, or of the project, that a code takes for granted, with their places, and those that it makes.
pub fn variables_of(suite: bool, code: &str) -> (Vec<(usize, String)>, Vec<String>) {
    let (made, used): (Vec<Said>, Vec<Said>) = suite_like(if suite { "ProjectSuite" } else { "Project" }, code).into_iter().partition(|s| s.by.as_deref() == Some("addvariable"));
    // Asking whether it exists says that it may not.
    (used.into_iter().filter(|s| s.by.as_deref() != Some("variableexists")).map(|s| (s.at.start, s.name)).collect(), made.into_iter().map(|s| s.name).collect())
}

/// Changes in a test for another name of a variable of the project.
pub fn variable_in_test(test: &KeywordTest, old: &str, new: &str) -> Result<Vec<Edit>, String> {
    let (mut edits, mut wrong) = (Vec::new(), None);
    test.visit(&mut |s| {
        for f in &s.fields {
            let changed = match f.format {
                Format::Code | Format::Snippet => variable_in_code(&f.value, old, new),
                Format::Variable | Format::Column if f.of_project && f.variable().is_some_and(|v| v.eq_ignore_ascii_case(old)) => Some(f.with_variable(new)),
                _ => None,
            };
            match changed.map(|c| f.set(&c)) {
                Some(Ok(e)) => edits.extend(e),
                Some(Err(e)) => wrong = Some(e),
                None => {}
            }
        }
    });
    wrong.map_or(Ok(edits), Err)
}

/// Changes in a keyword test: the steps that use what is renamed, and the code that names it.
pub fn in_test(doc: &Doc, test: &KeywordTest, kind: ListKind, old: &str, new: &str) -> Result<Vec<Edit>, String> {
    let is = |v: Option<&str>| v.is_some_and(|v| v.eq_ignore_ascii_case(old));
    let mut edits: Vec<Edit> = doc.read(|root, offset| {
        let mut out = Vec::new();
        let mut put = |n: Node, name: &str, text: String| if let Some(a) = n.attribute_node(name) {
            let r = a.range_value();
            out.push(Edit { range: r.start + offset..r.end + offset, text: escape(&text) });
        };
        for d in root.descendants().filter(|n| n.has_tag_name("Data")) {
            // The steps of old versions say also where it is: `KeywordTests|Name`, `Script|Unit`.
            let (folder, last) = d.attribute("Path").and_then(|p| p.rsplit_once('|')).unwrap_or(("", ""));
            let full = d.attribute("FullName").unwrap_or("");
            match kind {
                ListKind::Keywords if is(d.attribute("TestName")) && !d.has_attribute("Unit") && ["", "KeywordTests"].contains(&folder) => {
                    put(d, "TestName", new.into());
                    if !folder.is_empty() {
                        put(d, "Path", format!("{folder}|{new}"));
                        put(d, "FullName", full.rsplit_once(" - ").map_or(full.into(), |(head, _)| format!("{head} - {new}")));
                    }
                }
                ListKind::Scripts if is(d.attribute("Unit")) => put(d, "Unit", new.into()),
                ListKind::Scripts if folder == "Script" && last.eq_ignore_ascii_case(old) => {
                    put(d, "Path", format!("{folder}|{new}"));
                    put(d, "FullName", full.split_once(" - ").map_or(full.into(), |(_, routine)| format!("{folder}\\{new} - {routine}")));
                }
                ListKind::Tables if is(d.attribute("Checkpoint")) && d.parent().and_then(|o| o.attribute("Type")).is_some_and(|t| t.starts_with("{29FFF95E")) => put(d, "Checkpoint", new.into()),
                _ => {}
            }
        }
        out
    });
    let mut wrong = None;
    test.visit(&mut |s| {
        for f in s.fields.iter().filter(|f| matches!(f.format, Format::Code | Format::Snippet)) {
            match in_code(&f.value, kind, old, new).map(|c| f.set(&c)) {
                Some(Ok(e)) => edits.extend(e),
                Some(Err(e)) => wrong = Some(e),
                None => {}
            }
        }
    });
    wrong.map_or(Ok(edits), Err)
}

/// Changes in a list of files: the entry of the file with this key, that stays in its folder.
pub fn in_list(doc: &Doc, key: &str, new: &str, file: &str) -> Result<Vec<Edit>, String> {
    doc.read(|root, offset| {
        let n = root.descendants().find(|n| n.has_tag_name("child") && n.attribute("key").is_some_and(|k| k.eq_ignore_ascii_case(key))).ok_or(t!("that item is no longer there"))?;
        let (Some(name), Some(path)) = (n.attribute_node("name"), n.attribute_node("path")) else { return Err(t!("list with an unknown form").into()) };
        let folder = path.value().rfind('\\').map_or("", |i| &path.value()[..=i]);
        Ok([(name.range_value(), new.to_string()), (path.range_value(), format!("{folder}{file}"))].into_iter()
            .map(|(r, text)| Edit { range: r.start + offset..r.end + offset, text: escape(&text) }).collect())
    })
}

/// Entries of a project that run a test and are called as it.
pub fn in_plan(doc: &Doc, key: &str, old: &str, new: &str) -> Vec<Edit> {
    let moniker = format!("KDT\\{key}");
    doc.read(|root, offset| {
        root.descendants().filter(|n| n.has_tag_name("testItem") && n.attribute("testMoniker").is_some_and(|m| m.eq_ignore_ascii_case(&moniker)))
            .filter_map(|n| n.attribute_node("name")).filter(|a| a.value().eq_ignore_ascii_case(old))
            .map(|a| Edit { range: a.range_value().start + offset..a.range_value().end + offset, text: escape(new) }).collect()
    })
}

/// The name that a table has inside.
pub fn in_table(doc: &Doc, old: &str, new: &str) -> Vec<Edit> {
    doc.read(|root, offset| {
        root.children().filter(|n| n.has_tag_name("Table")).filter_map(|n| n.attribute_node("Name")).filter(|a| a.value().eq_ignore_ascii_case(old))
            .map(|a| Edit { range: a.range_value().start + offset..a.range_value().end + offset, text: escape(new) }).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_named_changes() {
        let test = |c: &str| in_code(c, ListKind::Keywords, "Old", "New");
        assert_eq!(test("KeywordTests.old.Run(KeywordTests.Older.Variables.Old)").unwrap(), "KeywordTests.New.Run(KeywordTests.Older.Variables.Old)");
        assert_eq!(test("Old.X + 'KeywordTests.Old' // KeywordTests.Old"), None);
        let unit = |c: &str| in_code(c, ListKind::Scripts, "Old", "New");
        assert_eq!(unit("uses\r\n  A, Old;\r\nprocedure P;\r\nbegin\r\n  Old.Go(x.Old.y, 'Old.z'); { Old.k }\r\nend;").unwrap(), "uses\r\n  A, New;\r\nprocedure P;\r\nbegin\r\n  New.Go(x.Old.y, 'Old.z'); { Old.k }\r\nend;");
        assert_eq!(unit("Old := 1"), None);
        assert_eq!(variable_in_code("Project.Variables.Old + ProjectSuite.Variables.Old + Variables.Old", "old", "New").unwrap(), "Project.Variables.New + ProjectSuite.Variables.Old + Variables.Old");
        let suite = |c: &str| suite_variable_in_code(c, "Old", "New");
        assert_eq!(suite("x := ProjectSuite.Variables.old + 1; ProjectSuite.Variables.VariableByName('Old') := 'Old'").unwrap(), "x := ProjectSuite.Variables.New + 1; ProjectSuite.Variables.VariableByName('New') := 'Old'");
        assert!(["Project.Variables.Old", "ProjectSuite.Variables.Older // ProjectSuite.Variables.Old", "ProjectSuite.Variables", "x.ProjectSuite.Variables.Old", "ProjectSuite.Variables.VariableByName('Old' + x)"].iter().all(|c| suite(c).is_none()));
        assert_eq!(variable_in_code("Project.Variables.VariableByName('old')", "Old", "New").unwrap(), "Project.Variables.VariableByName('New')");
        let (used, made) = variables_of(true, "ProjectSuite.Variables.A; ProjectSuite.Variables.AddVariable('B', 'String'); ProjectSuite.Variables.VariableExists('C'); ProjectSuite.Variables.RemoveVariable('D')");
        assert_eq!((used.iter().map(|u| u.1.as_str()).collect::<Vec<_>>(), made), (vec!["A", "D"], vec!["B".to_string()]));
        assert_eq!(variables_of(false, "x = Project.Variables.A + ProjectSuite.Variables.B").0, [(22, "A".to_string())]);
        assert_eq!(in_code("Tables.Old.Check() + Files.Old", ListKind::Tables, "Old", "New").unwrap(), "Tables.New.Check() + Files.Old");
    }
}
