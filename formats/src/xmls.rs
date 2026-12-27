//! XML documents to compare others with (`.tcXmls`, `XML.X`). Each one has its folder, with the document and how it is compared (`.tcXmlCheckpoint`).

use crate::keyword::{Field, Format};
use crate::xml::{Doc, escape};
use std::path::{Path, PathBuf};

/// What can be left out when comparing, as attributes of the file, in the order of the window of TestComplete.
pub const OPTIONS: [&str; 6] = ["ignoreNodeOrder", "ignoreAttributes", "ignoreNamespaceDeclarations", "ignorePrefixes", "subTreeMode", "extendedLogging"];

/// How a document is compared.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Options {
    pub any_order: bool,
    pub no_attributes: bool,
    pub no_declarations: bool,
    pub no_prefixes: bool,
    /// What is stored only has to be somewhere in the other one.
    pub part: bool,
}

/// The document of a checkpoint, next to its file.
pub fn document(checkpoint: &Path) -> PathBuf {
    checkpoint.with_extension("xml")
}

/// The options of a checkpoint, to change them.
pub fn fields(doc: &Doc) -> Vec<Field> {
    doc.read(|root, offset| {
        let data = root.children().find(|n| n.has_tag_name("nodeData"));
        OPTIONS.iter().map(|o| data.and_then(|d| Field::attribute(d, offset, o, o, Format::Bool)).unwrap_or_else(|| Field::missing(o))).collect()
    })
}

pub fn options(doc: &Doc) -> Options {
    let all = fields(doc);
    let on = |i: usize| all[i].value == "True";
    Options { any_order: on(0), no_attributes: on(1), no_declarations: on(2), no_prefixes: on(3), part: on(4) }
}

/// A new checkpoint, as TestComplete writes it, for a document that comes from a file.
pub fn new_checkpoint(source: &Path) -> String {
    let source = escape(&source.display().to_string());
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{{CEC2489F-ECDE-4F42-9ED4-4EB3223B444D}}\" version=\"15.0\">\r\n\t<nodeData description=\"Loaded from: {source}\" sourceUrl=\"{source}\" documentType=\"2\" hasDocument=\"True\" {} />\r\n</Root>\r\n",
        OPTIONS.map(|o| format!("{o}=\"False\"")).join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::Edit;

    #[test]
    fn a_checkpoint_is_as_testcomplete_writes_it() {
        let mut d = Doc::create(Path::new("X.tcXmlCheckpoint"));
        d.apply(vec![Edit { range: 0..0, text: new_checkpoint(Path::new(r"C:\data\a & b.xml")) }]).unwrap();
        // The line that TestComplete 15.86 left, with another path.
        assert!(d.text().contains(r#"<nodeData description="Loaded from: C:\data\a &amp; b.xml" sourceUrl="C:\data\a &amp; b.xml" documentType="2" hasDocument="True" ignoreNodeOrder="False" ignoreAttributes="False" ignoreNamespaceDeclarations="False" ignorePrefixes="False" subTreeMode="False" extendedLogging="False" />"#), "{}", d.text());
        assert_eq!(options(&d), Options::default());
        let edits = fields(&d)[4].set("True").unwrap();
        d.apply(edits).unwrap();
        assert!(options(&d).part && !options(&d).any_order);
        assert_eq!(document(Path::new(r"C:\x\X\X.tcXmlCheckpoint")), Path::new(r"C:\x\X\X.xml"));
    }
}
