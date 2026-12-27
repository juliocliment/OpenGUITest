//! Names of the keys in what `Keys` types: `[Tab]`, `[Enter]`, `[F5]`... TestComplete looks at their capitals.

use crate::script::{Piece, pieces};

const NAMES: [&str; 19] = [
    "BS", "Tab", "Enter", "Caps", "Esc", "PageUp", "PageDown", "End", "Home", "Left", "Up", "Right", "Down", "Ins", "Del", "Hold", "Release", "ReleaseLast", "Clear",
];

/// How a key has to be written, when only its capitals are wrong.
fn right(name: &str) -> Option<String> {
    let function = name.strip_prefix('f').filter(|n| n.parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)));
    let known = NAMES.iter().find(|n| n.eq_ignore_ascii_case(name)).filter(|n| **n != name);
    function.map(|n| format!("F{n}")).or(known.map(|n| n.to_string()))
}

/// What can be typed of a text, and what is said of each key that is left out for its capitals: for
/// TestComplete `[TAB]` is not a key. It warns and goes on without it, and what comes next depends on that.
pub fn typed(text: &str) -> (String, Vec<String>) {
    let (mut out, mut wrong, mut rest) = (String::new(), vec![], text);
    while let Some(start) = rest.find('[') {
        let Some(end) = rest[start..].find(']').map(|e| start + e + 1) else { break };
        out.push_str(&rest[..start]);
        if let Some(name) = right(&rest[start + 1..end - 1]) {
            // What was held for it goes with it.
            out.truncate(out.trim_end_matches(['^', '~', '!']).len());
            wrong.push(tf!("the key {} is misspelled and is not sent: it is [{name}]", &rest[start..end]; name = name));
        } else {
            out.push_str(&rest[start..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    (out, wrong)
}

/// The same in the calls to `Keys` of a script or an expression, with where each text is.
pub fn wrong_in_code(code: &str) -> Vec<(usize, String)> {
    let all: Vec<_> = pieces(code).into_iter().filter(|p| p.1 != Piece::Comment).collect();
    let word = |i: usize| all.get(i).map_or("", |p| &code[p.0.clone()]);
    let mut out = Vec::new();
    for i in 0..all.len() {
        if !word(i).eq_ignore_ascii_case("keys") || i == 0 || word(i - 1) != "." || word(i + 1) != "(" {
            continue;
        }
        let mut depth = 0;
        for (n, (range, piece)) in all.iter().enumerate().skip(i + 1) {
            match word(n) {
                "(" => depth += 1,
                ")" => depth -= 1,
                text if *piece == Piece::Text => out.extend(typed(text).1.into_iter().map(|w| (range.start, w))),
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `[TAB]` did nothing in TestComplete, with a warning, while `[Tab]` always worked.
    #[test]
    fn keys_with_other_capitals_are_not_typed() {
        assert_eq!(typed("[TAB]"), (String::new(), vec!["the key [TAB] is misspelled and is not sent: it is [Tab]".to_string()]));
        let (text, wrong) = typed("01[tab]02![enter][f5][PAGEUP]");
        assert_eq!((text.as_str(), wrong.len()), ("0102", 4));
        assert!(wrong[2].ends_with("[F5]") && wrong[3].ends_with("[PageUp]"));
        for fine in ["[Tab]", "a^[F10]b", "![ReleaseLast]", "03[BS][BS]031", "[Hold]x[Release]", "[Win]", "[f99]", "[", "a]b[c", "ñ[Ñ]"] {
            assert_eq!(typed(fine), (fine.to_string(), vec![]));
        }
    }

    #[test]
    fn keys_of_a_script() {
        let code = "a.Keys('[Tab]');\nb.Keys(F('x') + '[ENTER]'); Log.Message('[TAB]');\n// c.Keys('[TAB]')\nd.keys(\"[tab]\");";
        assert_eq!(wrong_in_code(code).iter().map(|w| w.0).collect::<Vec<_>>(), [code.find("'[ENTER]").unwrap(), code.find("\"[tab]").unwrap()]);
        assert!(wrong_in_code("Keys('[TAB]'); a.Keys(").is_empty());
    }
}
