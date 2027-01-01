//! A TestComplete file open for editing: XML or, for the scripts, plain text.
//!
//! The XML is never written again from a tree: the original text is kept and each change replaces only
//! the characters it needs. What is not touched stays the same byte by byte.

use std::ops::Range;
use std::path::{Path, PathBuf};

const BOM: char = '\u{feff}';

/// Characters to replace and what goes in their place, already escaped.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
}

#[derive(Clone)]
pub struct Doc {
    pub path: PathBuf,
    /// The whole file, with its BOM if it has one.
    text: String,
    /// What the file had when it was opened or saved.
    saved: String,
    undo: Vec<Vec<Edit>>,
    redo: Vec<Vec<Edit>>,
    /// It did not exist: without text, it does not exist again.
    created: bool,
}

#[derive(Debug, PartialEq)]
pub enum SaveError {
    /// Someone else changed the file after it was opened.
    ChangedOnDisk,
    Other(String),
}

/// Text of a file that has been taken away, and that saving removes. Undoing it brings the file back.
const GONE: &str = "\0";

impl Doc {
    pub fn open(path: &Path) -> Result<Doc, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let text = String::from_utf8(bytes).map_err(|_| tf!("{}: it is not in UTF-8", path.display()))?;
        let doc = Doc { path: path.into(), saved: text.clone(), text, undo: vec![], redo: vec![], created: false };
        if doc.text.is_empty() && !doc.is_script() {
            return Err(tf!("{}: it is empty", path.display()));
        }
        doc.check(&doc.text)?;
        Ok(doc)
    }

    /// Whether it is a text of any kind, such as a script, a `.feature` or a file to compare others with, and not one of the documents of TestComplete.
    fn is_plain(&self, text: &str) -> bool {
        let extension = self.path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        self.is_script() || !(extension.starts_with("tc") || ["mds", "pjs", "xml", ""].contains(&&*extension) || text.trim_start_matches(BOM).trim_start().starts_with("<?xml"))
    }

    fn check(&self, text: &str) -> Result<(), String> {
        if text.is_empty() || text == GONE || self.is_plain(text) {
            return Ok(());
        }
        if is_old(&self.path, text) {
            return Err(tf!("{}: an old version of TestComplete wrote it, in another format. It has to be converted before", self.path.display()));
        }
        roxmltree::Document::parse(text.trim_start_matches(BOM)).map(drop).map_err(|e| format!("{}: {e}", self.path.display()))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether that is what was read from the disk, or written in it, last.
    pub fn is_saved_as(&self, bytes: &[u8]) -> bool {
        self.saved.as_bytes() == bytes
    }

    /// Line break of the file.
    pub fn new_line(&self) -> &'static str {
        if self.text.contains("\r\n") { "\r\n" } else { "\n" }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// A file that does not exist yet: it has no text until something is put in it. Undoing that, once
    /// saved, takes the file away.
    pub fn create(path: &Path) -> Doc {
        Doc { path: path.into(), text: String::new(), saved: String::new(), undo: vec![], redo: vec![], created: true }
    }

    /// Whether there is no file: one not created, whose creation has been undone, or taken away.
    pub fn is_empty(&self) -> bool {
        self.created && self.text.is_empty() || self.text == GONE
    }

    /// The change that takes the file away.
    pub fn removal(&self) -> Vec<Edit> {
        vec![Edit { range: 0..self.text.len(), text: GONE.into() }]
    }

    fn is_script(&self) -> bool {
        crate::languages::is_script(&self.path)
    }

    /// The text without its BOM and with `\n` as its line breaks, as a text box wants it.
    pub fn plain(&self) -> String {
        self.text.trim_start_matches(BOM).replace("\r\n", "\n")
    }

    /// Changes the text to another one: only the stretch that differs. It is taken as `plain` gives it, whatever its beginning and its line
    /// breaks: the file has its own, and TestComplete does not read a script that has them twice.
    pub fn retype(&self, new: &str) -> Vec<Edit> {
        let new = &new.trim_start_matches(BOM).replace("\r\n", "\n");
        let old = self.plain();
        if old == *new {
            return vec![];
        }
        let same = |a: &mut dyn Iterator<Item = (char, char)>| a.take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum::<usize>();
        let head = same(&mut old.chars().zip(new.chars()));
        let tail = same(&mut old[head..].chars().rev().zip(new[head..].chars().rev()));
        // The same stretch in the text as it is, where a break may be two characters.
        let start = self.text.len() - self.text.trim_start_matches(BOM).len();
        let double: Vec<usize> = self.text[start..].match_indices("\r\n").enumerate().map(|(n, (i, _))| i - n).collect();
        let real = |at: usize| start + at + double.partition_point(|d| *d < at);
        let text = new[head..new.len() - tail].replace('\n', self.new_line());
        vec![Edit { range: real(head)..real(old.len() - tail), text }]
    }

    /// Reads the file. Positions given to `f` start after the BOM: `offset` turns them into positions of the text.
    pub fn read<T>(&self, f: impl FnOnce(roxmltree::Node, usize) -> T) -> T {
        let body = self.text.trim_start_matches(BOM);
        let xml = roxmltree::Document::parse(body).expect("checked when opened and after each change");
        f(xml.root_element(), self.text.len() - body.len())
    }

    /// Applies one change, which may touch several places. It is a single step to undo.
    /// Returns whether the text is another one: when it is not, there is nothing to undo.
    pub fn apply(&mut self, edits: Vec<Edit>) -> Result<bool, String> {
        let (text, back) = splice(&self.text, edits);
        if text == self.text {
            return Ok(false);
        }
        self.check(&text)?;
        self.text = text;
        self.undo.push(back);
        self.redo.clear();
        Ok(true)
    }

    pub fn undo(&mut self) -> bool {
        let Some(edits) = self.undo.pop() else { return false };
        let (text, back) = splice(&self.text, edits);
        self.text = text;
        self.redo.push(back);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(edits) = self.redo.pop() else { return false };
        let (text, back) = splice(&self.text, edits);
        self.text = text;
        self.undo.push(back);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn modified(&self) -> bool {
        self.text != self.saved
    }

    /// Writes the file next to the old one and then takes its place, so a failure never leaves half a file.
    pub fn save(&mut self, overwrite: bool) -> Result<(), SaveError> {
        if !overwrite && std::fs::read(&self.path).is_ok_and(|now| now != self.saved.as_bytes()) {
            return Err(SaveError::ChangedOnDisk);
        }
        if self.is_empty() {
            // What is there now is what was saved.
            return match std::fs::remove_file(&self.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(SaveError::Other(format!("{}: {e}", self.path.display()))),
                _ => {
                    self.saved.clone_from(&self.text);
                    Ok(())
                }
            };
        }
        let other = |e: std::io::Error| SaveError::Other(format!("{}: {e}", self.path.display()));
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".studio-tmp");
        let temporary = self.path.with_file_name(name);
        // The first file of a new part of a project has no folder yet.
        let written = std::fs::create_dir_all(self.path.parent().unwrap_or(Path::new(""))).and_then(|_| std::fs::write(&temporary, &self.text)).and_then(|_| std::fs::rename(&temporary, &self.path));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&temporary);
            return Err(other(e));
        }
        self.saved.clone_from(&self.text);
        Ok(())
    }
}

/// Whether it is in the format of TestComplete 11 and before, that `convert` changes. Without what it usually says of its own format, only a file of TestComplete is:
/// other programs may have `Nodes` too.
pub fn is_old(path: &Path, text: &str) -> bool {
    let extension = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let first = || text.match_indices('<').map(|(i, _)| &text[i + 1..]).find(|t| t.starts_with(|c: char| c.is_alphabetic()));
    text.contains("<!DOCTYPE Nodes") || (extension.starts_with("tc") || extension == "pjs" || extension == "mds") && first().is_some_and(|t| t.starts_with("Nodes version="))
}

/// The new text, and the edits that would bring back the old one.
pub(crate) fn splice(text: &str, mut edits: Vec<Edit>) -> (String, Vec<Edit>) {
    // An insertion goes before what is replaced at the same place.
    edits.sort_by_key(|e| (e.range.start, e.range.end));
    let (mut out, mut back, mut at) = (String::with_capacity(text.len()), Vec::new(), 0);
    for e in edits {
        out.push_str(&text[at..e.range.start]);
        let start = out.len();
        out.push_str(&e.text);
        back.push(Edit { range: start..out.len(), text: text[e.range.clone()].to_string() });
        at = e.range.end;
    }
    out.push_str(&text[at..]);
    (out, back)
}

/// Text of a file that is only read, whatever its encoding: some scripts and settings are not in UTF-8.
pub fn read_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(match String::from_utf8(bytes) {
        // Of its languages, only JavaScript reads them (15.86).
        Ok(s) if s.starts_with("\u{feff}\u{feff}") && !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("js")) => return Err(tf!("{}: it has two byte order marks (BOM), and TestComplete does not read it", path.display())),
        Ok(s) => s.trim_start_matches(BOM).to_string(),
        Err(e) => e.into_bytes().iter().map(|&b| cp1252(b)).collect(),
    })
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’',
        '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    if (0x80..0xa0).contains(&b) { HIGH[(b - 0x80) as usize] } else { b as char }
}

/// Escapes a value the way TestComplete does, both in attributes and in texts.
pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    let mut after_space = false;
    while let Some(c) = chars.next() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\r' => out.push_str("&#13;"),
            '\n' => out.push_str("&#10;"),
            '\t' => out.push_str("&#9;"),
            // Two or more spaces together.
            ' ' if after_space || chars.peek() == Some(&' ') => out.push_str("&#32;"),
            c => out.push(c),
        }
        after_space = c == ' ';
    }
    out
}

/// Texts that XML would spoil (line breaks, control characters) are kept as UTF-16 in hexadecimal.
pub fn decode_hex(value: &str) -> Option<String> {
    let digits = value.as_bytes();
    if digits.is_empty() || digits.len() % 4 != 0 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let units: Vec<u16> = digits.chunks(4).map(|c| {
        u16::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap().swap_bytes()
    }).collect();
    String::from_utf16(&units).ok()
}

/// What is not ASCII in the value of a variable, as TestComplete 15.86 saves it: `ñ` is `.??B64??.:w7E=:.??B64??.`, its
/// UTF-8 in base 64. It also reads it as it is, that is how the older versions and this program write it.
pub fn decode_base64(value: &str) -> Option<String> {
    const MARK: &str = ".??B64??.";
    let bytes = |t: &str| -> Option<Vec<u8>> {
        let digits = t.trim_end_matches('=');
        if t.is_empty() || t.len() % 4 != 0 || t.len() - digits.len() > 2 {
            return None;
        }
        let (mut out, mut kept, mut bits) = (Vec::new(), 0u32, 0);
        for c in digits.bytes() {
            let n = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|d| *d == c)?;
            (kept, bits) = (kept << 6 | n as u32, bits + 6);
            if bits >= 8 {
                bits -= 8;
                out.push((kept >> bits) as u8);
                kept &= (1 << bits) - 1;
            }
        }
        Some(out)
    };
    let (mut out, mut rest, mut found) = (String::new(), value, false);
    while let Some((before, after)) = rest.split_once(&format!("{MARK}:")) {
        let (inside, end) = after.split_once(&format!(":{MARK}"))?;
        out.push_str(before);
        out.push_str(std::str::from_utf8(&bytes(inside)?).ok()?);
        (rest, found) = (end, true);
    }
    found.then(|| out + rest)
}

pub fn encode_hex(value: &str) -> String {
    value.encode_utf16().map(|u| format!("{:04X}", u.swap_bytes())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_marks_are_only_read_in_javascript() {
        let read = |extension: &str| {
            let file = std::env::temp_dir().join(format!("openguitest-marks-{}.{extension}", std::process::id()));
            std::fs::write(&file, "\u{feff}\u{feff}x").unwrap();
            let read = read_text(&file);
            std::fs::remove_file(file).unwrap();
            read
        };
        assert_eq!(read("js").as_deref(), Ok("x"));
        assert!(["sd", "py", "svb"].iter().all(|e| read(e).is_err_and(|e| e.contains("BOM"))));
    }

    #[test]
    fn values_in_base_64_are_read() {
        // Saved by TestComplete 15.86.
        assert_eq!(decode_base64("Valor  de 'Studio' & .??B64??.:w7E=:.??B64??.").as_deref(), Some("Valor  de 'Studio' & ñ"));
        assert_eq!(decode_base64(".??B64??.:w7HDoQ==:.??B64??. y .??B64??.:4oKs:.??B64??.!").as_deref(), Some("ñá y €!"));
        for whole in ["", "ñ", "B64", ".??B64??.:w7E=", ".??B64??.:w7E:.??B64??.", ".??B64??.:?7E=:.??B64??.", ".??B64??.:/w==:.??B64??."] {
            assert_eq!(decode_base64(whole), None, "{whole}");
        }
    }

    #[test]
    fn escapes_like_testcomplete() {
        assert_eq!(escape("a 'b' <c> & \"d\""), "a &apos;b&apos; &lt;c&gt; &amp; &quot;d&quot;");
        assert_eq!(escape(" a  b "), " a&#32;&#32;b ");
        assert_eq!(escape("a\r\n\tb"), "a&#13;&#10;&#9;b");
    }

    #[test]
    fn a_text_is_retyped_only_where_it_changes() {
        let doc = |text: &str| Doc { path: "a.sd".into(), text: text.into(), saved: text.into(), undo: vec![], redo: vec![], created: false };
        let done = |text: &str, new: &str| {
            let mut d = doc(text);
            let edits = d.retype(new);
            let size = edits.iter().map(|e| e.range.len() + e.text.len()).sum::<usize>();
            d.apply(edits).unwrap();
            assert_eq!(d.plain(), new.trim_start_matches(BOM).replace("\r\n", "\n"));
            (d.text().to_string(), size)
        };
        assert_eq!(done("\u{feff}uno\r\ndos\r\ntres", "uno\ndós\ntres"), ("\u{feff}uno\r\ndós\r\ntres".into(), 3));
        // Given with what the file already has, it is not put again.
        assert_eq!(done("\u{feff}uno\r\ndos\r\ntres", "\u{feff}uno\r\ndós\r\ntres"), ("\u{feff}uno\r\ndós\r\ntres".into(), 3));
        assert_eq!(done("a\r\nb\r\n", "a\n\nb\n").0, "a\r\n\r\nb\r\n");
        assert_eq!(done("a\r\n\r\nb", "a\nb").0, "a\r\nb");
        assert_eq!(done("a\nb\n", "a\nc\nb\n").0, "a\nc\nb\n");
        // Breaks of both kinds stay as they are.
        assert_eq!(done("a\nb\r\nc\nd", "a\nb\nX\nd").0, "a\nb\r\nX\nd");
        assert_eq!(done("", "x\n").0, "x\n");
    }

    #[test]
    fn hexadecimal_texts() {
        assert_eq!(decode_hex("4D000D000A004600").unwrap(), "M\r\nF");
        assert_eq!(encode_hex("M\r\nF"), "4D000D000A004600");
        assert_eq!(decode_hex("4D0"), None);
    }

    /// TestComplete 11 put the path of an item inside of it; before, everything was in another format.
    #[test]
    fn the_files_of_older_versions() {
        let doc = |text: &str| Doc { path: r"C:\p\S.tcScript".into(), text: text.into(), saved: text.into(), undo: vec![], redo: vec![], created: false };
        let list = doc(r#"<Root><children><child name="A" key="{a}"><data path="A.sj" /></child><child name="B" key="{b}" path="B.sj" /></children></Root>"#);
        assert_eq!(crate::suite::list_of(&list).iter().map(|l| l.path.to_str().unwrap().to_string()).collect::<Vec<_>>(), [r"C:\p\A.sj", r"C:\p\B.sj"]);
        let old = "<!DOCTYPE Nodes [\n]>\n<Nodes version=\"1\" />";
        assert!(doc("").check(old).unwrap_err().contains("TestComplete"));
    }

    #[test]
    fn several_edits_can_be_undone_and_redone() {
        let edit = |r: Range<usize>, t: &str| Edit { range: r, text: t.into() };
        let (text, back) = splice("one two three", vec![edit(8..13, "3"), edit(0..3, "first")]);
        assert_eq!(text, "first two 3");
        let (old, again) = splice(&text, back);
        assert_eq!(old, "one two three");
        assert_eq!(splice(&old, again).0, "first two 3");
    }
}
