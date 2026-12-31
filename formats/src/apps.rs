//! Programs that a project opens (`.tcTAs`): `TestedApps.X`. As in the other lists, whole lines move and a
//! value changes only its text.

use crate::edit::{child, elements, read};
use crate::keyword::{Field, Format};
use crate::lists::{put, take, valid_test_name};
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;
use std::path::{Path, PathBuf};

type P<T> = Result<T, String>;

/// Positions of the values of a program.
pub const NAME: usize = 0;
pub const PROGRAM: usize = 1;
pub const FOLDER: usize = 2;
pub const PARAMETERS: usize = 3;
pub const WORK_FOLDER: usize = 4;
pub const COUNT: usize = 5;

/// The way to open a program that does nothing else.
pub const SIMPLE: &str = "Simple";

/// Whether `TestedApps.RunAll` opens it.
pub(crate) fn launched(app: Node) -> bool {
    child(app, "config").and_then(|c| c.attribute("enabled")) != Some("False")
}

/// The way to open it that is chosen: `Simple`, `RunAs`, `Debug` or `Profile`.
pub(crate) fn mode(app: Node) -> String {
    child(app, "config").and_then(|c| child(c, "runModeParams")).and_then(|m| m.attribute("activeRunMode")).filter(|m| !m.is_empty()).unwrap_or(SIMPLE).into()
}

/// Values of a program that can be changed: name, file, folder, parameters, working folder and times.
/// Users and passwords are not read.
pub(crate) fn fields(app: Node, offset: usize) -> Option<Vec<Field>> {
    let config = child(app, "config")?;
    let modes: Vec<Node> = child(config, "runModeParams").into_iter().flat_map(elements).collect();
    // The program is in the simple mode. Its parameters are in every mode, and TestComplete writes them all.
    let simple = *modes.iter().find(|m| m.attribute("name") == Some("Simple"))?;
    let shared = |a: &str| {
        let Some(mut f) = Field::attribute(simple, offset, a, a, Format::Text) else { return Field::missing(a) };
        for m in modes.iter().filter(|m| **m != simple && m.attribute(a) == simple.attribute(a)) {
            f.copied(*m, offset, a, "%");
        }
        f
    };
    let own = |n: Node, a: &str, format| Field::attribute(n, offset, a, a, format).unwrap_or_else(|| Field::missing(a));
    // Without a name or a program it is nothing that a test can open.
    Some(vec![
        Field::attribute(config, offset, "nodeName", "nodeName", Format::Text)?, Field::attribute(simple, offset, "fileName", "fileName", Format::Text)?,
        own(simple, "filePath", Format::Text), shared("parameters"), shared("workFolder"), own(config, "count", Format::Int),
    ])
}

/// Folder and file of a program together, as people write a path. TestComplete keeps them apart.
pub(crate) fn whole(fields: &[Field]) -> Field {
    let mut out = fields[PROGRAM].clone();
    (out.name, out.value) = ("path".into(), format!("{}{}", fields[FOLDER].value, fields[PROGRAM].value));
    out
}

/// Another path for a program, written by hand.
pub fn set_whole(fields: &[Field], path: &str) -> P<Vec<Edit>> {
    // Copied from the Explorer, it comes between quotes.
    let path = path.trim().trim_matches('"');
    let (folder, file) = path.split_at(path.rfind(['\\', '/']).map_or(0, |i| i + 1));
    if file.trim().is_empty() {
        return Err(t!("the program is missing").into());
    }
    let mut edits = Vec::new();
    for (i, value) in [(PROGRAM, file), (FOLDER, folder)] {
        if fields[i].value != value {
            edits.extend(fields[i].set(value)?);
        }
    }
    Ok(edits)
}

/// Whether a program of the list can be called so.
pub fn check_name(taken: &[&str], name: &str) -> P<()> {
    let name = valid_test_name(name).map_err(|e| e.replace("test", "programa"))?;
    if taken.iter().any(|t| t.eq_ignore_ascii_case(name)) { Err(tf!("there is already a program called {name}"; name = name)) } else { Ok(()) }
}

fn list<'a, 'b>(root: Node<'a, 'b>) -> P<Node<'a, 'b>> {
    child(root, "children").ok_or(t!("list of programs with an unknown form").into())
}

/// A program at the end of the list, as TestComplete writes it.
pub fn add(doc: &Doc, name: &str, program: &str, folder: &str, id: &str) -> P<Vec<Edit>> {
    let text = format!(
        "<child key=\"{id}\">\n\t<config nodeName=\"{}\" autorunOnRecording=\"False\" enabled=\"True\" count=\"1\" useFeaturedRuntimeObject=\"True\" userChangeName=\"False\">\n\
        \t\t<runModeParams activeRunMode=\"Simple\">\n\
        \t\t\t<param name=\"RunAs\" parameters=\"\" workFolder=\"\" userName=\"\" password=\"\" domain=\"\" />\n\
        \t\t\t<param name=\"Profile\" parameters=\"\" workFolder=\"\" useProject=\"False\" projectFileName=\"\" overrideProfiler=\"False\" profilerName=\"\" profileRunMode=\"Silent\" AQtimeVersion=\"0\" forceRunMode=\"False\" />\n\
        \t\t\t<param name=\"Debug\" parameters=\"\" workFolder=\"\" />\n\
        \t\t\t<param name=\"Simple\" fileName=\"{}\" filePath=\"{}\" parameters=\"\" workFolder=\"\" />\n\
        \t\t</runModeParams>\n\t</config>\n\t<testData />\n\t<data />\n</child>",
        escape(name), escape(program), escape(folder),
    );
    read(doc, |root, lines| Ok(put(doc, lines, list(root)?, usize::MAX, &text)))
}

/// The same program again, below, with another name.
pub fn duplicate(doc: &Doc, index: usize, name: &str, id: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let all = list(root)?;
        let app = elements(all).nth(index).ok_or(t!("that program is no longer there"))?;
        let range = lines.of(app);
        let mut text = lines.text[range.clone()].to_string();
        let config = child(app, "config").ok_or(t!("program with an unknown form"))?;
        // From the end, so that the first one does not move the other.
        for (n, attribute, value) in [(config, "nodeName", escape(name)), (app, "key", id.to_string())] {
            let at = n.attribute_node(attribute).ok_or(t!("program with an unknown form"))?.range_value();
            text.replace_range(at.start + lines.offset - range.start..at.end + lines.offset - range.start, &value);
        }
        Ok(vec![Edit { range: range.end..range.end, text }])
    })
}

pub fn remove(doc: &Doc, index: usize) -> P<Vec<Edit>> {
    read(doc, |root, lines| take(doc, lines, list(root)?, index..index + 1))
}

/// An environment variable with a folder.
pub type Root<'a> = Option<(&'a str, &'a Path)>;

/// A text with its environment variables. Those that Windows does not know stay as they are written.
pub fn expanded(text: &str, root: Root) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        let Some((name, tail)) = after.split_once('%') else {
            out.push('%');
            rest = after;
            continue;
        };
        match root.filter(|r| name.eq_ignore_ascii_case(r.0)).map(|r| r.1.display().to_string()).or_else(|| std::env::var(name).ok()) {
            Some(v) => out.push_str(&v),
            None => out.push_str(&format!("%{name}%")),
        }
        rest = tail;
    }
    out + rest
}

/// The variables that a path or some parameters name and Windows does not have, once each. In `100%` or in the `%1 %2` of a script there is none.
pub fn undefined(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut rest = text;
    while let Some((_, after)) = rest.split_once('%') {
        let named = after.split_once('%').filter(|(n, _)| !n.is_empty() && n.trim() == *n && !n.contains(['\\', '/', ':', '"', '=']));
        let Some((name, tail)) = named else {
            rest = after;
            continue;
        };
        if std::env::var_os(name).is_none() && !out.iter().any(|o| o.eq_ignore_ascii_case(name)) {
            out.push(name.into());
        }
        rest = tail;
    }
    out
}

/// The variable with which the folders of other programs are written, if Windows knows it: the first one.
pub fn used_variable<'a>(folders: impl Iterator<Item = &'a str>) -> Option<(String, PathBuf)> {
    folders.filter_map(|f| f.strip_prefix('%')?.split_once('%')).find_map(|(name, _)| Some((name.to_string(), PathBuf::from(std::env::var_os(name)?))))
}

/// File name and folder of a program, as they are written: from that variable when it is inside.
pub fn written(program: &Path, root: Root) -> (String, String) {
    let file = program.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let folder = program.parent().unwrap_or(Path::new("")).to_path_buf();
    let inside = root.and_then(|(variable, r)| {
        let (f, r) = (folder.display().to_string(), r.display().to_string());
        let r = r.trim_end_matches('\\');
        (f.len() >= r.len() && f.is_char_boundary(r.len()) && f[..r.len()].eq_ignore_ascii_case(r) && (f.len() == r.len() || f[r.len()..].starts_with('\\')))
            .then(|| format!("%{variable}%{}", &f[r.len()..]))
    });
    let folder = inside.unwrap_or_else(|| folder.display().to_string());
    (file, format!("{}\\", folder.trim_end_matches('\\')))
}

/// Those that Windows always has, from the most particular one. `ProgramFiles` and `CommonProgramFiles` are not here: they are one folder for the programs of 32
/// bits, as TestComplete may be, and another one for those of 64.
pub const KNOWN: [&str; 11] = ["LocalAppData", "AppData", "UserProfile", "Public", "ProgramData", "CommonProgramW6432", "CommonProgramFiles(x86)", "ProgramW6432", "ProgramFiles(x86)", "SystemRoot", "AllUsersProfile"];

/// The variables that mean a folder, of those names and `KNOWN`, as Windows has them now. Those of a whole drive or of temporary files say nothing of a program.
pub fn folder_variables(others: impl IntoIterator<Item = String>) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = vec![];
    for name in KNOWN.iter().map(|k| k.to_string()).chain(others) {
        let not = ["TEMP", "TMP", "ProgramFiles", "CommonProgramFiles"].iter().any(|n| name.eq_ignore_ascii_case(n)) || out.iter().any(|o| o.0.eq_ignore_ascii_case(&name));
        let folder = std::env::var_os(&name).map(PathBuf::from).filter(|f| f.is_absolute() && f.parent().is_some() && f.is_dir());
        if let Some(f) = folder.filter(|_| !not) {
            out.push((name, f));
        }
    }
    out
}

/// File name and folder of a program from the variable that says the most of its path, when it is inside of some.
pub fn shortened(program: &Path, variables: &[(String, PathBuf)]) -> Option<(String, String)> {
    let long = |f: &Path| f.to_string_lossy().trim_end_matches('\\').len();
    let all = variables.iter().map(|(name, folder)| (long(folder), written(program, Some((name, folder))))).filter(|(_, w)| w.1.starts_with('%'));
    // With two that are the same folder, the first one.
    all.reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|a| a.1)
}

/// Whether a folder says its drive, and so it is only that of this computer.
pub fn fixed(folder: &str) -> bool {
    folder.trim_start().get(1..2) == Some(":")
}

/// A folder of a program. One that does not say its drive begins where the list of programs is.
pub fn placed(list: &Path, folder: &str, root: Root) -> String {
    let whole = expanded(folder, root);
    if whole.is_empty() || whole.starts_with(['\\', '/']) || whole.get(1..2) == Some(":") || whole.starts_with('%') {
        return whole;
    }
    crate::suite::resolve(list, &whole).display().to_string()
}

/// The program that a folder and a file name mean, in the list of a file. As TestComplete does, one that is not there is looked for from the folder of
/// the project, `home`.
pub fn located(list: &Path, home: Option<&Path>, folder: &str, program: &str, root: Root) -> PathBuf {
    let program = expanded(program, root);
    let first = Path::new(&placed(list, folder, root)).join(&program);
    let second = home.map(|h| Path::new(&placed(&h.join("x"), folder, root)).join(&program));
    match second {
        Some(s) if s != first && !first.is_file() && s.is_file() => s,
        _ => first,
    }
}

/// The same as `written`, but from the list when the program is in the folder of the project: it can be taken to another place.
pub fn written_near(list: &Path, home: &Path, program: &Path, root: Root) -> (String, String) {
    let (file, folder) = written(program, root);
    let inside = |p: &Path| p.ancestors().skip(1).any(|a| a.as_os_str().eq_ignore_ascii_case(home.as_os_str()));
    if folder.starts_with('%') || !inside(program) {
        return (file, folder);
    }
    let way = crate::lists::relative(list, program.parent().unwrap_or(home));
    (file, format!("{}\\", if way.is_empty() { "." } else { &way }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_to_open_a_program_is_read() {
        let of = |chosen: &str| {
            let text = format!("<child><config nodeName=\"App\">{chosen}<param name=\"Simple\" fileName=\"a.exe\" /></runModeParams></config></child>");
            let doc = roxmltree::Document::parse(&text).unwrap();
            (mode(doc.root_element()), fields(doc.root_element(), 0).is_some())
        };
        assert_eq!(of("<runModeParams activeRunMode=\"RunAs\">"), ("RunAs".into(), true));
        assert_eq!(of("<runModeParams>"), ("Simple".into(), true));
    }

    #[test]
    fn paths_go_and_come_back() {
        let root = ("Home", Path::new(r"D:\Repo"));
        assert_eq!(written(Path::new(r"d:\repo\App\App.exe"), Some(root)), ("App.exe".into(), r"%Home%\App\".into()));
        assert_eq!(written(Path::new(r"D:\Repository\a.bat"), Some(root)).1, r"D:\Repository\");
        assert_eq!(written(Path::new(r"C:\a.bat"), None), ("a.bat".into(), r"C:\".into()));
        let list = Path::new(r"C:\p\TestedApps\TestedApps.tcTAs");
        assert_eq!(located(list, None, r"%home%\App\", "App.exe", Some(root)), Path::new(r"D:\Repo\App\App.exe"));
        assert_eq!(located(list, None, r"..\..\bin\", "App.exe", None), Path::new(r"C:\bin\App.exe"));
        // Windows looks for it.
        assert_eq!(located(list, None, "", "notepad.exe", None), Path::new("notepad.exe"));
        // Inside of the project, from the list; what is not there is looked for from the project.
        assert_eq!(written_near(list, Path::new(r"C:\P"), Path::new(r"C:\p\Bin\a.exe"), None), ("a.exe".into(), r"..\Bin\".into()));
        assert_eq!(written_near(list, Path::new(r"C:\p"), Path::new(r"C:\other\a.exe"), None).1, r"C:\other\");
        assert_eq!(written_near(list, Path::new(r"C:\p"), Path::new(r"C:\p\TestedApps\a.exe"), None).1, r".\");
        let home = std::env::temp_dir().join(format!("openguitest-apps-{}", std::process::id()));
        std::fs::create_dir_all(home.join("Bin")).unwrap();
        std::fs::write(home.join("Bin/a.exe"), "").unwrap();
        let list = home.join("TestedApps").join("TestedApps.tcTAs");
        for folder in [r"..\Bin\", r"Bin\"] {
            assert!(located(&list, Some(&home), folder, "a.exe", None).is_file(), "{folder}");
        }
        assert_eq!(located(&list, Some(&home), r"Bin\", "none.exe", None), home.join(r"TestedApps\Bin\none.exe"));
        std::fs::remove_dir_all(home).unwrap();
        assert_eq!(expanded("100% %NoSuchThing% x", None), "100% %NoSuchThing% x");
        // The variable that says the most; with the same folder, the first one. What only begins with the same letters is outside.
        let all = [("Home", r"C:\Homes\Me"), ("Local", r"C:\Homes\Me\AppData\Local\"), ("Again", r"C:\Homes\Me\AppData\Local")].map(|(n, f)| (n.to_string(), PathBuf::from(f)));
        let short = |p: &str| shortened(Path::new(p), &all).map(|s| s.1);
        assert_eq!(short(r"c:\homes\me\appdata\local\Tree\app-3\Tree.exe").unwrap(), r"%Local%\Tree\app-3\");
        assert_eq!((short(r"C:\Homes\Me\a.exe").unwrap(), short(r"C:\Homes\Meg\a.exe"), short(r"D:\a.exe")), (r"%Home%\".into(), None, None));
        assert!(fixed(r"C:\a\") && !fixed(r"%Home%\") && !fixed(r"..\Bin\") && !fixed(""));
        // Only those that there are, and none that is another folder for the programs of 32 bits.
        let there = folder_variables(["NoSuchThing", "TEMP", "ProgramFiles", "PATH", "SystemDrive", "windir"].map(String::from));
        let has = |n: &str| there.iter().any(|v| v.0 == n);
        assert!(has("LocalAppData") && has("SystemRoot") && has("windir") && !["NoSuchThing", "TEMP", "ProgramFiles", "PATH", "SystemDrive"].iter().any(|n| has(n)), "{there:?}");
        assert_eq!(undefined(r"%NoSuchThing%\%SystemRoot%\%nosuchthing%\%Other One%\a.exe"), ["NoSuchThing", "Other One"]);
        assert!(["", "100% sure", "50% of 100%", "%1 %2", r"C:\a%b\c%d", "%%", "%SystemRoot%"].iter().all(|t| undefined(t).is_empty()));
        let used = used_variable(["C:\\a", "%NoSuchThing%\\a", "%SystemRoot%\\b"].into_iter()).unwrap();
        assert_eq!((used.0.as_str(), used.1.is_dir()), ("SystemRoot", true));
    }
}
