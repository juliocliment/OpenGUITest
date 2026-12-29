//! An XML document by its nodes, to see it as a tree and to change it. The changes are made in the text, so that the rest of it stays as it was.

use crate::xml::{Edit, escape};
use roxmltree::{Document, NodeType};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Element,
    Attribute,
    Text,
    CData,
    Comment,
    Instruction,
    /// `<?xml version="1.0"?>` and `<!DOCTYPE …>`: they are seen and stay as they are.
    Head,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub sort: Sort,
    /// Of an element, an attribute or an instruction, with its prefix.
    pub name: String,
    /// In an element, its text when it only has that.
    pub value: String,
    pub range: Range<usize>,
    /// Its attributes, and then what it has inside.
    pub children: Vec<Node>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Before,
    After,
    Inside,
}

/// The nodes of a document, or why it is not right: line and what is wrong.
pub fn read(text: &str) -> Result<Vec<Node>, String> {
    let doc = Document::parse_with_options(text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    // The parser does not give what is before the document itself.
    let start = text.len() - text.trim_start_matches('\u{feff}').len();
    if text[start..].starts_with("<?xml") && let Some(end) = text[start..].find("?>") {
        out.push(Node { sort: Sort::Head, name: "xml".into(), value: text[start + 5..start + end].trim().into(), range: start..start + end + 2, children: vec![] });
    }
    let first = doc.root().children().next().map_or(text.len(), |n| n.range().start);
    if let Some(at) = text[..first].find("<!DOCTYPE") {
        let whole = text[at..first].trim_end();
        out.push(Node { sort: Sort::Head, name: "DOCTYPE".into(), value: whole[9..].trim_end_matches('>').trim().into(), range: at..at + whole.len(), children: vec![] });
    }
    out.extend(doc.root().children().filter_map(|n| node(text, n)));
    out.sort_by_key(|n| n.range.start);
    Ok(out)
}

fn node(text: &str, n: roxmltree::Node) -> Option<Node> {
    let range = n.range();
    let raw = &text[range.clone()];
    let plain = |sort, name: &str, value: &str| Node { sort, name: name.into(), value: value.into(), range: range.clone(), children: vec![] };
    Some(match n.node_type() {
        NodeType::Root => return None,
        NodeType::Text => {
            let value = n.text().unwrap_or("");
            if raw.starts_with("<![CDATA[") { plain(Sort::CData, "", value) } else if value.trim().is_empty() { return None } else { plain(Sort::Text, "", value.trim()) }
        }
        NodeType::Comment => plain(Sort::Comment, "", n.text().unwrap_or("")),
        NodeType::PI => {
            let pi = n.pi()?;
            plain(Sort::Instruction, pi.target, pi.value.unwrap_or(""))
        }
        NodeType::Element => {
            let mut children: Vec<Node> = n.attributes().map(|a| Node { sort: Sort::Attribute, name: text[a.range_qname()].into(), value: a.value().into(), range: a.range(), children: vec![] }).collect();
            // Those that say what a prefix is are apart for the parser.
            children.extend(declarations(text, &range).into_iter());
            children.sort_by_key(|c| c.range.start);
            children.extend(n.children().filter_map(|c| node(text, c)));
            let only: Vec<&Node> = children.iter().filter(|c| c.sort != Sort::Attribute).collect();
            let value = if let [one] = &only[..] && one.sort == Sort::Text { one.value.clone() } else { String::new() };
            Node { sort: Sort::Element, name: name_of(raw).into(), value, range, children }
        }
    })
}

/// The name of an element, as its text writes it.
fn name_of(raw: &str) -> &str {
    let end = raw[1..].find(|c: char| c.is_whitespace() || c == '/' || c == '>').map_or(raw.len(), |i| i + 1);
    &raw[1..end]
}

/// Where the first tag of an element ends, with its `>`.
fn head_of(text: &str, range: &Range<usize>) -> usize {
    let mut quote = None;
    for (i, c) in text[range.clone()].char_indices() {
        match (quote, c) {
            (Some(q), _) if q == c => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return range.start + i + 1,
            _ => {}
        }
    }
    range.end
}

fn declarations(text: &str, range: &Range<usize>) -> Vec<Node> {
    let (start, end) = (range.start, head_of(text, range));
    let mut out = Vec::new();
    let mut at = start + 1 + name_of(&text[range.clone()]).len();
    while let Some(eq) = text[at..end].find('=') {
        let name = text[at..at + eq].trim();
        let from = at + eq + 1;
        let Some(open) = text[from..end].find(['"', '\'']).map(|i| from + i) else { break };
        let Some(close) = text[open + 1..end].find(&text[open..open + 1]).map(|i| open + 1 + i) else { break };
        if name == "xmlns" || name.starts_with("xmlns:") {
            let begin = at + text[at..].find(name).unwrap_or(0);
            out.push(Node { sort: Sort::Attribute, name: name.into(), value: text[open + 1..close].into(), range: begin..close + 1, children: vec![] });
        }
        at = close + 1;
    }
    out
}

/// The one at the end of a path of positions.
pub fn at<'a>(all: &'a [Node], path: &[usize]) -> Option<&'a Node> {
    let (last, before) = path.split_last()?;
    before.iter().try_fold(all, |l, i| l.get(*i).map(|n| &n.children[..]))?.get(*last)
}

/// Whether it can have others inside, and of which sorts there.
pub fn admits(of: Sort, place: Place, new: Sort) -> bool {
    match (of, place) {
        (_, Place::Inside) => of == Sort::Element,
        // An attribute only has others by its side.
        (Sort::Attribute, _) => new == Sort::Attribute,
        (Sort::Head, Place::Before) => false,
        _ => new != Sort::Attribute,
    }
}

/// The text after some changes, if it still is a document.
fn right(text: &str, edits: Vec<Edit>) -> Result<Vec<Edit>, String> {
    let mut all = edits.clone();
    all.sort_by_key(|e| std::cmp::Reverse(e.range.start));
    let mut out = text.to_string();
    all.iter().for_each(|e| out.replace_range(e.range.clone(), &e.text));
    read(&out).map(|_| edits)
}

pub fn rename(text: &str, path: &[usize], new: &str) -> Result<Vec<Edit>, String> {
    let all = read(text)?;
    let n = at(&all, path).ok_or("it is no longer there")?;
    let old = n.name.len();
    let first = match n.sort {
        Sort::Element => n.range.start + 1,
        Sort::Attribute => n.range.start,
        Sort::Instruction => n.range.start + 2,
        _ => return Err("it has no name".into()),
    };
    let mut out = vec![Edit { range: first..first + old, text: new.into() }];
    if n.sort == Sort::Element && head_of(text, &n.range) != n.range.end {
        let end = text[n.range.clone()].rfind("</").map(|i| n.range.start + i + 2).ok_or("its end is not found")?;
        out.push(Edit { range: end..end + old, text: new.into() });
    }
    right(text, out)
}

pub fn set_value(text: &str, path: &[usize], new: &str) -> Result<Vec<Edit>, String> {
    let all = read(text)?;
    let n = at(&all, path).ok_or("it is no longer there")?;
    let whole = |t: String| Ok(Edit { range: n.range.clone(), text: t });
    let edit = match n.sort {
        Sort::Attribute => {
            let own = &text[n.range.clone()];
            let open = own.find(['"', '\'']).ok_or("it has no value")?;
            Ok(Edit { range: n.range.start + open + 1..n.range.end - 1, text: escape(new).replace('\'', "&apos;") })
        }
        Sort::Text => {
            // The spaces around it stay.
            let own = &text[n.range.clone()];
            let from = n.range.start + (own.len() - own.trim_start().len());
            Ok(Edit { range: from..from + own.trim().len(), text: plain(new) })
        }
        Sort::CData => whole(format!("<![CDATA[{new}]]>")),
        Sort::Comment => whole(format!("<!--{new}-->")),
        Sort::Instruction => whole(format!("<?{} {new}?>", n.name)),
        Sort::Element => match n.children.iter().position(|c| c.sort != Sort::Attribute) {
            Some(i) if n.children.iter().filter(|c| c.sort != Sort::Attribute).count() == 1 && n.children[i].sort == Sort::Text => return set_value(text, &[path, &[i]].concat(), new),
            Some(_) => Err("it has others inside".to_string()),
            None => Ok(inside(text, n, &plain(new))),
        },
        Sort::Head => Err("it is changed in the text".into()),
    }?;
    right(text, vec![edit])
}

fn plain(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Puts something at the end of what an element has, that may be closed in its only tag.
fn inside(text: &str, n: &Node, new: &str) -> Edit {
    let head = head_of(text, &n.range);
    if head == n.range.end {
        let slash = n.range.start + text[n.range.clone()].rfind('/').unwrap_or(0);
        let from = n.range.start + text[n.range.start..slash].trim_end().len();
        return Edit { range: from..n.range.end, text: format!(">{new}</{}>", n.name) };
    }
    let end = n.range.start + text[n.range.clone()].rfind("</").unwrap_or(0);
    Edit { range: end..end, text: new.into() }
}

/// The spaces at the beginning of the line of a place, when it has nothing else before.
fn margin(text: &str, at: usize) -> Option<&str> {
    let line = text[..at].rfind('\n')?;
    Some(&text[line + 1..at]).filter(|m| m.trim().is_empty())
}

pub fn remove(text: &str, path: &[usize]) -> Result<Vec<Edit>, String> {
    let all = read(text)?;
    let n = at(&all, path).ok_or("it is no longer there")?;
    // With what is before it: the line that it leaves empty, or the space of an attribute.
    let from = if n.sort == Sort::Attribute || margin(text, n.range.start).is_some() { text[..n.range.start].trim_end().len() } else { n.range.start };
    right(text, vec![Edit { range: from..n.range.end, text: String::new() }])
}

/// A new node by the side of another one, or inside. The names are to be changed later.
pub fn add(text: &str, path: &[usize], place: Place, new: Sort) -> Result<Vec<Edit>, String> {
    let all = read(text)?;
    let n = at(&all, path).ok_or("it is no longer there")?;
    if !admits(n.sort, place, new) {
        return Err("it cannot be there".into());
    }
    if new == Sort::Attribute {
        let element = if n.sort == Sort::Attribute { at(&all, &path[..path.len() - 1]).ok_or("it is no longer there")? } else { n };
        let name = (1..).map(|i| if i == 1 { "attribute".to_string() } else { format!("attribute{i}") }).find(|x| !element.children.iter().any(|c| c.sort == Sort::Attribute && c.name == *x)).unwrap_or_default();
        let after = match (n.sort, place) {
            (Sort::Attribute, Place::Before) => return right(text, vec![Edit { range: n.range.start..n.range.start, text: format!("{name}=\"\" ") }]),
            (Sort::Attribute, _) => n.range.end,
            _ => element.children.iter().rfind(|c| c.sort == Sort::Attribute).map_or(element.range.start + 1 + element.name.len(), |a| a.range.end),
        };
        return right(text, vec![Edit { range: after..after, text: format!(" {name}=\"\"") }]);
    }
    let made = match new {
        Sort::Element => "<element></element>",
        Sort::Text => "text",
        Sort::CData => "<![CDATA[text]]>",
        Sort::Comment => "<!-- comment -->",
        _ => "<?instruction value?>",
    };
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let own = margin(text, n.range.start);
    let edit = match place {
        Place::Before => Edit { range: n.range.start..n.range.start, text: own.map_or(made.into(), |m| format!("{made}{line}{m}")) },
        Place::After => Edit { range: n.range.end..n.range.end, text: own.map_or(made.into(), |m| format!("{line}{m}{made}")) },
        Place::Inside => {
            let others = n.children.iter().rfind(|c| c.sort != Sort::Attribute);
            match (own, others) {
                // In its own line, after the others that are so.
                (_, Some(last)) if margin(text, last.range.start).is_some() && new != Sort::Text => Edit { range: last.range.end..last.range.end, text: format!("{line}{}{made}", margin(text, last.range.start).unwrap_or("")) },
                (Some(m), None) if new != Sort::Text => inside(text, n, &format!("{line}{m}  {made}{line}{m}")),
                (None, None) if new != Sort::Text && n.range.start == text[..n.range.start].rfind('\n').map_or(0, |i| i + 1) => inside(text, n, &format!("{line}  {made}{line}")),
                _ => inside(text, n, made),
            }
        }
    };
    right(text, vec![edit])
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "<?xml version=\"1.0\"?>\n<!DOCTYPE catalog>\n<catalog xmlns:x=\"uri\">\n  <!-- all -->\n  <item code=\"P&amp;1\" stock='12'><name>Pencil</name></item>\n  <x:note><![CDATA[a<b]]></x:note>\n  <empty/>\n</catalog>";

    fn done(text: &str, edits: Result<Vec<Edit>, String>) -> String {
        let mut out = text.to_string();
        let mut all = edits.unwrap();
        all.sort_by_key(|e| std::cmp::Reverse(e.range.start));
        all.iter().for_each(|e| out.replace_range(e.range.clone(), &e.text));
        out
    }

    #[test]
    fn a_document_is_seen_by_its_nodes() {
        fn line(n: &Node, depth: usize, out: &mut Vec<String>) {
            out.push(format!("{}{:?} {}={}", ".".repeat(depth), n.sort, n.name, n.value));
            n.children.iter().for_each(|c| line(c, depth + 1, out));
        }
        let mut out = Vec::new();
        read(DOC).unwrap().iter().for_each(|n| line(n, 0, &mut out));
        assert_eq!(out, [
            "Head xml=version=\"1.0\"", "Head DOCTYPE=catalog", "Element catalog=", ".Attribute xmlns:x=uri", ".Comment = all ", ".Element item=", "..Attribute code=P&1", "..Attribute stock=12", "..Element name=Pencil",
            "...Text =Pencil", ".Element x:note=", "..CData =a<b", ".Element empty=",
        ]);
        assert!(read("<a><b></a>").is_err());
    }

    #[test]
    fn a_document_is_changed_by_its_nodes() {
        let (item, name, note, empty) = (vec![2, 2], vec![2, 2, 2], vec![2, 3], vec![2, 4]);
        assert!(done(DOC, rename(DOC, &item, "thing")).contains("<thing code=\"P&amp;1\" stock='12'><name>Pencil</name></thing>"));
        assert!(done(DOC, rename(DOC, &empty, "none")).contains("<none/>"));
        assert!(done(DOC, rename(DOC, &[2, 2, 1], "units")).contains("units='12'"));
        assert!(rename(DOC, &item, "a b=").is_err());
        assert!(done(DOC, set_value(DOC, &name, "a & b")).contains("<name>a &amp; b</name>"));
        assert!(done(DOC, set_value(DOC, &[2, 2, 0], "\"1\"")).contains("code=\"&quot;1&quot;\""));
        assert!(done(DOC, set_value(DOC, &empty, "x")).contains("<empty>x</empty>"));
        assert!(done(DOC, set_value(DOC, &[2, 3, 0], "x>y")).contains("<![CDATA[x>y]]>") && set_value(DOC, &item, "x").is_err());
        // Its line goes too, and the space of an attribute.
        assert!(done(DOC, remove(DOC, &note)).contains("</item>\n  <empty/>"));
        assert!(done(DOC, remove(DOC, &[2, 2, 0])).contains("<item stock='12'>") && remove(DOC, &[2]).is_err());
        // In its own line, as those that are next to it.
        assert!(done(DOC, add(DOC, &empty, Place::Before, Sort::Element)).contains("</x:note>\n  <element></element>\n  <empty/>"));
        assert!(done(DOC, add(DOC, &empty, Place::Inside, Sort::Comment)).contains("  <empty>\n    <!-- comment -->\n  </empty>"));
        assert!(done(DOC, add(DOC, &[2], Place::Inside, Sort::Element)).contains("<empty/>\n  <element></element>\n</catalog>"));
        assert!(done(DOC, add(DOC, &item, Place::Inside, Sort::Attribute)).contains("stock='12' attribute=\"\">"));
        assert!(add(DOC, &[2], Place::After, Sort::Element).is_err() && add(DOC, &[2, 2, 0], Place::After, Sort::Text).is_err());
    }
}
