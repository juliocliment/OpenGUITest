//! `inspect` for programs that are not of Delphi: what Windows knows of their controls through UI Automation, that is what readers of the
//! screen use. It says what each one is, its text, its place and what can be done with it, but nothing of the inside of the program.
//! The questions and the answers are those of `inspect.rs`.

use crate::agent::Val;
use crate::inspect::real;
use crate::record;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, SAFEARRAY};
use windows::Win32::System::Variant::{VARIANT, VT_BOOL, VT_BSTR, VT_I4, VT_R8};
use windows::Win32::UI::Accessibility::*;
use windows::core::{Interface, Result as Win};

pub const TYPES: [&str; 41] = [
    "Button", "Calendar", "CheckBox", "ComboBox", "Edit", "Hyperlink", "Image", "ListItem", "List", "Menu", "MenuBar", "MenuItem", "ProgressBar", "RadioButton", "ScrollBar", "Slider", "Spinner",
    "StatusBar", "Tab", "TabItem", "Text", "ToolBar", "ToolTip", "Tree", "TreeItem", "Custom", "Group", "Thumb", "DataGrid", "DataItem", "Document", "SplitButton", "Window", "Pane", "Header",
    "HeaderItem", "Table", "TitleBar", "Separator", "SemanticZoom", "AppBar",
];

/// What can be asked of a control, and how it is called.
const PROPERTIES: [(&str, UIA_PROPERTY_ID, &str); 24] = [
    ("Name", UIA_NamePropertyId, "string"), ("AutomationId", UIA_AutomationIdPropertyId, "string"), ("ClassName", UIA_ClassNamePropertyId, "string"),
    ("ControlType", UIA_ControlTypePropertyId, "string"), ("LocalizedControlType", UIA_LocalizedControlTypePropertyId, "string"), ("FrameworkId", UIA_FrameworkIdPropertyId, "string"),
    ("Value", UIA_ValueValuePropertyId, "string"), ("IsReadOnly", UIA_ValueIsReadOnlyPropertyId, "Boolean"), ("Enabled", UIA_IsEnabledPropertyId, "Boolean"),
    ("IsOffscreen", UIA_IsOffscreenPropertyId, "Boolean"), ("HasKeyboardFocus", UIA_HasKeyboardFocusPropertyId, "Boolean"), ("IsKeyboardFocusable", UIA_IsKeyboardFocusablePropertyId, "Boolean"),
    ("IsPassword", UIA_IsPasswordPropertyId, "Boolean"), ("HelpText", UIA_HelpTextPropertyId, "string"), ("AccessKey", UIA_AccessKeyPropertyId, "string"),
    ("AcceleratorKey", UIA_AcceleratorKeyPropertyId, "string"), ("ToggleState", UIA_ToggleToggleStatePropertyId, "Integer"), ("ExpandCollapseState", UIA_ExpandCollapseExpandCollapseStatePropertyId, "Integer"),
    ("IsSelected", UIA_SelectionItemIsSelectedPropertyId, "Boolean"), ("RangeValue", UIA_RangeValueValuePropertyId, "Double"), ("RowCount", UIA_GridRowCountPropertyId, "Integer"),
    ("ColumnCount", UIA_GridColumnCountPropertyId, "Integer"), ("NativeWindowHandle", UIA_NativeWindowHandlePropertyId, "Integer"), ("ProcessId", UIA_ProcessIdPropertyId, "Integer"),
];

/// What can be done with it, by the property that says whether it can.
const ACTIONS: [(&str, UIA_PROPERTY_ID); 7] = [
    ("Invoke", UIA_IsInvokePatternAvailablePropertyId), ("SetValue", UIA_IsValuePatternAvailablePropertyId), ("Toggle", UIA_IsTogglePatternAvailablePropertyId),
    ("Select", UIA_IsSelectionItemPatternAvailablePropertyId), ("Expand", UIA_IsExpandCollapsePatternAvailablePropertyId), ("Scroll", UIA_IsScrollPatternAvailablePropertyId),
    ("ScrollIntoView", UIA_IsScrollItemPatternAvailablePropertyId),
];

/// From here, the numbers are of things of .NET, and not of the accessibility.
const OF_NET: u64 = 1 << 32;

pub struct Seen {
    pub ui: IUIAutomation,
    pub walker: IUIAutomationTreeWalker,
    pub pid: u32,
    /// By their number, less one.
    objects: Vec<IUIAutomationElement>,
    /// Number of each one by what Windows calls it.
    known: HashMap<Vec<i32>, u64>,
    /// The first entry of the menu that has been unfolded while it is recorded, the path to the last one, and this one.
    unfolded: Option<(IUIAutomationElement, Vec<String>, IUIAutomationElement)>,
    /// The last window that was read whole to look for a control in it, or all those that there were.
    pub last: Option<(Vec<isize>, Vec<IUIAutomationElement>, std::rc::Rc<crate::app::seen::Kinds>)>,
    /// The type of what the windows of WPF show, by their class, that is another one for each window.
    pub roots: std::cell::RefCell<HashMap<String, String>>,
    /// Windows that have been found inside others, while they are gathered.
    apart: Vec<Json>,
    /// Why something that was looked for may be there and has not been found: what UI Automation has answered instead, since this was last taken.
    pub refused: std::cell::RefCell<Option<String>>,
    /// The way into a program of .NET, for the inspector, once it has been needed; `None` inside when it does not let it in. And how many of its objects have been shown.
    inside: Option<Option<crate::clr::Link>>,
    /// What a run would see of the program, for the inspector, once it has been needed: with it a control is kept as a test will compare it.
    runtime: Option<Box<crate::runtime::Runtime>>,
}

pub fn text(v: &VARIANT) -> String {
    unsafe {
        let v = &v.Anonymous.Anonymous;
        match v.vt {
            VT_BSTR => v.Anonymous.bstrVal.to_string(),
            VT_BOOL => if v.Anonymous.boolVal.as_bool() { "True" } else { "False" }.into(),
            VT_I4 => v.Anonymous.lVal.to_string(),
            VT_R8 => v.Anonymous.dblVal.to_string(),
            // Something that the control does not have comes empty, or as an object that says so.
            _ => String::new(),
        }
    }
}

pub fn type_name(id: i32) -> String {
    TYPES.get((id - 50000).max(0) as usize).filter(|_| id >= 50000).map_or_else(|| "Control".into(), |t| (*t).to_string())
}

/// The type of a control of WinForms, by the message with which its own tools ask for it: it writes the answer in its memory. Nothing
/// when it is not one of them, and an error when it has not answered in time.
pub fn clr_of_window(window: HWND) -> Result<Option<String>, ()> {
    use windows::Win32::Foundation::{CloseHandle, LPARAM, WPARAM};
    use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow, RegisterWindowMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW};
    const ROOM: usize = 2048;
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE, false, pid) else { return Ok(None) };
        let at = VirtualAllocEx(process, None, ROOM * 2, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        let (mut read, mut said, mut answered, mut late) = (vec![0u16; ROOM], 0usize, false, false);
        if !at.is_null() {
            let asked = RegisterWindowMessageW(windows::core::w!("WM_GETCONTROLTYPE"));
            answered = SendMessageTimeoutW(window, asked, WPARAM(ROOM - 1), LPARAM(at as isize), SMTO_ABORTIFHUNG, 1000, Some(&mut said)).0 != 0;
            late = !answered && IsWindow(Some(window)).as_bool();
            answered &= said > 0 && ReadProcessMemory(process, at, read.as_mut_ptr().cast(), ROOM * 2, None).is_ok();
            // Without an answer it may still write there.
            if !late {
                let _ = VirtualFreeEx(process, at, 0, MEM_RELEASE);
            }
        }
        let _ = CloseHandle(process);
        let text = String::from_utf16_lossy(&read[..read.iter().position(|c| *c == 0).unwrap_or(ROOM)]);
        if late { Err(()) } else { Ok(Some(plain_type(&text).to_string()).filter(|t| answered && !t.is_empty())) }
    }
}

/// A type without its spaces, nor the type that it is in.
pub fn last_part(whole: &str) -> &str {
    whole.split('[').next().unwrap_or_default().rsplit(['.', '+']).next().unwrap_or_default()
}

/// The window that a control has for itself.
pub fn window_of(e: &IUIAutomationElement) -> Option<HWND> {
    unsafe { e.CachedNativeWindowHandle().or_else(|_| e.CurrentNativeWindowHandle()) }.ok().map(|h| HWND(h.0)).filter(|h| !h.is_invalid())
}

/// `Orders.MainForm, Orders, Version=1.0.0.0…`: the type, without its library. One with types inside has commas between its brackets.
fn plain_type(whole: &str) -> &str {
    let mut depth = 0;
    let end = whole.char_indices().find(|(_, c)| {
        depth += match c { '[' => 1, ']' => -1, _ => 0 };
        *c == ',' && depth == 0
    });
    &whole[..end.map_or(whole.len(), |e| e.0)]
}

/// What an error of UI Automation means. For its own ones, Windows has no text or gives that of something else with the same number.
pub fn said(e: &windows::core::Error) -> String {
    match (e.code().0 as u32, e.message()) {
        (UIA_E_TIMEOUT, _) => "UI Automation has had no answer in time".into(),
        (UIA_E_ELEMENTNOTAVAILABLE, _) => "the control is no longer there".into(),
        (UIA_E_ELEMENTNOTENABLED, _) => "the control is disabled".into(),
        (code, m) if m.trim().is_empty() || (UIA_E_ELEMENTNOTENABLED..=UIA_E_NOTSUPPORTED).contains(&code) => format!("UI Automation fails with {code:#010X}"),
        (_, m) => m,
    }
}

impl Seen {
    pub fn new(pid: u32) -> Win<Seen> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))?;
            // Otherwise, a program that does not answer is waited for a minute and a half.
            if let Ok(newer) = ui.cast::<IUIAutomation2>() {
                let _ = newer.SetConnectionTimeout(2_000);
                let _ = newer.SetTransactionTimeout(10_000);
            }
            let walker = ui.ControlViewWalker()?;
            Ok(Seen { ui, walker, pid, objects: vec![], known: HashMap::new(), last: None, roots: Default::default(), unfolded: None, apart: vec![], refused: Default::default(), inside: None, runtime: None })
        }
    }

    /// Keeps why nothing could be asked, unless it is that the control is no longer there: that is an answer.
    pub fn refuse(&self, e: &windows::core::Error) {
        if e.code().0 as u32 != UIA_E_ELEMENTNOTAVAILABLE {
            *self.refused.borrow_mut() = Some(said(e));
        }
    }

    /// A window, when it is still open and UI Automation gives it.
    pub fn of_window(&self, h: HWND) -> Option<IUIAutomationElement> {
        let e = unsafe { self.ui.ElementFromHandle(h) };
        if let Err(e) = &e && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(h)) }.as_bool() {
            self.refuse(e);
        }
        e.ok()
    }

    /// The windows of the program that nobody owns: the others are inside of their owner. Windows knows them at once. The accessibility asks every program with a window
    /// which one it is, and that takes more than a second: only when there is none, as with those that are not usual windows.
    pub fn windows(&self) -> Win<Vec<IUIAutomationElement>> {
        let own: Vec<_> = crate::app::loose_windows(self.pid).into_iter().filter_map(|h| self.of_window(h)).collect();
        if !own.is_empty() {
            return Ok(own);
        }
        unsafe {
            let own = self.ui.CreatePropertyCondition(UIA_ProcessIdPropertyId, &VARIANT::from(self.pid as i32))?;
            let all = self.ui.GetRootElement()?.FindAll(TreeScope_Children, &own)?;
            (0..all.Length()?).map(|i| all.GetElement(i)).collect()
        }
    }

    /// Everything that a node needs, read at once: one by one, each value is a trip to the program.
    fn asked(&self, scope: TreeScope) -> Win<IUIAutomationCacheRequest> {
        unsafe {
            let c = self.ui.CreateCacheRequest()?;
            for p in [
                UIA_NamePropertyId, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId, UIA_ValueValuePropertyId,
                UIA_RuntimeIdPropertyId, UIA_ClassNamePropertyId, UIA_FrameworkIdPropertyId, UIA_LocalizedControlTypePropertyId, UIA_NativeWindowHandlePropertyId,
            ] {
                c.AddProperty(p)?;
            }
            c.SetTreeScope(scope)?;
            c.SetTreeFilter(&self.ui.ControlViewCondition()?)?;
            Ok(c)
        }
    }

    /// What the accessibility tells it apart by.
    pub fn identity(&self, e: &IUIAutomationElement) -> Vec<i32> {
        unsafe { e.GetRuntimeId() }.map(|a| self.ints(a)).unwrap_or_default()
    }

    pub fn number(&mut self, e: &IUIAutomationElement) -> u64 {
        let id = self.identity(e);
        if let Some(n) = self.known.get(&id).filter(|_| !id.is_empty()) {
            // The same one, as it is now.
            self.objects[*n as usize - 1] = e.clone();
            return *n;
        }
        self.objects.push(e.clone());
        let n = self.objects.len() as u64;
        self.known.insert(id, n);
        n
    }

    fn ints(&self, a: *mut SAFEARRAY) -> Vec<i32> {
        unsafe {
            let mut out = std::ptr::null_mut();
            let n = self.ui.IntSafeArrayToNativeArray(a, &mut out).unwrap_or(0);
            let _ = windows::Win32::System::Ole::SafeArrayDestroy(a);
            if out.is_null() {
                return vec![];
            }
            let all = std::slice::from_raw_parts(out, n.max(0) as usize).to_vec();
            windows::Win32::System::Com::CoTaskMemFree(Some(out as *const _));
            all
        }
    }

    fn node(&mut self, e: &IUIAutomationElement, hidden: bool, depth: u64, root: bool) -> Option<Json> {
        unsafe {
            let visible = !e.CachedIsOffscreen().is_ok_and(|b| b.as_bool());
            if !visible && !hidden {
                return None;
            }
            let RECT { left, top, right, bottom } = e.CachedBoundingRectangle().unwrap_or_default();
            let value = e.GetCachedPropertyValue(UIA_ValueValuePropertyId).map(|v| text(&v)).unwrap_or_default();
            let said = e.CachedName().map(|n| n.to_string()).unwrap_or_default();
            let inside: Vec<IUIAutomationElement> = e.GetCachedChildren().and_then(|c| (0..c.Length()?).map(|i| c.GetElement(i)).collect()).unwrap_or_default();
            let more = depth == 1 && !inside.is_empty();
            let (windows, inside): (Vec<_>, Vec<_>) = inside.into_iter().partition(|c| is_top(c));
            if depth > 1 {
                let windows: Vec<Json> = windows.iter().filter_map(|w| self.node(w, hidden, depth - 1, true)).collect();
                self.apart.extend(windows);
            }
            let children: Vec<Json> = if depth == 1 { vec![] } else { inside.iter().filter_map(|c| self.node(c, hidden, depth - 1, false)).collect() };
            Some(json!({
                "object": self.number(e), "class": type_name(e.CachedControlType().map_or(0, |t| t.0)), "name": e.CachedAutomationId().map(|n| n.to_string()).unwrap_or_default(),
                "text": if value.is_empty() { said } else { value }, "x": left, "y": top, "width": right - left, "height": bottom - top, "visible": visible,
                "map": self.in_map(e, root, true), "enabled": e.CachedIsEnabled().is_ok_and(|b| b.as_bool()), "children": children, "more": more,
            }))
        }
    }

    /// How the map would recognise it, as `mapping::Control` says it: the window, by its class and its title, and what is inside, by the
    /// accessibility.
    fn in_map(&self, e: &IUIAutomationElement, top: bool, cached: bool) -> Json {
        let t = |p| text(&unsafe { if cached { e.GetCachedPropertyValue(p) } else { e.GetCurrentPropertyValue(p) } }.unwrap_or_default());
        if top {
            // Not the class that the accessibility says: in WPF it is another one.
            let h = windows::Win32::Foundation::HWND(t(UIA_NativeWindowHandlePropertyId).parse::<i32>().unwrap_or(0) as isize as *mut _);
            // The name of the form does not change with its title.
            let own = match own_name(&t(UIA_FrameworkIdPropertyId), &t(UIA_AutomationIdPropertyId)) { Some(n) if n.starts_with("|WinForms:") => n, _ => String::new() };
            return json!({"class": format!("Window:{}{own}", steady(&crate::app::window_class(h))), "name": t(UIA_NamePropertyId)});
        }
        // TestComplete knows the controls of Windows by their window. Those whose text changes, or without it, have to be told in the other way.
        let sort = type_name(t(UIA_ControlTypePropertyId).parse().unwrap_or(0));
        let (framework, id) = (t(UIA_FrameworkIdPropertyId), t(UIA_AutomationIdPropertyId));
        let own = own_name(&framework, &id);
        if (framework == "Win32" || framework == "WinForm" && own.is_none()) && !["Edit", "Document", "Text", "ComboBox", "List", "StatusBar"].contains(&sort.as_str()) {
            let h = windows::Win32::Foundation::HWND(t(UIA_NativeWindowHandlePropertyId).parse::<i32>().unwrap_or(0) as isize as *mut _);
            let caption = if h.is_invalid() { String::new() } else { crate::app::window_text(h) };
            if !caption.is_empty() {
                return json!({"class": format!("Window:{}", steady(&crate::app::window_class(h))), "name": caption});
            }
        }
        // What separates them cannot be in them.
        let part = |p| t(p).replace('/', " ");
        let window = !["", "0"].contains(&t(UIA_NativeWindowHandlePropertyId).as_str());
        let class = format!("UIA:{}/{}/{}{}", part(UIA_FrameworkIdPropertyId), steady(&part(UIA_ClassNamePropertyId)), part(UIA_LocalizedControlTypePropertyId), if window { "/window" } else { "" });
        let said = t(UIA_NamePropertyId);
        // In WPF, one without a name is known by the text that it shows.
        let bar = framework == "WPF" && sort == "Menu" && said.is_empty();
        let own = own.or_else(|| (bar || framework == "WPF" && !said.is_empty() && ["Button", "CheckBox", "RadioButton", "TabItem", "MenuItem", "ListItem", "Text"].contains(&sort.as_str())).then(|| format!("|WPFText:{said}")));
        json!({"class": class + &own.unwrap_or_default(), "name": crate::app::seen::identifier_of(&said, &id, &sort)})
    }

    /// A control as `at` says it: with those that contain it.
    fn about(&mut self, e: &IUIAutomationElement) -> Win<Json> {
        let twin = self.has_twin(e, is_top(e));
        let (mut chain, mut at) = (Vec::new(), Some(e.clone()));
        while let Some(x) = at {
            let top = is_top(&x);
            chain.insert(0, self.in_map(&x, top, false));
            // A dialog is said to be inside the window that opened it, but in the map it is directly in the program.
            at = if top { None } else { unsafe { self.walker.GetParentElement(&x) }.ok() };
        }
        Ok(json!({"object": self.number(e), "area": Self::area(e), "chain": chain, "twin": twin, "windowed": true}))
    }

    /// The number that a control has inside of its program of .NET, for the inspector; or that of something of it, that has been shown before.
    fn in_net(&mut self, q: &Json) -> Option<i64> {
        use windows::Win32::System::Threading::{IsWow64Process, OpenProcess, PROCESS_ALL_ACCESS};
        if let Some(n) = q["object"].as_u64().filter(|n| *n > OF_NET) {
            return Some((n - OF_NET) as i64);
        }
        let e = self.object(q).ok()?.clone();
        let kind = unsafe { e.CurrentFrameworkId() }.ok()?.to_string();
        let mut window = unsafe { e.CurrentNativeWindowHandle() }.map_or(0, |h| h.0 as i64);
        if kind == "WPF" {
            let mut at = Some(e.clone());
            while let Some(x) = at.filter(|_| window == 0) {
                window = unsafe { x.CurrentNativeWindowHandle() }.map_or(0, |h| h.0 as i64);
                at = unsafe { self.walker.GetParentElement(&x) }.ok();
            }
        }
        if window == 0 || !["WPF", "WinForm"].contains(&kind.as_str()) {
            return None;
        }
        let id = Val::List(self.identity(&e).into_iter().map(|i| Val::Int(i.into())).collect());
        if self.inside.is_none() {
            let open = || unsafe {
                let process = OpenProcess(PROCESS_ALL_ACCESS, false, self.pid).ok()?;
                let mut small = windows::core::BOOL(0);
                let link = IsWow64Process(process, &mut small).ok().and_then(|()| crate::clr::Link::open(process, self.pid, small.as_bool()).ok());
                let _ = windows::Win32::Foundation::CloseHandle(process);
                link
            };
            self.inside = Some(open());
        }
        let found = self.inside.as_mut()?.as_mut()?.ask(vec![Val::Str("find".into()), Val::Int(window), id, Val::Str(kind)]).ok()?.int();
        (found != 0).then_some(found)
    }

    /// What something of .NET has, as `members` gives it.
    fn members_of_net(&mut self, n: i64) -> Vec<Json> {
        let Some(link) = self.inside.as_mut().and_then(Option::as_mut) else { return vec![] };
        let Ok(all) = link.ask(vec![Val::Str("look".into()), Val::Int(0), Val::Int(n)]) else { return vec![] };
        all.list().iter().map(|m| {
            let part = |i: usize| m.list().get(i).cloned().unwrap_or(Val::Nil);
            let params: Vec<Json> = part(6).list().iter().map(|p| json!({"name": p.list().first().map_or("", Val::str), "type": p.list().get(1).map_or("", Val::str), "var": false})).collect();
            json!({
                "name": part(2).str(), "kind": part(0).str(), "class": part(1).str(), "type": part(3).str(), "writable": false, "value": if let Val::Str(t) = part(4) { json!(t) } else { Json::Null },
                "object": if part(5).int() > 0 { json!(OF_NET + part(5).int() as u64) } else { Json::Null }, "params": params, "result": part(7).str(),
            })
        }).collect()
    }

    fn object(&self, q: &Json) -> Result<&IUIAutomationElement, String> {
        let n = q["object"].as_u64().ok_or("the object is missing")?;
        self.objects.get((n as usize).wrapping_sub(1)).ok_or_else(|| "that object is no longer there".into())
    }

    /// The text or the picture that a button draws are the button.
    fn whole(&self, mut e: IUIAutomationElement) -> IUIAutomationElement {
        let sort = |e: &IUIAutomationElement| type_name(unsafe { e.CurrentControlType() }.map_or(0, |t| t.0));
        while ["Text", "Image"].contains(&sort(&e).as_str()) {
            match unsafe { self.walker.GetParentElement(&e) } {
                Ok(p) if ["Button", "CheckBox", "RadioButton", "ListItem", "TabItem", "TreeItem", "MenuItem", "Hyperlink", "SplitButton", "HeaderItem"].contains(&sort(&p).as_str()) => e = p,
                _ => break,
            }
        }
        e
    }

    /// Whether there is another one by its side that the map could not tell apart.
    fn has_twin(&self, e: &IUIAutomationElement, top: bool) -> bool {
        let own = self.in_map(e, top, false);
        let mut at = unsafe { self.walker.GetParentElement(e).and_then(|p| self.walker.GetFirstChildElement(&p)) }.ok();
        while let Some(x) = at {
            if !unsafe { self.ui.CompareElements(&x, e) }.is_ok_and(|b| b.as_bool()) && self.in_map(&x, top, false) == own {
                return true;
            }
            at = unsafe { self.walker.GetNextSiblingElement(&x) }.ok();
        }
        false
    }

    /// One that has already been given a number.
    pub fn numbered(&self, n: u32) -> Option<IUIAutomationElement> {
        self.objects.get((n as usize).wrapping_sub(1)).cloned()
    }

    /// The type of a control of .NET, `System.Windows.Forms.RadioButton`. One of WinForms says it to who asks its window; WPF only says the last part of its name.
    /// An error when its window has not answered in time.
    pub fn clr(e: &IUIAutomationElement) -> Result<Option<String>, ()> {
        // Neither of them changes: what has been read with all the others is not asked again.
        Ok(match unsafe { e.CachedFrameworkId().or_else(|_| e.CurrentFrameworkId()) }.unwrap_or_default().to_string().as_str() {
            "WinForm" => return window_of(e).map_or(Ok(None), clr_of_window),
            "WPF" => unsafe { e.CurrentClassName() }.ok().map(|c| c.to_string()).filter(|c| !c.is_empty() && !c.starts_with("HwndWrapper")),
            _ => None,
        })
    }

    /// Whether it is one of those that `property` answers.
    pub fn knows(name: &str) -> bool {
        PROPERTIES.iter().any(|p| p.0.eq_ignore_ascii_case(name))
    }

    pub fn property(e: &IUIAutomationElement, name: &str) -> Option<String> {
        if name.eq_ignore_ascii_case("ClrClassName") {
            return Self::clr(e).ok()?.map(|t| last_part(&t).to_string());
        }
        if name.eq_ignore_ascii_case("ClrFullClassName") {
            // WPF does not say the whole of it here. One of WinForms may have no space.
            return Self::clr(e).ok()?.filter(|t| t.contains('.') || unsafe { e.CachedFrameworkId().or_else(|_| e.CurrentFrameworkId()) }.is_ok_and(|f| f == "WinForm"));
        }
        let p = PROPERTIES.iter().find(|p| p.0.eq_ignore_ascii_case(name))?;
        let v = unsafe { e.GetCurrentPropertyValueEx(p.1, true) }.ok()?;
        let t = text(&v);
        Some(if p.0 == "ControlType" { type_name(t.parse().unwrap_or(0)) } else { t })
    }

    fn area(e: &IUIAutomationElement) -> [i32; 4] {
        let r = unsafe { e.CurrentBoundingRectangle() }.unwrap_or_default();
        [r.left, r.top, r.right - r.left, r.bottom - r.top]
    }

    /// As it is asked in `inspect.rs`.
    pub fn answer(&mut self, q: &Json) -> Result<Json, String> {
        let win = |e: windows::core::Error| format!("the program does not answer: {}", said(&e));
        match q["do"].as_str().unwrap_or("") {
            "tree" => {
                let (hidden, depth) = (q["hidden"].as_bool().unwrap_or(false), q["depth"].as_u64().unwrap_or(u64::MAX));
                let scope = |inside: bool| if depth <= 1 && !inside { TreeScope(TreeScope_Element.0 | TreeScope_Children.0) } else { TreeScope_Subtree };
                let roots = if q["object"].is_null() {
                    let asked = self.asked(scope(false)).map_err(win)?;
                    self.windows().map_err(win)?.into_iter().filter_map(|w| unsafe { w.BuildUpdatedCache(&asked) }.ok()).collect()
                } else {
                    // One level more: whether those inside have something.
                    let asked = self.asked(TreeScope_Subtree).map_err(win)?;
                    let e = unsafe { self.object(q)?.BuildUpdatedCache(&asked) }.map_err(win)?;
                    unsafe { e.GetCachedChildren().and_then(|c| (0..c.Length()?).map(|i| c.GetElement(i)).collect::<Win<Vec<_>>>()) }.unwrap_or_default()
                };
                self.apart.clear();
                let mut out: Vec<Json> = roots.iter().filter_map(|e| self.node(e, hidden, depth, is_top(e))).collect();
                if q["object"].is_null() {
                    out.append(&mut self.apart);
                }
                Ok(Json::Array(out))
            }
            "members" => {
                let own = self.in_net(q).map(|n| self.members_of_net(n)).unwrap_or_default();
                if q["object"].as_u64().is_some_and(|n| n > OF_NET) {
                    return Ok(Json::Array(own));
                }
                let e = self.object(q)?;
                let mut out: Vec<Json> = PROPERTIES.iter().filter_map(|(name, _, kind)| {
                    let v = Self::property(e, name).filter(|v| !v.is_empty())?;
                    Some(json!({"name": name, "kind": "property", "class": "UI Automation", "type": kind, "writable": false, "value": v, "object": null, "params": [], "result": ""}))
                }).collect();
                for name in ["ClrClassName", "ClrFullClassName"] {
                    if let Some(v) = Self::property(e, name) {
                        out.push(json!({"name": name, "kind": "property", "class": ".NET", "type": "string", "writable": false, "value": v, "object": null, "params": [], "result": ""}));
                    }
                }
                for (name, p) in ACTIONS {
                    if unsafe { e.GetCurrentPropertyValue(p) }.is_ok_and(|v| text(&v) == "True") {
                        let params = if name == "SetValue" { json!([{"name": "Value", "type": "string", "var": false}]) } else { json!([]) };
                        out.push(json!({"name": name, "kind": "method", "class": "UI Automation", "type": "", "writable": false, "value": null, "object": null, "params": params, "result": ""}));
                    }
                }
                for name in crate::app::seen::usual_members(&Self::sort(e)) {
                    out.push(json!({"name": name, "kind": "testcomplete", "class": "TestComplete", "type": "", "writable": false, "value": null, "object": null, "params": [], "result": ""}));
                }
                // What is known by both is shown as the scripts take it.
                own.into_iter().filter(|m| !out.iter().any(|o| o["name"].as_str().is_some_and(|n| m["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(n))))).collect::<Vec<_>>().into_iter().for_each(|m| out.push(m));
                Ok(Json::Array(out))
            }
            "get" => {
                let name = q["member"].as_str().unwrap_or("");
                if let Some(v) = crate::app::seen::usual_value(self, self.object(q)?, name) {
                    return Ok(json!({"value": v, "object": null}));
                }
                // The inspector asks this to know how it is told from others.
                let name = if name.eq_ignore_ascii_case("Caption") || name.eq_ignore_ascii_case("Text") { "Name" } else { name };
                Self::property(self.object(q)?, name).map(|v| json!({"value": v, "object": null})).ok_or_else(|| format!("it has no '{name}'"))
            }
            "at" => {
                let n = |k: &str| q[k].as_i64().unwrap_or(0) as i32;
                let e = unsafe { self.ui.ElementFromPoint(POINT { x: n("x"), y: n("y") }) }.map_err(win)?;
                if unsafe { e.CurrentProcessId() }.map_err(win)? != self.pid as i32 {
                    return Ok(Json::Null);
                }
                let e = self.whole(e);
                self.about(&e).map_err(win)
            }
            "where" => {
                let e = self.object(q)?;
                Ok(json!({"area": Self::area(e), "visible": !unsafe { e.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool())}))
            }
            "picture" => {
                let png = crate::screen::capture(self.pid).and_then(|p| p.part(Self::area(self.object(q).ok()?))?.png());
                Ok(png.map_or(Json::Null, |p| json!({"png": p.iter().map(|b| format!("{b:02x}")).collect::<String>()})))
            }
            "rows" => {
                let e = self.object(q)?.clone();
                let (columns, rows) = crate::app::seen::texts(self, &e);
                Ok(json!({"columns": columns, "rows": rows}))
            }
            "store" => {
                let e = self.object(q)?.clone();
                if self.runtime.is_none() {
                    self.runtime = Some(Box::new(crate::attached(Some(&self.pid.to_string()), crate::project::Project::empty(), true)?));
                }
                let rt = self.runtime.as_ref().unwrap();
                let done = crate::app::made_of_element(rt, &e).and_then(|o| crate::inspect::stored(rt, &o, q));
                done.map_err(|e| if let crate::value::Flow::Error(m) = e { m } else { "the request was interrupted".into() })
            }
            other => Err(format!("unknown request '{other}'")),
        }
    }
}

impl crate::inspect::Program for Seen {
    fn answer(&mut self, q: &Json) -> Result<Json, String> {
        Seen::answer(self, q)
    }
}

impl Seen {
    fn sort(e: &IUIAutomationElement) -> String {
        type_name(unsafe { e.CurrentControlType() }.map_or(0, |t| t.0))
    }

    /// The control that a step has to name for what has been touched: an item is of its list, and a cell of its grid.
    fn target(&mut self, touched: IUIAutomationElement) -> Option<record::Target> {
        let walker = self.walker.clone();
        let up = |e: &IUIAutomationElement| unsafe { walker.GetParentElement(e) }.ok();
        let touched = self.whole(touched);
        let (mut e, mut kind) = (touched.clone(), "other");
        let (mut menu, mut member) = (None, None);
        match Self::sort(&touched).as_str() {
            "Button" | "RadioButton" | "SplitButton" | "Hyperlink" => kind = "button",
            "CheckBox" => kind = "check",
            "ComboBox" => kind = "combo",
            "Window" => kind = "form",
            "MenuItem" => {
                // From the first one, how it is reached. In some, those that unfold are in a list apart.
                let mut path: Vec<String> = vec![];
                loop {
                    let Some(mut p) = up(&e) else { break };
                    if Self::sort(&p) == "Menu" {
                        match up(&p) {
                            Some(q) if Self::sort(&q) == "MenuItem" => p = q,
                            _ => break,
                        }
                    }
                    if Self::sort(&p) != "MenuItem" {
                        break;
                    }
                    path.insert(0, Self::property(&e, "Name").unwrap_or_default());
                    e = p;
                }
                // In others, nothing says of whom that list is: of the last one that was opened, unless it is beside it.
                if let Some((first, before, _)) = self.unfolded.clone().filter(|_| path.is_empty()) {
                    let same = |a: Option<IUIAutomationElement>, b: Option<IUIAutomationElement>| a.zip(b).is_some_and(|(a, b)| unsafe { self.ui.CompareElements(&a, &b) }.is_ok_and(|x| x.as_bool()));
                    if !same(up(&first), up(&touched)) {
                        path = [before, vec![Self::property(&touched, "Name").unwrap_or_default()]].concat();
                        e = first;
                    }
                }
                // In TestComplete, the menu of WinForms is of its form, and that of WPF, a control: they are not used by their entries.
                let of = up(&e).and_then(|bar| match (Self::sort(&bar).as_str(), Self::property(&bar, "FrameworkId").as_deref()) {
                    ("MenuBar", Some("WinForm")) => {
                        let mut at = bar;
                        while !is_top(&at) {
                            at = up(&at)?;
                        }
                        Some((at, "StripMainMenu"))
                    }
                    ("Menu", Some("WPF")) if Self::property(&bar, "ClassName").as_deref() == Some("Menu") => Some((bar, "WPFMenu")),
                    _ => None,
                });
                let expands = unsafe { touched.GetCurrentPropertyValue(UIA_IsExpandCollapsePatternAvailablePropertyId) }.is_ok_and(|v| text(&v) == "True");
                let opens = expands && Self::property(&touched, "ExpandCollapseState").is_some_and(|s| s != "3")
                    || unsafe { self.walker.GetFirstChildElement(&touched) }.is_ok_and(|c| Self::sort(&c) == "MenuItem");
                self.unfolded = opens.then(|| (e.clone(), path.clone(), touched.clone()));
                if opens {
                    menu = Some(String::new());
                } else if let Some((owner, name)) = of {
                    path.insert(0, Self::property(&e, "Name").unwrap_or_default());
                    menu = Some(path.join("|"));
                    (e, member) = (owner, Some(name));
                } else if !path.is_empty() {
                    menu = Some(path.join("|"));
                }
            }
            own => {
                let mut at = Some(touched.clone());
                while let Some(x) = at {
                    let found = match Self::sort(&x).as_str() {
                        "List" => "list",
                        "Tab" if own == "TabItem" => "tabs",
                        "DataGrid" | "Table" => "grid",
                        // Its list, unfolded in a window apart.
                        "ComboBox" => if own == "ListItem" { "unfolded" } else { "combo" },
                        "Window" => break,
                        _ => {
                            at = up(&x);
                            continue;
                        }
                    };
                    // The button that unfolds it is of the combo, and what is written in a grid is of its cell.
                    (e, kind) = (x, found);
                    break;
                }
                if kind == "other" && ["Edit", "Document"].contains(&own) {
                    kind = "edit";
                }
            }
        }
        let mut about = self.about(&e).ok()?;
        if let Some(m) = menu {
            about["menu"] = json!(m);
        }
        if let Some(m) = member {
            about["member"] = json!(m);
        }
        Some(record::Target { object: self.number(&e) as u32, kind, about })
    }

    fn own(&self, e: &IUIAutomationElement) -> bool {
        unsafe { e.CurrentProcessId() }.is_ok_and(|p| p == self.pid as i32)
    }
}

/// The accessibility says all of it, without anything inside the program.
impl record::Eyes for Seen {
    fn at(&mut self, x: i32, y: i32) -> Option<(record::Target, (i64, i64))> {
        let e = unsafe { self.ui.ElementFromPoint(POINT { x, y }) }.ok().filter(|e| self.own(e))?;
        // Some menus only say that it is somewhere in them.
        let e = if Self::sort(&e) != "Menu" { e } else {
            let has = |c: &IUIAutomationElement| { let [l, t, w, h] = Self::area(c); (l..l + w).contains(&x) && (t..t + h).contains(&y) };
            // Not even its entries, sometimes: those are of the one that unfolded it.
            let first = |e: &IUIAutomationElement| unsafe { self.walker.GetFirstChildElement(e) }.ok();
            let mut at = first(&e).or_else(|| first(&self.unfolded.as_ref()?.2));
            while let Some(c) = at.clone().filter(|c| !has(c)) {
                at = unsafe { self.walker.GetNextSiblingElement(&c) }.ok();
            }
            at.unwrap_or(e)
        };
        let target = self.target(e)?;
        let area = Self::area(self.objects.get(target.object as usize - 1)?);
        // A point is written in the measures of a screen without scale, as the tests use it.
        let scale = 96.0 / f64::from(unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(POINT { x, y })) }.max(96));
        let part = |n: i32| (f64::from(n) * scale).round() as i64;
        Some((target, (part(x - area[0]), part(y - area[1]))))
    }
    fn focused(&mut self) -> Option<record::Target> {
        let e = unsafe { self.ui.GetFocusedElement() }.ok().filter(|e| self.own(e))?;
        self.target(e)
    }
    fn text(&mut self, o: u32) -> Option<String> {
        self.numbered(o).map(|e| crate::app::seen::written_in(&e))
    }
    fn secret(&mut self, o: u32) -> bool {
        self.numbered(o).is_some_and(|e| Self::property(&e, "IsPassword").is_some_and(|v| v == "True"))
    }
    fn unfolded(&mut self, o: u32) -> bool {
        self.numbered(o).is_some_and(|e| Self::property(&e, "ExpandCollapseState").is_some_and(|v| v == "1"))
    }
    fn checked(&mut self, o: u32) -> Option<bool> {
        Self::property(&self.numbered(o)?, "ToggleState").filter(|v| !v.is_empty()).map(|v| v != "0")
    }
    fn item(&mut self, o: u32) -> Option<Json> {
        crate::app::seen::chosen_text(&self.numbered(o)?).map(Json::from)
    }
    fn page(&mut self, o: u32) -> Option<String> {
        crate::app::seen::chosen_text(&self.numbered(o)?)
    }
    fn cell(&mut self, o: u32) -> Option<(i64, i64)> {
        let e = self.numbered(o)?;
        let mut at = unsafe { self.ui.GetFocusedElement() }.ok().filter(|f| self.own(f));
        // The one that has the keyboard is a cell, or what is written in it.
        while let Some(x) = at {
            if let Some(found) = crate::app::seen::cell_of(self, &e, &x) {
                return Some(found);
            }
            at = unsafe { self.walker.GetParentElement(&x) }.ok().filter(|p| !unsafe { self.ui.CompareElements(p, &e) }.is_ok_and(|b| b.as_bool()));
        }
        None
    }
    fn calm(&mut self) {
        crate::app::seen::attended(self.pid, 5, std::time::Duration::from_secs(5));
    }
    fn window(&mut self, window: windows::Win32::Foundation::HWND) -> Option<record::Target> {
        let e = unsafe { self.ui.ElementFromHandle(window) }.ok()?;
        self.target(e)
    }
    fn worth(&mut self, t: &record::Target) -> Option<(&'static str, Json)> {
        let e = self.numbered(t.object)?;
        match t.kind {
            "edit" | "combo" => return Some(("wText", json!(crate::app::seen::written_in(&e)))),
            "check" => return self.checked(t.object).map(|v| ("wState", json!(i64::from(v)))),
            "list" => if let Some(v) = self.item(t.object) { return Some(("wText", json!(v))); },
            "grid" => return Some(("wRowCount", json!(crate::app::seen::texts(self, &e).1.len()))),
            _ => {}
        }
        match Self::sort(&e).as_str() {
            "RadioButton" => Some(("wState", json!(i64::from(Self::property(&e, "IsSelected").is_some_and(|v| v == "True"))))),
            "Text" => Some(("wText", json!(crate::app::seen::written_in(&e)))),
            _ => Some(("VisibleOnScreen", json!(true))),
        }
    }
}

/// Whether it is a window by itself, and not a part of another one.
pub fn is_top(e: &IUIAutomationElement) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor};
    let h = unsafe { e.CachedNativeWindowHandle().or_else(|_| e.CurrentNativeWindowHandle()) }.map(|h| windows::Win32::Foundation::HWND(h.0)).unwrap_or_default();
    !h.is_invalid() && unsafe { GetAncestor(h, GA_ROOT) } == h
}

/// How TestComplete knows a control of WinForms or WPF: by the name that the program gives it, that the accessibility has as its identifier. Those
/// without a name have there the number of their window, or nothing.
fn own_name(framework: &str, id: &str) -> Option<String> {
    let kind = match framework { "WinForm" => "WinForms", "WPF" => "WPF", _ => return None };
    (!id.is_empty() && !id.bytes().all(|b| b.is_ascii_digit())).then(|| format!("|{kind}:{id}"))
}

/// A class of window without what changes in each run: `HwndWrapper[...]` of WPF and `WindowsForms10.Window.8.app...`.
fn steady(class: &str) -> String {
    if class.starts_with("HwndWrapper[") {
        return "HwndWrapper*".into();
    }
    class.find(".app.").filter(|_| class.starts_with("WindowsForms10.")).map_or_else(|| class.into(), |i| format!("{}.*", &class[..i]))
}

/// Whether a process has to be looked at in this way: all but those of Delphi, of 32 bits.
pub fn suits(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, FreeLibrary};
    use windows::Win32::System::LibraryLoader::{FindResourceW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW};
    use windows::Win32::System::Threading::{IsWow64Process, OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::core::{BOOL, PCWSTR, PWSTR, w};
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let (mut small, mut path, mut len) = (BOOL::default(), [0u16; 1024], 1023);
        let known = IsWow64Process(process, &mut small).is_ok() && QueryFullProcessImageNameW(process, PROCESS_NAME_FORMAT(0), PWSTR(path.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        if !known {
            return false;
        }
        // Delphi puts this in every program with windows. Only as data: nothing of it is run.
        let delphi = LoadLibraryExW(PCWSTR(path.as_ptr()), None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE).is_ok_and(|m| {
            let found = !FindResourceW(Some(m), w!("DVCLAL"), PCWSTR(10 as *const u16)).is_invalid();
            let _ = FreeLibrary(m);
            found
        });
        !(small.as_bool() && delphi)
    }
}

pub fn serve(pid: u32) -> Result<bool, String> {
    // In the real pixels of the screen, whatever the scale.
    real(|| {
        let mut seen = Seen::new(pid).map_err(|e| format!("Windows does not let the controls of other programs be looked at: {}", e.message()))?;
        crate::inspect::attend(&mut seen, pid)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_goes_without_its_library() {
        assert_eq!(plain_type("System.Windows.Forms.UpDownBase+UpDownEdit, System.Windows.Forms, Version=4.0.0.0, Culture=neutral"), "System.Windows.Forms.UpDownBase+UpDownEdit");
        assert_eq!(["System.Windows.Forms.UpDownBase+UpDownEdit", "Shop.List`1[[System.Int32, mscorlib]]", "MainForm"].map(last_part), ["UpDownEdit", "List`1", "MainForm"]);
        assert_eq!((plain_type("A.B`1[[System.Int32, mscorlib]], Lib, Version=1"), plain_type("")), ("A.B`1[[System.Int32, mscorlib]]", ""));
    }
}
