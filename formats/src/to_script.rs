//! A keyword test as a routine of a script, in the language of its project. What a line of code cannot say the same as is not made up: it is a comment and an
//! error in the log, so that nobody takes for right a test that does less than before.

use crate::code::{self, braces, call, comment, text};
use crate::describe;
use crate::keyword::{Column, Cond, Field, Format, KeywordTest, Kind, ObjectCheck, Source, Step};
use crate::languages::Language;
use crate::script::Piece;
use std::collections::HashMap;

type P<T> = Result<T, String>;

/// A test that has been written as a routine.
#[derive(Debug, Default)]
pub struct Written {
    /// Its lines, whole.
    pub lines: Vec<String>,
    /// The other scripts that it calls.
    pub units: Vec<String>,
    /// What could not be written, as its steps are told.
    pub left: Vec<String>,
}

struct Line {
    depth: usize,
    text: String,
    /// What it calls, when that may give something: it goes to `LastResult` if somebody uses it.
    gives: Option<String>,
    /// It may give something, and it is not known what.
    lost: bool,
}

struct Writer<'a> {
    l: Option<Language>,
    test: &'a str,
    /// Where the rows of each variable with data are now, by its name in lower case.
    tables: &'a HashMap<String, String>,
    out: Vec<Line>,
    depth: usize,
    /// Names that the routine needs besides those of the test.
    more: Vec<String>,
    last: bool,
    /// How many times somebody has used what the last step gave.
    reads: usize,
    units: Vec<String>,
    left: Vec<String>,
    /// The name of the routine, that in two languages says what it gives, and the script where it is.
    name: &'a str,
    own: &'a str,
    /// The names of the test.
    taken: &'a [String],
}

const LAST: &str = "LastResult";

/// A value that is not of a step: what a variable or a parameter begins with.
fn literal(l: Option<Language>, f: &Field) -> P<String> {
    Ok(match f.format {
        Format::Text => text(l, &f.value),
        Format::Int if f.value.trim().parse::<i64>().is_ok() => f.value.trim().into(),
        Format::Float | Format::FloatComma if f.value.trim().replace(',', ".").parse::<f64>().is_ok() => f.value.trim().replace(',', "."),
        Format::Bool => code::truth(l, f.value.eq_ignore_ascii_case("True") || f.value == "-1" || f.value == "1").into(),
        _ => return Err(tf!("the value of {} cannot be written as code", f.name)),
    })
}

/// The values that are given, up to the last one: the others are what the method takes by itself.
fn given(s: &Step) -> &[Field] {
    let all = &s.fields[s.arguments.clone()];
    &all[..all.iter().rposition(|f| !f.unset && f.format != Format::Empty && f.default.as_deref() != Some(f.value.as_str())).map_or(0, |i| i + 1)]
}

/// Every place of a text where another one is, whatever its capital letters, when nothing of a name goes on after it.
fn swapped(code: &str, from: &str, to: impl Fn(&str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), code);
    let plain = |t: &str| t.to_ascii_lowercase();
    while let Some(i) = plain(rest).find(&plain(from)) {
        let after = &rest[i + from.len()..];
        let name: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        out.push_str(&rest[..i]);
        out.push_str(&to(&name).unwrap_or_else(|| format!("{}{name}", &rest[i..i + from.len()])));
        rest = &after[name.len()..];
    }
    out + rest
}

impl Writer<'_> {
    fn add(&mut self, text: impl Into<String>) {
        self.out.push(Line { depth: self.depth, text: text.into(), gives: None, lost: false });
    }

    fn end(&self) -> &'static str {
        if braces(self.l) || self.l.is_none() { ";" } else { "" }
    }

    fn assign(&self, name: &str, value: &str) -> String {
        format!("{name} {} {value}{}", if self.l.is_none() { ":=" } else { "=" }, self.end())
    }

    /// Something that may be the last result of the step that comes next.
    fn give(&mut self, of: &str, method: &str, args: &[String]) {
        let text = call(self.l, of, method, args);
        let value = text.strip_prefix("Call ").unwrap_or(&text).trim_end_matches(';').to_string();
        self.out.push(Line { depth: self.depth, text, gives: Some(value), lost: false });
    }

    /// Somebody uses what the last step gave. It may be one that is inside of something, that is not always done: then the one before it gives it too.
    fn uses_last(&mut self) -> P<()> {
        (self.last, self.reads) = (true, self.reads + 1);
        let mut depth = self.depth;
        for i in (0..self.out.len()).rev() {
            let at = self.out[i].depth;
            depth = depth.min(at);
            if self.out[i].lost {
                // The one before it would be taken for it.
                return Err(t!("what the step before it gives is not known").into());
            }
            if let Some(value) = self.out[i].gives.clone() {
                // In VBScript an object is given in another way.
                let set = self.l == Some(Language::VBScript) && value.starts_with("TestedApps.");
                self.out[i].text = format!("{}{}", if set { "Set " } else { "" }, self.assign(LAST, &value));
                if at == depth {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// What a turn of a loop gives may be used by the next one.
    fn turns(&mut self, reads: usize) -> P<()> {
        if self.reads > reads { self.uses_last() } else { Ok(()) }
    }

    /// A variable or a parameter of the test as it was declared: there its capital letters are the same, and in some languages they are not.
    fn own_name(&self, name: &str) -> String {
        self.taken.iter().find(|t| t.eq_ignore_ascii_case(name)).cloned().unwrap_or_else(|| name.into())
    }

    /// A name for something that the test did not have.
    fn free(&mut self, base: &str) -> String {
        let free = (1..).map(|n| if n == 1 { base.to_string() } else { format!("{base}{n}") }).find(|n| !self.more.contains(n) && !self.taken.iter().any(|t| t.eq_ignore_ascii_case(n))).unwrap_or_default();
        self.more.push(free.clone());
        free
    }

    fn rows(&self, c: &Column) -> P<String> {
        Ok(match c.of {
            Source::ProjectVariable => format!("Project.Variables.{}", c.variable),
            Source::SuiteVariable => format!("ProjectSuite.Variables.{}", c.variable),
            _ => format!("Project.Variables.{}", self.tables.get(&c.variable.to_lowercase()).ok_or_else(|| tf!("the rows of {} are not there", c.variable))?),
        })
    }

    /// Code of a step: what it says of the variables and of the parameters of its own test is of the routine now.
    fn own_code(&mut self, code: &str) -> P<String> {
        let mut code = code.to_string();
        for (part, tables) in [("Variables", true), ("Parameters", false)] {
            let to = |n: &str| Some(self.tables.get(&n.to_lowercase()).filter(|_| tables).map_or_else(|| self.own_name(n), |t| format!("Project.Variables.{t}")));
            code = swapped(&code, &format!("KeywordTests.{}.{part}.", self.test), to);
            // As C#Script and C++Script say it.
            let begins = format!("KeywordTests[\"{}\"][\"{part}\"][\"", self.test);
            while let Some(i) = code.find(&begins) {
                let rest = &code[i + begins.len()..];
                let end = rest.find("\"]").ok_or(t!("its code uses the test in a way that is not known"))?;
                code = format!("{}{}{}", &code[..i], to(&rest[..end]).unwrap_or_default(), &rest[end + 2..]);
            }
        }
        let low = code.to_lowercase();
        if low.contains("keywordtests") && low.contains(&self.test.to_lowercase()) && ["variables", "parameters"].iter().any(|w| low.contains(w)) {
            return Err(t!("its code uses the test in a way that is not known").into());
        }
        if code.contains(LAST) {
            self.uses_last()?;
        }
        Ok(code)
    }

    /// A value between others: code keeps its own order.
    fn side(&mut self, f: &Field) -> P<String> {
        let text = self.value(f)?;
        let plain = text.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
        Ok(if matches!(f.format, Format::Code | Format::Snippet) && !plain { format!("({text})") } else { text })
    }

    fn value(&mut self, f: &Field) -> P<String> {
        Ok(match f.format {
            Format::Parameter => self.own_name(&f.value),
            Format::Variable if f.of_project => format!("Project.Variables.{}", f.value),
            Format::Variable if f.of_suite => format!("ProjectSuite.Variables.{}", f.value),
            Format::Variable => self.own_name(&f.value),
            Format::LastResult => {
                self.uses_last()?;
                LAST.into()
            }
            Format::Column => {
                let c = Column::read(&f.value).ok_or_else(|| tf!("the value of {} cannot be written as code", f.name))?;
                let name = text(self.l, &c.name);
                if self.l.is_none() { format!("{}.Value[{name}]", self.rows(&c)?) } else { format!("{}.Value({name})", self.rows(&c)?) }
            }
            Format::Code | Format::Snippet => self.own_code(&f.value)?,
            _ => code::value(self.l, f)?,
        })
    }

    fn arguments(&mut self, s: &Step) -> P<Vec<String>> {
        given(s).iter().map(|f| self.value(f)).collect()
    }

    /// The same for a test or a routine, also those that it takes by itself: it may take others now.
    fn all_given(&mut self, s: &Step) -> P<Vec<String>> {
        let all = &s.fields[s.arguments.clone()];
        let last = all.iter().rposition(|f| !f.unset && f.format != Format::Empty).map_or(0, |i| i + 1);
        all[..last].iter().map(|f| self.value(f)).collect()
    }

    fn condition(&mut self, s: &Step, c: &Cond, nested: bool) -> P<String> {
        Ok(match c {
            Cond::Compare { operator, left, right } => {
                // Equal, different, greater, greater or equal, less, less or equal.
                let signs = match self.l {
                    None | Some(Language::VBScript) => ["=", "<>", ">", ">=", "<", "<="],
                    _ => ["==", "!=", ">", ">=", "<", "<="],
                };
                let sign = signs.get(usize::from(*operator)).ok_or(t!("a condition that is not known"))?;
                let (left, right) = (self.side(&s.fields[*left])?, self.side(&s.fields[*right])?);
                let text = format!("{left} {sign} {right}");
                // There `and` goes before the comparisons.
                if nested && self.l.is_none() { format!("({text})") } else { text }
            }
            Cond::Group { and, items } => {
                let word = match (self.l, *and) {
                    (None | Some(Language::Python), true) => " and ",
                    (None | Some(Language::Python), false) => " or ",
                    (Some(Language::VBScript), true) => " And ",
                    (Some(Language::VBScript), false) => " Or ",
                    (_, true) => " && ",
                    (_, false) => " || ",
                };
                let several = items.len() > 1;
                let all = items.iter().map(|i| self.condition(s, i, several)).collect::<P<Vec<_>>>()?;
                if all.is_empty() {
                    return Err(t!("an empty condition").into());
                }
                let text = all.join(word);
                if nested && several { format!("({text})") } else { text }
            }
        })
    }

    fn open(&mut self, head: &str) {
        match self.l {
            None => {
                self.add(head);
                self.add("begin");
            }
            Some(Language::VBScript | Language::Python) => self.add(head),
            _ => {
                self.add(head);
                self.add("{");
            }
        }
        self.depth += 1;
    }

    /// `end` is how VBScript closes it. In DelphiScript nothing goes before an `else`.
    fn close(&mut self, end: &str, goes_on: bool) {
        let empty = self.out.iter().rev().take_while(|l| l.depth >= self.depth).all(|l| l.text.is_empty() || l.text.starts_with('#'));
        if self.l == Some(Language::Python) && empty {
            self.add("pass");
        }
        self.depth -= 1;
        match self.l {
            None => self.add(if goes_on { "end" } else { "end;" }),
            Some(Language::Python) => {}
            Some(Language::VBScript) => if !goes_on { self.add(end) },
            _ => self.add("}"),
        }
    }

    fn head(&self, word: &str, condition: &str) -> String {
        match (self.l, word) {
            (None, "if") => format!("if {condition} then"),
            (None, _) => format!("while {condition} do"),
            (Some(Language::VBScript), "if") => format!("If {condition} Then"),
            (Some(Language::VBScript), _) => format!("While {condition}"),
            (Some(Language::Python), _) => format!("{word} {condition}:"),
            _ => format!("{word}({condition})"),
        }
    }

    fn not(&self, what: &str) -> String {
        match self.l {
            None => format!("not {what}"),
            Some(Language::VBScript) => format!("Not {what}"),
            Some(Language::Python) => format!("not {what}"),
            _ => format!("!{what}"),
        }
    }

    /// A step that is not written: what it was, and an error when the routine runs.
    fn leave(&mut self, s: &Step, why: &str) {
        let told = describe::plain(&describe::step(s));
        let told = if s.children.is_empty() { told } else { tf!("{told}, with {} steps inside", s.count() - 1; told = told) };
        for l in comment(self.l, &tf!("Not converted ({why}): {told}"; why = why, told = told)) {
            self.add(l);
        }
        let said = tf!("This step could not be converted to script: {}", told.lines().next().unwrap_or(""));
        let text = call(self.l, "Log", "Error", &[text(self.l, &said)]);
        self.out.push(Line { depth: self.depth, text, gives: None, lost: true });
        self.left.push(told);
    }

    fn block(&mut self, steps: &[Step]) {
        let steps = &paired(steps)[..];
        let mut i = 0;
        while i < steps.len() {
            let s = &steps[i];
            // What goes with this one: its `Else`, or its `Catch` and its `Finally`.
            let more = steps[i + 1..].iter().take_while(|n| !n.disabled && match &s.kind {
                Kind::If | Kind::IfObject(_) => matches!(n.kind, Kind::Else),
                Kind::Try => matches!(n.kind, Kind::Catch | Kind::Finally),
                _ => false,
            }).count();
            let more = if matches!(s.kind, Kind::If | Kind::IfObject(_)) { more.min(1) } else { more };
            let (begins, depth, left) = (self.out.len(), self.depth, self.left.len());
            if s.disabled && !matches!(s.kind, Kind::Comment) {
                // All of it, each line: half of an `if` would not be code.
                let mut apart = Writer { out: vec![], more: vec![], units: vec![], left: vec![], ..*self };
                let mut on = s.clone();
                on.disabled = false;
                apart.block(std::slice::from_ref(&on));
                for l in apart.out {
                    let text = format!("{}{}", "  ".repeat(l.depth - depth), l.text);
                    comment(self.l, &text).into_iter().for_each(|t| self.add(t));
                }
                i += 1;
                continue;
            }
            if let Some(d) = s.description.as_ref().filter(|d| !d.trim().is_empty() && !matches!(s.kind, Kind::Comment)) {
                comment(self.l, d).into_iter().for_each(|t| self.add(t));
            }
            if let Err(why) = self.step(s, &steps[i + 1..i + 1 + more]) {
                // Nothing of it stays half written.
                self.out.truncate(begins);
                self.depth = depth;
                self.left.truncate(left);
                self.leave(s, &why);
                for n in &steps[i + 1..i + 1 + more] {
                    self.leave(n, &why);
                }
            }
            i += 1 + more;
        }
    }

    fn step(&mut self, s: &Step, more: &[Step]) -> P<()> {
        let first = || s.fields.first().map(|f| f.value.clone()).unwrap_or_default();
        let cannot = || Err(t!("it has no line of code that does the same").to_string());
        // The others do not wait for an object, whatever they have.
        if s.wait.is_some() && !matches!(s.kind, Kind::Comment | Kind::Group | Kind::Keyword(_) | Kind::While | Kind::For | Kind::DataLoop(_)) {
            return Err(t!("it has its own wait for the object").into());
        }
        match &s.kind {
            Kind::Comment => comment(self.l, &first()).into_iter().for_each(|t| self.add(t)),
            Kind::Group => {
                let name = first();
                comment(self.l, &tf!("Group: {name}"; name = name)).into_iter().for_each(|t| self.add(t));
                self.block(&s.children);
                comment(self.l, &tf!("End of the group: {name}"; name = name)).into_iter().for_each(|t| self.add(t));
            }
            Kind::Action { method, property, .. } => {
                let object = self.value(s.field("Object").ok_or(t!("a step without its object"))?)?;
                let args = self.arguments(s)?;
                match (property, &args[..]) {
                    (false, _) => self.give(&object, method, &args),
                    (true, [value]) => {
                        let text = self.assign(&format!("{object}.{method}"), value);
                        self.add(text);
                    }
                    (true, _) => return cannot(),
                }
            }
            Kind::Menu(menu) => {
                let object = self.value(s.field("Object").ok_or(t!("a step without its object"))?)?;
                let args = self.arguments(s)?;
                self.give(&format!("{object}.{menu}"), "Click", &args);
            }
            Kind::Script { unit, routine } => {
                let args = self.all_given(s)?;
                let here = unit.eq_ignore_ascii_case(self.own);
                if routine.eq_ignore_ascii_case(self.name) {
                    return Err(tf!("its routine is called {name} too"; name = routine));
                }
                if !here && !self.units.iter().any(|u| u.eq_ignore_ascii_case(unit)) {
                    self.units.push(unit.clone());
                }
                // With its script: another one may have a routine with the same name.
                let of = if here { "" } else { unit.as_str() };
                self.give(of, routine, &args);
            }
            Kind::Keyword(test) => {
                let args = self.all_given(s)?;
                self.give(&format!("KeywordTests.{test}"), "Run", &args);
            }
            Kind::RunApp(name) => {
                let args = self.arguments(s)?;
                self.give(&format!("TestedApps.{name}"), "Run", &args);
            }
            Kind::CheckProperty => {
                let field = |name: &str| s.field(name).ok_or_else(|| tf!("that step has no {name}"; name = name));
                let condition = field("Condition")?.value.parse::<usize>().ok().and_then(|n| code::CONDITIONS.get(n)).ok_or(t!("a condition that is not known"))?;
                let mut args = vec![self.value(field("Object")?)?, self.value(field("Property")?)?, condition.to_string(), self.value(field("Value")?)?];
                if let Some(f) = s.field("CaseSensitive").filter(|f| !f.unset && f.format != Format::Empty && !f.value.eq_ignore_ascii_case("True")) {
                    args.push(self.value(f)?);
                }
                self.give("aqObject", "CheckProperty", &args);
            }
            Kind::CompareProperty => {
                let field = |name: &str| s.field(name).ok_or_else(|| tf!("that step has no {name}"; name = name));
                let mut args = vec![self.value(field("Property")?)?, self.value(field("Condition")?)?, self.value(field("Value")?)?];
                args.push(match s.field("CaseSensitive").filter(|f| !f.unset && f.format != Format::Empty) {
                    Some(f) => self.value(f)?,
                    None => code::truth(self.l, true).into(),
                });
                // The step is an error when it is not met, and the method, by itself, only a warning.
                args.push("3".into());
                self.give("aqObject", "CompareProperty", &args);
            }
            Kind::CheckTable(name) => self.give(&format!("Tables.{name}"), "Check", &[]),
            Kind::PushIndicator | Kind::CounterStart | Kind::CounterCheck | Kind::CompareFiles | Kind::Screenshot => {
                let args = self.arguments(s)?;
                let (of, method) = match &s.kind {
                    Kind::PushIndicator => ("Indicator", "PushText"),
                    Kind::CounterStart => ("aqPerformance", "Start"),
                    Kind::CounterCheck => ("aqPerformance", "Check"),
                    Kind::CompareFiles => ("Files", "Compare"),
                    _ => ("Log", "Picture"),
                };
                self.give(of, method, &args);
            }
            Kind::CounterValue => {
                let mut args = self.arguments(s)?;
                let text = if braces(self.l) {
                    args.insert(0, text(self.l, "Value"));
                    format!("aqPerformance.$get({})", args.join(", "))
                } else if args.is_empty() {
                    "aqPerformance.Value".into()
                } else if self.l.is_none() {
                    format!("aqPerformance.Value[{}]", args.join(", "))
                } else {
                    format!("aqPerformance.Value({})", args.join(", "))
                };
                // By itself it does nothing, and in some languages it is not even a line.
                self.out.push(Line { depth: self.depth, text: String::new(), gives: Some(text), lost: false });
            }
            Kind::PopIndicator => self.give("Indicator", "PopText", &[]),
            Kind::Process { name, action, index } => {
                let args = self.arguments(s)?;
                let name = text(self.l, name);
                let of = if *index > 1 { format!("Sys.Process({name}, {index})") } else { format!("Sys.Process({name})") };
                self.give(&of, action, &args);
            }
            Kind::CheckFile(name) => {
                let args = self.arguments(s)?;
                self.give(&format!("Files.{name}"), "Check", &args);
            }
            Kind::CheckXml(name) => {
                let args = self.arguments(s)?;
                self.give(&format!("XML.{name}"), "Check", &args);
            }
            Kind::Message(kind) => {
                let args = self.arguments(s)?;
                let method = ["Message", "Error", "Warning", "Event"].get(usize::from(*kind)).ok_or(t!("a message of a kind that is not known"))?;
                self.give("Log", method, &args);
            }
            Kind::PushFolder => {
                let args = self.arguments(s)?;
                self.give("Log", "AppendFolder", &args);
            }
            Kind::PopFolder => self.give("Log", "PopLogFolder", &[]),
            Kind::Delay => {
                let args = self.arguments(s)?;
                self.give("", "Delay", &args);
            }
            Kind::Stop => {
                let message = s.field("ErrorMessage").filter(|f| !f.unset && !(f.format == Format::Text && f.value.is_empty()));
                if let Some(m) = message {
                    let m = self.value(m)?;
                    let text = call(self.l, "Log", "Error", &[m]);
                    self.add(text);
                }
                let only = self.value(s.field("CurrentTestOnly").ok_or(t!("it has no line of code that does the same"))?)?;
                let text = call(self.l, "Runner", "Stop", &[only]);
                self.add(text);
            }
            Kind::Return => {
                let value = self.arguments(s)?.into_iter().next();
                let (none, name) = (value.is_none(), self.name.to_string());
                let value = value.unwrap_or_default();
                match self.l {
                    None => {
                        if !none {
                            let text = self.assign("Result", &value);
                            self.add(text);
                        }
                        self.add("Exit;");
                    }
                    Some(Language::VBScript) => {
                        if !none {
                            self.add(format!("{name} = {value}"));
                        }
                        self.add("Exit Function");
                    }
                    Some(Language::Python) => self.add(format!("return {value}").trim_end()),
                    _ => self.add(format!("return {value}").trim_end().to_string() + ";"),
                }
            }
            Kind::Code => {
                let code = self.own_code(first().trim())?;
                let code = code.trim_end_matches(';').trim();
                if code.is_empty() {
                    return Ok(());
                }
                let alone = is_expression(self.l, code);
                // Several sentences, or one that is not a call, stay as they are.
                let text = if self.l == Some(Language::VBScript) && alone && code.ends_with(')') && !code.to_ascii_lowercase().starts_with("call ") { format!("Call {code}") } else { format!("{code}{}", self.end()) };
                if alone {
                    self.out.push(Line { depth: self.depth, text, gives: Some(code.into()), lost: false });
                } else {
                    text.lines().for_each(|t| self.out.push(Line { depth: self.depth, text: t.trim_end().into(), gives: None, lost: true }));
                }
            }
            Kind::SetVariable(name) => {
                let of = s.field("VariableName");
                let name = if of.is_some_and(|f| f.of_project) { format!("Project.Variables.{name}") } else if of.is_some_and(|f| f.of_suite) { format!("ProjectSuite.Variables.{name}") } else { self.own_name(name) };
                let value = s.fields[s.arguments.clone()].first().ok_or(t!("a variable without its value"))?;
                let value = self.value(value)?;
                let text = self.assign(&name, &value);
                self.add(text);
            }
            Kind::If | Kind::IfObject(_) => {
                let condition = if let Kind::IfObject(check) = &s.kind {
                    let object = self.value(s.field("Object").ok_or(t!("a step without its object"))?)?;
                    let (what, yes) = match check {
                        ObjectCheck::Exists => ("Exists", true),
                        ObjectCheck::NotExists => ("Exists", false),
                        ObjectCheck::Visible => ("VisibleOnScreen", true),
                        ObjectCheck::NotVisible => ("VisibleOnScreen", false),
                        ObjectCheck::Enabled => ("Enabled", true),
                        ObjectCheck::Disabled => ("Enabled", false),
                        ObjectCheck::Unknown => return cannot(),
                    };
                    let asked = format!("{object}.{what}");
                    if yes { asked } else { self.not(&asked) }
                } else {
                    self.condition(s, s.cond.as_ref().ok_or(t!("an empty condition"))?, false)?
                };
                let head = self.head("if", &condition);
                self.open(&head);
                self.block(&s.children);
                self.close("End If", !more.is_empty());
                if let Some(e) = more.first() {
                    self.open(match self.l { Some(Language::VBScript) => "Else", Some(Language::Python) => "else:", _ => "else" });
                    self.block(&e.children);
                    self.close("End If", false);
                }
            }
            Kind::While => {
                let reads = self.reads;
                let cond = s.cond.as_ref().ok_or(t!("an empty condition"))?;
                let condition = self.condition(s, cond, false)?;
                let head = self.head("while", &condition);
                self.open(&head);
                self.block(&s.children);
                // Each turn asks again for what the last step gave.
                self.turns(reads)?;
                self.close("WEnd", false);
            }
            Kind::For => {
                let fields = &s.fields[s.arguments.clone()];
                let [var, from, to, by, ..] = fields else { return cannot() };
                let by: i64 = if by.unset || by.value.is_empty() { 1 } else { by.value.trim().parse().map_err(|_| t!("how much it goes up each time is not a number"))? };
                if by == 0 || !matches!(by, -1_000_000..=1_000_000) {
                    return cannot();
                }
                let var = if var.value.is_empty() { None } else { Some(self.value(var)?) };
                let (from, mut to, fixed) = (self.value(from)?, self.side(to)?, to.format == Format::Int);
                if !fixed {
                    // It is asked only once, before the first turn.
                    let last = self.free("LastTurn");
                    let text = self.assign(&last, &to);
                    self.add(text);
                    to = last;
                }
                // The turns are counted apart: what the steps do with the variable does not change how many there are, and it ends with that of the last one.
                let turn = self.free("Turn");
                let text = self.assign(&turn, &from);
                self.add(text);
                let head = self.head("while", &format!("{turn} {} {to}", if by > 0 { "<=" } else { ">=" }));
                let reads = self.reads;
                self.open(&head);
                if let Some(var) = var {
                    let text = self.assign(&var, &turn);
                    self.add(text);
                }
                self.block(&s.children);
                self.turns(reads)?;
                let next = self.assign(&turn, &format!("{turn} {} {}", if by > 0 { "+" } else { "-" }, by.abs()));
                self.add(next);
                self.close("WEnd", false);
            }
            Kind::DataLoop(_) => {
                let of = s.field("VariableName").ok_or(t!("a loop without its variable"))?;
                let source = if of.of_project { Source::ProjectVariable } else if of.of_suite { Source::SuiteVariable } else { Source::Variable };
                let rows = self.rows(&Column { of: source, variable: of.value.clone(), name: "x".into() })?;
                let said = |n: &str| s.field(n).map_or("", |f| f.value.as_str());
                let row = |on: &str, n: &str| if said(on) == "False" { said(n).trim().parse::<u32>().map(Some).map_err(|_| t!("a row that is not a number").to_string()) } else { Ok(None) };
                let (from, to) = (row("FromBegin", "StartRecord")?.filter(|n| *n > 1), row("ToEnd", "StopIndex")?);
                let text = call(self.l, &rows, "Reset", &[]);
                self.add(text);
                let counts = from.is_some() || to.is_some();
                let index = if counts { self.free("RecordIdx") } else { String::new() };
                if counts {
                    let text = self.assign(&index, "1");
                    self.add(text);
                }
                let ended = call(self.l, &rows, "IsEOF", &[]);
                let goes = self.not(ended.strip_prefix("Call ").unwrap_or(&ended).trim_end_matches(';'));
                let condition = match (to, self.l) {
                    (None, _) => goes,
                    (Some(n), None) => format!("({goes}) and ({index} <= {n})"),
                    (Some(n), Some(Language::VBScript)) => format!("({goes}) And {index} <= {n}"),
                    (Some(n), Some(Language::Python)) => format!("{goes} and {index} <= {n}"),
                    (Some(n), _) => format!("{goes} && {index} <= {n}"),
                };
                let head = self.head("while", &condition);
                let reads = self.reads;
                self.open(&head);
                if let Some(n) = from {
                    let head = self.head("if", &format!("{index} >= {n}"));
                    self.open(&head);
                }
                self.block(&s.children);
                if from.is_some() {
                    self.close("End If", false);
                }
                self.turns(reads)?;
                let text = call(self.l, &rows, "Next", &[]);
                self.add(text);
                if counts {
                    let text = self.assign(&index, &format!("{index} + 1"));
                    self.add(text);
                }
                self.close("WEnd", false);
            }
            Kind::Try => {
                let (catch, last) = (more.iter().find(|m| m.kind == Kind::Catch), more.iter().find(|m| m.kind == Kind::Finally));
                if more.is_empty() || more.iter().filter(|m| m.kind == Kind::Catch).count() > 1 || more.iter().position(|m| m.kind == Kind::Finally).is_some_and(|i| i + 1 < more.len()) {
                    return Err(t!("a Try without what goes with it").into());
                }
                // An action that fails is an error of the log and the test goes on; from a line of code, the `Catch` would have it.
                if acts(&s.children) {
                    return Err(t!("an action that fails inside of it would be caught").into());
                }
                // Only the description of what went wrong is the same.
                if catch.is_some_and(|c| c.field("CatchLastResultType").is_some_and(|f| f.value != "1")) {
                    return cannot();
                }
                match self.l {
                    l if braces(l) => {
                        self.open("try");
                        self.block(&s.children);
                        self.close("", false);
                        if let Some(c) = catch {
                            self.open("catch(e)");
                            self.caught("e.message");
                            self.block(&c.children);
                            self.close("", false);
                        }
                        if let Some(f) = last {
                            self.open("finally");
                            self.block(&f.children);
                            self.close("", false);
                        }
                    }
                    Some(Language::Python) => {
                        self.open("try:");
                        self.block(&s.children);
                        self.close("", false);
                        if let Some(c) = catch {
                            self.open("except Exception as e:");
                            self.caught("str(e)");
                            self.block(&c.children);
                            self.close("", false);
                        }
                        if let Some(f) = last {
                            self.open("finally:");
                            self.block(&f.children);
                            self.close("", false);
                        }
                    }
                    None => {
                        // There each one is of its own.
                        for _ in [catch, last].iter().flatten() {
                            self.add("try");
                            self.depth += 1;
                        }
                        self.block(&s.children);
                        if let Some(c) = catch {
                            self.depth -= 1;
                            self.add("except");
                            self.depth += 1;
                            self.caught("ExceptionMessage");
                            self.block(&c.children);
                            self.depth -= 1;
                            self.add("end;");
                        }
                        if let Some(f) = last {
                            self.depth -= 1;
                            self.add("finally");
                            self.depth += 1;
                            self.block(&f.children);
                            self.depth -= 1;
                            self.add("end;");
                        }
                    }
                    _ => return cannot(),
                }
            }
            _ => return cannot(),
        }
        Ok(())
    }

    /// What the `Catch` leaves for the step that comes next: nothing is written when nobody uses it.
    fn caught(&mut self, value: &str) {
        self.out.push(Line { depth: self.depth, text: String::new(), gives: Some(value.into()), lost: false });
    }
}

/// Whether something is done with the program.
fn acts(steps: &[Step]) -> bool {
    steps.iter().any(|s| !s.disabled && (matches!(s.kind, Kind::Action { .. } | Kind::Menu(_) | Kind::Process { .. }) || acts(&s.children)))
}

/// Whether some code is only one expression: what it gives is the last result.
fn is_expression(l: Option<Language>, code: &str) -> bool {
    let Some(language) = l else { return crate::languages::expression(None, code).is_ok() };
    if matches!(language, Language::VBScript | Language::Python) {
        return !code.contains('\n') && !crate::languages::assigns(l, code);
    }
    let pieces = crate::languages::pieces_in(l, code);
    let (mut depth, bytes) = (0, code.as_bytes());
    let near = |i: Option<usize>| i.and_then(|i| bytes.get(i)).copied().unwrap_or(b' ');
    if pieces.first().is_some_and(|p| p.1 == Piece::Keyword && !["new", "this", "typeof", "null", "true", "false"].contains(&&code[p.0.clone()])) || pieces.iter().any(|p| p.1 == Piece::Comment) {
        return false;
    }
    !pieces.into_iter().filter(|p| p.1 == Piece::Symbol).flat_map(|p| p.0).any(|i| {
        match near(Some(i)) {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b';' => return true,
            b'=' if depth == 0 => return near(Some(i + 1)) != b'=' && !b"=<>!".contains(&near(i.checked_sub(1))),
            _ => {}
        }
        false
    })
}

/// A comment or a step that is off between a step and the one that goes with it is inside of the second one: they have to be together.
fn paired(steps: &[Step]) -> Vec<Step> {
    let mut out: Vec<Step> = vec![];
    for s in steps {
        let goes = match s.kind {
            _ if s.disabled => false,
            Kind::Else | Kind::Catch | Kind::Finally => {
                let at = out.iter().rposition(|o| !o.disabled && o.kind != Kind::Comment);
                at.is_some_and(|i| if s.kind == Kind::Else { matches!(out[i].kind, Kind::If | Kind::IfObject(_)) } else { matches!(out[i].kind, Kind::Try | Kind::Catch) })
            }
            _ => false,
        };
        let mut s = s.clone();
        if goes {
            let first = out.iter().rposition(|o| !o.disabled && o.kind != Kind::Comment).map_or(out.len(), |i| i + 1);
            s.children.splice(0..0, out.split_off(first));
        }
        out.push(s);
    }
    out
}

fn returns(steps: &[Step]) -> bool {
    steps.iter().any(|s| !s.disabled && (matches!(s.kind, Kind::Return) || returns(&s.children)))
}

/// The variables of a test whose rows are used by something that is written: they have to be somewhere else, because a routine has none.
pub fn tables(test: &KeywordTest) -> Vec<usize> {
    fn used(steps: &[Step], name: &str) -> bool {
        steps.iter().filter(|s| !s.disabled).any(|s| s.fields.iter().any(|f| f.is_local() && f.variable().is_some_and(|v| v.eq_ignore_ascii_case(name)) || matches!(f.format, Format::Code | Format::Snippet) && f.value.to_lowercase().contains(&format!("variables.{}", name.to_lowercase()))) || used(&s.children, name))
    }
    test.variables.iter().enumerate().filter(|(_, v)| (v.data.is_some() || v.inside.is_some()) && used(&test.steps, &v.name.value)).map(|(i, _)| i).collect()
}

/// A test as a routine of the script `own`. `called` is the name of the test, and `tables`, where the rows of its variables are in the project now.
pub fn write(test: &KeywordTest, called: &str, name: &str, own: &str, l: Option<Language>, tables: &HashMap<String, String>) -> Written {
    let taken: Vec<String> = test.variables.iter().chain(&test.parameters).map(|d| d.name.value.clone()).chain([name.to_string()]).collect();
    let mut w = Writer { l, test: called, tables, own, taken: &taken, out: vec![], depth: 1, more: vec![], last: false, reads: 0, units: vec![], left: vec![], name };
    w.block(&test.steps);
    let gives = returns(&test.steps);
    // What goes before: the names, and what each one begins with.
    let locals: Vec<_> = test.variables.iter().filter(|v| v.data.is_none() && v.inside.is_none()).collect();
    let mut names: Vec<String> = locals.iter().map(|v| v.name.value.clone()).chain(std::mem::take(&mut w.more)).collect();
    if w.last {
        names.push(LAST.into());
    }
    let mut left = std::mem::take(&mut w.left);
    let mut first = vec![];
    for v in &locals {
        let value = if v.secret { Err(String::new()) } else { literal(l, &v.field) };
        let value = value.unwrap_or_else(|_| {
            left.push(tf!("the initial value of {}", v.name.value));
            text(l, "")
        });
        first.push(format!("  {}", w.assign(&v.name.value, &value)));
    }
    // Each time that the test runs, its rows begin again.
    let mut rows: Vec<&String> = tables.values().collect();
    rows.sort();
    for t in rows {
        let reset = call(l, &format!("Project.Variables.{t}"), "Reset", &[]);
        // A loop already does it.
        if w.out.iter().find(|o| o.text.contains(&format!("Project.Variables.{t}"))).is_none_or(|o| o.text != reset) {
            first.push(format!("  {reset}"));
        }
    }
    if w.last {
        // Nobody may have given anything yet.
        first.push(format!("  {}", w.assign(LAST, &text(l, ""))));
    }
    let parameter = |p: &crate::keyword::Declared| {
        let optional = p.optional.as_ref().is_some_and(|o| o.value.eq_ignore_ascii_case("True"));
        let value = literal(l, &p.field).unwrap_or_else(|_| text(l, ""));
        (p.name.value.clone(), optional.then_some(value))
    };
    let given: Vec<(String, Option<String>)> = test.parameters.iter().map(parameter).collect();
    // One with a value of its own cannot go before one without it.
    let whole = given.iter().skip_while(|g| g.1.is_none()).all(|g| g.1.is_some());
    if !whole || matches!(l, Some(Language::VBScript)) || braces(l) && l != Some(Language::JavaScript) {
        left.extend(given.iter().filter(|g| g.1.is_some()).map(|g| tf!("the default value of {}", g.0)));
    }
    let list = given.iter().map(|(n, v)| match (l, v) {
        (None, Some(v)) if whole => format!("{n} : OleVariant = {v}"),
        (None, _) => format!("{n} : OleVariant"),
        (Some(Language::JavaScript | Language::Python), Some(v)) if whole => format!("{n} = {v}"),
        _ => n.clone(),
    }).collect::<Vec<_>>();
    let list = if l.is_none() { list.join("; ") } else { list.join(", ") };
    let mut out: Vec<String> = vec![];
    if !test.tags.is_empty() {
        out.extend(comment(l, &test.tags.iter().map(|t| format!("@{t}")).collect::<Vec<_>>().join(" ")).into_iter().map(|c| c.replacen("// ", "//", 1).replacen("' ", "'", 1).replacen("# ", "#", 1)));
    }
    let body: Vec<String> = w.out.iter().filter(|l| !l.text.is_empty()).map(|l| format!("{}{}", "  ".repeat(l.depth), l.text)).collect();
    match l {
        None => {
            let list = if list.is_empty() { String::new() } else { format!("({list})") };
            out.push(if gives { format!("function {name}{list} : OleVariant;") } else { format!("procedure {name}{list};") });
            if !names.is_empty() {
                out.push(format!("  var {} : OleVariant;", names.join(", ")));
            }
            out.push("begin".into());
            out.extend(first.into_iter().chain(body));
            out.push("end;".into());
        }
        Some(Language::VBScript) => {
            let kind = if gives { "Function" } else { "Sub" };
            out.push(format!("{kind} {name}({list})"));
            if !names.is_empty() {
                out.push(format!("  Dim {}", names.join(", ")));
            }
            out.extend(first.into_iter().chain(body));
            out.push(format!("End {kind}"));
        }
        Some(Language::Python) => {
            out.push(format!("def {name}({list}):"));
            // As TestComplete: inside of the one that needs it.
            out.extend(w.units.drain(..).map(|u| format!("  import {u}")));
            out.extend(first.into_iter().chain(body));
            if out.iter().skip_while(|l| !l.starts_with("def ")).skip(1).all(|l| l.trim_start().starts_with('#')) {
                out.push("  pass".into());
            }
        }
        _ => {
            out.push(format!("function {name}({list})"));
            out.push("{".into());
            if !names.is_empty() {
                out.push(format!("  var {};", names.join(", ")));
            }
            out.extend(first.into_iter().chain(body));
            out.push("}".into());
        }
    }
    Written { lines: out, units: w.units, left }
}

/// A script with a new routine at its end, and with the scripts that it uses said at its beginning. Its lines end in `\n`.
pub fn joined(script: &str, l: Option<Language>, new: &Written) -> P<String> {
    let (mark, script) = script.strip_prefix('\u{feff}').map_or(("", script), |s| ("\u{feff}", s));
    let known = crate::languages::unit(std::path::Path::new(&format!("x.{}", Language::ending(l))), "x", script)?.uses;
    let missing: Vec<&str> = new.units.iter().filter(|u| !known.iter().any(|k| k.eq_ignore_ascii_case(u))).map(String::as_str).collect();
    let mut text = script.trim_end().to_string();
    if missing.is_empty() {
    } else if l.is_none() {
        // There is only one `uses`, that comes before everything but the comments.
        let pieces = crate::script::pieces(&text);
        let mut code = pieces.iter().filter(|p| p.1 != Piece::Comment);
        let end = code.next().filter(|p| text[p.0.clone()].eq_ignore_ascii_case("uses")).and_then(|_| code.find_map(|p| Some(p.0.start + text[p.0.clone()].find(';').filter(|_| p.1 == Piece::Symbol)?)));
        match end {
            Some(i) => text.insert_str(i, &format!(", {}", missing.join(", "))),
            None => text = format!("uses {};\n\n{text}", missing.join(", ")),
        }
    } else {
        let mark = if l == Some(Language::VBScript) { "'" } else { "//" };
        let all: String = missing.iter().map(|u| format!("{mark}USEUNIT {u}\n")).collect();
        text = format!("{all}{}{text}", if known.is_empty() && !text.is_empty() { "\n" } else { "" });
    }
    let text = text.trim_end();
    Ok(format!("{mark}{text}{}{}\n", if text.is_empty() { "" } else { "\n\n" }, new.lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::{Doc, Edit};

    fn test(steps: &str, more: &str) -> KeywordTest {
        let mut doc = Doc::create(std::path::Path::new("T.tcKDTest"));
        doc.apply(vec![Edit { range: 0..0, text: format!("<Root><TestData><Children>{steps}</Children></TestData>{more}</Root>") }]).unwrap();
        KeywordTest::read(&doc).unwrap()
    }

    fn of(steps: &str, l: Option<Language>) -> (Vec<String>, Vec<String>) {
        let w = write(&test(steps, ""), "T", "T", "Me", l, &HashMap::new());
        (w.lines, w.left)
    }

    fn say(text: &str) -> String {
        format!(r#"<Operation Type="{{BFB3C418-0}}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" ValueType="6" ValueValue="{text}" /></Parameters></Data></Operation>"#)
    }

    const LAST_SAID: &str = r#"<Operation Type="{BFB3C418-0}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" ParamType="{D44DB91E-FD74-4F67-BE3D-951A1238A9AD}" /></Parameters></Data></Operation>"#;

    #[test]
    fn what_cannot_be_written_is_an_error_and_is_told() {
        let (lines, left) = of(r#"<Operation Type="{FFFFFFFF-0}"><Data /></Operation>"#, Some(Language::JavaScript));
        assert_eq!(left.len(), 1);
        assert!(lines.iter().any(|l| l.trim_start().starts_with("Log.Error(")), "{lines:?}");
        // A `Try` has no line in VBScript: nothing of what it has inside is done without it.
        let tried = format!(r#"<Operation Type="{{457A3880-0}}"><Data /><Children>{}</Children></Operation><Operation Type="{{DA0842B1-0}}"><Data /><Children>{}</Children></Operation>"#, say("in"), say("caught"));
        let (lines, left) = of(&tried, Some(Language::VBScript));
        assert!(left.len() == 2 && !lines.iter().any(|l| l.contains("Log.Message")), "{lines:?}");
        assert!(of(&tried, Some(Language::Python)).1.is_empty());
    }

    #[test]
    fn the_last_result_is_only_kept_when_it_is_used() {
        let run = r#"<Operation Type="{206B0810-0}"><Data Unit="Me" TestName="Sum"><Parameters /></Data></Operation>"#;
        assert!(!of(run, None).0.join("\n").contains(LAST));
        // A comment between them changes nothing.
        let comment = r#"<Operation Type="{5B065688-0}"><Data CommentText="so" /></Operation>"#;
        let (lines, _) = of(&format!("{run}{comment}{LAST_SAID}"), Some(Language::JavaScript));
        assert!(lines.contains(&"  LastResult = Sum();".to_string()), "{lines:?}");
    }

    #[test]
    fn nothing_looks_right_having_done_less() {
        let js = Some(Language::JavaScript);
        let code = |c: &str| format!(r#"<Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="{c}" /></Operation>"#);
        // What an expression gives is known, with an `=` or without parentheses, and what an assignment gives is not.
        assert!(of(&(code("Find(&quot;a=x&quot;)") + LAST_SAID), js).0.contains(&"  LastResult = Find(\"a=x\");".to_string()));
        assert!(of(&(code("Aliases.App.Edit.wText") + LAST_SAID), None).0.contains(&"  LastResult := Aliases.App.Edit.wText;".to_string()));
        for c in ["x = 5", "if (a) b()", "a(); b()"] {
            assert_eq!(of(&(code(c) + LAST_SAID), js).1.len(), 1, "{c}");
        }
        // After something that is not written, neither is what uses it.
        assert_eq!(of(&format!(r#"<Operation Type="{{FFFFFFFF-0}}"><Data /></Operation>{LAST_SAID}"#), js).1.len(), 2);
        // A routine is that of its script.
        let call = r#"<Operation Type="{206B0810-0}"><Data Unit="Prices" TestName="Init"><Parameters /></Data></Operation>"#;
        assert!(of(call, js).0.contains(&"  Prices.Init();".to_string()));
        // Its own wait, which no line says.
        let waits = r#"<Operation Type="{A41774FA-0}"><Data CheckMode="{C0FB15D7-0}"><ObjectSyntax Code="Aliases.A" /><CommonData WaitTimeout="60000" /></Data><Children /></Operation>"#;
        assert_eq!(of(waits, js).1.len(), 1);
        assert!(of(&waits.replace(r#" WaitTimeout="60000""#, ""), js).1.is_empty());
        // An action inside of a `Try`.
        let click = r#"<Operation Type="{575D0372-0}"><Data Action="Click"><ObjectSyntax Code="Aliases.A" /></Data></Operation>"#;
        let tried = format!(r#"<Operation Type="{{457A3880-0}}"><Data /><Children>{click}</Children></Operation><Operation Type="{{DA0842B1-0}}"><Data /><Children /></Operation>"#);
        assert_eq!(of(&tried, js).1.len(), 2);
    }

    #[test]
    fn the_code_of_a_test_uses_what_the_routine_has() {
        let t = test("", r#"<Variables><Items><Variable Name="Count" Type="Integer"><DefValue IntValue="3" /></Variable></Items></Variables>"#);
        let of = |l: Option<Language>, code: &str| {
            let step = test(&format!(r#"<Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="{}" /></Operation>"#, crate::xml::escape(code)), "").steps;
            write(&KeywordTest { steps: step, ..t.clone() }, "T", "T", "Me", l, &HashMap::new())
        };
        assert!(of(Some(Language::JavaScript), "KeywordTests.T.Variables.count = 5").lines.contains(&"  Count = 5;".to_string()));
        assert!(of(Some(Language::CSharpScript), "KeywordTests[\"T\"][\"Variables\"][\"count\"] = 5").lines.contains(&"  Count = 5;".to_string()));
        assert_eq!(of(Some(Language::JavaScript), "KeywordTests.Item(\"T\").Variables.Count = 5").left.len(), 1);
    }

    #[test]
    fn the_scripts_that_it_uses_are_said_once() {
        let new = Written { lines: vec!["X".into()], units: vec!["Day".into(), "Night".into()], left: vec![] };
        assert_eq!(joined("", None, &new).unwrap(), "uses Day, Night;\n\nX\n");
        assert_eq!(joined("{ uses }\nuses\n  day;\n\nprocedure A;\nbegin\nend;\n", None, &new).unwrap(), "{ uses }\nuses\n  day, Night;\n\nprocedure A;\nbegin\nend;\n\nX\n");
        assert_eq!(joined("//USEUNIT Day\nfunction a() {}", Some(Language::JavaScript), &new).unwrap(), "//USEUNIT Night\n//USEUNIT Day\nfunction a() {}\n\nX\n");
        assert_eq!(joined("\u{feff}", Some(Language::VBScript), &new).unwrap(), "\u{feff}'USEUNIT Day\n'USEUNIT Night\n\nX\n");
    }

    #[test]
    fn a_step_that_is_off_is_a_comment_to_its_last_line() {
        let off = format!(r#"<Operation Type="{{D993D251-0}}"><Data GroupName="G"><CommonData Disabled="True" /></Data><Children>{}</Children></Operation>"#, say("no"));
        for l in Language::ALL {
            let (lines, left) = of(&off, l);
            assert!(left.is_empty() && lines.iter().all(|t| !t.trim_start().starts_with("Log")), "{lines:?}");
        }
    }

    #[test]
    fn what_it_has_of_its_own_is_of_the_routine() {
        let l = Some(Language::JavaScript);
        assert_eq!(swapped("KeywordTests.T.Variables.Count + KeywordTests.T.Parameters.A", "KeywordTests.T.Variables.", |n| Some(n.into())), "Count + KeywordTests.T.Parameters.A");
        let more = r#"<Variables><Items><Variable Name="Count" Type="Integer"><DefValue IntValue="3" /></Variable></Items></Variables><Parameters><Parameter0 Name="A" VarType="3" IsOptional="True" DefValueType="1" DefValueValue="2" Description="" /></Parameters>"#;
        let t = test("", more);
        assert_eq!(write(&t, "T", "T", "Me", l, &HashMap::new()).lines, ["function T(A = 2)", "{", "  var Count;", "  Count = 3;", "}"]);
        // Where it cannot be said, it is told.
        let w = write(&t, "T", "T", "Me", Some(Language::VBScript), &HashMap::new());
        assert_eq!((w.lines[0].as_str(), w.left.len()), ("Sub T(A)", 1));
    }
}
