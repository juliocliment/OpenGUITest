//! `runner export <folder of a run> <file>`: takes a run that has ended to another format, by the ending of the file. What the run left is used as it is; what it did not
//! leave is made with its messages, that whoever asks for it gives in JSON through the standard input: the editor does, that also reads the logs of TestComplete.

use crate::report::{self, Entry, Level, TestResult};
use crate::{dates, steps::base64, tclog};
use serde_json::Value as Json;
use std::path::{Path, PathBuf};

/// The endings that can be asked for.
pub const KINDS: [&str; 7] = ["html", "pdf", "mht", "htmlx", "tclogx", "xml", "txt"];

/// A page, `index.htm`, and the files that it needs.
type Files = Vec<(String, Vec<u8>)>;

/// What is given of a run.
#[derive(Default)]
struct Given {
    title: String,
    results: Vec<TestResult>,
    skipped: Vec<(String, String)>,
    /// The pictures, by the name that they have in the page.
    pictures: Vec<(String, PathBuf)>,
}

fn given(text: &str) -> Result<Given, String> {
    let all: Json = serde_json::from_str(text).map_err(|e| format!("the messages of the run cannot be read: {e}"))?;
    let of = |v: &Json, name: &str| v[name].as_str().unwrap_or("").to_string();
    let mut out = Given { title: of(&all, "title"), ..Default::default() };
    for t in all["tests"].as_array().into_iter().flatten() {
        if t["skipped"] == true {
            out.skipped.push((of(t, "project"), of(t, "name")));
            continue;
        }
        let entries = t["entries"].as_array().into_iter().flatten().enumerate().map(|(id, e)| {
            let level = match e["level"].as_str().unwrap_or("") { "Event" => Level::Event, "Checkpoint" => Level::Checkpoint, "Warning" => Level::Warning, "Error" => Level::Error, "Folder" => Level::Folder, _ => Level::Message };
            // The first line, and the rest as its details.
            let text = of(e, "text");
            let (text, detail) = text.split_once('\n').map_or((text.as_str(), ""), |(a, b)| (a.trim_end(), b.trim()));
            let picture = e["picture"].as_str().map(PathBuf::from).filter(|p| p.is_file()).map(|p| {
                let name = format!("pictures/{}.{}", out.pictures.len(), p.extension().map_or("png".into(), |e| e.to_string_lossy()));
                out.pictures.push((name.clone(), p));
                name
            });
            Entry {
                level, text: text.into(), said: None, detail: detail.into(), depth: e["depth"].as_u64().unwrap_or(0) as usize, at: e["at"].as_f64().unwrap_or(0.0), steps: vec![], picture, mark: None, table: None, new: None,
                link: e["link"].as_str().map(|l| report::Link::To(l.into())), id, look: Default::default(), drawn: false, from: vec![], stacked: false, also: vec![],
            }
        }).collect();
        out.results.push(TestResult { project: of(t, "project"), name: of(t, "name"), source: Default::default(), begun: dates::parse(&of(t, "begun")).unwrap_or(0.0), seconds: t["seconds"].as_f64().unwrap_or(0.0), entries, cases: None });
    }
    Ok(out)
}

/// What the page of a run points to in its own folder.
pub(crate) fn links(page: &str) -> Vec<String> {
    let mut out: Vec<String> = regex::Regex::new(r##"(?:src|href)="([^"#:]+)""##).unwrap().captures_iter(page).map(|c| c[1].to_string()).collect();
    out.sort();
    out.dedup();
    out
}

/// The name of a file as a page writes it.
pub(crate) fn plain(link: &str) -> String {
    link.replace("%20", " ").replace("&amp;", "&").replace("%23", "#").replace("%25", "%")
}

/// The page that the run left, or a new one.
fn page(folder: &Path, given: &Given) -> Result<Files, String> {
    if let Ok(left) = std::fs::read_to_string(folder.join("report.html")) {
        let files: Files = links(&left).into_iter().filter_map(|l| Some((plain(&l), std::fs::read(folder.join(plain(&l))).ok()?))).collect();
        return Ok([("index.htm".to_string(), left.into_bytes())].into_iter().chain(files).collect());
    }
    if given.results.is_empty() && given.skipped.is_empty() {
        return Err(format!("{}: the run did not leave its page, report.html", folder.display()));
    }
    let made = report::page(&given.results, &given.skipped, &given.title, folder, true);
    Ok(made.into_iter().chain(given.pictures.iter().filter_map(|(name, p)| Some((name.clone(), std::fs::read(p).ok()?)))).collect())
}

/// The pictures of a page that goes in a single file. No browser lets a link open what is inside of the file: they get bigger where they are,
/// while they have the focus: in a `.mht` there are no scripts nor boxes to check. A second click goes through, and takes it away.
pub(crate) fn enlarging(page: &str) -> String {
    let picture = regex::Regex::new(r#"<a href="([^"]+)">(<img src="([^"]+)"[^>]*>)</a>"#).unwrap();
    let out = picture.replace_all(page, |c: &regex::Captures| if c[1] == c[3] { format!("<span class=\"zoom\" tabindex=\"0\">{}</span>", c[2].replace(" loading=\"lazy\"", "")) } else { c[0].to_string() });
    out.replacen("</head>", "<style>.zoom{display:block;width:fit-content;max-width:100%;cursor:zoom-in}.zoom:focus{outline:0;pointer-events:none}.zoom:focus img{max-width:none}</style></head>", 1)
}

/// All of a page in itself: its style and its pictures too.
fn single(files: &Files) -> String {
    let mut out = enlarging(&String::from_utf8_lossy(&files[0].1));
    for (name, data) in &files[1..] {
        if name.ends_with(".css") {
            out = out.replace(&format!("<link rel=\"stylesheet\" href=\"{name}\">"), &format!("<style>{}</style>", String::from_utf8_lossy(data)));
        }
    }
    let kind = |name: &str| match Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("txt" | "log" | "xml" | "json" | "csv") => "text/plain;charset=utf-8",
        _ => "application/octet-stream",
    };
    for link in links(&out) {
        if let Some((name, data)) = files.iter().find(|f| f.0 == plain(&link)) {
            let whole = format!("data:{};base64,{}", kind(name), base64(data));
            // A file is saved, that cannot be opened from there.
            out = out.replace(&format!("<a href=\"{link}\""), &format!("<a download=\"{}\" href=\"{whole}\"", report::esc(name.rsplit('/').next().unwrap_or(name))));
            out = out.replace(&format!("=\"{link}\""), &format!("=\"{whole}\""));
        }
    }
    out
}

/// The page to be printed: nothing can be unfolded nor chosen there, so all the tests go one after another, with all that they have.
fn for_paper(page: &str) -> String {
    let open = regex::Regex::new(r##"<details( class="[^"]*")?>"##).unwrap().replace_all(page, "<details open$1>").replace(" loading=\"lazy\"", "");
    let style = "<style>@page{size:A4;margin:12mm}header{position:static!important}nav,.tree,.tabs,.pick{display:none!important}.summary,.details,.log{display:block!important}.summary,.logs{padding:0!important;max-width:none!important}\
        .details{break-before:page}.log{margin:0 0 9mm}.log h2,.log>p,.h{break-after:avoid}.list tr,.r,.more img{break-inside:avoid}.more img{max-height:230mm}.rows details>summary .m::before,.leaf .m::before{content:''!important}*{-webkit-print-color-adjust:exact;print-color-adjust:exact}</style></head>";
    open.replacen("</head>", style, 1)
}

/// The browser that Windows has, or the one that there is.
fn browser() -> Option<PathBuf> {
    let homes = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].into_iter().filter_map(std::env::var_os).map(PathBuf::from).collect::<Vec<_>>();
    ["Microsoft\\Edge\\Application\\msedge.exe", "Google\\Chrome\\Application\\chrome.exe"].iter().flat_map(|b| homes.iter().map(move |h| h.join(b))).find(|f| f.is_file())
}

/// A page in PDF. Edge does it, without a window and with settings of its own: the one that somebody has open is not touched.
fn printed(page: &str, file: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let browser = browser().ok_or("to export to PDF, Microsoft Edge or Google Chrome is needed")?;
    let home = std::env::temp_dir().join(format!("openguitest-pdf-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    let wrong = |e: std::io::Error| format!("{}: {e}", home.display());
    std::fs::create_dir_all(&home).map_err(wrong)?;
    let (from, made) = (home.join("page.html"), home.join("page.pdf"));
    let done = std::fs::write(&from, page).map_err(wrong).and_then(|()| {
        let address = format!("file:///{}", from.display().to_string().replace('\\', "/").replace('%', "%25").replace(' ', "%20").replace('#', "%23"));
        let mut child = std::process::Command::new(&browser).args(["--headless=new", "--disable-gpu", "--no-first-run", "--disable-extensions", "--no-pdf-header-footer"])
            .arg(format!("--user-data-dir={}", home.join("browser").display())).arg(format!("--print-to-pdf={}", made.display())).arg(address)
            .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).creation_flags(0x0800_0000).spawn().map_err(|e| format!("{}: {e}", browser.display()))?;
        // A long log takes its time.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while child.try_wait().map_err(wrong)?.is_none() {
            if std::time::Instant::now() > until {
                let _ = child.kill();
                return Err(format!("{} did not end: the PDF has not been made", browser.display()));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        match std::fs::read(&made) {
            Ok(data) if data.starts_with(b"%PDF") => std::fs::write(file, data).map_err(|e| format!("{}: {e}", file.display())),
            _ => Err(format!("{} did not make the PDF", browser.display())),
        }
    });
    // The browser may still be letting go of its files.
    for _ in 0..20 {
        if std::fs::remove_dir_all(&home).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    done
}

/// What TestComplete has of a run, without what is only of this program.
fn of_testcomplete(folder: &Path) -> Files {
    const OWN: [&str; 4] = ["report.html", "report.css", "junit.xml", "log.txt"];
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|f| f.path().is_file());
    let mut out: Files = all.map(|f| (f.file_name().to_string_lossy().into_owned(), f.path())).filter(|f| !OWN.contains(&f.0.as_str())).filter_map(|(n, p)| Some((n, std::fs::read(p).ok()?))).collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    if out.iter().any(|f| f.0 == "Description.tcLog") { out } else { vec![] }
}

/// `messages`, those of the run in JSON, or nothing.
pub fn export(folder: &Path, file: &Path, messages: &str) -> Result<(), String> {
    if !folder.is_dir() {
        return Err(format!("{}: there is no run there", folder.display()));
    }
    let given = if messages.trim().is_empty() { Given::default() } else { given(messages)? };
    let nothing = |what: &str| format!("{}: the run did not leave {what}", folder.display());
    let kind = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let data = match kind.as_str() {
        "html" | "htm" => single(&page(folder, &given)?).into_bytes(),
        "pdf" => return printed(&for_paper(&single(&page(folder, &given)?)), file),
        "mht" => report::web_archive(&page(folder, &given)?).into_bytes(),
        "htmlx" => tclog::zip(&page(folder, &given)?),
        "tclogx" => match of_testcomplete(folder) {
            files if files.is_empty() => return Err(nothing("the log of TestComplete")),
            files => tclog::zip(&files),
        },
        "xml" => match std::fs::read(folder.join("junit.xml")) {
            Ok(left) => left,
            Err(_) if given.results.is_empty() && given.skipped.is_empty() => return Err(nothing("junit.xml")),
            Err(_) => report::junit(&given.results, &given.skipped, &given.title, folder).into_bytes(),
        },
        "txt" => {
            if given.results.is_empty() && given.skipped.is_empty() {
                return Err(nothing("its messages in text"));
            }
            // For the programs of Windows that do not know UTF-8 by themselves.
            format!("\u{feff}{}", report::plain(&given.results, &given.skipped, 0)).replace("\r\n", "\n").replace('\n', "\r\n").into_bytes()
        }
        _ => return Err(format!("{}: it can be exported to .{}", file.display(), KINDS.join(", ."))),
    };
    std::fs::write(file, data).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: &[u8] = b"\x89PNG not really";

    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("openguitest-export-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("run/pictures")).unwrap();
        home
    }

    /// The names of the files in a ZIP that is not compressed.
    fn names(zip: &[u8]) -> Vec<String> {
        let (mut out, mut at) = (vec![], 0);
        while zip[at..].starts_with(b"PK\x03\x04") {
            let n = |i: usize, len: usize| zip[at + i..at + i + len].iter().rev().fold(0usize, |n, b| n << 8 | usize::from(*b));
            let (size, name, more) = (n(18, 4), n(26, 2), n(28, 2));
            out.push(String::from_utf8_lossy(&zip[at + 30..at + 30 + name]).into_owned());
            at += 30 + name + more + size;
        }
        out
    }

    /// On paper nothing is folded nor waits to be chosen.
    #[test]
    fn a_page_is_made_ready_for_paper() {
        let page = for_paper("<head></head><details class=\"general\"><details><details open><img src=\"a\" loading=\"lazy\">");
        assert!(page.contains("<details open class=\"general\"><details open><details open><img src=\"a\">") && page.contains("@page") && page.matches("</head>").count() == 1, "{page}");
    }

    /// With the browser of this computer.
    #[test]
    #[ignore = "opens a browser without a window"]
    fn a_run_is_exported_to_pdf() {
        let home = home("pdf");
        let messages = r#"{"title":"S","tests":[{"project":"P","name":"One","begun":"24/12/2026 10:00:00","seconds":1,"entries":[{"level":"Folder","text":"closed","depth":0,"at":0},{"level":"Message","text":"what is inside","depth":1,"at":0}]},{"project":"P","name":"Two","begun":"24/12/2026 10:00:01","seconds":1,"entries":[{"level":"Error","text":"it went wrong","depth":0,"at":0}]}]}"#;
        let file = home.join("a b#.pdf");
        export(&home.join("run"), &file, messages).unwrap();
        let text = openguitest_formats::pdf::Pdf::open(&file).unwrap().content().entries.iter().map(|e| e.text.clone()).collect::<Vec<_>>().join(" ");
        for wanted in ["One", "Two", "what is inside", "it went wrong"] {
            assert!(text.contains(wanted), "{wanted}: {text}");
        }
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// What a run left is taken as it is, and the page has everything inside.
    #[test]
    fn a_run_of_here_is_exported() {
        let home = home("own");
        let run = home.join("run");
        std::fs::write(run.join("report.html"), "<html><head><link rel=\"stylesheet\" href=\"report.css\"></head><a href=\"#t0\">x</a><a href=\"pictures/0 1.png\"><img src=\"pictures/0 1.png\"></a><a href=\"http://x/y\">z</a></html>".replace("0 1", "0%201")).unwrap();
        std::fs::write(run.join("report.css"), "b{}").unwrap();
        std::fs::write(run.join("pictures/0 1.png"), PICTURE).unwrap();
        std::fs::write(run.join("junit.xml"), "<testsuite/>").unwrap();
        for n in ["Description.tcLog", "RootLogData.dat", "{1}"] {
            std::fs::write(run.join(n), n).unwrap();
        }
        let to = |kind: &str| {
            let file = home.join(format!("out.{kind}"));
            export(&run, &file, "").map(|_| std::fs::read(&file).unwrap())
        };
        let whole = String::from_utf8(to("html").unwrap()).unwrap();
        assert!(whole.contains("<style>b{}</style>") && !whole.contains("pictures/") && whole.matches("data:image/png;base64,").count() == 1 && whole.contains("class=\"zoom\"") && whole.contains("href=\"#t0\"") && whole.contains("http://x/y"), "{whole}");
        assert_eq!(names(&to("htmlx").unwrap()), ["index.htm", "pictures/0 1.png", "report.css"]);
        assert!(String::from_utf8(to("mht").unwrap()).unwrap().contains("Content-ID: <part"));
        assert_eq!(names(&to("tclogx").unwrap()), ["Description.tcLog", "RootLogData.dat", "{1}"]);
        assert_eq!(to("xml").unwrap(), b"<testsuite/>");
        assert!(to("txt").unwrap_err().contains("did not leave") && to("doc").unwrap_err().contains(".tclogx"));
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// One of TestComplete has no page: it is made with its messages.
    #[test]
    fn a_run_without_its_page_is_made_with_its_messages() {
        let home = home("given");
        let (run, picture) = (home.join("run"), home.join("run/Picture1.png"));
        std::fs::write(&picture, PICTURE).unwrap();
        let messages = serde_json::json!({"title": "S", "tests": [
            {"project": "P", "name": "One", "begun": "24/12/2026 10:00:00", "seconds": 2.5, "entries": [
                {"level": "Folder", "text": "inside", "depth": 0, "at": 0.1}, {"level": "Error", "text": "bad <one>\nits details", "depth": 1, "at": 1.0, "picture": picture}]},
            {"project": "P", "name": "Two", "skipped": true}]}).to_string();
        let to = |kind: &str| {
            let file = home.join(format!("out.{kind}"));
            export(&run, &file, &messages).map(|_| String::from_utf8_lossy(&std::fs::read(&file).unwrap()).into_owned())
        };
        let whole = to("html").unwrap();
        assert!(whole.contains("bad &lt;one&gt;") && whole.contains("its details") && whole.contains("data:image/png;base64,") && whole.contains("24/12/2026 10:00:00") && !whole.contains("report.css\""), "{whole}");
        assert!(to("xml").unwrap().contains("tests=\"2\" failures=\"1\" errors=\"0\" skipped=\"1\""));
        let text = to("txt").unwrap();
        assert!(text.contains("One") && text.contains("bad <one>") && text.contains("\r\n"), "{text}");
        assert!(to("tclogx").unwrap_err().contains("the log of TestComplete"));
        std::fs::remove_dir_all(&home).unwrap();
    }
}
