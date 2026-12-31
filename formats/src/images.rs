//! `Image Repository`: sets of pictures of controls, to look for them on the screen. `ImageRepository.tcIR` lists the sets, `.tcIRIS`, and each one says its items: the
//! file of each picture, which part of it is the control and how much it may change. As TestComplete 15.86 writes them.

use crate::xml::Doc;
use roxmltree::Node;
use std::path::PathBuf;

/// A picture of a control.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub file: PathBuf,
    /// The part that is the control: from where, and how big.
    pub area: [usize; 4],
    /// How many pixels may be different, and how much each colour of the others.
    pub pixels: i64,
    pub colour: i64,
    /// What it is of, as the size of a screen.
    pub about: String,
}

/// A control, with all the looks that it may have.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub looks: Vec<Look>,
}

fn child<'a, 'b>(n: Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(name))
}

/// The sets of a repository, with their names.
pub fn sets(doc: &Doc) -> Vec<(String, PathBuf)> {
    doc.read(|root, _| {
        child(root, "children").into_iter().flat_map(|c| c.children()).filter_map(|n| n.attribute("path")).map(|p| {
            let file = crate::suite::resolve(&doc.path, p);
            (file.file_stem().unwrap_or_default().to_string_lossy().into_owned(), file)
        }).collect()
    })
}

/// The controls of a set.
pub fn items(doc: &Doc) -> Vec<Item> {
    doc.read(|root, _| {
        let look = |n: Node| {
            let number = |name: &str| n.attribute(name).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0).max(0);
            Some(Look {
                file: crate::suite::resolve(&doc.path, n.attribute("imageFileName")?), area: ["selectionLeft", "selectionTop", "selectionWidth", "selectionHeight"].map(|a| number(a) as usize),
                pixels: number("pixelTolerance"), colour: number("colorTolerance"), about: n.attribute("deviceName").unwrap_or("").into(),
            })
        };
        child(root, "data").into_iter().flat_map(|d| d.children()).filter(|n| n.has_tag_name("item")).filter_map(|n| {
            Some(Item { name: n.attribute("caption")?.into(), looks: n.children().filter(|c| c.has_tag_name("image")).filter_map(look).collect() })
        }).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_is_read_as_testcomplete_writes_it() {
        let home = std::env::temp_dir().join(format!("openguitest-images-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("ImageRepository.tcIR"), "<?xml version=\"1.0\"?><Root><config nodeName=\"ImageRepository\" /><testData /><data /><children><child key=\"{B}\" path=\"Shop.tcIRIS\" /></children></Root>").unwrap();
        std::fs::write(home.join("Shop.tcIRIS"), "<?xml version=\"1.0\"?><Root><config nodeName=\"Shop\" /><testData /><data><item caption=\"Pay\" moniker=\"{0}\" isComposite=\"True\" simpleMode=\"True\" currentImageIndex=\"0\">\
            <image imageFileName=\"Data\\Pay.png\" initialHash=\"F62EE252\" selectionLeft=\"1118\" selectionTop=\"764\" selectionWidth=\"184\" selectionHeight=\"58\" pixelTolerance=\"7000\" colorTolerance=\"50\" deviceName=\"one\" /></item></data></Root>").unwrap();
        let all = sets(&Doc::open(&home.join("ImageRepository.tcIR")).unwrap());
        assert_eq!(all, [("Shop".to_string(), home.join("Shop.tcIRIS"))]);
        let look = Look { file: home.join("Data\\Pay.png"), area: [1118, 764, 184, 58], pixels: 7000, colour: 50, about: "one".into() };
        assert_eq!(items(&Doc::open(&all[0].1).unwrap()), [Item { name: "Pay".into(), looks: vec![look] }]);
        std::fs::remove_dir_all(home).unwrap();
    }
}
