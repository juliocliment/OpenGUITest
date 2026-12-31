//! What the inspector and the recording need of a program with JavaFX, or with Swing, AWT or SWT: its tree with places, its members, and the control that a test would name for
//! what has been touched. The questions and the answers are those of `inspect.rs`.

use super::*;
use crate::java::Made;
use crate::record::{Eyes, Target};
use crate::uia::Seen;
use serde_json::{Value as Json, json};
use std::collections::HashMap;

pub struct Look<'a> {
    rt: &'a Runtime,
    /// The dialogs of Windows that it opens are seen from outside. Their controls have the numbers below `OWN`.
    dialogs: Option<Seen>,
    /// The last control that was pressed.
    last: Option<u32>,
}

/// The first number of the agent.
const OWN: u32 = 0x10000;

/// A control with its place on the screen.
struct Part {
    node: fx::Node,
    spot: Spot,
}

/// Those of TestComplete that are only read, by the classes that have them.
const READS: [(&str, &str); 8] = [
    ("", "Exists VisibleOnScreen JavaFullClassName JavaClassName JavaFXObjectName JavaFXObjectText JavaFXObjectIndex WndClass WndCaption ChildCount"),
    ("TextInputControl ComboBoxBase ChoiceBox Labeled ListView", "wText"), ("TextInputControl", "wSelection"), ("CheckBox ToggleButton", "wState wChecked"), ("ListView ComboBox ChoiceBox TreeView", "wItemCount wItemList wSelectedItem"),
    ("TabPane", "wTabCount wFocusedTab"), ("TableView", "wRowCount wColumnCount"), ("Slider ProgressIndicator Spinner", "wValue"),
];
/// And those that do something.
const DOES: [(&str, &str); 9] = [
    ("MenuBar", "JavaFXMenu"),
    ("", "Click ClickR DblClick HoverMouse Drag WaitProperty"), ("Control", "Keys SetFocus JavaFXPopupMenu"), ("ButtonBase", "ClickButton"), ("TextInputControl ComboBoxBase", "SetText"),
    ("ListView ComboBox ChoiceBox TreeView", "ClickItem"), ("ListView TreeView", "DblClickItem"), ("TabPane", "ClickTab"), ("TableView", "ClickCell DblClickCell wValue"),
];

/// The same, of Swing and AWT.
const SWING_READS: [(&str, &str); 10] = [
    ("", "Exists VisibleOnScreen JavaFullClassName JavaClassName AWTComponentName AWTComponentAccessibleName AWTComponentIndex WndClass WndCaption ChildCount"),
    ("JTextComponent JComboBox TextComponent Choice", "wText"), ("JTextComponent TextComponent", "wSelection"), ("JCheckBox JToggleButton Checkbox", "wState"), ("JRadioButton", "wChecked"), ("JList JComboBox List Choice", "wItemCount wItemList wSelectedItem"),
    ("JTabbedPane", "wTabCount wFocusedTab"), ("JTable", "wRowCount wColumnCount"), ("JSpinner", "wValue"), ("JSlider", "wPosition wMin wMax"),
];
const SWING_DOES: [(&str, &str); 10] = [
    ("JMenuBar", "SwingMenu"),
    ("", "Click ClickR DblClick HoverMouse Drag WaitProperty Keys SetFocus"), ("JComponent", "SwingPopupMenu"), ("AbstractButton Button Checkbox", "ClickButton"), ("JTextComponent TextComponent", "SetText"),
    ("JList JComboBox JTree List Choice", "ClickItem"), ("JList JTree", "DblClickItem"), ("JTree", "ExpandItem CollapseItem"), ("JTabbedPane", "ClickTab"), ("JTable", "ClickCell DblClickCell wValue"),
];

/// The same, of SWT. Only what TestComplete has in them, that is what it has in the controls of Windows: others, as the box that SWT draws, may be used too.
const SWT_READS: [(&str, &str); 13] = [
    ("", "Exists VisibleOnScreen JavaFullClassName JavaClassName WndClass WndCaption Index Handle ChildCount"),
    ("Text Combo", "wText"), ("Text", "wSelection"), ("Button#CHECK Button#TOGGLE", "wState"), ("Button#RADIO", "wChecked"), ("List Combo Table Tree", "wItemCount"), ("List Combo", "wItemList"), ("Combo", "wSelectedItem"),
    ("TabFolder", "wTabCount wFocusedTab"), ("Table", "wColumnCount"), ("Scale", "wPosition wMin wMax"), ("DateTime", "wDate wTime"), ("ToolBar", "wButtonCount"),
];
const SWT_DOES: [(&str, &str); 8] = [
    ("Shell#BAR", "MainMenu"),
    ("", "Click ClickR DblClick HoverMouse Drag WaitProperty Keys SetFocus PopupMenu"), ("Button", "ClickButton"), ("Text Combo", "SetText"),
    ("List Combo Tree Table ToolBar", "ClickItem"), ("List Tree Table", "DblClickItem"), ("Tree", "ExpandItem CollapseItem"), ("TabFolder", "ClickTab"),
];

/// The names of a list that go with these classes.
fn of_classes(list: &'static [(&'static str, &'static str)], kinds: &[String]) -> impl Iterator<Item = &'static str> {
    let has = |c: &str| c.is_empty() || c.split(' ').any(|c| kinds.iter().any(|k| k == c));
    list.iter().filter(move |l| has(l.0)).flat_map(|l| l.1.split(' ')).collect::<Vec<_>>().into_iter()
}

pub fn serve(rt: &Runtime, pid: u32) -> Result<bool, String> {
    crate::inspect::real(|| crate::inspect::attend(&mut Look { rt, dialogs: None, last: None }, pid))
}

fn said(e: Flow) -> String {
    if let Flow::Error(m) = e { m } else { "the request was interrupted".into() }
}

fn area(s: &Spot) -> [i32; 4] {
    [s.x, s.y, s.width, s.height]
}

/// The window over which the mouse is, whole.
fn under(x: i32, y: i32) -> HWND {
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) }
}

impl<'a> Look<'a> {
    pub fn new(rt: &'a Runtime) -> Look<'a> {
        Look { rt, dialogs: None, last: None }
    }

    fn all(&self) -> Res<Vec<Part>> {
        let trees = fx::trees(self.rt, vec![s("look")])?;
        let mut spots: HashMap<u32, Spot> = trees.iter().flat_map(|t| t.list()).filter_map(|n| Some((n.list()[0].int() as u32, fx::spot(n.list().last()?.list()).0))).collect();
        let (mut out, mut at): (Vec<Part>, HashMap<usize, usize>) = Default::default();
        // What Windows puts inside of a control is of that control, and its dialogs are seen from outside.
        for (i, mut node) in fx::in_windows(self.rt, &trees).into_iter().enumerate() {
            node.parent = node.parent.and_then(|p| at.get(&p).copied());
            let own = if node.part { node.parent } else { spots.remove(&node.number).map(|spot| { out.push(Part { node, spot }); out.len() - 1 }) };
            own.map(|o| at.insert(i, o));
        }
        Ok(out)
    }

    fn kinds(&self, n: u32) -> Vec<String> {
        let all = fx::tell(self.rt, vec![s("kinds"), Val::Obj(n)]).map(|v| v.list().to_vec()).unwrap_or_default();
        all.iter().map(Val::str).filter(|c| c.starts_with("java") || c.starts_with("org.eclipse.swt.")).map(|c| fx::short(c).to_string()).collect()
    }

    /// How the map would recognise it (`mapping::Control`).
    fn in_map(&self, all: &[Part], i: usize) -> Json {
        let own = &all[i].node;
        let twin = all.iter().filter(|p| own.twin(&p.node)).count() > 1;
        json!({"class": format!("{}:{}/{}/{}/{}", match fx::made(self.rt, own.number) { Made::JavaFX => "JavaFX", Made::Swing => "Swing", Made::Swt => "SWT" }, own.class, own.index, if twin { "twin" } else { "" }, own.id), "name": own.text})
    }

    /// The property with the text of a control.
    fn said_by(&self, n: u32) -> &'static str {
        match fx::made(self.rt, n) { Made::JavaFX => "JavaFXObjectText", Made::Swing => "AWTComponentAccessibleName", Made::Swt => "WndCaption" }
    }

    fn node(&self, all: &[Part], i: usize, hidden: bool, depth: u64) -> Option<Json> {
        let Part { node, spot } = &all[i];
        if !spot.visible && !hidden {
            return None;
        }
        let inside: Vec<usize> = (0..all.len()).filter(|k| all[*k].node.parent == Some(i)).collect();
        let children: Vec<Json> = if depth <= 1 { vec![] } else { inside.iter().filter_map(|k| self.node(all, *k, hidden, depth - 1)).collect() };
        Some(json!({
            "object": node.number, "class": node.short(), "name": node.id, "text": node.text, "x": spot.x, "y": spot.y, "width": spot.width, "height": spot.height, "visible": spot.visible,
            "enabled": spot.enabled, "map": self.in_map(all, i), "children": children, "more": depth <= 1 && !inside.is_empty(),
        }))
    }

    /// The deepest control that is seen at a point.
    fn deepest(&self, all: &[Part], x: i32, y: i32) -> Option<usize> {
        let top = under(x, y);
        let has = |i: &usize| { let s = &all[*i].spot; s.visible && (s.x..s.x + s.width).contains(&x) && (s.y..s.y + s.height).contains(&y) };
        let mut at = (0..all.len()).find(|i| all[*i].node.parent.is_none() && all[*i].spot.window == top)?;
        // The last ones are drawn over the first; in Swing and SWT, the first over the last.
        loop {
            let mut inside = (0..all.len()).filter(|i| all[*i].node.parent == Some(at)).filter(has);
            match if !fx::javafx(self.rt, all[at].node.number) { inside.next() } else { inside.next_back() } {
                Some(i) => at = i,
                // Something of AWT that is inside of one of SWT.
                None => match (0..all.len()).filter(|i| all[*i].node.parent.is_none() && unsafe { IsChild(all[at].spot.window, all[*i].spot.window) }.as_bool()).find(has) {
                    Some(i) => at = i,
                    None => return Some(at),
                },
            }
        }
    }

    fn about(&self, all: &[Part], i: usize) -> Json {
        let (mut chain, mut at) = (Vec::new(), Some(i));
        while let Some(k) = at {
            chain.insert(0, self.in_map(all, k));
            at = all[k].node.parent;
        }
        json!({"object": all[i].node.number, "area": area(&all[i].spot), "chain": chain, "twin": false, "windowed": true})
    }

    /// The control that a step has to name for one that has been touched: a cell is of its list, and the arrow of a box, of the box.
    fn target(&self, all: &[Part], touched: usize) -> Target {
        if fx::swing(self.rt, all[touched].node.number) {
            return self.swing_target(all, touched);
        }
        if fx::swt(self.rt, all[touched].node.number) {
            return self.swt_target(all, touched);
        }
        let kinds = |i: usize| self.kinds(all[i].node.number);
        let is = |k: &[String], names: &[&str]| k.iter().any(|k| names.contains(&k.as_str()));
        let first = kinds(touched);
        let (mut found, mut kind, mut at) = (touched, "other", Some(touched));
        // What unfolds is in a window of its own, that is not a stage.
        let mut top = touched;
        while let Some(p) = all[top].node.parent {
            top = p;
        }
        let apart = !is(&kinds(top), &["Stage"]);
        while let Some(i) = at {
            let k = kinds(i);
            let own = match () {
                _ if is(&k, &["CheckBox"]) => "check",
                _ if is(&k, &["TextInputControl"]) => "edit",
                _ if is(&k, &["ComboBoxBase", "ChoiceBox"]) => "combo",
                _ if is(&k, &["ButtonBase"]) => "button",
                _ if is(&k, &["ListView"]) && apart => "unfolded",
                _ if is(&k, &["ListView", "TreeView"]) => "list",
                _ if is(&k, &["TableView"]) => "grid",
                // The titles are labels directly in it; what a page has is there too, but lower than them.
                _ if is(&k, &["TabPane"]) && is(&first, &["Label"]) && all[touched].node.parent == Some(i) && self.title(all, i, touched) => "tabs",
                _ if is(&k, &["Window"]) => "form",
                _ => "",
            };
            // A window is only itself.
            if !own.is_empty() && (own != "form" || i == touched) {
                (found, kind) = (i, own);
                break;
            }
            at = all[i].node.parent;
        }
        Target { object: all[found].node.number, kind, about: self.about(all, found) }
    }

    fn swing_target(&self, all: &[Part], touched: usize) -> Target {
        let mut up = vec![(touched, self.kinds(all[touched].node.number))];
        while let Some(p) = all[up.last().unwrap().0].node.parent {
            up.push((p, self.kinds(all[p].node.number)));
        }
        let is = |k: &[String], names: &[&str]| k.iter().any(|k| names.contains(&k.as_str()));
        let own_button = |i: usize| fx::own_button(self.rt, all[i].node.number).is_some();
        // A box has a button and, when it can be written in, an edit; what it unfolds is a list in a menu.
        let unfolded = up.iter().any(|(_, k)| is(k, &["JPopupMenu"]));
        let whole = up.iter().find(|(_, k)| is(k, &["JComboBox"])).map(|(i, _)| (*i, "combo"));
        let (found, kind) = whole.or_else(|| up.iter().find_map(|(i, k)| {
            let own = match () {
                // For TestComplete it is only something that can be clicked.
                _ if is(k, &["AbstractButton"]) && own_button(*i) => "own button",
                _ if is(k, &["JCheckBox", "Checkbox"]) => "check",
                _ if is(k, &["JTextComponent", "TextComponent"]) => "edit",
                _ if is(k, &["Choice"]) => "combo",
                _ if is(k, &["AbstractButton", "Button"]) => "button",
                _ if is(k, &["JList"]) && unfolded => "unfolded",
                _ if is(k, &["JList", "List", "JTree"]) => "list",
                _ if is(k, &["JTable"]) => "grid",
                // Its titles are not controls: what is touched is itself.
                _ if is(k, &["JTabbedPane"]) && *i == touched => "tabs",
                _ if is(k, &["Window"]) && *i == touched => "form",
                _ => return None,
            };
            Some((*i, own))
        })).unwrap_or((touched, "other"));
        Target { object: all[found].node.number, kind, about: self.about(all, found) }
    }

    /// As TestComplete uses them: the box that SWT draws is one of text and a button, that unfold a list in a window of its own, and in a counter only keys can be typed.
    fn swt_target(&self, all: &[Part], touched: usize) -> Target {
        let k = self.kinds(all[touched].node.number);
        let is = |names: &[&str]| k.iter().any(|k| names.contains(&k.as_str()));
        let kind = match () {
            _ if is(&["Button#CHECK"]) => "check",
            _ if is(&["Text"]) => "edit",
            _ if is(&["Combo"]) => "combo",
            _ if is(&["Button"]) => "button",
            _ if is(&["List", "Tree", "Table"]) => "list",
            _ if is(&["TabFolder"]) => "tabs",
            _ if is(&["Shell"]) => "form",
            _ => "other",
        };
        Target { object: all[touched].node.number, kind, about: self.about(all, touched) }
    }

    /// An entry of an open menu, with the control that has it; or one of a bar, that by itself does nothing.
    fn menu_at(&self, all: &[Part], x: i32, y: i32) -> Option<Target> {
        // Those of SWT are of Windows, and the recorder itself knows them.
        let under_it = self.deepest(all, x, y);
        if under_it.is_some_and(|i| fx::swt(self.rt, all[i].node.number)) {
            return None;
        }
        let touched = |i: usize, menu: &str, member: &str| {
            let mut about = self.about(all, i);
            (about["menu"], about["member"]) = (json!(menu), json!(member));
            Target { object: all[i].node.number, kind: "other", about }
        };
        if under_it.is_some_and(|i| fx::swing(self.rt, all[i].node.number)) {
            let Val::List(found) = fx::tell(self.rt, vec![s("menuof"), Val::Obj(all[under_it?].node.number)]).ok()? else { return None };
            let of = if let Val::Obj(o) = found[0] { Some(o) } else { self.last };
            let owner = all.iter().position(|p| Some(p.node.number) == of)?;
            return Some(touched(owner, if found[3] == Val::Bool(true) { "" } else { found[2].str() }, if found[1] == Val::Bool(true) { "SwingMenu" } else { "SwingPopupMenu" }));
        }
        let window = under(x, y);
        let (mut area, mut at) = (windows::Win32::Foundation::RECT::default(), POINT { x, y });
        let inside = unsafe { GetClientRect(window, &mut area).is_ok() && ScreenToClient(window, &mut at).as_bool() } && area.right > 0 && area.bottom > 0;
        if let Some(Val::List(found)) = inside.then(|| fx::tell(self.rt, vec![s("menuat"), Val::Int(window.0 as isize as i64), Val::Float(f64::from(at.x) / f64::from(area.right)), Val::Float(f64::from(at.y) / f64::from(area.bottom))]).ok()).flatten() {
            // One that the program unfolds by itself is of what was pressed before.
            let of = if let Val::Obj(o) = found[0] { Some(o) } else { self.last };
            let owner = all.iter().position(|p| Some(p.node.number) == of)?;
            let path = if found[3] == Val::Bool(true) { "" } else { found[2].str() };
            return Some(touched(owner, path, if found[1] == Val::Bool(true) { "JavaFXMenu" } else { "JavaFXPopupMenu" }));
        }
        let mut up = self.deepest(all, x, y);
        while let Some(i) = up {
            if fx::is_bar(self.rt, all[i].node.number) {
                return Some(touched(i, "", "JavaFXMenu"));
            }
            up = all[i].node.parent;
        }
        None
    }

    /// Whether a label is the title of one of the tabs.
    fn title(&self, all: &[Part], tabs: usize, label: usize) -> bool {
        let names = fx::items(self.rt, all[tabs].node.number).unwrap_or_default();
        // Those of the header are the last ones.
        let labels: Vec<usize> = (0..all.len()).filter(|i| all[*i].node.parent == Some(tabs) && all[*i].node.class == all[label].node.class).collect();
        labels.iter().rev().take(names.len()).any(|i| *i == label) && names.contains(&all[label].node.text)
    }

    fn dialogs(&mut self) -> Option<&mut Seen> {
        let pid = self.rt.agent.borrow().as_ref()?.pid;
        if self.dialogs.is_none() {
            self.dialogs = Seen::new(pid).ok();
        }
        self.dialogs.as_mut()
    }

    fn dialog(&mut self, o: u32) -> Option<&mut Seen> {
        if o < OWN { self.dialogs.as_mut() } else { None }
    }

    fn text_of(&self, o: u32, what: &str) -> Option<Val> {
        fx::tell(self.rt, vec![s(what), Val::Obj(o)]).ok().filter(|v| *v != Val::Nil)
    }

    fn shown(v: Val) -> Json {
        match v {
            Val::Obj(o) => json!({"value": null, "object": o}),
            Val::Nil => json!({"value": "", "object": null}),
            v => json!({"value": to_value(v).text(), "object": null}),
        }
    }

    pub fn members(&self, o: u32) -> Res<Json> {
        let kinds = self.kinds(o);
        let me = fx::Control(o);
        let row = |name: &str, kind: &str, class: &str, sort: &str, writable: bool, value: Json, params: Vec<Json>, result: &str| {
            json!({"name": name, "kind": kind, "class": class, "type": sort, "writable": writable, "value": value["value"], "object": value["object"], "params": params, "result": result})
        };
        let mut out = Vec::new();
        for m in fx::tell(self.rt, vec![s("members"), Val::Obj(o)])?.list() {
            let m = m.list();
            let method = m[1].str() == "method";
            let params = m[6].list().iter().enumerate().map(|(i, p)| json!({"name": format!("p{}", i + 1), "type": p.str(), "var": false})).collect();
            out.push(row(m[0].str(), m[1].str(), m[2].str(), if method { "" } else { m[3].str() }, m[4] == Val::Bool(true), if method { Json::Null } else { Self::shown(m[5].clone()) }, params, if method { m[3].str() } else { "" }));
        }
        // Only a control, a scene and a window have those of the tests.
        if fx::is(self.rt, o, Kind::Control) {
            let (reads, does) = self.lists(o);
            for name in of_classes(reads, &kinds) {
                let value = super::member(self.rt, &me, Place::Java(o), name, &[]).map_or(Json::Null, |v| json!({"value": v.text(), "object": null}));
                out.push(row(name, "testcomplete", "TestComplete", "", false, value, vec![], ""));
            }
            let own = fx::own_button(self.rt, o).is_some();
            for name in of_classes(does, &kinds).filter(|n| !own || *n != "ClickButton") {
                out.push(row(name, "testcomplete", "TestComplete", "", false, Json::Null, vec![], ""));
            }
        }
        Ok(Json::Array(out))
    }

    /// What it has of TestComplete: what is read and what does something.
    #[allow(clippy::type_complexity)]
    fn lists(&self, n: u32) -> (&'static [(&'static str, &'static str)], &'static [(&'static str, &'static str)]) {
        match fx::made(self.rt, n) { Made::JavaFX => (&READS, &DOES), Made::Swing => (&SWING_READS, &SWING_DOES), Made::Swt => (&SWT_READS, &SWT_DOES) }
    }

    /// Reads a member, and never does anything.
    fn read(&self, o: u32, path: &str) -> Res<Json> {
        let steps: Vec<&str> = path.split('.').map(str::trim).collect();
        let (last, before) = steps.split_last().unwrap_or((&"", &[]));
        let mut at = o;
        for step in before {
            let Val::Obj(next) = fx::tell(self.rt, vec![s("read"), Val::Obj(at), s(step)])? else { return fail(format!("'{step}' is not an object")) };
            at = next;
        }
        // The inspector asks this to know how it is told from others.
        let last = if last.eq_ignore_ascii_case("caption") { self.said_by(at) } else { last };
        if self.lists(at).0.iter().flat_map(|r| r.1.split(' ')).any(|r| r.eq_ignore_ascii_case(last)) && fx::is(self.rt, at, Kind::Control) {
            return Ok(json!({"value": super::member(self.rt, &fx::Control(at), Place::Java(at), last, &[])?.text(), "object": null}));
        }
        fx::tell(self.rt, vec![s("read"), Val::Obj(at), s(last)]).map(Self::shown)
    }

    fn answer_own(&mut self, q: &Json) -> Res<Json> {
        let object = || q["object"].as_u64().and_then(|o| u32::try_from(o).ok()).ok_or_else(|| Flow::Error("the object is missing".into()));
        let number = |k: &str| q[k].as_i64().unwrap_or(0) as i32;
        Ok(match q["do"].as_str().unwrap_or("") {
            "tree" => {
                let (all, hidden, depth) = (self.all()?, q["hidden"].as_bool().unwrap_or(false), q["depth"].as_u64().unwrap_or(u64::MAX));
                let from = if q["object"].is_null() { None } else {
                    let o = object()?;
                    Some(all.iter().position(|p| p.node.number == o).ok_or_else(|| Flow::Error(GONE.into()))?)
                };
                Json::Array((0..all.len()).filter(|i| all[*i].node.parent == from).filter_map(|i| self.node(&all, i, hidden, depth)).collect())
            }
            "members" => self.members(object()?)?,
            "get" => self.read(object()?, q["member"].as_str().unwrap_or(""))?,
            "at" => {
                let all = self.all()?;
                self.deepest(&all, number("x"), number("y")).map_or(Json::Null, |i| self.about(&all, i))
            }
            "where" => {
                let spot = fx::describe(self.rt, object()?)?;
                json!({"area": area(&spot), "visible": spot.visible})
            }
            "picture" => {
                let spot = fx::describe(self.rt, object()?)?;
                let pid = self.rt.agent.borrow().as_ref().map_or(0, |a| a.pid);
                let png = Some(spot).filter(|s| s.visible).zip(crate::screen::capture(pid)).and_then(|(s, p)| p.part([s.x, s.y, s.width, s.height])?.png());
                png.map_or(Json::Null, |p| json!({"png": p.iter().map(|b| format!("{b:02x}")).collect::<String>()}))
            }
            "rows" => {
                let (columns, rows) = fx::whole_table(self.rt, object()?)?;
                json!({"columns": columns, "rows": rows})
            }
            "store" => {
                let own: std::rc::Rc<dyn crate::value::Object> = std::rc::Rc::new(fx::Control(object()?));
                crate::inspect::stored(self.rt, &own, q)?
            }
            other => return fail(format!("unknown request '{other}'")),
        })
    }
}

fn in_dialog(window: HWND) -> bool {
    window_class(unsafe { GetAncestor(window, GA_ROOT) }) == "#32770"
}

impl crate::inspect::Program for Look<'_> {
    fn answer(&mut self, q: &Json) -> Result<Json, String> {
        let point = || under(q["x"].as_i64().unwrap_or(0) as i32, q["y"].as_i64().unwrap_or(0) as i32);
        if q["do"] == "at" && in_dialog(point()) {
            return self.dialogs().map_or(Ok(Json::Null), |d| d.answer(q));
        }
        if let Some(d) = q["object"].as_u64().and_then(|o| self.dialog(o as u32)) {
            return d.answer(q);
        }
        self.answer_own(q).map_err(said)
    }
}

impl Eyes for Look<'_> {
    fn at(&mut self, x: i32, y: i32) -> Option<(Target, (i64, i64))> {
        if in_dialog(under(x, y)) {
            return self.dialogs()?.at(x, y);
        }
        let all = self.all().ok()?;
        if let Some(t) = self.menu_at(&all, x, y) {
            return Some((t, (0, 0)));
        }
        let target = self.target(&all, self.deepest(&all, x, y)?);
        let spot = &all.iter().find(|p| p.node.number == target.object)?.spot;
        // In the measures of a screen without scale, as the tests use it.
        let scale = 96.0 / f64::from(unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(spot.window) }.max(96));
        let part = |n: i32| (f64::from(n) * scale).round() as i64;
        let inside = (part(x - spot.x), part(y - spot.y));
        self.last = Some(target.object);
        Some((target, inside))
    }
    fn focused(&mut self) -> Option<Target> {
        if in_dialog(unsafe { GetForegroundWindow() }) {
            return self.dialogs()?.focused();
        }
        let Val::Obj(o) = fx::tell(self.rt, vec![s("focused")]).ok()? else { return None };
        let all = self.all().ok()?;
        let i = all.iter().position(|p| p.node.number == o)?;
        Some(self.target(&all, i))
    }
    fn text(&mut self, o: u32) -> Option<String> {
        if let Some(d) = self.dialog(o) {
            return d.text(o);
        }
        self.text_of(o, "text").map(|v| v.str().to_string())
    }
    fn secret(&mut self, o: u32) -> bool {
        if let Some(d) = self.dialog(o) {
            return d.secret(o);
        }
        fx::hides(self.rt, o)
    }
    fn unfolded(&mut self, o: u32) -> bool {
        if let Some(d) = self.dialog(o) {
            return d.unfolded(o);
        }
        self.text_of(o, "unfolded") == Some(Val::Bool(true))
    }
    fn checked(&mut self, o: u32) -> Option<bool> {
        if let Some(d) = self.dialog(o) {
            return d.checked(o);
        }
        fx::checked(self.rt, o).ok().map(|n| n != 0)
    }
    fn item(&mut self, o: u32) -> Option<Json> {
        if let Some(d) = self.dialog(o) {
            return d.item(o);
        }
        self.text_of(o, "chosen").map(|v| if let Val::Int(i) = v { json!(i) } else { json!(v.str()) })
    }
    fn page(&mut self, o: u32) -> Option<String> {
        if let Some(d) = self.dialog(o) {
            return d.page(o);
        }
        let i = usize::try_from(self.text_of(o, "selected")?.int()).ok()?;
        fx::items(self.rt, o).ok()?.into_iter().nth(i)
    }
    fn cell(&mut self, o: u32) -> Option<(i64, i64)> {
        if let Some(d) = self.dialog(o) {
            return d.cell(o);
        }
        self.text_of(o, "cellchosen").map(|v| (v.list()[0].int(), v.list()[1].int()))
    }
    fn calm(&mut self) {
        // The click itself has not got to the program yet when it is asked for.
        std::thread::sleep(Duration::from_millis(60));
        fx::quiet(self.rt);
    }
    fn window(&mut self, window: HWND) -> Option<Target> {
        let all = self.all().ok()?;
        match all.iter().position(|p| p.node.parent.is_none() && p.spot.window == window) {
            Some(i) => Some(Target { object: all[i].node.number, kind: "form", about: self.about(&all, i) }),
            None => self.dialogs()?.window(window),
        }
    }
    fn worth(&mut self, t: &Target) -> Option<(&'static str, Json)> {
        let o = t.object;
        if let Some(d) = self.dialog(o) {
            return d.worth(t);
        }
        match t.kind {
            "edit" | "combo" => return self.text(o).map(|v| ("wText", json!(v))),
            "check" => return fx::checked(self.rt, o).ok().map(|v| ("wState", json!(v))),
            // Those of SWT do not say in that way what is chosen.
            "list" if fx::swt(self.rt, o) => if let Some(n) = fx::items(self.rt, o).ok().filter(|_| !self.kinds(o).iter().any(|k| k == "Tree")) { return Some(("wItemCount", json!(n.len()))); },
            "list" => if let Some(v @ Json::String(_)) = self.item(o) { return Some(("wText", v)); },
            "grid" => return fx::whole_table(self.rt, o).ok().map(|t| ("wRowCount", json!(t.1.len()))),
            _ => {}
        }
        let kinds = self.kinds(o);
        if kinds.iter().any(|k| k == "Button#RADIO") {
            return fx::checked(self.rt, o).ok().map(|v| ("wChecked", json!(v != 0)));
        }
        if kinds.iter().any(|k| ["ToggleButton", "JToggleButton", "Button#TOGGLE"].contains(&k.as_str())) {
            return fx::checked(self.rt, o).ok().map(|v| ("wState", json!(v)));
        }
        let text = if kinds.iter().any(|k| ["Labeled", "JLabel", "AbstractButton", "Label", "Button"].contains(&k.as_str())) { self.text(o).filter(|t| !t.is_empty()) } else { None };
        // What it is compared with is the text of its window, that may end its lines in another way than Java.
        let text = if fx::swt(self.rt, o) { text.and_then(|_| fx::says(self.rt, o, "WndCaption")).filter(|t| !t.is_empty()) } else { text };
        Some(text.map_or(("VisibleOnScreen", json!(true)), |t| (self.said_by(o), json!(t))))
    }
}
