//! The logs that TestComplete leaves in the `Log` folder of a suite, seen as those of the runner.
//!
//! Each run is a folder: `Description.tcLog` says when and which one, `RootLogData.dat` has the tree of what ran, and there is
//! a file for each test, with its messages. All of them are `Node` with `Prp`.

use crate::log::Past;
use crate::trace::{Line, Mark, Moment, TestResult};
use roxmltree::{Document, Node};
use std::collections::HashMap;
use std::path::Path;
use std::time::SystemTime;

/// File that says what a run was.
pub const RESULTS: &str = "Description.tcLog";

/// Text of a file, without the description of its form, that is always the same.
fn text(file: &Path) -> Option<String> {
    let all = String::from_utf8_lossy(&std::fs::read(file).ok()?).into_owned();
    let all = all.trim_start_matches('\u{feff}');
    Some(match (all.find("<!DOCTYPE"), all.find("]>")) {
        (Some(from), Some(to)) if from < to => format!("{}{}", &all[..from], &all[to + 2..]),
        _ => all.into(),
    })
}

fn value<'a>(n: Node<'a, '_>, name: &str) -> &'a str {
    n.children().find(|p| p.has_tag_name("Prp") && p.attribute("name") == Some(name)).and_then(|p| p.attribute("value")).unwrap_or("")
}

fn inside<'a, 'b>(n: Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name("Node") && c.attribute("name") == Some(name))
}

fn numbered<'a, 'b>(n: Node<'a, 'b>, prefix: &'static str) -> impl Iterator<Item = Node<'a, 'b>> {
    n.children().filter(move |c| c.has_tag_name("Node") && c.attribute("name").and_then(|n| n.strip_prefix(prefix)).is_some_and(|n| n.trim().parse::<u32>().is_ok()))
}

/// Days since the 30th of December of 1899, in the time of here.
fn days(text: &str) -> Option<f64> {
    text.replace(',', ".").parse().ok().filter(|d| (1.0..200_000.0).contains(d))
}

fn moment(days: f64) -> Option<Moment> {
    // To thousandths, that is what they have.
    let all = (days * 86_400_000.0).round() as i64;
    let (z, ms) = (all.div_euclid(86_400_000) - 25569 + 719_468, all.rem_euclid(86_400_000));
    // Days since the 1st of March of the year 0, in cycles of 400 years.
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let s = ms / 1000;
    let mut out = Moment::parse(&format!("{:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", yoe + era * 400 + i64::from(m <= 2), s / 3600, s / 60 % 60, s % 60))?;
    out.second += (ms % 1000) as f64 / 1000.0;
    Some(out)
}

/// Something of the tree: the suite, a project, a group or a test.
struct Item {
    name: String,
    owner: String,
    file: String,
    /// It is a project, or the suite.
    whole: bool,
    suite: bool,
    /// Of the plan: it is told as a project, but inside of one.
    group: bool,
    status: u8,
    children: Vec<String>,
}

/// Where what it runs begins. That of some scenarios has other brackets: `Name [Scenarios\File - [All Scenarios]]`.
fn told(name: &str) -> Option<usize> {
    name.find(" [Scenarios\\").or_else(|| name.rfind(" [")).filter(|_| name.ends_with(']'))
}

/// `Name [KeywordTests - File]`: what it is called in its project.
fn plain(name: &str) -> &str {
    told(name).map_or(name, |i| name[..i].trim_end())
}

/// `KeywordTests - File`, of the same name.
fn label(name: &str) -> &str {
    told(name).map_or("", |i| &name[i + 2..name.len() - 1])
}

fn items(folder: &Path) -> Option<(HashMap<String, Item>, Vec<String>)> {
    let text = text(&folder.join("RootLogData.dat"))?;
    let xml = Document::parse(&text).ok()?;
    let root = inside(xml.root_element(), "root")?;
    let (mut all, mut order) = (HashMap::new(), Vec::new());
    for n in numbered(root, "item ") {
        let mut children: Vec<(u32, String)> = inside(n, "children").into_iter().flat_map(|c| c.children()).filter(|p| p.has_tag_name("Prp"))
            .filter_map(|p| Some((p.attribute("name")?.strip_prefix("child ")?.parse().ok()?, p.attribute("value")?.to_string()))).collect();
        children.sort();
        let (moniker, key, test) = (value(n, "moniker").to_string(), value(n, "projectkey"), value(n, "test"));
        let item = Item {
            name: value(n, "name").into(), owner: value(n, "ownermoniker").into(), file: value(n, "filename").into(), status: value(n, "status").parse().unwrap_or(0),
            whole: test == key || key.trim_matches(['{', '}', '-', '0']).is_empty(), suite: key.trim_matches(['{', '}', '-', '0']).is_empty(), children: children.into_iter().map(|c| c.1).collect(), group: false,
        };
        order.push(moniker.clone());
        all.insert(moniker, item);
    }
    let groups: Vec<String> = all.iter().filter(|(_, i)| i.whole && !i.suite && all.get(&i.owner).is_some_and(|o| !o.suite)).map(|(m, _)| m.clone()).collect();
    groups.iter().for_each(|g| all.get_mut(g).unwrap().group = true);
    let roots = order.into_iter().filter(|m| !all.contains_key(&all[m].owner)).collect();
    Some((all, roots))
}

/// Tests that were not reached, by their project.
fn left(folder: &Path) -> Vec<(String, String)> {
    let Some(text) = text(&folder.join("Summary.dat")) else { return vec![] };
    let Ok(xml) = Document::parse(&text) else { return vec![] };
    let projects = inside(xml.root_element(), "root").and_then(|r| inside(r, "projects"));
    let mut out = Vec::new();
    for p in projects.into_iter().flat_map(|p| numbered(p, "project")) {
        let number = |n: &Node| n.attribute("name").and_then(|n| n.strip_prefix("test")?.parse::<u32>().ok());
        let mut tests: Vec<Node> = inside(p, "tests").into_iter().flat_map(|t| numbered(t, "test")).filter(|t| value(*t, "status") == "3").collect();
        tests.sort_by_key(number);
        out.extend(tests.into_iter().map(|t| (value(p, "name").to_string(), value(t, "name").to_string())));
    }
    out
}

/// What is under something of the tree, down to the tests.
fn walk<'a>(all: &'a HashMap<String, Item>, at: &str, project: Option<&'a str>, group: &str, out: &mut Vec<(Option<&'a str>, String, &'a Item)>) {
    let Some(i) = all.get(at) else { return };
    let project = if i.whole && !i.suite && !i.group { Some(i.name.as_str()) } else { project };
    if i.children.is_empty() {
        out.push((project, format!("{group}{}", plain(&i.name)), i));
    }
    let group = if i.whole && !i.group || i.children.is_empty() { String::new() } else { format!("{group}{} / ", plain(&i.name)) };
    i.children.iter().for_each(|c| walk(all, c, project, &group, out));
}

/// The name of what was opened, a suite or a project, that is next to its logs: `Suite/Log/<run>`. It is usually the one of its folder and, if not, the
/// one that the log says; but that may be the name of a test that was run alone.
fn suite_of(folder: &Path, title: &str) -> String {
    let Some(home) = folder.parent().and_then(Path::parent) else { return String::new() };
    let own = home.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let there = |name: &str| ["pjs", "mds"].iter().any(|e| home.join(format!("{name}.{e}")).is_file());
    if there(&own) {
        return own;
    }
    if !title.is_empty() && !title.contains(['\\', '/', ':']) && there(title) {
        return title.into();
    }
    // The only one that there is.
    let files: Vec<_> = std::fs::read_dir(home).into_iter().flatten().flatten().map(|e| e.path()).collect();
    ["pjs", "mds"].iter().find_map(|e| {
        let mut all = files.iter().filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)));
        all.next().filter(|_| all.next().is_none())?.file_stem().map(|n| n.to_string_lossy().into_owned())
    }).unwrap_or(own)
}

pub fn past(folder: &Path) -> Option<Past> {
    let text = text(&folder.join(RESULTS))?;
    let xml = Document::parse(&text).ok()?;
    let root = inside(xml.root_element(), "root")?;
    let (start, stop) = (days(value(root, "start time"))?, days(value(root, "stop time")).unwrap_or(0.0));
    let (all, roots) = items(folder)?;
    let mut tests = Vec::new();
    roots.iter().for_each(|r| walk(&all, r, None, "", &mut tests));
    let tests: Vec<_> = tests.into_iter().filter(|t| !t.2.whole).collect();
    let mut projects: Vec<String> = Vec::new();
    for p in tests.iter().filter_map(|t| t.0) {
        if !projects.iter().any(|x| x == p) {
            projects.push(p.into());
        }
    }
    // One of a project goes with it, and not with those of the suite.
    let first = all.get(roots.first()?)?;
    let opened = suite_of(folder, value(root, "root logdata name"));
    let project = if first.suite { None } else if first.whole { Some(first.name.clone()) } else { Some(opened.clone()) };
    let skipped = left(folder).len();
    let ended = if stop > start { crate::log::local(stop) } else { folder.join(RESULTS).metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH) };
    Some(Past {
        folder: folder.into(), suite: opened, started: moment(start), projects, ended, tests: tests.len() + skipped, failed: tests.iter().filter(|t| t.2.status == 2).count(),
        skipped, seconds: ((stop - start) * 86400.0).max(0.0), testcomplete: true, version: None, project, status: value(root, "status").parse().unwrap_or(0),
        only: if let [one] = &tests[..] && skipped == 0 { Some(one.1.clone()) } else { None },
    })
}

/// Text of a page: what comes with some checks.
fn without_tags(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let tag = &rest[i..];
        if ["</h", "</p", "</div", "</tr", "<br", "</li"].iter().any(|t| tag.starts_with(t)) {
            out.push('\n');
        }
        // An attribute may have the sign that closes the tag.
        let mut quote = None;
        let end = tag.char_indices().find(|(_, c)| match quote {
            Some(q) => { if *c == q { quote = None } false }
            None if *c == '"' || *c == '\'' => { quote = Some(*c); false }
            None => *c == '>',
        });
        rest = end.map_or("", |(e, _)| &tag[e + 1..]);
    }
    out.push_str(rest);
    let out = out.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// The connection of a query comes with its password.
fn without_password(text: &str) -> String {
    let low = text.to_ascii_lowercase();
    let mut out = String::new();
    let mut from = 0;
    while let Some(i) = low[from..].find("password=").map(|i| from + i + 9) {
        out.push_str(&text[from..i]);
        out.push('…');
        from = text[i..].find([';', '"', '\r', '\n']).map_or(text.len(), |n| i + n);
    }
    out + &text[from..]
}

/// What the runner puts before its own sentence, when the message is the one of TestComplete.
const OWN: &str = "OpenGUITest: ";

/// Messages of a test. Their owner is the folder where they are.
fn messages(folder: &Path, file: &str, start: Option<f64>) -> Vec<Line> {
    let Some(text) = Some(file).filter(|f| !f.is_empty()).and_then(|f| text(&folder.join(f))) else { return vec![] };
    let Ok(xml) = Document::parse(&text) else { return vec![] };
    let Some(root) = inside(xml.root_element(), "root") else { return vec![] };
    let number = |n: Node, name: &str| value(n, name).parse::<i64>().unwrap_or(-1);
    let mut all: Vec<(i64, Node)> = numbered(root, "message ").map(|n| (number(n, "id"), n)).collect();
    all.sort_by_key(|a| a.0);
    let owners: HashMap<i64, i64> = all.iter().map(|(i, n)| (*i, number(*n, "owner id"))).collect();
    let folders: std::collections::HashSet<i64> = owners.values().copied().collect();
    let units = inside(root, "units");
    let start = start.or_else(|| all.iter().find_map(|(_, n)| days(value(*n, "date")))).unwrap_or(0.0);
    all.iter().map(|(id, n)| {
        let level = match value(*n, "type") { "1" => "Event", "2" => "Warning", "3" => "Error", "7" => "Checkpoint", _ => "Message" };
        let more = value(*n, "remarks").replace("\r\n", "\n");
        let more = without_password(&if number(*n, "as html") != 0 && value(*n, "as html") != "" { without_tags(&more) } else { more });
        let said = value(*n, "message").replace("\r\n", "\n");
        // What it did and where, that the window of TestComplete draws on the picture.
        let seen = inside(*n, "visualizer").and_then(|v| inside(v, "current"));
        let side = |name: &str| seen.and_then(|v| value(v, name).parse::<f32>().ok());
        let mark = (|| Some(Mark { area: [side("object left")?, side("object top")?, side("object right")?, side("object bottom")?], point: side("click point x").zip(side("click point y")).filter(|p| *p != (0.0, 0.0) && p.0 >= 0.0 && p.1 >= 0.0) }))()
            .filter(|m| m.area[2] > m.area[0] && m.area[3] > m.area[1]);
        let picture = Some(value(*n, "picture")).filter(|p| !p.is_empty()).or_else(|| seen.map(|v| value(v, "image file name")).filter(|p| !p.is_empty()));
        // From the last one to the first; one that is its own owner would never end.
        let depth = std::iter::successors(owners.get(id).copied(), |o| owners.get(o).copied()).take_while(|o| *o >= 0).take(50).count();
        Line {
            seconds: days(value(*n, "date")).map_or(0.0, |d| ((d - start) * 86400.0).max(0.0)), depth, level: if folders.contains(id) { "Folder" } else { level }.into(),
            // What the runner says is there too, and tells which control it is.
            text: if let Some(own) = more.strip_prefix(OWN) { own.into() } else if more.trim().is_empty() { said } else { format!("{said}\n\n{more}") }, picture: picture.map(|p| folder.join(p)), mark, step: None, table: None, new: None, told: None,
            code: usize::try_from(number(*n, "line no")).ok().zip(units.map(|u| value(u, &format!("unit {}", number(*n, "unit id"))))).filter(|c| c.1.starts_with('{')).map(|(line, key)| (key.into(), line + 1)),
            link: Some(value(*n, "link")).filter(|l| !l.is_empty()).map(|l| { let own = folder.join(l); if own.is_file() { own.display().to_string() } else { l.into() } }),
        }
    }).collect()
}

/// When each thing began and how long it took, that its owner says; and what stopped the run.
fn times(folder: &Path, all: &HashMap<String, Item>) -> (HashMap<String, (f64, f64)>, Option<String>) {
    let (mut out, mut stopped) = (HashMap::new(), None);
    for i in all.values().filter(|i| !i.children.is_empty()) {
        let Some(text) = text(&folder.join(&i.file)) else { continue };
        let Ok(xml) = Document::parse(&text) else { continue };
        let rows = inside(xml.root_element(), "root").and_then(|r| inside(r, "log data"));
        for r in rows.into_iter().flat_map(|r| numbered(r, "row")) {
            if let (Some(start), Some(end)) = (days(value(r, "start time")), days(value(r, "end time"))) {
                out.insert(value(r, "details").to_string(), (start, (end - start) * 86400.0));
            }
            let why = value(r, "extended message");
            if !why.is_empty() {
                stopped = Some(why.to_string());
            }
        }
    }
    (out, stopped)
}

/// The tests of a run, in their order.
pub fn read(folder: &Path) -> Result<Vec<TestResult>, String> {
    let (all, roots) = items(folder).ok_or_else(|| tf!("{}: this log of TestComplete cannot be read", folder.display()))?;
    let (times, stopped) = times(folder, &all);
    let mut found = Vec::new();
    roots.iter().for_each(|r| walk(&all, r, None, "", &mut found));
    let said = text(&folder.join(RESULTS)).unwrap_or_default();
    let title = Document::parse(&said).ok().and_then(|x| Some(value(inside(x.root_element(), "root")?, "root logdata name").to_string())).unwrap_or_default();
    let suite = suite_of(folder, &title);
    let mut out: Vec<TestResult> = Vec::new();
    for (project, name, item) in found {
        let time = times.get(&item.file);
        let log = messages(folder, &item.file, time.map(|t| t.0));
        // A project where nothing ran is not a test.
        if item.whole && log.is_empty() {
            continue;
        }
        out.push(TestResult { project: project.unwrap_or(&suite).into(), name, label: label(&item.name).into(), started: time.and_then(|t| moment(t.0)), seconds: time.map_or_else(|| log.last().map_or(0.0, |l| l.seconds), |t| t.1.max(0.0)), skipped: false, log });
    }
    if let (Some(why), Some(last)) = (stopped, out.last_mut()) {
        last.log.push(Line { seconds: last.seconds, level: "Message".into(), text: why, ..Line::default() });
    }
    out.extend(left(folder).into_iter().map(|(project, name)| TestResult { project, name, label: String::new(), started: None, seconds: 0.0, skipped: true, log: vec![] }));
    Ok(out)
}

/// The list of logs of a suite, or of a project, without those of some folders. The others keep their order and are numbered again, as TestComplete has
/// them. Nothing when none is there, or the list is not understood.
pub fn without(text: &str, folders: &[String]) -> Option<String> {
    const ENTRY: &str = "<Node name=\"log idx=";
    let first = text.find(ENTRY)?;
    let (mut out, mut at, mut number) = (text[..first].to_string(), first, 0);
    while text[at..].starts_with(ENTRY) {
        // Each entry has only values inside.
        let end = at + text[at..].find("</Node>")? + "</Node>".len();
        let (entry, value) = (&text[at..end], |f: &String| format!("value=\"{}\\description.tclog\"", f.to_lowercase()));
        let low = entry.to_lowercase();
        if !folders.iter().any(|f| low.contains(&value(f))) {
            let rest = &entry[ENTRY.len()..];
            out += &format!("{ENTRY}{number:04}{}", &rest[rest.find('"')?..]);
            number += 1;
        }
        at = end;
    }
    out += &text[at..];
    (out != text).then_some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_name_of_some_scenarios_has_other_brackets() {
        assert_eq!((super::plain("Orders [Scenarios\\Orders - [All Scenarios]]"), super::label("Orders [Scenarios\\Orders - [All Scenarios]]")), ("Orders", "Scenarios\\Orders - [All Scenarios]"));
        assert_eq!((super::plain("A [b] [KeywordTests - C]"), super::label("A [b] [KeywordTests - C]")), ("A [b]", "KeywordTests - C"));
        assert_eq!((super::plain("A"), super::label("A")), ("A", ""));
    }

    #[test]
    fn a_log_is_of_the_suite_next_to_it() {
        let home = std::env::temp_dir().join(format!("openguitest-owner-{}", std::process::id())).join("folder");
        let run = home.join("Log").join("one");
        std::fs::create_dir_all(&run).unwrap();
        let put = |f: &str| std::fs::write(home.join(f), "").unwrap();
        assert_eq!(suite_of(&run, "Title"), "folder");
        put("Own.mds");
        assert_eq!((suite_of(&run, "One test"), suite_of(&run, "own")), ("Own".into(), "own".into()));
        // The suite goes before the project, and the title says which one of several.
        put("A.pjs");
        assert_eq!(suite_of(&run, "One test"), "A");
        put("B.pjs");
        assert_eq!((suite_of(&run, "B"), suite_of(&run, r"..\B")), ("B".into(), "Own".into()));
        put("folder.pjs");
        assert_eq!(suite_of(&run, "B"), "folder");
        std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_log_goes_out_of_its_list() {
        let entry = |i: usize, f: &str| format!("<Node name=\"log idx={i:04}\"><Prp name=\"key\" type=\"S\" value=\"{{K}}\"/><Prp name=\"relpath\" type=\"S\" value=\"{f}\\Description.tcLog\"/></Node>");
        let list = |all: &[&str]| format!("<Nodes><Node name=\"root\"><Node name=\"folders\"></Node><Node name=\"logs\">{}</Node><Prp name=\"version\"/></Node></Nodes>", all.iter().enumerate().map(|(i, f)| entry(i, f)).collect::<String>());
        let text = list(&["1_a", "2_b", "3_c", "4_d"]);
        assert_eq!(without(&text, &["2_B".into(), "4_d".into()]), Some(list(&["1_a", "3_c"])));
        assert_eq!(without(&text, &["1_a", "2_b", "3_c", "4_d"].map(String::from)), Some(list(&[])));
        // One is not another one that begins the same.
        assert_eq!((without(&text, &["1".into(), "a".into()]), without(&list(&[]), &["1_a".into()]), without("", &["1_a".into()])), (None, None, None));
    }

    use super::*;

    #[test]
    fn dates_of_testcomplete() {
        assert_eq!(moment(46381.6518142477).unwrap().text(), "25/12/2026 15:38:36");
        assert_eq!((moment(25569.0).unwrap().text(), moment(45351.999999).unwrap().text()), ("01/01/1970 00:00:00".into(), "29/02/2024 23:59:59".into()));
        assert!(days("0").is_none() && days("x").is_none());
    }

    #[test]
    fn pages_and_passwords() {
        assert_eq!(without_tags("<h3>Result</h3><span>It <img alt=\"a>b\" src='x'> passed:</span><br>a &amp; b"), "Result\nIt passed:\na & b");
        assert_eq!(without_password("User=a;Password=b c;Source=d; PASSWORD=e"), "User=a;Password=…;Source=d; PASSWORD=…");
        assert_eq!((plain("A [b] [KeywordTests - C]"), plain("A [b"), plain("A")), ("A [b]", "A [b", "A"));
    }

    #[test]
    fn a_run_of_testcomplete_is_read() {
        let dir = std::env::temp_dir().join(format!("openguitest-tclog-{}", std::process::id())).join("S & T").join("Log").join("1");
        std::fs::create_dir_all(&dir).unwrap();
        let prp = |list: &[(&str, &str)]| list.iter().map(|(n, v)| format!("<Prp name=\"{n}\" type=\"S\" value=\"{v}\"/>")).collect::<String>();
        let node = |name: &str, inner: String| format!("<Node name=\"{name}\">{inner}</Node>");
        let write = |file: &str, inner: String| std::fs::write(dir.join(file), format!("<?xml version=\"1.0\"?>\n<!DOCTYPE Nodes [\n<!ENTITY % A \"CDATA\">\n]>\n<Nodes version=\"1\">{}</Nodes>", node("root", inner))).unwrap();
        write("Description.tcLog", prp(&[("start time", "46381,5"), ("stop time", "46381.501")]));
        let item = |i: usize, moniker: &str, owner: &str, name: &str, test: &str, key: &str, status: &str, children: &[(&str, &str)]| node(&format!("item {i}"), prp(&[("moniker", moniker), ("ownermoniker", owner), ("filename", moniker), ("name", name), ("test", test), ("projectkey", key), ("status", status)]) + &node("children", prp(children)));
        write("RootLogData.dat", [
            item(0, "s", "", "S", "k", "{00000000-0000}", "2", &[("child 1", "p"), ("child 0", "o")]), item(1, "p", "s", "P", "p", "p", "2", &[("child 0", "g")]), item(2, "g", "p", "Group", "p", "p", "2", &[("child 0", "t")]),
            item(3, "t", "g", "Test [KeywordTests - T]", "KDT", "p", "2", &[]), item(4, "o", "s", "O", "o", "o", "0", &[("child 0", "u")]), item(5, "u", "o", "Open", "U", "o", "0", &[]),
        ].concat());
        let row = |details: &str| node("row0", prp(&[("details", details), ("start time", "46381.5001"), ("end time", "46381.5002")]));
        write("g", node("log data", row("t") + &node("row1", prp(&[("extended message", "stopped")]))));
        write("o", node("log data", row("u")));
        let message = |i: usize, kind: &str, owner: &str, text: &str, more: String| node(&format!("message {i}"), prp(&[("id", &i.to_string()), ("type", kind), ("owner id", owner), ("message", text), ("date", "46381.50015")]) + &more);
        let seen = node("visualizer", node("current", prp(&[("image file name", "v.png"), ("object left", "1"), ("object top", "2"), ("object right", "30"), ("object bottom", "40"), ("click point x", "5"), ("click point y", "6")])));
        write("t", node("units", prp(&[("unit 0", "{KEY}")])) + &message(2, "3", "0", "bad", prp(&[("picture", "p.png"), ("line no", "22"), ("unit id", "0")])) + &message(1, "1", "0", "click", prp(&[("remarks", "at &#13;&#10;Password=x")]) + &seen) + &message(0, "3", "-1", "Inside", String::new()) + &message(3, "7", "-1", "good", String::new()));
        // Of the runner: its own sentence is the one that is seen here.
        write("u", message(0, "1", "-1", "The window was clicked.", prp(&[("remarks", "OpenGUITest: X.Click&#13;&#10;&#13;&#10;Object:")])));
        write("Summary.dat", node("projects", node("project0", prp(&[("name", "P")]) + &node("tests", node("test1", prp(&[("name", "Late"), ("status", "3")])) + &node("test0", prp(&[("name", "Test"), ("status", "2")]))))));
        let p = Past::read(&dir).unwrap();
        assert_eq!((p.suite.as_str(), p.when().as_str(), p.finished().as_str(), p.tests, p.failed, p.skipped, p.testcomplete), ("S & T", "25/12/2026 12:00:00", "25/12/2026 12:01:26", 3, 1, 1, true));
        assert_eq!((p.projects.join(" "), p.seconds.round()), ("O P".into(), 86.0));
        // The group says the same key as its project, and it is not one.
        assert_eq!(p.version, None);
        std::fs::write(dir.join(crate::log::RESULTS), r#"<testsuite name="S &amp; T" runner="0.3.0">"#).unwrap();
        assert!(Past::read(&dir).is_some_and(|p| !p.testcomplete && p.version.as_deref() == Some("0.3.0")));
        let all = read(&dir).unwrap();
        assert_eq!(all.iter().map(|t| (t.project.as_str(), t.name.as_str(), t.skipped)).collect::<Vec<_>>(), [("O", "Open", false), ("P", "Group / Test", false), ("P", "Late", true)]);
        assert_eq!(all[0].log[0].text, "X.Click\n\nObject:");
        let log = &all[1].log;
        assert_eq!(log.iter().map(|l| (l.depth, l.level.as_str(), l.text.as_str())).collect::<Vec<_>>(), [(0, "Folder", "Inside"), (1, "Event", "click\n\nat \nPassword=…"), (1, "Error", "bad"), (0, "Checkpoint", "good"), (0, "Message", "stopped")]);
        // They are counted there from 0.
        assert_eq!((log[1].code.clone(), log[2].code.clone()), (None, Some(("{KEY}".into(), 23))));
        assert_eq!(log[1].mark, Some(Mark { area: [1.0, 2.0, 30.0, 40.0], point: Some((5.0, 6.0)) }));
        assert_eq!((log[1].picture.clone(), log[2].picture.clone(), all[1].started.as_ref().unwrap().text()), (Some(dir.join("v.png")), Some(dir.join("p.png")), "25/12/2026 12:00:08".into()));
        assert!((log[1].seconds - 4.32).abs() < 0.01 && (all[1].seconds - 8.64).abs() < 0.01);
        std::fs::remove_dir_all(dir.ancestors().nth(3).unwrap()).unwrap();
    }
}
