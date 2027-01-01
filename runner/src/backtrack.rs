//! Regular expressions that point back to a part of what they have found, `(\w)\1`. The library that looks for the others does not have them, as they may take for ever; this one goes step by step,
//! and only looks for these, and for what does not have to go after, `(?!x)`, that only `atl` writes. It is given the expression as that library writes them: each class of letters is still of the library.

use regex::Regex;
use std::cell::Cell;

enum Node {
    /// One letter that fits.
    Letter(Box<Regex>),
    Any(Vec<Vec<Node>>),
    /// A group, with its number.
    Part(usize, Box<Node>),
    Repeated { what: Box<Node>, least: usize, most: usize, greedy: bool },
    Back(usize),
    /// What must not go after. Without another one inside, the library looks for it, that never takes for ever.
    Not(Box<Node>),
    NotThis(Box<Regex>),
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
    not: bool,
    /// How many groups are open.
    depth: usize,
}

/// How many groups can be one inside of another: the library has its own limit too.
pub const DEEPEST: usize = 200;
/// How much can be waiting for the rest at the same time, and the memory that it needs.
const LONGEST: usize = 100_000;
const STACK: usize = 256 << 20;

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
        let mut r = Reader { rest: text.chars().peekable(), parts: 0, no_case: on('i'), greedy: on('g'), any_line: on('s'), spaced: on('x'), not: on('!'), depth: 0 };
        let root = r.choices()?;
        r.rest.next().is_none().then_some(Expression { root, parts: r.parts, lines: on('m'), no_case: on('i') })
    }

    /// The parts of the first one that there is from a place, in bytes. When it would take for ever it is an error: it is not known whether it is there.
    pub fn find(&self, text: &str, from: usize) -> Result<Option<Places>, String> {
        // It goes as deep as the text is long, and the memory of who asks may not be enough.
        std::thread::scope(|s| std::thread::Builder::new().stack_size(STACK).spawn_scoped(s, || self.look(text, from)).map_err(|e| e.to_string())?.join().map_err(|_| "it was not possible to look for it".to_string())?)
    }

    fn look(&self, text: &str, from: usize) -> Result<Option<Places>, String> {
        let (steps, depth, lost) = (Cell::new(20_000_000u32), Cell::new(0), Cell::new(false));
        for (at, _) in text.char_indices().map(|(i, c)| (i, c)).chain([(text.len(), ' ')]).filter(|(i, _)| *i >= from) {
            let mut places = vec![None; self.parts + 1];
            let run = Run { of: self, text, steps: &steps, depth: &depth, lost: &lost };
            let mut end = None;
            let there = run.one(&self.root, at, &mut places, &mut |to, _| { end = Some(to); true });
            if lost.get() {
                return Err("the expression takes too long with this text, and it is not known whether it is there".into());
            }
            if there {
                places[0] = end.map(|e| (at, e));
                return Ok(Some(places));
            }
        }
        Ok(None)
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
                let (mut own, mut not) = (Some(()), false);
                if self.rest.peek() == Some(&'?') {
                    self.rest.next();
                    // The only ones of these that only group; the rest is not understood.
                    match self.rest.next() {
                        Some(':') => {}
                        Some('!') if self.not => not = true,
                        _ => return None,
                    }
                    own = None;
                }
                let number = own.map(|()| { self.parts += 1; self.parts });
                let before = self.rest.clone();
                self.depth += 1;
                if self.depth > DEEPEST {
                    return None;
                }
                let inside = self.choices()?;
                self.depth -= 1;
                if not {
                    let said: String = before.clone().take(before.count() - self.rest.clone().count()).collect();
                    if !said.contains("(?!") && self.rest.peek() == Some(&')') {
                        self.rest.next();
                        return regex::RegexBuilder::new(&format!("^(?:{said})")).case_insensitive(self.no_case).dot_matches_new_line(self.any_line).build().ok().map(|r| Node::NotThis(Box::new(r)));
                    }
                }
                if self.rest.next() != Some(')') {
                    return None;
                }
                match number { _ if not => Node::Not(Box::new(inside)), Some(n) => Node::Part(n, Box::new(inside)), None => inside }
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
    steps: &'a Cell<u32>,
    depth: &'a Cell<usize>,
    /// It has gone on for too long, or too deep: nothing that it says counts.
    lost: &'a Cell<bool>,
}

type Next<'a> = &'a mut dyn FnMut(usize, &mut Places) -> bool;

impl Run<'_> {
    /// Whether it fits from a place and what goes after it does too.
    fn one(&self, node: &Node, at: usize, places: &mut Places, next: Next) -> bool {
        if !self.goes_on() || self.depth.get() >= LONGEST {
            self.lost.set(true);
            return false;
        }
        self.depth.set(self.depth.get() + 1);
        let done = self.fits(node, at, places, next);
        self.depth.set(self.depth.get() - 1);
        done && !self.lost.get()
    }

    /// One more step, unless there have been too many.
    fn goes_on(&self) -> bool {
        self.steps.set(self.steps.get().saturating_sub(1));
        self.lost.set(self.lost.get() || self.steps.get() == 0);
        !self.lost.get()
    }

    fn fits(&self, node: &Node, at: usize, places: &mut Places, next: Next) -> bool {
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
            Node::Not(inside) => !self.one(inside, at, &mut places.clone(), &mut |_, _| true) && !self.lost.get() && next(at, places),
            Node::NotThis(r) => !r.is_match(rest) && next(at, places),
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
        // Of one letter, all that there are one after another: without going deeper with each one.
        if let Node::Letter(letter) = what {
            let mut ends = vec![at];
            loop {
                let (taken, here) = (ends.len() - 1, *ends.last().unwrap_or(&at));
                if !greedy && taken >= least && next(here, places) {
                    return true;
                }
                match letter.find(&self.text[here..]).filter(|_| taken < most && self.goes_on()) {
                    Some(m) => ends.push(here + m.end()),
                    None => break,
                }
            }
            return greedy && ends.len() > least && ends[least..].iter().rev().any(|e| !self.lost.get() && next(*e, places));
        }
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
