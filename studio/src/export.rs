//! A run that has ended, in another format: `runner export` writes it, with what the run left or with its messages, that are given to it.

use crate::log::{self, Past};
use crate::{runner, tclog};
use serde_json::json;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Stdio;

/// Its ending, how it is called and what it is for.
pub const KINDS: [(&str, &str, &str); 7] = [
    ("html", n!("Web page"), n!("Only one file, with its pictures inside, that any browser opens")),
    ("pdf", n!("PDF document"), n!("To print it or to send it, with all the tests one after another. Microsoft Edge makes it")),
    ("mht", n!("Web archive"), n!("Only one file, as TestComplete exports it. Edge and Word open it")),
    ("htmlx", n!("Compressed web page"), n!("A ZIP with the page and its pictures, as TestExecute exports it")),
    ("tclogx", n!("Log of TestComplete"), n!("All that TestComplete has of the run, in a file")),
    ("xml", n!("JUnit results"), n!("For Jenkins and other programs that gather results")),
    ("txt", n!("Text"), n!("Only the messages")),
];

/// Whether a run can be taken to that format. Only the one of TestComplete needs what the run left.
pub fn can(run: &Path, kind: &str) -> bool {
    kind != "tclogx" || run.join(tclog::RESULTS).is_file()
}

/// `Suite 2026-12-29 13.05.10.html`
pub fn name(past: &Past, kind: &str) -> String {
    let when = past.when();
    let day: Vec<&str> = when.get(..10).unwrap_or("").split('/').rev().collect();
    let what = format!("{} {}{}", past.of_project().unwrap_or(&past.suite), day.join("-"), when.get(10..).unwrap_or("").replace(':', "."));
    let clean: String = what.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    format!("{}.{kind}", clean.trim())
}

/// The messages of a run as the runner reads them.
fn messages(past: &Past) -> Result<String, String> {
    let tests: Vec<_> = log::tests(&past.folder)?.iter().map(|t| json!({
        "project": t.project, "name": t.name, "skipped": t.skipped, "begun": t.started.as_ref().map(|s| s.text()), "seconds": t.seconds,
        "entries": t.log.iter().map(|l| json!({"level": l.level, "text": l.text, "depth": l.depth, "at": l.seconds, "picture": l.picture, "link": l.link})).collect::<Vec<_>>(),
    })).collect();
    Ok(json!({"title": past.suite, "tests": tests}).to_string())
}

/// Blocks until it is written.
pub fn export(folder: &Path, past: &Past, file: &Path) -> Result<(), String> {
    let messages = messages(past)?;
    let mut child = runner::program(folder)?.arg("export").arg(&past.folder).arg(file).arg("--messages")
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).creation_flags(runner::NO_WINDOW).spawn().map_err(|e| tf!("the runner could not be opened: {e}"; e = e))?;
    let mut input = child.stdin.take().ok_or(t!("the runner does not answer"))?;
    // One that does not want them has already said why.
    let _ = input.write_all(messages.as_bytes());
    drop(input);
    let done = child.wait_with_output().map_err(|e| e.to_string())?;
    if done.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().into()) }
}
