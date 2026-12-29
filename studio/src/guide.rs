//! The guides, that go inside the program: few computers have something for the `.md` files. Here they are cut into what the window shows.

use std::sync::OnceLock;

/// Name of the file, its title and its text.
const GUIDES: [(&str, &str, &str); 4] = [
    ("studio", "Studio", include_str!("../../docs/studio.md")),
    ("runner", "Runner", include_str!("../../docs/runner.md")),
    ("comparison", "TestComplete", include_str!("../../docs/comparison.md")),
    ("CHANGELOG", "What is new", include_str!("../../CHANGELOG.md")),
];

/// The one with what is new in each version.
pub const CHANGES: usize = 3;

/// Where the documents are that do not go inside.
const ONLINE: &str = "https://github.com/juliocliment/OpenGUITest/blob/main/docs/";

/// Where a link goes.
#[derive(Debug, Clone, PartialEq)]
pub enum To {
    /// A guide, by its position, and one of its titles.
    Guide(usize, String),
    Web(String),
}

/// Some text with the same look.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub slanted: bool,
    pub code: bool,
    pub to: Option<To>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// Its level, from 1, and how it is called in the links.
    Title(usize, String, Vec<Span>),
    Text(Vec<Span>),
    Code(String),
    /// Whether it has numbers, and what is in each entry.
    List(bool, Vec<Vec<Block>>),
    /// The first row has the names of the columns.
    Table(Vec<Vec<Vec<Span>>>),
}

pub struct Guide {
    pub title: &'static str,
    pub blocks: Vec<Block>,
}

/// All of them, read once.
pub fn all() -> &'static [Guide] {
    static ALL: OnceLock<Vec<Guide>> = OnceLock::new();
    ALL.get_or_init(|| GUIDES.iter().enumerate().map(|(i, (_, title, text))| Guide { title, blocks: Reader { own: i }.blocks(&text.lines().collect::<Vec<_>>()) }).collect())
}

/// What the page of a version says of it. What is folded there is below a title, and the address of the changes is left out.
pub fn notes(text: &str) -> Vec<Block> {
    let lines: Vec<String> = text.lines().filter(|l| !["<details>", "</details>"].contains(&l.trim()) && !l.starts_with("**All the changes**") && !l.starts_with("**Full Changelog**")).map(|l| {
        match l.trim().strip_prefix("<summary>").and_then(|l| l.strip_suffix("</summary>")) {
            Some(title) => format!("### {title}"),
            None => l.into(),
        }
    }).collect();
    Reader { own: CHANGES }.blocks(&lines.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The name that GitHub gives to a title, for the links.
fn anchor(title: &str) -> String {
    title.to_lowercase().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).map(|c| if c == ' ' { '-' } else { c }).collect()
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// How long the mark of an entry of a list is, and whether it is a number.
fn entry(line: &str) -> Option<(usize, bool)> {
    let t = line.trim_start();
    if t.starts_with("- ") {
        return Some((2, false));
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && t[digits..].starts_with(". ")).then_some((digits + 2, true))
}

/// The cells of a row. A bar can be inside of a code.
fn cells(row: &str) -> Vec<String> {
    let (mut out, mut now, mut code) = (Vec::new(), String::new(), false);
    for c in row.trim().trim_start_matches('|').trim_end_matches('|').chars() {
        if c == '|' && !code {
            out.push(std::mem::take(&mut now).trim().to_string());
        } else {
            code ^= c == '`';
            now.push(c);
        }
    }
    out.push(now.trim().to_string());
    out
}

struct Reader {
    /// The guide that is read: where a link without a file goes.
    own: usize,
}

impl Reader {
    /// Only what the guides use: titles, paragraphs, lists, tables and code.
    fn blocks(&self, lines: &[&str]) -> Vec<Block> {
        let (mut out, mut i) = (Vec::new(), 0);
        while i < lines.len() {
            let line = lines[i];
            let t = line.trim();
            if t.is_empty() || t.starts_with("<!--") {
                i += 1;
            } else if t.starts_with("```") {
                let end = (i + 1..lines.len()).find(|k| lines[*k].trim().starts_with("```")).unwrap_or(lines.len());
                let cut = indent(line);
                out.push(Block::Code(lines[i + 1..end].iter().map(|l| l.get(cut.min(indent(l))..).unwrap_or("")).collect::<Vec<_>>().join("\n")));
                i = end + 1;
            } else if let Some(level) = (1..=4).find(|n| t.starts_with(&format!("{} ", "#".repeat(*n)))) {
                let title = &t[level + 1..];
                out.push(Block::Title(level, anchor(title), self.spans(title)));
                i += 1;
            } else if t.starts_with('|') {
                let end = (i..lines.len()).find(|k| !lines[*k].trim().starts_with('|')).unwrap_or(lines.len());
                // The second row only separates.
                out.push(Block::Table(lines[i..end].iter().enumerate().filter(|(n, _)| *n != 1).map(|(_, r)| cells(r).iter().map(|c| self.spans(c)).collect()).collect()));
                i = end;
            } else if let Some((_, numbers)) = entry(line) {
                let at = indent(line);
                let mut list = Vec::new();
                while i < lines.len() && entry(lines[i]).is_some_and(|e| e.1 == numbers) && indent(lines[i]) == at {
                    let mark = entry(lines[i]).map_or(0, |e| e.0);
                    // Until the next one, or something that is not inside of it.
                    let end = (i + 1..lines.len()).find(|k| !lines[*k].trim().is_empty() && indent(lines[*k]) <= at).unwrap_or(lines.len());
                    let own: Vec<&str> = std::iter::once(&lines[i].trim_start()[mark..]).chain(lines[i + 1..end].iter().map(|l| l.get((at + 2).min(indent(l))..).unwrap_or(""))).collect();
                    list.push(self.blocks(&own));
                    i = end;
                }
                out.push(Block::List(numbers, list));
            } else {
                let ends = |l: &str| l.trim().is_empty() || ["```", "|", "#"].iter().any(|m| l.trim().starts_with(m)) || entry(l).is_some();
                let end = (i + 1..lines.len()).find(|k| ends(lines[*k])).unwrap_or(lines.len());
                out.push(Block::Text(self.spans(&lines[i..end].iter().map(|l| l.trim()).collect::<Vec<_>>().join(" "))));
                i = end;
            }
        }
        out
    }

    /// Code, links, bold and italics.
    fn spans(&self, text: &str) -> Vec<Span> {
        let mut out: Vec<Span> = Vec::new();
        let mut plain = String::new();
        let mut rest = text;
        while let Some(at) = rest.find(['`', '[', '*']) {
            plain += &rest[..at];
            let from = &rest[at..];
            let between = |mark: &str| from.strip_prefix(mark).and_then(|t| t.find(mark).filter(|e| *e > 0).map(|e| (&t[..e], &t[e + mark.len()..])));
            let link = || {
                let close = from.find("](").filter(|_| from.starts_with('['))?;
                let end = close + from[close..].find(')')?;
                Some((&from[1..close], &from[close + 2..end], &from[end + 1..]))
            };
            let (inside, after) = if let Some((code, after)) = between("`") {
                (vec![Span { text: code.into(), code: true, ..Default::default() }], after)
            } else if let Some((bold, after)) = between("**") {
                (self.spans(bold).into_iter().map(|s| Span { bold: true, ..s }).collect(), after)
            } else if let Some((slanted, after)) = between("*").filter(|(s, _)| !s.starts_with([' ', '*'])) {
                (self.spans(slanted).into_iter().map(|s| Span { slanted: true, ..s }).collect(), after)
            } else if let Some((name, to, after)) = link() {
                let to = self.address(to);
                (self.spans(name).into_iter().map(|s| Span { to: Some(to.clone()), ..s }).collect(), after)
            } else {
                plain += &from[..1];
                rest = &from[1..];
                continue;
            };
            if !plain.is_empty() {
                out.push(Span { text: std::mem::take(&mut plain), ..Default::default() });
            }
            out.extend(inside);
            rest = after;
        }
        plain += rest;
        if !plain.is_empty() {
            out.push(Span { text: plain, ..Default::default() });
        }
        out
    }

    fn address(&self, to: &str) -> To {
        let (file, place) = to.split_once('#').unwrap_or((to, ""));
        if file.is_empty() {
            return To::Guide(self.own, place.into());
        }
        match GUIDES.iter().position(|g| file.strip_suffix(".md") == Some(g.0)) {
            Some(i) => To::Guide(i, place.into()),
            None if file.contains("://") => To::Web(to.into()),
            None => To::Web(format!("{ONLINE}{to}")),
        }
    }
}

/// The text without its looks.
pub fn plain(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Span {
        Span { text: t.into(), ..Default::default() }
    }

    #[test]
    fn what_the_guides_use_is_understood() {
        let read = |t: &str| Reader { own: 0 }.blocks(&t.lines().collect::<Vec<_>>());
        let code = |t: &str| Span { code: true, ..text(t) };
        assert_eq!(read("# A `b` & c\n\nOne\ntwo **three**."), [
            Block::Title(1, "a-b--c".into(), vec![text("A "), code("b"), text(" & c")]), Block::Text(vec![text("One two "), Span { bold: true, ..text("three") }, text(".")]),
        ]);
        let one = |t: &str| Block::Text(vec![text(t)]);
        assert_eq!(read("- a\n  b\n  - c\n- d"), [Block::List(false, vec![vec![one("a b"), Block::List(false, vec![vec![one("c")]])], vec![one("d")]])]);
        assert_eq!(read("| A | B |\n|---|---|\n| `x|y` | 2 * 3 |"), [Block::Table(vec![vec![vec![text("A")], vec![text("B")]], vec![vec![code("x|y")], vec![text("2 * 3")]]])]);
        assert_eq!(read("1. a\n\n   ```powershell\n   b\n     c\n   ```"), [Block::List(true, vec![vec![one("a"), Block::Code("b\n  c".into())]])]);
        let to = |t: &str| Reader { own: 2 }.spans(t)[0].to.clone().unwrap();
        assert_eq!((to("[r](runner.md#events)"), to("[s](#x)"), to("[i](internals/x.md)")), (To::Guide(1, "events".into()), To::Guide(2, "x".into()), To::Web(format!("{ONLINE}internals/x.md"))));
    }

    /// Nothing is left without being understood, and the links inside lead to a title that is there.
    #[test]
    fn the_notes_of_a_version_are_read() {
        let all = notes("**New since 0.3.0-dev.1.a**\n\n- One\n- `Two`\n\n<details>\n<summary>All that 0.3.0 brings</summary>\n\n- Zero\n\n</details>\n\n**All the changes**: https://github.com/a/b\n");
        assert!(matches!(&all[..], [Block::Text(new), Block::List(false, a), Block::Title(3, _, title), Block::List(false, b)] if plain(new) == "New since 0.3.0-dev.1.a" && a.len() == 2 && plain(title) == "All that 0.3.0 brings" && b.len() == 1), "{all:?}");
        assert!(notes("").is_empty());
        // It comes from outside: whatever it is, it is only text.
        for odd in ["|", "| a |\n|", "```", "- ", "[x](", "<summary>", "#", "**", "1.", "\u{0}é[é](é"] {
            notes(odd);
        }
    }

    #[test]
    fn the_guides_are_read_whole() {
        fn walk(blocks: &[Block], spans: &mut Vec<Span>) {
            for b in blocks {
                match b {
                    Block::Title(.., s) | Block::Text(s) => spans.extend(s.iter().cloned()),
                    Block::Code(_) => {}
                    Block::List(_, all) => all.iter().for_each(|x| walk(x, spans)),
                    Block::Table(rows) => spans.extend(rows.iter().flatten().flatten().cloned()),
                }
            }
        }
        assert_eq!(GUIDES[CHANGES].0, "CHANGELOG");
        for g in all() {
            let mut spans = Vec::new();
            walk(&g.blocks, &mut spans);
            assert!(spans.len() > 30, "{}", g.title);
            for s in &spans {
                assert!(s.code || !["**", "```", "]("].iter().any(|m| s.text.contains(m)), "{}: {}", g.title, s.text);
                if let Some(To::Guide(i, place)) = &s.to {
                    assert!(place.is_empty() || all()[*i].blocks.iter().any(|b| matches!(b, Block::Title(_, name, _) if name == place)), "{}: {place}", g.title);
                }
            }
        }
    }
}
