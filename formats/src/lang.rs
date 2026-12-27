//! The language of the texts of the editor. In the code they are in English. Each of the others is a file of the folder `lang`, that goes
//! next to the program, such as `es.tsv`: in each line, the English text, a tab and its translation. What is not there is seen in English. The runner does not choose any, and speaks English.
//!
//! - `t!("text")` is a text, and `tf!("{} of {name}", value; name = value)`, one with values inside. A translation may put them in
//!   another order, with `{0}` and `{1}`.
//! - `n!("text")` only marks one that is in a constant: whoever shows it uses `t!(CONSTANT)`.
//! - Two texts that are the same in English and not in other languages have a note at the end, that is not shown: `Open¦state`.

use std::collections::HashMap;
use std::fmt::{Display, Write};
use std::sync::OnceLock;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

#[macro_export]
macro_rules! t {
    ($t:expr) => { $crate::lang::tr($t) };
}

#[macro_export]
macro_rules! n {
    ($t:literal) => { $t };
}

#[macro_export]
macro_rules! tf {
    ($t:literal $(, $a:expr)*) => { $crate::lang::fill($crate::lang::tr($t), &[$(&$a as &dyn ::std::fmt::Display),*], &[]) };
    ($t:literal $(, $a:expr)*; $($n:ident = $v:expr),+) => {
        $crate::lang::fill($crate::lang::tr($t), &[$(&$a as &dyn ::std::fmt::Display),*], &[$((stringify!($n), &$v as &dyn ::std::fmt::Display)),+])
    };
}

/// The one that is always there, also when its file is not.
const SPANISH: &str = include_str!("../../lang/es.tsv");

pub struct Language {
    pub code: String,
    /// As its own people call it.
    pub name: String,
    texts: HashMap<String, String>,
    /// What goes before the decimals, and between the thousands.
    decimal: char,
    thousand: char,
}

impl Language {
    /// `under` has what the file does not say.
    fn new(code: &str, file: &str, under: Option<&str>) -> Language {
        let mut texts: HashMap<String, String> = under.into_iter().chain([file]).flat_map(read).collect();
        let mut said = |key: &str| texts.remove(key).filter(|t| !t.is_empty());
        let name = said("@name").unwrap_or_else(|| code.into());
        let mut sign = |key: &str, usual| said(key).and_then(|t| t.chars().next()).unwrap_or(usual);
        let (decimal, thousand) = (sign("@decimal", '.'), sign("@thousand", ','));
        Language { code: code.into(), name, texts, decimal, thousand }
    }
}

/// All of them, but for English, by their codes.
static ALL: OnceLock<Vec<Language>> = OnceLock::new();
/// Place of the chosen one in the list, and one more; 0 is English.
static CHOSEN: AtomicUsize = AtomicUsize::new(0);

/// Looks for the languages in the files `<code>.tsv` of a folder. Only the first time counts, before anything else of here.
pub fn load(folder: &Path) {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("tsv")));
    let found = files.filter_map(|f| Some((f.file_stem()?.to_str()?.to_lowercase(), String::from_utf8_lossy(&std::fs::read(&f).ok()?).into_owned())));
    let _ = ALL.set(list(found.collect()));
}

fn list(found: Vec<(String, String)>) -> Vec<Language> {
    let own = || Language::new("es", SPANISH, None);
    let mut all: Vec<_> = found.iter().filter(|f| f.0 != "en").map(|(code, text)| Language::new(code, text, (code == "es").then_some(SPANISH))).collect();
    if all.iter().all(|l| l.code != "es") {
        all.push(own());
    }
    all.sort_by(|a, b| a.code.cmp(&b.code));
    all
}

/// Those that can be chosen besides English.
pub fn all() -> &'static [Language] {
    ALL.get_or_init(|| list(vec![]))
}

fn now() -> Option<&'static Language> {
    CHOSEN.load(Ordering::Relaxed).checked_sub(1).and_then(|i| all().get(i))
}

/// Everything asked for from now on is in that language; in English, when there is no such one.
pub fn choose(code: &str) {
    CHOSEN.store(all().iter().position(|l| l.code == code).map_or(0, |i| i + 1), Ordering::Relaxed);
}

pub fn chosen() -> &'static str {
    now().map_or("en", |l| &l.code)
}

/// The texts of a file, with what is written in them as `\n`.
pub fn read(file: &str) -> impl Iterator<Item = (String, String)> {
    let plain = |t: &str| t.replace("\\n", "\n").replace("\\0", "\0").replace("\\\\", "\\");
    file.trim_start_matches('\u{feff}').lines().filter_map(move |l| l.split_once('\t').map(|(a, b)| (plain(a), plain(b))))
}

/// A text in the chosen language. It may also be one that is not known until then, such as those that the runner says.
pub fn tr(text: &str) -> &str {
    if let Some(t) = now().and_then(|l| l.texts.get(text)).filter(|t| !t.is_empty()) {
        return t;
    }
    text.split_once('¦').map_or(text, |t| t.0)
}

/// A number that is already written with a point, with what the language has instead.
pub fn decimals(number: String) -> String {
    match now() {
        Some(l) if l.decimal != '.' => number.replace('.', &l.decimal.to_string()),
        _ => number,
    }
}

/// What the language puts between the thousands.
pub fn thousand() -> char {
    now().map_or(',', |l| l.thousand)
}

/// Puts the values in a text: `{}`, the next one; `{0}`, the one of that place; `{name}`, the one with that name. `{{` is a brace.
pub fn fill(text: &str, list: &[&dyn Display], named: &[(&str, &dyn Display)]) -> String {
    let (mut out, mut rest, mut next) = (String::with_capacity(text.len() + 16), text, 0);
    while let Some(i) = rest.find(['{', '}']) {
        out += &rest[..i];
        let from = &rest[i..];
        if from.starts_with("{{") || from.starts_with("}}") {
            out += &from[..1];
            rest = &from[2..];
            continue;
        }
        let Some(end) = from.find('}').filter(|_| from.starts_with('{')) else {
            out += &from[..1];
            rest = &from[1..];
            continue;
        };
        let name = &from[1..end];
        let value = if name.is_empty() {
            next += 1;
            list.get(next - 1).copied()
        } else {
            name.parse::<usize>().ok().and_then(|n| list.get(n).copied()).or_else(|| named.iter().find(|n| n.0 == name).map(|n| n.1))
        };
        let _ = match value {
            Some(v) => write!(out, "{v}"),
            None => write!(out, "{{{name}}}"),
        };
        rest = &from[end + 1..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_go_where_the_text_says() {
        let (a, b) = (1, "two");
        assert_eq!(fill("{} of {name}, {{x}} {}", &[&a, &b], &[("name", &"n")]), "1 of n, {x} two");
        assert_eq!(fill("{1} {0} {none}", &[&a, &b], &[]), "two 1 {none}");
        assert_eq!(tf!("{} and {b}", 3; b = b), "3 and two");
        // What is inside of a value is not looked at.
        assert_eq!(fill("{}{}", &[&"{}", &"y"], &[]), "{}y");
    }

    #[test]
    fn a_note_is_not_shown() {
        assert_eq!((tr("Open¦state"), tr("not in any list")), ("Open", "not in any list"));
    }

    #[test]
    fn languages_come_from_their_files() {
        let l = list(vec![("fr".into(), "\u{feff}@name\tFrançais\r\nOpen\tOuvrir\r\n@decimal\t,\r\n".into()), ("es".into(), "Save\tGrabar\n".into()), ("en".into(), String::new())]);
        assert_eq!(l.iter().map(|l| (l.code.as_str(), l.name.as_str(), l.decimal, l.thousand)).collect::<Vec<_>>(), [("es", "Español", ',', '.'), ("fr", "Français", ',', ',')]);
        assert_eq!((l[1].texts.len(), l[1].texts["Open"].as_str()), (1, "Ouvrir"));
        // What the file does not say is the one of the program.
        assert!(l[0].texts["Save"] == "Grabar" && l[0].texts.len() > 1000);
        assert_eq!(list(vec![])[0].code, "es");
    }

    /// What there is between braces, sorted.
    fn places(text: &str) -> Vec<String> {
        let mut all: Vec<String> = text.replace("{{", "").replace("}}", "").split('{').skip(1).filter_map(|t| Some(t.split_once('}')?.0.to_string())).collect();
        // With their numbers they are the same ones.
        all.iter_mut().for_each(|p| if p.parse::<usize>().is_ok() { p.clear() });
        all.sort();
        all
    }

    /// Every text of the code is translated, and nothing else is.
    #[test]
    fn the_translation_is_whole() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut used = std::collections::BTreeSet::new();
        for folder in ["formats/src", "studio/src"] {
            for f in std::fs::read_dir(root.join(folder)).unwrap().map(|f| f.unwrap().path()) {
                if f.extension().is_some_and(|e| e == "rs") && !f.ends_with("lang.rs") {
                    texts(&std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n"), &mut used);
                }
            }
        }
        // Those that the runner says, and the editor shows as they come.
        let own = SPANISH.lines().skip_while(|l| *l != "# runner").filter_map(|l| l.split_once('\t')).map(|l| l.0.to_string());
        let all: Vec<(String, String)> = read(SPANISH).filter(|t| !t.0.starts_with('@')).collect();
        let known: std::collections::BTreeSet<_> = all.iter().map(|a| a.0.clone()).collect();
        assert_eq!(known.len(), all.len(), "there are repeated ones");
        assert_eq!(used.difference(&known).collect::<Vec<_>>(), Vec::<&String>::new(), "without translation");
        let own: std::collections::BTreeSet<_> = own.collect();
        assert_eq!(known.difference(&used).filter(|t| !own.contains(*t)).collect::<Vec<_>>(), Vec::<&String>::new(), "they are not used any more");
        for (a, b) in &all {
            assert_eq!(places(a), places(b), "{a}");
        }
    }

    fn texts(code: &str, out: &mut std::collections::BTreeSet<String>) {
        for start in ["t!(\"", "tf!(\"", "n!(\""] {
            for (i, _) in code.match_indices(start) {
                if code[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let (mut text, mut chars) = (String::new(), code[i + start.len()..].chars());
                while let Some(c) = chars.next().filter(|c| *c != '"') {
                    text.push(match c {
                        '\\' => match chars.next().unwrap() { 'n' => '\n', '0' => '\0', c => c },
                        c => c,
                    });
                }
                out.insert(text);
            }
        }
    }
}
