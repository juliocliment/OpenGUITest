//! `report.html`: the results of a run in a page as that of TestComplete, with its summary, the tree of what ran and the log of each test.
//!
//! It works without any script, because Jenkins and others do not run those of the files that they keep: a test is seen when its address is that of the page
//! (`:target`), the tabs are choices of a form, and what is folded, `details`. The style goes inside, to be seen anywhere, and also in `report.css`: Jenkins only
//! follows what is in a file apart, and for the same reason nothing has a style of its own.

use crate::report::{Entry, Level, Link, Look, TestResult, address, esc, steps};
use std::fmt::Write;

const STYLE: &str = include_str!("report.css");

/// The style of a page with so many tests: the one that is seen is marked in the tree.
pub fn style(tests: usize) -> String {
    let marks: Vec<String> = (0..tests).map(|i| format!("body:has(#t{i}:target) .tree a[href=\"#t{i}\"]")).collect();
    if marks.is_empty() { STYLE.into() } else { format!("{STYLE}{}{{background:var(--on)}}\n", marks.join(",")) }
}

/// Each picture that is drawn in the page, by its name.
const ICONS: &str = r##"<svg class="defs"><defs>
<symbol id="good" viewBox="0 0 16 16"><circle cx="8" cy="8" r="7" fill="#1f8a4c"/><path d="M4.6 8.2l2.4 2.4 4.4-4.8" fill="none" stroke="#fff" stroke-width="1.7"/></symbol>
<symbol id="bad" viewBox="0 0 16 16"><circle cx="8" cy="8" r="7" fill="#c4302b"/><path d="M5.4 5.4l5.2 5.2M10.6 5.4l-5.2 5.2" stroke="#fff" stroke-width="1.7"/></symbol>
<symbol id="warned" viewBox="0 0 16 16"><path d="M8 1.5L15 14.5H1z" fill="#f0b400"/><path d="M8 6v4.2M8 11.6v1.3" stroke="#3a2c00" stroke-width="1.5"/></symbol>
<symbol id="skipped" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6.3" fill="none" stroke="#7a8294" stroke-width="1.4"/><path d="M5 8h6" stroke="#7a8294" stroke-width="1.4"/></symbol>
<symbol id="message" viewBox="0 0 16 16"><path d="M2 3h12v8H7l-3 2.6V11H2z" fill="#fff" stroke="#6b7488" stroke-width="1.2"/></symbol>
<symbol id="event" viewBox="0 0 16 16"><path d="M4 2l8 7-3.6.5 2 3.9-1.8.9-2-4L4 12.6z" fill="#fff" stroke="#17629e" stroke-width="1.2"/></symbol>
<symbol id="folder" viewBox="0 0 16 16"><path d="M1.5 3.5h4.6l1.5 1.8h6.9v7.7h-13z" fill="#f3d58a" stroke="#a87f1f"/></symbol>
<symbol id="picture" viewBox="0 0 16 16"><path d="M1.5 3h13v10h-13z" fill="#fff" stroke="#6b7488" stroke-width="1.2"/><path d="M3 11.5l3.4-4 2.3 2.6 1.6-1.6 2.7 3" fill="none" stroke="#6b7488" stroke-width="1.2"/></symbol>
</defs></svg>"##;

fn icon(name: &str) -> String {
    format!("<svg class=\"i\"><use href=\"#{name}\"/></svg>")
}

/// How a test went, as a class of the page and as one of its icons.
fn how(r: &TestResult) -> &'static str {
    if r.count(Level::Error) > 0 { "bad" } else if r.count(Level::Warning) > 0 { "warned" } else { "good" }
}

/// The worst of some.
fn worst<'a>(all: impl Iterator<Item = &'a str>) -> &'static str {
    all.fold("good", |w, h| if w == "bad" || h == "bad" { "bad" } else if w == "warned" || h == "warned" { "warned" } else { "good" })
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Pieces of a circle, one after another.
fn pie(parts: &[(usize, &str)]) -> String {
    let total = parts.iter().map(|p| p.0).sum::<usize>().max(1) as f64;
    let (mut out, mut from) = ("<svg viewBox=\"0 0 32 32\" role=\"img\" aria-label=\"Results\">".to_string(), 0.0);
    for (n, colour) in parts.iter().filter(|p| p.0 > 0) {
        // The line is as thick as the circle: its length is 100 all around.
        let part = *n as f64 * 100.0 / total;
        let _ = write!(out, "<circle r=\"7.957747\" cx=\"16\" cy=\"16\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"15.915494\" stroke-dasharray=\"{:.3} 100\" stroke-dashoffset=\"{:.3}\" transform=\"rotate(-90 16 16)\"/>", part / 2.0, -from / 2.0);
        from += part;
    }
    out.replace("100\" stroke-dashoffset", "50\" stroke-dashoffset") + "</svg>"
}

/// What is inside of each group: other groups, by their name, and tests, by their number.
#[derive(Default)]
struct Branch<'a> {
    groups: Vec<(&'a str, Branch<'a>)>,
    tests: Vec<(usize, &'a str)>,
}

impl<'a> Branch<'a> {
    fn add(&mut self, path: &[&'a str], i: usize) {
        match path {
            [] => {}
            [name] => self.tests.push((i, name)),
            [group, rest @ ..] => {
                // The same group again after another one is another one.
                if self.groups.last().is_none_or(|g| g.0 != *group) {
                    self.groups.push((group, Branch::default()));
                }
                self.groups.last_mut().unwrap().1.add(rest, i);
            }
        }
    }

    fn all(&self) -> Vec<usize> {
        self.groups.iter().flat_map(|g| g.1.all()).chain(self.tests.iter().map(|t| t.0)).collect()
    }

    fn write(&self, results: &[TestResult], out: &mut String) {
        // In the order in which they ran.
        let mut places: Vec<(usize, Result<usize, usize>)> = self.groups.iter().enumerate().map(|(i, g)| (g.1.all().into_iter().min().unwrap_or(0), Ok(i))).collect();
        places.extend(self.tests.iter().enumerate().map(|(i, t)| (t.0, Err(i))));
        places.sort_by_key(|p| p.0);
        for (_, place) in places {
            match place {
                Ok(i) => {
                    let (name, b) = &self.groups[i];
                    let _ = write!(out, "<details open><summary>{}{}</summary>", icon(worst(b.all().iter().map(|i| how(&results[*i])))), esc(name));
                    b.write(results, out);
                    *out += "</details>";
                }
                Err(i) => {
                    let (n, name) = self.tests[i];
                    let _ = write!(out, "<a href=\"#t{n}\" title=\"{0}\">{1}{0}</a>", esc(name), icon(how(&results[n])));
                }
            }
        }
    }
}

/// Only the tree and the logs, as with `/NoSummary`.
pub fn without_summary(page: String) -> String {
    let page = page.replacen("<a href=\"#summary\">Summary</a>", "", 1);
    match (page.find("<main class=\"summary\""), page.find("</main>\n")) {
        (Some(a), Some(b)) => format!("{}{}", &page[..a], &page[b + "</main>\n".len()..]),
        _ => page,
    }
}

/// The page of a run. `about` is how it was run.
pub fn html(results: &[TestResult], skipped: &[(String, String)], title: &str, about: &str) -> String {
    let count = |h: &str| results.iter().filter(|r| how(r) == h).count();
    let (bad, warned, good) = (count("bad"), count("warned"), count("good"));
    let seconds: f64 = results.iter().map(|r| r.seconds).sum();
    // The first one that failed is what is looked for.
    let first = results.iter().position(|r| how(r) == "bad").unwrap_or(0);
    let mut out = format!("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{0}</title><style>{1}</style><link rel=\"stylesheet\" href=\"report.css\"></head>\n<body>{ICONS}\
        <header><h1>{0}</h1><nav><a href=\"#summary\">Summary</a><a href=\"#t{first}\">Details</a></nav></header>\n", esc(title), style(results.len()));

    let _ = write!(out, "<main class=\"summary\" id=\"summary\"><div class=\"sum\">{}<div><h2>Test Execution Summary</h2><p class=\"counts\">", pie(&[(bad, "#c4302b"), (warned, "#f0b400"), (good, "#1f8a4c"), (skipped.len(), "#9aa2b1")]));
    for (class, name, n) in [("all", "Tests run", results.len()), ("bad", "With errors", bad), ("warned", "With warnings", warned), ("good", "Passed", good), ("skipped", "Not run", skipped.len())] {
        let _ = write!(out, "<span class=\"{class}\"><span class=\"dot\"></span><span>{name}: <b>{n}</b></span></span>");
    }
    let _ = write!(out, "</p><p>Duration: <b>{}</b></p></div></div>", clock(seconds));

    let when = |d: f64| crate::format::strftime(d, "%d/%m/%Y %H:%M:%S").unwrap_or_default();
    let env = |n: &str| std::env::var(n).unwrap_or_default();
    let mut general: Vec<(&str, String)> = vec![("Computer", env("COMPUTERNAME")), ("User", env("USERNAME"))];
    if let (Some(a), Some(b)) = (results.first(), results.last()) {
        general.extend([("Start time", when(a.begun)), ("End time", when(b.begun + b.seconds / 86400.0))]);
    }
    general.extend([("How", about.to_string()), ("Program", format!("OpenGUITest {}", env!("OPENGUITEST_VERSION")))]);
    out += "<details class=\"general\"><summary>General</summary><table>";
    for (name, v) in general.iter().filter(|g| !g.1.is_empty()) {
        let _ = write!(out, "<tr><td>{name}</td><td>{}</td></tr>", esc(v));
    }
    out += "</table></details><div>";

    let tabs = [("all", "", "Executed", results.len()), ("bad", "bad", "With errors", bad), ("warned", "warned", "With warnings", warned), ("good", "good", "Passed", good), ("skipped", "skipped", "Not run", skipped.len())];
    for (id, ..) in tabs {
        let _ = write!(out, "<input class=\"pick\" type=\"radio\" name=\"f\" id=\"f-{id}\"{}>", if id == "all" { " checked" } else { "" });
    }
    out += "<div class=\"tabs\">";
    for (id, sign, name, n) in tabs {
        let part = if ["all", "skipped"].contains(&id) || results.is_empty() { String::new() } else { format!(" <small>({} %)</small>", (n * 100 + results.len() / 2) / results.len()) };
        let _ = write!(out, "<label for=\"f-{id}\">{}{name}: <b>{n}</b>{part}</label>", if sign.is_empty() { String::new() } else { icon(sign) });
    }
    out += "</div><table class=\"list\"><thead><tr><th>Test</th><th>Project</th><th>Start time</th><th>Duration</th></tr></thead><tbody>\n";
    for (i, r) in results.iter().enumerate() {
        let h = how(r);
        let _ = write!(out, "<tr class=\"{h}\"><td>{} <a href=\"#t{i}\">{}</a>", icon(h), esc(&r.name));
        for e in r.entries.iter().filter(|e| e.level == Level::Error).take(3) {
            let _ = write!(out, "<div class=\"why\">{}</div>", esc(e.text.lines().next().unwrap_or("")));
        }
        let _ = writeln!(out, "</td><td>{}</td><td>{}</td><td>{}</td></tr>", esc(&r.project), when(r.begun), clock(r.seconds));
    }
    for (project, name) in skipped {
        let _ = writeln!(out, "<tr class=\"skipped\"><td>{} {}</td><td>{}</td><td>–</td><td>–</td></tr>", icon("skipped"), esc(name), esc(project));
    }
    out += "</tbody></table></div></main>\n";

    let mut tree = Branch::default();
    for (i, r) in results.iter().enumerate() {
        tree.add(&std::iter::once(r.project.as_str()).chain(r.name.split(" / ")).collect::<Vec<_>>(), i);
    }
    let _ = write!(out, "<div class=\"details\"><div class=\"tree\"><details open><summary>{}{}</summary>", icon(worst(results.iter().map(how))), esc(title));
    tree.write(results, &mut out);
    out += "</details></div>\n<div class=\"logs\">";
    for (i, r) in results.iter().enumerate() {
        let _ = write!(out, "<section class=\"log\" id=\"t{i}\"><h2>{} {}</h2><p>{} · {} · {}</p><div class=\"rows\"><div class=\"h\"><span>Message</span><span class=\"t\">Time</span><span class=\"t\">Diff. (s)</span></div>",
            icon(how(r)), esc(&r.name), esc(&r.project), when(r.begun), clock(r.seconds));
        rows(r, &mut out);
        out += "</div></section>\n";
    }
    out + "</div></div></body></html>\n"
}

/// The colours and the letters that a script has given to a message.
fn look(l: &Look) -> String {
    let colour = |c: i64| format!("#{:02x}{:02x}{:02x}", c & 0xff, c >> 8 & 0xff, c >> 16 & 0xff);
    let lines: Vec<&str> = [(4, "underline"), (8, "line-through")].iter().filter(|s| l.style & s.0 != 0).map(|s| s.1).collect();
    let all: Vec<String> = [
        l.back.map(|c| format!("background:{}", colour(c))), l.font.map(|c| format!("color:{}", colour(c))),
        (l.style & 1 != 0).then(|| "font-weight:bold".into()), (l.style & 2 != 0).then(|| "font-style:italic".into()), (!lines.is_empty()).then(|| format!("text-decoration:{}", lines.join(" "))),
    ].into_iter().flatten().collect();
    if all.is_empty() { String::new() } else { format!(" style=\"{}\"", all.join(";")) }
}

/// Nothing for the usual one.
fn priority(n: i64) -> String {
    let (name, mark) = match n {
        300 => return String::new(),
        ..=100 => ("Lowest", "▼▼"),
        101..300 => ("Lower", "▼"),
        301..500 => ("Higher", "▲"),
        _ => ("Highest", "▲▲"),
    };
    format!("<span class=\"p\" title=\"Priority: {name}\">{mark}</span>")
}

fn rows(r: &TestResult, out: &mut String) {
    // The folders that are open, by how deep they are.
    let mut open: Vec<usize> = Vec::new();
    let (mut last, mut seen) = (0.0, None);
    for (i, e) in r.entries.iter().enumerate() {
        while open.last().is_some_and(|d| e.depth <= *d) {
            open.pop();
            *out += "</div></details>";
        }
        let line = |mark: &str| format!("<div class=\"r {:?} {mark}\"><span class=\"m\">{}<span{}>{}{}</span>{}</span><span class=\"t\">{}</span><span class=\"t\">{:.2}</span></div>", e.level, icon(match e.level {
            Level::Error => "bad", Level::Warning => "warned", Level::Checkpoint => "good", Level::Event => "event", Level::Folder => "folder", _ => "message",
        }), look(&e.look), esc(&e.text), if e.picture.is_some() { format!(" {}", icon("picture")) } else { String::new() }, priority(e.look.priority), crate::format::strftime(r.begun + e.at / 86400.0, "%H:%M:%S").unwrap_or_default(), (e.at - last).max(0.0));
        let inside = r.entries.get(i + 1).is_some_and(|n| n.depth > e.depth);
        let more = more(e, &mut seen);
        if inside {
            // What went wrong is seen at once; the rest, when it is opened.
            let wrong = r.entries[i + 1..].iter().take_while(|n| n.depth > e.depth).any(|n| matches!(n.level, Level::Error | Level::Warning));
            let _ = write!(out, "<details{}><summary>{}</summary><div class=\"inside\">", if wrong { " open" } else { "" }, line(""));
            if !more.is_empty() {
                let _ = write!(out, "<div class=\"more\">{more}</div>");
            }
            open.push(e.depth);
        } else if more.is_empty() {
            *out += &line("leaf");
        } else {
            let _ = write!(out, "<details{}><summary>{}</summary><div class=\"more\">{more}</div></details>", if e.level == Level::Error { " open" } else { "" }, line(""));
        }
        last = e.at;
    }
    open.iter().for_each(|_| *out += "</div></details>");
}

/// What a message has besides its text: where it happened, its details, what it points to and its picture.
fn more(e: &Entry, seen: &mut Option<String>) -> String {
    let mut out = String::new();
    if !e.steps.is_empty() {
        let _ = write!(out, "<div class=\"step\">in {}</div>", esc(&steps(&e.steps, 1, ".", " → ")));
    }
    if !e.detail.is_empty() {
        let _ = write!(out, "<pre>{}</pre>", esc(&e.detail));
    }
    // Only when a script has something to do with it: the steps are already said.
    if e.stacked && e.from.len() > 1 && e.from.iter().any(|c| !c.text.ends_with("()")) {
        let all: String = e.from.iter().map(|c| format!("{}: {}, {} {}\n", c.unit, if c.text.is_empty() { "a function" } else { &c.text }, if c.text.ends_with("()") { "step" } else { "line" }, c.line + 1)).collect();
        let _ = write!(out, "<pre>Called from:\n{}</pre>", esc(&all));
    }
    if let Some(link) = &e.link {
        let (to, shown) = match link {
            Link::File(f) => (Some(f.clone()), f),
            Link::To(t) => (address(t), t),
        };
        let shown = esc(shown);
        let _ = write!(out, "<div>{}</div>", to.map_or(shown.clone(), |to| format!("<a href=\"{}\">{shown}</a>", esc(&to))));
    }
    // Once, when several of them one after another see the same.
    if let Some(p) = e.picture.as_ref().filter(|p| seen.as_ref() != Some(*p)) {
        *seen = Some(p.clone());
        let _ = write!(out, "<a href=\"{p}\"><img src=\"{p}\" loading=\"lazy\" alt=\"The application at that moment\"></a>");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(level: Level, text: &str, depth: usize, at: f64) -> Entry {
        Entry { also: vec![], level, text: text.into(), said: None, detail: String::new(), depth, at, steps: vec![], picture: None, mark: None, table: None, new: None, link: None, id: 0, look: Default::default(), drawn: false, from: vec![], stacked: false }
    }

    #[test]
    fn the_page_has_a_summary_a_tree_and_each_log() {
        let test = |name: &str, entries| TestResult { project: "P".into(), name: name.into(), source: Default::default(), begun: 46384.5, seconds: 65.4, entries, cases: None };
        let all = [
            test("G / One", vec![entry(Level::Folder, "a <folder>", 0, 0.5), entry(Level::Message, "in", 1, 1.0), entry(Level::Folder, "deeper", 1, 1.5), entry(Level::Error, "broken\nmore", 2, 2.0), entry(Level::Message, "out", 0, 3.0)]),
            test("G / Two", vec![entry(Level::Warning, "careful", 0, 0.0)]), test("Three", vec![]),
        ];
        let page = html(&all, &[("P".into(), "Four".into())], "S & T", "With the real mouse.");
        let xml = page.replace("<!DOCTYPE html>\n", "");
        let count = |t: &str| xml.matches(t).count();
        for tag in ["details", "div", "section", "span", "summary", "table", "tr", "td", "label"] {
            assert_eq!(count(&format!("<{tag}>")) + count(&format!("<{tag} ")), count(&format!("</{tag}>")), "{tag}");
        }
        // Jenkins would not follow any of these.
        assert!(!page.contains(" style=") && !page.contains("<script") && !page.contains(" onclick"));
        assert!(page.contains("S &amp; T") && page.contains("a &lt;folder&gt;") && page.contains("Duration: <b>00:03:16</b>") && page.contains("<div class=\"why\">broken</div>"));
        assert_eq!((count("class=\"log\""), count("<tr class=\"bad\">"), count("<tr class=\"warned\">"), count("<tr class=\"good\">"), count("<tr class=\"skipped\">")), (3, 1, 1, 1, 1));
        // Its row, its place in the tree, "Details" and the mark of the tree say the first test.
        // The folders with the error are open, and both close before what goes after them.
        assert!(page.contains("</div></details></div></details><div class=\"r Message leaf\"") && count("<details open><summary><div class=\"r Folder") == 2);
        assert_eq!((page.matches("href=\"#t0\"").count(), html(&[], &[], "x", "").contains("Tests run: <b>0</b>")), (4, true));
        let bare = without_summary(page.clone());
        assert!(!bare.contains("Test Execution Summary") && !bare.contains("#summary") && bare.contains("<header>") && bare.contains("id=\"t0\""));
        // The picture of the colours goes all around once.
        assert!(pie(&[(1, "a"), (1, "b")]).contains("stroke-dasharray=\"25.000 50\" stroke-dashoffset=\"-25.000\""));
    }
}
