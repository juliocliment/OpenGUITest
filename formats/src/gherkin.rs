//! Scenarios written in Gherkin, the `.feature` files of `Scenarios`, and which function of a script answers each step.
//!
//! As TestComplete reads them: `Rule` is only a line of the description, and what comes after a step in its line is a part of it, also a `#`.

use crate::languages::Language;
use crate::xml::{Doc, Edit};
use std::ops::Range;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feature {
    pub name: String,
    /// The lines below the name, as they are written.
    pub description: String,
    pub tags: Vec<String>,
    /// What goes before each scenario.
    pub background: Vec<Step>,
    pub scenarios: Vec<Scenario>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    /// It runs once for each row of its examples, and never without them.
    pub outline: bool,
    pub steps: Vec<Step>,
    pub examples: Vec<Examples>,
    /// From 1.
    pub line: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Examples {
    pub name: String,
    pub tags: Vec<String>,
    /// The first row has the names.
    pub rows: Vec<Vec<String>>,
}

/// What a step is: `And` and `But` are what the one before them is, and `*` fits all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sort {
    Given,
    When,
    Then,
    Any,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub sort: Sort,
    /// Its word, as it is written.
    pub word: String,
    pub text: String,
    pub table: Option<Vec<Vec<String>>>,
    /// A long text, between three quotes.
    pub long: Option<String>,
    pub line: usize,
}

impl Step {
    /// The rows of its table, for a script: what is between quotes goes without them.
    pub fn rows(&self) -> Option<Vec<Vec<String>>> {
        self.table.as_ref().map(|t| t.iter().map(|r| r.iter().map(|c| unquoted(c).to_string()).collect()).collect())
    }

    /// As it is in the file.
    pub fn written(&self) -> String {
        format!("{} {}", self.word, self.text)
    }
}

/// One of the times that a scenario runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// With the values of its row, when it has one: `Many tea [what: tea, n: 1]`.
    pub name: String,
    pub steps: Vec<Step>,
}

struct Words {
    language: &'static str,
    feature: &'static [&'static str],
    background: &'static [&'static str],
    scenario: &'static [&'static str],
    outline: &'static [&'static str],
    examples: &'static [&'static str],
    given: &'static [&'static str],
    when: &'static [&'static str],
    then: &'static [&'static str],
    more: &'static [&'static str],
}

/// Those of Gherkin in each language. English is the first one: it is that of a file that does not say it.
const LANGUAGES: &[Words] = &[
    Words { language: "en", feature: &["Feature", "Business Need", "Ability"], background: &["Background"], scenario: &["Scenario", "Example"], outline: &["Scenario Outline", "Scenario Template"], examples: &["Examples", "Scenarios"], given: &["Given"], when: &["When"], then: &["Then"], more: &["And", "But"] },
    Words { language: "es", feature: &["Característica", "Necesidad del negocio", "Requisito"], background: &["Antecedentes"], scenario: &["Escenario", "Ejemplo"], outline: &["Esquema del escenario"], examples: &["Ejemplos"], given: &["Dado", "Dada", "Dados", "Dadas"], when: &["Cuando"], then: &["Entonces"], more: &["Y", "E", "Pero"] },
    Words { language: "ca", feature: &["Característica", "Funcionalitat"], background: &["Rerefons", "Antecedents"], scenario: &["Escenari", "Exemple"], outline: &["Esquema de l'escenari"], examples: &["Exemples"], given: &["Donat", "Donada", "Atès", "Atesa"], when: &["Quan"], then: &["Aleshores", "Cal"], more: &["I", "Però"] },
    Words { language: "gl", feature: &["Característica"], background: &["Contexto"], scenario: &["Escenario", "Exemplo"], outline: &["Esbozo do escenario"], examples: &["Exemplos"], given: &["Dado", "Dada", "Dados", "Dadas"], when: &["Cando"], then: &["Entón", "Logo"], more: &["E", "Mais", "Pero"] },
    Words { language: "fr", feature: &["Fonctionnalité"], background: &["Contexte"], scenario: &["Scénario", "Exemple"], outline: &["Plan du scénario", "Plan du Scénario"], examples: &["Exemples"], given: &["Soit", "Sachant", "Étant donné", "Etant donné"], when: &["Quand", "Lorsque"], then: &["Alors", "Donc"], more: &["Et", "Mais"] },
    Words { language: "de", feature: &["Funktionalität", "Funktion"], background: &["Grundlage", "Hintergrund"], scenario: &["Szenario", "Beispiel"], outline: &["Szenariogrundriss", "Szenarien"], examples: &["Beispiele"], given: &["Angenommen", "Gegeben sei", "Gegeben seien"], when: &["Wenn"], then: &["Dann"], more: &["Und", "Aber"] },
    Words { language: "it", feature: &["Funzionalità", "Esigenza di Business", "Abilità"], background: &["Contesto"], scenario: &["Scenario", "Esempio"], outline: &["Schema dello scenario"], examples: &["Esempi"], given: &["Dato", "Data", "Dati", "Date"], when: &["Quando"], then: &["Allora"], more: &["E", "Ma"] },
    Words { language: "pt", feature: &["Funcionalidade", "Característica"], background: &["Contexto", "Cenário de Fundo"], scenario: &["Cenário", "Cenario", "Exemplo"], outline: &["Esquema do Cenário", "Delineação do Cenário"], examples: &["Exemplos", "Cenários"], given: &["Dado", "Dada", "Dados", "Dadas"], when: &["Quando"], then: &["Então", "Entao"], more: &["E", "Mas"] },
    Words { language: "nl", feature: &["Functionaliteit"], background: &["Achtergrond"], scenario: &["Scenario", "Voorbeeld"], outline: &["Abstract Scenario"], examples: &["Voorbeelden"], given: &["Gegeven", "Stel"], when: &["Als", "Wanneer"], then: &["Dan"], more: &["En", "Maar"] },
    Words { language: "sv", feature: &["Egenskap"], background: &["Bakgrund"], scenario: &["Scenario"], outline: &["Abstrakt Scenario", "Scenariomall"], examples: &["Exempel"], given: &["Givet"], when: &["När"], then: &["Så"], more: &["Och", "Men"] },
    Words { language: "da", feature: &["Egenskab"], background: &["Baggrund"], scenario: &["Scenarie", "Eksempel"], outline: &["Abstrakt Scenario"], examples: &["Eksempler"], given: &["Givet"], when: &["Når"], then: &["Så"], more: &["Og", "Men"] },
    Words { language: "pl", feature: &["Właściwość", "Funkcja", "Aspekt", "Potrzeba biznesowa"], background: &["Założenia"], scenario: &["Scenariusz", "Przykład"], outline: &["Szablon scenariusza"], examples: &["Przykłady"], given: &["Zakładając", "Mając", "Zakładając, że"], when: &["Jeżeli", "Jeśli", "Gdy", "Kiedy"], then: &["Wtedy"], more: &["Oraz", "I", "Ale"] },
];

impl Words {
    /// The word of a step that begins a line, and what it is. Nothing in `more`: the one before says it.
    fn step(&self, line: &str) -> Option<(&'static str, Option<Sort>)> {
        let all = [(self.given, Some(Sort::Given)), (self.when, Some(Sort::When)), (self.then, Some(Sort::Then)), (self.more, None), (&["*"][..], Some(Sort::Any))];
        // The longest one: some begin as others.
        all.iter().flat_map(|(words, sort)| words.iter().map(move |w| (*w, *sort))).filter(|(w, _)| line.strip_prefix(w).is_some_and(|r| r.starts_with([' ', '\t']))).max_by_key(|(w, _)| w.len())
    }
}

/// What comes after one of the words and its colon.
fn after<'a>(line: &'a str, words: &[&str]) -> Option<&'a str> {
    words.iter().find_map(|w| line.strip_prefix(w)?.strip_prefix(':')).map(str::trim)
}

/// `| a | b\|c |`
fn cells(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut all = line.trim().chars().skip(1);
    while let Some(c) = all.next() {
        match c {
            '\\' => match all.next() {
                Some('n') => out.last_mut().unwrap().push('\n'),
                Some(c @ ('|' | '\\')) => out.last_mut().unwrap().push(c),
                Some(c) => out.last_mut().unwrap().extend(['\\', c]),
                None => out.last_mut().unwrap().push('\\'),
            },
            '|' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    // What is after the last bar is not a cell.
    out.pop();
    out.iter().map(|c| c.trim().to_string()).collect()
}

fn tags(line: &str) -> Vec<String> {
    let line = line.find(" #").map_or(line, |i| &line[..i]);
    line.split('@').skip(1).map(|t| format!("@{}", t.trim())).filter(|t| t.len() > 1).collect()
}

impl Feature {
    /// Its problems say the line.
    pub fn read(text: &str) -> Result<Feature, String> {
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let lines: Vec<&str> = text.split('\n').collect();
        let mut words = &LANGUAGES[0];
        let mut out: Option<Feature> = None;
        let mut pending: Vec<String> = vec![];
        // Whether the steps are of the background, and whether what comes is still a description.
        let (mut before, mut described) = (false, false);
        let mut last = Sort::Given;
        let mut i = 0;
        while i < lines.len() {
            let (raw, line, number) = (lines[i], lines[i].trim(), i + 1);
            i += 1;
            let wrong = |what: String| Err(tf!("line {number}: {what}"; number = number, what = what));
            if let Some(comment) = line.strip_prefix('#') {
                if let (None, Some(name)) = (&out, comment.trim().strip_prefix("language").and_then(|r| r.trim_start().strip_prefix(':'))) {
                    let name = name.trim();
                    words = match LANGUAGES.iter().find(|w| w.language.eq_ignore_ascii_case(name.split('-').next().unwrap_or(name))) {
                        Some(w) => w,
                        None => return wrong(tf!("the language '{name}' of Gherkin is not known"; name = name)),
                    };
                }
                continue;
            }
            if line.starts_with('@') {
                pending.extend(tags(line));
                described = false;
                continue;
            }
            let Some(f) = &mut out else {
                match after(line, words.feature) {
                    Some(name) => {
                        out = Some(Feature { name: name.into(), tags: std::mem::take(&mut pending), ..Default::default() });
                        described = true;
                    }
                    None if line.is_empty() => {}
                    None => return wrong(tf!("a feature was expected, and there is '{line}'"; line = line)),
                }
                continue;
            };
            if after(line, words.background).is_some() {
                (before, described, last) = (true, false, Sort::Given);
                continue;
            }
            let outline = after(line, words.outline);
            if let Some(name) = outline.or_else(|| after(line, words.scenario)) {
                f.scenarios.push(Scenario { name: name.into(), tags: std::mem::take(&mut pending), outline: outline.is_some(), line: number, ..Default::default() });
                (before, described, last) = (false, true, Sort::Given);
                continue;
            }
            if let (Some(name), Some(s)) = (after(line, words.examples), f.scenarios.last_mut()) {
                s.examples.push(Examples { name: name.into(), tags: std::mem::take(&mut pending), rows: vec![] });
                (s.outline, described) = (true, false);
                continue;
            }
            if let Some((word, sort)) = words.step(line) {
                last = sort.unwrap_or(last);
                let step = Step { sort: last, word: word.into(), text: line[word.len()..].trim().into(), table: None, long: None, line: number };
                match (before, f.scenarios.last_mut()) {
                    (true, _) => f.background.push(step),
                    (_, Some(s)) if s.examples.is_empty() => s.steps.push(step),
                    _ => return wrong(tf!("the step '{line}' is not in a scenario"; line = line)),
                }
                described = false;
                continue;
            }
            if described {
                // As it is written, with its empty lines.
                let text = f.scenarios.last_mut().map_or(&mut f.description, |s| &mut s.description);
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(raw.trim_end());
                continue;
            }
            if line.is_empty() {
                continue;
            }
            let examples = if before { None } else { f.scenarios.last_mut().and_then(|s| s.examples.last_mut()) };
            if line.starts_with('|') {
                if let Some(e) = examples {
                    e.rows.push(cells(line));
                    continue;
                }
            }
            let step = if before { f.background.last_mut() } else { f.scenarios.last_mut().filter(|s| s.examples.is_empty()).and_then(|s| s.steps.last_mut()) };
            let Some(step) = step else { return wrong(tf!("'{line}' is not understood"; line = line)) };
            if line.starts_with('|') {
                step.table.get_or_insert_default().push(cells(line));
                continue;
            }
            let Some(mark) = ["\"\"\"", "```"].into_iter().find(|m| line.starts_with(m)) else { return wrong(tf!("'{line}' is not understood"; line = line)) };
            // It goes without the spaces that its first line of quotes has.
            let margin = raw.len() - raw.trim_start().len();
            let end = lines[i..].iter().position(|l| l.trim() == mark);
            let Some(end) = end else { return wrong(tf!("the text that begins with {mark} does not end"; mark = mark)) };
            let inside: Vec<&str> = lines[i..i + end].iter().map(|l| {
                let own = (l.len() - l.trim_start_matches([' ', '\t']).len()).min(margin);
                l[own..].trim_end_matches('\r')
            }).collect();
            step.long = Some(inside.join("\n"));
            i += end + 1;
        }
        out.ok_or_else(|| tf!("there is no feature in the file"))
    }

    pub fn open(path: &std::path::Path) -> Result<Feature, String> {
        Feature::read(&crate::xml::read_text(path)?).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The tags with which a scenario can be chosen: its own ones, those of the feature and those of its examples. As in the other tests, without their `@`.
    pub fn tags_of(&self, scenario: &Scenario) -> Vec<String> {
        let mut out = Vec::new();
        for t in self.with(scenario, &[]).into_iter().chain(scenario.examples.iter().flat_map(|e| bare(&e.tags))) {
            if !out.contains(&t) {
                out.push(t);
            }
        }
        out
    }

    /// Those of a scenario and of the feature, with others.
    fn with(&self, scenario: &Scenario, more: &[String]) -> Vec<String> {
        [&self.tags[..], &scenario.tags, more].into_iter().flat_map(bare).collect()
    }

    /// Whether a scenario is chosen by its tags: with all of them together, also those of its examples. Then only the tables whose own tags fit run, see `runs`.
    pub fn fits(&self, scenario: &Scenario, wanted: &crate::tags::Wanted) -> bool {
        wanted.fits(&self.tags_of(scenario))
    }

    /// The times that a scenario runs, with the steps of the background. `wanted` says, by all the tags that it has, whether a table of examples does.
    pub fn runs(&self, scenario: &Scenario, wanted: &dyn Fn(&[String]) -> bool) -> Vec<Run> {
        let steps = || self.background.iter().chain(&scenario.steps);
        if !scenario.outline {
            return vec![Run { name: scenario.name.clone(), steps: steps().cloned().collect() }];
        }
        let mut out = Vec::new();
        for e in scenario.examples.iter().filter(|e| wanted(&self.with(scenario, &e.tags))) {
            let Some((names, rows)) = e.rows.split_first() else { continue };
            for row in rows {
                let values: Vec<(&str, &str)> = names.iter().zip(row).map(|(n, v)| (n.as_str(), v.as_str())).collect();
                let filled = |text: &str| values.iter().fold(text.to_string(), |t, (n, v)| t.replace(&format!("<{n}>"), v));
                let said: Vec<String> = values.iter().map(|(n, v)| format!("{n}: {v}")).collect();
                out.push(Run {
                    name: format!("{} [{}]", filled(&scenario.name), said.join(", ")),
                    steps: steps().map(|s| Step { text: filled(&s.text), table: s.table.as_ref().map(|t| t.iter().map(|r| r.iter().map(|c| filled(c)).collect()).collect()), long: s.long.as_deref().map(filled), ..s.clone() }).collect(),
                });
            }
        }
        out
    }
}

fn bare(tags: &[String]) -> impl Iterator<Item = String> {
    tags.iter().map(|t| t.trim_start_matches('@').to_string())
}

fn unquoted(text: &str) -> &str {
    ['"', '\''].iter().find_map(|q| text.strip_prefix(*q)?.strip_suffix(*q).filter(|t| !t.contains(*q))).unwrap_or(text)
}

/// Something that a step gives to its function.
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    Text(String),
    Integer(i64),
    Number(f64),
}

/// A value of a step: a number when it is one, and a text without its quotes otherwise.
pub fn given(text: &str) -> Given {
    let (minus, plain) = text.strip_prefix('-').map_or((false, text.strip_prefix('+').unwrap_or(text)), |t| (true, t));
    let hex = plain.strip_prefix("0x").or(plain.strip_prefix("0X")).and_then(|h| i64::from_str_radix(h, 16).ok());
    if let Some(n) = hex.or_else(|| plain.parse().ok()) {
        return Given::Integer(if minus { -n } else { n });
    }
    match text.parse() {
        Ok(n) if plain.starts_with(|c: char| c == '.' || c.is_ascii_digit()) => Given::Number(n),
        _ => Given::Text(unquoted(text).into()),
    }
}

/// The text with which a function says which steps are its own.
pub struct Pattern {
    whole: String,
    /// Without any place for a value.
    plain: bool,
    regex: Option<regex::Regex>,
}

/// What can be in the place of `{arg}`: something between quotes, or a number.
const VALUE: &str = r#"("[^"]*"|'[^']*'|[+-]?(?:0[xX][0-9a-fA-F]+|(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?))"#;

impl Pattern {
    pub fn new(text: &str) -> Pattern {
        // Without any place for a value it is a regular expression.
        let places = places(text);
        let regex = if places.is_empty() {
            text.to_string()
        } else {
            let mut out = String::new();
            let mut from = 0;
            for p in &places {
                out += &regex::escape(&text[from..p.start]);
                out += VALUE;
                from = p.end;
            }
            out + &regex::escape(&text[from..])
        };
        Pattern { whole: text.into(), plain: places.is_empty(), regex: regex::Regex::new(&format!("^(?:{regex})$")).ok() }
    }

    /// It is not a right expression.
    pub fn wrong(&self) -> bool {
        self.regex.is_none()
    }

    /// The values that a step has for the function, when it is one of its steps.
    pub fn fits(&self, text: &str) -> Option<Vec<Given>> {
        match self.regex.as_ref().and_then(|r| r.captures(text)) {
            Some(c) => Some(c.iter().skip(1).flatten().map(|m| given(m.as_str())).collect()),
            // It may be a text that means something else as an expression: `it costs 5 (or more)`.
            None => (self.plain && self.whole == text).then(Vec::new),
        }
    }
}

/// `{arg}`, `{int}`, `{float}` and `{string}`: all of them are the same.
fn places(text: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = ["{arg}", "{int}", "{float}", "{string}"].iter().flat_map(|p| text.match_indices(p).map(|(i, p)| i..i + p.len())).collect();
    out.sort_by_key(|r| r.start);
    out
}

/// What a function answers: the steps of a sort, or something that happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answers {
    Step(Sort),
    BeforeFeature,
    AfterFeature,
    BeforeScenario,
    AfterScenario,
}

pub const ANSWERS: &[(&str, Answers)] = &[
    ("Given", Answers::Step(Sort::Given)), ("When", Answers::Step(Sort::When)), ("Then", Answers::Step(Sort::Then)), ("Step", Answers::Step(Sort::Any)),
    ("BeforeFeature", Answers::BeforeFeature), ("AfterFeature", Answers::AfterFeature), ("BeforeScenario", Answers::BeforeScenario), ("AfterScenario", Answers::AfterScenario),
];

/// Whether a line of a script begins a function that answers steps: `Given("..."`, or `@given("..."`.
pub fn begins(line: &str) -> bool {
    let (line, python) = line.trim().strip_prefix('@').map_or((line.trim(), false), |l| (l, true));
    ANSWERS.iter().any(|(word, _)| {
        let word = if python { word.to_lowercase() } else { word.to_string() };
        line.strip_prefix(word.as_str()).is_some_and(|r| r.trim_start().starts_with('(') || python && r.trim().is_empty())
    })
}

/// The word that VBScript has in a comment above a routine: `'[Given the form is open]`. With the name of the routine.
pub fn in_comments(text: &str) -> Vec<(Answers, String, String)> {
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().map(str::trim).collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let Some(inside) = l.strip_prefix('\'').and_then(|l| l.trim().strip_prefix('[')?.strip_suffix(']')) else { continue };
        let (word, rest) = inside.split_once(' ').unwrap_or((inside, ""));
        let Some((_, what)) = ANSWERS.iter().find(|(w, _)| w.eq_ignore_ascii_case(word)) else { continue };
        // There may be several above the same one.
        let Some(routine) = lines[i + 1..].iter().find(|l| !l.is_empty() && !l.starts_with('\'')) else { continue };
        let mut words = routine.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).skip_while(|w| ["public", "private", "default"].contains(&w.to_lowercase().as_str()));
        if words.next().is_some_and(|w| w.eq_ignore_ascii_case("sub") || w.eq_ignore_ascii_case("function")) && let Some(name) = words.next() {
            out.push((*what, rest.trim().to_string(), name.to_string()));
        }
    }
    out
}

/// What an entry of the plan runs, when it is of scenarios: `Feature|*` or `Feature|Name of the scenario`.
pub fn of_entry(moniker: &str) -> Option<(&str, Option<&str>)> {
    let (feature, one) = moniker.split_once('|').filter(|(f, _)| !f.is_empty() && *f != "*" && !f.starts_with('{') && !f.starts_with("KDT\\"))?;
    Some((feature, (one != "*").then_some(one)))
}

/// The features of a `.tcTestCases`, with their names.
pub fn listed(list: &std::path::Path, text: &str) -> Result<Vec<(String, std::path::PathBuf)>, String> {
    let xml = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", list.display()))?;
    Ok(xml.descendants().filter(|n| n.has_tag_name("Feature")).filter_map(|n| {
        let path = crate::suite::resolve(list, n.attribute("Path")?);
        Some((path.file_stem()?.to_string_lossy().into_owned(), path))
    }).collect())
}

/// A function of a script that answers something, as it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub what: Answers,
    pub text: String,
    /// From 1.
    pub line: usize,
}

/// Those of a script, without running it: only the ones whose text is written where they are.
pub fn written(language: Language, text: &str) -> Vec<Written> {
    let text = text.trim_start_matches('\u{feff}');
    if language == Language::VBScript {
        let line = |t: &str, w: &str| text.lines().position(|l| l.contains(t) && l.contains(w) && l.trim_start().starts_with('\'')).map_or(1, |l| l + 1);
        return in_comments(text).into_iter().map(|(what, t, _)| Written { what, line: line(&t, ANSWERS.iter().find(|a| a.1 == what).map_or("", |a| a.0)), text: t }).collect();
    }
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate().filter(|(_, l)| begins(l)) {
        let l = l.trim().trim_start_matches('@');
        let word = l.find(|c: char| !c.is_alphanumeric()).map_or(l, |e| &l[..e]);
        let Some((_, what)) = ANSWERS.iter().find(|(w, _)| w.eq_ignore_ascii_case(word)) else { continue };
        let inside = l[word.len()..].trim_start().trim_start_matches('(').trim_start();
        let quote = inside.chars().next().filter(|c| "\"'`".contains(*c));
        let mut said = String::new();
        if let Some(q) = quote {
            let mut all = inside.chars().skip(1);
            while let Some(c) = all.next().filter(|c| *c != q) {
                said.push(if c == '\\' { all.next().unwrap_or(c) } else { c });
            }
        }
        out.push(Written { what: *what, text: said, line: i + 1 });
    }
    out
}

/// A step that nobody answers, or that several functions do.
#[derive(Debug, Clone, PartialEq)]
pub struct Unanswered {
    pub step: Step,
    /// How many functions answer it.
    pub functions: usize,
}

/// The functions of the steps, ready to be asked for many features: making their expressions is what takes the time.
pub struct Functions(Vec<(Sort, Pattern)>);

impl Functions {
    /// They go with their unit.
    pub fn new(functions: &[(String, Written)]) -> Functions {
        Functions(functions.iter().filter_map(|(_, w)| if let Answers::Step(s) = w.what { Some((s, Pattern::new(&w.text))) } else { None }).collect())
    }

    /// The steps of a feature that have no function, or more than one.
    pub fn unanswered(&self, feature: &Feature) -> Vec<Unanswered> {
        let answers = |s: &Step| self.0.iter().filter(|(sort, p)| (*sort == s.sort || [*sort, s.sort].contains(&Sort::Any)) && p.fits(&s.text).is_some()).count();
        let mut out: Vec<Unanswered> = Vec::new();
        // With the values of the examples: the same step can have a function with some of them, and not with others.
        let steps = feature.scenarios.iter().flat_map(|s| feature.runs(s, &|_| true)).flat_map(|r| r.steps);
        let plain = feature.background.iter().chain(feature.scenarios.iter().filter(|s| s.outline && s.examples.is_empty()).flat_map(|s| &s.steps)).cloned();
        for step in steps.chain(plain) {
            let functions = answers(&step);
            if functions != 1 && !out.iter().any(|u| u.step.line == step.line) {
                out.push(Unanswered { step, functions });
            }
        }
        out.sort_by_key(|u| u.step.line);
        out
    }
}

/// The same, of only one feature.
pub fn unanswered(functions: &[(String, Written)], feature: &Feature) -> Vec<Unanswered> {
    Functions::new(functions).unanswered(feature)
}

/// The text with which a function would answer a step: its values are `{arg}`.
pub fn pattern_of(step: &str) -> String {
    let value = regex::Regex::new(&format!(r#"(^|[\s(]){}($|[\s,.;:)])|(^|[\s(])["']?<[^<>]+>["']?($|[\s,.;:)])"#, VALUE)).unwrap();
    let mut out = step.to_string();
    // One can begin where another one ends.
    while let Some(c) = value.captures(&out) {
        let part = |i: usize| c.get(i).map_or("", |m| m.as_str());
        let new = format!("{}{{arg}}{}", if c.get(2).is_some() { part(1) } else { part(4) }, if c.get(2).is_some() { part(3) } else { part(5) });
        let whole = c.get(0).unwrap().range();
        out.replace_range(whole, &new);
    }
    out
}

/// The functions for some steps, that only say that they are not done yet, as TestComplete writes them.
pub fn skeleton(language: Language, steps: &[&Step], end: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut done: Vec<(Sort, String)> = Vec::new();
    for s in steps {
        let sort = if s.sort == Sort::Any { Sort::Given } else { s.sort };
        let text = pattern_of(&s.text);
        if done.contains(&(sort, text.clone())) {
            continue;
        }
        let word = ANSWERS.iter().find(|a| a.1 == Answers::Step(sort)).map_or("Given", |a| a.0);
        let count = places(&text).len() + usize::from(s.table.is_some()) + usize::from(s.long.is_some());
        let names = (1..=count).map(|n| format!("param{n}")).collect::<Vec<_>>().join(", ");
        // Without a value it is an expression, and what it says has to be only that.
        let own = if places(&text).is_empty() && !Pattern::new(&text).fits(&text).is_some_and(|v| v.is_empty()) { regex::escape(&text) } else { text.clone() };
        let quoted = own.replace('\\', "\\\\").replace('"', "\\\"");
        out.push(match language {
            Language::Python => format!("@{}(\"{quoted}\")\ndef step_impl({names}):\n  raise NotImplementedError\n", word.to_lowercase()),
            Language::VBScript => {
                let name: String = text.replace("{arg}", "").split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_");
                format!("' [{word} {own}]\nSub {word}_{name}({names})\n  Err.Raise 35\nEnd Sub\n")
            }
            _ => format!("{word}(\"{quoted}\", function ({names}){{\n  throw new Error(\"Not implemented.\");\n}});\n"),
        });
        done.push((sort, text));
    }
    out.join("\n").replace('\n', end)
}

/// The sort of the words of a line, to colour it: how long its keyword is, and whether it is a step.
pub fn keyword_of(words: &str, line: &str) -> Option<(usize, bool)> {
    let own = LANGUAGES.iter().find(|w| w.language == words).unwrap_or(&LANGUAGES[0]);
    if let Some((w, _)) = own.step(line) {
        return Some((w.len(), true));
    }
    [own.feature, own.background, own.outline, own.scenario, own.examples].iter().flat_map(|a| a.iter()).find(|w| line.strip_prefix(**w).is_some_and(|r| r.starts_with(':'))).map(|w| (w.len() + 1, false))
}

/// The language that a file says.
pub fn language_of(text: &str) -> &'static str {
    let said = text.lines().map_while(|l| Some(l.trim_start_matches('\u{feff}').trim()).filter(|l| l.is_empty() || l.starts_with('#'))).find_map(|l| l.trim_start_matches('#').trim().strip_prefix("language")?.trim_start().strip_prefix(':').map(|l| l.trim().to_string()));
    said.and_then(|s| LANGUAGES.iter().find(|w| s.split('-').next().is_some_and(|s| s.eq_ignore_ascii_case(w.language)))).map_or("en", |w| w.language)
}

/// A file with nothing done yet.
pub fn new_feature(name: &str) -> String {
    format!("Feature: {name}\r\n\r\n  Scenario: {}\r\n    Given \r\n    When \r\n    Then \r\n", t!("A description of the scenario"))
}

pub const EMPTY_LIST: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Scenarios>\r\n</Scenarios>\r\n";

/// Puts a file in the list.
pub fn add(list: &Doc, file: &Path) -> Result<Vec<Edit>, String> {
    let (text, end) = (list.text(), list.new_line());
    let own = format!("\t<Feature Path=\"{}\" />{end}", crate::xml::escape(&crate::lists::relative(&list.path, file)));
    if let Some(at) = text.rfind("</Scenarios>") {
        let lead = if text[..at].ends_with('\n') { "" } else { end };
        return Ok(vec![Edit { range: at..at, text: format!("{lead}{own}") }]);
    }
    let at = text.rfind("<Scenarios").ok_or(t!("list with an unknown form"))?;
    Ok(vec![Edit { range: at..text.len(), text: format!("<Scenarios>{end}{own}</Scenarios>{end}") }])
}

/// Takes one out of it, by its place.
pub fn remove(list: &Doc, index: usize) -> Result<Vec<Edit>, String> {
    let text = list.text();
    let range = list.read(|root, offset| root.descendants().filter(|n| n.has_tag_name("Feature")).nth(index).map(|n| n.range().start + offset..n.range().end + offset)).ok_or(t!("it is no longer there"))?;
    // With its line.
    let start = text[..range.start].trim_end_matches([' ', '\t']).len();
    let rest = &text[range.end..];
    let end = range.end + if rest.starts_with("\r\n") { 2 } else { usize::from(rest.starts_with('\n')) };
    Ok(vec![Edit { range: if text[..start].ends_with('\n') { start } else { range.start }..end, text: String::new() }])
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "\u{feff}@top\r\nFeature: Asked things\r\n  A line of description\r\n    another one\r\n\r\n  Background:\r\n    Given a background\r\n\r\n  @one @two\r\n  Scenario: Arguments\r\n    What it is\r\n    When it is done # not a comment\r\n    # A comment\r\n    And a table\r\n      | \"x\" | a\\|b |\r\n      | 1 |  |\r\n    * a long text\r\n      \"\"\"\r\n      first\r\n        second\r\n\r\n      last\r\n      \"\"\"\r\n\r\n  @three\r\n  Scenario Outline: Many <what>\r\n    Given <what> and \"<n>\"\r\n    And a table\r\n      | <what> |\r\n    @first\r\n    Examples: Some\r\n      | what | n |\r\n      | tea  | 1 |\r\n      | \"a b\" | 2 |\r\n    @second\r\n    Examples:\r\n      | what | n |\r\n      | none | 3 |\r\n";

    /// Measured in TestComplete 15.86.
    #[test]
    fn a_feature_is_read() {
        let f = Feature::read(TEXT).unwrap();
        assert_eq!((f.name.as_str(), f.description.as_str(), f.tags.len(), f.background.len()), ("Asked things", "  A line of description\n    another one\n", 1, 1));
        let [one, many] = &f.scenarios[..] else { panic!() };
        assert_eq!((one.name.as_str(), one.description.as_str(), one.line, one.tags.join(" ")), ("Arguments", "    What it is", 10, "@one @two".into()));
        assert_eq!(one.steps.iter().map(|s| (s.written(), s.sort)).collect::<Vec<_>>(), [("When it is done # not a comment".to_string(), Sort::When), ("And a table".into(), Sort::When), ("* a long text".into(), Sort::Any)]);
        assert_eq!(one.steps[1].rows().unwrap(), [["x", "a|b"], ["1", ""]]);
        assert_eq!(one.steps[2].long.as_deref(), Some("first\n  second\n\nlast"));
        assert_eq!((many.outline, many.examples.len(), f.tags_of(many).join(" ")), (true, 2, "top three first second".into()));
        let names = |wanted: &dyn Fn(&[String]) -> bool| f.runs(many, wanted).into_iter().map(|r| r.name).collect::<Vec<_>>();
        assert_eq!(names(&|_| true), ["Many tea [what: tea, n: 1]", "Many \"a b\" [what: \"a b\", n: 2]", "Many none [what: none, n: 3]"]);
        assert_eq!(names(&|tags| tags.contains(&"second".to_string()) && tags.contains(&"top".to_string())), ["Many none [what: none, n: 3]"]);
        let second = &f.runs(many, &|_| true)[1];
        assert_eq!((second.steps[0].text.as_str(), second.steps[1].text.as_str(), second.steps[2].rows().unwrap()[0][0].as_str()), ("a background", "\"a b\" and \"2\"", "a b"));
        let wanted = |t: &str| crate::tags::Wanted::read(t).unwrap();
        assert!(f.fits(one, &wanted("@one and @top")) && f.fits(many, &wanted("@first")) && !f.fits(one, &wanted("@first")) && f.fits(many, &wanted("@first and @second")) && !f.fits(many, &wanted("@top and not @first")) && f.fits(one, &wanted("not @first")));
    }

    #[test]
    fn other_languages_and_what_is_wrong() {
        let f = Feature::read("# language: es\nCaracterística: En castellano\n  Esquema del escenario: Dos\n    Dado ok <n>\n    Y más\n    Entonces ya\n    Ejemplos:\n      | n |\n      | 8 |\n").unwrap();
        assert_eq!(f.scenarios[0].steps.iter().map(|s| s.sort).collect::<Vec<_>>(), [Sort::Given, Sort::Given, Sort::Then]);
        assert_eq!(f.runs(&f.scenarios[0], &|_| true)[0].name, "Dos [n: 8]");
        // It is only a line of the description.
        let f = Feature::read("Feature: With rules\n  Rule: One\n    Background:\n      Given ok 1\n    Example: Inside\n      Given ok 2\n").unwrap();
        assert_eq!((f.description.as_str(), f.background.len(), f.scenarios[0].name.as_str()), ("  Rule: One", 1, "Inside"));
        // Without rows it does not run.
        let f = Feature::read("Feature: F\n  Scenario Outline: O\n    Given <n>").unwrap();
        assert!(f.runs(&f.scenarios[0], &|_| true).is_empty());
        for (text, line) in [("Feature: B\n  Scenario: One\n    Given ok 1\n    this is not a step", "4"), ("Scenario: One", "1"), ("# language: tlh\nFeature: F", "1"), ("Feature: F\n  Scenario: S\n    Given a\n      \"\"\"\n      b", "4"), ("Feature: F\n  Given x", "2")] {
            assert!(Feature::read(text).unwrap_err().contains(&format!("line {line}")), "{:?}", Feature::read(text));
        }
        assert!(Feature::read("").is_err());
    }

    /// Measured in TestComplete 15.86.
    #[test]
    fn a_step_finds_its_function() {
        use Given::*;
        let fits = |pattern: &str, text: &str| Pattern::new(pattern).fits(text);
        let t = |t: &str| Text(t.into());
        assert_eq!(fits("double {arg} and single {arg} and number {arg} and {arg}", "double \"a b\" and single 'c d' and number 12 and -3.5"), Some(vec![t("a b"), t("c d"), Integer(12), Number(-3.5)]));
        assert_eq!(fits("quotes {arg} and {string} and {arg}", "quotes \"\" and 'say \"hi\"' and \"it's\""), Some(vec![t(""), t("say \"hi\""), t("it's")]));
        assert_eq!(fits("group (.*) and (\\d+)", "group abc and 45"), Some(vec![t("abc"), Integer(45)]));
        for (text, value) in [("1e5", Number(100000.0)), ("+5", Integer(5)), (".5", Number(0.5)), ("007", Integer(7)), ("5.", Number(5.0)), ("-1", Integer(-1)), ("0x10", Integer(16))] {
            assert_eq!(fits("num {arg}", &format!("num {text}")), Some(vec![value]), "{text}");
        }
        for text in ["1,5", "1.5.2", "word", "1a", "12%", "true", "\"", "“curly”", "\"a\" \"b\""] {
            assert_eq!(fits("num {arg}", &format!("num {text}")), None, "{text}");
        }
        // All of it has to fit, with its capital letters; and what is not an expression is itself.
        assert!(fits("partial text", "partial text that goes on").is_none() && fits("upper", "UPPER").is_none() && fits("regex .* and .*", "regex some words and 45").is_some());
        assert!(fits("a price of 5.00 (more or less)", "a price of 5.00 (more or less)").is_some() && fits("quoted \"in {arg}\"", "quoted \"in {arg}\"").is_none());
        assert!(Pattern::new("a (").wrong());
    }

    #[test]
    fn the_functions_of_vbscript_are_in_comments() {
        let found = in_comments("'[Given a form with {arg}]\r\n'[When it is open]\r\nSub open_it(a)\r\nEnd Sub\r\n\r\n' [BeforeScenario]\r\nPrivate Function Before(s)\r\nEnd Function\r\n' [Other thing]\r\nSub Other\r\nEnd Sub\r\n'[Then nothing]\r\nDim x\r\n");
        let found: Vec<(Answers, &str, &str)> = found.iter().map(|(a, t, r)| (*a, t.as_str(), r.as_str())).collect();
        assert_eq!(found, [(Answers::Step(Sort::Given), "a form with {arg}", "open_it"), (Answers::Step(Sort::When), "it is open", "open_it"), (Answers::BeforeScenario, "", "Before")]);
        assert_eq!(written(Language::VBScript, "Dim a\r\n\r\n'[Given x]\r\nSub s\r\nEnd Sub"), [Written { what: Answers::Step(Sort::Given), text: "x".into(), line: 3 }]);
        // The first line of a file goes after its mark.
        assert_eq!((written(Language::VBScript, "\u{feff}'[Given x]\r\nSub s\r\nEnd Sub").len(), written(Language::JavaScript, "\u{feff}Given('x', f);")[0].line, in_comments("\u{feff}'[Given x]\nSub s").len()), (1, 1, 1));
        assert_eq!((of_entry("F|*"), of_entry("F|a|b"), of_entry("*|@t"), of_entry("{K}f"), of_entry("KDT\\{K}")), (Some(("F", None)), Some(("F", Some("a|b"))), None, None, None));
    }

    #[test]
    fn functions_are_written_for_the_steps() {
        assert_eq!(pattern_of("double \"a b\" 'c' 12 and -3.5, not a1 nor it's"), "double {arg} {arg} {arg} and {arg}, not a1 nor it's");
        assert_eq!(pattern_of("<what> and \"<n>\" (3)"), "{arg} and {arg} ({arg})");
        let f = Feature::read("Feature: F\n  Scenario: S\n    Given a \"b\" and 3\n      | x |\n    When it costs 5.00 (more)\n    When say it.\n    And say it.\n    * any (thing)").unwrap();
        let steps: Vec<&Step> = f.scenarios[0].steps.iter().collect();
        for (language, first) in [(Language::JavaScript, "Given(\"a {arg} and {arg}\", function (param1, param2, param3){\n  throw new Error(\"Not implemented.\");\n});\n"), (Language::Python, "@given(\"a {arg} and {arg}\")\ndef step_impl(param1, param2, param3):\n  raise NotImplementedError\n"),
            (Language::VBScript, "' [Given a {arg} and {arg}]\nSub Given_a_and(param1, param2, param3)\n  Err.Raise 35\nEnd Sub\n")] {
            let text = skeleton(language, &steps, "\n");
            assert!(text.starts_with(first), "{text}");
            // What has been written answers all of them, and each one once.
            let all = written(language, &text);
            assert_eq!(all.len(), 4, "{text}");
            for s in &steps {
                assert_eq!(all.iter().filter(|w| (w.what == Answers::Step(s.sort) || s.sort == Sort::Any) && Pattern::new(&w.text).fits(&s.text).is_some()).count(), 1, "{}", s.text);
            }
        }
        assert_eq!((keyword_of("es", "Dado que"), keyword_of("en", "Scenario Outline: x"), keyword_of("en", "Given"), language_of("\u{feff}# language: es-ES\nx"), language_of("Feature: x")), (Some((4, true)), Some((17, false)), None, "es", "en"));
        assert_eq!(Feature::read(&new_feature("X")).unwrap().name, "X");
    }

    #[test]
    fn the_list_of_files_changes() {
        let file = std::env::temp_dir().join(format!("openguitest-scenarios-{}.tcTestCases", std::process::id()));
        std::fs::write(&file, EMPTY_LIST).unwrap();
        let mut d = Doc::open(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        for n in ["One", "a & b"] {
            let e = add(&d, &file.with_file_name(format!("{n}.feature"))).unwrap();
            d.apply(e).unwrap();
        }
        let names = |d: &Doc| listed(&file, d.text()).unwrap().into_iter().map(|f| f.0).collect::<Vec<_>>();
        assert_eq!(names(&d), ["One", "a & b"]);
        let e = remove(&d, 0).unwrap();
        d.apply(e).unwrap();
        assert_eq!((names(&d), d.text().matches('\n').count()), (vec!["a & b".to_string()], 4), "{}", d.text());
        assert!(remove(&d, 3).is_err());
    }
}
