//! The maps of names until TestComplete 11: the objects had numbers in place of the values of their properties, that were apart, in a `Storage`. The later ones have them inside.
//! They are made as those of TestComplete 15, with the same information.
//!
//! TestComplete 15.86 leaves these maps as they are when it converts a suite, so there is nothing to compare the result with, and it is said.

use super::*;

/// An object of the program, or a name for one.
struct Item {
    name: String,
    /// Its own or, in the names, that of its object.
    key: String,
    far: bool,
    properties: Vec<(String, String)>,
    inside: Vec<Item>,
}

struct Map {
    storage: String,
    /// What each number is worth, and its type.
    values: HashMap<String, (String, String)>,
    key: String,
    objects: Vec<Item>,
    names: Vec<Item>,
}

/// One in `<Nodes>`, of TestComplete 7 or 8.
pub(super) fn oldest(root: Old, _: &mut dyn FnMut() -> String) -> P<El> {
    fn objects(list: Option<Old>) -> Vec<Item> {
        list.map_or(vec![], |l| l.nodes().inspect(Old::take).collect()).into_iter().map(|o| Item {
            name: o.text("name"), key: o.name().to_uppercase(), far: false,
            properties: o.node("properties").map_or(vec![], |p| p.numbered("property", "")).iter().map(|p| (p.text("name"), p.text("cookie"))).collect(),
            inside: objects(o.node("children")),
        }).collect()
    }
    fn names(of: Old) -> Vec<Item> {
        of.nodes().inspect(Old::take).map(|n| Item { name: n.text("name"), key: n.text("owner"), far: false, properties: vec![], inside: names(n) }).collect()
    }
    let wrong = || t!("it does not have what the old files have").to_string();
    root.node("settings").iter().for_each(|s| s.read(&["settingsversion"]));
    let d = root.node("data").ok_or_else(wrong)?;
    d.read(&["cookie", "version", "name"]);
    let (storages, logical) = (d.node("storages").ok_or_else(wrong)?, d.node("logical nodes").ok_or_else(wrong)?);
    storages.read(&["current"]);
    let all = storages.numbered("child", "");
    let [storage] = all[..] else { return Err(several()) };
    let mut values = HashMap::new();
    for p in storage.numbered("property", "") {
        if p.text("property type") != "0" || !p.text("local variable").is_empty() {
            return Err(variable());
        }
        values.insert(p.text("cookie"), (p.text("value"), p.text("type")));
    }
    let map = Map { storage: storage.text("name"), values, key: logical.text("owner"), objects: objects(d.node("children")), names: names(logical) };
    logical.read(&["name"]);
    written(map, &root.text("signature"))
}

/// One of TestComplete 9 to 11: version 4, already in `<Root>`, with the lists numbered. Nothing, when it is of a later one.
pub(super) fn numbered(text: &str) -> P<Option<Made>> {
    let xml = Document::parse(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    shallow(&xml)?;
    let root = xml.root_element();
    if root.attribute("NameMappingVersion") != Some("4") {
        return Ok(None);
    }
    let child = |n: Node, tag: &str| n.children().find(|c| c.has_tag_name(tag)).and_then(|c| xml.get_node(c.id()));
    fn list<'a>(n: Node<'a, 'a>, tag: &str) -> Vec<Node<'a, 'a>> {
        n.children().filter(|c| c.tag_name().name().strip_prefix(tag).is_some_and(|n| n.parse::<usize>().is_ok())).collect()
    }
    fn part<'a>(n: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
        n.children().find(|c| c.has_tag_name(tag))
    }
    fn of(n: Node, a: &str) -> String {
        n.attribute(a).unwrap_or("").into()
    }
    fn objects<'a>(n: Node<'a, 'a>, lost: &mut Vec<String>) -> Vec<Item> {
        part(n, "Children").map_or(vec![], |c| list(c, "Child")).into_iter().map(|o| {
            lost.extend(o.attributes().filter(|a| !["Name", "Key", "ExtendedFind"].contains(&a.name())).map(|a| format!("Nodes/*/{}", a.name())));
            lost.extend(o.children().filter(|c| c.is_element() && !["Properties", "Children"].contains(&c.tag_name().name())).map(|c| format!("Nodes/*/{}", c.tag_name().name())));
            Item {
                name: of(o, "Name"), key: of(o, "Key"), far: o.attribute("ExtendedFind") == Some("True"),
                properties: part(o, "Properties").map_or(vec![], |p| list(p, "Property")).into_iter().map(|p| (of(p, "Name"), of(p, "Cookie"))).collect(),
                inside: objects(o, lost),
            }
        }).collect()
    }
    fn names<'a>(n: Node<'a, 'a>, lost: &mut Vec<String>) -> Vec<Item> {
        lost.extend(n.attributes().filter(|a| !["Name", "Owner"].contains(&a.name())).map(|a| format!("LogicalNodes/*/{}", a.name())));
        list(n, "Child").into_iter().map(|c| Item { name: of(c, "Name"), key: of(c, "Owner"), far: false, properties: vec![], inside: names(c, lost) }).collect()
    }
    let wrong = || t!("it does not have what the old files have").to_string();
    let (nodes, logical, storages) = (child(root, "Nodes").ok_or_else(wrong)?, child(root, "LogicalNodes").ok_or_else(wrong)?, child(root, "Storages").ok_or_else(wrong)?);
    let [storage] = list(storages, "Child")[..] else { return Err(several()) };
    let mut values = HashMap::new();
    for p in list(storage, "Property") {
        if p.attribute("PropertyType") != Some("0") {
            return Err(variable());
        }
        values.insert(of(p, "Cookie"), (of(p, "Value"), of(p, "Type")));
    }
    let mut lost = vec![];
    let map = Map { storage: of(storage, "Name"), values, key: of(nodes, "Key"), objects: objects(nodes, &mut lost), names: names(logical, &mut lost) };
    if child(root, "TypeInfo").is_some_and(|t| t.has_children()) {
        lost.push("TypeInfo".into());
    }
    Ok(Some(Made { text: written(map, &of(root, "Signature"))?.whole(), lost, unproven: true }))
}

fn several() -> String {
    t!("it has several configurations, and only the maps with one are converted").into()
}

fn variable() -> String {
    t!("it has properties whose value is a variable, and how they are written now is not known").into()
}

fn written(m: Map, signature: &str) -> P<El> {
    fn objects(all: &[Item], values: &HashMap<String, (String, String)>) -> P<Vec<El>> {
        all.iter().map(|o| {
            let e = el("Child", &[("Name", &o.name), ("Key", &o.key)], vec![]);
            let mut e = if o.far { e.with("ExtendedFind", "True") } else { e };
            let properties = o.properties.iter().map(|(name, number)| {
                let (value, kind) = values.get(number).ok_or_else(|| tf!("the property {} of {} does not have a value", name, o.name))?;
                let value = match &**kind {
                    // A text with several lines goes in hexadecimal.
                    "5" if value.contains(['\n', '\r', '\t']) => el("Value", &[("Value", &crate::xml::encode_hex(value)), ("Type", "7")], vec![]),
                    "5" => el("Value", &[("Value", value)], vec![]),
                    "0" | "6" | "7" => el("Value", &[("Value", value), ("Type", kind)], vec![]),
                    _ => return Err(tf!("the property {} of {} has a value of a type that is not known: {}", name, o.name, kind)),
                };
                Ok(el("Property", &[("Name", name)], vec![value]))
            }).collect::<P<Vec<El>>>()?;
            let inside = objects(&o.inside, values)?;
            e.children.extend((!properties.is_empty()).then(|| el("Properties", &[], properties)));
            e.children.extend((!inside.is_empty()).then(|| el("Children", &[], inside)));
            Ok(e)
        }).collect()
    }
    fn names(all: &[Item]) -> Vec<El> {
        all.iter().map(|n| el("Child", &[("Name", &n.name), ("Owner", &n.key)], names(&n.inside))).collect()
    }
    let all = objects(&m.objects, &m.values)?;
    Ok(el("Root", &[("Signature", signature), ("NameMappingVersion", "7"), ("SaveImages", "0")], vec![
        el("Storages", &[("Current", "0")], vec![el("Child", &[("Name", &m.storage)], vec![])]),
        el("Nodes", &[("Name", "NameMapping"), ("Key", &m.key)], if all.is_empty() { vec![] } else { vec![el("Children", &[], all)] }),
        el("LogicalNodes", &[("Name", "Aliases"), ("Owner", &m.key)], names(&m.names)),
    ]))
}
