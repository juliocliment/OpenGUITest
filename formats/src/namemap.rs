//! Name mapping (`.tcNM`): the names a test can write and how each object is recognised.
//!
//! The file has two trees: the real objects with their recognition properties, and the aliases, which
//! point to them and may skip levels.

use crate::xml::{self, Doc};
use roxmltree::Node;
use std::collections::HashMap;
use std::path::Path;

/// An alias and the object it stands for.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    /// `Aliases.APP.Form.Button`
    pub alias: String,
    pub depth: usize,
    pub has_children: bool,
    /// Recognition properties of the real object.
    pub criteria: Vec<(String, String)>,
    /// Delphi names from the program down to the object, those that are known, and their classes.
    components: Vec<String>,
    classes: Vec<String>,
    /// In the programs that are not of Delphi, the properties of each one from its window down to the object.
    path: Vec<Vec<(String, String)>>,
}

#[derive(Debug, Clone, Default)]
pub struct Map {
    /// In the order of the file, each one before the ones inside it.
    pub objects: Vec<Object>,
    /// By the Delphi name of the object, in lower case.
    by_component: HashMap<String, Vec<usize>>,
    /// The aliases, in lower case.
    known: std::collections::HashSet<String>,
    /// Name of the process of each program, by its alias in lower case.
    processes: HashMap<String, String>,
}

struct Real {
    criteria: Vec<(String, String)>,
    components: Vec<String>,
    classes: Vec<String>,
    path: Vec<Vec<(String, String)>>,
}

fn child<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(tag))
}

pub fn criteria(n: Node) -> Vec<(String, String)> {
    let list = child(n, "Properties").into_iter().flat_map(|p| p.children()).filter(|p| p.has_tag_name("Property"));
    list.filter_map(|p| {
        let v = child(p, "Value")?;
        let raw = v.attribute("Value").unwrap_or("");
        // 7: text encoded because of its characters.
        let text = if v.attribute("Type") == Some("7") { xml::decode_hex(raw) } else { None };
        Some((p.attribute("Name")?.into(), text.unwrap_or_else(|| raw.into())))
    }).collect()
}

/// How TestComplete identifies a control that is seen through the accessibility of Windows: its text with each run of signs turned into
/// one `_` (`Disco local (C:)` is `Disco_local_C_`).
pub fn identifier(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() { out.push(c) } else if !out.ends_with('_') { out.push('_') }
    }
    out
}

/// Name given in Delphi, whatever the property used to map the object.
pub fn component(criteria: &[(String, String)]) -> Option<&str> {
    ["NativeDelphiObject.Name", "ObjectIdentifier"].iter().find_map(|k| criteria.iter().find(|(n, _)| n == k)).map(|(_, v)| v.as_str())
}

impl Object {
    /// What contains it in the program and itself, as class and name, from its window. Nothing when some of it is not known.
    pub fn controls(&self) -> Option<Vec<(String, String)>> {
        let all: Vec<_> = self.classes.iter().cloned().zip(self.components.iter().cloned()).collect();
        (!all.is_empty() && all.iter().all(|(c, n)| !c.is_empty() && !n.is_empty()) && component(&self.criteria) == all.last().map(|a| a.1.as_str())).then_some(all)
    }
}

/// Names of the map that a text uses, `Aliases.APP.Form.Button`, each one once.
pub fn names_in(text: &str) -> Vec<String> {
    let low = text.to_ascii_lowercase();
    let mut out: Vec<String> = Vec::new();
    for (i, _) in low.match_indices("aliases.") {
        // Not the end of another name.
        if text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            continue;
        }
        let end = text[i..].find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).map_or(text.len(), |n| i + n);
        let name = text[i..end].trim_end_matches('.');
        if name.len() > 8 && !out.iter().any(|o| o.eq_ignore_ascii_case(name)) {
            out.push(name.into());
        }
    }
    out
}

impl Map {
    pub fn load(path: &Path) -> Result<Map, String> {
        Ok(Map::read(&Doc::open(path)?))
    }

    /// The same, with what has not been saved yet.
    pub fn read(doc: &Doc) -> Map {
        doc.read(|root, _| {
            fn reals(n: Node, at: &[String], above: &[String], path: &[Vec<(String, String)>], out: &mut HashMap<String, Real>) {
                for c in child(n, "Children").into_iter().flat_map(|c| c.children()).filter(|c| c.has_tag_name("Child")) {
                    let criteria = criteria(c);
                    let mut components = at.to_vec();
                    let mut classes = above.to_vec();
                    if let Some(name) = component(&criteria) {
                        components.push(name.into());
                        let class = criteria.iter().find(|(k, _)| k == "ClassName" || k == "NativeDelphiObject.ClassName").map(|(_, v)| v.clone());
                        classes.push(class.unwrap_or_default());
                    }
                    let mut path = path.to_vec();
                    if criteria.iter().any(|(k, _)| ["JavaFX", "AWTComponent", "WinFormsControl", "WPFControl"].iter().any(|own| k.starts_with(own)) || ["JavaFullClassName", "JavaClassName", "WndClass", "FrameworkId"].contains(&k.as_str())) {
                        path.push(criteria.clone());
                    }
                    reals(c, &components, &classes, &path, out);
                    out.insert(c.attribute("Key").unwrap_or("").to_uppercase(), Real { criteria, components, classes, path });
                }
            }
            fn aliases(n: Node, at: &str, depth: usize, reals: &HashMap<String, Real>, out: &mut Vec<Object>) {
                for c in n.children().filter(|c| c.has_tag_name("Child")) {
                    let alias = format!("{at}.{}", c.attribute("Name").unwrap_or(""));
                    let real = c.attribute("Owner").and_then(|k| reals.get(&k.to_uppercase()));
                    out.push(Object {
                        alias: alias.clone(), depth, has_children: child(c, "Child").is_some(),
                        criteria: real.map(|r| r.criteria.clone()).unwrap_or_default(), components: real.map(|r| r.components.clone()).unwrap_or_default(), classes: real.map(|r| r.classes.clone()).unwrap_or_default(),
                        path: real.map(|r| r.path.clone()).unwrap_or_default(),
                    });
                    aliases(c, &alias, depth + 1, reals, out);
                }
            }
            let (mut all, mut map) = (HashMap::new(), Map::default());
            if let Some(n) = child(root, "Nodes") {
                reals(n, &[], &[], &[], &mut all);
            }
            if let Some(n) = child(root, "LogicalNodes") {
                aliases(n, "Aliases", 0, &all, &mut map.objects);
            }
            map.known = map.objects.iter().map(|o| o.alias.to_lowercase()).collect();
            let process = |o: &Object| Some((o.alias.to_lowercase(), o.criteria.iter().find(|(k, _)| k == "ProcessName")?.1.clone()));
            map.processes = map.objects.iter().filter(|o| o.depth == 0).filter_map(process).collect();
            for (i, o) in map.objects.iter().enumerate() {
                if let Some(c) = component(&o.criteria) {
                    map.by_component.entry(c.to_lowercase()).or_default().push(i);
                }
            }
            map
        })
    }

    pub fn has(&self, alias: &str) -> bool {
        self.known.contains(&alias.to_lowercase())
    }

    /// The object that a code begins with: of `Aliases.APP.Form.Button.Caption`, the button.
    pub fn longest(&self, code: &str) -> Option<&Object> {
        let mut at = code;
        while !self.has(at) {
            at = &at[..at.rfind('.')?];
        }
        self.objects.iter().find(|o| o.alias.eq_ignore_ascii_case(at))
    }

    /// Alias of a control, from the Delphi names of its containers and its own, the outermost first.
    /// Containers without a name, or that the map skips, do not matter.
    pub fn alias_of(&self, names: &[&str]) -> Option<&str> {
        self.alias_in(None, names)
    }

    /// Name of the process of the program that an alias is of.
    pub fn process_of(&self, alias: &str) -> Option<&str> {
        let root = alias.match_indices('.').nth(1).map_or(alias, |(i, _)| &alias[..i]);
        self.processes.get(&root.to_lowercase()).map(String::as_str)
    }

    /// The alias of a control of a program, given with those that contain it.
    pub fn alias_for(&self, program: Option<&str>, chain: &[crate::mapping::Control]) -> Option<&str> {
        if chain.last().is_some_and(|c| crate::mapping::is_java(&[], c).is_some()) {
            let same = |o: &&Object| o.path.len() == chain.len() && o.path.iter().zip(chain).all(|(known, c)| crate::mapping::is_java(known, c) == Some(true));
            return self.objects.iter().find(same).map(|o| o.alias.as_str());
        }
        // The map may leave out some of those that contain it. The one that says more of them goes first.
        let known = |o: &&Object| {
            let mut above = chain[..chain.len().saturating_sub(1)].iter();
            o.path.split_last().zip(chain.last()).is_some_and(|((own, rest), c)| *own == o.criteria && crate::mapping::is_known(own, c) && rest.iter().all(|k| above.any(|c| crate::mapping::is_known(k, c))))
        };
        if !chain.is_empty() && let Some(o) = self.objects.iter().filter(known).filter(|o| self.is_of(o, program)).max_by_key(|o| o.path.len()) {
            return Some(&o.alias);
        }
        self.alias_in(program, &chain.iter().map(|c| c.name.as_str()).collect::<Vec<_>>())
    }

    fn is_of(&self, o: &Object, program: Option<&str>) -> bool {
        let plain = |n: &str| n.to_lowercase().trim_end_matches(".exe").to_string();
        program.is_none_or(|p| self.process_of(&o.alias).is_none_or(|q| plain(p) == plain(q)))
    }

    /// The same, of a control of that program: two of them may have a window with the same name.
    pub fn alias_in(&self, program: Option<&str>, names: &[&str]) -> Option<&str> {
        let same = |o: &&Object| self.is_of(o, program);
        let (own, above) = names.split_last()?;
        let fits = |o: &&Object| {
            let mut above = above.iter();
            // Each container of the map, in order, has to be one of those of the control.
            o.components[..o.components.len() - 1].iter().all(|c| above.any(|n| n.eq_ignore_ascii_case(c)))
        };
        let list = self.by_component.get(&own.to_lowercase())?;
        list.iter().map(|i| &self.objects[*i]).filter(fits).filter(same).max_by_key(|o| o.components.len()).map(|o| o.alias.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = include_str!("../tests/fixture/Map.tcNM");

    #[test]
    fn a_control_finds_its_alias() {
        let file = std::env::temp_dir().join(format!("openguitest-map-{}.tcNM", std::process::id()));
        std::fs::write(&file, MAP).unwrap();
        let m = Map::load(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(m.objects.iter().map(|o| (o.alias.as_str(), o.depth)).collect::<Vec<_>>(),
            [("Aliases.APP", 0), ("Aliases.APP.FormA", 1), ("Aliases.APP.FormA.Accept", 2), ("Aliases.APP.FormB", 1), ("Aliases.APP.FormB.btn", 2)]);
        assert_eq!(m.alias_of(&["FormA", "Panel1", "btnOk"]), Some("Aliases.APP.FormA.Accept"));
        assert_eq!(m.alias_of(&["FormB", "Unnamed", "BTNOK"]), Some("Aliases.APP.FormB.btn"));
        assert_eq!(m.alias_of(&["FormC", "btnOk"]), None);
        assert_eq!(m.alias_of(&["FormA"]), Some("Aliases.APP.FormA"));
    }
}
