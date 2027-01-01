//! Pointing at the controls of the open program: choosing one by dragging the target over it, and showing where one is.

use super::*;
use openguitest_studio::frame::{self, Area, Frame};
use openguitest_studio::namemap::Map;

/// What the control under the target is for.
#[derive(Clone, PartialEq)]
pub(in super::super) enum To {
    /// To be seen in the inspector.
    Inspector,
    /// It is the object of a step, or of a table.
    Object(Place),
    /// Its picture goes to the image repository of a project, to a set.
    Picture(usize, String),
    /// To make a table with the rows that it has: in the inspector too.
    Rows,
}

/// What an object of the map is looked for in the open program for.
#[derive(Clone, Copy, PartialEq)]
pub(in super::super) enum Seek {
    /// To point at it on the screen.
    Point,
    /// To see it in the inspector.
    Choose,
    /// To put it in the map, that does not have it.
    Map,
}

/// The target, while it is dragged.
pub(super) struct Aim {
    to: To,
    from: (i32, i32),
    /// It has been taken away from its button.
    moved: bool,
    asked: Option<Instant>,
    /// It has been let go: the last answer is the good one.
    ended: bool,
}

/// An object that is being looked for in the open program, to point at it.
pub(super) struct Light {
    alias: String,
    /// The whole of what was asked for, when only what contains it has been found.
    asked: String,
    map: Box<Map>,
    project: usize,
    what: Seek,
    /// The program has it more than once.
    many: usize,
    found: bool,
}

/// What is drawn over the screen. The tests only take note.
#[derive(Default)]
pub(super) struct Pointer {
    #[cfg_attr(test, allow(dead_code))]
    frame: Option<Frame>,
    #[cfg(test)]
    pub shown: Vec<Option<Area>>,
}

impl Pointer {
    /// `flash`: only for a moment, and whether the editor comes back to the front after it.
    fn at(&mut self, area: Option<Area>, flash: Option<bool>) {
        #[cfg(test)]
        {
            self.shown.push(area);
            let _ = flash;
        }
        #[cfg(not(test))]
        match area {
            Some(a) => match flash {
                Some(back) => self.frame.get_or_insert_default().flash(a, back),
                None => self.frame.get_or_insert_default().show(a),
            },
            None => self.frame.iter().for_each(Frame::hide),
        }
    }
}

/// A control as the program says it: its containers go first.
pub(super) struct Pointed {
    object: u64,
    area: Option<Area>,
    names: Vec<String>,
    classes: Vec<String>,
    twin: bool,
    windowed: bool,
}

fn area(v: &serde_json::Value) -> Option<Area> {
    let n: Vec<i32> = v["area"].as_array()?.iter().filter_map(|n| n.as_i64()?.try_into().ok()).collect();
    n.try_into().ok()
}

pub(super) fn pointed(v: &serde_json::Value) -> Option<Pointed> {
    let texts = |k: &str| v["chain"].as_array().into_iter().flatten().map(|c| c[k].as_str().unwrap_or("").to_string()).collect();
    Some(Pointed {
        object: v["object"].as_u64()?, area: area(v), names: texts("name"), classes: texts("class"), twin: v["twin"].as_bool().unwrap_or(false),
        windowed: v["windowed"].as_bool().unwrap_or(true),
    })
}

/// Where the mouse is: in the screen or, in the tests, in their window.
fn place(_ctx: &egui::Context) -> (i32, i32) {
    #[cfg(test)]
    return _ctx.input(|i| i.pointer.latest_pos()).map_or((0, 0), |p| (p.x as i32, p.y as i32));
    #[cfg(not(test))]
    mouse()
}

/// Whether the main button of the mouse is down, in whatever window.
fn pressed() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    // The left one, or the right one for who has them the other way round.
    down(if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { 2 } else { 1 })
}

impl Studio {
    /// The button that is dragged.
    pub(in super::super) fn aim_button(&mut self, ui: &mut Ui, to: To, text: &str) {
        let on = !self.busy();
        if theme::target(ui, text, t!("Choose by dragging"), t!("Drag it to a control of the open application and release"), on).drag_started() {
            self.aim(ui.ctx(), to);
        }
    }

    fn aim(&mut self, ctx: &egui::Context, to: To) {
        if !self.set_aside() {
            return;
        }
        self.message = None;
        self.inspecting.pointing = None;
        self.inspecting.light = None;
        self.inspecting.apart = ctx.viewport_id() != egui::ViewportId::ROOT;
        // Before connecting, that does not read all the controls only for this.
        self.inspecting.aim = Some(Aim { to, from: place(ctx), moved: false, asked: None, ended: false });
        if self.inspecting.link.is_none() {
            self.inspecting.connect = false;
            self.connect(ctx);
            if self.inspecting.link.is_none() {
                let why = self.inspecting.message.clone().unwrap_or(t!("The application cannot be read").into());
                self.aim_failed(&why);
            }
        }
    }

    /// Whether all the controls are needed when connecting.
    pub(super) fn wants_tree(&self) -> bool {
        self.inspector_open() || !matches!(self.inspecting.aim, Some(Aim { to: To::Object(_) | To::Picture(..), .. }))
    }

    pub(in super::super) fn is_aiming(&self) -> bool {
        self.inspecting.aim.is_some()
    }

    /// The program is needed for this, though no tab shows it.
    pub(super) fn aiming(&self) -> bool {
        self.recording() || self.inspecting.aim.is_some() || self.inspecting.light.is_some() || self.inspecting.waiting.values().any(|w| matches!(w, Wanted::Where(_) | Wanted::Taken(_)))
    }

    /// The windows of the program in front, so that what is pointed at is seen.
    pub(super) fn show_program(&self, only: Option<&str>) {
        if cfg!(test) {
            return;
        }
        let tested = self.tested_program();
        let mut all: Vec<String> = match only {
            Some(p) => vec![p.into()],
            None => self.inspecting.link.iter().flat_map(|l| l.programs()).map(|p| p.1.to_string()).chain(tested.clone()).collect(),
        };
        // The one that is tested goes last: over the others.
        all.sort_by_key(|p| tested.as_ref().is_some_and(|t| same_program(p, t)));
        all.dedup();
        all.iter().flat_map(|p| runner::processes_of(p)).for_each(frame::raise);
    }

    /// The program that is tested, or the one that is being looked at, gets the focus.
    pub(super) fn use_program(&self) {
        if cfg!(test) {
            return;
        }
        let looked = self.inspecting.link.iter().flat_map(|l| l.programs()).map(|p| p.1.to_string());
        if let Some(p) = self.tested_program().into_iter().chain(looked).find_map(|p| runner::processes_of(&p).pop()) {
            frame::activate(p);
        }
    }

    /// Every frame while the target is dragged.
    pub(super) fn follow_aim(&mut self, ctx: &egui::Context) {
        let Some(aim) = &self.inspecting.aim else { return };
        if aim.ended {
            return;
        }
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        // It only leaves the target, and not the window where it was.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) || (!cfg!(test) && down(ESC)) {
            return self.end_aim();
        }
        let now = place(ctx);
        let begins = !aim.moved && (now.0 - aim.from.0).abs().max((now.1 - aim.from.1).abs()) > 8;
        if begins {
            self.show_program(None);
        }
        // The button may be in the small window, whose mouse is not that of this one.
        let held = if cfg!(test) { ctx.input(|i| i.pointer.primary_down()) } else { pressed() };
        let waiting = self.inspecting.waiting.values().any(|w| *w == Wanted::Aim);
        let Some(aim) = &mut self.inspecting.aim else { return };
        aim.moved |= begins;
        if !held && !aim.moved {
            // Only pressed: what is below would be the window of the program, that has just come.
            self.end_aim();
            self.message = Some((false, t!("Hold the target and drag it to a control of the application").into()));
            return;
        }
        let ask = if !held {
            aim.ended = true;
            Some(Wanted::AimEnd(now.0, now.1))
        } else if aim.moved && !waiting && aim.asked.is_none_or(|a| a.elapsed() > Duration::from_millis(60)) {
            aim.asked = Some(Instant::now());
            Some(Wanted::Aim)
        } else {
            None
        };
        if let Some(w) = ask {
            self.ask_at(now, w);
        }
        ctx.request_repaint_after(Duration::from_millis(30));
    }

    pub(super) fn ask_at(&mut self, (x, y): (i32, i32), what: Wanted) {
        let process = if cfg!(test) { None } else { Some(frame::process_at(x, y).unwrap_or(0)) };
        let Some(l) = &mut self.inspecting.link else { return };
        match (l.at(x, y, process), what) {
            (Some(id), what) => { self.inspecting.waiting.insert(id, what); }
            // There is no one of the programs there.
            (None, Wanted::Aim) => self.aimed(&serde_json::Value::Null),
            (None, Wanted::AimEnd(..)) => self.aim_ended(&serde_json::Value::Null),
            (None, _) => self.pointed_at(&serde_json::Value::Null),
        }
    }

    /// The control that is now under the target.
    pub(super) fn aimed(&mut self, v: &serde_json::Value) {
        if self.inspecting.aim.as_ref().is_some_and(|a| !a.ended) {
            self.inspecting.pointer.at(area(v), None);
        }
    }

    /// With the mouse over the program and Ctrl: the same frame.
    pub(super) fn pointed_at(&mut self, v: &serde_json::Value) {
        if self.inspecting.pointing.is_some() {
            self.inspecting.pointer.at(area(v), None);
        }
    }

    /// Ends with the control that is at a point, that is asked for again: nothing has to come to the front until it is known.
    pub(super) fn keep_pointed(&mut self, at: (i32, i32)) {
        self.inspecting.pointing = None;
        self.inspecting.focus = true;
        self.inspecting.aim = Some(Aim { to: To::Inspector, from: at, moved: true, asked: None, ended: true });
        self.ask_at(at, Wanted::AimEnd(at.0, at.1));
    }

    /// Nothing is pointed at any more, and the editor is in front again. With the small window, that is always seen, the program stays.
    pub(super) fn end_aim(&mut self) {
        self.inspecting.aim = None;
        self.inspecting.waiting.retain(|_, w| !matches!(w, Wanted::Aim | Wanted::AimEnd(..)));
        self.inspecting.pointer.at(None, None);
        if !cfg!(test) && !self.inspecting.apart {
            frame::come_back();
        }
    }

    pub(super) fn aim_failed(&mut self, why: &str) {
        let aiming = self.inspecting.aim.is_some();
        if self.inspecting.light.take().is_some() || aiming {
            self.end_aim();
            self.message = Some((false, why.into()));
        }
    }

    /// The target has been let go over something.
    pub(super) fn aim_ended(&mut self, v: &serde_json::Value) {
        let Some(aim) = self.inspecting.aim.take() else { return };
        self.end_aim();
        let Some(p) = pointed(v) else {
            self.message = Some((false, t!("There is no control of the application there").into()));
            return;
        };
        match aim.to {
            To::Inspector => self.choose_or_read(p.object),
            // In the inspector, with the button that makes the table.
            To::Rows => {
                // The name that had been typed goes on.
                let typed = match &self.asking {
                    Some(lists_ui::Asking::Part { name, .. }) => Some(name.trim().to_string()).filter(|n| !n.is_empty() && !n.trim_end_matches(|c: char| c.is_ascii_digit()).eq_ignore_ascii_case("Table")),
                    _ => None,
                };
                self.table_name = typed.map(|n| (p.object, n));
                (self.creating, self.asking) = (None, None);
                self.choose(Chosen::Live);
                self.choose_or_read(p.object);
                self.message = Some((true, t!("If it is a grid or a list, press \"Create a table with what it has\"").into()));
            }
            To::Picture(project, set) => {
                self.images.wanted = Some((project, set, p.names.last().cloned().unwrap_or_default()));
                self.take_picture(p.object);
            }
            To::Object(place) => match self.put_object(&place, &p) {
                Ok(said) => {
                    if let Some(a) = p.area {
                        self.inspecting.pointer.at(Some(a), Some(!self.inspecting.apart));
                    }
                    self.message = Some((true, said));
                }
                Err(e) => self.message = Some((false, e)),
            },
        }
    }

    /// Asks how a control is seen, to keep its picture.
    pub(super) fn take_picture(&mut self, object: u64) {
        if let Some(l) = &mut self.inspecting.link {
            let id = l.picture(object);
            self.inspecting.waiting.insert(id, Wanted::Taken(object));
        }
    }

    /// Chooses a control, that may not have been read yet.
    fn choose_or_read(&mut self, object: u64) {
        if find(&self.inspecting.tree, object).is_some() {
            self.choose_control(object);
        } else {
            self.inspecting.wanted_object = Some(object);
            self.read_tree();
        }
    }

    /// The control becomes the object of a step or of a table. When the map does not have it, it enters.
    fn put_object(&mut self, place: &Place, p: &Pointed) -> Result<String, String> {
        let (project, test) = match place {
            Place::Step(file, ..) => (self.test.as_ref().map(|t| t.1), Some(file.clone())),
            _ => (match self.chosen { Some(Chosen::Part(p, ..)) => Some(p), _ => None }, None),
        };
        let project = project.ok_or(t!("that step is no longer being seen"))?;
        let (alias, changed, left) = self.alias_of(project, test.as_deref().unwrap_or(Path::new("")), p)?;
        self.session.set(place, &alias)?;
        if changed {
            // Undoing one takes away the other too.
            self.session.join_last();
        }
        let left = if left.is_empty() { String::new() } else { tf!(". But the test is in more projects and {}", left.join("; ")) };
        Ok(format!("{alias}{}{left}", if changed { t!(", added to the name mapping") } else { "" }))
    }

    /// How the map calls a control. When it does not have it, it enters: whether it has, and what the other projects of the test lack.
    pub(super) fn alias_of(&mut self, project: usize, test: &Path, p: &Pointed) -> Result<(String, bool, Vec<String>), String> {
        let map = self.session.suite.as_ref().and_then(|s| s.projects.get(project)).map(|p| self.session.catalog(p).map).ok_or(t!("that project is no longer there"))?;
        let mut chain: Vec<_> = p.names.iter().zip(&p.classes).map(|(n, c)| mapping::Control { class: c.clone(), name: n.clone() }).collect();
        let program = self.program_at(p.object);
        if let Some(alias) = map.alias_for(program.as_deref(), &chain).map(str::to_string) {
            return Ok((alias, false, vec![]));
        }
        if p.twin {
            return Err(t!("There is another control next to it with the same name and class, and they could not be told apart").into());
        }
        if chain.len() > 2 && !p.windowed {
            chain.drain(1..chain.len() - 1);
        }
        let test = Some(test).filter(|t| !t.as_os_str().is_empty());
        let done = self.session.map_control(project, program.as_deref(), &chain, test)?;
        self.catalog = None;
        Ok(done)
    }

    /// Looks for an object in the open program: by the map or, when it is not there, by its name.
    pub(in super::super) fn light(&mut self, ctx: &egui::Context, project: usize, code: &str, what: Seek) {
        self.message = None;
        self.inspecting.apart = ctx.viewport_id() != egui::ViewportId::ROOT;
        let Some(map) = self.session.suite.as_ref().and_then(|s| s.projects.get(project)).map(|p| self.session.catalog(p).map) else { return };
        // Of `Form.Grid.Cells(1, 2)`, the grid and its cells.
        let alias = openguitest_studio::namemap::names_in(code.trim()).into_iter().next().filter(|a| map.longest(a).is_some());
        let Some(alias) = alias else {
            self.message = Some((false, tf!("The name mapping of the project does not have {}", code.trim())));
            return;
        };
        if let Some(p) = self.foreign(&map.objects, &alias) {
            let tested = self.tested_program().unwrap_or_default();
            self.message = Some((false, tf!("{alias} belongs to {p}, and only the controls of {tested}, the tested program, are looked at"; alias = alias, p = p, tested = tested)));
            return;
        }
        if what == Seek::Choose {
            self.choose(Chosen::Live);
            if self.chosen != Some(Chosen::Live) {
                return;
            }
            // It is connected here.
            self.inspecting.connect = false;
        }
        self.inspecting.aim = None;
        let program = map.process_of(&alias).map(str::to_string);
        self.inspecting.light = Some(Light { asked: alias.clone(), alias, map: Box::new(map), project, what, many: 0, found: false });
        if what == Seek::Point {
            self.show_program(program.as_deref());
        }
        if !self.read_program(ctx) {
            let why = self.inspector_said().unwrap_or(t!("The application cannot be read").into());
            self.aim_failed(&why);
            return;
        }
        self.message = Some((true, t!("Looking for the control in the application…").into()));
    }

    /// Controls that a name means: those of the map or, below one of them, those that are called so.
    fn resolved(&self, map: &Map, alias: &str) -> Vec<u64> {
        fn inside(list: &[Control], name: &str, out: &mut Vec<u64>) {
            for c in list {
                if c.name.eq_ignore_ascii_case(name) {
                    out.push(c.object);
                }
                inside(&c.children, name, out);
            }
        }
        let known = self.called(map, alias);
        if !known.is_empty() || map.has(alias) {
            return known;
        }
        let Some((above, name)) = alias.rsplit_once('.') else { return vec![] };
        let mut out = Vec::new();
        if above.split('.').count() <= 2 {
            // A window of the program.
            let own = |c: &&Control| self.program_at(c.object).as_deref().zip(map.process_of(alias)).is_none_or(|(a, b)| same_program(a, b));
            out.extend(self.inspecting.tree.iter().filter(own).filter(|c| c.name.eq_ignore_ascii_case(name)).map(|c| c.object));
            return out;
        }
        for o in self.resolved(map, above) {
            if let Some(f) = find(&self.inspecting.tree, o) {
                inside(&f.control.children, name, &mut out);
            }
        }
        out
    }

    /// The controls have come: where the one that is looked for is.
    pub(super) fn find_light(&mut self) {
        let Some(l) = self.inspecting.light.as_ref().filter(|l| !l.found) else { return };
        let (what, mut alias) = (l.what, l.alias.clone());
        let mut all = self.resolved(&l.map, &alias);
        // The last part may be a value of the control, and not another one.
        while all.is_empty() && what != Seek::Map && !l.map.has(&alias) {
            let Some(dot) = alias.rfind('.') else { break };
            alias.truncate(dot);
            all = self.resolved(&l.map, &alias);
        }
        let Some(first) = all.first().copied() else {
            let why = tf!("{} is not seen in the application now: open its window or its tab and try again", l.asked);
            return self.aim_failed(&why);
        };
        if let Some(l) = &mut self.inspecting.light {
            (l.found, l.many, l.alias) = (true, all.len(), alias);
        }
        match what {
            Seek::Point => self.ask_where(first),
            Seek::Choose => {
                self.choose_control(first);
                self.inspecting.light = None;
                self.message = None;
            }
            Seek::Map => {
                let Some(l) = self.inspecting.light.take() else { return };
                self.message = Some(match self.map_found(&l, first) {
                    Ok(said) => (true, said),
                    Err(e) => (false, tf!("{} was not added to the name mapping: {e}", l.asked; e = e)),
                });
            }
        }
    }

    /// Puts in the map the control that a step names, if it is going to be called so.
    fn map_found(&mut self, l: &Light, object: u64) -> Result<String, String> {
        if l.many > 1 {
            return Err(tf!("there are {} with that name", l.many));
        }
        let chain = self.chain(object)?;
        let would = self.session.mapped(l.project, self.program_at(object).as_deref(), &chain)?.alias;
        if !would.eq_ignore_ascii_case(&l.asked) {
            return Err(tf!("there it would be called {would}. Choose it with the target to use that name"; would = would));
        }
        let test = self.test.as_ref().map(|t| t.0.clone());
        let left = self.session.map_control(l.project, self.program_at(object).as_deref(), &chain, test.as_deref())?.2;
        self.catalog = None;
        Ok(tf!("{would} added to the name mapping{}", if left.is_empty() { String::new() } else { tf!(". But {}", left.join("; ")) }; would = would))
    }

    pub(super) fn ask_where(&mut self, object: u64) {
        if let Some(l) = &mut self.inspecting.link {
            let id = l.place(object);
            self.inspecting.waiting.insert(id, Wanted::Where(object));
        }
    }

    /// Points at a control of the inspector.
    pub(super) fn light_control(&mut self, object: u64) {
        self.show_program(self.program_at(object).as_deref());
        self.ask_where(object);
    }

    pub(super) fn light_button(&mut self, ui: &mut Ui, alias: Option<&str>) {
        let on = !self.busy();
        if !ui.add_enabled(on, theme::button(icon::LIGHT, t!("Highlight"))).on_hover_text(t!("Point out where it is on the screen, with the application open")).clicked() {
            return;
        }
        match (&self.inspecting.chosen, alias, self.inspected_project()) {
            (Some(Spot::Control(o)), ..) => {
                let o = *o;
                self.inspecting.apart = ui.ctx().viewport_id() != egui::ViewportId::ROOT;
                self.light_control(o);
            }
            (_, Some(a), Some(p)) => self.light(&ui.ctx().clone(), p, a, Seek::Point),
            _ => {}
        }
    }

    /// Where it is, at last.
    pub(super) fn light_found(&mut self, v: &serde_json::Value) {
        // Reading the controls may have taken a while.
        let l = self.inspecting.light.take();
        if let Some(l) = &l {
            self.show_program(l.map.process_of(&l.alias));
        }
        self.inspecting.pointer.at(area(v), Some(!self.inspecting.apart));
        if let Some(l) = l {
            let many = if l.many > 1 { tf!(". There are {} like it: this is the first one", l.many) } else { String::new() };
            let inside = if l.alias.len() < l.asked.len() { tf!(", which is what is found of {}", l.asked) } else { String::new() };
            self.message = Some((true, format!("{}{inside}{many}", l.alias)));
        }
    }
}

#[cfg(test)]
impl Studio {
    pub(in super::super) fn pointed_for_tests(&self) -> &[Option<Area>] {
        &self.inspecting.pointer.shown
    }
}
