//! Keyword tests (`.tcKDTest`): their steps, and where each value that can be changed is in the file.

use crate::languages::Language;
use crate::syntax;
use crate::xml::{self, Doc, Edit};
use roxmltree::Node;
use std::ops::Range;

/// What a value is, which decides how it is checked and written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    Int,
    Float,
    /// Decimal of the list of tests, where TestComplete writes it as Windows does in Spain.
    FloatComma,
    Bool,
    Text,
    /// DelphiScript expression.
    Code,
    /// DelphiScript statements.
    Snippet,
    /// Name of a parameter of the test.
    Parameter,
    /// Name of a variable of the test or of the project.
    Variable,
    LastResult,
    /// Column of a variable with data, in the row that it is at, as `Column` writes it.
    Column,
    /// Not given.
    Empty,
}

/// Where a value comes from: what can be chosen for a parameter of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Text,
    Int,
    Float,
    Bool,
    Parameter,
    Variable,
    /// A variable of the project, and one of the suite.
    ProjectVariable,
    SuiteVariable,
    Object,
    /// Property of an object on the screen.
    Property,
    Code,
    LastResult,
    /// Column of a variable with data: what TestComplete calls "Table Data".
    Column,
    /// Name of a file.
    File,
    Empty,
}

impl Source {
    pub const ALL: [Source; 15] = [
        Source::Text, Source::Int, Source::Float, Source::Bool, Source::Parameter, Source::Variable, Source::ProjectVariable, Source::SuiteVariable, Source::Object, Source::Property,
        Source::Code, Source::LastResult, Source::Column, Source::File, Source::Empty,
    ];
}

const OBJECT: &str = "{FC0DF733-E97F-46DD-8307-EA4DFF891298}";
const PROPERTY: &str = "{5EF65F78-D6E6-4C84-90CA-F464F32D7A1D}";
const CODE: &str = "{2B146992-A675-4CF3-9B71-7EE4A1CA11B2}";
const PARAMETER: &str = "{91E40FC5-34AB-4B37-B86A-789030413699}";
const VARIABLE: &str = "{83D6F80C-4323-4034-92E3-FD2A65D2E6FC}";
const LAST_RESULT: &str = "{D44DB91E-FD74-4F67-BE3D-951A1238A9AD}";
const TABLE_DATA: &str = "{874735FC-322E-4380-A0DD-AB0206EE8AA0}";
const FILE_NAME: &str = "{A6C17AFB-EA54-4E23-8160-6C3EF6C97F0F}";

/// A column of a variable with data: `People.Name`, `Project.People.Name` or `ProjectSuite.People.Name`.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// Whose the variable is: `Variable`, `ProjectVariable` or `SuiteVariable`.
    pub of: Source,
    pub variable: String,
    pub name: String,
}

impl Column {
    /// The name of a variable has no points; that of a column may have them.
    pub fn read(text: &str) -> Option<Column> {
        let (of, rest) = [("Project.", Source::ProjectVariable), ("ProjectSuite.", Source::SuiteVariable)].into_iter()
            .find_map(|(p, of)| Some((of, text.strip_prefix(p).filter(|r| r.contains('.'))?))).unwrap_or((Source::Variable, text));
        let (variable, name) = rest.split_once('.').filter(|(v, n)| !v.trim().is_empty() && !n.is_empty())?;
        Some(Column { of, variable: variable.trim().into(), name: name.into() })
    }
}

impl std::fmt::Display for Column {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let of = match self.of { Source::ProjectVariable => "Project.", Source::SuiteVariable => "ProjectSuite.", _ => "" };
        write!(f, "{of}{}.{}", self.variable, self.name)
    }
}

/// How a text is stored.
#[derive(Debug, Clone, PartialEq)]
enum Store {
    Plain,
    /// The attribute here tells a plain text (6) from an encoded one (9).
    Typed(Range<usize>),
    /// Initial value of a variable: the attribute is only there when it is not empty.
    Optional(&'static str),
    /// The same, always in hexadecimal.
    OptionalHex(&'static str),
}

/// A value of a step, and where it is.
#[derive(Debug, Clone)]
pub struct Field {
    /// Name in the file.
    pub name: String,
    pub value: String,
    pub format: Format,
    /// Named values it can take: value and name.
    pub choices: Vec<(String, String)>,
    pub default: Option<String>,
    /// It has no value, and none is what it comes with. When it comes with another one, or with nothing said, someone chose it.
    pub unset: bool,
    /// The expression ends in a property of an object.
    pub property: bool,
    /// The variable is one of the project, and not of the test: both may have the same name.
    pub of_project: bool,
    /// The same, of the suite.
    pub of_suite: bool,
    /// The one of its code, when it is not DelphiScript.
    pub language: Option<Language>,
    span: Option<Range<usize>>,
    store: Store,
    /// Other attributes that say the same, with `%` where the value goes.
    also: Vec<(Range<usize>, &'static str)>,
    /// Attributes that say where the value comes from, when that can be changed.
    source: Option<(Source, Range<usize>)>,
    target: bool,
    /// For what a plan gives to a test: of which kind its parameter is there. It is written in another way.
    planned: Option<Source>,
}

/// How a variable of each place is told apart.
fn kind_of_variable(source: Source) -> Option<u8> {
    match source {
        Source::SuiteVariable => Some(1),
        Source::ProjectVariable => Some(2),
        Source::Variable => Some(4),
        _ => None,
    }
}

impl Field {
    /// Where the value comes from, when it can be another place.
    pub fn source(&self) -> Option<Source> {
        self.source.as_ref().map(|s| s.0)
    }

    /// The changes that take the value from another place. `value` is checked like any other.
    pub fn assign(&self, source: Source, value: &str) -> Result<Vec<Edit>, String> {
        let (_, range) = self.source.as_ref().ok_or(t!("this value always comes from the same place"))?;
        if let Some(own) = self.planned {
            return Ok(vec![Edit { range: range.clone(), text: planned_attributes(own, source, value)? }]);
        }
        if self.only_variables() {
            let kind = kind_of_variable(source).ok_or(t!("it has to be a variable"))?;
            return Ok(vec![Edit { range: range.clone(), text: format!("VariableType=\"{kind}\" VariableName=\"{}\"", xml::escape(&check(Format::Variable, value)?)) }]);
        }
        // Of another language, only its engine knows whether it is right.
        if source == Source::Code && self.language.is_some() {
            return Ok(vec![Edit { range: range.clone(), text: format!("ParamType=\"{CODE}\" Expression=\"{}\"", xml::escape(value)) }]);
        }
        Ok(vec![Edit { range: range.clone(), text: value_attributes(source, value)? }])
    }

    /// Where a step leaves something: it can only be a variable, of one place or another.
    pub fn only_variables(&self) -> bool {
        self.target
    }

    /// The places where the value can come from.
    pub fn sources(&self) -> Vec<Source> {
        if let Some(own) = self.planned {
            return vec![own, Source::ProjectVariable, Source::SuiteVariable];
        }
        Source::ALL.into_iter().filter(|s| !self.target || kind_of_variable(*s).is_some()).collect()
    }

    /// Name of the variable that it uses: the whole of it, or one of its columns.
    pub fn variable(&self) -> Option<String> {
        match self.format {
            Format::Variable => Some(self.value.clone()),
            Format::Column => Column::read(&self.value).map(|c| c.variable),
            _ => None,
        }
    }

    /// The same value when its variable has another name.
    pub fn with_variable(&self, name: &str) -> String {
        match Column::read(&self.value).filter(|_| self.format == Format::Column) {
            Some(c) => Column { variable: name.into(), ..c }.to_string(),
            None => name.into(),
        }
    }

    /// A variable that is neither of the project nor of the suite.
    pub fn is_local(&self) -> bool {
        !self.of_project && !self.of_suite
    }

    pub fn editable(&self) -> bool {
        self.span.is_some()
    }

    /// The changes to the file that give it another value.
    pub fn set(&self, value: &str) -> Result<Vec<Edit>, String> {
        let span = self.span.clone().ok_or(t!("this value cannot be changed yet"))?;
        if self.format == Format::Column {
            // It is in several attributes.
            return self.assign(Source::Column, value);
        }
        if let Store::Optional(attribute) | Store::OptionalHex(attribute) = self.store {
            // Without a value there is no attribute, and the span is where it would go. One that is not there and stays the same is not written.
            if span.is_empty() && value == self.value {
                return Ok(vec![]);
            }
            let written = if self.store == Store::Optional(attribute) { xml::escape(value) } else { xml::encode_hex(value) };
            let text = if value.is_empty() { String::new() } else { format!(" {attribute}=\"{written}\"") };
            return Ok(vec![Edit { range: span, text }]);
        }
        // Of another language, only its engine knows.
        let foreign = self.language.is_some() && matches!(self.format, Format::Code | Format::Snippet);
        let plain = &if foreign { value.to_string() } else { check(self.format, value)? };
        let encoded = matches!(self.store, Store::Typed(_)) && plain.contains(|c: char| c.is_control());
        let text = if encoded { xml::encode_hex(plain) } else { xml::escape(plain) };
        let mut edits = vec![Edit { range: span, text }];
        if let Store::Typed(kind) = &self.store {
            edits.push(Edit { range: kind.clone(), text: if encoded { "9" } else { "6" }.into() });
        }
        edits.extend(self.also.iter().map(|(r, how)| Edit { range: r.clone(), text: xml::escape(&how.replace('%', plain)) }));
        Ok(edits)
    }

    /// Another attribute has to change with this one.
    pub(crate) fn copied(&mut self, n: Node, offset: usize, attribute: &str, how: &'static str) {
        if let Some(a) = n.attribute_node(attribute).filter(|a| a.value() == how.replace('%', &self.value)) {
            self.also.push((moved(a.range_value(), offset), how));
        }
    }

    /// Value of an attribute that holds nothing else.
    pub(crate) fn attribute(n: Node, offset: usize, attribute: &str, name: &str, format: Format) -> Option<Field> {
        let a = n.attribute_node(attribute)?;
        Some(Field {
            name: name.into(), value: a.value().into(), format, choices: vec![], default: None, unset: false, property: false,
            // 4, of the test.
            of_project: format == Format::Variable && n.attribute("VariableType") == Some("2"), of_suite: format == Format::Variable && n.attribute("VariableType") == Some("1"), language: None,
            span: Some(moved(a.range_value(), offset)), store: Store::Plain, also: vec![], source: None, target: false, planned: None,
        })
    }

    /// A parameter that the plan of a project gives to a test: its value, or the name of a variable of the project or of the suite.
    pub(crate) fn planned(n: Node, offset: usize) -> Option<Field> {
        let (own, format) = match (n.attribute("type"), n.attribute("varType")) {
            (Some("0"), _) | (Some("3"), Some("2" | "3")) => (Source::Int, Format::Int),
            (Some("2"), _) => (Source::Bool, Format::Bool),
            // With a variable it is written without the second one.
            (Some("3"), Some("4" | "5") | None) => (Source::Float, Format::FloatComma),
            _ => (Source::Text, Format::Text),
        };
        let name = n.attribute("name").unwrap_or("");
        let variable = n.attribute("localVarName").is_some_and(|v| !v.is_empty());
        let mut field = Field::attribute(n, offset, if variable { "localVarName" } else { "value" }, name, if variable { Format::Variable } else { format })?;
        (field.of_suite, field.of_project) = (variable && n.attribute("localVarLevel") == Some("0"), variable && n.attribute("localVarLevel") != Some("0"));
        let now = if field.of_suite { Source::SuiteVariable } else if variable { Source::ProjectVariable } else { own };
        // All that goes after the name.
        let (from, to) = (n.attribute_node("name")?.range().end, n.attributes().last()?.range().end);
        if from <= to {
            field.source = Some((now, moved(from..to, offset)));
        }
        field.planned = Some(own);
        Some(field)
    }

    /// A value that the file does not have: it is seen, but not changed.
    pub(crate) fn missing(name: &str) -> Field {
        Field { name: name.into(), value: String::new(), format: Format::Empty, choices: vec![], default: None, unset: false, property: false, of_project: false, of_suite: false, language: None, span: None, store: Store::Plain, also: vec![], source: None, target: false, planned: None }
    }

    /// A literal: one attribute with its type and another one with its value.
    fn literal(n: Node, offset: usize, name: &str, kind: &str, value: &str) -> Field {
        let format = match n.attribute(kind) {
            Some("1") => Format::Int,
            Some("2" | "3" | "4" | "5") => Format::Float,
            Some("6" | "9") => Format::Text,
            Some("7") => Format::Bool,
            _ => Format::Empty,
        };
        let empty = Field::missing(name);
        if format == Format::Empty {
            return empty;
        }
        let Some(mut field) = Field::attribute(n, offset, value, name, format) else { return empty };
        if format == Format::Text {
            if n.attribute(kind) == Some("9") {
                match xml::decode_hex(&field.value) {
                    Some(text) => field.value = text,
                    None if field.value.is_empty() => {}
                    // Unknown contents: shown, but not touched.
                    None => field.span = None,
                }
            }
            field.store = Store::Typed(moved(n.attribute_node(kind).unwrap().range_value(), offset));
        }
        field
    }

    /// A parameter of an operation, or a side of a condition.
    fn argument(n: Node, offset: usize, name: &str) -> Field {
        let given = |a: &str| n.attribute(a).is_some_and(|v| !v.trim().is_empty());
        let source = [("Expression", Format::Code), ("Parameter", Format::Parameter), ("VariableName", Format::Variable)];
        let mut field = source.iter().find(|(a, _)| given(a))
            .and_then(|(a, format)| Field::attribute(n, offset, a, name, *format))
            .unwrap_or_else(|| Field::literal(n, offset, name, "ValueType", "ValueValue"));
        let kind = n.attribute("ParamType");
        if kind == Some(LAST_RESULT) {
            field.format = Format::LastResult;
            field.span = None;
        }
        field.property = kind == Some(PROPERTY);
        if kind == Some(TABLE_DATA) && let Some(name) = n.attribute("ColumnName") {
            let of = if field.of_project { Source::ProjectVariable } else if field.of_suite { Source::SuiteVariable } else { Source::Variable };
            let column = Column { of, variable: field.value, name: name.into() };
            (field.format, field.value) = (Format::Column, column.to_string());
            // One that would be read as another is shown, but not touched.
            if Column::read(&field.value) != Some(column) {
                field.span = None;
            }
        }
        let file = kind == Some(FILE_NAME);
        if file {
            field = Field::attribute(n, offset, "FileName", name, Format::Text).unwrap_or(field);
        }
        let source = match field.format {
            Format::Int => Source::Int,
            Format::Float | Format::FloatComma => Source::Float,
            Format::Bool => Source::Bool,
            Format::Text if file => Source::File,
            Format::Text => Source::Text,
            Format::Column => Source::Column,
            Format::Parameter => Source::Parameter,
            Format::Variable if field.of_project => Source::ProjectVariable,
            Format::Variable if field.of_suite => Source::SuiteVariable,
            Format::Variable => Source::Variable,
            Format::LastResult => Source::LastResult,
            Format::Empty => Source::Empty,
            Format::Code | Format::Snippet => match kind {
                Some(OBJECT) => Source::Object,
                Some(PROPERTY) => Source::Property,
                _ => Source::Code,
            },
        };
        const VALUE: [&str; 10] = ["VarType", "ValueType", "ValueValue", "ParamType", "VariableType", "VariableName", "ColumnName", "FileName", "Parameter", "Expression"];
        let mut attributes = n.attributes().filter(|a| VALUE.contains(&a.name())).map(|a| a.range());
        // Some values only admit one kind of source: the variable of a loop.
        let fixed = n.children().any(|c| c.has_tag_name("Restrictions"));
        if let Some(first) = attributes.next().filter(|_| !fixed) {
            let end = attributes.last().map_or(first.end, |r| r.end);
            field.source = Some((source, moved(first.start..end, offset)));
        }
        field.choices = n.children().filter(|c| c.has_tag_name("Values")).flat_map(|v| v.children()).filter_map(|v| {
            Some((v.attribute("Value")?.to_string(), v.attribute("Text")?.to_string()))
        }).collect();
        let default = Field::literal(n, offset, name, "DefValueType", "DefValueValue");
        field.default = (default.format != Format::Empty).then_some(default.value);
        field.unset = field.format == Format::Empty && n.attribute("DefValueType") == Some("0");
        field
    }

    /// The value to be typed: line breaks as the text box writes them.
    pub fn to_edit(&self) -> String {
        self.value.replace("\r\n", "\n")
    }

    /// Back from the text box, with the line breaks of the file.
    pub fn from_edit(&self, typed: &str) -> String {
        let only_new_lines = self.value.contains('\n') && !self.value.contains('\r');
        if only_new_lines { typed.into() } else { typed.replace("\r\n", "\n").replace('\n', "\r\n") }
    }

    /// Name of the value when it has one (`skNoShift`), or the value.
    pub fn shown(&self) -> String {
        let text = self.choices.iter().find(|(v, _)| *v == self.value).map_or(&self.value, |(_, t)| t);
        // A round one has to be told from an integer: they are not compared in the same way.
        let round = !text.is_empty() && text.trim_start_matches('-').bytes().all(|b| b.is_ascii_digit());
        match self.format {
            Format::Float if round => format!("{text}.0"),
            Format::FloatComma if round => format!("{text},0"),
            _ => text.clone(),
        }
    }
}

/// The value as it is written, or why it cannot be.
pub(crate) fn check(format: Format, value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    Ok(match format {
        Format::Int => {
            trimmed.parse::<i64>().map_err(|_| t!("it has to be a whole number"))?;
            trimmed
        }
        Format::Float | Format::FloatComma => {
            let (separator, name) = if format == Format::Float { ('.', t!("a point")) } else { (',', t!("a comma")) };
            let digits = trimmed.strip_prefix('-').unwrap_or(trimmed);
            // Large numbers are written like 4.02E15.
            let (digits, exponent) = digits.split_once('E').unwrap_or((digits, "0"));
            let mut parts = digits.split(separator);
            let number = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
            if !number(parts.next()) || digits.contains(separator) && !number(parts.next()) || parts.next().is_some() || exponent.parse::<i16>().is_err() {
                return Err(tf!("it has to be a number; decimals, with {name}"; name = name));
            }
            trimmed
        }
        Format::Bool if ["True", "False"].contains(&trimmed) => trimmed,
        Format::Bool => return Err(t!("it has to be True or False").into()),
        Format::Code => {
            syntax::parse_expression(value)?;
            value
        }
        Format::Snippet => {
            syntax::parse_snippet(value)?;
            value
        }
        Format::Parameter | Format::Variable if trimmed.is_empty() => return Err(t!("the name is missing").into()),
        Format::Parameter | Format::Variable => trimmed,
        Format::Text => value,
        Format::Column => {
            Column::read(value).ok_or(t!("it has to be a variable with data and one of its columns, as People.Name"))?;
            value
        }
        Format::LastResult | Format::Empty => return Err(t!("this value cannot be written").into()),
    }.into())
}

/// What goes after the name of a parameter in the plan of a project, as TestComplete writes it.
fn planned_attributes(own: Source, source: Source, value: &str) -> Result<String, String> {
    let (kind, extra, format) = match own {
        Source::Int => (0, "", Format::Int),
        Source::Bool => (2, "", Format::Bool),
        Source::Float => (3, "varType=\"5\" ", Format::FloatComma),
        _ => (1, "", Format::Text),
    };
    let level = match source {
        Source::SuiteVariable => Some(0),
        Source::ProjectVariable => Some(1),
        s if s == own => None,
        _ => return Err(t!("in the plan it can only be a value or a variable").into()),
    };
    Ok(match level {
        Some(level) => format!(" type=\"{kind}\" localVarName=\"{}\" localVarLevel=\"{level}\" value=\"\"", xml::escape(&check(Format::Variable, value)?)),
        None => format!(" type=\"{kind}\" localVarName=\"\" {extra}value=\"{}\"", xml::escape(&check(format, value)?)),
    })
}

/// The attributes of a value, as TestComplete writes them.
pub(crate) fn value_attributes(source: Source, value: &str) -> Result<String, String> {
    let literal = |variant: u8, kind: u8, format: Format| Ok(format!("VarType=\"{variant}\" ValueType=\"{kind}\" ValueValue=\"{}\"", xml::escape(&check(format, value)?)));
    let code = |id: &str| Ok(format!("ParamType=\"{id}\" Expression=\"{}\"", xml::escape(&check(Format::Code, value)?)));
    match source {
        Source::Text if value.contains(|c: char| c.is_control()) => Ok(format!("VarType=\"8\" ValueType=\"9\" ValueValue=\"{}\"", xml::encode_hex(value))),
        Source::Text => literal(8, 6, Format::Text),
        Source::Int => literal(3, 1, Format::Int),
        Source::Float => literal(5, 3, Format::Float),
        Source::Bool => literal(11, 7, Format::Bool),
        Source::Empty => Ok("VarType=\"12\" ValueType=\"0\" ValueValue=\"0\"".into()),
        Source::Parameter => Ok(format!("ParamType=\"{PARAMETER}\" Parameter=\"{}\"", xml::escape(&check(Format::Parameter, value)?))),
        Source::Variable | Source::ProjectVariable | Source::SuiteVariable => {
            let kind = kind_of_variable(source).unwrap_or(4);
            Ok(format!("ParamType=\"{VARIABLE}\" VariableType=\"{kind}\" VariableName=\"{}\"", xml::escape(&check(Format::Variable, value)?)))
        }
        Source::Column => {
            let c = Column::read(&check(Format::Column, value)?).expect("just checked");
            Ok(format!("ParamType=\"{TABLE_DATA}\" VariableType=\"{}\" VariableName=\"{}\" ColumnName=\"{}\"", kind_of_variable(c.of).unwrap_or(4), xml::escape(&c.variable), xml::escape(&c.name)))
        }
        Source::File => Ok(format!("ParamType=\"{FILE_NAME}\" FileName=\"{}\"", xml::escape(value))),
        Source::Object => code(OBJECT),
        Source::Property => code(PROPERTY),
        Source::Code => code(CODE),
        Source::LastResult => Ok(format!("ParamType=\"{LAST_RESULT}\"")),
    }
}

/// The colours that TestComplete offers for the log, in its order: blue, green and red of Windows, and the name.
pub const COLOURS: [(u32, &str); 16] = [
    (0, "Black"), (0x000080, "Maroon"), (0x008000, "Green"), (0x008080, "Olive"), (0x800000, "Navy"), (0x800080, "Purple"), (0x808000, "Teal"), (0x808080, "Gray"),
    (0xC0C0C0, "Silver"), (0x0000FF, "Red"), (0x00FF00, "Lime"), (0x00FFFF, "Yellow"), (0xFF0000, "Blue"), (0xFF00FF, "Fuchsia"), (0xFFFF00, "Aqua"), (0xFFFFFF, "White"),
];

fn moved(r: Range<usize>, offset: usize) -> Range<usize> {
    r.start + offset..r.end + offset
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ObjectCheck {
    Exists,
    NotExists,
    Visible,
    NotVisible,
    Enabled,
    Disabled,
    Unknown,
}

/// Whether a menu, by the name that a step gives it, is one that a control opens over it, and not that of its window.
pub fn is_popup(menu: &str) -> bool {
    menu.is_empty() || menu.to_ascii_lowercase().contains("popup")
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Comment,
    Group,
    /// Method of an on-screen object, or one of its properties.
    Action { method: String, property: bool,
        /// `Call Object Method`: on any object, and not only on what is seen.
        call: bool },
    /// What is chosen in a menu of an object: `MainMenu`, `StripMainMenu`, `PopupMenu`...
    Menu(String),
    Script { unit: String, routine: String },
    Keyword(String),
    If,
    IfObject(ObjectCheck),
    Else,
    While,
    For,
    SetVariable(String),
    CheckProperty,
    CompareProperty,
    CheckTable(String),
    CheckPicture(String),
    CheckFile(String),
    CheckXml(String),
    CheckDb(String),
    /// Its steps, once for each row of a variable that is a table.
    DataLoop(String),
    Label(String),
    GoTo(String),
    /// A text file is read, or written.
    Load,
    Save,
    CompareFiles,
    ComparePictures,
    /// An HTTP request.
    Request,
    CounterStart,
    CounterCheck,
    CounterValue,
    /// Its steps, that cannot take longer than what it says.
    GroupTime,
    ExcelRead,
    ExcelWrite,
    ExcelRow,
    CheckExcel(String),
    /// The text of a PDF, and the comparison of it with that of another one.
    PdfText,
    CheckPdf(String),
    Message(u8),
    PushFolder,
    PopFolder,
    Delay,
    Code,
    RunApp(String),
    /// What an action does, on what is found inside an object by the values of some properties: its fields are called `WHERE` and the name of each one.
    FindObject { action: String, property: bool },
    /// A picture of something goes to the log.
    Screenshot,
    /// How the messages of the log look from there on.
    LogAttributes,
    /// A method of a process, or one of its properties; `index` tells apart those of the same program, from 1.
    Process { name: String, action: String, index: usize },
    /// Something done with a control that is looked for by its picture.
    Image { set: String, item: String, action: String },
    /// Something done with a text that is read in what is seen of an object, and whether what is read there is as it should.
    Ocr { action: String },
    CheckOcr,
    Stop,
    Return,
    Try,
    /// What is done when something goes wrong inside the `Try`, that goes no further.
    Catch,
    Finally,
    /// The tests and the routines with a tag. Without it, those of the expression that is its only value.
    Tagged(String),
    /// The text of the indicator is another one, or the one that there was before.
    PushIndicator,
    PopIndicator,
    /// Kept and shown, but not understood.
    Unknown(String),
}

/// Condition of an "if" or a "while". The sides are positions in the fields of the step.
#[derive(Debug, Clone)]
pub enum Cond {
    Group { and: bool, items: Vec<Cond> },
    Compare { operator: u8, left: usize, right: usize },
}

#[derive(Debug, Clone)]
pub struct Step {
    pub kind: Kind,
    pub fields: Vec<Field>,
    /// Which of the fields are the parameters of the operation.
    pub arguments: Range<usize>,
    pub cond: Option<Cond>,
    pub disabled: bool,
    /// Description written by a person, instead of the automatic one.
    pub description: Option<String>,
    /// Milliseconds to wait for the object, when they are not the ones of the project.
    pub wait: Option<String>,
    pub children: Vec<Step>,
}

impl Step {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name.eq_ignore_ascii_case(name))
    }

    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Step::count).sum::<usize>()
    }
}

/// How the fields of `Kind::FindObject` that say what is looked for begin.
pub const WHERE: &str = "Where:";

/// What a `Catch` leaves as the last result, as TestComplete numbers it. It is the description when it is not said.
pub const CAUGHT: [&str; 3] = ["Error Code", "Description", "Full information"];

/// Where a variable of the type `DB Table` takes its rows from.
#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    /// Empty when they are of a database.
    pub file: String,
    pub from: Origin,
    /// What the file says of the connection and is not understood: it is told, and not used.
    pub more: Vec<String>,
}

/// The four places where TestComplete can take the rows of a variable from.
#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    Csv(Csv),
    /// A sheet of an Excel file, with its `$` at the end as it is stored. `header`: the first row has the names of the columns.
    Sheet { name: String, header: bool },
    /// A table of a database, by its connection string.
    Table { connection: String, name: String },
    Query { connection: String, text: String },
    /// None has been chosen.
    Nothing,
    Unknown,
}

/// How a CSV file is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Csv {
    pub separators: String,
    /// Several separators together are only one.
    pub united: bool,
    pub quote: Option<char>,
    /// The first row has the names of the columns.
    pub header: bool,
}

const CSV: &str = "{CE6E0605-AE4F-45D5-8174-7C99555F214B}";
const SHEET: &str = "{94ACFE87-8AC5-4220-8268-52323FBEB9FB}";
const TABLE: &str = "{E41F84FB-BBB7-46FA-9587-43A7135BCA8D}";
const QUERY: &str = "{002E9C22-1E7F-4CEC-AFD0-5C1ACCB5BA1F}";

/// How the older versions of TestComplete wrote that a variable is a `DB Table`. What it has inside is the same.
const DATA_TYPE: &str = "{8ECBD24A-6DA1-4476-A473-EE3A52F06A83}";

/// Whether a variable takes its rows from somewhere else.
pub(crate) fn has_data(n: Node) -> bool {
    matches!(n.attribute("Type"), Some("DB Table" | DATA_TYPE))
}

/// How they wrote that it is a `Table`, with its rows inside. Its texts are in hexadecimal.
const TABLE_TYPE: &str = "{4AD4881B-176C-4C96-8288-FBBB7E3D1FE3}";

/// The rows of a variable that has them in its own file. They are read and shown, and not changed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inside {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
    /// The types of its cells that TestComplete does not read either, and where: `7 in Born`. Those are a text, as it is written.
    pub unknown: Vec<String>,
    /// As TestComplete writes it now: its rows can be changed one by one.
    pub editable: bool,
    /// Why it cannot be read: it has no rows then, and whoever uses it has to fail.
    pub wrong: Option<String>,
}

/// What one of its cells has.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Cell {
    #[default]
    Empty,
    Null,
    Text(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl Cell {
    /// As it is seen.
    pub fn shown(&self) -> String {
        match self {
            Cell::Empty | Cell::Null => String::new(),
            Cell::Text(t) => t.clone(),
            Cell::Int(n) => n.to_string(),
            Cell::Float(n) => n.to_string(),
            Cell::Bool(b) => if *b { "True" } else { "False" }.into(),
        }
    }

    /// The same cell with another text: of the type that it had, when it can be, or a text.
    pub fn with(&self, text: &str) -> Cell {
        if text == self.shown() {
            return self.clone();
        }
        let number = text.trim();
        match self {
            Cell::Int(_) => number.parse().ok().map(Cell::Int).or_else(|| crate::objects::decimal(number).map(Cell::Float)),
            Cell::Float(_) => crate::objects::decimal(number).map(Cell::Float),
            Cell::Bool(_) => number.to_ascii_lowercase().parse().ok().map(Cell::Bool),
            _ => None,
        }.unwrap_or_else(|| Cell::Text(text.into()))
    }

    /// Its attributes in its row. An empty text is not written.
    pub(crate) fn written(&self, i: usize) -> String {
        let typed = |kind: u8, value: &str| format!(" Cell{i}Type=\"{kind}\" Cell{i}=\"{value}\"");
        match self {
            Cell::Text(t) if t.is_empty() => String::new(),
            Cell::Text(t) => format!(" Cell{i}=\"{}\"", xml::escape(t)),
            Cell::Null => format!(" Cell{i}Type=\"1\""),
            Cell::Empty => format!(" Cell{i}Type=\"0\""),
            Cell::Int(n) => typed(3, &n.to_string()),
            Cell::Float(n) => typed(5, &n.to_string()),
            Cell::Bool(b) => typed(11, if *b { "True" } else { "False" }),
        }
    }
}

/// Whether a variable is a table, with its rows inside or from somewhere else.
pub(crate) fn has_rows(n: Node) -> bool {
    has_data(n) || matches!(n.attribute("Type"), Some("Table" | TABLE_TYPE))
}

pub(crate) fn inside_of(n: Node) -> Option<Inside> {
    let old = n.attribute("Type") == Some(TABLE_TYPE);
    if !old && n.attribute("Type") != Some("Table") {
        return None;
    }
    let Some(value) = child(n, "DefValue") else { return Some(Inside::default()) };
    let count = |a: &str| value.attribute(a).and_then(|v| v.parse::<usize>().ok());
    let rows: Vec<Node> = value.children().filter(|c| c.has_tag_name("Row")).collect();
    // What the file says of its size cannot be more than what it has, but for what is empty.
    let most = |from: Node, name: &str| from.attributes().filter_map(|a| a.name().strip_prefix(name)?.parse::<usize>().ok()).map(|i| i + 1).max().unwrap_or(0);
    let names = child(value, "Columns");
    let has = names.map_or(0, |c| most(c, "ColumnName")).max(rows.iter().map(|r| most(*r, "Cell")).max().unwrap_or(0));
    let width = has.max(count("ColumnCount").unwrap_or(0));
    // Those that are not written are empty. There is a limit for these, that the file could not have: one that says more is not right.
    const EMPTY: usize = 1_000_000;
    let high = rows.len().max(count("RowCount").unwrap_or(0));
    if width > has.max(4096) || (high - rows.len()).saturating_mul(width.max(1)) > EMPTY {
        return Some(Inside { wrong: Some(tf!("it says that it has {} rows and {} columns, and only {} rows are written", high, width, rows.len())), ..Inside::default() });
    }
    if let Some(no) = rows.iter().filter_map(|r| r.attribute("No")?.parse::<usize>().ok()).find(|n| *n >= high) {
        return Some(Inside { wrong: Some(tf!("it has the row {}, and says that there are {}", no, high)), ..Inside::default() });
    }
    let columns = (0..width).map(|i| names.and_then(|c| c.attribute(format!("ColumnName{i}").as_str())).map_or_else(|| format!("Column{i}"), |name| xml::decode_base64(name).unwrap_or_else(|| name.into()))).collect::<Vec<String>>();
    let mut unknown: Vec<String> = vec![];
    let known = ["0", "1", "2", "3", "4", "5", "8", "11"];
    for r in &rows {
        for (i, column) in columns.iter().enumerate() {
            if let Some(kind) = r.attribute(format!("Cell{i}Type").as_str()).filter(|k| !known.contains(k)) {
                let what = format!("{kind} in {column}");
                if !unknown.contains(&what) {
                    unknown.push(what);
                }
            }
        }
    }
    let cell = |r: Node, i: usize| {
        let (kind, raw) = (r.attribute(format!("Cell{i}Type").as_str()), r.attribute(format!("Cell{i}").as_str()));
        let text = |raw: &str| Cell::Text(if old && kind.is_none() { xml::decode_hex(raw) } else { xml::decode_base64(raw) }.unwrap_or_else(|| raw.into()));
        // The types of COM. One that is not known is shown as it is written.
        match (kind, raw) {
            (Some("1"), _) => Cell::Null,
            // One that is not written is an empty text.
            (None | Some("8"), None) => Cell::Text(String::new()),
            (Some(_), None) | (Some("0"), _) => Cell::Empty,
            (Some("2" | "3" | "20"), Some(v)) => v.trim().parse().map_or_else(|_| text(v), Cell::Int),
            (Some("4" | "5"), Some(v)) => crate::objects::decimal(v).map_or_else(|| text(v), Cell::Float),
            (Some("11"), Some(v)) => match v.to_ascii_lowercase().as_str() { "true" | "-1" | "1" => Cell::Bool(true), "false" | "0" => Cell::Bool(false), _ => text(v) },
            (_, Some(v)) => text(v),
        }
    };
    let mut out: Vec<Vec<Cell>> = vec![];
    for (at, r) in rows.iter().enumerate() {
        // Each one says its place.
        let place = r.attribute("No").and_then(|n| n.parse::<usize>().ok()).unwrap_or(at);
        if out.len() <= place {
            out.resize(place + 1, vec![Cell::Text(String::new()); width]);
        }
        out[place] = (0..width).map(|i| cell(*r, i)).collect();
    }
    out.resize(high, vec![Cell::Text(String::new()); width]);
    Some(Inside { columns, rows: out, unknown, editable: !old, wrong: None })
}

fn data_of(n: Node) -> Option<Data> {
    if !has_data(n) {
        return None;
    }
    let value = child(n, "DefValue")?;
    let from = child(value, "ConnectionInfo");
    let said = |a: &str| from.and_then(|f| f.attribute(a)).unwrap_or("");
    let header = said("HasColumnNames") == "True";
    let (from_, known): (Origin, &[&str]) = match value.attribute("Kind") {
        Some(CSV) => (
            Origin::Csv(Csv { separators: said("Delimiters").into(), united: said("UniteDelimiters") == "True", quote: said("TextQualifier").chars().next(), header }),
            &["FileName", "UseOLEDB", "Delimiters", "UniteDelimiters", "HasColumnNames", "TextQualifier"],
        ),
        Some(SHEET) => (Origin::Sheet { name: said("Table").into(), header }, &["FileName", "Table", "HasColumnNames"]),
        Some(TABLE) => (Origin::Table { connection: said("ConnectionString").into(), name: said("Table").into() }, &["ConnectionString", "Table"]),
        Some(QUERY) => (Origin::Query { connection: said("ConnectionString").into(), text: said("Query").into() }, &["ConnectionString", "Query"]),
        None if from.is_none() => (Origin::Nothing, &[]),
        _ => (Origin::Unknown, &["FileName"]),
    };
    let more = from.into_iter().flat_map(|f| f.attributes()).map(|a| a.name()).filter(|n| !known.contains(n)).map(Into::into).collect();
    Some(Data { file: said("FileName").into(), from: from_, more })
}

/// The initial value of a variable with data, as TestComplete writes it. Without indentation.
pub(crate) fn data_value(data: &Data) -> Result<String, String> {
    let e = xml::escape;
    let truth = |b: bool| if b { "True" } else { "False" };
    let (kind, info) = match &data.from {
        Origin::Csv(c) => {
            let separators = c.separators.chars().map(|c| if c == '\t' { "&#9;".to_string() } else { e(&c.to_string()) }).collect::<String>();
            let quote = c.quote.map(|q| e(&q.to_string())).unwrap_or_default();
            (CSV, format!("FileName=\"{}\" UseOLEDB=\"False\" Delimiters=\"{separators}\" UniteDelimiters=\"{}\" HasColumnNames=\"{}\" TextQualifier=\"{quote}\"", e(&data.file), truth(c.united), truth(c.header)))
        }
        Origin::Sheet { name, header } => (SHEET, format!("FileName=\"{}\" Table=\"{}\" HasColumnNames=\"{}\"", e(&data.file), e(name), truth(*header))),
        Origin::Table { connection, name } => (TABLE, format!("ConnectionString=\"{}\" Table=\"{}\"", e(connection), e(name))),
        Origin::Query { connection, text } => (QUERY, format!("ConnectionString=\"{}\" Query=\"{}\"", e(connection), text.split('\n').map(|l| e(l.trim_end_matches('\r'))).collect::<Vec<_>>().join("&#13;&#10;"))),
        Origin::Nothing | Origin::Unknown => return Err(t!("it is not said where its rows come from").into()),
    };
    Ok(format!("<DefValue Kind=\"{kind}\">\n\t<ConnectionInfo {info} />\n</DefValue>"))
}

/// A parameter or a variable of the test.
#[derive(Debug, Clone)]
pub struct Declared {
    pub kind: &'static str,
    /// Its value at the beginning; it has the name of the variable.
    pub field: Field,
    pub description: String,
    pub category: String,
    /// The name and the description, to change them.
    pub name: Field,
    pub note: Field,
    /// Whether a parameter can be left out.
    pub optional: Option<Field>,
    /// Whether TestComplete keeps the value of a variable in this computer from a run to the next one, and not only in the project.
    pub kept: Option<Field>,
    /// The file with its rows, when it is a table that comes from one.
    pub data: Option<Data>,
    /// Its rows, when it is a table that has them in the same file.
    pub inside: Option<Inside>,
    /// A password: its value is as `secrets` writes it.
    pub secret: bool,
}

#[derive(Debug, Clone)]
pub struct KeywordTest {
    /// Those that choose it in a run, without their `@`.
    pub tags: Vec<String>,
    /// All of them as the file has them, to change them.
    pub tag_list: Field,
    pub parameters: Vec<Declared>,
    pub variables: Vec<Declared>,
    pub steps: Vec<Step>,
}

/// Says the language of all their fields.
fn speak(steps: &mut [Step], language: Option<Language>) {
    for s in steps {
        // The object of one that reads a text is always in JScript, whatever the language of the project is.
        let own = matches!(s.kind, Kind::Ocr { .. });
        s.fields.iter_mut().for_each(|f| f.language = if own && f.name == "Object" { Some(Language::JScript) } else { language });
        speak(&mut s.children, language);
    }
}

impl KeywordTest {
    pub fn read(doc: &Doc) -> Result<KeywordTest, String> {
        doc.read(|root, offset| {
            let data = child(root, "TestData").ok_or(t!("it is not a keyword test"))?;
            let parameters = child(root, "Parameters").into_iter().flat_map(|p| p.children()).filter(Node::is_element);
            // All of a test is in the same one.
            let language = data.descendants().find_map(|n| n.attribute("LangId")).and_then(Language::of_id);
            let mut steps = steps(data, offset);
            speak(&mut steps, language);
            Ok(KeywordTest {
                tags: data.attribute("Tags").unwrap_or("").split_whitespace().filter_map(|t| t.strip_prefix('@')).filter(|t| !t.is_empty()).map(Into::into).collect(),
                tag_list: tag_list(data, offset),
                parameters: parameters.map(|n| parameter(n, offset)).collect(),
                variables: child(root, "Variables").map(|v| variables(v, offset)).unwrap_or_default(),
                steps,
            })
        })
    }

    pub fn count(&self) -> usize {
        self.steps.iter().map(Step::count).sum()
    }

    /// Steps that use a variable or a parameter of the test. `kind` is `Variables` or `Parameters`, as scripts call them.
    pub fn uses(&self, name: &str, kind: &str) -> usize {
        let written = format!(".{kind}.{name}").to_lowercase();
        let format = if kind == "Variables" { Format::Variable } else { Format::Parameter };
        let mut count = 0;
        self.visit(&mut |s| {
            count += usize::from(s.fields.iter().any(|f| match f.format {
                Format::Code | Format::Snippet => {
                    let text = f.value.to_lowercase();
                    text.match_indices(&written).any(|(i, m)| !text[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
                }
                Format::Column => format == Format::Variable && f.is_local() && f.variable().is_some_and(|v| v.eq_ignore_ascii_case(name)),
                other => other == format && f.is_local() && f.value.eq_ignore_ascii_case(name),
            }));
        });
        count
    }

    /// The step at a path of positions.
    pub fn step(&self, path: &[usize]) -> Option<&Step> {
        let (first, rest) = path.split_first()?;
        rest.iter().try_fold(self.steps.get(*first)?, |s, i| s.children.get(*i))
    }

    pub fn visit<'a>(&'a self, f: &mut impl FnMut(&'a Step)) {
        fn walk<'a>(steps: &'a [Step], f: &mut impl FnMut(&'a Step)) {
            for s in steps {
                f(s);
                walk(&s.children, f);
            }
        }
        walk(&self.steps, f);
    }
}

/// Without tags there is no attribute: it goes after the key, as TestComplete puts it.
fn tag_list(data: Node, offset: usize) -> Field {
    let mut f = Field { format: Format::Text, store: Store::Optional("Tags"), ..Field::missing("Tags") };
    let there = data.attribute_node("Tags");
    f.value = there.map_or("", |a| a.value()).into();
    f.span = match (there, data.attribute_node("Key")) {
        (Some(a), _) => Some(moved(a.range().start - 1..a.range().end, offset)),
        (None, Some(k)) => Some(moved(k.range().end..k.range().end, offset)),
        // One without a key, right after its name.
        _ => {
            let at = data.range().start + "<TestData".len();
            Some(moved(at..at, offset))
        }
    };
    f
}

fn child<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(tag))
}

fn parameter(n: Node, offset: usize) -> Declared {
    let kind = match n.attribute("VarType") {
        Some("8") => t!("text"),
        Some("3") => t!("whole number"),
        Some("5") => "decimal",
        Some("11") => t!("yes/no"),
        _ => t!("other"),
    };
    let field = Field::literal(n, offset, n.attribute("Name").unwrap_or(""), "DefValueType", "DefValueValue");
    let own = |a: &str, format| Field::attribute(n, offset, a, a, format).unwrap_or_else(|| Field::missing(a));
    let (name, note) = (own("Name", Format::Text), own("Description", Format::Text));
    Declared { kind, field, description: note.value.clone(), category: String::new(), name, note, optional: Field::attribute(n, offset, "IsOptional", "IsOptional", Format::Bool), kept: None, data: None, inside: None, secret: false }
}

/// How the older versions of TestComplete wrote that a variable is a text. Its value is in hexadecimal.
const TEXT_TYPE: &str = "{123F0C0F-44B4-4BAF-B0E6-F3F89FD873B5}";

fn variable(n: Node, offset: usize) -> Declared {
    let name = n.attribute("Name").unwrap_or("");
    let value = child(n, "DefValue");
    let data = data_of(n);
    let formats = [("StrValue", Format::Text), ("IntValue", Format::Int), ("FloatValue", Format::Float), ("BoolValue", Format::Bool)];
    let field = value.and_then(|d| formats.iter().find_map(|(a, f)| Field::attribute(d, offset, a, name, *f)));
    // What is seen of a table is its file, or what is asked to the database.
    let field = field.or_else(|| {
        let from = child(value.filter(|_| data.is_some())?, "ConnectionInfo")?;
        ["FileName", "Query", "Table"].iter().find_map(|a| Field::attribute(from, offset, a, name, Format::Text))
    });
    let field = field.or_else(|| {
        // An empty text is not written.
        let d = value.filter(|_| matches!(n.attribute("Type"), Some("String" | "Password" | TEXT_TYPE)))?;
        Some(Field { format: Format::Text, ..Field::literal(d, offset, name, "", "") })
    });
    let kind = match (n.attribute("Type"), field.as_ref().map(|f| f.format)) {
        (Some("Password"), _) => t!("password"),
        (Some("DB Table" | DATA_TYPE), _) => "DB Table",
        (Some("Table" | TABLE_TYPE), _) => "Table",
        (Some("String"), _) | (_, Some(Format::Text)) => t!("text"),
        (Some("Integer"), _) | (_, Some(Format::Int)) => t!("whole number"),
        (Some("Double"), _) | (_, Some(Format::Float)) => "decimal",
        (Some("Boolean"), _) | (_, Some(Format::Bool)) => t!("yes/no"),
        _ => t!("other"),
    };
    let mut field = field.unwrap_or_else(|| Field::literal(n, offset, name, "", ""));
    if field.format == Format::Text && data.is_none() {
        if let Some(d) = value {
            let decoded = (n.attribute("Type") == Some(TEXT_TYPE)).then(|| xml::decode_hex(&field.value).or_else(|| field.value.is_empty().then(String::new))).flatten();
            field.store = if decoded.is_some() { Store::OptionalHex("StrValue") } else { Store::Optional("StrValue") };
            field.value = decoded.or_else(|| xml::decode_base64(&field.value)).unwrap_or(field.value);
            field.span = Some(match d.attribute_node("StrValue") {
                Some(a) => moved(a.range().start - 1..a.range().end, offset),
                None => {
                    let at = d.range().start + "<DefValue".len() + offset;
                    at..at
                }
            });
        }
    }
    let mut note = Field::attribute(n, offset, "Descr", "Descr", Format::Text).unwrap_or_else(|| Field { format: Format::Text, ..Field::missing("Descr") });
    // Only written when there is one, after the other attributes.
    note.store = Store::Optional("Descr");
    note.span = match n.attribute_node("Descr") {
        Some(a) => Some(moved(a.range().start - 1..a.range().end, offset)),
        None => n.attributes().last().map(|a| a.range().end + offset).map(|at| at..at),
    };
    let own = Field::attribute(n, offset, "Name", "Name", Format::Text).unwrap_or_else(|| Field::missing("Name"));
    Declared { kind, field, description: note.value.clone(), category: n.attribute("Category").unwrap_or("").into(), name: own, note, optional: None, kept: Field::attribute(n, offset, "Local", "Local", Format::Bool), data, inside: inside_of(n), secret: n.attribute("Type") == Some("Password") }
}

/// Variables of a project or of a test, in their element of the file.
pub(crate) fn variables(list: Node, offset: usize) -> Vec<Declared> {
    list.descendants().filter(|n| n.has_tag_name("Variable")).map(|n| variable(n, offset)).collect()
}

fn steps(parent: Node, offset: usize) -> Vec<Step> {
    child(parent, "Children").into_iter().flat_map(|c| c.children()).filter(|c| c.has_tag_name("Operation")).map(|n| step(n, offset)).collect()
}

fn step(n: Node, offset: usize) -> Step {
    // An operation always has data, but nothing is lost by reading one without them.
    let data = child(n, "Data").unwrap_or(n);
    let attr = |a: &str| data.attribute(a).unwrap_or("").to_string();
    let own = |a: &str, name: &str, format| Field::attribute(data, offset, a, name, format);
    let mut fields: Vec<Field> = Vec::new();
    if let Some(object) = child(data, "ObjectSyntax") {
        fields.extend(Field::attribute(object, offset, "Code", "Object", Format::Code));
    }
    let id = n.attribute("Type").unwrap_or("");
    let kind = match id.get(1..9).unwrap_or("") {
        "5B065688" => Kind::Comment,
        "D993D251" => Kind::Group,
        of @ ("575D0372" | "CAAA7522") => Kind::Action { method: attr("Action"), property: matches!(data.attribute("InvokeKind"), Some("2")), call: of == "CAAA7522" },
        "CE294ABA" => Kind::Menu(attr("PreferredMenu")),
        "206B0810" => Kind::Script { unit: attr("Unit"), routine: attr("TestName") },
        "16DC8186" => {
            let path = attr("Path");
            if path.starts_with("Script") {
                Kind::Script { unit: path.rsplit('|').next().unwrap_or("").into(), routine: attr("TestName") }
            } else if attr("FullName").starts_with("Tags") {
                Kind::Tagged(Some(attr("TestName")).filter(|t| t.starts_with('@')).unwrap_or_default())
            } else {
                Kind::Keyword(attr("TestName"))
            }
        }
        "E8089E1C" => Kind::Keyword(attr("TestName")),
        "EEDC9229" => Kind::If,
        "BE98E2BD" => Kind::While,
        "A41774FA" => Kind::IfObject(match attr("CheckMode").get(1..9) {
            None | Some("7E8BDC68") => ObjectCheck::Exists,
            Some("73E6B7BF") => ObjectCheck::NotExists,
            Some("C0FB15D7") => ObjectCheck::Visible,
            Some("0C953BA0") => ObjectCheck::NotVisible,
            Some("D20EFEF6") => ObjectCheck::Enabled,
            Some("6AAAB843") => ObjectCheck::Disabled,
            Some(_) => ObjectCheck::Unknown,
        }),
        "92F2155F" => Kind::Else,
        "60B8EBE8" => Kind::For,
        "6F20B0D8" => Kind::SetVariable(attr("VariableName")),
        "2F0A05A2" => Kind::CheckProperty,
        "CDD7459C" => Kind::CompareProperty,
        "29FFF95E" => Kind::CheckTable(attr("Checkpoint")),
        "5006C6DA" => Kind::CheckPicture(attr("Checkpoint")),
        "BC54211C" => Kind::CheckFile(attr("Checkpoint")),
        "94838C49" => Kind::DataLoop(attr("VariableName")),
        "F503A89E" => Kind::Label(attr("Name")),
        "6F092AB6" => Kind::GoTo(attr("LabelName")),
        "7A60DEB5" => Kind::Load,
        "1CF89744" => Kind::Save,
        "2ED75FE4" => Kind::CompareFiles,
        "4D7C45F6" => Kind::Request,
        "1DAB76D5" => Kind::CounterStart,
        "7600E387" => Kind::CounterCheck,
        "CC79E703" => Kind::CounterValue,
        "E83005D2" => Kind::GroupTime,
        "23822434" => Kind::ExcelRead,
        "51174C35" => Kind::ExcelWrite,
        "9D363D3E" => Kind::ExcelRow,
        "75CEBD0F" => Kind::CheckExcel(attr("Checkpoint")),
        "68CC7043" => Kind::PdfText,
        "B7781ED9" => Kind::ComparePictures,
        "19D49D7D" => Kind::Image { set: attr("ImageSet"), item: attr("Image"), action: attr("Action") },
        "5156EB31" => Kind::Ocr { action: attr("Action") },
        "0C2E7372" => Kind::CheckOcr,
        "05071558" => Kind::CheckPdf(attr("Checkpoint")),
        "FDA9DF5F" => Kind::CheckXml(attr("Checkpoint")),
        "AE794690" => Kind::CheckDb(attr("Checkpoint")),
        "BFB3C418" => Kind::Message(attr("MessageType").parse().unwrap_or(0)),
        "28D3E73B" => Kind::PushFolder,
        "56B7409E" => Kind::PopFolder,
        "6A1B4CEE" => Kind::Delay,
        "DCEB53DA" => Kind::Code,
        "66F32D5F" => Kind::RunApp(attr("TestedApp")),
        "180A2D9C" => Kind::Process { name: attr("Process"), action: attr("Action"), index: attr("Index").parse().unwrap_or(1) },
        "792A19F3" => Kind::Stop,
        "80DF6CF2" => Kind::Return,
        "457A3880" => Kind::Try,
        "DA0842B1" => Kind::Catch,
        "4B9A062D" => Kind::Finally,
        "B4307B61" => Kind::PushIndicator,
        "ACACF149" => Kind::PopIndicator,
        "1C967ED8" => Kind::FindObject { action: attr("Action"), property: data.has_attribute("InvokeKind") },
        "FB11A755" => Kind::Screenshot,
        // Those of a plug-in are said by its name.
        "" if n.attribute("Moniker").is_some_and(|m| m.ends_with("Log Attributes")) => Kind::LogAttributes,
        _ => Kind::Unknown(if id.is_empty() { n.attribute("Moniker").unwrap_or("").into() } else { id.into() }),
    };
    match kind {
        Kind::Comment => fields.extend(own("Comment", "Comment", Format::Text)),
        Kind::Group => fields.extend(own("GroupName", "GroupName", Format::Text)),
        Kind::Label(_) => fields.extend(own("Name", "Name", Format::Text)),
        Kind::GoTo(_) => fields.extend(own("LabelName", "LabelName", Format::Text)),
        Kind::SetVariable(_) | Kind::DataLoop(_) => {
            let mut to = own("VariableName", "VariableName", Format::Variable);
            if let (Some(f), Some(a), Some(b)) = (&mut to, data.attribute_node("VariableType"), data.attribute_node("VariableName")) {
                let source = if f.of_project { Source::ProjectVariable } else if f.of_suite { Source::SuiteVariable } else { Source::Variable };
                // They are together, in this order.
                if a.range().end <= b.range().start {
                    (f.source, f.target) = (Some((source, moved(a.range().start..b.range().end, offset))), true);
                }
            }
            fields.extend(to);
            if let Some(records) = child(data, "Records") {
                let all = [("FromBegin", Format::Bool), ("StartRecord", Format::Int), ("ToEnd", Format::Bool), ("StopIndex", Format::Int)];
                fields.extend(all.into_iter().filter_map(|(a, format)| Field::attribute(records, offset, a, a, format)));
            }
        }
        Kind::CheckTable(_) | Kind::CheckPicture(_) | Kind::CheckFile(_) | Kind::CheckXml(_) | Kind::CheckDb(_) | Kind::CheckExcel(_) | Kind::CheckPdf(_) => fields.extend(own("Checkpoint", "Checkpoint", Format::Text)),
        Kind::RunApp(_) => {
            let mut app = own("TestedApp", "TestedApp", Format::Text);
            if let Some(f) = &mut app {
                f.copied(data, offset, "Description", "Runs the \"%\" tested application.");
            }
            fields.extend(app);
        }
        Kind::Process { .. } => fields.extend(own("Process", "Process", Format::Text)),
        Kind::Image { .. } => {
            // It always comes, and empty: what it works with is the picture.
            fields.retain(|f| f.name != "Object" || !f.value.is_empty());
            fields.extend(own("ImageSet", "ImageSet", Format::Text));
            fields.extend(own("Image", "Image", Format::Text));
        }
        Kind::Ocr { .. } => {
            // It ends in the `;` of its language, that is not of the object: it stays where it is.
            if let Some(f) = fields.iter_mut().find(|f| f.name == "Object" && f.value.ends_with(';')) {
                f.value.pop();
                f.span = f.span.take().map(|s| s.start..s.end - 1);
            }
        }
        Kind::Catch => {
            let there = data.attribute_node("CatchLastResultType");
            let at = data.range().start + "<Data".len();
            let end = data.attributes().last().map_or(at, |a| a.range().end);
            fields.push(Field {
                value: there.map_or("1", |a| a.value()).into(), format: Format::Int, store: Store::Optional("CatchLastResultType"),
                choices: CAUGHT.iter().enumerate().map(|(i, n)| (i.to_string(), n.to_string())).collect(), default: Some("1".into()),
                span: Some(there.map_or(moved(end..end, offset), |a| moved(a.range().start - 1..a.range().end, offset))), ..Field::missing("CatchLastResultType")
            });
        }
        Kind::FindObject { .. } => {
            let list = child(data, "PropertyList").into_iter().flat_map(|p| p.children()).filter(|i| i.has_tag_name("Item"));
            fields.extend(list.filter_map(|i| Field::attribute(i, offset, "Value", &format!("{WHERE}{}", i.attribute("Name").unwrap_or("")), Format::Text)));
        }
        Kind::LogAttributes => {
            let list = child(data, "Data").into_iter().flat_map(|d| d.children()).filter(|c| c.is_element() && !c.has_tag_name("Description"));
            fields.extend(list.filter_map(|c| {
                let (name, format) = (c.tag_name().name(), if c.attribute("ValueType") == Some("7") { Format::Bool } else { Format::Int });
                let mut f = Field::attribute(c, offset, "ValueValue", name, format)?;
                if name.ends_with("Color") {
                    f.choices = COLOURS.iter().map(|(v, n)| (v.to_string(), n.to_string())).collect();
                    // Another one is said as it is.
                    if !f.choices.iter().any(|c| c.0 == f.value) {
                        f.choices.push((f.value.clone(), f.value.clone()));
                    }
                }
                Some(f)
            }));
        }
        Kind::Code => fields.extend(own("CodeExpression", "CodeExpression", Format::Snippet)),
        _ => {}
    }
    let parameters = child(data, "Parameters").into_iter().flat_map(|p| p.children()).filter(|p| p.has_tag_name("Parameter"));
    let first = fields.len();
    fields.extend(parameters.map(|p| Field::argument(p, offset, p.attribute("Name").unwrap_or(""))));
    let arguments = first..fields.len();
    let cond = child(data, "Root").map(|r| condition(r, offset, &mut fields));
    let common = child(data, "CommonData");
    let description = (attr("DescriptionEdited") == "True").then(|| attr("Description")).filter(|d| !d.trim().is_empty());
    Step {
        kind, fields, arguments, cond, description,
        disabled: common.is_some_and(|c| c.attribute("Disabled") == Some("True")),
        wait: common.and_then(|c| c.attribute("WaitTimeout")).map(Into::into),
        children: steps(n, offset),
    }
}

fn condition(n: Node, offset: usize, fields: &mut Vec<Field>) -> Cond {
    let operator = n.attribute("Operator").and_then(|o| o.parse().ok()).unwrap_or(0);
    if n.attribute("Type") == Some("1") {
        let mut side = |tag: &str, name: &str| {
            fields.push(match child(n, tag) {
                Some(s) => Field::argument(s, offset, name),
                None => Field::literal(n, offset, name, "", ""),
            });
            fields.len() - 1
        };
        let left = side("Left", "Left");
        let right = side("Right", "Right");
        // Shown between both sides.
        if let Some(f) = Field::attribute(n, offset, "Operator", "Operator", Format::Int) {
            fields.insert(right, f);
            return Cond::Compare { operator, left, right: right + 1 };
        }
        return Cond::Compare { operator, left, right };
    }
    fields.extend(Field::attribute(n, offset, "Operator", "Joint", Format::Int));
    let items = n.children().filter(|c| c.has_tag_name("Expression")).map(|c| condition(c, offset, fields)).collect();
    Cond::Group { and: operator == 1, items }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(xml: &str) -> (roxmltree::Document<'_>, usize) {
        (roxmltree::Document::parse(xml).unwrap(), 0)
    }

    #[test]
    fn a_variable_saved_by_a_recent_version_is_read() {
        let text = r#"<v><Variable Name="a" Type="String" Local="False" Descr="x"><DefValue StrValue="de &apos;S&apos; &amp; .??B64??.:w7E=:.??B64??." /></Variable></v>"#;
        let xml = roxmltree::Document::parse(text).unwrap();
        let v = variables(xml.root_element(), 0);
        assert_eq!(v[0].field.value, "de 'S' & ñ");
        // Changed, it is written as it is: TestComplete reads it too.
        let edits = v[0].field.set("año").unwrap();
        assert_eq!((edits[0].text.as_str(), &text[edits[0].range.clone()]), (" StrValue=\"año\"", " StrValue=\"de &apos;S&apos; &amp; .??B64??.:w7E=:.??B64??.\""));
    }

    #[test]
    fn values_are_checked_and_written_with_their_type() {
        let xml = r#"<Parameter Name="Text" VarType="8" ValueType="6" ValueValue="a &apos;b&apos;" />"#;
        let (doc, offset) = field(xml);
        let f = Field::argument(doc.root_element(), offset, "Text");
        assert_eq!(f.value, "a 'b'");
        let written = |value: &str| {
            let mut out = xml.to_string();
            let mut edits = f.set(value).unwrap();
            edits.sort_by_key(|e| std::cmp::Reverse(e.range.start));
            edits.into_iter().for_each(|e| out.replace_range(e.range, &e.text));
            out
        };
        assert_eq!(written("a 'b'"), xml);
        assert!(written("c & d").contains(r#"ValueType="6" ValueValue="c &amp; d""#));
        assert!(written("M\r\nF").contains(r#"ValueType="9" ValueValue="4D000D000A004600""#));
    }

    /// The names of the columns are written as the values; a type that is not known is a text, and it is said.
    #[test]
    fn a_table_says_what_is_not_understood() {
        let text = r#"<Items><Variable Name="V" Type="Table"><DefValue RowCount="2" ColumnCount="2"><Columns ColumnName0="A.??B64??.:w7E=:.??B64??." ColumnName1="Born" /><Row No="0" Cell0=".??B64??.:w7E=:.??B64??." Cell1Type="7" Cell1="45000" /><Row No="1" Cell1Type="7" Cell1="45001" /></DefValue></Variable></Items>"#;
        let all = variables(roxmltree::Document::parse(text).unwrap().root_element(), 0);
        let t = all[0].inside.as_ref().unwrap();
        assert_eq!((&t.columns[..], &t.unknown[..]), (&["Añ".to_string(), "Born".into()][..], &["7 in Born".to_string()][..]));
        assert_eq!(t.rows[0], [Cell::Text("ñ".into()), Cell::Text("45000".into())]);
    }

    /// The older versions wrote its texts in hexadecimal, and a cell may not be there.
    #[test]
    fn a_table_has_its_rows_inside() {
        let text = |kind: &str, first: &str| format!(r#"<Root><Items><Variable Name="V" Type="{kind}"><DefValue RowCount="3" ColumnCount="3"><Columns ColumnName0="Name" ColumnName1="Age" /><Row No="0" Cell0="{first}" Cell1Type="3" Cell1="30" Cell2Type="1" /><Row No="1" Cell1Type="5" Cell1="1.5" Cell2Type="11" Cell2="True" /></DefValue></Variable><Variable Name="E" Type="{kind}"><DefValue RowCount="0" ColumnCount="0"><Columns /></DefValue></Variable></Items></Root>"#);
        for (kind, first) in [("Table", "Ann"), (TABLE_TYPE, "41006E006E00")] {
            let text = text(kind, first);
            let doc = roxmltree::Document::parse(&text).unwrap();
            let all = variables(doc.root_element(), 0);
            let t = all[0].inside.as_ref().unwrap();
            assert_eq!((all[0].kind, &t.columns[..]), ("Table", &["Name", "Age", "Column2"].map(String::from)[..]));
            assert_eq!(t.rows, [vec![Cell::Text("Ann".into()), Cell::Int(30), Cell::Null], vec![Cell::Text(String::new()), Cell::Float(1.5), Cell::Bool(true)], vec![Cell::Text(String::new()); 3]]);
            assert!(t.unknown.is_empty());
            assert_eq!((all[1].inside.as_ref(), all[0].field.editable()), (Some(&Inside { editable: kind == "Table", ..Inside::default() }), false));
        }
    }

    /// Only what changes is written: a row that is as it was stays byte by byte.
    #[test]
    fn the_rows_of_a_table_are_changed_in_their_place() {
        let text = "<Root>\r\n\t<Variables Version=\"4\">\r\n\t\t<Items>\r\n\t\t\t<Variable Name=\"V\" Type=\"Table\" Local=\"False\">\r\n\t\t\t\t<DefValue RowCount=\"3\" ColumnCount=\"2\">\r\n\t\t\t\t\t<Columns ColumnName0=\"Name\" ColumnName1=\"Age\" />\r\n\t\t\t\t\t<Row No=\"0\" Cell0=\"Ann\"  Cell1Type=\"3\" Cell1=\"30\" />\r\n\t\t\t\t\t<Row No=\"2\" Cell1=\"3\" />\r\n\t\t\t\t</DefValue>\r\n\t\t\t</Variable>\r\n\t\t</Items>\r\n\t</Variables>\r\n</Root>\r\n";
        let doc = || {
            let mut d = Doc::create(std::path::Path::new("a.tcKDTest"));
            d.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap();
            d
        };
        let rows = |d: &Doc| variables(roxmltree::Document::parse(d.text()).unwrap().root_element(), 0)[0].inside.clone().unwrap();
        let columns = |names: &[&str]| names.iter().enumerate().map(|(i, n)| (Some(i), n.to_string())).collect::<Vec<_>>();
        let of = |t: &Inside| t.rows.iter().cloned().enumerate().map(|(i, r)| (Some(i), r)).collect::<Vec<_>>();
        let (mut d, t) = (doc(), rows(&doc()));
        d.apply(crate::edit::set_rows(&d, 0, &columns(&["Name", "Age"]), &of(&t)).unwrap()).unwrap();
        assert_eq!(d.text(), text);
        let mut all = of(&t);
        (all[1].1[0], all[1].1[1]) = (Cell::Text("Zoë & <b>".into()), Cell::Int(7).with("7,5"));
        all.push((None, vec![Cell::Text("x".into()), Cell::Text(String::new())]));
        d.apply(crate::edit::set_rows(&d, 0, &columns(&["Name", "Age"]), &all).unwrap()).unwrap();
        assert!(d.text().contains("RowCount=\"4\"") && d.text().contains("Cell0=\"Ann\"  Cell1Type") && d.text().contains("<Row No=\"1\" Cell0=\"Zoë &amp; &lt;b&gt;\" Cell1Type=\"5\" Cell1=\"7.5\" />") && d.text().contains("<Row No=\"3\" Cell0=\"x\" />"), "{}", d.text());
        assert_eq!(rows(&d).rows, all.iter().map(|r| r.1.clone()).collect::<Vec<_>>());
        // A row less, and another column.
        let less: Vec<_> = of(&t).into_iter().skip(1).map(|(w, mut r)| { r.push(Cell::Null); (w, r) }).collect();
        let mut three = columns(&["Name", "Age", "More"]);
        three[2].0 = None;
        let mut d = doc();
        d.apply(crate::edit::set_rows(&d, 0, &three, &less).unwrap()).unwrap();
        assert_eq!((rows(&d).columns.len(), rows(&d).rows), (3, less.iter().map(|r| r.1.clone()).collect::<Vec<_>>()));
        assert!(crate::edit::set_rows(&d, 0, &columns(&["A", "a", "b"]), &less).is_err() && crate::edit::set_rows(&d, 4, &[], &[]).is_err());
        // A type that is not known here goes with its row and its column, though others are taken away.
        let odd = text.replace("<Row No=\"2\" Cell1=\"3\" />", "<Row No=\"2\" Cell0=\"x\" Cell1Type=\"7\" Cell1=\"40000\" />");
        let mut d = Doc::create(std::path::Path::new("a.tcKDTest"));
        d.apply(vec![Edit { range: 0..0, text: odd }]).unwrap();
        let only: Vec<_> = of(&rows(&d)).into_iter().skip(2).map(|(w, r)| (w, vec![r[1].clone()])).collect();
        d.apply(crate::edit::set_rows(&d, 0, &[(Some(1), "Age".to_string())], &only).unwrap()).unwrap();
        assert!(d.text().contains("RowCount=\"1\" ColumnCount=\"1\"") && d.text().contains("<Row No=\"0\" Cell0Type=\"7\" Cell0=\"40000\" />"), "{}", d.text());
        // One that never had any.
        let mut d = Doc::create(std::path::Path::new("a.tcKDTest"));
        d.apply(vec![Edit { range: 0..0, text: "<Root>\n\t<Variables Version=\"4\">\n\t\t<Items>\n\t\t\t<Variable Name=\"V\" Type=\"Table\" />\n\t\t</Items>\n\t</Variables>\n</Root>\n".into() }]).unwrap();
        d.apply(crate::edit::set_rows(&d, 0, &[(None, "A".to_string())], &[(None, vec![Cell::Int(2)])]).unwrap()).unwrap();
        assert!(d.text().contains("Type=\"Table\">\n\t\t\t\t<DefValue RowCount=\"1\" ColumnCount=\"1\">") && rows(&d).rows == [[Cell::Int(2)]], "{}", d.text());
    }

    /// The rows that are only said are there, empty: a loop goes through them in TestComplete. A size that cannot be true is an error, and not fewer rows.
    #[test]
    fn a_table_has_the_rows_that_it_says() {
        let read = |high: &str, wide: usize, rows: &str| {
            let text = format!(r#"<Items><Variable Name="V" Type="Table"><DefValue RowCount="{high}" ColumnCount="{wide}"><Columns />{rows}</DefValue></Variable></Items>"#);
            variables(roxmltree::Document::parse(&text).unwrap().root_element(), 0)[0].inside.clone().unwrap()
        };
        let t = read("60000", 10, r#"<Row No="0" Cell0="a" /><Row No="59999" Cell0="z" />"#);
        assert_eq!((t.rows.len(), &t.rows[59999][0], &t.rows[59998][0], t.wrong), (60000, &Cell::Text("z".into()), &Cell::Text(String::new()), None));
        for (high, wide, rows) in [("150000", 10, r#"<Row No="0" />"#), ("4000000000", 1, ""), ("1", 4_000_000_000, ""), ("2", 1, r#"<Row No="5" Cell0="a" />"#)] {
            let t = read(high, wide, rows);
            assert!(t.rows.is_empty() && t.wrong.is_some(), "{high} {wide}");
        }
        // Those that are written have no limit.
        let many: String = (0..120_000).map(|n| format!(r#"<Row No="{n}" Cell9="x" />"#)).collect();
        assert_eq!(read("120000", 10, &many).rows.len(), 120_000);
    }

    #[test]
    fn wrong_values_are_refused() {
        let set = |xml: &str, value: &str| {
            let (doc, offset) = field(xml);
            Field::argument(doc.root_element(), offset, "x").set(value).is_ok()
        };
        let int = r#"<P ValueType="1" ValueValue="5" />"#;
        assert!(set(int, "-12") && !set(int, "1.5") && !set(int, ""));
        let float = r#"<P ValueType="3" ValueValue="5" />"#;
        assert!(set(float, "-1.5") && set(float, "4.02E15") && !set(float, "4E") && !set(float, "1,5") && !set(float, "nan") && !set(float, "--1"));
        let comma = Field { format: Format::FloatComma, ..Field::argument(field(float).0.root_element(), 0, "x") };
        assert!(comma.set("2,13").is_ok() && comma.set("-7").is_ok() && comma.set("2.13").is_err() && comma.set("2,1,3").is_err());
        let code = r#"<P ParamType="{2B146992-A675-4CF3-9B71-7EE4A1CA11B2}" Expression="i + 1" />"#;
        assert!(set(code, "i + 2") && !set(code, "i + "));
        let last = r#"<P ParamType="{D44DB91E-FD74-4F67-BE3D-951A1238A9AD}" />"#;
        assert!(!set(last, "1"));
    }
}
