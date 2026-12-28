//! What is not right in the scripts that are not of DelphiScript. Only the engines of their languages know, and it is the runner that has them.

use crate::languages::Language;
use crate::runner;
use crate::script::Problem;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

/// What is known of each text.
type Known = HashMap<(&'static str, u64), Option<(usize, String)>>;

static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

fn all() -> MutexGuard<'static, Option<Known>> {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner())
}

fn key(language: Language, text: &str) -> (&'static str, u64) {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    (Language::ending(Some(language)), h.finish())
}

fn known(of: &(&'static str, u64)) -> Option<Vec<Problem>> {
    let found = all().as_ref()?.get(of)?.clone();
    Some(found.into_iter().map(|(line, text)| Problem { line, text, fatal: true, warning: false }).collect())
}

/// The runner of a folder is asked, unless it is already known. Without it nothing is said.
pub fn problems(folder: &Path, language: Language, text: &str) -> Vec<Problem> {
    let key = key(language, text);
    if let Some(p) = known(&key) {
        return p;
    }
    let ask = || {
        let mut child = runner::program(folder).ok()?.args(["syntax", key.0]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(runner::NO_WINDOW).spawn().ok()?;
        let _ = child.stdin.take()?.write_all(text.as_bytes());
        let out = child.wait_with_output().ok()?;
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        let (line, why) = said.trim_end().split_once('\t')?;
        Some((line.parse::<usize>().ok()?.clamp(1, text.matches('\n').count() + 1), why.to_string()))
    };
    let found = ask();
    all().get_or_insert_default().insert(key, found);
    known(&key).unwrap_or_default()
}

/// The same without waiting: nothing until it is known, and then `wake` is called.
pub fn follow(folder: &Path, language: Language, text: &str, wake: impl FnOnce() + Send + 'static) -> Option<Vec<Problem>> {
    if let Some(p) = known(&key(language, text)) {
        return Some(p);
    }
    // One at a time: while somebody types, those in the middle do not matter.
    if !BUSY.swap(true, Ordering::SeqCst) {
        let (folder, text) = (folder.to_path_buf(), text.to_string());
        std::thread::spawn(move || {
            problems(&folder, language, &text);
            BUSY.store(false, Ordering::SeqCst);
            wake();
        });
    }
    None
}

/// Which Python runs the scripts, with its version, or why there is none: that of a file or, when it is empty, the one that the runner finds. Nothing until it is known.
pub fn python(folder: &Path, file: &str, wake: impl FnOnce() + Send + 'static) -> Option<Result<String, String>> {
    type Found = HashMap<String, Option<Result<String, String>>>;
    static FOUND: Mutex<Option<Found>> = Mutex::new(None);
    let mut all = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    let all = all.get_or_insert_default();
    if let Some(known) = all.get(file) {
        return known.clone();
    }
    all.insert(file.into(), None);
    let (folder, file) = (folder.to_path_buf(), file.to_string());
    std::thread::spawn(move || {
        let ask = || {
            let mut order = runner::program(&folder)?;
            order.arg("python").args(Some(&file).filter(|f| !f.is_empty())).stdin(Stdio::null()).creation_flags(runner::NO_WINDOW);
            let out = order.output().map_err(|e| e.to_string())?;
            let said = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
            if out.status.success() { Ok(said(&out.stdout)) } else { Err(said(&out.stderr)) }
        };
        let answer = ask();
        FOUND.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(file, Some(answer));
        wake();
    });
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runner_is_asked_once_for_each_text() {
        let dir = std::env::temp_dir().join(format!("openguitest-engines-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // It says what it was asked for.
        std::fs::write(dir.join("runner.ps1"), "\u{feff}$text = [Console]::In.ReadToEnd()\r\nWrite-Output \"2`t$($args -join ' ') $($text.Length)\"").unwrap();
        let ask = || problems(&dir, Language::VBScript, "Sub a\nx )\nEnd Sub").into_iter().map(|p| (p.line, p.text, p.fatal)).collect::<Vec<_>>();
        let first = ask();
        assert_eq!(first, [(2, "syntax svb 17".to_string(), true)]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ask(), first);
        assert!(follow(&dir, Language::VBScript, "Sub a\nx )\nEnd Sub", || {}).is_some_and(|p| p.len() == 1));
        // Without a runner nothing is said.
        assert!(problems(&dir, Language::JScript, "other").is_empty());
    }
}
