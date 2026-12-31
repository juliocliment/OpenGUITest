//! A control of the name mapping that has been replaced with one that is like it: what the runner says of it in the log, and what the editor reads there to take the
//! change to the map.

/// Where the object is in the map, by its real names from its program; by what it was looked for, and what the other one has.
#[derive(Debug, Clone, PartialEq)]
pub struct Healed {
    pub path: Vec<String>,
    pub wanted: Vec<(String, String)>,
    pub has: Vec<(String, String)>,
}

const PLACE: &str = "In the name mapping: ";
const WANTED: &str = "It was looked for with:";
const HAS: &str = "It has:";

impl Healed {
    /// The details of its warning.
    pub fn said(&self) -> String {
        // One to a line, whatever they have.
        let list = |all: &[(String, String)]| all.iter().map(|(k, v)| format!("  {k}: {}\n", marked(v))).collect::<String>();
        format!("{PLACE}{}\n{WANTED}\n{}{HAS}\n{}", self.path.join(" > "), list(&self.wanted), list(&self.has)).trim_end().into()
    }

    /// From a message of the log, with its details.
    pub fn read(text: &str) -> Option<Healed> {
        let mut lines = text.lines().map(str::trim).skip_while(|l| !l.starts_with(PLACE));
        let path = lines.next()?[PLACE.len()..].split(" > ").map(Into::into).collect();
        if lines.next()? != WANTED {
            return None;
        }
        let (mut wanted, mut has, mut second) = (Vec::new(), Vec::new(), false);
        for l in lines {
            if l == HAS {
                second = true;
            } else if let Some((k, v)) = l.split_once(':') {
                let list = if second { &mut has } else { &mut wanted };
                list.push((k.to_string(), plain(v.strip_prefix(' ').unwrap_or(v))));
            } else {
                break;
            }
        }
        // As many as it had, and in the same order.
        (second && wanted.iter().map(|w| &w.0).eq(has.iter().map(|h| &h.0))).then_some(Healed { path, wanted, has })
    }
}

/// In one line, and with its spaces at both ends: whoever shows a log may take them away.
fn marked(v: &str) -> String {
    let v = v.replace('\\', "\\\\").replace('\r', "\\r").replace('\n', "\\n");
    let inside = v.trim_matches(' ');
    let (before, after) = if inside.is_empty() { (v.len(), 0) } else { (v.len() - v.trim_start_matches(' ').len(), v.len() - v.trim_end_matches(' ').len()) };
    format!("{}{inside}{}", "\\s".repeat(before), "\\s".repeat(after))
}

fn plain(written: &str) -> String {
    let (mut out, mut all) = (String::new(), written.chars());
    while let Some(c) = all.next() {
        match (c, if c == '\\' { all.next() } else { None }) {
            (_, Some('n')) => out.push('\n'),
            (_, Some('r')) => out.push('\r'),
            (_, Some('s')) => out.push(' '),
            (_, Some(other)) => out.push(other),
            (c, None) => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_is_read() {
        let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
        let h = Healed { path: vec!["App".into(), "Main".into(), "Save".into()], wanted: vec![pair("ClassName", "TButton"), pair("Text", " a: b  ")], has: vec![pair("ClassName", "TButton"), pair("Text", "C:\\new\r\nline")] };
        assert_eq!(Healed::read(&format!("Object 'Save' was replaced with a similar object\n{}", h.said())), Some(h.clone()));
        // Also with the margin that a log puts, and an empty value at the end of a line.
        let empty = Healed { has: vec![pair("ClassName", "TButton"), pair("Text", "")], ..h };
        assert_eq!(Healed::read(&empty.said().replace('\n', "\n    ")), Some(empty));
        assert_eq!(Healed::read("Object 'Save' was replaced with a similar object"), None);
    }
}
