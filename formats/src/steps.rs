//! New steps. Each one has the shape that TestComplete gives to the steps of its kind in the real suites
//! (`templates.xml`, taken from them), and the tests check that it keeps being so.

use crate::languages::Language;
use crate::keyword::{Declared, Format, Kind};
use crate::namemap::Map;
use crate::suite::{Listed, Project};
use crate::syntax::{Expr, Literal, Unit};
use crate::xml::{Doc, escape};
use std::collections::HashMap;
use std::path::Path;

const TEMPLATES: &str = include_str!("templates.xml");

/// Steps that can be created without anything else, by groups: identifier and name.
/// Identifier, name in TestComplete and what it does.
pub type Offer = (&'static str, &'static str, &'static str);

pub const MENU: [(&str, &[Offer]); 6] = [
    (n!("On-screen action"), &[
        ("click", "Click", n!("Click¦grid")), ("button", "ClickButton", n!("Press a button")), ("double-click", "DblClick", n!("Double-click¦grid")), ("write", "SetText", n!("Type a text")),
        ("keys", "Keys", n!("Press keys¦menu")), ("choose", "ClickItem", n!("Choose an item")), ("check-box", n!("ClickButton with state"), n!("Check a check box")), ("tab", "ClickTab", n!("Open a tab")),
        ("cell", "ClickCell", n!("Click a cell")), ("double-cell", "DblClickCell", n!("Double-click a cell")), ("header", "ClickColumnHeader", n!("Click the title of a column")),
        ("choose-at", "ClickItemXY", n!("Click at a point of an item")), ("select", "SelectItem", n!("Select an item")), ("menu", "PopupMenu", n!("Choose in the popup menu")),
        ("right-click", "ClickR", n!("Click with the right button")), ("hover", "HoverMouse", n!("Put the mouse over it")), ("drag", "Drag", n!("Drag")), ("wheel", "MouseWheel", n!("Turn the wheel")),
        ("focus", "SetFocus", n!("Set the focus")), ("unfocus", "RemoveFocus", n!("Remove the focus")), ("clear", "Clear", n!("Empty it")), ("set-checked", "SetChecked", n!("Check or uncheck")),
        ("front", "BringToFront", n!("Bring to the front")), ("activate", "Activate", n!("Activate the window")), ("close", "Close", n!("Close the window")),
        ("wait-property", "WaitProperty", n!("Wait for a property")),
        ("run-app", "Run TestedApp", n!("Open a program of the project")), ("close-process", "Close Process", n!("Close a program")), ("image", "Image Based Action", n!("Click where a picture is")), ("ocr", "OCR Action", n!("Click where a text is read")),
        ("find-object", "Find Object", n!("Look for an object by its properties")),
    ]),
    (n!("Check¦group"), &[("check-property", "Property Checkpoint", n!("Check a property")), ("check-table", "Table Checkpoint", n!("Compare with a table")), ("check-picture", "Region Checkpoint", n!("Compare with a picture")),
        ("compare", "Compare Properties", n!("Compare two values")), ("check-file", "File Checkpoint", n!("Compare with a file")), ("check-xml", "XML Checkpoint", n!("Compare with an XML document")),
        ("check-ocr", "OCR Checkpoint", n!("Check the text that is read in a control"))]),
    ("Control", &[
        ("if", "If", n!("If a condition is met")), ("if-object", "If Object", n!("If an object is visible")), ("else", "Else", n!("If not")), ("while", "While", n!("While it is met")),
        ("for", "For", n!("Repeat counting")), ("data-loop", "Data-Driven Loop", n!("Repeat with each row of some data")), ("label", "Label", n!("A place to jump to")), ("go-to", "Go to Label", n!("Jump to a label")), ("stop", "Stop Execution", n!("Stop the test")), ("return", "Return", n!("End and return a value")),
        ("try", "Try", n!("Try, whatever goes wrong")), ("catch", "Catch", n!("Do only when the Try goes wrong")), ("finally", "Finally", n!("Always do, after a Try")),
    ]),
    (n!("Data and waits"), &[("set-variable", "Set Variable", n!("Store in a variable")), ("delay", "Delay", n!("Wait for some time")), ("code", "Code Snippet", n!("Run code"))]),
    (n!("Files, requests and times"), &[
        ("load-file", "Load from File", n!("Read a text file")),
        ("save-file", "Save to File", n!("Write a text file")),
        ("compare-files", "Compare Files", n!("Compare two files")), ("compare-pictures", "Compare Pictures", n!("Compare two pictures")),
        ("request", "Send Request", n!("Make an HTTP request")),
        ("counter-start", "Performance - Start", n!("Begin to count time")),
        ("counter-check", "Performance - Check", n!("Check the time that has passed")),
        ("counter-value", "Performance - Get Value", n!("Take the time that has passed")),
        ("group-time", "Performance - Group Check", n!("Do some steps in less than a time")),
        ("excel-read", "Excel - Read Value", n!("Read a cell of an Excel file")),
        ("excel-write", "Excel - Write Value", n!("Write a cell of an Excel file")),
        ("excel-row", "Excel - Add Row", n!("Add a row to an Excel file")),
        ("check-excel", "Excel Checkpoint", n!("Compare with an Excel file")),
        ("pdf-text", "PDF to Text", n!("Read the text of a PDF")), ("check-pdf", "PDF Checkpoint", n!("Compare the text of a PDF")),
    ]),
    (n!("Notes and log"), &[
        ("comment", "Comment", n!("Comment")), ("group", "Group", n!("Group")), ("message", "Log Message", n!("Write in the log¦menu")), ("event", "Log Event", n!("Write an event")),
        ("warning", "Log Warning", n!("Give a warning")), ("error", "Log Error", n!("Give an error")), ("open-folder", "Append Log Folder", n!("Open a log folder")),
        ("close-folder", "Pop Log Folder", n!("Close the log folder")),
        ("screenshot", "Post Screenshot", n!("Put a picture in the log")), ("log-attributes", "Log Attributes", n!("How the messages of the log look from here on")),
        ("push-indicator", "Push Indicator Text", n!("Say something in the status window")), ("pop-indicator", "Pop Indicator Text", n!("Give back its previous text to the status window")),
    ]),
];

/// What a step is, before what it does in particular: identifier of one that is so, its name in TestComplete and what it is for. The operation on
/// an object, or the kind of message, is chosen later in the step. `test` and `routine` ask first which one.
pub const KINDS: [Offer; 59] = [
    ("click", "On-Screen Action", n!("Do something in a control: click, type, choose…")),
    ("call", "Call Object Method", n!("Call a method of any object, such as aqDateTime or Log")),
    ("menu", "Menu Action", n!("Choose in the popup menu")),
    ("test", "Run Keyword Test", n!("Do another test")),
    ("routine", "Run Script Routine", n!("Run a script routine")),
    ("run-tags", "Run Test", n!("Do the tests with some tags")),
    ("run-app", "Run TestedApp", n!("Open a program of the project")),
    ("close-process", "Process Action", n!("Close a program, or ask something about it")),
    ("code", "Run Code Snippet", n!("Run code")),
    ("image", "Image Based Action", n!("Do something in a control that is found by its picture")),
    ("ocr", "OCR Action", n!("Do something where a text is read, also one that is only drawn")),
    ("check-property", "Property Checkpoint", n!("Check a property")),
    ("check-table", "Table Checkpoint", n!("Compare with a table")),
    ("check-picture", "Region Checkpoint", n!("Compare with a picture")),
    ("check-file", "File Checkpoint", n!("Compare with a file")),
    ("check-xml", "XML Checkpoint", n!("Compare with an XML document")),
    ("check-db", "Database Table Checkpoint", n!("Compare with the rows of a database")),
    ("compare", "Compare Properties", n!("Compare two values")),
    ("if-object", "If Object", n!("If an object is visible")),
    ("if", "If ... Then", n!("If a condition is met")),
    ("else", "Else", n!("If not")),
    ("while", "While Loop", n!("While it is met")),
    ("for", "For Loop", n!("Repeat counting")),
    ("data-loop", "Data-Driven Loop", n!("Repeat with each row of some data")),
    ("label", "Label", n!("A place to jump to")),
    ("go-to", "Go to Label", n!("Jump to a label")),
    ("try", "Try", n!("Try, whatever goes wrong")),
    ("catch", "Catch", n!("Do only when the Try goes wrong")),
    ("finally", "Finally", n!("Always do, after a Try")),
    ("set-variable", "Set Variable Value", n!("Store in a variable")),
    ("delay", "Delay", n!("Wait for some time")),
    ("comment", "Comment", n!("Comment")),
    ("group", "Group", n!("Group")),
    ("message", "Log", n!("Write a message, an event, a warning or an error")),
    ("open-folder", "Append Log Folder", n!("Open a log folder")),
    ("close-folder", "Pop Log Folder", n!("Close the log folder")),
    ("stop", "Stop Execution", n!("Stop the test")),
    ("return", "Return", n!("End and return a value")),
    ("load-file", "Load from File", n!("Read a text file")),
    ("save-file", "Save to File", n!("Write a text file")),
    ("compare-files", "Compare Files", n!("Compare two files")),
    ("compare-pictures", "Compare Pictures", n!("Compare two pictures")),
    ("request", "Send Request", n!("Make an HTTP request")),
    ("counter-start", "Performance - Start", n!("Begin to count time")),
    ("counter-check", "Performance - Check", n!("Check the time that has passed")),
    ("counter-value", "Performance - Get Value", n!("Take the time that has passed")),
    ("group-time", "Performance - Group Check", n!("Do some steps in less than a time")),
    ("excel-read", "Excel - Read Value", n!("Read a cell of an Excel file")),
    ("excel-write", "Excel - Write Value", n!("Write a cell of an Excel file")),
    ("excel-row", "Excel - Add Row", n!("Add a row to an Excel file")),
    ("check-excel", "Excel Checkpoint", n!("Compare with an Excel file")),
    ("find-object", "Find Object", n!("Look for an object by its properties")),
    ("screenshot", "Post Screenshot", n!("Put a picture in the log")),
    ("log-attributes", "Log Attributes", n!("How the messages of the log look from here on")),
    ("push-indicator", "Push Indicator Text", n!("Say something in the status window")),
    ("pop-indicator", "Pop Indicator Text", n!("Give back its previous text to the status window")),
    ("pdf-text", "PDF to Text", n!("Read the text of a PDF")),
    ("check-pdf", "PDF Checkpoint", n!("Compare the text of a PDF")),
    ("check-ocr", "OCR Checkpoint", n!("Check the text that is read in a control")),
];

/// The groups of `KINDS`, with the names and the order of TestComplete.
pub const GROUPS: [(&str, &[&str]); 8] = [
    ("Test Actions", &["click", "run-app", "menu", "close-process", "test", "routine", "run-tags", "code", "call", "image", "ocr", "find-object", "if-object"]),
    ("Logging", &["message", "open-folder", "close-folder", "screenshot", "log-attributes"]),
    ("Checkpoints", &["check-property", "check-table", "check-picture", "check-file", "check-xml", "check-db", "check-pdf", "check-ocr", "compare", "compare-files", "compare-pictures"]),
    ("Statements", &["if", "else", "for", "while", "label", "go-to", "set-variable", "stop", "return", "try", "catch", "finally", "group"]),
    ("Miscellaneous", &["comment", "delay", "push-indicator", "pop-indicator"]),
    ("Performance", &["counter-start", "counter-check", "counter-value", "group-time"]),
    ("Data Access", &["data-loop", "load-file", "save-file", "pdf-text", "request"]),
    ("Excel", &["excel-read", "excel-write", "excel-row", "check-excel"]),
];

/// Each group with its kinds of step.
pub fn groups() -> impl Iterator<Item = (&'static str, Vec<&'static Offer>)> {
    GROUPS.iter().map(|(name, ids)| (*name, ids.iter().filter_map(|id| KINDS.iter().find(|k| k.0 == *id)).collect()))
}

/// How many of the kinds of step that are offered first there are always.
pub const FREQUENT: usize = 10;

/// The kinds of step to offer first: the last ones that were used; then, those that are more times in a test and in its suite, and at the end any other,
/// until there are `FREQUENT`.
pub fn frequent(last: &[String], test: &HashMap<&'static str, usize>, suite: &HashMap<&'static str, usize>) -> Vec<&'static Offer> {
    let by_times = |times: &HashMap<&'static str, usize>| {
        let mut all: Vec<&'static Offer> = KINDS.iter().filter(|k| times.contains_key(k.0)).collect();
        // The order of the list, when they are the same times.
        all.sort_by_key(|k| std::cmp::Reverse(times[k.0]));
        all
    };
    let mut out: Vec<&'static Offer> = Vec::new();
    for k in last.iter().filter_map(|id| KINDS.iter().find(|k| k.0 == id)).chain(by_times(test)).chain(by_times(suite)).chain(&KINDS) {
        if out.len() < FREQUENT && !out.iter().any(|o| o.0 == k.0) {
            out.push(k);
        }
    }
    out
}

/// How many steps of each kind a test has.
pub fn count_kinds(test: &crate::keyword::KeywordTest, times: &mut HashMap<&'static str, usize>) {
    test.visit(&mut |s| if let Some(id) = kind_of(&s.kind) { *times.entry(id).or_default() += 1 });
}

/// The one of `KINDS` that a step is.
pub fn kind_of(kind: &Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Action { call: true, .. } => "call",
        Kind::Action { .. } => "click",
        Kind::Menu(_) => "menu",
        Kind::RunApp(_) => "run-app",
        Kind::CheckProperty => "check-property",
        Kind::CompareProperty => "compare",
        Kind::CheckFile(_) => "check-file",
        Kind::CheckXml(_) => "check-xml",
        Kind::CheckDb(_) => "check-db",
        Kind::Process { .. } => "close-process",
        Kind::Image { .. } => "image",
        Kind::Ocr { .. } => "ocr",
        Kind::CheckOcr => "check-ocr",
        Kind::FindObject { .. } => "find-object",
        Kind::Screenshot => "screenshot",
        Kind::LogAttributes => "log-attributes",
        Kind::PushIndicator => "push-indicator",
        Kind::PopIndicator => "pop-indicator",
        Kind::Try => "try",
        Kind::Load => "load-file",
        Kind::Save => "save-file",
        Kind::CompareFiles => "compare-files",
        Kind::ComparePictures => "compare-pictures",
        Kind::Request => "request",
        Kind::CounterStart => "counter-start",
        Kind::CounterCheck => "counter-check",
        Kind::CounterValue => "counter-value",
        Kind::GroupTime => "group-time",
        Kind::ExcelRead => "excel-read",
        Kind::ExcelWrite => "excel-write",
        Kind::ExcelRow => "excel-row",
        Kind::CheckExcel(_) => "check-excel",
        Kind::PdfText => "pdf-text",
        Kind::CheckPdf(_) => "check-pdf",
        Kind::DataLoop(_) => "data-loop",
        Kind::Label(_) => "label",
        Kind::GoTo(_) => "go-to",
        Kind::Catch => "catch",
        Kind::Finally => "finally",
        Kind::CheckTable(_) => "check-table",
        Kind::CheckPicture(_) => "check-picture",
        Kind::If => "if",
        Kind::IfObject(_) => "if-object",
        Kind::Else => "else",
        Kind::While => "while",
        Kind::For => "for",
        Kind::Stop => "stop",
        Kind::Return => "return",
        Kind::SetVariable(_) => "set-variable",
        Kind::Delay => "delay",
        Kind::Code => "code",
        Kind::Comment => "comment",
        Kind::Group => "group",
        Kind::Message(_) => "message",
        Kind::PushFolder => "open-folder",
        Kind::PopFolder => "close-folder",
        Kind::Keyword(_) => "test",
        Kind::Script { .. } => "routine",
        Kind::Tagged(_) => "run-tags",
        _ => return None,
    })
}

/// How a step is called: as in TestComplete, whatever the language is.
pub fn named(o: &Offer) -> &'static str {
    if o.0 == "check-box" { t!(o.1) } else { o.1 }
}

/// Operations that a step on an object can do, to change one for another: those of the first group that need only the object.
pub fn methods() -> impl Iterator<Item = &'static Offer> {
    MENU[0].1.iter().filter(|o| !["run-app", "menu", "close-process", "image", "ocr", "find-object"].contains(&o.0))
}

/// What a new step takes from the place where it is added.
#[derive(Debug, Clone, Default)]
pub struct Near {
    /// Object of a step close to it.
    pub object: Option<String>,
    pub variable: Option<String>,
    pub table: Option<String>,
    /// First picture of the project.
    pub picture: Option<String>,
    /// First program of the project.
    pub app: Option<String>,
    /// First file of the project.
    pub file: Option<String>,
    /// First one that keeps the text of a PDF.
    pub pdf: Option<String>,
    /// First XML document of the project.
    pub xml: Option<String>,
    /// First rows of a database of the project.
    pub database: Option<String>,
    /// First variable that is a table, first label, and how a new one can be called.
    pub rows: Option<String>,
    pub label: Option<String>,
    pub new_label: Option<String>,
    /// Name of the process of a program.
    pub process: Option<String>,
    /// First control of the first set of pictures: the set, and itself.
    pub image: Option<(String, String)>,
}

/// A new step as text, without indentation.
pub fn create(id: &str, near: &Near) -> Result<String, String> {
    if id == "call" {
        return call_member("aqDateTime", "Today");
    }
    if id == "ocr" {
        return of_ocr(near.object.as_deref().unwrap_or("Aliases"), "Click");
    }
    // In some languages an object ends in `;`, but not as a value.
    let object = near.object.as_deref().map(|o| if id == "check-ocr" { o.trim().trim_end_matches(';').into() } else { o.to_string() });
    template(id, &Near { object, ..near.clone() })
}

fn template(id: &str, near: &Near) -> Result<String, String> {
    let xml = roxmltree::Document::parse(TEMPLATES).expect("the templates are part of the program");
    let step = xml.descendants().find(|n| n.attribute("Id") == Some(id)).and_then(|n| n.first_element_child()).ok_or(t!("unknown step"))?;
    let start = TEMPLATES[..step.range().start].rfind('\n').map_or(0, |i| i + 1);
    let depth = step.range().start - start;
    let (set, image) = near.image.clone().unzip();
    let mut text = TEMPLATES[start..step.range().end].lines().map(|l| &l[depth..]).collect::<Vec<_>>().join("\n");
    for (mark, value, missing) in [
        ("@object", &near.object, None),
        ("@variable", &near.variable, Some(t!("a variable has to be added to the test first"))),
        ("@name", &near.table, Some(t!("the project has no tables"))),
        ("@picture", &near.picture, Some(t!("the project has no pictures in Regions"))),
        ("@app", &near.app, Some(t!("the project has no programs in TestedApps"))),
        ("@file", &near.file, Some(t!("the project has no files in Files"))),
        ("@pdf", &near.pdf, Some(t!("the project has no text of a PDF in Files"))),
        ("@rows", &near.rows, Some(t!("the test needs first a variable with data: it is added in the \"Variables\" tab, with \"Data…\""))),
        ("@label", &near.label, Some(t!("the test has no labels: a \"Label\" step has to be added first"))),
        ("@new", &near.new_label.clone().or(Some("Label1".into())), None),
        ("@xml", &near.xml, Some(t!("the project has no documents in XML"))),
        ("@database", &near.database, Some(t!("the project has no rows of databases in DBTables"))),
        ("@process", &near.process, Some(t!("the project has no programs in TestedApps"))),
        ("@set", &set, Some(t!("the project has no pictures in its image repository"))),
        ("@image", &image, None),
    ] {
        if text.contains(mark) {
            let value = match (value, missing) {
                (Some(v), _) => v.as_str(),
                (None, Some(why)) => return Err(why.into()),
                (None, None) => "Aliases",
            };
            text = text.replace(mark, &escape(value));
        }
    }
    Ok(text)
}

/// What a step can ask to a process, as TestComplete offers it: its name, how TestComplete describes it and what it is here. Those that only say something end
/// in `[Get]` there.
pub const OF_PROCESS: [Offer; 15] = [
    ("Close", "", n!("Close a program")),
    ("Terminate", "Terminates the process.", n!("End it, without asking")),
    ("CommandLine", "The command line passed to the process at the moment of the process creation.", n!("With which command line it was opened")),
    ("CPUUsage", "The approximate percentage of time the CPU is currently spending for the process execution.", n!("How much of the processor it uses, in %")),
    ("FileVersionInfo", "Specifies the version information of the executable that started the process.", n!("Version of its file")),
    ("HandleCount", "Returns the number of used handles in the process.", n!("Handles that it has open")),
    ("Index", "Indicates the process index among other processes started by the same application.", n!("Its number among those of the same program")),
    ("MemUsage", "The amount of memory (in kilobytes) the process is currently using.", n!("Memory that it uses, in kB")),
    ("Path", "The path to the executable that started the process.", n!("Path of its file")),
    ("Priority", "Returns the process priority within the operating system.", n!("Its priority in Windows")),
    ("ProcessName", "Returns the process name which TestComplete uses to address the process.", n!("Its name")),
    ("ProcessType", "Specifies the code type of the process (x64 or x86).", n!("Whether it is x64 or x86")),
    ("SaveDumpToFile", "Saves the process dump to a file.", n!("Save its memory in a file, for a debugger")),
    ("ThreadCount", "Returns the number of active threads in the process.", n!("Threads that it has")),
    ("UserName", "The name of the user account that started the process.", n!("Who opened it")),
];

/// A new step on a process, that does something else than closing it.
pub fn of_process(name: &str, action: &str) -> Result<String, String> {
    if action.eq_ignore_ascii_case("Close") {
        return create("close-process", &Near { process: Some(name.into()), ..Default::default() });
    }
    let (own, does, _) = OF_PROCESS.iter().find(|a| a.0.eq_ignore_ascii_case(action)).ok_or(t!("unknown step"))?;
    if *own == "SaveDumpToFile" {
        let list = [("FileName".to_string(), 8, Initial { kind: 6, value: String::new(), variant: 8 }), ("FullMemory".to_string(), 11, Initial { kind: 7, value: "False".into(), variant: 11 })];
        return Ok(call("180A2D9C-07CF-406C-A3AD-F5F88281A719", &format!("Description=\"{}\" Action=\"{own}\" Process=\"{}\" Index=\"1\"", escape(does), escape(name)), &list));
    }
    let kind = if *own == "Terminate" { "" } else { " InvokeKind=\"1\"" };
    Ok(format!("<Operation Type=\"{{180A2D9C-07CF-406C-A3AD-F5F88281A719}}\">\n\t<Data Description=\"{}\" Action=\"{own}\"{kind} Process=\"{}\" Index=\"1\" />\n</Operation>", escape(does), escape(name)))
}

/// What a step can do with a control that is found by its picture.
pub const OF_IMAGE: [Offer; 12] = [
    ("Click", "Simulates a single click with the left mouse button on the UI element specified by this image within the search area.", n!("Click¦grid")),
    ("ClickR", "Simulates a single click with the right mouse button on the UI element specified by this image within the search area.", n!("Click with the right button")),
    ("ClickM", "Simulates a single click with the middle mouse button on the UI element specified by this image within the search area.", n!("Click with the middle button")),
    ("DblClick", "Simulates a double click with the left mouse button on the UI element specified by this image within the search area.", n!("Double-click¦grid")),
    ("DblClickR", "Simulates a double click with the right mouse button on the UI element specified by this image within the search area.", n!("Double-click with the right button")),
    ("DblClickM", "Simulates a double click with the middle mouse button on the UI element specified by this image within the search area.", n!("Double-click with the middle button")),
    ("HoverMouse", "Simulates hovering the mouse pointer over the UI element specified by this image within the search area.", n!("Put the mouse over it")),
    ("Drag", "Simulates dragging with the left mouse button over the UI element specified by this image within the search area.", n!("Drag")),
    ("DragR", "Simulates dragging with the right mouse button over the UI element specified by this image within the search area.", n!("Drag with the right button")),
    ("DragM", "Simulates dragging with the middle mouse button over the UI element specified by this image within the search area.", n!("Drag with the middle button")),
    ("Exists", "Returns whether the search area contains this image.", n!("Whether it is seen")),
    ("FindPosition", "Returns the rectangular area of this image if it was found within the search area, or NULL if it was not found.", n!("Where it is")),
];

/// A new step on a control that is found by its picture.
pub fn of_image(set: &str, item: &str, action: &str) -> Result<String, String> {
    let (own, does, _) = OF_IMAGE.iter().find(|a| a.0.eq_ignore_ascii_case(action)).ok_or(t!("unknown step"))?;
    let step = create("image", &Near { image: Some((set.into(), item.into())), ..Default::default() })?.replace(OF_IMAGE[0].1, does).replace("Action=\"Click\"", &format!("Action=\"{own}\""));
    let only = |names: &[&str]| step.lines().filter(|l| !names.iter().any(|n| l.contains(&format!("Name=\"{n}\"")))).collect::<Vec<_>>().join("\n");
    // The values of `Shift` are lines too.
    let shift = step.find("\t\t\t<Parameter Name=\"Shift\"").zip(step.find("\t\t\t<Parameter Name=\"SearchArea\"")).ok_or(t!("malformed step"))?;
    let keys = &step[shift.0..shift.1];
    Ok(match *own {
        "Exists" | "FindPosition" => only(&["X", "Y"]).replace(keys, ""),
        "HoverMouse" => step.replace(keys, ""),
        "Drag" | "DragR" | "DragM" => {
            let number = |name: &str, value: &str| format!("\t\t\t<Parameter Name=\"{name}\" DefVarType=\"3\" DefValueType=\"1\" DefValueValue=\"{value}\" VarType=\"3\" ValueType=\"1\" ValueValue=\"{value}\" />\n");
            step.replace(keys, &format!("{}{}{keys}", number("DragX", "0"), number("DragY", "0")))
        }
        _ => step,
    })
}

/// What a step can do with a text that is read, as TestComplete offers it, but for what is not done here: `DblClickM`, `DragM` and `DragR`.
pub const OF_OCR: [Offer; 11] = [
    ("Bounds", "", n!("Where it is")),
    ("Click", "", n!("Click¦grid")),
    ("ClickM", "", n!("Click with the middle button")),
    ("ClickNextTo", "", n!("Click next to the text")),
    ("ClickR", "", n!("Click with the right button")),
    ("DblClick", "", n!("Double-click¦grid")),
    ("DblClickR", "", n!("Double-click with the right button")),
    ("Drag", "", n!("Drag")),
    ("HoverMouse", "", n!("Put the mouse over it")),
    ("SendKeys", "", n!("Click next to the text and type")),
    ("Text", "", n!("All the text of its block")),
];

/// A new step on a text that is read in what is seen of an object. The template has the values of all the actions, and each one takes its own.
pub fn of_ocr(object: &str, action: &str) -> Result<String, String> {
    let (own, ..) = OF_OCR.iter().find(|a| a.0.eq_ignore_ascii_case(action)).ok_or(t!("unknown step"))?;
    let step = template("ocr", &Near { object: Some(object.trim().trim_end_matches(';').into()), ..Default::default() })?;
    let get = if ["Text", "Bounds"].contains(own) { " InvokeKind=\"1\"" } else { "" };
    let step = step.replacen(" TBlockIntType", &format!(" Action=\"{own}\"{get} TBlockIntType"), 1);
    let (from, to) = step.find("\t\t\t<Parameter Name=\"Keys\"").zip(step.find("\t\t</Parameters>")).ok_or(t!("malformed step"))?;
    // Each value goes from its line to that of the next one.
    let all: Vec<String> = step[from..to].split("\t\t\t<Parameter ").skip(1).map(|p| format!("\t\t\t<Parameter {p}")).collect();
    let wanted: &[&str] = match *own {
        "ClickNextTo" => &["Direction", "Offset"],
        "SendKeys" => &["Keys", "Direction", "Offset"],
        "HoverMouse" => &["ClientX", "ClientY"],
        "Drag" => &["x", "y", "ToX", "ToY", "Shift"],
        "Text" | "Bounds" => &[],
        _ => &["x", "y", "Shift"],
    };
    let mut more: String = wanted.iter().filter_map(|n| all.iter().find(|p| p.contains(&format!("Name=\"{n}\"")))).cloned().collect();
    if *own == "Drag" {
        // There its point has to be given.
        more = more.replace(" DefValueType=\"1\" DefValueValue=\"-1\"", "").replace("ValueValue=\"-1\"", "ValueValue=\"0\"");
    }
    Ok(format!("{}{more}{}", &step[..from], &step[to..]))
}

/// A new step that looks for an object and does with it what the step `id`, of those of `methods`, does; without `id`, it asks whether it exists.
pub fn found(id: Option<&str>, object: &str) -> Result<String, String> {
    let near = Near { object: Some(object.into()), ..Default::default() };
    let own = create("find-object", &near)?;
    let Some(id) = id else { return Ok(own) };
    let action = create(id, &near)?;
    let list = own.find("\t\t<PropertyList>").zip(own.find("\t</Data>")).map(|(a, b)| &own[a..b]).ok_or(t!("malformed step"))?;
    let kind = |t: &str| t.split('"').nth(1).unwrap_or("").to_string();
    Ok(action.replacen(&kind(&action), &kind(&own), 1).replacen("\t</Data>", &format!("{list}\t</Data>"), 1))
}

/// Value for a parameter of a new step.
#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    Number(i64),
    Truth(bool),
    Text(String),
}

/// A new step of code.
pub fn code(code: &str) -> Result<String, String> {
    Ok(create("code", &Near::default())?.replacen("CodeExpression=\"\"", &format!("CodeExpression=\"{}\"", escape(code)), 1))
}

/// A box of WinForms with a state: in TestComplete its `ClickButton` takes none, and it is `wState` what is changed.
pub fn state_of_box(object: &str, checked: bool, language: Option<Language>) -> Result<String, String> {
    let state = if checked { "cbChecked" } else { "cbUnchecked" };
    code(&match language {
        None => format!("{object}.wState := {state};"),
        Some(Language::JavaScript | Language::JScript | Language::CSharpScript | Language::CppScript) => format!("{object}.wState = {state};"),
        // There a snippet is an expression: Python does not take an assignment, and in VBScript it only compares, without saying anything.
        Some(Language::VBScript | Language::Python) => format!("aqObject.SetPropertyValue({object}, \"wState\", {state})"),
    })
}

/// What is chosen in a menu that is reached by a member of what has it: `Form.StripMainMenu.Click('File|New')`.
pub fn main_menu(object: &str, member: &str, item: &str, language: Option<Language>) -> Result<String, String> {
    let item = crate::languages::quoted(language, item);
    code(&match language {
        Some(Language::VBScript | Language::Python) => format!("{object}.{member}.Click({item})"),
        _ => format!("{object}.{member}.Click({item});"),
    })
}

/// A new step on an object, with some of its parameters by their name.
pub fn given(id: &str, object: &str, values: &[(String, Given)]) -> Result<String, String> {
    let mut text = create(id, &Near { object: Some(object.into()), ..Default::default() })?;
    for (name, value) in values {
        let start = text.find(&format!("<Parameter Name=\"{}\"", escape(name))).ok_or_else(|| tf!("that step has no {name}"; name = name))?;
        let end = start + text[start..].find('>').ok_or(t!("malformed step"))?;
        let mut tag = text[start..end].to_string();
        let mut put = |attribute: &str, value: &str| {
            let mark = format!(" {attribute}=\"");
            let Some(from) = tag.find(&mark).map(|i| i + mark.len()) else { return };
            let to = from + tag[from..].find('"').unwrap_or(0);
            tag.replace_range(from..to, value);
        };
        match value {
            // The state of a box is written with its name.
            Given::Number(n) if name == "State" => put("Expression", if *n == 0 { "cbUnchecked" } else { "cbChecked" }),
            Given::Number(n) => {
                put("VarType", "3");
                put("ValueType", "1");
                put("ValueValue", &n.to_string());
            }
            Given::Truth(b) => {
                put("VarType", "11");
                put("ValueType", "7");
                put("ValueValue", if *b { "True" } else { "False" });
            }
            Given::Text(t) => {
                let lines = t.contains(['\r', '\n']);
                put("VarType", "8");
                put("ValueType", if lines { "9" } else { "6" });
                put("ValueValue", &if lines { crate::xml::encode_hex(t) } else { escape(t) });
            }
        }
        text.replace_range(start..end, &tag);
    }
    Ok(text)
}

/// Type and value of a default, and the value the step starts with.
struct Initial {
    kind: u8,
    value: String,
    variant: u8,
}

fn parameters(list: &[(String, u8, Initial)]) -> String {
    let lines = list.iter().map(|(name, declared, d)| {
        let value = escape(&d.value);
        format!(
            "\t\t\t<Parameter Name=\"{}\" DefVarType=\"{declared}\" DefValueType=\"{}\" DefValueValue=\"{value}\" VarType=\"{}\" ValueType=\"{}\" ValueValue=\"{value}\" />\n",
            escape(name), d.kind, d.variant, d.kind,
        )
    });
    format!("\t\t<Parameters LangId=\"{{9E432E59-33EF-4EAA-95C6-63FC35AF69EE}}\">\n{}\t\t</Parameters>\n", lines.collect::<String>())
}

fn call(id: &str, attributes: &str, list: &[(String, u8, Initial)]) -> String {
    let data = if list.is_empty() { format!("\t<Data {attributes} />") } else { format!("\t<Data {attributes}>\n{}\t</Data>", parameters(list)) };
    format!("<Operation Type=\"{{{id}}}\">\n{data}\n</Operation>")
}

/// The methods of the objects of the scripts, as TestComplete says them: object, name and its parameters, or `=` when it is a property. `*` is any control.
const CALLS: &str = include_str!("calls.txt");

/// What can be called of an object, as it is written in a step.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    pub name: &'static str,
    pub parameters: Vec<&'static str>,
    /// It is not called: only its value is asked for.
    pub property: bool,
}

impl Member {
    /// `AddDays (InputDate, Days)`
    pub fn signature(&self) -> String {
        if self.property { self.name.into() } else { format!("{} ({})", self.name, self.parameters.join(", ")) }
    }
}

/// How many parameters a method of one of those objects takes at most. Nothing when it is not known, or when it takes as many as it is given.
pub fn most_parameters(object: &str, method: &str) -> Option<usize> {
    const ANY: [(&str, &str); 9] =
        [("runner", "callmethod"), ("runner", "callobjectmethodasync"), ("runner", "setobjectpropertyasync"), ("aqstring", "format"), ("aqobject", "callmethod"), ("aqobject", "raiseevent"), ("dll", "definetype"), ("dll", "definetypewithalignment"), ("dll", "callback")];
    static ALL: std::sync::LazyLock<std::collections::HashMap<(String, String), usize>> = std::sync::LazyLock::new(|| {
        callable().into_iter().flat_map(|o| members_of(o).into_iter().filter(|m| !m.property).map(move |m| ((o.to_lowercase(), m.name.to_lowercase()), m.parameters.len())))
            .filter(|(k, _)| !ANY.contains(&(k.0.as_str(), k.1.as_str()))).collect()
    });
    ALL.get(&(object.to_lowercase(), method.to_lowercase())).copied()
}

/// How many parameters the methods of the objects of the scripts need at least, in TestComplete 15.86. Those with a star are measured; of the rest it is
/// what nobody leaves out, and it may be one less than what they need: a call that is right is never taken for a wrong one.
const NEEDED: &[(&str, &str)] = &[
    ("aqString", "AddListItem:2* ChangeListItem:3* Compare:3* Concat:2* Contains:2* DeleteListItem:2* Find:2* FindLast:2* Format:1 GetChar:2* GetLength:1* GetListItem:2* GetListLength:1 Insert:3* Quote:1 Remove:3* Replace:3* \
        StrMatches:2* SubString:3* ToLower:1 ToUpper:1* Trim:1 Unquote:1"),
    ("aqConvert", "CurrencyToFormatStr:5* CurrencyToStr:1 DateTimeToFormatStr:2* DateTimeToStr:1* FloatToStr:1 IntToStr:1 StrToCurrency:1 StrToDate:1 StrToDateTime:1 StrToFloat:1 StrToInt:1* StrToInt64:1 StrToTime:1 \
        TimeIntervalToStr:1 VarToBool:1 VarToFloat:1 VarToInt:1 VarToStr:1*"),
    ("aqDateTime", "AddDays:2* AddHours:2 AddMinutes:2 AddMonths:2 AddSeconds:2 AddTime:5* Compare:2* GetDay:1 GetDayOfWeek:1 GetDayOfYear:1 GetHours:1 GetMinutes:1 GetMonth:1 GetSeconds:1 GetYear:1* IsLeapYear:1* \
        SetDateElements:3* SetDateTimeElements:6* SetTimeElements:3* TimeInterval:2*"),
    ("aqFile", "Compare:2 Copy:2 Create:1 Delete:1 Exists:1* GetCreationTime:1 GetFileAttributes:1 GetLastAccessTime:1 GetLastWriteTime:1 GetSize:1 Move:2 OpenBinaryFile:1 OpenTextFile:1 ReadWholeTextFile:2* Rename:2 \
        SetCreationTime:2 SetFileAttributes:2 SetLastAccessTime:2 SetLastWriteTime:2 WriteToTextFile:2"),
    ("aqFileSystem", "ChangeAttributes:2 CheckAttributes:2* CopyFile:2 CopyFolder:2 CreateFolder:1 DeleteFile:1 DeleteFolder:1 Exists:1* ExpandFileName:1 FindFiles:2* FindFolders:2* GetFileDrive:1 GetFileExtension:1 GetFileFolder:1 \
        GetFileInfo:1 GetFileName:1* GetFileNameWithoutExtension:1 GetFolderInfo:1 MoveFile:2 MoveFolder:2 RenameFile:2 RenameFolder:2 SetCurrentFolder:1 GetRelativePath:2*"),
    ("aqObject", "CheckProperty:4* CompareProperty:3* GetPropertyValue:2 GetVarType:1* IsSupported:2* SetPropertyValue:2*"),
    ("aqUtils", "Delay:1* IsValidIdent:1* SysErrorMessage:1*"),
    ("aqEnvironment", "GetEnvironmentVariable:1* GetLocaleInfo:2*"),
];

/// How many parameters a method of one of those objects needs, as far as it is known.
pub fn fewest_parameters(object: &str, method: &str) -> usize {
    static ALL: std::sync::LazyLock<std::collections::HashMap<(String, String), usize>> = std::sync::LazyLock::new(|| {
        NEEDED.iter().flat_map(|(o, all)| all.split_whitespace().filter_map(move |m| {
            let (name, n) = m.trim_end_matches('*').split_once(':')?;
            Some(((o.to_lowercase(), name.to_lowercase()), n.parse().ok()?))
        })).collect()
    });
    ALL.get(&(object.to_lowercase(), method.to_lowercase())).copied().unwrap_or(0)
}

/// The objects whose methods are known.
pub fn callable() -> Vec<&'static str> {
    let mut out: Vec<&str> = CALLS.lines().filter_map(|l| l.split('\t').next()).filter(|o| !["*", "Sys.Process"].contains(o)).collect();
    out.dedup();
    out
}

/// What can be called of an object. Of a control, what all of them have.
pub fn members_of(object: &str) -> Vec<Member> {
    let object = object.trim().trim_end_matches(';').trim();
    let low = object.to_lowercase();
    let known = callable().into_iter().find(|o| o.eq_ignore_ascii_case(object));
    let own = known.unwrap_or(if low.starts_with("sys.process(") && low.ends_with(')') && low.matches('(').count() == 1 { "Sys.Process" } else { "*" });
    CALLS.lines().filter_map(|l| {
        let mut parts = l.split('\t');
        let (o, name, list) = (parts.next()?, parts.next()?, parts.next().unwrap_or(""));
        (o == own).then(|| Member { name, property: list == "=", parameters: list.split(',').filter(|p| !p.is_empty() && *p != "=").collect() })
    }).collect()
}

/// A new step that calls a method of an object. Its parameters begin without a value: of which type they are is not known.
pub fn call_member(object: &str, member: &str) -> Result<String, String> {
    let m = members_of(object).into_iter().find(|m| m.name.eq_ignore_ascii_case(member)).ok_or(tf!("{object} does not have {member}"; object = object, member = member))?;
    let list: String = m.parameters.iter().map(|p| format!("\t\t\t<Parameter Name=\"{p}\" DefVarType=\"12\" VarType=\"12\" ValueType=\"0\" ValueValue=\"0\" />\n")).collect();
    let list = if list.is_empty() { list } else { format!("\t\t<Parameters LangId=\"{{9E432E59-33EF-4EAA-95C6-63FC35AF69EE}}\">\n{list}\t\t</Parameters>\n") };
    Ok(format!(
        "<Operation Type=\"{{CAAA7522-FB54-4521-BF2F-29D327FC9341}}\">\n\t<Data Description=\"Calls {} of the object.\" Action=\"{0}\"{}>\n{list}\t\t<ObjectSyntax LangId=\"{{9E432E59-33EF-4EAA-95C6-63FC35AF69EE}}\" Code=\"{}\" />\n\t</Data>\n</Operation>",
        m.name, if m.property { " InvokeKind=\"1\"" } else { "" }, escape(object.trim().trim_end_matches(';')),
    ))
}

/// A step that runs another keyword test, with its parameters at their defaults.
pub fn call_test(name: &str, declared: &[Declared]) -> String {
    let list: Vec<_> = declared.iter().map(|d| {
        let (kind, variant) = match d.field.format {
            Format::Int => (1, 3),
            Format::Float | Format::FloatComma => (3, 5),
            Format::Bool => (7, 11),
            _ => (6, 8),
        };
        // TestComplete declares the decimals of a call as "any type".
        let declared = if variant == 5 { 12 } else { variant };
        let encoded = kind == 6 && d.field.value.contains(|c: char| c.is_control());
        let default = if encoded { Initial { kind: 9, value: crate::xml::encode_hex(&d.field.value), variant } } else { Initial { kind, value: d.field.value.clone(), variant } };
        (d.field.name.clone(), declared, default)
    }).collect();
    call("E8089E1C-53BC-4D9C-A69D-7CDDB49422CB", &format!("Description=\"Runs a keyword test.\" TestName=\"{}\"", escape(name)), &list)
}

/// A routine that a test can run.
#[derive(Debug, Clone)]
pub struct Routine {
    pub unit: String,
    pub name: String,
    parameters: Vec<(String, Option<Literal>)>,
}

impl Routine {
    /// How many parameters it has.
    pub fn arity(&self) -> usize {
        self.parameters.len()
    }

    pub fn signature(&self) -> String {
        format!("{}.{}({})", self.unit, self.name, self.parameters.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", "))
    }
}

/// Default value of a parameter: a literal or a constant of its unit.
fn constant(unit: &Unit, e: &Expr) -> Option<Literal> {
    match e {
        Expr::Lit(v) => Some(v.clone()),
        Expr::Unary("-", e) => match constant(unit, e)? {
            Literal::Int(i) => Some(Literal::Int(-i)),
            Literal::Float(f) => Some(Literal::Float(-f)),
            _ => None,
        },
        Expr::Name(n) => constant(unit, unit.globals.iter().find(|g| g.name.eq_ignore_ascii_case(n))?.value.as_ref()?),
        _ => None,
    }
}

pub fn read_script(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // The comments of the old ones are in the code page of Windows; what is read here is plain ASCII.
    Ok(String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect()))
}

pub fn routines(script: &Listed) -> Result<Vec<Routine>, String> {
    routines_in(script, &read_script(&script.path)?)
}

fn routines_in(script: &Listed, text: &str) -> Result<Vec<Routine>, String> {
    let unit = crate::languages::unit(&script.path, &script.name, text).map_err(|e| format!("{}: {e}", script.path.display()))?;
    Ok(unit.routines.iter().map(|r| Routine {
        unit: script.name.clone(), name: r.name.clone(),
        parameters: r.params.iter().map(|p| (p.name.clone(), p.default.as_ref().map(|d| constant(&unit, d).unwrap_or(Literal::Empty)))).collect(),
    }).collect())
}

/// A step that runs a routine, with its parameters at their defaults.
pub fn call_routine(r: &Routine) -> String {
    let list: Vec<_> = r.parameters.iter().map(|(name, default)| {
        let (kind, value, variant) = match default {
            None | Some(Literal::Null) => (0, "0".into(), 12),
            Some(Literal::Empty) => (0, "1".into(), 12),
            Some(Literal::Int(i)) => (1, i.to_string(), 3),
            Some(Literal::Float(f)) => (3, f.to_string(), 5),
            Some(Literal::Bool(b)) => (7, if *b { "True" } else { "False" }.into(), 11),
            Some(Literal::Str(s)) => (6, s.to_string(), 8),
        };
        (name.clone(), 12, Initial { kind, value, variant })
    }).collect();
    let attributes = format!("Description=\"Runs a script routine.\" TestName=\"{}\" Unit=\"{}\"", escape(&r.name), escape(&r.unit));
    call("206B0810-0B42-45AB-90F5-9F8DF0D669D2", &attributes, &list)
}

/// Names that the steps of a project can use.
#[derive(Default)]
pub struct Catalog {
    pub map: Map,
    pub routines: Vec<Routine>,
    pub tables: Vec<String>,
    pub problems: Vec<String>,
}

impl Catalog {
    pub fn load(project: &Project) -> Catalog {
        Catalog::now(project, &|_| None, &|_| None)
    }

    /// The same with what has been changed and not saved: a map, or the text of a script. The rest is in the disk.
    pub fn now(project: &Project, map_of: &dyn Fn(&Path) -> Option<Map>, text_of: &dyn Fn(&Path) -> Option<String>) -> Catalog {
        let mut out = Catalog::default();
        for map in &project.maps {
            match map_of(map).map_or_else(|| Map::load(map), Ok) {
                Ok(map) => out.map = map,
                Err(e) => out.problems.push(e),
            }
        }
        for script in &project.scripts {
            match text_of(&script.path).map_or_else(|| routines(script), |t| routines_in(script, &t)) {
                Ok(list) => out.routines.extend(list),
                Err(e) => out.problems.push(e),
            }
        }
        out.routines.sort_by_key(|r| (r.unit.to_lowercase(), r.name.to_lowercase()));
        out.tables = project.tables.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        out.tables.sort_by_key(|t| t.to_lowercase());
        out
    }
}

/// Parameters of a test that is not open.
pub fn declared(path: &Path) -> Result<Vec<Declared>, String> {
    Ok(crate::keyword::KeywordTest::read(&Doc::open(path)?)?.parameters)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As TestComplete reaches them, in the language of the project.
    #[test]
    fn a_box_of_winforms_and_a_menu_are_code() {
        let said = |xml: Result<String, String>| { let xml = xml.unwrap(); let doc = roxmltree::Document::parse(&xml).unwrap(); doc.descendants().find_map(|n| n.attribute("CodeExpression")).unwrap().to_string() };
        assert_eq!(said(state_of_box("Aliases.a.vip", true, None)), "Aliases.a.vip.wState := cbChecked;");
        assert_eq!(said(state_of_box("Aliases.a.vip", false, Some(Language::Python))), "aqObject.SetPropertyValue(Aliases.a.vip, \"wState\", cbUnchecked)");
        assert_eq!(said(main_menu("Aliases.a", "StripMainMenu", "File|It's", None)), "Aliases.a.StripMainMenu.Click('File|It''s');");
        assert_eq!(said(main_menu("Aliases.a", "WPFMenu", "A|\"b\"", Some(Language::VBScript))), "Aliases.a.WPFMenu.Click(\"A|\"\"b\"\"\")");
        assert_eq!(said(main_menu("Aliases.a", "MainMenu", "A|b", Some(Language::JavaScript))), "Aliases.a.MainMenu.Click(\"A|b\");");
    }

    #[test]
    fn the_first_ones_are_the_last_used_and_then_the_usual_ones() {
        let ids = |last: &[&str], test: &[(&'static str, usize)], suite: &[(&'static str, usize)]| {
            let last: Vec<String> = last.iter().map(|l| l.to_string()).collect();
            frequent(&last, &test.iter().copied().collect(), &suite.iter().copied().collect()).iter().map(|k| k.0).collect::<Vec<_>>()
        };
        let all = ids(&["try", "lost", "delay"], &[("delay", 9), ("click", 2), ("if", 5)], &[("click", 90), ("for", 3), ("code", 40)]);
        assert_eq!((all.len(), &all[..6]), (FREQUENT, &["try", "delay", "if", "click", "code", "for"][..]));
        assert_eq!(ids(&[], &[], &[]).len(), FREQUENT);
    }

    #[test]
    fn each_thing_that_is_done_with_an_image_has_its_values() {
        let names = |action: &str| {
            let xml = of_image("Shop", "Pay & go", action).unwrap();
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let data = doc.descendants().find(|n| n.has_tag_name("Data")).unwrap();
            assert_eq!([data.attribute("Action"), data.attribute("Image")], [Some(action), Some("Pay & go")]);
            doc.descendants().filter(|n| n.has_tag_name("Parameter")).map(|n| n.attribute("Name").unwrap().to_string()).collect::<Vec<_>>().join(" ")
        };
        assert!(OF_IMAGE.iter().all(|o| names(o.0).ends_with("SearchArea")));
        assert_eq!(["DblClickR", "Drag", "HoverMouse", "Exists"].map(names), ["X Y Shift SearchArea", "X Y DragX DragY Shift SearchArea", "X Y SearchArea", "SearchArea"]);
        assert!(of_image("Shop", "Pay", "Fly").is_err());
    }

    /// Those of the fixture are as TestComplete 15.86 saved them, in a project of JavaScript, but the last two, of an older version: a `Click` and, in Python, a `ClickR`.
    #[test]
    fn a_step_that_reads_a_text_is_as_that_of_testcomplete() {
        use crate::describe::{columns, plain, step};
        let saved = include_str!("../tests/fixture/Ocr.xml").replace("\r\n", "\n");
        let js = |xml: String| xml.replace(Language::id(None), Language::id(Some(Language::JavaScript)));
        // Those of another version, that nobody creates, are the last ones.
        let old = saved.find("<Operation Type=\"{5156EB31-13EC-472C-B819-9EC8D4E9E546}\">\n\t<Data Action").unwrap();
        let named = |action: &str, text: &str| js(of_ocr("Aliases.Shop.MainForm;", action).unwrap()).replacen("ValueValue=\"\"", &format!("ValueValue=\"{text}\""), 1);
        let check = js(create("check-ocr", &Near { object: Some("Aliases.Shop.MainForm;".into()), ..Default::default() }).unwrap()).replace("ValueValue=\"\"", "ValueValue=\"*Coffee*\"");
        let others = [("DblClick", "CoffeeEspresso"), ("SendKeys", "Coffee"), ("HoverMouse", "Coffee"), ("Drag", "Coffee"), ("Bounds", "Coffee"), ("Click", "Coffee")].map(|(a, t)| named(a, t) + "\n").concat();
        assert_eq!(format!("{}\n{check}\n{others}", named("ClickNextTo", "CoffeeEspresso")), saved[..old]);
        let of = |steps: &str| {
            let mut doc = Doc::create(Path::new("a.tcKDTest"));
            doc.apply(vec![crate::xml::Edit { range: 0..0, text: format!("<Root><TestData><Children>\n{steps}</Children></TestData></Root>") }]).unwrap();
            doc
        };
        let mut doc = of(&saved);
        let said = |doc: &Doc| crate::keyword::KeywordTest::read(doc).unwrap().steps.iter().map(|s| (plain(&step(s)), plain(&columns(s).item), plain(&columns(s).operation), plain(&columns(s).value))).collect::<Vec<_>>();
        let all = said(&doc);
        assert_eq!(all[0].0, "On the text 'CoffeeEspresso' that is read in MainForm, ClickNextTo: Direction = 'toBottom', Offset = '0'");
        assert_eq!((all[0].1.as_str(), all[0].2.as_str(), all[0].3.as_str()), ("MainForm", "ClickNextTo", "\"CoffeeEspresso\", spNone, toBottom, 0"));
        assert_eq!((all[1].0.as_str(), all[1].1.as_str(), all[1].2.as_str(), all[1].3.as_str()), ("Check that the text that is read in MainForm is as '*Coffee*'", "MainForm", "OCR Checkpoint", "\"*Coffee*\""));
        // Its object is that without the `;`, and changing it leaves all the rest as it was.
        let test = crate::keyword::KeywordTest::read(&doc).unwrap();
        let object = test.steps[0].field("Object").unwrap();
        assert_eq!((object.value.as_str(), object.language, test.steps[1].fields[0].language), ("Aliases.Shop.MainForm", Some(Language::JScript), Some(Language::JavaScript)));
        let edits = object.set("Aliases.Shop.Other").unwrap();
        doc.apply(edits).unwrap();
        assert_eq!(doc.text(), of(&saved.replacen("MainForm;", "Other;", 1)).text());
        assert_eq!((all[2].0.as_str(), all[2].3.as_str()), ("On the text 'CoffeeEspresso' that is read in MainForm, DblClick", "\"CoffeeEspresso\""));
        // One of another version is read, and changing it adds nothing to it.
        let test = crate::keyword::KeywordTest::read(&doc).unwrap();
        assert_eq!((all[8].0.as_str(), test.steps[8].fields.len()), ("On the text 'File' that is read in Toolbar (MainForm), Click", 3));
        let before = doc.text().to_string();
        let edits = test.steps[8].field("Selected Text").unwrap().set("Edit").unwrap();
        doc.apply(edits).unwrap();
        assert_eq!(doc.text(), before.replace("ValueValue=\"File\"", "ValueValue=\"Edit\""));
        // Another action keeps the text, which one it is and the object, and has only what it needs.
        for (action, own, more) in [("SendKeys", "Action=\"SendKeys\" T", "Keys Direction Offset"), ("Click", "Action=\"Click\" T", "x y Shift"), ("Drag", "Action=\"Drag\" T", "x y ToX ToY Shift"), ("Bounds", "Action=\"Bounds\" InvokeKind=\"1\" T", "")] {
            let edits = crate::edit::set_method(&doc, &[0], &js(of_ocr("Aliases", action).unwrap())).unwrap();
            doc.apply(edits).unwrap();
            let test = crate::keyword::KeywordTest::read(&doc).unwrap();
            let names: Vec<&str> = test.steps[0].fields.iter().map(|f| f.name.as_str()).collect();
            assert_eq!(names.join(" "), format!("Object Selected Text Selected Preferences {more}").trim_end());
            // As if it had been created: a point that has a default in one and not in the other is that of the new one.
            assert_eq!(doc.text()[..doc.text().find("{0C2E7372").unwrap()].matches("DefValueValue=\"-1\"").count(), if action == "Click" { 2 } else { 0 });
            assert!(doc.text().contains(own) && doc.text().contains("Code=\"Aliases.Shop.Other;\"") && doc.text().contains("CoffeeEspresso"), "{}", doc.text());
        }
        assert!(OF_OCR.iter().all(|o| of_ocr("Aliases.A", o.0).is_ok_and(|x| kind_of(&crate::keyword::KeywordTest::read(&of(&x)).unwrap().steps[0].kind) == Some("ocr"))));
        assert!(["Fly", "Exists", "DragM"].iter().all(|a| of_ocr("Aliases.A", a).is_err()));
    }

    #[test]
    fn every_kind_is_in_one_group() {
        let mut all: Vec<&str> = GROUPS.iter().flat_map(|g| g.1).copied().collect();
        let mut kinds: Vec<&str> = KINDS.iter().map(|k| k.0).collect();
        all.sort_unstable();
        kinds.sort_unstable();
        assert_eq!(all, kinds);
    }
}
