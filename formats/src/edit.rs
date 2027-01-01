//! Changes of structure: whole steps, variables and parameters.
//!
//! TestComplete writes each element in its own lines, indented with tabs, so everything here moves whole
//! lines. An element without contents is never written with an opening and a closing tag, and a step
//! without steps inside has no `Children`.

use crate::lists::{put, take};
use crate::keyword::{Cell, Data, Format, Kind, ObjectCheck, Source, WHERE, data_value, value_attributes};
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;
use std::ops::Range;

type P<T> = Result<T, String>;

/// Consecutive steps with the same parent. Also entries of a list of tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Steps {
    pub parent: Vec<usize>,
    pub range: Range<usize>,
}

impl Steps {
    pub fn one(path: &[usize]) -> Option<Steps> {
        let (last, parent) = path.split_last()?;
        Some(Steps { parent: parent.into(), range: *last..*last + 1 })
    }

    /// Where they end up when they move to a place given as it is before.
    pub(crate) fn after_moving(&self, parent: &[usize], index: usize) -> Steps {
        // Taking them away shifts what comes after.
        let (mut parent, mut index) = (parent.to_vec(), index);
        let level = self.parent.len();
        if parent == self.parent && index >= self.range.end {
            index -= self.range.len();
        } else if parent.len() > level && parent.starts_with(&self.parent) && parent[level] >= self.range.end {
            parent[level] -= self.range.len();
        }
        Steps { parent, range: index..index + self.range.len() }
    }

    /// Whether a place is one of these steps or inside them.
    pub fn contain(&self, path: &[usize]) -> bool {
        path.len() > self.parent.len() && path.starts_with(&self.parent) && self.range.contains(&path[self.parent.len()])
    }
}

pub(crate) fn child<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(tag))
}

pub(crate) fn elements<'a, 'b>(n: Node<'a, 'b>) -> impl Iterator<Item = Node<'a, 'b>> {
    n.children().filter(Node::is_element)
}

/// Element of a test at a path of steps. An empty path is the test itself.
fn find<'a, 'b>(root: Node<'a, 'b>, path: &[usize]) -> P<Node<'a, 'b>> {
    let mut at = child(root, "TestData").ok_or(t!("it is not a keyword test"))?;
    for i in path {
        at = child(at, "Children").and_then(|c| elements(c).nth(*i)).ok_or(t!("that step is no longer there"))?;
    }
    Ok(at)
}

/// Text of a file with the positions of its lines.
pub(crate) struct Lines<'a> {
    pub(crate) text: &'a str,
    pub(crate) offset: usize,
}

impl Lines<'_> {
    /// Whole lines of an element, with its indentation and its last line break.
    pub(crate) fn of(&self, n: Node) -> Range<usize> {
        let r = n.range();
        self.start(r.start + self.offset)..self.end(r.end + self.offset)
    }
    pub(crate) fn start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }
    pub(crate) fn end(&self, at: usize) -> usize {
        self.text[at..].find('\n').map_or(self.text.len(), |i| at + i + 1)
    }
    pub(crate) fn depth(&self, n: Node) -> usize {
        let start = self.start(n.range().start + self.offset);
        self.text[start..].bytes().take_while(|b| *b == b'\t').count()
    }
    /// Start of the line with the closing tag.
    pub(crate) fn closing(&self, n: Node) -> usize {
        self.start(n.range().end + self.offset - 1)
    }
}

pub(crate) fn read<T>(doc: &Doc, f: impl FnOnce(Node, &Lines) -> P<T>) -> P<T> {
    doc.read(|root, offset| f(root, &Lines { text: doc.text(), offset }))
}

/// Lines of a fragment at another depth and with the line breaks of the file.
pub(crate) fn indented(fragment: &str, depth: usize, new_line: &str) -> String {
    fragment.lines().map(|l| format!("{}{l}{new_line}", "\t".repeat(depth))).collect()
}

/// Another kind of step in the place of one, all at once. `fresh` is as it begins: it takes the steps that the other had inside, whether it was
/// disabled, how long it waits for its object and, among those that only say something, what they said.
pub fn replace(doc: &Doc, path: &[usize], fresh: &str) -> P<Vec<Edit>> {
    let read_test = |d: &Doc| crate::keyword::KeywordTest::read(d);
    let one = |path: &[usize]| Steps::one(path).ok_or(t!("that step is no longer there").to_string());
    let old = read_test(doc)?.step(path).cloned().ok_or(t!("that step is no longer there"))?;
    // It is made apart, to be one change.
    let mut now = Doc::create(std::path::Path::new("step.tcKDTest"));
    now.apply(vec![Edit { range: 0..0, text: doc.text().into() }])?;
    let inside = Steps { parent: path.into(), range: 0..old.children.len() };
    let children = if old.children.is_empty() { None } else { Some(copy(&now, &inside)?) };
    let (last, parent) = path.split_last().ok_or(t!("that step is no longer there"))?;
    let edits = remove(&now, &one(path)?)?;
    now.apply(edits)?;
    let edits = insert(&now, parent, *last, fresh)?;
    now.apply(edits)?;
    let kind = read_test(&now)?.step(path).map(|s| s.kind.clone()).ok_or(t!("that step is no longer there"))?;
    if let Some(c) = children {
        if !holds(&kind) {
            return Err(t!("it has other steps inside, and that kind cannot have them: take them out first").into());
        }
        let edits = insert(&now, path, 0, &c)?;
        now.apply(edits)?;
    }
    if old.disabled {
        let edits = set_disabled(&now, &one(path)?, true)?;
        now.apply(edits)?;
    }
    let new = read_test(&now)?.step(path).cloned().ok_or(t!("that step is no longer there"))?;
    if let Some(ms) = old.wait.as_ref().filter(|_| new.field("Object").is_some()) {
        let edits = set_wait(&now, path, ms)?;
        now.apply(edits)?;
    }
    let says = |k: &Kind| matches!(k, Kind::Comment | Kind::Group | Kind::Message(_) | Kind::PushFolder);
    if let (true, true, Some(said)) = (says(&old.kind), says(&kind), old.fields.first().filter(|f| f.format == Format::Text)) {
        // Read again: the places are other ones.
        if let Some(f) = read_test(&now)?.step(path).and_then(|s| s.fields.first()).filter(|f| f.format == Format::Text) {
            let edits = f.set(&said.value)?;
            now.apply(edits)?;
        }
    }
    // Only what is different.
    Ok(vec![crate::mapping::difference(doc.text(), now.text())])
}

/// Puts some steps inside a new group with this name, where they are.
pub fn group(doc: &Doc, steps: &Steps, name: &str) -> P<Vec<Edit>> {
    wrap(doc, steps, &format!("<Operation Type=\"{{D993D251-65A9-4BED-A2EC-C2AC83739BAD}}\">\n\t<Data GroupName=\"{}\" />\n</Operation>", escape(name)))
}

/// The same inside of any other step that can have them, that comes without any.
pub fn wrap(doc: &Doc, steps: &Steps, container: &str) -> P<Vec<Edit>> {
    let test = crate::keyword::KeywordTest::read(doc)?;
    let kind = |i: usize| test.step(&[&steps.parent[..], &[i]].concat()).map(|s| &s.kind);
    // An "Else" goes right after its "If", with nothing but comments in between.
    let next = |from: usize| (from..).map_while(kind).find(|k| **k != Kind::Comment);
    let apart = |k: &Kind| next(steps.range.start) == Some(k) || next(steps.range.end) == Some(k);
    if apart(&Kind::Else) {
        return Err(t!("an \"Else\" cannot be separated from its \"If\": choose both").into());
    }
    if apart(&Kind::Catch) || apart(&Kind::Finally) {
        return Err(t!("a \"Catch\" or a \"Finally\" cannot be separated from its \"Try\": choose them together").into());
    }
    let inside = copy(doc, steps)?;
    let end = container.rfind("</Operation>").filter(|_| !container.contains("<Children")).ok_or(t!("that step cannot have others inside"))?;
    let text = format!("{}\t<Children>\n{}\t</Children>\n</Operation>", &container[..end], indented(&inside, 2, "\n"));
    read(doc, |root, lines| {
        let list = child(find(root, &steps.parent)?, "Children").ok_or(t!("that step is no longer there"))?;
        let all: Vec<_> = elements(list).collect();
        let chosen = all.get(steps.range.clone()).filter(|c| !c.is_empty()).ok_or(t!("that step is no longer there"))?;
        let range = lines.of(chosen[0]).start..lines.of(chosen[chosen.len() - 1]).end;
        Ok(vec![Edit { range, text: indented(&text, lines.depth(chosen[0]), doc.new_line()) }])
    })
}

/// Takes a group out and leaves what it had in its place: disabled, if the group was. Returns also how many steps there were.
pub fn ungroup(doc: &Doc, path: &[usize]) -> P<(Vec<Edit>, usize)> {
    let old = crate::keyword::KeywordTest::read(doc)?.step(path).cloned().ok_or(t!("that step is no longer there"))?;
    if old.kind != Kind::Group {
        return Err(t!("that step is not a group").into());
    }
    let one = Steps::one(path).ok_or(t!("that step is no longer there"))?;
    let count = old.children.len();
    if count == 0 {
        return Ok((remove(doc, &one)?, 0));
    }
    let inside = Steps { parent: path.into(), range: 0..count };
    let text = copy(doc, &inside)?;
    // It is made apart, to be one change.
    let mut now = Doc::create(std::path::Path::new("step.tcKDTest"));
    now.apply(vec![Edit { range: 0..0, text: doc.text().into() }])?;
    let edits = read(&now, |root, lines| {
        let n = find(root, path)?;
        Ok(vec![Edit { range: lines.of(n), text: indented(&text, lines.depth(n), doc.new_line()) }])
    })?;
    now.apply(edits)?;
    if old.disabled {
        let edits = set_disabled(&now, &Steps { parent: one.parent, range: one.range.start..one.range.start + count }, true)?;
        now.apply(edits)?;
    }
    Ok((vec![crate::mapping::difference(doc.text(), now.text())], count))
}

/// Whether a kind of step can have others inside.
pub fn holds(kind: &Kind) -> bool {
    matches!(kind, Kind::Group | Kind::If | Kind::IfObject(_) | Kind::Else | Kind::While | Kind::For | Kind::DataLoop(_) | Kind::GroupTime | Kind::Try | Kind::Catch | Kind::Finally)
}

/// Another operation for a step: on the same object, or another routine, test or kind of message. `fresh` is a new step that does it: what both take stays as it was, like the point of a
/// click, and so do the description that someone wrote, the wait and whether it is disabled.
pub fn set_method(doc: &Doc, path: &[usize], fresh: &str) -> P<Vec<Edit>> {
    /// Those of each line can be changed for one another: on an object, of a script, another test, and what is written in the log.
    const SAME: [&[&str]; 8] = [&["CAAA7522"], &["575D0372", "CE294ABA"], &["206B0810", "16DC8186"], &["E8089E1C", "16DC8186"], &["BFB3C418"], &["1C967ED8"], &["180A2D9C"], &["5156EB31"]];
    let new = roxmltree::Document::parse(fresh).map_err(|e| e.to_string())?;
    let kind = |n: Node| n.attribute("Type").unwrap_or("").to_string();
    let among = |n: Node, list: &[&str]| list.iter().any(|a| kind(n).to_uppercase().trim_start_matches('{').starts_with(a));
    read(doc, |root, lines| {
        let old = find(root, path)?;
        let (from, to) = (child(old, "Data").ok_or(t!("step without data"))?, child(new.root_element(), "Data").ok_or(t!("step without data"))?);
        if !SAME.iter().any(|list| among(old, list) && among(new.root_element(), list)) {
            return Err(t!("that step cannot be changed for the other one").into());
        }
        let end = doc.new_line();
        let depth = lines.depth(from);
        let whole = Lines { text: fresh, offset: 0 };
        // As they are in the file, or in the new step.
        let kept = |n: Node| dedented(&lines.text[lines.of(n)], lines.depth(n));
        let given = |n: Node| dedented(&fresh[whole.of(n)], whole.depth(n));
        let mut data = String::from("<Data");
        let written = from.attribute("DescriptionEdited") == Some("True");
        for a in to.attributes().filter(|a| !(written && a.name() == "Description")) {
            // It goes on being the same process.
            let same = from.attribute(a.name()).filter(|_| ["Process", "Index"].contains(&a.name()));
            data += &format!(" {}=\"{}\"", a.name(), escape(same.unwrap_or(a.value())));
        }
        if written {
            data += &format!(" Description=\"{}\" DescriptionEdited=\"True\"", escape(from.attribute("Description").unwrap_or("")));
        }
        data += ">\n";
        // What a drag of a text takes as its point has no default, and that of a click does.
        let like = |o: Node, p: Node| kind(old).to_uppercase().trim_start_matches('{').starts_with("5156EB31").then(|| o.attribute("DefValueType") == p.attribute("DefValueType")).unwrap_or(true);
        // What is common to all the steps goes where it was: the first.
        if let Some(c) = child(from, "CommonData") {
            data += &indented(&kept(c), 1, "\n");
        }
        if let Some(list) = child(to, "Parameters") {
            data += &format!("\t<Parameters LangId=\"{}\">\n", list.attribute("LangId").unwrap_or(""));
            for p in elements(list) {
                let same = child(from, "Parameters").into_iter().flat_map(elements).find(|o| o.attribute("Name").is_some() && o.attribute("Name") == p.attribute("Name") && o.attribute("DefVarType") == p.attribute("DefVarType") && like(*o, p));
                data += &indented(&same.map_or_else(|| given(p), &kept), 2, "\n");
            }
            data += "\t</Parameters>\n";
        }
        if let Some(object) = child(to, "ObjectSyntax") {
            data += &indented(&child(from, "ObjectSyntax").map_or_else(|| given(object), kept), 1, "\n");
        }
        if let Some(list) = child(to, "PropertyList") {
            data += &indented(&child(from, "PropertyList").map_or_else(|| given(list), kept), 1, "\n");
        }
        match data.strip_suffix(">\n").filter(|_| !data.contains('\n') || data.matches('\n').count() == 1) {
            // With nothing inside it is closed in its own tag.
            Some(tag) => data = format!("{tag} />\n"),
            None => data += "</Data>\n",
        }
        let mut out = vec![Edit { range: lines.of(from), text: indented(&data, depth, end) }];
        if kind(old) != kind(new.root_element()) {
            out.push(attribute(lines, old, "Type", &kind(new.root_element()))?);
        }
        Ok(out)
    })
}

/// Another routine of the same script for a step that runs one.
pub fn set_routine(doc: &Doc, path: &[usize], routine: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let data = child(find(root, path)?, "Data").ok_or(t!("step without data"))?;
        let mut out = vec![attribute(lines, data, "TestName", routine)?];
        // The steps of old versions say it twice: `Script\\Unit - Routine`.
        if let Some((head, _)) = data.attribute("FullName").and_then(|f| f.rsplit_once(" - ")) {
            out.push(attribute(lines, data, "FullName", &format!("{head} - {routine}"))?);
        }
        Ok(out)
    })
}

/// The steps as text, without indentation: what goes to the clipboard.
pub fn copy(doc: &Doc, steps: &Steps) -> P<String> {
    read(doc, |root, lines| {
        let parent = find(root, &steps.parent)?;
        let all: Vec<_> = child(parent, "Children").into_iter().flat_map(elements).collect();
        let chosen = all.get(steps.range.clone()).ok_or(t!("that step is no longer there"))?;
        let depth = chosen.first().map_or(0, |n| lines.depth(*n));
        let text = chosen.iter().flat_map(|n| lines.text[lines.of(*n)].lines()).map(|l| l.get(depth..).unwrap_or(l));
        Ok(text.collect::<Vec<_>>().join("\n"))
    })
}

/// Number of steps in a text of the clipboard; an error when it is something else.
pub fn count(fragment: &str) -> P<usize> {
    let wrapped = format!("<Steps>{fragment}</Steps>");
    let xml = roxmltree::Document::parse(&wrapped).map_err(|_| t!("what was copied are not steps"))?;
    let root = xml.root_element();
    let only_steps = elements(root).all(|n| n.has_tag_name("Operation") && (n.has_attribute("Type") || n.has_attribute("Moniker")) && child(n, "Data").is_some());
    let loose_text = root.children().any(|n| n.is_text() && !n.text().unwrap_or("").trim().is_empty());
    match elements(root).count() {
        n if n > 0 && only_steps && !loose_text => Ok(n),
        _ => Err(t!("what was copied are not steps").into()),
    }
}

/// Puts steps before the one at `index`, or at the end.
pub fn insert(doc: &Doc, parent: &[usize], index: usize, fragment: &str) -> P<Vec<Edit>> {
    count(fragment)?;
    read(doc, |root, lines| {
        let n = find(root, parent)?;
        let (depth, end) = (lines.depth(n), doc.new_line());
        let Some(list) = child(n, "Children") else {
            let at = lines.closing(n);
            let tag = |t: &str| indented(t, depth + 1, end);
            return Ok(vec![Edit { range: at..at, text: tag("<Children>") + &indented(fragment, depth + 2, end) + &tag("</Children>") }]);
        };
        let at = elements(list).nth(index).map_or_else(|| lines.closing(list), |n| lines.of(n).start);
        Ok(vec![Edit { range: at..at, text: indented(fragment, depth + 2, end) }])
    })
}

pub fn remove(doc: &Doc, steps: &Steps) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let list = child(find(root, &steps.parent)?, "Children").ok_or(t!("that step is no longer there"))?;
        let all: Vec<_> = elements(list).collect();
        let chosen = all.get(steps.range.clone()).filter(|c| !c.is_empty()).ok_or(t!("that step is no longer there"))?;
        let range = if chosen.len() == all.len() { lines.of(list) } else { lines.of(chosen[0]).start..lines.of(chosen[chosen.len() - 1]).end };
        Ok(vec![Edit { range, text: String::new() }])
    })
}

/// Takes steps to another place, given as it is before moving them. Returns also where they end up.
pub fn relocate(doc: &Doc, steps: &Steps, parent: &[usize], index: usize) -> P<(Vec<Edit>, Steps)> {
    if steps.contain(parent) {
        return Err(t!("a step cannot be moved inside itself").into());
    }
    if steps.parent == parent && (steps.range.start..=steps.range.end).contains(&index) {
        return Ok((vec![], steps.clone()));
    }
    let mut edits = insert(doc, parent, index, &copy(doc, steps)?)?;
    edits.extend(remove(doc, steps)?);
    Ok((edits, steps.after_moving(parent, index)))
}

/// Attributes of `CommonData`, in the order in which they are written.
const COMMON: [&str; 2] = ["WaitTimeout", "Disabled"];

/// Sets or removes one of the settings that every step may have.
fn set_common(n: Node, lines: &Lines, end: &str, name: &str, value: Option<&str>) -> P<Vec<Edit>> {
    let data = child(n, "Data").ok_or(t!("step without data"))?;
    let current = child(data, "CommonData");
    let written: String = COMMON.iter().filter_map(|a| {
        let v = if *a == name { value } else { current.and_then(|c| c.attribute(*a)) };
        v.map(|v| format!(" {a}=\"{}\"", escape(v)))
    }).collect();
    let line = |depth: usize| indented(&format!("<CommonData{written} />"), depth, end);
    let depth = lines.depth(data);
    let whole = lines.of(data);
    Ok(match current {
        Some(c) if !written.is_empty() => vec![Edit { range: lines.of(c), text: line(depth + 1) }],
        // It was the only thing inside: the element is closed in its own tag again.
        Some(_) if elements(data).count() == 1 => {
            let tag = lines.text[whole.start..].find('>').map_or(whole.end, |i| whole.start + i);
            vec![Edit { range: tag..whole.end, text: format!(" />{end}") }]
        }
        Some(c) => vec![Edit { range: lines.of(c), text: String::new() }],
        None if written.is_empty() => vec![],
        None if elements(data).next().is_none() => {
            let tag = data.range().end + lines.offset - " />".len();
            vec![Edit { range: tag..whole.end, text: format!(">{end}{}{}", line(depth + 1), indented("</Data>", depth, end)) }]
        }
        None => {
            let at = lines.of(elements(data).next().unwrap()).start;
            vec![Edit { range: at..at, text: line(depth + 1) }]
        }
    })
}

pub fn set_disabled(doc: &Doc, steps: &Steps, disabled: bool) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let mut out = Vec::new();
        for i in steps.range.clone() {
            let n = find(root, &[&steps.parent[..], &[i]].concat())?;
            out.extend(set_common(n, lines, doc.new_line(), "Disabled", disabled.then_some("True"))?);
        }
        Ok(out)
    })
}

/// Milliseconds to wait for the object of a step; without them, those of the project.
pub fn set_wait(doc: &Doc, path: &[usize], ms: &str) -> P<Vec<Edit>> {
    let ms = ms.trim();
    if !ms.is_empty() && ms.parse::<u32>().is_err() {
        return Err(t!("it has to be a whole number, in milliseconds, or nothing").into());
    }
    read(doc, |root, lines| set_common(find(root, path)?, lines, doc.new_line(), "WaitTimeout", Some(ms).filter(|m| !m.is_empty())))
}

const CHECKS: [(ObjectCheck, &str); 5] = [
    (ObjectCheck::NotExists, "{73E6B7BF-A94B-4A3F-A056-5E3B503110A3}"),
    (ObjectCheck::Visible, "{C0FB15D7-53C7-4B48-9884-40E3E994D35A}"),
    (ObjectCheck::NotVisible, "{0C953BA0-B91B-4B81-B2F6-EE31B739D012}"),
    (ObjectCheck::Enabled, "{D20EFEF6-B77B-4962-BF81-84D14C649B05}"),
    (ObjectCheck::Disabled, "{6AAAB843-3858-4728-9DC8-2583CD04C667}"),
];

/// What "if the object…" looks at. Without the attribute, whether it exists.
pub fn set_check(doc: &Doc, path: &[usize], check: ObjectCheck) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let data = child(find(root, path)?, "Data").ok_or(t!("step without data"))?;
        let id = CHECKS.iter().find(|(c, _)| *c == check).map(|(_, id)| *id);
        if id.is_none() && check != ObjectCheck::Exists {
            return Err(t!("unknown check").into());
        }
        let text = id.map_or(String::new(), |id| format!(" CheckMode=\"{id}\""));
        let range = match data.attribute_node("CheckMode") {
            Some(a) => a.range().start - 1 + lines.offset..a.range().end + lines.offset,
            None => {
                let at = data.range().start + "<Data".len() + lines.offset;
                at..at
            }
        };
        Ok(vec![Edit { range, text }])
    })
}

/// Adds a comparison to the condition of a step.
pub fn add_comparison(doc: &Doc, path: &[usize]) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let cond = child(find(root, path)?, "Data").and_then(|d| child(d, "Root")).ok_or(t!("this step has no condition"))?;
        let (depth, end) = (lines.depth(cond), doc.new_line());
        let new = format!(
            "<Expression Type=\"1\" Operator=\"0\">\n\t<Left DefVarType=\"0\" {} />\n\t<Right DefVarType=\"0\" {} />\n</Expression>",
            value_attributes(Source::LastResult, "")?, value_attributes(Source::Bool, "True")?,
        );
        if cond.attribute("Type") != Some("1") {
            let at = lines.closing(cond);
            return Ok(vec![Edit { range: at..at, text: indented(&new, depth + 1, end) }]);
        }
        // The only comparison becomes the first of a group.
        let whole = lines.of(cond);
        let old = dedented(&lines.text[whole.clone()], depth).replacen("<Root", "<Expression", 1).replacen("</Root>", "</Expression>", 1);
        let text = indented("<Root Type=\"0\" Operator=\"1\">", depth, end) + &indented(&old, depth + 1, end)
            + &indented(&new, depth + 1, end) + &indented("</Root>", depth, end);
        Ok(vec![Edit { range: whole, text }])
    })
}

/// Another value for a step that can have as many as it wants: a header of a request, a column of a row.
pub fn add_argument(doc: &Doc, path: &[usize], name: &str) -> P<Vec<Edit>> {
    let name = name.trim();
    if name.is_empty() || name.ends_with(':') || name.contains(|c: char| c.is_control()) {
        return Err(t!("the name is missing").into());
    }
    read(doc, |root, lines| {
        let data = child(find(root, path)?, "Data").ok_or(t!("this step has no values"))?;
        if let Some(property) = name.strip_prefix(WHERE) {
            let list = child(data, "PropertyList").ok_or(t!("this step has no values"))?;
            if elements(list).any(|i| i.attribute("Name").is_some_and(|n| n.eq_ignore_ascii_case(property))) {
                return Err(tf!("the step already has {name}"; name = property));
            }
            return Ok(put(doc, lines, list, usize::MAX, &format!("<Item Name=\"{}\" Value=\"\" />", escape(property))));
        }
        let list = child(data, "Parameters").ok_or(t!("this step has no values"))?;
        if elements(list).any(|p| p.attribute("Name").is_some_and(|n| n.eq_ignore_ascii_case(name))) {
            return Err(tf!("the step already has {name}"; name = name));
        }
        // Columns are declared as of any kind, and headers as a variant.
        let declared = if name.starts_with("Column") { 0 } else { 12 };
        Ok(put(doc, lines, list, usize::MAX, &format!("<Parameter Name=\"{}\" DefVarType=\"{declared}\" VarType=\"8\" ValueType=\"6\" ValueValue=\"\" />", escape(name))))
    })
}

pub fn remove_argument(doc: &Doc, path: &[usize], name: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let data = child(find(root, path)?, "Data").ok_or(t!("this step has no values"))?;
        let (list, name) = match name.strip_prefix(WHERE) {
            Some(property) => (child(data, "PropertyList"), property),
            None => (child(data, "Parameters"), name),
        };
        let list = list.ok_or(t!("this step has no values"))?;
        let at = elements(list).position(|p| p.attribute("Name") == Some(name)).ok_or(t!("that value is no longer there"))?;
        take(doc, lines, list, at..at + 1)
    })
}

/// Takes a comparison out of a condition, by its position among those of the first level.
pub fn remove_comparison(doc: &Doc, path: &[usize], index: usize) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let cond = child(find(root, path)?, "Data").and_then(|d| child(d, "Root")).ok_or(t!("this step has no condition"))?;
        let all: Vec<_> = elements(cond).collect();
        if cond.attribute("Type") == Some("1") || all.len() < 2 || index >= all.len() {
            return Err(t!("the condition needs at least one comparison").into());
        }
        if all.len() > 2 {
            return Ok(vec![Edit { range: lines.of(all[index]), text: String::new() }]);
        }
        // The one that stays is the whole condition again.
        let depth = lines.depth(cond);
        let left = dedented(&lines.text[lines.of(all[1 - index])], depth + 1);
        let text = left.replacen("<Expression", "<Root", 1);
        let text = match text.rfind("</Expression>") {
            Some(i) => format!("{}</Root>", &text[..i]),
            None => return Err(t!("condition with an unknown form").into()),
        };
        Ok(vec![Edit { range: lines.of(cond), text: indented(&text, depth, doc.new_line()) }])
    })
}

pub(crate) fn dedented(text: &str, depth: usize) -> String {
    text.lines().map(|l| l.get(depth..).unwrap_or(l)).collect::<Vec<_>>().join("\n")
}

/// Kinds of variables and parameters that can be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Text,
    Int,
    Float,
    Bool,
}

impl Type {
    pub const ALL: [Type; 4] = [Type::Text, Type::Int, Type::Float, Type::Bool];

    fn variable(self) -> (&'static str, &'static str) {
        match self {
            Type::Text => ("String", ""),
            Type::Int => ("Integer", " IntValue=\"0\""),
            Type::Float => ("Double", " FloatValue=\"0\""),
            Type::Bool => ("Boolean", " BoolValue=\"False\""),
        }
    }
    /// Variant type, type of the value and value.
    fn parameter(self) -> (u8, u8, &'static str) {
        match self {
            Type::Text => (8, 6, ""),
            Type::Int => (3, 1, "0"),
            Type::Float => (5, 3, "0"),
            Type::Bool => (11, 7, "False"),
        }
    }
}

/// Where the variables are: in their own element in a test, and one deeper in a project.
fn variables<'a, 'b>(root: Node<'a, 'b>) -> Option<Node<'a, 'b>> {
    child(root, "Variables").or_else(|| child(child(root, "variables")?, "data"))
}

fn valid_name(name: &str) -> P<&str> {
    let name = name.trim();
    let start = name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_');
    if !start || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(t!("the name can only have letters, numbers and _, and cannot begin with a number").into());
    }
    Ok(name)
}

pub fn add_variable(doc: &Doc, name: &str, kind: Type, id: &str) -> P<Vec<Edit>> {
    let name = valid_name(name)?;
    let (written, value) = kind.variable();
    put_variable(doc, name, &format!("<Variable Name=\"{name}\" Type=\"{written}\" Local=\"False\">\n\t<DefValue{value} />\n</Variable>"), id)
}

/// A variable of a file as it is written there, with another name: to have it in another file too.
pub fn copied_variable(doc: &Doc, index: usize, name: &str) -> P<String> {
    let name = valid_name(name)?;
    read(doc, |root, lines| {
        let own = variables(root).and_then(|s| child(s, "Items")).and_then(|l| elements(l).nth(index)).ok_or(t!("that variable is no longer there"))?;
        let called = own.attribute_node("Name").ok_or(t!("that variable is no longer there"))?.range_value();
        let whole = own.range();
        let text = &doc.text()[whole.start + lines.offset..whole.end + lines.offset];
        let at = called.start - whole.start..called.end - whole.start;
        let text = format!("{}{name}{}", &text[..at.start], &text[at.end..]);
        // Its own margin is not of the other file.
        let margin = "\t".repeat(lines.depth(own));
        Ok(text.lines().map(|l| l.strip_prefix(&margin).unwrap_or(l)).collect::<Vec<_>>().join("\n"))
    })
}

/// Puts one that `copied_variable` gives.
pub fn put_copied(doc: &Doc, name: &str, variable: &str, id: &str) -> P<Vec<Edit>> {
    put_variable(doc, valid_name(name)?, variable, id)
}

/// Another one, that goes through the rows of a file or of a database.
pub fn add_data(doc: &Doc, name: &str, data: &Data, id: &str) -> P<Vec<Edit>> {
    let name = valid_name(name)?;
    let value = indented(&data_value(data)?, 1, "\n");
    put_variable(doc, name, &format!("<Variable Name=\"{name}\" Type=\"DB Table\" Local=\"False\">\n{value}</Variable>"), id)
}

/// Another place for the rows of one that already is.
pub fn set_data(doc: &Doc, index: usize, data: &Data) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let list = variables(root).and_then(|s| child(s, "Items")).ok_or(t!("that variable is no longer there"))?;
        let value = elements(list).nth(index).filter(|n| crate::keyword::has_data(*n)).and_then(|n| child(n, "DefValue")).ok_or(t!("that variable is no longer there"))?;
        Ok(vec![Edit { range: lines.of(value), text: indented(&data_value(data)?, lines.depth(value), doc.new_line()) }])
    })
}

/// Other columns and rows for a variable that has them inside. Each column and each row says which one it was, if it was there: what has not changed stays
/// as it is written, also a cell of a type that is not known here.
pub fn set_rows(doc: &Doc, index: usize, columns: &[(Option<usize>, String)], rows: &[(Option<usize>, Vec<Cell>)]) -> P<Vec<Edit>> {
    let lost = || t!("that variable is no longer there").to_string();
    for (i, (_, c)) in columns.iter().enumerate() {
        if c.trim().is_empty() {
            return Err(t!("a column has no name").into());
        }
        if columns[..i].iter().any(|o| o.1.eq_ignore_ascii_case(c)) {
            return Err(tf!("there are two columns called {c}"; c = c));
        }
    }
    read(doc, |root, lines| {
        let list = variables(root).and_then(|s| child(s, "Items")).ok_or_else(lost)?;
        let own = elements(list).nth(index).filter(|n| n.attribute("Type") == Some("Table")).ok_or_else(lost)?;
        let before = crate::keyword::inside_of(own).ok_or_else(lost)?;
        if let Some(why) = before.wrong {
            return Err(why);
        }
        let value = child(own, "DefValue");
        let (depth, end) = (lines.depth(own) + 1, doc.new_line());
        // The columns in their places: only then a whole row can stay.
        let placed = columns.len() == before.columns.len() && columns.iter().enumerate().all(|(i, c)| c.0 == Some(i));
        let old: Vec<(usize, Node)> = value.into_iter().flat_map(elements).filter(|n| n.has_tag_name("Row")).enumerate().map(|(i, n)| (n.attribute("No").and_then(|a| a.parse().ok()).unwrap_or(i), n)).collect();
        let named = placed && columns.iter().zip(&before.columns).all(|(c, b)| c.1 == *b);
        let names = value.and_then(|v| child(v, "Columns")).filter(|_| named).map(|c| lines.text[lines.of(c)].to_string())
            .unwrap_or_else(|| indented(&format!("<Columns{} />", columns.iter().enumerate().map(|(i, c)| format!(" ColumnName{i}=\"{}\"", escape(&c.1))).collect::<String>()), depth + 1, end));
        let mut text = indented(&format!("<DefValue RowCount=\"{}\" ColumnCount=\"{}\">", rows.len(), columns.len()), depth, end) + &names;
        for (at, (was, cells)) in rows.iter().enumerate() {
            let written = was.and_then(|w| old.iter().find(|o| o.0 == w)).map(|o| o.1);
            let had = was.and_then(|w| before.rows.get(w));
            if placed && *was == Some(at) && had == Some(cells) {
                text += written.map_or("", |n| &lines.text[lines.of(n)]);
                continue;
            }
            let all: String = cells.iter().enumerate().map(|(i, c)| {
                let from = columns.get(i).and_then(|c| c.0);
                match from.zip(had).filter(|(f, had)| had.get(*f) == Some(c)) {
                    // As it was, with the number of its column now.
                    Some((f, _)) => ["Type", ""].iter().filter_map(|end| Some(format!(" Cell{i}{end}=\"{}\"", escape(written?.attribute(format!("Cell{f}{end}").as_str())?)))).collect(),
                    None => c.written(i),
                }
            }).collect();
            // A row with nothing is only counted.
            if !all.is_empty() {
                text += &indented(&format!("<Row No=\"{at}\"{all} />"), depth + 1, end);
            }
        }
        text += &indented("</DefValue>", depth, end);
        if let Some(v) = value {
            return Ok(vec![Edit { range: lines.of(v), text }]);
        }
        // It never had any row: it is closed in its own tag, or has something else.
        let whole = own.range().start + lines.offset..own.range().end + lines.offset;
        if lines.text[whole.clone()].ends_with("/>") {
            let tag = lines.text[..whole.end - 2].trim_end().len();
            return Ok(vec![Edit { range: tag..whole.end, text: format!(">{end}{text}{}</Variable>", "\t".repeat(depth - 1)) }]);
        }
        let at = lines.closing(own);
        Ok(vec![Edit { range: at..at, text }])
    })
}

fn put_variable(doc: &Doc, name: &str, variable: &str, id: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let section = variables(root);
        let taken = section.into_iter().flat_map(|s| s.descendants()).filter(|n| n.has_tag_name("Variable"));
        if taken.filter_map(|n| n.attribute("Name")).any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(tf!("there is already a variable called {name}"; name = name));
        }
        let end = doc.new_line();
        let items = |depth: usize| indented("<Items>", depth, end) + &indented(variable, depth + 1, end) + &indented("</Items>", depth, end);
        if let Some(list) = section.and_then(|s| child(s, "Items")) {
            let at = lines.closing(list);
            return Ok(vec![Edit { range: at..at, text: indented(variable, lines.depth(list) + 1, end) }]);
        }
        if let Some(s) = child(root, "variables").filter(|_| section.is_none()) {
            // A project without variables: `<variables key="…" />`.
            let depth = lines.depth(s);
            let tag = s.range().end + lines.offset - " />".len();
            let data = indented("<data Version=\"4\">", depth + 1, end) + &items(depth + 2) + &indented("</data>", depth + 1, end);
            return Ok(vec![Edit { range: tag..lines.of(s).end, text: format!(">{end}{data}{}", indented("</variables>", depth, end)) }]);
        }
        if let Some(s) = section {
            // Without variables it is closed in its own tag.
            let depth = lines.depth(s);
            let tag = s.range().end + lines.offset - " />".len();
            return Ok(vec![Edit { range: tag..lines.of(s).end, text: format!(">{end}{}{}", items(depth + 1), indented(&format!("</{}>", s.tag_name().name()), depth, end)) }]);
        }
        // A suite that never had any.
        if let Some(before) = child(root, "testItems").filter(|_| child(root, "Parameters").is_none()) {
            let (at, depth) = (lines.of(before).end, lines.depth(before));
            let data = indented("<data Version=\"4\">", depth + 1, end) + &items(depth + 2) + &indented("</data>", depth + 1, end);
            return Ok(vec![Edit { range: at..at, text: indented(&format!("<variables key=\"{id}\">"), depth, end) + &data + &indented("</variables>", depth, end) }]);
        }
        let next = child(root, "Parameters").ok_or(t!("test without parameters"))?;
        let (at, depth) = (lines.of(next).start, lines.depth(next));
        let open = indented(&format!("<Variables Version=\"4\" Key=\"{id}\">"), depth, end);
        Ok(vec![Edit { range: at..at, text: open + &items(depth + 1) + &indented("</Variables>", depth, end) }])
    })
}

pub fn remove_variable(doc: &Doc, index: usize) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let list = variables(root).and_then(|s| child(s, "Items")).ok_or(t!("that variable is no longer there"))?;
        // Without variables it stays closed in its own tag.
        let section = child(root, "Variables").or(child(root, "variables")).ok_or(t!("that variable is no longer there"))?;
        let all: Vec<_> = elements(list).collect();
        let n = all.get(index).ok_or(t!("that variable is no longer there"))?;
        if all.len() > 1 {
            return Ok(vec![Edit { range: lines.of(*n), text: String::new() }]);
        }
        let whole = lines.of(section);
        let tag = lines.text[whole.start..].find('>').map_or(whole.end, |i| whole.start + i);
        Ok(vec![Edit { range: tag..whole.end, text: format!(" />{}", doc.new_line()) }])
    })
}

/// Adds an element to the end of a list whose elements are numbered (`Parameter0`, `param0`).
fn push_numbered(doc: &Doc, lines: &Lines, list: Node, tag: &str, attributes: &str) -> Vec<Edit> {
    let (depth, end) = (lines.depth(list), doc.new_line());
    let line = indented(&format!("<{tag}{} {attributes} />", elements(list).count()), depth + 1, end);
    if elements(list).next().is_some() {
        let at = lines.closing(list);
        return vec![Edit { range: at..at, text: line }];
    }
    let close = list.range().end + lines.offset - " />".len();
    vec![Edit { range: close..lines.of(list).end, text: format!(">{end}{line}{}", indented(&format!("</{}>", list.tag_name().name()), depth, end)) }]
}

/// Takes an element out of one of those lists and numbers again the ones after it.
fn drop_numbered(doc: &Doc, lines: &Lines, list: Node, tag: &str, index: usize) -> P<Vec<Edit>> {
    let all: Vec<_> = elements(list).collect();
    let n = all.get(index).ok_or(t!("that parameter is no longer there"))?;
    if all.len() == 1 {
        let whole = lines.of(list);
        let close = lines.text[whole.start..].find('>').map_or(whole.end, |i| whole.start + i);
        return Ok(vec![Edit { range: close..whole.end, text: format!(" />{}", doc.new_line()) }]);
    }
    let mut out = vec![Edit { range: lines.of(*n), text: String::new() }];
    for (i, later) in all.iter().enumerate().skip(index + 1) {
        let at = later.range().start + lines.offset + 1;
        out.push(Edit { range: at..at + later.tag_name().name().len(), text: format!("{tag}{}", i - 1) });
    }
    Ok(out)
}

pub fn add_parameter(doc: &Doc, name: &str, kind: Type) -> P<Vec<Edit>> {
    let name = valid_name(name)?;
    read(doc, |root, lines| {
        let list = child(root, "Parameters").ok_or(t!("test without parameters"))?;
        if elements(list).filter_map(|n| n.attribute("Name")).any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(tf!("there is already a parameter called {name}"; name = name));
        }
        let (variant, typed, value) = kind.parameter();
        // Optional: whoever calls the test without it gets the default value.
        let attributes = format!("Name=\"{name}\" VarType=\"{variant}\" IsOptional=\"True\" DefValueType=\"{typed}\" DefValueValue=\"{value}\" Description=\"\"");
        Ok(push_numbered(doc, lines, list, "Parameter", &attributes))
    })
}

pub fn remove_parameter(doc: &Doc, index: usize) -> P<Vec<Edit>> {
    read(doc, |root, lines| drop_numbered(doc, lines, child(root, "Parameters").ok_or(t!("test without parameters"))?, "Parameter", index))
}

/// Variables or parameters of a test, in their order.
fn declared<'a, 'b>(root: Node<'a, 'b>, variable: bool) -> P<Vec<Node<'a, 'b>>> {
    let list = if variable { variables(root).and_then(|s| child(s, "Items")) } else { child(root, "Parameters") };
    Ok(list.ok_or(t!("it is no longer there"))?.children().filter(Node::is_element).collect())
}

fn attribute(lines: &Lines, n: Node, name: &str, text: &str) -> P<Edit> {
    let r = n.attribute_node(name).ok_or(t!("it has an unknown form"))?.range_value();
    Ok(Edit { range: r.start + lines.offset..r.end + lines.offset, text: escape(text) })
}

/// Another name for a variable or a parameter, only where it is declared.
pub fn rename_declared(doc: &Doc, variable: bool, index: usize, name: &str) -> P<Vec<Edit>> {
    let name = valid_name(name)?;
    read(doc, |root, lines| {
        let all = declared(root, variable)?;
        let taken = all.iter().enumerate().any(|(i, n)| i != index && n.attribute("Name").is_some_and(|n| n.eq_ignore_ascii_case(name)));
        if taken {
            return Err(tf!("there is already {} called {name}", if variable { t!("a variable") } else { t!("a parameter") }; name = name));
        }
        Ok(vec![attribute(lines, *all.get(index).ok_or(t!("it is no longer there"))?, "Name", name)?])
    })
}

/// A value for another kind: the same one when it can be.
fn converted(old: &str, kind: Type) -> String {
    let number = || old.trim().replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite());
    match kind {
        Type::Text => old.into(),
        Type::Int => old.trim().parse::<i64>().ok().or(number().map(|n| n.trunc() as i64)).unwrap_or(0).to_string(),
        Type::Float => number().map_or("0".into(), |n| n.to_string()),
        Type::Bool => if ["true", "1", "-1"].contains(&old.trim().to_lowercase().as_str()) { "True" } else { "False" }.into(),
    }
}

/// Another kind for a parameter. `old` is the value that it has now.
pub fn retype_parameter(doc: &Doc, index: usize, kind: Type, old: &str) -> P<Vec<Edit>> {
    let (variant, typed, _) = kind.parameter();
    read(doc, |root, lines| {
        let n = *declared(root, false)?.get(index).ok_or(t!("that parameter is no longer there"))?;
        let value = converted(old, kind);
        // A text with line breaks is stored in another way.
        let (typed, value) = if value.contains(|c: char| c.is_control()) { (9, crate::xml::encode_hex(&value)) } else { (typed, value) };
        Ok(vec![attribute(lines, n, "VarType", &variant.to_string())?, attribute(lines, n, "DefValueType", &typed.to_string())?, attribute(lines, n, "DefValueValue", &value)?])
    })
}

pub fn retype_variable(doc: &Doc, index: usize, kind: Type, old: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let n = *declared(root, true)?.get(index).ok_or(t!("that variable is no longer there"))?;
        if crate::keyword::has_rows(n) {
            return Err(t!("a table is not changed into something else: its rows would be lost").into());
        }
        let value = child(n, "DefValue").ok_or(t!("variable with an unknown form"))?;
        let new = converted(old, kind);
        let written = match kind {
            Type::Text if new.is_empty() => String::new(),
            Type::Text => format!(" StrValue=\"{}\"", escape(&new)),
            Type::Int => format!(" IntValue=\"{new}\""),
            Type::Float => format!(" FloatValue=\"{new}\""),
            Type::Bool => format!(" BoolValue=\"{new}\""),
        };
        let range = value.range().start + lines.offset..value.range().end + lines.offset;
        Ok(vec![attribute(lines, n, "Type", kind.variable().0)?, Edit { range, text: format!("<DefValue{written} />") }])
    })
}

/// Changes two elements of place. The numbers of the numbered ones stay where they are.
fn swapped(lines: &Lines, a: Node, b: Node, numbered: bool) -> Vec<Edit> {
    let range = |n: Node| n.range().start + lines.offset + if numbered { 1 + n.tag_name().name().len() } else { 0 }..n.range().end + lines.offset;
    let (a, b) = (range(a), range(b));
    vec![Edit { range: a.clone(), text: lines.text[b.clone()].into() }, Edit { range: b, text: lines.text[a].into() }]
}

/// Changes a variable or a parameter with the one after it.
pub fn swap_declared(doc: &Doc, variable: bool, index: usize) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let all = declared(root, variable)?;
        match all.get(index..index + 2) {
            Some([a, b]) => Ok(swapped(lines, *a, *b, !variable)),
            _ => Ok(vec![]),
        }
    })
}

/// Another name for a parameter where a test gives it a value to another one. `names` are those of the test called.
pub fn rename_argument(doc: &Doc, names: &[String], old: &str, new: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let calls = root.descendants().filter(|n| n.has_tag_name("Operation")).filter(|n| {
            let data = child(*n, "Data");
            let called = data.and_then(|d| d.attribute("TestName")).is_some_and(|t| names.iter().any(|n| n.eq_ignore_ascii_case(t)));
            let id = n.attribute("Type").and_then(|t| t.get(1..9)).unwrap_or("");
            // The oldest ones say apart that it is a script.
            called && (id == "E8089E1C" || id == "16DC8186" && !data.and_then(|d| d.attribute("Path")).unwrap_or("").starts_with("Script"))
        });
        let given = calls.filter_map(|n| child(n, "Data").and_then(|d| child(d, "Parameters"))).flat_map(|p| p.children());
        given.filter(|p| p.attribute("Name").is_some_and(|n| n.eq_ignore_ascii_case(old))).map(|p| attribute(lines, p, "Name", new)).collect()
    })
}

/// Entries of a project that run a test, given by its key in upper case.
fn entries<'a, 'b>(root: Node<'a, 'b>, key: &str) -> Vec<Node<'a, 'b>> {
    let moniker = format!("KDT\\{key}");
    let runs = |n: &Node| n.has_tag_name("testItem") && n.attribute("testMoniker").is_some_and(|m| m.eq_ignore_ascii_case(&moniker));
    root.descendants().filter(runs).filter_map(|n| child(n, "testParameters")).collect()
}

/// The lists of tests repeat the parameters of each test: what a new one needs in a project.
pub fn add_item_parameter(project: &Doc, key: &str, name: &str, kind: Type) -> P<Vec<Edit>> {
    let attributes = match kind {
        Type::Text => format!("name=\"{name}\" type=\"1\" localVarName=\"\" value=\"\""),
        Type::Int => format!("name=\"{name}\" type=\"0\" localVarName=\"\" value=\"0\""),
        Type::Bool => format!("name=\"{name}\" type=\"2\" localVarName=\"\" value=\"False\""),
        Type::Float => format!("name=\"{name}\" type=\"3\" localVarName=\"\" varType=\"5\" value=\"0\""),
    };
    read(project, |root, lines| Ok(entries(root, key).into_iter().flat_map(|list| push_numbered(project, lines, list, "param", &attributes)).collect()))
}

pub fn remove_item_parameter(project: &Doc, key: &str, name: &str) -> P<Vec<Edit>> {
    read(project, |root, lines| {
        let mut out = Vec::new();
        for list in entries(root, key) {
            if let Some(i) = elements(list).position(|p| p.attribute("name").is_some_and(|n| n.eq_ignore_ascii_case(name))) {
                out.extend(drop_numbered(project, lines, list, "param", i)?);
            }
        }
        Ok(out)
    })
}

/// Changes the same parameter in every entry of a project that runs a test.
fn each_entry(project: &Doc, key: &str, name: &str, f: impl Fn(&Lines, &[Node], usize) -> P<Vec<Edit>>) -> P<Vec<Edit>> {
    read(project, |root, lines| {
        let mut out = Vec::new();
        for list in entries(root, key) {
            let all: Vec<Node> = elements(list).collect();
            if let Some(i) = all.iter().position(|p| p.attribute("name").is_some_and(|n| n.eq_ignore_ascii_case(name))) {
                out.extend(f(lines, &all, i)?);
            }
        }
        Ok(out)
    })
}

pub fn rename_item_parameter(project: &Doc, key: &str, old: &str, new: &str) -> P<Vec<Edit>> {
    each_entry(project, key, old, |lines, all, i| Ok(vec![attribute(lines, all[i], "name", new)?]))
}

/// Another kind for a parameter in what the projects run, with the same value when it can be.
pub fn retype_item_parameter(project: &Doc, key: &str, name: &str, kind: Type) -> P<Vec<Edit>> {
    each_entry(project, key, name, |lines, all, i| {
        let n = all[i];
        let local = escape(n.attribute("localVarName").unwrap_or(""));
        let value = converted(n.attribute("value").unwrap_or(""), kind);
        let written = match kind {
            // One that takes a variable goes on with it.
            _ if !local.is_empty() => {
                let number = match kind { Type::Int => 0, Type::Text => 1, Type::Bool => 2, Type::Float => 3 };
                format!(" type=\"{number}\" localVarName=\"{local}\" localVarLevel=\"{}\" value=\"\"", n.attribute("localVarLevel").unwrap_or("1"))
            }
            Type::Text => format!(" type=\"1\" localVarName=\"{local}\" value=\"{}\"", escape(&value)),
            Type::Int => format!(" type=\"0\" localVarName=\"{local}\" value=\"{value}\""),
            Type::Bool => format!(" type=\"2\" localVarName=\"{local}\" value=\"{value}\""),
            // The decimals go with a comma in these files.
            Type::Float => format!(" type=\"3\" localVarName=\"{local}\" varType=\"5\" value=\"{}\"", value.replace('.', ",")),
        };
        let from = n.attribute_node("name").ok_or(t!("parameter with an unknown form"))?.range().end + lines.offset;
        let to = n.attributes().last().map_or(from, |a| a.range().end + lines.offset);
        Ok(vec![Edit { range: from..to, text: written }])
    })
}

/// Keeps the order of the test: `first` goes after `second`, when they are together.
pub fn swap_item_parameters(project: &Doc, key: &str, first: &str, second: &str) -> P<Vec<Edit>> {
    each_entry(project, key, first, |lines, all, i| {
        let together = all.get(i + 1).filter(|b| b.attribute("name").is_some_and(|n| n.eq_ignore_ascii_case(second)));
        Ok(together.map_or(vec![], |b| swapped(lines, all[i], *b, true)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyword::{KeywordTest, Kind};

    /// The six conditions of an "If Object", with the text that TestComplete gives to each one; that of existing is nothing, or its own.
    #[test]
    fn an_if_object_changes_what_it_asks() {
        let step = |mode: &str| format!("<Root><TestData><Children>\n\t<Operation Type=\"{{A41774FA-ACCE-483C-B514-F3AA3A8769B3}}\"><Data{mode}><ObjectSyntax Code=\"Aliases.App\" /></Data></Operation>\n</Children></TestData></Root>");
        let of = |text: String| {
            let mut doc = Doc::create(std::path::Path::new("x.tcKDTest"));
            doc.apply(vec![Edit { range: 0..0, text }]).unwrap();
            doc
        };
        let read = |doc: &Doc| match &KeywordTest::read(doc).unwrap().steps[0].kind { Kind::IfObject(c) => *c, other => panic!("{other:?}") };
        assert_eq!(read(&of(step(" CheckMode=\"{7E8BDC68-1DD7-464E-9085-890DFF8DE1AE}\""))), ObjectCheck::Exists);
        assert_eq!(read(&of(step(" CheckMode=\"{00000000-1DD7-464E-9085-890DFF8DE1AE}\""))), ObjectCheck::Unknown);
        let mut doc = of(step(""));
        for check in [ObjectCheck::NotExists, ObjectCheck::Visible, ObjectCheck::NotVisible, ObjectCheck::Enabled, ObjectCheck::Disabled, ObjectCheck::Exists] {
            let edits = set_check(&doc, &[0], check).unwrap();
            doc.apply(edits).unwrap();
            assert_eq!(read(&doc), check);
        }
        assert_eq!(doc.text(), step(""));
        assert!(set_check(&doc, &[0], ObjectCheck::Unknown).is_err());
    }
}
