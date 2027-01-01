//! From the log of a run to the steps of the tests.
//!
//! the runner says in which step each error happened. For the results of before it did, and those of
//! TestExecute, it is found out by the folders of the log (groups and called tests open one) and by what
//! the error names. When several steps fit, all are given.

use crate::keyword::{Format, KeywordTest, Kind, Source, Step};
use crate::suite::Project;
use crate::xml::Doc;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Where something was done, on its picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// Left, top, right and bottom of the control.
    pub area: [f32; 4],
    /// Where it was clicked.
    pub point: Option<(f32, f32)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub seconds: f64,
    pub depth: usize,
    pub level: String,
    pub text: String,
    pub picture: Option<PathBuf>,
    pub mark: Option<Mark>,
    /// Test and position of the step where an error happened, when the runner says it.
    pub step: Option<(String, Vec<usize>)>,
    /// File with what a control had, when it was not like its table.
    pub table: Option<PathBuf>,
    /// File with what was compared with a stored one, when it was not the same.
    pub new: Option<PathBuf>,
    /// The line of a script that wrote it, from 1, and the key of the script in its project.
    pub code: Option<(String, usize)>,
    /// An action, as its step is told.
    pub told: Option<String>,
    /// A file or an address that it points to.
    pub link: Option<String>,
}

/// A day and a time of here.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    /// `25/12/2026`
    day: String,
    pub(crate) second: f64,
}

impl Moment {
    /// `2026-12-25T10:53:31`, or `20261225-105331` as the folders of the runs.
    pub fn parse(text: &str) -> Option<Moment> {
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        if digits.len() != 14 || !text.chars().all(|c| c.is_ascii_digit() || "-:T".contains(c)) {
            return None;
        }
        let n = |from: usize, to: usize| digits[from..to].parse::<u32>().unwrap_or(0);
        let good = (1..=12).contains(&n(4, 6)) && (1..=31).contains(&n(6, 8)) && n(8, 10) < 24 && n(10, 12) < 60 && n(12, 14) < 61;
        good.then(|| Moment { day: format!("{}/{}/{}", &digits[6..8], &digits[4..6], &digits[..4]), second: f64::from(n(8, 10) * 3600 + n(10, 12) * 60 + n(12, 14)) })
    }

    /// The time some seconds later: `10:53:33`
    pub fn after(&self, seconds: f64) -> String {
        let s = (self.second + seconds.max(0.0)) as u64 % 86400;
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }

    pub fn text(&self) -> String {
        format!("{} {}", self.day, self.after(0.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TestResult {
    pub project: String,
    pub name: String,
    /// What it runs: `KeywordTests - Name`. Only when it is said.
    pub label: String,
    /// The results of before did not say it.
    pub started: Option<Moment>,
    pub seconds: f64,
    /// An error before it stopped the run.
    pub skipped: bool,
    pub log: Vec<Line>,
}

/// A scenario in the log of its test: from its line to `end`, and the worst that there was, 2 an error and 1 a warning.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub line: usize,
    pub end: usize,
    pub name: String,
    pub seconds: f64,
    pub worst: u8,
}

impl TestResult {
    /// Positions of the errors in the log.
    pub fn errors(&self) -> Vec<usize> {
        (0..self.log.len()).filter(|&i| self.log[i].level == "Error").collect()
    }

    /// The scenarios that an entry of the plan has run, when it is a file of them: TestComplete counts each one as a test.
    pub fn scenarios(&self) -> Vec<Part> {
        // `Scenarios\Orders - [All Scenarios]`
        if !self.label.starts_with("Scenarios\\") {
            return vec![];
        }
        let top: Vec<usize> = (0..self.log.len()).filter(|&i| self.log[i].depth == 0 && self.log[i].level == "Folder").collect();
        top.iter().enumerate().map(|(n, &line)| {
            let next = top.get(n + 1).copied();
            let end = next.unwrap_or(self.log.len());
            let own = &self.log[line + 1..end];
            Part {
                line, end, name: self.log[line].text.clone(), seconds: (next.map_or(self.seconds.max(self.log[end - 1].seconds), |i| self.log[i].seconds) - self.log[line].seconds).max(0.0),
                worst: if own.iter().any(|l| l.level == "Error") { 2 } else { u8::from(own.iter().any(|l| l.level == "Warning")) },
            }
        }).collect()
    }
}

const LEVELS: [&str; 6] = ["Message", "Event", "Checkpoint", "Warning", "Error", "Folder"];

/// `  12.30    Error: text`, or nothing when it is the rest of the line before.
fn line(text: &str) -> Option<Line> {
    let trimmed = text.trim_start();
    let (seconds, rest) = trimmed.split_once("  ")?;
    let seconds = seconds.parse().ok()?;
    let inner = rest.trim_start_matches(' ');
    let (level, message) = inner.split_once(": ").or_else(|| inner.split_once(':'))?;
    LEVELS.contains(&level).then(|| Line { seconds, depth: (rest.len() - inner.len()) / 2, level: level.into(), text: message.into(), ..Line::default() })
}

/// Reads the `junit.xml` of a run.
pub fn read(path: &Path) -> Result<Vec<TestResult>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let xml = roxmltree::Document::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(xml.descendants().filter(|n| n.has_tag_name("testcase")).map(|n| {
        let mut log: Vec<Line> = Vec::new();
        let output = n.children().find(|c| c.has_tag_name("system-out")).and_then(|c| c.text()).unwrap_or("");
        for l in output.lines() {
            let picture = l.strip_prefix("[[ATTACHMENT|").and_then(|l| l.strip_suffix("]]"));
            match (line(l), log.last_mut()) {
                (Some(new), _) => log.push(new),
                // Those of `Log.File` are not pictures of the run.
                (None, Some(last)) if picture.is_some_and(|p| Path::new(p).parent().is_some_and(|d| d.ends_with("files"))) => last.link = picture.map(Into::into),
                (None, Some(last)) if picture.is_some() => last.picture = picture.map(Into::into),
                (None, Some(last)) => {
                    last.text.push('\n');
                    last.text.push_str(l);
                }
                _ => {}
            }
        }
        // «error.0.steps» = «Outer 2/0 > Inner 4»: the last one is where it happened.
        let said: HashMap<&str, &str> = n.descendants().filter(|p| p.has_tag_name("property")).filter_map(|p| Some((p.attribute("name")?, p.attribute("value")?))).collect();
        for (i, l) in log.iter_mut().filter(|l| l.level == "Error").enumerate() {
            l.step = said.get(format!("error.{i}.steps").as_str()).and_then(|v| v.rsplit(" > ").next()).and_then(|v| v.rsplit_once(' '))
                .and_then(|(test, at)| Some((test.to_string(), at.split('/').map(|n| n.parse().ok()).collect::<Option<_>>()?)));
            l.table = said.get(format!("error.{i}.table").as_str()).map(|f| path.with_file_name("").join(f));
            l.new = said.get(format!("error.{i}.new").as_str()).map(|f| path.with_file_name("").join(f));
        }
        let class = n.attribute("classname").unwrap_or("");
        TestResult {
            project: class.split_once('.').map_or(class, |c| c.1).into(), name: n.attribute("name").unwrap_or("").into(), label: String::new(), started: n.attribute("timestamp").and_then(Moment::parse),
            seconds: n.attribute("time").and_then(|t| t.parse().ok()).unwrap_or(0.0), skipped: n.children().any(|c| c.has_tag_name("skipped")), log,
        }
    }).collect())
}

/// A check that has failed: what there was and what had to be.
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub source: Source,
    pub actual: String,
    /// `equal to`, `contiene`...
    pub condition: String,
    /// Without its quotes.
    pub expected: String,
}

/// «Aliases.X.Form.Edit.Text is '120' and should be equal to '12'». Nothing when it is another error, or had something that a
/// test cannot expect, such as an object.
pub fn refused(error: &str) -> Option<Refused> {
    const MIDDLE: &str = " and should be ";
    let bare = |t: &str| t.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')).map(Into::<String>::into);
    let (_, rest) = error.split_once(" is ")?;
    // A text goes up to its quote, whatever it says.
    let at = if rest.starts_with('\'') { rest.find(&format!("'{MIDDLE}"))? + 1 } else { rest.find(MIDDLE)? };
    let (actual, wanted) = (&rest[..at], rest[at + MIDDLE.len()..].trim_end_matches(['\r', '\n']));
    let condition = ["equal to", "different from", "greater than or equal to", "less than or equal to", "greater than", "less than", "text that contains", "text that does not contain",
        "text that starts with", "text that does not start with", "text that ends with", "text that does not end with", "text that matches", "text that does not match", "text that is in", "text that is not in"]
        .into_iter().find(|c| wanted.strip_prefix(c).is_some_and(|r| r.starts_with(' ')))?;
    let expected = &wanted[condition.len() + 1..];
    let (source, actual) = match bare(actual) {
        Some(t) => (Source::Text, t),
        None if ["True", "False"].contains(&actual) => (Source::Bool, actual.into()),
        None if actual.parse::<i64>().is_ok() => (Source::Int, actual.into()),
        None if actual.contains(',') && actual.replace(',', ".").parse::<f64>().is_ok() => (Source::Float, actual.into()),
        None => return None,
    };
    Some(Refused { source, actual, condition: condition.into(), expected: bare(expected).unwrap_or_else(|| expected.into()) })
}

/// Steps that a line of the log may come from, all in the same test.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub file: PathBuf,
    pub steps: Vec<Vec<usize>>,
}

/// A stretch of a test: the steps inside one, or all of them, from a position on.
struct Scope {
    file: PathBuf,
    test: KeywordTest,
    parent: Vec<usize>,
    /// Steps before this path have already been left behind.
    from: Vec<usize>,
}

impl Scope {
    fn open(file: &Path) -> Option<Scope> {
        let test = KeywordTest::read(&Doc::open(file).ok()?).ok()?;
        Some(Scope { file: file.into(), test, parent: vec![], from: vec![] })
    }

    /// Enabled steps of the stretch, in order.
    fn steps(&self) -> Vec<(Vec<usize>, &Step)> {
        fn walk<'a>(steps: &'a [Step], at: &[usize], out: &mut Vec<(Vec<usize>, &'a Step)>) {
            for (i, s) in steps.iter().enumerate().filter(|(_, s)| !s.disabled) {
                let path = [at, &[i]].concat();
                out.push((path.clone(), s));
                walk(&s.children, &path, out);
            }
        }
        let own = if self.parent.is_empty() { &self.test.steps[..] } else { self.test.step(&self.parent).map_or(&[][..], |s| &s.children) };
        let mut out = Vec::new();
        walk(own, &self.parent, &mut out);
        out.retain(|(p, _)| *p >= self.from);
        out
    }
}

fn literal(s: &Step) -> Option<&str> {
    s.fields.iter().find(|f| f.name != "Object" && f.format == Format::Text).map(|f| f.value.as_str())
}

/// What opens a folder of the log with that name.
fn opens(s: &Step, name: &str) -> bool {
    match &s.kind {
        Kind::Group => s.field("GroupName").is_some_and(|f| f.value == name),
        Kind::Keyword(test) => test.eq_ignore_ascii_case(name),
        Kind::PushFolder => match s.fields.first().map(|f| f.format) {
            Some(Format::Text) => literal(s) == Some(name),
            // Its name is made when it runs.
            _ => false,
        },
        _ => false,
    }
}

/// How well a step explains an error; 0 when it does not.
fn score(s: &Step, error: &str) -> usize {
    let first = error.lines().next().unwrap_or("");
    // «[Unit.Routine:12]» at the end: it happened inside a script.
    let inside = first.rsplit_once('[').and_then(|(_, r)| r.strip_suffix(']')).map(|r| r.split(':').next().unwrap_or(r));
    if let Kind::Script { unit, routine } = &s.kind {
        if inside.is_some_and(|r| r.eq_ignore_ascii_case(&format!("{unit}.{routine}"))) {
            return 1000;
        }
    }
    let stored = match &s.kind { Kind::CheckTable(n) => Some(("table", n)), Kind::CheckPicture(n) => Some(("picture", n)), Kind::CheckFile(n) => Some(("file", n)), Kind::CheckXml(n) => Some(("XML", n)), Kind::CheckDb(n) => Some(("database", n)), Kind::CheckExcel(n) => Some(("Excel", n)), Kind::CheckPdf(n) => Some(("PDF", n)), _ => None };
    if let Some((what, name)) = stored {
        let names = [format!("{what} {name} "), format!("{what} {name}:")];
        return if names.iter().any(|n| first.starts_with(n.as_str())) { 1000 } else { 0 };
    }
    if matches!(s.kind, Kind::Message(1) | Kind::Stop) {
        return if literal(s).is_some_and(|t| !t.is_empty() && error.trim() == t.trim()) { 1000 } else { 0 };
    }
    if inside.is_some() {
        // A routine called by the one of the step.
        return usize::from(matches!(s.kind, Kind::Script { .. })) * 10;
    }
    if matches!(s.kind, Kind::Menu(_)) && ["the menu ", "no menu is open"].iter().any(|t| first.contains(t)) {
        return 200;
    }
    // «Aliases.X.Form.Button.Click: …» or «Aliases.X.Form does not exist».
    let lower = first.to_lowercase();
    // «… and should be equal to 'x'»: tells apart several checks of the same property.
    let value = s.field("Value").filter(|f| s.kind == Kind::CheckProperty && !matches!(f.format, Format::Code | Format::Parameter | Format::Variable));
    let expected = value.is_some_and(|f| !f.value.is_empty() && (error.trim_end().ends_with(&format!(" {}", f.value)) || error.trim_end().ends_with(&format!(" '{}'", f.value))));
    let objects = s.fields.iter().filter(|f| f.format == Format::Code && f.value.to_lowercase().starts_with("aliases."));
    objects.map(|f| {
        let code = f.value.to_lowercase();
        let rest = lower.strip_prefix(&code).filter(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
        let member = match &s.kind {
            Kind::Action { method, .. } => Some(method.to_lowercase()),
            Kind::CheckProperty => s.field("Property").map(|f| f.value.to_lowercase()),
            _ => None,
        };
        match rest {
            Some(r) if member.as_ref().is_some_and(|m| r.strip_prefix('.').is_some_and(|r| r.starts_with(m.as_str()))) => 500 + code.len() + if expected { 300 } else { 0 },
            Some(_) => 100 + code.len(),
            // The window or the container of the object is what is missing.
            None if lower.split(' ').next().is_some_and(|o| o.contains('.') && code.starts_with(&format!("{o}."))) => 50,
            // «Object Aliases.X.Form.Button is not enabled», written by a script that got the object.
            None if matches!(s.kind, Kind::Script { .. }) && lower.contains(&code) => 80 + code.len(),
            None => 0,
        }
    }).max().unwrap_or(0)
}

/// Steps that explain a line of the log of a test, or nothing when it is not possible to know.
pub fn locate(project: &Project, test: &Path, log: &[Line], at: usize) -> Option<Found> {
    if let Some((name, path)) = &log.get(at)?.step {
        if let Some(k) = project.keyword(name) {
            return Some(Found { file: k.path.clone(), steps: vec![path.clone()] });
        }
    }
    let mut scope = Scope::open(test)?;
    let depth = log.get(at)?.depth;
    // Goes through the log up to the line, entering the folders that contain it and leaving behind the others.
    for (i, l) in log[..at].iter().enumerate().filter(|(_, l)| l.level == "Folder" && l.depth < depth.max(1)) {
        let end = log[i + 1..].iter().position(|n| n.depth <= l.depth).map_or(log.len(), |n| i + 1 + n);
        let holds = end > at;
        let Some((path, step)) = scope.steps().into_iter().find(|(_, s)| opens(s, &l.text)) else {
            // Opened by a script: it says nothing about the steps.
            continue;
        };
        if !holds {
            scope.from = path;
            continue;
        }
        match &step.kind {
            Kind::Keyword(name) => scope = Scope::open(&project.keyword(name)?.path)?,
            Kind::Group => (scope.parent, scope.from) = (path, vec![]),
            _ => scope.from = path,
        }
    }
    let steps = scope.steps();
    let scores: Vec<usize> = steps.iter().map(|(_, s)| score(s, &log[at].text)).collect();
    let best = *scores.iter().max()?;
    let found = steps.iter().zip(&scores).filter(|(_, s)| best > 0 && **s == best).map(|((p, _), _)| p.clone());
    Some(Found { file: scope.file.clone(), steps: found.collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each scenario, with its time and the worst that it has; not the folders of any other test.
    #[test]
    fn the_scenarios_of_a_file_are_told_apart() {
        let line = |seconds: f64, depth: usize, level: &str, text: &str| Line { seconds, depth, level: level.into(), text: text.into(), ..Default::default() };
        let log = vec![line(0.0, 0, "Message", "before"), line(0.5, 0, "Folder", "One"), line(0.6, 1, "Folder", "Given x"), line(0.7, 2, "Warning", "w"), line(2.5, 0, "Folder", "Two"), line(2.6, 1, "Error", "e"), line(4.0, 0, "Folder", "Empty")];
        let mut t = TestResult { project: "P".into(), name: "G / F".into(), label: "Scenarios\\F - [All Scenarios]".into(), started: None, seconds: 5.0, skipped: false, log };
        assert_eq!(t.scenarios().iter().map(|p| (p.name.as_str(), p.line, p.end, p.seconds, p.worst)).collect::<Vec<_>>(), [("One", 1, 4, 2.0, 1), ("Two", 4, 6, 1.5, 2), ("Empty", 6, 7, 1.0, 0)]);
        t.label = "KeywordTests - F".into();
        assert!(t.scenarios().is_empty());
    }

    #[test]
    fn the_expected_value_tells_two_checks_apart() {
        let check = |value: &str| format!(
            r#"<Operation Type="{{2F0A05A2-4ECD-47CE-A12B-9843A308F2DC}}"><Data><Parameters>
            <Parameter Name="Object" ParamType="{{FC0DF733-E97F-46DD-8307-EA4DFF891298}}" Expression="Aliases.X.Form" />
            <Parameter Name="Property" ValueType="6" ValueValue="Visible" /><Parameter Name="Value" ValueType="7" ValueValue="{value}" />
            </Parameters></Data></Operation>"#
        );
        let dir = std::env::temp_dir().join(format!("openguitest-studio-trace-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.tcKDTest");
        std::fs::write(&file, format!("<Root><TestData><Children>{}{}</Children></TestData></Root>", check("True"), check("False"))).unwrap();
        let project = Project::load(&dir.join("p.mds"), true);
        let log = [line("    1.00  Error: Aliases.X.Form.Visible is True and should be equal to False").unwrap()];
        assert_eq!(locate(&project, &file, &log, 0).unwrap().steps, [vec![1]]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_runner_says_the_step() {
        let file = std::env::temp_dir().join(format!("openguitest-studio-junit-{}.xml", std::process::id()));
        std::fs::write(&file, r#"<testsuite><testcase classname="S.P.x" name="T" time="1"><properties><property name="error.1.steps" value="Outer 2/0 > In ner 4/1"/></properties>
            <system-out>    0.10  Error: a
    0.20  Message: b
    0.30  Error: c</system-out></testcase></testsuite>"#).unwrap();
        let r = &read(&file).unwrap()[0];
        assert_eq!((r.log[0].step.clone(), r.log[2].step.clone()), (None, Some(("In ner".into(), vec![4, 1]))));
        assert_eq!(r.project, "P.x");
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_failed_check_says_what_there_was() {
        let of = |t: &str| refused(t).map(|r| (r.source, r.actual, r.condition, r.expected));
        let said = |s: Source, a: &str, c: &str, e: &str| Some((s, a.to_string(), c.to_string(), e.to_string()));
        assert_eq!(of("Aliases.X.Form.Edit.Text is '120' and should be equal to '12'"), said(Source::Text, "120", "equal to", "12"));
        assert_eq!(of("Aliases.X.F.L.Caption is '' and should be text that contains 'El 28'"), said(Source::Text, "", "text that contains", "El 28"));
        assert_eq!(of("a.Text is 'one is two and should be tres\nfour' and should be equal to 'x'"), said(Source::Text, "one is two and should be tres\nfour", "equal to", "x"));
        assert_eq!(of("a.Visible is False and should be equal to True"), said(Source::Bool, "False", "equal to", "True"));
        assert_eq!(of("value is 1,5 and should be less than or equal to 1"), said(Source::Float, "1,5", "less than or equal to", "1"));
        assert_eq!(of("a.Date is '24/12/26' and should be equal to 24/12/2026"), said(Source::Text, "24/12/26", "equal to", "24/12/2026"));
        assert_eq!((of("a is (empty) and should be equal to 1"), of("a does not exist")), (None, None));
    }

    #[test]
    fn lines_of_the_log() {
        let l = line("   75.18    Error: Aliases.X.Click: it cannot be done").unwrap();
        assert_eq!((l.seconds, l.depth, l.level.as_str(), l.text.as_str()), (75.18, 1, "Error", "Aliases.X.Click: it cannot be done"));
        assert_eq!(line("    0.00  Folder: ").unwrap().depth, 0);
        assert!(line("VALUES (1, 2)").is_none() && line("[[ATTACHMENT|x]]").is_none());
    }
}
