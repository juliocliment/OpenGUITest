//! The files that go with the runner: what it loads in the programs and what loads the libraries of the scripts. They are in `libs`, or next to it as Cargo leaves them.

use std::path::{Path, PathBuf};

/// One of them, that is said when it is missing.
pub fn find(name: &str) -> Result<PathBuf, String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder = own.parent().unwrap_or(Path::new(""));
    // Cargo leaves the tests some folders below.
    let far = if cfg!(test) { 9 } else { 1 };
    folder.ancestors().take(far).find_map(|f| inside(f, name)).ok_or_else(|| format!("{} is missing: it goes with the runner", folder.join("libs").join(name).display()))
}

fn inside(folder: &Path, name: &str) -> Option<PathBuf> {
    [folder.join("libs").join(name), folder.join(name)].into_iter().find(|f| f.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_in_their_folder_or_next_to_it() {
        let home = std::env::temp_dir().join(format!("openguitest-parts-{}", std::process::id()));
        std::fs::create_dir_all(home.join("libs")).unwrap();
        assert_eq!(inside(&home, "one.dll"), None);
        std::fs::write(home.join("one.dll"), "").unwrap();
        assert_eq!(inside(&home, "one.dll"), Some(home.join("one.dll")));
        // That of its folder goes first: the other one may be of a version of before.
        std::fs::write(home.join("libs").join("one.dll"), "").unwrap();
        assert_eq!(inside(&home, "one.dll"), Some(home.join("libs").join("one.dll")));
        std::fs::remove_dir_all(&home).unwrap();
        assert!(find("none.dll").unwrap_err().contains("none.dll is missing"));
    }
}
