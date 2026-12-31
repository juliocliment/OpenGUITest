//! Controls of the programs with JavaFX, and with Swing or AWT, seen from the inside: the agent of `agent/java` says which ones there are and what they have. How
//! they are looked for and how they are named is decided here, as TestComplete does (measured with its version 15.86).

use super::*;
use openguitest_formats::mapping::java_method;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::ClientToScreen;

/// One request to the agent. While the program is busy, it is repeated.
pub(super) fn tell(rt: &Runtime, request: Vec<Val>) -> Res<Val> {
    patiently(rt, |a| a.ask_java(request.clone()))
}

/// Whether the program that is being used is one of these, and is already seen from the inside.
pub(super) fn inside(rt: &Runtime) -> bool {
    rt.agent.borrow().as_ref().is_some_and(|a| a.java.is_some() && a.alive())
}

/// Whether it is of Swing or AWT: they are not called as those of JavaFX, nor have the same classes.
pub(super) fn swing(rt: &Runtime) -> bool {
    rt.agent.borrow().as_ref().is_some_and(|a| a.java.is_some() && a.swing)
}

/// A control of AWT that Windows draws, as a button or a list: it is used as any other one of Windows.
pub(super) fn native(rt: &Runtime, n: u32) -> Option<Place> {
    const DRAWN: [&str; 8] = ["Button", "Checkbox", "Choice", "List", "TextField", "TextArea", "Label", "Scrollbar"];
    let of = |c: &Val| c.str().strip_prefix("java.awt.").is_some_and(|c| DRAWN.contains(&c));
    if !swing(rt) || !tell(rt, vec![s("kinds"), Val::Obj(n)]).is_ok_and(|v| v.list().iter().any(of)) {
        return None;
    }
    describe(rt, n).ok().map(|s| s.window).filter(|h| !h.is_invalid()).map(|h| plain(rt, h))
}

/// A key of Windows, or a character with its key when it has one, with Shift, Ctrl and Alt (1, 2, 4).
pub(super) fn key(rt: &Runtime, n: u32, code: usize, text: &str, held: i64) -> Res<()> {
    tell(rt, vec![s("key"), Val::Obj(n), Val::Int(code as i64), s(text), Val::Int(held)]).map(|_| ())
}

/// How one is looked for, `JavaFXObject`, and its properties: its name, its text and its position.
fn words(swing: bool) -> [&'static str; 3] {
    if swing { ["AWTComponentName", "AWTComponentAccessibleName", "AWTComponentIndex"] } else { ["JavaFXObjectName", "JavaFXObjectText", "JavaFXObjectIndex"] }
}

/// One of the tree of the program.
pub(super) struct Node {
    pub number: u32,
    /// Position in the list of the one that contains it.
    pub parent: Option<usize>,
    pub class: String,
    pub id: String,
    pub text: String,
    pub index: i64,
    visible: bool,
}

impl Node {
    /// As the agent gives it.
    pub fn read(n: &[Val]) -> Node {
        Node {
            number: n[0].int() as u32, parent: usize::try_from(n[1].int()).ok(), class: n[2].str().into(), id: n[3].str().into(), text: n[4].str().into(),
            index: n[5].int(), visible: n[6] == Val::Bool(true),
        }
    }

    pub fn short(&self) -> &str {
        short(&self.class)
    }

    /// What tells it apart, when it is one of the properties of TestComplete for this.
    fn say(&self, property: &str) -> Option<String> {
        Some(match property.to_ascii_lowercase().as_str() {
            "javafullclassname" => self.class.clone(),
            "javaclassname" => self.short().into(),
            "javafxobjectname" | "awtcomponentname" => self.id.clone(),
            "javafxobjecttext" | "awtcomponentaccessiblename" => self.text.clone(),
            "javafxobjectindex" | "awtcomponentindex" => self.index.to_string(),
            "visible" => if self.visible { "True" } else { "False" }.into(),
            _ => return None,
        })
    }
}

pub(super) fn short(class: &str) -> &str {
    class.rsplit('.').next().unwrap_or(class)
}

/// The controls inside one, that goes the first, or all the windows of the program with what they have.
fn all(rt: &Runtime, from: Option<u32>) -> Res<Vec<Node>> {
    let list = tell(rt, vec![s("all"), from.map_or(Val::Nil, Val::Obj)])?;
    Ok(list.list().iter().map(|n| Node::read(n.list())).collect())
}

/// The windows of the program, by their number.
pub(super) fn windows(rt: &Runtime) -> Res<Vec<u32>> {
    let all = all(rt, None)?;
    Ok(children(&all, None).map(|i| all[i].number).collect())
}

/// Those directly inside another one, or the windows, as TestComplete goes through them: the last one first.
fn children(all: &[Node], parent: Option<usize>) -> impl Iterator<Item = usize> {
    (0..all.len()).rev().filter(move |i| all[*i].parent == parent && Some(*i) != parent)
}

fn suits(rt: &Runtime, n: &Node, wanted: &[(String, String)]) -> bool {
    wanted.iter().all(|(property, value)| match n.say(property) {
        Some(has) => matches_pattern(value, &has),
        None => value_of(rt, n.number, property).is_some_and(|has| matches_pattern(value, &has)),
    })
}

/// Any other property, as a text.
fn value_of(rt: &Runtime, n: u32, name: &str) -> Option<String> {
    let low = name.to_ascii_lowercase();
    if low == "wndclass" || low == "wndcaption" {
        let h = describe(rt, n).ok()?.window;
        return Some(if low == "wndclass" { window_class(h) } else { window_text(h) });
    }
    let me = Control(n);
    member(rt, &me, n, &low, &[]).unwrap_or_else(|| property(rt, &me, n, name, &[])).ok().map(|v| v.text())
}

/// What tells a control apart, or any other of its properties.
pub(super) fn says(rt: &Runtime, n: u32, name: &str) -> Option<String> {
    all(rt, None).ok()?.iter().find(|x| x.number == n)?.say(name).or_else(|| value_of(rt, n, name))
}

/// Follows a chain of the map from the windows, each one directly inside the one before.
pub(super) fn find(rt: &Runtime, chain: &[&MapNode]) -> Res<Option<Place>> {
    fn follow(rt: &Runtime, all: &[Node], from: Option<usize>, chain: &[&MapNode]) -> Option<usize> {
        let (first, rest) = chain.split_first()?;
        children(all, from).filter(|i| suits(rt, &all[*i], &first.criteria)).find_map(|i| if rest.is_empty() { Some(i) } else { follow(rt, all, Some(i), rest) })
    }
    let all = all(rt, None)?;
    Ok(follow(rt, &all, None, chain).map(|i| Place::Java(all[i].number)))
}

/// `JavaFXObject('id')` or `JavaFXObject('Button', 'Save', 2)`: class, text and position.
pub(super) fn child(rt: &Runtime, from: Option<u32>, a: &[Value]) -> Res<Option<Place>> {
    let all = all(rt, from)?;
    let text = |i: usize| a.get(i).map(Value::text);
    let wanted: Vec<(String, String)> = match a.len() {
        0 => return fail("the name of the object is missing"),
        1 => vec![(words(swing(rt))[0].into(), text(0).unwrap())],
        _ => {
            let class = text(0).unwrap();
            let property = if class.contains('.') { "JavaFullClassName" } else { "JavaClassName" };
            [(property, Some(class)), (words(swing(rt))[1], text(1)), (words(swing(rt))[2], text(2))].into_iter().filter_map(|(k, v)| Some((k.to_string(), v?))).collect()
        }
    };
    Ok(children(&all, from.map(|_| 0)).find(|i| suits(rt, &all[*i], &wanted)).map(|i| Place::Java(all[i].number)))
}

/// First control with those values, for `FindChild`: those that are nearer go first.
pub(super) fn with_properties(rt: &Runtime, from: Option<u32>, wanted: &[(String, String)], depth: i64) -> Res<Option<Place>> {
    let all = all(rt, from)?;
    let mut level: Vec<usize> = children(&all, from.map(|_| 0)).collect();
    for _ in 0..depth.max(1) {
        if let Some(i) = level.iter().find(|i| suits(rt, &all[**i], wanted)) {
            return Ok(Some(Place::Java(all[*i].number)));
        }
        level = level.iter().flat_map(|i| children(&all, Some(*i))).collect();
        if level.is_empty() {
            break;
        }
    }
    Ok(None)
}

/// Where something is in its scene, in the units of JavaFX, and how many pixels of the screen each one is.
pub(super) struct Within {
    x: f64,
    y: f64,
    across: f64,
    down: f64,
}

fn located(rt: &Runtime, n: u32) -> Res<(Spot, Within)> {
    Ok(spot(tell(rt, vec![s("describe"), Val::Obj(n)])?.list()))
}

/// The same, of what the agent says.
pub(super) fn spot(d: &[Val]) -> (Spot, Within) {
    let real = |i: usize| match d[i] { Val::Float(f) => f, _ => 0.0 };
    let (window, yes) = (hwnd(d[0].int() as isize), |i: usize| d[i] == Val::Bool(true));
    let (mut area, mut at) = (RECT::default(), POINT::default());
    // The scene fills its window: how much bigger one is than the other is the scale of the screen.
    let _ = unsafe { GetClientRect(window, &mut area) };
    let _ = unsafe { ClientToScreen(window, &mut at) };
    let scale = |size: i32, scene: f64| if scene > 0.0 && size > 0 { f64::from(size) / scene } else { 1.0 };
    let mut within = Within { x: real(1), y: real(2), across: scale(area.right, real(5)), down: scale(area.bottom, real(6)) };
    let round = |v: f64| v.round() as i32;
    let mut spot = Spot {
        window, x: at.x + round(within.x * within.across), y: at.y + round(within.y * within.down), width: round(real(3) * within.across), height: round(real(4) * within.down),
        visible: yes(7), enabled: yes(8),
    };
    // A window is the whole of it, with its border.
    if yes(10) && unsafe { GetWindowRect(window, &mut area) }.is_ok() {
        spot = Spot { x: area.left, y: area.top, width: area.right - area.left, height: area.bottom - area.top, ..spot };
        (within.x, within.y) = (f64::from(area.left - at.x) / within.across, f64::from(area.top - at.y) / within.down);
    }
    (spot, within)
}

pub(super) fn describe(rt: &Runtime, n: u32) -> Res<Spot> {
    located(rt, n).map(|l| l.0)
}

/// Whether the window of one of Swing or AWT waits for another one that is open.
pub(super) fn waits(rt: &Runtime, n: u32) -> bool {
    let window = || {
        let (all, mut at) = placed(rt, n).ok()?;
        while let Some(up) = all[at].parent {
            at = up;
        }
        describe(rt, all[at].number).ok()
    };
    swing(rt) && window().is_some_and(|w| !w.enabled)
}

pub(super) fn exists(rt: &Runtime, n: u32) -> bool {
    tell(rt, vec![s("exists"), Val::Obj(n)]).is_ok_and(|v| v == Val::Bool(true))
}

pub(super) fn is(rt: &Runtime, n: u32, kind: Kind) -> bool {
    if swing(rt) {
        // Those of AWT after those of Swing.
        let wanted: &[&str] = match kind {
            Kind::Control | Kind::Window => &["Component"],
            Kind::Form => &["Frame", "Dialog"],
            Kind::Button => &["AbstractButton", "Button", "Checkbox"],
            Kind::Edit => &["JTextComponent", "TextComponent"],
            Kind::Combo | Kind::ComboBox => &["JComboBox", "Choice"],
            Kind::List | Kind::ListBox => &["JList", "List"],
            Kind::Grid => &["JTable"],
            Kind::Menu | Kind::MenuItem => return false,
        };
        return tell(rt, vec![s("kinds"), Val::Obj(n)]).is_ok_and(|v| v.list().iter().any(|c| c.str().starts_with("java") && wanted.contains(&short(c.str()))));
    }
    let wanted: &[&str] = match kind {
        Kind::Control => &["Control", "Scene", "Window"],
        Kind::Window => &["Control"],
        Kind::Form => &["Stage"],
        Kind::Button => &["ButtonBase"],
        Kind::Edit => &["TextInputControl"],
        Kind::Combo => &["ComboBoxBase", "ChoiceBox"],
        Kind::ComboBox => &["ComboBox", "ChoiceBox"],
        Kind::List | Kind::ListBox => &["ListView"],
        Kind::Grid => &["TableView"],
        Kind::Menu | Kind::MenuItem => return false,
    };
    tell(rt, vec![s("kinds"), Val::Obj(n)]).is_ok_and(|v| v.list().iter().any(|c| c.str().starts_with("javafx.") && wanted.contains(&short(c.str()))))
}

pub(super) fn hides(rt: &Runtime, n: u32) -> bool {
    tell(rt, vec![s("kinds"), Val::Obj(n)]).is_ok_and(|v| v.list().iter().any(|c| c.str().ends_with("PasswordField")))
}

pub(super) fn focus(rt: &Runtime, n: u32) -> Res<()> {
    tell(rt, vec![s("focus"), Val::Obj(n)])?;
    settle(rt);
    Ok(())
}

/// A button at a point of a control, in pixels, as many times; moving it so much before it is released.
pub(super) fn mouse(rt: &Runtime, n: u32, at: Option<(i32, i32)>, right: bool, times: i64, shift: i64, by: (i32, i32)) -> Res<()> {
    let (spot, within) = located(rt, n)?;
    let (x, y) = at.unwrap_or((spot.width / 2, spot.height / 2));
    let units = |pixels: i32, scale: f64| f64::from(pixels) / scale;
    let keys = [(0x2000, 1), (0x4000, 2), (0x8000, 4)].iter().filter(|k| shift & k.0 != 0).map(|k| k.1).sum();
    // The middle of the pixel, that the rounding does not leave it out of the control.
    let (x, y) = (within.x + units(x, within.across) + 0.5 / within.across, within.y + units(y, within.down) + 0.5 / within.down);
    tell(rt, vec![s("mouse"), Val::Obj(n), Val::Float(x), Val::Float(y), Val::Int(times), Val::Int(keys), Val::Float(units(by.0, within.across)), Val::Float(units(by.1, within.down)), Val::Bool(right)])?;
    rt.unsettled.set(true);
    Ok(())
}

pub(super) fn click(rt: &Runtime, n: u32, at: Option<(i32, i32)>, button: [u32; 3], double: bool, shift: i64) -> Res<()> {
    // One that Windows draws is clicked in its own window, but for the buttons: they look at where the real mouse is.
    if native(rt, n).is_some() && (hand::real(rt) || !is(rt, n, Kind::Button)) {
        let spot = ready(rt, Place::Java(n))?;
        overlapped(rt, &spot, at)?;
        press(rt, &spot, at, button, double, shift)?;
        rt.unsettled.set(true);
        return Ok(());
    }
    let spot = ready(rt, Place::Java(n))?;
    overlapped(rt, &spot, at)?;
    if !hand::real(rt) && (button == LEFT || button == RIGHT) {
        return mouse(rt, n, at, button == RIGHT, if double { 2 } else { 1 }, shift, (0, 0));
    }
    press(rt, &spot, at, button, double, shift)?;
    rt.unsettled.set(true);
    Ok(())
}

pub(super) fn set_text(rt: &Runtime, n: u32, text: &str) -> Res<()> {
    tell(rt, vec![s("settext"), Val::Obj(n), s(text)]).map(|_| ())
}

pub(super) fn items(rt: &Runtime, n: u32) -> Res<Vec<String>> {
    Ok(tell(rt, vec![s("items"), Val::Obj(n)])?.list().iter().map(|v| v.str().to_string()).collect())
}

pub(super) fn checked(rt: &Runtime, n: u32) -> Res<i64> {
    tell(rt, vec![s("state"), Val::Obj(n)]).map(|v| v.int())
}

fn is_tree(rt: &Runtime, n: u32) -> bool {
    tell(rt, vec![s("kinds"), Val::Obj(n)]).is_ok_and(|v| v.list().iter().any(|c| ["javafx.scene.control.TreeView", "javax.swing.JTree"].contains(&c.str())))
}

/// The class of a button of Swing that is of the program, and not one of Java: TestComplete knows a control by what its class is called, and not by what it extends.
pub(super) fn own_button(rt: &Runtime, n: u32) -> Option<String> {
    let kinds = tell(rt, vec![s("kinds"), Val::Obj(n)]).ok()?;
    let own = kinds.list().first()?.str();
    (!own.starts_with("java") && kinds.list().iter().any(|c| c.str() == "javax.swing.AbstractButton")).then(|| own.to_string())
}

/// What a control of Swing is called in the log of TestComplete, when it is not only a button.
pub(super) fn sort_for_log(rt: &Runtime, n: u32) -> &'static str {
    const SORTS: [(&str, &str); 3] = [("javax.swing.JCheckBox", "check"), ("javax.swing.JRadioButton", "radio"), ("javax.swing.JTree", "tree")];
    let Ok(kinds) = tell(rt, vec![s("kinds"), Val::Obj(n)]) else { return "" };
    SORTS.iter().find(|k| kinds.list().iter().any(|c| c.str() == k.0)).map_or("", |k| k.1)
}

/// The name of a tab of Swing that is asked for when it is the one that is seen.
pub(super) fn tab_is_there(rt: &Runtime, n: u32, wanted: &Value) -> Option<String> {
    let all = items(rt, n).ok().filter(|_| swing(rt))?;
    let i = item_index(&all, wanted).ok()? as i64;
    (tell(rt, vec![s("selected"), Val::Obj(n)]).ok()?.int() == i).then(|| all[i as usize].clone())
}

/// The cell of a row, or of a column of it, once it is drawn. It is brought into view.
fn cell(rt: &Runtime, n: u32, row: i64, column: i64) -> Res<u32> {
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    loop {
        match tell(rt, vec![s("cell"), Val::Obj(n), Val::Int(row), Val::Int(column)])? {
            Val::Obj(c) => return Ok(c),
            _ if Instant::now() > limit => return fail("the item is not drawn: the list may be too small"),
            _ => pause(),
        }
    }
}

/// Clicks an item, or a cell of a table, once it is seen. Those of Swing are only drawn: what is known is where they are in their control.
fn click_cell(rt: &Runtime, n: u32, row: i64, column: i64, button: [u32; 3], double: bool, shift: i64) -> Res<()> {
    if !swing(rt) {
        return click(rt, cell(rt, n, row, column)?, None, button, double, shift);
    }
    let area = tell(rt, vec![s("cell"), Val::Obj(n), Val::Int(row), Val::Int(column)])?;
    let [Val::Float(x), Val::Float(y), Val::Float(w), Val::Float(h)] = area.list() else { return fail("the item is not drawn: the list may be too small") };
    let within = located(rt, n)?.1;
    let pixels = |v: f64, scale: f64| (v * scale) as i32;
    // Not in the middle of a very wide one: its text begins at the left.
    click(rt, n, Some((pixels(x + (w / 2.0).min(30.0), within.across), pixels(y + h / 2.0, within.down))), button, double, shift)
}

/// Chooses an item by its text or its position. In a list, with a click in its cell, that is what the program may be waiting for; a list
/// that has to be unfolded does not need it.
pub(super) fn choose(rt: &Runtime, n: u32, wanted: &Value, button: [u32; 3], double: bool, shift: i64) -> Res<()> {
    if let Some(Place::Seen(m)) = native(rt, n) {
        // Java draws their items, and Windows does not know what they say.
        let i = Value::Int(awaited_item(rt, Place::Java(n), wanted)? as i64);
        return seen::choose(rt, m, &i, shift, double);
    }
    ready(rt, Place::Java(n))?;
    let i = match wanted {
        Value::Str(t) if is_tree(rt, n) => row_of(rt, n, t, None)?,
        w => awaited_item(rt, Place::Java(n), w)? as i64,
    };
    if is(rt, n, Kind::Combo) || !is(rt, n, Kind::List) && !is_tree(rt, n) {
        tell(rt, vec![s("select"), Val::Obj(n), Val::Int(i)])?;
        settle(rt);
        return Ok(());
    }
    click_cell(rt, n, i, -1, button, double, shift)
}

/// The row of a tree at the end of `|a|b`; when it is said, unfolding it or folding it.
fn row_of(rt: &Runtime, n: u32, path: &str, open: Option<bool>) -> Res<i64> {
    let steps = path.split('|').filter(|p| !p.is_empty()).map(s).collect();
    tell(rt, vec![s("row"), Val::Obj(n), Val::List(steps), open.map_or(Val::Nil, Val::Bool)]).map(|v| v.int())
}

/// The header of a table and its rows; a list has only one column.
pub(super) fn whole_table(rt: &Runtime, n: u32) -> Res<(Vec<String>, Vec<Vec<String>>)> {
    if !is(rt, n, Kind::Grid) {
        return Ok((vec!["Items".into()], items(rt, n)?.into_iter().map(|t| vec![t]).collect()));
    }
    let texts = |v: &Val| v.list().iter().map(|t| t.str().to_string()).collect::<Vec<_>>();
    let all = tell(rt, vec![s("table"), Val::Obj(n)])?;
    Ok((texts(&all.list()[0]), all.list()[1].list().iter().map(texts).collect()))
}

/// What a table has in a column of a row. `None`: it has no columns.
pub(super) fn cell_of_list(rt: &Runtime, n: u32, row: &Value, wanted: &Value) -> Res<Option<String>> {
    if !is(rt, n, Kind::Grid) {
        return Ok(None);
    }
    in_table(&whole_table(rt, n)?, row, wanted).map(Some)
}

fn in_table((header, rows): &(Vec<String>, Vec<Vec<String>>), row: &Value, wanted: &Value) -> Res<String> {
    let (r, c) = (row.to_int()?, column(header, wanted)?);
    let text = usize::try_from(r).ok().and_then(|r| rows.get(r)).zip(usize::try_from(c).ok()).and_then(|(row, c)| row.get(c));
    text.cloned().ok_or_else(|| Flow::Error(format!("the table has no cell ({r}, {c})")))
}

fn column(header: &[String], wanted: &Value) -> Res<i64> {
    match wanted {
        Value::Str(t) if t.trim().parse::<i64>().is_err() => {
            header.iter().position(|h| h.trim() == t.trim()).map(|i| i as i64).ok_or_else(|| Flow::Error(format!("the table has no column '{t}'")))
        }
        v => v.to_int(),
    }
}

/// An answer of the agent as a value for a script.
fn value(v: Val) -> Value {
    match v {
        Val::Obj(o) => Value::obj(Control(o)),
        v => to_value(v),
    }
}

/// One as the agent has to receive it.
fn given(v: &Value) -> Val {
    match v {
        Value::Obj(o) => o.as_any().downcast_ref::<Control>().map_or_else(|| to_val(v), |c| Val::Obj(c.0)),
        v => to_val(v),
    }
}

/// Its position in the tree, with the tree.
fn placed(rt: &Runtime, n: u32) -> Res<(Vec<Node>, usize)> {
    let all = all(rt, None)?;
    let i = all.iter().position(|x| x.number == n).ok_or_else(|| Flow::Error("the control is no longer there".into()))?;
    Ok((all, i))
}

/// Members of TestComplete. `None`: the usual way of doing it is enough.
/// What is directly inside of one.
pub(super) fn below(rt: &Runtime, n: u32) -> Res<Vec<Place>> {
    all(rt, Some(n)).map(|l| children(&l, Some(0)).map(|i| Place::Java(l[i].number)).collect())
}

pub(super) fn member(rt: &Runtime, me: &dyn Object, n: u32, low: &str, a: &[Value]) -> Option<Res<Value>> {
    let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Empty);
    let int = |i: usize| a.get(i).map_or(0, |v| v.to_int().unwrap_or(0));
    let done = |r: Res<()>| r.map(|_| Value::Empty);
    let number = |what: &str| tell(rt, vec![s(what), Val::Obj(n)]).map(to_value);
    Some(match low {
        "javafullclassname" | "javaclassname" | "javafxobjectname" | "javafxobjecttext" | "javafxobjectindex" | "awtcomponentname" | "awtcomponentaccessiblename" | "awtcomponentindex" => placed(rt, n).map(|(all, i)| match low {
            "javafxobjectindex" | "awtcomponentindex" => Value::Int(all[i].index),
            _ => Value::str(all[i].say(low).unwrap_or_default()),
        }),
        // Its own, whatever that of what contains it: what can really be seen is VisibleOnScreen.
        "visible" => placed(rt, n).map(|(all, i)| Value::Bool(all[i].visible)),
        "enabled" => describe(rt, n).map(|s| Value::Bool(s.enabled)),
        "wtext" | "contenttext" => number("text"),
        "gettext" if a.is_empty() => number("text"),
        "clickitem" | "selectitem" => done(choose(rt, n, &arg(0), LEFT, false, int(1))),
        "dblclickitem" => done(choose(rt, n, &arg(0), LEFT, true, int(1))),
        "clickitemr" => done(choose(rt, n, &arg(0), RIGHT, false, int(1))),
        "expanditem" | "collapseitem" => done(row_of(rt, n, &arg(0).text(), Some(low == "expanditem")).map(|_| settle(rt))),
        "clicktab" | "settabindex" => done(choose(rt, n, &arg(0), LEFT, false, 0)),
        "wselecteditem" | "itemindex" | "wselectedtab" | "wfocusedtab" => number("selected"),
        "wtabcount" => items(rt, n).map(|l| Value::Int(l.len() as i64)),
        "wtabcaption" => items(rt, n).and_then(|l| l.get(int(0) as usize).map(Value::str).ok_or_else(|| Flow::Error("there is no such tab".into()))),
        "wrowcount" => whole_table(rt, n).map(|t| Value::Int(t.1.len() as i64)),
        "wcolumncount" => whole_table(rt, n).map(|t| Value::Int(t.0.len() as i64)),
        "wcolumn" => whole_table(rt, n).and_then(|t| t.0.get(int(0) as usize).map(Value::str).ok_or_else(|| Flow::Error("the table does not have that column".into()))),
        "wvalue" if a.is_empty() => property(rt, me, n, "value", a),
        "wvalue" if a.len() > 1 => whole_table(rt, n).and_then(|t| in_table(&t, &arg(0), &arg(1))).map(Value::str),
        "clickcell" | "dblclickcell" | "clickcellr" => done((|| {
            let c = column(&whole_table(rt, n)?.0, &arg(1))?;
            click_cell(rt, n, int(0), c, if low == "clickcellr" { RIGHT } else { LEFT }, low == "dblclickcell", int(2))
        })()),
        "left" | "top" | "width" | "height" | "screenleft" | "screentop" => describe(rt, n).map(|s| Value::Int(match low {
            "left" | "screenleft" => s.x,
            "top" | "screentop" => s.y,
            "width" => s.width,
            _ => s.height,
        }.into())),
        "childcount" => all(rt, Some(n)).map(|l| Value::Int(children(&l, Some(0)).count() as i64)),
        "child" => all(rt, Some(n)).map(|l| children(&l, Some(0)).nth(int(0).max(0) as usize).map_or_else(|| missing(format!("{}.Child({})", me.describe(), int(0))), |i| Value::obj(Control(l[i].number)))),
        // That of a control is the control that contains it, not the container that JavaFX says.
        "parent" if a.is_empty() => placed(rt, n).map(|(all, i)| all[i].parent.map_or(Value::Empty, |p| Value::obj(Control(all[p].number)))),
        "javafxobject" | "swingobject" | "awtobject" => child(rt, Some(n), a).map(|p| match p {
            Some(Place::Java(m)) => Value::obj(Control(m)),
            _ => not_yet(Asked::Place(Place::Java(n)), low, a),
        }),
        "find" | "findchild" => conditions(&arg(0), &arg(1)).and_then(|w| Ok(match with_properties(rt, Some(n), &w, depth(a))? {
            Some(Place::Java(m)) => Value::obj(Control(m)),
            _ => missing(told(&w)),
        })),
        "hovermouse" | "drag" if !hand::real(rt) => done((|| {
            ready(rt, Place::Java(n))?;
            let at = (a.len() > 1 && int(0) >= 0 && int(1) >= 0).then(|| (int(0) as i32, int(1) as i32));
            if low == "drag" { mouse(rt, n, at, false, 1, int(4), (int(2) as i32, int(3) as i32))? } else { mouse(rt, n, at, false, 0, 0, (0, 0))? }
            settle(rt);
            Ok(())
        })()),
        "nativejavafxobject" => Ok(Value::obj(Control(n))),
        "id" => Ok(Value::Int(n.into())),
        "vclobject" | "uiaobject" | "winformsobject" | "wpfobject" => fail(if swing(rt) { "it is a program with Swing: its controls are found with SwingObject or AWTObject" } else { "it is a program with JavaFX: its controls are found with JavaFXObject" }),
        // Only what Windows knows has it.
        "handle" if swing(rt) && tell(rt, vec![s("describe"), Val::Obj(n)]).is_ok_and(|d| d.list().get(10) == Some(&Val::Bool(true))) => describe(rt, n).map(|s| Value::Int(s.window.0 as i64)),
        // What a slider has.
        "wposition" if swing(rt) => property(rt, me, n, "value", a),
        "wmin" | "wmax" if swing(rt) => property(rt, me, n, if low == "wmin" { "minimum" } else { "maximum" }, a),
        "javafxmenu" | "swingmenu" => menu(rt, n, true).map(|m| m.map_or(Value::Null, Value::obj)),
        "javafxpopupmenu" | "swingpopupmenu" | "popupmenu" => menu(rt, n, false).map(|m| m.map_or(Value::Null, Value::obj)),
        _ => return None,
    })
}

/// The menu of a bar, or the one that a control unfolds with the other button of the mouse. When one is open, it is that one.
pub(super) fn menu(rt: &Runtime, n: u32, bar: bool) -> Res<Option<Menu>> {
    let limit = Instant::now() + rt.config.patient(if bar { Duration::ZERO } else { rt.config.auto_wait.get().min(Duration::from_secs(2)) });
    loop {
        if let Val::Obj(m) = tell(rt, vec![s("menu"), Val::Obj(n), Val::Bool(bar)])? {
            return Ok(Some(Menu { of: n, root: m, path: vec![], item: m }));
        }
        // A program may make it when the control is pressed.
        if Instant::now() >= limit {
            return Ok(None);
        }
        pause();
    }
}

/// Whether the menu of a control is that of a bar.
pub(super) fn is_bar(rt: &Runtime, n: u32) -> bool {
    tell(rt, vec![s("kinds"), Val::Obj(n)]).is_ok_and(|v| v.list().iter().any(|c| ["javafx.scene.control.MenuBar", "javax.swing.JMenuBar"].contains(&c.str())))
}

/// A menu of JavaFX or one of its entries, with what TestComplete has in them: `Click`, `Check`, `Count`, `Items`, `Caption`, `SubMenu`…
pub(super) struct Menu {
    /// The control that has it.
    of: u32,
    root: u32,
    /// The positions from the menu to this entry.
    path: Vec<String>,
    item: u32,
}

impl Menu {
    fn items(&self, rt: &Runtime) -> Res<Vec<Vec<Val>>> {
        Ok(tell(rt, vec![s("menuitems"), Val::Obj(self.item)])?.list().iter().map(|i| i.list().to_vec()).collect())
    }

    /// `_File|_New` or `[0]|[1]`. With a state, only when it does not have it.
    pub(super) fn click(&self, rt: &Runtime, path: &str, state: Option<bool>) -> Res<Value> {
        let steps = self.path.iter().cloned().chain(path.split('|').filter(|p| !p.is_empty()).map(Into::into)).map(Val::Str).collect();
        tell(rt, vec![s("menuclick"), Val::Obj(self.root), Val::List(steps), state.map_or(Val::Nil, Val::Bool)])?;
        rt.unsettled.set(true);
        Ok(Value::Empty)
    }

    /// What its own menu says of this entry, and its position there.
    fn own(&self, rt: &Runtime) -> Res<(Vec<Val>, usize)> {
        let (last, before) = self.path.split_last().ok_or_else(|| Flow::Error("it is a menu, and not one of its items".into()))?;
        let at = last.trim_matches(['[', ']']).parse().unwrap_or(0);
        let mut up = Menu { of: self.of, root: self.root, path: vec![], item: self.root };
        for step in before {
            up = up.entry(rt, &Value::Int(step.trim_matches(['[', ']']).parse().unwrap_or(0)))?;
        }
        up.items(rt)?.into_iter().nth(at).map(|i| (i, at)).ok_or_else(|| Flow::Error("the menu item is no longer there".into()))
    }

    fn entry(&self, rt: &Runtime, which: &Value) -> Res<Menu> {
        let all = self.items(rt)?;
        let i = match which {
            Value::Str(t) => all.iter().position(|i| i[1].str() == &**t),
            v => usize::try_from(v.to_int()?).ok().filter(|i| *i < all.len()),
        };
        let i = i.ok_or_else(|| Flow::Error(format!("the menu item '{}' not found", which.text())))?;
        let Val::Obj(item) = all[i][0] else { return fail("the menu item is no longer there") };
        Ok(Menu { of: self.of, root: self.root, path: self.path.iter().cloned().chain([format!("[{i}]")]).collect(), item })
    }
}

impl Object for Menu {
    fn describe(&self) -> String {
        "Menu".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let path = || a.first().map(Value::text).unwrap_or_default();
        let truth = |i: usize| self.own(rt).map(|o| Value::Bool(o.0[i] == Val::Bool(true)));
        finish(rt);
        match name.to_ascii_lowercase().as_str() {
            "exists" => Ok(Value::Bool(true)),
            "count" => self.items(rt).map(|l| Value::Int(l.len() as i64)),
            "items" => match a.first() {
                None => Ok(Value::obj(Menu { of: self.of, root: self.root, path: self.path.clone(), item: self.item })),
                Some(i) => self.entry(rt, i).map(Value::obj),
            },
            "submenu" => Ok(if self.path.is_empty() || self.own(rt)?.0[6] == Val::Bool(true) { Value::obj(Menu { of: self.of, root: self.root, path: self.path.clone(), item: self.item }) } else { Value::Null }),
            "caption" => self.own(rt).map(|o| Value::str(o.0[1].str())),
            "position" => self.own(rt).map(|o| Value::Int(o.1 as i64)),
            "id" => Ok(Value::Int(self.item.into())),
            "enabled" => truth(2),
            "checked" => truth(3),
            "isradiocheck" => truth(4),
            "isseparator" => truth(5),
            "click" | "select" => {
                let_through(rt, Place::Java(self.of))?;
                rt.action(|| crate::report::Action { text: format!("Menu.Click({})", path()), detail: String::new(), mark: None, said: Some(crate::said::menu(&path())) });
                self.click(rt, &path(), None).inspect(|_| rest(rt))
            }
            "check" => {
                let_through(rt, Place::Java(self.of))?;
                self.click(rt, &path(), Some(a.get(1).map_or(Ok(true), Value::truthy)?)).inspect(|_| rest(rt))
            }
            "close" => Ok(Value::Empty),
            _ => fail(format!("a menu has no '{name}'")),
        }
    }
}

/// How deep `FindChild` looks: only the first level, when it is not said.
pub(super) fn depth(a: &[Value]) -> i64 {
    a.get(2).and_then(|v| v.to_int().ok()).unwrap_or(1)
}

/// Without waiting for its end.
fn begin(rt: &Runtime, request: Vec<Val>) -> Res<()> {
    let number = tell(rt, vec![s("begin"), Val::List(request)])?;
    crate::apart::begun(rt, crate::apart::Inside::Java(pid(rt)), &number);
    Ok(())
}

/// Any other member of the object of Java: a method, or a property by its name.
pub(super) fn property(rt: &Runtime, me: &dyn Object, n: u32, name: &str, a: &[Value]) -> Res<Value> {
    let request = vec![s("get"), Val::Obj(n), s(name), Val::List(a.iter().map(given).collect())];
    if crate::apart::wanted(rt, name) {
        return begin(rt, request).map(|()| Value::Empty);
    }
    match tell(rt, request) {
        Ok(v) => Ok(value(v)),
        Err(Flow::Error(m)) if m == format!("has no '{name}'") => fail(format!("{} {m}", me.describe())),
        Err(e) => Err(e),
    }
}

pub(super) fn assign(rt: &Runtime, me: &dyn Object, n: u32, name: &str, new: &Value) -> Res<()> {
    match name.to_ascii_lowercase().as_str() {
        "text" | "value" if is(rt, n, Kind::Edit) => return super::set_text(rt, Place::Java(n), &new.text()),
        "itemindex" | "wselecteditem" | "wselectedtab" | "wfocusedtab" => return choose(rt, n, new, LEFT, false, 0),
        "checked" | "wchecked" => {
            if (checked(rt, n)? != 0) != new.truthy()? {
                click(rt, n, None, LEFT, false, 0)?;
            }
            return Ok(());
        }
        "wstate" if swing(rt) || !is(rt, n, Kind::Edit) => {
            if checked(rt, n)? != new.to_int()? {
                click(rt, n, None, LEFT, false, 0)?;
            }
            return Ok(());
        }
        _ => {}
    }
    let apart = crate::apart::wanted(rt, name);
    // As a slider or a counter has them.
    let name = if swing(rt) && ["wposition", "wvalue"].contains(&name.to_ascii_lowercase().as_str()) { "value" } else { name };
    let request = vec![s("set"), Val::Obj(n), s(name), given(new)];
    if apart {
        return begin(rt, request);
    }
    match tell(rt, request) {
        Ok(_) => settle(rt),
        Err(Flow::Error(m)) => return fail(format!("{}: {m}", me.describe())),
        Err(e) => return Err(e),
    }
    Ok(())
}

/// How it is reached from its program, with the names of TestComplete: by its id or, when it has none, by its class and its text; and by its position
/// too, when that is not enough.
pub(super) fn path(rt: &Runtime, n: u32) -> Option<Vec<String>> {
    let (all, mut at) = placed(rt, n).map(|(l, i)| (l, Some(i))).ok()?;
    let mut out = Vec::new();
    while let Some(i) = at {
        let x = &all[i];
        let method = java_method(swing(rt), &x.class);
        out.insert(0, if !x.id.is_empty() { format!("{method}('{}')", x.id) } else {
            let twins = all.iter().filter(|y| y.parent == x.parent && y.class == x.class && y.text == x.text).count();
            // The end of a line, as TestComplete writes it.
            format!("{method}('{}', '{}'{})", x.short(), x.text.replace('\n', "\\n"), if twins > 1 || swing(rt) { format!(", {}", x.index) } else { String::new() })
        });
        at = x.parent;
    }
    Some(out)
}

/// The same, by what the map says of it.
pub(super) fn named_in_map(n: &MapNode) -> String {
    let swing = n.criteria.iter().any(|c| c.0.starts_with("AWTComponent")) || n.get("JavaFullClassName").is_some_and(|c| c.starts_with("java.awt.") || c.starts_with("javax.swing."));
    let [name, text, index] = words(swing);
    let method = java_method(swing, n.get("JavaFullClassName").unwrap_or(""));
    match n.get(name).filter(|t| !t.is_empty()) {
        Some(id) => format!("{method}('{id}')"),
        None => {
            let class = n.get("JavaClassName").or(n.get("JavaFullClassName").map(short)).unwrap_or("*");
            let index = n.get(index).map(|i| format!(", {i}")).unwrap_or_default();
            format!("{method}('{class}', '{}'{index})", n.get(text).unwrap_or(""))
        }
    }
}

/// The program has attended all that it had pending: some times in a row, because what it does may leave more for later.
pub(super) fn quiet(rt: &Runtime) {
    let limit = Instant::now() + rt.config.patient(BUSY);
    let enough = (3.0 * rt.config.settings.patience.max(1.0)).ceil() as u32;
    for _ in 0..enough {
        std::thread::sleep(Duration::from_millis(25));
        if Instant::now() > limit || tell(rt, vec![s("idle")]).is_err() {
            return;
        }
    }
}

/// An object of the program, outside the map: a control, or anything that one of them gives.
pub(super) struct Control(pub u32);

impl Object for Control {
    fn describe(&self) -> String {
        format!("control {}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        if !name.eq_ignore_ascii_case("waitproperty") {
            finish(rt);
        }
        if name.eq_ignore_ascii_case("exists") {
            return Ok(Value::Bool(exists(rt, self.0)));
        }
        // What is not a control has only what Java says.
        if !is(rt, self.0, Kind::Control) {
            return property(rt, self, self.0, name, a);
        }
        super::member(rt, self, Place::Java(self.0), name, a)
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        super::assign(rt, self, name, a, value)
    }
}
