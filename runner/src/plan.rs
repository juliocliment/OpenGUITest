//! What a script can ask of the plan that is running: `Project.TestItems` and `ProjectSuite.TestItems`.

use crate::host::arg;
use crate::project::TestItem;
use crate::runtime::Runtime;
use crate::settings::OnError;
use crate::value::{Object, Res, Value, fail};

/// Where the test in progress is: its place in the plan, and which of its times it is, from 1, for each level of that place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub path: Vec<usize>,
    pub times: Vec<i64>,
}

/// The place of a test in the plan.
pub fn place(items: &[TestItem], of: &TestItem) -> Option<Vec<usize>> {
    items.iter().enumerate().find_map(|(i, t)| if std::ptr::eq(t, of) { Some(vec![i]) } else { place(&t.children, of).map(|p| [vec![i], p].concat()) })
}

/// The names of what is in a path of the plan, as the log of TestComplete says them: what is repeated has which of its times it is. Nothing when it all runs once.
pub fn turn(items: &[TestItem], path: &[usize], times: &[i64]) -> String {
    let all: Vec<&TestItem> = (1..=path.len()).filter_map(|n| at(items, &path[..n])).collect();
    if all.iter().all(|i| i.count <= 1) {
        return String::new();
    }
    all.iter().zip(times).map(|(i, n)| if i.count > 1 { format!("{} < Iteration {n} >", i.name) } else { i.name.clone() }).collect::<Vec<_>>().join(" / ")
}

fn at<'a>(items: &'a [TestItem], path: &[usize]) -> Option<&'a TestItem> {
    let (first, rest) = path.split_first()?;
    let item = items.get(*first)?;
    if rest.is_empty() { Some(item) } else { at(&item.children, rest) }
}

fn index(a: &[Value], count: usize, what: &str) -> Res<usize> {
    let n = arg(a, 0).to_int()?;
    usize::try_from(n).ok().filter(|n| *n < count).map_or_else(|| fail(format!("there is no {what} {n}: there are {count}, from 0")), Ok)
}

pub struct Items;

impl Object for Items {
    fn describe(&self) -> String {
        "Project.TestItems".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let all = &rt.project.items;
        match name.to_ascii_lowercase().as_str() {
            "itemcount" => Ok(Value::Int(all.len() as i64)),
            "testitem" => Ok(Value::obj(Item(vec![index(a, all.len(), "test item")?]))),
            "current" => Ok(rt.now.borrow().as_ref().map_or(Value::Null, |n| Value::obj(Item(n.path.clone())))),
            _ => fail(format!("{} has no '{name}'", self.describe())),
        }
    }
}

/// `Project.Logs`: in a run that nobody watches it has none, also in TestComplete.
pub struct Logs;

impl Object for Logs {
    fn describe(&self) -> String {
        "Project.Logs".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "logitemscount" => Ok(Value::Int(0)),
            "logitem" => fail("there are no logs"),
            _ => fail(format!("{} has no '{name}'", self.describe())),
        }
    }
}

struct Item(Vec<usize>);

impl Object for Item {
    fn describe(&self) -> String {
        "Project.TestItems.TestItem".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let Some(item) = at(&rt.project.items, &self.0) else { return fail("that test item is no longer there") };
        Ok(match name.to_ascii_lowercase().as_str() {
            "name" => Value::str(&item.name),
            "description" => Value::str(&item.description),
            "enabled" => Value::Bool(item.enabled),
            "count" => Value::Int(item.count.into()),
            "timeout" => Value::Int(item.timeout as i64),
            "itemcount" => Value::Int(item.children.len() as i64),
            "testitem" => Value::obj(Item([&self.0[..], &[index(a, item.children.len(), "test item")?]].concat())),
            "parent" => match &self.0[..self.0.len() - 1] {
                [] => Value::Null,
                above => Value::obj(Item(above.into())),
            },
            // A group that contains the one in progress is running too.
            "iteration" => Value::Int(rt.now.borrow().as_ref().filter(|n| n.path.starts_with(&self.0)).and_then(|n| n.times.get(self.0.len() - 1).copied()).unwrap_or(0)),
            "stoponerror" => Value::Int(match item.on_error {
                Some(OnError::Continue) => 0,
                Some(OnError::Project | OnError::Suite) => 1,
                Some(OnError::Test) => 2,
                None => 3,
            }),
            "stoponexception" => Value::Int(item.on_exception.into()),
            "elementtoberun" if item.moniker.is_empty() => Value::Null,
            "elementtoberun" => Value::obj(Element(self.0.clone())),
            _ => return fail(format!("{} has no '{name}'", self.describe())),
        })
    }
}

/// What an item runs, with its parameters.
struct Element(Vec<usize>);

impl Object for Element {
    fn describe(&self) -> String {
        "Project.TestItems.TestItem.ElementToBeRun".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let Some(item) = at(&rt.project.items, &self.0) else { return fail("that test item is no longer there") };
        let one = || -> Res<&(String, crate::project::Arg)> { Ok(&item.params[index(a, item.params.len(), "parameter")?]) };
        Ok(match name.to_ascii_lowercase().as_str() {
            "caption" => Value::str(rt.project.source(&item.moniker).label),
            "paramcount" => Value::Int(item.params.len() as i64),
            "paramname" => Value::str(&one()?.0),
            // Its documentation says that it is always 3; it is not.
            "paramtype" => one().map(|_| Value::Int(0))?,
            "paramvalue" => crate::keyword::from_plan(rt, &one()?.1),
            _ => return fail(format!("{} has no '{name}'", self.describe())),
        })
    }
}

pub struct Projects;

impl Object for Projects {
    fn describe(&self) -> String {
        "ProjectSuite.TestItems".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let all = &rt.suite.plan;
        match name.to_ascii_lowercase().as_str() {
            "itemcount" => Ok(Value::Int(all.len() as i64)),
            "testitem" => Ok(Value::obj(ProjectItem(index(a, all.len(), "project")?))),
            "current" => {
                let own = rt.project.dir.join(format!("{}.mds", rt.project.name)).to_string_lossy().to_lowercase();
                let now = rt.now.borrow().as_ref().and_then(|_| all.iter().position(|e| e.project.to_string_lossy().to_lowercase() == own));
                Ok(now.map_or(Value::Null, |i| Value::obj(ProjectItem(i))))
            }
            _ => fail(format!("{} has no '{name}'", self.describe())),
        }
    }
}

struct ProjectItem(usize);

impl Object for ProjectItem {
    fn describe(&self) -> String {
        "ProjectSuite.TestItems.TestItem".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let Some(e) = rt.suite.plan.get(self.0) else { return fail("that project is no longer there") };
        Ok(match name.to_ascii_lowercase().as_str() {
            "projectname" => Value::str(e.project.file_stem().unwrap_or_default().to_string_lossy()),
            "description" => Value::str(&e.description),
            "projectlocation" => Value::str(e.project.to_string_lossy()),
            "enabled" => Value::Bool(e.enabled),
            "stoponerror" => Value::Bool(e.stops),
            "timeout" => Value::Int(e.timeout as i64),
            _ => return fail(format!("{} has no '{name}'", self.describe())),
        })
    }
}
