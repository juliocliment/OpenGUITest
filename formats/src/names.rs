//! Name mapping: from `Aliases.Program.FormA.btnOk` to how each object is recognised.
//!
//! The file has two trees: the real objects with their recognition properties, and the aliases,
//! which point to them and may skip levels. An object without an alias is still reachable by its
//! mapped name from the alias of its parent.

use crate::namemap::{component, criteria};
use roxmltree::Node;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct NameMap {
    pub nodes: Vec<MapNode>,
    roots: Vec<usize>,
    /// First level of the real names.
    real: Vec<usize>,
    /// The files with the pictures of the objects, by what the objects say of them.
    pictures: HashMap<String, PathBuf>,
}

#[derive(Default)]
pub struct MapNode {
    pub name: String,
    pub parent: Option<usize>,
    children: Vec<usize>,
    pub criteria: Vec<(String, String)>,
    /// For an alias, the real object.
    target: Option<usize>,
    /// Its picture, and what part of it is the object: left, top, right and bottom.
    picture: Option<(String, [i32; 4])>,
}

/// The type of a control of .NET: whole, and without its spaces.
pub const TYPES: [&str; 2] = ["ClrFullClassName", "ClrClassName"];

impl MapNode {
    pub fn get(&self, property: &str) -> Option<&str> {
        self.criteria.iter().find(|(k, _)| k == property).map(|(_, v)| v.as_str())
    }
    /// Component name given in Delphi, whatever the property used to map it.
    pub fn component(&self) -> Option<&str> {
        component(&self.criteria)
    }
    /// How a control is told from the others when it is seen through the accessibility of Windows: the property and its value. Those of
    /// WinForms and WPF have their own in TestComplete, with the name that the program gives them or, without it, their type.
    pub fn accessible(&self) -> Option<(&str, &str)> {
        const OWN: [&str; 3] = ["WinFormsControlName", "WPFControlName", "WPFControlText"];
        let own = OWN.iter().find_map(|p| Some((*p, self.get(p)?)));
        own.or_else(|| self.get("FrameworkId").and(self.get("ObjectIdentifier")).map(|v| ("ObjectIdentifier", v))).or_else(|| TYPES.iter().find_map(|p| Some((*p, self.get(p)?))))
    }
    /// Whether nothing but its type, in .NET, tells it.
    pub fn is_by_type(&self) -> bool {
        self.accessible().is_some_and(|a| TYPES.contains(&a.0))
    }
    /// The same object, recognised by something else.
    pub fn told_by(&self, criteria: Vec<(String, String)>) -> MapNode {
        MapNode { name: self.name.clone(), parent: self.parent, children: self.children.clone(), criteria, target: self.target, picture: self.picture.clone() }
    }
    /// An object of a program of Java, with JavaFX, Swing, AWT or SWT: a window or something in it.
    pub fn is_java(&self) -> bool {
        self.criteria.iter().any(|(k, _)| ["JavaFX", "AWTComponent"].iter().any(|own| k.starts_with(own)) || ["JavaFullClassName", "JavaClassName"].contains(&k.as_str()))
    }
    /// A control that its window draws, given by its class. Those with `FrameworkId` are of the
    /// accessibility of Windows, as in its file dialogs.
    pub fn is_drawn_control(&self) -> bool {
        self.get("WndClass").is_none() && self.get("FrameworkId").is_none() && self.get("ClassName").is_some() && self.component().is_some()
    }
}

impl NameMap {
    pub fn load(root: Node) -> Result<NameMap, String> {
        let find = |t: &str| root.children().find(|n| n.has_tag_name(t));
        let (mut map, mut keys) = (NameMap::default(), HashMap::new());
        map.real = map.add(find("Nodes").ok_or(t!("map without nodes"))?, None, &mut keys, false);
        map.roots = map.add(find("LogicalNodes").ok_or(t!("map without aliases"))?, None, &mut keys, true);
        Ok(map)
    }

    fn add(&mut self, n: Node, parent: Option<usize>, keys: &mut HashMap<String, usize>, alias: bool) -> Vec<usize> {
        let mut out = Vec::new();
        for c in n.children().filter(|c| c.is_element() && !c.has_tag_name("Properties")) {
            if !c.has_tag_name("Child") {
                out.extend(self.add(c, parent, keys, alias));
                continue;
            }
            let id = self.nodes.len();
            let key = c.attribute(if alias { "Owner" } else { "Key" }).unwrap_or("").to_uppercase();
            let criteria = criteria(c);
            let target = if alias { keys.get(&key).copied() } else { None };
            if !alias {
                keys.insert(key, id);
            }
            let picture = c.children().find(|i| i.has_tag_name("Image")).and_then(|i| {
                let side = |a: &str| i.attribute(a)?.parse().ok();
                Some((i.attribute("FileName")?.to_string(), [side("Left")?, side("Top")?, side("Right")?, side("Bottom")?]))
            });
            self.nodes.push(MapNode { picture, name: c.attribute("Name").unwrap_or("").into(), parent, children: vec![], criteria, target });
            let children = self.add(c, Some(id), keys, alias);
            self.nodes[id].children = children;
            out.push(id);
        }
        out
    }

    /// Finds the pictures that are kept next to the map. `Images.NMimg` says which file is each one; many maps no longer have them.
    pub fn with_pictures(mut self, map: &Path) -> NameMap {
        let folder = map.with_file_name("Images");
        let list = std::fs::read_to_string(folder.join("Images.NMimg")).unwrap_or_default();
        if let Ok(doc) = roxmltree::Document::parse(list.trim_start_matches('\u{feff}')) {
            self.pictures = doc.descendants().filter(|n| n.has_tag_name("Image")).filter_map(|n| Some((n.attribute("Checksum")?.to_string(), folder.join(n.attribute("File")?)))).collect();
        }
        self
    }

    /// The file with the picture of an object, and the part of it that is the object.
    pub fn picture(&self, node: usize) -> Option<(&Path, [i32; 4])> {
        let (key, part) = self.nodes[node].picture.as_ref()?;
        Some((self.pictures.get(key)?, *part))
    }

    /// `Sys`, what is above all the real names: `NameMapping.Sys`.
    pub fn real(&self, name: &str) -> Option<usize> {
        self.real.iter().copied().find(|&i| self.nodes[i].name.eq_ignore_ascii_case(name))
    }

    pub fn child(&self, parent: Option<usize>, name: &str) -> Option<usize> {
        let named = |list: &[usize]| list.iter().copied().find(|&i| self.nodes[i].name.eq_ignore_ascii_case(name));
        let Some(p) = parent else { return named(&self.roots) };
        named(&self.nodes[p].children).or_else(|| self.nodes[p].target.and_then(|t| named(&self.nodes[t].children)))
    }

    /// Real objects from the process down to the node.
    pub fn chain(&self, node: usize) -> Vec<&MapNode> {
        self.path(node).into_iter().map(|i| &self.nodes[i]).collect()
    }

    /// The same, by their position in `nodes`.
    pub fn path(&self, node: usize) -> Vec<usize> {
        let mut at = Some(self.nodes[node].target.unwrap_or(node));
        let mut out = Vec::new();
        while let Some(i) = at {
            out.push(i);
            at = self.nodes[i].parent;
        }
        out.reverse();
        // "Sys" is above the processes.
        let process = out.iter().position(|i| self.nodes[*i].get("ProcessName").is_some()).unwrap_or(0);
        out.split_off(process)
    }

    /// The process of that name, if the map has it.
    pub fn process(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.get("ProcessName").is_some_and(|p| p.eq_ignore_ascii_case(name)))
    }

    /// How a script names one of the real objects right below `Sys`: by its alias, when it has one.
    pub fn written(&self, node: usize) -> String {
        match self.roots.iter().find(|r| self.nodes[**r].target == Some(node)) {
            Some(r) => format!("Aliases.{}", self.nodes[*r].name),
            None => format!("NameMapping.Sys.{}", self.nodes[node].name),
        }
    }

    /// Names of the processes it has.
    pub fn processes(&self) -> impl Iterator<Item = &str> {
        self.nodes.iter().filter_map(|n| n.get("ProcessName"))
    }

    pub fn is_process(&self, node: usize) -> bool {
        self.nodes[self.nodes[node].target.unwrap_or(node)].get("ProcessName").is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_object_has_its_picture() {
        let folder = std::env::temp_dir().join(format!("openguitest-names-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("Images")).unwrap();
        std::fs::write(folder.join("Images/Images.NMimg"), "\u{feff}<Root>\r\n\t<Images>\r\n\t\t<Image File=\"12.png\" Checksum=\"-7\" />\r\n\t</Images>\r\n</Root>").unwrap();
        let text = r#"<Root><Nodes><Children><Child Name="A" Key="{1}"><Image FileName="-7" Left="1" Top="2" Right="30" Bottom="40" /><Properties /></Child>
            <Child Name="B" Key="{2}"><Image FileName="8" Left="1" Top="2" Right="30" Bottom="40" /><Properties /></Child></Children></Nodes><LogicalNodes /></Root>"#;
        let map = NameMap::load(roxmltree::Document::parse(text).unwrap().root_element()).unwrap().with_pictures(&folder.join("Map.tcNM"));
        assert_eq!(map.picture(0), Some((&*folder.join("Images").join("12.png"), [1, 2, 30, 40])));
        // The file is no longer in the list.
        assert_eq!(map.picture(1), None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_control_of_net_is_told_by_its_type_when_nothing_else_does() {
        let of = |all: &[(&str, &str)]| MapNode { criteria: all.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() }.accessible().map(|(k, v)| format!("{k} {v}"));
        assert_eq!(of(&[("ClrClassName", "List"), ("ClrFullClassName", "Shop.List")]).as_deref(), Some("ClrFullClassName Shop.List"));
        assert_eq!(of(&[("ClrClassName", "Button"), ("WPFControlText", "Save")]).as_deref(), Some("WPFControlText Save"));
        assert_eq!((of(&[("WndClass", "Edit")]), of(&[("ClrClassName", "List")]).as_deref()), (None, Some("ClrClassName List")));
    }

    const MAP: &str = r#"<Root><Nodes Name="NameMapping"><Children><Child Name="Sys" Key="{0}"><Properties><Property Name="Name"><Value Value="Sys"/></Property></Properties>
        <Children><Child Name="Program" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="Program"/></Property></Properties>
        <Children><Child Name="FormA" Key="{2}"><Properties><Property Name="ObjectIdentifier"><Value Value="FormA"/></Property></Properties>
        <Children><Child Name="Panel" Key="{3}"><Children><Child Name="btn" Key="{4}"/></Children></Child><Child Name="Grid" Key="{5}"/></Children></Child></Children></Child></Children></Child></Children></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="Program" Owner="{1}"><Child Name="FormA" Owner="{2}"><Child Name="Guardar" Owner="{4}"/></Child></Child></LogicalNodes></Root>"#;

    #[test]
    fn aliases_skip_levels_and_fall_back_to_mapped_names() {
        let doc = roxmltree::Document::parse(MAP).unwrap();
        let m = NameMap::load(doc.root_element()).unwrap();
        let program = m.child(None, "program").unwrap();
        let form = m.child(Some(program), "FormA").unwrap();
        let names = |n: usize| m.chain(n).iter().map(|n| n.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(m.child(Some(form), "Guardar").unwrap()), ["Program", "FormA", "Panel", "btn"]);
        // Mapped, but without an alias.
        assert_eq!(names(m.child(Some(form), "Grid").unwrap()), ["Program", "FormA", "Grid"]);
        assert!(m.child(Some(form), "btn").is_none());
        assert!(m.is_process(program) && !m.is_process(form));
    }
}
