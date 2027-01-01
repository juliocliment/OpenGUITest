//! Static check: reads everything a suite uses and lists what this runner would not know how to do.

use crate::project::{Arg, Cond, KeywordTest, Kind, Named, Op, Project, Target};
use crate::syntax::{Expr, Literal, Routine, Stmt};
use crate::value::Value;
use crate::{host, projects_of};
use openguitest_formats::{gherkin, keys};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

#[derive(Default)]
struct Findings {
    problems: BTreeMap<String, usize>,
    /// It works, but not as it seems.
    warnings: BTreeMap<String, usize>,
    later: BTreeMap<String, usize>,
    unmapped: BTreeMap<String, usize>,
    aliases: usize,
}

struct Checker<'a> {
    p: &'a Project,
    out: &'a mut Findings,
    names: HashSet<String>,
    /// Test or routine that is being read.
    place: String,
}

pub fn run(files: &[PathBuf]) -> Result<bool, String> {
    let (all, read) = look(files)?;
    println!("{read}");
    let show = |title: &str, map: &BTreeMap<String, usize>| {
        println!("\n{title}: {}", map.len());
        let mut v: Vec<_> = map.iter().collect();
        v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        for (k, n) in v {
            println!("  {n:5}  {k}");
        }
    };
    show("Not implemented", &all.later);
    show("Not mapped: looked for by their name", &all.unmapped);
    show("Warnings", &all.warnings);
    show("Problems", &all.problems);
    Ok(all.problems.is_empty())
}

/// The problems and the warnings.
#[cfg(test)]
pub fn findings(files: &[PathBuf]) -> Result<(Vec<String>, Vec<String>), String> {
    look(files).map(|(all, _)| (all.problems.into_keys().collect(), all.warnings.into_keys().collect()))
}

/// What there is, and how much has been read.
fn look(files: &[PathBuf]) -> Result<(Findings, String), String> {
    let (mut all, mut seen) = (Findings::default(), HashSet::new());
    let (mut tests, mut keywords, mut routines) = (0, 0, 0);
    for f in files {
        for item in projects_of(f)? {
            if !seen.insert(item.project.clone()) {
                continue;
            }
            let p = match Project::load(&item.project) {
                Ok(p) => p,
                Err(e) => {
                    all.problems.insert(format!("{}: {e}", f.file_stem().unwrap_or_default().to_string_lossy()), 1);
                    continue;
                }
            };
            for e in &p.problems {
                *all.problems.entry(format!("could not be read: {e}")).or_default() += 1;
            }
            for (name, i) in p.runnable() {
                tests += 1;
                if let Some(Target::Tags(tag)) = p.target(&i.moniker) {
                    // One of a variable is only known when it runs.
                    let given = i.params.iter().find(|(n, _)| n.eq_ignore_ascii_case(openguitest_formats::tags::EXPRESSION)).map(|(_, a)| a);
                    let text = if tag.is_empty() { match given { Some(crate::project::Arg::Value(v)) => v.text(), _ => continue } } else { tag };
                    match openguitest_formats::tags::Wanted::read(&text) {
                        Err(e) => *all.problems.entry(format!("{}: '{name}': the expression '{text}' is wrong: {e}", p.name)).or_default() += 1,
                        Ok(w) if !p.loose.iter().any(|l| l.needs.is_none() && w.fits(&l.tags)) => *all.problems.entry(format!("{}: '{name}': no test has the tags '{text}'", p.name)).or_default() += 1,
                        Ok(_) => {}
                    }
                    continue;
                }
                let known = match p.target(&i.moniker) {
                    Some(Target::Keyword(_)) => true,
                    Some(Target::Routine(u, r)) => p.units[&u.to_lowercase()].routines.iter().any(|x| x.name.eq_ignore_ascii_case(&r)),
                    // One that cannot be read has been said above.
                    Some(Target::Scenarios(f, one)) => p.features.iter().any(|x| x.0.eq_ignore_ascii_case(&f) && x.1.as_ref().map_or(true, |x| one.as_ref().is_none_or(|n| x.scenarios.iter().filter(|s| s.name == *n).count() == 1))),
                    Some(Target::Tags(_)) | None => false,
                };
                if !known {
                    *all.problems.entry(format!("{}: '{name}' has nothing to run", p.name)).or_default() += 1;
                }
            }
            for (name, path) in &p.tables {
                if let Err(e) = crate::project::load_table(path) {
                    *all.problems.entry(format!("the table {name} could not be read: {e}")).or_default() += 1;
                }
            }
            stored_objects(&p, &item.project, &mut all);
            for (_, v) in p.keywords.values().flat_map(|k| &k.variables).chain(&p.variables) {
                if let crate::value::Value::Obj(o) = v && let Some(why) = o.as_any().downcast_ref::<crate::data::TableVariable>().and_then(|t| t.wrong()) {
                    *all.problems.entry(format!("{}: {why}", p.name)).or_default() += 1;
                }
            }
            for a in p.apps.borrow().iter().filter(|a| a.mode != openguitest_formats::apps::SIMPLE) {
                *all.later.entry(format!("opening a program as {}  [{}: TestedApps.{}]", a.mode, p.name, a.name)).or_default() += 1;
            }
            for (_, h) in &p.handlers {
                let there = match p.target(&h.moniker) {
                    Some(Target::Keyword(_)) => true,
                    Some(Target::Routine(u, r)) => p.units[&u.to_lowercase()].routines.iter().any(|x| x.name.eq_ignore_ascii_case(&r)),
                    Some(Target::Tags(_) | Target::Scenarios(..)) | None => false,
                };
                if !there {
                    *all.problems.entry(format!("{}: {}, which answers {}, is missing", p.name, h.name, h.event)).or_default() += 1;
                }
                if !openguitest_formats::events::find(&h.event).is_some_and(|e| e.told) {
                    *all.later.entry(format!("event {}  [{}]", h.event, h.name)).or_default() += 1;
                }
            }
            scenarios(&p, &mut all);
            let mut c = Checker { p: &p, out: &mut all, names: HashSet::new(), place: String::new() };
            for k in p.keywords.values() {
                keywords += 1;
                c.keyword(k);
            }
            for (key, u) in &p.units {
                // Of the other languages only their engine knows the code, but not what is of TestComplete.
                if let Some(f) = &u.foreign {
                    let name = u.routines.first().map_or(key.clone(), |r| r.unit.to_string());
                    for (line, what) in f.absent() {
                        *c.out.later.entry(format!("{what}  [{name}, line {line}]")).or_default() += 1;
                    }
                }
                for r in &u.routines {
                    routines += 1;
                    c.routine(r);
                }
            }
        }
    }
    let read = format!("{} projects, {tests} tests, {keywords} keyword tests, {routines} routines, {} references to controls", seen.len(), all.aliases);
    Ok((all, read))
}

/// The objects that are kept and cannot be read, and those that the scripts and the steps name and are not there.
fn stored_objects(p: &Project, file: &std::path::Path, all: &mut Findings) {
    use openguitest_formats::{keyword, languages, objects, script, suite, xml::Doc};
    for (name, file) in &p.objects {
        if let Err(e) = objects::open(file) {
            *all.problems.entry(format!("{}: the object {name} cannot be compared: {e}", p.name)).or_default() += 1;
        }
    }
    // Where each one is named, as it is said.
    let (mut used, mut made): (Vec<(String, String)>, Vec<Option<String>>) = Default::default();
    let read = suite::Project::load(file, true);
    for s in &read.scripts {
        let Ok(text) = openguitest_formats::xml::read_text(&s.path) else { continue };
        let named = objects::named(&s.path, &text);
        used.extend(named.used.into_iter().map(|(at, n)| (n, format!("{}, line {}", s.name, script::line_of(&text, at)))));
        made.extend(named.made);
    }
    for k in &read.keywords {
        let Ok(test) = Doc::open(&k.path).and_then(|d| keyword::KeywordTest::read(&d)) else { continue };
        test.visit(&mut |s| for f in s.fields.iter().filter(|f| matches!(f.format, keyword::Format::Code | keyword::Format::Snippet)) {
            let named = objects::named(std::path::Path::new(&format!("a.{}", languages::Language::ending(f.language))), &f.value);
            used.extend(named.used.into_iter().map(|(_, n)| (n, k.name.clone())));
            made.extend(named.made);
        });
    }
    for (name, place) in used {
        // Another one may be made while it runs, with a name that is not known here.
        if let Some(sure) = objects::is_missing(&name, p.objects.iter().map(|o| o.0.as_str()), &made) {
            *if sure { &mut all.problems } else { &mut all.warnings }.entry(format!("{}: the object {name} is missing (used by {place})", p.name)).or_default() += 1;
        }
    }
}

/// The functions of DelphiScript that the runner has. A test keeps them as those of `host::function`.
const FUNCTIONS: &[&str] = &[
    "exceptionmessage", "delay", "mkset", "inttostr", "vartostr", "vartype", "floattostr", "datetimetostr", "strtoint", "vartoint", "strtofloat",
    "strtodatetime", "strtodate", "trim", "lowercase", "uppercase", "length", "copy", "pos", "sametext", "quotedstr",
    "getenvironmentvariable", "now", "date", "inc", "dec", "random", "randomize",
    "ansilowercase", "ansiuppercase", "directoryexists", "fileexists", "abs", "trunc", "int", "frac", "sqrt", "ord", "strtointdef", "stringreplace", "encodedate", "dayofweek", "format", "formatdatetime",
    "extractfilename", "extractfilepath", "extractfiledir", "extractfiledrive", "extractfileext", "changefileext", "rfreplaceall", "rfignorecase",
    "insert", "delete", "vararrayhighbound", "vararraylowbound", "comparestr", "ansicomparetext", "ansisametext", "trimleft", "trimright", "succ", "pred", "sqr", "exp", "ln", "sin", "cos", "arctan", "pi", "isleapyear", "incmonth", "encodetime", "strtoint64", "strtocurr", "currtostr",
    "formatfloat", "floattostrf", "ffgeneral", "ffexponent", "fffixed", "ffnumber", "ffcurrency", "lastdelimiter", "includetrailingbackslash", "excludetrailingbackslash", "expandfilename",
    "chr", "comparetext", "createvariantarray", "createvariantarray2", "createvariantarray3", "datetostr", "inttohex", "round", "strtotime", "time", "timetostr", "vartobool", "vartofloat",
];

/// The steps of the scenarios that no function answers, or that several do. As in Studio, those of a feature that the plan does not run are only a warning.
fn scenarios(p: &Project, all: &mut Findings) {
    let functions: Vec<_> = p.unit_names.iter().filter_map(|n| p.units.get(&n.to_lowercase())?.foreign.as_ref().map(|f| (n, f)))
        .flat_map(|(n, f)| gherkin::written(f.language, &f.text).into_iter().map(|w| (n.clone(), w))).collect();
    // The text of one that is made while it runs cannot be read here: it may be the one that is missing.
    let unread = functions.iter().any(|(_, w)| matches!(w.what, gherkin::Answers::Step(_)) && w.text.is_empty());
    let planned: HashSet<String> = p.runnable().iter().filter_map(|(_, i)| if let Some(Target::Scenarios(f, _)) = p.target(&i.moniker) { Some(f.to_lowercase()) } else { None }).collect();
    let ready = gherkin::Functions::new(&functions);
    for (name, read) in &p.features {
        let Ok(feature) = read else { continue };
        for left in ready.unanswered(feature) {
            let how = match left.functions {
                0 if unread => "no function whose text can be read answers".into(),
                0 => "no function answers".into(),
                n => format!("{n} functions answer"),
            };
            let sure = planned.contains(&name.to_lowercase()) && (left.functions > 0 || !unread);
            let to = if sure { &mut all.problems } else { &mut all.warnings };
            *to.entry(format!("{}: {name}, line {}: {how} '{}'", p.name, left.step.line, left.step.written())).or_default() += 1;
        }
    }
}

impl Checker<'_> {
    fn problem(&mut self, text: String) {
        *self.out.problems.entry(text).or_default() += 1;
    }

    fn keys(&mut self, text: &str, place: &str) {
        for w in keys::typed(text).1 {
            *self.out.warnings.entry(format!("{w} [{place}]")).or_default() += 1;
        }
    }

    fn keyword(&mut self, k: &KeywordTest) {
        self.names.clear();
        self.place = k.name.clone();
        for (n, v) in &k.variables {
            if let Value::Obj(o) = v && o.as_any().downcast_ref::<crate::data::DataVariable>().is_some_and(|d| !d.known()) {
                *self.out.later.entry(format!("variable {n}, with data that are not of a CSV file  [{}]", k.name)).or_default() += 1;
            }
        }
        let vars: HashSet<String> = k.params.iter().chain(&k.variables).map(|(n, _)| n.to_lowercase()).collect();
        self.ops(&k.ops, &k.name, &vars);
    }

    fn ops(&mut self, ops: &[Op], test: &str, vars: &HashSet<String>) {
        for op in ops {
            let mut args: Vec<&Named> = Vec::new();
            match &op.kind {
                Kind::Action { object, args: a, method, .. } => {
                    self.expr(object);
                    if method.eq_ignore_ascii_case("Keys") {
                        a.iter().for_each(|a| if let Arg::Value(Value::Str(t)) = &a.arg { self.keys(t, test) });
                    }
                    args.extend(a);
                }
                Kind::Script { unit, routine, args: a } => {
                    match self.p.units.get(&unit.to_lowercase()).map(|u| u.routines.iter().find(|r| r.name.eq_ignore_ascii_case(routine))) {
                        None => self.problem(format!("{}: the unit {unit} is missing (used by {test})", self.p.name)),
                        Some(None) => self.problem(format!("{unit}.{routine} does not exist (used by {test})")),
                        Some(Some(r)) if a.len() > r.params.len() => self.problem(format!("{unit}.{routine}: too many parameters in {test}")),
                        _ => {}
                    }
                    args.extend(a);
                }
                Kind::Keyword { test: called, args: a } => {
                    if !self.p.keywords.contains_key(&called.to_lowercase()) {
                        self.problem(format!("{}: the test {called} is missing (used by {test})", self.p.name));
                    }
                    args.extend(a);
                }
                Kind::Unknown(what) => self.problem(format!("{what}: it is not run, and it is an error of the test (used by {test})")),
                Kind::If(c) | Kind::While(c) => self.cond(c, test, vars),
                Kind::IfObject(o, _) => self.expr(o),
                Kind::Code(code) => self.stmts(code),
                Kind::Process { name, method, args: a, .. } => {
                    if !crate::app::OF_PROCESS.contains(&method.to_ascii_lowercase().as_str()) {
                        *self.out.later.entry(format!("Process Action {method}, on {name}  [{test}]")).or_default() += 1;
                    }
                    args.extend(a);
                }
                Kind::Image { set, item, args: a, .. } => {
                    if !self.p.images.get(&set.to_lowercase()).is_some_and(|s| s.iter().any(|i| i.name.eq_ignore_ascii_case(item))) {
                        self.problem(format!("{}: the image {set}.{item} is missing (used by {test})", self.p.name));
                    }
                    args.extend(a);
                }
                Kind::Ocr { object, action, args: a } => {
                    self.expr(object);
                    if !crate::ocr::ACTIONS.contains(&action.to_ascii_lowercase().as_str()) {
                        *self.out.later.entry(format!("OCR Action {action}  [{test}]")).or_default() += 1;
                    }
                    args.extend(a);
                }
                Kind::CheckOcr(a) => args.extend(a),
                Kind::For { from, to, step, .. } => [from, to, step].iter().for_each(|a| self.arg(a, test, vars)),
                Kind::SetVariable { value, .. } => self.arg(value, test, vars),
                Kind::DataLoop { rows, .. } => self.arg(rows, test, vars),
                Kind::CheckProperty(a) | Kind::CompareProperty(a) | Kind::Message(_, a) | Kind::Tagged(_, a) | Kind::PushFolder(a) | Kind::Delay(a)
                | Kind::Stop(a) | Kind::Return(a) => args.extend(a),
                Kind::CheckTable(t) if !self.p.tables.contains_key(&t.to_lowercase()) => self.problem(format!("{}: the table {t} is missing (used by {test})", self.p.name)),
                Kind::CheckPicture(t, a) | Kind::CheckFile(t, a) => {
                    match self.p.pictures.get(&t.to_lowercase()) {
                        None => self.problem(format!("{}: the picture or file {t} is missing (used by {test})", self.p.name)),
                        Some(f) if !f.is_file() => self.problem(format!("{}: {t} is in the list, but its file is missing, {} (used by {test})", self.p.name, f.display())),
                        _ => {}
                    }
                    args.extend(a);
                }
                Kind::GroupTime(a) | Kind::Screenshot(a) | Kind::Indicator(Some(a)) => args.extend(a),
                Kind::FindObject { object, args: a, .. } => {
                    self.expr(object);
                    args.extend(a);
                }
                Kind::Plain(what, a) => {
                    if let openguitest_formats::keyword::Kind::CheckExcel(t) | openguitest_formats::keyword::Kind::CheckPdf(t) = what && !self.p.pictures.get(&t.to_lowercase()).is_some_and(|f| f.is_file()) {
                        self.problem(format!("{}: the file {t} is missing (used by {test})", self.p.name));
                    }
                    args.extend(a);
                }
                Kind::CheckXml(t, a) => {
                    match self.p.xmls.get(&t.to_lowercase()) {
                        None => self.problem(format!("{}: the XML document {t} is missing (used by {test})", self.p.name)),
                        Some(f) if !f.is_file() || !openguitest_formats::xmls::document(f).is_file() => self.problem(format!("{}: {t} is in the list, but its file is missing, {} (used by {test})", self.p.name, f.display())),
                        _ => {}
                    }
                    args.extend(a);
                }
                Kind::CheckDb(t) => match self.p.databases.get(&t.to_lowercase()) {
                    None => self.problem(format!("{}: the rows of a database {t} are missing (used by {test})", self.p.name)),
                    Some(f) => if let Err(e) = openguitest_formats::dbtable::DbTable::open(f) {
                        self.problem(format!("{}: {t}: {e} (used by {test})", self.p.name));
                    },
                },
                Kind::RunApp(a, _) if !self.p.apps.borrow().iter().any(|x| x.name.eq_ignore_ascii_case(a)) => self.problem(format!("{}: the application {a} is missing (used by {test})", self.p.name)),
                _ => {}
            }
            for a in args {
                self.arg(&a.arg, test, vars);
            }
            self.ops(&op.children, test, vars);
        }
    }

    fn cond(&mut self, c: &Cond, test: &str, vars: &HashSet<String>) {
        match c {
            Cond::Compare(_, l, r) => {
                self.arg(l, test, vars);
                self.arg(r, test, vars);
            }
            Cond::Group { items, .. } => items.iter().for_each(|i| self.cond(i, test, vars)),
        }
    }

    fn arg(&mut self, a: &Arg, test: &str, vars: &HashSet<String>) {
        match a {
            Arg::Expr(e) => self.expr(e),
            Arg::Column(of, _) => self.arg(of, test, vars),
            Arg::Parameter(n) if !vars.contains(&n.to_lowercase()) => self.problem(format!("{test}: the parameter {n} does not exist")),
            _ => {}
        }
    }

    fn routine(&mut self, r: &Routine) {
        self.place = format!("{}.{}", r.unit, r.name);
        self.names = r.params.iter().map(|p| p.name.to_lowercase()).chain(r.locals.iter().map(|l| l.name.to_lowercase())).collect();
        self.names.extend(["result".into(), r.name.to_lowercase()]);
        let unit = &self.p.units[&r.unit.to_lowercase()];
        let used = unit.uses.iter().filter_map(|u| self.p.units.get(&u.to_lowercase()));
        for u in std::iter::once(unit).chain(used) {
            self.names.extend(u.globals.iter().map(|g| g.name.to_lowercase()));
            self.names.extend(u.routines.iter().map(|x| x.name.to_lowercase()));
        }
        assigned(&r.body, &mut self.names);
        let before = self.out.problems.clone();
        self.stmts(&r.body);
        // Says where each new problem is.
        let new: Vec<_> = self.out.problems.keys().filter(|k| !before.contains_key(*k)).cloned().collect();
        for k in new {
            let n = self.out.problems.remove(&k).unwrap();
            *self.out.problems.entry(format!("{k} [{}.{}]", r.unit, r.name)).or_default() += n;
        }
    }

    fn stmts(&mut self, list: &[Stmt]) {
        list.iter().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Expr(e, _) | Stmt::Raise(Some(e)) => self.expr(e),
            Stmt::Assign(a, b, _) => {
                self.expr(a);
                self.expr(b);
            }
            Stmt::At(_, s) => self.stmts(std::slice::from_ref(s)),
            Stmt::Block(b) => self.stmts(b),
            Stmt::If(c, y, n) => {
                self.expr(c);
                self.stmt(y);
                n.iter().for_each(|n| self.stmt(n));
            }
            Stmt::While(c, b) => {
                self.expr(c);
                self.stmt(b);
            }
            Stmt::Repeat(b, c) => {
                self.stmts(b);
                self.expr(c);
            }
            Stmt::For { from, to, body, .. } => {
                self.expr(from);
                self.expr(to);
                self.stmt(body);
            }
            Stmt::Case(v, arms, other) => {
                self.expr(v);
                arms.iter().for_each(|(_, b)| self.stmt(b));
                other.iter().for_each(|o| self.stmts(o));
            }
            Stmt::TryExcept(a, b) | Stmt::TryFinally(a, b) => {
                self.stmts(a);
                self.stmts(b);
            }
            Stmt::With(e, b) => {
                self.expr(e);
                // Every "with" of the suites is over a query.
                let extra = ["open", "eof", "next", "close", "fieldbyname", "first", "isempty"];
                let added: Vec<_> = extra.iter().filter(|n| self.names.insert(n.to_string())).collect();
                self.stmt(b);
                added.iter().for_each(|n| {
                    self.names.remove(**n);
                });
            }
            _ => {}
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Lit(_) | Expr::Foreign { .. } => {}
            Expr::Name(n) => self.name(n),
            Expr::Member(o, member) => {
                // Only of those whose members are all known.
                if let Expr::Name(object) = &**o && (crate::aq::has(object, member) == Some(false) || openguitest_formats::members::LACKING.iter().any(|l| l.0.eq_ignore_ascii_case(object) && l.1.eq_ignore_ascii_case(member))) {
                    *self.out.later.entry(format!("{object}.{member}  [{}]", self.place)).or_default() += 1;
                }
                if ["next", "value"].contains(&member.to_ascii_lowercase().as_str()) && self.is_table(o) {
                    *self.out.warnings.entry(format!("a variable of the type Table has no {member} in TestComplete  [{}]", self.place)).or_default() += 1;
                }
                if self.alias(e).is_none() {
                    self.expr(o);
                }
            }
            Expr::Call(c, args) => {
                self.expr(c);
                if matches!(&**c, Expr::Member(_, n) if n.eq_ignore_ascii_case("Keys")) {
                    let place = self.place.clone();
                    args.iter().for_each(|a| self.literals(a, &place));
                }
                args.iter().for_each(|a| self.expr(a));
            }
            Expr::Set(l) => l.iter().for_each(|a| self.expr(a)),
            Expr::Unary(_, a) => self.expr(a),
            Expr::Binary(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
        }
    }

    /// Whether it is a variable of the type `Table`, of the project or of a test: `KeywordTests.T.Variables.V`.
    fn is_table(&self, e: &Expr) -> bool {
        let Expr::Member(all, name) = e else { return false };
        let Expr::Member(of, what) = &**all else { return false };
        let declared = match &**of {
            _ if !what.eq_ignore_ascii_case("variables") => None,
            Expr::Name(n) if n.eq_ignore_ascii_case("project") => Some(&self.p.variables),
            Expr::Member(k, test) if matches!(&**k, Expr::Name(n) if n.eq_ignore_ascii_case("keywordtests")) => self.p.keywords.get(&test.to_lowercase()).map(|t| &t.variables),
            _ => None,
        };
        declared.and_then(|d| d.iter().find(|v| v.0.eq_ignore_ascii_case(name))).is_some_and(|v| matches!(&v.1, Value::Obj(o) if o.as_any().is::<crate::data::TableVariable>()))
    }

    /// Texts that are joined to be typed.
    fn literals(&mut self, e: &Expr, place: &str) {
        match e {
            Expr::Lit(Literal::Str(t)) => self.keys(t, place),
            Expr::Binary(_, a, b) => [a, b].iter().for_each(|x| self.literals(x, place)),
            _ => {}
        }
    }

    fn name(&mut self, n: &str) {
        let key = n.to_lowercase();
        let known = self.names.contains(&key) || FUNCTIONS.contains(&key.as_str()) || host::GLOBALS.contains(&key.as_str())
            || host::constant(&key).is_some() || self.p.units.contains_key(&key)
            || self.names.is_empty() && self.p.units.values().any(|u| {
                u.routines.iter().any(|r| r.name.eq_ignore_ascii_case(n)) || u.globals.iter().any(|g| g.name.eq_ignore_ascii_case(n))
            });
        if !known {
            self.problem(format!("'{n}' does not exist"));
        }
    }

    /// Path of a mapped object. Reports the first name missing from the map when it looks like a
    /// control and not like a property.
    fn alias(&mut self, e: &Expr) -> Option<()> {
        let mut path = Vec::new();
        let mut at = e;
        while let Expr::Member(o, n) = at {
            path.push(n.as_str());
            at = o;
        }
        if !matches!(at, Expr::Name(n) if n.eq_ignore_ascii_case("aliases")) {
            return None;
        }
        path.reverse();
        self.out.aliases += 1;
        let mut node = None;
        for (i, n) in path.iter().enumerate() {
            match self.p.map.child(node, n) {
                Some(c) => node = Some(c),
                None => {
                    let of_process = ["vclobject", "window", "find", "findchild", "close", "terminate", "exists", "waitproperty"];
                    if i == 1 && of_process.contains(&n.to_ascii_lowercase().as_str()) {
                        break;
                    }
                    if i == 1 && n.to_ascii_lowercase().starts_with("form") {
                        *self.out.unmapped.entry(n.to_string()).or_default() += 1;
                        break;
                    }
                    // The last name, or what follows a control, may be one of its members.
                    if node.is_none() || i < 2 {
                        self.problem(format!("{}: Aliases.{} is not in the map", self.p.name, path[..=i].join(".")));
                    }
                    break;
                }
            }
        }
        Some(())
    }
}

/// Names created by assigning them, which DelphiScript code here sometimes does without declaring.
fn assigned(list: &[Stmt], out: &mut HashSet<String>) {
    for s in list {
        match s {
            Stmt::Assign(Expr::Name(n), ..) => {
                out.insert(n.to_lowercase());
            }
            Stmt::At(_, s) => assigned(std::slice::from_ref(s), out),
            Stmt::Block(b) | Stmt::Repeat(b, _) => assigned(b, out),
            Stmt::If(_, y, n) => {
                assigned(std::slice::from_ref(y), out);
                n.iter().for_each(|n| assigned(std::slice::from_ref(n), out));
            }
            Stmt::While(_, b) | Stmt::With(_, b) => assigned(std::slice::from_ref(b), out),
            Stmt::For { var, body, .. } => {
                out.insert(var.to_lowercase());
                assigned(std::slice::from_ref(body), out);
            }
            Stmt::TryExcept(a, b) | Stmt::TryFinally(a, b) => {
                assigned(a, out);
                assigned(b, out);
            }
            Stmt::Case(_, arms, other) => {
                arms.iter().for_each(|(_, b)| assigned(std::slice::from_ref(b), out));
                other.iter().for_each(|o| assigned(o, out));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    /// `Next` and `Value` are only of those that take their rows from somewhere else.
    #[test]
    fn what_a_table_lacks_in_testcomplete_is_said() {
        use openguitest_formats::syntax::parse_expression;
        let mut rt = crate::tests::runtime_of(&[]);
        let table = crate::value::Value::obj(crate::data::TableVariable::default());
        rt.project.variables = vec![("Rows".into(), table), ("Other".into(), crate::value::Value::Int(1))];
        let mut out = super::Findings::default();
        let mut c = super::Checker { p: &rt.project, out: &mut out, names: Default::default(), place: "T".into() };
        for code in ["Project.Variables.Rows.Value('A')", "Project.Variables.Rows.Item('A', 0)", "Project.Variables.Other.Next", "Project.Variables.None.Next"] {
            c.expr(&parse_expression(code).unwrap());
        }
        assert_eq!(out.warnings.into_keys().collect::<Vec<_>>(), ["a variable of the type Table has no Value in TestComplete  [T]"]);
    }

    /// A script that is right must not be said to be wrong because a function was added only to what runs it.
    #[test]
    fn it_knows_the_functions_that_the_runner_has() {
        let code = include_str!("host.rs").replace("\r\n", "\n");
        let from = code.find("pub fn function(").unwrap();
        let body = &code[from..from + code[from..].find("\n}\n").unwrap()];
        let arms = body.lines().filter(|l| l.starts_with("        \"") && l.contains("=>")).map(|l| l.split("=>").next().unwrap().split(" if ").next().unwrap());
        let names: Vec<&str> = arms.flat_map(|a| a.split('|')).map(|n| n.trim().trim_matches('"')).collect();
        let lacking: Vec<&&str> = names.iter().filter(|n| !super::FUNCTIONS.contains(n)).collect();
        assert!(names.len() > 60 && lacking.is_empty(), "{lacking:?}");
    }
}
