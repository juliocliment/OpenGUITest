//! Tags of the routines of a script, and the expressions that choose by them: `(@fast or @web) and not @slow`.

use crate::script;

/// The tags of each routine that has some, by its name. They are in the comments right above it, without empty lines in between, and each of
/// those comments begins with one.
pub fn of_script(text: &str) -> Vec<(String, Vec<String>)> {
    script::routines(text).into_iter().filter_map(|r| {
        // The line of the routine itself is not one of them.
        let above = &text[..text[..r.range.start].rfind('\n').map_or(0, |i| i + 1)];
        let mut lines: Vec<Vec<String>> = above.lines().rev().map_while(in_comment).collect();
        lines.reverse();
        let tags: Vec<String> = lines.concat();
        (!tags.is_empty()).then_some((r.name, tags))
    }).collect()
}

/// Those of a line, or nothing when it is not one of tags. `@"Some name"` is how the test is called, and not a tag.
fn in_comment(line: &str) -> Option<Vec<String>> {
    let mut rest = line.trim().strip_prefix("//")?.trim_start();
    if !rest.starts_with('@') {
        return None;
    }
    let mut out = Vec::new();
    while let Some(at) = rest.find('@') {
        rest = &rest[at + 1..];
        if let Some(name) = rest.strip_prefix('"') {
            rest = name.find('"').map_or("", |i| &name[i + 1..]);
            continue;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        if end > 0 {
            out.push(rest[..end].to_string());
        }
        rest = &rest[end..];
    }
    Some(out)
}

/// Tags as they are typed, with or without their `@`, as a keyword test keeps them: `@fast @web`.
pub fn written(typed: &str) -> Result<String, String> {
    let mut out: Vec<String> = Vec::new();
    for w in typed.split([' ', ',', '\t', '\n', '\r']).filter(|w| !w.is_empty()) {
        let name = w.trim_start_matches('@');
        if name.is_empty() || name.contains(['@', '(', ')', '"', '\'']) {
            return Err(tf!("{tag} cannot be a tag"; tag = w));
        }
        let tag = format!("@{name}");
        if !out.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
            out.push(tag);
        }
    }
    Ok(out.join(" "))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Wanted {
    /// Whatever they are.
    Any,
    Tag(String),
    Not(Box<Wanted>),
    And(Box<Wanted>, Box<Wanted>),
    Or(Box<Wanted>, Box<Wanted>),
}

impl Wanted {
    pub fn read(text: &str) -> Result<Wanted, String> {
        let spaced = text.replace('(', " ( ").replace(')', " ) ");
        let words: Vec<&str> = spaced.split_whitespace().collect();
        if words.is_empty() {
            return Ok(Wanted::Any);
        }
        let mut at = 0;
        let all = either(&words, &mut at)?;
        match words.get(at) {
            None => Ok(all),
            Some(w) => Err(format!("tags '{text}': '{w}' was not expected")),
        }
    }

    /// Capital letters count.
    pub fn fits(&self, tags: &[String]) -> bool {
        match self {
            Wanted::Any => !tags.is_empty(),
            Wanted::Tag(t) => tags.contains(t),
            // As it says, but without taking everything that has no tags.
            Wanted::Not(a) => !tags.is_empty() && !a.fits(tags),
            Wanted::And(a, b) => a.fits(tags) && b.fits(tags),
            Wanted::Or(a, b) => a.fits(tags) || b.fits(tags),
        }
    }
}

fn word(words: &[&str], at: &mut usize, wanted: &str) -> bool {
    let is = words.get(*at).is_some_and(|w| w.eq_ignore_ascii_case(wanted));
    *at += usize::from(is);
    is
}

fn either(words: &[&str], at: &mut usize) -> Result<Wanted, String> {
    let mut left = both(words, at)?;
    while word(words, at, "or") {
        left = Wanted::Or(left.into(), both(words, at)?.into());
    }
    Ok(left)
}

fn both(words: &[&str], at: &mut usize) -> Result<Wanted, String> {
    let mut left = one(words, at)?;
    while word(words, at, "and") {
        left = Wanted::And(left.into(), one(words, at)?.into());
    }
    Ok(left)
}

fn one(words: &[&str], at: &mut usize) -> Result<Wanted, String> {
    if word(words, at, "not") {
        return Ok(Wanted::Not(one(words, at)?.into()));
    }
    if word(words, at, "(") {
        let inside = either(words, at)?;
        return if word(words, at, ")") { Ok(inside) } else { Err(t!("tags: a ) is missing").into()) };
    }
    match words.get(*at).and_then(|w| w.strip_prefix('@')).filter(|t| !t.is_empty()) {
        Some(tag) => {
            *at += 1;
            Ok(Wanted::Tag(tag.into()))
        }
        None => Err(match words.get(*at) {
            Some(w) => tf!("tags: a tag such as @fast was expected, and there is '{}'", w),
            None => t!("tags: a tag such as @fast was expected, and there is nothing else").into(),
        }),
    }
}

/// What an entry of the plan that chooses by tags has in its `testMoniker`: one of them or, with an expression that goes in its only parameter, nothing. An entry of another kind gives none.
pub fn of_entry(moniker: &str) -> Option<&str> {
    moniker.strip_prefix("*|").map(|t| if t == "*" { "" } else { t })
}

/// The parameter of the entry that has the expression.
pub const EXPRESSION: &str = "Expression";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_right_above_their_routine() {
        let text = "// @lost\r\n\r\nprocedure A; begin end;\r\n//@All\r\n  // @two-words @\"A name\" @b\r\nprocedure B;\r\nbegin\r\nend;\r\n// Text @no\r\nfunction C; begin end;\r\n// @x\r\n// text\r\n// @y\r\nprocedure D; begin end;";
        let found = of_script(text);
        assert_eq!(found, [("B".to_string(), vec!["All".to_string(), "two-words".into(), "b".into()]), ("D".into(), vec!["y".into()])]);
    }

    #[test]
    fn expressions_choose() {
        let fits = |e: &str, tags: &[&str]| Wanted::read(e).unwrap().fits(&tags.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        assert!(fits("@a or @b and @c", &["a"]) && !fits("(@a or @b) and @c", &["a"]) && fits("(@a or @b) and @c", &["b", "c"]));
        assert!(fits("not @a", &["b"]) && !fits("not @a", &["a", "b"]) && !fits("not @a", &[]) && fits("@a AND NOT (@b)", &["a"]));
        assert!(!fits("@A", &["a"]) && fits("", &["a"]) && !fits("", &[]));
        for wrong in ["a", "@a @b", "(@a", "@a or", "@", "@a)", "not"] {
            assert!(Wanted::read(wrong).is_err(), "{wrong}");
        }
    }
}
