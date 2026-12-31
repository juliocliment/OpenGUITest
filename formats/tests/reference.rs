//! `docs/internals/reference`: the functions and the types of each part, taken from the comments of the code. It fails when they are not up to date; to write them again:
//! `$env:OPENGUITEST_REFERENCE = 1; cargo test -p openguitest-formats --test reference`

use std::fmt::Write;
use std::path::{Path, PathBuf};

/// Its page, where its code is and what it is. The agent of another kind of program is one line more.
const PARTS: [(&str, &str, &str); 7] = [
    ("formats", "formats/src", "The library that both programs share: how the files of TestComplete are, to read them and to change them."),
    ("runner", "runner/src", "`OpenGUITestRunner.exe`: runs the suites."),
    ("studio", "studio/src", "`OpenGUITestStudio.exe`: the editor. The files that begin with `ui` are the window; the others do not need it."),
    ("mcp", "mcp/src", "`OpenGUITestMcp.exe`: the bridge between an agent of AI and Studio."),
    ("agent-delphi", "agent/src", "`agent.dll`: what is loaded in the Delphi programs."),
    ("library", "library/src", "`library32.exe`: where the libraries of 32 bits of the scripts are loaded, and what the runner does for those of 64."),
    ("agent-java", "agent/java", "`agent.jar`: what is loaded in the programs of Java. `Agent` has all of JavaFX and what is common, `Swing` has what is of Swing and AWT, and `Swt`, what is of SWT: here is what each one has inside, by its parts."),
];

/// Kinds of things that are listed, in their order inside of a line.
const ITEMS: [&str; 8] = ["fn ", "struct ", "enum ", "trait ", "const ", "static ", "type ", "unsafe fn "];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    all.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    for p in all {
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs" || e == "java") && !p.file_stem().unwrap().to_string_lossy().ends_with("tests") {
            out.push(p);
        }
    }
}

/// What a line declares for the others, without its visibility.
fn declared(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("pub")?;
    let rest = if let Some(r) = rest.strip_prefix('(') { r.split_once(')')?.1 } else { rest }.strip_prefix(' ')?;
    let plain = rest.strip_prefix("const fn ").map_or(rest, |_| &rest[6..]);
    ITEMS.iter().any(|i| plain.starts_with(i)).then_some(plain)
}

/// Up to where its contents begin, in one line.
fn signature(lines: &[&str], i: usize, first: &str) -> String {
    let mut out = first.to_string();
    let mut n = i;
    let done = |t: &str| t.trim_end().ends_with(['{', ';', '}']) || t.contains(" = ");
    while !done(&out) && n + 1 < lines.len() {
        n += 1;
        out = format!("{} {}", out.trim_end(), lines[n].trim());
    }
    if let Some(at) = out.find(" = ").filter(|_| out.starts_with("const ") || out.starts_with("static ")) {
        out.truncate(at);
    }
    out.split(" {").next().unwrap().trim_end().trim_end_matches([';', ',']).to_string()
}

/// What a file of Java has: its classes and its methods, whoever can use them, below the title of their part (`// ---- Title ----`).
fn java(text: &str, out: &mut String) {
    let lines: Vec<&str> = text.lines().collect();
    let (mut doc, mut inside, mut title) = (Vec::new(), false, None);
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if inside || t.starts_with("/**") {
            let said = t.trim_start_matches("/**").trim_end_matches("*/").trim_start_matches('*').trim();
            doc.extend((!said.is_empty()).then_some(said));
            inside = !t.ends_with("*/");
            continue;
        }
        if let Some(name) = t.strip_prefix("// ---- ").and_then(|t| t.strip_suffix(" ----")) {
            title = Some(name.trim_end_matches('.'));
        }
        // Those of the class of the file, and not what is inside of another one.
        let depth = l.len() - l.trim_start().len();
        let own = ["public ", "private ", "static ", "protected "].iter().any(|v| t.starts_with(v));
        let kind = own && !t.split('(').next().unwrap().contains('=') && (t.contains('(') || t.contains(" class ") || t.contains(" interface ")) && !t.ends_with(';');
        if depth == 0 && kind {
            write!(out, "\n{}\n", doc.join(" ")).unwrap();
        } else if depth == 4 && kind {
            if let Some(name) = title.take() {
                write!(out, "\n\n**{name}**\n").unwrap();
            }
            let words = signature(&lines, i, t);
            let plain = words.trim_start_matches("public ").trim_start_matches("private ").trim_start_matches("static ").trim_start_matches("final ");
            write!(out, "\n- `{plain}`{}", if doc.is_empty() { String::new() } else { format!(": {}", doc.join(" ")) }).unwrap();
        }
        if !t.starts_with('@') {
            doc.clear();
        }
    }
    out.push('\n');
}

fn write(part: &str, code: &str, about: &str, root: &Path) -> String {
    let home = root.join(code);
    let mut files = Vec::new();
    sources(&home, &mut files);
    let mut out = format!("# Reference: {part}\n\n{about}\n\nMade from the comments of the code by `formats/tests/reference.rs`: it is not changed by hand.{}\n", if code.ends_with("java") { "" } else { " Only what a file offers to the others." });
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
        if f.extension().is_some_and(|e| e == "java") {
            write!(out, "\n## {}\n", f.strip_prefix(&home).unwrap().to_string_lossy().replace('\\', "/")).unwrap();
            java(&text, &mut out);
            continue;
        }
        // The tests that are at the end of a file.
        let text = text.split("\n#[cfg(test)]\nmod ").next().unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let head: Vec<&str> = lines.iter().take_while(|l| l.starts_with("//!")).map(|l| l[3..].trim_end()).map(|l| l.strip_prefix(' ').unwrap_or(l)).collect();
        write!(out, "\n## {}\n", f.strip_prefix(&home).unwrap().to_string_lossy().replace('\\', "/")).unwrap();
        if !head.is_empty() {
            // Lines with more spaces are examples.
            let examples = head.iter().any(|l| l.starts_with("  "));
            if examples { write!(out, "\n```text\n{}\n```\n", head.join("\n").trim()) } else { write!(out, "\n{}\n", head.join("\n").trim()) }.unwrap();
        }
        let (mut doc, mut owner, mut told) = (Vec::new(), String::new(), String::new());
        for (i, l) in lines.iter().enumerate() {
            let t = l.trim();
            if let Some(d) = t.strip_prefix("///") {
                doc.push(d.trim());
                continue;
            }
            if l.starts_with("impl") {
                let name = l.trim_end_matches('{').trim().trim_start_matches("impl").trim();
                owner = if name.contains(" for ") { String::new() } else { name.rsplit("> ").next().unwrap_or(name).to_string() };
            } else if *l == "}" {
                owner.clear();
            }
            if let Some(d) = declared(l) {
                if owner != told {
                    let title = if owner.is_empty() { "In the file".into() } else { format!("`{owner}`") };
                    write!(out, "\n\n**{title}**\n").unwrap();
                    told = owner.clone();
                }
                let said = doc.join(" ");
                write!(out, "\n- `{}`{}", signature(&lines, i, d), if said.is_empty() { String::new() } else { format!(": {said}") }).unwrap();
            }
            if !t.starts_with("#[") {
                doc.clear();
            }
        }
        out.push('\n');
    }
    // One empty line between two blocks, and none inside of a list.
    let mut clean = String::new();
    let all: Vec<&str> = out.lines().collect();
    for (i, l) in all.iter().enumerate() {
        let before = clean.lines().last().unwrap_or("");
        if l.is_empty() && (before.is_empty() || before.starts_with("- ") && all.get(i + 1).is_some_and(|n| n.starts_with("- "))) {
            continue;
        }
        if l.starts_with("- ") && !before.is_empty() && !before.starts_with("- ") {
            clean.push('\n');
        }
        clean.push_str(l);
        clean.push('\n');
    }
    clean
}

#[test]
fn the_reference_is_up_to_date() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let folder = root.join("docs/internals/reference");
    let again = std::env::var_os("OPENGUITEST_REFERENCE").is_some();
    for (part, code, about) in PARTS {
        let (file, now) = (folder.join(format!("{part}.md")), write(part, code, about, &root));
        if again {
            std::fs::write(&file, &now).unwrap();
        }
        let there = std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n");
        assert!(there == now, "{} is not up to date: $env:OPENGUITEST_REFERENCE = 1; cargo test -p openguitest-formats --test reference", file.display());
    }
    // One that nobody makes any more would stay as it was.
    let known = |f: &Path| PARTS.iter().any(|p| f.file_stem().is_some_and(|s| s == p.0));
    let lost: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).filter(|f| !known(f)).collect();
    assert!(lost.is_empty(), "nobody makes {lost:?}");
}
