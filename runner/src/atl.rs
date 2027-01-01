//! The regular expressions of `aqString.StrMatches`, that are not those of the rest: they are of `CAtlRegExp`, a library of Microsoft. `\c` is a letter, `{}` groups and does not repeat, and `!`
//! says what must not go after. They are written again as those of here.

use crate::backtrack::{DEEPEST, Expression};

/// Whether an expression is in some part of a text. Nothing when it is not right, that is an error for the log and not for the script; it is one for the script when it is too much for what there is here.
pub fn matches(expression: &str, text: &str) -> Result<Option<bool>, String> {
    let said = match rewritten(expression)? {
        Rewritten::As(said) => said,
        Rewritten::Nowhere => return Ok(Some(false)),
        Rewritten::Wrong => return Ok(None),
    };
    if said.contains("(?!") {
        // The library does not have this one.
        return Ok(Some(Expression::new(&said, &|c| matches!(c, 'g' | 's' | '!')).ok_or("the expression is too long")?.find(text, 0)?.is_some()));
    }
    regex::RegexBuilder::new(&said).dot_matches_new_line(true).nest_limit(10 * DEEPEST as u32).build().map(|r| Some(r.is_match(text))).map_err(|_| "the expression is too long".into())
}

enum Rewritten {
    As(String),
    /// It is in no text, and nothing is said of it: an empty one, one that ends in the sign that is before another, and one with nothing between two `|`.
    Nowhere,
    Wrong,
}

fn rewritten(expression: &str) -> Result<Rewritten, String> {
    let all: Vec<char> = expression.chars().collect();
    let begins = all.first() == Some(&'^');
    let mut r = Reader { all: &all, at: usize::from(begins), depth: 0, deep: false, nowhere: expression.is_empty() };
    let rest = if begins && all.len() == 1 { Some(String::new()) } else { r.choices(None) };
    if r.deep {
        return Err(format!("the expression has more than {DEEPEST} groups one inside of another"));
    }
    Ok(match rest.filter(|_| r.at == all.len()) {
        _ if r.nowhere => Rewritten::Nowhere,
        Some(rest) => Rewritten::As(format!("{}(?:{rest})", if begins { "^" } else { "" })),
        None => Rewritten::Wrong,
    })
}

struct Reader<'a> {
    all: &'a [char],
    at: usize,
    depth: usize,
    /// There were too many, one inside of another.
    deep: bool,
    nowhere: bool,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.all.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        self.at += usize::from(c.is_some());
        c
    }

    fn enter(&mut self) -> Option<()> {
        self.depth += 1;
        self.deep |= self.depth >= DEEPEST;
        (!self.deep).then_some(())
    }

    /// What there is to choose from, until what closes the group. One may be empty.
    fn choices(&mut self, end: Option<char>) -> Option<String> {
        self.enter()?;
        let mut out = String::new();
        loop {
            let from = self.at;
            while let Some(c) = self.peek() && c != '|' && Some(c) != end {
                out += &self.repeated(end)?;
            }
            if self.peek() != Some('|') {
                self.depth = self.depth.saturating_sub(1);
                return Some(out);
            }
            self.nowhere |= self.at == from;
            self.at += 1;
            out.push('|');
        }
    }

    fn repeated(&mut self, end: Option<char>) -> Option<String> {
        // With nothing after it, it is a letter.
        let after = self.all.get(self.at + 1).copied();
        if self.peek() == Some('!') && after.is_some() && after != Some('|') && after != end {
            self.at += 1;
            self.enter()?;
            let inside = self.repeated(end)?;
            self.depth -= 1;
            return Some(format!("(?!{inside})"));
        }
        let mut out = self.one()?;
        if let Some(c @ ('?' | '+' | '*')) = self.peek() {
            self.at += 1;
            out.push(c);
            // The fewest that are enough.
            if self.peek() == Some('?') {
                self.at += 1;
                out.push('?');
            }
        }
        Some(out)
    }

    fn one(&mut self) -> Option<String> {
        Some(match self.next()? {
            open @ ('(' | '{') => {
                let end = if open == '(' { ')' } else { '}' };
                let inside = self.choices(Some(end))?;
                if self.next() != Some(end) {
                    return None;
                }
                format!("(?:{inside})")
            }
            '[' => self.class()?,
            '.' => ".".into(),
            // Anywhere else it is a letter.
            '$' if self.at == self.all.len() => "$".into(),
            '\\' if self.peek().is_none() => {
                self.nowhere = true;
                return None;
            }
            '\\' => match self.next()? {
                'a' => "[a-zA-Z0-9]".into(),
                'b' => "[ \\t]".into(),
                'c' => "[a-zA-Z]".into(),
                'd' => "[0-9]".into(),
                'h' => "[0-9a-fA-F]".into(),
                'n' => "(?:\\r|\\r?\\n)".into(),
                'q' => "(?:\"[^\"]*\"|'[^']*')".into(),
                'w' => "(?:[a-zA-Z]+)".into(),
                'z' => "(?:[0-9]+)".into(),
                c => letter(c),
            },
            c => letter(c),
        })
    }

    /// `[a-z]`, or `[^a-z]` for all the others.
    fn class(&mut self) -> Option<String> {
        let mut out = String::from("[");
        if self.peek() == Some('^') {
            self.at += 1;
            out.push('^');
        }
        let from = out.len();
        loop {
            let first = self.in_class()?;
            let Some(first) = first else { break };
            out += &first;
            if self.peek() == Some('-') && self.all.get(self.at + 1).is_some_and(|c| *c != ']') {
                self.at += 1;
                out.push('-');
                let last = self.in_class()??;
                // From the last to the first.
                if last.chars().last() < first.chars().last() {
                    return None;
                }
                out += &last;
            }
        }
        out.push(']');
        (out.len() > from + 1).then_some(out)
    }

    /// A letter of a class, or its end.
    fn in_class(&mut self) -> Option<Option<String>> {
        Some(match self.next()? {
            ']' => None,
            '\\' => Some(letter(self.next()?)),
            c => Some(letter(c)),
        })
    }
}

/// A letter as it is, also in a class. `\<` and `\>` would be where a word begins and ends.
fn letter(c: char) -> String {
    if c.is_ascii_punctuation() && !matches!(c, '<' | '>') { format!("\\{c}") } else { c.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What TestComplete 15.86 answers.
    #[test]
    fn as_in_testcomplete() {
        for (expression, text, is) in [
            ("\\c+", "abc", true), ("\\c+", "123", false), ("\\s", "a b", false), ("[a-z]{2}", "A1ab", false), ("\\w+@\\w+", "x@y", true), ("\\d+", "a12", true), ("^$", "", true), ("a|b", "xbx", true),
            ("$FF", "$FF", true), ("a||c|", "0x1F", false), ("aBcabc", "", false), ("b.n", "banana", true), ("^x", "banana", false), ("[0-9]+", "a12", true),
        ] {
            assert_eq!(matches(expression, text), Ok(Some(is)), "{expression} in {text}");
        }
        for (expression, text, is) in [("<b>", "a b c", false), ("<", "<", true), ("[<>]", "a<b", true), ("a<b>c", "a<b>c", true), ("", "abc", false), ("", "", false), ("^!((a+)+b|a)", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", false)] {
            assert_eq!(matches(expression, text), Ok(Some(is)), "{expression} in {text}");
        }
    }

    /// What opens and does not close, and a class without letters or from the last to the first, are not right. Anything else that is alone is a letter.
    #[test]
    fn what_is_not_right() {
        for expression in ["(", "[", "{", "[]", "[z-a]", "!(", "(a", "a|("] {
            assert_eq!(matches(expression, expression), Ok(None), "{expression}");
        }
        for (expression, text, is) in [(")", ")", true), ("]", "]", true), ("*", "*", true), ("+a", "+a", true), ("a**", "aaa", false), ("!", "!", true), ("()", "a", true), ("a|", "b", true), ("\\", "\\", false), ("a$b", "a$b", true), ("a\\||b", "b", true), ("[||]", "|", true)] {
            assert_eq!(matches(expression, text), Ok(Some(is)), "{expression} in {text}");
        }
    }

    /// Each sign of ASCII is found in itself, and in no other, alone and in a class.
    #[test]
    fn every_sign_is_itself() {
        for c in (33u8..127).map(char::from) {
            for expression in [format!("\\{c}"), format!("[\\{c}]"), c.to_string(), format!("[{c}]")] {
                // These say something else.
                if expression.len() == 1 && "^$.[](){}|!?*+\\".contains(c) || "[]] [\\] [^]".split(' ').any(|e| e == expression) || expression.len() == 2 && "abcdhnqwz".contains(c) {
                    continue;
                }
                for other in (33u8..127).map(char::from) {
                    assert_eq!(matches(&expression, &other.to_string()), Ok(Some(c == other)), "{expression} in {other}");
                }
            }
        }
    }

    /// What is too much is an error, and not an answer nor the end of the program.
    #[test]
    fn what_is_too_long_is_said() {
        let many = |t: &str| t.repeat(100_000);
        for expression in [many("("), many("{"), many("!"), many("(") + "a" + &many(")"), many("!") + "a", many("!(") + "a" + &many(")")] {
            assert!(matches(&expression, "a").is_err(), "{}", &expression[..9]);
        }
        let long = many("a");
        assert_eq!((matches("a+$", &long), matches("^!b.*$", &long), matches("^!b(a|c)*d", "aaaa"), matches("b!a", &long)), (Ok(Some(true)), Ok(Some(true)), Ok(Some(false)), Ok(Some(false))));
        assert!(matches("^!b(a|c)*$", &many("ac")).is_err() && matches("^(a+)+!a$", &"a".repeat(40)).is_ok());
        assert!(matches("^(!b(a|aa))+c", &"a".repeat(60)).is_err());
    }

    /// What its documentation says of the rest.
    #[test]
    fn the_rest_of_its_signs() {
        for (expression, text, is) in [
            ("^\\a\\b\\h\\z$", "x F12", true), ("^\\q$", "'one two'", true), ("^\\q$", "'one\"", false), ("a\\nb", "a\r\nb", true), ("a!b", "ab", false), ("a!b", "abac", true), ("[a-z]{2}", "a2", true),
            ("^[^\\[\\]]+$", "a[b", false), ("^(ab)+?c*$", "ababcc", true), ("a^b", "a^b", true), ("*a", "*a", true), ("a)", "a)", true), ("\\", "\\", false), ("[a-]", "-", true), ("\\.", "a", false),
            ("^D0\\+?\\-?\\d*(W|w|M|m)?$", "D0+12M", true), ("\\c\\c\\c\\[.*\\]", "Mon[x]", true),
        ] {
            assert_eq!(matches(expression, text), Ok(Some(is)), "{expression} in {text}");
        }
    }
}
