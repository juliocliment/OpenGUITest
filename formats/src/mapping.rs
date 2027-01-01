//! Adding controls to a name mapping, as TestComplete does by itself when a test uses one that it does not know: each
//! control by its class and its Delphi name, inside those that contain it, and an alias for each one.

use crate::edit::{Lines, child, elements, indented, read};
use crate::namemap::{component, criteria, identifier};
use crate::xml::{Doc, Edit, encode_hex, escape};
use roxmltree::Node;
use std::collections::{HashMap, HashSet};

type P<T> = Result<T, String>;

/// A control as the program says it.
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// In Delphi, its class. In other programs, how it is recognised: `Window:Notepad`, with its title as the name, or
    /// `UIA:WPF/TextBox/edit` (framework, class and kind, and `/window` when it has its own), with its identifier as the name.
    /// Both may end in how TestComplete knows it in .NET: `|WinForms:save` and `|WPF:save`, the name that the program gives it, or `|WPFText:Save`, its text.
    /// In JavaFX, `JavaFX:javafx.scene.control.Button/2/twin/save`: class, position among those of its class, whether another one by its side has
    /// the same text (or nothing), and its id, with its text as the name. In Swing and AWT the same, with `Swing:`, and in SWT with `SWT:`, without an id and with the text and the position of its window.
    pub class: String,
    /// Name in Delphi; a container may have none.
    pub name: String,
}

/// What has to change for a control to be in the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Mapped {
    /// `Aliases.APP.Form.Button`
    pub alias: String,
    /// Names of the controls that are added, the outermost first. None when it was already there.
    pub added: Vec<String>,
    pub edits: Vec<Edit>,
}

fn children<'a, 'b>(n: Node<'a, 'b>) -> impl Iterator<Item = Node<'a, 'b>> {
    child(n, "Children").into_iter().flat_map(elements).filter(|c| c.has_tag_name("Child"))
}

impl Control {
    fn is_delphi(&self) -> bool {
        ![WINDOW, ACCESSIBLE, JAVAFX, SWING, SWT].iter().any(|k| self.class.starts_with(k))
    }

    /// Whether there is no way to say it. In Java there always is.
    fn nameless(&self) -> bool {
        self.name.is_empty() && self.java().is_none() && self.net().is_none()
    }

    /// What it is without what is only of .NET.
    pub fn plain_class(&self) -> &str {
        NET.iter().find_map(|k| self.class.split_once(k)).map_or(&self.class, |c| c.0)
    }

    /// How it is known in .NET: `|WinForms:`, `|WPF:` or `|WPFText:`, and the name or the text.
    fn net(&self) -> Option<(&'static str, &str)> {
        NET.iter().find_map(|k| Some((*k, self.class.split_once(k)?.1)))
    }

    /// How a control with a name in .NET is reached from the one that contains it: `WinFormsObject('save')`.
    pub fn in_net(&self) -> Option<String> {
        let (kind, name) = self.net()?;
        let method = match kind { FORMS => "WinFormsObject", WPF => "WPFObject", _ => return None };
        Some(format!("{method}('{name}')"))
    }

    fn is_wpf(&self) -> bool {
        self.class.starts_with("UIA:WPF/")
    }

    /// A page of a tab of WPF. TestComplete has what is seen in it next to it, and not inside.
    fn is_page(&self) -> bool {
        self.class.starts_with("UIA:WPF/TabItem/")
    }

    /// A control of a program of Java.
    fn java(&self) -> Option<Java<'_>> {
        let (kind, words, rest) = [(JAVAFX, &OF_JAVAFX), (SWING, &OF_SWING), (SWT, &OF_SWT)].iter().find_map(|(k, w)| Some((*k, *w, self.class.strip_prefix(k)?)))?;
        let mut parts = rest.splitn(4, '/');
        let mut part = || parts.next().unwrap_or("");
        Some(Java { kind, words, class: part(), index: part(), twin: part() == "twin", id: part() })
    }

    /// How a control of Java is reached from the one that contains it: `JavaFXObject('save')`, `SwingObject('save')`, `SWTObject('Button', 'Save')`.
    pub fn in_java(&self) -> Option<String> {
        let Java { kind, class, index, twin, id, .. } = self.java()?;
        let method = if kind == SWT { "SWTObject" } else { java_method(kind == SWING, class) };
        Some(if id.is_empty() {
            format!("{method}('{}', '{}'{})", class.rsplit('.').next().unwrap_or(class), self.name.replace('\n', "\\n"), if twin || kind == SWING { format!(", {index}") } else { String::new() })
        } else {
            format!("{method}('{id}')")
        })
    }

    /// The properties by which TestComplete recognises it, in its order.
    fn properties(&self) -> Vec<(&'static str, String)> {
        match self.net() {
            Some((FORMS, name)) => vec![("WinFormsControlName", name.into())],
            Some((WPF, name)) => vec![("WPFControlName", name.into())],
            Some((_, text)) => vec![("ClrClassName", self.plain_class().split('/').nth(1).unwrap_or("").into()), ("WPFControlText", text.into())],
            None => self.of_windows(),
        }
    }

    /// The same, by what any program says to Windows.
    fn of_windows(&self) -> Vec<(&'static str, String)> {
        if let Some(class) = self.plain_class().strip_prefix(WINDOW) {
            let mut out = vec![("WndClass", class.to_string())];
            out.extend((!self.name.is_empty()).then(|| ("WndCaption", self.name.clone())));
            return out;
        }
        if let Some(Java { words: [name, text, position], class, index, twin, id, .. }) = self.java() {
            if !id.is_empty() {
                return vec![(name, id.into())];
            }
            let mut out = vec![("JavaFullClassName", class.into()), (text, self.name.clone())];
            out.extend(twin.then(|| (*position, index.to_string())));
            return out;
        }
        let Some(how) = self.plain_class().strip_prefix(ACCESSIBLE) else { return vec![("ClassName", self.class.clone()), ("ObjectIdentifier", self.name.clone())] };
        let mut parts = how.split('/').map(str::to_string);
        let mut part = || parts.next().unwrap_or_default();
        let mut out = vec![("FrameworkId", part()), ("ClassName", part()), ("LocalizedControlType", part())];
        // The first one is what says that it is seen in this way, also when the program does not tell it.
        out.retain(|p| p.0 == "FrameworkId" || !p.1.is_empty());
        out.push(("ObjectIdentifier", self.name.clone()));
        if part() == "window" {
            out.push(("ObjectGroupIndex", "1".into()));
        }
        out
    }

    /// The name that it is given in the map, before looking at whether it is free.
    fn usual_name(&self) -> String {
        if let Some(Java { kind, words, class, id, .. }) = self.java() {
            if !id.is_empty() {
                return if *words == OF_SWING { identifier(id) } else { id.into() };
            }
            // `JButton` is `Button`, without its text.
            if kind != JAVAFX {
                let class = class.rsplit(['.', '$']).next().unwrap_or(class);
                let plain = class.strip_prefix('J').filter(|c| c.starts_with(|c: char| c.is_ascii_uppercase())).unwrap_or(class);
                return if plain.is_empty() || plain.starts_with(|c: char| c.is_ascii_digit()) { "Object".into() } else { plain.into() };
            }
            // `buttonEscribeTuNMeroDeCliente`: its class and the words of its text, up to 32 letters.
            let class = class.rsplit('.').next().unwrap_or(class);
            let small = |t: &str, f: fn(&char) -> char| t.chars().take(1).map(|c| f(&c)).chain(t.chars().skip(1)).collect::<String>();
            let words = self.name.split(|c: char| !c.is_ascii_alphanumeric()).map(|w| small(w, char::to_ascii_uppercase)).collect::<String>();
            return (small(class, char::to_ascii_lowercase) + &words).chars().take(32).collect();
        }
        match self.net() {
            Some((FORMS | WPF, name)) => return identifier(name),
            // A menu, that has no text: by its class.
            Some(_) if self.name.is_empty() => return self.plain_class().split('/').nth(1).unwrap_or("").into(),
            _ => {}
        }
        match self.plain_class().strip_prefix(WINDOW) {
            Some(class) => format!("{}{}", if class == "#32770" { "dlg" } else { "wnd" }, identifier(&self.name).trim_matches('_')),
            None => self.name.clone(),
        }
    }
}

const WINDOW: &str = "Window:";
const ACCESSIBLE: &str = "UIA:";
const JAVAFX: &str = "JavaFX:";
const SWING: &str = "Swing:";
const SWT: &str = "SWT:";
/// By which properties each one is known: its name, its text and its position.
const OF_JAVAFX: [&str; 3] = ["JavaFXObjectName", "JavaFXObjectText", "JavaFXObjectIndex"];
const OF_SWING: [&str; 3] = ["AWTComponentName", "AWTComponentAccessibleName", "AWTComponentIndex"];
const OF_SWT: [&str; 3] = ["", "WndCaption", "Index"];

struct Java<'a> {
    kind: &'static str,
    words: &'static [&'static str; 3],
    class: &'a str,
    index: &'a str,
    /// Whether there is another one like it.
    twin: bool,
    id: &'a str,
}

/// How TestComplete reaches a control of a program of Java. With Swing, those of AWT are told apart by their class.
pub fn java_method(swing: bool, class: &str) -> &'static str {
    match class {
        _ if !swing => "JavaFXObject",
        "javax.swing.CellRendererPane" => "AWTObject",
        c if c.starts_with("java.awt.") => "AWTObject",
        _ => "SwingObject",
    }
}
const FORMS: &str = "|WinForms:";
const WPF: &str = "|WPF:";
const WPF_TEXT: &str = "|WPFText:";
const NET: [&str; 3] = [FORMS, WPF, WPF_TEXT];

/// Whether a text is what the map says, where `*` is anything.
fn fits(pattern: &str, text: &str) -> bool {
    let (pattern, text) = (pattern.to_lowercase(), text.to_lowercase());
    let mut parts = pattern.split('*');
    let Some(mut rest) = text.strip_prefix(parts.next().unwrap_or("")) else { return false };
    let more: Vec<&str> = parts.collect();
    let Some((last, middle)) = more.split_last() else { return rest.is_empty() };
    for m in middle {
        match rest.find(m) {
            Some(i) => rest = &rest[i + m.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// Whether these properties of a map are those of a control of Java. Nothing when it is not of Java.
pub(crate) fn is_java(known: &[(String, String)], c: &Control) -> Option<bool> {
    let Java { words: [name, text, position], class, index, id, .. } = c.java()?;
    // The map may tell it by its text although it has an id, or the other way.
    let own = |k: &str| Some(match k { "JavaFullClassName" => class, "JavaClassName" => class.rsplit('.').next()?, _ if k == *name => id, _ if k == *text => &c.name, _ if k == *position => index, _ => return None });
    Some(known.iter().any(|p| own(&p.0).is_some()) && known.iter().all(|(k, v)| own(k).is_none_or(|has| fits(v, has))))
}

fn is(n: Node, c: &Control) -> bool {
    is_known(&criteria(n), c)
}

/// Whether these properties of a map are those of a control.
pub(crate) fn is_known(known: &[(String, String)], c: &Control) -> bool {
    if let Some(it) = is_java(known, c) {
        return it;
    }
    if !c.is_delphi() {
        // The index says little. The kind does: a tab and its page have the same text.
        let has = |k: &str| known.iter().find(|p| p.0 == k).map(|p| p.1.as_str());
        if ["WinFormsControlName", "WPFControlName", "WPFControlText"].iter().any(|k| has(k).is_some()) {
            return c.net().is_some() && c.properties().iter().all(|(k, v)| has(k).map_or(*k == "ClrClassName", |w| fits(w, v)));
        }
        let own = if c.class.starts_with(WINDOW) { "WndClass" } else { "FrameworkId" };
        return has(own).is_some() && c.of_windows().iter().filter(|p| p.0 != "ObjectGroupIndex").all(|(k, v)| has(k).is_none_or(|w| fits(w, v)));
    }
    let class = known.iter().find(|(k, _)| k == "ClassName").is_none_or(|(_, v)| v.eq_ignore_ascii_case(&c.class));
    class && component(known).is_some_and(|n| n.eq_ignore_ascii_case(&c.name))
}

/// A name that can be written in the code, and that none of these has.
fn free(name: &str, taken: &[String]) -> String {
    let mut base: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if base.starts_with(|c: char| c.is_ascii_digit()) {
        base.insert(0, '_');
    }
    let has = |n: &str| taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if has(&base) { (2..).map(|i| format!("{base}{i}")).find(|n| !has(n)).unwrap() } else { base }
}

/// Where a new element goes in a list: in its place when the list is sorted, and at the end when it is not.
fn place(lines: &Lines, list: Node, name: &str) -> usize {
    let all: Vec<_> = elements(list).filter(|c| c.has_tag_name("Child")).collect();
    let low = |n: &Node| n.attribute("Name").unwrap_or("").to_lowercase();
    if all.is_sorted_by_key(low) {
        if let Some(next) = all.iter().find(|n| low(n) > name.to_lowercase()) {
            return lines.of(*next).start;
        }
    }
    lines.closing(list)
}

/// The controls of the program, one inside another.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    pub control: Control,
    pub children: Vec<Tree>,
}

/// The controls as TestComplete puts them in the maps: those without a window of their own (labels, images, flat buttons) are
/// not in what contains them, but directly in the form.
pub fn arranged(mut windows: Vec<Tree>, windowed: &dyn Fn(&Control) -> bool) -> Vec<Tree> {
    fn pull(list: &mut Vec<Tree>, windowed: &dyn Fn(&Control) -> bool, out: &mut Vec<Tree>) {
        for t in std::mem::take(list) {
            if windowed(&t.control) { list.push(t) } else { out.push(t) }
        }
        list.iter_mut().for_each(|t| pull(&mut t.children, windowed, out));
    }
    for w in &mut windows {
        let mut loose = Vec::new();
        w.children.iter_mut().for_each(|t| pull(&mut t.children, windowed, &mut loose));
        w.children.extend(loose);
    }
    windows
}

#[derive(Debug, Clone, PartialEq)]
pub enum News {
    New,
    /// The map says that it was of this class.
    Class(String),
}

/// A control for which the map is not up to date.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Its place in the tree.
    pub path: Vec<usize>,
    pub alias: String,
    pub news: News,
}

/// A control that the map does not have, with those that enter inside it.
struct Fresh {
    name: String,
    key: String,
    control: Control,
    /// It is not directly inside the one above.
    deeper: bool,
    children: Vec<Fresh>,
}

/// A control with its place, and whether some of its containers have been left out for not having a name.
type Kid<'t> = (Vec<usize>, &'t Tree, bool);

/// The named controls inside another one: those without a name give their place to what they have.
fn kids<'t>(list: &'t [Tree], at: &[usize], skipped: bool) -> Vec<Kid<'t>> {
    let mut out = Vec::new();
    for (i, t) in list.iter().enumerate() {
        let path = [at, &[i]].concat();
        if t.control.nameless() {
            out.extend(kids(&t.children, &path, true));
        } else {
            out.push((path.clone(), t, skipped));
            if t.control.is_page() {
                out.extend(kids(&t.children, &path, true));
            }
        }
    }
    out
}

/// The same, inside one of them.
fn within<'t>(t: &'t Tree, at: &[usize], skipped: bool) -> Vec<Kid<'t>> {
    if t.control.is_page() { vec![] } else { kids(&t.children, at, skipped) }
}

struct Work<'a, 'b, 't> {
    lines: &'t Lines<'t>,
    aliases: HashMap<String, Node<'a, 'b>>,
    /// Only these ones enter, with what contains them.
    only: Option<&'t dyn Fn(&[usize]) -> bool>,
    /// The objects that contain the ones being compared, from the program down, with the controls directly inside each one.
    around: Vec<(Node<'a, 'b>, Vec<Control>)>,
    /// The one that has to have an alias at the end, and which one it is.
    target: Option<(Vec<usize>, String)>,
    id: &'t mut dyn FnMut() -> String,
    entries: Vec<Entry>,
    edits: Vec<Edit>,
    /// What enters in each object and in each alias.
    objects: Vec<(Node<'a, 'b>, Vec<Fresh>)>,
    named: Vec<(Node<'a, 'b>, Vec<(String, String)>)>,
}

fn push<'a, 'b, T>(list: &mut Vec<(Node<'a, 'b>, Vec<T>)>, n: Node<'a, 'b>, what: T) {
    match list.iter_mut().find(|x| x.0 == n) {
        Some(x) => x.1.push(what),
        None => list.push((n, vec![what])),
    }
}

/// `Aliases.APP.Form`
fn written(alias: Node) -> String {
    let mut all: Vec<&str> = alias.ancestors().filter(|n| n.has_tag_name("Child")).filter_map(|n| n.attribute("Name")).collect();
    all.push("Aliases");
    all.reverse();
    all.join(".")
}

impl<'a, 'b> Work<'a, 'b, '_> {
    fn wants(&self, path: &[usize], t: &Tree) -> bool {
        self.only.is_none_or(|f| f(path)) || within(t, path, false).iter().any(|k| self.wants(&k.0, k.1))
    }

    fn alias_of(&self, n: Node) -> Option<Node<'a, 'b>> {
        self.aliases.get(&n.attribute("Key")?.to_uppercase()).copied()
    }

    /// An alias inside another one, with a name that is not taken. Gives it whole, and as it is written in the file.
    fn alias(&mut self, above: Node<'a, 'b>, name: &str, key: &str, inside: &str) -> String {
        let taken: Vec<String> = elements(above).filter_map(|n| n.attribute("Name")).map(Into::into).chain(self.named.iter().filter(|x| x.0 == above).flat_map(|x| x.1.iter().map(|y| y.0.clone()))).collect();
        let name = free(name, &taken);
        let text = if inside.is_empty() { format!("<Child Name=\"{name}\" Owner=\"{key}\" />\n") } else { format!("<Child Name=\"{name}\" Owner=\"{key}\">\n{inside}</Child>\n") };
        push(&mut self.named, above, (name.clone(), text));
        format!("{}.{name}", written(above))
    }

    /// The control may be in the map directly inside a farther container, as TestComplete puts those that had no window of
    /// their own when it saw them. Not when the program has another one like it there.
    fn farther(&self, c: &Control) -> Option<Node<'a, 'b>> {
        if !c.is_delphi() {
            return None;
        }
        let last = self.around.len().saturating_sub(1);
        self.around[..last].iter().skip(1).rev().filter(|(_, own)| !own.contains(c)).find_map(|(n, _)| children(*n).find(|x| is(*x, c)))
    }

    /// Compares what is inside an object of the map with what the program has there.
    fn compare(&mut self, n: Node<'a, 'b>, above: Node<'a, 'b>, list: Vec<Kid>) -> P<()> {
        self.around.push((n, list.iter().map(|k| k.1.control.clone()).collect()));
        let done = self.compare_each(n, above, list);
        self.around.pop();
        done
    }

    fn compare_each(&mut self, n: Node<'a, 'b>, above: Node<'a, 'b>, list: Vec<Kid>) -> P<()> {
        for (path, t, skipped) in list {
            let c = &t.control;
            let by_name = |x: &Node<'a, 'b>| c.is_delphi() && component(&criteria(*x)).is_some_and(|n| n.eq_ignore_ascii_case(&c.name));
            let found = children(n).find(|x| is(*x, c)).or_else(|| children(n).find(by_name)).or_else(|| self.farther(c));
            if let Some(x) = found {
                let own = self.alias_of(x);
                if self.target.as_ref().is_some_and(|t| t.0 == path) {
                    // In the map without an alias, it cannot be named in a test.
                    let alias = own.map_or_else(|| self.alias(above, x.attribute("Name").unwrap_or(&c.name), x.attribute("Key").unwrap_or(""), ""), written);
                    self.target.as_mut().unwrap().1 = alias;
                }
                let class = child(x, "Properties").into_iter().flat_map(elements).find(|p| p.attribute("Name") == Some("ClassName")).and_then(|p| child(p, "Value"));
                // Encoded values are not touched, nor what TestComplete wrote for things that are not of Delphi.
                if let Some(v) = class.filter(|v| c.is_delphi() && !is(x, c) && !v.has_attribute("Type")).and_then(|v| v.attribute_node("Value")) {
                    if self.only.is_none_or(|f| f(&path)) {
                        let r = v.range_value();
                        self.edits.push(Edit { range: r.start + self.lines.offset..r.end + self.lines.offset, text: escape(&c.class) });
                        self.entries.push(Entry { path: path.clone(), alias: written(own.unwrap_or(above)), news: News::Class(v.value().into()) });
                    }
                }
                self.compare(x, own.unwrap_or(above), within(t, &path, false))?;
                continue;
            }
            // The map may have left out this container: what it has inside is there.
            fn has(n: Node, t: &Tree) -> bool {
                within(t, &[], false).iter().any(|k| children(n).any(|x| is(x, &k.1.control)) || has(n, k.1))
            }
            if has(n, t) {
                self.compare(n, above, within(t, &path, true))?;
                continue;
            }
            if self.wants(&path, t) {
                let taken: Vec<String> = children(n).filter_map(|x| x.attribute("Name")).map(Into::into).chain(self.objects.iter().filter(|x| x.0 == n).flat_map(|x| x.1.iter().map(|f| f.name.clone()))).collect();
                let at = self.entries.len();
                let fresh = self.fresh(&path, t, skipped, &taken);
                let alias = self.alias(above, &fresh.name, &fresh.key, &inside(&fresh.children));
                // Now that the first one has its name, those inside have theirs whole.
                let head = format!("{}.{}", written(above), fresh.name);
                for e in &mut self.entries[at..] {
                    e.alias = format!("{alias}{}", &e.alias[fresh.name.len()..]);
                }
                if let Some(t) = self.target.as_mut().filter(|t| t.0.starts_with(&path)) {
                    t.1 = self.entries[at..].iter().find(|e| e.path == t.0).map_or(head, |e| e.alias.clone());
                }
                push(&mut self.objects, n, fresh);
            }
        }
        Ok(())
    }

    fn fresh(&mut self, path: &[usize], t: &Tree, deeper: bool, taken: &[String]) -> Fresh {
        let (name, key) = (free(&t.control.usual_name(), taken), (self.id)());
        let at = self.entries.len();
        self.entries.push(Entry { path: path.into(), alias: name.clone(), news: News::New });
        let mut children: Vec<Fresh> = Vec::new();
        for (p, k, skipped) in within(t, path, false) {
            if self.wants(&p, k) {
                let taken: Vec<String> = children.iter().map(|c| c.name.clone()).collect();
                let from = self.entries.len();
                let f = self.fresh(&p, k, skipped, &taken);
                self.entries[from..].iter_mut().for_each(|e| e.alias = format!("{name}.{}", e.alias));
                children.push(f);
            }
        }
        debug_assert!(self.entries[at].path == path);
        children.sort_by_key(|c| c.name.to_lowercase());
        Fresh { name, key, control: t.control.clone(), deeper, children }
    }
}

/// The aliases of what enters inside something new, as they are written.
fn inside(list: &[Fresh]) -> String {
    list.iter().map(|f| {
        let more = inside(&f.children);
        let head = format!("\t<Child Name=\"{}\" Owner=\"{}\"", f.name, f.key);
        if more.is_empty() { format!("{head} />\n") } else { format!("{head}>\n{}\t</Child>\n", indented(&more, 1, "\n")) }
    }).collect()
}

/// As TestComplete writes a number, and a text of several lines: the value, and its kind.
fn valued(property: &str, v: &str) -> (String, &'static str) {
    if [OF_JAVAFX[2], OF_SWING[2], OF_SWT[2], "ObjectGroupIndex"].contains(&property) && v.parse::<i64>().is_ok() { (v.to_string(), " Type=\"0\"") } else if v.contains(['\n', '\r', '\t']) { (encode_hex(v), " Type=\"7\"") } else { (escape(v), "") }
}

/// An object as it is written, with those inside it.
fn object(f: &Fresh) -> String {
    let property = |n: &str, v: &str| {
        let (v, sort) = valued(n, v);
        format!("\t\t<Property Name=\"{n}\">\n\t\t\t<Value Value=\"{v}\"{sort} />\n\t\t</Property>\n")
    };
    // A container without a name is not in the map: this one has to be looked for deeper.
    // In WPF, TestComplete has panels between them that are not seen here.
    let deeper = if f.deeper || f.control.is_wpf() { " ExtendedFind=\"True\"" } else { "" };
    let more: String = f.children.iter().map(object).collect();
    let more = if more.is_empty() { more } else { format!("\t<Children>\n{}\t</Children>\n", indented(&more, 2, "\n")) };
    format!("<Child Name=\"{}\" Key=\"{}\"{deeper}>\n\t<Properties>\n{}\t</Properties>\n{more}</Child>\n", f.name, f.key, f.control.properties().iter().map(|(n, v)| property(n, v)).collect::<String>())
}

/// The processes of a map, from the one with more controls inside. The last ones are usually only passed by.
pub fn programs(doc: &Doc) -> Vec<String> {
    read(doc, |root, _| {
        let name = |n: Node| criteria(n).into_iter().find(|(k, _)| k == "ProcessName").map(|p| p.1);
        let mut all: Vec<(String, usize)> = root.descendants().filter(|n| n.has_tag_name("Child"))
            .filter_map(|n| Some((name(n)?, n.descendants().filter(|c| c.has_tag_name("Child")).count()))).collect();
        all.sort_by_key(|p| std::cmp::Reverse(p.1));
        Ok(all.into_iter().map(|p| p.0).collect())
    }).unwrap_or_default()
}

/// The map with a program that it did not have, and nothing in it. None when it is already there.
fn with_program(doc: &Doc, program: &str, id: &mut dyn FnMut() -> String) -> P<Option<Doc>> {
    let edits = read(doc, |root, lines| {
        let end = doc.new_line();
        let (Some(real), Some(logical)) = (child(root, "Nodes"), child(root, "LogicalNodes")) else { return Ok(vec![]) };
        let has = |n: Node| n.has_tag_name("Child") && criteria(n).iter().any(|(k, v)| k == "ProcessName" && v.eq_ignore_ascii_case(program));
        if real.descendants().any(has) {
            return Ok(vec![]);
        }
        let sys = children(real).find(|n| n.attribute("Name") == Some("Sys")).ok_or(t!("map with an unknown form"))?;
        let names = |all: &mut dyn Iterator<Item = Node>| all.filter_map(|n| n.attribute("Name").map(Into::into)).collect::<Vec<String>>();
        let taken = [names(&mut children(sys)), names(&mut elements(logical))].concat();
        let (name, key) = (free(program, &taken), id());
        let object = format!("<Child Name=\"{name}\" Key=\"{key}\">\n\t<Properties>\n\t\t<Property Name=\"ProcessName\">\n\t\t\t<Value Value=\"{}\" />\n\t\t</Property>\n\t</Properties>\n</Child>\n", escape(program));
        let alias = format!("<Child Name=\"{name}\" Owner=\"{key}\" />\n");
        let first = match child(sys, "Children") {
            Some(l) => {
                let at = place(lines, l, &name);
                Edit { range: at..at, text: indented(&object, lines.depth(l) + 1, end) }
            }
            None => {
                let (at, depth) = (lines.closing(sys), lines.depth(sys) + 1);
                Edit { range: at..at, text: indented("<Children>", depth, end) + &indented(&object, depth + 1, end) + &indented("</Children>", depth, end) }
            }
        };
        let depth = lines.depth(logical);
        let second = if elements(logical).next().is_some() {
            let at = place(lines, logical, &name);
            Edit { range: at..at, text: indented(&alias, depth + 1, end) }
        } else {
            let whole = lines.of(logical);
            let close = lines.text[whole.start..].find('>').map_or(whole.end, |i| whole.start + i);
            let close = close - lines.text[..close].bytes().rev().take_while(|b| matches!(b, b'/' | b' ')).count();
            Edit { range: close..whole.end, text: format!(">{end}{}{}", indented(&alias, depth + 1, end), indented("</LogicalNodes>", depth, end)) }
        };
        Ok(vec![first, second])
    })?;
    if edits.is_empty() {
        return Ok(None);
    }
    let mut out = Doc::create(&doc.path);
    out.apply(vec![Edit { range: 0..0, text: doc.text().into() }])?;
    out.apply(edits)?;
    Ok(Some(out))
}

/// What changes from one text to another, in one piece.
pub(crate) fn difference(old: &str, new: &str) -> Edit {
    let mut start = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(start) {
        start -= 1;
    }
    let most = old.len().min(new.len()) - start;
    let mut tail = old.bytes().rev().zip(new.bytes().rev()).take(most).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(old.len() - tail) {
        tail -= 1;
    }
    Edit { range: start..old.len() - tail, text: new[start..new.len() - tail].into() }
}

fn without(program: &str) -> String {
    tf!("the map does not have the program {program}"; program = program)
}

/// The first control of a program brings the program too.
fn run(doc: &Doc, program: &str, tree: &[Tree], only: Option<&dyn Fn(&[usize]) -> bool>, target: Option<Vec<usize>>, id: &mut dyn FnMut() -> String) -> P<(Vec<Entry>, Vec<Edit>, String)> {
    let missing = match compared(doc, program, tree, only, target.clone(), id) {
        Err(e) if e == without(program) => e,
        done => return done,
    };
    let Some(mut fuller) = with_program(doc, program, id)? else { return Err(missing) };
    let (entries, edits, alias) = compared(&fuller, program, tree, only, target, id)?;
    if edits.is_empty() {
        return Ok((entries, edits, alias));
    }
    fuller.apply(edits)?;
    Ok((entries, vec![difference(doc.text(), fuller.text())], alias))
}

fn compared(doc: &Doc, program: &str, tree: &[Tree], only: Option<&dyn Fn(&[usize]) -> bool>, target: Option<Vec<usize>>, id: &mut dyn FnMut() -> String) -> P<(Vec<Entry>, Vec<Edit>, String)> {
    read(doc, |root, lines| {
        let end = doc.new_line();
        let real = child(root, "Nodes").ok_or(t!("map with an unknown form"))?;
        let logical = child(root, "LogicalNodes").ok_or(t!("map with an unknown form"))?;
        // The process, better the one that is not told apart from another by its number.
        let process = |numbered: bool| real.descendants().find(|n| {
            let known = if n.has_tag_name("Child") { criteria(*n) } else { vec![] };
            known.iter().any(|(k, v)| k == "ProcessName" && v.eq_ignore_ascii_case(program)) && (numbered || known.len() == 1)
        });
        let process = process(false).or_else(|| process(true)).ok_or_else(|| without(program))?;
        let mut aliases: HashMap<String, Node> = HashMap::new();
        for a in logical.descendants().filter(|n| n.has_tag_name("Child")) {
            aliases.entry(a.attribute("Owner").unwrap_or("").to_uppercase()).or_insert(a);
        }
        let mut w = Work { lines, aliases, only, around: vec![], target: target.map(|t| (t, String::new())), id, entries: vec![], edits: vec![], objects: vec![], named: vec![] };
        let above = w.alias_of(process).ok_or(tf!("the map has no alias for the program {program}"; program = program))?;
        w.compare(process, above, kids(tree, &[], false))?;
        let mut edits = w.edits;
        for (n, mut list) in w.objects {
            list.sort_by_key(|f| f.name.to_lowercase());
            match child(n, "Children") {
                Some(l) => edits.extend(list.iter().map(|f| {
                    let at = place(lines, l, &f.name);
                    Edit { range: at..at, text: indented(&object(f), lines.depth(l) + 1, end) }
                })),
                None => {
                    let (at, depth) = (lines.closing(n), lines.depth(n) + 1);
                    let all: String = list.iter().map(object).collect();
                    edits.push(Edit { range: at..at, text: indented("<Children>", depth, end) + &indented(&all, depth + 1, end) + &indented("</Children>", depth, end) });
                }
            }
        }
        for (a, mut list) in w.named {
            list.sort_by_key(|x| x.0.to_lowercase());
            let depth = lines.depth(a);
            if elements(a).next().is_some() {
                edits.extend(list.iter().map(|(name, text)| {
                    let at = place(lines, a, name);
                    Edit { range: at..at, text: indented(text, depth + 1, end) }
                }));
            } else {
                let all: String = list.iter().map(|x| x.1.as_str()).collect();
                let close = a.range().end + lines.offset - " />".len();
                edits.push(Edit { range: close..lines.of(a).end, text: format!(">{end}{}{}", indented(&all, depth + 1, end), indented("</Child>", depth, end)) });
            }
        }
        Ok((w.entries, edits, w.target.map(|t| t.1).unwrap_or_default()))
    })
}

/// Finds what is missing for a control to be used in a test, given with its containers, the outermost first. `program` is
/// the name of the process.
pub fn add(doc: &Doc, program: &str, chain: &[Control], mut id: impl FnMut() -> String) -> P<Mapped> {
    if chain.last().is_none_or(Control::nameless) {
        return Err(t!("that control has no name: choose the one that contains it").into());
    }
    let tree = chain.iter().rev().fold(vec![], |children, c| vec![Tree { control: c.clone(), children }]);
    let target = vec![0; chain.len()];
    // The class of its containers is not touched: only what is asked for enters.
    let only = |p: &[usize]| p.len() == chain.len();
    let (entries, edits, alias) = run(doc, program, &tree, Some(&only), Some(target), &mut id)?;
    let added = entries.iter().filter(|e| e.news == News::New).map(|e| e.alias.rsplit('.').next().unwrap_or("").to_string()).collect();
    Ok(Mapped { alias, added, edits })
}

/// Compares the map with the controls that the program has now. Only the chosen ones change, or all of them. What the
/// program does not have now stays: its window may not be open.
pub fn update(doc: &Doc, program: &str, tree: &[Tree], only: Option<&dyn Fn(&[usize]) -> bool>, mut id: impl FnMut() -> String) -> P<(Vec<Entry>, Vec<Edit>)> {
    run(doc, program, tree, only, None, &mut id).map(|(entries, edits, _)| (entries, edits))
}

/// Another way to recognise an object, given by its real names from its program: the values of the properties that it already has. It has to be recognised
/// yet as `before` says: otherwise somebody has changed it.
pub fn recognise(doc: &Doc, path: &[String], before: &[(String, String)], values: &[(String, String)]) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let gone = || t!("that object is no longer in the name mapping").to_string();
        let mut at = child(root, "Nodes").and_then(|n| children(n).find(|c| c.attribute("Name") == Some("Sys"))).ok_or(t!("map with an unknown form"))?;
        for name in path {
            at = children(at).find(|c| c.attribute("Name") == Some(name)).ok_or_else(gone)?;
        }
        let has = criteria(at);
        if has != before && has != values {
            return Err(t!("the name mapping no longer recognises that object as in that run").into());
        }
        let mut edits = Vec::new();
        for p in child(at, "Properties").into_iter().flat_map(elements) {
            let (Some(name), Some(value)) = (p.attribute("Name"), child(p, "Value")) else { continue };
            let Some((_, new)) = values.iter().find(|(k, _)| k == name) else { continue };
            if has.iter().any(|(k, v)| k == name && v == new) {
                continue;
            }
            let (written, sort) = valued(name, new);
            let range = value.range();
            edits.push(Edit { range: range.start + lines.offset..range.end + lines.offset, text: format!("<Value Value=\"{written}\"{sort} />") });
        }
        Ok(edits)
    })
}

/// An alias of the map, by its whole name: `Aliases.App.Form`.
fn aliased<'a, 'b>(root: Node<'a, 'b>, alias: &str) -> P<Node<'a, 'b>> {
    let mut at = child(root, "LogicalNodes").ok_or(t!("map with an unknown form"))?;
    for name in alias.split('.').skip(1) {
        at = elements(at).find(|c| c.has_tag_name("Child") && c.attribute("Name").is_some_and(|n| n.eq_ignore_ascii_case(name))).ok_or(t!("that object is no longer in the name mapping"))?;
    }
    Ok(at)
}

/// Another name for an alias. The object that it stands for keeps its own.
pub fn rename(doc: &Doc, alias: &str, new: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let n = aliased(root, alias)?;
        if n.parent().is_some_and(|p| elements(p).any(|c| c != n && c.attribute("Name").is_some_and(|x| x.eq_ignore_ascii_case(new)))) {
            return Err(tf!("there is already another {new} there"; new = new));
        }
        let range = n.attribute_node("Name").map(|a| a.range_value()).ok_or(t!("map with an unknown form"))?;
        Ok(vec![Edit { range: range.start + lines.offset..range.end + lines.offset, text: escape(new) }])
    })
}

/// Other properties to recognise the object of an alias. What is the same is not touched, and the new ones go at the end.
pub fn set_criteria(doc: &Doc, alias: &str, values: &[(String, String)]) -> P<Vec<Edit>> {
    let twice = values.iter().enumerate().find(|(i, v)| values[..*i].iter().any(|o| o.0 == v.0));
    if let Some((_, (name, _))) = twice {
        return Err(tf!("the property {name} is twice"; name = name));
    }
    if values.is_empty() || values.iter().any(|v| v.0.is_empty() || v.0.contains(['"', '<', '>', '&', ' '])) {
        return Err(t!("an object needs at least one property, and each one its name").into());
    }
    read(doc, |root, lines| {
        let owner = aliased(root, alias)?.attribute("Owner").unwrap_or("");
        let object = child(root, "Nodes").into_iter().flat_map(|n| n.descendants()).find(|n| n.has_tag_name("Child") && n.attribute("Key").is_some_and(|k| k.eq_ignore_ascii_case(owner))).ok_or(t!("that object is no longer in the name mapping"))?;
        let list = child(object, "Properties").ok_or(t!("map with an unknown form"))?;
        let has = criteria(object);
        let mut edits = Vec::new();
        for p in elements(list).filter(|p| p.has_tag_name("Property")) {
            let name = p.attribute("Name").unwrap_or("");
            // One that is not understood stays.
            let Some((_, old)) = has.iter().find(|(k, _)| k == name) else { continue };
            match values.iter().find(|(k, _)| k == name) {
                None => edits.push(Edit { range: lines.of(p), text: String::new() }),
                Some((_, new)) if new != old => {
                    let value = child(p, "Value").ok_or(t!("map with an unknown form"))?;
                    let (written, sort) = valued(name, new);
                    // Only the text, when it goes on being written in the same way: it may say other things that are not known here.
                    let same = value.attribute("Type") != Some("7") && sort != " Type=\"7\"" && (value.attribute("Type") != Some("0") || new.parse::<i64>().is_ok());
                    if let Some(a) = value.attribute_node("Value").filter(|_| same) {
                        edits.push(Edit { range: a.range_value().start + lines.offset..a.range_value().end + lines.offset, text: written });
                        continue;
                    }
                    let range = value.range();
                    edits.push(Edit { range: range.start + lines.offset..range.end + lines.offset, text: format!("<Value Value=\"{written}\"{sort} />") });
                }
                _ => {}
            }
        }
        let new: String = values.iter().filter(|(k, _)| !has.iter().any(|(o, _)| o == k)).map(|(n, v)| {
            let (v, sort) = valued(n, v);
            format!("<Property Name=\"{n}\">\n\t<Value Value=\"{v}\"{sort} />\n</Property>\n")
        }).collect();
        if !new.is_empty() {
            let at = lines.closing(list);
            edits.push(Edit { range: at..at, text: indented(&new, lines.depth(list) + 1, doc.new_line()) });
        }
        Ok(edits)
    })
}

/// Takes objects out of the map: those of `gone`, `aliases.app.form` in lower case, with everything inside them, and the real ones that only they
/// stood for. `named` are the real ones that something uses by themselves, `sys.app.form`: those stay.
pub fn remove(doc: &Doc, gone: &HashSet<String>, named: &HashSet<String>) -> P<Vec<Edit>> {
    fn kids<'a, 'b>(n: Node<'a, 'b>) -> Vec<Node<'a, 'b>> {
        elements(n).filter(|c| c.has_tag_name("Child")).collect()
    }
    fn key(n: Node, name: &str) -> String {
        n.attribute(name).unwrap_or("").to_uppercase()
    }
    struct Work<'l, 'd> {
        lines: &'l Lines<'d>,
        end: &'static str,
        gone: &'l HashSet<String>,
        named: &'l HashSet<String>,
        /// Real objects of the aliases that stay, and of those that go.
        kept: HashSet<String>,
        lost: HashSet<String>,
        edits: Vec<Edit>,
    }
    impl Work<'_, '_> {
        fn aliases(&mut self, n: Node, at: &str) {
            let all = kids(n);
            let (out, stay): (Vec<Node>, Vec<Node>) = all.iter().partition(|c| self.gone.contains(&format!("{at}.{}", c.attribute("Name").unwrap_or("").to_lowercase())));
            for o in &out {
                self.lost.extend(o.descendants().filter(|d| d.has_tag_name("Child")).map(|d| key(d, "Owner")));
            }
            if !out.is_empty() && stay.is_empty() {
                // Nothing inside: closed in itself, as those that never had.
                let whole = self.lines.of(n);
                let close = self.lines.text[whole.start..].find('>').map_or(whole.end, |i| whole.start + i);
                self.edits.push(Edit { range: close..whole.end, text: format!(" />{}", self.end) });
                return;
            }
            self.edits.extend(out.iter().map(|o| Edit { range: self.lines.of(*o), text: String::new() }));
            for s in stay {
                self.kept.insert(key(s, "Owner"));
                self.aliases(s, &format!("{at}.{}", s.attribute("Name").unwrap_or("").to_lowercase()));
            }
        }

        fn goes(&self, n: Node, at: &str) -> bool {
            fn used(w: &Work, n: Node, at: &str) -> bool {
                w.named.contains(at) || w.kept.contains(&key(n, "Key")) || children(n).any(|c| used(w, c, &format!("{at}.{}", c.attribute("Name").unwrap_or("").to_lowercase())))
            }
            n.descendants().any(|d| d.has_tag_name("Child") && self.lost.contains(&key(d, "Key"))) && !used(self, n, at)
        }

        fn reals(&mut self, n: Node, at: &str) {
            let Some(list) = child(n, "Children") else { return };
            let all: Vec<(Node, String)> = kids(list).into_iter().map(|c| (c, format!("{at}{}", c.attribute("Name").unwrap_or("").to_lowercase()))).collect();
            let (out, stay): (Vec<_>, Vec<_>) = all.into_iter().partition(|(c, name)| self.goes(*c, name));
            if !out.is_empty() && stay.is_empty() {
                self.edits.push(Edit { range: self.lines.of(list), text: String::new() });
                return;
            }
            self.edits.extend(out.iter().map(|(o, _)| Edit { range: self.lines.of(*o), text: String::new() }));
            for (s, name) in stay {
                self.reals(s, &format!("{name}."));
            }
        }
    }
    read(doc, |root, lines| {
        let mut w = Work { lines, end: doc.new_line(), gone, named, kept: HashSet::new(), lost: HashSet::new(), edits: vec![] };
        w.aliases(child(root, "LogicalNodes").ok_or(t!("map with an unknown form"))?, "aliases");
        w.reals(child(root, "Nodes").ok_or(t!("map with an unknown form"))?, "");
        Ok(w.edits)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use crate::namemap::Map;

    #[test]
    fn controls_of_other_programs() {
        let doc = Doc::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixture/Map.tcNM"))).unwrap();
        let c = |class: &str, name: &str| Control { class: class.into(), name: name.into() };
        let chain = [c("Window:HwndWrapper*", "Sample (WPF) 1"), c("UIA:WPF//panel", ""), c("UIA:WPF/ComboBox/cuadro combinado/window", "City_name")];
        let mut n = 0;
        let mut id = || { n += 1; format!("{{NEW{n}}}") };
        let done = add(&doc, "sample", &chain, &mut id).unwrap();
        assert_eq!((done.alias.as_str(), done.added.join(" ")), ("Aliases.sample.wndSample_WPF_1.City_name", "wndSample_WPF_1 City_name".into()));
        let mut changed = Doc::create(&doc.path);
        changed.apply(vec![Edit { range: 0..0, text: doc.text().into() }]).unwrap();
        changed.apply(done.edits).unwrap();
        // As TestComplete writes them, in its order.
        let at = |t: &str| changed.text().find(t).unwrap_or_else(|| panic!("{t}: {}", changed.text()));
        assert!(at("\"WndClass\"") < at("\"WndCaption\"") && at("\"FrameworkId\"") < at("\"LocalizedControlType\"") && at("Value=\"City_name\"") < at("\"ObjectGroupIndex\""));
        // It is there now, also when the title has been left open by hand.
        assert!(add(&changed, "sample", &chain, &mut id).unwrap().edits.is_empty());
        let open = changed.text().replace("Sample (WPF) 1", "Sample (*");
        let mut other = Doc::create(&doc.path);
        other.apply(vec![Edit { range: 0..0, text: open }]).unwrap();
        assert!(add(&other, "sample", &chain, &mut id).unwrap().edits.is_empty());
        assert!(fits("a*c", "abc") && fits("*", "") && !fits("a*c", "abd") && !fits("abc", "abcd") && !fits("ab*bc", "abc"));
    }

    /// By the names that the program gives them, as TestComplete does.
    #[test]
    fn controls_of_net() {
        let c = |class: &str, name: &str| Control { class: class.into(), name: name.into() };
        let blank = |text: &str| { let mut d = Doc::create(std::path::Path::new("m.tcNM")); d.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap(); d };
        let mut n = 0;
        let mut put = |doc: &mut Doc, chain: &[Control]| {
            let done = add(doc, "sample", chain, || { n += 1; format!("{{NET{n}}}") }).unwrap();
            let changed = !done.edits.is_empty();
            doc.apply(done.edits).unwrap();
            assert_eq!(Map::read(doc).alias_for(Some("sample.exe"), chain), Some(done.alias.as_str()));
            (done.alias, changed)
        };
        let mut doc = blank(include_str!("../tests/fixture/Map.tcNM"));
        let form = c("Window:WindowsForms10.Window.8.*|WinForms:MainForm", "Sample (Forms)");
        let tabs = c("UIA:WinForm/WindowsForms10.SysTabControl32.*/ficha/window|WinForms:tabs", "tabs");
        let grid = [form.clone(), tabs, c("Window:WindowsForms10.Window.8.*", "Lines"), c("UIA:WinForm/WindowsForms10.Window.8.*/tabla/window|WinForms:lines", "DataGridView")];
        assert_eq!(put(&mut doc, &grid), ("Aliases.sample.MainForm.tabs.wndLines.lines".into(), true));
        assert_eq!(put(&mut doc, &grid), ("Aliases.sample.MainForm.tabs.wndLines.lines".into(), false));
        assert!(doc.text().contains("<Property Name=\"WinFormsControlName\">") && !doc.text().contains("FrameworkId") && !doc.text().contains("Sample (Forms)"), "{}", doc.text());
        assert_eq!((grid[3].in_net().as_deref(), grid[3].plain_class()), (Some("WinFormsObject('lines')"), "UIA:WinForm/WindowsForms10.Window.8.*/tabla/window"));
        // A map of before, by the accessibility: it is the same control, and it does not enter again.
        let mut old = blank(include_str!("../tests/fixture/Map.tcNM"));
        let button = |class: &str| [c("Window:WindowsForms10.Window.8.*", "Sample (Forms)"), c(&format!("UIA:WinForm/WindowsForms10.BUTTON.*/botón/window{class}"), "Save")];
        assert!(put(&mut old, &button("")).1);
        assert_eq!(put(&mut old, &button("|WinForms:save")), ("Aliases.sample.wndSample_Forms.Save".into(), false));
        // In WPF, what is in the page of a tab goes next to it, and all of them are looked for deeper.
        let page = [c("Window:HwndWrapper*", "Sample (WPF)"), c("UIA:WPF/TabControl/ficha|WPF:tabs", "tabs"), c("UIA:WPF/TabItem/elemento|WPFText:The lines", "The_lines")];
        assert_eq!(put(&mut doc, &[&page[..], &[c("UIA:WPF/DataGrid/tabla|WPF:lines", "lines")]].concat()).0, "Aliases.sample.wndSample_WPF.tabs.lines");
        assert_eq!(put(&mut doc, &page).0, "Aliases.sample.wndSample_WPF.tabs.The_lines");
        assert_eq!(doc.text().matches("ExtendedFind=\"True\"").count(), 3);
        assert!(doc.text().contains("<Value Value=\"TabItem\" />") && doc.text().contains("<Value Value=\"The lines\" />"), "{}", doc.text());
        assert_eq!(page[2].in_net(), None);
    }

    #[test]
    fn controls_of_javafx() {
        let c = |class: &str, name: &str| Control { class: format!("JavaFX:{class}"), name: name.into() };
        let (stage, scene) = (c("javafx.stage.Stage/0//", ""), c("javafx.scene.Scene/0//", ""));
        let mut doc = Doc::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixture/Map.tcNM"))).unwrap();
        let mut n = 0;
        let mut put = |doc: &mut Doc, last: Control| {
            let done = add(doc, "java", &[stage.clone(), scene.clone(), last], || { n += 1; format!("{{FX{n}}}") }).unwrap();
            let changed = !done.edits.is_empty();
            doc.apply(done.edits).unwrap();
            (done.alias, changed)
        };
        let long = c("javafx.scene.control.Button/3//", "Escribe\ntu número de cliente");
        assert_eq!(put(&mut doc, long.clone()), ("Aliases.java.stage.scene.buttonEscribeTuNMeroDeCliente".into(), true));
        assert_eq!(put(&mut doc, long), ("Aliases.java.stage.scene.buttonEscribeTuNMeroDeCliente".into(), false));
        let twin = c("javafx.scene.control.Button/2/twin/", "Add");
        assert_eq!((put(&mut doc, twin.clone()).0.as_str(), twin.in_java().unwrap().as_str()), ("Aliases.java.stage.scene.buttonAdd", "JavaFXObject('Button', 'Add', 2)"));
        assert_eq!((put(&mut doc, c("javafx.scene.control.Button/1/twin/", "Add")).0.as_str()), "Aliases.java.stage.scene.buttonAdd2");
        let named = c("javafx.scene.control.Label/0//save", "Save");
        assert_eq!((put(&mut doc, named.clone()).0.as_str(), named.in_java().unwrap().as_str()), ("Aliases.java.stage.scene.save", "JavaFXObject('save')"));
        let map = Map::read(&doc);
        assert_eq!(map.alias_for(Some("java.exe"), &[stage.clone(), scene.clone(), named]), Some("Aliases.java.stage.scene.save"));
        assert_eq!(map.alias_for(Some("java.exe"), &[stage.clone(), scene.clone(), c("javafx.scene.control.Button/0//", "Other")]), None);
        for t in ["<Value Value=\"2\" Type=\"0\" />", "Type=\"7\"", "<Property Name=\"JavaFXObjectName\">"] {
            assert!(doc.text().contains(t), "{t}");
        }
    }

    #[test]
    fn controls_of_swing() {
        let c = |class: &str, name: &str| Control { class: format!("Swing:{class}"), name: name.into() };
        let chain = |last: Control| vec![c("javax.swing.JFrame/0//MainFrame", "Sample"), c("javax.swing.JRootPane/0//", ""), last];
        let mut doc = Doc::create(std::path::Path::new("m.tcNM"));
        doc.apply(vec![Edit { range: 0..0, text: include_str!("../tests/fixture/Map.tcNM").into() }]).unwrap();
        let mut n = 0;
        let add = c("javax.swing.JButton/2/twin/", "Add");
        let done = super::add(&doc, "java", &chain(add.clone()), || { n += 1; format!("{{J{n}}}") }).unwrap();
        doc.apply(done.edits).unwrap();
        assert_eq!(done.alias, "Aliases.java.MainFrame.RootPane.Button");
        assert_eq!(Map::read(&doc).alias_for(Some("java.exe"), &chain(add.clone())), Some(done.alias.as_str()));
        assert_eq!(Map::read(&doc).alias_for(Some("java.exe"), &chain(c("javax.swing.JButton/3/twin/", "Add"))), None);
        assert!(doc.text().contains("AWTComponentIndex") && !doc.text().contains("JavaFX"));
        // TestComplete always writes the position, and tells those of AWT.
        let said = [add, c("javax.swing.JRootPane/0//", ""), c("java.awt.Button/0//send", "Send"), c("com.app.Button/0//go", "")].map(|c| c.in_java().unwrap());
        assert_eq!(said, ["SwingObject('JButton', 'Add', 2)", "SwingObject('JRootPane', '', 0)", "AWTObject('send')", "SwingObject('go')"]);
    }

    #[test]
    fn controls_of_swt() {
        let c = |class: &str, name: &str| Control { class: format!("SWT:org.eclipse.swt.widgets.{class}"), name: name.into() };
        let chain = |last: Control| vec![c("Shell/1//", "Sample"), last];
        let mut doc = Doc::create(std::path::Path::new("m.tcNM"));
        doc.apply(vec![Edit { range: 0..0, text: include_str!("../tests/fixture/Map.tcNM").into() }]).unwrap();
        let mut n = 0;
        let add = c("Button/6/twin/", "Add");
        let done = super::add(&doc, "java", &chain(add.clone()), || { n += 1; format!("{{J{n}}}") }).unwrap();
        doc.apply(done.edits).unwrap();
        assert_eq!(done.alias, "Aliases.java.Shell.Button");
        assert_eq!(Map::read(&doc).alias_for(Some("java.exe"), &chain(add.clone())), Some(done.alias.as_str()));
        assert_eq!(Map::read(&doc).alias_for(Some("java.exe"), &chain(c("Button/5/twin/", "Add"))), None);
        assert!(doc.text().contains("org.eclipse.swt.widgets.Button") && doc.text().contains(r#"<Property Name="Index">"#) && doc.text().contains("WndCaption") && !doc.text().contains("AWTComponent"));
        // The position, only when it is needed.
        assert_eq!([add, c("Button/3//", "Save")].map(|c| c.in_java().unwrap()), ["SWTObject('Button', 'Add', 6)", "SWTObject('Button', 'Save')"]);
    }

    /// Only the text of a value changes: what it says besides stays, as TestComplete wrote it.
    #[test]
    fn a_value_is_changed_and_the_rest_stays() {
        let text = "<Root>\n\t<Nodes>\n\t\t<Children>\n\t\t\t<Child Name=\"Form\" Key=\"{A}\">\n\t\t\t\t<Properties>\n\t\t\t\t\t<Property Name=\"WndClass\">\n\t\t\t\t\t\t<Value PropertyType=\"0\" Value=\"x\" Type=\"5\" />\n\t\t\t\t\t</Property>\n\t\t\t\t\t<Property Name=\"ObjectGroupIndex\">\n\t\t\t\t\t\t<Value Value=\"1\" Type=\"0\" />\n\t\t\t\t\t</Property>\n\t\t\t\t</Properties>\n\t\t\t</Child>\n\t\t</Children>\n\t</Nodes>\n\t<LogicalNodes>\n\t\t<Child Name=\"Form\" Owner=\"{A}\" />\n\t</LogicalNodes>\n</Root>";
        let mut doc = Doc::create(Path::new("m.tcNM"));
        doc.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap();
        let after = |values: &[(&str, &str)]| {
            let mut d = Doc::create(Path::new("m.tcNM"));
            d.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap();
            let values: Vec<_> = values.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
            d.apply(set_criteria(&doc, "Aliases.Form", &values).unwrap()).unwrap();
            d.text().to_string()
        };
        assert_eq!(after(&[("WndClass", "a&b"), ("ObjectGroupIndex", "2")]), text.replace("\"x\"", "\"a&amp;b\"").replace("\"1\"", "\"2\""));
        // Any number is a text, and one with lines goes in another way.
        assert_eq!(after(&[("WndClass", "x"), ("ObjectGroupIndex", "*")]), text.replace("Value=\"1\" Type=\"0\"", "Value=\"*\""));
        assert!(after(&[("WndClass", "a\nb"), ("ObjectGroupIndex", "1")]).contains("Type=\"7\""));
        let end = after(&[("WndClass", "x"), ("ObjectGroupIndex", "1"), ("Index", "3")]);
        assert_eq!(end, text.replace("\t\t\t\t</Properties>", "\t\t\t\t\t<Property Name=\"Index\">\n\t\t\t\t\t\t<Value Value=\"3\" Type=\"0\" />\n\t\t\t\t\t</Property>\n\t\t\t\t</Properties>"));
        assert!(rename(&doc, "Aliases.Lost", "x").is_err());
    }

    #[test]
    fn what_is_not_used_goes_with_its_real_objects() {
        let set = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<HashSet<String>>();
        let without = |gone: &[&str], named: &[&str]| {
            let mut doc = Doc::create(std::path::Path::new("m.tcNM"));
            doc.apply(vec![Edit { range: 0..0, text: include_str!("../tests/fixture/Map.tcNM").into() }]).unwrap();
            let edits = remove(&doc, &set(gone), &set(named)).unwrap();
            doc.apply(edits).unwrap();
            (Map::read(&doc).objects.iter().map(|o| o.alias.clone()).collect::<Vec<_>>().join(" "), doc.text().to_string())
        };
        let (left, text) = without(&["aliases.app.formb", "aliases.app.formb.btn"], &[]);
        assert_eq!(left, "Aliases.APP Aliases.APP.FormA Aliases.APP.FormA.Accept");
        assert!(!text.contains("{5}") && !text.contains("{6}") && text.contains("Key=\"{3}\"") && text.contains("Key=\"{4}\""), "{text}");
        // The only one inside another: both parts are closed, and the panel that had no alias goes too.
        let (left, text) = without(&["aliases.app.forma.accept"], &[]);
        assert!(!left.contains("Accept") && text.contains("<Child Name=\"FormA\" Owner=\"{2}\" />") && !text.contains("{3}") && !text.contains("{4}"), "{text}");
        // A script uses the real one.
        let (left, text) = without(&["aliases.app.forma.accept"], &["sys.app.forma.panel.btn"]);
        assert!(!left.contains("Accept") && text.contains("Key=\"{4}\""), "{text}");
        assert_eq!(without(&[], &[]).1, include_str!("../tests/fixture/Map.tcNM"));
    }

    fn chain(list: &[(&str, &str)]) -> Vec<Control> {
        list.iter().map(|(c, n)| Control { class: (*c).into(), name: (*n).into() }).collect()
    }

    fn with(list: &[(&str, &str)]) -> (P<Mapped>, String, Option<String>) {
        let mut doc = Doc::create(std::path::Path::new("m.tcNM"));
        doc.apply(vec![Edit { range: 0..0, text: include_str!("../tests/fixture/Map.tcNM").into() }]).unwrap();
        let mut n = 0;
        let m = add(&doc, "app", &chain(list), || { n += 1; format!("{{N{n}}}") });
        if let Ok(m) = &m {
            doc.apply(m.edits.clone()).unwrap();
        }
        let names: Vec<&str> = list.iter().map(|x| x.1).collect();
        let found = Map::read(&doc).alias_of(&names).map(Into::into);
        (m, doc.text().into(), found)
    }

    #[test]
    fn a_control_enters_with_what_contains_it() {
        // Already there, whatever its class says when the map does not know it.
        let (m, ..) = with(&[("TFormA", "FormA"), ("TPanel", "Panel1"), ("TButton", "btnOk")]);
        assert_eq!(m.unwrap(), Mapped { alias: "Aliases.APP.FormA.Accept".into(), added: vec![], edits: vec![] });
        // A new window, with a container that has no name.
        let (m, text, found) = with(&[("TFormC", "FormC"), ("TPanel", ""), ("TEdit", "edName")]);
        let m = m.unwrap();
        assert_eq!((m.alias.as_str(), m.added.join(" ")), ("Aliases.APP.FormC.edName", "FormC edName".into()));
        assert_eq!(found.as_deref(), Some("Aliases.APP.FormC.edName"));
        assert!(text.contains("\t\t\t\t\t\t\t\t\t<Child Name=\"edName\" Key=\"{N2}\" ExtendedFind=\"True\">\n") && text.contains("\t\t\t<Child Name=\"FormC\" Owner=\"{N1}\">\n\t\t\t\t<Child Name=\"edName\" Owner=\"{N2}\" />\n\t\t\t</Child>\n"), "{text}");
        // Inside one that had nothing, and whose alias closes in its own tag.
        let (m, text, found) = with(&[("TFormB", "FormB"), ("TButton", "btnOk"), ("TImage", "img")]);
        assert_eq!((m.unwrap().alias.as_str(), found.as_deref()), ("Aliases.APP.FormB.btn.img", Some("Aliases.APP.FormB.btn.img")));
        assert!(text.contains("<Child Name=\"btn\" Owner=\"{6}\">\n"));
        // The panel has no alias: it is left out, as in others of the map. The names next to it are not repeated.
        let (m, _, found) = with(&[("TFormA", "FormA"), ("TPanel", "Panel1"), ("TEdit", "btn")]);
        assert_eq!((m.unwrap().alias.as_str(), found.as_deref()), ("Aliases.APP.FormA.btn2", Some("Aliases.APP.FormA.btn2")));
        assert!(with(&[("TFormA", "FormA"), ("TPanel", "")]).0.is_err());
    }

    #[test]
    fn the_first_control_of_a_program_brings_it() {
        let enter = |text: &str, program: &str, list: &[(&str, &str)]| {
            let mut doc = Doc::create(std::path::Path::new("m.tcNM"));
            doc.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap();
            let mut n = 0;
            let m = add(&doc, program, &chain(list), || { n += 1; format!("{{N{n}}}") }).unwrap();
            doc.apply(m.edits.clone()).unwrap();
            (m.alias, doc.text().to_string(), Map::read(&doc).objects.iter().map(|o| o.alias.clone()).collect::<Vec<_>>().join(" "))
        };
        let blank = crate::create::map(&mut || "{K}".into());
        let (alias, text, all) = enter(&blank, "My-App", &[("TMain", "Main"), ("TButton", "btnOk")]);
        assert_eq!((alias.as_str(), all.as_str()), ("Aliases.My_App.Main.btnOk", "Aliases.My_App Aliases.My_App.Main Aliases.My_App.Main.btnOk"));
        assert!(text.contains("<Value Value=\"My-App\" />") && text.ends_with("\t</LogicalNodes>\r\n</Root>\r\n"), "{text}");
        assert_eq!(programs(&{ let mut d = Doc::create(std::path::Path::new("m.tcNM")); d.apply(vec![Edit { range: 0..0, text: text.clone() }]).unwrap(); d }), ["My-App"]);
        // Another one next to those that there are, and a second control of it.
        let (alias, text, all) = enter(include_str!("../tests/fixture/Map.tcNM"), "Other", &[("TMain", "Main")]);
        assert_eq!(alias, "Aliases.Other.Main");
        assert!(all.contains("Aliases.APP.FormA.Accept") && all.contains("Aliases.Other.Main"), "{all}");
        assert_eq!(enter(&text, "other", &[("TMain", "Main"), ("TEdit", "e")]).0, "Aliases.Other.Main.e");
    }

    #[test]
    fn what_has_no_window_hangs_from_the_form() {
        let t = |class: &str, name: &str, children: Vec<Tree>| Tree { control: Control { class: class.into(), name: name.into() }, children };
        let tree = vec![t("TForm", "F", vec![t("TLabel", "a", vec![]), t("TPanel", "p", vec![t("TLabel", "b", vec![]), t("TEdit", "e", vec![]), t("TPanel", "q", vec![t("TImage", "c", vec![])])])])];
        let done = arranged(tree, &|c| !["TLabel", "TImage"].contains(&c.class.as_str()));
        assert_eq!(done, [t("TForm", "F", vec![t("TLabel", "a", vec![]), t("TPanel", "p", vec![t("TEdit", "e", vec![]), t("TPanel", "q", vec![])]), t("TLabel", "b", vec![]), t("TImage", "c", vec![])])]);
    }

    #[test]
    fn the_map_is_compared_with_what_the_program_has() {
        let t = |class: &str, name: &str, children: Vec<Tree>| Tree { control: Control { class: class.into(), name: name.into() }, children };
        let tree = vec![
            t("TFormA", "FormA", vec![t("TPanel", "Panel1", vec![t("TButton", "btnOk", vec![]), t("TEdit", "z", vec![]), t("TEdit", "", vec![t("TEdit", "a", vec![])])])]),
            t("TFormC", "FormC", vec![t("TPanel", "Box", vec![t("TEdit", "x", vec![])]), t("TLabel", "Box2", vec![])]),
        ];
        let mut doc = Doc::create(std::path::Path::new("m.tcNM"));
        // Only one of them says its class.
        let mut map = include_str!("../tests/fixture/Map.tcNM").to_string();
        let at = map[..map.find("btnOk").unwrap()].rfind("<Property ").unwrap();
        map.insert_str(at, "<Property Name=\"ClassName\">\n<Value Value=\"TOld\" />\n</Property>\n");
        doc.apply(vec![Edit { range: 0..0, text: map }]).unwrap();
        let mut n = 0;
        let mut id = || { n += 1; format!("{{N{n}}}") };
        let (all, edits) = update(&doc, "APP", &tree, None, &mut id).unwrap();
        let said: Vec<String> = all.iter().map(|e| format!("{:?} {} {}", e.path, e.alias, if let News::Class(c) = &e.news { c } else { "new" })).collect();
        assert_eq!(said, [
            "[0, 0, 0] Aliases.APP.FormA.Accept TOld", "[0, 0, 1] Aliases.APP.FormA.z new", "[0, 0, 2, 0] Aliases.APP.FormA.a new",
            "[1] Aliases.APP.FormC new", "[1, 0] Aliases.APP.FormC.Box new", "[1, 0, 0] Aliases.APP.FormC.Box.x new", "[1, 1] Aliases.APP.FormC.Box2 new",
        ]);
        // Chosen one by one: only it, and what contains it.
        let only = |p: &[usize]| p == [1, 0, 0];
        let (some, few) = update(&doc, "APP", &tree, Some(&only), &mut id).unwrap();
        assert_eq!(some.iter().map(|e| e.alias.as_str()).collect::<Vec<_>>(), ["Aliases.APP.FormC", "Aliases.APP.FormC.Box", "Aliases.APP.FormC.Box.x"]);
        doc.apply(few).unwrap();
        assert!(!doc.text().contains("Box2") && doc.text().contains("TOld"));
        doc.undo();
        doc.apply(edits).unwrap();
        let map = Map::read(&doc);
        assert_eq!(map.alias_of(&["FormC", "Box", "x"]), Some("Aliases.APP.FormC.Box.x"));
        assert_eq!(map.alias_of(&["FormA", "Panel1", "", "a"]), Some("Aliases.APP.FormA.a"));
        // Nothing is left to do.
        assert_eq!(update(&doc, "APP", &tree, None, &mut id).unwrap(), (vec![], vec![]));
        // One that the map has directly in the window is the same one, although it is deeper now.
        let moved = |more: Vec<Tree>| vec![t("TFormC", "FormC", [vec![t("TPanel", "Box", vec![t("TLabel", "Box2", vec![]), t("TMemo", "Box2", vec![])])], more].concat())];
        let news = |tree: &[Tree], id: &mut dyn FnMut() -> String| update(&doc, "APP", tree, None, id).unwrap().0.iter().map(|e| (e.path.clone(), e.alias.clone())).collect::<Vec<_>>();
        assert_eq!(news(&moved(vec![]), &mut id), [(vec![0, 0, 1], "Aliases.APP.FormC.Box.Box2".to_string())]);
        // But not when there is one there too.
        assert_eq!(news(&moved(vec![t("TLabel", "Box2", vec![])]), &mut id).len(), 2);
        let m = add(&doc, "APP", &chain(&[("TFormC", "FormC"), ("TPanel", "Box"), ("TLabel", "Box2")]), &mut id).unwrap();
        assert_eq!((m.alias.as_str(), m.edits.len()), ("Aliases.APP.FormC.Box2", 0));
    }

    #[test]
    fn an_object_is_recognised_in_another_way() {
        let property = |n: &str, v: &str| format!("\t\t\t\t\t<Property Name=\"{n}\">\r\n\t\t\t\t\t\t<Value Value=\"{v}\" />\r\n\t\t\t\t\t</Property>\r\n");
        let whole = |name: &str| format!("<Root>\r\n\t<Nodes Name=\"NameMapping\">\r\n\t\t<Children>\r\n\t\t\t<Child Name=\"Sys\" Key=\"{{0}}\">\r\n\t\t\t<Children>\r\n\t\t\t<Child Name=\"App\" Key=\"{{1}}\">\r\n\t\t\t<Children>\r\n\t\t\t\t<Child Name=\"Save\" Key=\"{{2}}\">\r\n\t\t\t\t<Properties>\r\n{}{}\t\t\t\t</Properties>\r\n\t\t\t\t</Child>\r\n\t\t\t</Children>\r\n\t\t\t</Child>\r\n\t\t\t</Children>\r\n\t\t\t</Child>\r\n\t\t</Children>\r\n\t</Nodes>\r\n\t<LogicalNodes Name=\"Aliases\" />\r\n</Root>\r\n",
            property("ClassName", "TButton"), property("ObjectIdentifier", name));
        let mut doc = Doc::create(Path::new("x.tcNM"));
        doc.apply(vec![Edit { range: 0..0, text: whole("btnSave") }]).unwrap();
        let path = ["App", "Save"].map(String::from);
        let of = |name: &str| [("ClassName".to_string(), "TButton".to_string()), ("ObjectIdentifier".into(), name.into())];
        let edits = recognise(&doc, &path, &of("btnSave"), &of("a & b")).unwrap();
        assert_eq!(edits.len(), 1);
        doc.apply(edits).unwrap();
        assert_eq!(doc.text(), whole("a &amp; b"));
        assert!(recognise(&doc, &["App".into(), "Other".into()], &[], &[]).is_err());
        // Done already, and changed by somebody.
        assert_eq!(recognise(&doc, &path, &of("btnSave"), &of("a & b")), Ok(vec![]));
        assert!(recognise(&doc, &path, &of("btnSave"), &of("btnOther")).is_err());
    }
}
