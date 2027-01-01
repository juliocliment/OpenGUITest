//! The values that the persistent variables keep from one run to the next one. TestComplete has them apart from the project and from the suite, in
//! `Shop.mds.tcLS` and `Shop.pjs.tcLS`, next to them, that are of each computer.

use crate::xml::{decode_hex, encode_hex, escape};
use roxmltree::{Document, Node, ParsingOptions};
use std::path::{Path, PathBuf};

/// What one of them keeps. There are no dates nor tables.
#[derive(Debug, Clone, PartialEq)]
pub enum Kept {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    /// As it is written, when it is not for us to know: a password, that is encrypted.
    Hidden(String),
}

/// Where the values of a project or of a suite are.
pub fn file_of(own: &Path) -> PathBuf {
    let mut name = own.file_name().unwrap_or_default().to_os_string();
    name.push(".tcLS");
    own.with_file_name(name)
}

fn named<'a, 'b>(n: Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name("Node") && c.attribute("name") == Some(name))
}

fn parsed(text: &str) -> Option<Document<'_>> {
    Document::parse_with_options(text, ParsingOptions { allow_dtd: true, ..Default::default() }).ok()
}

fn variables<'a, 'b>(doc: &'a Document<'b>) -> Option<Node<'a, 'b>> {
    named(named(named(doc.root_element(), "root")?, "data")?, "variables")
}

/// Their names and what they keep, in their order; nothing for one without a value, as the temporary ones. A file that is not right has none.
pub fn read(text: &str) -> Vec<(String, Option<Kept>)> {
    let Some(doc) = parsed(text) else { return vec![] };
    let Some(list) = variables(&doc).and_then(|v| named(v, "datav4")) else { return vec![] };
    list.children().filter(|n| n.has_tag_name("Node")).filter_map(|n| {
        let property = |n: Node<'_, '_>| n.children().filter(|p| p.has_tag_name("Prp")).filter_map(|p| Some((p.attribute("name")?.to_string(), p.attribute("value")?.to_string()))).collect::<Vec<_>>();
        let name = property(n).into_iter().find(|p| p.0 == "name")?.1;
        let value = named(n, "value").and_then(|v| property(v).into_iter().next()).and_then(|(kind, v)| Some(match kind.as_str() {
            "intvalue" => Kept::Int(v.trim().parse().ok()?),
            "floatvalue" => Kept::Float(crate::objects::decimal(&v)?),
            "boolvalue" => Kept::Bool(v.trim() != "0"),
            // An empty one is a space.
            "strvalue" => Kept::Text(if v.trim().is_empty() { String::new() } else { decode_hex(&v)? }),
            _ => return None,
        }));
        Some((name, value))
    }).collect()
}

fn one(i: usize, name: &str, value: Option<&Kept>) -> String {
    let (own, inner) = ("\t".repeat(5), "\t".repeat(6));
    let value = value.map(|v| {
        let (kind, letter, text) = match v {
            Kept::Int(n) => ("intvalue", 'I', n.to_string()),
            // With 15 digits.
            Kept::Float(f) => ("floatvalue", 'D', format!("{f:.14e}").parse::<f64>().unwrap_or(*f).to_string()),
            Kept::Bool(b) => ("boolvalue", 'B', if *b { "-1" } else { "0" }.to_string()),
            Kept::Text(t) | Kept::Hidden(t) => ("strvalue", 'H', if t.is_empty() { " ".into() } else { encode_hex(t) }),
        };
        format!("{inner}<Node name=\"value\">\r\n{inner}\t<Prp name=\"{kind}\" type=\"{letter}\" value=\"{text}\"/>\r\n{inner}</Node>\r\n")
    }).unwrap_or_default();
    format!("{own}<Node name=\"var{i}\">\r\n{value}{inner}<Prp name=\"name\" type=\"S\" value=\"{}\"/>\r\n{own}</Node>\r\n", escape(name))
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\r\n<!DOCTYPE Nodes [\r\n\r\n<!ENTITY % NameValue \"CDATA\">\r\n<!ENTITY % PropType \"(I|S|D|L|H|B)\">\r\n<!ENTITY % VersionValue \"CDATA\">\r\n\r\n<!ELEMENT Prp (#PCDATA)>\r\n<!ELEMENT Node (Node|Prp)*>\r\n<!ELEMENT Nodes (Node)+>\r\n\r\n<!ATTLIST Nodes version CDATA \"1\">\r\n\r\n<!ATTLIST Node name CDATA #REQUIRED>\r\n\r\n<!ATTLIST Prp name CDATA #REQUIRED>\r\n<!ATTLIST Prp type CDATA #REQUIRED>\r\n<!ATTLIST Prp value CDATA #REQUIRED>\r\n]>\r\n";

/// The file with other values: all the variables, in the order of their list. Only that part of it changes; without a file that can be read, `text` is a new one. `suite`,
/// it is of a suite and not of a project.
pub fn written(text: Option<&str>, suite: bool, list: &[(String, Option<Kept>)]) -> String {
    let all: String = list.iter().enumerate().map(|(i, (n, v))| one(i, n, v.as_ref())).collect();
    let part = format!("<Node name=\"variables\">\r\n\t\t\t\t<Node name=\"datav4\">\r\n{all}\t\t\t\t</Node>\r\n\t\t\t\t<Prp name=\"version\" type=\"I\" value=\"4\"/>\r\n\t\t\t</Node>");
    if let Some((text, range)) = text.and_then(|t| Some((t, variables(&parsed(t)?)?.range()))) {
        return format!("{}{part}{}", &text[..range.start], &text[range.end..]);
    }
    // One that can be read but has no place for them goes on with the rest of what it has.
    if let Some((text, at)) = text.and_then(|t| { let d = parsed(t)?; let data = named(named(d.root_element(), "root")?, "data")?; Some((t, data.range())) }) && let Some(end) = text[at.clone()].rfind("</Node>") {
        let end = at.start + end;
        let line = text[..end].trim_end_matches(['\t', ' ']).len();
        return format!("{}\t\t\t{part}\r\n{}", &text[..line], &text[line..]);
    }
    let signature = if suite { "{71078212-FAEB-4856-A901-B237C89E6B5C}" } else { "{49FC0C30-9EF7-4DBD-97A8-B7A00E79A2AF}" };
    format!("{HEAD}<Nodes version=\"1\">\r\n\t<Node name=\"root\">\r\n\t\t<Node name=\"data\">\r\n\t\t\t{part}\r\n\t\t</Node>\r\n\t\t<Prp name=\"signature\" type=\"S\" value=\"{signature}\"/>\r\n\t</Node>\r\n</Nodes>")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<(String, Option<Kept>)> {
        vec![("pInt".into(), Some(Kept::Int(42))), ("pStr".into(), Some(Kept::Text("Árbol «x»\r\n'y'".into()))), ("pBool".into(), Some(Kept::Bool(true))), ("pDbl".into(), Some(Kept::Float(-100.0 / 3.0))), ("pNone".into(), Some(Kept::Text(String::new()))), ("pTmp".into(), None)]
    }

    #[test]
    fn they_are_written_as_testcomplete_does() {
        let text = written(None, false, &list());
        for part in [
            "\t\t\t\t\t<Node name=\"var0\">\r\n\t\t\t\t\t\t<Node name=\"value\">\r\n\t\t\t\t\t\t\t<Prp name=\"intvalue\" type=\"I\" value=\"42\"/>\r\n\t\t\t\t\t\t</Node>\r\n\t\t\t\t\t\t<Prp name=\"name\" type=\"S\" value=\"pInt\"/>\r\n\t\t\t\t\t</Node>\r\n",
            "type=\"B\" value=\"-1\"/>", "type=\"D\" value=\"-33.3333333333333\"/>", "type=\"H\" value=\"C100", "type=\"H\" value=\" \"/>",
            "<Node name=\"var5\">\r\n\t\t\t\t\t\t<Prp name=\"name\" type=\"S\" value=\"pTmp\"/>",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
        let mut back = list();
        back[3].1 = Some(Kept::Float(-33.3333333333333));
        assert_eq!(read(&text), back);
        // Again, nothing else changes.
        let other = text.replace("value=\"{49FC", "value=\"{MINE");
        let again = written(Some(&other), false, &[("pInt".into(), Some(Kept::Int(7)))]);
        assert!(again.starts_with(HEAD) && again.contains("value=\"{MINE") && read(&again) == [("pInt".to_string(), Some(Kept::Int(7)))], "{again}");
    }

    #[test]
    fn what_is_not_right_has_no_values() {
        assert!(read("").is_empty() && read("nothing").is_empty() && read("<Nodes/>").is_empty());
        // With the node empty, as it is before any has changed.
        let empty = written(None, true, &[]).replace("\r\n", "\n");
        let (from, to) = (empty.find("<Node name=\"variables\">").unwrap(), empty.rfind("\n\t\t</Node>").unwrap());
        for before in ["<Node name=\"variables\"/>", "<Node name=\"logs\"/>"] {
            let text = format!("{}{before}{}", &empty[..from], &empty[to..]);
            assert!(read(&text).is_empty());
            let now = written(Some(&text), true, &list()[..1]);
            assert!(read(&now) == list()[..1] && now.contains(before) == before.contains("logs"), "{now}");
        }
        assert_eq!(read(&written(Some("not xml"), false, &list()[..1])), list()[..1]);
        assert_eq!(file_of(Path::new("C:\\a\\Shop.mds")), Path::new("C:\\a\\Shop.mds.tcLS"));
    }
}
