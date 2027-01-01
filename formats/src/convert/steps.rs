//! The keyword tests of TestComplete 7 and 8, that were also `<Nodes>`: the same as now with the names in small letters, and the lists numbered.

use super::*;

/// What a parameter with a value of its own said, and is not said now.
const LITERAL: &str = "{EFBF9355-5127-43E4-B03E-D06E65C8181F}";
/// Comparing a picture of `Regions`, and how it is called now.
const PICTURE: [&str; 2] = ["{6ECD3595-FDE1-4A02-9ACF-D3E3633EF21A}", "{B7781ED9-0368-470A-85A9-576521A74403}"];
/// Where the pictures of the steps are, and the beginning that each one had, with three bytes of anything, and has.
const PICTURES: &str = "{800193e8-4656-48c9-a7dc-10ff396c56a4}";
const HEADS: [&str; 2] = ["617162696E", "61717A6970000000"];

/// What the data of a step says, in its order.
const DATA: [(&str, &str); 13] = [
    ("Description", "description"), ("DescriptionEdited", "descriptionedited"), ("Action", "action"), ("InvokeKind", "invokekind"), ("Initialized", "initialized"), ("MenuType", "menutype"), ("PreferredMenu", "preferredmenu"),
    ("TestedApp", "testedapp"), ("IsAllTestedApps", "isalltestedapps"), ("TestName", "testname"), ("Unit", "unit"), ("MessageType", "messagetype"), ("LangId", "langid"),
];

/// A whole test. One with something that is not known is not converted: its steps would do another thing, and nobody would see it.
pub(super) fn test(root: Old, id: &mut dyn FnMut() -> String) -> P<El> {
    root.node("settings").iter().for_each(|s| s.read(&["settingsversion"]));
    let t = root.node("testdata").ok_or_else(|| t!("it does not have what the old files have").to_string())?;
    let mut inside = vec![];
    if let Some(pictures) = t.node("data").and_then(|d| d.node("extenders")).and_then(|e| e.node(PICTURES)) {
        let mut all: Vec<(String, String)> = pictures.numbered("bitmap", "").iter().map(|b| (b.text("name"), b.raw("bitmap").and_then(|p| p.attribute("value")).unwrap_or("").to_string())).collect();
        all.sort_by_key(|b| in_order(&b.0));
        let all = all.into_iter().map(|(name, data)| {
            let data = data.strip_prefix(HEADS[0]).and_then(|d| d.get(6..)).map_or(data.clone(), |d| format!("{}{d}", HEADS[1]));
            el("Bitmap", &[("Name", &name), ("Data", &data)], vec![])
        }).collect();
        inside.push(el("Data", &[], vec![el("Extenders", &[], vec![el("NodeBitmaps", &[], all)])]));
    }
    inside.extend(steps(t));
    let key = t.prop("key").unwrap_or_else(&mut *id);
    let mut parts = vec![el("TestData", &[("Description", &t.text("description")), ("Key", &key), ("Type", &t.text("type"))], inside)];
    let v = variables(root);
    if let Some(key) = v.get("key").map(String::from).filter(|_| !v.children.is_empty()) {
        parts.push(el("Variables", &[("Version", "4"), ("Key", &key)], v.children.into_iter().flat_map(|d| d.children).collect()));
    }
    parts.push(el("Parameters", &[("Key", &root.node("parameters").and_then(|p| p.prop("key")).unwrap_or_else(id))], vec![]));
    let made = el("Root", &[("signature", &root.text("signature")), ("version", "15.0")], parts);
    let mut lost = vec![];
    root.lost("", &mut lost);
    lost.dedup();
    if lost.is_empty() { Ok(made) } else { Err(tf!("it has something that is not known: {}", lost.iter().take(3).cloned().collect::<Vec<_>>().join(", "))) }
}

/// Those inside of another one, or of the test. Without any, nothing is written.
fn steps(of: Old) -> Option<El> {
    let list = of.node("children")?;
    list.read(&["childcount"]);
    let all: Vec<El> = list.numbered("child", "").into_iter().map(step).collect();
    (!all.is_empty()).then(|| el("Children", &[], all))
}

fn step(s: Old) -> El {
    let kind = s.text("type");
    let kind = if kind == PICTURE[0] { PICTURE[1] } else { &kind };
    let mut inside = vec![];
    if let Some(d) = s.node("data") {
        let data = said(d, el("Data", &[], vec![]), &DATA);
        let mut parts = vec![];
        if let Some(p) = d.node("parameters") {
            let list = said(p, el("Parameters", &[], vec![]), &[("LangId", "langid")]);
            let all: Vec<El> = p.numbered("parameter", "").into_iter().map(|p| operand(p, "Parameter")).collect();
            if !all.is_empty() || !list.attributes.is_empty() {
                parts.push(El { children: all, ..list });
            }
        }
        parts.extend(d.node("objectsyntax").map(|o| said(o, el("ObjectSyntax", &[], vec![]), &[("LangId", "langid"), ("Code", "code")])));
        // A condition.
        parts.extend(d.node("root").map(|r| {
            let sides = [("left", "Left"), ("right", "Right")].into_iter().filter_map(|(old, new)| Some(operand(r.node(old)?, new))).collect();
            El { children: sides, ..said(r, el("Root", &[], vec![]), &[("Type", "type"), ("Operator", "operator")]) }
        }));
        inside.push(El { children: parts, ..data });
    }
    inside.extend(steps(s));
    el("Operation", &[("Type", kind)], inside)
}

/// What it says of a list of names, without the texts that are empty.
fn said(n: Old, e: El, names: &[(&str, &str)]) -> El {
    names.iter().fold(e, |e, (new, old)| match n.prop(old) {
        Some(v) if !v.is_empty() => e.with(*new, v),
        _ => e,
    })
}

/// A parameter, or a side of a condition. Its value may be an empty text.
fn operand(p: Old, tag: &str) -> El {
    let e = said(p, el(tag, &[], vec![]), &[("Name", "name"), ("DefVarType", "defvartype"), ("DefValueType", "defvaluetype")]);
    let whole = |e: El, new: &str, old: &str| match p.prop(old) {
        Some(v) => e.with(new, v),
        None => e,
    };
    let e = whole(e, "DefValueValue", "defvaluevalue");
    let e = match p.prop("paramtype") {
        Some(t) if t != LITERAL => e.with("ParamType", t),
        _ => e,
    };
    let e = said(p, e, &[("VarType", "vartype"), ("ValueType", "valuetype")]);
    whole(whole(e, "ValueValue", "valuevalue"), "Expression", "expression")
}
