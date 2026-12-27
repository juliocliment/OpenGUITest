//! What a run needs from a project, from what `openguitest_formats` reads: values and expressions ready to be
//! used, and only what is not turned off.

use crate::settings::OnError;
use crate::value::Value;
use openguitest_formats::keyword::{self, Declared, Field, Format, Step};
use openguitest_formats::names::NameMap;
use openguitest_formats::suite::{self, ExtraKind};
use openguitest_formats::syntax::{self, Expr, Stmt, Unit};
use openguitest_formats::xml::Doc;
use openguitest_formats::{apps, table};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

pub use openguitest_formats::keyword::ObjectCheck;
pub use openguitest_formats::xml::read_text;

pub type P<T> = Result<T, String>;

pub struct SuiteItem {
    pub project: PathBuf,
    pub enabled: bool,
    /// Nothing else of the suite runs after it when it fails.
    pub stops: bool,
}

/// Projects of a suite, in execution order.
pub fn load_suite(path: &Path) -> P<Vec<SuiteItem>> {
    let order = suite::order(&Doc::open(path)?);
    Ok(order.into_iter().map(|p| {
        let on = |f: Option<Field>| f.is_some_and(|f| f.value == "True");
        SuiteItem { project: p.path, enabled: on(p.enabled), stops: on(p.stops) }
    }).collect())
}

/// A parameter of a keyword-test operation or of a test item.
#[derive(Debug)]
pub enum Arg {
    Value(Value),
    Expr(Rc<Expr>),
    Parameter(String),
    Variable(String),
    /// Of the project, even if the test has one with the same name.
    ProjectVariable(String),
    LastResult,
    /// Left at its default or not given.
    Missing,
}

#[derive(Debug)]
pub struct Named {
    pub name: String,
    pub arg: Arg,
}

#[derive(Debug)]
pub enum Cond {
    Group { and: bool, items: Vec<Cond> },
    Compare(u8, Arg, Arg),
}

#[derive(Debug)]
pub enum Kind {
    Comment,
    Group(String),
    /// Method of an on-screen object, optionally on its popup menu.
    Action { object: Rc<Expr>, method: String, args: Vec<Named>, menu: bool },
    Script { unit: String, routine: String, args: Vec<Named> },
    Keyword { test: String, args: Vec<Named> },
    If(Cond),
    IfObject(Rc<Expr>, ObjectCheck),
    Else,
    While(Cond),
    For { var: String, from: Arg, to: Arg, step: Arg },
    SetVariable { name: String, project: bool, value: Arg },
    CheckProperty(Vec<Named>),
    CompareProperty(Vec<Named>),
    CheckTable(String),
    CheckPicture(String, Vec<Named>),
    CheckFile(String, Vec<Named>),
    Message(u8, Vec<Named>),
    PushFolder(Vec<Named>),
    PopFolder,
    Delay(Vec<Named>),
    Code(Vec<Stmt>),
    RunApp(String),
    Process { name: String, method: String, index: usize, args: Vec<Named> },
    Stop(Vec<Named>),
    Return(Vec<Named>),
    Try,
    Finally,
    Indicator,
}

#[derive(Debug)]
pub struct Op {
    pub kind: Kind,
    /// Longest wait for its object, when it has its own.
    pub wait: Option<Duration>,
    pub children: Vec<Op>,
}

#[derive(Debug)]
pub struct KeywordTest {
    pub name: String,
    pub params: Vec<(String, Value)>,
    pub variables: Vec<(String, Value)>,
    pub ops: Vec<Op>,
}

#[derive(Debug, Clone)]
pub struct TestItem {
    pub name: String,
    pub enabled: bool,
    pub group: bool,
    pub count: u32,
    /// Its own «On error», when it is not that of the project.
    pub on_error: Option<OnError>,
    pub moniker: String,
    pub params: Vec<(String, Value)>,
    pub children: Vec<TestItem>,
}

/// How a project wants to be run, by its settings of «Playback».
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playback {
    /// After each click, key or window command.
    pub delay: Duration,
    pub on_error: OnError,
    /// With a modal window in the way, the action is lost and nobody says anything.
    pub ignore_unexpected: bool,
    pub stop_unexpected: bool,
    /// A window in the way ends the whole run, and not only its test.
    pub window_ends_run: bool,
    pub ignore_overlapping: bool,
}

/// The usual ones of a new project.
impl Default for Playback {
    fn default() -> Playback {
        Playback { delay: Duration::ZERO, on_error: OnError::Continue, ignore_unexpected: false, stop_unexpected: false, window_ends_run: true, ignore_overlapping: true }
    }
}

/// The choices of «On error», in their order. The last one, running it again, is not done: it only stops it.
impl Playback {
    /// What to do after an error was chosen for the run: that is what says how far a window in the way stops it.
    pub fn chosen(self) -> Self {
        Playback { stop_unexpected: false, window_ends_run: false, ..self }
    }
}

fn on_error(choice: u32) -> Option<OnError> {
    [OnError::Continue, OnError::Project, OnError::Test, OnError::Test].get(choice as usize).copied()
}

/// Also the longest wait for a control, when it is said.
fn playback(doc: &Doc) -> (Option<Duration>, Playback) {
    let (mut wait, mut out) = (None, Playback::default());
    for p in openguitest_formats::properties::all(doc) {
        let value = p.field.value.as_str();
        let ms = || value.parse().ok().map(Duration::from_millis);
        match p.known.name {
            "Auto-wait timeout" => wait = ms(),
            "Delay between events" => out.delay = ms().unwrap_or_default(),
            // Not finding an object is one more error: following this other setting it could only stop more, and never less.
            "On error" => out.on_error = value.parse().ok().and_then(on_error).unwrap_or_default(),
            "Ignore unexpected window" => out.ignore_unexpected = value == "True",
            "Stop execution" => out.stop_unexpected = value == "True",
            "Ignore overlapping window" => out.ignore_overlapping = value == "True",
            _ => {}
        }
    }
    (wait, out)
}

#[derive(Debug)]
pub struct TestedApp {
    pub name: String,
    pub file: String,
    pub folder: String,
    pub parameters: String,
    /// Where it works, when it is not in its own folder.
    pub work: String,
}

pub struct Table {
    pub name: String,
    pub object: String,
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Cell>>,
    /// Only the first rows were stored: the control may have more.
    pub partial: bool,
}

pub struct Column {
    pub name: String,
    pub key: bool,
    /// Column of the control it was taken from: a table may leave some out.
    pub at: usize,
}

pub struct Cell {
    pub text: String,
    /// Numbers are stored without the format they are shown with.
    pub number: Option<f64>,
    /// Left out of the comparison.
    pub ignored: bool,
}

impl Cell {
    pub fn matches(&self, shown: &str) -> bool {
        self.ignored || self.text == shown || self.number.is_some_and(|n| crate::value::parse_float(shown).is_some_and(|s| (s - n).abs() < 1e-9))
    }
}

/// `2040-12-31T23:59:59.000Z` as the program shows it.
fn shown_date(stored: &str) -> Option<String> {
    let (day, time) = stored.split_once('T')?;
    let [y, m, d] = day.split('-').collect::<Vec<_>>()[..] else { return None };
    Some(format!("{d}/{m}/{y} {}", time.get(..8)?))
}

pub struct Project {
    pub name: String,
    pub dir: PathBuf,
    pub items: Vec<TestItem>,
    pub variables: Vec<(String, Value)>,
    pub units: HashMap<String, Rc<Unit>>,
    /// Its key in the suites.
    pub key: String,
    pub unit_keys: HashMap<String, String>,
    pub keywords: HashMap<String, Rc<KeywordTest>>,
    pub keyword_keys: HashMap<String, String>,
    pub apps: Vec<TestedApp>,
    pub tables: HashMap<String, PathBuf>,
    /// Stored pictures and files, by name.
    pub pictures: HashMap<String, PathBuf>,
    pub map: NameMap,
    /// The one where what is missing would go.
    pub map_file: Option<PathBuf>,
    /// Its longest wait for a control, "Auto-wait timeout", when it says it.
    pub wait: Option<Duration>,
    pub playback: Playback,
    /// Parts that could not be read. The rest of the project still works.
    pub problems: Vec<String>,
}

/// A value that is written as it is.
fn literal(f: &Field) -> Value {
    match f.format {
        Format::Int => f.value.parse().map_or(Value::Empty, Value::Int),
        Format::Float | Format::FloatComma => f.value.replace(',', ".").parse().map_or(Value::Empty, Value::Float),
        Format::Bool => Value::Bool(f.value == "-1" || f.value.eq_ignore_ascii_case("true")),
        Format::Text => Value::str(&f.value),
        _ => Value::Empty,
    }
}

fn expression(text: &str) -> P<Rc<Expr>> {
    syntax::parse_expression(text).map(Rc::new).map_err(|e| format!("expression '{text}': {e}"))
}

fn arg(f: &Field) -> P<Arg> {
    Ok(match f.format {
        Format::Code | Format::Snippet => Arg::Expr(expression(&f.value)?),
        Format::Parameter => Arg::Parameter(f.value.clone()),
        Format::Variable if f.of_project => Arg::ProjectVariable(f.value.clone()),
        Format::Variable => Arg::Variable(f.value.clone()),
        Format::LastResult => Arg::LastResult,
        Format::Empty => Arg::Missing,
        _ => Arg::Value(literal(f)),
    })
}

fn condition(step: &Step, c: &keyword::Cond) -> P<Cond> {
    Ok(match c {
        keyword::Cond::Compare { operator, left, right } => {
            // Conditions number these two the other way round than checkpoints: 3 is >= and 4 is <.
            let op = match operator { 3 => 4, 4 => 3, op => *op };
            Cond::Compare(op, arg(&step.fields[*left])?, arg(&step.fields[*right])?)
        }
        keyword::Cond::Group { and, items } => Cond::Group { and: *and, items: items.iter().map(|i| condition(step, i)).collect::<P<_>>()? },
    })
}

fn operation(s: &Step) -> P<Op> {
    if s.disabled {
        // It keeps its place, with nothing to do.
        return Ok(Op { kind: Kind::Comment, wait: None, children: vec![] });
    }
    let args = || s.fields[s.arguments.clone()].iter().map(|f| Ok(Named { name: f.name.clone(), arg: arg(f)? })).collect::<P<Vec<Named>>>();
    let text = |name: &str| s.field(name).map(|f| f.value.clone()).unwrap_or_default();
    let object = || s.fields.first().filter(|f| f.name == "Object").ok_or("operation without an object".to_string()).and_then(|f| expression(&f.value));
    let root = || s.cond.as_ref().ok_or("empty condition".to_string()).and_then(|c| condition(s, c));
    let kind = match &s.kind {
        keyword::Kind::Comment => Kind::Comment,
        keyword::Kind::Group => Kind::Group(text("GroupName")),
        keyword::Kind::Action { method, .. } => Kind::Action { object: object()?, method: method.clone(), args: args()?, menu: false },
        keyword::Kind::Menu => Kind::Action { object: object()?, method: "Click".into(), args: args()?, menu: true },
        keyword::Kind::Script { unit, routine } => Kind::Script { unit: unit.clone(), routine: routine.clone(), args: args()? },
        keyword::Kind::Keyword(test) => Kind::Keyword { test: test.clone(), args: args()? },
        keyword::Kind::If => Kind::If(root()?),
        keyword::Kind::While => Kind::While(root()?),
        keyword::Kind::IfObject(ObjectCheck::Unknown) => return Err("unknown check of an object".into()),
        keyword::Kind::IfObject(check) => Kind::IfObject(object()?, *check),
        keyword::Kind::Else => Kind::Else,
        keyword::Kind::For => {
            let mut a = args()?.into_iter();
            let mut next = || a.next().map(|n| n.arg).unwrap_or(Arg::Missing);
            let var = match next() {
                Arg::Variable(v) | Arg::ProjectVariable(v) => v,
                _ => return Err("loop without a variable".into()),
            };
            Kind::For { var, from: next(), to: next(), step: next() }
        }
        keyword::Kind::SetVariable(name) => {
            let value = args()?.into_iter().next().map(|n| n.arg).unwrap_or(Arg::Missing);
            Kind::SetVariable { name: name.clone(), project: s.field("VariableName").is_some_and(|f| f.of_project), value }
        }
        keyword::Kind::CheckProperty => Kind::CheckProperty(args()?),
        keyword::Kind::CompareProperty => Kind::CompareProperty(args()?),
        keyword::Kind::CheckTable(name) => Kind::CheckTable(name.clone()),
        keyword::Kind::CheckPicture(name) => Kind::CheckPicture(name.clone(), args()?),
        keyword::Kind::CheckFile(name) => Kind::CheckFile(name.clone(), args()?),
        keyword::Kind::Message(kind) => Kind::Message(*kind, args()?),
        keyword::Kind::PushFolder => Kind::PushFolder(args()?),
        keyword::Kind::PopFolder => Kind::PopFolder,
        keyword::Kind::Delay => Kind::Delay(args()?),
        keyword::Kind::Code => {
            let code = text("CodeExpression");
            Kind::Code(syntax::parse_snippet(&code).map_err(|e| format!("code '{code}': {e}"))?)
        }
        keyword::Kind::RunApp(name) => Kind::RunApp(name.clone()),
        keyword::Kind::Process { name, action, index } => Kind::Process { name: name.clone(), method: action.clone(), index: *index, args: args()? },
        keyword::Kind::Stop => Kind::Stop(args()?),
        keyword::Kind::Return => Kind::Return(args()?),
        keyword::Kind::Try => Kind::Try,
        keyword::Kind::Finally => Kind::Finally,
        keyword::Kind::Indicator => Kind::Indicator,
        keyword::Kind::Unknown(id) => return Err(format!("unknown kind of operation {id}")),
    };
    let wait = s.wait.as_ref().and_then(|t| t.parse().ok()).map(Duration::from_millis);
    Ok(Op { kind, wait, children: s.children.iter().map(operation).collect::<P<_>>()? })
}

/// Names and initial values.
fn declared(list: &[Declared]) -> Vec<(String, Value)> {
    list.iter().map(|d| {
        let name = &d.name.value;
        (name.clone(), if d.secret { crate::secret::Password::declared(name, d.field.value.clone()) } else { literal(&d.field) })
    }).collect()
}

pub fn load_keyword(name: &str, path: &Path) -> P<KeywordTest> {
    let read = || {
        let t = keyword::KeywordTest::read(&Doc::open(path)?)?;
        let ops = t.steps.iter().map(operation).collect::<P<_>>()?;
        Ok(KeywordTest { name: name.into(), params: declared(&t.parameters), variables: declared(&t.variables), ops })
    };
    read().map_err(|e: String| format!("{}: {e}", path.display()))
}

fn test_item(i: &suite::TestItem) -> TestItem {
    TestItem {
        name: i.name.clone(), enabled: i.is_enabled(), group: i.group, count: i.count, on_error: i.on_error.and_then(on_error), moniker: i.moniker.clone(),
        params: i.parameters.iter().map(|f| (f.name.clone(), literal(f))).collect(), children: i.children.iter().map(test_item).collect(),
    }
}

pub fn load_table(path: &Path) -> P<Table> {
    let t = table::Table::read(&Doc::open(path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Table {
        name: t.name, object: t.object.map(|f| f.value).unwrap_or_default(), partial: t.partial,
        columns: t.columns.into_iter().map(|c| Column { name: c.name, key: c.key, at: c.at }).collect(),
        rows: t.rows.into_iter().map(|r| r.into_iter().map(|c| {
            let number = Some(&c.kind).filter(|k| matches!(k.as_str(), "Integer" | "Double")).and_then(|_| c.text.parse().ok());
            let text = if c.kind == "Date" { shown_date(&c.text).unwrap_or(c.text) } else { c.text };
            Cell { text, number, ignored: c.ignored }
        }).collect()).collect(),
    })
}

impl Project {
    /// Without anything, for what does not need a project.
    pub fn empty() -> Project {
        Project {
            name: String::new(), dir: PathBuf::new(),
            items: vec![], variables: vec![], units: HashMap::new(), key: String::new(), unit_keys: HashMap::new(), keywords: HashMap::new(),
            keyword_keys: HashMap::new(), apps: vec![], tables: HashMap::new(), pictures: HashMap::new(), map: NameMap::default(), map_file: None, wait: None, playback: Playback::default(), problems: vec![],
        }
    }

    pub fn load(path: &Path) -> P<Project> {
        // One that cannot be read is an error; the rest of what is wrong is told apart.
        let doc = Doc::open(path)?;
        let (wait, playback) = playback(&doc);
        let key = doc.read(|root, _| root.attribute("key").unwrap_or("").to_string());
        let read = suite::Project::load(path, true);
        let mut p = Project {
            name: read.name, dir: path.parent().unwrap_or(Path::new("")).into(), items: read.items.iter().map(test_item).collect(),
            variables: declared(&read.variables), key, wait, playback, problems: read.problems, ..Project::empty()
        };
        for l in &read.scripts {
            match read_text(&l.path).and_then(|s| syntax::parse_unit(&l.name, &s).map_err(|e| format!("{}: {e}", l.path.display()))) {
                Ok(u) => {
                    p.units.insert(l.name.to_lowercase(), Rc::new(u));
                    p.unit_keys.insert(l.key.clone(), l.name.clone());
                }
                Err(e) => p.problems.push(e),
            }
        }
        for l in &read.keywords {
            match load_keyword(&l.name, &l.path) {
                Ok(k) => {
                    p.keywords.insert(l.name.to_lowercase(), Rc::new(k));
                    p.keyword_keys.insert(l.key.clone(), l.name.clone());
                }
                Err(e) => p.problems.push(e),
            }
        }
        p.map_file = read.maps.last().cloned();
        for map in &read.maps {
            match Doc::open(map).and_then(|d| d.read(|root, _| NameMap::load(root))) {
                Ok(m) => p.map = m,
                Err(e) => p.problems.push(e),
            }
        }
        p.tables = read.tables.iter().map(|l| (l.name.to_lowercase(), l.path.clone())).collect();
        for extra in read.extras {
            for e in extra.entries {
                let value = |i: usize| e.fields.get(i).map(|f| f.value.clone()).unwrap_or_default();
                match extra.kind {
                    ExtraKind::Apps => p.apps.push(TestedApp { name: e.name.clone(), file: value(apps::PROGRAM), folder: value(apps::FOLDER), parameters: value(apps::PARAMETERS), work: value(apps::WORK_FOLDER) }),
                    ExtraKind::Regions | ExtraKind::Files => p.pictures.extend(e.file.map(|f| (e.name.to_lowercase(), f))),
                    ExtraKind::Events => {}
                }
            }
        }
        Ok(p)
    }

    /// Runnable items in order, with the names of their groups.
    pub fn runnable(&self) -> Vec<(String, &TestItem)> {
        fn walk<'a>(items: &'a [TestItem], prefix: &str, out: &mut Vec<(String, &'a TestItem)>) {
            for i in items.iter().filter(|i| i.enabled) {
                let path = if prefix.is_empty() { i.name.clone() } else { format!("{prefix} / {}", i.name) };
                if !i.group && !i.moniker.is_empty() {
                    out.push((path.clone(), i));
                }
                walk(&i.children, &path, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.items, "", &mut out);
        out
    }

    /// What a test item runs: a keyword test, or a routine of a unit.
    /// What a test is, as TestComplete says it in its logs.
    pub fn source(&self, moniker: &str) -> crate::report::Source {
        let label = match self.target(moniker) {
            Some(Target::Keyword(k)) => format!("KeywordTests - {}", self.keywords.get(&k.to_lowercase()).map_or(k.as_str(), |t| t.name.as_str())),
            Some(Target::Routine(unit, routine)) => format!("Script\\{unit} - {routine}"),
            None => String::new(),
        };
        crate::report::Source { project: self.key.clone(), test: moniker.into(), label }
    }

    pub fn target(&self, moniker: &str) -> Option<Target> {
        let end = moniker.find('}')?;
        let start = moniker.find('{')?;
        let key = moniker[start..=end].to_uppercase();
        if moniker.starts_with("KDT\\") {
            return self.keyword_keys.get(&key).map(|n| Target::Keyword(n.clone()));
        }
        self.unit_keys.get(&key).map(|u| Target::Routine(u.clone(), moniker[end + 1..].into()))
    }
}

pub enum Target {
    Keyword(String),
    Routine(String, String),
}


#[cfg(test)]
mod playback_tests {
    use super::*;

    #[test]
    fn the_settings_of_a_project_are_followed() {
        let of = |inside: &str| {
            let file = std::env::temp_dir().join(format!("openguitest-playback-{}.mds", std::process::id()));
            std::fs::write(&file, format!("<Root><settings>{inside}</settings></Root>")).unwrap();
            let read = playback(&Doc::open(&file).unwrap());
            std::fs::remove_file(file).unwrap();
            read
        };
        assert_eq!(of(""), (None, Playback::default()));
        let list = |n: u8| format!(r#"<setting name="Playback_ErrHandling_OnError" type="6" rowIndex="{n}"><data><row val0="Continue running"/><row val0="Stop project"/><row val0="Stop current item"/></data></setting>"#);
        let all = of(&(list(1) + r#"<setting name="Playback_Runtime_AutoWaitTimeout" type="2" value="3500"/><setting name="Playback_Runtime_DelayBetweenEvents" type="2" value="150"/>
            <setting name="Playback_UnexpectedWndHandling_IgnoreUnexpectedWindow" type="1" value="False"/><setting name="Playback_UnexpectedWndHandling_StopExecution" type="1" value="True"/>
            <setting name="Playback_OverlappingWindow_IgnoreOverlappingWindow" type="1" value="False"/>"#));
        assert_eq!(all.0, Some(Duration::from_millis(3500)));
        assert_eq!(all.1, Playback { delay: Duration::from_millis(150), on_error: OnError::Project, ignore_unexpected: false, stop_unexpected: true, window_ends_run: true, ignore_overlapping: false });
        let chosen = all.1.chosen();
        assert_eq!((chosen.stop_unexpected, chosen.window_ends_run, chosen.ignore_unexpected, chosen.delay), (false, false, false, all.1.delay), "what to do after an error was chosen");
        assert_eq!([0, 2].map(|n| of(&list(n)).1.on_error), [OnError::Continue, OnError::Test]);
    }
}
