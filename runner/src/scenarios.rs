//! Scenarios of Gherkin: runs their steps with the functions of the scripts that answer them, and `Features`, that has them for a script.

use crate::engine::{self, Answer};
use crate::host::arg;
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::gherkin::{ANSWERS, Answers, Feature, Given, Pattern, Scenario, Step, in_comments};
use openguitest_formats::languages::Language;
use openguitest_formats::tags::Wanted;
use std::rc::Rc;

/// A function that answers some steps, or something that happens.
pub struct Definition {
    what: Answers,
    word: &'static str,
    text: String,
    pattern: Pattern,
    answer: Answer,
}

/// All those of the project, in the order of its units. Their code runs the first time.
fn definitions(rt: &Runtime) -> Res<Rc<Vec<Definition>>> {
    if let Some(known) = rt.definitions.get() {
        return Ok(known.clone());
    }
    let mut found: Vec<(String, String, Answer)> = Vec::new();
    for unit in &rt.project.unit_names {
        let Some(code) = rt.project.units.get(&unit.to_lowercase()).and_then(|u| u.foreign.as_ref()) else { continue };
        if code.language == Language::VBScript {
            found.extend(in_comments(&code.text).into_iter().filter_map(|(what, text, routine)| {
                Some((ANSWERS.iter().find(|a| a.1 == what)?.0.to_string(), text, Answer::Routine { unit: unit.clone(), routine }))
            }));
        } else if engine::declares(code) {
            found.extend(engine::answers(rt, unit, code)?);
        }
    }
    let mut out: Vec<Definition> = Vec::new();
    for (word, text, answer) in found {
        let Some((word, what)) = ANSWERS.iter().find(|a| a.0.eq_ignore_ascii_case(&word)) else { continue };
        let pattern = Pattern::new(&text);
        if matches!(what, Answers::Step(_)) {
            if pattern.wrong() {
                rt.log.add(Level::Error, "Incorrect syntax in a step definition expression.", format!("{word} {text}"));
            }
            if out.iter().any(|d| d.what == *what && d.text == text) {
                rt.log.add(Level::Error, format!("Duplicate step definition: '{word} {text}'."), "");
                continue;
            }
        }
        out.push(Definition { what: *what, word, text, pattern, answer });
    }
    let out = Rc::new(out);
    let _ = rt.definitions.set(out.clone());
    Ok(out)
}

fn value(g: Given) -> Value {
    match g {
        Given::Text(t) => Value::str(t),
        Given::Integer(n) => Value::Int(n),
        Given::Number(n) => Value::Float(n),
    }
}

/// Runs a step. What is wrong in it is an error of the log, and the next one runs.
fn step(rt: &Runtime, all: &[Definition], s: &Step) -> Res<()> {
    let own = |d: &&Definition| match d.what {
        Answers::Step(sort) => sort == s.sort || [sort, s.sort].contains(&openguitest_formats::gherkin::Sort::Any),
        _ => false,
    };
    let found: Vec<(&Definition, Vec<Given>)> = all.iter().filter(own).filter_map(|d| Some((d, d.pattern.fits(&s.text)?))).collect();
    let (definition, given) = match &found[..] {
        [] => {
            rt.log.add(Level::Error, format!("Missing step definition: '{}'.", s.written()), "");
            return rt.over();
        }
        [one] => (one.0, one.1.clone()),
        several => {
            let names: Vec<String> = several.iter().map(|(d, _)| format!("{} {}", d.word, d.text)).collect();
            rt.log.add(Level::Error, format!("{} step definitions match the step '{}'.", several.len(), s.written()), format!("Step definitions:\n{}", names.join("\n")));
            return rt.over();
        }
    };
    let mut args: Vec<Value> = given.into_iter().map(value).collect();
    args.extend(s.long.as_ref().map(Value::str));
    args.extend(s.rows().map(|rows| Value::obj(DataTable(rows))));
    rt.log.push_folder(&s.written());
    let done = answer(rt, definition, args);
    rt.log.pop_folder();
    done
}

/// An error in the function is only an error in the log, unless it has to stop.
fn answer(rt: &Runtime, d: &Definition, args: Vec<Value>) -> Res<()> {
    match engine::answer(rt, &d.answer, &args) {
        Err(Flow::Error(e)) => rt.log.add(Level::Error, e, ""),
        Err(Flow::Exit) | Ok(_) => {}
        Err(stop) => return Err(stop),
    }
    rt.over()
}

fn hooks(rt: &Runtime, all: &[Definition], what: Answers, of: Value) -> Res<()> {
    all.iter().filter(|d| d.what == what).try_for_each(|d| answer(rt, d, vec![of.clone()]))
}

/// The last thing that stops it: what comes after a scenario runs also then, as in TestComplete.
fn both(done: Res<()>, after: Res<()>) -> Res<()> {
    done.and(after)
}

fn scenario(rt: &Runtime, all: &[Definition], (f, at): (usize, usize), of: &Scenario, wanted: &dyn Fn(&[String]) -> bool) -> Res<()> {
    let feature = rt.project.features[f].1.clone().map_err(Flow::Error)?;
    let runs = feature.runs(of, wanted);
    // The test is all of it or, if the project says so, each example, and then they do not have a folder for all.
    let together = of.outline && !rt.project.examples_are_tests;
    let open = rt.open_cases();
    if together {
        rt.begin_case(&of.name);
        rt.log.as_case();
        rt.log.push_folder(&of.name);
    }
    let mut done = Ok(());
    for run in &runs {
        if !together {
            rt.begin_case(&run.name);
        }
        if !together {
            rt.log.as_case();
        }
        rt.log.push_folder(&run.name);
        rt.by_error.set(false);
        let own = Value::obj(One(f, at));
        done = hooks(rt, all, Answers::BeforeScenario, own.clone()).and_then(|()| run.steps.iter().try_for_each(|s| step(rt, all, s)));
        done = both(done, hooks(rt, all, Answers::AfterScenario, own));
        rt.log.pop_folder();
        if !together {
            rt.end_cases(open);
        }
        // As in TestComplete, an example that stops leaves the others, and what comes after them, unless the project says otherwise.
        if of.outline && rt.only_test.get() && rt.by_error.take() && !rt.project.stops_outlines && matches!(done, Err(Flow::Stop { all: false })) {
            done = Ok(());
        }
        if done.is_err() {
            break;
        }
    }
    if together {
        rt.log.pop_folder();
    }
    rt.end_cases(open);
    done
}

/// Runs a feature: all of it, or the scenarios that have some tags.
fn feature(rt: &Runtime, f: usize, wanted: Option<&Wanted>) -> Res<()> {
    let read = rt.project.features[f].1.clone().map_err(Flow::Error)?;
    let all = definitions(rt)?;
    let own = Value::obj(Whole(f));
    let fits = |tags: &[String]| wanted.is_none_or(|w| w.fits(tags));
    let mut done = hooks(rt, &all, Answers::BeforeFeature, own.clone());
    for (i, s) in read.scenarios.iter().enumerate().filter(|(_, s)| wanted.is_none_or(|w| read.fits(s, w))) {
        if done.is_err() {
            break;
        }
        done = scenario(rt, &all, (f, i), s, &fits);
    }
    both(done, hooks(rt, &all, Answers::AfterFeature, own))
}

/// What an entry of the plan has: `Feature|*` or `Feature|Name of the scenario`.
pub fn run(rt: &Runtime, name: &str, of: Option<&str>) -> Res<()> {
    let Some(f) = rt.project.features.iter().position(|f| f.0.eq_ignore_ascii_case(name)) else { return fail(format!("the feature '{name}' is not in the project")) };
    let Some(of) = of else { return feature(rt, f, None) };
    let read = rt.project.features[f].1.clone().map_err(Flow::Error)?;
    let found: Vec<usize> = read.scenarios.iter().enumerate().filter(|(_, s)| s.name == of).map(|(i, _)| i).collect();
    match found[..] {
        [] => fail(format!("The scenario {of} was not found. Most likely, it was deleted from the feature file.")),
        [i] => {
            let wanted = rt.project.chosen.as_ref();
            scenario(rt, &definitions(rt)?, (f, i), &read.scenarios[i], &|tags| wanted.is_none_or(|w| w.fits(tags)))
        }
        _ => fail(format!("Ambiguous scenario name: {of}.")),
    }
}

/// Runs all those of the project that have some tags.
pub fn tagged(rt: &Runtime, wanted: &Wanted) -> Res<()> {
    for f in 0..rt.project.features.len() {
        let Ok(read) = rt.project.features[f].1.clone() else { continue };
        if read.scenarios.iter().any(|s| read.fits(s, wanted)) {
            feature(rt, f, Some(wanted))?;
        }
    }
    Ok(())
}

fn at(a: &[Value], count: usize, what: &str, total: &str) -> Res<usize> {
    let n = arg(a, 0).to_int()?;
    usize::try_from(n).ok().filter(|n| *n < count).map_or_else(|| fail(format!("The {what} index {n} is out of range.\r\nTotal {total}: {count}.")), Ok)
}

/// `Features`, that is a global object.
pub fn features(rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
    let all = &rt.project.features;
    match name.to_ascii_lowercase().as_str() {
        "count" => Ok(Value::Int(all.len() as i64)),
        "item" => Ok(Value::obj(Whole(at(a, all.len(), "feature", "features")?))),
        _ => fail(format!("Features has no '{name}'")),
    }
}

macro_rules! object {
    ($type:ty, $name:literal) => {
        fn describe(&self) -> String {
            $name.into()
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    };
}

/// A feature, by its place in the project.
struct Whole(usize);

impl Whole {
    fn read(&self, rt: &Runtime) -> Res<Rc<Feature>> {
        rt.project.features[self.0].1.clone().map_err(Flow::Error)
    }
}

impl Object for Whole {
    object!(Whole, "Feature");
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let read = self.read(rt)?;
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(&read.name),
            "description" => Value::str(&read.description),
            "tags" => Value::obj(Tags(read.tags.clone())),
            "scenarios" => Value::obj(Scenarios(self.0)),
            "stoponerror" => Value::Bool(false),
            "run" => feature(rt, self.0, None).map(|()| Value::Empty)?,
            _ => return fail(format!("a feature has no '{name}'")),
        })
    }
}

struct Scenarios(usize);

impl Object for Scenarios {
    object!(Scenarios, "Scenarios");
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let count = Whole(self.0).read(rt)?.scenarios.len();
        match name.to_ascii_lowercase().as_str() {
            "count" => Ok(Value::Int(count as i64)),
            "item" => Ok(Value::obj(One(self.0, at(a, count, "scenario", "scenarios")?))),
            _ => fail(format!("Scenarios has no '{name}'")),
        }
    }
}

/// A scenario, by the place of its feature and its own.
struct One(usize, usize);

impl Object for One {
    object!(One, "Scenario");
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let read = Whole(self.0).read(rt)?;
        let own = &read.scenarios[self.1];
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(&own.name),
            "description" => Value::str(&own.description),
            // Only its own ones: neither those of the feature nor those of the examples.
            "tags" => Value::obj(Tags(own.tags.clone())),
            "examples" => Value::obj(Examples(self.0, self.1)),
            "stoponerror" => Value::Bool(false),
            "run" => scenario(rt, &definitions(rt)?, (self.0, self.1), own, &|_| true).map(|()| Value::Empty)?,
            _ => return fail(format!("a scenario has no '{name}'")),
        })
    }
}

struct Examples(usize, usize);

impl Object for Examples {
    object!(Examples, "Examples");
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let count = Whole(self.0).read(rt)?.scenarios[self.1].examples.len();
        match name.to_ascii_lowercase().as_str() {
            "count" => Ok(Value::Int(count as i64)),
            "item" => Ok(Value::obj(OneTable(self.0, self.1, at(a, count, "example", "examples")?))),
            _ => fail(format!("Examples has no '{name}'")),
        }
    }
}

/// One of the tables of examples of a scenario.
struct OneTable(usize, usize, usize);

impl Object for OneTable {
    object!(OneTable, "Example");
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let read = Whole(self.0).read(rt)?;
        let own = &read.scenarios[self.1];
        match name.to_ascii_lowercase().as_str() {
            "tags" => Ok(Value::obj(Tags(own.examples[self.2].tags.clone()))),
            "run" => {
                let only = Scenario { examples: vec![own.examples[self.2].clone()], ..own.clone() };
                scenario(rt, &definitions(rt)?, (self.0, self.1), &only, &|_| true).map(|()| Value::Empty)
            }
            _ => fail(format!("an example has no '{name}'")),
        }
    }
}

struct Tags(Vec<String>);

impl Object for Tags {
    object!(Tags, "Tags");
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "count" => Ok(Value::Int(self.0.len() as i64)),
            "item" => Ok(Value::str(&self.0[at(a, self.0.len(), "tag", "tags")?])),
            // With its `@`.
            "contains" => Ok(Value::Bool(self.0.contains(&arg(a, 0).text()))),
            _ => fail(format!("Tags has no '{name}'")),
        }
    }
}

/// The table of a step: its first row has the names of the columns.
struct DataTable(Vec<Vec<String>>);

impl Object for DataTable {
    object!(DataTable, "DataTable");
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let columns = self.0.iter().map(Vec::len).max().unwrap_or(0);
        match name.to_ascii_lowercase().as_str() {
            "rowcount" => Ok(Value::Int(self.0.len() as i64)),
            "columncount" => Ok(Value::Int(columns as i64)),
            "value" => {
                let row = at(a, self.0.len(), "DataTable row", "DataTable rows")?;
                let column = at(a.get(1..).unwrap_or(&[]), columns, "DataTable column", "DataTable columns")?;
                Ok(Value::str(self.0[row].get(column).map_or("", String::as_str)))
            }
            _ => fail(format!("a table has no '{name}'")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::runtime_of;

    const FEATURE: &str = "@top\nFeature: F\n  Background:\n    Given a base\n  @one\n  Scenario: First\n    When \"a b\" is 3\n    And a table\n      | x | \"y\" |\n    Then nobody knows\n    And it fails\n    * said twice\n    Then at last\n  Scenario Outline: Many\n    Given \"<n>\" goes\n    @two\n    Examples:\n      | n |\n      | 1 |\n    @three\n    Examples:\n      | n |\n      | 2 |\n  Scenario: Same\n  Scenario: Same\n";

    /// Each function writes in the log what it gets.
    fn units() -> [(&'static str, &'static str, &'static str); 4] {
        let js = r#"
function say(t) { Log.Message(t); }
Given("a base", function () { say("base"); });
When("{arg} is {arg}", function (a, b) { say(a + "/" + (b + 1)); });
When("a table", function (t) { say(t.RowCount + "x" + t.ColumnCount + t.Value(0, 1)); });
Then("it fails", function () { throw new Error("thrown"); });
Given("said twice", function () { }); When("said .*", function () { });
Step("at last", function () { say("last"); });
Given("{arg} goes", function (n) { say("goes " + n); });
BeforeFeature(function (f) { say("+F " + f.Name + f.Scenarios.Count); });
AfterFeature(function (f) { say("-F " + f.Tags.Item(0)); });
BeforeScenario(function (s) { say("+S " + s.Name); if (s.Tags.Contains("@one")) say("one"); });
AfterScenario(function (s) { say("-S"); });
function f() { Features.Item(0).Scenarios.Item(0).Run(); }
"#;
        let py = r#"
def say(t):
  Log.Message(t)

@given("a base")
def step_impl():
  say("base")

@when("{arg} is {arg}")
def step_impl(a, b):
  say(a + "/" + str(b + 1))

@when("a table")
def step_impl(t):
  say(str(t.RowCount) + "x" + str(t.ColumnCount) + t.Value[0, 1])

@then("it fails")
def step_impl():
  raise Exception("thrown")

@given("said twice")
@when("said .*")
def step_impl():
  pass

@step("at last")
def step_impl():
  say("last")

@given("{arg} goes")
def step_impl(n):
  say("goes " + n)

@beforefeature
def a(f):
  say("+F " + f.Name + str(f.Scenarios.Count))

@afterfeature
def b(f):
  say("-F " + f.Tags.Item[0])

@beforescenario
def c(s):
  say("+S " + s.Name)
  if s.Tags.Contains("@one"):
    say("one")

@afterscenario
def d(s):
  say("-S")

def f():
  Features.Item[0].Scenarios.Item[0].Run()
"#;
        let vb = r#"
'[Given a base]
Sub s1
  Log.Message "base"
End Sub
' [When {arg} is {arg}]
Sub s2(a, b)
  Log.Message a & "/" & (b + 1)
End Sub
'[When a table]
Sub s3(t)
  Log.Message t.RowCount & "x" & t.ColumnCount & t.Value(0, 1)
End Sub
'[Then it fails]
Sub s4
  Err.Raise 1000, "", "thrown"
End Sub
'[Given said twice]
'[When said .*]
Sub s5
End Sub
'[Step at last]
Sub s6
  Log.Message "last"
End Sub
'[Given {arg} goes]
Sub s7(n)
  Log.Message "goes " & n
End Sub
'[BeforeFeature]
Sub h1(f)
  Log.Message "+F " & f.Name & f.Scenarios.Count
End Sub
'[AfterFeature]
Sub h2(f)
  Log.Message "-F " & f.Tags.Item(0)
End Sub
'[BeforeScenario]
Sub h3(s)
  Log.Message "+S " & s.Name
  If s.Tags.Contains("@one") Then Log.Message "one"
End Sub
'[AfterScenario]
Sub h4(s)
  Log.Message "-S"
End Sub
Sub f
  Features.Item(0).Scenarios.Item(0).Run
End Sub
"#;
        [("U.js", js, "Error: thrown"), ("U.sj", js, "thrown"), ("U.svb", vb, "thrown"), ("U.py", py, "Exception: thrown")]
    }

    fn with(file: &str, code: &str) -> Runtime {
        let mut rt = runtime_of(&[(file, code)]);
        rt.project.unit_names = vec!["U".into()];
        rt.project.features = vec![("F".into(), Ok(Rc::new(Feature::read(FEATURE).unwrap())))];
        rt.log.start("p", "t");
        rt
    }

    fn written(rt: &Runtime) -> Vec<String> {
        rt.log.results.borrow().last().unwrap().entries.iter().map(|e| format!("{}{}", "  ".repeat(e.depth), e.text.split(" [U").next().unwrap())).collect()
    }

    /// The same in every language, and as in TestComplete 15.86.
    #[test]
    fn scenarios_run_with_their_functions() {
        run_with_their_functions(false);
    }

    #[test]
    #[ignore = "needs Python"]
    fn scenarios_run_with_their_functions_in_python() {
        run_with_their_functions(true);
    }

    fn run_with_their_functions(python: bool) {
        for (file, code, thrown) in units() {
            if (file == "U.py") != python {
                continue;
            }
            let rt = with(file, code);
            let first = |rt: &Runtime| run(rt, "f", Some("First"));
            first(&rt).unwrap();
            let one = ["First", "  +S First", "  one", "  Given a base", "    base", "  When \"a b\" is 3", "    a b/4", "  And a table", "    1x2y", "  Missing step definition: 'Then nobody knows'.", "  And it fails", &format!("    {thrown}"),
                "  2 step definitions match the step '* said twice'.", "  Then at last", "    last", "  -S"].map(String::from);
            assert_eq!(written(&rt), one, "{file}: without those of the feature");
            // All of it, and what comes from a script.
            rt.log.start("p", "t");
            run(&rt, "F", None).unwrap();
            let all = written(&rt);
            assert_eq!((all[0].as_str(), all.last().unwrap().as_str(), all.iter().filter(|l| l.trim() == "-S").count()), ("+F F4", "-F @top", 5), "{file}: {all:?}");
            assert!(all.iter().any(|l| l == "  Many [n: 2]") && all.iter().any(|l| l == "      goes 2"), "{file}: {all:?}");
            rt.log.start("p", "t");
            rt.call(&rt.find_routine(Some("U"), "f").unwrap(), vec![]).unwrap();
            assert_eq!(written(&rt), one, "{file}");
            // By their tags, only the examples that have them.
            rt.log.start("p", "t");
            crate::keyword::tagged(&rt, "@top and @three").unwrap();
            assert_eq!(written(&rt), ["+F F4", "Many", "  Many [n: 2]", "    +S Many", "    Given a base", "      base", "    Given \"2\" goes", "      goes 2", "    -S", "-F @top"], "{file}");
            let said = |r: Res<()>| if let Err(Flow::Error(e)) = r { e } else { panic!("{file}: {r:?}") };
            assert_eq!(said(run(&rt, "F", Some("Same"))), "Ambiguous scenario name: Same.");
            assert!(said(run(&rt, "F", Some("Lost"))).contains("was not found") && said(run(&rt, "Lost", None)).contains("'Lost'") && said(crate::keyword::tagged(&rt, "@nobody")).contains("no tests") && said(crate::keyword::tagged(&rt, "@top and @one and not @one")).contains("no tests"));
        }
    }

    /// As in TestComplete, a breakpoint goes in the function of a step, and from there it is gone step by step.
    #[test]
    fn the_functions_of_the_steps_stop_at_their_lines() {
        stop_at_their_lines(false);
    }

    #[test]
    #[ignore = "needs Python"]
    fn the_functions_of_the_steps_stop_at_their_lines_in_python() {
        stop_at_their_lines(true);
    }

    fn stop_at_their_lines(python: bool) {
        let js = "function first() {\n  return 1;\n}\nStep('ok {arg}', function (n) {\n  var k = n + 1;\n  Log.Message(k);\n});";
        let py = "def first():\n  return 1\n\n@step('ok {arg}')\ndef step_impl(n):\n  k = n + 1\n  Log.Message(str(k))\n";
        let vb = "Function first\r\n  first = 1\r\nEnd Function\r\n'[Step ok {arg}]\r\nSub ok(n)\r\n  k = n + 1\r\n  Log.Message k\r\nEnd Sub";
        for (file, code, line) in [("U.js", js, 5), ("U.sj", js, 5), ("U.svb", vb, 6), ("U.py", py, 6)] {
            if (file == "U.py") != python {
                continue;
            }
            let mut rt = with(file, code);
            rt.project.features = vec![("F".into(), Ok(Rc::new(Feature::read("Feature: F\n  Scenario: S\n    Given ok 1\n    Then ok 4").unwrap())))];
            let at = |n: u32, k: Option<&'static str>| Box::new(move |p: &crate::debug::Paused| {
                assert_eq!((p.stack.len(), p.stack[0].1.clone()), (1, Err(n)), "{:?}", p.stack);
                assert!(k.is_none() || p.values.iter().find(|v| v.name == "k").map(|v| v.value.as_str()) == k, "{:?}", p.values);
            });
            crate::tests::debugged_in(rt, &format!("breaks\tline|U|{line}"), vec![("over", at(line, None)), ("go", at(line + 1, Some("2"))), ("go", at(line, None))], |rt| {
                run(rt, "F", None).unwrap();
                assert!(written(rt).iter().any(|l| l.trim() == "5"), "{file}: {:?}", written(rt));
            });
        }
    }

    /// Its process may end in the middle: the next steps have theirs.
    #[test]
    #[ignore = "needs Python"]
    fn python_begins_again_with_its_functions() {
        let mut rt = with("U.py", "import os\n\n@step(\"it ends\")\ndef a():\n  os._exit(3)\n\n@step(\"it goes on\")\ndef b():\n  Log.Message(\"here\")\n");
        rt.project.features = vec![("F".into(), Ok(Rc::new(Feature::read("Feature: F\n  Scenario: S\n    Given it ends\n    Then it goes on").unwrap())))];
        run(&rt, "F", None).unwrap();
        let all = written(&rt);
        assert!(all.iter().any(|l| l.contains("the process of Python has ended")) && all.last().unwrap().ends_with("here"), "{all:?}");
    }

    /// An error can end the test: what comes after a scenario runs all the same, and nothing else does.
    #[test]
    fn a_scenario_stops_at_its_first_error() {
        let (file, code, _) = units()[2];
        let rt = with(file, code);
        rt.log.stops.set(true);
        assert!(matches!(run(&rt, "F", None), Err(Flow::Stop { .. })));
        let all = written(&rt);
        assert!(all.iter().any(|l| l.contains("nobody knows")) && !all.iter().any(|l| l.contains("it fails") || l.contains("Many")) && all[all.len() - 2..] == ["  -S", "-F @top"], "{all:?}");
    }

    /// Measured in TestComplete 15.86: with «Stop current item», an example that fails only stops itself, and a scenario, all.
    #[test]
    fn an_example_only_stops_itself() {
        let code = "Step('ok {arg}', function (n) { Log.Message(n); });\nStep('it fails', function () { Log.Error('x'); });";
        let feature = "Feature: F\n  Scenario Outline: Out\n    Given ok <n>\n    When it fails\n    Then ok 9\n    Examples:\n      | n |\n      | 3 |\n      | 4 |\n  Scenario: Lost\n    Given ok 5\n    When it fails\n    Then ok 9\n  Scenario: Last\n    Given ok 7\n";
        let said = |only_test: bool, whole: bool| {
            let mut rt = with("U.js", code);
            rt.project.features = vec![("F".into(), Ok(Rc::new(Feature::read(feature).unwrap())))];
            rt.project.stops_outlines = whole;
            rt.only_test.set(only_test);
            rt.log.stops.set(true);
            assert!(matches!(run(&rt, "F", None), Err(Flow::Stop { all: false })));
            let out = rt.log.results.borrow().last().unwrap().entries.iter().filter(|e| e.level == Level::Message).map(|e| e.text.clone()).collect::<String>();
            out
        };
        assert_eq!([said(true, false), said(true, true), said(false, false)], ["345", "3", "3"]);
    }

    /// Measured in TestComplete 15.86: in the summary each scenario is a test, or each example when the project says so, and the entry of the plan is not.
    #[test]
    fn the_summary_counts_the_scenarios() {
        let code = "Step('ok {arg}', function (n) { if (n == 4) Log.Error('x'); });\nfunction f() { Log.Error('own'); aqTestCase.Begin('c1'); Log.Warning('w'); aqTestCase.End(); Features.Item(0).Scenarios.Item(1).Run(); aqTestCase.Begin('c2'); aqTestCase.Begin('c3'); }";
        let feature = "@t\nFeature: F\n  Scenario: One\n    Given ok 1\n  Scenario Outline: Out\n    Given ok <n>\n    Examples:\n      | n |\n      | 3 |\n      | 4 |\n";
        for (each, names) in [(false, "One;Out!x;"), (true, "One;Out [n: 3];Out [n: 4]!x;")] {
            let mut rt = with("U.js", code);
            rt.project.features = vec![("F".into(), Ok(Rc::new(Feature::read(feature).unwrap())))];
            rt.project.examples_are_tests = each;
            let counted = |rt: &Runtime| crate::report::counted(&rt.log.results.borrow()[1..]).iter().map(|c| format!("{}{};", c.name, c.errors.iter().map(|e| format!("!{}", e.0.split(" [U").next().unwrap())).collect::<String>())).collect::<String>();
            rt.log.start("p", "Group / Plan");
            rt.begin_test("Plan", false).unwrap();
            run(&rt, "F", None).unwrap();
            rt.end_test();
            assert_eq!(counted(&rt), names);
            assert_eq!(written(&rt).iter().any(|l| l == "Out"), !each);
            // From a script, that has its own errors and says which ones have failed. One does not go inside of another one.
            rt.log.results.borrow_mut().truncate(1);
            rt.log.start("p", "f");
            rt.begin_test("f", true).unwrap();
            let done = rt.call(&rt.find_routine(Some("U"), "f").unwrap(), vec![]);
            assert!(matches!(done, Err(Flow::Error(e)) if e.contains("nested test case")));
            rt.end_test();
            let child = if each { "Out [n: 4]" } else { "Out" };
            assert_eq!(counted(&rt), format!("c1;{}c2;f!own!The child test {child} failed;", names.trim_start_matches("One;")));
            // An entry that is not a test does not count, and what has no list is itself.
            rt.log.results.borrow_mut().truncate(1);
            rt.log.start("p", "Group / Alone");
            assert_eq!(counted(&rt), "Alone;");
            rt.begin_test("Alone", false).unwrap();
            rt.end_test();
            assert_eq!(counted(&rt), "");
            // By its tags, each one.
            rt.log.results.borrow_mut().truncate(1);
            rt.log.start("p", "tags");
            rt.begin_test("tags", false).unwrap();
            crate::keyword::tagged_entry(&rt, "@t").unwrap();
            rt.end_test();
            assert_eq!(counted(&rt), names);
        }
    }

    #[test]
    fn what_is_wrong_in_the_functions_is_said() {
        let rt = with("U.sj", "Given('a base', function () { });\nGiven('a base', function () { });\nWhen('a (', function () { });");
        run(&rt, "F", Some("First")).unwrap();
        let all = written(&rt);
        assert!(all[0] == "Incorrect syntax in a step definition expression." || all[1] == "Incorrect syntax in a step definition expression.", "{all:?}");
        assert!(all.iter().any(|l| l == "Duplicate step definition: 'Given a base'."), "{all:?}");
        // One that is not in a routine says only its unit.
        let rt = with("U.js", "function first() {\n  return 1;\n}\nGiven('a base', function () {\n  lost();\n});");
        run(&rt, "F", Some("First")).unwrap();
        let results = rt.log.results.borrow();
        assert!(results[0].entries.iter().any(|e| e.level == Level::Error && e.text.ends_with("[U.:5]")), "{:?}", results[0].entries.iter().map(|e| &e.text).collect::<Vec<_>>());
    }
}
