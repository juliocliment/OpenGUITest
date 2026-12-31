//! What can be typed at a place of a script: names of the map, routines, things of the project and what TestComplete has.

use crate::languages::{self, Language};
use crate::members;
use crate::namemap::Map;
use crate::script::{self, Piece};
use crate::syntax::{Routine, Unit};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A variable or a parameter that is seen from there.
    Local,
    Routine,
    Unit,
    /// An object of TestComplete.
    Object,
    /// What an object has.
    Member,
    /// Of the map of names.
    Control,
    /// Something of the project: a test, a table, a variable…
    Own,
    Keyword,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub name: String,
    pub kind: Kind,
    /// Its parameters, or where it is from.
    pub about: String,
}

/// What there is in the project, for all its scripts.
#[derive(Default)]
pub struct Names {
    pub map: Map,
    /// By their name in lower case.
    pub units: HashMap<String, Unit>,
    /// The scripts, as they are written.
    pub scripts: Vec<String>,
    pub tests: Vec<String>,
    pub tables: Vec<String>,
    pub files: Vec<String>,
    pub xmls: Vec<String>,
    pub databases: Vec<String>,
    pub objects: Vec<String>,
    pub regions: Vec<String>,
    /// The sets of the image repository, with the controls of each one.
    pub images: Vec<(String, Vec<String>)>,
    pub apps: Vec<String>,
    pub variables: Vec<String>,
    pub suite_variables: Vec<String>,
    /// The test whose code is being written.
    pub own: Option<Own>,
    /// What the open program has said that its controls have, by their alias in lower case. It goes before what their class seems to have.
    pub live: HashMap<String, Vec<Offer>>,
}

/// What a test has, for the code of its steps.
pub struct Own {
    pub name: String,
    pub parameters: Vec<String>,
    pub variables: Vec<String>,
}

/// What can go at a place, and where the word that is being typed begins: it is what an offer replaces.
#[derive(Debug, Clone, PartialEq)]
pub struct Offers {
    pub from: usize,
    pub list: Vec<Offer>,
}

fn offer(name: &str, kind: Kind) -> Offer {
    Offer { name: name.into(), kind, about: String::new() }
}

fn words<'a>(text: &'a str, kind: Kind) -> impl Iterator<Item = Offer> + 'a {
    text.split_whitespace().map(move |w| offer(w, kind))
}

fn signed(r: &Routine) -> String {
    r.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")
}

/// The control of the map whose members would go at a place of a script: `Aliases.APP.Form` in `Aliases.APP.Form.Cl`, or in `x.` when it was given that.
pub fn control_at(names: &Names, path: &Path, text: &str, at: usize) -> Option<String> {
    let all = languages::pieces(path, text);
    let before: Vec<_> = all.iter().filter(|(r, p)| r.start < at && *p != Piece::Comment).collect();
    let mut end = before.len();
    if before.last().is_some_and(|(r, p)| r.end >= at && matches!(p, Piece::Name | Piece::Keyword)) {
        end -= 1;
    }
    let point = end.checked_sub(1).filter(|p| &text[before[*p].0.clone()] == ".")?;
    let chain = settled(names, followed(names, Language::of(path), chain(text, &before, point)?, path, text, before[point].0.start));
    let alias = chain.join(".");
    (chain.len() > 1 && chain[0] == "aliases").then(|| names.map.objects.iter().find(|o| o.alias.eq_ignore_ascii_case(&alias)).map(|o| o.alias.clone()))?
}

/// A script of DelphiScript, or the code of a step.
pub fn at(names: &Names, unit: &str, text: &str, at: usize, asked: bool) -> Option<Offers> {
    at_in(names, Path::new(""), unit, text, at, asked)
}

/// `path` says the language. `asked`: also without having typed anything, and what has the word in the middle. Without it, a word that is already whole offers nothing.
pub fn at_in(names: &Names, path: &Path, unit: &str, text: &str, at: usize, asked: bool) -> Option<Offers> {
    let language = Language::of(path);
    let all = languages::pieces(path, text);
    let before: Vec<_> = all.iter().filter(|(r, p)| r.start < at && *p != Piece::Comment).collect();
    // Inside a comment or a text. An open one goes to the end of its line.
    if all.iter().any(|(r, p)| matches!(p, Piece::Comment | Piece::Text) && r.start < at && (at < r.end || at == r.end && open(language, &text[r.clone()], *p))) {
        return units_named(names, language, unit, text, at);
    }
    let word = |i: usize| before.get(i).map_or("", |(r, _)| &text[r.start..r.end.min(at)]);
    let mut end = before.len();
    let typed = match before.last() {
        Some((r, p)) if r.end >= at && matches!(p, Piece::Name | Piece::Keyword) => {
            end -= 1;
            r.start
        }
        Some((r, Piece::Number)) if r.end >= at => return None,
        _ => at,
    };
    let start = text[typed..at].to_lowercase();
    let last = if end > 0 { word(end - 1) } else { "" };
    let mut list: Vec<Offer> = if last == "." {
        members_of(names, &settled(names, followed(names, language, chain(text, &before, end - 1)?, path, text, before[end - 1].0.start)), asked)
    } else {
        if start.chars().count() < 2 && !asked || ["procedure", "function", "def", "sub", "class", "dim", "let"].iter().any(|k| last.eq_ignore_ascii_case(k)) {
            return None;
        }
        // The last word that says where it is: `uses A, B`.
        let uses = match language {
            None => (0..end).rev().map(word).take_while(|w| *w != ";").any(|w| w.eq_ignore_ascii_case("uses")),
            Some(Language::Python) => ["import", "from"].contains(&text[..typed].rsplit('\n').next().unwrap_or("").split_whitespace().next().unwrap_or("")) && ["import", "from", ","].contains(&last),
            _ => false,
        };
        if uses { names.scripts.iter().filter(|s| !s.eq_ignore_ascii_case(unit)).map(|s| offer(s, Kind::Unit)).collect() } else { match language { None => alone(names, unit, text, at), Some(l) => alone_in(names, l, path, unit, text, at) } }
    };
    if !asked && list.iter().any(|o| o.name.eq_ignore_ascii_case(&start)) {
        return None;
    }
    let rank = |o: &Offer| {
        let low = o.name.to_lowercase();
        if low.starts_with(&start) { Some(0) } else { (asked && low.contains(&start)).then_some(1) }
    };
    list.retain(|o| rank(o).is_some());
    // What is nearest goes first; of the same name, only the first one.
    list.sort_by_cached_key(|o| (rank(o), if matches!(o.kind, Kind::Local | Kind::Control) { 0 } else { 1 }, o.name.to_lowercase()));
    let mut seen = BTreeSet::new();
    list.retain(|o| seen.insert(o.name.to_lowercase()));
    (!list.is_empty()).then_some(Offers { from: typed, list })
}

/// Whether what is typed after a comment or a text would still be in it.
fn open(language: Option<Language>, piece: &str, kind: Piece) -> bool {
    let whole = |mark: &str| piece.len() >= 2 * mark.len() && piece.ends_with(mark);
    match kind {
        Piece::Comment if language.is_some() => !(piece.starts_with("/*") && piece.len() > 3 && piece.ends_with("*/")),
        _ if language.is_some() => {
            let three = piece.get(..3).filter(|m| ["\"\"\"", "'''"].contains(m));
            !whole(three.unwrap_or(piece.get(..1).unwrap_or("")))
        }
        Piece::Comment => piece.starts_with("//") || piece.starts_with('{') && !piece.ends_with('}') || piece.starts_with("(*") && !piece.ends_with("*)"),
        _ => piece.starts_with(['\'', '"']) && (piece.len() == 1 || !piece.ends_with(&piece[..1])),
    }
}

/// After `//USEUNIT` or `'USEUNIT`, that are comments, the scripts.
fn units_named(names: &Names, language: Option<Language>, unit: &str, text: &str, at: usize) -> Option<Offers> {
    let mark = match language? { Language::VBScript => "'", Language::Python => return None, _ => "//" };
    let line = text[..at].rsplit('\n').next()?;
    let rest = line.strip_prefix(mark)?.trim_start();
    let typed = rest.get(..7).filter(|w| w.eq_ignore_ascii_case("USEUNIT")).map(|_| &rest[7..]).filter(|r| r.starts_with(' '))?.trim_start();
    let low = typed.to_lowercase();
    let list: Vec<Offer> = names.scripts.iter().filter(|s| !s.eq_ignore_ascii_case(unit) && s.to_lowercase().starts_with(&low) && !s.eq_ignore_ascii_case(typed)).map(|s| offer(s, Kind::Unit)).collect();
    (!list.is_empty()).then_some(Offers { from: at - typed.len(), list })
}

/// The names before a point, in lower case: of `Project.Variables.`, both. What is in brackets does not count, but a text by itself, as in `Sys["Process"]`, that goes with its quote:
/// see `settled`. Nothing when it does not begin with a name.
fn chain(text: &str, before: &[&(std::ops::Range<usize>, Piece)], mut point: usize) -> Option<Vec<String>> {
    let mut out = Vec::new();
    loop {
        let mut i = point.checked_sub(1)?;
        let mut deep = 0;
        // A member of an object may have the name of a word of the language.
        let name = |i: usize| before[i].1 == Piece::Name || before[i].1 == Piece::Keyword && i.checked_sub(1).is_some_and(|p| &text[before[p].0.clone()] == ".");
        loop {
            if deep == 0 && i > 2 && &text[before[i].0.clone()] == "]" && &text[before[i - 2].0.clone()] == "[" && before[i - 1].1 == Piece::Text {
                let said = &text[before[i - 1].0.clone()];
                out.push(format!("\"{}", said.trim_matches(['"', '\'']).to_lowercase()));
                i -= 3;
                continue;
            }
            match &text[before[i].0.clone()] {
                ")" | "]" => deep += 1,
                "(" | "[" => deep -= 1,
                _ => {}
            }
            if deep == 0 && name(i) {
                break;
            }
            // A bracket that is not of a call.
            if deep < 0 || deep == 0 && !matches!(&text[before[i].0.clone()], "(" | "[") {
                return None;
            }
            i = i.checked_sub(1)?;
        }
        out.push(text[before[i].0.clone()].to_lowercase());
        match i.checked_sub(1) {
            Some(p) if &text[before[p].0.clone()] == "." => point = p,
            _ => break,
        }
    }
    out.reverse();
    Some(out)
}

/// Without the texts in brackets that are not a member: `Sys["Process"]("x")` is as `Sys.Process("x")`, and in `Value["City"]` it is only which one.
fn settled(names: &Names, chain: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in chain {
        match word.strip_prefix('"') {
            None => out.push(word),
            Some(said) => {
                let own = out[0] == "aliases" && names.map.has(&format!("{}.{said}", out.join("."))) || sort_of(names, &out).is_some_and(|s| members::all_of(s).iter().any(|m| m.0.eq_ignore_ascii_case(said)));
                if own {
                    out.push(said.into());
                }
            }
        }
    }
    out
}

/// What some names give, one after another, by its name in `members`: that of `Sys.Process("x").Window("y")` is a control.
fn sort_of(names: &Names, chain: &[String]) -> Option<&'static str> {
    let first = chain.first()?.as_str();
    if names.units.contains_key(first) {
        return None;
    }
    let has = |list: &[String], name: &String| list.iter().any(|n| n.eq_ignore_ascii_case(name));
    let (mut sort, mut at) = match (first, chain.get(1)) {
        // The longest name that the map has; what follows is asked to that control.
        ("aliases", _) => ("Control", (2..=chain.len()).rev().find(|n| names.map.has(&chain[..*n].join(".")))?),
        ("testedapps", Some(app)) if has(&names.apps, app) => ("TestedApp", 2),
        _ => (members::HELPERS.iter().chain(members::OBJECTS).find(|o| o.0.eq_ignore_ascii_case(first))?.0, 1),
    };
    while let Some(member) = chain.get(at) {
        (sort, at) = (members::given(sort, member)?, at + 1);
    }
    Some(sort)
}

/// What a variable stands for, when it was given an object, by its name or by a call that gives it: with `x := Aliases.APP.Form;`, that form for `x`.
fn followed(names: &Names, language: Option<Language>, mut chain: Vec<String>, path: &Path, text: &str, at: usize) -> Vec<String> {
    let start = routines(path, text).iter().rev().find(|r| r.range.start < at).map_or(0, |r| r.range.start);
    let code = &text[start..at];
    let all: Vec<_> = languages::pieces(path, code).into_iter().filter(|p| p.1 != Piece::Comment).collect();
    let word = |i: usize| all.get(i).map_or("", |p| &code[p.0.clone()]);
    // `:=` are two pieces; in the others there is only one, that is not the first one of `==`.
    let sign = if language.is_none() { 2 } else { 1 };
    let given_at = |i: usize| if language.is_none() { word(i + 1) == ":" && word(i + 2) == "=" } else { word(i + 1) == "=" && word(i + 2) != "=" };
    // In the others, a statement ends with its line too.
    let split = |i: usize| code[all[i - 1].0.end..all[i].0.start].contains('\n');
    let ends = |i: usize| match language {
        None => word(i) == ";" || word(i).eq_ignore_ascii_case("end") || word(i).eq_ignore_ascii_case("else"),
        Some(_) => i >= all.len() || word(i) == ";" || split(i),
    };
    let mut until = all.len();
    // One may be given another one.
    for _ in 0..5 {
        let first = chain[0].as_str();
        if names.units.contains_key(first) || members::HELPERS.iter().chain(members::OBJECTS).any(|o| o.0.eq_ignore_ascii_case(first)) {
            break;
        }
        // The last time that it was given something, whole.
        let Some(i) = (0..until).rev().find(|&i| word(i).eq_ignore_ascii_case(first) && given_at(i) && (i == 0 || word(i - 1) != ".")) else { break };
        let mut given = Vec::new();
        let mut j = i + 1 + sign;
        while all.get(j).is_some_and(|p| p.1 == Piece::Name || p.1 == Piece::Keyword && !given.is_empty()) {
            given.push(word(j).to_lowercase());
            j += 1;
            // What it is called with, and what it is asked for.
            while !ends(j) && matches!(word(j), "(" | "[") {
                let Some(close) = closing(&word, j, all.len()) else { return chain };
                if word(j) == "[" && close == j + 2 && all[j + 1].1 == Piece::Text {
                    given.push(format!("\"{}", word(j + 1).trim_matches(['"', '\'']).to_lowercase()));
                }
                j = close + 1;
            }
            // In JavaScript the point may be in the next line.
            if word(j) != "." || ends(j) && !(language.is_some_and(|l| matches!(l.engine(), Language::JavaScript | Language::JScript))) {
                break;
            }
            j += 1;
        }
        // Something else follows, as in a sum.
        if given.is_empty() || !ends(j) {
            break;
        }
        given.extend(chain.drain(1..));
        (chain, until) = (given, i);
    }
    chain
}

/// Where the bracket that opens at a place is closed.
fn closing<'a>(word: &impl Fn(usize) -> &'a str, from: usize, all: usize) -> Option<usize> {
    let mut deep = 0;
    (from..all).find(|&i| {
        match word(i) {
            "(" | "[" => deep += 1,
            ")" | "]" => deep -= 1,
            _ => {}
        }
        deep == 0
    })
}

/// What an object that something gives has.
fn of_sort(names: &Names, chain: &[String]) -> Vec<Offer> {
    sort_of(names, chain).map_or(vec![], |s| members::all_of(s).into_iter().map(|m| offer(m.0, Kind::Member)).collect())
}

fn members_of(names: &Names, chain: &[String], asked: bool) -> Vec<Offer> {
    let own = |list: &[String]| list.iter().map(|n| offer(n, Kind::Own)).collect::<Vec<_>>();
    let first = chain[0].as_str();
    if first == "aliases" {
        let alias = chain.join(".");
        // What a control gives: another one, a picture… Of others, such as its rows, nothing is known.
        if chain.len() > 1 && !names.map.has(&alias) {
            return of_sort(names, chain);
        }
        let head = format!("{alias}.");
        let mut out: Vec<Offer> = names.map.objects.iter().filter(|o| o.depth + 2 == chain.len() + 1 && o.alias.to_lowercase().starts_with(&head))
            .map(|o| offer(o.alias.rsplit('.').next().unwrap_or(""), Kind::Control)).collect();
        if let Some(live) = names.live.get(&alias) {
            out.extend(live.iter().cloned());
            out.extend(words(members::OF_CONTROLS, Kind::Member));
            return out;
        }
        if chain.len() > 1 {
            let class = names.map.objects.iter().find(|o| o.alias.eq_ignore_ascii_case(&alias)).and_then(|o| o.criteria.iter().find(|c| c.0 == "ClassName" || c.0 == "NativeDelphiObject.ClassName").map(|c| c.1.as_str()));
            // Asked for, all that a control may have: its class may be more than it seems.
            match class.and_then(members::of_class).filter(|_| !asked) {
                Some(own) => out.extend(own.into_iter().flat_map(|w| words(w, Kind::Member))),
                None => out.extend(members::CONTROLS.iter().map(|c| c.1).chain(members::CLASSES.iter().map(|c| c.2)).flat_map(|w| words(w, Kind::Member))),
            }
            out.extend(words(members::OF_CONTROLS, Kind::Member));
        }
        return out;
    }
    let variables = |list: &[String]| own(list).into_iter().chain(words(members::VARIABLES, Kind::Member)).collect();
    match (first, chain.len(), chain.get(1).map(String::as_str)) {
        ("keywordtests", 3, Some(test)) => {
            let of = names.own.as_ref().filter(|o| o.name.eq_ignore_ascii_case(test));
            return match chain[2].as_str() {
                "variables" => of.map_or(vec![], |o| own(&o.variables)),
                "parameters" => of.map_or(vec![], |o| own(&o.parameters)),
                _ => vec![],
            };
        }
        ("project", 2, Some("variables")) => return variables(&names.variables),
        ("projectsuite", 2, Some("variables")) => return variables(&names.suite_variables),
        ("keywordtests", 2, _) => return words("Parameters Run Variables", Kind::Member).collect(),
        ("objects", 2, Some(one)) if members::given(first, one).is_none() => return words("Check ChildByName ChildCount Children Name Properties PropertyByName PropertyCount", Kind::Member).collect(),
        ("tables" | "files" | "regions" | "xml", 2, Some(one)) if members::given(first, one).is_none() => return words("Check", Kind::Member).collect(),
        ("imagerepository", 2, Some(set)) => return names.images.iter().find(|s| s.0.eq_ignore_ascii_case(set)).map_or(vec![], |s| own(&s.1)),
        ("imagerepository", 3, _) => return crate::steps::OF_IMAGE.iter().map(|o| offer(o.0, Kind::Member)).collect(),
        ("dbtables", 2, _) => return words("Check Compare Name ColumnCount ColumnIndex ConnectionString RowCount Values", Kind::Member).collect(),
        ("win32api", 2, Some(structure)) => return members::fields_of(structure).into_iter().map(|f| offer(f, Kind::Member)).collect(),
        (_, 1, _) => {}
        _ => return of_sort(names, chain),
    }
    // A unit goes before: a script may be called as something of TestComplete.
    if let Some(u) = names.units.get(first) {
        return exported(u, "");
    }
    let mut out = match first {
        "keywordtests" => own(&names.tests),
        "tables" => own(&names.tables),
        "files" => own(&names.files),
        "xml" => own(&names.xmls),
        "dbtables" => own(&names.databases),
        "regions" => own(&names.regions),
        "objects" => own(&names.objects),
        "imagerepository" => names.images.iter().map(|s| offer(&s.0, Kind::Own)).collect(),
        "testedapps" => own(&names.apps),
        "win32api" => members::of_windows().map(|n| offer(n, Kind::Member)).collect(),
        _ => vec![],
    };
    out.extend(members::HELPERS.iter().chain(members::OBJECTS).filter(|o| o.0.eq_ignore_ascii_case(first)).flat_map(|o| words(o.1, Kind::Member)));
    out
}

fn exported(u: &Unit, about: &str) -> Vec<Offer> {
    let told = |p: String| match (p.is_empty(), about.is_empty()) {
        (_, true) => p,
        (true, _) => about.to_string(),
        _ => format!("{p} · {about}"),
    };
    let routines = u.routines.iter().map(|r| Offer { name: r.name.clone(), kind: Kind::Routine, about: told(signed(r)) });
    let others = u.foreign.iter().flat_map(|f| &f.names).map(|n| Offer { name: n.clone(), kind: Kind::Local, about: about.into() });
    routines.chain(u.globals.iter().map(|g| Offer { name: g.name.clone(), kind: Kind::Local, about: about.into() })).chain(others).collect()
}

/// What is declared in a stretch of a script, that may not be right: `(a, b: string)` and `var c; d: Integer;`.
fn declared(text: &str) -> Vec<Offer> {
    let all: Vec<_> = script::pieces(text).into_iter().filter(|p| p.1 != Piece::Comment).collect();
    let word = |i: usize| all.get(i).map_or("", |p| &text[p.0.clone()]);
    (1..all.len()).filter(|&i| {
        let after = ["(", ",", ";", "var", "const"].iter().any(|w| word(i - 1).eq_ignore_ascii_case(w));
        all[i].1 == Piece::Name && after && [":", ",", ")", ";", "="].contains(&word(i + 1))
    }).map(|i| offer(word(i), Kind::Local)).collect()
}

fn routines(path: &Path, text: &str) -> Vec<script::Place> {
    if Language::of(path).is_some() { languages::places(path, text) } else { script::routines(text) }
}

/// The same as `alone` in the other languages.
fn alone_in(names: &Names, language: Language, path: &Path, unit: &str, text: &str, at: usize) -> Vec<Offer> {
    let mut out = Vec::new();
    let Ok(own) = languages::unit(path, unit, text) else { return out };
    // What is given a value in its routine, or declared in it, wherever it is; and its parameters.
    if let Some((r, place)) = own.routines.iter().zip(routines(path, text)).rev().find(|(_, p)| p.range.start < at) {
        out.extend(r.params.iter().map(|p| offer(&p.name, Kind::Local)));
        let code = &text[place.at.end..place.range.end];
        let all: Vec<_> = languages::pieces(path, code).into_iter().filter(|p| p.1 != Piece::Comment).collect();
        let word = |i: usize| all.get(i).map_or("", |p| &code[p.0.clone()]);
        // The one that is being typed is not known yet.
        let typing = |i: usize| all.get(i).is_some_and(|p| place.at.end + p.0.end == at);
        out.extend((0..all.len()).filter(|&i| all[i].1 == Piece::Name && !typing(i)).filter(|&i| {
            let before = if i == 0 { "" } else { word(i - 1) };
            let declares = ["var", "let", "const", "dim", "redim", "for", "each", "as"].iter().any(|k| before.eq_ignore_ascii_case(k));
            declares || before != "." && word(i + 1) == "=" && word(i + 2) != "="
        }).map(|i| offer(word(i), Kind::Local)));
    }
    out.extend(exported(&own, ""));
    out.extend(names.scripts.iter().filter(|s| !s.eq_ignore_ascii_case(unit)).map(|s| offer(s, Kind::Unit)));
    out.extend(members::HELPERS.iter().chain(members::OBJECTS).map(|o| offer(o.0, Kind::Object)));
    out.extend(words(languages::functions_of(language), Kind::Member));
    out.extend(languages::keywords(language).map(|k| offer(k, Kind::Keyword)));
    out
}

/// What can begin an expression or a statement.
fn alone(names: &Names, unit: &str, text: &str, at: usize) -> Vec<Offer> {
    let routines = script::routines(text);
    let mut out = Vec::new();
    if let Some(r) = routines.iter().rev().find(|r| r.range.start < at) {
        let own = &text[r.range.clone()];
        let body = script::pieces(own).into_iter().find(|(p, k)| *k == Piece::Keyword && own[p.clone()].eq_ignore_ascii_case("begin")).map_or(own.len(), |(p, _)| p.start);
        out.extend(declared(&own[..body]));
        out.push(offer("Result", Kind::Local));
    }
    let head = &text[..routines.first().map_or(text.len(), |r| r.range.start)];
    // Not the units that it uses, that are separated by commas too.
    let from = script::pieces(head).into_iter().find(|(p, k)| *k == Piece::Keyword && ["var", "const"].iter().any(|w| head[p.clone()].eq_ignore_ascii_case(w))).map_or(head.len(), |(p, _)| p.start);
    out.extend(declared(&head[from..]));
    out.extend(routines.iter().map(|r| {
        // Its parameters, as they are written now.
        let rest = text[r.at.end..].trim_start();
        let about = rest.strip_prefix('(').and_then(|t| t.split_once(')')).map_or(String::new(), |t| t.0.split_whitespace().collect::<Vec<_>>().join(" "));
        Offer { name: r.name.clone(), kind: Kind::Routine, about }
    }));
    for u in uses_of(head) {
        if let Some(found) = names.units.get(&u.to_lowercase()) {
            out.extend(exported(found, &u));
        }
    }
    out.extend(names.scripts.iter().filter(|s| !s.eq_ignore_ascii_case(unit)).map(|s| offer(s, Kind::Unit)));
    out.extend(members::HELPERS.iter().chain(members::OBJECTS).map(|o| offer(o.0, Kind::Object)));
    out.extend(words(members::FUNCTIONS, Kind::Member));
    out.extend(script::KEYWORDS.iter().map(|k| offer(k, Kind::Keyword)));
    out
}

/// The units of its `uses`.
fn uses_of(head: &str) -> Vec<String> {
    let all: Vec<_> = script::pieces(head).into_iter().filter(|p| p.1 != Piece::Comment).collect();
    let word = |i: usize| &head[all[i].0.clone()];
    let Some(i) = (0..all.len()).find(|i| word(*i).eq_ignore_ascii_case("uses")) else { return vec![] };
    (i + 1..all.len()).take_while(|i| word(*i) != ";").filter(|i| all[*i].1 == Piece::Name).map(|i| word(i).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_unit;
    use crate::xml::Doc;

    /// `|` is where the cursor is.
    fn offered(code: &str, asked: bool) -> Vec<String> {
        let place = code.find('|').unwrap();
        let text = code.replace('|', "");
        let names = Names {
            map: Map::read(&Doc::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixture/Map.tcNM"))).unwrap()),
            units: HashMap::from([("other".into(), parse_unit("Other", "var gOther; procedure Shared(a, b); begin end;").unwrap()), ("far".into(), parse_unit("Far", "procedure Shhh; begin end;").unwrap())]),
            scripts: vec!["Me".into(), "Other".into(), "Far".into()], tests: vec!["First".into()], tables: vec!["Prices".into()], variables: vec!["user".into()], own: Some(Own { name: "First".into(), parameters: vec!["who".into()], variables: vec!["total".into()] }), suite_variables: vec!["server".into()], ..Default::default()
        };
        at(&names, "Me", &text, place, asked).map_or(vec![], |o| {
            assert!(o.from <= place && text[o.from..place].chars().all(|c| c.is_alphanumeric() || c == '_'));
            o.list.into_iter().map(|o| o.name).collect()
        })
    }

    #[test]
    fn what_an_object_has() {
        let one = |c: &str| offered(&format!("procedure A; begin {c}"), false);
        assert_eq!(one("Aliases.|"), ["APP"]);
        assert_eq!(one("x := aliases.app.Form|"), ["FormA", "FormB"]);
        // Its controls go before what any control has.
        assert_eq!(offered("procedure A; begin Aliases.APP.FormA.|", false)[..2], ["Accept", "Activate"]);
        assert_eq!(offered("procedure A; begin Aliases.APP.FormB.|", false)[..2], ["btn", "Activate"]);
        let button = one("Aliases.APP.FormA.Accept.Cl|");
        assert!(button.contains(&"Click".into()) && button.contains(&"ClickButton".into()), "{button:?}");
        assert!(one("Aliases.APP.FormA.Rows(3).|").is_empty() && one("lost.|").is_empty() && one("(a + b).|").is_empty());
        // What a variable was given, also through another one.
        assert_eq!(one("x := Aliases.APP; y := x.FormA; x.|")[..2], ["FormA", "FormB"]);
        assert_eq!(one("x := Aliases.APP; y := x.FormA; y.Acc|"), ["Accept"]);
        assert!(one("x := Aliases.APP.FormA.Rows(3); x.|").is_empty() && one("x := x; x.|").is_empty() && one("x.Name := Aliases.APP; x.|").is_empty());
        assert_eq!((one("KeywordTests.First.Variables.|"), one("KeywordTests.first.Parameters.|"), one("KeywordTests.Other.Variables.|")), (vec!["total".into()], vec!["who".into()], vec![]));
        assert_eq!(one("aqFile.Read|"), ["ReadWholeTextFile"]);
        assert_eq!(one("Project.Variables.us|"), ["user"]);
        assert_eq!(one("ProjectSuite.Variables.s|"), ["server"]);
        assert_eq!(one("if KeywordTests.F| then"), ["First"]);
        assert_eq!(one("KeywordTests.First.r|"), ["Run"]);
        assert_eq!(one("Tables.P|"), ["Prices"]);
        assert_eq!(one("Far.|"), ["Shhh"]);
        // Whole, there is nothing to offer unless it is asked.
        assert!(one("aqFile.Exists|").is_empty() && one("Log.Message('Aliases.|')").is_empty() && one("// Aliases.|").is_empty() && one("x := 'Aliases.|").is_empty());
        assert!(offered("procedure A; begin aqFile.size|", true) == ["GetSize"] && one("aqFile.size|").is_empty());
    }

    /// The same names, in the other languages.
    #[test]
    fn the_other_languages_are_completed() {
        let names = || {
            let map = Map::read(&Doc::open(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixture/Map.tcNM"))).unwrap());
            let other = |e: &str, t: &str| languages::unit(Path::new(e), "Other", t).unwrap();
            Names { map, scripts: vec!["Me".into(), "Other".into()], units: HashMap::from([("other".into(), other("Other.js", "var shared = 1;\nfunction Sum(a, b) {}"))]), variables: vec!["user".into()], ..Default::default() }
        };
        let of = |file: &str, code: &str, asked: bool| {
            let (place, text) = (code.find('|').unwrap(), code.replace('|', ""));
            at_in(&names(), Path::new(file), "Me", &text, place, asked).map_or(vec![], |o| o.list.into_iter().map(|o| o.name).collect::<Vec<_>>())
        };
        // By what follows a point, and what a variable was given. The end of a line is that of a statement.
        for (file, code) in [("a.js", "function f() {\n  var x = Aliases.APP\n  x.Form|\n}"), ("a.sj", "function f() { x = Aliases.APP; x.Form| }"), ("a.svb", "Sub f\n  Set x = Aliases.APP\n  x.Form|\nEnd Sub"), ("a.py", "def f():\n  x = Aliases.APP\n  x.Form|")] {
            assert_eq!(of(file, code, false), ["FormA", "FormB"], "{file}");
            assert_eq!(of(file, &code.replace("Aliases.APP", "Aliases.APP.Rows('a')"), false), [""; 0], "{file}");
            assert_eq!(of(file, &code.replace("x.Form|", "Project.Variables.us|"), false), ["user"], "{file}");
            // A comparison gives nothing.
            assert!(of(file, &code.replace("x = Aliases.APP", "x == Aliases.APP"), false).is_empty(), "{file}");
        }
        assert_eq!(of("a.js", "function f() { Other.s| }", false), ["shared", "Sum"]);
        // What is seen from there: its variables and its parameters, and not those of another routine.
        let js = "var mine = 1;\nfunction f(first) { let second = 2; for (const third of []) {} | }\nfunction g(hidden) {}";
        let one = |c: &str| of("a.js", &js.replace('|', c), false);
        assert_eq!((one("fir|"), one("sec|"), one("thir|"), one("mi|")), (vec!["first".into()], vec!["second".into()], vec!["third".into()], vec!["mine".into()]));
        assert!(one("hid|").is_empty() && one("'fir|'").is_empty() && one("/* fir|").is_empty() && one("newname| = 1;").is_empty());
        assert_eq!((one("aqStr|"), one("typeo|"), one("parseF|")), (vec!["aqString".into()], vec!["typeof".into()], vec!["parseFloat".into()]));
        assert_eq!(of("a.svb", "Function f(ByVal first)\n  Dim second\n  sec|\nEnd Function", false), ["second"]);
        assert_eq!(of("a.py", "def f(first, second=2):\n  with open('a') as third:\n    thi|", false), ["third"]);
        assert!(of("a.svb", "x = 1 ' Aliases.|", false).is_empty() && of("a.py", "# Aliases.|", false).is_empty() && of("a.py", "'''Aliases.|", false).is_empty());
        // The scripts, where they are said.
        assert_eq!((of("a.js", "//USEUNIT Ot|", false), of("a.svb", "'USEUNIT |", false), of("a.py", "import |", true), of("a.py", "from Ot|", false)), (vec!["Other".into()], vec!["Other".into()], vec!["Other".into()], vec!["Other".into()]));
        assert!(of("a.js", "// USE Ot|", false).is_empty() && of("a.js", "function Oth|", false).is_empty());
    }

    #[test]
    fn what_a_call_gives() {
        let one = |c: &str| offered(&format!("procedure A; begin {c}"), false);
        // By its call, one after another, and by the variable that keeps it.
        assert_eq!((one("Sys.Process('a').Termi|"), one("Sys.Process('a', 2).Window('b', '*').ClickBut|")), (vec!["Terminate".into()], vec!["ClickButton".into()]));
        assert_eq!(one("p := Sys.Process('a'); w := p.Window('b', f(1, 'x')); w := w.FindChild(a[1], 2); w.ClickBut|"), ["ClickButton"]);
        assert_eq!((one("q := ADO.CreateADOQuery(); q.ExecS|"), one("q := ADO.CreateADOQuery; q.FieldByName('a').AsStr|")), (vec!["ExecSQL".into()], vec!["AsString".into()]));
        assert_eq!(one("aqFileSystem.GetFolderInfo('a').Files.Next.OpenText|"), ["OpenTextFile"]);
        assert_eq!(one("aqFileSystem.GetFileInfo('a').ParentFolder.SubF|"), ["SubFolders"]);
        assert_eq!((one("aqHttp.CreateGetRequest('a').Send.Status|"), one("Regions.GetPicture('a').SaveToC|"), one("Regions.A.Ch|")), (vec!["StatusCode".into(), "StatusText".into()], vec!["SaveToClipboard".into()], vec!["Check".into()]));
        // What a control gives, and what nobody knows.
        assert_eq!((one("Aliases.APP.FormA.FindChild('a', 'b').ClickBut|"), one("Aliases.APP.FormA.Picture().Size.W|")), (vec!["ClickButton".into()], vec!["Width".into()]));
        assert!(one("Sys.OleObject('Excel.Application').|").is_empty() && one("x := Sys.Process('a').Path; x.|").is_empty() && one("x := Sys.Process('a') + 1; x.|").is_empty() && one("x := Sys.Process('a'; x.|").is_empty());
        // The last thing that it was given counts.
        assert!(one("x := Sys.Process('a'); x := Lost(1); x.|").is_empty());
        assert_eq!((one("Win32API.FindWindowE|"), one("Win32API.SW_SHOWNOA|"), one("p := Win32API.POINT; p.|")), (vec!["FindWindowEx".into()], vec!["SW_SHOWNOACTIVATE".into()], vec!["x".into(), "y".into()]));
    }

    #[test]
    fn what_a_call_gives_in_the_other_languages() {
        let of = |file: &str, code: &str| {
            let (place, text) = (code.find('|').unwrap(), code.replace('|', ""));
            at_in(&Names::default(), Path::new(file), "Me", &text, place, false).map_or(vec![], |o| o.list.into_iter().map(|o| o.name).collect::<Vec<_>>())
        };
        for (file, code) in [
            ("a.js", "function f() {\n  const x = GIVEN\n  x.LAST|\n}"), ("a.sj", "function f() { var x = GIVEN; x.LAST| }"), ("a.scs", "function f() { var x = GIVEN; x.LAST| }"), ("a.scpp", "function f() { var x = GIVEN; x.LAST| }"),
            ("a.svb", "Sub f\n  Set x = GIVEN\n  x.LAST|\nEnd Sub"), ("a.py", "def f():\n  x = GIVEN\n  x.LAST|"),
        ] {
            for (given, last, offered) in [("Sys.Process(\"a\")", "Termi", "Terminate"), ("Sys.Process(\"a\").Window(\"b\", \"c\", 1)", "ClickBut", "ClickButton"), ("ADO.CreateADOQuery()", "ExecS", "ExecSQL"), ("aqFileSystem.FindFiles(\"a\", \"b\").Next()", "ReadWh", "ReadWholeTextFile"), ("Win32API.POINT()", "X", "")] {
                let list = of(file, &code.replace("GIVEN", given).replace("LAST", last));
                assert_eq!(list, if offered.is_empty() { vec![] } else { vec![offered] }, "{file} {given}");
                if !offered.is_empty() {
                    assert_eq!(of(file, &code.replace("x.LAST", &format!("{given}.{last}"))), [offered], "{file} {given}");
                }
            }
        }
        // As C++Script and C#Script are often written, and with the point in the next line.
        assert_eq!(of("a.scs", "function f() { var x = Sys[\"Process\"](\"a\")[\"Window\"](\"b\"); x.ClickBut| }"), ["ClickButton"]);
        assert_eq!(of("a.scpp", "function f() { Sys[\"Desktop\"].ActiveW| }"), ["ActiveWindow"]);
        assert_eq!(of("a.js", "function f() {\n  let x = Sys.Process('a')\n    .Window('b')\n  x.ClickBut|\n}"), ["ClickButton"]);
    }

    /// Whatever something gives is known too.
    #[test]
    fn what_is_given_has_something() {
        let known = |n: &str| members::MADE.iter().any(|m| m.0 == n);
        for (object, names) in members::GIVES.iter().chain(members::MADE) {
            assert!(names.split_whitespace().filter_map(|n| n.strip_prefix('<').or(n.split_once('>').map(|n| n.1))).all(|n| n == "Variables" || known(n)), "{object}");
        }
        for (object, names) in members::GIVES {
            let own = members::HELPERS.iter().chain(members::OBJECTS).find(|o| o.0 == *object).unwrap_or_else(|| panic!("{object}")).1;
            assert!(names.split_whitespace().all(|n| own.split_whitespace().any(|o| Some(o) == n.split('>').next())), "{object}");
        }
        assert!(members::of_windows().count() > 6000 && members::fields_of("trect") == members::fields_of("RECT") && members::fields_of("RECT").len() == 4 && members::fields_of("FindWindow").is_empty());
    }

    /// What the open program has said goes before what the class seems to have.
    #[test]
    fn what_a_control_really_has() {
        let map = Map::read(&Doc::open(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixture/Map.tcNM"))).unwrap());
        let mut names = Names { map, ..Default::default() };
        let code = "procedure A; begin x := aliases.app.forma; x.";
        assert_eq!(control_at(&names, Path::new("a.sd"), code, code.len()).as_deref(), Some("Aliases.APP.FormA"));
        assert_eq!(control_at(&names, Path::new("a.py"), "Aliases.APP.FormA.Ac", 20).as_deref(), Some("Aliases.APP.FormA"));
        for no in ["Aliases.", "Aliases.APP.Lost.", "aqFile.", "Aliases.APP", ""] {
            assert_eq!(control_at(&names, Path::new("a.sd"), no, no.len()), None, "{no}");
        }
        names.live.insert("aliases.app.forma".into(), vec![Offer { name: "FTotal".into(), kind: Kind::Member, about: "Double".into() }]);
        let list = at(&names, "", code, code.len(), false).unwrap().list;
        assert!(list[0].name == "Accept" && list.iter().any(|o| o.name == "FTotal" && o.about == "Double") && !list.iter().any(|o| o.name == "Caption"), "{list:?}");
    }

    #[test]
    fn what_a_class_has() {
        let of = |c: &str| members::of_class(c).map(|w| w.join(" "));
        assert!(of("TAdvStringGrid").is_some_and(|w| w.starts_with("Cells") && w.contains("ClickCell") && !w.contains("ClickButton")));
        assert!(of("TJvXPCheckbox").is_some_and(|w| w.contains("Checked") && w.contains("wState")) && of("TComboBox").is_some_and(|w| w.contains("ItemIndex") && w.contains("wItemCount")));
        assert!(of("TLabel").is_some_and(|w| w.contains("Caption") && !w.contains("SetFocus")) && of("TfrxPreview").is_none());
        let known: Vec<_> = members::CONTROLS.iter().map(|c| c.0).collect();
        assert!(members::CLASSES.iter().flat_map(|c| c.1).all(|c| known.contains(c)));
    }

    #[test]
    fn what_can_begin() {
        let text = |c: &str| format!("uses Other;\nvar gMine;\nprocedure A(first, second: string);\nvar third: Integer;\nbegin\n  {c}\nend;\nprocedure Beyond(n);\nvar hidden;\nbegin end;");
        let one = |c: &str| offered(&text(c), false);
        assert_eq!((one("fir|"), one("sec|"), one("thi|"), one("gM|")), (vec!["first".into()], vec!["second".into()], vec!["third".into()], vec!["gMine".into()]));
        assert_eq!(one("Bey|"), ["Beyond"]);
        // Of the units that it uses, and not of the others.
        assert_eq!(one("sh|"), ["Shared", "shl", "shr"]);
        assert_eq!(one("gO|"), ["gOther"]);
        assert!(one("hid|").is_empty() && one("f|").is_empty() && one("then|").is_empty() && one("12|").is_empty());
        assert_eq!(one("aqStr|")[..], ["aqString"]);
        assert!(offered(&text("|"), true).starts_with(&["first".into(), "gMine".into()]));
        assert_eq!(offered("uses Ot|", false), ["Other"]);
        assert!(offered("procedure Sha|", false).is_empty());
        assert_eq!(offered("procedure ñ(año); begin añ|", false), ["año"]);
    }
}
