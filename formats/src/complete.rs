//! What can be typed at a place of a script: names of the map, routines, things of the project and what TestComplete has.

use crate::members;
use crate::namemap::Map;
use crate::script::{self, Piece};
use crate::syntax::{Routine, Unit};
use std::collections::{BTreeSet, HashMap};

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
    pub regions: Vec<String>,
    pub apps: Vec<String>,
    pub variables: Vec<String>,
    pub suite_variables: Vec<String>,
    /// The test whose code is being written.
    pub own: Option<Own>,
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

/// `asked`: also without having typed anything, and what has the word in the middle. Without it, a word that is already whole offers nothing.
pub fn at(names: &Names, unit: &str, text: &str, at: usize, asked: bool) -> Option<Offers> {
    let all = script::pieces(text);
    let before: Vec<_> = all.iter().filter(|(r, p)| r.start < at && *p != Piece::Comment).collect();
    // Inside a comment or a text. An open one goes to the end of its line.
    if all.iter().any(|(r, p)| matches!(p, Piece::Comment | Piece::Text) && r.start < at && (at < r.end || at == r.end && open(&text[r.clone()], *p))) {
        return None;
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
        members_of(names, &followed(names, chain(text, &before, end - 1)?, text, before[end - 1].0.start), asked)
    } else {
        if start.chars().count() < 2 && !asked || ["procedure", "function"].iter().any(|k| last.eq_ignore_ascii_case(k)) {
            return None;
        }
        // The last word that says where it is: `uses A, B`.
        let uses = (0..end).rev().map(word).take_while(|w| *w != ";").any(|w| w.eq_ignore_ascii_case("uses"));
        if uses { names.scripts.iter().filter(|s| !s.eq_ignore_ascii_case(unit)).map(|s| offer(s, Kind::Unit)).collect() } else { alone(names, unit, text, at) }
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
fn open(piece: &str, kind: Piece) -> bool {
    match kind {
        Piece::Comment => piece.starts_with("//") || piece.starts_with('{') && !piece.ends_with('}') || piece.starts_with("(*") && !piece.ends_with("*)"),
        _ => piece.starts_with(['\'', '"']) && (piece.len() == 1 || !piece.ends_with(&piece[..1])),
    }
}

/// The names before a point, in lower case: of `Project.Variables.`, both. What is in brackets does not count. Nothing when it does not begin with a name.
fn chain(text: &str, before: &[&(std::ops::Range<usize>, Piece)], mut point: usize) -> Option<Vec<String>> {
    let mut out = Vec::new();
    loop {
        let mut i = point.checked_sub(1)?;
        let mut deep = 0;
        loop {
            match &text[before[i].0.clone()] {
                ")" | "]" => deep += 1,
                "(" | "[" => deep -= 1,
                _ => {}
            }
            if deep == 0 && before[i].1 == Piece::Name {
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

/// What a variable stands for, when it was given an object by its name: with `x := Aliases.APP.Form;`, that form for `x`.
fn followed(names: &Names, mut chain: Vec<String>, text: &str, at: usize) -> Vec<String> {
    let start = script::routines(text).iter().rev().find(|r| r.range.start < at).map_or(0, |r| r.range.start);
    let code = &text[start..at];
    let all: Vec<_> = script::pieces(code).into_iter().filter(|p| p.1 != Piece::Comment).collect();
    let word = |i: usize| all.get(i).map_or("", |p| &code[p.0.clone()]);
    let mut until = all.len();
    // One may be given another one.
    for _ in 0..5 {
        let first = chain[0].as_str();
        if names.units.contains_key(first) || members::HELPERS.iter().chain(members::OBJECTS).any(|o| o.0.eq_ignore_ascii_case(first)) {
            break;
        }
        // The last time that it was given something, whole.
        let Some(i) = (0..until).rev().find(|&i| word(i).eq_ignore_ascii_case(first) && word(i + 1) == ":" && word(i + 2) == "=" && (i == 0 || word(i - 1) != ".")) else { break };
        let mut given = Vec::new();
        let mut j = i + 3;
        while all.get(j).is_some_and(|p| p.1 == Piece::Name) {
            given.push(word(j).to_lowercase());
            if word(j + 1) != "." {
                break;
            }
            j += 2;
        }
        // Something else follows: it is what a call gives, or a sum.
        if given.is_empty() || !(word(j + 1) == ";" || word(j + 1).eq_ignore_ascii_case("end") || word(j + 1).eq_ignore_ascii_case("else")) {
            break;
        }
        given.extend(chain.drain(1..));
        (chain, until) = (given, i);
    }
    chain
}

fn members_of(names: &Names, chain: &[String], asked: bool) -> Vec<Offer> {
    let own = |list: &[String]| list.iter().map(|n| offer(n, Kind::Own)).collect::<Vec<_>>();
    let first = chain[0].as_str();
    if first == "aliases" {
        let alias = chain.join(".");
        // Of something that a control gives, such as its rows, nothing is known.
        if chain.len() > 1 && !names.map.has(&alias) {
            return vec![];
        }
        let head = format!("{alias}.");
        let mut out: Vec<Offer> = names.map.objects.iter().filter(|o| o.depth + 2 == chain.len() + 1 && o.alias.to_lowercase().starts_with(&head))
            .map(|o| offer(o.alias.rsplit('.').next().unwrap_or(""), Kind::Control)).collect();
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
        ("tables" | "files" | "regions" | "xml", 2, _) => return words("Check", Kind::Member).collect(),
        ("testedapps", 2, _) => return words("Run", Kind::Member).collect(),
        (_, 1, _) => {}
        _ => return vec![],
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
        "regions" => own(&names.regions),
        "testedapps" => own(&names.apps),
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
    routines.chain(u.globals.iter().map(|g| Offer { name: g.name.clone(), kind: Kind::Local, about: about.into() })).collect()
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
        // What a variable was given, also through another one, and not what a call gives.
        assert_eq!(one("x := Aliases.APP; y := x.FormA; x.|")[..2], ["FormA", "FormB"]);
        assert_eq!(one("x := Aliases.APP; y := x.FormA; y.Acc|"), ["Accept"]);
        assert!(one("x := Aliases.APP.FormA.Find('a'); x.|").is_empty() && one("x := x; x.|").is_empty() && one("x.Name := Aliases.APP; x.|").is_empty());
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
