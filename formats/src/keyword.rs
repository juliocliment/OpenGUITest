//! Keyword tests (`.tcKDTest`): their steps, and where each value that can be changed is in the file.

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
    Object,
    /// Property of an object on the screen.
    Property,
    Code,
    LastResult,
    Empty,
}

impl Source {
    pub const ALL: [Source; 11] = [
        Source::Text, Source::Int, Source::Float, Source::Bool, Source::Parameter, Source::Variable, Source::Object, Source::Property,
        Source::Code, Source::LastResult, Source::Empty,
    ];
}

const OBJECT: &str = "{FC0DF733-E97F-46DD-8307-EA4DFF891298}";
const PROPERTY: &str = "{5EF65F78-D6E6-4C84-90CA-F464F32D7A1D}";
const CODE: &str = "{2B146992-A675-4CF3-9B71-7EE4A1CA11B2}";
const PARAMETER: &str = "{91E40FC5-34AB-4B37-B86A-789030413699}";
const VARIABLE: &str = "{83D6F80C-4323-4034-92E3-FD2A65D2E6FC}";
const LAST_RESULT: &str = "{D44DB91E-FD74-4F67-BE3D-951A1238A9AD}";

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
    span: Option<Range<usize>>,
    store: Store,
    /// Other attributes that say the same, with `%` where the value goes.
    also: Vec<(Range<usize>, &'static str)>,
    /// Attributes that say where the value comes from, when that can be changed.
    source: Option<(Source, Range<usize>)>,
}

impl Field {
    /// Where the value comes from, when it can be another place.
    pub fn source(&self) -> Option<Source> {
        self.source.as_ref().map(|s| s.0)
    }

    /// The changes that take the value from another place. `value` is checked like any other.
    pub fn assign(&self, source: Source, value: &str) -> Result<Vec<Edit>, String> {
        let (_, range) = self.source.as_ref().ok_or(t!("this value always comes from the same place"))?;
        Ok(vec![Edit { range: range.clone(), text: value_attributes(source, value)? }])
    }

    pub fn editable(&self) -> bool {
        self.span.is_some()
    }

    /// The changes to the file that give it another value.
    pub fn set(&self, value: &str) -> Result<Vec<Edit>, String> {
        let span = self.span.clone().ok_or(t!("this value cannot be changed yet"))?;
        if let Store::Optional(attribute) | Store::OptionalHex(attribute) = self.store {
            // Without a value there is no attribute, and the span is where it would go.
            let written = if self.store == Store::Optional(attribute) { xml::escape(value) } else { xml::encode_hex(value) };
            let text = if value.is_empty() { String::new() } else { format!(" {attribute}=\"{written}\"") };
            return Ok(vec![Edit { range: span, text }]);
        }
        let plain = &check(self.format, value)?;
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
            of_project: format == Format::Variable && n.attribute("VariableType") == Some("2"),
            span: Some(moved(a.range_value(), offset)), store: Store::Plain, also: vec![], source: None,
        })
    }

    /// A value that the file does not have: it is seen, but not changed.
    pub(crate) fn missing(name: &str) -> Field {
        Field { name: name.into(), value: String::new(), format: Format::Empty, choices: vec![], default: None, unset: false, property: false, of_project: false, span: None, store: Store::Plain, also: vec![], source: None }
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
        let source = match field.format {
            Format::Int => Source::Int,
            Format::Float | Format::FloatComma => Source::Float,
            Format::Bool => Source::Bool,
            Format::Text => Source::Text,
            Format::Parameter => Source::Parameter,
            Format::Variable => Source::Variable,
            Format::LastResult => Source::LastResult,
            Format::Empty => Source::Empty,
            Format::Code | Format::Snippet => match kind {
                Some(OBJECT) => Source::Object,
                Some(PROPERTY) => Source::Property,
                _ => Source::Code,
            },
        };
        const VALUE: [&str; 8] = ["VarType", "ValueType", "ValueValue", "ParamType", "VariableType", "VariableName", "Parameter", "Expression"];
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
        Format::LastResult | Format::Empty => return Err(t!("this value cannot be written").into()),
    }.into())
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
        Source::Variable => Ok(format!("ParamType=\"{VARIABLE}\" VariableType=\"4\" VariableName=\"{}\"", xml::escape(&check(Format::Variable, value)?))),
        Source::Object => code(OBJECT),
        Source::Property => code(PROPERTY),
        Source::Code => code(CODE),
        Source::LastResult => Ok(format!("ParamType=\"{LAST_RESULT}\"")),
    }
}

fn moved(r: Range<usize>, offset: usize) -> Range<usize> {
    r.start + offset..r.end + offset
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ObjectCheck {
    Exists,
    Visible,
    NotVisible,
    Enabled,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Comment,
    Group,
    /// Method of an on-screen object, or one of its properties.
    Action { method: String, property: bool },
    Menu,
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
    Message(u8),
    PushFolder,
    PopFolder,
    Delay,
    Code,
    RunApp(String),
    /// A method of a process, or one of its properties; `index` tells apart those of the same program, from 1.
    Process { name: String, action: String, index: usize },
    Stop,
    Return,
    Try,
    Finally,
    Indicator,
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

/// A parameter or a variable of the test.
#[derive(Debug, Clone)]
pub struct Declared {
    pub kind: &'static str,
    /// Its value at the beginning; it has the name of the variable.
    pub field: Field,
    pub description: String,
    /// The name and the description, to change them.
    pub name: Field,
    pub note: Field,
    /// Whether a parameter can be left out.
    pub optional: Option<Field>,
    /// A password: its value is as `secrets` writes it.
    pub secret: bool,
}

#[derive(Debug, Clone)]
pub struct KeywordTest {
    pub parameters: Vec<Declared>,
    pub variables: Vec<Declared>,
    pub steps: Vec<Step>,
}

impl KeywordTest {
    pub fn read(doc: &Doc) -> Result<KeywordTest, String> {
        doc.read(|root, offset| {
            let data = child(root, "TestData").ok_or(t!("it is not a keyword test"))?;
            let parameters = child(root, "Parameters").into_iter().flat_map(|p| p.children()).filter(Node::is_element);
            Ok(KeywordTest {
                parameters: parameters.map(|n| parameter(n, offset)).collect(),
                variables: child(root, "Variables").map(|v| variables(v, offset)).unwrap_or_default(),
                steps: steps(data, offset),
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
                other => other == format && !f.of_project && f.value.eq_ignore_ascii_case(name),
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
    Declared { kind, field, description: note.value.clone(), name, note, optional: Field::attribute(n, offset, "IsOptional", "IsOptional", Format::Bool), secret: false }
}

/// How the older versions of TestComplete wrote that a variable is a text. Its value is in hexadecimal.
const TEXT_TYPE: &str = "{123F0C0F-44B4-4BAF-B0E6-F3F89FD873B5}";

fn variable(n: Node, offset: usize) -> Declared {
    let name = n.attribute("Name").unwrap_or("");
    let value = child(n, "DefValue");
    let formats = [("StrValue", Format::Text), ("IntValue", Format::Int), ("FloatValue", Format::Float), ("BoolValue", Format::Bool)];
    let field = value.and_then(|d| formats.iter().find_map(|(a, f)| Field::attribute(d, offset, a, name, *f)));
    let field = field.or_else(|| {
        // An empty text is not written.
        let d = value.filter(|_| matches!(n.attribute("Type"), Some("String" | "Password" | TEXT_TYPE)))?;
        Some(Field { format: Format::Text, ..Field::literal(d, offset, name, "", "") })
    });
    let kind = match (n.attribute("Type"), field.as_ref().map(|f| f.format)) {
        (Some("Password"), _) => t!("password"),
        (Some("String"), _) | (_, Some(Format::Text)) => t!("text"),
        (Some("Integer"), _) | (_, Some(Format::Int)) => t!("whole number"),
        (Some("Double"), _) | (_, Some(Format::Float)) => "decimal",
        (Some("Boolean"), _) | (_, Some(Format::Bool)) => t!("yes/no"),
        _ => t!("other"),
    };
    let mut field = field.unwrap_or_else(|| Field::literal(n, offset, name, "", ""));
    if field.format == Format::Text {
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
    Declared { kind, field, description: note.value.clone(), name: own, note, optional: None, secret: n.attribute("Type") == Some("Password") }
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
        "575D0372" | "CAAA7522" => Kind::Action { method: attr("Action"), property: matches!(data.attribute("InvokeKind"), Some("2")) },
        "CE294ABA" => Kind::Menu,
        "206B0810" => Kind::Script { unit: attr("Unit"), routine: attr("TestName") },
        "16DC8186" => {
            let path = attr("Path");
            if path.starts_with("Script") {
                Kind::Script { unit: path.rsplit('|').next().unwrap_or("").into(), routine: attr("TestName") }
            } else {
                Kind::Keyword(attr("TestName"))
            }
        }
        "E8089E1C" => Kind::Keyword(attr("TestName")),
        "EEDC9229" => Kind::If,
        "BE98E2BD" => Kind::While,
        "A41774FA" => Kind::IfObject(match attr("CheckMode").get(1..9) {
            None => ObjectCheck::Exists,
            Some("C0FB15D7") => ObjectCheck::Visible,
            Some("0C953BA0") => ObjectCheck::NotVisible,
            Some("D20EFEF6") => ObjectCheck::Enabled,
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
        "DA0842B1" => Kind::Finally,
        "B4307B61" => Kind::Indicator,
        _ => Kind::Unknown(id.into()),
    };
    match kind {
        Kind::Comment => fields.extend(own("Comment", "Comment", Format::Text)),
        Kind::Group => fields.extend(own("GroupName", "GroupName", Format::Text)),
        Kind::SetVariable(_) => fields.extend(own("VariableName", "VariableName", Format::Variable)),
        Kind::CheckTable(_) | Kind::CheckPicture(_) => fields.extend(own("Checkpoint", "Checkpoint", Format::Text)),
        Kind::RunApp(_) => {
            let mut app = own("TestedApp", "TestedApp", Format::Text);
            if let Some(f) = &mut app {
                f.copied(data, offset, "Description", "Runs the \"%\" tested application.");
            }
            fields.extend(app);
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
