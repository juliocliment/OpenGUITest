//! Settings of the two programs: `key=value` by sections, written by hand and by the programs. A change only touches the
//! lines of its key: the comments and the rest stay as they are.

use std::path::{Path, PathBuf};

/// Where the settings of a program are, from its folder: in `conf`, with its name.
pub fn place(folder: &Path, program: &str) -> PathBuf {
    folder.join("conf").join(format!("{program}.ini"))
}

/// The one that comes with the program, with every setting explained: a new version changes it, and never that of who uses it.
pub fn example(file: &Path) -> PathBuf {
    file.with_extension("example.ini")
}

/// What a change begins with: what the file has or, while there is none, the example.
pub fn begun(file: &Path) -> String {
    let read = |f: &Path| std::fs::read(f).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    read(file).or_else(|| read(&example(file))).unwrap_or_default()
}

/// Writes them, with their folder when it is not there yet.
pub fn write(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, text)
}

/// Text with those values for a key, one in each line, or without it when there are none. They take the place of the ones it
/// has; if it has none, they go at the end of the section, which is made when it is not there.
pub fn with(text: &str, section: &str, key: &str, values: &[String]) -> String {
    let end = if text.contains("\r\n") || text.is_empty() { "\r\n" } else { "\n" };
    let mut lines: Vec<&str> = text.lines().collect();
    let is_key = |l: &str| !l.trim_start().starts_with([';', '#']) && l.split_once('=').is_some_and(|(k, _)| k.trim().trim_start_matches('\u{feff}').eq_ignore_ascii_case(key));
    let first = lines.iter().position(|l| is_key(l));
    lines.retain(|l| !is_key(l));
    let new: Vec<String> = values.iter().map(|v| format!("{key}={v}")).collect();
    let title = |l: &str| l.trim().trim_start_matches('\u{feff}').strip_prefix('[').and_then(|l| l.strip_suffix(']')).map(str::to_lowercase);
    let mut made = vec![];
    let at = first.unwrap_or_else(|| {
        let Some(i) = lines.iter().position(|l| title(l).is_some_and(|t| t == section.to_lowercase())) else {
            if !new.is_empty() {
                if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    made.push(String::new());
                }
                made.push(format!("[{section}]"));
            }
            return lines.len();
        };
        let next = lines[i + 1..].iter().position(|l| title(l).is_some()).map_or(lines.len(), |n| i + 1 + n);
        // Before the empty lines and the comments that belong to the section that comes.
        (i + 1..next).rev().find(|&n| !lines[n].trim().is_empty() && !lines[n].trim_start().starts_with([';', '#'])).map_or(i + 1, |n| n + 1)
    });
    let mut out: Vec<&str> = lines[..at].to_vec();
    out.extend(made.iter().chain(&new).map(String::as_str));
    out.extend(&lines[at..]);
    let mut out = out.join(end);
    if !out.is_empty() {
        out += end;
    }
    out
}

/// Lines with a key and a value: section, key and value, the first two in lower case.
pub fn values(text: &str) -> impl Iterator<Item = (String, String, &str)> {
    let mut section = String::new();
    text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with([';', '#'])).filter_map(move |l| {
        if let Some(s) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = s.to_lowercase();
            return None;
        }
        // One without a value is given all the same: whoever reads it says what is wrong.
        let (key, value) = l.split_once('=').unwrap_or((l, ""));
        Some((section.clone(), key.trim().to_lowercase(), value.trim()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(text: &str, section: &str, key: &str, values: &[&str]) -> String {
        with(text, section, key, &values.iter().map(|v| v.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn a_change_only_touches_its_lines() {
        let text = "; Mine\n[A]\n; about x\nx = 1\n\n; about B\n[B]\ny=2\n;z=3\n";
        assert_eq!(set(text, "a", "x", &["5"]), text.replace("x = 1", "x=5"));
        assert_eq!(set(text, "A", "w", &["6", "7"]), text.replace("x = 1\n", "x = 1\nw=6\nw=7\n"));
        assert_eq!(set(text, "B", "z", &["4"]), text.replace("y=2\n", "y=2\nz=4\n"));
        assert_eq!(set(text, "A", "x", &[]), text.replace("x = 1\n", ""));
        assert_eq!(set(text, "C", "n", &["1"]), format!("{text}\n[C]\nn=1\n"));
        assert_eq!((set(text, "C", "n", &[]).as_str(), set("", "C", "n", &["1"]).as_str()), (text, "[C]\r\nn=1\r\n"));
        // Where it is goes before where it should be.
        assert_eq!(set("[B]\r\nx=1\r\n", "A", "x", &["2"]), "[B]\r\nx=2\r\n");
    }

    #[test]
    fn a_new_file_begins_as_the_example() {
        let folder = std::env::temp_dir().join(format!("openguitest-ini-{}", std::process::id()));
        let file = place(&folder, "one");
        assert_eq!((begun(&file).as_str(), example(&file)), ("", folder.join("conf").join("one.example.ini")));
        write(&example(&file), "; about x\r\n;x=1\r\n").unwrap();
        assert_eq!(begun(&file), "; about x\r\n;x=1\r\n");
        // From then on it is that of who uses it, also when it is empty.
        write(&file, "").unwrap();
        assert_eq!(begun(&file), "");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_is_read() {
        let all: Vec<_> = values("\u{feff}a = 1\n; b=2\n[Ñu]\nC=x=y\nbad\n").collect();
        assert_eq!(all, [(String::new(), "a".into(), "1"), ("ñu".into(), "c".into(), "x=y"), ("ñu".into(), "bad".into(), "")]);
    }
}
