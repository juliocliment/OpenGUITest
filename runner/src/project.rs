//! What a run needs from a project, from what `openguitest_formats` reads: values and expressions ready to be
//! used, and only what is not turned off.

use crate::settings::OnError;
use crate::value::Value;
use openguitest_formats::keyword::{self, Declared, Field, Format, Step};
use openguitest_formats::names::NameMap;
use openguitest_formats::suite::{self, ExtraKind};
use openguitest_formats::syntax::{Expr, Stmt, Unit};
use openguitest_formats::xml::Doc;
use openguitest_formats::gherkin::{self, Feature};
use openguitest_formats::{apps, events, languages, table, tags};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

pub use openguitest_formats::keyword::ObjectCheck;
pub use openguitest_formats::xml::read_text;

pub type P<T> = Result<T, String>;

pub struct SuiteItem {
    /// The suite it is run with.
    pub suite: Option<PathBuf>,
    pub project: PathBuf,
    pub enabled: bool,
    /// Nothing else of the suite runs after it when it fails.
    pub stops: bool,
    /// Its longest time, in minutes; 0, without it.
    pub timeout: u64,
    pub description: String,
}

/// Projects of a suite, in execution order.
pub fn load_suite(path: &Path) -> P<Vec<SuiteItem>> {
    let order = suite::order(&Doc::open(path)?);
    Ok(order.into_iter().map(|p| {
        let on = |f: Option<Field>| f.is_some_and(|f| f.value == "True");
        SuiteItem { suite: Some(path.into()), project: p.path, enabled: on(p.enabled), stops: on(p.stops), timeout: p.timeout, description: p.description }
    }).collect())
}

/// A parameter of a keyword-test operation or of a test item.
#[derive(Clone, Debug)]
pub enum Arg {
    Value(Value),
    Expr(Rc<Expr>),
    Parameter(String),
    Variable(String),
    /// Of the project, even if the test has one with the same name.
    ProjectVariable(String),
    /// The same, of the suite.
    SuiteVariable(String),
    /// Column of a variable with data, in the row that it is at.
    Column(Box<Arg>, String),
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
    Action { object: Rc<Expr>, method: String, args: Vec<Named>, menu: Option<String> },
    Script { unit: String, routine: String, args: Vec<Named> },
    Keyword { test: String, args: Vec<Named> },
    If(Cond),
    IfObject(Rc<Expr>, ObjectCheck),
    Else,
    While(Cond),
    For { var: String, from: Arg, to: Arg, step: Arg },
    SetVariable { name: String, project: bool, suite: bool, value: Arg },
    CheckProperty(Vec<Named>),
    CompareProperty(Vec<Named>),
    CheckTable(String),
    CheckPicture(String, Vec<Named>),
    CheckFile(String, Vec<Named>),
    CheckXml(String, Vec<Named>),
    CheckDb(String),
    /// The variable, and the first and the last row, from 1, when they are not all.
    DataLoop { rows: Arg, from: usize, to: Option<usize> },
    Label(String),
    GoTo(String),
    /// One of those that only need their values.
    Plain(keyword::Kind, Vec<Named>),
    GroupTime(Vec<Named>),
    Message(u8, Vec<Named>),
    /// What has a tag, or fits an expression.
    Tagged(String, Vec<Named>),
    PushFolder(Vec<Named>),
    PopFolder,
    Delay(Vec<Named>),
    Code(Vec<Stmt>),
    /// A program of `TestedApps`: how many, and whether those that are open do not count.
    RunApp(String, Vec<Named>),
    Process { name: String, method: String, index: usize, args: Vec<Named> },
    Image { set: String, item: String, action: String, args: Vec<Named> },
    /// Something done with a text that is read in an object, and the check of all that is read.
    Ocr { object: Rc<Expr>, action: String, args: Vec<Named> },
    CheckOcr(Vec<Named>),
    Stop(Vec<Named>),
    Return(Vec<Named>),
    /// What is looked for inside an object, by the values of its properties, and what is done with it.
    FindObject { object: Rc<Expr>, wanted: Vec<(String, String)>, action: String, args: Vec<Named> },
    Screenshot(Vec<Named>),
    /// Its values, by the names of the properties of `LogAttributes`.
    LogAttributes(Vec<(String, Value)>),
    Try,
    /// What it leaves as the last result: 0, a code; 1, what has happened, and 2, both.
    Catch(u8),
    Finally,
    /// Another text for the indicator or, without it, the one that it had.
    Indicator(Option<Vec<Named>>),
    /// One that is not known here, and what is said of it. Neither it nor what it has inside is run.
    Unknown(String),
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
    pub tags: Vec<String>,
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
    pub case: bool,
    /// In minutes; 0, without it.
    pub timeout: u64,
    /// Its own «On error», when it is not that of the project.
    pub on_error: Option<OnError>,
    /// As TestComplete numbers it: it goes on, the project stops, or the test does.
    pub on_exception: u32,
    pub description: String,
    pub moniker: String,
    /// Values, or variables of the project or of the suite.
    pub params: Vec<(String, Arg)>,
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

#[derive(Clone, Debug)]
pub struct TestedApp {
    pub name: String,
    pub file: String,
    pub folder: String,
    pub parameters: String,
    /// Where it works, when it is not in its own folder.
    pub work: String,
    /// Whether `TestedApps.RunAll` opens it, and how many times.
    pub launch: bool,
    pub count: i64,
    /// The way of TestComplete to open it: `apps::SIMPLE`, or another one.
    pub mode: String,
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

/// A test or a routine that can be run without being in the plan.
#[derive(Clone)]
pub struct Loose {
    /// `KeywordTests|Name` or `Script|Unit|Routine`.
    pub path: String,
    pub item: TestItem,
    pub tags: Vec<String>,
    /// A parameter of a routine that somebody would have to give.
    pub needs: Option<String>,
}

pub struct Project {
    pub name: String,
    pub dir: PathBuf,
    pub items: Vec<TestItem>,
    /// All its tests and routines, in the order of the project and of their files.
    pub loose: Vec<Loose>,
    pub variables: Vec<(String, Value)>,
    /// Which ones keep their value from a run to the next one.
    pub kept: Vec<crate::kept::One>,
    pub notes: Notes,
    pub units: HashMap<String, Rc<Unit>>,
    /// Its key in the suites.
    pub key: String,
    pub unit_keys: HashMap<String, String>,
    pub keywords: HashMap<String, Rc<KeywordTest>>,
    pub keyword_keys: HashMap<String, String>,
    /// A script may change them, for as long as the run lasts.
    pub apps: std::cell::RefCell<Vec<TestedApp>>,
    /// What answers its events, with the name of their control.
    pub handlers: Vec<(String, events::Handler)>,
    /// Checkpoints of XML documents, by their name.
    pub xmls: HashMap<String, PathBuf>,
    /// `DBTables`: the rows of databases to compare with.
    pub databases: HashMap<String, PathBuf>,
    /// The files with scenarios, by their names, or what is wrong in them.
    pub features: Vec<(String, Result<Rc<openguitest_formats::gherkin::Feature>, String>)>,
    /// An example that fails stops the others of its outline too, `Gherkin_StopScenarioOutlineIfExampleFails`.
    pub stops_outlines: bool,
    /// Each example is a test, `Gherkin_ExamplesAreTestCases`, and not the whole outline.
    pub examples_are_tests: bool,
    /// The units, in the order of the project.
    pub unit_names: Vec<String>,
    /// The tags that have been asked for, when they are what runs.
    pub chosen: Option<tags::Wanted>,
    /// Those of .NET that `dotNET` has.
    pub libraries: Vec<String>,
    /// Those of Java that `JavaClasses` has.
    pub java: openguitest_formats::properties::Java,
    pub tables: HashMap<String, PathBuf>,
    /// Stored pictures and files, by name.
    pub pictures: HashMap<String, PathBuf>,
    /// Those of `Files`, in their order, and the lists of the files and of the XML documents.
    pub files: Vec<(String, PathBuf)>,
    pub files_list: Option<PathBuf>,
    /// `Regions`, the same.
    pub regions: Vec<(String, PathBuf)>,
    pub regions_list: Option<PathBuf>,
    /// `Objects`, the same.
    pub objects: Vec<(String, PathBuf)>,
    pub objects_list: Option<PathBuf>,
    /// The controls of each set of the image repository, by its name in lower case.
    pub images: HashMap<String, Rc<Vec<openguitest_formats::images::Item>>>,
    pub xmls_list: Option<PathBuf>,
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
        Format::Float | Format::FloatComma => openguitest_formats::objects::decimal(&f.value).map_or(Value::Empty, Value::Float),
        Format::Bool => Value::Bool(f.value == "-1" || f.value.eq_ignore_ascii_case("true")),
        Format::Text => Value::str(&f.value),
        _ => Value::Empty,
    }
}

fn expression(f: &Field) -> P<Rc<Expr>> {
    languages::expression(f.language, &f.value).map(Rc::new).map_err(|e| format!("expression '{}': {e}", f.value))
}

fn arg(f: &Field) -> P<Arg> {
    Ok(match f.format {
        Format::Code | Format::Snippet => Arg::Expr(expression(f)?),
        Format::Parameter => Arg::Parameter(f.value.clone()),
        Format::Variable if f.of_project => Arg::ProjectVariable(f.value.clone()),
        Format::Variable if f.of_suite => Arg::SuiteVariable(f.value.clone()),
        Format::Variable => Arg::Variable(f.value.clone()),
        Format::LastResult => Arg::LastResult,
        Format::Column => {
            let c = keyword::Column::read(&f.value).ok_or_else(|| format!("'{}' is not a column of a variable", f.value))?;
            let of = match c.of { keyword::Source::ProjectVariable => Arg::ProjectVariable(c.variable), keyword::Source::SuiteVariable => Arg::SuiteVariable(c.variable), _ => Arg::Variable(c.variable) };
            Arg::Column(Box::new(of), c.name)
        }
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
    let unknown = match &s.kind {
        keyword::Kind::Unknown(id) => Some(format!("unknown kind of step {id}")),
        keyword::Kind::IfObject(ObjectCheck::Unknown) => Some("unknown check of an object".to_string()),
        _ => None,
    };
    if let Some(what) = unknown {
        // What it has inside is not run: it is only there to be counted and looked at, and what is wrong in it does not take the test away.
        let children = s.children.iter().map(|c| operation(c).unwrap_or_else(|e| Op { kind: Kind::Unknown(e), wait: None, children: vec![] })).collect();
        return Ok(Op { kind: Kind::Unknown(what), wait: None, children });
    }
    let args = || s.fields[s.arguments.clone()].iter().map(|f| Ok(Named { name: f.name.clone(), arg: arg(f)? })).collect::<P<Vec<Named>>>();
    let text = |name: &str| s.field(name).map(|f| f.value.clone()).unwrap_or_default();
    let object = || s.fields.first().filter(|f| f.name == "Object").ok_or("operation without an object".to_string()).and_then(expression);
    let root = || s.cond.as_ref().ok_or("empty condition".to_string()).and_then(|c| condition(s, c));
    let kind = match &s.kind {
        keyword::Kind::Comment => Kind::Comment,
        keyword::Kind::Group => Kind::Group(text("GroupName")),
        keyword::Kind::Action { method, .. } => Kind::Action { object: object()?, method: method.clone(), args: args()?, menu: None },
        keyword::Kind::Menu(which) => Kind::Action { object: object()?, method: "Click".into(), args: args()?, menu: Some(which.clone()) },
        keyword::Kind::Script { unit, routine } => Kind::Script { unit: unit.clone(), routine: routine.clone(), args: args()? },
        keyword::Kind::Tagged(tag) => Kind::Tagged(tag.clone(), args()?),
        keyword::Kind::Keyword(test) => Kind::Keyword { test: test.clone(), args: args()? },
        keyword::Kind::If => Kind::If(root()?),
        keyword::Kind::While => Kind::While(root()?),
        keyword::Kind::IfObject(check) => Kind::IfObject(object()?, *check),
        keyword::Kind::Else => Kind::Else,
        keyword::Kind::For => {
            let mut a = args()?.into_iter();
            let mut next = || a.next().map(|n| n.arg).unwrap_or(Arg::Missing);
            // Without one it only repeats what it has inside.
            let nameless = s.field("Loop Variable").is_some_and(|f| f.value.is_empty());
            let var = match next() {
                _ if nameless => String::new(),
                Arg::Variable(v) | Arg::ProjectVariable(v) => v,
                Arg::SuiteVariable(_) => return Err("loop on a variable of the suite, not implemented".into()),
                _ => return Err("loop without a variable".into()),
            };
            Kind::For { var, from: next(), to: next(), step: next() }
        }
        keyword::Kind::SetVariable(name) => {
            let value = args()?.into_iter().next().map(|n| n.arg).unwrap_or(Arg::Missing);
            Kind::SetVariable { name: name.clone(), project: s.field("VariableName").is_some_and(|f| f.of_project), suite: s.field("VariableName").is_some_and(|f| f.of_suite), value }
        }
        keyword::Kind::CheckProperty => Kind::CheckProperty(args()?),
        keyword::Kind::CompareProperty => Kind::CompareProperty(args()?),
        keyword::Kind::CheckTable(name) => Kind::CheckTable(name.clone()),
        keyword::Kind::CheckPicture(name) => Kind::CheckPicture(name.clone(), args()?),
        keyword::Kind::CheckFile(name) => Kind::CheckFile(name.clone(), args()?),
        keyword::Kind::DataLoop(_) => {
            let said = |n: &str| s.field(n).map_or("", |f| f.value.as_str());
            let row = |n: &str| said(n).parse().map_err(|_| format!("{n} is not a row"));
            Kind::DataLoop {
                rows: arg(s.field("VariableName").ok_or("a loop on data without its variable")?)?,
                from: if said("FromBegin") == "False" { row("StartRecord")? } else { 1 }, to: if said("ToEnd") == "False" { Some(row("StopIndex")?) } else { None },
            }
        }
        keyword::Kind::Load | keyword::Kind::Save | keyword::Kind::CompareFiles | keyword::Kind::ComparePictures | keyword::Kind::Request | keyword::Kind::CounterStart | keyword::Kind::CounterCheck | keyword::Kind::CounterValue
        | keyword::Kind::ExcelRead | keyword::Kind::ExcelWrite | keyword::Kind::ExcelRow | keyword::Kind::CheckExcel(_) | keyword::Kind::PdfText | keyword::Kind::CheckPdf(_) => Kind::Plain(s.kind.clone(), args()?),
        keyword::Kind::GroupTime => Kind::GroupTime(args()?),
        keyword::Kind::Label(name) => Kind::Label(name.clone()),
        keyword::Kind::GoTo(name) => Kind::GoTo(name.clone()),
        keyword::Kind::CheckXml(name) => Kind::CheckXml(name.clone(), args()?),
        keyword::Kind::CheckDb(name) => Kind::CheckDb(name.clone()),
        keyword::Kind::Message(kind) => Kind::Message(*kind, args()?),
        keyword::Kind::PushFolder => Kind::PushFolder(args()?),
        keyword::Kind::PopFolder => Kind::PopFolder,
        keyword::Kind::Delay => Kind::Delay(args()?),
        keyword::Kind::Code => {
            let code = text("CodeExpression");
            Kind::Code(languages::snippet(s.field("CodeExpression").and_then(|f| f.language), &code).map_err(|e| format!("code '{code}': {e}"))?)
        }
        keyword::Kind::RunApp(name) => Kind::RunApp(name.clone(), args()?),
        keyword::Kind::Process { name, action, index } => Kind::Process { name: name.clone(), method: action.clone(), index: *index, args: args()? },
        keyword::Kind::Image { set, item, action } => Kind::Image { set: set.clone(), item: item.clone(), action: action.clone(), args: args()? },
        keyword::Kind::Ocr { action } => Kind::Ocr { object: object()?, action: action.clone(), args: args()? },
        keyword::Kind::CheckOcr => Kind::CheckOcr(args()?),
        keyword::Kind::Stop => Kind::Stop(args()?),
        keyword::Kind::Return => Kind::Return(args()?),
        keyword::Kind::Try => Kind::Try,
        keyword::Kind::Catch => Kind::Catch(text("CatchLastResultType").parse().ok().filter(|n| *n < 3).ok_or("a Catch with an unknown last result")?),
        keyword::Kind::FindObject { action, .. } => Kind::FindObject {
            object: object()?, wanted: s.fields.iter().filter_map(|f| Some((f.name.strip_prefix(keyword::WHERE)?.to_string(), f.value.clone()))).collect(), action: action.clone(), args: args()?,
        },
        keyword::Kind::Screenshot => Kind::Screenshot(args()?),
        keyword::Kind::LogAttributes => Kind::LogAttributes(s.fields.iter().filter_map(|f| match f.name.as_str() {
            // The colours that it has when nobody touches them are written too.
            "FontColor" | "BackColor" => f.value.parse().ok().map(|n| (f.name.clone(), Value::Int(n))),
            "Bold" | "Italic" | "Underline" | "StrikeOut" => Some((f.name.clone(), Value::Bool(f.value.eq_ignore_ascii_case("true")))),
            _ => None,
        }).collect()),
        keyword::Kind::Finally => Kind::Finally,
        keyword::Kind::PushIndicator => Kind::Indicator(Some(args()?)),
        keyword::Kind::PopIndicator => Kind::Indicator(None),
        keyword::Kind::Unknown(_) => unreachable!("said above"),
    };
    let wait = s.wait.as_ref().and_then(|t| t.parse().ok()).map(Duration::from_millis);
    Ok(Op { kind, wait, children: s.children.iter().map(operation).collect::<P<_>>()? })
}

/// The variables of a suite, that its projects share while it runs.
#[derive(Default)]
pub struct Suite {
    pub file: Option<PathBuf>,
    /// As the suite declares them.
    pub declared: Vec<(String, Value)>,
    pub notes: Notes,
    /// Its projects, also those that do not run.
    pub plan: Vec<SuiteItem>,
    pub variables: std::cell::RefCell<HashMap<String, Value>>,
    /// Which ones keep their value, and what is known of it in a run.
    pub kept: Vec<crate::kept::One>,
    pub keeper: std::cell::RefCell<crate::kept::Keeper>,
}

impl Suite {
    pub fn load(path: &Path) -> P<Suite> {
        let read = suite::variables(&Doc::open(path)?);
        let list = declared(&read, path);
        let now: HashMap<_, _> = list.iter().map(|(n, v)| (n.to_lowercase(), v.clone())).collect();
        Ok(Suite { file: Some(path.into()), declared: list, notes: notes(&read), plan: load_suite(path)?, variables: now.into(), kept: crate::kept::all(&read), keeper: Default::default() })
    }
}

/// `name=value`, as the command line gives a variable.
pub fn given_variable(text: &str) -> P<(String, String)> {
    let (name, value) = text.split_once('=').ok_or_else(|| format!("'{text}' is not a variable with its value, such as user=john"))?;
    let letters = name.chars().all(|c| c.is_alphanumeric() || c == '_') && !name.starts_with(|c: char| c.is_numeric()) && !name.is_empty();
    if !letters {
        return Err(format!("'{name}' cannot be the name of a variable"));
    }
    Ok((name.into(), value.into()))
}

/// A value of the command line for a variable: in the type that it has, or a text if it does not exist.
pub fn put_variable(all: &mut HashMap<String, Value>, name: &str, text: &str) -> P<()> {
    let key = name.to_lowercase();
    let wrong = |what: &str| format!("the variable {name} is {what}, and '{text}' is not");
    let value = match all.get(&key) {
        Some(Value::Int(_)) => Value::Int(text.trim().parse().map_err(|_| wrong("a whole number"))?),
        Some(Value::Float(_)) => Value::Float(openguitest_formats::objects::decimal(text).ok_or_else(|| wrong("a number"))?),
        Some(Value::Bool(_)) => Value::Bool(match text.trim().to_lowercase().as_str() {
            "true" | "1" | "-1" => true,
            "false" | "0" => false,
            _ => return Err(wrong("True or False")),
        }),
        // `put` keeps the passwords as such. Of the others, a text says nothing.
        Some(o @ Value::Obj(_)) if !crate::secret::is(o) => return Err(format!("the variable {name} is a table or an object: it cannot be given in the command line")),
        _ => Value::str(text),
    };
    crate::secret::put(all, key, value);
    Ok(())
}

/// The file of some data. One that does not say its drive begins in the folder of the file that has the variable, `own`, and not in that of the project.
fn data(name: &str, from: &keyword::Data, own: &Path) -> Value {
    let mut from = from.clone();
    let file = crate::settings::expanded(&from.file);
    if !from.file.is_empty() && !file.is_absolute() && !from.file.starts_with('%') {
        from.file = own.with_file_name("").join(file).components().collect::<std::path::PathBuf>().display().to_string();
    }
    Value::obj(crate::data::DataVariable::new(name, from))
}

/// What is noted of each variable: its description and its category, by its name in lower case.
pub type Notes = HashMap<String, (String, String)>;

fn notes(list: &[Declared]) -> Notes {
    list.iter().map(|d| (d.name.value.to_lowercase(), (d.description.clone(), d.category.clone()))).collect()
}

/// Names and initial values of those that a file has.
fn declared(list: &[Declared], own: &Path) -> Vec<(String, Value)> {
    list.iter().map(|d| {
        let name = &d.name.value;
        (name.clone(), if d.secret { crate::secret::Password::declared(name, d.field.value.clone()) } else if let Some(from) = &d.data { data(name, from, own) } else if let Some(inside) = &d.inside { Value::obj(crate::data::TableVariable::with(name, inside)) } else { literal(&d.field) })
    }).collect()
}

pub fn load_keyword(name: &str, path: &Path) -> P<KeywordTest> {
    let read = || {
        let t = keyword::KeywordTest::read(&Doc::open(path)?)?;
        let ops = t.steps.iter().map(operation).collect::<P<_>>()?;
        Ok(KeywordTest { name: name.into(), tags: t.tags, params: declared(&t.parameters, path), variables: declared(&t.variables, path), ops })
    };
    read().map_err(|e: String| format!("{}: {e}", path.display()))
}

/// The folder of a program. Without one, Windows looks for it.
fn folder_of(list: &Path, project: &Path, folder: &str, program: &str) -> String {
    if folder.is_empty() {
        return String::new();
    }
    apps::located(list, project.parent(), folder, program, None).parent().map_or(String::new(), |f| f.display().to_string())
}

fn test_item(i: &suite::TestItem) -> TestItem {
    TestItem {
        name: i.name.clone(), enabled: i.is_enabled(), group: i.group, count: i.count, case: i.case, timeout: i.timeout, on_error: i.on_error.and_then(on_error), on_exception: i.on_exception, description: i.description.clone(), moniker: i.moniker.clone(),
        params: i.parameters.iter().map(|f| (f.name.clone(), arg(f).unwrap_or(Arg::Missing))).collect(), children: i.children.iter().map(test_item).collect(),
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
            items: vec![], loose: vec![], variables: vec![], kept: vec![], notes: HashMap::new(), units: HashMap::new(), key: String::new(), unit_keys: HashMap::new(), keywords: HashMap::new(),
            keyword_keys: HashMap::new(), apps: Default::default(), handlers: vec![], xmls: HashMap::new(), databases: HashMap::new(), features: vec![], stops_outlines: false, examples_are_tests: false, unit_names: vec![], chosen: None, libraries: vec![], java: Default::default(), tables: HashMap::new(), pictures: HashMap::new(), files: vec![], files_list: None, regions: vec![], regions_list: None, objects: vec![], objects_list: None, images: HashMap::new(), xmls_list: None, map: NameMap::default(), map_file: None, wait: None, playback: Playback::default(), problems: vec![],
        }
    }

    pub fn load(path: &Path) -> P<Project> {
        // One that cannot be read is an error; the rest of what is wrong is told apart.
        let doc = Doc::open(path)?;
        let (wait, playback) = playback(&doc);
        let (libraries, java) = (openguitest_formats::properties::libraries(&doc), openguitest_formats::properties::java(&doc));
        let key = doc.read(|root, _| root.attribute("key").unwrap_or("").to_string());
        let read = suite::Project::load(path, true);
        let on = |id: &str| read.properties.iter().any(|p| p.known.id == id && p.field.value == "True");
        let mut p = Project {
            name: read.name, dir: path.parent().unwrap_or(Path::new("")).into(), items: read.items.iter().map(test_item).collect(),
            variables: declared(&read.variables, path), kept: crate::kept::all(&read.variables), notes: notes(&read.variables), key, wait, playback, libraries, java, problems: read.problems,
            stops_outlines: on(openguitest_formats::properties::STOP_OUTLINE), examples_are_tests: on(openguitest_formats::properties::EXAMPLES_ARE_TESTS), ..Project::empty()
        };
        let loose = |path: String, name: String, moniker: String, tags, needs| Loose {
            path, tags, needs, item: TestItem { name, enabled: true, group: false, count: 1, case: true, timeout: 0, on_error: None, on_exception: 2, description: String::new(), moniker, params: vec![], children: vec![] },
        };
        p.loose = read.keywords.iter().map(|l| loose(format!("KeywordTests|{}", l.name), l.name.clone(), format!("KDT\\{}", l.key), vec![], None)).collect();
        for l in &read.scripts {
            match read_text(&l.path).and_then(|s| openguitest_formats::languages::unit(&l.path, &l.name, &s).map(|u| (u, tags::of_script(&s))).map_err(|e| format!("{}: {e}", l.path.display()))) {
                Ok((u, tagged)) => {
                    // Their engines know by themselves whether they are right.
                    if let Some(f) = &u.foreign && let Some((line, why)) = crate::engine::syntax(f.language, &f.text) {
                        p.problems.push(format!("{}: line {line}: {why}", l.path.display()));
                    }
                    p.loose.extend(u.routines.iter().map(|r| loose(
                        format!("Script|{}|{}", l.name, r.name), format!("{}.{}", l.name, r.name), format!("{}{}", l.key, r.name),
                        tagged.iter().find(|t| t.0.eq_ignore_ascii_case(&r.name)).map(|t| t.1.clone()).unwrap_or_default(),
                        r.params.iter().find(|p| p.default.is_none()).map(|p| p.name.clone()),
                    )));
                    p.unit_names.push(l.name.clone());
                    p.units.insert(l.name.to_lowercase(), Rc::new(u));
                    p.unit_keys.insert(l.key.clone(), l.name.clone());
                }
                Err(e) => p.problems.push(e),
            }
        }
        for l in &read.keywords {
            match load_keyword(&l.name, &l.path) {
                Ok(k) => {
                    let path = format!("KeywordTests|{}", l.name);
                    p.loose.iter_mut().filter(|x| x.path == path).for_each(|x| x.tags = k.tags.clone());
                    p.keywords.insert(l.name.to_lowercase(), Rc::new(k));
                    p.keyword_keys.insert(l.key.clone(), l.name.clone());
                }
                Err(e) => p.problems.push(e),
            }
        }
        // As the project has them: what comes first in it runs first.
        if let Some(true) = read.lists.iter().find(|l| l.0 != suite::ListKind::Tables).map(|l| l.0 == suite::ListKind::Scripts) {
            p.loose.sort_by_key(|l| !l.path.starts_with("Script|"));
        }
        p.map_file = read.maps.last().cloned();
        for map in &read.maps {
            match Doc::open(map).and_then(|d| d.read(|root, _| NameMap::load(root))) {
                Ok(m) => p.map = m.with_pictures(map),
                Err(e) => p.problems.push(e),
            }
        }
        p.tables = read.tables.iter().map(|l| (l.name.to_lowercase(), l.path.clone())).collect();
        for extra in read.extras {
            if extra.kind == ExtraKind::Events {
                match Doc::open(&extra.path) {
                    Ok(d) => p.handlers.extend(events::of(&d).into_iter().flat_map(|c| c.handlers.into_iter().map(move |h| (c.name.clone(), h)))),
                    Err(e) => p.problems.push(e),
                }
            }
            match extra.kind {
                ExtraKind::Files => {
                    p.files_list = Some(extra.path.clone());
                    p.files.extend(extra.entries.iter().filter_map(|e| Some((e.name.clone(), e.file.clone()?))));
                }
                ExtraKind::Regions => {
                    p.regions_list = Some(extra.path.clone());
                    p.regions.extend(extra.entries.iter().filter_map(|e| Some((e.name.clone(), e.file.clone()?))));
                }
                ExtraKind::Objects => {
                    p.objects_list = Some(extra.path.clone());
                    p.objects.extend(extra.entries.iter().filter_map(|e| Some((e.name.clone(), e.file.clone()?))));
                }
                ExtraKind::Xml => p.xmls_list = Some(extra.path.clone()),
                _ => {}
            }
            for e in extra.entries {
                let value = |i: usize| e.fields.get(i).map(|f| f.value.clone()).unwrap_or_default();
                match extra.kind {
                    ExtraKind::Apps => p.apps.get_mut().push(TestedApp { mode: e.mode.clone(), launch: e.launch, count: value(apps::COUNT).trim().parse().unwrap_or(1), name: e.name.clone(), file: value(apps::PROGRAM), folder: folder_of(&extra.path, path, &value(apps::FOLDER), &value(apps::PROGRAM)), parameters: value(apps::PARAMETERS), work: apps::placed(&extra.path, &value(apps::WORK_FOLDER), None) }),
                    ExtraKind::Regions | ExtraKind::Files => p.pictures.extend(e.file.map(|f| (e.name.to_lowercase(), f))),
                    ExtraKind::Xml => p.xmls.extend(e.file.map(|f| (e.name.to_lowercase(), f))),
                    ExtraKind::Db => p.databases.extend(e.file.map(|f| (e.name.to_lowercase(), f))),
                    ExtraKind::Events | ExtraKind::Objects => {}
                    ExtraKind::Images => match e.file.as_deref().map(Doc::open) {
                        Some(Ok(d)) => drop(p.images.insert(e.name.to_lowercase(), Rc::new(openguitest_formats::images::items(&d)))),
                        Some(Err(why)) => p.problems.push(why),
                        None => {}
                    },
                    ExtraKind::Scenarios => p.features.extend(e.file.map(|f| (e.name.clone(), Feature::open(&f).map(Rc::new)))),
                }
            }
        }
        for (name, read) in &p.features {
            let read = match read {
                Ok(f) => f,
                Err(e) => {
                    p.problems.push(e.clone());
                    continue;
                }
            };
            // The tags are those of its scenarios.
            p.loose.push(loose(format!("Scenarios|{name}"), name.clone(), format!("{name}|*"), vec![], None));
            p.loose.extend(read.scenarios.iter().map(|s| loose(format!("Scenarios|{name}|{}", s.name), format!("{name}.{}", s.name), format!("{name}|{}", s.name), read.tags_of(s), None)));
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

    /// What runs, in order: as TestComplete, an entry that is repeated repeats also what it has inside, be it a group or a test.
    pub fn turns(&self) -> Vec<Turn<'_>> {
        struct Walk<'a> {
            places: Vec<*const TestItem>,
            groups: usize,
            out: Vec<Turn<'a>>,
        }
        fn walk<'a>(w: &mut Walk<'a>, items: &'a [TestItem], prefix: &str, above: &[(usize, u64)], times: &[i64]) {
            for i in items.iter().filter(|i| i.enabled) {
                let name = if prefix.is_empty() { i.name.clone() } else { format!("{prefix} / {}", i.name) };
                for time in 1..=i64::from(i.count.max(1)) {
                    w.groups += 1;
                    let within: Vec<_> = above.iter().copied().chain((i.group && i.timeout > 0).then_some((w.groups, i.timeout))).collect();
                    let times = [times, &[time]].concat();
                    if let Some(at) = w.places.iter().position(|p| std::ptr::eq(*p, i)) {
                        w.out.push(Turn { at, name: name.clone(), item: i, within: above.to_vec(), times: times.clone() });
                    }
                    walk(w, &i.children, &name, &within, &times);
                }
            }
        }
        let mut w = Walk { places: self.runnable().into_iter().map(|(_, i)| std::ptr::from_ref(i)).collect(), groups: 0, out: vec![] };
        walk(&mut w, &self.items, "", &[], &[]);
        w.out
    }

    /// What a test is, as TestComplete says it in its logs.
    pub fn source_of(&self, item: &TestItem) -> crate::report::Source {
        let mut out = self.source(&item.moniker);
        // One with an expression says it.
        if let (Some(Target::Tags(_)), Some((_, Arg::Value(v)))) = (self.target(&item.moniker), item.params.iter().find(|p| p.0.eq_ignore_ascii_case(tags::EXPRESSION))) {
            out.label = v.text();
        }
        out
    }

    pub fn source(&self, moniker: &str) -> crate::report::Source {
        let label = match self.target(moniker) {
            Some(Target::Keyword(k)) => format!("KeywordTests - {}", self.keywords.get(&k.to_lowercase()).map_or(k.as_str(), |t| t.name.as_str())),
            Some(Target::Routine(unit, routine)) => format!("Script\\{unit} - {routine}"),
            Some(Target::Scenarios(feature, one)) => format!("Scenarios\\{feature} - {}", one.as_deref().unwrap_or("[All Scenarios]")),
            Some(Target::Tags(tag)) => format!("Tags - {}", if tag.is_empty() { "[Tag Expression]" } else { &tag }),
            None => String::new(),
        };
        crate::report::Source { project: self.key.clone(), test: moniker.into(), label, turn: String::new() }
    }

    pub fn target(&self, moniker: &str) -> Option<Target> {
        if let Some(tag) = tags::of_entry(moniker) {
            return Some(Target::Tags(tag.into()));
        }
        if let Some((feature, one)) = gherkin::of_entry(moniker) {
            return self.features.iter().any(|f| f.0.eq_ignore_ascii_case(feature)).then(|| Target::Scenarios(feature.into(), one.map(Into::into)));
        }
        let end = moniker.find('}')?;
        let start = moniker.find('{')?;
        let key = moniker[start..=end].to_uppercase();
        if moniker.starts_with("KDT\\") {
            return self.keyword_keys.get(&key).map(|n| Target::Keyword(n.clone()));
        }
        self.unit_keys.get(&key).map(|u| Target::Routine(u.clone(), moniker[end + 1..].into()))
    }
}

/// One of the times that a test of the plan runs.
pub struct Turn<'a> {
    /// Its position in `runnable`: the same in all its times.
    pub at: usize,
    pub name: String,
    pub item: &'a TestItem,
    /// The groups with a longest time that contain it: which one, and its minutes. Each time that a group runs has its own.
    pub within: Vec<(usize, u64)>,
    /// Which of its times it is, from 1, for each of those that contain it and for itself.
    pub times: Vec<i64>,
}

pub enum Target {
    Keyword(String),
    Routine(String, String),
    /// A file with scenarios, and one of them; without it, all of them.
    Scenarios(String, Option<String>),
    /// All those that fit a tag or, without it, the expression of the entry.
    Tags(String),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// As TestComplete: from the folder of the file that has the variable.
    #[test]
    fn data_begin_where_their_variable_is() {
        let from = |file: &str| keyword::Data { file: file.into(), from: keyword::Origin::Unknown, more: vec![] };
        let said = |file: &str| match data("V", &from(file), Path::new(r"C:\p\KeywordTests\T.tcKDTest")) {
            Value::Obj(o) => o.describe(),
            _ => unreachable!(),
        };
        assert!(said(r"..\Data\a.csv").contains(r"C:\p\KeywordTests\..\Data\a.csv") && said("a.csv").contains(r"C:\p\KeywordTests\a.csv") && said(r"D:\a.csv").contains(r"D:\a.csv"));
        assert_eq!(folder_of(Path::new(r"C:\p\TestedApps\a.tcTAs"), Path::new(r"C:\p\p.mds"), "", "calc.exe"), "");
    }
}
