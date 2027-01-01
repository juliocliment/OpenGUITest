//! The window: suite on the left, steps in the middle and values on the right.

use crate::files;
use crate::theme::{self, Line, ROW, Row, icon, look};
use eframe::egui::{self, Align, Button, Color32, ComboBox, FontId, Frame, Key, KeyboardShortcut, Layout, Margin, Modifiers, RichText, ScrollArea, TextEdit, Ui};
use openguitest_studio::describe::{self, COMPARISONS, Category, OPERATORS, Part};
use openguitest_studio::edit::{Steps, Type};
use openguitest_studio::keyword::{Column, Field, Format, Kind, ObjectCheck, Source, Step};
use openguitest_studio::session::{Place, Problem, Session};
use openguitest_studio::settings::{Recent, Settings};
use openguitest_studio::steps::{self, Catalog};
use openguitest_studio::suite::{self, ListKind, Project, Target, TestItem, file_id};
use openguitest_studio::tagged::Tagged;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[path = "ui_agents.rs"]
mod agents_ui;
pub use agents_ui::{Wanted, only_window};
#[path = "ui_apps.rs"]
mod apps_ui;
#[path = "ui_bar.rs"]
mod bar_ui;
#[path = "ui_disk.rs"]
mod disk_ui;
#[path = "ui_find.rs"]
mod find_ui;
#[path = "ui_columns.rs"]
mod columns_ui;
#[path = "ui_dialog.rs"]
mod dialog_ui;
#[path = "ui_drawers.rs"]
mod drawers_ui;
#[path = "ui_debug.rs"]
mod debug_ui;
#[path = "ui_declared.rs"]
mod declared_ui;
#[path = "ui_inspect.rs"]
mod inspect_ui;
#[path = "ui_convert.rs"]
mod convert_ui;
#[path = "ui_create.rs"]
mod create_ui;
#[path = "ui_lists.rs"]
mod lists_ui;
#[path = "ui_log.rs"]
mod log_ui;
#[path = "ui_log_summary.rs"]
mod summary_ui;
#[path = "ui_accept.rs"]
mod accept_ui;
#[path = "ui_health.rs"]
mod health_ui;
#[path = "ui_taking.rs"]
mod taking_ui;
#[path = "ui_mapping.rs"]
mod mapping_ui;
#[path = "ui_menu.rs"]
mod menu_ui;
#[path = "ui_picture.rs"]
mod picture_ui;
#[path = "ui_options.rs"]
mod options_ui;
#[path = "ui_palette.rs"]
mod palette_ui;
#[path = "ui_plan.rs"]
mod plan_ui;
#[path = "ui_properties.rs"]
mod properties_ui;
#[path = "ui_images.rs"]
mod images_ui;
#[path = "ui_regions.rs"]
mod regions_ui;
#[path = "ui_offers.rs"]
mod offers_ui;
#[path = "ui_events.rs"]
mod events_ui;
#[path = "ui_invent.rs"]
mod invent_ui;
#[path = "ui_files.rs"]
mod files_ui;
#[path = "ui_databases.rs"]
mod databases_ui;
#[path = "ui_objects.rs"]
mod objects_ui;
#[path = "ui_data.rs"]
mod data_ui;
#[path = "ui_guide.rs"]
mod guide_ui;
#[path = "ui_run.rs"]
mod run_ui;
#[path = "ui_document.rs"]
mod document_ui;
#[path = "ui_remove.rs"]
mod remove_ui;
#[path = "ui_scenarios.rs"]
mod scenarios_ui;
#[path = "ui_script.rs"]
mod script_ui;
#[path = "ui_low.rs"]
mod low_ui;
#[path = "ui_search.rs"]
mod search_ui;
#[path = "ui_steps.rs"]
mod steps_ui;
#[path = "ui_table.rs"]
mod table_ui;
#[path = "ui_tabs.rs"]
mod tabs_ui;
#[path = "ui_updates.rs"]
mod updates_ui;
use drawers_ui::Drawer;
use steps_ui::{contains, step_menu};

/// What is chosen, and is seen in the middle.
#[derive(Debug, Clone, PartialEq)]
enum Chosen {
    /// The projects of the suite.
    Suite,
    /// The list of what a project runs.
    Project(usize),
    /// One of its entries.
    Item(usize, Vec<usize>),
    Keyword(usize, usize),
    /// Script or table of a project.
    Part(usize, ListKind, usize),
    /// Applications, events and others, only to be seen.
    Extra(usize, usize),
    /// Results of a run, by their folder.
    Log(PathBuf),
    /// Objects of the name mapping of a project.
    Map(usize),
    /// Controls of the program that is open.
    Live,
}

/// Whether a value of a step is where a file is, written as it is.
fn is_file(f: &Field) -> bool {
    const NAMES: [&str; 7] = ["FileName", "PathToPDF", "File1", "File2", "Picture1", "Picture2", "xmlSource"];
    f.format == Format::Text && NAMES.contains(&f.name.as_str())
}

/// The tree is like the one of TestComplete. The entries of what runs are in the list of each project, in the middle.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Node {
    Suite,
    Project(usize),
    Item(usize, Vec<usize>),
    /// The keyword tests of a project, and a folder of them.
    Tests(usize),
    Folder(usize, Vec<String>),
    Keyword(usize, usize),
    /// All the scripts, or the tables, of a project, and one of them.
    Parts(usize, ListKind),
    Part(usize, ListKind, usize),
    Stores(usize),
    Map(usize),
    Extra(usize, usize),
    /// One of the pictures, files or documents of an `Extra`.
    Stored(usize, usize, usize),
    /// The runs of the suite, and one of them.
    Logs,
    /// Those of a project.
    LogsOf(String),
    Log(PathBuf),
    /// The inspector on the open program: it is not in the tree.
    Live,
}

/// What waits for the changes to be saved or lost.
#[derive(Clone)]
enum Next {
    Close,
    /// The new version takes the place of this one.
    Update,
    CloseSuite,
    Open(PathBuf),
    /// A project, inside a suite.
    Project(PathBuf, PathBuf),
}

enum Ask {
    Unsaved(Next),
    /// The file changed on the disk; what was going on before.
    Conflict(PathBuf, Option<Next>),
    /// The same, without having tried to save it.
    Changed(PathBuf),
    /// Everything as it is on the disk.
    Discard,
}

/// What the window with a list is choosing.
#[derive(Clone, PartialEq)]
enum Choice {
    Object(Place),
    Test,
    Routine,
    /// A new step for the test.
    Step,
}

struct Picker {
    choice: Choice,
    search: String,
    /// The one that Enter takes, among those found.
    at: usize,
    fresh: bool,
    /// For an object: how it is written, the one of the map that is chosen, and those that are unfolded.
    text: String,
    object: Option<usize>,
    open: HashSet<usize>,
    /// The routine or the test takes the place of that of the chosen step.
    instead: bool,
}

impl Picker {
    fn new(choice: Choice) -> Picker {
        Picker { choice, search: String::new(), at: 0, fresh: true, text: String::new(), object: None, open: HashSet::new(), instead: false }
    }
}

#[derive(Clone)]
struct Typing {
    place: Place,
    text: String,
    error: Option<String>,
}

/// Whether a value of the plan or of a step is that of the test, though they do not write the decimals in the same way.
fn same_value(a: &str, b: &str) -> bool {
    let number = |t: &str| t.trim().replace(',', ".").parse::<f64>().ok();
    a == b || a.eq_ignore_ascii_case(b) && ["true", "false"].contains(&a.to_ascii_lowercase().as_str()) || a.replace(',', ".") == b.replace(',', ".") && number(a).is_some()
}

/// A value to be read, with what would not be seen: the tabs, the ends of the lines and the spaces of its ends.
fn with_marks(t: &str) -> String {
    let spaces = |t: &str| "·".repeat(t.chars().count());
    let inside = t.trim_matches(' ');
    let (before, after) = if inside.is_empty() { (t, "") } else { let at = t.len() - t.trim_start_matches(' ').len(); (&t[..at], &t[at + inside.len()..]) };
    format!("{}{}{}", spaces(before), inside.replace('\t', "→").replace("\r\n", "¶").replace('\n', "¶"), spaces(after))
}

/// Whether what a test is given is its default. A variable is not, whatever its name is.
fn is_default(f: &Field, default: &str) -> bool {
    f.format != Format::Variable && same_value(default, &f.value)
}

/// The test of a value that can wait until it is right.
fn draft_file(place: &Place) -> Option<&Path> {
    match place {
        Place::Step(f, ..) | Place::Variable(f, _) | Place::Parameter(f, _) => Some(f),
        _ => None,
    }
}

/// A value that is going to come from a variable, while it is not said which one.
struct Awaiting {
    place: Place,
    source: Source,
    version: u64,
    /// The last time that it was painted.
    seen: u64,
}

pub struct Studio {
    /// What is being dragged from the bar of operations, and its name.
    adding: Option<(steps_ui::Action, String)>,
    /// Where the next step goes, when it has been said with the mouse.
    drop_at: Option<(Vec<usize>, usize)>,
    palette_search: String,
    session: Session,
    /// Suites in the same folder.
    suites: Vec<PathBuf>,
    chosen: Option<Chosen>,
    /// File and project of the test shown.
    test: Option<(PathBuf, usize)>,
    step: Option<Vec<usize>>,
    /// The other end of the selection, among the steps next to `step`.
    anchor: Option<usize>,
    /// Steps copied, as text.
    copied: String,
    /// The selection is being taken to another place.
    dragging: bool,
    /// Names of the project of the test, read when they are needed.
    catalog: Option<(PathBuf, Catalog)>,
    picker: Option<Picker>,
    running: run_ui::Running,
    agents: agents_ui::Agents,
    /// The log shown, and the runs of the suite.
    log: Option<log_ui::LogView>,
    past: Vec<openguitest_studio::log::Past>,
    /// How each test went the last time.
    last: log_ui::Last,
    inspecting: inspect_ui::Inspecting,
    updating: Option<mapping_ui::Updating>,
    taking: Option<taking_ui::Taking>,
    health: health_ui::Health,
    /// Going to something by its name, and the routines and the objects that there are.
    finder: Option<find_ui::Finder>,
    insides: find_ui::Behind<Vec<find_ui::Named>>,
    /// Tests that nobody uses in their project.
    idle: find_ui::Behind<HashSet<(usize, PathBuf)>>,
    /// What the tags of each project choose, for a version of the session.
    tagged: RefCell<(u64, HashMap<PathBuf, Rc<Tagged>>)>,
    /// How many steps of each kind the suite has, looked at once.
    usual: find_ui::Behind<HashMap<&'static str, usize>>,
    /// The defaults of the parameters of the tests.
    defaults: find_ui::Behind<openguitest_studio::session::Defaults>,
    which: Option<bar_ui::Which>,
    /// A test, a script or a table that is being opened with its project.
    inside: Option<PathBuf>,
    /// The last suite, project or test opened: what is run.
    last_opened: Option<lists_ui::Identity>,
    /// What the program had where a test failed.
    offer: Option<accept_ui::Offer>,
    failed_table: Option<(PathBuf, openguitest_studio::table::Shown)>,
    asking: Option<lists_ui::Asking>,
    /// The window that creates things offers these.
    creating: Option<create_ui::Adding>,
    /// An old suite that is offered to be converted, or that has just been.
    converting: Option<convert_ui::Converting>,
    tabs: tabs_ui::Tabs,
    menus: menu_ui::Menus,
    /// What is seen of the test, and the variable or parameter chosen.
    side: declared_ui::Side,
    declared_row: usize,
    /// How many tests and scripts use each variable of a project: its file, their names and the numbers.
    variable_uses: Option<(PathBuf, Vec<String>, Vec<usize>)>,
    /// A name just made, to be changed.
    fresh_name: Option<Place>,
    searching: search_ui::Searching,
    lows: low_ui::Lows,
    /// Who uses a program: its list, its name and where.
    app_uses: Option<apps_ui::Uses>,
    /// A program to be taken out, that is asked before: its project, its list and its name.
    regions: regions_ui::Regions,
    images: images_ui::Images,
    stored: files_ui::StoredFiles,
    databases: databases_ui::Databases,
    objects: objects_ui::Objects,
    scenarios: scenarios_ui::Scenarios,
    answers: events_ui::Answers,
    /// Name of a new header, while it is typed.
    new_header: String,
    reading: Option<guide_ui::Reading>,
    /// What was half typed when something else was done, and is not valid yet.
    drafts: Vec<Typing>,
    /// The box that has to be seen: what is in it stops something.
    attention: Option<Place>,
    asking_data: Option<data_ui::AskingData>,
    /// The variable whose rows are seen: its file and its place.
    seeing_rows: Option<data_ui::Rows>,
    /// Columns of the files with data, as they were when they were looked at.
    columns_seen: std::cell::RefCell<HashMap<String, Vec<String>>>,
    completing: offers_ui::Completing,
    disk: disk_ui::Disk,
    /// The program that is seen, in the list of its project.
    app_row: usize,
    /// The answer of the runner, while a program is being opened.
    app_opening: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// What is known of the files of the programs.
    app_files: HashMap<PathBuf, apps_ui::OnDisk>,
    /// Processes of the programs that are being seen.
    app_open: apps_ui::Open,
    /// The chosen one of them.
    app_process: Option<u32>,
    /// One to be ended: while it is asked, and while it ends.
    app_ask: Option<apps_ui::Stopping>,
    /// What was clicked in the tree, while nothing else is: the keyboard is for it, and not for the steps. With the test and the step of then,
    /// as with another one the keyboard is for that.
    in_tree: Option<(Node, Option<(PathBuf, usize)>, Option<Vec<usize>>)>,
    debugging: debug_ui::Debugging,
    drawers: drawers_ui::Drawers,
    awaiting: Option<Awaiting>,
    /// To be taken out, when it is confirmed.
    removing: Option<remove_ui::Removing>,
    /// Which one of the pictures, files or documents has been chosen in the tree.
    stored_at: Option<(usize, usize, usize)>,
    /// The file of scenarios that is going to be seen: each one has its own tab.
    going: Option<(usize, usize, usize)>,
    /// The keyboard goes to the values.
    to_values: bool,
    /// Where the columns of a test begin: its file, its version, the width and whether there is a description.
    step_columns: Option<((PathBuf, u64, u32, bool), Vec<f32>)>,
    /// What uses the map or the programs that are going to be taken out.
    /// The logs that are going to be deleted, while it is asked: which ones, and how many of the last ones stay.
    erasing: Option<(Node, usize)>,
    /// A log that is being written in another format, and the folder of the last one.
    exporting: Option<std::sync::mpsc::Receiver<(PathBuf, Result<(), String>)>>,
    exported: Option<PathBuf>,
    app_stopping: Option<(apps_ui::Stopping, std::sync::mpsc::Receiver<Result<(), String>>)>,
    /// When the file of settings was looked at, and when it had been written.
    updates: updates_ui::Updates,
    /// The colours of Windows, looked at with the settings.
    windows_light: bool,
    /// Those that have been drawn, until the editor is seen.
    frames: u8,
    settings_seen: Option<(std::time::Instant, Option<std::time::SystemTime>)>,
    /// The window with all of them.
    options: Option<options_ui::Options>,
    /// The size that has been given to everything, in percentage.
    zoomed: u32,
    script: Option<script_ui::ScriptView>,
    table: Option<table_ui::TableView>,
    /// An entry or a project of the tree is being taken to another place.
    moving: Option<Node>,
    open_nodes: HashSet<Node>,
    /// The name of the table that is going to be made with what a control has.
    table_name: Option<(u64, String)>,
    folded: HashSet<Vec<usize>>,
    filter: String,
    search: String,
    typing: Option<Typing>,
    message: Option<(bool, String)>,
    ask: Option<Ask>,
    save: bool,
    leaving: bool,
    recent: Recent,
    /// Title that the window has now.
    titled: String,
    /// Suites offered at the beginning: those that there are around the last ones.
    offered: Vec<PathBuf>,
    /// The suites to begin with, that come with the program.
    examples: Vec<PathBuf>,
    /// Those of the copy to be changed.
    /// What is chosen in the tree has to be brought into view.
    follow_tree: bool,
    follow_plan: bool,
    /// The chosen step has to be brought into view.
    follow: bool,
}

/// A suite inside the folder with all of them; the names do not matter.

fn name_of(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into()
}

fn color(category: Category) -> Color32 {
    match category {
        Category::Action => look().accent,
        Category::Check => look().good,
        Category::Call => look().violet,
        Category::Flow => look().warn,
        Category::Note => look().faint,
        Category::Data => look().data,
    }
}

fn category_name(category: Category) -> &'static str {
    match category {
        Category::Action => t!("On-screen action"),
        Category::Check => t!("Check¦group"),
        Category::Call => t!("Call"),
        Category::Flow => "Control",
        Category::Note => t!("Note or log"),
        Category::Data => t!("Data and waits"),
    }
}

fn step_icon(kind: &Kind) -> &'static str {
    match kind {
        Kind::Action { property: true, .. } => icon::EDIT,
        Kind::Action { method, .. } => {
            let m = method.to_lowercase();
            if m.contains("click") || m.contains("drag") || m.contains("mouse") {
                icon::MOUSE
            } else if m.contains("key") || m.contains("text") {
                icon::KEYBOARD
            } else {
                icon::ACT
            }
        }
        Kind::Menu(_) => icon::LIST,
        Kind::Script { .. } | Kind::Code => icon::CODE,
        Kind::Keyword(_) | Kind::Tagged(_) => icon::TEST,
        Kind::If | Kind::IfObject(_) | Kind::Else => icon::QUESTION,
        Kind::While | Kind::For | Kind::DataLoop(_) => icon::REPEAT,
        Kind::Label(_) => icon::TAG,
        Kind::GoTo(_) => icon::RIGHT,
        Kind::SetVariable(_) => icon::TAG,
        Kind::CheckProperty | Kind::CompareProperty => icon::DONE,
        Kind::CheckTable(_) | Kind::CheckDb(_) => icon::TABLE,
        Kind::CheckPicture(_) | Kind::ComparePictures => icon::PICTURE,
        Kind::CheckFile(_) | Kind::CheckXml(_) | Kind::Load | Kind::Save | Kind::CompareFiles | Kind::PdfText | Kind::CheckPdf(_) => icon::PAGE,
        Kind::Request => icon::OUT,
        Kind::CounterStart | Kind::CounterCheck | Kind::CounterValue | Kind::GroupTime => icon::TIMER,
        Kind::ExcelRead | Kind::ExcelWrite | Kind::ExcelRow | Kind::CheckExcel(_) => icon::TABLE,
        Kind::Comment => icon::COMMENT,
        Kind::Group => icon::GROUP,
        Kind::PushFolder | Kind::PopFolder => icon::FOLDER,
        Kind::Message(_) | Kind::LogAttributes | Kind::PushIndicator | Kind::PopIndicator => icon::INFO,
        Kind::Screenshot => icon::PICTURE,
        Kind::FindObject { .. } => icon::SEARCH,
        Kind::Image { .. } | Kind::Ocr { .. } | Kind::CheckOcr => icon::PICTURE,
        Kind::Delay => icon::TIMER,
        Kind::RunApp(_) => icon::PLAY,
        Kind::Process { .. } | Kind::Stop | Kind::Return => icon::STOP,
        Kind::Try | Kind::Catch | Kind::Finally => icon::SHIELD,
        Kind::Unknown(_) => icon::ACTIVITY,
    }
}

/// How wide a text is, of the usual size.
fn width_of(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.into(), egui::TextStyle::Body.resolve(ui.style()), look().text).size().x
}

/// Something that is known of what is shown, beside its name. Without room for all of it, it is not there: it would be over the name.
fn beside(ui: &mut Ui, text: &str, shade: Color32) -> Option<egui::Response> {
    (width_of(ui, text) <= ui.available_width()).then(|| ui.label(RichText::new(text).color(shade)))
}

/// The name of the program in the title of its window, with its version.
/// A panel below, whose edge is dragged to give it another height: from `least` to most of the room that there is.
fn low_panel(ui: &mut Ui, name: &str, frame: Frame, height: f32, least: f32, add: impl FnOnce(&mut Ui)) {
    let most = (ui.available_height() * 0.75).max(least);
    egui::Panel::bottom(egui::Id::unique(name)).frame(frame).resizable(true).default_size(height.clamp(least, most)).size_range(least..=most).show(ui, |ui| {
        // Without filling it, it would shrink to what it has inside.
        ui.set_min_height(ui.available_height());
        add(ui);
    });
}

pub const TITLE: &str = concat!("OpenGUITest Studio ", env!("OPENGUITEST_VERSION"));

/// Name of what is shown in the middle, and what is known of it. `least` is what has to fit beside the name, that is cut for it.
fn heading(ui: &mut Ui, symbol: &str, shade: Color32, name: &str, modified: bool, least: &str, more: impl FnOnce(&mut Ui)) {
    heading_of(ui, symbol, shade, (name, ""), modified, least, more);
}

/// The same, with what kind of thing it is after its name, smaller.
fn heading_of(ui: &mut Ui, symbol: &str, shade: Color32, (name, kind): (&str, &str), modified: bool, least: &str, more: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(theme::symbol(symbol, 18.0, shade));
        let gap = ui.spacing().item_spacing.x;
        let sort = if kind.is_empty() { 0.0 } else { width_of(ui, kind) + gap };
        let mark = sort + if modified { width_of(ui, t!("● not saved")) + gap } else { 0.0 };
        let taken = width_of(ui, least) + 2.0 * gap;
        // What is said beside it goes away before the name.
        let left = ui.available_width();
        let (marked, told) = (left - mark > 80.0, left - mark - taken > 80.0);
        let room = (left - if marked { mark } else { 0.0 } - if told { taken } else { 0.0 }).max(20.0);
        ui.scope(|ui| {
            ui.set_max_width(room);
            ui.add(egui::Label::new(RichText::new(name).font(FontId::new(18.0, theme::bold())).color(look().strong)).truncate()).on_hover_text(name);
        });
        if !kind.is_empty() && marked {
            ui.label(RichText::new(kind).small().color(look().dim));
        }
        if modified && marked {
            ui.label(RichText::new(t!("● not saved")).small().color(look().accent));
        }
        if told {
            ui.with_layout(Layout::right_to_left(Align::Center), more);
        }
    });
}

/// In lower case and without accents: nobody looks for them.
fn folded(text: &str) -> String {
    text.to_lowercase().chars().map(|c| match c {
        'á' | 'à' => 'a',
        'é' | 'è' => 'e',
        'í' | 'ï' => 'i',
        'ó' | 'ò' => 'o',
        'ú' | 'ü' => 'u',
        c => c,
    }).collect()
}

/// How a test that nobody uses is marked, and what is looked for in the tree to see only those.
const IDLE: &str = n!("unused");
/// The same, for those that failed the last time that they ran.
const FAILED: &str = n!("it failed");

fn matches(text: &str, wanted: &str) -> bool {
    wanted.is_empty() || folded(text).contains(&folded(wanted))
}

/// Boxes that a key goes to.
fn find_box(name: &str) -> egui::Id {
    egui::Id::unique(("find", name.to_string()))
}

impl Studio {
    pub fn new(ctx: &egui::Context, settings: Settings, open: Option<PathBuf>) -> Studio {
        theme::apply(ctx);
        let mut s = Studio {
            adding: None, drop_at: None, palette_search: String::new(), session: Session::new(settings), suites: vec![], chosen: None, test: None, step: None, anchor: None, copied: String::new(),
            objects: Default::default(), in_tree: None, debugging: debug_ui::Debugging::default(), drawers: drawers_ui::Drawers::default(), awaiting: None, removing: None, stored_at: None, going: None, to_values: false, step_columns: None, erasing: None, exporting: None, exported: None, dragging: false, catalog: None, picker: None, running: run_ui::Running::default(), agents: Default::default(), log: None, past: vec![], last: Default::default(), inspecting: inspect_ui::Inspecting::default(), updating: None, taking: None, health: health_ui::Health::default(), finder: None, insides: find_ui::Behind::default(), idle: find_ui::Behind::default(), tagged: Default::default(), usual: find_ui::Behind::default(), defaults: find_ui::Behind::default(), which: None, inside: None, last_opened: None, offer: None, failed_table: None, asking: None, creating: None, converting: None, tabs: tabs_ui::Tabs::default(), menus: menu_ui::Menus::default(), side: declared_ui::Side::Steps, declared_row: 0, variable_uses: None, fresh_name: None, searching: search_ui::Searching::default(), lows: Default::default(), app_uses: None, app_row: 0, regions: regions_ui::Regions::default(), images: images_ui::Images::default(), stored: files_ui::StoredFiles::default(), databases: databases_ui::Databases::default(), scenarios: scenarios_ui::Scenarios::default(), answers: events_ui::Answers::default(), new_header: String::new(), reading: None, drafts: vec![], attention: None, asking_data: None, seeing_rows: None, columns_seen: Default::default(), completing: offers_ui::Completing::default(), disk: disk_ui::Disk::default(), app_opening: None, app_files: HashMap::new(), app_open: apps_ui::Open::default(), app_process: None, app_ask: None, app_stopping: None, updates: updates_ui::Updates::default(), windows_light: false, frames: 0, settings_seen: None, options: None, zoomed: 100, script: None, table: None, moving: None, open_nodes: HashSet::new(), table_name: None,
            folded: HashSet::new(), filter: String::new(), search: String::new(), typing: None, message: None, ask: None,
            save: false, leaving: false, recent: Recent::default(), titled: String::new(), offered: vec![], examples: vec![], follow_tree: false, follow_plan: false, follow: false,
        };
        if let Some(path) = open {
            s.open_file(path);
        }
        s
    }

    /// Something that was wrong before the window was there.
    pub fn complain(&mut self, what: String) {
        self.message = Some((false, what));
    }

    /// The colours chosen or, without any, those of Windows.
    pub(super) fn is_light(&self) -> bool {
        self.recent.light.unwrap_or(self.windows_light)
    }

    /// What is chosen in the window, as its file says it now.
    pub(super) fn read_recent(&mut self) {
        self.recent.read_again();
        // The tests are in Spanish, whatever Windows says.
        if !cfg!(test) && self.recent.speak() {
            // What was found is written in the other language.
            self.health.known = Default::default();
            self.message = None;
        }
    }

    /// What is known from other times. Without a suite, it goes on where it was.
    pub fn remember_from(&mut self, recent: Recent) {
        self.examples = std::env::current_exe().ok().and_then(|e| Some(suite::examples(e.parent()?))).unwrap_or_default();
        // What there is around the last ones, for who begins without any.
        for suite in recent.suites.iter().take(3) {
            for other in suite::siblings(suite) {
                if !self.offered.contains(&other) {
                    self.offered.push(other);
                }
            }
        }
        self.recent = recent;
        match self.session.suite.as_ref().map(|s| s.path.clone()) {
            Some(open) => self.recent.add(&open),
            None => {
                let (suite, tabs, test) = (self.recent.suites.first().cloned(), self.recent.tabs.clone(), self.recent.test.clone());
                if let Some(s) = suite {
                    self.open_suite(&s);
                    if self.session.suite.is_some() {
                        self.reopen(&tabs, test.as_deref());
                    }
                }
            }
        }
    }

    /// The size of everything, that is changed from here and also by the keys of the library.
    fn follow_zoom(&mut self, ctx: &egui::Context) {
        let wanted = self.recent.zoom.unwrap_or(100);
        let now = (ctx.zoom_factor() * 100.0).round() as u32;
        if wanted != self.zoomed {
            // It is seen in the next frame.
            ctx.set_zoom_factor(wanted as f32 / 100.0);
            self.zoomed = wanted;
        } else if now != wanted && (60..=250).contains(&now) {
            (self.recent.zoom, self.zoomed) = (Some(now), now);
            self.recent.save();
        }
    }

    /// Notes the window, to open it the same way.
    fn note_window(&mut self, ctx: &egui::Context) {
        let (size, maximized, minimized) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect.map(|r| [r.width(), r.height()]), v.maximized, v.minimized)
        });
        if minimized == Some(true) {
            return;
        }
        if let Some(m) = maximized {
            self.recent.maximized = m;
            self.recent.size = size.filter(|_| !m).or(self.recent.size);
        }
    }

    fn open_suite(&mut self, path: &Path) {
        if !path.exists() {
            self.message = Some((false, tf!("The suite {} is not in {}: it may have been moved or deleted", name_of(path), path.parent().unwrap_or(path).display())));
            return;
        }
        match self.session.open_suite(path) {
            Ok(()) => {
                self.recent.add(path);
                self.tabs = tabs_ui::Tabs::default();
                self.searching = search_ui::Searching::default();
                self.lows.forget();
                self.forget_known();
                self.suites = suite::siblings(path);
                self.open_nodes.clear();
                self.catalog = None;
                let projects = self.session.suite.as_ref().map_or(&[][..], |s| &s.projects);
                // Only the projects in the tree. In their lists, the groups are open.
                for (p, project) in projects.iter().enumerate() {
                    self.open_nodes.insert(Node::Suite);
                    fn groups(p: usize, items: &[TestItem], at: &[usize], out: &mut HashSet<Node>) {
                        for (i, item) in items.iter().enumerate().filter(|(_, i)| !i.children.is_empty()) {
                            let path = [at, &[i]].concat();
                            groups(p, &item.children, &path, out);
                            out.insert(Node::Item(p, path));
                        }
                    }
                    groups(p, &project.items, &[], &mut self.open_nodes);
                }
                self.drafts.clear();
                (self.chosen, self.test, self.step, self.typing, self.message) = (None, None, None, None, None);
                (self.script, self.table, self.log) = (None, None, None);
                self.note_runs();
                self.choose(Chosen::Suite);
            }
            Err(e) => {
                if !self.offer_to_convert(path) {
                    self.message = Some((false, e));
                }
            }
        }
    }

    /// Opens a suite, asking first when something would be lost.
    fn request(&mut self, next: Next) {
        if self.commit_all() && self.session.modified().is_empty() {
            self.go(next);
        } else {
            self.ask = Some(Ask::Unsaved(next));
        }
    }

    fn go(&mut self, next: Next) {
        match next {
            Next::Close => self.leaving = true,
            Next::Update => self.change_version(),
            Next::CloseSuite => self.close_suite(),
            Next::Open(path) => self.open_suite(&path),
            Next::Project(suite, project) => {
                self.open_suite(&suite);
                self.show_project(&project);
            }
        }
    }

    /// Leaves the window as it is without a suite.
    fn close_suite(&mut self) {
        self.session = Session::new(std::mem::take(&mut self.session.settings));
        self.drafts.clear();
        (self.script, self.table, self.chosen, self.typing, self.catalog) = (None, None, None, None, None);
        self.show(None);
        (self.log, self.past) = (None, vec![]);
        self.open_nodes.clear();
        self.suites.clear();
        self.filter.clear();
        // What was open is still noted, for the next time.
        self.tabs = tabs_ui::Tabs::default();
        self.inspecting = inspect_ui::Inspecting::default();
        self.updating = None;
        self.taking = None;
        self.health = health_ui::Health::default();
        self.forget_known();
        (self.offer, self.failed_table) = (None, None);
        self.searching = search_ui::Searching::default();
        self.lows.forget();
    }

    /// Until nobody is reading the files.
    #[cfg(test)]
    fn quiet(&mut self) {
        self.health.known.wait();
        self.insides.wait();
        self.idle.wait();
        self.usual.wait();
        self.defaults.wait();
    }

    /// What the tags of a project choose, as it is now: they are read again only when something has changed, saved or not.
    fn tagged(&self, project: &suite::Project) -> Rc<Tagged> {
        let mut known = self.tagged.borrow_mut();
        if known.0 != self.session.version {
            *known = (self.session.version, HashMap::new());
        }
        known.1.entry(project.path.clone()).or_insert_with(|| Rc::new(Tagged::new(&self.session, project))).clone()
    }

    /// What was found out of another suite.
    fn forget_known(&mut self) {
        self.health.known = find_ui::Behind::default();
        self.insides = find_ui::Behind::default();
        self.idle = find_ui::Behind::default();
        self.tagged = Default::default();
        self.usual = find_ui::Behind::default();
        self.defaults = find_ui::Behind::default();
        (self.finder, self.which, self.last_opened) = (None, None, None);
    }

    /// Takes what is being typed. A wrong value stays in its box, with the reason, and gives `false`.
    /// It also asks for those that were set aside in the open test: what comes next changes it.
    fn commit(&mut self) -> bool {
        let file = self.test.as_ref().map(|t| t.0.clone());
        self.commit_those(|p| file.as_deref().is_some_and(|f| draft_file(p) == Some(f)))
    }

    /// The same, with those of any test: before saving, running or undoing.
    fn commit_all(&mut self) -> bool {
        self.commit_those(|_| true)
    }

    fn commit_those(&mut self, which: impl Fn(&Place) -> bool) -> bool {
        if !self.commit_script() || !self.commit_images() || !self.apply_object() {
            return false;
        }
        if let Some(mut t) = self.typing.take() {
            if let Err(e) = self.set(&t.place, &t.text) {
                self.said_wrong(&e);
                self.attention = Some(t.place.clone());
                t.error = Some(e);
                self.typing = Some(t);
                return false;
            }
        }
        while let Some(i) = self.drafts.iter().position(|d| which(&d.place)) {
            let mut t = self.drafts.remove(i);
            // The test, or the step, may no longer be there.
            let there = draft_file(&t.place).map(Path::to_path_buf).filter(|f| self.chosen_of_file(f).is_some() && self.session.open_test(f).is_ok());
            if there.is_none() || self.session.field(&t.place).is_none() {
                continue;
            }
            if let Err(e) = self.set(&t.place, &t.text) {
                self.go_to_value(&t.place);
                self.said_wrong(&e);
                t.error = Some(e);
                self.typing = Some(t);
                return false;
            }
        }
        true
    }

    fn said_wrong(&mut self, e: &str) {
        self.message = Some((false, tf!("There is a value that is not valid: {e}. Correct it, or press Esc to leave the one that there was"; e = e)));
    }

    /// Takes what is being typed and, when it is not valid, leaves it apart: it goes on in its box, and nothing else has to wait for it. Not everything
    /// can be left so: a name has to be right.
    fn set_aside(&mut self) -> bool {
        if !self.commit_script() {
            return false;
        }
        let Some(mut t) = self.typing.take() else { return true };
        let Err(e) = self.set(&t.place, &t.text) else { return true };
        let apart = draft_file(&t.place).is_some();
        if !apart {
            self.said_wrong(&e);
        }
        t.error = Some(e);
        if apart { self.drafts.push(t) } else { self.typing = Some(t) }
        apart
    }

    /// Shows the box of a value, ready to be typed in.
    fn go_to_value(&mut self, place: &Place) {
        let Some(chosen) = draft_file(place).and_then(|f| self.chosen_of_file(f)) else { return };
        if self.test.as_ref().map(|t| t.0.as_path()) != draft_file(place) {
            self.choose(chosen);
        }
        match place {
            Place::Step(_, path, _) => {
                self.side = declared_ui::Side::Steps;
                (self.step, self.anchor, self.follow) = (Some(path.clone()), None, true);
                for n in 1..path.len() {
                    self.folded.remove(&path[..n]);
                }
                self.search.clear();
                if self.values_are_folded() {
                    self.drawers.open = Some(Drawer::Values);
                }
            }
            Place::Variable(_, i) => (self.side, self.declared_row) = (declared_ui::Side::Variables, *i),
            Place::Parameter(_, i) => (self.side, self.declared_row) = (declared_ui::Side::Parameters, *i),
            _ => {}
        }
        self.attention = Some(place.clone());
    }

    /// Whether something is half typed.
    fn half_typed(&self) -> bool {
        self.typing.is_some() || !self.drafts.is_empty()
    }

    fn set(&mut self, place: &Place, value: &str) -> Result<(), String> {
        self.message = None;
        if let Place::DeclaredName(file, variable, i) = place {
            let others = self.session.rename_declared(file, *variable, *i, value)?;
            if others > 0 {
                self.message = Some((true, tf!("Name changed also in {}: plans and tests that give it a value", plan_ui::count(others, t!("more file"), t!("more files")))));
            }
            return Ok(());
        }
        if self.session.is_secret(place) {
            // Erased while it was being typed: the one that there was.
            return if value.is_empty() { Ok(()) } else { self.session.set(place, &openguitest_formats::secrets::hide(value)?) };
        }
        self.session.set(place, value)
    }

    fn save_all(&mut self, next: Option<Next>) {
        if !self.commit_all() {
            return;
        }
        match self.session.save_all() {
            Ok(n) => {
                self.message = Some((true, match n {
                    0 => t!("There was nothing to save").into(),
                    1 => t!("Saved").into(),
                    n => tf!("{n} files saved"; n = n),
                }));
                if let Some(next) = next {
                    self.go(next);
                }
            }
            Err(Problem::ChangedOnDisk(file)) => self.ask = Some(Ask::Conflict(file, next)),
            Err(Problem::Other(e)) => self.message = Some((false, tf!("Not saved: {e}"; e = e))),
        }
    }

    fn travel(&mut self, back: bool) {
        self.typing = None;
        // The steps may not be where they were.
        if !self.drafts.is_empty() && !self.commit_all() {
            return;
        }
        let before = self.steps_shown();
        let memory = self.remember();
        let touched = self.session.last_change(!back).to_vec();
        let file = if back { self.session.undo() } else { self.session.redo() };
        self.settle(memory, before, &touched);
        if let Some(f) = file {
            // What changes is what has to be seen.
            self.show_changed(&f);
            let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
            self.message = Some((true, tf!("{} in {name}", if back { t!("Undone") } else { t!("Redone") }; name = name)));
        }
    }

    /// How many steps the test that is being seen has.
    fn steps_shown(&self) -> usize {
        self.test.as_ref().and_then(|(f, _)| self.session.test(f)).map_or(0, |t| t.count())
    }

    /// After something has changed the session from outside of the boxes: what is seen is still there, or something else is seen.
    fn settle(&mut self, memory: lists_ui::Memory, before: usize, touched: &[PathBuf]) {
        let lost = self.chosen.is_some();
        self.recall(memory);
        if lost && self.chosen.is_none() {
            // What was being seen is not there now: it had another name, or did not exist.
            let other = touched.iter().find_map(|f| self.chosen_of_file(f));
            (self.script, self.table) = (None, None);
            match other {
                Some(c) => self.put(c),
                None => self.show(None),
            }
            self.arrive(None);
        }
        self.catalog = None;
        self.reread_script();
        if self.steps_shown() != before {
            // The positions of the folded ones are no longer theirs.
            self.folded.clear();
        }
        self.anchor = None;
        let test = self.test.as_ref().and_then(|(f, _)| self.session.test(f));
        self.step = self.step.take().filter(|p| test.is_some_and(|t| t.step(p).is_some()));
    }

    /// Before losing what has not been saved, when there is something.
    fn ask_to_discard(&mut self) {
        // What is right goes with the others in the list.
        if self.set_aside() || self.half_typed() {
            self.message = None;
        }
        if self.session.modified().is_empty() && !self.half_typed() {
            self.message = Some((true, t!("There are no changes to discard").into()));
        } else {
            self.ask = Some(Ask::Discard);
        }
    }

    /// The whole suite as it is on the disk, showing what was being shown.
    fn discard_all(&mut self) {
        let Some(suite) = self.session.suite.as_ref().map(|s| s.path.clone()) else { return };
        self.typing = None;
        self.drafts.clear();
        (self.script, self.table) = (None, None);
        let done = self.rearrange(|s| {
            s.session.open_suite(&suite)?;
            // One that was only here is no longer there.
            if let Some((f, _)) = s.test.clone() {
                let _ = s.session.open_test(&f);
            }
            Ok(())
        });
        self.forget_known();
        self.after_change();
        self.anchor = None;
        let test = self.test.as_ref().and_then(|(f, _)| self.session.test(f));
        self.step = self.step.take().filter(|p| test.is_some_and(|t| t.step(p).is_some()));
        self.folded.clear();
        let step = self.step.clone();
        self.put(self.chosen.clone().unwrap_or(Chosen::Suite));
        self.arrive(None);
        self.step = step.filter(|_| self.test.is_some());
        self.message = Some(match done {
            Ok(()) => (true, t!("Changes discarded: everything is as in the disk").into()),
            Err(e) => (false, e),
        });
    }

    /// Several files have changed at once: what is on the screen is read again.
    fn after_change(&mut self) {
        self.reread_script();
        self.catalog = None;
        self.variable_uses = None;
    }

    /// Where a test, a script or a table is in the tree.
    fn chosen_of_file(&self, file: &Path) -> Option<Chosen> {
        let id = file_id(file);
        let at = |list: &[suite::Listed]| list.iter().position(|l| file_id(&l.path) == id);
        self.session.suite.iter().flat_map(|s| &s.projects).enumerate().find_map(|(p, x)| {
            at(&x.keywords).map(|i| Chosen::Keyword(p, i)).or_else(|| [ListKind::Scripts, ListKind::Tables].into_iter().find_map(|k| Some(Chosen::Part(p, k, at(x.files(k))?))))
        })
    }

    fn choose(&mut self, chosen: Chosen) {
        if !self.set_aside() {
            return;
        }
        let from = self.leave();
        self.put(chosen);
        self.land();
        self.arrive(from);
    }

    /// Shows something, without its tab.
    fn put(&mut self, chosen: Chosen) {
        self.enter_inspector(&chosen);
        self.follow_tree = true;
        self.script = None;
        self.table = None;
        if let Chosen::Part(p, kind, i) = &chosen {
            let file = self.session.suite.as_ref().and_then(|s| s.projects.get(*p)?.files(*kind).get(*i)).map(|f| f.path.clone());
            let (p, kind) = (*p, *kind);
            self.reveal(&chosen);
            self.chosen = Some(chosen);
            self.show(None);
            if let Some(f) = file {
                if kind == ListKind::Scripts { self.show_script(p, &f) } else { self.show_table(p, &f) }
            }
            return;
        }
        self.follow_plan = true;
        self.reveal(&chosen);
        let Some(suite) = &self.session.suite else { return };
        let target = match &chosen {
            Chosen::Keyword(p, i) => suite.projects[*p].keywords.get(*i).map(|k| (k.path.clone(), *p)),
            _ => None,
        };
        let log = if let Chosen::Log(f) = &chosen { Some(f.clone()) } else { None };
        self.chosen = Some(chosen);
        self.show(target);
        if let Some(f) = log {
            self.put_log(&f);
        }
    }

    /// Opens in the tree, or in the list, what something is in.
    fn reveal(&mut self, chosen: &Chosen) {
        let nodes: Vec<Node> = match chosen {
            Chosen::Suite | Chosen::Live => vec![],
            Chosen::Map(p) => vec![Node::Suite, Node::Project(*p)],
            Chosen::Log(f) => {
                let of = self.past.iter().find(|p| p.folder == *f).and_then(|p| p.of_project());
                [Node::Logs].into_iter().chain(of.map(|p| Node::LogsOf(p.into()))).collect()
            }
            Chosen::Project(_) | Chosen::Extra(..) => vec![Node::Suite],
            Chosen::Item(p, path) => (1..path.len()).map(|n| Node::Item(*p, path[..n].to_vec())).chain([Node::Suite]).collect(),
            Chosen::Keyword(p, i) => {
                let folder = self.session.suite.as_ref().and_then(|s| Some(s.projects.get(*p)?.keywords.get(*i)?.folder.clone())).unwrap_or_default();
                (1..=folder.len()).map(|n| Node::Folder(*p, folder[..n].to_vec())).chain([Node::Suite, Node::Project(*p), Node::Tests(*p)]).collect()
            }
            Chosen::Part(p, kind, _) => [Node::Suite, Node::Project(*p), Node::Parts(*p, *kind)].into_iter().chain((*kind == ListKind::Tables).then_some(Node::Stores(*p))).collect(),
        };
        self.open_nodes.extend(nodes);
        if let Chosen::Extra(p, e) = chosen {
            // Those of `Stores` are inside of it.
            let inside = self.projects().get(*p).and_then(|x| x.extras.get(*e)).is_some_and(|x| plan_ui::in_stores(x.kind));
            self.open_nodes.insert(Node::Project(*p));
            self.open_nodes.extend(inside.then_some(Node::Stores(*p)));
        }
    }

    fn show(&mut self, target: Option<(PathBuf, usize)>) {
        self.side = declared_ui::Side::Steps;
        self.variable_uses = None;
        self.step = None;
        self.anchor = None;
        self.folded.clear();
        self.search.clear();
        self.message = None;
        self.test = None;
        if let Some((path, project)) = target {
            match self.session.open_test(&path) {
                Ok(()) => {
                    self.test = Some((path, project));
                    // To know what is missing.
                    self.catalog();
                }
                Err(e) => self.message = Some((false, e)),
            }
        }
    }

    /// Shows a test by its name in the list, or by the one of its file, and one of its steps by its number.
    pub fn go_to(&mut self, name: &str, step: Option<usize>) {
        fn find(items: &[TestItem], name: &str) -> Option<Vec<usize>> {
            items.iter().enumerate().find_map(|(i, item)| {
                if !item.group && item.name.eq_ignore_ascii_case(name) {
                    return Some(vec![i]);
                }
                find(&item.children, name).map(|rest| [&[i], &rest[..]].concat())
            })
        }
        let projects = || self.session.suite.iter().flat_map(|s| &s.projects).enumerate();
        // `@` is the suite, and `@Name` what a project runs.
        if let Some(project) = name.strip_prefix('@') {
            let (project, part) = project.split_once('/').map_or((project, None), |(p, x)| (p, Some(x)));
            // `@Name/Scenarios/File`.
            if let Some(feature) = part.and_then(|p| p.strip_prefix("Scenarios/")) {
                let p = projects().find(|(_, p)| p.name.eq_ignore_ascii_case(project)).map(|(p, _)| p);
                return if let Some(p) = p { self.see_scenario(p, feature, None) };
            }
            let extra = |p: &Project| p.extras.iter().position(|x| part == Some(plan_ui::extra_name(x.kind).0));
            let map = |p: &Project| part.is_some() && p.maps.last().map(|m| name_of(m)).as_deref() == part;
            let of_map = projects().find(|(_, p)| p.name.eq_ignore_ascii_case(project) && map(p)).map(|(p, _)| Chosen::Map(p));
            let found = if project.is_empty() { Some(Chosen::Suite) } else if of_map.is_some() { of_map } else if part.is_some() { projects().find(|(_, p)| p.name.eq_ignore_ascii_case(project)).and_then(|(i, p)| Some(Chosen::Extra(i, extra(p)?))) } else { projects().find(|(_, p)| p.name.eq_ignore_ascii_case(project)).map(|(p, _)| Chosen::Project(p)) };
            match found {
                Some(c) => self.choose(c),
                None => self.message = Some((false, tf!("The suite does not have the project {project}"; project = project))),
            }
            return;
        }
        // The test, better where it runs; if not, an entry with that name.
        let tests = || projects().filter_map(|(p, x)| Some((p, x, x.keywords.iter().position(|k| k.name.eq_ignore_ascii_case(name))?)));
        let item = tests().find(|(_, x, i)| !x.entries_of(&x.keywords[*i]).is_empty()).or_else(|| tests().next()).map(|(p, _, i)| Chosen::Keyword(p, i));
        let other = || projects().find_map(|(p, project)| {
            let path = find(&project.items, name)?;
            Some(match project.target(project.item(&path)?) {
                Some(Target::Keyword(k)) => Chosen::Keyword(p, project.keywords.iter().position(|x| x.key == k.key)?),
                _ => Chosen::Item(p, path),
            })
        });
        // Also a routine, `Unit.Routine`, and a table.
        let routine = name.split_once('.').and_then(|(u, r)| projects().find(|(_, p)| p.scripts.iter().any(|s| s.name.eq_ignore_ascii_case(u))).map(|(p, _)| (p, u, r)));
        let table = projects().find(|(_, p)| p.tables.iter().any(|t| t.name.eq_ignore_ascii_case(name))).map(|(p, _)| p);
        let Some(chosen) = item.or_else(other) else {
            match (routine, table) {
                (Some((p, u, r)), _) => return self.open_routine(p, u, r),
                (_, Some(p)) => return self.open_table_named(p, name),
                _ => {}
            }
            self.message = Some((false, tf!("The suite has no test called {name}"; name = name)));
            return;
        };
        self.choose(chosen);
        self.step = self.step_rows().into_iter().find(|r| Some(r.number) == step).map(|r| r.path);
        self.follow = self.step.is_some();
    }

    /// Follows a step that calls another test.
    fn open_called(&mut self, project: usize, name: &str) {
        let Some(suite) = &self.session.suite else { return };
        match suite.projects[project].keywords.iter().position(|k| k.name.eq_ignore_ascii_case(name)) {
            Some(i) => {
                self.choose(Chosen::Keyword(project, i));
            }
            None => self.message = Some((false, tf!("The project has no test called {name}"; name = name))),
        }
    }
}

impl Drop for Studio {
    fn drop(&mut self) {
        self.recent.save();
    }
}

fn trouble_color(level: openguitest_studio::health::Level) -> Color32 {
    if level == openguitest_studio::health::Level::Error { look().bad } else { look().warn }
}

impl eframe::App for Studio {
    // This one is called also with the window hidden.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.follow_agents(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.window(ui);
        // The first one is seen when it is finished: with the second one, it is there.
        self.frames += 1;
        match self.frames {
            1 => ui.ctx().request_repaint(),
            2 => crate::splash::close(),
            _ => self.frames = 3,
        }
    }
}

impl Studio {
    fn window(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.keys(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.leaving {
            if !self.commit_all() || !self.session.modified().is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.ask = Some(Ask::Unsaved(Next::Close));
            }
        }
        self.note_window(&ctx);
        self.watch_settings();
        self.follow_disk(&ctx);
        self.follow_updates(&ctx);
        self.follow_export(&ctx);
        self.follow_offers(&ctx);
        self.follow_databases(&ctx);
        self.follow_zoom(&ctx);
        if look().dark == self.is_light() {
            theme::paint(&ctx, self.is_light());
            // Its colours are kept with the text.
            if let Some(v) = &mut self.script {
                v.look();
            }
        }
        self.title(&ctx);
        let margin = |x: i8, y: i8| Frame::new().inner_margin(Margin::symmetric(x, y));
        egui::Panel::top("menus").frame(margin(6, 1).fill(look().back)).show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("top").frame(margin(10, 6).fill(look().panel)).show(ui, |ui| self.top(ui));
        #[cfg(not(test))]
        theme::title_bar();
        self.follow_run(&ctx);
        self.follow_halt();
        self.last.follow(&ctx);
        // What stops is the run, and what has to be seen is where.
        if std::mem::take(&mut self.debugging.comes) {
            for order in [egui::ViewportCommand::Minimized(false), egui::ViewportCommand::Focus] {
                ctx.send_viewport_cmd(order);
            }
        }
        self.follow_program(&ctx);
        if self.session.suite.is_some() && self.health.known.follow(&self.session, &ctx, Session::troubles) {
            ctx.request_repaint();
        }
        if self.session.suite.is_some() && self.idle.follow(&self.session, &ctx, Session::idle_files) {
            ctx.request_repaint();
        }
        let alarm = matches!(self.message, Some((false, _)));
        egui::Panel::bottom("status").frame(margin(12, 3).fill(if alarm { look().alarm } else { look().panel })).show(ui, |ui| self.status_bar(ui));
        let suite = self.session.suite.is_some();
        // Going to a step shows the steps.
        if self.follow {
            self.side = declared_ui::Side::Steps;
        }
        let steps = self.side == declared_ui::Side::Steps;
        // Of the suite there is nothing to say: its table needs the room. The other parts have everything in the middle.
        // Without any step chosen they hardly say anything: in a small window the steps need the room more.
        let idle = self.test.is_some() && self.step.is_none() && ui.available_width() < 1150.0;
        let values = suite && steps && !matches!(self.chosen, Some(Chosen::Suite | Chosen::Extra(..) | Chosen::Log(_) | Chosen::Map(_) | Chosen::Live));
        let (left, right) = self.fit_drawers(ui.available_width(), values, idle);
        if suite {
            self.drawer(ui, Drawer::Projects, left);
        }
        self.low_side(ui);
        if values {
            self.drawer(ui, Drawer::Values, right);
        }
        if suite && (!self.tabs.list.is_empty() || self.can_travel(true)) {
            egui::Panel::top("tabs").frame(margin(2, 0).fill(look().panel)).show(ui, |ui| self.tab_bar(ui));
        }
        if self.session.suite.as_ref().is_some_and(|s| self.session.locked(&s.path)) && !matches!(self.chosen, Some(Chosen::Log(_))) {
            egui::Panel::top("locked").frame(margin(12, 4).fill(look().notice)).show(ui, apps_ui::locked_bar);
        }
        let plan = matches!(self.chosen, Some(Chosen::Suite | Chosen::Project(_) | Chosen::Item(..)));
        if suite && (self.test.is_some() || plan) && self.script.is_none() && self.table.is_none() {
            egui::Panel::bottom("sides").frame(margin(0, 0).fill(look().panel)).show(ui, |ui| self.sides(ui));
        }
        if suite && self.log.is_some() && matches!(self.chosen, Some(Chosen::Log(_))) {
            egui::Panel::bottom("log sides").frame(margin(0, 0).fill(look().panel)).show(ui, |ui| self.log_sides(ui));
        }
        egui::CentralPanel::no_frame().frame(margin(12, 10).fill(look().back)).show(ui, |ui| {
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("tool", "the middle".to_string())), ui.max_rect().expand2(egui::vec2(12.0, 10.0))));
            if suite { self.steps(ui) } else { self.start_page(ui) }
        });
        self.picking(&ctx);
        self.finding(&ctx);
        self.which_suite(&ctx);
        self.convert_window(&ctx);
        self.follow_inspector(&ctx);
        self.spy_window(&ctx);
        self.recording_window(&ctx);
        self.asked(&ctx);
        self.questions(&ctx);
        self.help_window(&ctx);
        self.guide_window(&ctx);
        self.options_window(&ctx);
        self.stop_window(&ctx);
        self.add_events_window(&ctx);
        self.data_window(&ctx);
        self.rows_window(&ctx);
        self.later_window(&ctx);
        self.region_window(&ctx);
        self.image_window(&ctx);
        self.remove_window(&ctx);
        self.erase_window(&ctx);
        self.clean_window(&ctx);
        self.storing_window(&ctx);
        self.children_window(&ctx);
        // At the end, when the box that had the focus has already given its value.
        if std::mem::take(&mut self.save) {
            self.save_all(None);
        }
        if self.leaving {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

// ---- keyboard and top bar -------------------------------------------------------------------

impl Studio {
    /// Whether there is a small window that takes the keyboard.
    fn is_asking(&self) -> bool {
        self.running.later.is_some() || self.seeing_rows.is_some() || self.asking_data.is_some() || self.removing.is_some() || self.objects.is_asking() || self.erasing.is_some() || self.ask.is_some() || self.inspecting.clean || self.app_ask.is_some() || self.regions.is_asking() || self.images.is_asking() || self.answers.is_asking() || self.finder.is_some() || self.which.is_some() || self.picker.is_some() || self.asking.is_some() || self.creating.is_some() || self.converting.is_some() || self.menus.help.is_some() || self.reading.is_some() || self.options.is_some() || self.log.as_ref().is_some_and(|v| v.viewer.is_some())
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.in_tree = None;
        }
        if self.is_asking() {
            return;
        }
        let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        self.save |= pressed(Modifiers::CTRL, Key::S);
        if pressed(Modifiers::CTRL, Key::O) {
            self.choose_suite();
        }
        if pressed(Modifiers::NONE, Key::F2) {
            self.rename_chosen();
        }
        if pressed(Modifiers::NONE, Key::F1) {
            self.menus.help = Some(menu_ui::Help::Keys);
        }
        if pressed(Modifiers::CTRL, Key::Comma) {
            self.open_options(0);
        }
        if self.session.suite.is_some() && pressed(Modifiers::CTRL, Key::B) {
            self.toggle_drawer(Drawer::Projects);
        }
        if pressed(Modifiers::CTRL, Key::P) {
            self.open_finder();
        }
        // The one with Shift first: the other one would take it.
        if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::H) {
            self.open_replace(ctx);
        }
        if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::F) {
            self.open_search(ctx);
        }
        self.halt_keys(ctx, &pressed);
        if pressed(Modifiers::SHIFT, Key::F4) {
            self.next_found(-1);
        } else if pressed(Modifiers::NONE, Key::F4) {
            self.next_found(1);
        }
        if pressed(Modifiers::SHIFT, Key::F8) {
            self.next_error(false);
        } else if pressed(Modifiers::NONE, Key::F8) {
            self.next_error(true);
        }
        if pressed(Modifiers::CTRL, Key::F) {
            self.log_details();
            ctx.memory_mut(|m| m.request_focus(find_box(self.find_name())));
        }
        if self.script.is_some() && pressed(Modifiers::CTRL, Key::G) {
            ctx.memory_mut(|m| m.request_focus(find_box("line")));
        }
        if pressed(Modifiers::CTRL, Key::W) {
            self.close_current_tab();
        }
        // The one with Shift first: the other one would take it.
        if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) || pressed(Modifiers::CTRL, Key::PageUp) {
            self.next_tab(-1);
        } else if pressed(Modifiers::CTRL, Key::Tab) || pressed(Modifiers::CTRL, Key::PageDown) {
            self.next_tab(1);
        }
        let button = |b| ctx.input(|i| i.pointer.button_pressed(b));
        if pressed(Modifiers::CTRL | Modifiers::ALT, Key::ArrowLeft) || button(egui::PointerButton::Extra1) {
            self.go_back(true);
        }
        if pressed(Modifiers::CTRL | Modifiers::ALT, Key::ArrowRight) || button(egui::PointerButton::Extra2) {
            self.go_back(false);
        }
        // As in TestComplete. The ones with more keys first: the others would take them.
        if pressed(Modifiers::CTRL | Modifiers::ALT, Key::F5) {
            self.run_whole(true);
        } else if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::F5) {
            self.run_part_or_say(false);
        } else if pressed(Modifiers::CTRL, Key::F5) {
            self.run_whole(false);
        } else if pressed(Modifiers::CTRL, Key::F10) {
            self.run_part_or_say(true);
        }
        if pressed(Modifiers::SHIFT, Key::F5) {
            self.stop_run();
        } else if pressed(Modifiers::NONE, Key::F5) {
            self.run_target();
        }
        if pressed(Modifiers::NONE, Key::F6) {
            self.next_place(ctx);
        }
        if ctx.memory(|m| m.focused().is_some()) {
            // The box being typed in has its own undo and its own arrows.
            return;
        }
        if pressed(Modifiers::CTRL, Key::Z) {
            self.travel(true);
        }
        if pressed(Modifiers::CTRL, Key::Y) || pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::Z) {
            self.travel(false);
        }
        match self.in_tree.clone().filter(|(_, test, step)| (test, step) == (&self.test, &self.step)) {
            Some((node, ..)) if pressed(Modifiers::NONE, Key::Delete) => self.ask_to_remove(node),
            _ => {}
        }
        self.step_keys(ctx, &pressed);
        if self.tree_keys(&pressed) {
            return;
        }
        let by = i32::from(pressed(Modifiers::NONE, Key::ArrowDown)) - i32::from(pressed(Modifiers::NONE, Key::ArrowUp));
        if by != 0 {
            self.in_tree = None;
            if let Some(v) = self.log.as_mut().filter(|_| matches!(self.chosen, Some(Chosen::Log(_)))) {
                return v.go_along(by as isize);
            }
            let rows = self.step_rows();
            let at = rows.iter().position(|r| Some(&r.path) == self.step.as_ref());
            let to = at.map_or(0, |a| a.saturating_add_signed(by as isize)).min(rows.len().saturating_sub(1));
            if let Some(r) = rows.get(to).filter(|_| self.set_aside()) {
                self.step = Some(r.path.clone());
                self.anchor = None;
                self.follow = true;
            }
        }
    }

    /// The suite in the title of the window, with a mark when there is something to save.
    fn title(&mut self, ctx: &egui::Context) {
        let name = self.session.suite.as_ref().map(|s| format!("{} · ", s.name)).unwrap_or_default();
        let mark = if self.session.modified().is_empty() { "" } else { "● " };
        let title = format!("{mark}{name}{TITLE}");
        if title != self.titled {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.titled = title;
        }
    }

    /// At the bottom: what has just happened and, on the right, where one is.
    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.update_notice(ui);
                self.agent_notice(ui);
                if self.session.suite.as_ref().is_some_and(|s| self.session.locked(&s.path)) {
                    ui.label(RichText::new(t!("Read-only")).small().color(look().warn)).on_hover_text(t!("The file of the suite is marked as read-only in its Windows properties"));
                    ui.label(theme::symbol(icon::LOCK, 12.0, look().warn));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| match &self.message {
                    Some((good, text)) => {
                        let (symbol, shade) = if *good { (icon::DONE, look().good) } else { (icon::ERROR, look().bad) };
                        ui.label(theme::symbol(symbol, 13.0, shade));
                        ui.add(egui::Label::new(RichText::new(text).color(if *good { look().text } else { look().strong })).truncate()).on_hover_text(text);
                    }
                    None => {
                        let file = self.other_file().or(self.test.as_ref().map(|t| t.0.clone())).or(self.session.suite.as_ref().map(|s| s.path.clone()));
                        ui.add(egui::Label::new(RichText::new(file.map_or(String::new(), |f| f.display().to_string())).small().color(look().faint)).truncate());
                    }
                });
            });
        });
    }

    /// File of what is chosen, when it is not a test.
    fn other_file(&self) -> Option<PathBuf> {
        let suite = self.session.suite.as_ref()?;
        match self.chosen.as_ref()? {
            Chosen::Suite | Chosen::Keyword(..) | Chosen::Live => None,
            Chosen::Map(p) => suite.projects.get(*p)?.maps.last().cloned(),
            Chosen::Log(folder) => Some(folder.clone()),
            Chosen::Project(p) | Chosen::Item(p, _) => suite.projects.get(*p).map(|p| p.path.clone()),
            Chosen::Part(p, kind, i) => suite.projects.get(*p)?.files(*kind).get(*i).map(|f| f.path.clone()),
            Chosen::Extra(..) if self.feature_seen().is_some() => self.feature_seen(),
            Chosen::Extra(p, e) => suite.projects.get(*p)?.extras.get(*e).map(|e| e.path.clone()),
        }
    }

    /// Without a suite: the last ones, and those that the program runs.
    fn start_page(&mut self, ui: &mut Ui) {
        const WIDTH: f32 = 560.0;
        let mut open = None;
        let side = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
        ui.add_space((ui.available_height() * 0.12).min(90.0));
        ui.horizontal_top(|ui| {
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(WIDTH.min(ui.available_width()));
                ui.label(RichText::new("OpenGUITest Studio").font(FontId::new(28.0, theme::bold())).color(look().strong));
                ui.label(RichText::new(t!("TestComplete suites, without TestComplete")).color(look().dim));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::main_button(icon::OPEN, t!("Open a suite or a project…"))).clicked() {
                        self.choose_suite();
                    }
                    if ui.add(theme::button(icon::SUITE, t!("New suite…"))).clicked() {
                        self.ask_for_new_suite();
                    }
                });
                // Next to what can be done about it, and not only at the bottom.
                if let Some((false, why)) = &self.message {
                    ui.add_space(10.0);
                    Frame::new().fill(look().alarm).corner_radius(6.0).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(RichText::new(why).color(look().text)).wrap());
                    });
                }
                ui.add_space(18.0);
                ScrollArea::vertical().id_salt("start").auto_shrink(false).show(ui, |ui| {
                    let known: HashSet<PathBuf> = self.recent.suites.iter().map(|s| file_id(s)).collect();
                    let is_example = |s: &PathBuf| self.examples.iter().any(|e| file_id(e) == file_id(s));
                    let others: Vec<PathBuf> = self.offered.iter().filter(|s| !known.contains(&file_id(s)) && !is_example(s)).cloned().collect();
                    let examples: Vec<PathBuf> = self.examples.iter().filter(|s| !known.contains(&file_id(s))).cloned().collect();
                    for (title, list) in [(t!("Recent"), &self.recent.suites), (t!("Near the recent ones"), &others), (t!("Examples"), &examples)] {
                        if list.is_empty() {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(title).font(FontId::new(14.0, theme::bold())).color(look().text));
                        });
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for s in list {
                                let mut line = Line::default();
                                line.plain(&name_of(s), look().strong);
                                {
                                    line.small(&format!("   {}", s.parent().unwrap_or(s).display()), look().faint);
                                }
                                if theme::row(ui, Row::flat(icon::TEST, look().accent, line)).response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    open = Some(s.clone());
                                }
                            }
                        });
                        ui.add_space(14.0);
                    }
                });
            });
        });
        if let Some(path) = open {
            self.open_file(path);
        }
    }
}

// ---- suite ----------------------------------------------------------------------------------

struct TreeRow {
    node: Node,
    depth: usize,
    fold: Option<bool>,
    line: Line,
    mark: Color32,
    icon: &'static str,
    hint: String,
    check: Option<bool>,
    /// In a table: another box, and the other columns.
    second: Option<bool>,
    cells: Vec<(f32, Line)>,
    /// Said at the end of the row.
    right: String,
    /// Its colour, when it is not the usual one.
    tag: Option<Color32>,
}

impl Studio {
    fn tree(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let locked = self.session.suite.as_ref().is_some_and(|s| self.session.locked(&s.path));
            let width = (ui.available_width() - if locked { 0.0 } else { 98.0 }).max(120.0);
            ui.add(TextEdit::singleline(&mut self.filter).id(find_box("tree")).hint_text(t!("Search for a test, script or table")).desired_width(width));
            if !locked {
                self.list_menu(ui);
            }
        });
        ui.add_space(4.0);
        let rows = self.tree_rows();
        if rows.is_empty() {
            ui.label(RichText::new(t!("No test is called that")).color(look().dim));
        }
        let (mut fold, mut choose, mut fix) = (None, None, false);
        let mut clicked = None;
        let mut action = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        let cursor = self.tree_cursor();
        let at = rows.iter().position(|r| cursor.as_ref().map_or_else(|| self.is_chosen(&r.node), |c| *c == r.node)).filter(|_| self.follow_tree);
        self.follow_tree = false;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            if let Some(at) = at {
                theme::show_row(ui, at, range.start);
            }
            for r in rows.into_iter().skip(range.start).take(range.len()) {
                let selected = self.is_chosen(&r.node);
                let node = r.node.clone();
                let done = theme::row(ui, Row { depth: r.depth, fold: r.fold, selected, mark: r.mark, icon: r.icon, line: r.line, right: r.right, tag: r.tag, buttons: self.buttons_of(&node), ..Default::default() });
                done.response.context_menu(|ui| action = action.take().or(self.node_menu(ui, &node)));
                if cursor.as_ref() == Some(&node) {
                    theme::keyboard_at(ui, done.response.rect);
                }
                let button = self.row_buttons(ui, &node, done.response.rect);
                if let Some(change) = button {
                    action = Some((node, change));
                } else if self.new_button(ui, &node, done.response.rect) {
                    action = Some((node, lists_ui::Change::New));
                } else if done.fold_clicked {
                    fold = Some(r.node);
                } else if done.response.clicked() {
                    fix |= done.response.double_clicked();
                    clicked = Some(r.node.clone());
                    match r.node {
                        // They have nothing to show in the middle.
                        Node::Tests(_) | Node::Folder(..) | Node::Parts(..) | Node::Stores(_) | Node::Logs | Node::LogsOf(_) => fold = Some(r.node),
                        n => choose = Some(n),
                    }
                }
                let hint = done.hint(r.hint);
                if !hint.is_empty() {
                    done.response.on_hover_text_at_pointer(hint);
                }
            }
        });
        if let Some(n) = fold {
            self.turn_fold(n);
        }
        if let Some(n) = choose {
            self.choose_node(&n, fix);
        }
        if let Some(n) = clicked {
            self.in_tree = Some((n, self.test.clone(), self.step.clone()));
        }
        if let Some((node, a)) = action.filter(|a| self.ready_for(&a.1)) {
            self.change_list(&node, a);
        }
    }

    /// Shows what a row of the tree has.
    fn choose_node(&mut self, node: &Node, fix: bool) {
        let chosen = match node {
            Node::Suite => Chosen::Suite,
            Node::Project(p) => Chosen::Project(*p),
            Node::Item(p, path) => Chosen::Item(*p, path.clone()),
            Node::Keyword(p, i) => Chosen::Keyword(*p, *i),
            Node::Part(p, k, i) => Chosen::Part(*p, *k, *i),
            Node::Extra(p, e) | Node::Stored(p, e, _) => Chosen::Extra(*p, *e),
            Node::Log(f) => Chosen::Log(f.clone()),
            Node::Map(p) => Chosen::Map(*p),
            Node::Live => Chosen::Live,
            Node::Tests(_) | Node::Folder(..) | Node::Parts(..) | Node::Stores(_) | Node::Logs | Node::LogsOf(_) => return,
        };
        if let Node::Stored(p, e, i) = node && self.are_scenarios(*p, *e) {
            self.see_stored(*p, *e, *i);
            if fix {
                self.fix_tab();
            }
            return;
        }
        self.choose(chosen);
        self.stored_at = None;
        if let Node::Stored(p, e, i) = node && matches!(self.chosen, Some(Chosen::Extra(q, f)) if (q, f) == (*p, *e)) {
            self.see_stored(*p, *e, *i);
        }
        if fix {
            self.fix_tab();
        }
    }

    /// Where the keyboard is in the tree, when it is there: after clicking in it, or with F6.
    fn tree_cursor(&self) -> Option<Node> {
        self.in_tree.as_ref().filter(|(_, test, step)| (test, step) == (&self.test, &self.step)).map(|t| t.0.clone())
    }

    fn put_cursor(&mut self, node: Node) {
        self.in_tree = Some((node, self.test.clone(), self.step.clone()));
        self.follow_tree = true;
    }

    /// The arrows and Enter in the tree. Whether the keyboard is there: then they do nothing else.
    fn tree_keys(&mut self, pressed: &impl Fn(Modifiers, Key) -> bool) -> bool {
        let Some(now) = self.tree_cursor().filter(|_| !self.recent.no_projects) else { return false };
        let down = |k: Key| pressed(Modifiers::NONE, k);
        let (by, left, right, enter) = (i32::from(down(Key::ArrowDown)) - i32::from(down(Key::ArrowUp)), down(Key::ArrowLeft), down(Key::ArrowRight), down(Key::Enter));
        if by == 0 && !left && !right && !enter {
            return true;
        }
        let rows = self.tree_rows();
        let Some(at) = rows.iter().position(|r| r.node == now).or_else(|| rows.iter().position(|r| self.is_chosen(&r.node))) else { return true };
        let row = &rows[at];
        let to = match row.fold {
            _ if by != 0 => Some(at.saturating_add_signed(by as isize).min(rows.len() - 1)),
            Some(open) if left && open || right && !open => {
                let node = row.node.clone();
                self.turn_fold(node.clone());
                self.put_cursor(node);
                return true;
            }
            // Out of what has it.
            _ if left => rows[..at].iter().rposition(|r| r.depth < row.depth),
            Some(_) if right => (at + 1 < rows.len()).then_some(at + 1),
            _ => None,
        };
        if let Some(to) = to {
            let node = rows[to].node.clone();
            self.put_cursor(node);
        } else if enter {
            let node = row.node.clone();
            match node {
                Node::Tests(_) | Node::Folder(..) | Node::Parts(..) | Node::Stores(_) | Node::Logs | Node::LogsOf(_) => self.turn_fold(node.clone()),
                _ => self.choose_node(&node, false),
            }
            self.put_cursor(node);
        }
        true
    }

    /// From the tree to the middle, from there to the values, and back.
    fn next_place(&mut self, ctx: &egui::Context) {
        if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        } else if self.tree_cursor().is_some() {
            self.in_tree = None;
            if let Some(v) = &self.script {
                let id = egui::Id::unique(("script", &v.file));
                ctx.memory_mut(|m| m.request_focus(id));
            }
            if self.test.is_some() && self.step.is_none() {
                self.step = self.step_rows().first().map(|r| r.path.clone());
                self.follow = true;
            }
            return;
        } else if self.test.is_some() && self.step.is_some() && !self.values_are_folded() {
            self.to_values = true;
            return;
        }
        let rows = self.tree_rows();
        if let Some(r) = rows.iter().find(|r| self.is_chosen(&r.node)).or(rows.first()) {
            let node = r.node.clone();
            self.put_cursor(node);
        }
    }

    fn turn_fold(&mut self, n: Node) {
        if !self.open_nodes.remove(&n) {
            if n == Node::Logs {
                self.note_runs();
                // The last run, at a glance.
                let last = self.past.first().and_then(|p| p.of_project()).map(|p| Node::LogsOf(p.into()));
                self.open_nodes.extend(last);
            }
            self.open_nodes.insert(n);
        }
    }

    fn is_chosen(&self, node: &Node) -> bool {
        match (node, &self.chosen) {
            (Node::Suite, Some(Chosen::Suite)) => true,
            (Node::Project(p), Some(Chosen::Project(q) | Chosen::Item(q, _))) => p == q,
            (Node::Item(p, a), Some(Chosen::Item(q, b))) => p == q && a == b,
            (Node::Keyword(p, i), Some(Chosen::Keyword(q, j))) => p == q && i == j,
            (Node::Part(p, k, i), Some(Chosen::Part(q, l, j))) => p == q && k == l && i == j,
            (Node::Extra(p, e), Some(Chosen::Extra(q, f))) => p == q && e == f && self.stored_at.is_none_or(|s| (s.0, s.1) != (*p, *e)),
            (Node::Stored(p, e, i), Some(Chosen::Extra(q, f))) => p == q && e == f && self.stored_at == Some((*p, *e, *i)),
            (Node::Log(a), Some(Chosen::Log(b))) => a == b,
            (Node::Map(p), Some(Chosen::Map(q))) => p == q,
            _ => false,
        }
    }

    fn tree_rows(&self) -> Vec<TreeRow> {
        let Some(suite) = &self.session.suite else { return vec![] };
        let wanted = self.filter.trim().to_lowercase();
        let looking = !wanted.is_empty();
        let mut out = Vec::new();
        let mut line = Line::default();
        line.strong(&suite.name, look().strong);
        if self.session.is_modified(&suite.path) {
            line.strong("  ●", look().accent);
        }
        let open = looking || self.open_nodes.contains(&Node::Suite);
        let logs = if looking { vec![] } else { self.log_rows(suite) };
        out.push(TreeRow { node: Node::Suite, depth: 0, fold: Some(open), line, mark: look().accent, icon: icon::SUITE, hint: suite.path.display().to_string(), check: None, second: None, cells: vec![], right: String::new(), tag: None });
        if !open {
            out.extend(logs);
            return out;
        }
        for (p, project) in suite.projects.iter().enumerate() {
            // With the name of the project, it is seen as without looking for anything.
            let whole = matches(&project.name, &wanted);
            let open = (looking && !whole) || self.open_nodes.contains(&Node::Project(p));
            let inside = if open { self.project_rows(p, project, if whole { "" } else { &wanted }) } else { vec![] };
            if !whole && inside.is_empty() {
                continue;
            }
            let mut line = Line::default();
            line.strong(&project.name, if project.enabled { look().strong } else { look().dim });
            if self.session.is_modified(&project.path) {
                line.strong("  ●", look().accent);
            }
            let bad = !project.problems.is_empty();
            out.push(TreeRow {
                icon: icon::PROJECT, node: Node::Project(p), depth: 1, fold: Some(open), line, mark: if bad { look().bad } else if project.enabled { look().warn } else { look().off },
                hint: if bad { project.problems.join("\n") } else if project.enabled { project.path.display().to_string() } else { tf!("It does not run with the suite\n{}", project.path.display()) },
                check: None, second: None, cells: vec![], right: String::new(), tag: None,
            });
            out.extend(inside);
        }
        out.extend(logs);
        out
    }

    /// The runs: those of each project and, after them, those of the suite, from the oldest one.
    fn log_rows(&self, suite: &suite::Suite) -> Vec<TreeRow> {
        let row = |node, depth, fold, line, mark, icon, hint: &str, right| TreeRow { node, depth, fold, line, mark, icon, hint: hint.into(), check: None, second: None, cells: vec![], right, tag: None };
        let open = self.open_nodes.contains(&Node::Logs);
        let mut line = Line::default();
        line.strong(t!("Logs of the suite"), look().strong);
        let mut out = vec![row(Node::Logs, 0, Some(open), line, look().accent, icon::REPORT, t!("Runs of this suite and of its projects"), if self.past.is_empty() { String::new() } else { self.past.len().to_string() })];
        if !open {
            return out;
        }
        let run = |p: &openguitest_studio::log::Past, depth| {
            let mut line = Line::default();
            // Those of a project are below its name, that would leave no place for the date.
            // Without the century and the seconds, what ran has room; the hint has all of it.
            let when = p.when();
            let when = if when.len() == 19 { format!("{}{}", &when[..6], &when[8..16]) } else { when };
            line.plain(&if depth > 1 { when } else { format!("{} {when}", p.suite) }, look().text);
            // What ran: a date alone does not say which one it is.
            let ran = match &p.only {
                Some(name) => name.rsplit(" / ").next().unwrap_or(name).to_string(),
                None if p.failed > 0 => tf!("{}, {} with errors", plan_ui::count(p.tests, "test", "tests"), p.failed),
                None => plan_ui::count(p.tests, "test", "tests"),
            };
            line.small(&format!("   {ran}"), look().dim);
            let (symbol, mark) = [(icon::WELL, look().good), (icon::WARNED, look().alert), (icon::BADLY, look().bad)][usize::from(p.status.min(2))];
            let hint = tf!("{} {}\n{}, {} with errors\n{}", p.of_project().unwrap_or(&p.suite), p.when(), plan_ui::count(p.tests, "test", "tests"), p.failed, p.folder.display());
            row(Node::Log(p.folder.clone()), depth, None, line, mark, symbol, &hint, String::new())
        };
        // Those that are no longer in the suite too.
        let mut names: Vec<&str> = suite.projects.iter().map(|p| p.name.as_str()).collect();
        for p in self.past.iter().filter_map(|p| p.of_project()) {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(p)) {
                names.push(p);
            }
        }
        names.sort_by_key(|n| folded(n));
        for name in names {
            let runs: Vec<_> = self.past.iter().rev().filter(|p| p.of_project().is_some_and(|o| o.eq_ignore_ascii_case(name))).collect();
            let node = Node::LogsOf(name.into());
            let open = self.open_nodes.contains(&node);
            let mut line = Line::default();
            line.plain(&tf!("Logs of {name}"; name = name), if runs.is_empty() { look().faint } else { look().text });
            let some = !runs.is_empty();
            out.push(row(node, 1, some.then_some(open), line, if some { look().accent } else { look().off }, icon::REPORT, &tf!("Runs of {name}"; name = name), if some { runs.len().to_string() } else { String::new() }));
            out.extend(runs.into_iter().filter(|_| open).map(|p| run(p, 2)));
        }
        out.extend(self.past.iter().rev().filter(|p| p.of_project().is_none()).map(|p| run(p, 1)));
        out
    }

    /// The parts of a project, with the names of TestComplete. Looking for something, only what matches.
    fn project_rows(&self, p: usize, project: &Project, wanted: &str) -> Vec<TreeRow> {
        let looking = !wanted.is_empty();
        let mut out = Vec::new();
        let is_open = |n: &Node| looking || self.open_nodes.contains(n);
        let folder = |node: Node, depth: usize, name: &str, n: usize, hint: &str| {
            let mut line = Line::default();
            line.plain(name, look().text);
            if n > 0 {
                line.small(&format!("   {n}"), look().faint);
            }
            TreeRow { fold: Some(is_open(&node)), node, depth, line, mark: look().dim, icon: icon::FOLDER, hint: hint.into(), check: None, second: None, cells: vec![], right: String::new(), tag: None }
        };
        let leaf = |node: Node, depth: usize, name: &str, path: &Path, symbol: &'static str, mark: Color32| {
            let mut line = Line::default();
            line.plain(name, look().text);
            if self.session.is_modified(path) {
                line.strong("  ●", look().accent);
            }
            TreeRow { node, depth, fold: None, line, mark, icon: symbol, hint: path.display().to_string(), check: None, second: None, cells: vec![], right: String::new(), tag: None }
        };
        // Keyword tests: which ones run, with the names that they have in the list, and which ones only help.
        let mut runs: HashMap<String, (Vec<String>, bool)> = HashMap::new();
        project.each_item(&mut |_, item, on| {
            if let Some(Target::Keyword(k)) = project.target(item) {
                let r = runs.entry(k.key.clone()).or_default();
                r.0.push(item.name.clone());
                r.1 |= on;
            }
        });
        // The worst that each file has.
        let wrong: HashMap<&PathBuf, openguitest_studio::health::Level> = self.health.known.value.iter().filter(|s| s.project == p).filter_map(|s| Some((&s.file, s.troubles.iter().map(|t| t.level).min()?))).collect();
        let sick = |r: &mut TreeRow, l: &suite::Listed| {
            let Some(level) = wrong.get(&l.path) else { return };
            r.mark = trouble_color(*level);
            r.icon = icon::WARNING;
            let said = if *level == openguitest_studio::health::Level::Error {
                r.right = t!("with errors").into();
                r.tag = Some(look().bad);
                t!("It has something that will not work: it is in red when it is opened, and in the problems")
            } else {
                t!("It has something that may not work: it is in amber when it is opened, and in the problems")
            };
            r.hint = format!("{said}\n{}", r.hint);
        };
        let idle = |k: &suite::Listed| self.idle.value.contains(&(p, file_id(&k.path)));
        // Looking for this, those that nobody uses.
        let only_idle = folded(wanted) == folded(t!(IDLE));
        // `@smoke`: those that have that tag, and the scripts with a routine that has it.
        let tagged = wanted.trim().strip_prefix('@').filter(|t| !t.is_empty()).map(|_| self.tagged(project).with(wanted.trim()).unwrap_or_default());
        let has_tag = |name: &str| tagged.as_ref().is_some_and(|all| all.iter().any(|t| t == name || t.split_once('.').is_some_and(|(unit, _)| unit == name)));
        // How each one went the last time; and looking for this, those that failed.
        let last = |k: &suite::Listed| self.last.value.get(&(project.name.to_lowercase(), k.name.to_lowercase())).copied();
        let only_failed = folded(wanted) == folded(t!(FAILED));
        let fits = |k: &suite::Listed| only_failed && last(k).is_some_and(|l| l.0 == 2) || has_tag(&k.name) || only_idle && idle(k) || matches(&k.name, wanted) || runs.get(&k.key).is_some_and(|r| r.0.iter().any(|n| matches(n, wanted)));
        let mut tests: Vec<usize> = (0..project.keywords.len()).filter(|&i| fits(&project.keywords[i])).collect();
        if self.recent.by_name {
            tests.sort_by_key(|&i| folded(&project.keywords[i].name));
        }
        if !tests.is_empty() || !looking && project.list(ListKind::Keywords).is_some() {
            let node = Node::Tests(p);
            let open = is_open(&node);
            out.push(folder(node, 2, "KeywordTests", tests.len(), ""));
            let test = |i: usize, depth: usize| {
                let k = &project.keywords[i];
                let run = runs.get(&k.key);
                let mut r = leaf(Node::Keyword(p, i), depth, &k.name, &k.path, icon::TEST, if run.is_some_and(|r| r.1) { look().accent } else { look().off });
                let (said, hint) = match run {
                    None if idle(k) => {
                        r.mark = look().warn;
                        r.line.shade(look().warn);
                        r.tag = Some(look().warn);
                        (t!(IDLE), self.idle_said(k, &project.name))
                    }
                    None => (t!("auxiliary"), t!("It is not in the plan of the project: other tests call it").to_string()),
                    Some((names, false)) => {
                        r.line.shade(look().faint);
                        (t!("disabled"), tf!("In the plan, disabled: {}", names.join(", ")))
                    }
                    Some((names, true)) => {
                        ("test", tf!("In the plan: {}", names.join(", ")))
                    }
                };
                r.right = said.into();
                r.hint = format!("{hint}\n{}", r.hint);
                if let Some((worst, when)) = last(k) {
                    // One that has changed since then may be right now.
                    let changed = self.session.is_modified(&k.path) || k.path.metadata().and_then(|m| m.modified()).is_ok_and(|m| m > when);
                    if worst == 2 {
                        r.right = t!(FAILED).into();
                        r.tag = Some(if changed { look().dim } else { look().bad });
                    }
                    let went = [t!("Last run: it went well, {}"), t!("Last run: with warnings, {}"), t!("Last run: it failed, {}")][usize::from(worst.min(2))].replace("{}", &openguitest_studio::log::date(when));
                    r.hint = format!("{went}{}\n{}", if changed { t!(". It has changed since then") } else { "" }, r.hint);
                }
                sick(&mut r, k);
                r
            };
            // As they are in the file: a folder, where its first test is.
            fn inside(project: &Project, tests: &[usize], at: &[String], depth: usize, open: &dyn Fn(&[String]) -> bool, folder: &dyn Fn(&[String], usize, usize) -> TreeRow, test: &dyn Fn(usize, usize) -> TreeRow, out: &mut Vec<TreeRow>) {
                let mut seen: Vec<&String> = Vec::new();
                for &i in tests.iter().filter(|&&i| project.keywords[i].folder.starts_with(at)) {
                    match project.keywords[i].folder.get(at.len()) {
                        None => out.push(test(i, depth)),
                        Some(f) if !seen.contains(&f) => {
                            seen.push(f);
                            let path = [at, std::slice::from_ref(f)].concat();
                            out.push(folder(&path, depth, tests.iter().filter(|&&i| project.keywords[i].folder.starts_with(&path)).count()));
                            if open(&path) {
                                inside(project, tests, &path, depth + 1, open, folder, test, out);
                            }
                        }
                        Some(_) => {}
                    }
                }
            }
            if open {
                let opened = |f: &[String]| is_open(&Node::Folder(p, f.to_vec()));
                let row = |f: &[String], depth: usize, n: usize| folder(Node::Folder(p, f.to_vec()), depth, f.last().map_or("", |f| f), n, "");
                inside(project, &tests, &[], 3, &opened, &row, &test, &mut out);
            }
        }
        for map in &project.maps {
            let name = name_of(map);
            if matches(&name, wanted) {
                out.push(TreeRow { hint: tf!("Name mapping\n{}", map.display()), ..leaf(Node::Map(p), 2, &name, map, icon::CONTROL, look().accent) });
            }
        }
        let found = |kind: ListKind| -> Vec<usize> {
            let files = project.files(kind);
            let mut out: Vec<usize> = (0..files.len()).filter(|&i| matches(&files[i].name, wanted) || only_idle && idle(&files[i]) || kind == ListKind::Scripts && has_tag(&files[i].name)).collect();
            if self.recent.by_name {
                out.sort_by_key(|&i| folded(&files[i].name));
            }
            out
        };
        let list = |kind: ListKind, name: &str, depth: usize, symbol: &'static str, mark: Color32, out: &mut Vec<TreeRow>| {
            let files = found(kind);
            if files.is_empty() {
                return;
            }
            let node = Node::Parts(p, kind);
            let open = is_open(&node);
            out.push(folder(node, depth, name, files.len(), ""));
            for i in files.into_iter().filter(|_| open) {
                let f = &project.files(kind)[i];
                let mut r = leaf(Node::Part(p, kind, i), depth + 1, &f.name, &f.path, symbol, mark);
                if idle(f) {
                    r.mark = look().warn;
                    r.line.shade(look().warn);
                    r.tag = Some(look().warn);
                    r.right = t!(IDLE).into();
                    r.hint = format!("{}\n{}", self.part_idle_said(f, &project.name), r.hint);
                }
                sick(&mut r, f);
                out.push(r);
            }
        };
        list(ListKind::Scripts, "Script", 2, icon::CODE, look().violet, &mut out);
        let extra = |stores: bool, depth: usize, out: &mut Vec<TreeRow>| {
            for (e, x) in project.extras.iter().enumerate().filter(|(_, x)| plan_ui::in_stores(x.kind) == stores) {
                let (name, symbol) = plan_ui::extra_name(x.kind);
                let entry = x.entries.iter().any(|n| matches(&n.name, wanted));
                if entry || matches(name, wanted) {
                    let mut r = leaf(Node::Extra(p, e), depth, name, &x.path, symbol, look().dim);
                    r.line.small(&format!("   {}", x.entries.len()), look().faint);
                    r.hint = x.entries.iter().map(|n| n.name.as_str()).take(20).collect::<Vec<_>>().join("\n");
                    if let Some(level) = wrong.get(&x.path) {
                        (r.mark, r.icon, r.right, r.tag) = (trouble_color(*level), icon::WARNING, match x.kind { suite::ExtraKind::Events => t!("answers are missing"), suite::ExtraKind::Scenarios => t!("something is missing"), _ => t!("files are missing") }.into(), Some(trouble_color(*level)));
                    }
                    // Each one below, as TestComplete does with those of XML.
                    let all: Vec<usize> = (0..x.entries.len()).filter(|&i| (stores || matches!(x.kind, suite::ExtraKind::Scenarios | suite::ExtraKind::Images)) && (matches(name, wanted) || matches(&x.entries[i].name, wanted))).collect();
                    let open = !all.is_empty() && is_open(&r.node);
                    r.fold = (!all.is_empty()).then_some(open);
                    out.push(r);
                    for i in all.into_iter().filter(|_| open) {
                        let entry = &x.entries[i];
                        let file = entry.file.clone().unwrap_or_default();
                        out.push(leaf(Node::Stored(p, e, i), depth + 1, &entry.name, &file, symbol, look().dim));
                    }
                }
            }
        };
        let mut stores = Vec::new();
        list(ListKind::Tables, "Tables", 3, icon::TABLE, look().good, &mut stores);
        extra(true, 3, &mut stores);
        if !stores.is_empty() {
            let node = Node::Stores(p);
            let open = is_open(&node);
            out.push(folder(node, 2, "Stores", 0, t!("Tables, pictures and files to compare with")));
            out.extend(stores.into_iter().filter(|_| open));
        }
        extra(false, 2, &mut out);
        out
    }

    /// Entries of the list of a project; the ones in a group that does not run, dimmed.
    fn item_rows(&self, p: usize, project: &Project, items: &[TestItem], at: &[usize], above: bool, starts: &[f32], out: &mut Vec<TreeRow>) {
        for (i, item) in items.iter().enumerate() {
            let path = [at, &[i]].concat();
            let on = above && item.is_enabled();
            let target = project.target(item);
            let mut line = Line::default();
            if item.group { line.strong(&item.name, if on { look().strong } else { look().off }) } else { line.plain(&item.name, if on { look().text } else { look().off }) };
            // What it runs, as TestComplete writes it: where it is, when there is room to say it, and its name.
            let mut entity = Line::default();
            let room = starts.get(1).zip(starts.first()).is_some_and(|(b, a)| b - a > 260.0);
            let mut runs = |kind: &str, name: &str| {
                entity.small(if room { kind } else { "" }, look().faint).plain(name, if on { look().text } else { look().off });
            };
            let (mark, symbol, hint) = match &target {
                Some(Target::Keyword(k)) => {
                    if self.session.is_modified(&k.path) {
                        line.strong("  ●", look().accent);
                    }
                    runs("KeywordTests - ", &k.name);
                    (look().accent, icon::TEST, k.path.display().to_string())
                }
                Some(Target::Routine(s, routine)) => {
                    runs("Script - ", &format!("{}.{}", s.name, routine.trim_start_matches(['\\', '.'])));
                    (look().violet, icon::CODE, t!("Runs a script routine").into())
                }
                Some(Target::Scenarios(feature, one)) => {
                    runs("Scenarios - ", &format!("{feature} - {}", one.unwrap_or("[All Scenarios]")));
                    (look().good, icon::LIST, t!("Runs scenarios written in Gherkin").into())
                }
                Some(Target::Tags(tag)) => {
                    runs("Tags - ", if tag.is_empty() { item.tags().unwrap_or("…") } else { tag });
                    let all = item.tags().and_then(|t| self.tagged(project).with(t).ok()).unwrap_or_default();
                    (look().good, icon::TAG, tf!("Runs all the tests with those tags:\n{}", all.join("\n")))
                }
                None if item.group || item.moniker.is_empty() => (look().dim, icon::FOLDER, String::new()),
                None => {
                    entity.plain(t!("not found"), look().bad);
                    (look().bad, icon::ERROR, t!("The test that it runs was not found").into())
                }
            };
            let hint = match item.parameters.len() {
                0 => hint,
                _ => format!("{hint}\n\n{}", item.parameters.iter().map(|f| format!("{} = {}", f.name, f.shown())).collect::<Vec<_>>().join("\n")),
            };
            // What is not usual is said: otherwise it would not be known why it runs several times, or why the others do not run.
            if item.count > 1 {
                line.strong(&format!("  ×{}", item.count), if on { look().warn } else { look().off });
            }
            if let Some((_, what)) = item.failing.as_ref().filter(|_| item.on_error.is_some()).and_then(|f| f.choices.iter().find(|c| c.0 == f.value)) {
                line.small(&format!("  {what}"), if on { look().warn } else { look().off });
            }
            let hint = match item.description.trim() {
                "" => hint,
                text => format!("{text}\n\n{hint}"),
            };
            let mut given = Line::default();
            for (i, f) in item.parameters.iter().enumerate() {
                given.small(&format!("{}{} = ", if i > 0 { ";  " } else { "" }, f.name), look().faint);
                // What somebody has chosen stands out from what the test has by itself.
                let own = if let Some(Target::Keyword(k)) = &target { self.default_of(&k.path, &f.name).is_none_or(|d| !is_default(f, &d)) } else { true };
                if f.format == Format::Variable { given.plain(&f.shown(), if on { look().violet } else { look().off }) } else if own { given.strong(&f.shown(), if on { look().strong } else { look().off }) } else { given.plain(&f.shown(), if on { look().dim } else { look().off }) };
            }
            if item.parameters.is_empty() && target.is_some() {
                given.small(t!("none"), look().faint);
            }
            let cells = starts.iter().copied().zip([entity, given]).collect();
            let node = Node::Item(p, path.clone());
            let open = self.open_nodes.contains(&node);
            out.push(TreeRow { depth: at.len(), node, fold: (!item.children.is_empty()).then_some(open), line, mark: if on { mark } else { look().off }, icon: symbol, hint, check: Some(item.is_enabled()), second: None, cells, right: String::new(), tag: None });
            if open {
                self.item_rows(p, project, &item.children, &path, on, starts, out);
            }
        }
    }
}

// ---- steps ----------------------------------------------------------------------------------

struct StepRow {
    path: Vec<usize>,
    number: usize,
    fold: Option<bool>,
}

impl Studio {
    /// Steps that can be seen: all but the folded ones or, when searching, the ones found.
    fn step_rows(&self) -> Vec<StepRow> {
        let Some(test) = self.test.as_ref().and_then(|(f, _)| self.session.test(f)) else { return vec![] };
        let wanted = self.search.trim().to_lowercase();
        let (mut out, mut number) = (Vec::new(), 0);
        fn walk(s: &Studio, steps: &[Step], at: &[usize], hidden: bool, wanted: &str, number: &mut usize, out: &mut Vec<StepRow>) {
            for (i, step) in steps.iter().enumerate() {
                *number += 1;
                let path = [at, &[i]].concat();
                let open = !s.folded.contains(&path);
                let own = *number;
                if wanted.is_empty() {
                    if !hidden {
                        out.push(StepRow { path: path.clone(), number: own, fold: (!step.children.is_empty()).then_some(open) });
                    }
                } else if found(step, wanted) {
                    out.push(StepRow { path: path.clone(), number: own, fold: None });
                }
                walk(s, &step.children, &path, hidden || !open, wanted, number, out);
            }
        }
        walk(self, &test.steps, &[], false, &wanted, &mut number, &mut out);
        out
    }

    fn steps(&mut self, ui: &mut Ui) {
        if self.script.is_some() {
            return self.script_view(ui);
        }
        if self.table.is_some() {
            return self.table_view(ui);
        }
        let Some((file, _)) = self.test.clone() else {
            return match self.chosen {
                Some(Chosen::Suite) if self.side == declared_ui::Side::Variables => self.suite_variables(ui),
                Some(Chosen::Suite) => self.suite_view(ui),
                Some(Chosen::Log(_)) => self.log_view(ui),
                Some(Chosen::Map(_) | Chosen::Live) => self.inspector_view(ui),
                Some(Chosen::Project(p) | Chosen::Item(p, _)) if self.side == declared_ui::Side::Variables => self.project_variables(ui, p),
                Some(Chosen::Project(p) | Chosen::Item(p, _)) if self.side == declared_ui::Side::Properties => self.properties_view(ui, p),
                Some(Chosen::Project(p) | Chosen::Item(p, _)) => self.plan_view(ui, p),
                Some(Chosen::Extra(p, e)) => {
                    match self.session.suite.as_ref().and_then(|s| s.projects.get(p)?.extras.get(e)).map(|x| x.kind) {
                        Some(suite::ExtraKind::Apps) => self.apps_view(ui, p, e),
                        Some(suite::ExtraKind::Regions) => self.regions_view(ui, p, e),
                        Some(suite::ExtraKind::Images) => self.images_view(ui, p),
                        Some(suite::ExtraKind::Db) => self.databases_view(ui, p, e),
                        Some(suite::ExtraKind::Objects) => self.objects_view(ui, p, e),
                        Some(suite::ExtraKind::Files | suite::ExtraKind::Xml) => self.files_view(ui, p, e),
                        Some(suite::ExtraKind::Events) => self.events_view(ui, p, e),
                        Some(suite::ExtraKind::Scenarios) => self.scenarios_view(ui, p, e),
                        None => {}
                    }
                }
                _ => self.nothing(ui),
            };
        };
        let Some(test) = self.session.test(&file) else { return };
        let total = test.count();
        let locked = self.session.locked(&file);
        let users = self.session.suite.as_ref().map(|s| s.users(&file)).unwrap_or_default();
        // Its name in the project and, when it is not the same, the one it has in what runs.
        let project = match &self.chosen {
            Some(Chosen::Keyword(p, i)) => self.session.suite.as_ref().and_then(|s| s.projects.get(*p)).and_then(|x| Some((x, x.keywords.get(*i)?))),
            _ => None,
        };
        let own = project.map_or_else(|| name_of(&file), |(_, k)| k.name.clone());
        let listed = project.and_then(|(x, k)| Some(x.item(x.entries_of(k).first()?)?.name.clone()));
        let modified = self.session.is_modified(&file);
        let about = if total == 1 { t!("1 step").to_string() } else { tf!("{total} steps"; total = total) };
        heading(ui, icon::TEST, look().accent, &own, modified, &about, |ui| {
            beside(ui, &about, look().dim);
            if users.len() > 1 {
                let said = tf!("A change affects all of them:\n{}", users.join("\n"));
                if ui.available_width() > 16.0 {
                    ui.label(theme::symbol(icon::WARNING, 13.0, look().warn)).on_hover_text(&said);
                }
                beside(ui, &tf!("Shared by {} projects", users.len()), look().warn).map(|r| r.on_hover_text(said));
            }
            // Only with room for its name too.
            if ui.available_width() > 330.0 {
                self.input(ui, &Place::Tags(file.clone()), 190.0);
                ui.label(RichText::new(t!("Tags")).small().color(look().dim)).on_hover_text(t!("To choose which tests run, with --tags: @fast @web"));
            }
            if let Some(l) = listed.filter(|l| *l != own && ui.available_width() > 60.0) {
                ui.add(egui::Label::new(RichText::new(l).small().color(look().faint)).truncate()).on_hover_text(t!("Name that it has in the execution plan"));
            }
        });
        if self.side != declared_ui::Side::Steps {
            return self.declared_view(ui, &file, self.side == declared_ui::Side::Variables);
        }
        self.step_bar(ui, &file, locked);
        ui.add_space(4.0);
        if !locked {
            let fit = if ui.available_width() > palette_ui::ROOM { drawers_ui::Fit::Usual(f32::INFINITY) } else { drawers_ui::Fit::Away };
            self.drawer(ui, Drawer::Operations, fit);
        }
        let rows = self.step_rows();
        if rows.is_empty() {
            ui.label(RichText::new(if total == 0 { t!("This test has no steps") } else { t!("No step has that text") }).color(look().dim));
        }
        self.step_list(ui, &file, &rows);
    }

    /// The box to look for something in what is in the middle.
    fn find_name(&self) -> &'static str {
        if self.script.is_some() { "script" } else if matches!(self.chosen, Some(Chosen::Log(_))) { "log" } else if matches!(self.chosen, Some(Chosen::Map(_) | Chosen::Live)) { "inspector" } else { "steps" }
    }

    fn step_list(&mut self, ui: &mut Ui, file: &Path, rows: &[StepRow]) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (mut fold, mut choose, mut stop, mut values) = (None, None, None, false);
        let (stops, halted) = (self.stops_of(file), self.halted_in(file));
        let at = rows.iter().position(|r| Some(&r.path) == self.step.as_ref());
        let follow = std::mem::take(&mut self.follow);
        let flat = !self.search.trim().is_empty();
        let locked = self.session.locked(file);
        let chosen = self.selection();
        let (mut start_drag, mut menu, mut visible) = (None, None, Vec::new());
        let wide = ui.input(|i| i.modifiers.shift);
        let starts = if self.recent.phrases { None } else { Some(self.columns_head(ui, file)) };
        let fresh = self.just_recorded(ui, file);
        let area = ScrollArea::vertical().id_salt(file).auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            if let Some(at) = at.filter(|_| follow) {
                theme::show_row(ui, at, range.start);
            }
            let Some(test) = self.session.test(file) else { return };
            for r in &rows[range.start.min(rows.len())..range.end.min(rows.len())] {
                let Some(step) = test.step(&r.path) else { continue };
                let category = describe::category(&step.kind);
                let parts = describe::step(step);
                let problem = self.problem(file, &r.path);
                let mark = if step.disabled { look().line } else if let Some(p) = &problem { trouble_color(p.0) } else { color(category) };
                let own = chosen.as_ref().is_some_and(|s| s.parent.len() + 1 == r.path.len() && s.contain(&r.path));
                let wrong = problem.as_ref().filter(|p| p.0 == openguitest_studio::health::Level::Error);
                let (line, mut cells) = match &starts {
                    Some(s) => columns_ui::cells(step, &parts, s),
                    None => (told(step, &parts), vec![]),
                };
                if let (Some(p), Some(last)) = (&problem, cells.get_mut(2)) {
                    // Instead of the description: what is wrong.
                    last.1 = Line::default();
                    last.1.plain(&p.1, trouble_color(p.0));
                }
                let done = theme::row(ui, Row {
                    fresh: fresh.as_ref().filter(|f| f.0.contains(&r.path)).map_or(0.0, |f| f.1), wrong: wrong.is_some(), stop: stops.iter().any(|s| matches!(s, debug_ui::At::Step(p) if *p == r.path)),
                    halted: halted.as_ref().filter(|h| matches!(&h.0, debug_ui::At::Step(p) if *p == r.path)).map(|h| h.1), depth: if flat { 0 } else { r.path.len() - 1 }, fold: r.fold, selected: own, mark, icon: if problem.is_some() { icon::WARNING } else { step_icon(&step.kind) }, number: Some(r.number), line, cells, ..Default::default()
                });
                visible.push((r.path.clone(), done.response.rect, contains(&step.kind)));
                if done.number_clicked {
                    stop = Some(r.path.clone());
                } else if done.fold_clicked {
                    fold = Some(r.path.clone());
                } else if done.response.clicked() {
                    choose = Some((r.path.clone(), wide));
                    // Its values, when they are put away.
                    values |= done.response.double_clicked() && r.fold.is_none();
                }
                if !locked {
                    if done.response.drag_started() && !flat {
                        start_drag = Some((r.path.clone(), own));
                    }
                    if done.response.secondary_clicked() && !own {
                        choose = Some((r.path.clone(), false));
                    }
                } else if done.response.secondary_clicked() && !own {
                    choose = Some((r.path.clone(), false));
                }
                let object = step.field("Object").is_some_and(|o| !o.value.trim().is_empty());
                done.response.context_menu(|ui| menu = menu.take().or(step_menu(ui, object, (!locked).then_some((step.disabled, !self.copied.is_empty(), step.kind == Kind::Group)))));
                if fresh.is_some() {
                    // It would cover the step that has just been added.
                    continue;
                }
                done.response.on_hover_ui_at_pointer(|ui| {
                    ui.set_max_width(620.0);
                    ui.label(RichText::new(category_name(category)).small().color(color(category)));
                    ui.label(describe::plain(&parts));
                    if let Some(o) = step.field("Object") {
                        ui.label(RichText::new(&o.value).monospace().color(look().dim));
                    }
                    if let Some(p) = &problem {
                        ui.label(RichText::new(&p.1).color(trouble_color(p.0)));
                    }
                });
            }
        }).inner_rect;
        if let Some(path) = stop {
            self.toggle_stop(file, debug_ui::At::Step(path));
        }
        if let Some(path) = fold {
            if !self.folded.remove(&path) {
                self.folded.insert(path);
            }
        }
        if let Some((path, wide)) = choose.filter(|_| self.set_aside()) {
            // With Shift, up to there when it is next to the others.
            let anchor = self.step.as_ref().filter(|s| wide && s.len() == path.len() && s[..s.len() - 1] == path[..path.len() - 1]).map(|s| self.anchor.unwrap_or(s[s.len() - 1]));
            self.anchor = anchor;
            self.step = Some(path);
            if values && self.values_are_folded() {
                self.drawers.open = Some(Drawer::Values);
            }
        }
        if let Some((path, own)) = start_drag.filter(|_| self.commit()) {
            if !own {
                self.step = Some(path);
                self.anchor = None;
            }
            self.dragging = true;
        }
        if self.dragging {
            self.drag(ui, &visible);
        }
        self.drag_new(ui, file, &visible, area);
        if let Some(m) = menu.filter(|_| self.commit()) {
            self.run(ui.ctx(), m);
        }
    }

    fn nothing(&mut self, ui: &mut Ui) {
        let text = match &self.chosen {
            None => t!("Choose a test to see its steps"),
            _ => t!("It could not be opened"),
        };
        ui.centered_and_justified(|ui| ui.label(RichText::new(text).size(16.0).color(look().dim)));
    }
}

fn numbered(names: &[&str]) -> Vec<(String, String)> {
    names.iter().enumerate().map(|(i, n)| (i.to_string(), t!(n).to_string())).collect()
}

/// Lines that a value has from the beginning, for what is usually long; 0 for what fits next to its name.
fn lines_of(f: &Field) -> usize {
    match (f.format, f.name.as_str()) {
        (Format::Snippet, _) => 8,
        (Format::Text, "Comment") => 6,
        (Format::Text, "AdditionalInformation") => 4,
        (Format::Text, "MessageText" | "ErrorMessage") => 2,
        (Format::Text, "Text" | "wText" | "Keys" | "GroupName" | "Checkpoint") => 1,
        _ => 0,
    }
}

/// Whether a value needs more than one line.
fn long(f: &Field, text: &str) -> bool {
    text.contains('\n') || f.format == Format::Snippet || (matches!(f.format, Format::Code | Format::Text) && text.chars().count() > if f.format == Format::Code { 20 } else { 26 })
}

fn found(s: &Step, wanted: &str) -> bool {
    matches(&describe::plain(&describe::step(s)), wanted) || s.fields.iter().any(|f| matches(&f.value, wanted)) || s.description.as_ref().is_some_and(|d| matches(d, wanted))
}

/// Parts of a sentence, or of a column, each one with its look.
fn paint_parts(line: &mut Line, s: &Step, parts: &[Part]) {
    let shade = |c: Color32| if s.disabled { look().faint } else { c };
    for p in parts {
        match (p, &s.kind) {
            (Part::Plain(t), Kind::Comment) => line.add(t, FontId::proportional(14.0), shade(look().comment)),
            (Part::Plain(t), Kind::Group) => line.strong(t, shade(look().strong)),
            // The words of the instructions, as in the scripts.
            (Part::Plain(t), _) if ["If", "Else", "While", "For", "Try", "Catch", "Finally", "Return", "and", "or", "to", "step"].contains(&t.trim()) => line.plain(t, shade(look().keyword)),
            (Part::Plain(t), _) => line.plain(t, shade(look().dim)),
            (Part::Object { name, inside }, _) => {
                line.strong(name, shade(look().strong));
                if !inside.is_empty() {
                    line.small(&format!(" ({inside})"), shade(look().faint));
                }
                &mut *line
            }
            (Part::Value(t), _) => line.plain(&tf!("'{}'", t), shade(look().value)),
            (Part::Literal(t), _) => line.plain(t, shade(look().value)),
            (Part::Code(t), _) => line.plain(t, shade(look().code)),
        };
    }
}

/// A step in one line.
fn told(s: &Step, parts: &[Part]) -> Line {
    let mut line = Line::default();
    paint_parts(&mut line, s, parts);
    if let Some(d) = &s.description {
        line.small(&format!("   {d}"), look().faint);
    }
    if s.disabled {
        line.small(t!("   disabled"), look().faint);
    }
    line
}

// ---- values ---------------------------------------------------------------------------------

impl Studio {
    fn values(&mut self, ui: &mut Ui) {
        // Where the keyboard comes in: from here, Tab goes to the first value.
        let r = ui.interact(egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 1.0)), ui.scope_id().with("values begin"), egui::Sense::focusable_noninteractive());
        if std::mem::take(&mut self.to_values) {
            r.request_focus();
        }
        if r.has_focus() {
            theme::keyboard_at(ui, ui.max_rect());
        }
        if self.script.is_some() {
            return self.script_side(ui);
        }
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if self.table.is_some() {
                return self.table_side(ui);
            }
            if let (Some((file, project)), Some(path)) = (self.test.clone(), self.step.clone()) {
                self.step_values(ui, &file, project, &path);
                if matches!(self.chosen, Some(Chosen::Keyword(..))) {
                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(6.0);
                }
            }
            match self.chosen.clone() {
                Some(Chosen::Item(p, path)) => self.item_values(ui, p, &path),
                Some(Chosen::Keyword(p, i)) => self.planned_side(ui, p, i),
                Some(Chosen::Project(p)) => self.project_side(ui, p),
                Some(Chosen::Suite) => {
                    ui.label(RichText::new(t!("Click a project to see what it runs. The other tests, scripts and tables are in the tree")).color(look().dim));
                }
                None => {
                    ui.label(RichText::new(t!("The values of what is chosen appear here")).color(look().dim));
                }
                _ => {}
            }
        });
    }

    fn step_values(&mut self, ui: &mut Ui, file: &Path, project: usize, path: &[usize]) {
        let Some(step) = self.session.test(file).and_then(|t| t.step(path)).cloned() else { return };
        if matches!(step.kind, Kind::CheckTable(_)) {
            self.catalog();
        }
        let category = describe::category(&step.kind);
        ui.horizontal(|ui| {
            ui.label(theme::symbol(step_icon(&step.kind), 14.0, color(category)));
            ui.label(RichText::new(category_name(category)).small().color(color(category)));
        });
        let said = describe::plain(&describe::step(&step));
        let mut short = Line::default();
        short.plain(&said, look().strong);
        short.0.wrap = egui::text::TextWrapping { max_width: ui.available_width(), max_rows: 2, ..Default::default() };
        ui.label(short.0).on_hover_text(said);
        if let Some(d) = &step.description {
            ui.label(RichText::new(d).small().color(look().dim));
        }
        if step.disabled {
            ui.label(RichText::new(t!("Disabled: it does not run")).color(look().warn));
        }
        self.offer_side(ui, file, path);
        if let Some(p) = self.problem(file, path) {
            ui.label(RichText::new(p.1).color(trouble_color(p.0)));
        }
        if self.anchor.is_some() {
            ui.label(RichText::new(t!("Several steps are chosen: this is the last one that was clicked")).small().color(look().dim));
        }
        self.step_form(ui, file, project, path, &step);
    }

    fn item_values(&mut self, ui: &mut Ui, p: usize, path: &[usize]) {
        let Some(project) = self.session.suite.as_ref().and_then(|s| s.projects.get(p)) else { return };
        let Some(item) = project.item(path).cloned() else { return };
        let file = project.path.clone();
        ui.label(RichText::new(tf!("In the plan of {}", project.name)).small().color(look().dim));
        ui.label(RichText::new(&item.name).font(FontId::new(16.0, theme::bold())).color(look().strong));
        let mut on = item.is_enabled();
        let editable = !self.session.locked(&file);
        if ui.add_enabled(editable, theme::Check::new(&mut on, t!("Enabled"))).changed() && self.set_aside() {
            if let Err(e) = self.set(&Place::ItemEnabled(p, path.into()), if on { "True" } else { "False" }) {
                self.message = Some((false, e));
            }
        }
        if let Some(f) = &item.label {
            ui.add_space(4.0);
            self.labelled(ui, t!("Name in the list"), f, &Place::ItemName(p, path.into()));
        }
        if item.times.is_some() {
            ui.add_space(4.0);
            let hint = t!("How many times it runs each time that its turn comes. In the log, each one is apart");
            ui.horizontal(|ui| {
                ui.label(t!("Times that it runs")).on_hover_text(hint);
                self.input(ui, &Place::ItemTimes(p, path.into()), 70.0);
            });
        }
        if item.failing.is_some() {
            ui.add_space(4.0);
            ui.label(t!("If it fails")).on_hover_text(t!("On error: what is done with the rest of the test and of the project"));
            self.input(ui, &Place::ItemFailing(p, path.into()), f32::INFINITY);
        }
        if item.limit.is_some() {
            self.limit_box(ui, &Place::ItemLimit(p, path.into()), if item.group { t!("For all that the group has inside, from its first test. 0, without it") } else { t!("For each time that it runs. 0, without it") });
        }
        if item.note.is_some() {
            ui.add_space(4.0);
            ui.label(t!("Description"));
            self.input(ui, &Place::ItemNote(p, path.into()), f32::INFINITY);
        }
        if !item.parameters.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(t!("Values with which it runs. * Default value")).small().color(look().dim));
            ui.add_space(4.0);
        }
        self.defaults.follow(&self.session, ui.ctx(), Session::defaults);
        let test = self.projects().get(p).and_then(|x| match x.target(&item) { Some(Target::Keyword(k)) => Some(k.path.clone()), _ => None });
        for (i, f) in item.parameters.iter().enumerate() {
            let place = Place::ItemParameter(p, path.into(), i);
            let default = test.as_ref().and_then(|t| self.default_of(t, &f.name));
            let mut f = f.clone();
            f.default = default.clone().map(|d| if is_default(&f, &d) { f.value.clone() } else { d });
            self.labelled_or(ui, &f.name, &f, &place, default.as_deref());
        }
    }

    /// The longest time of something of the plan.
    pub(super) fn limit_box(&mut self, ui: &mut Ui, place: &Place, hint: &str) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(t!("Longest time (minutes)")).on_hover_text(hint);
            self.input(ui, place, 70.0);
        });
        ui.label(RichText::new(hint).small().color(look().dim));
    }

    /// The default that a parameter of a test has now.
    fn default_of(&self, test: &Path, parameter: &str) -> Option<String> {
        self.defaults.value.get(&file_id(test))?.get(&parameter.to_lowercase()).cloned()
    }

    /// Puts again the default of a value that a test is given.
    fn back_to_default(&mut self, f: &Field, place: &Place, default: &str) {
        // What was being typed in it is no longer wanted, right or wrong.
        self.typing = self.typing.take().filter(|t| t.place != *place);
        self.drafts.retain(|x| x.place != *place);
        if !self.set_aside() {
            return;
        }
        self.message = None;
        let value = if f.format == Format::FloatComma { default.replace('.', ",") } else { default.into() };
        // From a variable, to a value of its own kind.
        let done = match f.sources().first() {
            Some(own) if f.format == Format::Variable => self.session.assign(place, *own, &if *own == Source::Float { default.replace('.', ",") } else { default.into() }),
            _ => self.set(place, &value),
        };
        if let Err(e) = done {
            self.message = Some((false, e));
        }
    }

    /// A value with its name before it, or above when it is long.
    fn labelled(&mut self, ui: &mut Ui, label: &str, f: &Field, place: &Place) {
        self.labelled_or(ui, label, f, place, None);
    }

    /// The same, for one that a test is given: `given` is the default that its parameter has now.
    fn labelled_or(&mut self, ui: &mut Ui, label: &str, f: &Field, place: &Place, given: Option<&str>) {
        // A sign apart from the colour, for those of a test that are as they come.
        let starred = given.filter(|d| is_default(f, d) && f.format != Format::Empty).map(|_| format!("{label} *"));
        let label = starred.as_deref().unwrap_or(label);
        const NAME: f32 = 118.0;
        // The longest one fits: if not, the panel grows by itself.
        const SOURCE: f32 = 58.0;
        let step_file = if let Place::Step(file, ..) = place { Some(file) } else { None };
        let free = match place {
            Place::ItemParameter(p, ..) => self.projects().get(*p).is_some_and(|p| !self.session.locked(&p.path)),
            _ => step_file.is_some_and(|f| !self.session.locked(f)),
        };
        let object = free && step_file.is_some() && (f.name == "Object" || matches!(f.source(), Some(Source::Object | Source::Property)));
        let default = f.default.as_ref().filter(|d| !d.is_empty()).map(|d| f.choices.iter().find(|(v, _)| v == d).map_or(d, |(_, t)| t).clone());
        // What someone has changed stands out from what the step comes with.
        let changed = !f.unset && f.default.as_ref().is_none_or(|d| *d != f.value);
        let name = |ui: &mut Ui| {
            let mut hint = f.name.clone();
            if let Some(d) = &default {
                hint += &tf!("\nDefault: {d}"; d = with_marks(d));
            }
            ui.add(egui::Label::new(RichText::new(label).color(if changed { look().text } else { look().dim })).truncate()).on_hover_text(hint);
        };
        let height = ui.spacing().interact_size.y;
        // Cut names are often the same: they have the whole line.
        let wide = ui.painter().layout_no_wrap(label.into(), FontId::proportional(14.0), look().text).size().x > NAME;
        if object || wide || step_file.is_some() && is_file(f) || lines_of(f) > 0 || long(f, &f.to_edit()) {
            ui.horizontal(|ui| {
                name(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.source_of(ui, place, f, free);
                    self.browse_button(ui, place, f, free);
                    if object {
                        self.aim_button(ui, inspect_ui::To::Object(place.clone()), "");
                        if theme::tool(ui, icon::LOOK, t!("See in the inspector"), t!("How it is recognised and where it is used"), true) {
                            self.inspect_alias(&f.value);
                        }
                        if theme::tool(ui, icon::SEARCH, t!("Search"), t!("Choose an object of the name mapping"), true) && self.set_aside() {
                            self.picker = Some(Picker::new(Choice::Object(place.clone())));
                        }
                    }
                });
            });
            self.input_or(ui, place, f32::INFINITY, given);
            if f.name == "Object" && step_file.is_some() {
                self.unmapped_note(ui, &f.value, !free);
            }
            ui.add_space(2.0);
            return;
        }
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(NAME, height), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(NAME);
                name(ui);
            });
            let source = if free { f.source().is_some() } else { !steps_ui::short(f).is_empty() };
            let browse = free && step_file.is_some() && is_file(f);
            let room = ui.available_width() - if browse { 30.0 } else { 0.0 } - if source { SOURCE + ui.spacing().item_spacing.x } else { 0.0 };
            ui.allocate_ui_with_layout(egui::vec2(room, height), Layout::top_down(Align::Min), |ui| {
                ui.set_width(room);
                self.input_or(ui, place, f32::INFINITY, given);
            });
            self.browse_button(ui, place, f, free);
            if source {
                self.source_of(ui, place, f, free);
            }
        });
    }

    /// To choose the file that a step works with, instead of typing where it is.
    fn browse_button(&mut self, ui: &mut Ui, place: &Place, f: &Field, free: bool) {
        if !free || !matches!(place, Place::Step(..)) || !is_file(f) || !theme::tool(ui, icon::FOLDER, t!("Browse…"), t!("Choose the file"), true) {
            return;
        }
        // Where the one that it has is, if it is somewhere.
        let now = Path::new(&f.value).parent().filter(|d| d.is_dir()).map(Path::to_path_buf).or_else(|| self.session.home());
        let title = t!("Choose the file");
        let kind = if let Place::Step(file, path, _) = place { self.session.test(file).and_then(|t| t.step(path)).map(|s| s.kind.clone()) } else { None };
        let found = match kind {
            Some(Kind::PdfText | Kind::CheckPdf(_)) => files::choose_pdf(title, now.as_deref()),
            Some(Kind::ComparePictures) => files::choose_picture(title, now.as_deref()),
            Some(Kind::ExcelRead | Kind::ExcelWrite | Kind::ExcelRow | Kind::CheckExcel(_)) => files::choose_workbook(title, now.as_deref()),
            _ => files::choose_any(title, now.as_deref()),
        };
        if let Some(file) = found && self.set_aside() {
            self.message = self.set(place, &file.display().to_string()).err().map(|e| (false, e));
        }
    }

    fn source_of(&mut self, ui: &mut Ui, place: &Place, f: &Field, free: bool) {
        if free {
            self.sources(ui, place, f);
        } else {
            ui.label(RichText::new(steps_ui::short(f)).small().color(look().dim)).on_hover_text(describe::format_name(f.format));
        }
    }

    /// Named values for a field: its own, the operators of a comparison or the names declared in the test.
    fn choices(&self, place: &Place, f: &Field) -> Vec<(String, String)> {
        let same = |names: Vec<&str>| -> Vec<(String, String)> {
            if names.iter().any(|n| n.eq_ignore_ascii_case(&f.value)) { names.iter().map(|n| (n.to_string(), n.to_string())).collect() } else { vec![] }
        };
        if let (Place::ItemParameter(p, ..), Format::Variable) = (place, f.format) {
            let suite = self.session.suite.as_ref();
            let list = if f.of_suite { suite.map(|s| &s.variables) } else { suite.and_then(|s| s.projects.get(*p)).map(|p| &p.variables) };
            return same(list.into_iter().flatten().map(|d| d.field.name.as_str()).collect());
        }
        let Place::Step(file, path, _) = place else {
            // Of the settings of a project, those with a list.
            return if f.format == Format::Bool { same(vec!["True", "False"]) } else { f.choices.clone() };
        };
        let Some(test) = self.session.test(file) else { return vec![] };
        let check = test.step(path).is_some_and(|s| matches!(s.kind, Kind::CheckProperty | Kind::CompareProperty));
        match f.format {
            Format::Bool => same(vec!["True", "False"]),
            Format::Parameter => same(test.parameters.iter().map(|d| d.field.name.as_str()).collect()),
            Format::Variable if !f.is_local() => {
                let suite = self.session.suite.as_ref();
                let list = if f.of_suite { suite.map(|s| &s.variables) } else { suite.and_then(|s| s.projects.get(self.test.as_ref()?.1)).map(|p| &p.variables) };
                same(list.into_iter().flatten().map(|d| d.field.name.as_str()).collect())
            }
            Format::Variable => same(test.variables.iter().map(|d| d.field.name.as_str()).collect()),
            Format::Column => {
                let suite = self.session.suite.as_ref();
                let project = suite.and_then(|s| s.projects.get(self.test.as_ref()?.1));
                let mut all = self.known_columns(&test.variables, Source::Variable);
                all.extend(self.known_columns(project.map_or(&[], |p| &p.variables), Source::ProjectVariable));
                all.extend(self.known_columns(suite.map_or(&[], |s| &s.variables), Source::SuiteVariable));
                same(all.iter().map(String::as_str).collect())
            }
            Format::Int if f.name == "Joint" => [("1", t!("all the comparisons")), ("0", t!("at least one"))].map(|(v, t)| (v.into(), t.into())).to_vec(),
            Format::Int if check && f.name == "Condition" => numbered(&OPERATORS),
            Format::Int if f.name == "MessageType" && (check || test.step(path).is_some_and(|s| matches!(s.kind, Kind::CompareFiles | Kind::ComparePictures))) => numbered(&[n!("nothing is said"), n!("write a message"), n!("give a warning"), n!("give an error")]),
            Format::Int if f.name == "Operator" => numbered(&COMPARISONS),
            Format::Int => f.choices.clone(),
            Format::Text if f.name == "LabelName" => {
                let mut all = Vec::new();
                test.visit(&mut |s| if let Kind::Label(l) = &s.kind { all.push(l.as_str()) });
                same(all)
            }
            Format::Text if f.name == "Method" && test.step(path).is_some_and(|s| s.kind == Kind::Request) => same(vec!["GET", "HEAD", "POST", "PUT", "DELETE", "OPTIONS", "TRACE", "PATCH"]),
            Format::Text if (f.name == "ImageSet" || f.name == "Image") && test.step(path).is_some_and(|s| matches!(s.kind, Kind::Image { .. })) => {
                let sets = self.session.suite.as_ref().and_then(|s| s.projects.get(self.test.as_ref()?.1)).map(|p| self.session.image_sets(p)).unwrap_or_default();
                let set = test.step(path).and_then(|s| s.field("ImageSet")).map(|f| f.value.clone()).unwrap_or_default();
                match f.name.as_str() {
                    "ImageSet" => same(sets.iter().map(|s| s.0.as_str()).collect()),
                    _ => same(sets.iter().filter(|s| s.0.eq_ignore_ascii_case(&set)).flat_map(|s| &s.1).map(|i| i.name.as_str()).collect()),
                }
            }
            Format::Text if f.name == "TestedApp" => same(self.app_names().iter().map(String::as_str).collect()),
            Format::Text if f.name == "Checkpoint" && test.step(path).is_some_and(|s| matches!(s.kind, Kind::CheckPicture(_))) => same(self.picture_names().iter().map(String::as_str).collect()),
            Format::Text if f.name == "Checkpoint" && test.step(path).is_some_and(|s| matches!(s.kind, Kind::CheckFile(_) | Kind::CheckExcel(_))) => same(self.file_names().iter().map(String::as_str).collect()),
            Format::Text if f.name == "Checkpoint" && test.step(path).is_some_and(|s| matches!(s.kind, Kind::CheckPdf(_))) => same(self.pdf_names().iter().map(String::as_str).collect()),
            Format::Text if f.name == "Checkpoint" && test.step(path).is_some_and(|s| matches!(s.kind, Kind::CheckXml(_))) => same(self.xml_names().iter().map(String::as_str).collect()),
            Format::Text if f.name == "Checkpoint" && test.step(path).is_some_and(|s| matches!(s.kind, Kind::CheckDb(_))) => same(self.database_names().iter().map(String::as_str).collect()),
            Format::Text if f.name == "Checkpoint" => {
                // Loaded since the step is shown.
                let tables = self.catalog.as_ref().map(|c| &c.1.tables[..]).unwrap_or_default();
                same(tables.iter().map(String::as_str).collect())
            }
            _ => vec![],
        }
    }

    fn input(&mut self, ui: &mut Ui, place: &Place, width: f32) {
        self.input_or(ui, place, width, None);
    }

    /// The same, for one with a default. While it has it, it is seen as in the forms of the web: dimmed, and gone when one goes into the box to type
    /// another one. With another one, a cross in the box puts the default again.
    fn input_or(&mut self, ui: &mut Ui, place: &Place, width: f32, given: Option<&str>) {
        let Some(f) = self.session.field(place).cloned() else { return };
        let width = width.min(ui.available_width());
        let file = match place {
            Place::Step(f, ..) | Place::Parameter(f, _) | Place::Variable(f, _) | Place::DeclaredName(f, ..) | Place::DeclaredNote(f, ..) | Place::Optional(f, _) | Place::Kept(f, _) | Place::Tags(f) | Place::TableObject(f) | Place::Cell(f, ..) | Place::App(f, ..) | Place::AppPath(f, _) | Place::Property(f, _) => Some(f.clone()),
            Place::ProjectEnabled(_) | Place::ProjectStops(_) | Place::ProjectLimit(_) | Place::ProjectNote(_) => self.session.suite.as_ref().map(|s| s.path.clone()),
            Place::ItemName(p, _) | Place::ItemEnabled(p, _) | Place::ItemLimit(p, _) | Place::ItemTimes(p, _) | Place::ItemFailing(p, _) | Place::ItemNote(p, _) | Place::ItemParameter(p, ..) => self.session.suite.as_ref().and_then(|s| s.projects.get(*p)).map(|p| p.path.clone()),
        };
        let locked = file.is_none_or(|f| self.session.locked(&f));
        if !locked && self.awaiting_box(ui, place, width) {
            return;
        }
        if !f.editable() {
            let step = if let Place::Step(file, path, _) = place { self.session.test(file).and_then(|t| t.step(path)) } else { None };
            // Empty has nothing to be typed, but it means something.
            let (text, hint) = match step.filter(|_| f.format == Format::Empty) {
                Some(s) if f.source().is_some() => (describe::nothing(s, &f), t!("To type a value, choose where it comes from with the button on the right")),
                _ if f.value.is_empty() => (describe::format_name(f.format), t!("This kind of value cannot be changed here")),
                _ => (f.value.as_str(), t!("This kind of value cannot be changed here")),
            };
            // As high as the boxes: it is in line with its name.
            ui.horizontal(|ui| ui.label(RichText::new(text).color(if f.unset || f.format != Format::Empty { look().faint } else { look().text })).on_hover_text(hint));
            return;
        }
        // One that comes from another place, such as a variable, is changed with its button.
        let given = given.filter(|_| matches!(place, Place::ItemParameter(..)) || matches!(f.source(), Some(Source::Text | Source::Int | Source::Float | Source::Bool)));
        let usual = given.is_some_and(|d| is_default(&f, d));
        let said = given.map(|d| {
            let mut out = if d.is_empty() { t!("Back to the default one: empty").to_string() } else { tf!("Back to the default one: {}", with_marks(d)) };
            if !usual && d.trim() == f.value.trim() {
                out += "\n";
                out += t!("Only the spaces or tabs of the ends are different");
            }
            out
        });
        let choices = self.choices(place, &f);
        if !choices.is_empty() {
            let current = choices.iter().find(|(v, _)| v.eq_ignore_ascii_case(&f.value)).map_or(f.value.clone(), |(_, t)| t.clone());
            let current = if usual { RichText::new(current).italics().color(look().dim) } else { RichText::new(current) };
            let (mut picked, mut again) = (None, false);
            let cross = !usual && !locked && said.is_some();
            ui.horizontal(|ui| ui.add_enabled_ui(!locked, |ui| {
                ComboBox::from_id_salt(place).selected_text(current).truncate().width((width - if cross { 30.0 } else { 0.0 }).min(360.0)).show_ui(ui, |ui| {
                    for (value, text) in &choices {
                        if ui.selectable_label(*value == f.value, text).clicked() {
                            picked = Some(value.clone());
                        }
                    }
                });
                if let Some(said) = said.as_ref().filter(|_| cross) {
                    again = theme::small_tool(ui, icon::CLOSE, said, true);
                }
            }));
            if let Some(d) = given.filter(|_| again) {
                self.back_to_default(&f, place, d);
            }
            if let Some(value) = picked.filter(|_| self.set_aside()) {
                if let Err(e) = self.set(place, &value) {
                    self.message = Some((false, e));
                }
            }
            return;
        }
        let mine = self.typing.as_ref().filter(|t| t.place == *place).or_else(|| self.drafts.iter().find(|t| t.place == *place));
        let usual = usual && mine.is_none();
        let (mut text, error) = mine.map_or_else(|| (f.to_edit(), None), |t| (t.text.clone(), t.error.clone()));
        let code = matches!(f.format, Format::Code | Format::Snippet);
        let rows = lines_of(&f);
        let long = rows > 1 || long(&f, &text);
        let font = if code { egui::TextStyle::Monospace } else { egui::TextStyle::Body };
        let id = ui.make_persistent_id(place);
        // The middle of the window is darker than the sides.
        let back = if matches!(place, Place::Tags(..) | Place::Parameter(..) | Place::Variable(..) | Place::DeclaredName(..) | Place::DeclaredNote(..) | Place::Property(..) | Place::App(..) | Place::AppPath(..)) { look().field_over_back } else { look().field };
        let text_is_short = !text.contains('\n') && text.chars().count() < 44;
        let cross = !usual && !locked && said.is_some();
        // The default is not in the box: it is what is seen while nobody is in it.
        let hint = if !usual { String::new() } else if ui.memory(|m| m.has_focus(id)) { std::mem::take(&mut text); String::new() } else {
            let own = std::mem::take(&mut text);
            if own.is_empty() { t!("empty").into() } else { with_marks(&own) }
        };
        let taken = if code && !locked { self.code_keys(ui, place, id) } else { (None, false) };
        let edit = if long { TextEdit::multiline(&mut text).desired_rows(rows.max(if text_is_short { 1 } else { 2 })) } else { TextEdit::singleline(&mut text) };
        let edit = if usual { edit.hint_text(RichText::new(hint).italics().color(look().dim)) } else { edit };
        let edit = if cross { { let own = Margin::from(ui.spacing().button_padding); edit.margin(Margin { right: 26, ..own }) } } else { edit };
        let edit = edit.id(id).font(font).desired_width(width).background_color(back).text_color(if error.is_some() { look().bad } else { look().strong });
        let out = ui.add_enabled_ui(!locked, |ui| edit.show(ui)).inner;
        let (put, holding) = if code && !locked { self.code_offers(ui, place, &out, &mut text, taken) } else { (false, false) };
        let r = out.response;
        if usual && f.format == Format::Text && r.has_focus() && !r.changed() {
            // Empty is what is given, unless something is typed. With Escape, as it was.
            self.typing = Some(Typing { place: place.clone(), text: String::new(), error: None });
        }
        if let (true, Some(said), Some(d)) = (cross, &said, given) && theme::box_tool(ui, r.rect, icon::CLOSE, t!("Back to the default one"), said) {
            return self.back_to_default(&f, place, d);
        }
        if r.changed() || put {
            self.drafts.retain(|d| d.place != *place);
            self.typing = Some(Typing { place: place.clone(), text: f.from_edit(&text), error: None });
        }
        if self.attention.as_ref() == Some(place) {
            self.attention = None;
            r.request_focus();
            r.scroll_to_me(None);
        }
        if error.is_some() {
            ui.painter().rect_stroke(r.rect.expand(1.0), 4.0, egui::Stroke::new(2.0, look().bad), egui::StrokeKind::Outside);
        }
        if self.fresh_name.as_ref() == Some(place) {
            self.fresh_name = None;
            r.request_focus();
            // The whole name, to write another one over it.
            if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
                state.store(ui.ctx(), id);
            }
        }
        if self.typing.as_ref().is_some_and(|t| t.place == *place) {
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                (self.typing, self.completing.offered) = (None, None);
                self.message = None;
            } else if r.lost_focus() && !holding {
                // Nothing is not a number: it is the default one.
                if let Some(d) = given.filter(|_| f.format != Format::Text && self.typing.as_ref().is_some_and(|t| t.text.trim().is_empty())) {
                    return self.back_to_default(&f, place, d);
                }
                self.set_aside();
            }
        } else if (r.has_focus() || r.lost_focus()) && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.drafts.retain(|d| d.place != *place);
        }
        // In a table there is no room for the reason: it is at the bottom of the window.
        let in_table = matches!(place, Place::Parameter(..) | Place::Variable(..) | Place::DeclaredName(..) | Place::DeclaredNote(..));
        if let Some(e) = error.filter(|_| !in_table) {
            ui.label(RichText::new(e).small().color(look().bad));
        }
    }
}

// ---- questions ------------------------------------------------------------------------------

impl Studio {
    /// Shows one of the small windows, for the captures.
    pub fn show_window(&mut self, name: &str) {
        match name {
            "save" => {
                // Something that has changed, only in memory.
                let test = self.session.suite.as_ref().and_then(|s| s.projects.iter().flat_map(|p| &p.scripts).next()).map(|s| s.path.clone());
                if let Some(f) = test.filter(|f| self.session.open_script(f).is_ok()) {
                    let text = self.session.script(&f).unwrap_or_default();
                    let _ = self.session.set_script(&f, &format!("{text}\n"));
                }
                self.ask = Some(Ask::Unsaved(Next::Close));
            }
            "find" => {
                self.open_finder();
                if let Some(f) = &mut self.finder {
                    f.search = "provincia".into();
                }
            }
            "suite" => self.ask_for_new_suite(),
            "item" => self.change_list(&Node::Project(0), lists_ui::Change::New),
            "open" => self.choose_suite(),
            "project" => self.change_list(&Node::Suite, lists_ui::Change::NewProject),
            "existing" => self.change_list(&Node::Suite, lists_ui::Change::Existing),
            "existing item" => self.change_list(&Node::Project(2), lists_ui::Change::Existing),
            "options" => self.open_options(0),
            "apps" => {
                let found = self.projects().iter().enumerate().find_map(|(p, x)| Some((p, x.extras.iter().find(|e| e.kind == suite::ExtraKind::Apps)?.path.clone())));
                if let Some((p, list)) = found {
                    self.show_added_program(p, &list);
                }
            }
            "projects" | "operations" | "values" => {
                // Put away, and unfolded over the rest.
                (self.recent.no_projects, self.recent.no_palette, self.recent.no_values) = (true, true, true);
                self.drawers.open = Some(match name { "projects" => Drawer::Projects, "values" => Drawer::Values, _ => Drawer::Operations });
            }
            "added" => {
                if let Some((file, _)) = self.test.clone() {
                    let done = steps::create("comment", &steps::Near::default()).and_then(|text| self.insert(&file, &text, false));
                    self.message = done.err().map(|e| (false, e));
                }
            }
            "run options" => self.open_options(options_ui::RUN),
            "updates" => {
                // It asks as at the start of the day.
                (self.recent.checked, self.menus.help) = (None, Some(menu_ui::Help::Updates));
            }
            "about" => self.menus.help = Some(menu_ui::Help::About),
            "license" => self.menus.help = Some(menu_ui::Help::License),
            "plan values" | "take out" => {
                // The first entry with values, and what is asked before taking out its test.
                let found = self.projects().iter().enumerate().find_map(|(p, x)| {
                    let mut out = None;
                    x.each_item(&mut |path, item, _| if out.is_none() && !item.parameters.is_empty() && matches!(x.target(item), Some(Target::Keyword(_))) { out = Some((p, path.to_vec())) });
                    out
                });
                if let Some((p, path)) = found {
                    let test = self.projects()[p].item(&path).and_then(|i| match self.projects()[p].target(i) {
                        Some(Target::Keyword(k)) => self.projects()[p].keywords.iter().position(|x| x.key == k.key),
                        _ => None,
                    });
                    self.choose(Chosen::Item(p, path));
                    if let Some(i) = test.filter(|_| name == "take out") {
                        self.ask_to_remove(Node::Keyword(p, i));
                    }
                }
            }
            "guide" => self.open_guide(0),
            "erase" => {
                self.note_runs();
                self.ask_to_erase(Node::Logs);
            }
            "made program" => {
                self.add(Node::Project(0), self.new_in(&Node::Project(0)), create_ui::New::App, Some(create_ui::Side::New));
                if let Some(asking) = self.asking.take() {
                    self.creating = None;
                    self.message = self.create_asked(&asking).map(|said| (true, said)).or_else(|e| Ok::<_, ()>((false, e))).ok();
                }
            }
            "new program" => self.add(Node::Project(0), self.new_in(&Node::Project(0)), create_ui::New::App, Some(create_ui::Side::New)),
            "map" => self.add(Node::Project(0), vec![create_ui::New::Map], create_ui::New::Map, Some(create_ui::Side::New)),
            "remove" => self.ask_to_remove(Node::Map(0)),
            "news" => self.open_guide(openguitest_studio::guide::CHANGES),
            "guide of comparison" => self.open_guide(2),
            "help" => self.menus.help = Some(menu_ui::Help::Keys),
            "fold" => self.fold_script(),
            "names" => self.offer_names(),
            "data" => if let Some((file, _)) = self.test.clone() {
                self.side = declared_ui::Side::Variables;
                // That of the first variable that has some, or a new one.
                let list = self.session.declared(&file, true).unwrap_or_default();
                let of = list.iter().position(|d| d.data.is_some());
                self.asking_data = Some(data_ui::AskingData::new(&file, of, of.and_then(|i| list[i].data.as_ref())));
            },
            "invent" => if let Some((file, _)) = self.test.clone() {
                let mut asking = data_ui::AskingData::new(&file, None, None);
                asking.making = Some(invent_ui::Making::new("Data".into()));
                self.asking_data = Some(asking);
            },
            "events" | "add events" => {
                if !self.projects().is_empty() {
                    self.open_events(0);
                    if name == "add events" {
                        self.ask_events(0);
                    }
                }
            }
            // With a number, that one with what it has: `xml 0`.
            _ if name.starts_with("files") || name.starts_with("xml") || name.starts_with("databases") || name.starts_with("scenarios") || name.starts_with("images") || name.starts_with("objects") => {
                let kind = if name.starts_with("o") { suite::ExtraKind::Objects } else if name.starts_with("d") { suite::ExtraKind::Db } else if name.starts_with("i") { suite::ExtraKind::Images } else if name.starts_with("s") { suite::ExtraKind::Scenarios } else if name.starts_with("xml") { suite::ExtraKind::Xml } else { suite::ExtraKind::Files };
                let found = self.projects().iter().enumerate().find_map(|(p, x)| Some((p, x.extras.iter().position(|e| e.kind == kind)?)));
                if let Some((p, e)) = found {
                    self.choose(Chosen::Extra(p, e));
                    if let Some(i) = name.split(' ').nth(1).and_then(|n| n.parse().ok()) {
                        self.see_stored(p, e, i);
                    }
                    // And the part of its first picture that is looked for.
                    if name == "images part" {
                        self.images.part_of = Some(p);
                    }
                }
            }
            // The first script, once its file has been asked to go too.
            "remove used" => {
                self.ask_to_remove(Node::Part(0, ListKind::Scripts, 0));
                self.look_who_uses(true);
            }
            "table" => self.change_list(&Node::Project(0), lists_ui::Change::NewPart(ListKind::Tables)),
            _ => self.change_list(&Node::Project(0), lists_ui::Change::NewTest),
        }
    }

    fn questions(&mut self, ctx: &egui::Context) {
        use dialog_ui::{Head, danger, dialog, foot, main, other};
        let Some(ask) = self.ask.take() else { return };
        let mut answered = false;
        // Nothing else has the focus: `Intro` is the button that is expected.
        let enter = ctx.input(|i| i.key_pressed(Key::Enter)) && ctx.memory(|m| m.focused().is_none());
        let home = self.session.home();
        let leave = match &ask {
            Ask::Unsaved(next) => {
                let files = self.session.modified();
                let before = match next {
                    Next::Close | Next::Update => t!("leaving"),
                    Next::CloseSuite => t!("closing the suite"),
                    Next::Open(_) | Next::Project(..) => t!("opening another suite"),
                };
                let about = match files.len() {
                    0 => tf!("Something is half typed. Save it before {before}?"; before = before),
                    1 => tf!("A file has changed. Save it before {before}?"; before = before),
                    n => tf!("{n} files have changed. Save them before {before}?"; n = n, before = before),
                };
                dialog(ctx, "ask", 520.0, Head { icon: icon::SAVE, shade: look().accent, title: t!("There are unsaved changes"), about: &about }, |ui| {
                    if !files.is_empty() {
                        dialog_ui::files(ui, &files, home.as_deref());
                    }
                    if let Some(e) = self.typing.as_ref().or(self.drafts.first()).and_then(|t| t.error.as_ref()) {
                        ui.add_space(8.0);
                        ui.label(RichText::new(tf!("A value is not valid: {e}"; e = e)).color(look().bad));
                    }
                    let (mut save, mut lose) = (enter, false);
                    foot(ui, |ui| lose = ui.add(danger(t!("Discard the changes"))).on_hover_text(t!("They are lost: they cannot be recovered")).clicked(), |ui| {
                        save |= ui.add(main(t!("Save"))).clicked();
                        answered |= ui.add(other(t!("Cancel"))).clicked();
                    });
                    if save {
                        answered = true;
                        self.save_all(Some(next.clone()));
                    } else if lose {
                        answered = true;
                        self.typing = None;
                        self.drafts.clear();
                        self.go(next.clone());
                    }
                }).1
            }
            Ask::Discard => {
                let files = self.session.modified();
                let about = t!("Everything goes back to how it is on the disk. It cannot be undone.");
                dialog(ctx, "ask", 560.0, Head { icon: icon::WARNING, shade: look().bad, title: t!("Discard all the changes?"), about }, |ui| {
                    if !files.is_empty() {
                        dialog_ui::files(ui, &files, home.as_deref());
                    }
                    if self.half_typed() {
                        ui.add_space(8.0);
                        ui.label(RichText::new(t!("What is half typed is lost too")).color(look().warn));
                    }
                    let mut lose = false;
                    foot(ui, |ui| lose = ui.add(danger(t!("Discard the changes"))).clicked(), |ui| {
                        answered |= ui.add(main(t!("Cancel"))).clicked();
                    });
                    if lose {
                        answered = true;
                        self.discard_all();
                    }
                }).1
            }
            Ask::Changed(file) => {
                let about = t!("Another program has changed it, and here it has unsaved changes. If yours is kept, saving asks again.");
                dialog(ctx, "ask", 560.0, Head { icon: icon::WARNING, shade: look().warn, title: t!("The file has changed on the disk"), about }, |ui| {
                    dialog_ui::files(ui, std::slice::from_ref(file), home.as_deref());
                    let mut again = false;
                    foot(ui, |ui| again = ui.add(danger(t!("Read it again"))).on_hover_text(t!("The changes made here are lost")).clicked(), |ui| {
                        answered |= ui.add(main(t!("Go on with mine"))).clicked();
                    });
                    if again {
                        answered = true;
                        self.typing = None;
                        self.drafts.retain(|d| draft_file(&d.place) != Some(file.as_path()));
                        self.step = None;
                        if let Err(e) = self.rearrange(|s| s.session.reload(file)) {
                            self.message = Some((false, e));
                        }
                        self.catalog = None;
                        self.reread_script();
                    }
                }).1
            }
            Ask::Conflict(file, next) => {
                let about = t!("Another program changed it after it was opened here. It has not been saved.");
                dialog(ctx, "ask", 520.0, Head { icon: icon::WARNING, shade: look().warn, title: t!("The file has changed on the disk"), about }, |ui| {
                    dialog_ui::files(ui, std::slice::from_ref(file), home.as_deref());
                    let (mut again, mut mine) = (false, false);
                    foot(ui, |ui| mine = ui.add(danger(t!("Save mine"))).on_hover_text(t!("The changes of the other program are lost")).clicked(), |ui| {
                        again = ui.add(main(t!("Read it again"))).on_hover_text(t!("The changes made here are lost")).clicked();
                        answered |= ui.add(other(t!("Cancel"))).clicked();
                    });
                    if again {
                        answered = true;
                        self.step = None;
                        if let Err(e) = self.session.reload(file) {
                            self.message = Some((false, e));
                        }
                    } else if mine {
                        answered = true;
                        match self.session.save(file, true) {
                            Ok(()) => self.save_all(next.clone()),
                            Err(Problem::Other(e)) => self.message = Some((false, e)),
                            Err(Problem::ChangedOnDisk(_)) => {}
                        }
                    }
                }).1
            }
        };
        answered |= leave;
        // Saving may have asked something else.
        if !answered {
            self.ask = Some(ask);
        }
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;
