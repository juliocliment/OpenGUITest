//! What there is around a suite. Nobody says where the suites are: it is found out from the one that is open, looking in its folder and, at
//! most, in the two above, while there is something there that has to do with it.

use crate::suite::{file_id, has_extension, listed};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How many folders it goes up.
const LEVELS: usize = 2;
/// How deep the projects are looked for in the folder of the suites: loose in it, in one of their own, or in one deeper.
const DEEP: usize = 3;
/// With more folders than this inside, it is not a folder of suites but something much bigger.
const MOST: usize = 4000;
/// Where nothing of a suite is looked for: what is there grows by itself, and has many folders.
const SKIPPED: [&str; 4] = ["log", "visualizer", "node_modules", "$recycle.bin"];

/// The suites and the projects that there are in some place.
#[derive(Default)]
pub struct Found {
    pub suites: Vec<PathBuf>,
    pub projects: Vec<PathBuf>,
}

/// Nothing when there are too many folders.
fn scan(top: &Path, deep: usize) -> Option<Found> {
    let mut out = Found::default();
    let (mut folders, mut count) = (vec![top.to_path_buf()], 0);
    for left in (0..deep).rev() {
        let mut next = Vec::new();
        for e in folders.iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            let path = e.path();
            if kind.is_file() {
                if has_extension(&path, "pjs") {
                    out.suites.push(path);
                } else if has_extension(&path, "mds") {
                    out.projects.push(path);
                }
            } else if left > 0 && kind.is_dir() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                // What a project keeps to compare with is not of the suite, even when it is a project.
                let stored = name == "files" && path.parent().and_then(Path::file_name).is_some_and(|p| p.eq_ignore_ascii_case("stores"));
                if !stored && !name.starts_with('.') && !SKIPPED.contains(&name.as_str()) {
                    next.push(path);
                }
            }
        }
        count += next.len();
        if count > MOST {
            return None;
        }
        folders = next;
    }
    out.suites.sort();
    out.projects.sort();
    Some(out)
}

/// The files that a suite or a project names, and those that they name.
fn named(file: &Path) -> Vec<PathBuf> {
    let (mut out, mut pending) = (Vec::new(), vec![file.to_path_buf()]);
    while let Some(f) = pending.pop() {
        for l in listed(&f).unwrap_or_default() {
            if ["mds", "tcKDT", "tcScript", "tcStores", "tcTbls"].iter().any(|e| has_extension(&l.path, e)) && !out.contains(&l.path) {
                pending.push(l.path.clone());
            }
            out.push(l.path);
        }
    }
    out
}

/// Folders of Windows and of the user, that hold everything: a suite may be in one, but nothing that is there has to do with it.
fn too_far(folder: &Path) -> bool {
    let id = file_id(folder);
    let own = ["USERPROFILE", "PUBLIC", "TEMP", "TMP", "SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "APPDATA", "LOCALAPPDATA"];
    folder.parent().is_none() || own.iter().filter_map(std::env::var_os).any(|f| file_id(Path::new(&f)).starts_with(&id))
}

/// The folder that has a suite, or a project, and what goes with it.
pub fn home(file: &Path) -> PathBuf {
    static KNOWN: Mutex<Option<HashMap<PathBuf, (Instant, PathBuf)>>> = Mutex::new(None);
    // It is asked for many times in a row, and what there is may change.
    const LASTS: Duration = Duration::from_secs(5);
    fn keep(id: PathBuf, home: PathBuf) {
        KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(id, (Instant::now(), home));
    }
    let id = file_id(file);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((since, home)) = known.get_or_insert_default().get_mut(&id) {
        let home = home.clone();
        if since.elapsed() >= LASTS {
            // It is looked for again apart: who asks may be drawing a window, and it can take long.
            *since = Instant::now();
            let file = file.to_path_buf();
            std::thread::spawn(move || keep(id, find_home(&file)));
        }
        return home;
    }
    drop(known);
    let home = find_home(file);
    keep(id, home.clone());
    home
}

fn find_home(file: &Path) -> PathBuf {
    let Some(own) = file.parent() else { return PathBuf::new() };
    let names: Vec<PathBuf> = named(file).iter().map(|f| file_id(f)).collect();
    let much = |f: &Found| f.suites.len() + f.projects.len();
    let (mut best, mut has) = (own, scan(own, DEEP).as_ref().map_or(0, much));
    let mut below = own;
    for level in 1..=LEVELS {
        let Some(folder) = below.parent() else { break };
        // What is out of the repository is something else.
        if too_far(folder) || below.join(".git").exists() {
            break;
        }
        let Some(found) = scan(folder, deep(level)) else { break };
        let (inside, before) = (file_id(folder), file_id(best));
        let needed = names.iter().any(|n| n.starts_with(&inside) && !n.starts_with(&before));
        // Only when there is something more in it.
        if needed || much(&found) > has {
            (best, has) = (folder, much(&found));
        }
        below = folder;
    }
    best.to_path_buf()
}

/// From the second folder, what was found from the first one is one deeper.
fn deep(level: usize) -> usize {
    DEEP + level.saturating_sub(1)
}

/// The suites and the projects around a suite or a project.
pub fn around(file: &Path) -> Found {
    let home = home(file);
    let level = file.parent().into_iter().flat_map(Path::ancestors).position(|a| a == home).unwrap_or(1);
    scan(&home, deep(level)).unwrap_or_default()
}

/// The suites around a folder, for who is in it.
pub fn suites_from(folder: &Path) -> Vec<PathBuf> {
    around(&folder.join("_.pjs")).suites
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "<Root>\n\t<children>\n\t\t<child name=\"X\" key=\"{1}\" path=\"WAY\" />\n\t</children>\n</Root>\n";

    fn place(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let top = std::env::temp_dir().join(format!("openguitest-around-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        for (file, way) in files {
            let path = top.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, LIST.replace("WAY", way)).unwrap();
        }
        top
    }

    #[test]
    fn it_goes_up_only_while_there_is_something() {
        let rest = |top: &Path, home: PathBuf| home.strip_prefix(top).unwrap().to_string_lossy().replace('\\', "/");
        let of = |top: &Path, file: &str| rest(top, find_home(&top.join(file)));
        // Next to others, as usual. What is above has nothing.
        let top = place("usual", &[("Test/GUI/S1/S1.pjs", r"..\P\P.mds"), ("Test/GUI/P/P.mds", "a"), ("Test/GUI/S2/S2.pjs", "a"), ("Other/x.txt", "a")]);
        assert_eq!(of(&top, "Test/GUI/S1/S1.pjs"), "Test/GUI");
        assert_eq!(around(&top.join("Test/GUI/S1/S1.pjs")).suites.len(), 2);
        let top = place("stored", &[("g/S/S.pjs", r"..\P\P.mds"), ("g/P/P.mds", "a"), ("g/P/Stores/Files/Copy.mds", "a"), ("g/files/F/F.mds", "a")]);
        assert_eq!(scan(&top.join("g"), 4).unwrap().projects.len(), 2);
        // Alone, it stays in its folder, although there are other things around.
        let top = place("alone", &[("a/b/S/S.pjs", "S.mds"), ("a/b/S/S.mds", "a"), ("a/b/notes.txt", "a")]);
        assert_eq!(of(&top, "a/b/S/S.pjs"), "a/b/S");
        // The second one, when the projects are apart, or when something of them is there.
        let top = place("apart", &[("w/suites/S/S.pjs", r"..\..\projects\P\P.mds"), ("w/projects/P/P.mds", "a")]);
        assert_eq!(of(&top, "w/suites/S/S.pjs"), "w");
        let top = place("common", &[("w/g/S/S.pjs", "S.mds"), ("w/g/S/S.mds", "K.tcKDT"), ("w/g/S/K.tcKDT", r"..\..\common\T.tcKDTest"), ("w/common/T.tcKDTest", "a")]);
        assert_eq!(of(&top, "w/g/S/S.pjs"), "w");
        // Never a third one, nor out of the repository.
        let top = place("far", &[("w/x/y/S/S.pjs", "a"), ("w/P/P.mds", "a")]);
        assert_eq!(of(&top, "w/x/y/S/S.pjs"), "w/x/y/S");
        let top = place("repository", &[("w/r/S/S.pjs", "a"), ("w/r/.git/HEAD", "a"), ("w/P/P.mds", "a")]);
        assert_eq!(of(&top, "w/r/S/S.pjs"), "w/r/S");
        assert!(too_far(&std::env::temp_dir()) && too_far(Path::new(r"C:\")) && !too_far(&top));
    }
}
