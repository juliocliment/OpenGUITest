//! What is only of programs made with Delphi (VCL): names of its classes, grids, tabs, boxes and menus.

use super::*;

/// Class from which all the controls of a kind come.
pub(super) fn class(k: Kind) -> &'static str {
    match k {
        Kind::Form => "TCustomForm",
        Kind::Button => "TButtonControl",
        Kind::Edit => "TCustomEdit",
        Kind::Combo => "TCustomCombo",
        Kind::List => "TCustomListControl",
        Kind::Grid => "TCustomGrid",
        Kind::Window => "TWinControl",
        Kind::ComboBox => "TCustomComboBox",
        Kind::ListBox => "TCustomListBox",
        Kind::Control => "TControl",
        Kind::MenuItem => "TMenuItem",
        Kind::Menu => "TMenu",
    }
}

/// What TestComplete adds to each class and the runner understands, for the inspector. Values are read with "get".
pub const MEMBERS: &[(&str, &str)] = &[
    ("TControl", "Exists VisibleOnScreen WaitProperty Click ClickR DblClick HoverMouse Drag"),
    ("TWinControl", "WndClass WndCaption Keys SetFocus"),
    ("TButtonControl", "ClickButton wState wChecked"),
    ("TCustomEdit", "wText SetText"),
    ("TCustomCombo", "wText SetText ClickItem wItemCount wItemList wItem wSelectedItem"),
    ("TCustomListBox", "ClickItem ClickItemXY SelectItem wItemCount wItemList wItem wSelectedItem"),
    ("TCustomGrid", "wRowCount wColumnCount wValue ClickCell DblClickCell ClickColumnHeader"),
    ("TCustomTabControl", "ClickTab"),
    ("TCustomForm", "Close Activate"),
];

pub(super) const TCM_GETITEMRECT: u32 = 0x130A;

pub(super) fn click_tab(rt: &Runtime, p: Place, wanted: &Value) -> Res<()> {
    let Place::Delphi(o) = p else { return fail("tabs of another kind of application, not implemented") };
    let spot = ready(rt, p)?;
    // Hidden pages have no tab: positions count only the visible ones.
    let n = get(rt, o, "PageCount", &[])?.to_int()?;
    let active = get(rt, o, "ActivePage", &[]).ok().and_then(native);
    let (mut tabs, mut current) = (Vec::new(), None);
    for i in 0..n {
        let Value::Obj(page) = get(rt, o, "Pages", &[Value::Int(i)])? else { continue };
        let page = page.as_any().downcast_ref::<Native>().unwrap().0;
        if get(rt, page, "TabVisible", &[])?.truthy()? {
            if active == Some(page) {
                current = Some(tabs.len());
            }
            tabs.push(get(rt, page, "Caption", &[])?.text());
        }
    }
    let i = item_index(&tabs, wanted)?;
    // TestComplete does not press it.
    if current == Some(i as usize) {
        rt.log.as_testcomplete(|| Some(crate::said::tab_is_there(&tabs[i as usize])));
        rt.log.add(Level::Message, format!("the tab '{}' is already selected", tabs[i as usize]), "");
        return Ok(());
    }
    let (l, t, r, b) = rect(rt, spot.window, TCM_GETITEMRECT, i)?;
    let mut at = POINT { x: (l + r) / 2, y: (t + b) / 2 };
    let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(spot.window, &mut at) };
    click(rt, p, Some((at.x - spot.x, at.y - spot.y)), LEFT, false, 0)
}

/// First row and column that count. For TestComplete, the fixed ones (headers) do not: row 0 is the
/// first one with data. `Cells`, which is Delphi's, does count them.
pub(super) fn origin(rt: &Runtime, o: u32) -> Res<(i64, i64)> {
    Ok((get(rt, o, "FixedRows", &[])?.to_int()?, get(rt, o, "FixedCols", &[])?.to_int()?))
}

pub(super) fn row_count(rt: &Runtime, o: u32) -> Res<i64> {
    Ok(get(rt, o, "RowCount", &[])?.to_int()? - origin(rt, o)?.0)
}

/// Grid cells are given as (row, column); the column may be its header text. A click on a header has
/// no row.
pub(super) fn click_cell(rt: &Runtime, p: Place, row: Option<&Value>, column: &Value, double: bool, shift: i64) -> Res<()> {
    let Place::Delphi(o) = p else { return fail("grid of another kind of application, not implemented") };
    let spot = ready(rt, p)?;
    let (first_row, first_column) = origin(rt, o)?;
    let column = match column {
        Value::Str(name) if name.trim().parse::<i64>().is_err() => {
            let n = get(rt, o, "ColCount", &[])?.to_int()?;
            let found = (0..n).find(|c| get(rt, o, "Cells", &[Value::Int(*c), Value::Int(0)]).is_ok_and(|v| v.text().trim() == name.trim()));
            found.ok_or_else(|| Flow::Error(format!("the grid has no column '{name}'")))?
        }
        v => v.to_int()? + first_column,
    };
    let row = row.map_or(Ok(0), |r| r.to_int().map(|r| r + first_row))?;
    let cell = |rt| get(rt, o, "CellRect", &[Value::Int(column), Value::Int(row)]);
    // Asked to the grid: for a row out of sight, some give the place of the header instead of none.
    let top = get(rt, o, "TopRow", &[])?.to_int()?;
    if row >= first_row && !(top..top + get(rt, o, "VisibleRowCount", &[])?.to_int()?).contains(&row) {
        ask(rt, vec![s("set"), Val::Obj(o), s("TopRow"), Val::List(vec![]), Val::Int(row)])?;
    }
    let r = cell(rt)?;
    let empty = |r: &Value| matches!(r, Value::List(l) if l.len() == 4 && (l[2].same(&l[0]) || l[3].same(&l[1])));
    let Value::List(l) = &r else { return fail("the grid does not say where the cell is") };
    if empty(&r) {
        return fail(format!("the cell ({row}, {column}) is not in view"));
    }
    let n = |i: usize| l[i].to_int().map(|v| v as i32);
    let mut at = POINT { x: (n(0)? + n(2)?) / 2, y: (n(1)? + n(3)?) / 2 };
    let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(spot.window, &mut at) };
    click(rt, p, Some((at.x - spot.x, at.y - spot.y)), LEFT, double, shift)
}

pub(super) fn checked(rt: &Runtime, p: Place) -> Res<i64> {
    if let Place::Seen(n) = p {
        return seen::checked(rt, n);
    }
    let Place::Delphi(o) = p else { return fail("check box of another kind of application, not implemented") };
    match get(rt, o, "State", &[]) {
        Ok(Value::Int(n)) => Ok(n),
        _ => Ok(i64::from(get(rt, o, "Checked", &[])?.truthy()?)),
    }
}

/// Popup menu of a control, for TestComplete: the one that is open and, if none is, its own or that
/// of its containers.
pub(super) fn popup_menu(rt: &Runtime, place: Place) -> Res<Option<Menu>> {
    let items = |menu: u32| Ok(native(get(rt, menu, "Items", &[])?).map(Menu));
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    loop {
        let open = open_menu(rt).map(|m| m.1).unwrap_or_default();
        if let Some(item) = rt.submenu.get() {
            if !open.is_empty() {
                return Ok(Some(Menu(item)));
            }
            rt.submenu.set(None);
        }
        for handle in open {
            if let Val::Obj(menu) = ask(rt, vec![s("menu"), Val::Int(handle)])? {
                return items(menu);
            }
        }
        let mut at = if let Place::Delphi(o) = place { Some(o) } else { None };
        while let Some(o) = at {
            if let Some(menu) = get(rt, o, "PopupMenu", &[]).ok().and_then(native) {
                return items(menu);
            }
            at = get(rt, o, "Parent", &[]).ok().and_then(native);
        }
        if Instant::now() > limit {
            return Ok(None);
        }
        pause();
    }
}

/// Text of a menu item as it is read: `&` only marks its key.
pub fn menu_text(caption: &str) -> String {
    caption.replace("&&", "\0").replace('&', "").replace('\0', "&")
}

/// Menu item of the program, that is also the menu it unfolds.
pub(super) struct Menu(u32);

impl Menu {
    pub(super) fn of(items: u32) -> Menu {
        Menu(items)
    }

    /// Items that are shown, separators included.
    fn items(&self, rt: &Runtime) -> Res<Vec<Menu>> {
        let mut out = Vec::new();
        for i in 0..get(rt, self.0, "Count", &[])?.to_int()? {
            if let Some(o) = native(get(rt, self.0, "Items", &[Value::Int(i)])?) {
                if get(rt, o, "Visible", &[])?.truthy()? {
                    out.push(Menu(o));
                }
            }
        }
        Ok(out)
    }

    fn caption(&self, rt: &Runtime) -> Res<String> {
        Ok(menu_text(&get(rt, self.0, "Caption", &[])?.text()))
    }

    /// `A|B|C`: finds the item and runs it, with the menu already closed.
    pub(super) fn click(&self, rt: &Runtime, path: &str) -> Res<Value> {
        let mut item = Menu(self.0);
        // Position of each one among those that are shown.
        let mut way = Vec::new();
        for step in path.split('|').filter(|p| !p.is_empty()) {
            let mut found = None;
            for (at, i) in item.items(rt)?.into_iter().enumerate() {
                let caption = i.caption(rt)?;
                if matches_pattern(step, &caption) || caption.trim() == step.trim() {
                    found = Some(i);
                    way.push(at);
                    break;
                }
            }
            item = found.ok_or_else(|| Flow::Error(format!("the menu has no '{step}' (in '{path}')")))?;
        }
        if !get(rt, item.0, "Enabled", &[])?.truthy()? {
            return fail(format!("the menu item '{path}' is disabled"));
        }
        let more = !item.items(rt)?.is_empty();
        // One that is not open is the own one of the control, that a user could not press either.
        if hand::real(rt) && open_menu(rt).is_some_and(|m| !m.1.is_empty()) {
            hand::menu(rt, &way, more)?;
            rt.submenu.set(more.then_some(item.0));
            if !more {
                settle(rt);
            }
            return Ok(Value::Empty);
        }
        // One with more inside only opens it.
        if more {
            rt.submenu.set(Some(item.0));
            return Ok(Value::Empty);
        }
        close_menu(rt);
        later(rt, item.0, "Click", &[])?;
        Ok(Value::Empty)
    }
}

impl Object for Menu {
    fn describe(&self) -> String {
        "PopupMenu".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "exists" => Ok(Value::Bool(true)),
            "count" => Ok(Value::Int(self.items(rt)?.len() as i64)),
            "caption" => self.caption(rt).map(Value::str),
            "submenu" => Ok(Value::obj(Menu(self.0))),
            "click" => self.click(rt, &a.first().map(|v| v.text()).unwrap_or_default()),
            "items" => match a.first() {
                None => Ok(Value::obj(Menu(self.0))),
                Some(i) => {
                    let i = i.to_int()?;
                    let found = usize::try_from(i).ok().and_then(|n| self.items(rt).map(|l| l.into_iter().nth(n)).transpose());
                    found.transpose()?.map(Value::obj).ok_or_else(|| Flow::Error(format!("the menu has no item {i}")))
                }
            },
            _ => get(rt, self.0, name, a),
        }
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], _value: Value) -> Res<()> {
        fail(format!("PopupMenu.{name} cannot be assigned"))
    }
}

/// Rows and columns that `control_rows` can read; a list has one column.
fn control_size(rt: &Runtime, o: &Rc<dyn Object>) -> Res<(usize, usize)> {
    let p = locate(rt, o)?;
    match p {
        Place::Seen(n) => seen::whole_table(rt, n).map(|t| (t.1.len(), t.0.len().max(t.1.first().map_or(0, Vec::len)))),
        Place::Delphi(ptr) if is(rt, p, &[Kind::Grid]) => {
            let columns = get(rt, ptr, "ColCount", &[])?.to_int()? - origin(rt, ptr)?.1;
            Ok((row_count(rt, ptr)?.max(0) as usize, columns.max(0) as usize))
        }
        Place::Delphi(_) if is(rt, p, &[Kind::Combo, Kind::List, Kind::ListBox]) => Ok((items(rt, p)?.len(), 1)),
        _ => fail("it is neither a grid nor a list"),
    }
}

/// Names that TestComplete gives to its columns when it stores a table: those of the header of a grid, and always
/// the same one in a list. Empty, those it leaves unnamed.
fn control_columns(rt: &Runtime, o: &Rc<dyn Object>, columns: usize) -> Res<Vec<String>> {
    let p = locate(rt, o)?;
    match p {
        Place::Seen(n) => seen::whole_table(rt, n).map(|t| t.0),
        Place::Delphi(ptr) if is(rt, p, &[Kind::Grid]) => {
            let (first_row, first_column) = origin(rt, ptr)?;
            // Seen in the stored tables: without fixed columns it leaves them unnamed, even if there is a header.
            if first_row == 0 || first_column == 0 {
                return Ok(vec![String::new(); columns]);
            }
            // A grid of a database has no cells to read, only what it draws.
            let name = |c| get(rt, ptr, "Cells", &[Value::Int(first_column + c), Value::Int(0)]).map(|v| v.text()).unwrap_or_default();
            Ok((0..columns as i64).map(name).collect())
        }
        _ => Ok(vec!["Items".into(); columns]),
    }
}

/// A grid or a list, as `inspect` gives it and as it is kept with the errors of the tables.
pub struct WholeControl {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl WholeControl {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({"columns": self.columns, "rows": self.rows})
    }
}

/// A table to compare with is much shorter; this is only so that a mistake does not take minutes.
const MOST_ROWS: usize = 5000;

pub fn whole_control(rt: &Runtime, o: &Rc<dyn Object>) -> Res<WholeControl> {
    let (rows, columns) = control_size(rt, o)?;
    if rows > MOST_ROWS {
        return fail(format!("it has {rows} rows, and at most {MOST_ROWS} are read"));
    }
    Ok(WholeControl { columns: control_columns(rt, o, columns)?, rows: control_rows(rt, o, columns)? })
}

/// Contents of a list or grid as text, to compare with a stored table.
pub fn control_rows(rt: &Runtime, o: &Rc<dyn Object>, columns: usize) -> Res<Vec<Vec<String>>> {
    let p = locate(rt, o)?;
    if let Place::Seen(n) = p {
        return seen::whole_table(rt, n).map(|t| t.1);
    }
    let Place::Delphi(ptr) = p else { return fail("control of another kind of application, not implemented") };
    if !is(rt, p, &[Kind::Grid]) {
        return Ok(items(rt, p)?.into_iter().map(|i| vec![i]).collect());
    }
    // In blocks, so that a big grid does not keep the program busy for long.
    let (rows, (first_row, first_column), mut out) = (row_count(rt, ptr)?, origin(rt, ptr)?, Vec::new());
    for first in (0..rows).step_by(200) {
        let n = (rows - first).min(200);
        let block = ask(rt, vec![s("cells"), Val::Obj(ptr), Val::Int(first_row + first), Val::Int(n), Val::Int(first_column), Val::Int(columns as i64)])?;
        out.extend(block.list().iter().map(|r| r.list().iter().map(|c| c.str().to_string()).collect()));
    }
    Ok(out)
}
