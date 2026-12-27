//! Controls that the tests use and that are not in the name mapping: they are found by their Delphi name, it is said in the log and, unless it is
//! asked not to, they are added to the map at the end of the project.

use crate::agent::Val;
use crate::app;
use crate::report::Level;
use crate::runtime::Runtime;
use openguitest_formats::mapping::{self, Control};
use openguitest_formats::namemap::Map;
use openguitest_formats::xml::Doc;
use std::hash::{BuildHasher, Hasher};

/// One of them: the program, how the test calls it, and what contains it, from its window down to itself.
pub struct Found {
    pub program: String,
    pub alias: String,
    pub chain: Vec<Control>,
}

/// Called each time that one is found. It is said once in each project, with the name that the log gives it.
pub fn note(rt: &Runtime, alias: &str, shown: impl FnOnce() -> String, object: u32) {
    if rt.unmapped.borrow().iter().any(|f| f.alias.eq_ignore_ascii_case(alias)) {
        return;
    }
    let program = rt.agent.borrow().as_ref().map(|a| a.name.clone()).unwrap_or_default();
    // What contains it is only needed to write it, and asking for it takes its time.
    let chain = if rt.config.settings.fill_map { chain(rt, object) } else { vec![] };
    rt.unmapped.borrow_mut().push(Found { program, alias: alias.into(), chain });
    rt.log.add(Level::Message, format!("{} is not in the name mapping: the control with that name in the application is used", shown()), "");
}

fn chain(rt: &Runtime, object: u32) -> Vec<Control> {
    let ask = |what: &str, o: u32, more: Option<&str>| app::ask(rt, [Some(Val::Str(what.into())), Some(Val::Obj(o)), more.map(|m| Val::Str(m.into()))].into_iter().flatten().collect()).ok();
    let mut out = Vec::new();
    let mut at = Some(object);
    // No control is so deep: a wrong answer must not go round for ever.
    while let Some(o) = at.filter(|_| out.len() < 60) {
        let Some(d) = ask("describe", o, None) else { return vec![] };
        let text = |i: usize| d.list().get(i).map_or(String::new(), |v| v.str().to_string());
        out.insert(0, Control { class: text(0), name: text(1) });
        at = match ask("get", o, Some("Parent")) {
            Some(Val::Obj(p)) if p != 0 => Some(p),
            _ => None,
        };
    }
    // Those without a window of their own go right below the first one in the map. All the others have this, and reading it does nothing.
    if out.len() > 2 && ask("get", object, Some("Showing")).is_none() {
        out.drain(1..out.len() - 1);
    }
    // Once it is in the map it is looked for in this other way: if it did not give the same one, a test that goes well would fail.
    let steps: Vec<_> = out.iter().map(|c| (c.class.clone(), c.name.clone())).collect();
    if app::is_found_by(rt, &steps, object) { out } else { vec![] }
}

/// Adds to the map of the project what has been found, and says how it went. Each one has to keep the name that the tests use.
pub fn fill(rt: &Runtime) -> Vec<String> {
    let found = std::mem::take(&mut *rt.unmapped.borrow_mut());
    if !rt.config.settings.fill_map || found.is_empty() {
        return vec![];
    }
    let Some(file) = &rt.project.map_file else { return vec!["the project has no name mapping".into()] };
    match add(file, &found) {
        Ok((0, left)) => left,
        Ok((n, mut left)) => {
            left.insert(0, format!("{n} controls added to {}", file.display()));
            left
        }
        Err(e) => vec![format!("nothing could be added to the name mapping: {e}")],
    }
}

fn add(file: &std::path::Path, found: &[Found]) -> Result<(usize, Vec<String>), String> {
    if file.metadata().is_ok_and(|m| m.permissions().readonly()) {
        return Err(format!("{} is read-only", file.display()));
    }
    let mut doc = Doc::open(file)?;
    let (mut added, mut left) = (0, Vec::new());
    for f in found {
        if Map::read(&doc).has(&f.alias) {
            continue;
        }
        if f.chain.is_empty() {
            left.push(format!("{}: its class and its name do not lead to that same control", f.alias));
            continue;
        }
        let done = mapping::add(&doc, &f.program, &f.chain, new_key).and_then(|m| {
            if m.alias.eq_ignore_ascii_case(&f.alias) { doc.apply(m.edits) } else { Err(format!("in the map it would be called {}", m.alias)) }
        });
        match done {
            Ok(some) => added += usize::from(some),
            Err(e) => left.push(format!("{}: {e}", f.alias)),
        }
    }
    if added > 0 {
        doc.save(false).map_err(|_| "it has changed meanwhile, or it cannot be written".to_string())?;
    }
    Ok((added, left))
}

/// A new identifier, as those of the files.
fn new_key() -> String {
    // The seeds of the tables of the library are different each time.
    let part = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let (a, b) = (part(), part());
    format!("{{{:08X}-{:04X}-4{:03X}-A{:03X}-{:012X}}}", a >> 32, a >> 16 & 0xFFFF, a & 0xFFF, b >> 48 & 0xFFF, b & 0xFFFF_FFFF_FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_found_enters_in_the_map_with_its_name() {
        let file = std::env::temp_dir().join(format!("openguitest-fill-{}.tcNM", std::process::id()));
        std::fs::write(&file, include_str!("../../formats/tests/fixture/Map.tcNM")).unwrap();
        let of = |alias: &str, chain: &[(&str, &str)]| Found { program: "APP".into(), alias: alias.into(), chain: chain.iter().map(|(c, n)| Control { class: (*c).into(), name: (*n).into() }).collect() };
        let found = [
            of("Aliases.APP.FormA.btnNew", &[("TFormA", "FormA"), ("TButton", "btnNew")]), of("Aliases.APP.FormA.Accept", &[]),
            // Below another one that is new too, and one that the map would call in another way.
            of("Aliases.APP.FormZ.edOne", &[("TFormZ", "FormZ"), ("TEdit", "edOne")]), of("Aliases.APP.FormA.Wrong", &[("TFormA", "FormA"), ("TEdit", "edTwo")]), of("Aliases.APP.FormA.Doubtful", &[]),
        ];
        let (added, left) = add(&file, &found).unwrap();
        let map = Map::load(&file).unwrap();
        assert_eq!((added, left.len()), (2, 2), "{left:?}");
        assert!(["Aliases.APP.FormA.btnNew", "Aliases.APP.FormZ.edOne", "Aliases.APP.FormA.Accept"].iter().all(|a| map.has(a)) && !map.has("Aliases.APP.FormA.edTwo"));
        // The second time there is nothing to do, and the file is not touched.
        let before = std::fs::read(&file).unwrap();
        assert_eq!(add(&file, &found[..3]).unwrap(), (0, vec![]));
        assert_eq!(std::fs::read(&file).unwrap(), before);
        let k = [new_key(), new_key()];
        assert!(k[0] != k[1] && k[0].len() == 38, "{k:?}");
        std::fs::remove_file(file).unwrap();
    }
}
