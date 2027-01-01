//! Object inspector, in a window of its own: the objects of the name mapping and, when the program is open, its
//! controls with their properties and methods.

use super::*;
use openguitest_studio::inspect::{self, Control, Inspector, Links, Member, MemberKind};
use openguitest_studio::mapping;
use openguitest_studio::namemap::Object;
use openguitest_studio::runner;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::POINT;

#[path = "ui_aim.rs"]
mod aim_ui;
#[path = "ui_browse.rs"]
mod browse_ui;
#[path = "ui_members.rs"]
mod members_ui;
#[path = "ui_record.rs"]
mod record_ui;
pub(super) use aim_ui::{Seek, To};

/// The program is doing something and has not attended the question: it has to be asked again.
const BUSY: &str = n!("the application does not answer");
/// Times that a question is repeated, with half a second between them.
const TRIES: u8 = 30;

/// What the answer to a question is for.
#[derive(Clone, Copy, PartialEq)]
enum Wanted {
    Tree,
    /// What is directly inside a control, or the windows, with what is hidden.
    Level(Option<u64>),
    Members(u64),
    /// The same, to be offered where the code names that alias.
    Offers(u64),
    /// Value of a member that TestComplete adds: object, and place of the member in the list.
    Value(u64, usize),
    /// Control under the mouse.
    Point,
    /// Whether a control has a window of its own: all those of its class are the same.
    Kind(u64),
    /// What a control has, for a table.
    Rows(u64),
    /// What a control has to be kept in `Objects`, with what is inside or without it.
    Store(u64, bool),
    /// Everything in a window, for the map.
    Whole(u64),
    /// Control under the target that is dragged, and the one where it has been let go: at that point.
    Aim,
    AimEnd(i32, i32),
    /// Place of a control on the screen, to point at it.
    Where(u64),
    /// How a control is seen.
    Picture(u64),
    /// The same, for the image repository.
    Taken(u64),
    /// What has been done with the program, to put it in a test.
    Recorded,
    /// Control under the mouse while it is recorded.
    Under,
}

/// A row of the tree: positions from the top, or the number of an object of the map.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Spot {
    /// One of several programs, by its place.
    Program(usize),
    /// One that nobody is looking into, by its number.
    Process(u32),
    Control(u64),
    Mapped(usize),
}

/// What has been done, and where somebody has to look because it is not known.
fn looked_at(said: String, look: &[String]) -> String {
    if look.is_empty() { said } else { tf!("{said}. Look at {}: a variable there may have it", openguitest_studio::session::some_of(look); said = said) }
}

/// An object of a map that is being changed: as it was, and as it is now in the boxes.
struct Editing {
    map: PathBuf,
    alias: String,
    was: Known,
    now: Known,
}

/// Its name and its properties.
#[derive(Clone, PartialEq)]
struct Known {
    name: String,
    rows: Vec<(String, String)>,
}

#[derive(Default)]
pub(super) struct Inspecting {
    /// Controls of the program instead of the objects of the map.
    live: bool,
    /// What was chosen and looked for in the other one of the two.
    kept: (Option<Spot>, String),
    /// Project of the map that has been seen last.
    map_of: Option<PathBuf>,
    /// The test that was being seen before: the steps go there.
    pub beside: Option<PathBuf>,
    /// The programs that are being looked at. Nothing, when there is no one.
    link: Option<Links>,
    waiting: HashMap<u64, Wanted>,
    recording: Option<record_ui::Recording>,
    /// The steps of the last recording, that are pointed out for a moment.
    fresh: Option<record_ui::Fresh>,
    /// Questions to repeat: when, and how many times they have been.
    again: Option<(Instant, Vec<Wanted>)>,
    tries: u8,
    tree: Vec<Control>,
    /// Also the controls that are not seen, read level by level when they are unfolded.
    hidden: bool,
    /// Controls whose level has been asked for.
    levels: HashSet<u64>,
    chosen: Option<Spot>,
    open: HashSet<Spot>,
    members: Vec<Member>,
    /// Object whose members are shown: the chosen control, or one kept in its properties.
    seen: Option<(u64, String)>,
    search: String,
    filter: String,
    /// Steps that use the chosen object, by test, and for which alias.
    uses: Option<(String, Vec<(PathBuf, Vec<Vec<usize>>)>)>,
    pointing: Option<Instant>,
    /// The editor takes the focus when the control that was pointed at is known.
    focus: bool,
    message: Option<String>,
    /// Classes of controls that have a window of their own, and those that do not.
    windowed: HashMap<String, bool>,
    /// A control that is not in the map, and how it would be called: with the changes that there were when it was asked.
    future: Option<(u64, u64, PathBuf, Result<String, String>)>,
    follow: bool,
    /// Only the objects of the map that nothing uses, by the project and the changes that there were.
    only_unused: bool,
    /// What is being changed of an object of the map and has not been applied. It is when something else is chosen or done.
    editing: Option<Editing>,
    unused: Option<(PathBuf, u64, HashSet<String>)>,
    /// It is being asked whether to take out what is not used.
    pub clean: bool,
    /// Also the programs that nothing opens nor names, and what the suite names: once for each one.
    others: bool,
    used: Option<(PathBuf, HashSet<String>)>,
    /// Name of the control to choose when the tree arrives, or its number.
    wanted: Option<String>,
    wanted_object: Option<u64>,
    aim: Option<aim_ui::Aim>,
    light: Option<aim_ui::Light>,
    pointer: aim_ui::Pointer,
    /// Pointed at from the small window.
    apart: bool,
    /// How the members are seen, and the picture of the control: of which one it is.
    shown: members_ui::Shown,
    picture: Option<(u64, egui::TextureHandle)>,
    /// To read again what the program shows, when its windows change.
    changes: Changes,
    /// All the programs, and not only those of the suite.
    browser: browse_ui::Browser,
    /// The small window is open.
    pub spy: bool,
    /// To keep pictures: that of the main window.
    ctx: Option<egui::Context>,
    connect: bool,
    /// What the controls that have been asked for have, by alias, and whether there is something new.
    learned: (HashMap<String, Vec<openguitest_studio::complete::Offer>>, bool),
    /// An alias for which the program has been connected only to know what it has, and since when.
    learning: Option<(String, Instant)>,
    /// Control under the mouse that was not in the tree, already looked for once.
    missed: Option<u64>,
    /// The tests give their own.
    #[cfg(test)]
    pub fake: Option<fn() -> openguitest_studio::opened::Order>,
    #[cfg(test)]
    pub fake_second: Option<(String, fn() -> openguitest_studio::opened::Order)>,
}

impl Inspecting {
    /// The same, for an agent of AI that is going to look at it.
    pub(super) fn leave_to_agent(&mut self) {
        if self.link.is_some() {
            self.leave();
            self.message = Some(t!("An agent is looking at the application. Connect again to go on").into());
        }
    }

    /// Lets go of the program: a run needs it.
    pub(super) fn leave(&mut self) {
        if self.link.take().is_some() {
            self.waiting.clear();
            self.again = None;
            self.pointing = None;
            (self.aim, self.light) = (None, None);
            self.message = Some(t!("The application was released for the run. When it ends, connect again").into());
        }
    }
}

/// The program that an object of the map belongs to, as Windows calls it.
fn program_of(objects: &[Object], alias: &str) -> Option<String> {
    let root = alias.match_indices('.').nth(1).map_or(alias, |(i, _)| &alias[..i]);
    let o = objects.iter().find(|o| o.depth == 0 && o.alias.eq_ignore_ascii_case(root))?;
    o.criteria.iter().find(|(k, _)| k == "ProcessName").map(|(_, v)| v.clone())
}

fn same_program(a: &str, b: &str) -> bool {
    let plain = |n: &str| n.to_lowercase().trim_end_matches(".exe").to_string();
    plain(a) == plain(b)
}

/// Whether the windows of the program have changed since its controls were read.
#[derive(Default)]
struct Changes {
    processes: Vec<u32>,
    /// When it was looked at, and what there was: now, and when the controls were read.
    looked: Option<Instant>,
    last: u64,
    read: u64,
    /// When the controls were asked for, and what they took to come.
    asked: Option<Instant>,
    took: Duration,
    #[cfg(test)]
    fake: u64,
}

impl Changes {
    const EACH: Duration = Duration::from_millis(700);

    fn mark(&self) -> u64 {
        #[cfg(test)]
        return self.fake;
        #[cfg(not(test))]
        self.processes.iter().fold(0, |all, p| all.rotate_left(1) ^ openguitest_studio::frame::mark(*p))
    }

    /// The controls are asked for: what changes from now on is new.
    fn asked(&mut self) {
        self.read = self.mark();
        (self.last, self.asked) = (self.read, Some(Instant::now()));
    }

    /// Whether they have to be read again: when the change is over, and leaving the program alone most of the time.
    fn some(&mut self) -> bool {
        if self.looked.is_some_and(|l| l.elapsed() < Self::EACH) {
            return false;
        }
        self.looked = Some(Instant::now());
        let now = self.mark();
        let quiet = std::mem::replace(&mut self.last, now) == now;
        quiet && now != self.read && self.asked.is_none_or(|a| a.elapsed() > self.took * 5)
    }
}

/// A control and the names of its containers.
struct Found<'a> {
    control: &'a Control,
    names: Vec<&'a str>,
    classes: Vec<&'a str>,
    /// Another one next to it has the same name and class.
    twin: bool,
}

fn find(list: &[Control], object: u64) -> Option<Found<'_>> {
    list.iter().find_map(|c| {
        if c.object == object {
            let twin = list.iter().any(|o| o.object != object && !c.in_map().1.is_empty() && o.in_map().1.eq_ignore_ascii_case(c.in_map().1) && o.in_map().0 == c.in_map().0);
            return Some(Found { control: c, names: vec![c.in_map().1], classes: vec![c.in_map().0], twin });
        }
        let mut f = find(&c.children, object)?;
        f.names.insert(0, c.in_map().1);
        f.classes.insert(0, c.in_map().0);
        Some(f)
    })
}

/// Objects from the top down to one.
fn way(list: &[Control], object: u64) -> Option<Vec<u64>> {
    list.iter().find_map(|c| {
        if c.object == object {
            return Some(vec![c.object]);
        }
        let mut w = way(&c.children, object)?;
        w.insert(0, c.object);
        Some(w)
    })
}

fn many(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn mouse() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// Whether a key is down, in whatever window.
fn down(key: u16) -> bool {
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key.into()) < 0 }
}

/// Whether a key is down or has been since the last time that this was asked: a short press may fall between two of them.
fn tapped(key: u16) -> bool {
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key.into()) != 0 }
}

const CTRL: u16 = 0x11;
const ESC: u16 = 0x1b;

struct InspectRow {
    spot: Spot,
    depth: usize,
    fold: Option<bool>,
    line: Line,
    mark: Color32,
    icon: &'static str,
}

impl Studio {
    /// Project whose map is seen or, with the open program, the one that its controls would enter: that of the test or, without
    /// a test, the last one.
    pub(super) fn inspected_project(&self) -> Option<usize> {
        match self.chosen {
            Some(Chosen::Map(p)) => Some(p),
            _ => self.beside().map(|t| t.1).or(self.session.suite.as_ref()?.projects.len().checked_sub(1)),
        }
    }

    pub(super) fn load_map(&mut self) {
        let Some(project) = self.inspected_project().and_then(|p| self.session.suite.as_ref()?.projects.get(p)) else { return };
        if self.catalog.as_ref().is_none_or(|c| c.0 != project.path) {
            self.catalog = Some((project.path.clone(), self.session.catalog(project)));
        }
    }

    /// The map has other objects now: the positions are not the same.
    pub(super) fn map_changed(&mut self) {
        self.catalog = None;
        self.load_map();
        self.inspecting.chosen = None;
    }

    /// Before showing a map or the open program: what was being seen of the other one is kept.
    pub(super) fn enter_inspector(&mut self, chosen: &Chosen) {
        let (live, project) = match chosen {
            Chosen::Live => (true, None),
            Chosen::Map(p) => (false, self.session.suite.as_ref().and_then(|s| s.projects.get(*p)).map(|p| p.path.clone())),
            _ => return,
        };
        if let Some((file, _)) = &self.test {
            self.inspecting.beside = Some(file_id(file));
        }
        let i = &mut self.inspecting;
        if i.live != live {
            let now = (i.chosen.take(), std::mem::take(&mut i.search));
            (i.chosen, i.search) = std::mem::replace(&mut i.kept, now);
            (i.live, i.message) = (live, None);
        }
        if !live && i.map_of != project {
            (i.map_of, i.chosen, i.uses) = (project, None, None);
            i.search.clear();
            // The positions are of another map.
            i.open.retain(|s| matches!(s, Spot::Control(_)));
        }
        if live {
            i.connect |= i.link.is_none();
            if let Some(Spot::Control(o)) = i.chosen {
                self.see(o, String::new());
            }
        }
    }

    pub(super) fn objects(&self) -> &[Object] {
        self.catalog.as_ref().map_or(&[], |c| &c.1.map.objects)
    }

    /// Opens the map on an object: the one named by an expression, or the closest above.
    pub fn inspect_alias(&mut self, code: &str) {
        // The project of the test or the table from which it is asked.
        let here = match self.chosen {
            Some(Chosen::Part(p, ..) | Chosen::Keyword(p, _) | Chosen::Project(p) | Chosen::Item(p, _) | Chosen::Extra(p, _) | Chosen::Map(p)) => Some(p),
            _ => self.inspected_project(),
        };
        let Some(p) = here.filter(|p| self.session.suite.as_ref().and_then(|s| s.projects.get(*p)).is_some_and(|p| !p.maps.is_empty())) else {
            self.message = Some((false, t!("The project has no name mapping").into()));
            return;
        };
        self.choose(Chosen::Map(p));
        if self.chosen != Some(Chosen::Map(p)) {
            return;
        }
        self.load_map();
        let mut code = code.trim();
        self.inspecting.search.clear();
        let index = loop {
            match (self.objects().iter().position(|o| o.alias.eq_ignore_ascii_case(code)), code.rfind('.')) {
                (Some(i), _) => break Some(i),
                (None, Some(dot)) => code = &code[..dot],
                (None, None) => break None,
            }
        };
        match index {
            Some(i) => self.choose_object(i),
            None => self.inspecting.message = Some(t!("That object is not in the name mapping").into()),
        }
    }

    /// Opens the inspector on a control of the open program.
    pub fn inspect_control(&mut self, name: &str) {
        self.choose(Chosen::Live);
        self.inspecting.wanted = Some(name.into());
    }

    /// Chooses the first control with a name.
    pub(super) fn choose_by_name(&mut self, name: &str) -> bool {
        fn look(list: &[Control], name: &str) -> Option<u64> {
            list.iter().find_map(|c| if c.name == name { Some(c.object) } else { look(&c.children, name) })
        }
        let found = look(&self.inspecting.tree, name);
        if let Some(o) = found {
            self.choose_control(o);
        }
        found.is_some()
    }

    fn choose_object(&mut self, i: usize) {
        // One that is kept apart, when it is asked for by its name.
        if let Some(p) = self.inspected_project().filter(|_| !self.inspecting.others) {
            let program = self.objects()[i].alias.split('.').nth(1).unwrap_or("").to_lowercase();
            self.inspecting.others = self.programs_aside(p).contains(&program);
        }
        // Its containers, open.
        let mut depth = self.objects()[i].depth;
        let above: Vec<usize> = (0..i).rev().filter(|&k| {
            let up = self.objects()[k].depth < depth;
            if up {
                depth = self.objects()[k].depth;
            }
            up
        }).collect();
        self.inspecting.open.extend(above.into_iter().map(Spot::Mapped));
        self.inspecting.chosen = Some(Spot::Mapped(i));
        self.inspecting.members.clear();
        self.inspecting.seen = None;
        self.inspecting.message = None;
        self.inspecting.follow = true;
    }

    fn choose_control(&mut self, object: u64) {
        let Some(way) = way(&self.inspecting.tree, object) else { return };
        self.inspecting.open.extend(way[..way.len() - 1].iter().map(|o| Spot::Control(*o)));
        self.inspecting.open.insert(Spot::Program(inspect::place_of(object)));
        self.inspecting.chosen = Some(Spot::Control(object));
        self.inspecting.message = None;
        self.inspecting.follow = true;
        self.see(object, String::new());
    }

    /// What is known of the controls of the open program, to be offered in the code. It stays when the program is closed.
    pub(super) fn learned(&self) -> &HashMap<String, Vec<openguitest_studio::complete::Offer>> {
        &self.inspecting.learned.0
    }

    pub(super) fn just_learned(&mut self) -> bool {
        std::mem::take(&mut self.inspecting.learned.1)
    }

    fn learn(&mut self, alias: &str, members: &[Member]) {
        use openguitest_studio::complete::{Kind, Offer};
        let all: Vec<Offer> = members.iter().map(|m| {
            let signed = m.signature();
            let params = signed.strip_prefix(&m.name).unwrap_or("").to_string();
            let gives = if m.kind == MemberKind::Method { &m.result } else { &m.type_name };
            Offer { name: m.name.clone(), kind: Kind::Member, about: [params.as_str(), gives.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": ") }
        }).collect();
        if !all.is_empty() && self.inspecting.learned.0.insert(alias.to_lowercase(), all.clone()).as_ref() != Some(&all) {
            self.inspecting.learned.1 = true;
        }
    }

    /// Asks what the control of an alias has. Whether there is one now.
    fn ask_offers(&mut self, alias: &str) -> bool {
        self.load_map();
        let Some(object) = self.catalog.as_ref().and_then(|c| self.called(&c.1.map, alias).first().copied()) else { return false };
        let Some(l) = &mut self.inspecting.link else { return false };
        let id = l.members(object);
        self.inspecting.waiting.insert(id, Wanted::Offers(object));
        true
    }

    /// The members of a control that is being named in some code, once each. When its list has been asked for, the program is connected for it if it is open.
    pub(super) fn learn_members(&mut self, ctx: &egui::Context, alias: &str, asked: bool) {
        let known = self.inspecting.learned.0.contains_key(&alias.to_lowercase()) || self.inspecting.learning.is_some();
        if known || self.inspecting.waiting.values().any(|w| matches!(w, Wanted::Offers(_))) {
            return;
        }
        if self.inspecting.link.is_some() {
            self.ask_offers(alias);
        } else if asked && !self.busy() {
            self.inspecting.learning = Some((alias.into(), Instant::now()));
            // Nobody has asked for the inspector: what it says is not for now.
            let said = self.inspecting.message.take();
            self.connect(ctx);
            self.inspecting.message = said;
            if self.inspecting.link.is_none() {
                self.inspecting.learning = None;
            }
        }
    }

    /// Asks for the members of an object.
    fn see(&mut self, object: u64, title: String) {
        self.inspecting.seen = Some((object, title));
        self.inspecting.members.clear();
        // Values asked for the list that goes away.
        self.inspecting.waiting.retain(|_, w| !matches!(w, Wanted::Value(..)));
        if let Some(l) = &mut self.inspecting.link {
            let id = l.members(object);
            self.inspecting.waiting.insert(id, Wanted::Members(object));
        }
        // While the mouse goes over the program there is no time for it.
        if self.inspecting.pointing.is_none() && self.inspecting.chosen == Some(Spot::Control(object)) {
            self.ask_picture(object);
        }
    }

    fn ask_picture(&mut self, object: u64) {
        self.inspecting.waiting.retain(|_, w| !matches!(w, Wanted::Picture(_)));
        if let Some(l) = &mut self.inspecting.link {
            let id = l.picture(object);
            self.inspecting.waiting.insert(id, Wanted::Picture(object));
        }
    }

    /// The program of the project that is being seen or, if there is none, of the first one that says it.
    pub(super) fn tested_program(&self) -> Option<String> {
        let all = self.session.suite.as_ref()?.projects.len();
        self.inspected_project().into_iter().chain(0..all).find_map(|p| self.session.program(p))
    }

    /// The program of an object of the map, when it is not the one that is tested: those come in while a test is recorded.
    fn foreign(&self, objects: &[Object], alias: &str) -> Option<String> {
        let tested = self.tested_program()?;
        program_of(objects, alias).filter(|p| !same_program(p, &tested) && !self.session.opened(p) && !self.inspecting.link.iter().flat_map(|l| l.programs()).any(|q| same_program(q.1, p)))
    }

    /// The program of a control that is open.
    fn program_at(&self, object: u64) -> Option<String> {
        self.inspecting.link.as_ref()?.program(object).filter(|p| !p.is_empty()).map(Into::into)
    }

    /// Looks inside the program that is tested and inside the others of `TestedApps` that are open and can be read. Whoever is already there stays.
    fn connect(&mut self, ctx: &egui::Context) {
        let wake = || {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        openguitest_studio::agents::app::release();
        self.inspecting.message = None;
        let mut links = self.inspecting.link.take().unwrap_or_default();
        let before = links.programs().len();
        let main = self.tested_program();
        #[cfg(test)]
        if let Some(fake) = self.inspecting.fake {
            if before == 0 {
                links.add(&main.unwrap_or_default(), 0, Inspector::start(fake(), wake()).unwrap(), false);
                if let Some((name, fake)) = &self.inspecting.fake_second {
                    links.add(name, 0, Inspector::start(fake(), wake()).unwrap(), true);
                }
            }
            self.linked(links, before);
            return;
        }
        // The agent of a program only listens to one at a time, and a run needs it.
        if self.busy() || runner::status(runner::PORT).is_some_and(|s| !s.ended) {
            self.inspecting.message = Some(t!("There is a run in progress: the inspector has to wait until it ends").into());
            return;
        }
        let folder = self.session.settings.runner_folder();
        let known: Vec<String> = links.programs().iter().map(|p| p.1.to_string()).collect();
        let new = |name: &str| !known.iter().any(|k| same_program(k, name));
        match &main {
            // With all the programs in view, any of them can be chosen.
            None if self.inspecting.browser.on => {}
            None => self.inspecting.message = Some(t!("The project has no map that says which program is tested").into()),
            Some(program) if new(program) => match runner::processes_of(program)[..] {
                [] => self.inspecting.message = Some(tf!("{program} is not open: open it, or run the project that opens it"; program = program)),
                [pid] => match Inspector::attach(&folder, pid, wake()) {
                    Ok(i) => {
                        let outside = !openguitest_studio::processes::by_id(pid).is_some_and(|p| openguitest_studio::processes::can_be_read(&p));
                        links.add(program, pid, i, outside);
                    }
                    Err(e) => self.inspecting.message = Some(e),
                },
                _ => self.inspecting.message = Some(tf!("{program} is open several times: leave only one"; program = program)),
            },
            _ => {}
        }
        // Of the others, only those that surely can be read, and nothing is said of the rest.
        for name in self.session.apps() {
            let name = name.strip_suffix(".exe").unwrap_or(&name);
            if main.as_ref().is_some_and(|m| same_program(m, name)) || !new(name) {
                continue;
            }
            let found = openguitest_studio::processes::of(&[format!("{name}.exe").into()], &[]).remove(0);
            if let [one] = &found[..] {
                // One without windows has nothing to show.
                let own = openguitest_studio::processes::can_be_read(one);
                if own || !one.windows.is_empty() {
                    if let Ok(i) = Inspector::attach(&folder, one.id, wake()) {
                        links.add(name, one.id, i, !own);
                    }
                }
            }
        }
        self.linked(links, before);
    }

    fn linked(&mut self, links: Links, before: usize) {
        let places: Vec<usize> = links.programs().iter().map(|p| p.0).collect();
        if places.is_empty() {
            return;
        }
        self.inspecting.changes.processes = links.processes();
        self.inspecting.open.extend(places.iter().map(|p| Spot::Program(*p)));
        self.inspecting.link = Some(links);
        if before == 0 {
            self.inspecting.waiting.clear();
            self.inspecting.again = None;
            self.inspecting.tries = 0;
        }
        if self.wants_tree() {
            self.read_tree();
        }
    }

    /// Before comparing the map, what is hidden in the windows, when it is wanted.
    fn ask_windows(&mut self) {
        if !self.updating.as_ref().is_some_and(|u| u.waiting && u.hidden) {
            return self.ask_kinds();
        }
        for w in self.inspecting.tree.iter().map(|w| w.object).collect::<Vec<_>>() {
            self.ask_whole(w);
        }
        self.windows_ready();
    }

    fn ask_whole(&mut self, object: u64) {
        if let Some(l) = &mut self.inspecting.link {
            let id = l.whole(object);
            self.inspecting.waiting.insert(id, Wanted::Whole(object));
        }
    }

    /// Windows that have not said yet what they have.
    pub(super) fn windows_left(&self) -> usize {
        self.inspecting.again.iter().flat_map(|a| &a.1).chain(self.inspecting.waiting.values()).filter(|w| matches!(w, Wanted::Whole(_))).count()
    }

    fn windows_ready(&mut self) {
        if self.windows_left() == 0 {
            self.ask_kinds();
        }
    }

    /// Finds out which controls have a window, when the map is being updated: once for each class.
    fn ask_kinds(&mut self) {
        if !self.updating.as_ref().is_some_and(|u| u.waiting) {
            return;
        }
        fn walk(list: &[Control], known: &mut HashMap<String, bool>, ask: &mut Vec<(String, u64)>) {
            for c in list {
                if !c.children.is_empty() {
                    known.insert(c.class.clone(), true);
                }
                if !ask.iter().any(|a| a.0 == c.class) {
                    ask.push((c.class.clone(), c.object));
                }
                walk(&c.children, known, ask);
            }
        }
        let mut ask = Vec::new();
        walk(&self.inspecting.tree, &mut self.inspecting.windowed, &mut ask);
        for (class, object) in ask {
            if !self.inspecting.windowed.contains_key(&class) {
                self.ask_kind(object);
            }
        }
        self.kinds_ready();
    }

    fn ask_kind(&mut self, object: u64) {
        if self.inspecting.waiting.values().any(|w| *w == Wanted::Kind(object)) {
            return;
        }
        if let Some(l) = &mut self.inspecting.link {
            // All those with a window have it, and reading it does nothing.
            let id = l.get(object, "Showing");
            self.inspecting.waiting.insert(id, Wanted::Kind(object));
        }
    }

    fn kind_known(&mut self, object: u64, windowed: bool) {
        self.attended();
        if let Some(f) = find(&self.inspecting.tree, object) {
            let class = f.control.class.clone();
            self.inspecting.windowed.insert(class, windowed);
        }
        self.inspecting.future = None;
        self.kinds_ready();
    }

    fn kinds_ready(&mut self) {
        let asked = self.inspecting.again.iter().flat_map(|a| &a.1).chain(self.inspecting.waiting.values()).any(|w| matches!(w, Wanted::Kind(_)));
        if !asked {
            // The map that is brought up to date is compared with the program that is tested.
            let tested = self.tested_program();
            let own = |c: &&Control| self.program_at(c.object).zip(tested.as_ref()).is_none_or(|(p, t)| same_program(&p, t));
            let read: Vec<Control> = self.inspecting.tree.iter().filter(own).cloned().collect();
            self.controls_read(&read);
        }
    }

    pub(super) fn has_window(&self, class: &str) -> bool {
        self.inspecting.windowed.get(class).copied().unwrap_or(true)
    }

    /// Asks for all the controls that are seen. Whether it could be.
    pub(super) fn read_program(&mut self, ctx: &egui::Context) -> bool {
        self.inspecting.message = None;
        if self.inspecting.link.is_none() { self.connect(ctx) } else { self.read_tree() }
        self.inspecting.link.is_some()
    }

    /// The last message, taken from there.
    pub(super) fn inspector_said(&mut self) -> Option<String> {
        self.inspecting.message.take()
    }

    pub(super) fn inspector_says(&mut self, text: String) {
        self.inspecting.message = Some(text);
    }

    fn read_tree(&mut self) {
        if let Some(l) = &mut self.inspecting.link {
            for id in l.tree() {
                self.inspecting.waiting.insert(id, Wanted::Tree);
            }
            self.inspecting.changes.asked();
        }
    }

    fn read_level(&mut self, object: Option<u64>) {
        if let Some(l) = &mut self.inspecting.link {
            let ids = match object {
                Some(o) => vec![l.level(o)],
                None => l.windows(),
            };
            self.inspecting.waiting.extend(ids.into_iter().map(|id| (id, Wanted::Level(object))));
        }
    }

    /// Asks for what is inside the controls that are unfolded, when the hidden ones are wanted.
    fn read_unfolded(&mut self) {
        fn walk(list: &[Control], i: &Inspecting, out: &mut Vec<u64>) {
            for c in list.iter().filter(|c| i.open.contains(&Spot::Control(c.object))) {
                if !i.levels.contains(&c.object) {
                    out.push(c.object);
                }
                walk(&c.children, i, out);
            }
        }
        // First the windows: they come after the tree.
        if !self.inspecting.hidden || self.inspecting.waiting.values().any(|w| matches!(w, Wanted::Tree | Wanted::Level(None))) {
            return;
        }
        let mut wanted = Vec::new();
        walk(&self.inspecting.tree, &self.inspecting, &mut wanted);
        for o in wanted {
            self.inspecting.levels.insert(o);
            self.read_level(Some(o));
        }
    }

    pub(super) fn ask_rows(&mut self, object: u64) {
        if let Some(l) = &mut self.inspecting.link {
            let id = l.rows(object);
            self.inspecting.waiting.insert(id, Wanted::Rows(object));
        }
    }

    pub(super) fn ask_store(&mut self, object: u64, inside: bool) {
        if let Some(l) = &mut self.inspecting.link {
            // Nobody answers to 0: its program has gone.
            let id = l.store(object, inside);
            if id != 0 {
                self.inspecting.waiting.insert(id, Wanted::Store(object, inside));
                return;
            }
        }
        self.object_not_read(t!("The application cannot be read"));
    }

    /// Whether the answer to one of those may still come.
    pub(super) fn is_storing(&self) -> bool {
        let is = |w: &Wanted| matches!(w, Wanted::Store(..));
        self.inspecting.link.is_some() && (self.inspecting.waiting.values().any(is) || self.inspecting.again.as_ref().is_some_and(|a| a.1.iter().any(is)))
    }

    /// Controls that are seen with this alias in a map.
    pub(super) fn called(&self, map: &openguitest_studio::namemap::Map, alias: &str) -> Vec<u64> {
        fn walk(list: &[Control], chain: &mut Vec<mapping::Control>, fits: &dyn Fn(&[mapping::Control]) -> bool, out: &mut Vec<u64>) {
            for c in list {
                let (class, name) = c.in_map();
                chain.push(mapping::Control { class: class.into(), name: name.into() });
                if fits(chain) {
                    out.push(c.object);
                }
                walk(&c.children, chain, fits, out);
                chain.pop();
            }
        }
        let mut out = Vec::new();
        let program = map.process_of(alias);
        for w in &self.inspecting.tree {
            // The windows of another program are not of this alias.
            if self.program_at(w.object).as_deref().zip(program).is_none_or(|(a, b)| same_program(a, b)) {
                walk(std::slice::from_ref(w), &mut Vec::new(), &|c| map.alias_for(program, c).is_some_and(|a| a.eq_ignore_ascii_case(alias)), &mut out);
            }
        }
        out
    }

    fn listen(&mut self) {
        while let Some((place, id, answer)) = self.inspecting.link.as_mut().and_then(|l| l.next()) {
            let wanted = id.and_then(|i| self.inspecting.waiting.remove(&i));
            let programs: Vec<usize> = self.inspecting.link.iter().flat_map(|l| l.programs()).map(|p| p.0).collect();
            match (wanted, answer) {
                // One of several: the others go on.
                (None, Err(why)) if id.is_none() && !programs.is_empty() => {
                    self.inspecting.waiting.retain(|i, _| inspect::place_of(*i) != place);
                    inspect::of_program(&mut self.inspecting.tree, place, |_| vec![]);
                    self.inspecting.changes.processes = self.inspecting.link.as_ref().map(|l| l.processes()).unwrap_or_default();
                    let tested = self.tested_program();
                    if self.program_at((place as u64) << 40).zip(tested).is_some_and(|(p, t)| same_program(&p, &t)) {
                        self.inspecting.message = Some(why);
                    }
                    self.tree_ready();
                }
                (None, Err(why)) if id.is_none() => {
                    self.inspecting.link = None;
                    self.inspecting.pointing = None;
                    self.updating = None;
                    self.taking_failed(&why);
                    self.aim_failed(&why);
                    self.inspecting.message = Some(why);
                    return;
                }
                // A value that needs arguments, or that this control does not have.
                (Some(Wanted::Point | Wanted::Aim | Wanted::Under | Wanted::Picture(_) | Wanted::Value(..)), Err(_)) => {}
                (Some(Wanted::Offers(_)), Err(e)) if !e.starts_with(BUSY) || self.inspecting.tries >= TRIES => self.inspecting.learning = None,
                (Some(Wanted::Offers(o)), Ok(v)) => {
                    self.attended();
                    if let Some(alias) = self.alias_of_control(o) {
                        self.learn(&alias, &inspect::members(&v));
                    }
                    self.inspecting.learning = None;
                }
                // Without that property, it is not one of those with a window.
                (Some(Wanted::Kind(o)), answer) if !answer.as_ref().is_err_and(|e| e.starts_with(BUSY)) => self.kind_known(o, answer.is_ok()),
                (Some(w), Err(e)) if e.starts_with(BUSY) && self.inspecting.tries < TRIES => {
                    self.inspecting.message = Some(t!("The application is busy: trying again…").into());
                    let again = self.inspecting.again.get_or_insert_with(|| (Instant::now(), vec![]));
                    if !again.1.contains(&w) {
                        again.1.push(w);
                    }
                }
                (w, Err(e)) => {
                    self.updating.take_if(|u| u.waiting);
                    if matches!(w, Some(Wanted::Tree | Wanted::Rows(_))) {
                        self.taking_failed(&e);
                    }
                    if matches!(w, Some(Wanted::Tree | Wanted::AimEnd(..) | Wanted::Where(_))) {
                        self.aim_failed(&e);
                    }
                    if matches!(w, Some(Wanted::Store(..))) {
                        self.object_not_read(&e);
                    }
                    if matches!(w, Some(Wanted::Taken(_))) {
                        self.message = Some((false, e.clone()));
                    }
                    self.inspecting.message = Some(e);
                }
                (Some(Wanted::Tree), Ok(v)) => {
                    self.attended();
                    let c = &mut self.inspecting.changes;
                    c.took = c.asked.map_or(Duration::ZERO, |a| a.elapsed());
                    let (mut read, hidden) = (inspect::controls(&v), self.inspecting.hidden);
                    inspect::of_program(&mut self.inspecting.tree, place, |old| {
                        if hidden {
                            inspect::keep_hidden(old, &mut read);
                        }
                        read
                    });
                    self.tree_ready();
                }
                (Some(Wanted::Whole(o)), Ok(v)) => {
                    self.attended();
                    if let Some(w) = self.inspecting.tree.iter_mut().find(|w| w.object == o) {
                        w.children = inspect::controls(&v);
                    }
                    self.windows_ready();
                }
                (Some(Wanted::Rows(_)), Ok(v)) => {
                    self.attended();
                    self.rows_read(inspect::rows(&v));
                }
                (Some(Wanted::Store(o, _)), Ok(v)) => {
                    self.attended();
                    self.object_read(o, v["file"].as_str().unwrap_or_default());
                }
                (Some(Wanted::Level(o)), Ok(v)) => {
                    self.attended();
                    if self.inspecting.hidden {
                        let read = inspect::controls(&v);
                        inspect::of_program(&mut self.inspecting.tree, place, |mut own| {
                            inspect::put_level(&mut own, o, read);
                            own
                        });
                    }
                }
                (Some(Wanted::Members(o)), Ok(v)) if self.inspecting.seen.as_ref().is_some_and(|s| s.0 == o) => {
                    self.attended();
                    self.inspecting.members = inspect::members(&v);
                    // Seen in the inspector, it is offered too.
                    let own = self.inspecting.seen.as_ref().is_some_and(|s| s.1.is_empty());
                    if let Some(alias) = self.alias_of_control(o).filter(|_| own) {
                        let members = self.inspecting.members.clone();
                        self.learn(&alias, &members);
                    }
                    if let Some(l) = &mut self.inspecting.link {
                        for (i, m) in self.inspecting.members.iter().enumerate().filter(|(_, m)| m.value.is_none()) {
                            if let Some(id) = l.value(o, m) {
                                self.inspecting.waiting.insert(id, Wanted::Value(o, i));
                            }
                        }
                    }
                }
                (Some(Wanted::Value(o, i)), Ok(v)) if self.inspecting.seen.as_ref().is_some_and(|s| s.0 == o) => {
                    if let Some(m) = self.inspecting.members.get_mut(i) {
                        m.value = v["value"].as_str().map(Into::into);
                        m.object = v["object"].as_u64();
                    }
                }
                (Some(Wanted::Picture(o)), Ok(v)) => self.picture_read(o, &v),
                (Some(Wanted::Taken(_)), Ok(v)) => {
                    self.attended();
                    if let Some(ctx) = self.inspecting.ctx.clone() {
                        self.picture_taken(&ctx, inspect::picture(&v));
                    }
                }
                (Some(Wanted::Recorded), Ok(v)) => self.recorded(&v),
                (Some(Wanted::Under), Ok(v)) => self.under_mouse(&v),
                (Some(Wanted::Aim), Ok(v)) => self.aimed(&v),
                (Some(Wanted::AimEnd(..)), Ok(v)) => {
                    self.attended();
                    self.aim_ended(&v);
                }
                (Some(Wanted::Where(_)), Ok(v)) => {
                    self.attended();
                    self.light_found(&v);
                }
                (Some(Wanted::Point), Ok(v)) => {
                    self.pointed_at(&v);
                    let object = v["object"].as_u64().or(v.as_u64());
                    if let Some(o) = object.filter(|o| self.inspecting.chosen != Some(Spot::Control(*o))) {
                        // A window opened after reading the tree.
                        if find(&self.inspecting.tree, o).is_some() {
                            self.choose_control(o);
                        } else if self.inspecting.missed != Some(o) {
                            // Reading all of it takes a while: once for each one.
                            self.inspecting.missed = Some(o);
                            self.read_tree();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// All the programs have said what they show.
    fn tree_ready(&mut self) {
        let asked = self.inspecting.again.iter().flat_map(|a| &a.1).chain(self.inspecting.waiting.values()).any(|w| *w == Wanted::Tree);
        if asked {
            return;
        }
        self.ask_windows();
        if let Some((alias, _)) = self.inspecting.learning.clone() {
            // One that is not on the screen now has nothing to say.
            if !self.ask_offers(&alias) {
                self.inspecting.learning = None;
            }
        }
        self.find_table_control();
        self.find_light();
        self.inspecting.levels.clear();
        self.inspecting.waiting.retain(|_, w| !matches!(w, Wanted::Level(_)));
        if self.inspecting.hidden {
            self.read_level(None);
        }
        if let Some(name) = self.inspecting.wanted.take() {
            self.choose_by_name(&name);
        }
        if let Some(o) = self.inspecting.wanted_object.take() {
            self.choose_control(o);
        }
        // Only the windows, as a beginning.
        if let Some(Spot::Control(o)) = self.inspecting.chosen {
            if find(&self.inspecting.tree, o).is_none() {
                self.inspecting.chosen = None;
                self.inspecting.members.clear();
            }
        }
    }

    /// The program answers again.
    fn attended(&mut self) {
        if std::mem::take(&mut self.inspecting.tries) > 0 {
            self.inspecting.message = None;
        }
    }

    /// Asks again what the program did not attend, when it is still of interest.
    fn insist(&mut self, ctx: &egui::Context) {
        const PAUSE: Duration = Duration::from_millis(500);
        let Some((since, _)) = &self.inspecting.again else { return };
        if since.elapsed() < PAUSE {
            ctx.request_repaint_after(PAUSE);
            return;
        }
        self.inspecting.tries += 1;
        for w in self.inspecting.again.take().map(|a| a.1).unwrap_or_default() {
            match w {
                Wanted::Tree => self.read_tree(),
                Wanted::Kind(o) => self.ask_kind(o),
                Wanted::Recorded | Wanted::Under => {}
                Wanted::Rows(o) => self.ask_rows(o),
                Wanted::Store(o, inside) => self.ask_store(o, inside),
                Wanted::Whole(o) => self.ask_whole(o),
                Wanted::Level(o) if self.inspecting.hidden => self.read_level(o),
                Wanted::Members(o) => {
                    if let Some((_, title)) = self.inspecting.seen.clone().filter(|s| s.0 == o) {
                        self.see(o, title);
                    }
                }
                Wanted::AimEnd(x, y) => self.ask_at((x, y), Wanted::AimEnd(x, y)),
                Wanted::Where(o) => self.ask_where(o),
                Wanted::Taken(o) => self.take_picture(o),
                Wanted::Level(_) | Wanted::Point | Wanted::Aim | Wanted::Picture(_) | Wanted::Value(..) => {}
                Wanted::Offers(o) => {
                    if let Some(l) = &mut self.inspecting.link {
                        let id = l.members(o);
                        self.inspecting.waiting.insert(id, Wanted::Offers(o));
                    }
                }
            }
        }
    }

    /// Follows the mouse over the program until Ctrl is pressed.
    fn point(&mut self, ctx: &egui::Context) {
        if self.inspecting.focus && self.inspecting.aim.is_none() {
            self.inspecting.focus = false;
            if !self.inspecting.apart {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        let Some(last) = self.inspecting.pointing else { return };
        if tapped(CTRL) {
            // What is seen may be from before the last move of the mouse.
            self.keep_pointed(mouse());
            ctx.request_repaint();
            return;
        }
        if tapped(ESC) {
            self.inspecting.pointing = None;
            self.inspecting.focus = true;
            self.end_aim();
            ctx.request_repaint();
            if let Some(Spot::Control(o)) = self.inspecting.chosen {
                self.ask_picture(o);
            }
            return;
        }
        let asked = self.inspecting.waiting.values().any(|w| matches!(w, Wanted::Point | Wanted::Tree));
        if last.elapsed() > Duration::from_millis(250) && !asked {
            self.inspecting.pointing = Some(Instant::now());
            let (x, y) = mouse();
            self.ask_at((x, y), Wanted::Point);
        }
        ctx.request_repaint_after(Duration::from_millis(30));
    }

    /// Every frame: what the program answers. It is left alone when no tab needs it.
    pub(super) fn follow_inspector(&mut self, ctx: &egui::Context) {
        // The small window goes on over any other tab.
        let live = self.chosen == Some(Chosen::Live) || (self.inspecting.spy && self.inspecting.live);
        if !live {
            self.inspecting.pointing = None;
        }
        if !self.inspector_open() {
            if self.inspecting.learning.as_ref().is_some_and(|l| l.1.elapsed() > Duration::from_secs(15)) {
                self.inspecting.learning = None;
            }
            if self.taking.is_some() || self.aiming() || self.inspecting.learning.is_some() {
                self.follow_aim(ctx);
                self.listen();
                self.insist(ctx);
                self.follow_recording(ctx);
            } else {
                self.inspecting.link = None;
            }
            return;
        }
        if live && std::mem::take(&mut self.inspecting.connect) {
            self.connect(ctx);
        }
        if live {
            self.follow_programs(ctx);
        }
        self.follow_aim(ctx);
        self.listen();
        self.insist(ctx);
        self.follow_recording(ctx);
        if live {
            self.read_unfolded();
            self.point(ctx);
            self.read_changes(ctx);
        }
    }

    /// Reads the controls again when the program opens or closes something. While it is answering, or someone is choosing, it is not the time.
    fn read_changes(&mut self, ctx: &egui::Context) {
        let i = &mut self.inspecting;
        if i.link.is_none() || i.aim.is_some() || i.light.is_some() || i.pointing.is_some() || i.again.is_some() || !i.waiting.is_empty() || self.updating.is_some() || self.taking.is_some() {
            return;
        }
        if self.inspecting.changes.some() {
            self.read_tree();
        }
        ctx.request_repaint_after(Changes::EACH);
    }

    /// The objects of a map, or the controls of the open program, and what is known of the chosen one.
    pub(super) fn inspector_view(&mut self, ui: &mut Ui) {
        self.load_map();
        let live = self.inspecting.live;
        let project = self.inspected_project().and_then(|p| self.session.suite.as_ref()?.projects.get(p));
        let map = project.and_then(|p| p.maps.last());
        let (name, modified) = match map.filter(|_| !live) {
            Some(m) => (name_of(m), self.session.is_modified(m)),
            None => (t!("Object inspector").into(), false),
        };
        let about = match (live, self.inspecting.link.is_some()) {
            (false, _) => {
                let of = project.map(|p| p.name.as_str()).unwrap_or_default();
                if self.objects().len() == 1 { tf!("1 object of {}", of) } else { tf!("{} objects of {}", self.objects().len(), of) }
            }
            (true, true) => {
                let names: Vec<&str> = self.inspecting.link.iter().flat_map(|l| l.programs()).map(|p| p.1).filter(|n| !n.is_empty()).collect();
                tf!("Connected with {}", if names.is_empty() { t!("the application").into() } else { names.join(", ") })
            }
            (true, false) => t!("Not connected").into(),
        };
        heading(ui, if live { icon::POINTER } else { icon::CONTROL }, look().accent, &name, modified, &about, |ui| {
            beside(ui, &about, look().dim);
        });
        self.inspector_top(ui);
        ui.add_space(6.0);
        egui::Panel::left("inspector tree").frame(Frame::new().inner_margin(Margin { left: 0, right: 10, top: 0, bottom: 0 })).default_size(430.0).size_range(240.0..=900.0).show(ui, |ui| self.inspector_tree(ui));
        egui::CentralPanel::no_frame().frame(Frame::new().inner_margin(Margin { left: 14, right: 0, top: 0, bottom: 0 })).show(ui, |ui| if self.updating.is_some() && !live { self.update_view(ui) } else { self.inspector_object(ui) });
    }

    fn inspector_top(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            self.two_views(ui);
            ui.separator();
            if self.inspecting.live {
                if self.inspecting.link.is_some() {
                    // In the place of the one that connected: what is dragged does not take it, or a second click would be for it.
                    if ui.add(theme::button(icon::REPEAT, t!("Read again"))).on_hover_text(t!("Also the programs opened afterwards")).clicked() {
                        self.connect(ui.ctx());
                        if let Some((o, title)) = self.inspecting.seen.clone() {
                            self.see(o, title);
                        }
                    }
                    let pointing = self.pointing_buttons(ui);
                    if theme::check(ui, &mut self.inspecting.hidden, t!("Hidden")).on_hover_text(t!("Those that are not visible are read when each control is unfolded. The search only looks at those already read")).changed() {
                        self.read_tree();
                    }
                    if pointing {
                        ui.label(RichText::new(t!("Move the mouse over the application and press Ctrl to take the control")).color(look().accent));
                    }
                } else {
                    if ui.button(t!("Connect")).clicked() {
                        self.connect(ui.ctx());
                    }
                }
                self.all_boxes(ui);
            } else {
                self.update_button(ui);
                self.unused_box(ui);
                self.others_box(ui);
            }
            if let Some(m) = &self.inspecting.message {
                ui.label(RichText::new(m).color(look().warn));
            }
        });
    }

    /// Whether the programs that are not of the suite are seen too.
    fn all_boxes(&mut self, ui: &mut Ui) {
        let b = &mut self.inspecting.browser;
        if theme::check(ui, &mut b.on, t!("All the programs")).on_hover_text(t!("Everything that is open in this computer. A program is only looked into when it is unfolded")).changed() && b.on {
            self.inspecting.message = None;
        }
        let b = &mut self.inspecting.browser;
        if b.on {
            theme::check(ui, &mut b.all, t!("Without windows")).on_hover_text(t!("Also those that show nothing"));
        }
    }

    /// The same objects in the open program and in the map: from one to the other, with the one that is chosen.
    fn two_views(&mut self, ui: &mut Ui) {
        let live = self.inspecting.live;
        let map = self.inspected_project().filter(|p| self.session.suite.as_ref().and_then(|s| s.projects.get(*p)).is_some_and(|p| !p.maps.is_empty()));
        if ui.selectable_label(live, t!("Open application")).on_hover_text(t!("The controls that there are now on the screen, with their values")).clicked() && !live {
            let alias = match self.inspecting.chosen {
                Some(Spot::Mapped(i)) => self.objects().get(i).map(|o| o.alias.clone()),
                _ => None,
            };
            match alias.zip(map) {
                Some((a, p)) => self.light(&ui.ctx().clone(), p, &a, Seek::Choose),
                None => self.choose(Chosen::Live),
            }
        }
        let Some(p) = map else { return };
        if ui.selectable_label(!live, t!("Name mapping")).on_hover_text(t!("The names by which the tests know the controls. They are in a file of the project, and the application is not needed")).clicked() && live {
            let alias = match self.inspecting.chosen {
                Some(Spot::Control(o)) => self.alias_of_control(o),
                _ => None,
            };
            match alias {
                Some(a) => self.inspect_alias(&a),
                None => self.choose(Chosen::Map(p)),
            }
        }
    }

    /// How the map calls a control, when it has it.
    fn alias_of_control(&self, object: u64) -> Option<String> {
        let f = find(&self.inspecting.tree, object)?;
        let chain: Vec<_> = f.names.iter().zip(&f.classes).map(|(n, c)| mapping::Control { class: (*c).into(), name: (*n).into() }).collect();
        self.catalog.as_ref()?.1.map.alias_for(self.program_at(object).as_deref(), &chain).map(str::to_string)
    }

    /// Before taking out of the map what nothing uses.
    pub(super) fn clean_window(&mut self, ctx: &egui::Context) {
        if !self.inspecting.clean {
            return;
        }
        let (n, all) = (self.inspecting.unused.as_ref().map_or(0, |u| u.2.len()), self.objects().len());
        let title = if n == 1 { t!("Remove 1 object from the name mapping").into() } else { tf!("Remove {n} objects from the name mapping"; n = n) };
        let about = tf!("No test, script, table or plan of any project in the folder of the suites names them, not only of this one. The map goes from {all} objects to {}. If a script builds the name of an object on the fly, it is not noticed here. It can be undone, and the file does not change until it is saved.", all - n; all = all);
        let mut yes = None;
        let (_, leave) = dialog_ui::dialog(ctx, "clean map", 540.0, dialog_ui::Head { icon: icon::DELETE, shade: look().warn, title: &title, about: &about }, |ui| {
            dialog_ui::foot(ui, |_| {}, |ui| {
                if ui.add(dialog_ui::main(t!("Remove them"))).clicked() {
                    yes = Some(true);
                }
                if ui.add(Button::new(t!("Cancel")).min_size(egui::vec2(96.0, 32.0))).clicked() {
                    yes = Some(false);
                }
            });
        });
        self.inspecting.clean = yes.is_none() && !leave;
        let Some(p) = self.inspected_project().filter(|_| yes == Some(true)) else { return };
        let done = self.session.remove_unused(p);
        self.map_changed();
        self.message = Some(match done {
            Ok(n) => (true, tf!("{} from the name mapping. It has to be saved", plan_ui::count(n, t!("object removed"), t!("objects removed")))),
            Err(e) => (false, e),
        });
    }

    /// Programs of the map of a project that are kept apart.
    pub(super) fn programs_aside(&mut self, p: usize) -> HashSet<String> {
        let Some(suite) = self.session.suite.as_ref().map(|s| s.path.clone()) else { return HashSet::new() };
        if self.inspecting.used.as_ref().is_none_or(|u| u.0 != suite) {
            self.inspecting.used = Some((suite, self.session.programs_used()));
        }
        match (&self.catalog, &self.inspecting.used) {
            (Some((_, c)), Some((_, used))) => self.session.aside(p, &c.map, used),
            _ => HashSet::new(),
        }
    }

    fn others_box(&mut self, ui: &mut Ui) {
        let Some(p) = self.inspected_project() else { return };
        let aside = self.programs_aside(p);
        if !aside.is_empty() {
            let mut names: Vec<_> = aside.into_iter().collect();
            names.sort();
            theme::check(ui, &mut self.inspecting.others, tf!("Other programs ({})", names.len())).on_hover_text(tf!("No project of the suite opens them, and no test or script names them: {}", names.join(", ")));
        }
    }

    fn unused_box(&mut self, ui: &mut Ui) {
        let hint = t!("Those that do not appear in any test, script or table of the folder of the suites");
        theme::check(ui, &mut self.inspecting.only_unused, t!("Only the unused ones")).on_hover_text(hint);
        if !self.inspecting.only_unused {
            return;
        }
        let Some((project, catalog)) = &self.catalog else { return };
        if self.inspecting.unused.as_ref().is_none_or(|u| (&u.0, u.1) != (project, self.session.version)) {
            self.inspecting.unused = Some((project.clone(), self.session.version, self.session.unused(&catalog.map)));
        }
        let n = self.inspecting.unused.as_ref().map_or(0, |u| u.2.len());
        ui.label(RichText::new(n.to_string()).color(look().dim));
        let free = self.map_place().is_some();
        if n > 0 && ui.add_enabled(free, theme::button(icon::DELETE, t!("Remove them from the map…"))).on_disabled_hover_text(t!("The map is read-only")).clicked() {
            self.inspecting.clean = true;
        }
    }

    fn inspector_rows(&self, aside: &HashSet<String>) -> Vec<InspectRow> {
        let wanted = self.inspecting.search.trim().to_lowercase();
        let words: Vec<&str> = wanted.split_whitespace().collect();
        let fits = |text: &str| {
            let text = text.to_lowercase();
            words.iter().all(|w| text.contains(w))
        };
        let mut out = Vec::new();
        let unused = self.inspecting.unused.as_ref().filter(|_| self.inspecting.only_unused).map(|u| &u.2);
        if !self.inspecting.live {
            let tested = self.tested_program();
            // Everything below a folded one is skipped.
            let mut folded: Option<usize> = None;
            let mut out_of_place = false;
            for (i, o) in self.objects().iter().enumerate() {
                let name = o.alias.rsplit('.').next().unwrap_or("");
                if o.depth == 0 {
                    out_of_place = aside.contains(&name.to_lowercase());
                }
                if out_of_place {
                    continue;
                }
                let spot = Spot::Mapped(i);
                if words.is_empty() && unused.is_none() {
                    if folded.is_some_and(|d| o.depth > d) {
                        continue;
                    }
                    folded = None;
                    let open = self.inspecting.open.contains(&spot);
                    if o.has_children && !open {
                        folded = Some(o.depth);
                    }
                    let mut line = Line::default();
                    let (mut mark, mut symbol) = (look().accent, icon::CONTROL);
                    match program_of(std::slice::from_ref(o), &o.alias).filter(|_| o.depth == 0).zip(tested.as_ref()) {
                        Some((p, t)) if same_program(&p, t) => {
                            symbol = icon::APPS;
                            line.strong(name, look().strong).small(t!("   the tested program"), look().dim);
                        }
                        Some((p, _)) if self.session.opened(&p) => {
                            symbol = icon::APPS;
                            line.strong(name, look().strong).small(t!("   in TestedApps"), look().dim);
                        }
                        Some(_) => {
                            (mark, symbol) = (look().faint, icon::APPS);
                            line.plain(name, look().dim).small(t!("   another program"), look().faint);
                        }
                        None => { line.plain(name, look().text); }
                    }
                    out.push(InspectRow { spot, depth: o.depth, fold: o.has_children.then_some(open), line, mark, icon: symbol });
                } else if fits(&o.alias) && unused.is_none_or(|u| u.contains(&o.alias.to_lowercase())) {
                    let mut line = Line::default();
                    line.strong(name, look().strong).small(&format!("   {}", &o.alias[..o.alias.len() - name.len()].trim_end_matches('.')), look().faint);
                    out.push(InspectRow { spot, depth: 0, fold: None, line, mark: look().accent, icon: icon::CONTROL });
                }
            }
            return out;
        }
        fn walk(s: &Studio, list: &[Control], depth: usize, words: bool, fits: &dyn Fn(&str) -> bool, out: &mut Vec<InspectRow>) {
            for c in list {
                let spot = Spot::Control(c.object);
                let open = s.inspecting.open.contains(&spot);
                let shade = if !c.visible { look().faint } else if c.enabled { look().text } else { look().dim };
                let mut line = Line::default();
                line.plain(if c.name.is_empty() { t!("(without a name)") } else { &c.name }, shade).small(&format!("   {}", c.class), look().faint);
                if !c.text.is_empty() && c.text != c.name {
                    line.small(&tf!("   '{}'", c.text.chars().take(60).collect::<String>()), look().value);
                }
                if !words || fits(&format!("{} {} {}", c.name, c.class, c.text)) {
                    out.push(InspectRow { spot, depth: if words { 0 } else { depth }, fold: (!words && (!c.children.is_empty() || (s.inspecting.hidden && c.more))).then_some(open), line, mark: if c.visible { look().good } else { look().off }, icon: icon::CONTROL });
                }
                if words || open {
                    walk(s, &c.children, depth + 1, words, fits, out);
                }
            }
        }
        let programs: Vec<(usize, &str)> = self.inspecting.link.iter().flat_map(|l| l.programs()).collect();
        let browsing = self.inspecting.browser.on;
        if programs.len() < 2 && !browsing || !words.is_empty() {
            walk(self, &self.inspecting.tree, 0, !words.is_empty(), &fits, &mut out);
            if browsing {
                out.extend(self.program_rows(&fits));
            }
            return out;
        }
        // A branch for each one.
        for (place, name) in programs {
            let spot = Spot::Program(place);
            let open = self.inspecting.open.contains(&spot);
            let mut line = Line::default();
            line.strong(name, look().strong);
            out.push(InspectRow { spot, depth: 0, fold: Some(open), line, mark: look().accent, icon: icon::APPS });
            if open {
                let own = self.inspecting.tree.iter().position(|c| inspect::place_of(c.object) == place).map_or(&[][..], |from| {
                    let all = &self.inspecting.tree[from..];
                    &all[..all.iter().position(|c| inspect::place_of(c.object) != place).unwrap_or(all.len())]
                });
                walk(self, own, 1, false, &fits, &mut out);
            }
        }
        if browsing {
            out.extend(self.program_rows(&fits));
        }
        out
    }

    fn inspector_tree(&mut self, ui: &mut Ui) {
        ui.add(TextEdit::singleline(&mut self.inspecting.search).id(find_box("inspector")).background_color(look().field_over_back).hint_text(t!("Search for an object")).desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let aside = match self.inspected_project().filter(|_| !self.inspecting.live && !self.inspecting.others) {
            Some(p) => self.programs_aside(p),
            None => HashSet::new(),
        };
        let rows = self.inspector_rows(&aside);
        if rows.is_empty() {
            ui.label(RichText::new(match (self.inspecting.live, self.inspecting.link.is_some()) {
                (true, false) => t!("Not connected to the application"),
                (true, true) if self.inspecting.waiting.values().any(|w| matches!(w, Wanted::Tree)) => t!("Reading the controls…"),
                _ => t!("No object"),
            }).color(look().dim));
        }
        let at = rows.iter().position(|r| Some(&r.spot) == self.inspecting.chosen.as_ref());
        let follow = std::mem::take(&mut self.inspecting.follow);
        let (mut fold, mut choose) = (None, None);
        let live = self.inspecting.live;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().id_salt(("objects", self.inspecting.live)).auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            if let Some(at) = at.filter(|_| follow) {
                theme::show_row(ui, at, range.start);
            }
            for r in rows.into_iter().skip(range.start).take(range.len()) {
                let selected = self.inspecting.chosen.as_ref() == Some(&r.spot);
                // Those without a name can never be there.
                let out = match r.spot {
                    Spot::Control(o) => self.catalog.is_some() && find(&self.inspecting.tree, o).is_some_and(|f| !f.control.name.is_empty()) && self.alias_of_control(o).is_none(),
                    _ => false,
                };
                let done = theme::row(ui, Row { depth: r.depth, fold: r.fold, selected, mark: r.mark, icon: r.icon, line: r.line, right: if out { t!("not mapped").into() } else { String::new() }, ..Default::default() });
                if live {
                    done.response.context_menu(|ui| self.row_menu(ui, &r.spot));
                }
                if done.fold_clicked {
                    fold = Some(r.spot);
                } else if done.response.clicked() {
                    choose = Some(r.spot);
                }
            }
        });
        if let Some(Spot::Process(id)) = fold {
            self.look_into(&ui.ctx().clone(), id);
        } else if let Some(s) = fold {
            if !self.inspecting.open.remove(&s) {
                self.inspecting.open.insert(s);
            }
        }
        match choose {
            // The places are the same after changing one.
            Some(Spot::Mapped(i)) if self.apply_object() => self.choose_object(i),
            Some(Spot::Mapped(_)) => {}
            Some(Spot::Control(o)) => self.choose_control(o),
            Some(Spot::Process(id)) => self.choose_process(id),
            Some(s @ Spot::Program(_)) => {
                self.inspecting.chosen = Some(s);
                self.inspecting.members.clear();
                self.inspecting.seen = None;
            }
            None => {}
        }
    }

    fn inspector_object(&mut self, ui: &mut Ui) {
        // Name, class, alias and what is known of it.
        let (title, detail, alias) = match &self.inspecting.chosen {
            Some(Spot::Program(_) | Spot::Process(_)) if self.inspecting.live => return self.program_view(ui),
            None | Some(Spot::Program(_) | Spot::Process(_)) => {
                ui.centered_and_justified(|ui| ui.label(RichText::new(t!("Choose an object")).size(16.0).color(look().dim)));
                return;
            }
            Some(Spot::Mapped(i)) => {
                let Some(o) = self.objects().get(*i) else { return };
                (o.alias.rsplit('.').next().unwrap_or("").to_string(), o.criteria.iter().map(|(k, v)| format!("{k} = {v}")).collect::<Vec<_>>().join("\n"), Some(o.alias.clone()))
            }
            Some(Spot::Control(o)) => {
                let Some(f) = find(&self.inspecting.tree, *o) else { return };
                let c = f.control;
                let state = format!("{}{}", if c.visible { "" } else { t!(" · not visible") }, if c.enabled { "" } else { t!(" · disabled") });
                let detail = tf!("{} · {}×{} at {}, {}{state}", c.class, c.area[2], c.area[3], c.area[0], c.area[1]; state = state);
                (if c.name.is_empty() { t!("(without a name)").into() } else { c.name.clone() }, detail, self.alias_of_control(*o))
            }
        };
        ui.label(RichText::new(title).font(FontId::new(18.0, theme::bold())).color(look().strong));
        // Of the map, its name and how it is recognised are changed here.
        let own = !self.inspecting.live && self.map_place().is_some();
        if let Some(Spot::Mapped(i)) = self.inspecting.chosen.as_ref().filter(|_| own) {
            let i = *i;
            self.object_editor(ui, i);
            if !matches!(self.inspecting.chosen, Some(Spot::Mapped(_))) {
                return;
            }
        } else {
            ui.label(RichText::new(detail).color(look().dim));
        }
        match &alias {
            Some(a) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(a).monospace().color(look().text));
                    if ui.small_button(t!("Copy")).clicked() {
                        ui.ctx().copy_text(a.clone());
                    }
                });
            }
            None => {}
        }
        // One that the map does not have enters in it when a test uses it, as in TestComplete.
        let future = if let (None, Some(Spot::Control(o))) = (&alias, &self.inspecting.chosen) { Some(self.future(*o)) } else { None };
        let alias = match future {
            Some(Ok(a)) => {
                ui.label(RichText::new(&a).monospace().color(look().dim));
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(t!("It is not in the name mapping: it is added by itself when a step is created with it")).small().color(look().warn));
                    if self.map_place().is_some() && ui.small_button(t!("Add it now")).clicked() {
                        let said = self.map_chosen(&a).map(|_| t!("Added to the name mapping. It has to be saved").to_string());
                        self.inspecting.message = Some(self.inspecting.message.take().filter(|_| said.is_ok()).unwrap_or_else(|| said.unwrap_or_else(|e| e)));
                    }
                });
                Some(a)
            }
            Some(Err(e)) => {
                ui.label(RichText::new(tf!("It is not in the name mapping: {e}"; e = e)).color(look().warn));
                None
            }
            None => alias,
        };
        ui.add_space(4.0);
        let foreign = alias.as_ref().filter(|_| !self.inspecting.live).and_then(|a| self.foreign(self.objects(), a));
        if let Some(p) = &foreign {
            let tested = self.tested_program().unwrap_or_default();
            ui.add(egui::Label::new(RichText::new(tf!("It belongs to {p}, and the tested program is {tested}: the inspector only looks at that one. If no test uses it, it has no influence"; p = p, tested = tested)).color(look().dim)).wrap());
        }
        if let Some(a) = &alias {
            ui.horizontal_wrapped(|ui| {
                if foreign.is_none() {
                    self.light_button(ui, Some(a));
                }
                self.object_actions(ui, a);
                if self.inspecting.live {
                    self.table_action(ui, a);
                    self.children_button(ui);
                }
            });
            self.object_uses(ui, a);
        }
        if let Some(Spot::Control(o)) = self.inspecting.chosen {
            ui.horizontal_wrapped(|ui| self.store_buttons(ui, o));
        }
        ui.add_space(6.0);
        if self.inspecting.live {
            self.object_members(ui, alias.as_deref());
        }
    }

    /// The name of an object of the map and the properties by which it is recognised, to change them, and a way to take it out.
    fn object_editor(&mut self, ui: &mut Ui, i: usize) {
        let Some((alias, criteria)) = self.objects().get(i).map(|o| (o.alias.clone(), o.criteria.clone())) else { return };
        let name = alias.rsplit('.').next().unwrap_or("").to_string();
        let Some(map) = self.map_place().and_then(|p| self.projects().get(p)?.maps.last().cloned()) else { return };
        let was = Known { name, rows: criteria };
        // Of another map, or from before something else changed it, it is not this one.
        let mut now = self.inspecting.editing.as_ref().filter(|e| e.map == map && e.alias == alias && e.was == was).map_or_else(|| was.clone(), |e| e.now.clone());
        let (mut apply, mut leave, mut remove, mut gone) = (false, false, false, None);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_sized([70.0, 20.0], egui::Label::new(RichText::new(t!("Name")).color(look().dim)));
            ui.add(TextEdit::singleline(&mut now.name).id_salt(("object name", &alias)).desired_width(260.0)).on_hover_text(t!("With another name, the tests, the scripts and the tables that use it change too"));
        });
        ui.add_space(6.0);
        ui.label(RichText::new(t!("It is the control that has all this. In the values, * is any text")).small().color(look().dim));
        for (n, (property, value)) in now.rows.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(property).id_salt(("object property", &alias, n)).hint_text(t!("Property")).desired_width(220.0));
                ui.label(RichText::new("=").color(look().dim));
                let room = (ui.available_width() - 36.0).clamp(120.0, 420.0);
                ui.add(TextEdit::singleline(value).id_salt(("object value", &alias, n)).hint_text(t!("Value")).desired_width(room));
                if theme::tool(ui, icon::DELETE, t!("Remove the property"), "", true) {
                    gone = Some(n);
                }
            });
        }
        if let Some(n) = gone {
            now.rows.remove(n);
        }
        let changed = now != was;
        ui.horizontal_wrapped(|ui| {
            if ui.add(theme::button(icon::ADD, t!("Add a property"))).clicked() {
                now.rows.push(Default::default());
            }
            apply = ui.add_enabled(changed, Button::new(t!("Apply the changes"))).clicked();
            leave = ui.add_enabled(changed, Button::new(t!("Leave it as it was"))).clicked();
            remove = ui.add(theme::button(icon::DELETE, t!("Remove from the map"))).on_hover_text(t!("With what it has inside. Only when nothing uses it")).clicked();
        });
        ui.add_space(6.0);
        self.inspecting.editing = (now != was && !leave).then(|| Editing { map, alias: alias.clone(), was, now });
        if apply {
            self.apply_object();
        }
        let Some(p) = self.map_place().filter(|_| remove && self.set_aside()) else { return };
        self.message = Some(match self.session.remove_object(p, &alias) {
            Ok(look) => {
                self.inspecting.editing = None;
                self.map_changed();
                (true, looked_at(t!("Removed from the name mapping. It has to be saved").into(), &look))
            }
            Err(e) => (false, e),
        });
    }

    /// Does what was being changed of an object of the map. When it cannot be, it stays as it was written and the reason is said.
    pub(super) fn apply_object(&mut self) -> bool {
        let Some(e) = self.inspecting.editing.take() else { return true };
        // The map, or the project, may have gone meanwhile.
        let Some(p) = self.projects().iter().position(|x| x.maps.last() == Some(&e.map)) else { return true };
        let done = self.session.as_one(|s| {
            if e.now.rows != e.was.rows {
                s.set_object(p, &e.alias, &e.now.rows)?;
            }
            s.rename_object(p, &e.alias, &e.now.name)
        });
        match done {
            Ok((files, look)) => {
                let said = if files == 0 { t!("The name mapping has changed. It has to be saved").to_string() } else { tf!("The name mapping has changed, and {} that use it. It has to be saved", plan_ui::count(files, t!("file"), t!("files"))) };
                let chosen = self.inspecting.chosen.clone().filter(|c| !self.inspecting.live && matches!(c, Spot::Mapped(_)));
                self.map_changed();
                if let Some(Spot::Mapped(i)) = chosen.filter(|_| self.inspected_project().is_some_and(|q| self.projects()[q].maps.last() == Some(&e.map))) {
                    self.choose_object(i);
                }
                self.message = Some((true, looked_at(said, &look)));
                true
            }
            Err(why) => {
                self.message = Some((false, why));
                self.inspecting.editing = Some(e);
                false
            }
        }
    }

    /// Project whose map has to have the control: the one of the test, or the last one. Nothing when it cannot be changed.
    fn map_place(&self) -> Option<usize> {
        let suite = self.session.suite.as_ref()?;
        let p = self.inspected_project()?;
        (!self.session.locked(suite.projects.get(p)?.maps.last()?)).then_some(p)
    }

    fn chain(&self, object: u64) -> Result<Vec<mapping::Control>, String> {
        let f = find(&self.inspecting.tree, object).ok_or(t!("that control is no longer there"))?;
        if f.twin {
            return Err(t!("there is another control next to it with the same name and class, and they could not be told apart").into());
        }
        let mut chain: Vec<_> = f.names.iter().zip(&f.classes).map(|(n, c)| mapping::Control { class: (*c).into(), name: (*n).into() }).collect();
        if chain.len() > 2 && f.control.mapped.is_none() && !self.has_window(&f.control.class) {
            chain.drain(1..chain.len() - 1);
        }
        Ok(chain)
    }

    /// How the test would call a control that is not in the map.
    fn future(&mut self, object: u64) -> Result<String, String> {
        let class = find(&self.inspecting.tree, object).map(|f| (f.control.class.clone(), f.control.children.is_empty()));
        if let Some((class, true)) = class {
            if !self.inspecting.windowed.contains_key(&class) {
                self.ask_kind(object);
                return Err(t!("looking at it…").into());
            }
        }
        let suite = self.session.suite.as_ref().ok_or(t!("no suite is open"))?;
        let p = self.inspected_project().ok_or(t!("the suite has no projects"))?;
        let file = suite.projects.get(p).map(|p| p.path.clone()).unwrap_or_default();
        // It takes reading the whole map: only once for each control.
        if self.inspecting.future.as_ref().is_none_or(|f| (f.0, f.1, &f.2) != (object, self.session.version, &file)) {
            let said = self.chain(object).and_then(|c| self.session.mapped(p, self.program_at(object).as_deref(), &c)).map(|m| m.alias);
            self.inspecting.future = Some((object, self.session.version, file, said));
        }
        self.inspecting.future.as_ref().map_or(Err(String::new()), |f| f.3.clone())
    }

    /// Puts the chosen control in the map when it does not have it, and says whether something has changed.
    fn map_chosen(&mut self, alias: &str) -> Result<bool, String> {
        let Some(Spot::Control(o)) = self.inspecting.chosen else { return Ok(false) };
        if self.objects().iter().any(|x| x.alias.eq_ignore_ascii_case(alias)) {
            return Ok(false);
        }
        let p = self.map_place().ok_or(t!("the name mapping is read-only"))?;
        let test = self.beside().map(|t| t.0);
        let (_, some, left) = self.session.map_control(p, self.program_at(o).as_deref(), &self.chain(o)?, test.as_deref())?;
        self.catalog = None;
        self.load_map();
        self.inspecting.message = (!left.is_empty()).then(|| tf!("Added to the map, but this test is in more projects and {}", left.join("; ")));
        Ok(some)
    }

    /// A grid or a list can be kept as a table.
    fn table_action(&mut self, ui: &mut Ui, alias: &str) {
        let Some(Spot::Control(o)) = self.inspecting.chosen else { return };
        // The new table and its control go with the program that is tested.
        let tested = self.program_at(o).zip(self.tested_program()).is_none_or(|(p, t)| same_program(&p, &t));
        let own = tested && self.inspecting.seen.as_ref().is_some_and(|s| s.0 == o);
        if own && self.inspecting.members.iter().any(|m| m.kind == MemberKind::TestComplete && ["wRowCount", "wItemCount"].contains(&m.name.as_str())) {
            let r = ui.add_enabled(self.taking.is_none(), theme::button(icon::TABLE, t!("Create a table with what it has")));
            if r.on_hover_text(t!("Stores its rows in a new table, to compare with it")).clicked() {
                let chain = self.chain(o);
                self.table_from(o, alias, chain);
            }
        }
    }

    /// Steps with the object, added below the one chosen in the test.
    fn object_actions(&mut self, ui: &mut Ui, alias: &str) {
        let place = self.beside().filter(|(f, _)| !self.session.locked(f)).map(|t| name_of(&t.0));
        let (mut add, mut go) = (None, false);
        let r = ui.add_enabled_ui(place.is_some(), |ui| {
            ui.menu_button(t!("Add a step with it"), |ui| {
                for (id, name, does) in steps::KINDS.iter().filter(|k| ["click", "menu", "check-property", "if-object"].contains(&k.0)) {
                    if ui.add(Button::new(*name).shortcut_text(RichText::new(t!(does)).small().color(look().faint))).clicked() {
                        add = Some(*id);
                        ui.close();
                    }
                }
            });
        });
        match &place {
            Some(t) => r.response.on_hover_text(tf!("In {t}, below the chosen step"; t = t)),
            None => r.response.on_disabled_hover_text(t!("Open first a test that can be changed")),
        };
        if let Some(t) = &place {
            go = ui.link(RichText::new(tf!("in {t}"; t = t)).small()).on_hover_text(t!("See the test")).clicked();
        }
        if ui.button(t!("See where it is used")).clicked() {
            self.inspecting.uses = Some((alias.into(), self.session.uses_of(alias)));
        }
        if let Some(id) = add {
            self.add_with(id, alias, &[]);
        }
        if let Some(c) = self.beside().filter(|_| go).and_then(|t| self.chosen_of_file(&t.0)) {
            self.choose(c);
        }
    }

    /// Adds a step on an object, with some of its values.
    fn add_with(&mut self, id: &str, alias: &str, values: &[(&str, &str)]) {
        self.on_test(|s| s.add_here(id, alias, values));
    }

    fn add_here(&mut self, id: &str, alias: &str, values: &[(&str, &str)]) {
        let Some((file, _)) = self.test.clone().filter(|_| self.commit()) else { return };
        let mapped = match self.map_chosen(alias) {
            Ok(m) => m,
            Err(e) => {
                self.inspecting.message = Some(e);
                return;
            }
        };
        let warned = self.inspecting.message.take().filter(|_| mapped);
        let near = steps::Near { object: Some(alias.into()), ..Default::default() };
        let mut done = steps::create(id, &near).and_then(|text| self.insert(&file, &text, false));
        if mapped && done.is_ok() {
            // Undoing the step takes the control out of the map too.
            self.session.join_last();
        }
        if let (Ok(()), Some(path)) = (&done, self.step.clone()) {
            for (name, value) in values {
                let i = self.session.test(&file).and_then(|t| t.step(&path)).and_then(|s| s.fields.iter().position(|f| f.name == *name));
                if let Some(i) = i {
                    done = done.and(self.session.set(&Place::Step(file.clone(), path.clone(), i), value));
                }
            }
        }
        self.inspecting.message = Some(match done {
            Ok(()) if warned.is_some() => warned.unwrap_or_default(),
            Ok(()) => tf!("Step added to {}{}", name_of(&file), if mapped { t!(", and the control to the name mapping") } else { "" }),
            Err(e) => e,
        });
    }

    fn object_uses(&mut self, ui: &mut Ui, alias: &str) {
        let Some((_, uses)) = self.inspecting.uses.as_ref().filter(|u| u.0 == alias) else { return };
        let count: usize = uses.iter().map(|u| u.1.len()).sum();
        ui.label(RichText::new(if count == 0 { t!("No keyword test uses it. Scripts are not looked at").into() } else { tf!("In {} of {}, counting what it has inside", many(count, t!("step")), many(uses.len(), "test")) }).small().color(look().dim));
        let mut go = None;
        ScrollArea::vertical().id_salt("uses").max_height(if self.inspecting.live { 130.0 } else { f32::INFINITY }).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (file, steps) in uses {
                let mut line = Line::default();
                // Paths in lower case identify the files; the name as it is written comes from the suite.
                let name = self.session.suite.as_ref().and_then(|s| s.listings.get(file)).and_then(|l| l.first()).map_or_else(|| name_of(file), |l| l.name.clone());
                line.plain(&name, look().text).small(&format!("   {}", many(steps.len(), t!("step"))), look().faint);
                if theme::row(ui, Row::flat(icon::TEST, look().accent, line)).response.clicked() {
                    go = Some((file.clone(), name, steps[0].clone()));
                }
            }
        });
        if let Some((file, name, step)) = go {
            // Only the tests of this suite can be shown.
            let here = self.session.suite.iter().flat_map(|s| &s.projects).any(|p| p.keywords.iter().any(|k| file_id(&k.path) == file));
            if here {
                self.go_to_file(&file, step);
            } else {
                self.inspecting.message = Some(tf!("{name} is not in this suite"; name = name));
            }
        }
    }

    /// Shows a test by its file, and one of its steps.
    pub(super) fn go_to_file(&mut self, file: &Path, step: Vec<usize>) {
        let found = self.session.suite.iter().flat_map(|s| &s.projects).enumerate().find_map(|(p, project)| Some((p, project.keywords.iter().position(|k| file_id(&k.path) == file)?)));
        if let Some((p, k)) = found {
            self.choose(Chosen::Keyword(p, k));
            self.step = Some(step);
            self.follow = true;
        }
    }

    fn add_check(&mut self, alias: &str, property: &str, value: &str) {
        self.on_test(|s| s.check_here(alias, property, value));
    }

    fn check_here(&mut self, alias: &str, property: &str, value: &str) {
        self.add_with("check-property", alias, &[("Property", property)]);
        let (Some((file, _)), Some(path)) = (self.test.clone(), self.step.clone()) else { return };
        let source = if ["True", "False"].contains(&value) { Source::Bool } else if value.parse::<i64>().is_ok() && value.len() < 10 { Source::Int } else { Source::Text };
        let field = self.session.test(&file).and_then(|t| t.step(&path)).and_then(|s| s.fields.iter().position(|f| f.name == "Value"));
        if let Some(i) = field {
            if let Err(e) = self.session.assign(&Place::Step(file, path, i), source, value) {
                self.inspecting.message = Some(e);
            }
        }
    }
}

#[cfg(test)]
impl Studio {
    /// Controls read, and what is known of the one chosen: its place on the screen and its members.
    pub(super) fn inspected(&self) -> (usize, Option<[i64; 4]>, &[Member]) {
        fn count(list: &[Control]) -> usize {
            list.iter().map(|c| 1 + count(&c.children)).sum()
        }
        let area = match self.inspecting.chosen {
            Some(Spot::Control(o)) => find(&self.inspecting.tree, o).map(|f| f.control.area),
            _ => None,
        };
        (count(&self.inspecting.tree), area, &self.inspecting.members)
    }
    #[cfg(feature = "own")]
    /// Asks for a member of the chosen control as it comes. An error stays as the message.
    pub(super) fn ask_for_member(&mut self, member: &str) {
        let Some(Spot::Control(o)) = self.inspecting.chosen else { panic!("no control is chosen") };
        self.inspecting.message = None;
        let id = self.inspecting.link.as_mut().unwrap().get(o, member);
        self.inspecting.waiting.insert(id, Wanted::Members(0));
    }
    pub(super) fn inspector_message(&self) -> Option<&str> {
        self.inspecting.message.as_deref()
    }
    pub(super) fn aiming_for_tests(&self) -> bool {
        self.aiming()
    }
    /// The first one with that name in one of the programs.
    pub(super) fn choose_by_name_in_tests(&mut self, place: usize, name: &str) -> bool {
        fn look(list: &[Control], name: &str) -> Option<u64> {
            list.iter().find_map(|c| if c.name == name { Some(c.object) } else { look(&c.children, name) })
        }
        let own: Vec<Control> = self.inspecting.tree.iter().filter(|c| inspect::place_of(c.object) == place).cloned().collect();
        let found = look(&own, name);
        found.into_iter().for_each(|o| self.choose_control(o));
        found.is_some()
    }
    pub(super) fn second_for_tests(&mut self, name: &str, fake: fn() -> openguitest_studio::opened::Order) {
        self.inspecting.fake_second = Some((name.into(), fake));
    }
    pub(super) fn inspect_for_tests(&mut self, fake: fn() -> openguitest_studio::opened::Order) {
        self.inspecting.fake = Some(fake);
    }
    /// As if these were the programs that are open.
    pub(super) fn programs_for_tests(&mut self, list: Vec<openguitest_studio::processes::Listed>) {
        self.inspecting.browser.list = list;
    }
    pub(super) fn change_for_tests(&mut self, mark: u64) {
        self.inspecting.changes.fake = mark;
    }
    pub(super) fn point_for_tests(&mut self, x: i32, y: i32) {
        self.ask_at((x, y), Wanted::Point);
    }
    pub(super) fn keep_for_tests(&mut self, x: i32, y: i32) {
        self.inspecting.pointing = Some(Instant::now());
        self.keep_pointed((x, y));
    }
}

#[cfg(test)]
impl Studio {
    pub(super) fn objects_for_tests(&self) -> Vec<String> {
        self.objects().iter().map(|o| o.alias.clone()).collect()
    }

    /// As if it had been typed in the boxes of the chosen one.
    pub(super) fn edit_object_for_tests(&mut self, name: &str, first: &str) {
        let Some(Spot::Mapped(i)) = self.inspecting.chosen else { panic!("no object is chosen") };
        let o = self.objects()[i].clone();
        let map = self.map_place().and_then(|p| self.projects()[p].maps.last().cloned()).unwrap();
        let was = Known { name: o.alias.rsplit('.').next().unwrap().into(), rows: o.criteria.clone() };
        let mut now = Known { name: name.into(), ..was.clone() };
        now.rows[0].1 = first.into();
        self.inspecting.editing = Some(Editing { map, alias: o.alias, was, now });
    }

    pub(super) fn forget_object_for_tests(&mut self) {
        self.inspecting.editing = None;
    }

    pub(super) fn choose_object_for_tests(&mut self, i: usize) {
        self.choose_object(i);
    }
}
