//! Changes this program for a later version: its zip is taken from the page of the project, compared with the hash that GitHub gives of it, left next to the
//! program and, when it is going to be opened again, put in its place. If something cannot be changed, everything goes back to how it was.

use crate::updates::{self, REPOSITORY};
use openguitest_formats::spreadsheet::unzip;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

/// The program that has to be in a version, and is opened again.
pub const PROGRAM: &str = "OpenGUITestStudio.exe";
/// Where the new files wait, inside of the folder of the program: in the same disk they only have to be moved.
const WAITING: &str = ".update";
/// One of these has some 16 MB.
const MOST: usize = 200 << 20;

/// How much has come, and how much there is.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub all: AtomicU64,
}

type Files = Vec<(PathBuf, Vec<u8>)>;

/// The hash of a file, as it is written.
fn hash(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    let n = u32::try_from(data.len()).unwrap_or(u32::MAX);
    // SAFETY: both sizes are those of what is given; the algorithm is one of those that Windows has always open.
    let failed = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), n, out.as_mut_ptr(), 32) };
    if failed == 0 { out.iter().map(|b| format!("{b:02x}")).collect() } else { String::new() }
}

/// The name of the zip of a version.
fn zip_of(version: &str) -> String {
    format!("OpenGUITest-{version}-windows-x64.zip")
}

/// Size and hash of the zip of a version, in what GitHub says of it. Without a hash it is not known whether it is right: it is not taken.
fn told(body: &[u8], version: &str) -> Option<(u64, String)> {
    let all: serde_json::Value = serde_json::from_slice(body).ok()?;
    let one = all["assets"].as_array()?.iter().find(|a| a["name"] == zip_of(version).as_str())?;
    let hash = one["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    Some((one["size"].as_u64()?, hash)).filter(|(_, h)| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// What a version has, by its path in the folder of the program. They are in a folder with its name. Nothing goes out of there, and what somebody has
/// chosen, that is not in a version, is not touched either.
fn files(zip: &[u8], version: &str) -> Result<Files, String> {
    let bad = |what: &str| tf!("what has been downloaded is not right: {}", what);
    let mut out = vec![];
    for (name, data) in unzip(zip).ok_or_else(|| bad("zip"))? {
        let name = name.replace('\\', "/");
        let Some((_, path)) = name.split_once('/').filter(|n| !n.1.is_empty() && !name.ends_with('/')) else { continue };
        let path = PathBuf::from(path);
        let inside = path.components().all(|c| matches!(c, Component::Normal(n) if !n.to_string_lossy().contains(':')));
        let chosen = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) && !path.to_string_lossy().to_lowercase().ends_with(".example.ini");
        if !inside || chosen {
            return Err(bad(&name));
        }
        out.push((path, data));
    }
    let of = |name: &str| out.iter().find(|f| f.0 == Path::new(name)).map(|f| &f.1);
    // The versions of before look for it out of any folder.
    if !of("docs/version.txt").or(of("version.txt")).is_some_and(|t| String::from_utf8_lossy(t).trim().ends_with(&format!(" {version}"))) {
        return Err(bad("version.txt"));
    }
    if let Some(missing) = [PROGRAM, "runner.exe"].iter().find(|n| of(n).is_none_or(|d| !d.starts_with(b"MZ"))) {
        return Err(bad(missing));
    }
    out.sort();
    Ok(out)
}

/// Leaves next to the program what a version changes in it.
fn leave(folder: &Path, files: &Files) -> Result<(), String> {
    let to = folder.join(WAITING);
    let wrong = |e: std::io::Error| tf!("it was not possible to write in {}: {}", folder.display(), e);
    if to.is_dir() {
        std::fs::remove_dir_all(&to).map_err(wrong)?;
    }
    std::fs::create_dir(&to).map_err(wrong)?;
    for (path, data) in files {
        if std::fs::read(folder.join(path)).is_ok_and(|now| now == *data) {
            continue;
        }
        let file = to.join(path);
        std::fs::create_dir_all(file.parent().unwrap_or(&to)).map_err(wrong)?;
        std::fs::write(&file, data).map_err(wrong)?;
    }
    Ok(())
}

/// Takes a version and leaves it ready. It waits for the network: never in the thread of the window.
pub fn prepare(folder: &Path, version: &str, progress: &Progress) -> Result<(), String> {
    let wrong = |code| tf!("it was not possible to connect (error {})", code);
    let (status, body) = updates::get("api.github.com", &format!("/repos/{REPOSITORY}/releases/tags/v{version}"), 1 << 20, None).map_err(wrong)?;
    if status != 200 {
        return Err(tf!("GitHub answered {}", status));
    }
    let (size, right) = told(&body, version).ok_or(t!("its page does not have the program, or does not say how to check it"))?;
    progress.all.store(size, Ordering::Relaxed);
    // The address is ours, and not one that comes in the answer.
    let (status, zip) = updates::get("github.com", &format!("/{REPOSITORY}/releases/download/v{version}/{}", zip_of(version)), MOST, Some(&progress.done)).map_err(wrong)?;
    if status != 200 {
        return Err(tf!("GitHub answered {}", status));
    }
    if hash(&zip) != right {
        return Err(t!("what has been downloaded is not what was published: it is not used").into());
    }
    leave(folder, &files(&zip, version)?)?;
    begin_once(&folder.join(WAITING), std::time::Duration::from_secs(30));
    Ok(())
}

/// The first time that Windows sees a program, its antivirus looks at it before letting it begin: it is done now, while the editor can be used, and not when it is
/// opened again. With `--version` they do nothing. It is only to save time: what goes wrong here is not said.
fn begin_once(folder: &Path, most: std::time::Duration) {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    for name in [PROGRAM, "runner.exe"] {
        let Ok(mut program) = Command::new(folder.join(name)).arg("--version").creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { continue };
        let begun = std::time::Instant::now();
        while matches!(program.try_wait(), Ok(None)) {
            if begun.elapsed() > most {
                let _ = program.kill();
                let _ = program.wait();
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

/// What is inside of a folder, from it.
fn inside(folder: &Path, at: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for f in std::fs::read_dir(folder.join(at))? {
        let path = at.join(f?.file_name());
        if folder.join(&path).is_dir() { inside(folder, &path, out)? } else { out.push(path) }
    }
    Ok(())
}

/// Puts in its place what `prepare` has left. What is open cannot be written, but it can be moved: it goes on until it is closed.
pub fn install(folder: &Path) -> Result<(), String> {
    let from = folder.join(WAITING);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let aside = |path: &Path| folder.join(format!("{}.{stamp}.old", path.display()));
    let mut new = vec![];
    inside(&from, Path::new(""), &mut new).map_err(|e| format!("{}: {e}", from.display()))?;
    // Those that have been moved, and whether there was one before.
    let mut done: Vec<(&PathBuf, bool)> = vec![];
    let mut failed = None;
    for path in &new {
        let to = folder.join(path);
        let there = to.is_file();
        let room = std::fs::create_dir_all(to.parent().unwrap_or(folder)).and_then(|()| if there { std::fs::rename(&to, aside(path)) } else { Ok(()) });
        let changed = room.and_then(|()| {
            done.push((path, there));
            std::fs::rename(from.join(path), &to)
        });
        if let Err(e) = changed {
            failed = Some(tf!("{} could not be changed: {}", path.display(), e));
            break;
        }
    }
    if let Some(why) = failed {
        for (path, there) in done.iter().rev() {
            let to = folder.join(path);
            // Again where it waits: it can be tried another time.
            let _ = std::fs::rename(&to, from.join(path));
            if *there {
                let _ = std::fs::rename(aside(path), &to);
            }
        }
        return Err(why);
    }
    let _ = std::fs::remove_dir_all(&from);
    Ok(())
}

/// Takes away what another version left: what was open could not be deleted then. Only what has the mark of `install`.
pub fn clean(folder: &Path) {
    let _ = std::fs::remove_dir_all(folder.join(WAITING));
    tidy(folder);
    for part in ["", "conf", "docs", "lang", "libs"] {
        for f in std::fs::read_dir(folder.join(part)).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let ours = name.strip_suffix(".old").and_then(|n| n.rsplit_once('.')).is_some_and(|(before, stamp)| stamp.len() == 13 && stamp.bytes().all(|b| b.is_ascii_digit()) && folder.join(part).join(before).is_file());
            if ours {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }
}

/// What is now in `libs` and in `docs` was next to the programs up to the version 0.3.0: what is left of it goes. Only where a version of this program was, that its file says.
fn tidy(folder: &Path) {
    let version = folder.join("version.txt");
    if !std::fs::read_to_string(&version).is_ok_and(|t| t.starts_with("OpenGUITest ")) {
        return;
    }
    let mut left = false;
    for (part, names) in [("libs", &["agent.dll", "agent.jar", "library32.exe", "net.dll"][..]), ("docs", &["CHANGELOG.md", "LICENSE.txt", "THIRD-PARTY.txt"])] {
        for old in names.iter().filter(|n| folder.join(part).join(n).is_file()).map(|n| folder.join(n)).filter(|f| f.is_file()) {
            left |= std::fs::remove_file(old).is_err();
        }
    }
    // The last one: with something still open, it is done another time.
    if !left && folder.join("docs").join("version.txt").is_file() {
        let _ = std::fs::remove_file(version);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: &str = "0.9.0";

    /// Without compressing.
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut index) = (vec![], vec![]);
        for (name, data) in files {
            let sizes = [(data.len() as u32).to_le_bytes(), (data.len() as u32).to_le_bytes()].concat();
            let at = out.len() as u32;
            out.extend([&b"PK\x03\x04"[..], &[0; 14], &sizes, &(name.len() as u16).to_le_bytes(), &[0; 2], name.as_bytes(), data].concat());
            index.extend([&b"PK\x01\x02"[..], &[0; 16], &sizes, &(name.len() as u16).to_le_bytes(), &[0; 12], &at.to_le_bytes(), name.as_bytes()].concat());
        }
        let at = out.len() as u32;
        out.extend(&index);
        out.extend([&b"PK\x05\x06"[..], &[0; 4], &(files.len() as u16).to_le_bytes(), &(files.len() as u16).to_le_bytes(), &(index.len() as u32).to_le_bytes(), &at.to_le_bytes(), &[0; 2]].concat());
        out
    }

    fn version(more: &[(&str, &[u8])]) -> Vec<u8> {
        let mut all: Vec<(&str, &[u8])> = vec![("O/OpenGUITestStudio.exe", b"MZ new"), ("O/runner.exe", b"MZ same"), ("O/version.txt", b"OpenGUITest 0.9.0\r\n"), ("O/lang/es.tsv", b"new"), ("O/conf/runner.example.ini", b"new")];
        all.extend(more);
        zip(&all)
    }

    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("openguitest-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("conf")).unwrap();
        for (f, t) in [(PROGRAM, "MZ old"), ("runner.exe", "MZ same"), ("version.txt", "OpenGUITest 0.8.0"), ("conf/runner.ini", "mine"), ("conf/runner.example.ini", "old"), ("mine.txt", "mine")] {
            std::fs::write(home.join(f), t).unwrap();
        }
        home
    }

    #[test]
    fn a_version_takes_the_place_of_another_one() {
        let home = home("good");
        let read = |f: &str| std::fs::read_to_string(home.join(f)).unwrap_or_default();
        leave(&home, &files(&version(&[]), V).unwrap()).unwrap();
        // Until it is installed nothing changes, and what is the same does not come.
        assert!(read(PROGRAM) == "MZ old" && home.join(".update/lang/es.tsv").is_file() && !home.join(".update/runner.exe").exists());
        // One that is running, as any that is open, can only be moved.
        let open = std::fs::OpenOptions::new().read(true).open(home.join("version.txt")).unwrap();
        install(&home).unwrap();
        assert_eq!([PROGRAM, "runner.exe", "version.txt", "lang/es.tsv", "conf/runner.example.ini"].map(read), ["MZ new", "MZ same", "OpenGUITest 0.9.0\r\n", "new", "new"]);
        assert!(read("conf/runner.ini") == "mine" && read("mine.txt") == "mine" && !home.join(".update").exists());
        drop(open);
        // What is not of an update stays.
        std::fs::write(home.join("notes.2026.old"), "mine").unwrap();
        std::fs::write(home.join("gone.1234567890123.old"), "mine").unwrap();
        clean(&home);
        let left: Vec<String> = std::fs::read_dir(&home).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".old")).collect();
        assert_eq!(left.len(), 2, "{left:?}");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn what_cannot_be_changed_leaves_all_as_it_was() {
        use std::os::windows::fs::OpenOptionsExt;
        let home = home("bad");
        leave(&home, &files(&version(&[]), V).unwrap()).unwrap();
        // Somebody has it only for themselves: it cannot even be moved. It is the last one.
        let open = std::fs::OpenOptions::new().read(true).share_mode(0).open(home.join("version.txt")).unwrap();
        assert!(install(&home).unwrap_err().contains("version.txt"));
        drop(open);
        let read = |f: &str| std::fs::read_to_string(home.join(f)).unwrap_or_default();
        assert_eq!([PROGRAM, "version.txt", "conf/runner.example.ini", "lang/es.tsv"].map(read), ["MZ old", "OpenGUITest 0.8.0", "old", ""]);
        // And it can be tried again.
        install(&home).unwrap();
        assert_eq!([PROGRAM, "version.txt", "lang/es.tsv"].map(read), ["MZ new", "OpenGUITest 0.9.0\r\n", "new"]);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn only_a_version_is_installed() {
        assert!(files(&version(&[]), V).is_ok());
        for bad in ["O/../out.txt", "O/C:/out.txt", "O//out.txt", "O/conf/runner.ini", "O/a:b"] {
            assert!(files(&version(&[(bad, b"x")]), V).is_err(), "{bad}");
        }
        // Another version, half of one, and something else.
        assert!(files(&version(&[]), "0.9.1").is_err() && files(&zip(&[("O/version.txt", b"OpenGUITest 0.9.0")]), V).is_err() && files(b"<html>", V).is_err());
        assert_eq!(hash(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let page = |digest: &str| format!(r#"{{"assets":[{{"name":"notes.txt","size":1,"digest":"sha256:{0}"}},{{"name":"OpenGUITest-0.9.0-windows-x64.zip","size":7,"digest":{digest}}}]}}"#, "0".repeat(64));
        assert_eq!(told(page(&format!("\"sha256:{}\"", "aB".repeat(32))).as_bytes(), V), Some((7, "ab".repeat(32))));
        for bad in ["null", "\"\"", "\"md5:ab\"", "\"sha256:ab\""] {
            assert_eq!(told(page(bad).as_bytes(), V), None, "{bad}");
        }
        assert_eq!(told(page(&format!("\"sha256:{}\"", "a".repeat(64))).as_bytes(), "0.9.1"), None);
    }

    #[test]
    fn what_is_now_in_its_folder_is_not_left_out_of_it() {
        let home = std::env::temp_dir().join(format!("openguitest-tidy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let put = |f: &str, text: &str| {
            std::fs::create_dir_all(home.join(f).parent().unwrap()).unwrap();
            std::fs::write(home.join(f), text).unwrap();
        };
        let there = |f: &str| home.join(f).is_file();
        for f in ["libs/agent.dll", "libs/net.dll", "docs/LICENSE.txt", "docs/version.txt", "agent.dll", "LICENSE.txt", "agent.jar", "notes.txt"] {
            put(f, "x");
        }
        // A folder of somebody else, that may have a file called the same.
        clean(&home);
        assert!(there("agent.dll") && there("LICENSE.txt"));
        put("version.txt", "OpenGUITest 0.3.0");
        clean(&home);
        // What the new one does not have stays, and what is not ours too.
        assert_eq!(["agent.dll", "LICENSE.txt", "version.txt", "agent.jar", "notes.txt", "libs/agent.dll", "docs/version.txt"].map(there), [false, false, false, true, true, true, true]);
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// The version may only be said in its folder.
    #[test]
    fn a_version_says_which_one_it_is() {
        let programs: [(&str, &[u8]); 2] = [("O/OpenGUITestStudio.exe", b"MZ"), ("O/runner.exe", b"MZ")];
        let with = |name: &'static str| zip(&[&programs[..], &[(name, b"OpenGUITest 0.9.0")]].concat());
        assert!(files(&with("O/docs/version.txt"), V).is_ok() && files(&with("O/version.txt"), V).is_ok() && files(&with("O/other.txt"), V).is_err());
    }

    /// One that ends, one that does not and one that is not there: it always goes on, and the files can be moved then.
    #[test]
    fn the_new_programs_begin_once() {
        let home = std::env::temp_dir().join(format!("openguitest-once-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        begin_once(&home, std::time::Duration::from_secs(5));
        let windows = PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("System32");
        std::fs::copy(windows.join("whoami.exe"), home.join(PROGRAM)).unwrap();
        std::fs::write(home.join("runner.exe"), "not a program").unwrap();
        begin_once(&home, std::time::Duration::from_secs(20));
        std::fs::rename(home.join(PROGRAM), home.join("moved.exe")).unwrap();
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// The last one of develop, in a folder of its own.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn a_published_version_is_prepared() {
        let updates::Answer::Version(v, _) = updates::ask(true) else { panic!("no version") };
        let (home, progress) = (home("real"), Progress::default());
        prepare(&home, &v, &progress).unwrap();
        assert!(progress.done.load(Ordering::Relaxed) == progress.all.load(Ordering::Relaxed) && progress.all.load(Ordering::Relaxed) > 1_000_000);
        install(&home).unwrap();
        assert!(std::fs::read_to_string(home.join("version.txt")).unwrap().contains(&v) && std::fs::read_to_string(home.join("conf/runner.ini")).unwrap() == "mine");
        std::fs::remove_dir_all(&home).unwrap();
    }
}
