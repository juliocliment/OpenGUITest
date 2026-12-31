//! Which Java a program runs with, from outside, and what its windows are made with. What is done with them is in `jvm.rs` and `app/fx.rs`.

use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{CloseHandle, HMODULE};
use windows::Win32::System::ProcessStatus::{EnumProcessModulesEx, GetModuleFileNameExW, LIST_MODULES_ALL};
use windows::Win32::System::Threading::{IsWow64Process, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};

pub struct Java {
    /// Folder of the Java that it uses.
    pub home: PathBuf,
    /// As its file `release` says it; the old ones do not have it.
    pub version: Option<String>,
    pub vendor: Option<String>,
    pub small: bool,
    /// What its windows are made with.
    pub windows: Vec<&'static str>,
}

/// The libraries that a process has loaded.
fn libraries(pid: u32) -> Option<(Vec<PathBuf>, bool)> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid).ok()?;
        let mut all = vec![HMODULE::default(); 2048];
        let mut needed = 0;
        let read = EnumProcessModulesEx(process, all.as_mut_ptr(), (all.len() * size_of::<HMODULE>()) as u32, &mut needed, LIST_MODULES_ALL);
        all.truncate(needed as usize / size_of::<HMODULE>());
        let paths = all.iter().map(|m| {
            let mut path = [0u16; 1024];
            let n = GetModuleFileNameExW(Some(process), Some(*m), &mut path) as usize;
            PathBuf::from(String::from_utf16_lossy(&path[..n]))
        }).collect();
        let mut small = windows::core::BOOL(0);
        let _ = IsWow64Process(process, &mut small);
        let _ = CloseHandle(process);
        read.ok().map(|_| (paths, small.as_bool()))
    }
}

/// Nothing when it does not use Java.
pub fn of(pid: u32) -> Option<Java> {
    let (all, small) = libraries(pid)?;
    let named = |n: &str| all.iter().find(|p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n)));
    // `bin\server\jvm.dll`, or `bin\client`.
    let machine = named("jvm.dll")?;
    let home = machine.ancestors().nth(3).unwrap_or(machine).to_path_buf();
    // In Java 8, `jre\bin\server`: the file is one folder above.
    let release = [home.join("release"), home.parent().unwrap_or(&home).join("release")].iter().find_map(|f| std::fs::read_to_string(f).ok());
    let (version, vendor) = release.map_or((None, None), |t| (value(&t, "JAVA_VERSION"), value(&t, "IMPLEMENTOR")));
    let kinds = [("glass.dll", "JavaFX"), ("swt", "SWT"), ("awt.dll", "Swing or AWT")];
    let windows = kinds.iter().filter(|(l, _)| if *l == "swt" { all.iter().any(|p| starts(p, "swt-")) } else { named(l).is_some() }).map(|k| k.1).collect();
    Some(Java { home, version, vendor, small, windows })
}

/// What the controls that can be seen from the inside are made with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Made {
    JavaFX,
    /// Or with AWT, that is below.
    Swing,
    Swt,
}

impl Made {
    /// As `made` of the agent says it.
    pub fn named(name: &str) -> Option<Made> {
        [("JavaFX", Made::JavaFX), ("Swing", Made::Swing), ("SWT", Made::Swt), ("SWT+Swing", Made::Swt)].iter().find(|m| m.0 == name).map(|m| m.1)
    }

    /// The same, by the libraries that it has loaded. For a program that is open with the agent of an earlier version, that does not say it and does not know SWT.
    pub fn loaded(windows: &[&str]) -> Result<Made, String> {
        [("JavaFX", Made::JavaFX), ("Swing or AWT", Made::Swing)].iter().find(|m| windows.contains(&m.0)).map(|m| m.1)
            .ok_or_else(|| "the application has inside the agent of an earlier version, that does not know SWT: close it and open it again".into())
    }
}

/// Whether its windows can be seen from the inside. With which of them they are made, when it has several, only the agent knows.
pub fn seen_inside(pid: u32) -> bool {
    of(pid).is_some_and(|j| !j.windows.is_empty())
}

fn starts(p: &Path, text: &str) -> bool {
    p.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase().starts_with(text))
}

/// `NAME="value"`.
fn value(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_string())
}

/// `runner java <process>`.
pub fn tell(process: &str) -> Result<bool, String> {
    let name = crate::process::name_of(process);
    let list: Vec<u32> = match process.parse() {
        Ok(pid) => vec![pid],
        Err(_) => crate::process::all().into_iter().filter(|p| crate::process::name_of(&p.1).eq_ignore_ascii_case(name)).map(|p| p.0).collect(),
    };
    if list.is_empty() {
        return Err(format!("{process} is not running"));
    }
    for pid in list {
        match of(pid) {
            None => println!("Process {pid}: it does not use Java, or Windows does not let it be looked at"),
            Some(j) => {
                println!("Process {pid}: Java {}, {}-bit{}", j.version.as_deref().unwrap_or("of unknown version"), if j.small { 32 } else { 64 }, j.vendor.map(|v| format!(" ({v})")).unwrap_or_default());
                println!("  Ventanas: {}", if j.windows.is_empty() { "none recognised yet".into() } else { j.windows.join(", ") });
                println!("  Carpeta: {}", j.home.display());
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_file_of_a_java_says_its_version() {
        let text = "IMPLEMENTOR=\"Eclipse Adoptium\"\r\nJAVA_VERSION=\"1.8.0_402\"\r\n";
        assert_eq!((super::value(text, "JAVA_VERSION").as_deref(), super::value(text, "IMPLEMENTOR").as_deref(), super::value(text, "OTHER")), (Some("1.8.0_402"), Some("Eclipse Adoptium"), None));
        assert!(super::of(std::process::id()).is_none());
        assert_eq!(["JavaFX", "Swing", "SWT", ""].map(super::Made::named), [Some(super::Made::JavaFX), Some(super::Made::Swing), Some(super::Made::Swt), None]);
        assert_eq!(super::Made::named("SWT+Swing"), Some(super::Made::Swt));
        // With the agent of before, what it did before.
        assert_eq!([&["JavaFX", "Swing or AWT"][..], &["SWT", "Swing or AWT"]].map(super::Made::loaded), [Ok(super::Made::JavaFX), Ok(super::Made::Swing)]);
        assert!(super::Made::loaded(&["SWT"]).unwrap_err().contains("open it again"));
    }
}
