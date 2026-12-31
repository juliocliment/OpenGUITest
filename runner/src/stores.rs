//! What a script adds to `Files`, to `Regions`, to `Objects` and to `XML`, and takes away. As TestComplete, it is there at once, and also in the project, in its list; when it has none, only until the run ends.

use crate::host::{arg, text, writable};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use crate::tclog::new_id;
use openguitest_formats::regions::Stored;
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
    objects: RefCell<Option<Vec<(String, PathBuf)>>>,
    /// `Objects.LastError`. Those of the other two are in `files_error`.
    objects_error: RefCell<String>,
    xmls: RefCell<HashMap<String, PathBuf>>,
}

impl Runtime {
    /// A picture or a file that is kept, by its name.
    pub fn kept(&self, name: &str) -> Option<PathBuf> {
        let of = |all: &[(String, PathBuf)]| all.iter().find(|f| f.0.eq_ignore_ascii_case(name)).map(|f| f.1.clone());
        let known = of(&self.files(Stored::File)).or_else(|| of(&self.files(Stored::Picture)));
        // One that is no longer there is not one of the project any more.
        known.or_else(|| self.project.pictures.get(&name.to_lowercase()).filter(|_| of(&self.project.files).or_else(|| of(&self.project.regions)).is_none()).cloned())
    }

    pub fn kept_xml(&self, name: &str) -> Option<PathBuf> {
        let low = name.to_lowercase();
        self.stores.xmls.borrow().get(&low).or_else(|| self.project.xmls.get(&low)).cloned()
    }

    /// The file of one of `Objects`.
    pub fn kept_object(&self, name: &str) -> Option<(String, PathBuf)> {
        self.files(Stored::Object).into_iter().find(|f| f.0.eq_ignore_ascii_case(name))
    }

    /// Those of `Files`, those of `Regions` or those of `Objects`.
    fn files(&self, what: Stored) -> Vec<(String, PathBuf)> {
        let (changed, own) = match what {
            Stored::Picture => (&self.stores.regions, &self.project.regions),
            Stored::Object => (&self.stores.objects, &self.project.objects),
            _ => (&self.stores.files, &self.project.files),
        };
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

/// Whether two paths are those of the same file, also when one of them goes up and comes back.
fn one_file(a: &Path, b: &Path) -> bool {
    let whole = |p: &Path| openguitest_formats::suite::file_id(&std::path::absolute(p).unwrap_or_else(|_| p.into()));
    whole(a) == whole(b)
}

fn same(a: &Path, b: &str) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.replace('/', "\\"))
}

/// The methods of `Files`, of `Regions` or of `Objects`, that change its list or go through it.
pub fn files(rt: &Runtime, what: Stored, low: &str, a: &[Value]) -> Option<Res<Value>> {
    use openguitest_formats::suite::ExtraKind;
    let all = rt.files(what);
    let (pictures, folder) = (what == Stored::Picture, what.list());
    let (list, kind, changed) = match what {
        Stored::Picture => (rt.project.regions_list.as_ref(), ExtraKind::Regions, &rt.stores.regions),
        Stored::Object => (rt.project.objects_list.as_ref(), ExtraKind::Objects, &rt.stores.objects),
        _ => (rt.project.files_list.as_ref(), ExtraKind::Files, &rt.stores.files),
    };
    let set = |new| *changed.borrow_mut() = Some(new);
    let find = |name: &str| all.iter().position(|f| f.0.eq_ignore_ascii_case(name));
    let by_file = |file: &str| all.iter().position(|f| same(&f.1, file));
    let at = |i: usize| -> Res<&(String, PathBuf)> {
        let n = arg(a, i).to_int()?;
        usize::try_from(n).ok().and_then(|n| all.get(n)).ok_or_else(|| Flow::Error(format!("List index out of bounds ({n})")))
    };
    let shown = |p: &Path| Value::str(p.to_string_lossy());
    // The test goes on, with why in `LastError`.
    let no = |why: String| {
        *if what == Stored::Object { &rt.stores.objects_error } else { &rt.files_error }.borrow_mut() = why;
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
                Some(i) if what == Stored::Object => return crate::objects::one(rt, &all[i].0),
                Some(i) => return if pictures { crate::pictures::regions(rt, &all[i].0, &[]) } else { crate::keyword::files(rt, &all[i].0, &[]) }.unwrap_or_else(|| fail("it is no longer there")),
                None => return fail(format!("There is no item named \"{}\".", text(a, 0))),
            },
            "lasterror" if what == Stored::Object => Value::str(rt.stores.objects_error.borrow().clone()),
            "createempty" if what == Stored::Object => return Err(Flow::Continue),
            "add" | "createempty" => {
                let (given, name) = (text(a, 0), text(a, 1));
                let Ok(name) = lists::valid_name("file", &name).map(String::from) else { return no(format!("\"{name}\" is not a valid name.")) };
                if find(&name).is_some() {
                    return no(format!("An item with the name \"{name}\" already exists."));
                }
                if what == Stored::Object && let Err(why) = openguitest_formats::objects::check_name(&name) {
                    return no(why);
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
                if what == Stored::Object && let Err(why) = openguitest_formats::objects::open(&from) {
                    return no(why);
                }
                if !a.get(2).filter(|v| !v.is_empty()).map_or(Ok(true), Value::truthy)? {
                    return add(name, std::path::absolute(&from).unwrap_or(from));
                }
                let file = home().join(from.file_name().unwrap_or_default());
                // One that is already with the others is taken as it is, also when another item has it, as in TestComplete.
                if one_file(&file, &from) {
                    return add(name, file);
                }
                let data = match std::fs::read(&from) { Ok(d) => d, Err(e) => return no(format!("{given}: {e}")) };
                let own = free_place(rt, &all, &file, &data)?;
                let before = own.exists();
                if let Err(e) = write_whole(&own, &data) {
                    return no(format!("{}: {e}", own.display()));
                }
                return add(name, own.clone()).inspect_err(|_| if !before {
                    let _ = std::fs::remove_file(&own);
                });
            }
            "remove" => {
                let name = text(a, 0);
                let Some(i) = find(&name) else { return no(format!("There is no item named \"{name}\".")) };
                rt.change_list(list, |doc, _| {
                    let there = openguitest_formats::suite::extra_entries(kind, doc).iter().position(|e| e.name.eq_ignore_ascii_case(&name));
                    there.map_or(Ok(vec![]), |n| regions::remove(doc, n))
                })?;
                // Only one of the project, and that no other item has: otherwise only its name goes. That of an object goes without asking for it.
                if a.get(1).filter(|v| !v.is_empty()).map_or(Ok(what == Stored::Object), Value::truthy)? && all[i].1.starts_with(home()) && !all.iter().enumerate().any(|(n, f)| n != i && one_file(&f.1, &all[i].1)) {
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
                let file = old.map_or_else(|| a.get(3).filter(|f| !f.is_empty()).map_or_else(home, |f| rt.project.dir.join(f.text())).join(format!("{name}.png")), |i| all[i].1.clone());
                let png = picture.png().ok_or_else(|| Flow::Error("the picture has nothing in it".into()))?;
                let own = if old.is_some() { writable(rt, &file.to_string_lossy())? } else { free_place(rt, &all, &file, &png)? };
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

/// A place for a new file among those of a list: with its name, or with a number when another item has it or there is another one there. The same one, with the same
/// inside, is used again.
fn free_place(rt: &Runtime, all: &[(String, PathBuf)], wanted: &Path, data: &[u8]) -> Res<PathBuf> {
    let (base, ending) = (wanted.file_stem().unwrap_or_default().to_string_lossy(), wanted.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy())));
    let mut n = 0;
    loop {
        let place = if n == 0 { wanted.to_path_buf() } else { wanted.with_file_name(format!("{base}{n}{ending}")) };
        let own = writable(rt, &place.to_string_lossy())?;
        let used = all.iter().any(|f| one_file(&f.1, &place) || one_file(&f.1, &own));
        if !used && (!own.exists() || std::fs::read(&own).is_ok_and(|d| d == data)) {
            return Ok(own);
        }
        n += 1;
    }
}

/// Writes a file next to its place, and then in it: a failure never leaves half of one.
fn write_whole(file: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut half = file.as_os_str().to_os_string();
    half.push(".new");
    let half = PathBuf::from(half);
    let done = std::fs::create_dir_all(file.parent().unwrap_or(Path::new(""))).and_then(|()| std::fs::write(&half, data)).and_then(|()| std::fs::rename(&half, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&half);
    }
    done
}

/// Writes one of `Objects` and puts it in the list. One that was there with that name has the new contents and, as in TestComplete, another key. `folder` is where a new one
/// goes, instead of with the others.
pub fn keep_object(rt: &Runtime, name: &str, folder: &str, text: &str) -> Res<()> {
    let mut all = rt.files(Stored::Object);
    let list = rt.project.objects_list.as_ref();
    if let Some(i) = all.iter().position(|f| f.0.eq_ignore_ascii_case(name)) {
        let file = all[i].1.clone();
        rt.change_list(list, |doc, _| {
            let there = openguitest_formats::suite::extra_entries(openguitest_formats::suite::ExtraKind::Objects, doc).iter().position(|e| e.name.eq_ignore_ascii_case(name));
            there.map_or(Ok(vec![]), |n| regions::rekey(doc, n, &new_id()))
        })?;
        return renew_object(&file, rt, name, text);
    }
    // From the folder of the project, and not from the one where the runner is.
    let home = if folder.is_empty() { list.map_or_else(|| rt.project.dir.join("Stores").join("Objects"), |l| l.with_extension("")) } else { rt.project.dir.join(folder) };
    let own = free_place(rt, &all, &home.join(format!("{name}.tcObject")), text.as_bytes())?;
    let before = own.exists();
    write_whole(&own, text.as_bytes()).map_err(|e| Flow::Error(format!("{}: {e}", own.display())))?;
    if let Err(e) = rt.change_list(list, |doc, list| regions::add(doc, name, &lists::relative(list, &own), &new_id())) {
        // Nobody would know of it.
        if !before {
            let _ = std::fs::remove_file(&own);
        }
        return Err(e);
    }
    all.push((name.into(), own));
    *rt.stores.objects.borrow_mut() = Some(all);
    Ok(())
}

/// Other contents for one of `Objects`: its place in the list, with its key, stays.
pub fn renew_object(file: &Path, rt: &Runtime, name: &str, text: &str) -> Res<()> {
    let own = writable(rt, &file.to_string_lossy())?;
    write_whole(&own, text.as_bytes()).map_err(|e| Flow::Error(format!("{}: {e}", own.display())))?;
    let mut all = rt.files(Stored::Object);
    all.iter_mut().filter(|f| f.0.eq_ignore_ascii_case(name)).for_each(|f| f.1 = own.clone());
    *rt.stores.objects.borrow_mut() = Some(all);
    Ok(())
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
