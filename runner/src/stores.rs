//! What a script adds to `Files`, to `Regions` and to `XML`, and takes away. As TestComplete, it is there at once, and also in the project, in its list; when it has none, only until the run ends.

use crate::host::{arg, text, writable};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use crate::tclog::new_id;
use openguitest_formats::xml::Doc;
use openguitest_formats::{lists, regions, xmls};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What has changed since the project was read.
#[derive(Default)]
pub struct Stores {
    /// `Files`, in its order. Nothing until something changes.
    files: RefCell<Option<Vec<(String, PathBuf)>>>,
    regions: RefCell<Option<Vec<(String, PathBuf)>>>,
    xmls: RefCell<HashMap<String, PathBuf>>,
}

impl Runtime {
    /// A picture or a file that is kept, by its name.
    pub fn kept(&self, name: &str) -> Option<PathBuf> {
        let of = |all: &[(String, PathBuf)]| all.iter().find(|f| f.0.eq_ignore_ascii_case(name)).map(|f| f.1.clone());
        let known = of(&self.files(false)).or_else(|| of(&self.files(true)));
        // One that is no longer there is not one of the project any more.
        known.or_else(|| self.project.pictures.get(&name.to_lowercase()).filter(|_| of(&self.project.files).or_else(|| of(&self.project.regions)).is_none()).cloned())
    }

    pub fn kept_xml(&self, name: &str) -> Option<PathBuf> {
        let low = name.to_lowercase();
        self.stores.xmls.borrow().get(&low).or_else(|| self.project.xmls.get(&low)).cloned()
    }

    /// Those of `Files`, or those of `Regions`.
    fn files(&self, pictures: bool) -> Vec<(String, PathBuf)> {
        let (changed, own) = if pictures { (&self.stores.regions, &self.project.regions) } else { (&self.stores.files, &self.project.files) };
        changed.borrow().clone().unwrap_or_else(|| own.clone())
    }

    /// Whether what is written goes to the project, and not to another folder.
    fn writes_here(&self) -> bool {
        self.config.settings.away.files.is_none()
    }

    /// Writes a list of the project, when it has it.
    fn change_list(&self, list: Option<&PathBuf>, change: impl FnOnce(&Doc, &Path) -> Result<Vec<openguitest_formats::xml::Edit>, String>) -> Res<()> {
        let Some(list) = list.filter(|_| self.writes_here()) else { return Ok(()) };
        let write = || {
            let mut doc = Doc::open(list)?;
            let edits = change(&doc, list)?;
            doc.apply(edits)?;
            doc.save(false).map_err(|_| format!("{}: it could not be written", list.display()))
        };
        write().map_err(Flow::Error)
    }
}

fn same(a: &Path, b: &str) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.replace('/', "\\"))
}

/// The methods of `Files`, or of `Regions`, that change its list or go through it.
pub fn files(rt: &Runtime, pictures: bool, low: &str, a: &[Value]) -> Option<Res<Value>> {
    use openguitest_formats::suite::ExtraKind;
    let all = rt.files(pictures);
    let (list, folder, kind) = if pictures { (rt.project.regions_list.as_ref(), "Regions", ExtraKind::Regions) } else { (rt.project.files_list.as_ref(), "Files", ExtraKind::Files) };
    let set = |new| *if pictures { &rt.stores.regions } else { &rt.stores.files }.borrow_mut() = Some(new);
    let find = |name: &str| all.iter().position(|f| f.0.eq_ignore_ascii_case(name));
    let by_file = |file: &str| all.iter().position(|f| same(&f.1, file));
    let at = |i: usize| -> Res<&(String, PathBuf)> {
        let n = arg(a, i).to_int()?;
        usize::try_from(n).ok().and_then(|n| all.get(n)).ok_or_else(|| Flow::Error(format!("List index out of bounds ({n})")))
    };
    let shown = |p: &Path| Value::str(p.to_string_lossy());
    // The test goes on, with why in `LastError`.
    let no = |why: String| {
        *rt.files_error.borrow_mut() = why;
        Ok(Value::Bool(false))
    };
    let joined = |all: Vec<String>| {
        let between = a.first().filter(|v| !v.is_empty()).map_or("\r\n".into(), Value::text);
        Value::str(all.join(&between))
    };
    // Where the project keeps its own ones.
    let home = || list.map_or_else(|| rt.project.dir.join("Stores").join(folder), |l| l.with_extension(""));
    let add = |name: String, file: PathBuf| -> Res<Value> {
        rt.change_list(list, |doc, list| regions::add(doc, &name, &lists::relative(list, &file), &new_id()))?;
        let mut new = all.clone();
        new.push((name, file));
        set(new);
        Ok(Value::Bool(true))
    };
    let run = || -> Res<Value> {
        Ok(match low {
            "count" => Value::Int(all.len() as i64),
            "contains" => Value::Bool(find(&text(a, 0)).is_some()),
            "containsfile" => Value::Bool(by_file(&text(a, 0)).is_some()),
            "namebyindex" => Value::str(&at(0)?.0),
            "filenamebyindex" => shown(&at(0)?.1),
            "filenamebyname" => find(&text(a, 0)).map_or(Value::str(""), |i| shown(&all[i].1)),
            "namebyfilename" => by_file(&text(a, 0)).map_or(Value::str(""), |i| Value::str(&all[i].0)),
            "nameslist" => joined(all.iter().map(|f| f.0.clone()).collect()),
            "filenameslist" => joined(all.iter().map(|f| f.1.display().to_string()).collect()),
            "items" => match find(&text(a, 0)) {
                Some(i) => return if pictures { crate::pictures::regions(rt, &all[i].0, &[]) } else { crate::keyword::files(rt, &all[i].0, &[]) }.unwrap_or_else(|| fail("it is no longer there")),
                None => return fail(format!("There is no item named \"{}\".", text(a, 0))),
            },
            "add" | "createempty" => {
                let (given, name) = (text(a, 0), text(a, 1));
                if find(&name).is_some() {
                    return no(format!("An item with the name \"{name}\" already exists."));
                }
                if lists::valid_name("file", &name).is_err() {
                    return no(format!("\"{name}\" is not a valid name."));
                }
                if low == "createempty" {
                    let file = home().join(&given);
                    let own = writable(rt, &file.to_string_lossy())?;
                    if own.exists() {
                        return no(format!("The file \"{}\" already exists.", file.display()));
                    }
                    if let Err(e) = std::fs::create_dir_all(own.parent().unwrap_or(Path::new(""))).and_then(|()| std::fs::write(&own, "")) {
                        return no(format!("{}: {e}", own.display()));
                    }
                    return add(name, own);
                }
                let from = crate::host::readable(rt, &given);
                if !from.is_file() {
                    return no(format!("The file \"{given}\" does not exist."));
                }
                if !a.get(2).filter(|v| !v.is_empty()).map_or(Ok(true), Value::truthy)? {
                    return add(name, std::path::absolute(&from).unwrap_or(from));
                }
                let file = home().join(from.file_name().unwrap_or_default());
                let own = writable(rt, &file.to_string_lossy())?;
                if let Err(e) = std::fs::create_dir_all(own.parent().unwrap_or(Path::new(""))).and_then(|()| std::fs::copy(&from, &own)) {
                    return no(format!("{}: {e}", own.display()));
                }
                return add(name, own);
            }
            "remove" => {
                let name = text(a, 0);
                let Some(i) = find(&name) else { return no(format!("There is no item named \"{name}\".")) };
                rt.change_list(list, |doc, _| {
                    let there = openguitest_formats::suite::extra_entries(kind, doc).iter().position(|e| e.name.eq_ignore_ascii_case(&name));
                    there.map_or(Ok(vec![]), |n| regions::remove(doc, n))
                })?;
                // Only one of the project: with one of somewhere else, only its name goes.
                if a.get(1).filter(|v| !v.is_empty()).map_or(Ok(false), Value::truthy)? && all[i].1.starts_with(home()) {
                    let _ = std::fs::remove_file(writable(rt, &all[i].1.to_string_lossy())?);
                }
                let mut new = all.clone();
                new.remove(i);
                set(new);
                Value::Bool(true)
            }
            "addpicture" if pictures => {
                let name = text(a, 1);
                // It is not an error of the script, but the log says it.
                let picture = match crate::pictures::given(rt, &arg(a, 0)) {
                    Ok(Some(p)) => p,
                    Err(e @ Flow::Stop { .. }) => return Err(e),
                    _ => {
                        let why = "Cannot get a picture object from the input parameter.";
                        if !matches!(arg(a, 0), Value::Obj(_)) {
                            rt.note(crate::report::Level::Error, format!("There is no item named \"{}\".", text(a, 0)), "");
                        }
                        rt.note(crate::report::Level::Error, why, "");
                        return no(why.into());
                    }
                };
                if name.trim().is_empty() || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
                    return no(format!("\"{name}\" is not a valid name."));
                }
                // One that is already there has the new one.
                let old = find(&name);
                let file = old.map_or_else(|| a.get(3).filter(|f| !f.is_empty()).map_or_else(home, |f| PathBuf::from(f.text())).join(format!("{name}.png")), |i| all[i].1.clone());
                let own = writable(rt, &file.to_string_lossy())?;
                let png = picture.png().ok_or_else(|| Flow::Error("the picture has nothing in it".into()))?;
                if let Err(e) = std::fs::create_dir_all(own.parent().unwrap_or(Path::new(""))).and_then(|()| std::fs::write(&own, png)) {
                    return no(format!("{}: {e}", own.display()));
                }
                match old {
                    None => return add(name, own),
                    Some(i) => {
                        let mut new = all.clone();
                        new[i].1 = own;
                        set(new);
                        Value::Bool(true)
                    }
                }
            }
            _ => return Err(Flow::Continue),
        })
    };
    match run() {
        Err(Flow::Continue) => None,
        r => Some(r),
    }
}

/// `XML.CreateCheckpointOptions`: what can be left out when two documents are compared.
struct Options([Cell<bool>; 6]);

const NAMES: [&str; 6] = ["ignorenodeorder", "ignoreattributes", "ignorenamespacedeclarations", "ignoreprefixes", "compareinsubtreemode", "extendedlogging"];

impl Object for Options {
    fn describe(&self) -> String {
        "XmlCheckpointOptions".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match NAMES.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            Some(i) => Ok(Value::Bool(self.0[i].get())),
            None => fail(format!("{} has no '{name}'", self.describe())),
        }
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        match NAMES.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            Some(i) => self.0[i].set(value.truthy()?),
            None => return fail(format!("{} has no '{name}'", self.describe())),
        }
        Ok(())
    }
}

pub fn xml(rt: &Runtime, low: &str, a: &[Value]) -> Option<Res<Value>> {
    let create = || -> Res<Value> {
        let name = text(a, 0);
        if rt.kept_xml(&name).is_some() {
            return fail(format!("The XML Checkpoint '{name}' cannot be added to the current XML, because an item with the same name already exists."));
        }
        lists::valid_name("document", &name).map_err(Flow::Error)?;
        // A document of Windows, that knows how to write itself.
        let Value::Obj(document) = arg(a, 1) else { return fail("Parameter type mismatch") };
        let content = document.invoke(rt, "xml", &[])?.text();
        let on = match arg(a, 2) {
            Value::Obj(o) => o.as_any().downcast_ref::<Options>().map(|o| o.0.iter().map(Cell::get).collect::<Vec<_>>()).ok_or_else(|| Flow::Error("Parameter type mismatch".into()))?,
            _ => vec![false; 6],
        };
        let home = rt.project.xmls_list.as_ref().map_or_else(|| rt.project.dir.join("Stores").join("XML"), |l| l.with_file_name(""));
        let checkpoint = writable(rt, &home.join(&name).join(format!("{name}.tcXmlCheckpoint")).to_string_lossy())?;
        let mut about = xmls::new_checkpoint(Path::new(""));
        for (o, on) in xmls::OPTIONS.iter().zip(on) {
            if on {
                about = about.replace(&format!("{o}=\"False\""), &format!("{o}=\"True\""));
            }
        }
        let wrong = |e: std::io::Error| Flow::Error(format!("{}: {e}", checkpoint.display()));
        std::fs::create_dir_all(checkpoint.parent().unwrap_or(Path::new(""))).map_err(wrong)?;
        std::fs::write(&checkpoint, about).map_err(wrong)?;
        std::fs::write(xmls::document(&checkpoint), content).map_err(wrong)?;
        rt.change_list(rt.project.xmls_list.as_ref(), |doc, list| regions::add(doc, &name, &lists::relative(list, &checkpoint), &new_id()))?;
        rt.stores.xmls.borrow_mut().insert(name.to_lowercase(), checkpoint);
        Ok(Value::Bool(true))
    };
    Some(match low {
        "contains" => Ok(Value::Bool(rt.kept_xml(&text(a, 0)).is_some())),
        "createcheckpointoptions" => Ok(Value::obj(Options(Default::default()))),
        "createxml" => create(),
        _ => return None,
    })
}
