//! Changing a suite: its tests, scripts, tables, plans and the rest. Nothing reaches the disk until it is saved, and all that a tool does is undone at once.

use super::suites::{at, chosen, listed, projects, step_path, tell_step};
use super::tools::{Answer, Desk, Given, PROJECT, Tool, text};
use super::{Done, Level as May};
use crate::describe::{CHECK_SIGNS, SIGNS};
use crate::edit::{Steps, Type};
use crate::health::Level;
use crate::keyword::{Csv, Data, Format, ObjectCheck, Origin, Source, Step};
use crate::languages::Language;
use crate::properties;
use crate::session::remove::Goes;
use crate::session::{Place, Session};
use crate::steps::{self, Near};
use crate::suite::{ExtraKind, ListKind, Project, file_id, has_extension};
use crate::table::{self, Shown};
use crate::{apps, events, xml};
use serde_json::Value;
use std::path::{Path, PathBuf};

const TEST: (&str, &str, &str) = ("test", "string", "Its name");

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "step_kinds", title: n!("Kinds of step"), needs: May::Read, required: 0, call: kinds,
        takes: &[
            ("kind", "string", "All that one of them has: its values, with their names, what they can be and how they begin"), ("name", "string", "With kind test, routine or call: which one, to know its parameters"), ("object", "string", "With kind call: of which object, such as aqDateTime"), PROJECT,
        ],
        about: "The kinds of step that a keyword test can have, to use them in add_steps.",
    },
    Tool {
        name: "add_steps", title: n!("Add steps"), needs: May::Edit, required: 2, call: add_steps,
        takes: &[
            TEST,
            ("steps", "object[]", "Each one: {\"kind\": one of step_kinds, \"object\": \"Aliases.App.Form.button\", \"name\": of the test, Unit.Routine, table, program, file, variable or label that it uses, \
                \"values\": {name: value}, \"check\" and \"comparisons\": as in change_step, \"description\": what a comment or a group says, \"disabled\": true, \"steps\": [those inside of it]}. A value is a text, a number or true; or where it comes from: {\"variable\": \"x\"}, {\"project_variable\": \"x\"}, \
                {\"suite_variable\": \"x\"}, {\"parameter\": \"x\"}, {\"code\": \"expression\"}, {\"column\": \"data.name\"}, {\"last_result\": true}, or {\"text\": \"1\"} for a text in the place of an expression"),
            ("at", "string", "The number that the first one will have, as 4 or 4/1; 4/end, the last ones inside of step 4. Without it, at the end"),
            PROJECT,
        ],
        about: "Puts new steps in a keyword test, and says how it is and what is wrong in it.",
    },
    Tool {
        name: "change_step", title: n!("Change a step"), needs: May::Edit, required: 2, call: change_step,
        takes: &[
            TEST, ("step", "string", "As 4/1"), ("values", "object", "{name: value}, as in add_steps. The names are those of read_test with details"),
            ("kind", "string", "Another operation on the same object, or another kind of message, of step_kinds"), ("name", "string", "Another test, Unit.Routine or method for a step that calls one"),
            ("check", "string", "Of an if-object: exists, not exists, visible, not visible, enabled or disabled"), ("comparisons", "integer", "How many an if or a while has. The values of the second one are Left#2, Operator#2 and Right#2; Joint is all or any"), ("description", "string", "What a comment or a group says"), ("disabled", "boolean", "Whether it is left out"),
            ("wait", "integer", "Milliseconds to wait for its object, when they are not those of the project"), PROJECT,
        ],
        about: "Changes a step of a keyword test.",
    },
    Tool {
        name: "remove_steps", title: n!("Remove steps"), needs: May::Edit, required: 2, call: remove_steps,
        takes: &[TEST, ("step", "string", "The first one, as 4/1"), ("to", "string", "The last one, next to it. Without it, only one"), PROJECT],
        about: "Takes steps out of a keyword test, with those that they have inside.",
    },
    Tool {
        name: "move_steps", title: n!("Move steps"), needs: May::Edit, required: 3, call: move_steps,
        takes: &[TEST, ("step", "string", "The first one, as 4/1"), ("at", "string", "Before which step, as it is now, they go: 7, 2/0 or 2/end"), ("to", "string", "The last one, next to the first. Without it, only one"), PROJECT],
        about: "Takes steps of a keyword test to another place of it.",
    },
    Tool {
        name: "edit_script", title: n!("Edit a script"), needs: May::Edit, required: 3, call: edit_script,
        takes: &[
            ("script", "string", "Its name (Unit), or that of a file of scenarios"), ("old_text", "string", "The text that is replaced: it has to be there only once. Empty, to write at the end"), ("new_text", "string", "What goes in its place"),
            ("all", "boolean", "Replace it wherever it is"), PROJECT,
        ],
        about: "Changes the text of a script, or of a file of Gherkin scenarios.",
    },
    Tool {
        name: "change_table", title: n!("Change a table"), needs: May::Edit, required: 1, call: change_table,
        takes: &[
            ("table", "string", "Its name"), ("cells", "object[]", "Each one: {\"row\": 0, \"column\": 0 or its name, \"text\": what it has to have, \"compared\": false when it may have anything}"),
            ("add_rows", "rows", "New rows at the end, each one with the texts of its cells"), ("remove_rows", "integer[]", "Rows that go, as they are now"), ("object", "string", "Another control to compare it with"), PROJECT,
        ],
        about: "Changes a stored table.",
    },
    Tool {
        name: "change_variable", title: n!("Change a variable"), needs: May::Edit, required: 1, call: change_variable,
        takes: &[
            ("name", "string", "The one that is made or changed"), ("test", "string", "Of this test. Without it, of the project; and without a project, of the suite"), PROJECT, ("parameter", "boolean", "It is a parameter of the test, and not a variable"),
            ("type", "string", "text, integer, decimal or boolean"), ("value", "any", "How it begins"), ("rows_of", "string", "A CSV file: the variable of the test has its rows, to go through them with a data-loop"),
            ("rename", "string", "Its new name, also where it is used"), ("description", "string", "What it is for"), ("remove", "boolean", "Take it out, when nobody uses it"),
        ],
        about: "Makes a variable, or a parameter of a test, when there is none with that name; or changes it, renames it or takes it out.",
    },
    Tool {
        name: "change_test", title: n!("Change a test"), needs: May::Edit, required: 1, call: change_test,
        takes: &[TEST, ("tags", "string", "Its tags, as @fast @web. Empty, without any"), PROJECT], about: "Changes the tags of a keyword test. Its steps, with add_steps and the others.",
    },
    Tool {
        name: "change_plan", title: n!("Change a plan"), needs: May::Edit, required: 2, call: change_plan,
        takes: &[
            ("do", "string", "add, group, remove, enable, disable, move, limit, times, failing or give"), ("entry", "string", "Which one, by its name in the plan: Group / Test. In add, the test, Scenarios|File, Scenarios|File|Scenario or @tags; in group, the name of the new one"),
            ("in", "string", "In add, group and move: the group where it goes. Without it, out of any"), ("before", "string", "In add, group and move: before which entry. Without it, the last one"),
            ("minutes", "integer", "In limit: the longest time of the entry; 0, without it"), ("times", "integer", "In times: how many times it runs, 1 or more"),
            ("choice", "integer", "In failing, what is done when it fails: 0 goes on, 1 stops the project, 2 stops that test, 3 what the project says"), ("values", "object", "In give: {parameter: value}. A value may be {\"project_variable\": \"x\"}"), PROJECT,
        ],
        about: "Changes what a project runs: its plan (Execution Plan), with its groups and their order.",
    },
    Tool {
        name: "change_project", title: n!("Change a project"), needs: May::Edit, required: 2, call: change_project,
        takes: &[("setting", "string", "One of those that suite_overview says of the project, or: runs (whether the suite runs it), stops (whether the suite stops when it fails) or limit (its longest time, in minutes)"), ("value", "any", "true, a number, or one of its choices"), PROJECT],
        about: "Changes a setting of a project.",
    },
    Tool {
        name: "change_app", title: n!("Change a program"), needs: May::Edit, required: 1, call: change_app,
        takes: &[("name", "string", "Of TestedApps"), ("program", "string", "Its file, with its folder"), ("parameters", "string", "Of its command line"), ("work_folder", "string", "Its working folder"), ("times", "integer", "How many times it is opened"), PROJECT],
        about: "Changes how a program of TestedApps is opened.",
    },
    Tool {
        name: "change_object", title: n!("Change a stored object"), needs: May::Edit, required: 1, call: change_object,
        takes: &[("name", "string", "Its name in Objects"), ("control", "any", "A control of the open application, by its alias or its number in app_controls: its values take the place of those that are kept, and what is compared stays"),
            ("place", "string", "Of which control of the object, as read_object says them: 1.0. Without it, the outer one"), ("compare", "string[]", "Properties that have to be compared"), ("ignore", "string[]", "Properties that do not"),
            ("compared", "boolean", "Whether that control is compared at all"), ("property", "string", "One whose value changes by hand"), ("value", "string", "Its value"), PROJECT],
        about: "Changes a control that is kept in Stores > Objects: what is compared and its values.",
    },
    Tool {
        name: "create", title: n!("Create something"), needs: May::Edit, required: 1, call: create,
        takes: &[
            ("what", "string", "test, script, table, scenarios, app, file, picture, xml, pdf, object, event, map, project or suite"), ("name", "string", "Its name. Of an app, a file, a picture, an xml or a pdf it is taken from its file"),
            ("from", "string", "To copy another test, script or table of the project, by its name; the file of an app, a file, a picture, an xml or a pdf; an existing .tcKDTest, script, table, .feature, .tcObject or .mds, to add it; or the test or the Unit.Routine that answers an event"),
            ("text", "string", "All the text of a script or of the scenarios"), ("columns", "string[]", "Of a table"), ("rows", "rows", "Of a table: the texts of its cells"), ("object", "string", "Of a table: the control that it is compared with, as Aliases.App.Form.grid"),
            ("control", "any", "Of a table: a control, whose rows are taken as they are now: its alias, or its number in app_controls. Of an object: the control that is kept"), ("inside", "boolean", "Of an object: also what the control has inside"), ("properties", "string[]", "Of an object: the names of what is compared. Without them, the usual ones: Enabled, Visible, WndCaption, wText…"), ("plan", "boolean", "Of a test: whether it goes in the plan. If nothing is said, yes, at the end"), ("folder", "string", "Where its file goes. Without it, with the others"),
            ("language", "string", "Of a project or a suite: JavaScript, Python, VBScript, JScript, C#Script, C++Script or DelphiScript"), PROJECT,
        ],
        about: "Makes something new in a project, or adds something that already exists. A file, a picture, an xml, a pdf, a project and a suite are written at once: they need the permission to save.",
    },
    Tool {
        name: "remove", title: n!("Remove something"), needs: May::Edit, required: 2, call: remove,
        takes: &[("what", "string", "test, script, table, scenarios, app, file, picture, xml, object, event or project"), ("name", "string", "Its name"), ("files", "boolean", "Its file goes too, to the Recycle Bin, when it is saved. If not, it stays in the disk"), ("used", "boolean", "Also when something uses it, that will fail"), PROJECT],
        about: "Takes something out of a project. When something uses it, it says who and does nothing.",
    },
    Tool {
        name: "rename", title: n!("Rename something"), needs: May::Edit, required: 3, call: rename,
        takes: &[("what", "string", "test, script, table, entry (of the plan), app, file, picture, xml or object"), ("name", "string", "The one of now"), ("new_name", "string", "The new one"), PROJECT],
        about: "Gives another name to something, also where it is used.",
    },
    Tool {
        name: "undo", title: n!("Undo"), needs: May::Edit, required: 0, call: undo, takes: &[],
        about: "Undoes the last change that an agent made, all of what a tool did. Not one of the person.",
    },
    Tool {
        name: "save", title: n!("Save"), needs: May::Save, required: 0, call: save, takes: &[],
        about: "Saves what the agents have changed. Not when the person has something else without saving.",
    },
];

type P<T> = Result<T, String>;

fn done(said: impl Into<String>, file: &Path, step: Option<Vec<usize>>) -> P<Done> {
    Ok(Done { said: said.into(), show: Some((file.into(), step)) })
}

/// Does something with the session of the window, and says how it is and what is wrong in what has been changed.
fn change(desk: &Desk, job: impl FnOnce(&mut Session) -> P<Done> + Send + 'static) -> Answer {
    desk.has_suite()?;
    let Done { mut said, show } = desk.host.change(Box::new(job))?;
    let session = desk.host.look()?.session;
    if let Some((file, _)) = show {
        let sick = session.troubles().into_iter().find(|s| file_id(&s.file) == file_id(&file));
        let all = sick.map(|s| s.troubles).unwrap_or_default();
        if !all.is_empty() {
            said += "\nWhat would not work in it:";
        }
        for t in all.iter().take(12) {
            said += &format!("\n  {}, {}: {}", if t.level == Level::Error { "error" } else { "warning" }, super::suites::spot(&t.spot), t.text);
        }
    }
    said += if session.settings.agents.save { "\nIt is not saved yet: save." } else { "\nIt is not saved: the person does it in Studio." };
    text(said)
}

/// The project that is given, or the only one.
pub fn one_project(session: &Session, given: &Given) -> P<usize> {
    match chosen(session, given)? {
        Some(p) => Ok(p),
        None if projects(session).len() == 1 => Ok(0),
        None => Err(format!("project is missing: one of {}", projects(session).iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// A test, open to be changed: its project and its file.
fn open_test(s: &mut Session, project: Option<usize>, name: &str) -> P<(usize, PathBuf)> {
    let (p, file) = listed(s, project, ListKind::Keywords, name, "test").map(|(p, l)| (p, l.path.clone()))?;
    s.open_test(&file)?;
    Ok((p, file))
}

fn children(s: &Session, file: &Path, parent: &[usize]) -> P<usize> {
    let test = s.test(file).ok_or("the test cannot be read")?;
    if parent.is_empty() {
        return Ok(test.steps.len());
    }
    let step = test.step(parent).ok_or_else(|| format!("there is no step {}", at(parent)))?;
    if crate::edit::holds(&step.kind) { Ok(step.children.len()) } else { Err(format!("the step {} cannot have others inside", at(parent))) }
}

/// Where something goes: `4`, `4/1`, `4/end` or nothing, for the end.
fn place(s: &Session, file: &Path, text: Option<&str>) -> P<(Vec<usize>, usize)> {
    let Some(text) = text.filter(|t| *t != "end") else { return Ok((vec![], children(s, file, &[])?)) };
    if let Some(parent) = text.strip_suffix("/end") {
        let parent = step_path(parent)?;
        let n = children(s, file, &parent)?;
        return Ok((parent, n));
    }
    let mut path = step_path(text)?;
    let index = path.pop().unwrap_or(0);
    let n = children(s, file, &path)?;
    if index > n { Err(format!("{text} is too far: there are {n} steps there")) } else { Ok((path, index)) }
}

/// Some steps next to each other.
fn some_steps(from: &str, to: Option<&str>) -> P<Steps> {
    let (first, last) = (step_path(from)?, to.map(step_path).transpose()?);
    let last = last.unwrap_or_else(|| first.clone());
    let mut out = Steps::one(&first).ok_or("the step is missing")?;
    if last.split_last().is_none_or(|(n, parent)| parent != out.parent || *n < out.range.start) {
        return Err(format!("{} and {} are not next to each other, in that order", at(&first), at(&last)));
    }
    out.range.end = last[last.len() - 1] + 1;
    Ok(out)
}

fn told_steps(s: &Session, file: &Path, paths: impl IntoIterator<Item = Vec<usize>>, details: bool) -> String {
    let mut out = vec![];
    if let Some(test) = s.test(file) {
        paths.into_iter().for_each(|p| if let Some(step) = test.step(&p) { tell_step(step, &p, details, &mut out) });
    }
    out.join("\n")
}

/// The names of what is a number in the file, in their order: how two values are compared, that is not the same in a checkpoint and in a condition, and others.
fn numbered(step: &Step, name: &str) -> &'static [&'static str] {
    match name {
        "Condition" => &CHECK_SIGNS,
        "Operator" => &SIGNS,
        "Joint" => &["any", "all"],
        "MessageType" if crate::describe::category(&step.kind) == crate::describe::Category::Check => &["nothing", "message", "warning", "error"],
        _ => &[],
    }
}

/// Gives a value of the agent to one of the file.
fn put(s: &mut Session, place: &Place, value: &Value) -> P<()> {
    let field = s.field(place).ok_or("that value is no longer there")?.clone();
    let assign = |s: &mut Session, source: Source, text: &str| if field.source().is_some() { s.assign(place, source, text) } else { s.set(place, text) };
    let truth = |b: bool| if b { "True" } else { "False" };
    let names = if let Place::Step(file, path, _) = place { s.test(file).and_then(|t| t.step(path)).map(|x| numbered(x, &field.name)) } else { None }.unwrap_or_default();
    match value {
        Value::Object(o) => {
            let (key, v) = o.iter().next().filter(|_| o.len() == 1).ok_or("a value from another place is as {\"variable\": \"x\"}")?;
            let source = match key.as_str() {
                "text" => Source::Text,
                "integer" => Source::Int,
                "decimal" => Source::Float,
                "boolean" => Source::Bool,
                "variable" => Source::Variable,
                "project_variable" => Source::ProjectVariable,
                "suite_variable" => Source::SuiteVariable,
                "parameter" => Source::Parameter,
                "object" => Source::Object,
                "property" => Source::Property,
                "code" => Source::Code,
                "column" => Source::Column,
                "last_result" => Source::LastResult,
                "file" => Source::File,
                _ => return Err(format!("{key} is not a place for a value: text, integer, decimal, boolean, variable, project_variable, suite_variable, parameter, object, property, code, column, last_result or file")),
            };
            let text = match v {
                Value::String(t) => t.clone(),
                Value::Bool(b) if source == Source::Bool => truth(*b).into(),
                Value::Bool(_) | Value::Null => String::new(),
                other => other.to_string(),
            };
            assign(s, source, &text)
        }
        Value::String(t) => {
            // One of those that it can take, by its name.
            if let Some((own, _)) = field.choices.iter().find(|c| c.1.eq_ignore_ascii_case(t)) {
                return s.set(place, own);
            }
            if let Some(n) = names.iter().position(|c| c.eq_ignore_ascii_case(t)).filter(|_| field.format == Format::Int) {
                return s.set(place, &n.to_string());
            }
            let typed = field.from_edit(t);
            match field.format {
                Format::Text | Format::Code | Format::Snippet => s.set(place, &typed),
                Format::Int | Format::Float | Format::FloatComma | Format::Bool => s.set(place, &typed).or_else(|e| if field.source().is_some() { assign(s, Source::Text, &typed) } else { Err(e) }),
                // Where something is left: only a variable goes there.
                _ if field.only_variables() => assign(s, Source::Variable, &typed),
                _ => assign(s, Source::Text, &typed),
            }
        }
        Value::Number(n) => match field.format {
            Format::Text | Format::Int | Format::Float => s.set(place, &n.to_string()),
            Format::FloatComma => s.set(place, &n.to_string().replace('.', ",")),
            _ => assign(s, if n.is_i64() { Source::Int } else { Source::Float }, &n.to_string()),
        },
        Value::Bool(b) => if [Format::Text, Format::Bool].contains(&field.format) { s.set(place, truth(*b)) } else { assign(s, Source::Bool, truth(*b)) },
        Value::Null => assign(s, Source::Empty, ""),
        Value::Array(_) => Err("a value is not a list".into()),
    }
}

/// Gives its values to a step, by their names in the file or as they are said.
fn put_values(s: &mut Session, file: &Path, path: &[usize], values: &Value) -> P<()> {
    for (name, value) in values.as_object().into_iter().flatten() {
        let step = s.test(file).and_then(|t| t.step(path)).ok_or("that step is no longer there")?;
        let label = |f: &crate::keyword::Field| crate::describe::label(step, f);
        // `Left#2`: that of the second comparison of a condition.
        let (own, nth) = name.rsplit_once('#').and_then(|(n, i)| Some((n, i.parse::<usize>().ok()?.checked_sub(1)?))).unwrap_or((name, 0));
        let some = |fits: &dyn Fn(&crate::keyword::Field) -> bool| step.fields.iter().enumerate().filter(|(_, f)| fits(f)).nth(nth).map(|x| x.0);
        // `Code` is `CodeExpression`, when there is no other one like it.
        let like = |f: &crate::keyword::Field| f.name.to_lowercase().contains(&own.to_lowercase());
        let found = some(&|f| f.name.eq_ignore_ascii_case(own)).or_else(|| some(&|f| label(f).eq_ignore_ascii_case(own))).or_else(|| some(&like).filter(|_| nth == 0 && step.fields.iter().filter(|f| like(f)).count() == 1));
        let Some(i) = found else {
            return Err(format!("{} has no value {name}. It has: {}", super::suites::sentence(step), step.fields.iter().map(|f| if f.name.is_empty() { label(f) } else { f.name.clone() }).collect::<Vec<_>>().join(", ")));
        };
        put(s, &Place::Step(file.into(), path.to_vec(), i), value).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

/// Leaves a condition with so many comparisons.
fn compared(s: &mut Session, file: &Path, path: &[usize], wanted: u64) -> P<()> {
    let count = |s: &Session| s.test(file).and_then(|t| t.step(path)).map_or(0, |x| x.fields.iter().filter(|f| f.name == "Operator").count()) as u64;
    if !(1..=20).contains(&wanted) || count(s) == 0 {
        return Err("comparisons is for an if or a while, from 1 to 20".into());
    }
    while count(s) < wanted {
        s.add_comparison(file, path)?;
    }
    while count(s) > wanted {
        s.remove_comparison(file, path, count(s) as usize - 1)?;
    }
    Ok(())
}

/// The text of a new step, without its values.
fn fresh(s: &Session, p: usize, spec: &Value) -> P<String> {
    let said = |k: &str| spec[k].as_str().map(str::trim).filter(|t| !t.is_empty());
    let kind = said("kind").ok_or("the kind of a step is missing: step_kinds says which ones there are")?;
    let name = said("name");
    let needed = |what: &str| name.ok_or_else(|| format!("name is missing in a step {kind}: {what}"));
    let project = &projects(s)[p];
    match kind {
        "test" => {
            let test = project.keyword(needed("the test that it does")?).ok_or_else(|| format!("{} has no test {}", project.name, name.unwrap_or("")))?;
            let declared = s.test_now(&test.path).ok_or_else(|| format!("{} cannot be read", test.path.display()))?.parameters;
            Ok(steps::call_test(&test.name, &declared))
        }
        "routine" => {
            let (unit, routine) = needed("Unit.Routine")?.split_once('.').ok_or("a routine is as Unit.Routine")?;
            let catalog = s.catalog(project);
            let found = catalog.routines.iter().find(|r| r.unit.eq_ignore_ascii_case(unit) && r.name.eq_ignore_ascii_case(routine));
            found.map(steps::call_routine).ok_or_else(|| format!("{} has no routine {unit}.{routine}", project.name))
        }
        "call" => steps::call_member(said("object").ok_or("object is missing in a step call, such as aqDateTime")?, needed("the method that it calls")?),
        "code" => steps::code(spec["values"]["CodeExpression"].as_str().or(said("code")).unwrap_or("")),
        "image" => {
            let (set, item) = said("object").and_then(|o| o.split_once('.')).ok_or("object is missing: Set.Image, of the image repository")?;
            steps::of_image(set, item, name.unwrap_or("Click"))
        }
        "ocr" => steps::of_ocr(said("object").ok_or("object is missing: in which one the text is read")?, name.unwrap_or("Click")),
        "find-object" => steps::found(name, said("object").ok_or("object is missing: inside of which one it is looked for")?),
        _ => {
            let n = name.map(String::from);
            let first = |kind: ExtraKind| project.extras.iter().find(|x| x.kind == kind).and_then(|x| Some(x.entries.first()?.name.clone()));
            let near = Near {
                object: said("object").map(Into::into), variable: n.clone(), table: n.clone(), picture: n.clone(), app: n.clone().or_else(|| first(ExtraKind::Apps)), file: n.clone(), pdf: n.clone(), xml: n.clone(), database: n.clone(), rows: n.clone(), label: n.clone(),
                new_label: n.clone(), process: n.or_else(|| s.program(p)),
                image: None,
            };
            steps::create(kind, &near).map_err(|e| format!("{kind}: {e}. With name it is said which one"))
        }
    }
}

/// Puts a step, with what it has inside. How many there are now.
fn add_one(s: &mut Session, p: usize, file: &Path, parent: &[usize], index: usize, spec: &Value) -> P<()> {
    const KEYS: [&str; 11] = ["kind", "object", "name", "values", "comparisons", "check", "description", "disabled", "steps", "wait", "code"];
    let all = spec.as_object().ok_or("each step is an object")?;
    if let Some(k) = all.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(format!("a step has no {k}: it has {}", KEYS.join(", ")));
    }
    let text = fresh(s, p, spec)?;
    s.insert_steps(file, parent, index, &text)?;
    let path = [parent, &[index]].concat();
    if let Some(n) = spec["comparisons"].as_u64() {
        compared(s, file, &path, n)?;
    }
    if let Some(c) = spec["check"].as_str() {
        s.set_check(file, &path, object_check(c)?)?;
    }
    put_values(s, file, &path, &spec["values"])?;
    described(s, file, &path, spec["description"].as_str())?;
    if let Some(ms) = spec["wait"].as_u64() {
        s.set_wait(file, &path, &ms.to_string())?;
    }
    let inside = spec["steps"].as_array().map(Vec::as_slice).unwrap_or_default();
    if !inside.is_empty() {
        children(s, file, &path)?;
    }
    for (i, inside) in inside.iter().enumerate() {
        add_one(s, p, file, &path, i, inside).map_err(|e| format!("inside of {}: {e}", at(&path)))?;
    }
    if spec["disabled"] == true {
        s.disable_steps(file, &Steps::one(&path).ok_or("the step is missing")?, true)?;
    }
    Ok(())
}

/// What a comment or a group says. The others say by themselves what they do.
fn described(s: &mut Session, file: &Path, path: &[usize], said: Option<&str>) -> P<()> {
    let Some(said) = said else { return Ok(()) };
    let step = s.test(file).and_then(|t| t.step(path)).ok_or("that step is no longer there")?;
    match step.fields.iter().position(|f| ["Comment", "GroupName"].contains(&f.name.as_str())) {
        Some(i) => s.set(&Place::Step(file.into(), path.to_vec(), i), said),
        None => Err("only a comment and a group have a description that can be changed: put a comment before the step".into()),
    }
}

/// What an `If Object` looks at.
fn object_check(text: &str) -> P<ObjectCheck> {
    Ok(match text.to_lowercase().as_str() {
        "exists" => ObjectCheck::Exists,
        "not exists" => ObjectCheck::NotExists,
        "visible" => ObjectCheck::Visible,
        "not visible" => ObjectCheck::NotVisible,
        "enabled" => ObjectCheck::Enabled,
        "disabled" => ObjectCheck::Disabled,
        _ => return Err(format!("{text} is not one of exists, not exists, visible, not visible, enabled or disabled")),
    })
}

fn add_steps(desk: Desk, given: &Given) -> Answer {
    let (test, project) = (given.needed("test")?.to_string(), chosen(&desk.look.session, given)?);
    let (steps, where_) = (given.value("steps").as_array().cloned().unwrap_or_default(), given.text("at").map(String::from));
    if steps.is_empty() {
        return Err("steps is empty".into());
    }
    change(&desk, move |s| {
        let (p, file) = open_test(s, project, &test)?;
        let (parent, index) = place(s, &file, where_.as_deref())?;
        for (i, spec) in steps.iter().enumerate() {
            add_one(s, p, &file, &parent, index + i, spec).map_err(|e| format!("in the step {i} of those given: {e}. Nothing has been added"))?;
        }
        let new: Vec<Vec<usize>> = (index..index + steps.len()).map(|i| [&parent[..], &[i]].concat()).collect();
        let first = new.first().cloned();
        done(format!("Added to {test}:\n{}", told_steps(s, &file, new, false)), &file, first)
    })
}

fn change_step(desk: Desk, given: &Given) -> Answer {
    let (test, project) = (given.needed("test")?.to_string(), chosen(&desk.look.session, given)?);
    let path = step_path(given.needed("step")?)?;
    let own = |k: &str| given.text(k).map(String::from);
    let (values, kind, name, check, said) = (given.value("values").clone(), own("kind"), own("name"), own("check"), own("description"));
    let (disabled, wait) = (given.value("disabled").as_bool(), given.number("wait"));
    let (check, wanted) = (check.map(|c| object_check(&c)).transpose()?, given.number("comparisons"));
    change(&desk, move |s| {
        let (p, file) = open_test(s, project, &test)?;
        let step = s.test(&file).and_then(|t| t.step(&path)).ok_or_else(|| format!("{test} has no step {}", at(&path)))?.clone();
        let object = step.field("Object").map(|f| f.value.clone());
        if let Some(name) = &name {
            // A step of the same kind, with what both have in common.
            let kind = kind.clone().or(steps::kind_of(&step.kind).map(Into::into)).ok_or("that step cannot be changed for another one")?;
            if kind == "close-process" {
                s.set_process_action(&file, &path, name)?;
            } else {
                let text = fresh(s, p, &serde_json::json!({"kind": kind, "name": name, "object": object}))?;
                // One that only names something has its value for it.
                if ["test", "routine", "call", "find-object", "image", "ocr"].contains(&kind.as_str()) { s.change_step(&file, &path, &text)? } else { s.replace_step(&file, &path, &text)? }
            }
        } else if let Some(kind) = &kind {
            let same = s.set_method(&file, &path, kind);
            same.map_err(|e| format!("{e}: to have one of another kind, remove it and add the other"))?;
        }
        if let Some(c) = check {
            s.set_check(&file, &path, c)?;
        }
        if let Some(n) = wanted {
            compared(s, &file, &path, n)?;
        }
        put_values(s, &file, &path, &values)?;
        described(s, &file, &path, said.as_deref())?;
        if let Some(ms) = wait {
            s.set_wait(&file, &path, &ms.to_string())?;
        }
        if let Some(d) = disabled {
            s.disable_steps(&file, &Steps::one(&path).ok_or("the step is missing")?, d)?;
        }
        done(format!("Now, in {test}:\n{}", told_steps(s, &file, [path.clone()], true)), &file, Some(path))
    })
}

fn remove_steps(desk: Desk, given: &Given) -> Answer {
    let (test, project) = (given.needed("test")?.to_string(), chosen(&desk.look.session, given)?);
    let some = some_steps(given.needed("step")?, given.text("to"))?;
    change(&desk, move |s| {
        let (_, file) = open_test(s, project, &test)?;
        if some.range.end > children(s, &file, &some.parent)? {
            return Err(format!("{test} does not have those steps"));
        }
        let gone = told_steps(s, &file, some.range.clone().map(|i| [&some.parent[..], &[i]].concat()), false);
        s.remove_steps(&file, &some)?;
        done(format!("Taken out of {test}, with the numbers that they had:\n{gone}"), &file, None)
    })
}

fn move_steps(desk: Desk, given: &Given) -> Answer {
    let (test, project) = (given.needed("test")?.to_string(), chosen(&desk.look.session, given)?);
    let (some, to) = (some_steps(given.needed("step")?, given.text("to"))?, given.needed("at")?.to_string());
    change(&desk, move |s| {
        let (_, file) = open_test(s, project, &test)?;
        let (parent, index) = place(s, &file, Some(&to))?;
        let now = s.move_steps(&file, &some, &parent, index)?;
        let paths: Vec<Vec<usize>> = now.range.clone().map(|i| [&now.parent[..], &[i]].concat()).collect();
        let first = paths.first().cloned();
        done(format!("Now, in {test}:\n{}", told_steps(s, &file, paths, false)), &file, first)
    })
}

fn kinds(desk: Desk, given: &Given) -> Answer {
    let Some(kind) = given.text("kind") else {
        let mut out = vec!["On an object of the screen:".to_string()];
        let line = |o: &steps::Offer| format!("  {}: {}, {}", o.0, o.1, t!(o.2).split('¦').next().unwrap_or(""));
        out.extend(steps::methods().map(line));
        for (name, all) in steps::groups() {
            out.push(format!("{name}:"));
            out.extend(all.into_iter().filter(|o| o.0 != "click").map(line));
        }
        out.push("With kind, the values of one of them.".into());
        return text(out.join("\n"));
    };
    let n = || Some("Name".to_string());
    let near = Near { object: Some("Aliases.App.Form.control".into()), variable: n(), table: n(), picture: n(), app: n(), file: n(), pdf: n(), xml: n(), database: n(), rows: n(), label: n(), new_label: n(), process: n(), image: Some(("Set".into(), "Name".into())) };
    let (one, more) = match kind {
        "test" | "routine" | "call" if given.text("name").is_some() => {
            desk.has_suite()?;
            let session = &desk.look.session;
            let spec = serde_json::json!({"kind": kind, "name": given.text("name"), "object": given.text("object")});
            // In the project that has it, when it is not said.
            let some = chosen(session, given)?.map_or_else(|| (0..projects(session).len()).collect(), |p| vec![p]);
            let mut last = Err("the suite has no projects".to_string());
            for p in some {
                last = fresh(session, p, &spec);
                if last.is_ok() {
                    break;
                }
            }
            (last?, "")
        }
        "test" => return text("test: name is the test. Its values are the parameters of that test, by their names."),
        "routine" => return text("routine: name is Unit.Routine. Its values are the parameters of that routine, by their names."),
        "call" => return text("call: object is any object, such as aqDateTime or Log, and name its method. Its values are the parameters of that method, by their names."),
        "image" => (steps::of_image("Set", "Name", given.text("name").unwrap_or("Click"))?, "\nobject is Set.Image, of the image repository of the project, and name what is done: Click, ClickR, DblClick, HoverMouse, Drag, Exists, FindPosition… Click without it."),
        "ocr" => (steps::of_ocr("Aliases.App.Form", given.text("name").unwrap_or("Click"))?, "\nobject is in which one the text is read, and name what is done with it: Click, ClickR, DblClick, ClickNextTo, SendKeys, HoverMouse, Drag, Text, Bounds… Click without it. It is for what is only drawn: a control is better used by its name."),
        "find-object" => (steps::found(None, "Aliases.App.Form")?, "\nobject is where it is looked for, and name one of the kinds that act on an object: what is done with what is found. Without it, only whether it is there."),
        _ => (steps::create(kind, &near)?, ""),
    };
    let mut doc = xml::Doc::create(Path::new("kind"));
    doc.apply(vec![xml::Edit { range: 0..0, text: format!("<Root><TestData><Children>{one}</Children></TestData></Root>") }])?;
    let test = crate::keyword::KeywordTest::read(&doc)?;
    let step = test.steps.first().ok_or("it cannot be read")?;
    let mut out = vec![format!("{kind}: {}{more}", super::suites::sentence(step))];
    if one.contains("\"Name\"") {
        out.push("name is what it uses.".into());
    }
    for f in &step.fields {
        let choices: Vec<&str> = if f.format == Format::Int && !numbered(step, &f.name).is_empty() { numbered(step, &f.name).to_vec() } else { f.choices.iter().map(|c| c.1.as_str()).collect() };
        out.push(format!("  {} ({}): {}{}", f.name, crate::describe::label(step, f), if f.unset { "nothing".into() } else { f.shown() }, if choices.is_empty() { format!("  [{}]", crate::describe::format_name(f.format)) } else { format!("  [one of {}]", choices.join(", ")) }));
    }
    if crate::edit::holds(&step.kind) {
        out.push("It has steps inside: steps.".into());
    }
    text(out.join("\n"))
}

/// A script or a file of scenarios, by its name: its project and its file.
fn written(s: &Session, project: Option<usize>, name: &str) -> P<PathBuf> {
    listed(s, project, ListKind::Scripts, name, "script").map(|(_, l)| l.path.clone()).or_else(|e| {
        let mut files = projects(s).iter().enumerate().filter(|(i, _)| project.is_none_or(|p| p == *i)).flat_map(|(_, p)| &p.extras).filter(|x| x.kind == ExtraKind::Scenarios).flat_map(|x| &x.entries).filter(|x| x.name.eq_ignore_ascii_case(name));
        files.find_map(|x| x.file.clone()).ok_or(e)
    })
}

fn edit_script(desk: Desk, given: &Given) -> Answer {
    let (name, project) = (given.needed("script")?.to_string(), chosen(&desk.look.session, given)?);
    let (old, new) = (given.raw("old_text").replace("\r\n", "\n"), given.raw("new_text").replace("\r\n", "\n"));
    let all = given.is("all");
    change(&desk, move |s| {
        let file = written(s, project, &name)?;
        s.open_script(&file)?;
        let code = s.script(&file).ok_or("it cannot be read")?;
        let times = if old.is_empty() { 1 } else { code.matches(&old).count() };
        let (now, first) = match times {
            _ if old.is_empty() => (format!("{}{}{new}", code, if code.is_empty() || code.ends_with('\n') { "" } else { "\n" }), code.len()),
            0 => return Err("old_text is not there, as it is written".into()),
            1 => (code.replacen(&old, &new, 1), code.find(&old).unwrap_or(0)),
            _ if all => (code.replace(&old, &new), code.find(&old).unwrap_or(0)),
            n => return Err(format!("old_text is there {n} times: give more of what is around it, or all=true")),
        };
        s.set_script(&file, &now)?;
        let line = crate::script::line_of(&now, first.min(now.len()));
        let (from, to) = (line.saturating_sub(3).max(1), line + new.matches('\n').count() + 2);
        let around: Vec<String> = now.lines().enumerate().map(|(i, l)| (i + 1, l)).filter(|(n, _)| (from..=to.min(from + 60)).contains(n)).map(|(n, l)| format!("{n:4} {l}")).collect();
        done(format!("Now, in {name}{}:\n{}", if times > 1 { format!(", {times} times; the first one") } else { String::new() }, around.join("\n")), &file, None)
    })
}

fn cells(v: &Value) -> Vec<Vec<String>> {
    let said = |c: &Value| c.as_str().map_or_else(|| if c.is_null() { String::new() } else { c.to_string() }, String::from);
    v.as_array().into_iter().flatten().map(|r| r.as_array().into_iter().flatten().map(said).collect()).collect()
}

fn change_table(desk: Desk, given: &Given) -> Answer {
    let (name, project) = (given.needed("table")?.to_string(), chosen(&desk.look.session, given)?);
    let (some, rows, object) = (given.value("cells").clone(), cells(given.value("add_rows")), given.text("object").map(String::from));
    let mut gone: Vec<usize> = given.value("remove_rows").as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| n as usize).collect();
    gone.sort_unstable();
    gone.dedup();
    change(&desk, move |s| {
        let file = listed(s, project, ListKind::Tables, &name, "table").map(|(_, l)| l.path.clone())?;
        s.open_table(&file)?;
        if let Some(o) = object {
            s.set(&Place::TableObject(file.clone()), &o)?;
        }
        for c in some.as_array().into_iter().flatten() {
            let t = s.table(&file).ok_or("the table cannot be read")?;
            let row = c["row"].as_u64().ok_or("row is missing in a cell")? as usize;
            let column = match &c["column"] {
                Value::String(n) => t.columns.iter().position(|k| k.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("there is no column {n}"))?,
                n => n.as_u64().ok_or("column is missing in a cell")? as usize,
            };
            if t.rows.get(row).is_none_or(|r| column >= r.len()) {
                return Err(format!("there is no cell in row {row}, column {column}"));
            }
            if let Some(text) = cells(&serde_json::json!([[c["text"]]])).pop().and_then(|mut r| r.pop()).filter(|_| !c["text"].is_null()) {
                s.set(&Place::Cell(file.clone(), row, column), &text)?;
            }
            if let Some(yes) = c["compared"].as_bool() {
                s.edit_table(&file, |d, _| table::set_ignored(d, row, column, !yes))?;
            }
        }
        for row in gone.iter().rev() {
            s.edit_table(&file, |d, _| table::remove_row(d, *row))?;
        }
        for row in &rows {
            s.edit_table(&file, |d, t| table::insert_row(d, t.rows.len(), &row.iter().map(|c| table::Cell { text: c.clone(), kind: "String".into(), ignored: false }).collect::<Vec<_>>()))?;
        }
        done(format!("Now {name} has:\n{}", super::suites::tell_table(s.table(&file).ok_or("the table cannot be read")?).join("\n")), &file, None)
    })
}

fn kind_of(text: &str) -> P<Type> {
    Ok(match text.to_lowercase().as_str() {
        "text" | "string" => Type::Text,
        "integer" => Type::Int,
        "decimal" | "double" => Type::Float,
        "boolean" => Type::Bool,
        _ => return Err(format!("{text} is not a type: text, integer, decimal or boolean")),
    })
}

fn change_variable(desk: Desk, given: &Given) -> Answer {
    let (name, project) = (given.needed("name")?.to_string(), chosen(&desk.look.session, given)?);
    let own = |k: &str| given.text(k).map(String::from);
    let (test, rename, rows, value, remove) = (own("test"), own("rename"), own("rows_of"), given.value("value").clone(), given.is("remove"));
    let (variable, kind, note) = (!given.is("parameter"), given.text("type").map(kind_of).transpose()?, given.value("description").as_str().map(String::from));
    if !variable && test.is_none() {
        return Err("only a test has parameters: test is missing".into());
    }
    if let Some(csv) = &rows {
        desk.near(Path::new(csv))?;
    }
    change(&desk, move |s| {
        let file = match (&test, project) {
            (Some(t), _) => open_test(s, project, t)?.1,
            (None, Some(p)) => projects(s)[p].path.clone(),
            (None, None) => s.suite.as_ref().ok_or("no suite is open")?.path.clone(),
        };
        let find = |s: &Session, n: &str| s.declared(&file, variable).unwrap_or_default().iter().position(|d| d.field.name.eq_ignore_ascii_case(n));
        let (mut now, mut told) = (name.clone(), "Changed");
        if remove {
            let i = find(s, &name).ok_or_else(|| format!("there is no {name}"))?;
            if variable { s.remove_variable(&file, i)? } else { s.remove_parameter(&file, i)? }
            return done(format!("{name} is not there any more."), &file, None);
        }
        if let Some(csv) = &rows {
            if test.is_none() || !variable {
                return Err("the rows of a file are for a variable of a test: test is missing".into());
            }
            now = if let Some(i) = find(s, &name) {
                let from = s.declared(&file, true).and_then(|l| l[i].data.clone()).map(|d| d.from).filter(|f| matches!(f, Origin::Csv(_)));
                let from = from.unwrap_or(Origin::Csv(Csv { separators: ",".into(), united: false, quote: Some('"'), header: true }));
                let path = s.data_path(&file, Path::new(csv));
                s.set_data(&file, i, &Data { file: path, from, more: vec![] })?;
                name.clone()
            } else {
                let made = s.add_csv(&file, Path::new(csv))?;
                if !made.eq_ignore_ascii_case(&name) {
                    let i = find(s, &made).ok_or("the variable is not there")?;
                    s.rename_declared(&file, true, i, &name)?;
                }
                name.clone()
            };
        } else if find(s, &name).is_none() {
            let kind = kind.unwrap_or(match &value {
                Value::Number(n) if n.is_i64() => Type::Int,
                Value::Number(_) => Type::Float,
                Value::Bool(_) => Type::Bool,
                _ => Type::Text,
            });
            if variable { s.add_variable(&file, &name, kind)? } else { s.add_parameter(&file, &name, kind)? }
            told = "Made";
        } else if let (Some(kind), Some(i)) = (kind, find(s, &name)) {
            s.retype_declared(&file, variable, i, kind)?;
        }
        let i = find(s, &now).ok_or("the variable is not there")?;
        if !value.is_null() {
            let own = if variable { Place::Variable(file.clone(), i) } else { Place::Parameter(file.clone(), i) };
            if s.is_secret(&own) {
                return Err(format!("{now} is a password: only the person changes it, in Studio"));
            }
            put(s, &own, &value)?;
        }
        if let Some(n) = &note {
            s.set(&Place::DeclaredNote(file.clone(), variable, i), n)?;
        }
        if let Some(new) = &rename {
            s.rename_declared(&file, variable, i, new)?;
            now.clone_from(new);
        }
        let mut out = vec![];
        if let Some(d) = find(s, &now).and_then(|i| s.declared(&file, variable)?.get(i).cloned()) {
            super::suites::tell_declared(told, &[d], &mut out);
        }
        done(out.join("\n"), &file, None)
    })
}

fn change_test(desk: Desk, given: &Given) -> Answer {
    let (test, project) = (given.needed("test")?.to_string(), chosen(&desk.look.session, given)?);
    let tags = given.value("tags").as_str().ok_or("tags is missing")?.to_string();
    change(&desk, move |s| {
        let (_, file) = open_test(s, project, &test)?;
        s.set(&Place::Tags(file.clone()), &tags)?;
        let now = s.test(&file).map(|t| t.tags.iter().map(|t| format!("@{t}")).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        done(format!("The tags of {test}: {}", if now.is_empty() { "none" } else { &now }), &file, None)
    })
}

/// The entries of a plan with their places, also its groups.
fn plan(project: &Project) -> Vec<(String, Vec<usize>, bool)> {
    let mut names: Vec<String> = vec![];
    let mut out = vec![];
    project.each_item(&mut |path, item, _| {
        names.truncate(path.len() - 1);
        names.push(item.name.clone());
        out.push((names.join(" / "), path.to_vec(), item.group));
    });
    out
}

fn entry(project: &Project, name: &str) -> P<Vec<usize>> {
    let all = plan(project);
    let low = name.to_lowercase();
    let whole: Vec<_> = all.iter().filter(|e| e.0.to_lowercase() == low).collect();
    let some: Vec<_> = if whole.is_empty() { all.iter().filter(|e| e.0.to_lowercase().ends_with(&format!(" / {low}"))).collect() } else { whole };
    match &some[..] {
        [one] => Ok(one.1.clone()),
        [] => Err(format!("the plan of {} has no {name}. It has: {}", project.name, all.iter().map(|e| e.0.as_str()).collect::<Vec<_>>().join(", "))),
        more => Err(format!("{name} is there {} times: only the person can say which one, in Studio", more.len())),
    }
}

fn change_plan(desk: Desk, given: &Given) -> Answer {
    let p = one_project(&desk.look.session, given)?;
    let (what, name) = (given.needed("do")?.to_lowercase(), given.needed("entry")?.to_string());
    let (inside, before, minutes, values) = (given.text("in").map(String::from), given.text("before").map(String::from), given.number("minutes"), given.value("values").clone());
    let (times, choice) = (given.number("times"), given.number("choice"));
    change(&desk, move |s| {
        let project = projects(s)[p].clone();
        let (parent, index) = match (&before, &inside) {
            (Some(b), _) => {
                let mut path = entry(&project, b)?;
                let i = path.pop().unwrap_or(0);
                (path, i)
            }
            (None, Some(g)) => {
                let path = entry(&project, g)?;
                let item = project.item(&path).filter(|i| i.group).ok_or_else(|| format!("{g} is not a group"))?;
                (path.clone(), item.children.len())
            }
            (None, None) => (vec![], project.items.len()),
        };
        let one = |path: &[usize]| Steps::one(path).ok_or_else(|| "the entry is missing".to_string());
        match what.as_str() {
            "add" if name.starts_with('@') || name.contains(" and ") => s.put_tagged(p, (&parent, index), None, &name)?,
            "add" if name.starts_with("Scenarios|") => {
                let mut parts = name.splitn(3, '|').skip(1);
                let (file, one_) = (parts.next().unwrap_or(""), parts.next());
                s.plan_scenario(p, file, one_)?;
                let last = projects(s)[p].items.len() - 1;
                if !parent.is_empty() || index < last {
                    s.move_items(p, &one(&[last])?, &parent, index)?;
                }
            }
            "add" => {
                let test = project.keyword(&name).ok_or_else(|| format!("{} has no test {name}. A routine is run with a test that calls it, or by its tags", project.name))?;
                s.add_test(p, &test.path, Some((&parent, index)))?;
            }
            "group" => s.add_group(p, &parent, index, &name)?,
            "remove" => s.remove_items(p, &one(&entry(&project, &name)?)?)?,
            "enable" | "disable" => s.set(&Place::ItemEnabled(p, entry(&project, &name)?), if what == "enable" { "True" } else { "False" })?,
            "move" => drop(s.move_items(p, &one(&entry(&project, &name)?)?, &parent, index)?),
            "limit" => s.set(&Place::ItemLimit(p, entry(&project, &name)?), &minutes.ok_or("minutes is missing")?.to_string())?,
            "times" => s.set(&Place::ItemTimes(p, entry(&project, &name)?), &times.ok_or("times is missing")?.to_string())?,
            "failing" => s.set(&Place::ItemFailing(p, entry(&project, &name)?), &choice.ok_or("choice is missing")?.to_string())?,
            "give" => {
                let path = entry(&project, &name)?;
                for (k, v) in values.as_object().ok_or("values is missing")? {
                    let i = project.item(&path).and_then(|i| i.parameters.iter().position(|f| f.name.eq_ignore_ascii_case(k))).ok_or_else(|| format!("{name} has no parameter {k}"))?;
                    put(s, &Place::ItemParameter(p, path.clone(), i), v)?;
                }
            }
            _ => return Err(format!("{what} is not one of add, group, remove, enable, disable, move, limit, times, failing or give")),
        }
        let mut out = vec![];
        super::suites::tell_plan(&projects(s)[p], &mut out);
        done(format!("Now the plan of {} is:\n{}", project.name, out.join("\n")), &project.path, None)
    })
}

fn change_project(desk: Desk, given: &Given) -> Answer {
    let p = one_project(&desk.look.session, given)?;
    let (setting, value) = (given.needed("setting")?.to_string(), given.value("value").clone());
    change(&desk, move |s| {
        let project = projects(s)[p].clone();
        let own = match setting.to_lowercase().as_str() {
            "runs" => Place::ProjectEnabled(p),
            "stops" => Place::ProjectStops(p),
            "limit" => Place::ProjectLimit(p),
            _ => {
                let i = project.properties.iter().position(|x| x.known.name.eq_ignore_ascii_case(&setting) || x.known.id.eq_ignore_ascii_case(&setting));
                Place::Property(project.path.clone(), i.ok_or_else(|| format!("{} has no setting {setting}. They are: {}", project.name, properties::KNOWN.iter().map(|k| k.name).collect::<Vec<_>>().join(", ")))?)
            }
        };
        put(s, &own, &value)?;
        let now = s.field(&own).map(|f| f.shown()).unwrap_or_default();
        done(format!("{setting} of {}: {now}", project.name), &project.path, None)
    })
}

/// An entry of one of the other parts of a project, by its name: its list, the place of the part and that of the entry.
fn extra(project: &Project, kind: ExtraKind, name: &str) -> P<(PathBuf, usize, usize)> {
    project.extras.iter().enumerate().filter(|(_, x)| x.kind == kind).find_map(|(e, x)| Some((x.path.clone(), e, x.entries.iter().position(|n| n.name.eq_ignore_ascii_case(name))?)))
        .ok_or_else(|| format!("{} has no {name}: suite_overview says what it has", project.name))
}

fn extra_kind(what: &str) -> Option<ExtraKind> {
    Some(match what {
        "app" => ExtraKind::Apps,
        "file" | "pdf" => ExtraKind::Files,
        "picture" => ExtraKind::Regions,
        "xml" => ExtraKind::Xml,
        "object" => ExtraKind::Objects,
        "event" => ExtraKind::Events,
        "scenarios" => ExtraKind::Scenarios,
        _ => return None,
    })
}

fn list_kind(what: &str) -> Option<ListKind> {
    Some(match what {
        "test" => ListKind::Keywords,
        "script" => ListKind::Scripts,
        "table" => ListKind::Tables,
        _ => return None,
    })
}

fn change_app(desk: Desk, given: &Given) -> Answer {
    let p = one_project(&desk.look.session, given)?;
    let name = given.needed("name")?.to_string();
    let some = [("parameters", apps::PARAMETERS), ("work_folder", apps::WORK_FOLDER)].map(|(k, i)| (given.value(k).as_str().map(String::from), i));
    let (program, times) = (given.text("program").map(String::from), given.number("times"));
    change(&desk, move |s| {
        let project = projects(s)[p].clone();
        let (list, _, i) = extra(&project, ExtraKind::Apps, &name)?;
        if let Some(path) = program {
            s.set(&Place::AppPath(list.clone(), i), &path)?;
        }
        for (value, field) in some.into_iter().filter_map(|(v, f)| Some((v?, f))) {
            s.set(&Place::App(list.clone(), i, field), &value)?;
        }
        if let Some(n) = times {
            s.set(&Place::App(list.clone(), i, apps::COUNT), &n.to_string())?;
        }
        let now = s.programs(&list).and_then(|l| l.get(i)).map(super::suites::tell_app).unwrap_or_default();
        done(now, &list, None)
    })
}

fn language(name: &str) -> P<Option<Language>> {
    Language::ALL.into_iter().find(|l| Language::called(*l).eq_ignore_ascii_case(name)).ok_or_else(|| format!("{name} is not JavaScript, Python, VBScript, JScript, C#Script, C++Script nor DelphiScript"))
}

fn create(desk: Desk, given: &Given) -> Answer {
    let what = given.needed("what")?.to_lowercase();
    let own = |k: &str| given.text(k).map(String::from);
    let (name, from, folder, written) = (own("name").unwrap_or_default(), own("from"), own("folder").map(PathBuf::from), given.value("text").as_str().map(String::from));
    // Those that write something in the disk by themselves.
    if (["file", "picture", "xml", "pdf", "project", "suite"].contains(&what.as_str()) || what == "object" && from.is_some()) && !desk.look.session.settings.agents.save {
        return Err(format!("{what}: it is written in the disk at once, and saving is not allowed. The person can allow it in the settings of Studio, in Agents"));
    }
    let is_path = |t: &str| t.contains(['\\', '/']) || Path::new(t).extension().is_some();
    if let Some(f) = from.as_ref().filter(|f| what != "app" && what != "event" && is_path(f)) {
        desk.near(Path::new(f))?;
    }
    if let Some(f) = &folder {
        desk.near(f)?;
    }
    let speaks = given.text("language").map(language).transpose()?;
    if what == "suite" {
        // Written, and open in the place of the one of now.
        let file = desk.look.session.create_suite_in(folder.as_deref(), &name, &[], speaks.flatten())?;
        desk.host.open(&file)?;
        return text(format!("{} is made, and open.", file.display()));
    }
    if what == "project" {
        desk.has_suite()?;
        return change(&desk, move |s| {
            let file = match &from {
                Some(f) if has_extension(Path::new(f), "mds") => {
                    s.add_project(Path::new(f))?;
                    PathBuf::from(f)
                }
                Some(other) => {
                    let like = projects(s).iter().position(|p| p.name.eq_ignore_ascii_case(other)).ok_or_else(|| format!("there is no project {other}"))?;
                    s.create_project(folder.as_deref(), &name, Some(like))?
                }
                None => s.create_project_in(folder.as_deref(), &name, None, speaks.flatten())?,
            };
            done(format!("{} is in the suite, the last one. Its files are written; that the suite has it, when it is saved.", file.display()), &file, None)
        });
    }
    desk.has_suite()?;
    let p = one_project(&desk.look.session, given)?;
    let mut shown = Shown { columns: given.list("columns").iter().map(|c| c.to_string()).collect(), rows: cells(given.value("rows")) };
    let mut object = own("object");
    let mut kept = None;
    if what == "object" && from.is_none() {
        if given.value("control").is_null() {
            return Err("control is missing: the one of the open application that is kept, or from, a file .tcObject".into());
        }
        let mut k = super::app::stored(&desk, given, given.is("inside"))?;
        let wanted = given.list("properties");
        if !wanted.is_empty() {
            fn has(k: &crate::objects::Kept, n: &str) -> bool {
                k.properties.iter().any(|p| p.name.eq_ignore_ascii_case(n)) || k.children.iter().any(|c| has(c, n))
            }
            if let Some(n) = wanted.iter().find(|n| !has(&k, n)) {
                return Err(format!("{} does not have {n}: app_control says what it has", k.name));
            }
            choose_only(&mut k, &wanted);
        }
        kept = Some(k);
    } else if !given.value("control").is_null() {
        let (rows, alias) = super::app::rows(&desk, p, given)?;
        shown = rows;
        object = object.or(alias);
    }
    let plan = given.value("plan").as_bool().unwrap_or(true);
    change(&desk, move |s| {
        let project = projects(s)[p].clone();
        let file_of = |s: &Session, kind: ListKind| from.as_ref().map(|f| {
            if is_path(f) { Ok((PathBuf::from(f), true)) } else { listed(s, Some(p), kind, f, "one called").map(|(_, l)| (l.path.clone(), false)) }
        }).transpose();
        let place = |all: Vec<PathBuf>| folder.clone().or(all.into_iter().next()).ok_or_else(|| "folder is missing".to_string());
        match what.as_str() {
            "test" => {
                let end = [];
                let at = plan.then_some((&end[..], project.items.len()));
                let file = match file_of(s, ListKind::Keywords)? {
                    Some((f, true)) => {
                        s.add_test(p, &f, at)?;
                        f
                    }
                    copy => s.create_test(p, &name, &place(s.test_folders(p))?, copy.as_ref().map(|c| c.0.as_path()), at)?,
                };
                s.open_test(&file)?;
                done(format!("{} is in {}{}.", file.display(), project.name, if plan { ", at the end of its plan" } else { ", out of its plan" }), &file, None)
            }
            "script" => {
                let file = match file_of(s, ListKind::Scripts)? {
                    Some((f, true)) => {
                        s.add_part(p, ListKind::Scripts, &f)?;
                        f
                    }
                    copy => s.create_script(p, &name, &place(s.folders_of(p, ListKind::Scripts))?, copy.as_ref().map(|c| c.0.as_path()))?,
                };
                s.open_script(&file)?;
                if let Some(t) = &written {
                    s.set_script(&file, &t.replace("\r\n", "\n"))?;
                }
                let routines: Vec<String> = super::suites::routines(&file, &s.script(&file).unwrap_or_default()).into_iter().map(|r| r.name).collect();
                done(format!("{} is in {}. Its routines: {}", file.display(), project.name, routines.join(", ")), &file, None)
            }
            "table" => {
                let file = match file_of(s, ListKind::Tables)? {
                    Some((f, true)) => {
                        s.add_part(p, ListKind::Tables, &f)?;
                        f
                    }
                    copy => {
                        let folder = place(s.folders_of(p, ListKind::Tables))?;
                        match copy {
                            Some((f, _)) => s.create_table(p, &name, &folder, Some(&f), "", (1, 1))?,
                            None => s.create_table_with(p, &name, &folder, object.as_deref().ok_or("object is missing: the control that it is compared with")?, &shown, false)?,
                        }
                    }
                };
                s.open_table(&file)?;
                done(format!("{} is in {}:\n{}", file.display(), project.name, super::suites::tell_table(s.table(&file).ok_or("the table cannot be read")?).join("\n")), &file, None)
            }
            "scenarios" => {
                if !project.extras.iter().any(|x| x.kind == ExtraKind::Scenarios) {
                    s.create_scenarios(p)?;
                }
                let file = s.add_feature(p, &name, from.as_deref().map(Path::new))?;
                if let Some(t) = &written {
                    s.open_script(&file)?;
                    s.set_script(&file, &t.replace("\r\n", "\n"))?;
                }
                done(format!("{} is in {}, out of its plan: change_plan adds it, as Scenarios|{name}.", file.display(), project.name), &file, None)
            }
            "app" => {
                let program = from.as_ref().ok_or("from is missing: the file of the program")?;
                let list = s.add_program_to(p, Path::new(program))?;
                let now = s.programs(&list).and_then(|l| l.last()).map(super::suites::tell_app).unwrap_or_default();
                done(now, &list, None)
            }
            "file" | "picture" | "xml" | "pdf" => {
                let source = PathBuf::from(from.as_ref().ok_or("from is missing: the file")?);
                let (list, name) = match what.as_str() {
                    "file" => s.add_file(p, &source)?,
                    "picture" => s.add_region(p, &source)?,
                    "xml" => s.add_xml(p, &source)?,
                    _ => s.add_pdf(p, &source)?,
                };
                done(format!("{} has it, as {name}.", project.name), &list, None)
            }
            "event" => {
                let known = events::find(&name).ok_or_else(|| format!("there is no event {name}. They are: {}", events::EVENTS.iter().map(|e| e.name).collect::<Vec<_>>().join(", ")))?;
                if !project.extras.iter().any(|x| x.kind == ExtraKind::Events) {
                    s.create_events(p)?;
                }
                let there = s.events_of(&projects(s)[p]).iter().any(|c| c.events.iter().any(|e| e.eq_ignore_ascii_case(known.name)));
                if !there {
                    s.add_events(p, &[known.name])?;
                }
                if let Some(by) = &from {
                    let by = match by.split_once('.') {
                        Some((u, r)) => crate::session::answers::by_routine(project.scripts.iter().find(|x| x.name.eq_ignore_ascii_case(u)).ok_or_else(|| format!("there is no script {u}"))?, r),
                        None => crate::session::answers::by_test(project.keyword(by).ok_or_else(|| format!("there is no test {by}"))?),
                    };
                    s.answer(p, known.name, Some(&by))?;
                }
                done(format!("{} answers {}{}.", project.name, known.name, from.as_ref().map(|f| format!(" with {f}")).unwrap_or_default()), &project.path, None)
            }
            "object" => {
                let (list, name) = match (&kept, &from) {
                    (Some(k), _) => s.add_object(p, &if name.is_empty() { s.free_object_name(p, k) } else { name.clone() }, k)?,
                    (None, Some(f)) => s.add_object_file(p, Path::new(f))?,
                    _ => return Err("control is missing".into()),
                };
                let file = s.programs(&list).and_then(|l| l.iter().find(|e| e.name == name)?.file.clone()).ok_or("it is no longer there")?;
                done(format!("{name} is in Objects of {}. Objects.{name}.Check(control) compares with it:\n{}", project.name, super::suites::tell_object(&s.object(&file)?, false).join("\n")), &list, None)
            }
            "map" => {
                let folder = folder.clone().or_else(|| project.path.parent().map(Into::into)).ok_or("folder is missing")?;
                let file = s.create_map(p, &name, &folder)?;
                done(format!("{} is the name mapping of {}.", file.display(), project.name), &file, None)
            }
            _ => Err(format!("{what} cannot be made: test, script, table, scenarios, app, file, picture, xml, pdf, object, event, map, project or suite")),
        }
    })
}

/// Leaves chosen only some properties, by their names, wherever they are.
fn choose_only(k: &mut crate::objects::Kept, names: &[&str]) {
    k.properties.iter_mut().for_each(|p| p.selected = names.iter().any(|n| n.eq_ignore_ascii_case(&p.name)));
    k.children.iter_mut().for_each(|c| choose_only(c, names));
}

fn change_object(desk: Desk, given: &Given) -> Answer {
    let p = one_project(&desk.look.session, given)?;
    let name = given.needed("name")?.to_string();
    let now = if given.value("control").is_null() { None } else { Some(super::app::stored(&desk, given, true)?) };
    let path = given.text("place").unwrap_or("").split('.').filter(|p| !p.trim().is_empty()).map(|p| p.trim().parse::<usize>().map_err(|_| "place is as read_object says it: 1.0")).collect::<Result<Vec<_>, _>>()?;
    let names = |k: &str| given.list(k).iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let (on, off, whole) = (names("compare"), names("ignore"), given.value("compared").as_bool());
    let value = match (given.text("property"), given.value("value").as_str()) {
        (Some(n), Some(v)) => Some((n.to_string(), v.to_string())),
        (None, None) => None,
        _ => return Err("property and value go together".into()),
    };
    change(&desk, move |s| {
        let project = projects(s)[p].clone();
        let (list, _, i) = extra(&project, ExtraKind::Objects, &name)?;
        let file = s.programs(&list).and_then(|l| l.get(i)?.file.clone()).ok_or("it has no file")?;
        if let Some(k) = &now {
            s.renew_object(&file, k)?;
        }
        let find = |s: &Session, n: &str| -> P<usize> {
            let k = s.object(&file)?;
            let k = k.at(&path).ok_or("there is nothing in that place: read_object says them")?;
            k.properties.iter().position(|x| x.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("{} does not keep {n}: read_object with all=true says what it has", k.name))
        };
        for (names, on) in [(&on, true), (&off, false)] {
            for n in names {
                let i = find(s, n)?;
                s.select_in_object(&file, (path.clone(), Some(i)), on)?;
            }
        }
        if let Some(on) = whole {
            s.select_in_object(&file, (path.clone(), None), on)?;
        }
        if let Some((n, v)) = &value {
            let i = find(s, n)?;
            s.set_in_object(&file, (path.clone(), Some(i)), v)?;
        }
        done(super::suites::tell_object(&s.object(&file)?, false).join("\n"), &file, None)
    })
}

fn remove(desk: Desk, given: &Given) -> Answer {
    let (what, name) = (given.needed("what")?.to_lowercase(), given.needed("name")?.to_string());
    let (files, used) = (given.is("files"), given.is("used"));
    let p = if what == "project" {
        projects(&desk.look.session).iter().position(|p| p.name.eq_ignore_ascii_case(&name)).ok_or_else(|| format!("there is no project {name}"))?
    } else {
        one_project(&desk.look.session, given)?
    };
    let session = &desk.look.session;
    let project = &projects(session)[p];
    let goes = match (what.as_str(), list_kind(&what), extra_kind(&what)) {
        ("project", ..) => Goes::Project,
        (_, Some(kind), _) => {
            let i = project.files(kind).iter().position(|l| l.name.eq_ignore_ascii_case(&name)).ok_or_else(|| format!("{} has no {what} {name}", project.name))?;
            if kind == ListKind::Keywords { Goes::Test(i) } else { Goes::Part(kind, i) }
        }
        (_, _, Some(kind)) => extra(project, kind, &name).map(|(_, e, i)| Goes::Entry(e, i))?,
        _ => return Err(format!("{what} cannot be taken out: test, script, table, scenarios, app, file, picture, xml, object, event or project")),
    };
    // With its file, whoever has it in another project or suite loses it too.
    let users: Vec<String> = session.places_of(p, &goes, files).iter().filter(|x| !x.uses.is_empty() || !x.own).map(|x| if x.uses.is_empty() { format!("{} has it too", x.project) } else { format!("{}: {}", x.project, x.uses.join(", ")) }).collect();
    if !users.is_empty() && !used {
        return Err(format!("{name} is used, and nothing has been done:\n{}\nWith used=true it goes all the same, and that fails", users.join("\n")));
    }
    let (own, title) = (project.path.clone(), project.name.clone());
    change(&desk, move |s| {
        s.take_out(p, &goes, files)?;
        done(format!("{name} is out of {}{}.", if goes == Goes::Project { "the suite" } else { &title }, if files { ", and its files go to the Recycle Bin when it is saved" } else { ". Its file stays in the disk" }), &own, None)
    })
}

fn rename(desk: Desk, given: &Given) -> Answer {
    let p = one_project(&desk.look.session, given)?;
    let (what, name, new) = (given.needed("what")?.to_lowercase(), given.needed("name")?.to_string(), given.needed("new_name")?.to_string());
    change(&desk, move |s| {
        let project = projects(s)[p].clone();
        if let Some(kind) = list_kind(&what) {
            let file = listed(s, Some(p), kind, &name, &what).map(|(_, l)| l.path.clone())?;
            let (now, others) = s.rename_file(kind, &file, &new)?;
            return done(format!("{name} is {new} now: {}. {others} files more change.", now.display()), &now, None);
        }
        if what == "entry" {
            s.set(&Place::ItemName(p, entry(&project, &name)?), &new)?;
            return done(format!("The entry {name} is called {new}."), &project.path, None);
        }
        let kind = extra_kind(&what).filter(|k| ![ExtraKind::Events, ExtraKind::Scenarios].contains(k)).ok_or_else(|| format!("{what} cannot be renamed: test, script, table, entry, app, file, picture, xml or object"))?;
        let (list, _, i) = extra(&project, kind, &name)?;
        let used = if kind == ExtraKind::Apps { s.uses_of_programs(p, &[&name]).concat() } else { vec![] };
        s.set(&Place::App(list.clone(), i, apps::NAME), &new)?;
        // Those of a program keep its old name.
        let left = if used.is_empty() { String::new() } else { format!(" These name it as before, and have to be changed: {}", used.iter().map(|u| u.name.as_str()).collect::<Vec<_>>().join(", ")) };
        done(format!("{name} is {new} now.{left}"), &list, None)
    })
}

fn undo(desk: Desk, _: &Given) -> Answer {
    text(desk.host.undo()?)
}

fn save(desk: Desk, _: &Given) -> Answer {
    desk.has_suite()?;
    text(desk.host.save()?)
}
