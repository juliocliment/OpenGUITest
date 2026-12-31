//! Self-healing: a control of the map that is not found because the program has changed. The one that looks most like it is used for the rest of the run, and
//! the log says it. As TestComplete does, it is looked for only next to where it was, and among those of its class and its kind. TestComplete chooses with the
//! picture that the map keeps. Here the texts by which it was recognised go first, and the picture decides when they do not. In doubt, nothing is chosen: the step fails, as without it.

use super::*;
use openguitest_formats::namemap::identifier;
use std::collections::HashMap;

/// What tells the class or the kind: it has to be the same.
const KINDS: [&str; 12] = ["ClassName", "WndClass", "ClrClassName", "ClrFullClassName", "JavaClassName", "JavaFullClassName", "FrameworkId", "ControlType", "LocalizedControlType", "ObjectType", "ObjectGroupIndex", "RowIndex"];
/// How it is at some moment, or where it goes among its equals: it neither helps nor prevents.
const LOOSE: [&str; 8] = ["Visible", "VisibleOnScreen", "Enabled", "Index", "ObjectIndex", "ChildCount", "AWTComponentIndex", "JavaFXObjectIndex"];
/// How alike it has to be at least, when its class is known and when it is not.
const ALIKE: (f64, f64) = (0.5, 0.75);
/// How much more alike than the next one.
const AHEAD: f64 = 0.15;

/// The nodes of the map that are recognised in another way, only during this run.
pub type Healed = HashMap<usize, Rc<MapNode>>;

/// The chain of the map with those that have changed, when there is any.
pub(super) fn chain<'a>(rt: &'a Runtime, healed: &'a Healed, at: &[usize]) -> Option<Vec<&'a MapNode>> {
    at.iter().any(|i| healed.contains_key(i)).then(|| at.iter().map(|i| healed.get(i).map_or(&rt.project.map.nodes[*i], |n| &**n)).collect())
}

/// Called when the wait for a control of the map is over. The one that takes its place, if there is one that is clearly it.
pub(super) fn instead(rt: &Runtime, alias: &Alias) -> Res<Option<Place>> {
    if !rt.config.settings.heal || !rt.agent.borrow().as_ref().is_some_and(Agent::alive) {
        return Ok(None);
    }
    // When the program does not answer, nobody knows what is there.
    if !not_seen(rt).is_empty() {
        return Ok(None);
    }
    let at = rt.project.map.path(alias.0);
    // The program itself is not one of its controls.
    let Some((&own, above)) = at.split_last().filter(|(_, above)| !above.is_empty()) else { return Ok(None) };
    let map = &rt.project.map;
    // What contains it has to be there: otherwise it is not the control that has changed, but the window that has not been opened.
    let from = match above.len() {
        1 => None,
        _ => match Alias::real(rt, *above.last().unwrap()).find(rt)? {
            Some(p) => Some(p),
            None => return Ok(None),
        },
    };
    let missing = &map.nodes[own];
    let mut best: Vec<(f64, Place, Vec<(String, String)>)> = Vec::new();
    for p in below(rt, from)? {
        if !describe(rt, p).is_ok_and(|s| s.visible) {
            continue;
        }
        let has = |property: &str| says(rt, p, property);
        // One that the map knows by another name is that other one.
        if map.nodes.iter().enumerate().any(|(i, n)| i != own && n.parent == missing.parent && !n.criteria.is_empty() && is_it(n, &has)) {
            continue;
        }
        // And so is one that has already taken the place of another.
        if rt.healed.borrow().iter().any(|(i, n)| *i != own && n.parent == missing.parent && is_it(n, &has)) {
            continue;
        }
        if let Some(points) = likeness(missing, &has) {
            best.push((points, p, missing.criteria.iter().map(|(k, v)| (k.clone(), has(k).filter(|h| !matches_pattern(v, h)).unwrap_or_else(|| v.clone()))).collect()));
        }
    }
    let known = missing.criteria.iter().any(|(k, _)| KINDS.contains(&k.as_str()));
    let by_text = clearly(&best.iter().map(|b| b.0).collect::<Vec<_>>(), if known { ALIKE.0 } else { ALIKE.1 });
    let Some(i) = by_text.or_else(|| by_picture(rt, own, &best.iter().map(|b| b.1).collect::<Vec<_>>())) else { return Ok(None) };
    let (_, place, criteria) = &best[i];
    rt.healed.borrow_mut().insert(own, Rc::new(missing.told_by(criteria.clone())));
    // By what it says now it has to be found again, and be the same one.
    let found = alias.find(rt)?;
    let where_is = |p: Place| describe(rt, p).ok().map(|s| (s.window.0 as isize, s.x, s.y, s.width, s.height));
    if found.is_none_or(|f| where_is(f).is_none() || where_is(f) != where_is(*place)) {
        rt.healed.borrow_mut().remove(&own);
        return Ok(None);
    }
    let healed = openguitest_formats::healed::Healed { path: at.iter().map(|i| map.nodes[*i].name.clone()).collect(), wanted: missing.criteria.clone(), has: criteria.clone() };
    rt.note(Level::Warning, format!("Object '{}' was replaced with a similar object", missing.name),
        format!("{} does not exist as the name mapping says, and the control that is most like it is used until the run ends. The name mapping has not changed.\n{}", alias.describe(), healed.said()));
    Ok(found)
}

/// The one that has enough points and goes ahead of all the others.
fn clearly(points: &[f64], least: f64) -> Option<usize> {
    let (i, most) = points.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|m| m.1 >= least)?;
    points.iter().enumerate().all(|(j, p)| j == i || most - p >= AHEAD).then_some(i)
}

/// The only one that looks like the picture that the map has.
fn by_picture(rt: &Runtime, own: usize, all: &[Place]) -> Option<usize> {
    let (file, [left, top, right, bottom]) = rt.project.map.picture(own)?;
    let before = crate::screen::load(file).ok()?.part(left, top, usize::try_from(right - left).ok()?, usize::try_from(bottom - top).ok()?)?;
    let pid = rt.agent.borrow().as_ref().map_or(0, |a| a.pid);
    let now = crate::screen::capture(pid)?;
    let points: Vec<f64> = all.iter().map(|p| describe(rt, *p).ok().and_then(|s| now.part([s.x, s.y, s.width, s.height])).and_then(|p| crate::alike::likeness(&before, &p)).unwrap_or(0.0)).collect();
    clearly(&points, f64::MIN_POSITIVE)
}

/// What a control has in a property of the map.
fn says(rt: &Runtime, p: Place, property: &str) -> Option<String> {
    match p {
        Place::Seen(n) => seen::says(rt, n, property),
        Place::Java(n) => fx::says(rt, n, property),
        Place::Window(h) => match property {
            "WndClass" => Some(window_class(hwnd(h))),
            "WndCaption" => Some(window_text(hwnd(h))),
            _ => None,
        },
        Place::Delphi(o) => match property {
            "WndClass" | "WndCaption" => describe(rt, p).ok().map(|s| if property == "WndClass" { window_class(s.window) } else { window_text(s.window) }),
            _ => ask(rt, vec![s("describe"), Val::Obj(o)]).ok()?.list().get(match property { "ClassName" => 0, "NativeDelphiObject.Name" | "ObjectIdentifier" => 1, _ => return None }).map(|v| v.str().to_string()),
        },
    }
}

/// Whether it is the one of that node of the map.
fn is_it(n: &MapNode, has: &dyn Fn(&str) -> Option<String>) -> bool {
    n.criteria.iter().filter(|(k, _)| !LOOSE.contains(&k.as_str())).all(|(k, v)| has(k).is_some_and(|h| matches_pattern(v, &h) || matches_pattern(v, &identifier(&h))))
}

/// From 0 to 1, or nothing when it is of another class.
fn likeness(n: &MapNode, has: &dyn Fn(&str) -> Option<String>) -> Option<f64> {
    let (mut sum, mut texts) = (0.0, 0);
    for (property, wanted) in &n.criteria {
        let is = has(property);
        if KINDS.contains(&property.as_str()) {
            // "0" is what the map has when there was none.
            if wanted != "0" && !wanted.is_empty() && !is.is_some_and(|is| matches_pattern(wanted, &is)) {
                return None;
            }
        } else if !LOOSE.contains(&property.as_str()) {
            texts += 1;
            sum += is.map_or(0.0, |is| if matches_pattern(wanted, &is) || matches_pattern(wanted, &identifier(&is)) { 1.0 } else { alike(wanted, &is) });
        }
    }
    // With nothing but its class, any other one would do: only its picture can tell.
    Some(if texts > 0 { sum / f64::from(texts) } else { 0.0 })
}

/// The words of a name, without those that only say what it is: `btnSaveAll`, `save_all` and `Save all...` are the same.
fn words(text: &str) -> Vec<String> {
    const PLAIN: [&str; 33] = ["btn", "button", "bt", "txt", "text", "textbox", "edt", "edit", "lbl", "label", "cmb", "cbo", "cb", "combo", "combobox", "box", "chk", "check", "checkbox", "rb", "rad", "radio", "lst", "list", "grd", "grid", "pnl", "panel", "tab", "frm",
        "form", "img", "image"];
    let mut out: Vec<String> = Vec::new();
    let mut before = ' ';
    for c in text.chars() {
        let same = c.is_alphabetic() && before.is_alphabetic() && !(c.is_uppercase() && before.is_lowercase()) || c.is_numeric() && before.is_numeric();
        if c.is_alphanumeric() {
            if same { out.last_mut().unwrap().extend(c.to_lowercase()) } else { out.push(c.to_lowercase().collect()) }
        }
        before = c;
    }
    let own: Vec<String> = out.iter().filter(|w| !PLAIN.contains(&w.as_str())).cloned().collect();
    if own.is_empty() { out } else { own }
}

/// How alike two names are. The same words are the same name, whatever their order. Otherwise they need as many words, each one with the beginning of its own: `Connect` and
/// `Disconnect`, or `Delete` and `DeleteAll`, share most of their letters and do the opposite, or much more.
fn alike(a: &str, b: &str) -> f64 {
    fn shared<T: PartialEq>(a: &[T], mut b: Vec<T>) -> f64 {
        let all = a.len() + b.len();
        let same = a.iter().filter(|x| b.iter().position(|y| y == *x).map(|i| b.swap_remove(i)).is_some()).count();
        if all == 0 { 0.0 } else { 2.0 * same as f64 / all as f64 }
    }
    let (a, b) = (words(&a.replace(['*', '?'], " ")), words(b));
    let pairs = |w: &[String]| w.iter().flat_map(|w| w.chars().collect::<Vec<_>>().windows(2).map(|p| (p[0], p[1])).collect::<Vec<_>>()).collect::<Vec<_>>();
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if shared(&a, b.clone()) == 1.0 {
        return 1.0;
    }
    // `Name1` and `Name2` are two, and not one that has changed.
    let begins = |a: &str, b: &str| if a.starts_with(char::is_numeric) { a == b } else { a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count() >= a.chars().count().min(b.chars().count()).min(3) };
    if a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| begins(a, b)) { Some(shared(&pairs(&a), pairs(&b))).filter(|p| *p >= ALIKE.1).unwrap_or(0.0) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_are_the_same_control() {
        for (a, b) in [("btnSave", "saveButton"), ("customerName", "customer_name"), ("Customer", "Customers"), ("*Total*", "TotalLabel")] {
            assert!(alike(a, b) >= ALIKE.0, "{a} {b}: {}", alike(a, b));
        }
        for (a, b) in [("btnSave", "btnCancel"), ("btnSave", "btnDelete"), ("Name1", "Name2"), ("Yes", "No"), ("Ok", ""), ("City", "Card"), ("Connect", "Disconnect"), ("btnRestore", "btnRestart"), ("Reset", "Resend"), ("Previous", "Preview"), ("Lock", "Unlock"), ("Enable", "Disable"), ("btnDelete", "btnDeleteAll"), ("btnSaveAs", "saveButton"), ("Save", "Save order")] {
            assert!(alike(a, b) < ALIKE.0, "{a} {b}: {}", alike(a, b));
        }
    }

    #[test]
    fn only_those_of_its_class() {
        let node = |list: &[(&str, &str)]| MapNode::default().told_by(list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        let of = |list: &'static [(&'static str, &'static str)]| move |p: &str| list.iter().find(|(k, _)| *k == p).map(|(_, v)| v.to_string());
        let save = node(&[("ClassName", "TButton"), ("ObjectIdentifier", "btnSave"), ("Index", "1")]);
        assert_eq!(likeness(&save, &of(&[("ClassName", "TButton"), ("ObjectIdentifier", "btnSave")])), Some(1.0));
        assert_eq!(likeness(&save, &of(&[("ClassName", "TEdit"), ("ObjectIdentifier", "btnSave")])), None);
        // The place among its equals says nothing: another one is there when it has gone.
        let first = node(&[("JavaFullClassName", "JButton"), ("AWTComponentAccessibleName", "Save"), ("AWTComponentIndex", "0")]);
        assert_eq!(likeness(&first, &of(&[("JavaFullClassName", "JButton"), ("AWTComponentAccessibleName", "Cancel"), ("AWTComponentIndex", "0")])), Some(0.0));
        assert_eq!(likeness(&node(&[("ClassName", "TButton"), ("Index", "2")]), &of(&[("ClassName", "TButton")])), Some(0.0));
        assert_eq!((clearly(&[0.4, 0.9, 0.7], 0.5), clearly(&[0.8, 0.9], 0.5), clearly(&[0.4], 0.5), clearly(&[], 0.5)), (Some(1), None, None, None));
        assert!(is_it(&save, &of(&[("ClassName", "TButton"), ("ObjectIdentifier", "btnSave")])) && !is_it(&save, &of(&[("ClassName", "TButton"), ("ObjectIdentifier", "x")])));
    }
}
