//! `Events`: the tests and the routines of a project that answer what happens while it runs. What is written in the log goes through here, because
//! they can change it or keep it out.

use crate::keyword;
use crate::project::Target;
use crate::report::{Action, Look, Due, Level, Link};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

/// `LogParams`: something that is going to be written.
#[derive(Default)]
pub struct LogParams {
    text: RefCell<String>,
    more: RefCell<String>,
    pub locked: Cell<bool>,
    /// Its colours, its letters and its priority, and the folder where it was going.
    pub look: Rc<Style>,
}

impl LogParams {
    pub fn new(text: &str, more: &str, look: Look) -> Rc<LogParams> {
        Rc::new(LogParams { text: RefCell::new(text.into()), more: RefCell::new(more.into()), look: Rc::new(Style(Cell::new(look))), ..Default::default() })
    }

    pub fn text(&self) -> String {
        self.text.borrow().clone()
    }
}

impl Object for LogParams {
    fn describe(&self) -> String {
        "LogParams".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        Ok(match low.as_str() {
            "messagetext" | "str" => Value::str(self.text()),
            "additionaltext" | "strex" => Value::str(self.more.borrow().clone()),
            "locked" => Value::Bool(self.locked.get()),
            "priority" => Value::Int(self.look.0.get().priority),
            "color" => return self.look.invoke(rt, "BackColor", a),
            "fontcolor" => return self.look.invoke(rt, name, a),
            "fontstyle" => Value::Obj(self.look.clone()),
            _ => return fail(format!("LogParams has no '{name}'")),
        })
    }
    fn assign(&self, rt: &Runtime, name: &str, a: &[Value], value: Value) -> Res<()> {
        let low = name.to_ascii_lowercase();
        match low.as_str() {
            "messagetext" | "str" => *self.text.borrow_mut() = value.text(),
            "additionaltext" | "strex" => *self.more.borrow_mut() = value.text(),
            "locked" => self.locked.set(value.truthy()?),
            "priority" => self.look.0.set(Look { priority: value.to_int()?, ..self.look.0.get() }),
            "color" => return self.look.assign(rt, "BackColor", a, value),
            "fontcolor" => return self.look.assign(rt, name, a, value),
            _ => return fail(format!("LogParams has no '{name}'")),
        }
        Ok(())
    }
}

/// `LogAttributes`: the colours and the letters of a message.
pub struct Style(pub Cell<Look>);

impl Default for Style {
    fn default() -> Style {
        Style(Cell::new(Look::default()))
    }
}

/// Which bit of `Look::style` each one is.
fn letter(name: &str) -> Option<i64> {
    ["bold", "italic", "underline", "strikeout"].iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| 1 << i)
}

impl Object for Style {
    fn describe(&self) -> String {
        "LogAttributes".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let now = self.0.get();
        Ok(match name.to_ascii_lowercase().as_str() {
            // Those of Windows, as TestComplete says them.
            "backcolor" => Value::Int(now.back.unwrap_or(-16777211)),
            "fontcolor" => Value::Int(now.font.unwrap_or(-16777208)),
            "extendedmessageasplaintext" => Value::Bool(true),
            low => Value::Bool(now.style & letter(low).ok_or_else(|| Flow::Error(format!("LogAttributes has no '{name}'")))? != 0),
        })
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        let mut now = self.0.get();
        match name.to_ascii_lowercase().as_str() {
            "backcolor" => now.back = Some(value.to_int()?).filter(|c| *c >= 0),
            "fontcolor" => now.font = Some(value.to_int()?).filter(|c| *c >= 0),
            // The details are always shown as they are.
            "extendedmessageasplaintext" => {}
            low => {
                let bit = letter(low).ok_or_else(|| Flow::Error(format!("LogAttributes has no '{name}'")))?;
                now.style = if value.truthy()? { now.style | bit } else { now.style & !bit };
            }
        }
        self.0.set(now);
        Ok(())
    }
}

/// An object with what it is given: `Sender`, or what is known of a test.
struct Facts {
    name: &'static str,
    of: RefCell<HashMap<String, Value>>,
    /// It can be given more.
    open: bool,
}

fn facts(name: &'static str, of: &[(&str, Value)]) -> Value {
    Value::obj(Facts { name, of: RefCell::new(of.iter().map(|(n, v)| (n.to_lowercase(), v.clone())).collect()), open: false })
}

/// `LogFileParams`: where a file comes from and where it is going to be kept.
fn file_params(source: &str, copy: Option<std::path::PathBuf>) -> Value {
    let of = [("sourcefilename", Value::str(source)), ("destfilename", Value::str(copy.map(|c| c.display().to_string()).unwrap_or_default()))];
    Value::obj(Facts { name: "LogFileParams", of: RefCell::new(of.into_iter().map(|(n, v)| (n.to_string(), v)).collect()), open: true })
}

impl Object for Facts {
    fn describe(&self) -> String {
        self.name.into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match self.of.borrow().get(&name.to_lowercase()) {
            Some(v) => Ok(v.clone()),
            None if self.open => Ok(Value::Bool(false)),
            None => fail(format!("{} has no '{name}'", self.name)),
        }
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        if !self.open {
            return fail(format!("{}: '{name}' cannot be assigned", self.name));
        }
        self.of.borrow_mut().insert(name.to_lowercase(), value);
        Ok(())
    }
}

/// `Params` of `OnTimeout`.
struct TimeoutParams {
    source: &'static str,
    name: String,
    stops: Cell<bool>,
}

impl Object for TimeoutParams {
    fn describe(&self) -> String {
        "Params".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "source" => Value::str(self.source),
            "name" => Value::str(&self.name),
            "break" => Value::Bool(self.stops.get()),
            _ => return fail(format!("Params has no '{name}'")),
        })
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        if !name.eq_ignore_ascii_case("break") {
            return fail(format!("Params: '{name}' cannot be assigned"));
        }
        self.stops.set(value.truthy()?);
        Ok(())
    }
}

/// A test case that has begun: where it is in the log.
pub struct Case {
    name: String,
    /// A script has begun it, with `aqTestCase`.
    of_script: bool,
    /// The same moment, as a date.
    date: f64,
    from: usize,
    begun: Instant,
}

/// How many times an event can be answered inside of its own handler: as in TestComplete, then the run ends.
const DEEPEST: usize = 10;

/// What the events of a run need to remember.
#[derive(Default)]
pub struct Events {
    /// Those that are being answered, the outermost first.
    busy: RefCell<Vec<String>>,
    /// A handler has called `Runner.Stop`: the test ends at its next step.
    stop: Cell<Option<bool>>,
    cases: RefCell<Vec<Case>>,
    /// Entry of the plan in progress.
    item: RefCell<String>,
    /// It has gone over its time: it does not run again.
    pub cut: Cell<bool>,
    /// The same, of its project.
    pub closed: Cell<bool>,
    pub session: Session,
}

/// Whether the session of Windows is locked, as it was the last time that it was asked.
pub struct Session {
    /// Who knows it: Windows, but for the tests of this program.
    pub ask: Cell<fn() -> bool>,
    asked: Cell<Option<std::time::Instant>>,
    locked: Cell<bool>,
    /// Said already in this test.
    said: Cell<bool>,
}

impl Default for Session {
    fn default() -> Session {
        // The tests do not depend on how the session of who runs them is.
        Session { ask: Cell::new(if cfg!(test) { || false } else { crate::machine::locked }), asked: Cell::default(), locked: Cell::default(), said: Cell::default() }
    }
}

fn event_of(level: Level) -> &'static str {
    match level {
        Level::Message => "OnLogMessage",
        Level::Event => "OnLogEvent",
        Level::Checkpoint => "OnLogCheckpoint",
        Level::Warning => "OnLogWarning",
        Level::Error => "OnLogError",
        Level::Folder => "OnLogCreateNode",
    }
}

impl Runtime {
    /// Whether somebody answers an event now.
    pub fn answers(&self, event: &str) -> bool {
        self.project.handlers.iter().any(|h| h.1.event.eq_ignore_ascii_case(event))
    }

    /// Tells an event to all those that answer it, in the order of the project. What goes wrong in one of them is an error of the test, that goes on.
    pub fn tell(&self, event: &'static str, given: &[(&str, Value)]) {
        if !self.answers(event) {
            return;
        }
        if self.events.busy.borrow().iter().filter(|b| b.eq_ignore_ascii_case(event)).count() >= DEEPEST {
            // Once: from here, nothing else is told.
            if self.events.stop.get().is_none() {
                self.log.add(Level::Error, format!("the handler of {event} does what makes it happen again and again: the run ends here"), "");
                self.events.stop.set(Some(true));
            }
            return;
        }
        self.events.busy.borrow_mut().push(event.into());
        for (control, h) in self.project.handlers.iter().filter(|h| h.1.event.eq_ignore_ascii_case(event)) {
            let sender = facts("Sender", &[("Name", Value::str(control))]);
            match self.answer(h, sender, given) {
                Ok(()) | Err(Flow::Exit | Flow::Break | Flow::Continue | Flow::Jump(_)) => {}
                Err(Flow::Error(m)) => self.log.add(Level::Error, format!("{event}, in {}: {m}", h.name), ""),
                Err(Flow::Stop { all }) => self.events.stop.set(Some(all || self.events.stop.get().unwrap_or(false))),
            }
        }
        self.events.busy.borrow_mut().pop();
    }

    fn answer(&self, h: &openguitest_formats::events::Handler, sender: Value, given: &[(&str, Value)]) -> Res<()> {
        match self.project.target(&h.moniker) {
            Some(Target::Routine(unit, name)) => {
                let r = self.find_routine(Some(&unit), &name).ok_or_else(|| Flow::Error(format!("{unit}.{name} does not exist")))?;
                let all = std::iter::once(sender).chain(given.iter().map(|g| g.1.clone())).take(r.params.len()).collect();
                self.call(&r, all).map(drop)
            }
            Some(Target::Keyword(name)) => {
                let test = self.project.keywords.get(&name.to_lowercase()).cloned().ok_or_else(|| Flow::Error(format!("the test '{name}' does not exist")))?;
                // By their names: it may not have all of them.
                let of = |n: &String| if n.eq_ignore_ascii_case("Sender") { Some(sender.clone()) } else { given.iter().find(|g| g.0.eq_ignore_ascii_case(n)).map(|g| g.1.clone()) };
                keyword::run(self, &name, test.params.iter().map(|(n, _)| of(n)).collect()).map(drop)
            }
            Some(Target::Tags(_) | Target::Scenarios(..)) | None => fail("it is no longer in the project"),
        }
    }

    /// Writes in the log that the session is locked, once in each test, and that it no longer is. `now`: without waiting for a second to go by since the last time.
    fn look_at_session(&self, now: bool) {
        let s = &self.events.session;
        if !now && s.asked.get().is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(1)) {
            return;
        }
        s.asked.set(Some(std::time::Instant::now()));
        let (before, is) = (s.locked.replace(s.ask.get()()), s.locked.get());
        // The sentence and the look that are ready are for what comes next.
        let (said, dress) = (self.log.hold(), self.log.dress.take());
        if is && !s.said.replace(true) {
            self.log.add(Level::Warning, "The session of Windows is locked: somebody has to sign in", "What needs the screen, the real mouse or the keyboard does not work until then: pictures, controls that are only seen through the accessibility… The other clicks and keys go on, and in the programs of .NET each menu and each text takes some seconds.");
        } else if before && !is {
            s.said.set(false);
            self.log.add(Level::Message, "The session of Windows is no longer locked", "");
        }
        self.log.dress.set(dress);
        if said.is_some() {
            self.log.as_testcomplete(|| said);
        }
    }

    /// What somebody has asked in a handler, or the end of the time of the test.
    pub fn over(&self) -> Res<()> {
        self.look_at_session(false);
        if self.log.hold.take_stop() {
            self.log.add(Level::Error, format!("{}: the run ends here, and nothing else is run", crate::hold::ABORTED), "");
            // It is not that error what ends it.
            self.log.stopping();
            return Err(Flow::Stop { all: true });
        }
        if let Some(all) = self.events.stop.take() {
            return Err(Flow::Stop { all });
        }
        crate::timers::answer(self)?;
        let Some(due) = self.log.due() else {
            if self.log.stopping() {
                self.log.stopped_by_error();
                self.by_error.set(true);
                return Err(Flow::Stop { all: false });
            }
            return Ok(());
        };
        let (said, source) = match due {
            Due::Run => ("the run went over its longest time: it is cut here, and nothing else is run", None),
            Due::Project => ("the project went over the longest time that its suite gives it", Some(("Project Suite", self.project.name.clone()))),
            Due::Item => ("the test went over the longest time that the plan gives it", Some(("Project", self.events.item.borrow().clone()))),
            Due::Group => ("the group of this test went over the longest time that the plan gives it", Some(("Project", self.events.item.borrow().clone()))),
            Due::Test => ("the test went over its longest time and is cut here", None),
        };
        if source.is_some() {
            self.log.as_testcomplete(|| Some("The execution timeout has expired.".into()));
        }
        self.log.add(Level::Error, said, "");
        // The clock is what ends it.
        self.log.stopping();
        // In TestComplete it is only an error, and the test goes on, unless whoever answers it says that it has to end.
        if let Some((source, name)) = source {
            let p = Rc::new(TimeoutParams { source, name, stops: Cell::new(false) });
            self.tell("OnTimeout", &[("Params", Value::Obj(p.clone()))]);
            if let Some(all) = self.events.stop.take() {
                return Err(Flow::Stop { all });
            }
            if !p.stops.get() {
                self.log.stopping();
                return Ok(());
            }
        }
        self.events.cut.set(true);
        if matches!(due, Due::Project) {
            self.events.closed.set(true);
        }
        Err(Flow::Stop { all: false })
    }

    /// What is left of an entry after telling it, or nothing when it is kept out.
    fn told(&self, event: &'static str, text: String, more: String, also: &[(&str, Value)]) -> Option<(String, String)> {
        let from = Some(crate::stack::of(self, event)).filter(|_| self.log.enabled.get() && event != "OnLogCloseNode");
        if !self.log.enabled.get() || !self.answers(event) {
            *self.log.from.borrow_mut() = from;
            return Some((text, more));
        }
        // The sentence of TestComplete is for this one, and not for what the handler writes.
        let (said, dress) = (self.log.hold(), self.log.dress.take().unwrap_or_default());
        let p = LogParams::new(&text, &more, dress.0);
        let mut given = vec![("LogParams", Value::Obj(p.clone()))];
        given.extend(also.iter().cloned());
        self.tell(event, &given);
        if p.locked.get() {
            return None;
        }
        self.log.dress.set(Some((p.look.0.get(), dress.1)));
        let now = (p.text(), p.more.borrow().clone());
        // With another text it is not what TestComplete would say.
        if now.0 == text {
            self.log.as_testcomplete(|| said);
        }
        *self.log.from.borrow_mut() = from;
        Some(now)
    }

    /// Something for the log that TestComplete would write too: it is told before.
    pub fn note(&self, level: Level, text: impl Into<String>, more: impl Into<String>) {
        // It may be why.
        if level == Level::Error {
            self.look_at_session(true);
        }
        if let Some((text, more)) = self.told(event_of(level), text.into(), more.into(), &[]) {
            self.log.add(level, text, more);
        } else {
            self.log.hold();
            self.log.written.set(None);
        }
    }

    /// The same, with a picture that the script gives.
    pub fn note_with(&self, level: Level, text: String, more: String, picture: &crate::screen::Picture) -> String {
        self.told(event_of(level), text, more, &[]).map_or(String::new(), |(text, more)| self.log.add_picture_as(level, text, more, picture))
    }

    pub fn note_table(&self, text: String, table: Option<String>) {
        if let Some((text, _)) = self.told("OnLogError", text, String::new(), &[]) {
            self.log.add_table(text, table);
        }
    }

    pub fn note_picture(&self, text: String, more: String, picture: &crate::screen::Picture) -> String {
        let file = file_params("", self.log.place_of(std::path::Path::new("x.png")).map(|p| p.1));
        self.told("OnLogPicture", text, more, &[("LogFileParams", file)]).map_or(String::new(), |(text, more)| self.log.add_picture(text, more, picture))
    }

    /// `Log.File`: a copy of a file goes with the results. Says where it is, or nothing when this run keeps none.
    pub fn note_file(&self, source: &str, text: String, more: String) -> std::io::Result<String> {
        if !self.log.enabled.get() {
            return Ok(String::new());
        }
        let given = file_params(source, self.log.place_of(&crate::settings::expanded(source)).map(|p| p.1));
        let Some((text, more)) = self.told("OnLogFile", text, more, &[("LogFileParams", given.clone())]) else { return Ok(String::new()) };
        // Whoever answers it can leave another one.
        let source = match &given {
            Value::Obj(o) => o.invoke(self, "SourceFileName", &[]).map(|v| v.text()).unwrap_or_default(),
            _ => source.into(),
        };
        let from = crate::settings::expanded(&source);
        // After the handler: it may have written something too.
        let place = self.log.place_of(&from);
        if let Some((_, to)) = &place {
            std::fs::create_dir_all(to.parent().unwrap_or(to))?;
            std::fs::copy(&from, to)?;
        } else {
            std::fs::metadata(&from)?;
        }
        let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if text.is_empty() {
            // There it has no message, only the file.
            self.log.as_testcomplete(|| Some(String::new()));
        }
        self.log.add_link(if text.is_empty() { name } else { text }, more, place.as_ref().map(|p| Link::File(p.0.clone())));
        Ok(place.map(|p| p.1.display().to_string()).unwrap_or_default())
    }

    /// `Log.Link`: only where it is.
    pub fn note_link(&self, to: &str, text: String, more: String) {
        if let Some((text, more)) = self.told("OnLogLink", text, more, &[("LogLink", Value::str(to))]) {
            let to = openguitest_formats::apps::expanded(to, None);
            if text.is_empty() {
                self.log.as_testcomplete(|| Some(String::new()));
            }
            self.log.add_link(if text.is_empty() { to.clone() } else { text }, more, Some(Link::To(to)));
        }
    }

    /// Something that is going to be done in the program.
    pub fn action(&self, said: impl FnOnce() -> Action) {
        if !self.log.enabled.get() || !self.answers("OnLogEvent") {
            return self.log.action(said);
        }
        let a = said();
        self.log.as_testcomplete(|| a.said.clone());
        match self.told("OnLogEvent", a.text.clone(), a.detail.clone(), &[]) {
            Some((text, detail)) => {
                let said = a.said.filter(|_| text == a.text);
                self.log.action(|| Action { text, detail, said, ..a });
            }
            None => self.log.quiet_action(),
        }
    }

    /// Opens a folder in the log. Whether it has been opened: only then it has to be closed.
    /// Its number, or -1 when it is not written. What comes next goes in it.
    pub fn open_folder(&self, name: &str, more: &str) -> i64 {
        let Some((name, more)) = self.told("OnLogCreateNode", name.into(), more.into(), &[]) else { return -1 };
        let id = self.log.new_folder(&name, &more);
        self.log.enter_folder(id);
        id.map_or(-1, |i| i as i64)
    }

    /// The same, and nothing goes in it until it is chosen.
    pub fn new_folder(&self, name: &str, more: &str) -> i64 {
        let told = self.told("OnLogCreateNode", name.into(), more.into(), &[]);
        told.and_then(|(name, more)| self.log.new_folder(&name, &more)).map_or(-1, |i| i as i64)
    }

    pub fn close_folder(&self) {
        if self.told("OnLogCloseNode", String::new(), String::new(), &[]).is_some() {
            self.log.pop_folder();
        }
    }

    pub fn begin_case(&self, name: &str) {
        self.begin_case_of(name, false);
    }

    /// One of a script does not go inside of another one.
    pub fn begin_own_case(&self, name: &str) -> Res<()> {
        if self.events.cases.borrow().iter().any(|c| c.of_script) {
            return fail("Unable to start a nested test case from script code, because another test case has already started.");
        }
        self.begin_case_of(name, true);
        Ok(())
    }

    /// Those that are open. What is begun after them is ended with `end_cases`.
    pub fn open_cases(&self) -> usize {
        self.events.cases.borrow().len()
    }

    pub fn end_cases(&self, but: usize) {
        while self.open_cases() > but {
            self.end_case();
        }
    }

    fn begin_case_of(&self, name: &str, of_script: bool) {
        self.events.cases.borrow_mut().push(Case { name: name.into(), of_script, date: crate::dates::now(), from: self.log.results.borrow().last().map_or(0, |r| r.entries.len()), begun: Instant::now() });
        self.tell("OnStartTestCase", &[("StartTestCaseParams", facts("StartTestCaseParams", &[("Name", Value::str(name))]))]);
    }

    pub fn end_case(&self) {
        let Some(case) = self.events.cases.borrow_mut().pop() else { return };
        self.log.end_case(&case.name, case.from, case.date, case.begun.elapsed().as_secs_f64());
        if !self.answers("OnStopTestCase") {
            return;
        }
        let first = |level: Level| self.log.results.borrow().last().and_then(|r| r.entries.iter().skip(case.from).find(|e| e.level == level).map(|e| e.text.clone()));
        let (error, warning) = (first(Level::Error), first(Level::Warning));
        let (status, said) = if error.is_some() { (2, "Error") } else if warning.is_some() { (1, "Warning") } else { (0, "Ok") };
        let text = |t: Option<String>| Value::str(t.unwrap_or_default());
        self.tell("OnStopTestCase", &[("StopTestCaseParams", facts("StopTestCaseParams", &[
            ("Name", Value::str(&case.name)), ("Status", Value::Int(status)), ("StatusAsText", Value::str(said)), ("Duration", Value::Int(case.begun.elapsed().as_millis() as i64)),
            ("FirstErrorMessage", text(error)), ("FirstWarningMessage", text(warning)),
        ]))]);
    }

    /// Before the first step of an entry of the plan. A handler can end it here.
    pub fn begin_test(&self, name: &str, case: bool) -> Res<()> {
        self.events.stop.set(None);
        self.events.cut.set(false);
        crate::host::forget_stacks(self);
        self.timers.forget();
        *self.events.item.borrow_mut() = name.into();
        self.events.cases.borrow_mut().clear();
        self.events.session.said.set(false);
        self.look_at_session(true);
        self.log.count_cases();
        self.tell("OnStartTest", &[]);
        if case {
            self.begin_case(name);
        }
        self.over()
    }

    /// After its last one, whatever has happened. Whether nothing else has to run.
    pub fn end_test(&self) -> bool {
        crate::app::release_held();
        crate::apart::forget(self);
        // Those of `aqTestCase` that were left open too.
        self.end_cases(0);
        self.tell("OnStopTest", &[]);
        self.events.stop.take() == Some(true)
    }
}
