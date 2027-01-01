//! The persistent variables of a project and of a suite: they begin with what they kept, and what has changed is written when the run ends, however it ends.

use crate::value::Value;
use openguitest_formats::kept::{self, Kept};
use openguitest_formats::keyword::Declared;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A variable, as its file declares it.
#[derive(Clone, Debug)]
pub struct One {
    name: String,
    /// It keeps its value.
    persistent: bool,
    secret: bool,
    kind: &'static str,
}

pub fn all(list: &[Declared]) -> Vec<One> {
    list.iter().map(|d| One { name: d.name.value.clone(), persistent: d.kept.as_ref().is_some_and(|k| k.value.eq_ignore_ascii_case("True")), secret: d.secret, kind: d.kind }).collect()
}

/// Those of a file while the run goes on.
#[derive(Default)]
pub struct Keeper {
    file: PathBuf,
    suite: bool,
    list: Vec<One>,
    /// What each one kept before, or its initial value.
    began: HashMap<String, Kept>,
    /// What the command line gave: it is only for this run.
    given: HashMap<String, Kept>,
    /// The passwords as they began, to say that another one is not kept.
    secrets: HashMap<String, Value>,
}

/// What a variable has, in the type that it was declared with.
fn of(like: &Kept, now: &Value) -> Option<Kept> {
    Some(match like {
        Kept::Int(_) => Kept::Int(now.to_int().ok()?),
        Kept::Float(_) => Kept::Float(now.to_float().ok()?),
        Kept::Bool(_) => Kept::Bool(now.truthy().ok()?),
        Kept::Text(_) => match now {
            Value::Obj(_) | Value::List(_) => return None,
            other => Kept::Text(other.text()),
        },
        Kept::Hidden(_) => return None,
    })
}

/// `kind`, of which type it is, as `Declared` says it: it may have nothing at first.
fn initial(v: &Value, kind: &str) -> Option<Kept> {
    Some(match v {
        Value::Str(_) | Value::Empty | Value::Null if kind == "whole number" && v.text().is_empty() => Kept::Int(0),
        Value::Str(_) | Value::Empty | Value::Null if kind == "decimal" && v.text().is_empty() => Kept::Float(0.0),
        Value::Str(_) | Value::Empty | Value::Null if kind == "yes/no" && v.text().is_empty() => Kept::Bool(false),
        Value::Int(n) => Kept::Int(*n),
        Value::Float(f) => Kept::Float(*f),
        Value::Bool(b) => Kept::Bool(*b),
        Value::Str(_) | Value::Empty | Value::Null => Kept::Text(v.text()),
        _ => return None,
    })
}

fn value(k: &Kept) -> Value {
    match k {
        Kept::Int(n) => Value::Int(*n),
        Kept::Float(f) => Value::Float(*f),
        Kept::Bool(b) => Value::Bool(*b),
        Kept::Text(t) | Kept::Hidden(t) => Value::str(t),
    }
}

impl Keeper {
    /// Gives the variables what they kept. `own` is the project or the suite.
    pub fn begin(own: &Path, suite: bool, list: &[One], now: &mut HashMap<String, Value>) -> Keeper {
        let file = kept::file_of(own);
        let mut out = Keeper { suite, list: list.to_vec(), ..Keeper::default() };
        if !list.iter().any(|v| v.persistent) {
            return out;
        }
        let before = match std::fs::read(&file) {
            Ok(b) => kept::read(&String::from_utf8_lossy(&b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            // What it has is not known: writing it again would lose it.
            Err(e) => {
                eprintln!("warning: {} cannot be read, and its persistent variables begin with their initial value and are not kept: {e}", file.display());
                return out;
            }
        };
        out.file = file;
        let mut damaged = false;
        for v in list.iter().filter(|v| v.persistent) {
            let key = v.name.to_lowercase();
            let was = before.iter().find(|b| b.0.eq_ignore_ascii_case(&v.name)).and_then(|b| b.1.clone());
            if v.secret {
                // It goes back as it was: see `end`.
                out.secrets.extend(now.get(&key).map(|v| (key.clone(), v.clone())));
                if let Some(Kept::Text(t)) = was {
                    eprintln!("warning: the password {} begins with its initial value: what TestComplete kept of it is not read", v.name);
                    out.began.insert(key, Kept::Hidden(t));
                }
                continue;
            }
            let Some(like) = now.get(&key).and_then(|n| initial(n, v.kind)) else { continue };
            let same = |k: &Kept| std::mem::discriminant(k) == std::mem::discriminant(&like);
            // As TestComplete: from the first one of another type, none of them counts.
            damaged |= was.as_ref().is_some_and(|k| !same(k));
            let begins = was.filter(|_| !damaged).unwrap_or(like);
            now.insert(key.clone(), value(&begins));
            out.began.insert(key, begins);
        }
        if damaged {
            eprintln!("warning: some variables cannot be read, because what {} has is of another type: they begin with their initial value", out.file.display());
        }
        out
    }

    /// After the command line has given some of them.
    pub fn given(&mut self, names: impl Iterator<Item = String>, now: &HashMap<String, Value>) {
        for key in names.map(|n| n.to_lowercase()) {
            if let Some(k) = self.began.get(&key).and_then(|like| of(like, now.get(&key)?)) {
                self.given.insert(key, k);
            }
        }
    }

    /// Writes what has changed since the last time. Without any change the file is not touched.
    pub fn end(&mut self, now: &HashMap<String, Value>) {
        let open = |v: &Value| crate::secret::typed(v).ok();
        for v in self.list.iter().filter(|v| v.secret) {
            let key = v.name.to_lowercase();
            if let (Some(was), Some(is)) = (self.secrets.get(&key), now.get(&key)) && open(was) != open(is) {
                eprintln!("warning: the password {} has changed, and it is not kept for the next run", v.name);
                self.secrets.insert(key, is.clone());
            }
        }
        let last = |v: &One| {
            let key = v.name.to_lowercase();
            let began = self.began.get(&key)?;
            let ends = now.get(&key).and_then(|n| of(began, n));
            Some(ends.filter(|e| self.given.get(&key) != Some(e)).unwrap_or_else(|| began.clone()))
        };
        let all: Vec<(String, Option<Kept>)> = self.list.iter().map(|v| (v.name.clone(), if v.persistent { last(v) } else { None })).collect();
        if all.iter().all(|(n, v)| v.as_ref() == self.began.get(&n.to_lowercase())) {
            return;
        }
        let text = std::fs::read(&self.file).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
        // First apart: half a file would lose all of them.
        let apart = self.file.with_extension("tcLS.new");
        let done = std::fs::write(&apart, kept::written(text.as_deref(), self.suite, &all)).and_then(|_| std::fs::rename(&apart, &self.file));
        if let Err(e) = done {
            let _ = std::fs::remove_file(&apart);
            eprintln!("warning: the persistent variables could not be kept in {}: {e}", self.file.display());
            return;
        }
        // Another project of the suite may leave one as it was at first.
        for (name, value) in all {
            let key = name.to_lowercase();
            if let Some(v) = value.filter(|v| self.began.get(&key) != Some(v)) {
                self.given.remove(&key);
                self.began.insert(key, v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_go_from_one_run_to_the_next_one() {
        let dir = std::env::temp_dir().join(format!("openguitest-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (own, file) = (dir.join("P.mds"), dir.join("P.mds.tcLS"));
        let _ = std::fs::remove_file(&file);
        let one = |n: &str, persistent: bool| One { name: n.into(), persistent, secret: false, kind: "" };
        let list = [one("N", true), one("Name", true), one("Tmp", false), one("Yes", true)];
        let fresh = || HashMap::from([("n".to_string(), Value::Int(5)), ("name".into(), Value::str("a")), ("tmp".into(), Value::Int(7)), ("yes".into(), Value::Bool(false))]);
        let texts = |m: &HashMap<String, Value>| ["n", "name", "tmp", "yes"].map(|k| m[k].text());
        // Nothing changes: there is no file.
        let mut now = fresh();
        Keeper::begin(&own, false, &list, &mut now).end(&now);
        assert!(!file.exists());
        let mut k = Keeper::begin(&own, false, &list, &mut now);
        // One that a script left with another type keeps its own.
        now.extend([("n".to_string(), Value::str("42")), ("name".into(), Value::str("ñ\r\n")), ("tmp".into(), Value::Int(8)), ("yes".into(), Value::Bool(true))]);
        k.end(&now);
        let mut now = fresh();
        let mut k = Keeper::begin(&own, false, &list, &mut now);
        assert_eq!(texts(&now), ["42", "ñ\r\n", "7", "True"]);
        // What the command line gives is not kept, unless a test changes it.
        now.insert("n".into(), Value::Int(1));
        k.given(["N".to_string()].into_iter(), &now);
        let before = std::fs::read(&file).unwrap();
        k.end(&now);
        assert_eq!(std::fs::read(&file).unwrap(), before);
        now.insert("n".into(), Value::Int(2));
        k.end(&now);
        let mut now = fresh();
        Keeper::begin(&own, false, &list, &mut now);
        assert_eq!(texts(&now)[0], "2");
        // From one of another type on, all with their initial value.
        let text = std::fs::read_to_string(&file).unwrap().replace("name=\"strvalue\" type=\"H\" value=\"F1000D000A00\"", "name=\"intvalue\" type=\"I\" value=\"3\"");
        std::fs::write(&file, text).unwrap();
        let mut now = fresh();
        Keeper::begin(&own, false, &list, &mut now);
        assert_eq!(texts(&now), ["2", "a", "7", "False"]);
        // One that has nothing at first is of its type too, and does not take the others with it.
        let list = [One { kind: "whole number", ..one("N", true) }, one("Name", true)];
        let bare = || HashMap::from([("n".to_string(), Value::str("")), ("name".into(), Value::str("a"))]);
        let mut now = bare();
        let mut k = Keeper::begin(&own, false, &list, &mut now);
        now.extend([("n".to_string(), Value::Int(9)), ("name".into(), Value::str("b"))]);
        k.end(&now);
        let mut now = bare();
        Keeper::begin(&own, false, &list, &mut now);
        assert_eq!((now["n"].text(), now["name"].text()), ("9".into(), "b".into()));
        // What cannot be read is not written: a folder in its place.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        let mut now = bare();
        let mut k = Keeper::begin(&own, false, &list, &mut now);
        now.insert("n".into(), Value::Int(1));
        k.end(&now);
        assert!(file.is_dir() && !dir.join("P.mds.tcLS.new").exists() && !dir.join("P.mds.new").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
