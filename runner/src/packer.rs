//! `slPacker`: puts files in a `.zip`.

use crate::host::text;
use crate::runtime::Runtime;
use crate::value::{Flow, Res, Value};
use std::path::{Path, PathBuf};

pub fn call(rt: &Runtime, name: &str, a: &[Value]) -> Option<Res<Value>> {
    Some(match name {
        "pack" if a.len() == 3 => pack(rt, &text(a, 0), &text(a, 1), &text(a, 2)).map(Value::Bool),
        // Those that are in it, each one in its line; what the folders have goes when they are packed.
        "getfilelistfromfolder" if a.len() == 1 => {
            let mut names: Vec<String> = std::fs::read_dir(text(a, 0)).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
            names.sort_by_key(|n| n.to_lowercase());
            Ok(Value::str(names.iter().map(|n| format!("{n}\r\n")).collect::<String>()))
        }
        // The log as it is until now. 3 is `lsZip`.
        "packcurrenttest" if a.len() == 1 => match crate::host::global("log") {
            Some(Value::Obj(log)) => crate::host::writable(rt, &text(a, 0)).and_then(|to| {
                if let Some(folder) = to.parent() {
                    let _ = std::fs::create_dir_all(folder);
                }
                log.invoke(rt, "SaveResultsAs", &[a[0].clone(), Value::Int(3)])
            }),
            _ => return None,
        },
        "pack" | "getfilelistfromfolder" | "packcurrenttest" => Err(Flow::Error("Wrong number of parameters or invalid property assignment".into())),
        _ => return None,
    })
}

/// The names are seen from a folder. With one that is not there, nothing is done.
fn pack(rt: &Runtime, list: &str, root: &str, archive: &str) -> Res<bool> {
    let root = Path::new(root);
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    fn add(root: &Path, file: PathBuf, files: &mut Vec<(String, PathBuf)>) -> bool {
        if file.is_dir() {
            let mut inside: Vec<PathBuf> = std::fs::read_dir(&file).into_iter().flatten().flatten().map(|f| f.path()).collect();
            inside.sort();
            return inside.into_iter().all(|f| add(root, f, files));
        }
        let Ok(name) = file.strip_prefix(root) else { return false };
        files.push((name.to_string_lossy().replace('\\', "/"), file.clone()));
        file.is_file()
    }
    let names: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // A whole path is not a name of the folder: it was seen that nothing is made with it.
    if names.is_empty() || names.iter().any(|n| Path::new(n).is_absolute()) || !names.iter().all(|n| add(root, root.join(n), &mut files)) {
        return Ok(false);
    }
    let Ok(read) = files.into_iter().map(|(n, f)| std::fs::read(f).map(|d| (n, d))).collect::<Result<Vec<_>, _>>() else { return Ok(false) };
    let archive = crate::host::writable(rt, archive)?;
    Ok(std::fs::write(archive, crate::tclog::packed(&read, true)).is_ok())
}
