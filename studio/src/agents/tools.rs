//! The tools that an agent has: how each one is told, what it needs and how what it says is cut. What they do is in a file for each part.
//!
//! A new one is a `Tool` in the list of its part, and a new part, one more in `all`.

use super::{Host, Level, Look, app, edits, runs, suites};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// What an agent has to know before it begins.
pub const INSTRUCTIONS: &str = "OpenGUITest edits and runs suites of TestComplete: projects with keyword tests, scripts and Gherkin scenarios that test desktop applications of Windows. \
    These tools work with OpenGUITest Studio, in the suite that it has open, also with what is not saved; it is opened if it was closed, and the person sees there what is done. \
    Begin with studio, that says what is open and what is allowed, and suite_overview. The number before each step of a test (4/1 is step 1 inside of step 4, from 0) is the one that the errors, \
    search and check say, and changes when steps are added before. The tests of a project usually depend on its order: one of the first opens the application, that has to be open for the others. \
    To find out why a test fails: run, run_status until it ends, failures, and read_test at the step that it says; with stop_at, run stops at a step and debug says its values. Only one run fits in the computer. \
    To write a test: look at how others of the project do it, open the application, app_controls to know its controls and their aliases, app_do to see how it behaves, map_control for the controls without an alias, step_kinds and add_steps; then check, save and run it. \
    What is changed is in the window, without saving, and what runs is what is saved. An alias that is not in the name mapping does not work.";

pub enum Content {
    Text(String),
    /// A PNG.
    Picture(Vec<u8>),
}

/// What a tool says, or why it could not do it.
pub type Answer = Result<Vec<Content>, String>;

pub fn text(t: impl Into<String>) -> Answer {
    Ok(vec![Content::Text(t.into())])
}

/// Something that a tool takes: its name, its kind for JSON Schema and what it is. A kind that ends in `[]` is a list, `rows` is a list of lists of texts, and `any` takes anything.
pub type Parameter = (&'static str, &'static str, &'static str);

pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// What has to be allowed.
    pub needs: Level,
    pub takes: &'static [Parameter],
    /// The first ones that cannot be left out.
    pub required: usize,
    pub call: fn(Desk, &Given) -> Answer,
}

pub const PROJECT: Parameter = ("project", "string", "Name of a project of the suite");
pub const SKIP: Parameter = ("skip", "integer", "Lines to skip, to go on with a long answer: it says how many");

fn all() -> impl Iterator<Item = &'static Tool> {
    suites::TOOLS.iter().chain(runs::TOOLS).chain(app::TOOLS).chain(edits::TOOLS)
}

/// What an agent gives to a tool.
pub struct Given<'a>(&'a Map<String, Value>);

impl Given<'_> {
    pub fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name)?.as_str().map(str::trim).filter(|t| !t.is_empty())
    }

    /// As it comes; nothing when it is not given.
    pub fn value(&self, name: &str) -> &Value {
        self.0.get(name).unwrap_or(&Value::Null)
    }

    /// With its spaces.
    pub fn raw(&self, name: &str) -> &str {
        self.value(name).as_str().unwrap_or("")
    }

    pub fn needed(&self, name: &str) -> Result<&str, String> {
        self.text(name).ok_or_else(|| format!("{name} is missing"))
    }

    pub fn number(&self, name: &str) -> Option<u64> {
        self.0.get(name)?.as_u64()
    }

    pub fn is(&self, name: &str) -> bool {
        self.0.get(name).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn list(&self, name: &str) -> Vec<&str> {
        self.0.get(name).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect()
    }

    pub fn skip(&self) -> usize {
        self.number("skip").unwrap_or(0) as usize
    }
}

/// Whether what is given is what the tool takes: something that is not understood has to be said, or the agent believes that it was followed.
fn fits(tool: &Tool, given: &Map<String, Value>) -> Result<(), String> {
    for (name, value) in given.iter().filter(|(_, v)| !v.is_null()) {
        let Some((_, kind, _)) = tool.takes.iter().find(|t| t.0 == name) else {
            return Err(format!("{} does not take {name}. It takes: {}", tool.name, tool.takes.iter().map(|t| t.0).collect::<Vec<_>>().join(", ")));
        };
        let right = match *kind {
            "string" => value.is_string(),
            "integer" => value.is_u64(),
            "boolean" => value.is_boolean(),
            "object" => value.is_object(),
            "any" => true,
            "rows" => value.as_array().is_some_and(|a| a.iter().all(Value::is_array)),
            "object[]" => value.as_array().is_some_and(|a| a.iter().all(Value::is_object)),
            "integer[]" => value.as_array().is_some_and(|a| a.iter().all(Value::is_u64)),
            _ => value.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
        };
        if !right {
            return Err(format!("{name} has to be {}", match *kind { "string[]" => "a list of texts", "object[]" => "a list of objects", "integer[]" => "a list of numbers", "rows" => "a list of lists of texts", k => k }));
        }
    }
    match tool.takes[..tool.required].iter().find(|t| given.get(t.0).is_none_or(Value::is_null)) {
        Some(t) => Err(format!("{} is missing: {}", t.0, t.2)),
        None => Ok(()),
    }
}

/// The lines of an answer, up to what an agent can read at once.
pub fn page(lines: &[String], skip: usize) -> String {
    const LINES: usize = 400;
    const LETTERS: usize = 30_000;
    const LONGEST: usize = 2000;
    let (mut out, mut done) = (String::new(), 0);
    for l in lines.iter().skip(skip).take(LINES) {
        if out.len() > LETTERS {
            break;
        }
        match l.char_indices().nth(LONGEST) {
            Some((at, _)) => out += &format!("{}… ({} letters in all)\n", &l[..at], l.chars().count()),
            None => out += &format!("{l}\n"),
        }
        done += 1;
    }
    let next = skip + done;
    if next < lines.len() {
        out += &format!("… {} lines more: skip={next}\n", lines.len() - next);
    } else if done == 0 && skip > 0 {
        out += &format!("There are only {} lines\n", lines.len());
    }
    out
}

/// The tools, as the protocol tells them. All of them, also those that are not allowed: they say how to allow them.
pub fn list() -> Vec<Value> {
    all().map(|t| {
        let of = |kind: &str| match kind.strip_suffix("[]") {
            Some(one) => json!({"type": "array", "items": {"type": one}}),
            None if kind == "any" => json!({}),
            None if kind == "rows" => json!({"type": "array", "items": {"type": "array", "items": {"type": "string"}}}),
            None => json!({"type": kind}),
        };
        let properties: Map<String, Value> = t.takes.iter().map(|(name, kind, about)| {
            let mut p = of(kind);
            p["description"] = json!(about);
            (name.to_string(), p)
        }).collect();
        json!({
            "name": t.name, "title": t.title, "description": t.about,
            "inputSchema": {"type": "object", "properties": properties, "required": t.takes[..t.required].iter().map(|p| p.0).collect::<Vec<_>>(), "additionalProperties": false},
            // A test does whatever it says.
            "annotations": {"readOnlyHint": t.needs == Level::Read, "destructiveHint": (t.needs == Level::Run || t.needs == Level::Save), "openWorldHint": t.needs == Level::Run},
        })
    }).collect()
}

pub fn call(host: &dyn Host, name: &str, given: &Value) -> Answer {
    let tool = all().find(|t| t.name == name).ok_or_else(|| format!("there is no tool {name}"))?;
    let none = Map::new();
    let given = match given {
        Value::Null => &none,
        Value::Object(o) => o,
        _ => return Err("the arguments have to be an object".into()),
    };
    fits(tool, given)?;
    let desk = Desk { host, look: host.look()? };
    if !desk.look.session.settings.agents.may(tool.needs) {
        return Err(format!("{name} is not allowed. The person can allow it in the settings of Studio, in Agents"));
    }
    host.doing(tool.title);
    (tool.call)(desk, &Given(given))
}

/// Studio, as a tool finds it.
pub struct Desk<'a> {
    pub host: &'a dyn Host,
    pub look: Look,
}

impl Desk<'_> {
    /// There is a suite, or it is said how to open one.
    pub fn has_suite(&self) -> Result<(), String> {
        self.look.session.suite.as_ref().map(|_| ()).ok_or_else(|| "no suite is open in Studio: suites says which ones there are, and open_suite opens one".into())
    }

    /// Whether a file is with the suite, or in one of the folders of the settings: the others are not for the agents.
    pub fn near(&self, file: &Path) -> Result<(), String> {
        let allowed = &self.look.session.settings.agents;
        let real = std::fs::canonicalize(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let home = self.look.session.home();
        let mut all = allowed.folders.iter().chain(&allowed.read_folders).chain(&home).filter_map(|f| std::fs::canonicalize(f).ok());
        if all.any(|f| real.starts_with(f)) { Ok(()) } else { Err(format!("{} is not with the suite, nor in the folders of the agents. The person can add its folder in the settings, in Agents", file.display())) }
    }

    /// Whether a suite can be opened or, with `run`, run: it has been opened in Studio, or is in one of the folders of the settings.
    pub fn reaches(&self, file: &Path, run: bool) -> Result<(), String> {
        let allowed = &self.look.session.settings.agents;
        let real = std::fs::canonicalize(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let within = |list: &[PathBuf]| list.iter().filter_map(|f| std::fs::canonicalize(f).ok()).any(|f| real.starts_with(f));
        // One that is only to read is so also inside of another one.
        if within(&allowed.read_folders) {
            return if run { Err(format!("{} is in a folder where the agents can only read", file.display())) } else { Ok(()) };
        }
        if within(&allowed.folders) || within(&self.look.recent) || self.look.session.suite.as_ref().is_some_and(|s| within(std::slice::from_ref(&s.path))) {
            return Ok(());
        }
        Err(format!("{} has not been opened in Studio, and is out of the folders of the agents. The person can open it, or add its folder in the settings, in Agents", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_answer_goes_in_parts() {
        let lines: Vec<String> = (0..1000).map(|i| i.to_string()).collect();
        let first = page(&lines, 0);
        assert!(first.starts_with("0\n1\n") && first.ends_with("399\n… 600 lines more: skip=400\n"), "{first}");
        assert!(page(&lines, 800).ends_with("999\n"));
        assert_eq!(page(&lines, 1000), "There are only 1000 lines\n");
        // Not in the middle of a letter, nor without any line.
        assert!(page(&["ñ".repeat(50_000), "b".into()], 0).ends_with("… (50000 letters in all)\nb\n"));
    }

    #[test]
    fn each_tool_is_told() {
        let names: std::collections::HashSet<&str> = all().map(|t| t.name).collect();
        assert_eq!(names.len(), all().count());
        for t in list() {
            assert!(t["inputSchema"]["type"] == "object" && !t["description"].as_str().unwrap().is_empty(), "{t}");
        }
        let read = all().find(|t| t.name == "read_test").unwrap();
        let wrong = |given: Value| fits(read, given.as_object().unwrap()).err().unwrap();
        assert!(wrong(json!({})).starts_with("test is missing"));
        assert!(wrong(json!({"test": "A", "page": 2})).contains("does not take page"));
        assert!(wrong(json!({"test": 5})).contains("has to be string"));
        assert!(fits(all().find(|t| t.name == "run").unwrap(), json!({"tests": "A"}).as_object().unwrap()).err().unwrap().contains("a list of texts"));
    }
}
