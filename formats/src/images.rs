//! `Image Repository`: sets of pictures of controls, to look for them on the screen. `ImageRepository.tcIR` lists the sets, `.tcIRIS`, and each one says its items: the
//! file of each picture, which part of it is the control and how much it may change. As TestComplete 15.86 writes them.

use crate::edit::{Lines, elements, read};
use crate::lists::{put, relative, take};
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;
use std::path::{Path, PathBuf};

type P<T> = Result<T, String>;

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

fn empty(signature: &str, key: &str, name: &str, list: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{signature}\" version=\"1400\" key=\"{key}\" typeId=\"{signature}\">\r\n\t<config nodeName=\"{}\" />\r\n\t<testData />\r\n\t<data />\r\n{list}</Root>\r\n", escape(name))
}

/// A repository without sets. Its key is that of its place in the project.
pub fn new_repository(key: &str) -> String {
    empty("{E7C36009-4A66-4899-99AE-DEFC5C22C057}", key, "ImageRepository", "\t<children />\r\n")
}

/// A set without controls. Its key is that of its place in the repository.
pub fn new_set(key: &str, name: &str) -> String {
    empty("{302E54A8-7D5B-4593-9563-357C2734256B}", key, name, "")
}

fn sets_in<'a, 'b>(root: Node<'a, 'b>) -> P<Node<'a, 'b>> {
    child(root, "children").ok_or(t!("list of pictures with an unknown form").into())
}

pub fn add_set(repository: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    read(repository, |root, lines| Ok(put(repository, lines, sets_in(root)?, usize::MAX, &format!("<child key=\"{key}\" path=\"{}\" />", escape(&relative(&repository.path, file))))))
}

pub fn remove_set(repository: &Doc, index: usize) -> P<Vec<Edit>> {
    read(repository, |root, lines| take(repository, lines, sets_in(root)?, index..index + 1))
}

fn items_in<'a, 'b>(root: Node<'a, 'b>) -> P<Node<'a, 'b>> {
    child(root, "data").ok_or(t!("list of pictures with an unknown form").into())
}

/// The values of a picture that depend on the part of it that is looked for: those of a new one. How TestComplete works out `initialHash` is not known, and it takes one with zeros.
fn part([x, y, w, h]: [usize; 4]) -> [(&'static str, String); 9] {
    [
        ("initialHash", "00000000".into()), ("selectionLeft", x.to_string()), ("selectionTop", y.to_string()), ("selectionWidth", w.to_string()), ("selectionHeight", h.to_string()),
        ("initialLeft", x.to_string()), ("initialTop", y.to_string()), ("initialWidth", w.to_string()), ("initialHeight", h.to_string()),
    ]
}

/// Whether the control is only a part of its picture.
fn composite(area: [usize; 4], size: (usize, usize)) -> &'static str {
    if area == [0, 0, size.0, size.1] { "False" } else { "True" }
}

fn picture(set: &Doc, file: &Path, area: [usize; 4]) -> String {
    let values: String = part(area).iter().map(|(n, v)| format!(" {n}=\"{v}\"")).collect();
    format!("<image imageFileName=\"{}\"{values} pixelTolerance=\"0\" colorTolerance=\"0\" deviceName=\"\" />", escape(&relative(&set.path, file)))
}

/// Another picture of a control, after those that it has: any of them is it.
pub fn add_look(set: &Doc, index: usize, file: &Path, area: [usize; 4]) -> P<Vec<Edit>> {
    read(set, |root, lines| Ok(put(set, lines, item_at(root, index)?, usize::MAX, &picture(set, file, area))))
}

/// Takes one of the pictures of a control out. The last one goes with it: a control without any is not found.
/// `composite` says whether the first one that stays is only a part of its picture: it is said of all of them.
pub fn remove_look(set: &Doc, index: usize, look: usize, composite: bool) -> P<Vec<Edit>> {
    read(set, |root, lines| {
        let item = item_at(root, index)?;
        if elements(item).count() < 2 {
            return Err(t!("it is its only picture").into());
        }
        let mut out = take(set, lines, item, look..look + 1)?;
        let current = item.attribute("currentImageIndex").and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
        if current > 0 && current >= look {
            out.push(value(lines, item, "currentImageIndex", &(current - 1).to_string())?);
        }
        let said = if composite { "True" } else { "False" };
        if item.attribute("isComposite").is_some_and(|c| c != said) {
            out.push(value(lines, item, "isComposite", said)?);
        }
        Ok(out)
    })
}

/// A control at the end of a set. `file` is its picture, of a size, and the area the part that is looked for.
pub fn add(set: &Doc, name: &str, id: &str, file: &Path, size: (usize, usize), area: [usize; 4]) -> P<Vec<Edit>> {
    let text = format!(
        "<item caption=\"{}\" moniker=\"{id}\" isComposite=\"{}\" simpleMode=\"True\" currentImageIndex=\"0\">\n\t{}\n</item>",
        escape(name), composite(area, size), picture(set, file, area)
    );
    read(set, |root, lines| Ok(put(set, lines, items_in(root)?, usize::MAX, &text)))
}

pub fn remove(set: &Doc, index: usize) -> P<Vec<Edit>> {
    read(set, |root, lines| take(set, lines, items_in(root)?, index..index + 1))
}

fn item_at<'a, 'b>(root: Node<'a, 'b>, index: usize) -> P<Node<'a, 'b>> {
    elements(items_in(root)?).nth(index).ok_or(t!("that item is no longer there").into())
}

fn value(lines: &Lines, n: Node, name: &str, text: &str) -> P<Edit> {
    let r = n.attribute_node(name).ok_or(t!("it has an unknown form"))?.range_value();
    Ok(Edit { range: r.start + lines.offset..r.end + lines.offset, text: escape(text) })
}

pub fn rename(set: &Doc, index: usize, name: &str) -> P<Vec<Edit>> {
    read(set, |root, lines| Ok(vec![value(lines, item_at(root, index)?, "caption", name)?]))
}

fn look_at<'a, 'b>(item: Node<'a, 'b>, index: usize) -> P<Node<'a, 'b>> {
    item.children().filter(|c| c.has_tag_name("image")).nth(index).ok_or(t!("that item is no longer there").into())
}

/// How many pixels of one of its pictures may be different, and how much each colour of the others.
pub fn tolerate(set: &Doc, index: usize, look: usize, pixels: i64, colour: i64) -> P<Vec<Edit>> {
    read(set, |root, lines| {
        let image = look_at(item_at(root, index)?, look)?;
        Ok(vec![value(lines, image, "pixelTolerance", &pixels.to_string())?, value(lines, image, "colorTolerance", &colour.to_string())?])
    })
}

/// Another part of one of its pictures, as if it had just been added with it.
pub fn choose(set: &Doc, index: usize, look: usize, size: (usize, usize), area: [usize; 4]) -> P<Vec<Edit>> {
    read(set, |root, lines| {
        let item = item_at(root, index)?;
        let image = look_at(item, look)?;
        let mut out = vec![];
        // With several pictures, it is said of all of them.
        if look == 0 {
            out.push(value(lines, item, "isComposite", composite(area, size))?);
        }
        for (name, v) in part(area) {
            // Those that are not there are not needed: they are not written by all the versions.
            if name.starts_with("selection") || image.has_attribute(name) {
                out.push(value(lines, image, name, &v)?);
            }
        }
        Ok(out)
    })
}

/// The steps of a test that use a control, with its new name.
pub fn rename_in_test(test: &Doc, set: &str, old: &str, new: &str) -> P<Vec<Edit>> {
    let is = |n: Node, name: &str, wanted: &str| n.attribute(name).is_some_and(|v| v.eq_ignore_ascii_case(wanted));
    read(test, |root, lines| {
        let steps = root.descendants().filter(|n| n.attribute("Type").is_some_and(|t| t.trim_start_matches('{').starts_with("19D49D7D")));
        steps.flat_map(elements).filter(|d| is(*d, "ImageSet", set) && is(*d, "Image", old)).map(|d| value(lines, d, "Image", new)).collect()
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

    fn doc(file: &str, text: &str) -> Doc {
        let mut d = Doc::create(Path::new(file));
        d.apply(vec![Edit { range: 0..0, text: text.into() }]).unwrap();
        d
    }

    /// The text of a repository of TestComplete 15.86, but for `initialHash`.
    #[test]
    fn a_repository_is_made_as_testcomplete_writes_it() {
        let mut all = doc(r"C:\x\ImageRepository\ImageRepository.tcIR", &new_repository("{A}"));
        let edits = add_set(&all, "{B}", Path::new(r"C:\x\ImageRepository\Shop.tcIRIS")).unwrap();
        all.apply(edits).unwrap();
        assert_eq!(all.text(), "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{E7C36009-4A66-4899-99AE-DEFC5C22C057}\" version=\"1400\" key=\"{A}\" typeId=\"{E7C36009-4A66-4899-99AE-DEFC5C22C057}\">\r\n\t<config nodeName=\"ImageRepository\" />\r\n\
            \t<testData />\r\n\t<data />\r\n\t<children>\r\n\t\t<child key=\"{B}\" path=\"Shop.tcIRIS\" />\r\n\t</children>\r\n</Root>\r\n");
        let mut set = doc(r"C:\x\ImageRepository\Shop.tcIRIS", &new_set("{B}", "Shop"));
        let add_one = |set: &mut Doc, name: &str, file: &str, size, area| {
            let edits = add(set, name, "{C}", Path::new(file), size, area).unwrap();
            set.apply(edits).unwrap();
        };
        add_one(&mut set, "Add", r"C:\x\ImageRepository\Data\Add.png", (300, 51), [0, 0, 300, 51]);
        add_one(&mut set, "Pay", r"C:\x\ImageRepository\Data\Pay.png", (1356, 904), [1118, 764, 184, 58]);
        assert_eq!(set.text(), "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{302E54A8-7D5B-4593-9563-357C2734256B}\" version=\"1400\" key=\"{B}\" typeId=\"{302E54A8-7D5B-4593-9563-357C2734256B}\">\r\n\t<config nodeName=\"Shop\" />\r\n\t<testData />\r\n\t<data>\r\n\
            \t\t<item caption=\"Add\" moniker=\"{C}\" isComposite=\"False\" simpleMode=\"True\" currentImageIndex=\"0\">\r\n\t\t\t<image imageFileName=\"Data\\Add.png\" initialHash=\"00000000\" selectionLeft=\"0\" selectionTop=\"0\" selectionWidth=\"300\" selectionHeight=\"51\" initialLeft=\"0\" initialTop=\"0\" \
            initialWidth=\"300\" initialHeight=\"51\" pixelTolerance=\"0\" colorTolerance=\"0\" deviceName=\"\" />\r\n\t\t</item>\r\n\
            \t\t<item caption=\"Pay\" moniker=\"{C}\" isComposite=\"True\" simpleMode=\"True\" currentImageIndex=\"0\">\r\n\t\t\t<image imageFileName=\"Data\\Pay.png\" initialHash=\"00000000\" selectionLeft=\"1118\" selectionTop=\"764\" selectionWidth=\"184\" selectionHeight=\"58\" initialLeft=\"1118\" initialTop=\"764\" \
            initialWidth=\"184\" initialHeight=\"58\" pixelTolerance=\"0\" colorTolerance=\"0\" deviceName=\"\" />\r\n\t\t</item>\r\n\t</data>\r\n</Root>\r\n");
        // Changed, and as it was again: nothing else is touched.
        let was = set.text().to_string();
        for edits in [rename(&set, 1, "Buy"), tolerate(&set, 1, 0, 300, 8), choose(&set, 0, 0, (300, 51), [10, 5, 20, 30])] {
            let edits = edits.unwrap();
            set.apply(edits).unwrap();
        }
        let now = items(&set);
        assert_eq!((now[1].name.as_str(), now[1].looks[0].pixels, now[1].looks[0].colour, now[0].looks[0].area), ("Buy", 300, 8, [10, 5, 20, 30]));
        assert_eq!(set.text().matches("isComposite=\"True\"").count(), 2);
        for edits in [rename(&set, 1, "Pay"), tolerate(&set, 1, 0, 0, 0), choose(&set, 0, 0, (300, 51), [0, 0, 300, 51])] {
            let edits = edits.unwrap();
            set.apply(edits).unwrap();
        }
        assert_eq!(set.text(), was);
        for _ in 0..2 {
            let edits = remove(&set, 0).unwrap();
            set.apply(edits).unwrap();
        }
        assert_eq!(set.text(), new_set("{B}", "Shop"));
        assert!(remove(&set, 0).is_err() && rename(&set, 0, "a").is_err());
        let edits = remove_set(&all, 0).unwrap();
        all.apply(edits).unwrap();
        assert_eq!(all.text(), new_repository("{A}"));
    }

    /// Another picture goes after the ones that there are, and taking it out leaves the file as it was.
    #[test]
    fn a_control_has_several_pictures() {
        let mut set = doc(r"C:\x\ImageRepository\Shop.tcIRIS", &new_set("{B}", "Shop"));
        let edits = add(&set, "Pay", "{C}", Path::new(r"C:\x\ImageRepository\Data\Pay.png"), (30, 20), [0, 0, 30, 20]).unwrap();
        set.apply(edits).unwrap();
        let was = set.text().to_string();
        let edits = add_look(&set, 0, Path::new(r"C:\x\ImageRepository\Data\Pay1.png"), [1, 2, 3, 4]).unwrap();
        set.apply(edits).unwrap();
        let now = items(&set);
        assert!(now.len() == 1 && now[0].looks.len() == 2 && now[0].looks[1].file.ends_with(r"Data\Pay1.png") && now[0].looks[1].area == [1, 2, 3, 4], "{}", set.text());
        assert!(set.text().contains("deviceName=\"\" />\r\n\t\t\t<image imageFileName=\"Data\\Pay1.png\""), "{}", set.text());
        let edits = remove_look(&set, 0, 1, false).unwrap();
        set.apply(edits).unwrap();
        assert_eq!(set.text(), was);
        assert!(remove_look(&set, 0, 0, false).is_err());
        // What is said of all of them follows the first one, and the one that is in use, its place.
        let edits = add_look(&set, 0, Path::new(r"C:\x\ImageRepository\Data\Pay1.png"), [1, 2, 3, 4]).unwrap();
        set.apply(edits).unwrap();
        let mut set = doc(r"C:\x\ImageRepository\Shop.tcIRIS", &set.text().replace("currentImageIndex=\"0\"", "currentImageIndex=\"1\""));
        let edits = remove_look(&set, 0, 0, true).unwrap();
        set.apply(edits).unwrap();
        assert!(set.text().contains("isComposite=\"True\" simpleMode=\"True\" currentImageIndex=\"0\"") && set.text().matches("<image ").count() == 1, "{}", set.text());
    }

    #[test]
    fn steps_follow_the_name() {
        let step = |set: &str, name: &str| format!("<Operation Type=\"{{19D49D7D-E1B4-4986-9252-E04D3D66ABDE}}\"><Data Action=\"Click\" ImageSet=\"{set}\" Image=\"{name}\" /></Operation>");
        let test = format!("<Root><TestData>{}{}</TestData></Root>", step("Shop", "Pay"), step("Other", "Pay"));
        let mut d = doc(r"C:\x\T.tcKDTest", &test);
        let edits = rename_in_test(&d, "shop", "pay", "Buy").unwrap();
        d.apply(edits).unwrap();
        assert_eq!(d.text(), test.replacen("Image=\"Pay\"", "Image=\"Buy\"", 1));
    }
}
