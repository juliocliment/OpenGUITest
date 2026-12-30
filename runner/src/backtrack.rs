//! Regular expressions that point back to a part of what they have found, `(\w)\1`. The library that looks for the others does not have them, as they may take for ever; this one goes step by step,
//! and only looks for these. It is given the expression as that library writes them: each class of letters is still of the library.

use regex::Regex;

enum Node {
    /// One letter that fits.
    Letter(Box<Regex>),
    Any(Vec<Vec<Node>>),
    /// A group, with its number.
    Part(usize, Box<Node>),
    Repeated { what: Box<Node>, least: usize, most: usize, greedy: bool },
    Back(usize),
    Start,
    End,
    Edge(bool),
}

pub struct Expression {
    root: Node,
    pub parts: usize,
    lines: bool,
    no_case: bool,
}

type Places = Vec<Option<(usize, usize)>>;

struct Reader<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    parts: usize,
    no_case: bool,
    greedy: bool,
    any_line: bool,
    spaced: bool,
}

/// Whether an expression has any.
pub fn points_back(text: &str) -> bool {
    let mut all = text.chars();
    while let Some(c) = all.next() {
        if c == '\\' && all.next().is_some_and(|c| c.is_ascii_digit() && c != '0') {
            return true;
        }
    }
    false
}

impl Expression {
    pub fn new(text: &str, on: &dyn Fn(char) -> bool) -> Option<Expression> {
        let mut r = Reader { rest: text.chars().peekable(), parts: 0, no_case: on('i'), greedy: on('g'), any_line: on('s'), spaced: on('x') };
        let root = r.choices()?;
        r.rest.next().is_none().then_some(Expression { root, parts: r.parts, lines: on('m'), no_case: on('i') })
    }

    /// The parts of the first one that there is from a place, in bytes. Nothing too when it would take for ever.
    pub fn find(&self, text: &str, from: usize) -> Option<Places> {
        let steps = std::cell::Cell::new(20_000_000u32);
        for (at, _) in text.char_indices().map(|(i, c)| (i, c)).chain([(text.len(), ' ')]).filter(|(i, _)| *i >= from) {
            let mut places = vec![None; self.parts + 1];
            let run = Run { of: self, text, steps: &steps };
            let mut end = None;
            if run.one(&self.root, at, &mut places, &mut |to, _| { end = Some(to); true }) {
                places[0] = end.map(|e| (at, e));
                return Some(places);
            }
        }
        None
    }
}

impl Reader<'_> {
    fn choices(&mut self) -> Option<Node> {
        let mut all = vec![vec![]];
        while let Some(&c) = self.rest.peek() {
            match c {
                ')' => break,
                '|' => {
                    self.rest.next();
                    all.push(vec![]);
                }
                c if self.spaced && c.is_whitespace() => drop(self.rest.next()),
                '#' if self.spaced => while self.rest.next().is_some_and(|c| c != '\n') {},
                _ => {
                    let one = self.one()?;
                    let one = self.repeated(one)?;
                    all.last_mut()?.push(one);
                }
            }
        }
        Some(Node::Any(all))
    }

    fn letter(&self, class: &str) -> Option<Node> {
        regex::RegexBuilder::new(&format!("^{class}")).case_insensitive(self.no_case).dot_matches_new_line(self.any_line).build().ok().map(|r| Node::Letter(Box::new(r)))
    }

    fn one(&mut self) -> Option<Node> {
        Some(match self.rest.next()? {
            '(' => {
                let mut own = Some(());
                if self.rest.peek() == Some(&'?') {
                    self.rest.next();
                    // The only ones of these that only group; the rest is not understood.
                    if self.rest.next() != Some(':') {
                        return None;
                    }
                    own = None;
                }
                let number = own.map(|()| { self.parts += 1; self.parts });
                let inside = self.choices()?;
                if self.rest.next() != Some(')') {
                    return None;
                }
                match number { Some(n) => Node::Part(n, Box::new(inside)), None => inside }
            }
            '^' => Node::Start,
            '$' => Node::End,
            '[' => {
                let (mut class, mut first) = (String::from("["), true);
                loop {
                    let c = self.rest.next()?;
                    class.push(c);
                    match c {
                        '\\' => class.push(self.rest.next()?),
                        '^' if first => continue,
                        ']' if !first => break,
                        _ => {}
                    }
                    first = false;
                }
                self.letter(&class)?
            }
            '\\' => match self.rest.next()? {
                c @ '1'..='9' => Node::Back(c as usize - '0' as usize),
                'b' => Node::Edge(true),
                'B' => Node::Edge(false),
                'A' => Node::Start,
                'Z' | 'z' => Node::End,
                'x' => {
                    let code: String = if self.rest.peek() == Some(&'{') { self.rest.by_ref().skip(1).take_while(|c| *c != '}').collect() } else { self.rest.by_ref().take(2).collect() };
                    self.letter(&format!("\\x{{{code}}}"))?
                }
                c => self.letter(&format!("\\{c}"))?,
            },
            '.' => self.letter(".")?,
            '*' | '+' | '?' => return None,
            c => self.letter(&regex::escape(&c.to_string()))?,
        })
    }

    fn repeated(&mut self, what: Node) -> Option<Node> {
        let (least, most) = match self.rest.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                let inside: String = self.rest.clone().skip(1).take_while(|c| *c != '}').collect();
                let (a, b) = inside.split_once(',').map_or((inside.as_str(), None), |(a, b)| (a, Some(b)));
                let least = a.trim().parse().ok()?;
                (0..=inside.chars().count()).for_each(|_| { self.rest.next(); });
                (least, match b.map(str::trim) { None => least, Some("") => usize::MAX, Some(b) => b.parse().ok()? })
            }
            _ => return Some(what),
        };
        self.rest.next();
        let lazy = self.rest.next_if_eq(&'?').is_some();
        Some(Node::Repeated { what: Box::new(what), least, most, greedy: self.greedy != lazy })
    }
}

struct Run<'a> {
    of: &'a Expression,
    text: &'a str,
    steps: &'a std::cell::Cell<u32>,
}

type Next<'a> = &'a mut dyn FnMut(usize, &mut Places) -> bool;

impl Run<'_> {
    /// Whether it fits from a place and what goes after it does too.
    fn one(&self, node: &Node, at: usize, places: &mut Places, next: Next) -> bool {
        if self.steps.get() == 0 {
            return false;
        }
        self.steps.set(self.steps.get() - 1);
        let rest = &self.text[at..];
        match node {
            Node::Letter(r) => r.find(rest).is_some_and(|m| next(at + m.end(), places)),
            Node::Any(all) => all.iter().any(|one| self.row(one, at, places, next)),
            Node::Part(n, inside) => {
                let before = places[*n];
                let done = self.one(inside, at, places, &mut |to, places| {
                    let was = places[*n].replace((at, to));
                    next(to, places) || { places[*n] = was; false }
                });
                if !done {
                    places[*n] = before;
                }
                done
            }
            Node::Repeated { what, least, most, greedy } => self.many((what, *least, *most, *greedy), 0, at, places, next),
            // A part that has not been found never fits.
            Node::Back(n) => places.get(*n).copied().flatten().is_some_and(|(a, b)| {
                let mut there = rest.chars();
                let same = self.text[a..b].chars().all(|c| there.next().is_some_and(|d| c == d || self.of.no_case && c.to_lowercase().eq(d.to_lowercase())));
                same && next(self.text.len() - there.as_str().len(), places)
            }),
            Node::Start => (at == 0 || self.of.lines && self.text[..at].ends_with(['\n', '\r'])) && next(at, places),
            Node::End => (rest.is_empty() || self.of.lines && rest.starts_with(['\n', '\r'])) && next(at, places),
            Node::Edge(wanted) => {
                let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
                ((word(self.text[..at].chars().next_back()) != word(rest.chars().next())) == *wanted) && next(at, places)
            }
        }
    }

    fn row(&self, all: &[Node], at: usize, places: &mut Places, next: Next) -> bool {
        match all.split_first() {
            None => next(at, places),
            Some((first, rest)) => self.one(first, at, places, &mut |to, places| self.row(rest, to, places, next)),
        }
    }

    fn many(&self, r: (&Node, usize, usize, bool), done: usize, at: usize, places: &mut Places, next: Next) -> bool {
        let (what, least, most, greedy) = r;
        if !greedy && done >= least && next(at, places) {
            return true;
        }
        // One that takes nothing would go on for ever.
        if done < most && self.one(what, at, places, &mut |to, places| (to > at || done < least) && self.many(r, done + 1, to, places, next)) {
            return true;
        }
        greedy && done >= least && next(at, places)
    }
}
