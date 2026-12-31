//! Controls of the programs that are not of Delphi, through UI Automation, the accessibility of Windows: any program says there which
//! buttons, texts and lists it has, and lets them be used without the mouse. Fewer things than an agent inside, but the same ones for all.

use super::*;
use crate::uia::{Seen, type_name};
use openguitest_formats::namemap::identifier;
use windows::Win32::UI::Accessibility::*;
use windows::core::{BSTR, Interface};

type Element = IUIAutomationElement;

/// How long an order may take before going on without its answer: that of a button that opens a window does not come until it is closed.
const ORDER: Duration = Duration::from_millis(1500);

fn windows_says(e: windows::core::Error) -> Flow {
    Flow::Error(format!("the program does not answer: {}", e.message()))
}

/// The accessibility of the program that is being used now.
fn with<T>(rt: &Runtime, what: impl FnOnce(&mut Seen) -> Res<T>) -> Res<T> {
    let pid = rt.agent.borrow().as_ref().filter(|a| a.alive()).map(|a| a.pid).ok_or_else(|| Flow::Error("the application is not running".into()))?;
    let mut seen = rt.seen.borrow_mut();
    if seen.as_ref().is_none_or(|s| s.pid != pid) {
        *seen = Some(Seen::new(pid).map_err(windows_says)?);
    }
    what(seen.as_mut().unwrap())
}

pub(super) fn element(rt: &Runtime, n: u32) -> Res<Element> {
    rt.seen.borrow().as_ref().and_then(|s| s.numbered(n)).ok_or_else(|| Flow::Error("the control is no longer there".into()))
}

fn place(rt: &Runtime, e: &Element) -> Res<Place> {
    with(rt, |s| Ok(Place::Seen(s.number(e) as u32)))
}

fn string(r: windows::core::Result<BSTR>) -> String {
    r.map(|t| t.to_string()).unwrap_or_default()
}

pub(super) fn sort(e: &Element) -> String {
    type_name(unsafe { e.CurrentControlType() }.map_or(0, |t| t.0))
}

pub(super) fn pattern<T: Interface>(e: &Element, id: UIA_PATTERN_ID) -> Option<T> {
    unsafe { e.GetCurrentPatternAs(id) }.ok()
}

/// What tells the controls apart, and those inside them when they are asked for, read at once: each question is a trip to the program.
fn asked(s: &Seen, scope: TreeScope) -> windows::core::Result<IUIAutomationCacheRequest> {
    unsafe {
        let asked = s.ui.CreateCacheRequest()?;
        for p in [UIA_NamePropertyId, UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId, UIA_LocalizedControlTypePropertyId, UIA_FrameworkIdPropertyId, UIA_IsOffscreenPropertyId] {
            asked.AddProperty(p)?;
        }
        asked.SetTreeScope(scope)?;
        asked.SetTreeFilter(&s.ui.ControlViewCondition()?)?;
        Ok(asked)
    }
}

/// A control, or all the windows of the program, with all that they have inside.
fn whole(s: &Seen, from: Option<&Element>) -> windows::core::Result<Vec<Element>> {
    read(s, from, &asked(s, TreeScope_Subtree)?)
}

fn read(s: &Seen, from: Option<&Element>, asked: &IUIAutomationCacheRequest) -> windows::core::Result<Vec<Element>> {
    let roots = match from {
        Some(e) => vec![e.clone()],
        None => s.windows()?,
    };
    // One that closes meanwhile is no longer there.
    Ok(roots.iter().filter_map(|r| unsafe { r.BuildUpdatedCache(asked) }.ok()).collect())
}

/// Those directly inside one of `whole`.
fn below(e: &Element) -> Vec<Element> {
    unsafe { e.GetCachedChildren().and_then(|c| (0..c.Length()?).map(|i| c.GetElement(i)).collect()) }.unwrap_or_default()
}

/// Those inside one of `whole`, at any depth and in their order.
fn deep(e: &Element, out: &mut Vec<Element>) {
    for c in below(e) {
        out.push(c.clone());
        deep(&c, out);
    }
}

/// The controls inside one, or in all the windows of the program, with these: all of them, or only those directly inside.
fn inside(s: &Seen, from: Option<&Element>, scope: TreeScope) -> windows::core::Result<Vec<Element>> {
    if let Some(e) = from.filter(|_| scope == TreeScope_Children) {
        let e = unsafe { e.BuildUpdatedCache(&asked(s, TreeScope(TreeScope_Element.0 | TreeScope_Children.0))?) }?;
        return Ok(below(&e));
    }
    let mut out = Vec::new();
    for r in whole(s, from)? {
        if from.is_none() {
            out.push(r.clone());
        }
        deep(&r, &mut out);
    }
    Ok(out)
}

/// Whether a control is the one of the map. Its kind, that comes in the language of Windows, only chooses among several.
fn suits(e: &Element, n: &MapNode) -> bool {
    let (name, id) = unsafe { (string(e.CachedName()), string(e.CachedAutomationId())) };
    let Some((property, wanted)) = n.accessible() else {
        // A window among controls: the page of a tab of WinForms.
        return n.get("WndClass").is_some_and(|c| matches_pattern(c, &string(unsafe { e.CachedClassName() }))) && n.get("WndCaption").is_none_or(|c| matches_pattern(c, &name));
    };
    let same = |wanted: Option<&str>, has: String| wanted.is_none_or(|w| w.is_empty() || w == "0" || matches_pattern(w, &has));
    let it = match property {
        "WPFControlText" => matches_pattern(wanted, &name) && same(n.get("ClrClassName"), string(unsafe { e.CachedClassName() })),
        "ObjectIdentifier" => [&name, &id].iter().any(|t| !t.is_empty() && (matches_pattern(wanted, &identifier(t)) || matches_pattern(wanted, t))),
        _ => matches_pattern(wanted, &id),
    };
    it && (property != "ObjectIdentifier" || same(n.get("ClassName"), string(unsafe { e.CachedClassName() })) && same(n.get("FrameworkId"), string(unsafe { e.CachedFrameworkId() })))
}

/// Follows a chain of controls, each one inside the one before at any depth, from a window or from all those of the program.
pub(super) fn find(rt: &Runtime, window: Option<HWND>, chain: &[&MapNode]) -> Res<Option<Place>> {
    /// Among those that have been read whole.
    fn follow(from: &[Element], chain: &[&MapNode]) -> Option<Element> {
        let (first, rest) = chain.split_first()?;
        let mut all: Vec<(usize, Element)> = Vec::new();
        fn gather(list: &[Element], depth: usize, first: &MapNode, out: &mut Vec<(usize, Element)>) {
            for e in list {
                if suits(e, first) {
                    out.push((depth, e.clone()));
                }
                gather(&below(e), depth + 1, first, out);
            }
        }
        gather(from, 0, first, &mut all);
        let wanted = identifier(first.accessible().map_or("", |a| a.1));
        let kind = first.get("LocalizedControlType").unwrap_or("");
        let alike = |e: &Element| unsafe { [e.CachedName(), e.CachedAutomationId()] }.into_iter().any(|t| identifier(&string(t)) == wanted);
        // Those with the same capitals first; then, those of the same kind, those that can be seen and the ones less deep.
        all.sort_by_key(|(depth, e)| unsafe {
            (!alike(e), !kind.is_empty() && !string(e.CachedLocalizedControlType()).eq_ignore_ascii_case(kind), e.CachedIsOffscreen().is_ok_and(|b| b.as_bool()), *depth)
        });
        if rest.is_empty() { all.into_iter().next().map(|x| x.1) } else { all.into_iter().find_map(|x| follow(&below(&x.1), rest)) }
    }
    let found = with(rt, |s| {
        let from = match window {
            // One that has just been closed has nothing inside.
            Some(h) => match unsafe { s.ui.ElementFromHandle(h) } {
                Ok(e) => Some(e),
                Err(_) => return Ok(None),
            },
            None => None,
        };
        let among = |read: Vec<Element>| {
            // The window may be in the map in this way too, besides by its class.
            let within: Vec<Element> = if from.is_some() { read.iter().flat_map(below).collect() } else { read.clone() };
            follow(&within, chain).or_else(|| if from.is_some() { follow(&read, chain) } else { None })
        };
        // To read all of a window takes longer than anything that is done in it, and one step after another uses the same one.
        let own: Vec<isize> = window.map_or_else(|| loose_windows(s.pid), |h| vec![h]).iter().map(|h| h.0 as isize).collect();
        if let Some(n) = chain.last() {
            let before = s.last.as_ref().filter(|l| l.0 == own).and_then(|l| among(l.1.clone()));
            if let Some(e) = before.and_then(|e| still_there(s, &e, n)) {
                return Ok(Some(e));
            }
        }
        let all = whole(s, from.as_ref()).unwrap_or_default();
        s.last = Some((own, all.clone()));
        let found = among(all);
        // The panel of a dialog that Windows draws, that is of its `TaskDialog`, is only there when nothing is left out.
        if found.is_some() || from.is_none() || chain[0].get("FrameworkId") != Some("DirectUI") {
            return Ok(found);
        }
        let all = asked(s, TreeScope_Subtree).and_then(|a| unsafe { a.SetTreeFilter(&s.ui.RawViewCondition()?) }.map(|_| a)).and_then(|a| read(s, from.as_ref(), &a));
        Ok(among(all.unwrap_or_default()))
    })?;
    found.map(|e| place(rt, &e)).transpose()
}

/// A control as it is now, when it is still seen and is still the one of the map: a row, or an item of a list, may have become another one.
fn still_there(s: &Seen, e: &Element, n: &MapNode) -> Option<Element> {
    let now = unsafe { e.BuildUpdatedCache(&asked(s, TreeScope_Element).ok()?) }.ok()?;
    let seen = unsafe { now.CachedIsOffscreen() }.is_ok_and(|b| !b.as_bool());
    (seen && suits(&now, n)).then_some(now)
}

pub(super) fn of_window(rt: &Runtime, h: HWND) -> Option<Place> {
    let e = with(rt, |s| unsafe { s.ui.ElementFromHandle(h) }.map_err(windows_says)).ok()?;
    place(rt, &e).ok()
}

/// A control by one of its texts, for the scripts: `UIAObject('Save')`, `WinFormsObject('save')`.
/// What is directly inside of one.
pub(super) fn children(rt: &Runtime, n: u32) -> Res<Vec<Place>> {
    let e = element(rt, n)?;
    let all = with(rt, |s| inside(s, Some(&e), TreeScope_Children).map_err(windows_says))?;
    all.iter().map(|e| place(rt, e)).collect()
}

pub(super) fn child(rt: &Runtime, from: Option<Place>, name: &str) -> Res<Option<Place>> {
    let from = match from {
        Some(Place::Seen(n)) => Some(element(rt, n)?),
        Some(Place::Window(h)) => with(rt, |s| unsafe { s.ui.ElementFromHandle(hwnd(h)) }.map_err(windows_says)).ok(),
        _ => None,
    };
    let all = with(rt, |s| Ok(inside(s, from.as_ref(), TreeScope_Descendants).unwrap_or_default()))?;
    let texts = |e: &Element| unsafe { [string(e.CachedAutomationId()), string(e.CachedName())] };
    // The same text, better than one that only looks like it.
    let found = all.iter().find(|e| texts(e).iter().any(|t| t == name)).or_else(|| {
        all.iter().find(|e| texts(e).iter().any(|t| !t.is_empty() && (matches_pattern(name, t) || matches_pattern(name, &identifier(t)))))
    }).cloned();
    found.map(|e| place(rt, &e)).transpose()
}

/// First control with that value in a property, for `FindChild`.
pub(super) fn with_properties(rt: &Runtime, from: Option<Place>, wanted: &[(String, String)]) -> Res<Option<Place>> {
    let from = match from {
        Some(Place::Seen(n)) => Some(element(rt, n)?),
        Some(Place::Window(h)) => Some(with(rt, |s| unsafe { s.ui.ElementFromHandle(hwnd(h)) }.map_err(windows_says))?),
        Some(Place::Delphi(_) | Place::Java(_)) => return Ok(None),
        // In all its windows, and they too.
        None => None,
    };
    let all = with(rt, |s| inside(s, from.as_ref(), TreeScope_Descendants).map_err(windows_says))?;
    all.into_iter().find(|e| wanted.iter().all(|(p, w)| value_of(e, p).is_some_and(|v| matches_pattern(w, &v)))).map(|e| place(rt, &e)).transpose()
}

/// A property by which something is looked for. Those of its window are asked to Windows: there a caption has its `&`.
fn value_of(e: &Element, name: &str) -> Option<String> {
    let truth = |b: bool| if b { "True" } else { "False" }.to_string();
    match name.to_ascii_lowercase().as_str() {
        what @ ("wndclass" | "wndcaption") => {
            let h = unsafe { e.CurrentNativeWindowHandle() }.ok().filter(|h| !h.is_invalid())?;
            Some(if what == "wndclass" { window_class(HWND(h.0)) } else { window_text(HWND(h.0)) })
        }
        "visible" | "visibleonscreen" => unsafe { e.CurrentIsOffscreen() }.ok().map(|b| truth(!b.as_bool())),
        _ => Seen::property(e, usual_name(name)),
    }
}

/// The same, of one that has been found.
pub(super) fn says(rt: &Runtime, n: u32, name: &str) -> Option<String> {
    value_of(&element(rt, n).ok()?, if name == "ObjectIdentifier" { "Name" } else { name })
}

/// Names of TestComplete for what the accessibility calls otherwise.
fn usual_name(name: &str) -> &str {
    match name.to_ascii_lowercase().as_str() {
        "winformscontrolname" | "wpfcontrolname" | "controlname" => "AutomationId",
        "caption" | "text" | "wpfcontroltext" | "objectlabel" => "Name",
        "objecttype" => "ControlType",
        _ => name,
    }
}

/// The window that gets the messages of a control: its own or the one of what contains it.
fn host(s: &Seen, e: &Element) -> HWND {
    let mut at = Some(e.clone());
    while let Some(x) = at {
        if let Ok(h) = unsafe { x.CurrentNativeWindowHandle() }.map(|h| HWND(h.0)) {
            if !h.is_invalid() {
                return h;
            }
        }
        at = unsafe { s.walker.GetParentElement(&x) }.ok();
    }
    HWND::default()
}

/// The window of its program that the mouse would find in the middle of a control.
fn over(e: &Element) -> Option<HWND> {
    unsafe {
        let r = e.CurrentBoundingRectangle().ok().filter(|r| r.right > r.left && r.bottom > r.top)?;
        let there = WindowFromPoint(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });
        let mut pid = 0;
        GetWindowThreadProcessId(there, Some(&mut pid));
        (!there.is_invalid() && pid as i32 == e.CurrentProcessId().unwrap_or(-1)).then_some(there)
    }
}

/// The window that has unfolded with an entry in it, apart from the one of its menu or its list. One that is folded may say any place.
fn unfolded(e: &Element, host: HWND) -> Option<HWND> {
    over(e).filter(|o| unsafe { GetAncestor(*o, GA_ROOT) != GetAncestor(host, GA_ROOT) })
}

pub(super) fn describe(rt: &Runtime, n: u32) -> Res<Spot> {
    let e = element(rt, n)?;
    unsafe {
        let r = e.CurrentBoundingRectangle().map_err(windows_says)?;
        let window = with(rt, |s| Ok(host(s, &e)))?;
        // What unfolds has a window of its own, whatever control it is of.
        let unfolded = if ["MenuItem", "ListItem"].contains(&sort(&e).as_str()) { unfolded(&e, window) } else { None };
        Ok(Spot {
            // The menus of WinForms say that only their first entry is seen.
            window: unfolded.unwrap_or(window), x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top, visible: unfolded.is_some() || !hidden(&e),
            enabled: e.CurrentIsEnabled().is_ok_and(|b| b.as_bool()),
        })
    }
}

pub(super) fn exists(rt: &Runtime, n: u32) -> bool {
    element(rt, n).is_ok_and(|e| unsafe { e.CurrentProcessId() }.is_ok_and(|p| p != 0) && unsafe { e.CurrentBoundingRectangle() }.is_ok())
}

pub(super) fn is(rt: &Runtime, n: u32, kind: Kind) -> bool {
    let Ok(e) = element(rt, n) else { return false };
    let sort = sort(&e);
    let any = |list: &[&str]| list.contains(&sort.as_str());
    match kind {
        Kind::Control => true,
        Kind::Window => unsafe { e.CurrentIsKeyboardFocusable() }.is_ok_and(|b| b.as_bool()),
        Kind::Form => any(&["Window"]),
        Kind::Button => any(&["Button", "CheckBox", "RadioButton", "SplitButton"]),
        Kind::Edit => any(&["Edit", "Document"]),
        Kind::Combo | Kind::ComboBox => any(&["ComboBox"]),
        Kind::List | Kind::ListBox => any(&["List"]),
        Kind::Grid => any(&["DataGrid", "Table"]),
        Kind::Menu | Kind::MenuItem => false,
    }
}

pub(super) fn hides(rt: &Runtime, n: u32) -> bool {
    element(rt, n).is_ok_and(|e| unsafe { e.CurrentIsPassword() }.is_ok_and(|b| b.as_bool()))
}

pub(super) fn focus(rt: &Runtime, n: u32) -> Res<()> {
    let e = element(rt, n)?;
    if unsafe { e.CurrentIsKeyboardFocusable() }.is_ok_and(|b| b.as_bool()) {
        unsafe { e.SetFocus() }.map_err(windows_says)?;
        // What its program does with it is done when its windows answer. What comes now waits for the rest: waiting here too was half of the time of each step.
        answer(rt);
        rt.unsettled.set(true);
    }
    Ok(())
}

/// Gives an order in another thread and waits for its answer only for a while.
fn order(what: impl FnOnce() -> windows::core::Result<()> + 'static) -> Res<()> {
    /// The objects of the accessibility can be used from any thread: Windows documents them so.
    struct Free<T>(T);
    unsafe impl<T> Send for Free<T> {}
    impl<T> Free<T> {
        fn open(self) -> T {
            self.0
        }
    }
    let (tell, told) = std::sync::mpsc::channel();
    let what = Free(what);
    std::thread::spawn(move || {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let _ = tell.send(what.open()().map_err(|e| e.message()));
    });
    match told.recv_timeout(ORDER) {
        Ok(Err(m)) => fail(format!("the control cannot be used: {m}")),
        _ => Ok(()),
    }
}

/// What a control is made with. The entries of a menu of WinForms do not say it: it is what has them inside who does.
fn framework(s: &Seen, e: &Element) -> String {
    let mut at = Some(e.clone());
    while let Some(x) = at {
        let own = string(unsafe { x.CurrentFrameworkId() });
        if !own.is_empty() {
            return own;
        }
        at = unsafe { s.walker.GetParentElement(&x) }.ok();
    }
    String::new()
}

/// Uses a control as its click would. False when it does not say how: only the mouse can.
fn used(rt: &Runtime, e: &Element, sort: &str) -> Res<bool> {
    // In these programs the order does not end until the window that it opens is closed, and meanwhile nothing else can be asked. The
    // messages of the mouse only wait in their queue.
    let framework = with(rt, |s| Ok(framework(s, e)))?;
    if ["WinForm", "Win32"].contains(&framework.as_str()) && ["Button", "CheckBox", "RadioButton", "SplitButton", "MenuItem", "Hyperlink"].contains(&sort) {
        let own = HWND(unsafe { e.CurrentNativeWindowHandle() }.map_or(std::ptr::null_mut(), |h| h.0));
        if !own.is_invalid() && sort != "MenuItem" {
            post(own, BM_CLICK, 0, 0);
            return Ok(true);
        }
        // The mouse does not reach an entry of a menu that could not be unfolded, or with another program over it.
        if framework == "WinForm" && (sort != "MenuItem" || with(rt, |s| Ok(unfolded(e, host(s, e)).is_some()))? || !hidden(e) && over(e).is_some()) {
            return Ok(false);
        }
    }
    let expand = || pattern::<IUIAutomationExpandCollapsePattern>(e, UIA_ExpandCollapsePatternId);
    let invoke = || pattern::<IUIAutomationInvokePattern>(e, UIA_InvokePatternId);
    match sort {
        "CheckBox" | "Button" if pattern::<IUIAutomationTogglePattern>(e, UIA_TogglePatternId).is_some() => {
            let t: IUIAutomationTogglePattern = pattern(e, UIA_TogglePatternId).unwrap();
            order(move || unsafe { t.Toggle() })?;
        }
        "RadioButton" | "ListItem" | "TabItem" | "TreeItem" | "DataItem" => match pattern::<IUIAutomationSelectionItemPattern>(e, UIA_SelectionItemPatternId) {
            Some(i) => order(move || unsafe { i.Select() })?,
            None => return default(e),
        },
        "MenuItem" | "ComboBox" | "SplitButton" if expand().is_some_and(|x| unsafe { x.CurrentExpandCollapseState() }.is_ok_and(|s| s != ExpandCollapseState_LeafNode)) => {
            let x = expand().unwrap();
            let open = unsafe { x.CurrentExpandCollapseState() }.is_ok_and(|s| s == ExpandCollapseState_Expanded);
            order(move || unsafe { if open { x.Collapse() } else { x.Expand() } })?;
        }
        "Button" | "Hyperlink" | "MenuItem" | "SplitButton" | "HeaderItem" | "Image" | "Text" | "Custom" => match invoke() {
            Some(i) => order(move || unsafe { i.Invoke() })?,
            None => return default(e),
        },
        _ => return Ok(false),
    }
    Ok(true)
}

/// What an old program says that a click does.
fn default(e: &Element) -> Res<bool> {
    let Some(old) = pattern::<IUIAutomationLegacyIAccessiblePattern>(e, UIA_LegacyIAccessiblePatternId) else { return Ok(false) };
    if string(unsafe { old.CurrentDefaultAction() }).is_empty() {
        return Ok(false);
    }
    order(move || unsafe { old.DoDefaultAction() })?;
    Ok(true)
}

pub(super) fn click(rt: &Runtime, n: u32, at: Option<(i32, i32)>, button: [u32; 3], double: bool, shift: i64) -> Res<()> {
    let e = element(rt, n)?;
    let sort = sort(&e);
    let _ = reveal(&e);
    let spot = ready(rt, Place::Seen(n))?;
    overlapped(rt, &spot, at)?;
    let done = if hand::real(rt) {
        false
    } else if button == LEFT && double {
        // Twice an item is to open it. Those of Windows and of WinForms say that they do it, and their program is not told: they need the mouse.
        let by_mouse = ["WinForm", "Win32"].contains(&with(rt, |s| Ok(framework(s, &e)))?.as_str());
        match pattern::<IUIAutomationInvokePattern>(&e, UIA_InvokePatternId).filter(|_| !by_mouse && ["ListItem", "TreeItem", "DataItem"].contains(&sort.as_str())) {
            Some(i) => order(move || unsafe { i.Invoke() }).map(|_| true)?,
            None => false,
        }
    } else if button == LEFT && shift == 0 {
        used(rt, &e, &sort)?
    } else if button == RIGHT {
        e.cast::<IUIAutomationElement3>().is_ok_and(|e| unsafe { e.ShowContextMenu() }.is_ok())
    } else {
        false
    };
    if !done {
        if !hand::real(rt) && super::is(rt, Place::Seen(n), &[Kind::Edit, Kind::List]) {
            let _ = focus(rt, n);
        }
        press(rt, &spot, at, button, double, shift)?;
    }
    rt.unsettled.set(true);
    Ok(())
}

/// Brings into view what is out of it in a list that moves.
fn reveal(e: &Element) -> Option<()> {
    if hidden(e) {
        unsafe { pattern::<IUIAutomationScrollItemPattern>(e, UIA_ScrollItemPatternId)?.ScrollIntoView() }.ok()?;
        std::thread::sleep(POLL);
    }
    Some(())
}

/// What is written in it or, when nothing can be, what it says.
pub fn written_in(e: &Element) -> String {
    if let Some(v) = pattern::<IUIAutomationValuePattern>(e, UIA_ValuePatternId) {
        let t = string(unsafe { v.CurrentValue() });
        // The end that Windows puts to what is written in some boxes.
        let t = t.strip_suffix('\r').map_or(t.clone(), Into::into);
        if !t.is_empty() || ["Edit", "Document"].contains(&sort(e).as_str()) {
            return t;
        }
    }
    if let Some(t) = pattern::<IUIAutomationTextPattern>(e, UIA_TextPatternId) {
        return string(unsafe { t.DocumentRange().and_then(|r| r.GetText(-1)) });
    }
    // The text of a list is that of what is chosen in it.
    if let Some(chosen) = chosen(e).into_iter().next() {
        return string(unsafe { chosen.CurrentName() });
    }
    if sort(e) == "ComboBox" { String::new() } else { string(unsafe { e.CurrentName() }) }
}

fn chosen(e: &Element) -> Vec<Element> {
    let Some(s) = pattern::<IUIAutomationSelectionPattern>(e, UIA_SelectionPatternId) else { return vec![] };
    unsafe { s.GetCurrentSelection().and_then(|l| (0..l.Length()?).map(|i| l.GetElement(i)).collect::<windows::core::Result<_>>()) }.unwrap_or_default()
}

/// False when it does not let its text be changed at once: it has to be typed.
pub(super) fn set_text(rt: &Runtime, n: u32, new: &str) -> Res<bool> {
    let e = element(rt, n)?;
    let Some(v) = pattern::<IUIAutomationValuePattern>(&e, UIA_ValuePatternId) else { return Ok(false) };
    if unsafe { v.CurrentIsReadOnly() }.is_ok_and(|b| b.as_bool()) {
        return fail("the control is read-only");
    }
    let _ = focus(rt, n);
    unsafe { v.SetValue(&BSTR::from(new)) }.map_err(windows_says)?;
    Ok(true)
}

/// Which one it is among the items of its list.
fn position_of(list: &Element, item: &Element, rt: &Runtime) -> Res<i64> {
    let (all, _) = items_of(rt, list)?;
    let same = |x: &Element| with(rt, |s| Ok(unsafe { s.ui.CompareElements(x, item) }.is_ok_and(|b| b.as_bool()))).unwrap_or(false);
    Ok(all.iter().position(same).unwrap_or(0) as i64)
}

/// The kinds of the items of each kind of list.
fn kinds_inside(sort: &str) -> &'static [&'static str] {
    match sort {
        "Tab" => &["TabItem"],
        "Tree" | "TreeItem" => &["TreeItem"],
        "Menu" | "MenuBar" | "MenuItem" => &["MenuItem"],
        // The lines between the buttons count too.
        "ToolBar" => &["Button", "Separator", "SplitButton", "CheckBox", "RadioButton", "MenuItem", "ComboBox", "Edit", "Text"],
        _ => &["ListItem", "DataItem"],
    }
}

/// The window that a control is, when it is one.
pub(super) fn own_window(rt: &Runtime, n: u32) -> Res<Option<HWND>> {
    let e = element(rt, n)?;
    Ok(unsafe { e.CurrentNativeWindowHandle() }.ok().filter(|h| !h.is_invalid()).map(|h| HWND(h.0)))
}

/// The position of the button of a bar that has an identifier. In a bar that is not of Windows, they are the same.
fn button_with(bar: &Element, id: i64) -> i64 {
    const TB_COMMANDTOINDEX: u32 = 0x400 + 25;
    let window = HWND(unsafe { bar.CurrentNativeWindowHandle() }.map_or(std::ptr::null_mut(), |h| h.0));
    if !window_class(window).contains("ToolbarWindow32") {
        return id;
    }
    let mut out = 0;
    unsafe { SendMessageTimeoutW(window, TB_COMMANDTOINDEX, WPARAM(id as usize), LPARAM(0), SMTO_ABORTIFHUNG, 2000, Some(&mut out)) };
    i64::from(out as i32)
}

/// The items of a list, once it is unfolded when it has to be, and whether it was unfolded for this.
fn items_of(rt: &Runtime, e: &Element) -> Res<(Vec<Element>, bool)> {
    let sort = sort(e);
    let look = || with(rt, |s| {
        let all = inside(s, Some(e), if sort == "ComboBox" || sort == "List" { TreeScope_Descendants } else { TreeScope_Children }).unwrap_or_default();
        Ok(all.into_iter().filter(|x| kinds_inside(&sort).contains(&type_name(unsafe { x.CachedControlType() }.map_or(0, |t| t.0)).as_str())).collect::<Vec<_>>())
    });
    let there = look()?;
    // A list of WPF that has been unfolded once says its items also when it is folded, and the mouse does not reach them there.
    let folded = || sort == "ComboBox" && hand::real(rt) && is_folded(e);
    if !there.is_empty() && !folded() || !["ComboBox", "MenuItem", "TreeItem"].contains(&sort.as_str()) {
        return Ok((there, false));
    }
    let Some(x) = pattern::<IUIAutomationExpandCollapsePattern>(e, UIA_ExpandCollapsePatternId) else { return Ok((there, false)) };
    order(move || unsafe { x.Expand() })?;
    let limit = Instant::now() + rt.config.patient(Duration::from_secs(2));
    loop {
        let there = look()?;
        if !there.is_empty() && !folded() || Instant::now() > limit {
            return Ok((there, true));
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn hidden(e: &Element) -> bool {
    unsafe { e.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool())
}

/// Unfolds a menu of WinForms, that says its entries also when it is folded: the mouse only reaches those that are seen.
fn unfold(rt: &Runtime, menu: &Element, entry: &Element) -> Res<()> {
    let (framework, host) = with(rt, |s| Ok((framework(s, menu), host(s, menu))))?;
    if sort(menu) != "MenuItem" || framework != "WinForm" || unfolded(entry, host).is_some() {
        return Ok(());
    }
    let Place::Seen(n) = place(rt, menu)? else { unreachable!() };
    click(rt, n, None, LEFT, false, 0)?;
    let limit = Instant::now() + rt.config.patient(Duration::from_secs(2));
    while unfolded(entry, host).is_none() && Instant::now() < limit {
        pause();
    }
    Ok(())
}

/// Waits until an item of a list or a menu that is unfolding is where it says. Those of WPF slide and appear little by little: before that, a click goes to another item
/// or, through them, to the window that is below.
fn comes_to_rest(rt: &Runtime, item: &Element) {
    let there = || with(rt, |s| Ok(unsafe {
        if unfolded(item, host(s, item)).is_none() {
            return Ok(false);
        }
        let Ok(r) = item.CurrentBoundingRectangle() else { return Ok(false) };
        let mut at = s.ui.ElementFromPoint(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }).ok();
        // What is there may be the text of the item.
        for _ in 0..4 {
            let Some(e) = at else { return Ok(false) };
            if s.ui.CompareElements(&e, item).is_ok_and(|same| same.as_bool()) {
                return Ok(true);
            }
            at = s.walker.GetParentElement(&e).ok();
        }
        false
    })).unwrap_or(true);
    let limit = Instant::now() + rt.config.patient(Duration::from_secs(2));
    while !there() && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn is_folded(e: &Element) -> bool {
    pattern::<IUIAutomationExpandCollapsePattern>(e, UIA_ExpandCollapsePatternId).is_some_and(|x| unsafe { x.CurrentExpandCollapseState() } == Ok(ExpandCollapseState_Collapsed))
}

fn fold(e: &Element) {
    if let Some(x) = pattern::<IUIAutomationExpandCollapsePattern>(e, UIA_ExpandCollapsePatternId) {
        let _ = order(move || unsafe { x.Collapse() });
    }
}

fn names(list: &[Element]) -> Vec<String> {
    list.iter().map(|e| string(unsafe { e.CurrentName() })).collect()
}

/// The list of Windows that a control is, when it is one: it says its items without being unfolded.
fn plain_list(e: &Element) -> Option<HWND> {
    let h = HWND(unsafe { e.CurrentNativeWindowHandle() }.ok()?.0);
    list_kind(h).map(|_| h)
}

pub(super) fn items(rt: &Runtime, n: u32) -> Res<Vec<String>> {
    let e = element(rt, n)?;
    if let Some(h) = plain_list(&e) {
        return window_items(h);
    }
    let (list, opened) = items_of(rt, &e)?;
    let out = names(&list);
    if opened {
        fold(&e);
    }
    Ok(out)
}

/// Whether it is a list of Windows with columns: there the second value of a click is one of them, by its position or its name.
fn has_columns(e: &Element) -> bool {
    window_class(HWND(unsafe { e.CurrentNativeWindowHandle() }.map_or(std::ptr::null_mut(), |h| h.0))).contains("SysListView32")
}

/// A list of WinForms looks at where the mouse really is to know which item has been clicked twice, and not at what its messages say. It is taken
/// there until they have been attended, and back to its place.
fn over_the_item(rt: &Runtime, list: &Element, item: u32, click: impl FnOnce() -> Res<()>) -> Res<()> {
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};
    const LVM_SETHOTITEM: u32 = 0x1000 + 60;
    const LVM_GETHOTITEM: u32 = 0x1000 + 61;
    let window = HWND(unsafe { list.CurrentNativeWindowHandle() }.map_err(windows_says)?.0);
    let spot = ready(rt, Place::Seen(item))?;
    let ask = || {
        let mut out = 0;
        (unsafe { SendMessageTimeoutW(window, LVM_GETHOTITEM, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, Some(&mut out)) }.0 != 0).then_some(out as i32)
    };
    let mut before = POINT::default();
    let there = unsafe { GetCursorPos(&mut before).and_then(|()| SetCursorPos(spot.x + spot.width / 2, spot.y + spot.height / 2)) }.is_ok();
    let done = click();
    // What is left behind the clicks is seen when they have been attended: there is no other way of knowing it.
    let mark = if ask() == Some(0) { -1 } else { 0 };
    post(window, LVM_SETHOTITEM, mark as isize as usize, 0);
    let limit = Instant::now() + rt.config.patient(Duration::from_secs(5));
    while ask() != Some(mark) && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(10));
    }
    if there {
        let _ = unsafe { SetCursorPos(before.x, before.y) };
    }
    settle(rt);
    done
}

/// Chooses an item by its text or its position. In a tree and in a menu, the path to it: `|File|Open`.
pub(super) fn choose(rt: &Runtime, n: u32, wanted: &Value, shift: i64, double: bool) -> Res<()> {
    choose_in(rt, n, wanted, &Value::Int(0), shift, double)
}

fn choose_in(rt: &Runtime, n: u32, wanted: &Value, column: &Value, shift: i64, double: bool) -> Res<()> {
    let mut at = element(rt, n)?;
    let sort = sort(&at);
    ready(rt, Place::Seen(n))?;
    if let Some(h) = plain_list(&at).filter(|_| !double) {
        return select_item(rt, Place::Window(h.0 as isize), wanted, shift);
    }
    let path: Vec<Value> = match wanted {
        Value::Str(t) if ["Tree", "Menu", "MenuBar", "MenuItem"].contains(&sort.as_str()) => t.split('|').filter(|p| !p.is_empty()).map(Value::str).collect(),
        v => vec![v.clone()],
    };
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    for (i, step) in path.iter().enumerate() {
        let last = i + 1 == path.len();
        let (item, opened) = loop {
            let (list, opened) = items_of(rt, &at)?;
            match item_index(&names(&list), step) {
                Ok(i) => break (list[i].clone(), opened),
                Err(e) if Instant::now() > limit => {
                    if opened {
                        fold(&at);
                    }
                    return Err(e);
                }
                Err(_) => pause(),
            }
        };
        unfold(rt, &at, &item)?;
        if last {
            let _ = reveal(&item);
            if hand::real(rt) || double || shift != 0 {
                // The row is as wide as its columns, and only answers over its texts.
                let cell = if has_columns(&at) {
                    let row = position_of(&at, &item, rt)?;
                    grid(rt, &at)?.cell(&Value::Int(row), column).ok()
                } else {
                    None
                };
                let Place::Seen(m) = place(rt, cell.as_ref().unwrap_or(&item))? else { unreachable!() };
                if double && cell.is_some() && !hand::real(rt) && with(rt, |s| Ok(framework(s, &at)))? == "WinForm" {
                    return over_the_item(rt, &at, m, || click(rt, m, None, LEFT, true, shift));
                }
                if opened && hand::real(rt) {
                    comes_to_rest(rt, &item);
                }
                click(rt, m, None, LEFT, double, shift)?;
            } else if !used(rt, &item, &self::sort(&item))? {
                let Place::Seen(m) = place(rt, &item)? else { unreachable!() };
                click(rt, m, None, LEFT, false, 0)?;
            }
            // Choosing does not always fold the list by itself.
            if sort == "ComboBox" && opened {
                // A real click takes a moment to arrive: folding the list before would leave what was chosen.
                let limit = Instant::now() + rt.config.patient(Duration::from_secs(1));
                while hand::real(rt) && !is_folded(&at) && Instant::now() < limit {
                    pause();
                }
                fold(&at);
            }
        }
        at = item;
    }
    settle(rt);
    Ok(())
}

/// The menu of a form of WinForms, `StripMainMenu`, and that of a `Menu` of WPF, `WPFMenu`: as TestComplete reaches them.
pub(super) struct Strip(u32, &'static str, String);

pub(super) fn menu(rt: &Runtime, n: u32, wpf: bool) -> Res<Option<Strip>> {
    let e = element(rt, n)?;
    if wpf {
        return Ok((sort(&e) == "Menu").then(|| Strip(n, "WPFMenu", own_identifier(&e))));
    }
    let all = with(rt, |s| inside(s, Some(&e), TreeScope_Descendants).map_err(windows_says))?;
    let bar = all.into_iter().find(|x| sort(x) == "MenuBar" && string(unsafe { x.CachedFrameworkId() }) == "WinForm");
    bar.map(|b| match place(rt, &b)? { Place::Seen(m) => Ok(Strip(m, "StripMainMenu", own_identifier(&b))), _ => unreachable!() }).transpose()
}

impl Object for Strip {
    fn describe(&self) -> String {
        self.1.into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "exists" => Ok(Value::Bool(true)),
            "count" => Ok(Value::Int(items(rt, self.0)?.len() as i64)),
            "click" => {
                let path = a.first().map(Value::text).unwrap_or_default();
                rt.action(|| crate::report::Action { text: format!("{}.Click({path})", self.1), detail: format!("Object:\n{}", self.2), said: Some(crate::said::menu(&path)), ..Default::default() });
                choose(rt, self.0, &Value::str(&path), 0, false).map(|_| Value::Empty)
            }
            _ => fail(format!("{} has no '{name}'", self.1)),
        }
    }
}

pub(super) fn checked(rt: &Runtime, n: u32) -> Res<i64> {
    let e = element(rt, n)?;
    if let Some(t) = pattern::<IUIAutomationTogglePattern>(&e, UIA_TogglePatternId) {
        return unsafe { t.CurrentToggleState() }.map(|s| s.0.into()).map_err(windows_says);
    }
    if let Some(s) = pattern::<IUIAutomationSelectionItemPattern>(&e, UIA_SelectionItemPatternId) {
        return unsafe { s.CurrentIsSelected() }.map(|b| b.as_bool().into()).map_err(windows_says);
    }
    fail("the control cannot be checked")
}

/// The cells of a grid, by rows, and the texts of its header. As in TestComplete, the header is not a row.
struct Grid {
    header: Vec<String>,
    rows: Vec<Vec<Element>>,
    /// The ones that count their cells by themselves: rows and columns.
    counted: Option<(IUIAutomationGridPattern, usize, usize)>,
}

fn grid(rt: &Runtime, e: &Element) -> Res<Grid> {
    with(rt, |s| Ok(grid_in(s, e)))
}

fn grid_in(s: &Seen, e: &Element) -> Grid {
    if let Some(g) = pattern::<IUIAutomationGridPattern>(e, UIA_GridPatternId) {
        let (rows, columns) = unsafe { (g.CurrentRowCount().unwrap_or(0).max(0) as usize, g.CurrentColumnCount().unwrap_or(0).max(0) as usize) };
        if columns > 0 {
            let headers = pattern::<IUIAutomationTablePattern>(e, UIA_TablePatternId).and_then(|t| unsafe {
                let all = t.GetCurrentColumnHeaders().ok()?;
                (0..all.Length().ok()?).map(|i| all.GetElement(i).ok()).collect::<Option<Vec<_>>>()
            });
            return Grid { header: names(&headers.unwrap_or_default()), rows: vec![], counted: Some((g, rows, columns)) };
        }
    }
    let kind = |x: &Element| type_name(unsafe { x.CachedControlType() }.map_or(0, |t| t.0));
    let below = |x: &Element| inside(s, Some(x), TreeScope_Children).unwrap_or_default();
    let is_header = |k: &str| k == "Header" || k == "HeaderItem";
    let (mut header, mut rows) = (Vec::new(), Vec::new());
    for row in below(e) {
        let (sort, cells) = (kind(&row), below(&row));
        // In some, the one of each row comes among its cells.
        let real: Vec<Element> = cells.iter().filter(|c| !is_header(&kind(c)) && !["Thumb", "ScrollBar", "Button"].contains(&kind(c).as_str())).cloned().collect();
        if real.is_empty() && cells.iter().any(|c| is_header(&kind(c))) {
            if header.is_empty() {
                header = names(&cells);
            }
        } else if !real.is_empty() && ["Custom", "DataItem", "ListItem", "Group"].contains(&sort.as_str()) {
            rows.push(real);
        }
    }
    // The corner over the headers of the rows is not of any column.
    let columns = rows.first().map_or(header.len(), Vec::len);
    if header.len() > columns {
        header.drain(..header.len() - columns);
    }
    Grid { header, rows, counted: None }
}

impl Grid {
    fn size(&self) -> (usize, usize) {
        self.counted.as_ref().map_or_else(|| (self.rows.len(), self.header.len().max(self.rows.first().map_or(0, Vec::len))), |c| (c.1, c.2))
    }

    fn column(&self, wanted: &Value) -> Res<usize> {
        match wanted {
            Value::Str(t) if t.trim().parse::<i64>().is_err() => {
                self.header.iter().position(|h| h.trim() == t.trim()).ok_or_else(|| Flow::Error(format!("the grid has no column '{t}'")))
            }
            v => Ok(v.to_int()?.max(0) as usize),
        }
    }

    fn cell(&self, row: &Value, column: &Value) -> Res<Element> {
        let (r, c) = (row.to_int()?.max(0) as usize, self.column(column)?);
        let there = match &self.counted {
            Some((g, rows, columns)) => (r < *rows && c < *columns).then(|| unsafe { g.GetItem(r as i32, c as i32) }.ok()).flatten(),
            None => self.rows.get(r).and_then(|x| x.get(c)).cloned(),
        };
        there.ok_or_else(|| Flow::Error(format!("the grid has no cell ({r}, {c})")))
    }
}

/// What a grid has, or a list, in one column: its header and its rows.
pub fn texts(s: &Seen, e: &Element) -> (Vec<String>, Vec<Vec<String>>) {
    let g = grid_in(s, e);
    let (rows, columns) = g.size();
    if rows == 0 {
        let all = inside(s, Some(e), TreeScope_Descendants).unwrap_or_default();
        return (vec![], names(&all.into_iter().filter(|x| ["ListItem", "TreeItem"].contains(&sort(x).as_str())).collect::<Vec<_>>()).into_iter().map(|t| vec![t]).collect());
    }
    let cell = |r: usize, c: usize| g.cell(&Value::Int(r as i64), &Value::Int(c as i64)).map(|x| written_in(&x)).unwrap_or_default();
    // More than these are not looked at in a test, and each one is a trip to the program.
    (g.header.clone(), (0..rows.min(500)).map(|r| (0..columns).map(|c| cell(r, c)).collect()).collect())
}

/// Row and column of a cell of a grid.
pub fn cell_of(s: &Seen, grid: &Element, cell: &Element) -> Option<(i64, i64)> {
    if let Some(i) = pattern::<IUIAutomationGridItemPattern>(cell, UIA_GridItemPatternId) {
        return unsafe { Some((i.CurrentRow().ok()?.into(), i.CurrentColumn().ok()?.into())) };
    }
    let g = grid_in(s, grid);
    g.rows.iter().enumerate().find_map(|(r, row)| row.iter().position(|x| unsafe { s.ui.CompareElements(x, cell) }.is_ok_and(|b| b.as_bool())).map(|c| (r as i64, c as i64)))
}

pub fn chosen_text(e: &Element) -> Option<String> {
    chosen(e).first().map(|x| string(unsafe { x.CurrentName() }))
}

/// What a test can use of each kind of control, with the names of TestComplete, for the inspector.
pub fn usual_members(sort: &str) -> Vec<&'static str> {
    let own = match sort {
        "Button" | "SplitButton" | "Hyperlink" => "ClickButton",
        "CheckBox" | "RadioButton" => "ClickButton wState wChecked",
        "Edit" | "Document" => "wText SetText",
        "ComboBox" => "wText SetText ClickItem wItemCount wItemList wItem wSelectedItem",
        "List" => "ClickItem SelectItem DblClickItem wItemCount wItemList wItem wSelectedItem wText",
        "Tab" => "ClickTab wSelectedTab wItemCount wItemList",
        "Tree" => "ClickItem DblClickItem ExpandItem wItemCount wItemList",
        "MenuBar" | "Menu" | "MenuItem" | "ToolBar" => "ClickItem",
        "DataGrid" | "Table" => "wRowCount wColumnCount wValue ClickCell DblClickCell ClickCellR",
        "Window" => "Close Activate",
        "Text" => "wText",
        "Spinner" | "Slider" | "ProgressBar" => "wValue",
        _ => "",
    };
    "Exists VisibleOnScreen WaitProperty Click ClickR DblClick HoverMouse Drag WndClass WndCaption Keys SetFocus".split(' ').chain(own.split(' ')).filter(|n| !n.is_empty()).collect()
}

/// The value of one of them, for the inspector: without unfolding anything.
pub fn usual_value(s: &Seen, e: &Element, name: &str) -> Option<String> {
    let truth = |b: bool| if b { "True" } else { "False" }.to_string();
    let own = || HWND(unsafe { e.CurrentNativeWindowHandle() }.map_or(std::ptr::null_mut(), |h| h.0));
    let list = || plain_list(e).map_or_else(|| {
        let sort = sort(e);
        let all = inside(s, Some(e), TreeScope_Descendants).unwrap_or_default();
        names(&all.into_iter().filter(|x| kinds_inside(&sort).contains(&self::sort(x).as_str())).collect::<Vec<_>>())
    }, |h| window_items(h).unwrap_or_default());
    Some(match name.to_ascii_lowercase().as_str() {
        "exists" => truth(true),
        "visibleonscreen" => truth(!unsafe { e.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool())),
        "wtext" => written_in(e),
        "wstate" => Seen::property(e, "ToggleState").filter(|v| !v.is_empty())?,
        "wchecked" => truth(Seen::property(e, "ToggleState").is_some_and(|v| v == "1") || Seen::property(e, "IsSelected").is_some_and(|v| v == "True")),
        "witemcount" => list().len().to_string(),
        "witemlist" => list().join("\r\n"),
        "wrowcount" => grid_in(s, e).size().0.to_string(),
        "wcolumncount" => grid_in(s, e).size().1.to_string(),
        "wndclass" => window_class(own()),
        "wndcaption" => window_text(own()),
        _ => return None,
    })
}

/// What a list with columns has in one of them. `None`: it has no columns.
pub(super) fn cell_of_list(rt: &Runtime, n: u32, row: &Value, column: &Value) -> Res<Option<String>> {
    let grid = grid(rt, &element(rt, n)?)?;
    if grid.size().1 == 0 {
        return Ok(None);
    }
    grid.cell(row, column).map(|c| Some(written_in(&c)))
}

/// A grid or a list, to compare it with a stored table.
pub(super) fn whole_table(rt: &Runtime, n: u32) -> Res<(Vec<String>, Vec<Vec<String>>)> {
    let e = element(rt, n)?;
    if ["DataGrid", "Table"].contains(&sort(&e).as_str()) {
        return with(rt, |s| Ok(texts(s, &e)));
    }
    Ok((vec!["Items".into()], items(rt, n)?.into_iter().map(|t| vec![t]).collect()))
}

/// Members of TestComplete and of the accessibility itself. `None`: the usual way of doing it is enough.
pub(super) fn member(rt: &Runtime, me: &dyn Object, n: u32, low: &str, a: &[Value]) -> Option<Res<Value>> {
    let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Empty);
    let int = |i: usize| a.get(i).map_or(0, |v| v.to_int().unwrap_or(0));
    let done = |r: Res<()>| r.map(|_| Value::Empty);
    let e = match element(rt, n) {
        Ok(e) => e,
        Err(e) => return Some(Err(e)),
    };
    Some(match low {
        "wtext" | "gettext" | "contenttext" => Ok(Value::str(written_in(&e))),
        "clickitem" if sort(&e) == "ToolBar" => {
            let wanted = match arg(0) {
                Value::Int(i) if a.len() > 1 && !arg(1).truthy().unwrap_or(true) => Value::Int(button_with(&e, i)),
                v => v,
            };
            done(choose(rt, n, &wanted, int(2), false))
        }
        "clickitem" | "dblclickitem" if has_columns(&e) => done(choose_in(rt, n, &arg(0), &if a.len() > 1 { arg(1) } else { Value::Int(0) }, int(2), low == "dblclickitem")),
        // In a list with columns, the second one is the column.
        "clickitem" if a.len() > 2 => done(choose(rt, n, &arg(0), int(2), false)),
        "clickitem" | "selectitem" | "clicktab" => done(choose(rt, n, &arg(0), int(1), false)),
        "dblclickitem" => done(choose(rt, n, &arg(0), int(1), true)),
        "expanditem" | "expand" | "collapse" => done((|| {
            let mut at = e.clone();
            for step in arg(0).text().split('|').filter(|p| !p.is_empty()) {
                let (list, _) = items_of(rt, &at)?;
                at = list[item_index(&names(&list), &Value::str(step))?].clone();
            }
            let x: IUIAutomationExpandCollapsePattern = pattern(&at, UIA_ExpandCollapsePatternId).ok_or_else(|| Flow::Error("the control cannot be expanded".into()))?;
            let close = low == "collapse";
            order(move || unsafe { if close { x.Collapse() } else { x.Expand() } })?;
            settle(rt);
            Ok(())
        })()),
        "wselecteditem" | "itemindex" if plain_list(&e).is_some() => {
            let h = plain_list(&e).unwrap();
            let which = if list_kind(h) == Some(Kind::Combo) { CB_GETCURSEL } else { LB_GETCURSEL };
            Ok(Value::Int((send(h, which, 0, 0) as i32).into()))
        }
        "wselecteditem" | "itemindex" | "wselectedtab" => (|| {
            let (list, opened) = items_of(rt, &e)?;
            let now = list.iter().position(|x| pattern::<IUIAutomationSelectionItemPattern>(x, UIA_SelectionItemPatternId).is_some_and(|s| unsafe { s.CurrentIsSelected() }.is_ok_and(|b| b.as_bool())));
            if opened {
                fold(&e);
            }
            Ok(Value::Int(now.map_or(-1, |i| i as i64)))
        })(),
        "wrowcount" => grid(rt, &e).map(|g| Value::Int(g.size().0 as i64)),
        "wcolumncount" => grid(rt, &e).map(|g| Value::Int(g.size().1 as i64)),
        "wcolumn" => grid(rt, &e).and_then(|g| g.header.get(int(0) as usize).map(Value::str).ok_or_else(|| Flow::Error("the grid does not have that column".into()))),
        "wvalue" if !a.is_empty() => grid(rt, &e).and_then(|g| g.cell(&arg(0), &arg(1))).map(|c| Value::str(written_in(&c))),
        "clickcell" | "dblclickcell" | "clickcellr" => done((|| {
            let cell = grid(rt, &e)?.cell(&arg(0), &arg(1))?;
            let _ = reveal(&cell);
            let Place::Seen(m) = place(rt, &cell)? else { unreachable!() };
            let button = if low == "clickcellr" { RIGHT } else { LEFT };
            // Only choosing it is what a click does; to change it, it has to be opened.
            click(rt, m, None, button, low == "dblclickcell", int(2))
        })()),
        "uiaobject" | "winformsobject" | "wpfobject" => child(rt, Some(Place::Seen(n)), &arg(0).text()).map(|p| match p {
            Some(Place::Seen(m)) => Value::obj(Control(m)),
            _ => missing(format!("{}.{}", me.describe(), arg(0).text())),
        }),
        "enabled" => Ok(Value::Bool(unsafe { e.CurrentIsEnabled() }.is_ok_and(|b| b.as_bool()))),
        "readonly" | "wreadonly" => Ok(Value::Bool(Seen::property(&e, "IsReadOnly").is_some_and(|v| v == "True"))),
        "wfocus" | "focused" => Ok(Value::Bool(unsafe { e.CurrentHasKeyboardFocus() }.is_ok_and(|b| b.as_bool()))),
        "left" | "top" | "width" | "height" | "screenleft" | "screentop" => describe(rt, n).map(|s| Value::Int(match low {
            "left" | "screenleft" => s.x,
            "top" | "screentop" => s.y,
            "width" => s.width,
            _ => s.height,
        }.into())),
        "objectidentifier" => Ok(Value::str(own_identifier(&e))),
        // What only a program of Delphi has.
        "vclobject" => fail("it is not a Delphi program"),
        _ => return None,
    })
}

/// What TestComplete calls it by: its text, or the name that the program gives it. A text that changes is not a name.
fn own_identifier(e: &Element) -> String {
    unsafe { identifier_of(&string(e.CurrentName()), &string(e.CurrentAutomationId()), &sort(e)) }
}

pub fn identifier_of(name: &str, id: &str, sort: &str) -> String {
    let by_id = !id.is_empty() && (name.is_empty() || ["Text", "Document"].contains(&sort));
    identifier(if by_id { id } else { name })
}

/// Any other property that the accessibility knows, with its type.
pub(super) fn property(rt: &Runtime, me: &dyn Object, n: u32, name: &str, a: &[Value]) -> Res<Value> {
    let known = if a.is_empty() { Seen::property(&element(rt, n)?, usual_name(name)) } else { None };
    let Some(v) = known else {
        let none = || format!("{} has no '{name}'", me.describe());
        let own = match of_net(rt, n) {
            Ok(Some(o)) => o,
            Ok(None) => return fail(none()),
            Err(Flow::Error(m)) => return fail(format!("{}: {m}", none())),
            Err(e) => return Err(e),
        };
        return own.invoke(rt, name, a).map_err(|e| match e {
            Flow::Error(m) if m.starts_with("Undeclared identifier") => Flow::Error(none()),
            e => e,
        });
    };
    Ok(match v.as_str() {
        "True" => Value::Bool(true),
        "False" => Value::Bool(false),
        t if ["togglestate", "expandcollapsestate", "rowcount", "columncount", "processid", "nativewindowhandle"].contains(&name.to_ascii_lowercase().as_str()) => t.parse().map_or_else(|_| Value::str(t), Value::Int),
        t => Value::str(t),
    })
}

/// Whether something can be written in it from outside. The text of a label only changes from inside.
pub(super) fn is_written(rt: &Runtime, n: u32) -> bool {
    element(rt, n).is_ok_and(|e| pattern::<IUIAutomationValuePattern>(&e, UIA_ValuePatternId).is_some() || super::is(rt, Place::Seen(n), &[Kind::Edit]))
}

/// The control as its program has it, when it is of .NET: all that it has, and not only what the accessibility tells. An entry of a menu of WinForms, that is not a
/// control, has none.
pub(super) fn of_net(rt: &Runtime, n: u32) -> Res<Option<Rc<dyn Object>>> {
    let e = element(rt, n)?;
    let (kind, id) = with(rt, |s| Ok((framework(s, &e), s.identity(&e))))?;
    let window = match kind.as_str() {
        "WinForm" => unsafe { e.CurrentNativeWindowHandle() }.map_or(0, |h| h.0 as isize),
        "WPF" => describe(rt, n)?.window.0 as isize,
        _ => 0,
    };
    if window == 0 {
        return Ok(None);
    }
    let link = rt.agent.borrow_mut().as_mut().ok_or(crate::agent::Trouble::Gone).and_then(crate::agent::Agent::inside_net).map_err(super::trouble)?;
    crate::net::control(&link, window, &id, &kind)
}

/// How it is reached from the window that contains it, for the log.
pub(super) fn path(rt: &Runtime, n: u32) -> Option<Vec<String>> {
    let e = element(rt, n).ok()?;
    with(rt, |s| Ok({
        let root = unsafe { s.ui.GetRootElement() }.ok();
        let (mut out, mut at) = (Vec::new(), Some(e));
        while let Some(x) = at.filter(|x| !root.as_ref().is_some_and(|r| unsafe { s.ui.CompareElements(x, r) }.is_ok_and(|b| b.as_bool()))) {
            out.insert(0, format!("UIAObject('{}')", own_identifier(&x)));
            at = unsafe { s.walker.GetParentElement(&x) }.ok();
        }
        out
    })).ok()
}

/// A control reached from another one, outside the map.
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
        super::member(rt, self, Place::Seen(self.0), name, a)
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        super::assign(rt, self, name, a, value)
    }
}

/// Presses a key with others held (1 Shift, 2 Ctrl, 4 Alt), in a program without an agent. A key that is sent does not say which ones are
/// held: the program asks its own keyboard, that here is shared with it for a moment. The real one is not touched.
pub(super) fn chord(window: HWND, code: usize, held: i64) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};
    unsafe {
        let (own, other) = (GetCurrentThreadId(), GetWindowThreadProcessId(window, None));
        let shared = AttachThreadInput(own, other, true).as_bool();
        let mut before = [0u8; 256];
        let _ = GetKeyboardState(&mut before);
        let mut now = before;
        for (bit, keys) in [(1, [0x10, 0xa0]), (2, [0x11, 0xa2]), (4, [0x12, 0xa4])] {
            for k in keys {
                now[k] = if held & bit != 0 { 0x80 } else { 0 };
            }
        }
        let _ = SetKeyboardState(&now);
        let (down, up) = if held & 4 != 0 && held & 2 == 0 { (WM_SYSKEYDOWN, WM_SYSKEYUP) } else { (WM_KEYDOWN, WM_KEYUP) };
        let alt = if held & 4 != 0 { 1isize << 29 } else { 0 };
        post(window, down, code, 1 | alt);
        // It has to look at it before the keys are left as they were.
        std::thread::sleep(Duration::from_millis(60));
        post(window, up, code, 0xC000_0001u32 as i32 as isize | alt);
        std::thread::sleep(Duration::from_millis(20));
        let _ = SetKeyboardState(&before);
        if shared {
            let _ = AttachThreadInput(own, other, false);
        }
    }
}

/// The program has attended all that it had pending: its windows answer, some times in a row.
pub(super) fn quiet(rt: &Runtime) {
    let limit = Instant::now() + rt.config.patient(BUSY);
    let mut quiet = 0;
    while quiet < 3 && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(25));
        quiet = if answer(rt) { quiet + 1 } else { 0 };
    }
}

/// Whether all the windows of the program attend to what they are asked now.
fn answer(rt: &Runtime) -> bool {
    windows_of(rt, None).iter().all(|h| unsafe { SendMessageTimeoutW(*h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None) }.0 != 0 || !unsafe { IsWindow(Some(*h)) }.as_bool())
}

