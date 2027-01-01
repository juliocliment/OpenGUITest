//! Objects to compare others with (`.tcObjects`, `Objects.X`). Each one is a file next to the list, `.tcObject`: a control as it was, with some of its properties and,
//! when they were wanted, the controls that it has inside.

use crate::edit::{child, elements, read as within};
use crate::languages::Words;
use crate::script::Piece;
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;
use std::path::Path;

type P<T> = Result<T, String>;

/// What the `mode` of a file is when it is one of `Objects`, with or without what is inside. In that of a snapshot it is 0.
pub const STORED: u32 = 6;

/// The type of a value, as TestComplete numbers it. One that is not of these is kept as it comes, and it is compared as a text.
pub mod sort {
    pub const INTEGER: &str = "1";
    pub const TEXT: &str = "2";
    pub const BOOLEAN: &str = "3";
    pub const DECIMAL: &str = "6";
    /// It has nothing to be compared with: only that there was an object.
    pub const OBJECT: &str = "7";
}

/// A control, as it was.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    /// How it is called from the one that contains it: `WinFormsObject("save")`.
    pub name: String,
    pub class: String,
    /// `objectType`: 2 is a button, a check box or a radio button, 3 a text box, and 1 any other one.
    pub kind: String,
    /// Whether it is compared.
    pub selected: bool,
    pub properties: Vec<Property>,
    pub children: Vec<Kept>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Property {
    pub name: String,
    /// `Extended`, `.NET`, `Private`…, or nothing.
    pub category: String,
    /// See `sort`.
    pub sort: String,
    /// 0 is only read, 3 can be written too, and 4 is a field.
    pub kind: String,
    pub selected: bool,
    pub value: String,
}

impl Kept {
    /// How many properties are compared, in it and in what it has inside.
    pub fn compared(&self) -> usize {
        self.properties.iter().filter(|p| self.selected && p.selected).count() + self.children.iter().map(Kept::compared).sum::<usize>()
    }

    /// How many properties there are, in it and in what it has inside.
    pub fn count_of_properties(&self) -> usize {
        self.properties.len() + self.children.iter().map(Kept::count_of_properties).sum::<usize>()
    }

    /// How many controls there are, with this one.
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Kept::count).sum::<usize>()
    }

    /// One that is inside, by the positions that lead to it. Without any, this one.
    pub fn at(&self, path: &[usize]) -> Option<&Kept> {
        path.iter().try_fold(self, |k, i| k.children.get(*i))
    }

    pub fn at_mut(&mut self, path: &[usize]) -> Option<&mut Kept> {
        path.iter().try_fold(self, |k, i| k.children.get_mut(*i))
    }

    /// Only what is chosen: what is not compared is not written in a new file. One that contains something chosen stays.
    pub fn chosen(&self) -> Option<Kept> {
        let children: Vec<Kept> = self.children.iter().filter_map(Kept::chosen).collect();
        let properties: Vec<Property> = self.properties.iter().filter(|p| self.selected && p.selected).cloned().collect();
        (self.selected || !children.is_empty()).then(|| Kept { properties, children, ..self.clone() })
    }
}

/// It says that a value is in hexadecimal, in UTF-16: TestComplete does it with those of several lines.
const BINARY: &str = "isBinary";

/// How a value is written, and whether it is in hexadecimal.
fn value_as_written(value: &str) -> (String, bool) {
    let lines = value.contains(['\r', '\n']);
    (if lines { value.encode_utf16().flat_map(u16::to_le_bytes).map(|b| format!("{b:02X}")).collect() } else { escape(value) }, lines)
}

fn from_hex(text: &str) -> Option<String> {
    if !text.is_ascii() || text.len() % 4 != 0 {
        return None;
    }
    let units = (0..text.len()).step_by(4).map(|i| Some(u16::from_le_bytes([u8::from_str_radix(&text[i..i + 2], 16).ok()?, u8::from_str_radix(&text[i + 2..i + 4], 16).ok()?])));
    String::from_utf16(&units.collect::<Option<Vec<_>>>()?).ok()
}

fn unknown(doc: &Doc) -> String {
    tf!("{}: stored object with an unknown form", doc.path.display())
}

/// What a file has. One that is not as those that are known is an error, and is left as it is.
pub fn read(doc: &Doc) -> P<Kept> {
    fn control(n: Node) -> Option<Kept> {
        let on = |n: Node| match n.attribute("selected")? { "True" => Some(true), "False" => Some(false), _ => None };
        let properties = elements(child(n, "properties")?).map(|p| {
            if !p.has_tag_name("property") {
                return None;
            }
            let text = |a: &str| p.attribute(a).unwrap_or_default().to_string();
            let value = p.attribute("value")?;
            let value = if p.attribute(BINARY) == Some("True") { from_hex(value)? } else { value.into() };
            Some(Property { name: p.attribute("name")?.into(), category: text("category"), sort: p.attribute("type")?.into(), kind: text("kind"), selected: on(p)?, value })
        }).collect::<Option<_>>()?;
        let children = elements(child(n, "children")?).map(|c| if c.has_tag_name("child") { control(c) } else { None }).collect::<Option<_>>()?;
        Some(Kept { name: n.attribute("name")?.into(), class: n.attribute("className").unwrap_or_default().into(), kind: n.attribute("objectType").unwrap_or_default().into(), selected: on(n)?, properties, children })
    }
    if doc.text().is_empty() {
        return Err(unknown(doc));
    }
    doc.read(|root, _| {
        if root.attribute("identifier") != Some("Stores.Objects") || root.attribute("version") != Some("2") {
            return None;
        }
        // Outside of all there is one that is not a control, with only one inside.
        let mut inside = control(root)?.children;
        inside.pop().filter(|_| inside.is_empty())
    }).ok_or_else(|| unknown(doc))
}

pub fn open(file: &Path) -> P<Kept> {
    read(&Doc::open(file)?)
}

/// The same, of the text of a file that is not in the disk.
pub fn from_text(text: &str) -> P<Kept> {
    let mut doc = Doc::create(Path::new("object.tcObject"));
    doc.apply(vec![Edit { range: 0..0, text: text.into() }])?;
    read(&doc)
}

/// A number as it is written in these files and in the log, with a comma or a point. What is not a number and what has no end are written as Windows does, `-nan(ind)` and `-inf`; older files have `NaN`.
pub fn decimal(text: &str) -> Option<f64> {
    let text = text.trim();
    match text.to_ascii_lowercase().as_str() {
        "-nan(ind)" | "-nan" => Some(-f64::NAN),
        _ => text.replace(',', ".").parse().ok(),
    }
}

/// Whether a value that is typed can be that of a property, by its type.
pub fn check_value(p: &Property, value: &str) -> P<()> {
    let right = match p.sort.as_str() {
        sort::OBJECT => return Err(t!("it is an object, and objects are not compared").into()),
        sort::BOOLEAN => ["True", "False"].contains(&value),
        sort::INTEGER => value.trim() == value && value.parse::<i64>().is_ok(),
        sort::DECIMAL => value.trim() == value && decimal(value).is_some(),
        _ => true,
    };
    if right { Ok(()) } else { Err(tf!("{} has to be {}", p.name, match p.sort.as_str() { sort::BOOLEAN => t!("True or False"), sort::INTEGER => t!("a whole number"), _ => t!("a number") })) }
}

/// Whether a value can be in one of these files: there are signs that no XML has.
pub fn can_be_kept(value: &str) -> bool {
    value.chars().all(|c| matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{fffd}' | '\u{10000}'..))
}

/// A new file, as TestComplete writes it.
pub fn written(kept: &Kept, mode: u32) -> String {
    fn yes(on: bool) -> &'static str {
        if on { "True" } else { "False" }
    }
    fn control(k: &Kept, tabs: &str, out: &mut String) {
        *out += &format!("{tabs}<child name=\"{}\" className=\"{}\" groupName=\"\" objectType=\"{}\" selected=\"{}\">\r\n", escape(&k.name), escape(&k.class), escape(&k.kind), yes(k.selected));
        if k.properties.is_empty() {
            *out += &format!("{tabs}\t<properties />\r\n");
        } else {
            *out += &format!("{tabs}\t<properties>\r\n");
            for p in &k.properties {
                let category = if p.category.is_empty() { String::new() } else { format!(" category=\"{}\"", escape(&p.category)) };
                let (value, binary) = value_as_written(&p.value);
                let binary = if binary { " isBinary=\"True\"" } else { "" };
                *out += &format!("{tabs}\t\t<property name=\"{}\"{category} type=\"{}\" kind=\"{}\" selected=\"{}\" basic=\"False\"{binary} value=\"{value}\"", escape(&p.name), escape(&p.sort), escape(&p.kind), yes(p.selected));
                *out += &if p.sort == sort::OBJECT { format!(">\r\n{tabs}\t\t\t<properties />\r\n{tabs}\t\t</property>\r\n") } else { " />\r\n".into() };
            }
            *out += &format!("{tabs}\t</properties>\r\n");
        }
        if k.children.is_empty() {
            *out += &format!("{tabs}\t<children />\r\n");
        } else {
            *out += &format!("{tabs}\t<children>\r\n");
            k.children.iter().for_each(|c| control(c, &format!("{tabs}\t\t"), out));
            *out += &format!("{tabs}\t</children>\r\n");
        }
        *out += &format!("{tabs}</child>\r\n");
    }
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root identifier=\"Stores.Objects\" version=\"2\" mode=\"{mode}\" name=\"\" className=\"\" groupName=\"\" objectType=\"0\" selected=\"True\">\r\n\t<properties />\r\n\t<children>\r\n");
    control(kept, "\t\t", &mut out);
    out + "\t</children>\r\n</Root>\r\n"
}

/// Something of a file: a control, by the positions that lead to it from the outer one, or one of its properties.
pub type Spot = (Vec<usize>, Option<usize>);

fn change(doc: &Doc, attribute: &str, new: &[(Spot, String)]) -> P<Vec<Edit>> {
    read(doc)?;
    within(doc, |root, lines| {
        let gone = || String::from(t!("that value is no longer there"));
        let inside = |n, i| child(n, "children").and_then(|c| elements(c).nth(i)).ok_or_else(gone);
        let mut out = Vec::new();
        for ((path, property), text) in new {
            let mut n = inside(root, 0)?;
            for i in path {
                n = inside(n, *i)?;
            }
            if let Some(i) = property {
                n = child(n, "properties").and_then(|p| elements(p).nth(*i)).ok_or_else(gone)?;
            }
            let a = n.attribute_node(attribute).ok_or_else(gone)?;
            let (written, binary) = if attribute == "value" { value_as_written(text) } else { (escape(text), false) };
            if attribute == "value" {
                match n.attribute_node(BINARY) {
                    None if binary => {
                        let at = a.range().start + lines.offset;
                        out.push(Edit { range: at..at, text: format!("{BINARY}=\"True\" ") });
                    }
                    Some(b) if (b.value() == "True") != binary => {
                        out.push(Edit { range: b.range_value().start + lines.offset..b.range_value().end + lines.offset, text: if binary { "True" } else { "False" }.into() });
                    }
                    _ => {}
                }
            }
            let range = a.range_value().start + lines.offset..a.range_value().end + lines.offset;
            // As it is in the file, whatever way it was written in.
            if if binary { doc.text()[range.clone()] != written } else { a.value() != text } {
                out.push(Edit { range, text: written });
            }
        }
        Ok(out)
    })
}

/// Whether a control, or one of its properties, is compared.
pub fn select(doc: &Doc, spot: Spot, on: bool) -> P<Vec<Edit>> {
    change(doc, "selected", &[(spot, if on { "True" } else { "False" }.into())])
}

/// What a property is going to have: its value and, when that is not of the type that it had, the type.
#[derive(Debug, Clone, PartialEq)]
pub struct Fresh {
    pub spot: Spot,
    pub value: String,
    pub sort: Option<String>,
}

impl Fresh {
    /// `sort` is the type of the value now. The one that was kept stays while the value can be of it: a whole number may be kept as a decimal.
    pub fn new(spot: Spot, p: &Property, value: String, sort: &str) -> Fresh {
        let sort = check_value(p, &value).is_err().then(|| sort.to_string());
        Fresh { spot, value, sort }
    }
}

/// The values that some properties have now, with their types.
pub fn renew(doc: &Doc, new: &[Fresh]) -> P<Vec<Edit>> {
    let mut out = set_values(doc, &new.iter().map(|n| (n.spot.clone(), n.value.clone())).collect::<Vec<_>>())?;
    out.extend(change(doc, "type", &new.iter().filter_map(|n| Some((n.spot.clone(), n.sort.clone()?))).collect::<Vec<_>>())?);
    Ok(out)
}

/// Other values for some properties. Their types stay.
pub fn set_values(doc: &Doc, new: &[(Spot, String)]) -> P<Vec<Edit>> {
    if new.iter().any(|n| n.0.1.is_none()) {
        return Err(t!("that value is no longer there").into());
    }
    change(doc, "value", new)
}

/// `WinFormsObject("save", "Save", 2)`: how it is looked for, and with what.
pub fn parts(name: &str) -> Option<(&str, Vec<String>)> {
    let (method, rest) = name.split_once('(')?;
    let mut rest = rest.strip_suffix(')')?;
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (one, left) = match rest.strip_prefix('"') {
            // The end is that of the text: it may have quotes inside.
            Some(t) => {
                let end = t.find("\", ").or_else(|| t.ends_with('"').then(|| t.len() - 1))?;
                (&t[..end], &t[end + 1..])
            }
            None => rest.split_at(rest.find(',').unwrap_or(rest.len())),
        };
        out.push(one.trim().to_string());
        rest = left.trim_start_matches(',').trim_start();
    }
    Some((method, out))
}

/// Which ones of some controls, by their names, are those that are kept: in the same order, and each one only once. Nothing for one that is not there.
pub fn pair(kept: &[Kept], names: &[String]) -> Vec<Option<usize>> {
    let mut used = vec![false; names.len()];
    // The first of several may say that it is, or not.
    let plain = |n: &str| parts(n).filter(|p| p.1.len() == 3 && p.1[2] == "1").map_or_else(|| n.to_string(), |_| n.strip_suffix(", 1)").map_or_else(|| n.to_string(), |s| format!("{s})")));
    let mut take = |i: Option<usize>| i.inspect(|i| used[*i] = true);
    let mut out: Vec<Option<usize>> = Vec::new();
    for k in kept {
        let found = (0..names.len()).find(|i| plain(&names[*i]) == plain(&k.name) && !out.contains(&Some(*i)));
        out.push(take(found));
    }
    for (k, found) in kept.iter().zip(&mut out).filter(|x| x.1.is_none()) {
        // One of .NET without a name is told by its class: TestComplete does not always write its text.
        let Some((method @ ("WinFormsObject" | "WPFObject"), args)) = parts(&k.name) else { continue };
        if args.len() < 2 {
            continue;
        }
        let number = args.get(2).and_then(|n| n.parse::<usize>().ok());
        let nth = number.unwrap_or(1).max(1) - 1;
        // Counted among all of them, also those that have been taken: otherwise it would be the one next to it.
        let all: Vec<usize> = (0..names.len()).filter(|i| parts(&names[*i]).is_some_and(|p| p.1.len() > 1 && p.1[0] == args[0])).collect();
        let text = |i: usize| parts(&names[i]).map_or(String::new(), |p| p.1[1].clone());
        // With its text, only the one whose text is not said now, when no other one could be meant.
        let silent = || all.iter().filter(|i| text(**i).is_empty()).collect::<Vec<_>>();
        let alike: Vec<usize> = all.iter().copied().filter(|i| text(*i) == args[1]).collect();
        *found = match method {
            // Those of WinForms say their number, that counts the hidden ones: another number is another control.
            "WinFormsObject" if number.is_some() => None,
            // What was kept without a number, when it was the only one that was seen.
            "WinFormsObject" if !alike.is_empty() => if let [one] = alike[..] { Some(one) } else { None },
            // What was kept before those of WPF said their place.
            "WPFObject" if number.is_none() && alike.iter().any(|i| !used[*i]) => alike.iter().copied().find(|i| !used[*i]),
            _ if args[1].is_empty() => all.get(nth).copied(),
            // In WPF, TestComplete counts those of the class, whatever they say.
            _ => match silent()[..] { [one] if nth == 0 => Some(*one), _ => number.and(all.get(nth)).copied().filter(|i| alike.contains(i)) },
        };
        *found = found.filter(|i| !used[*i]);
        if let Some(i) = *found {
            used[i] = true;
        }
    }
    out
}

/// What everything that is kept has in another one, as it is now, to put it instead. Something that is compared and is not there is an error.
pub fn renewed(kept: &Kept, now: &Kept) -> P<Vec<Fresh>> {
    fn look(k: &Kept, now: &Kept, at: &[usize], out: &mut Vec<Fresh>) -> P<()> {
        for (i, p) in k.properties.iter().enumerate().filter(|(_, p)| p.sort != sort::OBJECT) {
            match now.properties.iter().find(|n| n.name.eq_ignore_ascii_case(&p.name)) {
                Some(n) => out.push(Fresh::new((at.to_vec(), Some(i)), p, n.value.clone(), &n.sort)),
                None if k.selected && p.selected => return Err(tf!("{} does not have {} now", k.name, p.name)),
                None => {}
            }
        }
        let names: Vec<String> = now.children.iter().map(|c| c.name.clone()).collect();
        for (i, (c, found)) in k.children.iter().zip(pair(&k.children, &names)).enumerate() {
            match found {
                Some(n) => look(c, &now.children[n], &[at, &[i]].concat(), out)?,
                None if c.selected || c.compared() > 0 => return Err(tf!("{} is not there now", c.name)),
                None => {}
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    look(kept, now, &[], &mut out)?;
    Ok(out)
}

/// The objects that a script, or the code of a step, names.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Named {
    /// Where each one is in the text, and its name.
    pub used: Vec<(usize, String)>,
    /// Those that it makes with `Save` and `Add`. Without a name, it is one that is only known when it runs.
    pub made: Vec<Option<String>>,
}

/// `Objects.box.Check(…)`, `Objects.Items("box")` and `Objects.Save(…, "box")`, in the language that the file says.
pub fn named(path: &Path, text: &str) -> Named {
    let words = Words::of(path, text);
    let (all, word) = (&words.all, |i| words.word(i));
    let quoted = |i: usize| all.get(i).filter(|p| p.1 == Piece::Text).map(|_| word(i).trim_matches(['"', '\'', '`']).to_string());
    let members: Vec<&str> = crate::members::all_of("Objects").into_iter().map(|m| m.0).chain(["Load"]).collect();
    let mut out = Named::default();
    // One of the script that is called so is not that of TestComplete.
    if words.is_own("Objects") {
        return out;
    }
    for i in (0..all.len()).filter(|&i| words.is_name(i) && words.same(word(i), "Objects") && word(i + 1) == "." && (i == 0 || word(i - 1) != ".")) {
        let (at, name) = (all[i].0.start, word(i + 2));
        match name.to_ascii_lowercase().as_str() {
            "" => {}
            "items" | "storedobject" => if ["(", "["].contains(&word(i + 3)) && [")", "]"].contains(&word(i + 5)) {
                out.used.extend(quoted(i + 4).map(|n| (at, n)));
            },
            "save" | "add" => {
                // Its second value, and nothing when it is not a text by itself.
                let (mut depth, mut second) = (0, None);
                for j in i + 3..all.len() {
                    match word(j) {
                        "(" | "[" => depth += 1,
                        ")" | "]" if depth <= 1 => break,
                        ")" | "]" => depth -= 1,
                        "," if depth == 1 => {
                            second = quoted(j + 1).filter(|_| [",", ")"].contains(&word(j + 2)));
                            break;
                        }
                        _ => {}
                    }
                }
                out.made.push(second);
            }
            low if members.iter().any(|m| m.eq_ignore_ascii_case(low)) => {}
            _ => out.used.push((at, name.into())),
        }
    }
    out
}

/// Whether a name can be used: `Objects.Save` is the method, and never an object with that name.
pub fn check_name(name: &str) -> P<()> {
    if crate::members::all_of("Objects").iter().any(|m| m.0.eq_ignore_ascii_case(name)) || name.eq_ignore_ascii_case("Load") {
        return Err(tf!("{name} is what Objects does in the scripts: it has to be another name"; name = name));
    }
    Ok(())
}

/// Whether a name is missing: nothing when it is in the list or a script makes it, and `false` when a script makes some whose names are not known.
pub fn is_missing<'a>(name: &str, mut list: impl Iterator<Item = &'a str>, made: &[Option<String>]) -> Option<bool> {
    let there = list.any(|n| n.eq_ignore_ascii_case(name)) || made.iter().flatten().any(|n| n.eq_ignore_ascii_case(name));
    (!there).then(|| made.iter().all(Option::is_some))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One with its number is not taken for the one that is left when it is hidden or has gone.
    #[test]
    fn one_with_a_number_is_only_the_one_of_that_number() {
        let of = |kept: &[&str], names: &[&str]| pair(&kept.iter().map(|n| Kept { name: n.to_string(), ..Default::default() }).collect::<Vec<_>>(), &names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        let (first, second, alone) = (r#"WinFormsObject("Panel", "", 1)"#, r#"WinFormsObject("Panel", "", 2)"#, r#"WinFormsObject("Panel", "")"#);
        assert_eq!((of(&[first], &[second]), of(&[second], &[alone]), of(&[second], &[first])), (vec![None], vec![None], vec![None]));
        assert_eq!((of(&[first, second], &[second]), of(&[second, first], &[first, second])), (vec![None, Some(0)], vec![Some(1), Some(0)]));
        assert_eq!(of(&[r#"WinFormsObject("Panel", "", 1)"#], &[r#"WinFormsObject("Panel", "Search")"#]), [None]);
        // Without a number, it was the only one that was seen.
        assert_eq!((of(&[alone], &[second]), of(&[alone], &[second, r#"WinFormsObject("Panel", "", 3)"#]), of(&[alone], &[first, second])), (vec![Some(0)], vec![None], vec![Some(0)]));
        // Those of WPF, as TestComplete writes them: the number is the place among those of the class.
        let tabs = [r#"WPFObject("TabItem", "Lines")"#, r#"WPFObject("TabItem", "Notes")"#];
        assert_eq!(of(&[r#"WPFObject("TabItem", "Lines", 1)"#, r#"WPFObject("TabItem", "Notes", 2)"#], &tabs), [Some(0), Some(1)]);
        assert_eq!(of(&[r#"WPFObject("TabItem", "Notes", 3)"#], &tabs), [None]);
    }

    /// TestComplete calls the first of several with its number.
    #[test]
    fn the_first_of_several_is_found_with_its_number_or_without_it() {
        let one = |n: &str| Kept { name: n.into(), ..Default::default() };
        let names = [r#"WinFormsObject("Button", "Same", 1)"#, r#"WinFormsObject("Button", "Same", 2)"#].map(String::from);
        assert_eq!(pair(&[one(&names[1]), one(r#"WinFormsObject("Button", "Same")"#)], &names), [Some(1), Some(0)]);
        assert_eq!(pair(&[one(&names[0])], &[r#"WinFormsObject("Button", "Same")"#.into()]), [Some(0)]);
    }

    #[test]
    fn one_of_wpf_that_was_kept_without_its_number_is_found() {
        let one = |n: &str| Kept { name: n.into(), ..Default::default() };
        let names = [r#"WPFObject("TabItem", "Lines", 1)"#, r#"WPFObject("TabItem", "Notes", 2)"#].map(String::from);
        assert_eq!(pair(&[one(r#"WPFObject("TabItem", "Lines")"#), one(r#"WPFObject("TabItem", "Notes")"#)], &names), [Some(0), Some(1)]);
        assert_eq!(pair(&[one(r#"WPFObject("TabItem", "Other")"#)], &names), [None]);
    }

    #[test]
    fn numbers_as_they_are_written() {
        assert_eq!((decimal("2,5"), decimal(" -1.5 "), decimal("-inf"), decimal("inf"), decimal("4,65E-02"), decimal("x")), (Some(2.5), Some(-1.5), Some(f64::NEG_INFINITY), Some(f64::INFINITY), Some(0.0465), None));
        assert!(["NaN", "nan", "-nan(ind)"].iter().all(|t| decimal(t).is_some_and(f64::is_nan)));
    }

    /// The form of a file that TestComplete 15.86 wrote, with a made-up control.
    const BOX: &str = include_str!("../tests/fixture/Box.tcObject");

    fn doc(text: &str) -> Doc {
        let mut d = Doc::create(Path::new("Box.tcObject"));
        d.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap();
        d
    }

    #[test]
    fn a_stored_object_is_read_and_written_as_testcomplete_does() {
        let k = read(&doc(BOX)).unwrap();
        assert_eq!((k.name.as_str(), k.kind.as_str(), k.count(), k.compared()), ("WinFormsObject(\"amount\")", "1", 3, 11));
        let text = &k.at(&[1]).unwrap().properties[4];
        assert_eq!((text.name.as_str(), text.category.as_str(), text.sort.as_str(), text.kind.as_str(), text.value.as_str()), ("wText", "Extended", sort::TEXT, "3", "1"));
        assert_eq!(written(&k, STORED), BOX);
    }

    #[test]
    fn only_what_changes_is_touched() {
        let mut d = doc(BOX);
        let edits = set_values(&d, &[((vec![1], Some(4)), "a < b".into()), ((vec![], Some(0)), "True".into())]).unwrap();
        // The one that was already so is not written.
        assert_eq!(edits.len(), 1);
        d.apply(edits).unwrap();
        let line = "name=\"wText\" category=\"Extended\" type=\"2\" kind=\"3\" selected=\"True\" basic=\"False\" value=";
        assert_eq!(d.text(), BOX.replace(&format!("{line}\"1\""), &format!("{line}\"a &lt; b\"")));
        d.undo();
        let edits = select(&d, (vec![0], None), false).unwrap();
        d.apply(edits).unwrap();
        assert_eq!(d.text().matches("selected=\"False\"").count(), 1);
        let k = read(&d).unwrap();
        assert!(k.selected && !k.children[0].selected && k.children[1].selected);
        // What is not compared does not go to a new file.
        assert_eq!((k.chosen().unwrap().count(), k.chosen().unwrap().children[0].name.as_str()), (2, "WinFormsObject(\"UpDownEdit\", \"\")"));
        assert!(can_be_kept("a\r\n\tñ\u{1f600}") && !can_be_kept("a\0") && !can_be_kept("\u{1b}"));
        let (on, text) = (&k.properties[0], &k.children[1].properties[4]);
        assert!(check_value(on, "True").is_ok() && check_value(on, "yes").is_err() && check_value(text, "").is_ok());
        assert!(select(&d, (vec![7], None), true).is_err() && set_values(&d, &[((vec![], None), "x".into())]).is_err());
    }

    #[test]
    fn an_object_is_brought_up_to_date() {
        let kept = read(&doc(BOX)).unwrap();
        let mut now = kept.clone();
        now.children.reverse();
        now.children[0].name = "WinFormsObject(\"UpDownEdit\", \"7\")".into();
        now.children[0].properties[4].value = "7".into();
        // With more than what is kept, that does not enter.
        now.properties.push(Property { name: "Width".into(), ..Default::default() });
        let mut d = doc(BOX);
        let edits = renew(&d, &renewed(&kept, &now).unwrap()).unwrap();
        d.apply(edits).unwrap();
        assert_eq!(d.text(), BOX.replace("category=\"Extended\" type=\"2\" kind=\"3\" selected=\"True\" basic=\"False\" value=\"1\"", "category=\"Extended\" type=\"2\" kind=\"3\" selected=\"True\" basic=\"False\" value=\"7\""));
        now.children.remove(0);
        assert!(renewed(&kept, &now).unwrap_err().contains("UpDownEdit"));
        now.properties.remove(0);
        assert!(renewed(&kept, &now).unwrap_err().contains("Enabled"));
    }

    /// As TestComplete wrote the items of a list that unfolds, and the same edits as with any other value.
    #[test]
    fn a_value_of_several_lines_is_in_hexadecimal() {
        let line = |more: &str| format!("name=\"wText\" category=\"Extended\" type=\"2\" kind=\"3\" selected=\"True\" basic=\"False\" {more}");
        let hex = BOX.replace(&line("value=\"1\""), &line("isBinary=\"True\" value=\"450073000D000A00F100\""));
        let k = read(&doc(&hex)).unwrap();
        assert_eq!(k.children[1].properties[4].value, "Es\r\nñ");
        assert_eq!(written(&k, STORED), hex);
        let spot = || (vec![1], Some(4));
        let mut d = doc(BOX);
        let edits = set_values(&d, &[(spot(), "Es\r\nñ".into())]).unwrap();
        d.apply(edits).unwrap();
        assert_eq!(d.text(), hex);
        assert_eq!(set_values(&d, &[(spot(), "Es\r\nñ".into())]).unwrap(), []);
        let edits = set_values(&d, &[(spot(), "ab".into())]).unwrap();
        d.apply(edits).unwrap();
        assert_eq!(read(&d).unwrap().children[1].properties[4].value, "ab");
        assert!(read(&doc(&hex.replace("450073", "45007"))).is_err());
    }

    #[test]
    fn a_value_of_another_type_brings_its_type() {
        let mut now = read(&doc(BOX)).unwrap();
        (now.properties[0].sort, now.properties[0].value) = (sort::TEXT.into(), "half".into());
        let mut d = doc(BOX);
        let edits = renew(&d, &renewed(&read(&d).unwrap(), &now).unwrap()).unwrap();
        d.apply(edits).unwrap();
        assert_eq!(d.text(), BOX.replacen("type=\"3\" kind=\"0\" selected=\"True\" basic=\"False\" value=\"True\"", "type=\"2\" kind=\"0\" selected=\"True\" basic=\"False\" value=\"half\"", 1));
        // The same number in another way is still of its type.
        let p = Property { sort: sort::DECIMAL.into(), ..Default::default() };
        assert_eq!(Fresh::new((vec![], Some(0)), &p, "3".into(), sort::INTEGER).sort, None);
    }

    /// The number of one is counted among all those of its class, and not only among those that are left.
    #[test]
    fn one_is_not_taken_for_the_one_next_to_it() {
        let kept = |names: &[&str]| names.iter().map(|n| Kept { name: format!("WPFObject({n})"), ..Default::default() }).collect::<Vec<_>>();
        let names = |all: &[&str]| all.iter().map(|n| format!("WPFObject({n})")).collect::<Vec<_>>();
        let of = |k: &[&str], n: &[&str]| pair(&kept(k), &names(n));
        assert_eq!(of(&["\"L\", \"one\"", "\"L\", \"\", 2"], &["\"L\", \"one\"", "\"L\", \"two\"", "\"L\", \"three\""]), [Some(0), Some(1)]);
        assert_eq!(of(&["\"L\", \"two\"", "\"L\", \"\", 2"], &["\"L\", \"one\"", "\"L\", \"two\"", "\"L\", \"three\""]), [Some(1), None]);
    }

    #[test]
    fn the_objects_that_a_script_names_are_known() {
        let text = "// Objects.old.Check(1)\nObjects.box.Check(q); if (Objects.Contains('x')) Objects.Items(\"two\").Check(q);\nObjects.Save(f(1, 2), \"made\", 'a');\na.Objects.other; Objects.Count();";
        let n = named(Path::new("U.js"), text);
        assert_eq!(n.used.iter().map(|u| (crate::script::line_of(text, u.0), u.1.as_str())).collect::<Vec<_>>(), [(2, "box"), (2, "two")]);
        assert_eq!(n.made, [Some("made".into())]);
        // One of the script with that name, or in another case where it is another name.
        for (file, text) in [("U.js", "let objects = []; objects.push(1);"), ("U.py", "objects = []\nobjects.append(1)"), ("U.js", "for (const o of objects.all) o;"), ("U.sd", "procedure f(Objects); begin Objects.push(1); end;")] {
            assert_eq!(named(Path::new(file), text), Named::default(), "{text}");
        }
        // What is known not to be here.
        assert_eq!(crate::languages::absent(Path::new("U.js"), "Objects.Load(\"x\"); Objects.Save(q, \"y\"); Objects.box.Check(q);"), [(1, "Objects.Load".to_string())]);
        let n = named(Path::new("U.sd"), "begin objects.Box.Check(q); Objects.Save(q, 'a' + b); end;");
        assert_eq!((n.used[0].1.as_str(), n.made.as_slice()), ("Box", &[None][..]));
        let missing = |name: &str, made: &[Option<String>]| is_missing(name, ["Box"].into_iter(), made);
        assert_eq!((missing("box", &[]), missing("made", &[Some("Made".into())]), missing("x", &[]), missing("x", &[None])), (None, None, Some(true), Some(false)));
    }

    /// Another version or a form that is not known is never read as an object without anything.
    #[test]
    fn what_is_not_understood_is_an_error() {
        for (from, to) in [("version=\"2\"", "version=\"3\""), ("Stores.Objects", "Stores.Others"), ("<property name=\"Enabled\" type=\"3\"", "<property name=\"Enabled\""), ("selected=\"True\" basic", "selected=\"Maybe\" basic")] {
            assert!(read(&doc(&BOX.replacen(from, to, 1))).is_err(), "{from}");
        }
        assert!(read(&Doc::create(Path::new("Box.tcObject"))).is_err());
    }
}
