//! What an agent sees of a small suite made up for the test, of a Studio without a window, and of a runner that is not one.

use super::*;
use crate::runner::{self, Run};
use crate::settings::Settings;
use crate::opened;
use std::cell::RefCell;
use std::io::Write;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex, mpsc};

const FILES: [(&str, &str); 9] = [
    ("S/S.pjs", include_str!("../../../formats/tests/fixture/S.pjs")),
    ("P/P.mds", include_str!("../../../formats/tests/fixture/P.mds")),
    ("P/K/K.tcKDT", include_str!("../../../formats/tests/fixture/K.tcKDT")),
    ("P/K/First.tcKDTest", include_str!("../../../formats/tests/fixture/First.tcKDTest")),
    ("P/Script/Script.tcScript", include_str!("../../../formats/tests/fixture/Script.tcScript")),
    ("P/Script/Tools.sd", include_str!("../../../formats/tests/fixture/Tools.sd")),
    ("P/Stores/Stores.tcStores", include_str!("../../../formats/tests/fixture/Stores.tcStores")),
    ("P/Stores/Tables/Tables.tcTbls", include_str!("../../../formats/tests/fixture/Tables.tcTbls")),
    ("P/Stores/Tables/Prices.tcTbl", include_str!("../../../formats/tests/fixture/Prices.tcTbl")),
];

/// What the window does, without it.
struct Agent {
    dir: PathBuf,
    session: RefCell<Session>,
    run: RefCell<Option<(Run, String)>>,
    recent: Vec<PathBuf>,
    /// Those that the run has been given.
    orders: RefCell<Vec<String>>,
    port: u16,
    /// What `/status` and the rest of the API say; nothing, when it is empty.
    told: Arc<Mutex<String>>,
}

impl Host for Agent {
    fn look(&self) -> Result<Look, String> {
        Ok(Look { session: self.session.borrow().copy(), recent: self.recent.clone(), seen: vec!["In front: a test".into()] })
    }
    fn open(&self, suite: &Path) -> Result<(), String> {
        self.session.borrow_mut().open_suite(suite)
    }
    fn show(&self, name: &str, step: Option<Vec<usize>>) -> Result<(), String> {
        if (name, step) == ("First", Some(vec![0])) { Ok(()) } else { Err("not there".into()) }
    }
    fn tell(&self, order: String) -> Result<(), String> {
        self.orders.borrow_mut().push(order);
        Ok(())
    }
    fn change(&self, job: Job) -> Result<Done, String> {
        self.session.borrow_mut().as_one(job)
    }
    fn undo(&self) -> Result<String, String> {
        self.session.borrow_mut().undo().map(|f| f.display().to_string()).ok_or("nothing".into())
    }
    fn save(&self) -> Result<String, String> {
        self.session.borrow_mut().save_all().map(|n| n.to_string()).map_err(|e| format!("{e:?}"))
    }
    fn leave_apps(&self) -> Result<(), String> {
        Ok(())
    }
    fn run(&self, options: Vec<String>, _: Option<usize>, title: String, first: Vec<String>) -> Result<(), String> {
        self.orders.borrow_mut().extend(first);
        if self.ran()?.1.is_some_and(|r| r.end.is_none()) {
            return Err("still running".into());
        }
        let session = self.session.borrow();
        let suite = &session.suite.as_ref().unwrap().path;
        *self.run.borrow_mut() = Some((Run::start(&session.settings, suite, &options, &suite.with_file_name("Log"), self.port, 0, &[])?, title));
        Ok(())
    }
    fn stop(&self) -> Result<(), String> {
        self.run.borrow_mut().iter_mut().for_each(|r| r.0.stop());
        Ok(())
    }
    fn ran(&self) -> Result<(u16, Option<Ran>), String> {
        let suite = self.session.borrow().suite.as_ref().map(|s| s.path.clone()).unwrap_or_default();
        Ok((self.port, self.run.borrow_mut().as_mut().map(|(r, title)| {
            r.poll();
            Ran { title: title.clone(), suite, results: r.results.clone(), begun: r.begun(), end: r.end.clone(), output: r.output(), agent: true }
        })))
    }
    fn doing(&self, _: &str) {}
}

impl Agent {
    fn new(name: &str) -> Agent {
        // None of this computer.
        static PORTS: AtomicU16 = AtomicU16::new(1);
        let dir = std::env::temp_dir().join(format!("openguitest-agents-{name}-{}", std::process::id()));
        for (file, text) in FILES {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let agents = Allowed { run: true, edit: true, save: true, options: vec!["--only-local".into()], ..Default::default() };
        let mut settings = Settings::default();
        (settings.runner, settings.agents) = (Some(dir.join("runner")), agents);
        let mut session = Session::new(settings);
        session.open_suite(&dir.join("S/S.pjs")).unwrap();
        let (told, port) = (Arc::new(Mutex::new(String::new())), PORTS.fetch_add(1, Ordering::Relaxed));
        runner::pretend(port, told.clone());
        Agent { recent: vec![dir.join("S/S.pjs")], dir, session: RefCell::new(session), run: RefCell::default(), orders: RefCell::default(), port, told }
    }

    fn allow(&self, change: impl FnOnce(&mut Allowed)) {
        change(&mut self.session.borrow_mut().settings.agents);
    }

    /// Something of the tests does as the runner, with what it is asked for.
    fn runner(&self, does: impl Fn(opened::Talk) -> i32 + Send + Sync + 'static) {
        opened::play(&self.dir.join("runner"), does);
    }

    /// As it comes by the pipe.
    fn ask(&self, tool: &str, given: Value) -> Result<String, String> {
        let said = answer(self, &json!({"tool": tool, "arguments": given}).to_string());
        let all: String = said["content"].as_array().unwrap().iter().map(|c| match c["type"].as_str().unwrap() {
            "text" => c["text"].as_str().unwrap().to_string(),
            _ => format!("<{}>", c["data"].as_str().unwrap()),
        }).collect();
        if said["isError"] == true { Err(all) } else { Ok(all) }
    }

    fn says(&self, tool: &str, given: Value) -> String {
        self.ask(tool, given.clone()).unwrap_or_else(|e| panic!("{tool} {given}: {e}"))
    }

    fn fails(&self, tool: &str, given: Value) -> String {
        self.ask(tool, given.clone()).err().unwrap_or_else(|| panic!("{tool} {given} was right"))
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn has(text: &str, all: &[&str]) {
    all.iter().for_each(|w| assert!(text.contains(w), "without {w}: {text}"));
}

#[test]
fn a_suite_is_read() {
    let a = Agent::new("read");
    has(&a.says("suites", json!({})), &["S.pjs"]);
    // The only one, and its only project.
    has(&a.says("suite_overview", json!({})), &["Group / First → test First", "Scripts: Tools", "Tables: Prices"]);
    has(&a.says("read_test", json!({"test": "first"})), &["who: ", "Steps (1):\n0 Wait 2 s"]);
    // As it is called in the plan, and only a step.
    has(&a.says("read_test", json!({"test": "Group / First", "step": "0", "details": true})), &["0 ", "= 2000"]);
    has(&a.says("read_script", json!({"script": "Tools"})), &["Routines: ", "   1 "]);
    has(&a.says("read_table", json!({"table": "Prices"})), &["Columns: ", "\n0: "]);
    has(&a.says("search", json!({"text": "2000"})), &["Test First (P)", "step 0"]);
    has(&a.says("search", json!({"text": "it is nowhere"})), &["not there"]);
    for (tool, given, why) in [
        ("read_test", json!({"test": "Second"}), "no test Second"),
        ("read_test", json!({"test": "First", "step": "7"}), "no step 7"),
        ("read_test", json!({"test": "First", "step": "x"}), "not a step"),
        ("read_test", json!({"test": "First", "project": "Q"}), "There are: P"),
        ("read_script", json!({"script": "Tools.Nothing"}), "no routine Nothing"),
        ("open_suite", json!({"suite": "Other"}), "no suite Other"),
        ("failures", json!({}), "not been run"),
    ] {
        has(&a.fails(tool, given), &[why]);
    }
}

#[test]
fn what_is_out_of_the_steps_is_told_too() {
    let a = Agent::new("around");
    let change = |file: &str, from: &str, to: &str| {
        let path = a.dir.join(file);
        let old = std::fs::read_to_string(&path).unwrap();
        assert!(old.contains(from), "{file}");
        std::fs::write(path, old.replacen(from, to, 1)).unwrap();
    };
    change("P/P.mds", "<children>", "<children>\n\t\t<child name=\"Scenarios\" key=\"{9}\" type=\"Scenarios\" path=\"Scenarios\\Scenarios.tcTestCases\" />");
    std::fs::create_dir(a.dir.join("P/Scenarios")).unwrap();
    std::fs::write(a.dir.join("P/Scenarios/Scenarios.tcTestCases"), "<Scenarios>\n\t<Feature Path=\"Orders.feature\" />\n</Scenarios>\n").unwrap();
    std::fs::write(a.dir.join("P/Scenarios/Orders.feature"), "Feature: Orders\n  Scenario: One\n    When a tea is asked for\n").unwrap();
    a.session.borrow_mut().open_suite(&a.dir.join("S/S.pjs")).unwrap();
    has(&a.says("search", json!({"text": "TEA"})), &["Scenarios Orders (P)\n  line 3: When a tea is asked for"]);
    has(&a.says("read_test", json!({"test": "orders"})), &["   3     When a tea"]);
    // As it is now, and not as it is in the disk.
    let feature = a.dir.join("P/Scenarios/Orders.feature");
    a.session.borrow_mut().open_script(&feature).unwrap();
    a.session.borrow_mut().set_script(&feature, "Feature: Orders\n  Scenario: One\n    When a coffee is asked for\n").unwrap();
    has(&a.says("search", json!({"text": "coffee"})), &["Scenarios Orders (P)\n  line 3: When a coffee is asked for"]);
    // What is of a line of a script, as it is now.
    let session = a.session.borrow();
    assert_eq!(suites::told_line(&session, "P", "{t}", 8).as_deref(), Some("line 8 of the script Tools: Log.Message(lost);"));
    assert_eq!((suites::told_line(&session, "P", "{T}", 99), suites::told_line(&session, "P", "{T}", 0)), (None, None));
}

#[test]
fn only_some_suites_are_opened() {
    let (a, other) = (Agent::new("folders"), Agent::new("folders-other"));
    let suite = other.dir.join("S/S.pjs");
    // Neither by its path, nor going up.
    for way in [suite.clone(), a.dir.join(format!("../{}/S/S.pjs", other.dir.file_name().unwrap().to_string_lossy()))] {
        has(&a.fails("open_suite", json!({"suite": way})), &["has not been opened in Studio"]);
    }
    has(&a.fails("open_suite", json!({"suite": a.dir.join("P/K/K.tcKDT")})), &["is not a suite"]);
    a.allow(|x| x.read_folders = vec![other.dir.clone()]);
    // By its name there are two.
    has(&a.says("suites", json!({})), &["folders-other"]);
    has(&a.fails("open_suite", json!({"suite": "S"})), &["several suites"]);
    has(&a.says("open_suite", json!({"suite": suite})), &["Group / First"]);
    has(&a.fails("run", json!({})), &["only read"]);
    has(&a.says("studio", json!({})), &["You can only read it"]);
    assert!(!other.dir.join("S/Log").exists());
}

#[test]
fn only_what_is_allowed_is_done() {
    let a = Agent::new("allowed");
    has(&a.says("studio", json!({})), &["Open suite: S", "In front: a test", "run its tests, change it, save"]);
    a.says("show", json!({"name": "First", "step": "0"}));
    has(&a.fails("show", json!({"name": "Other"})), &["not there"]);
    a.allow(|x| x.run = false);
    has(&a.fails("run", json!({})), &["not allowed", "settings of Studio"]);
    a.says("read_test", json!({"test": "First"}));
    a.allow(|x| x.off = true);
    has(&a.fails("read_test", json!({"test": "First"})), &["not allowed"]);
    has(&a.fails("nothing", json!({})), &["no tool nothing"]);
    assert_eq!(answer(&a, r#"{"about": true}"#)["tools"].as_array().unwrap().len(), tools::list().len());
    assert_eq!(answer(&a, "x")["isError"], true);
    // Without a suite, what can be done.
    a.allow(|x| x.off = false);
    a.session.borrow_mut().suite = None;
    has(&a.fails("read_test", json!({"test": "First"})), &["open_suite"]);
    assert_eq!(["", "f", "fo", "foo", "foob"].map(|t| base64(t.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
}

#[test]
fn a_check_joins_studio_and_the_runner() {
    let a = Agent::new("check");
    a.runner(|mut t| {
        assert_eq!(t.args[0], "check");
        writeln!(t.output, "Not implemented: 1").unwrap();
        1
    });
    has(&a.says("check", json!({"warnings": true, "unused": true})), &["What the runner says:\nNot implemented: 1"]);
}

/// The results of a run with an error in the first step of the test, and its picture.
fn leave(folder: &std::path::Path) {
    std::fs::create_dir_all(folder.join("pictures")).unwrap();
    std::fs::write(folder.join("pictures/0-0.png"), b"\x89PNG....").unwrap();
    std::fs::write(folder.parent().unwrap().join("secret.png"), b"\x89PNG").unwrap();
    std::fs::write(folder.join("junit.xml"), concat!(
        r#"<testsuites><testsuite name="S" tests="1" failures="1" skipped="0" timestamp="2026-12-30T10:00:00" projects="P" time="2"><testcase classname="S.P" name="Group / First" time="2.0">"#,
        r#"<properties><property name="error.0.steps" value="First 0"/></properties><failure message="x"/><system-out>"#,
        "    0.10  Message: before\nObject: long\n    0.20  Error: it is wrong\n[[ATTACHMENT|pictures\\0-0.png]]\n    0.30  Error: again\n[[ATTACHMENT|..\\secret.png]]\n",
        "</system-out></testcase></testsuite></testsuites>",
    )).unwrap();
}

#[test]
fn a_run_is_followed_to_its_failures() {
    let a = Agent::new("run");
    let (go, waits) = mpsc::channel::<()>();
    let (waits, asked) = (Mutex::new(waits), Arc::new(Mutex::new(vec![])));
    let heard = asked.clone();
    a.runner(move |mut t| {
        *heard.lock().unwrap() = t.args.clone();
        writeln!(t.output, "── (1/1) P · Group / First").unwrap();
        waits.lock().unwrap().recv().unwrap();
        leave(t.args[t.args.iter().position(|a| a == "--results").unwrap() + 1].as_ref());
        1
    });
    assert!(a.says("run", json!({"tests": ["first"], "from": "0", "wait": 0})).contains("starting"));
    *a.told.lock().unwrap() = json!({
        "program": "openguitest", "ended": false, "suite": "S · P", "test": "First", "number": 1, "total": 1, "passed": 0, "failed": 0, "action": "Click", "app": "App", "app_pid": 7, "finished": [],
        "last": 5, "messages": [{"number": 5, "test": "First", "level": "error", "text": "it is wrong", "steps": [{"test": "First", "step": [0]}]}],
    }).to_string();
    has(&a.says("run_status", json!({"after": 0, "picture": true})), &["test 1 of 1: First", "process 7", "Errors so far:\n5 [First] error: it is wrong  (step First 0)", "up to 5", "no windows"]);
    has(&a.fails("run", json!({})), &["still running"]);
    a.told.lock().unwrap().clear();
    go.send(()).unwrap();
    // It is asked for until it ends: how long it takes depends on the computer.
    let ended = (0..10).map(|_| a.says("run_status", json!({"wait": 50}))).find(|t| t.contains("has ended")).unwrap();
    has(&ended, &["with errors", "P · Group / First: 2 errors"]);
    let args = asked.lock().unwrap().join(" ");
    has(&args, &["--project P --exact Group / First --from 0", "--keep-map", "--only-local"]);

    let said = a.says("failures", json!({"pictures": true}));
    // The step as it is now, what there was before in only one line, and no file from out of the run.
    has(&said, &["message: before\n", "error: it is wrong", "at step 0 of First: ", "error: again", "<iVBORy4uLi4=>"]);
    assert!(!said.contains("Object: long") && said.matches('<').count() == 1, "{said}");
    has(&a.says("read_log", json!({"test": "First"})), &["Object: long"]);
    let runs = a.says("runs", json!({}));
    let name = runs.split(' ').next().unwrap();
    has(&a.says("read_log", json!({"run": name})), &["P · Group / First: 2 errors"]);
    has(&a.fails("read_log", json!({"run": "..\\.."})), &["no run"]);
}

/// The rows of a database are read as a table, and how it is connected is not said.
#[test]
fn the_rows_of_a_database_are_read() {
    use crate::dbtable::{Cell, Column, DbTable, Sort};
    let a = Agent::new("rows");
    let cell = |sort, text: &str| Cell { sort, text: text.into() };
    let rows = DbTable {
        name: "Clients".into(), connection: "Provider=x;Password=secret".into(), login: "ann".into(), query: true, source: "select Id, Name from Clients".into(), only: Some(1),
        columns: vec![Column { name: "Id".into(), key: true }, Column { name: "Name".into(), key: false }], rows: vec![vec![cell(Sort::Integer, "7"), cell(Sort::Null, "")]],
    };
    a.session.borrow_mut().add_database(0, &rows).unwrap();
    let said = a.says("read_table", json!({"table": "clients"}));
    has(&said, &["Database table Clients of P", "From the query select Id, Name from Clients", "Only its first 1 rows", "Columns: Id (key) | Name", "\n0: 7 | NULL"]);
    assert!(!said.contains("secret") && !said.contains("ann"), "{said}");
    has(&a.fails("read_table", json!({"table": "Nothing"})), &["there is no table Nothing"]);
}

/// Why the others did not run.
#[test]
fn what_stopped_the_others_is_said() {
    let a = Agent::new("stopped");
    let folder = a.dir.join("S/Log/31_12_2026_10_00_00_1");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("junit.xml"), r#"<testsuite name="S" tests="2" failures="1" skipped="1" timestamp="2026-12-31T10:00:00"><testcase classname="S.P" name="Group / First" time="1"><failure message="bad">bad</failure><system-out>    0.10  Error: bad
</system-out></testcase><testcase classname="S.P" name="Group / Second" time="0"><skipped message="not run"/></testcase></testsuite>"#).unwrap();
    has(&a.says("failures", json!({})), &["error: bad", "Not run: P · Group / Second", "The last one with errors was P · Group / First"]);
}

#[test]
fn a_run_that_cannot_be_says_why() {
    let a = Agent::new("cannot");
    a.runner(|mut t| {
        writeln!(t.errors, "the agent is missing").unwrap();
        2
    });
    has(&a.fails("run", json!({"wait": 50})), &["could not run", "the agent is missing"]);
    // One of somebody else is seen, and is not touched.
    *a.told.lock().unwrap() = json!({"program": "openguitest", "ended": false, "suite": "Theirs"}).to_string();
    has(&a.fails("run", json!({})), &["another run", "Theirs"]);
    has(&a.fails("run_stop", json!({})), &["only stopped by them"]);
    for (given, why) in [(json!({"tests": ["Nothing"]}), "no test Nothing"), (json!({"from": "1"}), "only one test"), (json!({"tests": ["First"], "from": "--files"}), "not a step")] {
        has(&a.fails("run", given), &[why]);
    }
}

#[test]
fn a_test_is_written_and_changed() {
    let a = Agent::new("steps");
    let read = |a: &Agent| a.says("read_test", json!({"test": "First"}));
    let said = a.says("add_steps", json!({"test": "First", "steps": [
        {"kind": "group", "description": "Sign in", "steps": [
            {"kind": "write", "object": "Aliases.App.Form.edit", "values": {"Text": "it's \"me\""}},
            {"kind": "button", "object": "Aliases.App.Form.ok", "disabled": true},
        ]},
        {"kind": "delay", "values": {"ms": 500}},
    ]}));
    a.says("add_steps", json!({"test": "First", "steps": [{"kind": "code", "values": {"Code": "Wait(1);"}}]}));
    a.says("undo", json!({}));
    has(&said, &["1 Sign in", "  1/0 Type 'it's \"me\"' in edit", "1/1 ", "[disabled]", "2 Wait 500 ms", "not saved yet"]);
    // In its place, and with what comes from another one.
    a.says("change_variable", json!({"test": "First", "name": "count", "value": 3, "description": "Times"}));
    has(&a.says("read_test", json!({"test": "First"})), &["count: whole number = 3  — Times"]);
    a.says("add_steps", json!({"test": "First", "at": "1/1", "steps": [{"kind": "write", "object": "Aliases.App.Form.edit", "values": {"Text": {"parameter": "who"}}}, {"kind": "set-variable", "name": "count", "values": {"NewValue": {"code": "1 + 1"}}}]}));
    has(&read(&a), &["1/1 Type parameter who in edit", "1/2 ", "1/3 Click ok"]);
    has(&a.says("change_step", json!({"test": "First", "step": "1/0", "kind": "keys", "values": {"Keys": "[Enter]"}})), &["1/0 ", "[Enter]"]);
    has(&a.says("add_steps", json!({"test": "First", "steps": [{"kind": "check-property", "object": "Aliases.App.Form.edit", "values": {"Property": "wText", "Condition": "contains", "Value": "an"}}]})), &["3 Check that wText of edit (Form) contains 'an'"]);
    a.says("remove_steps", json!({"test": "First", "step": "3"}));
    has(&a.says("step_kinds", json!({"kind": "compare-files"})), &["one of nothing, message, warning, error"]);
    // The numbers of a condition are not those of a checkpoint.
    let compared = |values: Value| a.says("add_steps", json!({"test": "First", "steps": [{"kind": "if", "comparisons": 2, "values": values, "steps": [{"kind": "stop"}]}]}));
    has(&compared(json!({"Left": 1, "Operator": ">=", "Right": 2, "Left#2": {"variable": "count"}, "Operator#2": "<", "Right#2": 9, "Joint": "any"})), &["1 >= 2 or", "count < 9", "3/0 "]);
    has(&a.says("change_step", json!({"test": "First", "step": "3", "comparisons": 1})), &["1 >= 2"]);
    a.says("remove_steps", json!({"test": "First", "step": "3"}));
    has(&a.says("change_step", json!({"test": "First", "step": "0", "values": {"Milliseconds": 250}, "disabled": true})), &["250 ms", "[disabled]"]);
    has(&a.says("move_steps", json!({"test": "First", "step": "2", "at": "0"})), &["0 Wait 500 ms"]);
    has(&a.says("remove_steps", json!({"test": "First", "step": "2/0", "to": "2/1"})), &["2/0 ", "2/1 "]);
    has(&read(&a), &["0 Wait 500 ms", "1 Wait 250 ms", "2 Sign in", "2/1 Click ok"]);
    // One that is wrong leaves nothing, and says which.
    let before = read(&a);
    for (steps, why) in [
        (json!([{"kind": "delay"}, {"kind": "fly"}]), "in the step 1 of those given: fly"),
        (json!([{"kind": "delay", "values": {"weeks": 1}}]), "has no value weeks. It has: ms"),
        (json!([{"kind": "test", "name": "Second"}]), "no test Second"),
        (json!([{"kind": "delay", "steps": [{"kind": "delay"}]}]), "cannot have others inside"),
        (json!([{"kind": "delay", "value": 1}]), "a step has no value"),
        (json!([{"kind": "write", "object": "Aliases.App.x", "values": {"Text": {"place": 1}}}]), "place is not a place"),
        (json!([]), "empty"),
    ] {
        has(&a.fails("add_steps", json!({"test": "First", "steps": steps})), &[why]);
    }
    has(&a.fails("add_steps", json!({"test": "First", "at": "9", "steps": [{"kind": "delay"}]})), &["too far"]);
    has(&a.fails("remove_steps", json!({"test": "First", "step": "0", "to": "2/1"})), &["not next to each other"]);
    assert_eq!(read(&a), before);
    // Nothing is in the disk until it is saved, and all of a tool is undone at once.
    let file = a.dir.join("P/K/First.tcKDTest");
    let disk = || std::fs::read_to_string(&file).unwrap();
    assert!(!disk().contains("Sign in"));
    a.says("save", json!({}));
    assert!(disk().contains("Sign in"));
    a.says("undo", json!({}));
    has(&read(&a), &["2/0 ", "2/3 Click ok"]);
    a.allow(|x| x.save = false);
    has(&a.fails("save", json!({})), &["not allowed"]);
    has(&a.says("change_test", json!({"test": "First", "tags": "@fast"})), &["@fast", "the person does it"]);
    a.allow(|x| x.edit = false);
    has(&a.fails("undo", json!({})), &["not allowed"]);
}

#[test]
fn every_kind_of_step_is_told_and_can_be_added() {
    let a = Agent::new("kinds");
    let all = a.says("step_kinds", json!({}));
    let ids: Vec<String> = all.lines().filter_map(|l| l.strip_prefix("  ")?.split_once(':')).map(|l| l.0.to_string()).collect();
    assert!(ids.len() > 60, "{all}");
    has(&a.says("step_kinds", json!({"kind": "check-property"})), &["Property", "Value", "one of "]);
    has(&a.says("step_kinds", json!({"kind": "routine", "name": "Tools.Wait"})), &["obj"]);
    has(&a.says("step_kinds", json!({"kind": "test", "name": "First"})), &["who"]);
    has(&a.says("step_kinds", json!({"kind": "call", "object": "aqDateTime", "name": "AddDays"})), &["Days"]);
    a.says("change_variable", json!({"test": "First", "name": "x"}));
    for id in &ids {
        a.says("step_kinds", json!({"kind": id}));
        let step = match id.as_str() {
            "test" => json!({"kind": id, "name": "First"}),
            "routine" => json!({"kind": id, "name": "Tools.Wait"}),
            "call" => json!({"kind": id, "object": "aqDateTime", "name": "AddDays"}),
            "find-object" => json!({"kind": id, "object": "Aliases.App.Form", "name": "button"}),
            "image" => json!({"kind": id, "object": "Shop.Pay", "name": "Drag"}),
            "ocr" => json!({"kind": id, "object": "Aliases.App.Form", "name": "SendKeys", "values": {"Selected Text": "Name", "Selected Preferences": "spLeftMost", "Direction": "toRight", "Keys": "Ana"}}),
            _ => json!({"kind": id, "object": "Aliases.App.Form.x", "name": "x"}),
        };
        a.says("add_steps", json!({"test": "First", "steps": [step]}));
    }
    // What is done with a text that is read is changed for another thing, with the text that it had.
    a.says("add_steps", json!({"test": "First", "at": "0", "steps": [{"kind": "ocr", "object": "Aliases.App.Form", "values": {"Selected Text": "Total*"}}]}));
    has(&a.says("step_kinds", json!({"kind": "ocr", "name": "ClickNextTo"})), &["Direction", "one of toLeft, toTop, toRight, toBottom", "spLargest"]);
    has(&a.says("change_step", json!({"test": "First", "step": "0", "name": "ClickNextTo", "values": {"Offset": 12}})), &["On the text 'Total*' that is read in Form, ClickNextTo", "Offset"]);
    has(&a.fails("add_steps", json!({"test": "First", "steps": [{"kind": "ocr"}]})), &["object is missing"]);
    // TestComplete does not have it.
    a.fails("add_steps", json!({"test": "First", "steps": [{"kind": "ocr", "object": "Aliases.App.Form", "name": "Exists"}]}));
}

#[test]
fn scripts_tables_and_plans_are_changed() {
    let a = Agent::new("rest");
    has(&a.says("edit_script", json!({"script": "Tools", "old_text": "Log.Message(lost);", "new_text": "Log.Message('here');"})), &["   8   Log.Message('here');"]);
    has(&a.fails("edit_script", json!({"script": "Tools", "old_text": "end;", "new_text": "x"})), &["2 times"]);
    has(&a.fails("edit_script", json!({"script": "Tools", "old_text": "nothing", "new_text": "x"})), &["not there"]);
    a.says("edit_script", json!({"script": "Tools", "old_text": "", "new_text": "procedure Last;\nbegin\nend;\n"}));
    has(&a.says("read_script", json!({"script": "Tools"})), &["Routines: Wait, Broken, Last"]);
    let table = a.says("read_table", json!({"table": "Prices"}));
    let cells = table.lines().last().unwrap().matches('|').count() + 1;
    let row = vec!["9"; cells];
    has(&a.says("change_table", json!({"table": "Prices", "cells": [{"row": 0, "column": 0, "text": "new", "compared": false}], "add_rows": [row]})), &["0: [new]", &format!(": {}", row.join(" | "))]);
    has(&a.fails("change_table", json!({"table": "Prices", "cells": [{"row": 99, "column": 0, "text": "x"}]})), &["no cell in row 99"]);
    // The plan, with its groups.
    has(&a.says("change_plan", json!({"do": "group", "entry": "New"})), &["Group / First", "New (a group with nothing inside)"]);
    has(&a.says("change_plan", json!({"do": "add", "entry": "First", "in": "New"})), &["New / First"]);
    has(&a.says("change_plan", json!({"do": "disable", "entry": "New / First"})), &["New / First [disabled]"]);
    has(&a.says("change_plan", json!({"do": "give", "entry": "Group / First", "values": {"who": "Ann"}})), &["who=Ann"]);
    has(&a.fails("change_plan", json!({"do": "remove", "entry": "First"})), &["2 times"]);
    has(&a.says("change_plan", json!({"do": "remove", "entry": "New / First"})), &["Group / First"]);
    has(&a.fails("change_plan", json!({"do": "fly", "entry": "First"})), &["not one of"]);
}

#[test]
fn things_are_made_renamed_and_taken_out() {
    let a = Agent::new("make");
    has(&a.says("create", json!({"what": "test", "name": "Second"})), &["Second.tcKDTest is in P, at the end of its plan"]);
    a.says("create", json!({"what": "test", "name": "Third", "from": "First", "plan": false}));
    has(&a.says("suite_overview", json!({})), &["Second → test Second", "not in the plan: Third"]);
    has(&a.says("create", json!({"what": "script", "name": "More2", "text": "procedure Hello;\nbegin\nend;\n"})), &["Its routines: Hello"]);
    has(&a.says("create", json!({"what": "table", "name": "Sales", "object": "Aliases.App.Form.grid", "columns": ["Day", "Total"], "rows": [["Monday", "5"], ["Friday", "7"]]})), &["Columns: Day | Total", "1: Friday | 7"]);
    has(&a.says("create", json!({"what": "scenarios", "name": "Pay", "text": "Feature: Pay\n  Scenario: One\n    Given it\n"})), &["Pay.feature"]);
    has(&a.says("change_plan", json!({"do": "add", "entry": "Scenarios|Pay"})), &["scenarios Pay"]);
    has(&a.says("create", json!({"what": "app", "from": r"C:\Bin\Mine.exe"})), &["Mine: "]);
    has(&a.says("change_app", json!({"name": "Mine", "parameters": "/x"})), &["parameters /x"]);
    has(&a.says("rename", json!({"what": "test", "name": "Second", "new_name": "Fourth"})), &["Fourth.tcKDTest"]);
    a.says("add_steps", json!({"test": "First", "steps": [{"kind": "test", "name": "Fourth"}]}));
    has(&a.fails("remove", json!({"what": "test", "name": "Fourth"})), &["is used", "First"]);
    has(&a.says("remove", json!({"what": "test", "name": "Fourth", "used": true})), &["is out of P", "stays in the disk"]);
    has(&a.fails("remove", json!({"what": "script", "name": "Nobody"})), &["no script Nobody"]);
    has(&a.fails("create", json!({"what": "dream", "name": "x"})), &["dream cannot be made"]);
    has(&a.fails("create", json!({"what": "event", "name": "OnNothing"})), &["OnLogError"]);
    has(&a.says("create", json!({"what": "event", "name": "OnLogError", "from": "Tools.Broken"})), &["answers OnLogError with Tools.Broken"]);
    // What is written at once needs that saving is allowed, and nothing comes from out of the folders.
    let csv = a.dir.join("P/data.csv");
    std::fs::write(&csv, "drink,price\nTea,2\n").unwrap();
    has(&a.says("read_file", json!({"file": "data.csv"})), &["   2 Tea,2"]);
    has(&a.says("change_variable", json!({"test": "First", "name": "drinks", "rows_of": csv})), &["drinks: DB Table, with the rows of "]);
    has(&a.says("create", json!({"what": "file", "name": "", "from": csv})), &["P has it, as data"]);
    let out = std::env::temp_dir().join(format!("openguitest-agents-secret-{}.txt", std::process::id()));
    std::fs::write(&out, "secret").unwrap();
    for (tool, given) in [("read_file", json!({"file": out})), ("create", json!({"what": "file", "name": "x", "from": out}))] {
        has(&a.fails(tool, given), &["not with the suite"]);
    }
    std::fs::remove_file(out).unwrap();
    a.allow(|x| x.save = false);
    has(&a.fails("create", json!({"what": "project", "name": "Q"})), &["written in the disk at once"]);
    a.allow(|x| x.save = true);
    has(&a.says("create", json!({"what": "project", "name": "Q", "language": "Python"})), &["is in the suite"]);
    has(&a.says("suite_overview", json!({})), &["Q: Python scripts"]);
    has(&a.says("change_project", json!({"project": "Q", "setting": "runs", "value": false})), &["runs of Q: False"]);
    a.says("save", json!({}));
    assert!(a.dir.join("P/K/Third.tcKDTest").is_file() && std::fs::read_to_string(a.dir.join("S/S.pjs")).unwrap().contains("Q.mds"));
}

/// A runner that looks inside of a program that is not there.
#[test]
fn a_program_is_looked_at() {
    use std::io::BufRead;
    let a = Agent::new("app");
    // What the suite tests, and nothing else, is what can be seen.
    let program = format!("AgentsApp{}", std::process::id());
    a.says("create", json!({"what": "app", "from": format!(r"C:\Bin\{program}.exe")}));
    has(&a.says("apps", json!({})), &[&program, "not open"]);
    has(&a.fails("app_controls", json!({"app": program})), &["is not open"]);
    has(&a.fails("app_controls", json!({"app": "explorer"})), &["is not a program of the suite"]);
    crate::processes::pretend(4_200_000_000 + std::process::id() % 1000, Path::new(&format!(r"C:\Bin\{program}.exe")), "");
    a.runner(|mut t| {
        if t.args[0] == "try" {
            let wrong = t.args[3].contains("lost");
            writeln!(t.output, "    0.1  {}\n{}  =>  {}", if wrong { "✗ It does not exist." } else { "· done" }, t.args[3], if wrong { "" } else if t.args[3].ends_with("Text") { "'Ann'" } else { "(empty)" }).unwrap();
            return i32::from(wrong);
        }
        assert_eq!(t.args[0], "inspect");
        let mut out = t.output;
        for line in t.input.lines().map_while(Result::ok) {
            let q: Value = serde_json::from_str(&line).unwrap();
            let edit = json!({"object": 7, "class": "TEdit", "name": "edName", "text": "Ann", "visible": true, "enabled": false, "children": []});
            let said = match (q["do"].as_str().unwrap(), q["member"].as_str()) {
                ("tree", _) if q["object"].is_null() => json!([{"object": 5, "class": "TForm", "name": "Main", "text": "Sales", "visible": true, "enabled": true, "children": [edit]}]),
                ("tree", _) => json!([edit]),
                ("members", _) => json!([{"name": "MaxLength", "kind": "property", "type": "Integer", "writable": true, "value": "20"}, {"name": "wText", "kind": "testcomplete", "value": null}, {"name": "Clear", "kind": "method", "value": null}]),
                ("get", Some("wText")) => json!({"value": "Ann", "object": null}),
                ("rows", _) => json!({"columns": ["Day"], "rows": [["Monday"]]}),
                ("picture", _) => json!({"png": "89504e47"}),
                ("store", _) => {
                    let text = include_str!("../../../formats/tests/fixture/Box.tcObject");
                    json!({"file": if q["inside"] == true { text.replace("value=\"1\"", "value=\"4\"") } else { text.into() }})
                }
                _ => {
                    writeln!(out, "{}", json!({"id": q["id"], "error": "it has no that"})).unwrap();
                    continue;
                }
            };
            writeln!(out, "{}", json!({"id": q["id"], "ok": said})).unwrap();
        }
        0
    });
    let with = |more: Value| {
        let mut all = json!({"app": program});
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        all
    };
    has(&a.says("app_controls", with(json!({"project": "P"}))), &["5 TForm Main 'Sales'", "\n  7 TEdit edName 'Ann' [disabled]"]);
    has(&a.says("app_controls", with(json!({"find": "edname", "project": "P"}))), &["7 TEdit"]);
    has(&a.says("app_controls", with(json!({"inside": 5, "hidden": true, "project": "P"}))), &["7 TEdit"]);
    let id = 4_200_000_000 + std::process::id() % 1000;
    has(&a.says("app_controls", json!({"app": id.to_string(), "project": "P"})), &["5 TForm Main"]);
    has(&a.fails("app_controls", json!({"app": "4"})), &["not a process of a program of the suite"]);
    let said = a.says("app_control", with(json!({"control": 7})));
    has(&said, &["MaxLength = 20", "wText = Ann"]);
    assert!(!said.contains("Clear"), "{said}");
    has(&a.says("app_control", with(json!({"control": 7, "methods": true}))), &["Clear"]);
    has(&a.says("app_control", with(json!({"control": 7, "rows": true}))), &["Columns: Day", "0: Monday"]);
    has(&a.fails("app_control", with(json!({"control": 7, "property": "Nothing"}))), &["it has no"]);
    // The control is kept, with what is said of it, and is changed and named in another way.
    has(&a.fails("create", json!({"what": "object", "name": "box", "project": "P"})), &["control is missing"]);
    has(&a.fails("create", json!({"what": "object", "name": "box", "control": 7, "properties": ["Colour"], "project": "P"})), &["does not have Colour"]);
    let made = a.says("create", json!({"what": "object", "name": "box", "control": 7, "properties": ["Enabled", "wText"], "project": "P"}));
    has(&made, &["Objects.box.Check(control)", "    Enabled = True", "1: WinFormsObject(\"UpDownEdit\", \"\")", "    wText = 1"]);
    assert!(!made.contains("Visible"), "{made}");
    has(&a.says("suite_overview", json!({})), &["Stored objects (Objects): box"]);
    has(&a.says("change_object", json!({"name": "box", "control": 7, "project": "P"})), &["wText = 4"]);
    has(&a.says("change_object", json!({"name": "box", "place": "1", "property": "wText", "value": "5", "project": "P"})), &["wText = 5"]);
    let off = a.says("change_object", json!({"name": "box", "place": "0", "compared": false, "ignore": ["Enabled"], "project": "P"}));
    has(&off, &["0: [WinFormsObject(\"UpDownButtons\", \"\")]", "1 more properties"]);
    has(&a.says("read_object", json!({"object": "box", "all": true})), &["    [Enabled = True]"]);
    has(&a.fails("change_object", json!({"name": "box", "place": "9", "ignore": ["Enabled"], "project": "P"})), &["nothing in that place"]);
    has(&a.fails("change_object", json!({"name": "box", "property": "Enabled", "value": "maybe", "project": "P"})), &["True or False"]);
    has(&a.says("rename", json!({"what": "object", "name": "box", "new_name": "amount", "project": "P"})), &["box is amount now"]);
    has(&a.says("remove", json!({"what": "object", "name": "amount", "project": "P"})), &["amount is out of P"]);
    has(&a.fails("read_object", json!({"object": "amount"})), &["there is no object amount"]);
    has(&a.says("app_picture", with(json!({}))), &["<iVBORw==>"]);
    has(&a.fails("map_control", with(json!({"control": 99, "project": "P"}))), &["not seen now"]);
    // Only actions on the controls, and up to the first that goes wrong.
    has(&a.says("app_do", with(json!({"project": "P", "actions": ["Aliases.App.Form.edit.SetText(\"it's\");", "Aliases.App.Form.box.wState := cbChecked", "Aliases.App.Form.edit.Text"], "picture": true}))), &["SetText('it''s'): done", "wState := cbChecked: done", "edit.Text = 'Ann'", "<iVBORw==>"]);
    has(&a.fails("app_do", with(json!({"project": "P", "actions": ["Aliases.App.lost.Click", "Aliases.App.b.Click"]}))), &["It does not exist.", "0 of 2 are done"]);
    for bad in ["aqFile.Delete('x')", "Aliases.App.a.SetText(aqFile.ReadWholeTextFile('x', 22))", "Aliases.App.a.Click; Log.Message('x')", "Aliases.App.a.b := Sys.HostName", "Aliases.App.a.SetText('x", "Aliases.App.a.Click(f(1))"] {
        has(&a.fails("app_do", with(json!({"project": "P", "actions": [bad]}))), &["An action is as"]);
    }
    // A run needs the program.
    *a.told.lock().unwrap() = json!({"program": "openguitest", "ended": false, "suite": "Theirs"}).to_string();
    app::release();
    has(&a.fails("app_controls", with(json!({"project": "P"}))), &["a run is in progress"]);
}

#[test]
fn a_run_is_gone_through_step_by_step() {
    let a = Agent::new("debug");
    a.runner(|t| {
        while !t.is_over() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        1
    });
    has(&a.fails("debug", json!({"do": "go"})), &["no run that an agent began"]);
    has(&a.fails("run", json!({"stop_at": ["First"]})), &["not a place to stop"]);
    let status = |turn: u64, answer: Value| json!({
        "program": "openguitest", "ended": false, "suite": "S · P", "test": "First", "number": 1, "total": 1, "finished": [],
        "paused": {"turn": turn, "stack": [{"test": "First", "step": [4, 1]}], "values": [{"scope": "parameter", "name": "who", "type": "text", "value": "Ann"}], "answer": answer},
    }).to_string();
    a.says("run", json!({"stop_at": ["Group / First 4/1", "Tools:3"], "step_by_step": true, "wait": 0}));
    *a.told.lock().unwrap() = status(1, Value::Null);
    // It does not wait for the end: it has already stopped.
    has(&a.says("run_status", json!({"wait": 50})), &["It is stopped before First 4/1", "parameter who (text) = Ann"]);
    assert_eq!(a.orders.borrow_mut().drain(..).collect::<Vec<_>>(), ["breaks\tstep|First|4/1\tline|Tools|3", "pause"]);
    *a.told.lock().unwrap() = status(1, json!({"asked": "1+1", "said": "2", "error": false}));
    has(&a.says("debug", json!({"eval": "a\tb\n1+1"})), &["= 2"]);
    assert_eq!(a.orders.borrow_mut().drain(..).collect::<Vec<_>>(), ["eval\ta\\tb\\n1+1"]);
    has(&a.fails("debug", json!({"do": "fly"})), &["not one of"]);
    a.says("run_stop", json!({}));
}
