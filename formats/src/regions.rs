//! What is kept to compare with: pictures of the screen (`.tcRegions`, `Regions.X`), files (`.tcFiles`, `Files.X`) and objects (`.tcObjects`, `Objects.X`). Each one is
//! a file next to the list, and the three lists are written in the same way.

use crate::edit::{child, elements, read};
use crate::keyword::{Field, Format};
use crate::lists::{put, take};
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;

type P<T> = Result<T, String>;

/// Positions of the values of a picture.
pub const NAME: usize = 0;
/// TestComplete takes the picture again, instead of comparing it.
pub const UPDATE: usize = 1;

pub(crate) fn fields(n: Node, offset: usize) -> Option<Vec<Field>> {
    let data = child(n, "data")?;
    let mut name = Field::attribute(n, offset, "name", "name", Format::Text)?;
    name.copied(data, offset, "caption", "%");
    Some(vec![name, Field::attribute(data, offset, "Update", "Update", Format::Bool).unwrap_or_else(|| Field::missing("Update"))])
}

fn list<'a, 'b>(root: Node<'a, 'b>) -> P<Node<'a, 'b>> {
    child(root, "children").ok_or(t!("list of pictures with an unknown form").into())
}

/// What there is in a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    Picture,
    File,
    /// An XML document, see `xmls`.
    Xml,
    /// The rows of a database, see `dbtable`.
    Db,
    /// A control with its properties, see `objects`.
    Object,
}

impl Stored {
    pub fn of_list(list: &std::path::Path) -> Stored {
        if crate::suite::has_extension(list, "tcFiles") { Stored::File } else if crate::suite::has_extension(list, "tcXmls") { Stored::Xml } else if crate::suite::has_extension(list, "tcDB") { Stored::Db } else if crate::suite::has_extension(list, "tcObjects") { Stored::Object } else { Stored::Picture }
    }

    /// Name of its list, and of its folder.
    pub fn list(self) -> &'static str {
        match self { Stored::Picture => "Regions", Stored::File => "Files", Stored::Xml => "XML", Stored::Db => "DBTables", Stored::Object => "Objects" }
    }

    pub fn extension(self) -> &'static str {
        match self { Stored::Picture => "tcRegions", Stored::File => "tcFiles", Stored::Xml => "tcXmls", Stored::Db => "tcDB", Stored::Object => "tcObjects" }
    }

    /// How the steps that compare with one begin. An object is only compared from code.
    fn steps(self) -> &'static [&'static str] {
        match self { Stored::Picture => &["5006C6DA"], Stored::File => &["BC54211C", "75CEBD0F", "05071558"], Stored::Xml => &["FDA9DF5F"], Stored::Db => &["AE794690"], Stored::Object => &[] }
    }

    fn signature(self) -> &'static str {
        match self { Stored::Picture => "{1FD256C1-604C-48A1-9990-9A9329139EC4}", Stored::File => "{FC92F8D9-8A57-4D74-B8B4-479AA50BF647}", Stored::Object => "{5EFCFFBB-0DF6-45A2-ADB2-4FD0BF2A280B}", Stored::Xml | Stored::Db => "" }
    }
}

/// One at the end of the list, as TestComplete writes it. `file` is seen from the folder of the list.
pub fn add(doc: &Doc, name: &str, file: &str, id: &str) -> P<Vec<Edit>> {
    let signature = Stored::of_list(&doc.path).signature();
    let (name, file) = (escape(name), escape(file));
    if matches!(Stored::of_list(&doc.path), Stored::Xml | Stored::Db) {
        return read(doc, |root, lines| Ok(put(doc, lines, list(root)?, usize::MAX, &format!("<child name=\"{name}\" key=\"{id}\" path=\"{file}\" />"))));
    }
    let text = format!(
        "<child name=\"{name}\" key=\"{id}\">\n\t<data signature=\"{signature}\" version=\"15.0\" caption=\"{name}\" ID=\"{id}\" FileName=\"{file}\" Update=\"False\" />\n</child>"
    );
    read(doc, |root, lines| Ok(put(doc, lines, list(root)?, usize::MAX, &text)))
}

/// Another key for one of the list, as when TestComplete stores an object over one that was there.
pub fn rekey(doc: &Doc, index: usize, id: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let n = elements(list(root)?).nth(index).ok_or(t!("that item is no longer there"))?;
        let both = [n.attribute_node("key"), child(n, "data").and_then(|d| d.attribute_node("ID"))];
        Ok(both.into_iter().flatten().map(|a| Edit { range: a.range_value().start + lines.offset..a.range_value().end + lines.offset, text: escape(id) }).collect())
    })
}

pub fn remove(doc: &Doc, index: usize) -> P<Vec<Edit>> {
    read(doc, |root, lines| take(doc, lines, list(root)?, index..index + 1))
}

/// The steps of a test that compare with one, with its new name.
pub fn rename_in_test(what: Stored, test: &Doc, old: &str, new: &str) -> P<Vec<Edit>> {
    read(test, |root, lines| {
        let steps = root.descendants().filter(|n| n.attribute("Type").is_some_and(|t| what.steps().iter().any(|s| t.trim_start_matches('{').starts_with(s))));
        let named = steps.flat_map(elements).filter_map(|d| d.attribute_node("Checkpoint")).filter(|a| a.value().eq_ignore_ascii_case(old));
        Ok(named.map(|a| Edit { range: a.range_value().start + lines.offset..a.range_value().end + lines.offset, text: escape(new) }).collect())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suite::{ExtraKind, extra_entries};
    use std::path::Path;

    const ONE: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root>\r\n\t<children>\r\n\t\t<child name=\"A\" key=\"{1}\">\r\n\t\t\t<data signature=\"{1FD256C1-604C-48A1-9990-9A9329139EC4}\" version=\"15.0\" caption=\"A\" ID=\"{1}\" FileName=\"Regions\\A.png\" Update=\"False\" />\r\n\t\t</child>\r\n\t</children>\r\n</Root>\r\n";

    fn doc(text: &str) -> Doc {
        let mut d = Doc::create(Path::new(r"C:\x\Regions.tcRegions"));
        d.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap();
        d
    }

    #[test]
    fn pictures_are_added_named_and_taken_out() {
        let mut d = doc(ONE);
        let edits = add(&d, "B", r"Regions\B.png", "{2}").unwrap();
        d.apply(edits).unwrap();
        // As TestComplete had written the first one.
        assert_eq!(d.text().matches("Regions\\").count(), 2);
        let first = ONE.split_once("\t\t<child").unwrap().1.split_once("\t</children>").unwrap().0;
        assert!(d.text().contains(&first.replace("\"A\"", "\"B\"").replace("A.png", "B.png").replace("{1}", "{2}")), "{}", d.text());
        let all = extra_entries(ExtraKind::Regions, &d);
        assert_eq!((all[1].name.as_str(), all[1].file.as_deref()), ("B", Some(Path::new(r"C:\x\Regions\B.png"))));
        let edits = all[1].fields[NAME].set("C").unwrap().into_iter().chain(all[0].fields[UPDATE].set("True").unwrap()).collect();
        d.apply(edits).unwrap();
        assert!(d.text().contains("<child name=\"C\"") && d.text().contains("caption=\"C\"") && d.text().contains("A.png\" Update=\"True\""));
        let edits = remove(&d, 1).unwrap();
        d.apply(edits).unwrap();
        assert_eq!(d.text(), ONE.replace("False", "True"));
        let edits = remove(&d, 0).unwrap();
        d.apply(edits).unwrap();
        assert!(extra_entries(ExtraKind::Regions, &d).is_empty() && remove(&d, 0).is_err());
    }

    #[test]
    fn steps_follow_the_name() {
        let test = "<Root><TestData><Operation Type=\"{5006C6DA-7702-45C5-B4BB-DCBD0DC7B03E}\"><Data Checkpoint=\"a\" /></Operation><Operation Type=\"{BC54211C-0}\"><Data Checkpoint=\"a\" /></Operation></TestData></Root>";
        let mut d = doc(test);
        let edits = rename_in_test(Stored::Picture, &d, "A", "B").unwrap();
        d.apply(edits).unwrap();
        assert_eq!(d.text(), test.replacen("\"a\"", "\"B\"", 1));
    }
}
