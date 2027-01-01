//! Changes in the lists: tests of a project (`.mds`), its keyword tests (`.tcKDT`) and projects of a suite
//! (`.pjs`). As in `edit.rs`, whole lines move. Here a list is always written, `<children />` when empty.

use crate::edit::{Lines, Steps, child, dedented, elements, indented, read};
use crate::keyword::{Declared, Format};
use crate::suite::Listed;
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

type P<T> = Result<T, String>;

/// Puts lines in a list before the element at `index`, or at the end.
pub(crate) fn put(doc: &Doc, lines: &Lines, list: Node, index: usize, fragment: &str) -> Vec<Edit> {
    let (depth, end) = (lines.depth(list), doc.new_line());
    let text = indented(fragment, depth + 1, end);
    if elements(list).next().is_some() {
        let at = elements(list).nth(index).map_or_else(|| lines.closing(list), |n| lines.of(n).start);
        return vec![Edit { range: at..at, text }];
    }
    // `<children />`, as TestComplete leaves an empty one, or with both tags.
    let own = list.range().start + lines.offset..list.range().end + lines.offset;
    let written = &doc.text()[own.clone()];
    let close = match written.strip_suffix("/>") {
        Some(open) => own.start + open.trim_end().len(),
        None => own.start + written.find('>').unwrap_or(0),
    };
    let closing = indented(&format!("</{}>", list.tag_name().name()), depth, end);
    vec![Edit { range: close..lines.of(list).end, text: format!(">{end}{text}{closing}") }]
}

pub(crate) fn take(doc: &Doc, lines: &Lines, list: Node, range: Range<usize>) -> P<Vec<Edit>> {
    let all: Vec<_> = elements(list).collect();
    let chosen = all.get(range).filter(|c| !c.is_empty()).ok_or(t!("that item is no longer there"))?;
    if chosen.len() == all.len() {
        let whole = lines.of(list);
        let close = lines.text[whole.start..].find('>').map_or(whole.end, |i| whole.start + i);
        return Ok(vec![Edit { range: close..whole.end, text: format!(" />{}", doc.new_line()) }]);
    }
    Ok(vec![Edit { range: lines.of(chosen[0]).start..lines.of(chosen[chosen.len() - 1]).end, text: String::new() }])
}

// ---- tests of a project -------------------------------------------------------------------------

/// List of entries inside a group, or the first one.
fn entries<'a, 'b>(root: Node<'a, 'b>, parent: &[usize]) -> P<Node<'a, 'b>> {
    let mut at = child(root, "testItems").ok_or(t!("it is not a project"))?;
    for i in parent {
        at = child(at, "children").and_then(|c| elements(c).nth(*i)).ok_or(t!("that item is no longer there"))?;
    }
    child(at, "children").ok_or(t!("project without a list of tests").into())
}

/// Entries as text, without indentation.
pub fn copy_items(doc: &Doc, items: &Steps) -> P<String> {
    read(doc, |root, lines| {
        let list = entries(root, &items.parent)?;
        let all: Vec<_> = elements(list).collect();
        let chosen = all.get(items.range.clone()).ok_or(t!("that item is no longer there"))?;
        let text: String = chosen.iter().map(|n| &lines.text[lines.of(*n)]).collect();
        Ok(dedented(&text, chosen.first().map_or(0, |n| lines.depth(*n))))
    })
}

pub fn insert_items(doc: &Doc, parent: &[usize], index: usize, fragment: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| Ok(put(doc, lines, entries(root, parent)?, index, fragment)))
}

pub fn remove_items(doc: &Doc, items: &Steps) -> P<Vec<Edit>> {
    read(doc, |root, lines| take(doc, lines, entries(root, &items.parent)?, items.range.clone()))
}

/// Takes several entries out at once, wherever they are.
pub fn remove_entries(doc: &Doc, paths: &[Vec<usize>]) -> P<Vec<Edit>> {
    // One that is inside of another goes with it.
    let own: Vec<&Vec<usize>> = paths.iter().filter(|p| !paths.iter().any(|q| q.len() < p.len() && p.starts_with(q))).collect();
    read(doc, |root, lines| {
        let mut parents: Vec<&[usize]> = own.iter().filter_map(|p| p.split_last()).map(|(_, parent)| parent).collect();
        parents.sort_unstable();
        parents.dedup();
        let mut out = Vec::new();
        for parent in parents {
            let list = entries(root, parent)?;
            let at: Vec<usize> = own.iter().filter_map(|p| p.split_last()).filter(|(_, q)| *q == parent).map(|(i, _)| *i).collect();
            if at.len() == elements(list).count() {
                out.extend(take(doc, lines, list, 0..at.len())?);
            } else {
                for i in at {
                    out.extend(take(doc, lines, list, i..i + 1)?);
                }
            }
        }
        Ok(out)
    })
}

/// Takes entries to another place of the list. Returns also where they end up.
pub fn move_items(doc: &Doc, items: &Steps, parent: &[usize], index: usize) -> P<(Vec<Edit>, Steps)> {
    if items.contain(parent) {
        return Err(t!("a group cannot be moved inside itself").into());
    }
    if items.parent == parent && (items.range.start..=items.range.end).contains(&index) {
        return Ok((vec![], items.clone()));
    }
    let mut edits = insert_items(doc, parent, index, &copy_items(doc, items)?)?;
    edits.extend(remove_items(doc, items)?);
    Ok((edits, items.after_moving(parent, index)))
}

/// The same entries with other identifiers: two entries cannot share theirs.
pub fn with_new_ids(items: &str, mut id: impl FnMut() -> String) -> String {
    items.lines().map(|l| {
        let at = if l.trim_start().starts_with("<testItem ") { l.find(" key=\"").map(|i| i + " key=\"".len()) } else { None };
        match at.and_then(|a| Some((a, a + l[a..].find('"')?))) {
            Some((from, to)) => format!("{}{}{}", &l[..from], id(), &l[to..]),
            None => l.to_string(),
        }
    }).collect::<Vec<_>>().join("\n")
}

fn entry(name: &str, id: &str, group: bool, moniker: &str, inside: &str) -> String {
    format!(
        "<testItem name=\"{}\" key=\"{id}\" group=\"{}\" parallel=\"False\" enabled=\"True\" testMoniker=\"{moniker}\" count=\"1\" timeout=\"0\" \
         stopOnError=\"3\" stopOnException=\"2\" description=\"\" tmsData=\"\" testCase=\"True\">\n{inside}</testItem>",
        escape(name), if group { "True" } else { "False" },
    )
}

pub fn new_group(name: &str, id: &str) -> String {
    entry(name, id, true, "", "\t<testParameters />\n\t<children />\n")
}

/// What an entry that chooses by tags has: its `testMoniker` and its parameters. As TestComplete, a tag alone is not an expression.
fn tagged(text: &str) -> P<(String, String)> {
    let text = text.trim();
    if text.is_empty() {
        return Err(t!("the tags are missing").into());
    }
    crate::tags::Wanted::read(text)?;
    let alone = text.starts_with('@') && !text.contains(|c: char| c.is_whitespace() || "()".contains(c));
    Ok(if alone { (format!("*|{text}"), "<testParameters />".into()) } else {
        ("*|*".into(), format!("<testParameters>\n\t<param0 name=\"{}\" type=\"1\" localVarName=\"\" value=\"{}\" />\n</testParameters>", crate::tags::EXPRESSION, escape(text)))
    })
}

/// An entry that runs all the tests with some tags. Its name says them.
pub fn new_tagged(id: &str, text: &str) -> P<String> {
    let (moniker, parameters) = tagged(text)?;
    Ok(entry(text.trim(), id, false, &escape(&moniker), &format!("{}\t<environments activeCloud=\"SWT\" />\n\t<children />\n", indented(&parameters, 1, "\n"))))
}

/// Other tags for one of them. If it was called as they were, it is called as the new ones.
pub fn with_tags(doc: &Doc, path: &[usize], text: &str) -> P<Vec<Edit>> {
    let (moniker, parameters) = tagged(text)?;
    read(doc, |root, lines| {
        let gone = || String::from(t!("that item is no longer there"));
        let (last, parent) = path.split_last().ok_or_else(gone)?;
        let n = elements(entries(root, parent)?).nth(*last).ok_or_else(gone)?;
        let value = |a: &str, new: &str| n.attribute_node(a).map(|a| Edit { range: a.range_value().start + lines.offset..a.range_value().end + lines.offset, text: escape(new) });
        let given = child(n, "testParameters");
        let before = crate::tags::of_entry(n.attribute("testMoniker").unwrap_or("")).filter(|t| !t.is_empty()).or_else(|| given.and_then(|g| elements(g).next()).and_then(|p| p.attribute("value")));
        let mut out: Vec<Edit> = value("testMoniker", &moniker).into_iter().collect();
        if before.is_some() && n.attribute("name") == before {
            out.extend(value("name", text.trim()));
        }
        if let Some(g) = given {
            out.push(Edit { range: lines.of(g), text: indented(&parameters, lines.depth(g), doc.new_line()) });
        }
        out.sort_by_key(|e| e.range.start);
        Ok(out)
    })
}

/// An entry that runs a keyword test, with its parameters at their defaults.
/// An entry that runs a feature, or one of its scenarios.
pub fn new_scenario(id: &str, feature: &str, one: Option<&str>) -> String {
    entry(one.unwrap_or(feature), id, false, &escape(&format!("{feature}|{}", one.unwrap_or("*"))), "\t<testParameters />\n\t<environments activeCloud=\"SWT\" />\n\t<children />\n")
}

/// An entry that runs a routine of a script, without parameters.
pub fn new_routine(id: &str, script_key: &str, routine: &str) -> String {
    entry(routine, id, false, &escape(&format!("{script_key}{routine}")), "\t<testParameters />\n\t<environments activeCloud=\"SWT\" />\n\t<children />\n")
}

pub fn new_item(name: &str, id: &str, test_key: &str, declared: &[Declared]) -> String {
    let parameters: String = declared.iter().enumerate().map(|(i, d)| {
        // Decimals go with the comma of Windows in Spain, and the line breaks as they are.
        let (kind, extra, value) = match d.field.format {
            Format::Int => ("0", "", d.field.value.clone()),
            Format::Bool => ("2", "", d.field.value.clone()),
            Format::Float | Format::FloatComma => ("3", "varType=\"5\" ", d.field.value.replace('.', ",")),
            _ => ("1", "", d.field.value.clone()),
        };
        format!("\t\t<param{i} name=\"{}\" type=\"{kind}\" localVarName=\"\" {extra}value=\"{}\" />\n", escape(&d.field.name), escape(&value))
    }).collect();
    let parameters = if parameters.is_empty() { "\t<testParameters />\n".into() } else { format!("\t<testParameters>\n{parameters}\t</testParameters>\n") };
    entry(name, id, false, &format!("KDT\\{test_key}"), &format!("{parameters}\t<environments activeCloud=\"SWT\" />\n\t<children />\n"))
}

// ---- keyword tests of a project, and projects of a suite ----------------------------------------

/// Way from a file to another one, with the bars of Windows.
pub fn relative(from: &Path, to: &Path) -> String {
    let parts = |p: &Path| p.components().filter(|c| *c != Component::CurDir).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>();
    let (from, to) = (parts(from.parent().unwrap_or(Path::new(""))), parts(to));
    let same = from.iter().zip(&to).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
    if same == 0 {
        return to.iter().collect::<PathBuf>().display().to_string();
    }
    from[same..].iter().map(|_| "..").chain(to[same..].iter().map(String::as_str)).collect::<Vec<_>>().join("\\")
}

/// Adds a file to those that a list knows: a keyword test, a script, a table or a project.
pub fn add_file(list: &Doc, name: &str, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_files(list, &[Listed { name: name.into(), key: key.into(), path: file.into(), folder: vec![] }])
}

pub fn add_files(list: &Doc, files: &[Listed]) -> P<Vec<Edit>> {
    read(list, |root, lines| {
        let children = child(root, "children").ok_or(t!("list with an unknown form"))?;
        let new = files.iter().map(|f| format!("<child name=\"{}\" key=\"{}\" path=\"{}\" />", escape(&f.name), f.key, escape(&relative(&list.path, &f.path))));
        Ok(put(list, lines, children, usize::MAX, &new.collect::<Vec<_>>().join("\n")))
    })
}

const STORES: &str = "{5238AF17-5FE2-48FF-8BCC-9803A975A4F4}";
const TABLES: &str = "{70FC6ED0-A122-4A26-9B64-EDDBB2F11A49}";
const FILES: &str = "{AA2F3067-5C9B-4CCF-89D4-1F93CE1C510F}";
const XMLS: &str = "{CCCFA5F5-AB3B-408F-95C9-61DE90C5FAD5}";
const TESTS: &str = "{9576DAFD-0ADD-41A8-9897-C72F150AF6BB}";
const SCRIPT: &str = "{9252F941-DB23-4FCA-AA50-858B33BB4A19}";
const DATABASES: &str = "{C3BE8E0F-FB1F-487B-9AE3-BCFEB91CBEFF}";
const OBJECTS: &str = "{30501691-969F-4007-923F-BA4459E51E6A}";
const REGIONS: &str = "{DA6D7EF7-5B05-4735-AAF0-A85E47D47989}";

/// A part of a project, or of its `Stores`: with its type, as all the real ones.
fn add_part(list: &Doc, name: &str, (kind, type_id, plugin): (&str, &str, &str), key: &str, file: &Path) -> P<Vec<Edit>> {
    read(list, |root, lines| {
        let children = child(root, "children").ok_or(t!("list with an unknown form"))?;
        let way = escape(&relative(&list.path, file));
        Ok(put(list, lines, children, usize::MAX, &format!("<child name=\"{}\" key=\"{key}\" type=\"{kind}\" typeId=\"{type_id}\" pluginName=\"{plugin}\" path=\"{way}\" />", escape(name))))
    })
}

fn empty_list(signature: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{signature}\" version=\"15.0\">\r\n\t<children />\r\n</Root>\r\n")
}

/// Puts `Stores` in a project that does not have it.
pub fn add_stores(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(project, "Stores", ("Stores", STORES, "Stores"), key, file)
}

/// Puts `TestedApps` in a project that does not have it.
pub fn add_apps(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(project, "TestedApps", ("Tested Applications", "{90D101C8-80C7-48D4-9055-2E451B9BCD75}", ""), key, file)
}

/// Puts `Events` in a project that does not have it.
pub fn add_events(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(project, "Events", ("Events", "{E7ABA87F-E873-4452-9921-6F4BAAEB2BCC}", ""), key, file)
}

/// Puts `Scenarios` in a project that does not have it.
pub fn add_scenarios(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(project, "Scenarios", ("Scenarios", "{146B1623-3D4E-46FF-A0E5-CC234C212913}", "Gherkin / BDD"), key, file)
}

/// Puts the image repository in a project that does not have it.
pub fn add_images(project: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(project, "ImageRepository", ("Image Repository", "{E7C36009-4A66-4899-99AE-DEFC5C22C057}", ""), key, file)
}

/// Puts a map of names in a project that does not have it.
pub fn add_map(project: &Doc, key: &str, name: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(project, name, ("Name Mapping", "{5DCBAC3B-D39C-497C-9BE8-744CBADD37AA}", "NameMapping"), key, file)
}

/// Puts the list of keyword tests, or that of scripts, in a project that does not have it.
pub fn add_tests_or_scripts(project: &Doc, tests: bool, key: &str, file: &Path) -> P<Vec<Edit>> {
    if tests { add_part(project, "KeywordTests", ("Keyword Testing", TESTS, "Keyword Testing"), key, file) } else { add_part(project, "Script", ("Script", SCRIPT, "Script"), key, file) }
}

/// A new one, with nothing yet.
pub fn new_tests_or_scripts(tests: bool) -> String {
    if tests { empty_list(TESTS) } else { empty_list(SCRIPT).replace("version=\"15.0\"", "version=\"11.40\"") }
}

/// Puts the list of tables in a `Stores` that does not have it.
pub fn add_tables(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(stores, "Tables", ("Tables", TABLES, "Stores"), key, file)
}

/// Puts the list of pictures in a `Stores` that does not have it.
pub fn add_regions(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(stores, "Regions", ("Regions", REGIONS, "Stores"), key, file)
}

/// Puts the list of files in a `Stores` that does not have it.
pub fn add_files_list(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(stores, "Files", ("Files", FILES, "Stores"), key, file)
}

/// A new list of files, with nothing yet.
pub fn new_files_list() -> String {
    empty_list(FILES)
}

/// Puts the list of XML documents in a `Stores` that does not have it.
pub fn add_xmls_list(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(stores, "XML", ("XML", XMLS, "Stores"), key, file)
}

/// The same, of the rows of databases.
pub fn add_databases_list(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(stores, "DBTables", ("DB tables", DATABASES, "Stores"), key, file)
}

pub fn new_databases_list() -> String {
    empty_list(DATABASES)
}

/// Puts the list of objects in a `Stores` that does not have it.
pub fn add_objects_list(stores: &Doc, key: &str, file: &Path) -> P<Vec<Edit>> {
    add_part(stores, "Objects", ("Objects", OBJECTS, "Stores"), key, file)
}

/// A new list of objects, with nothing yet.
pub fn new_objects_list() -> String {
    empty_list(OBJECTS)
}

/// A new list of XML documents, with nothing yet.
pub fn new_xmls_list() -> String {
    empty_list(XMLS)
}

/// A new list of pictures, with nothing yet.
pub fn new_regions() -> String {
    empty_list(REGIONS)
}

/// A new `Stores`, with nothing yet.
pub fn new_stores() -> String {
    empty_list(STORES)
}

/// A new list of tables, with nothing yet.
pub fn new_tables() -> String {
    empty_list(TABLES)
}

/// Takes a file out of a list by its key. The file itself stays.
pub fn remove_file(list: &Doc, key: &str) -> P<Vec<Edit>> {
    read(list, |root, lines| {
        let children = child(root, "children").ok_or(t!("list with an unknown form"))?;
        let found = children.descendants().find(|n| n.has_tag_name("child") && n.attribute("key").is_some_and(|k| k.eq_ignore_ascii_case(key))).ok_or(t!("that item is no longer there"))?;
        // It may be inside a folder of the list.
        let holder = found.parent().filter(Node::is_element).ok_or(t!("that item is no longer there"))?;
        let index = elements(holder).position(|n| n == found).unwrap_or(0);
        take(list, lines, holder, index..index + 1)
    })
}

/// Projects of a suite in the order in which they run.
fn order<'a, 'b>(root: Node<'a, 'b>) -> P<Node<'a, 'b>> {
    child(root, "testItems").and_then(|t| child(t, "children")).ok_or(t!("suite with an unknown form").into())
}

pub fn move_project(suite: &Doc, from: usize, to: usize) -> P<Vec<Edit>> {
    read(suite, |root, lines| {
        let list = order(root)?;
        if (from..=from + 1).contains(&to) {
            return Ok(vec![]);
        }
        let n = elements(list).nth(from).ok_or(t!("that project is no longer there"))?;
        let text = dedented(&lines.text[lines.of(n)], lines.depth(n));
        let mut edits = put(suite, lines, list, to, &text);
        edits.push(Edit { range: lines.of(n), text: String::new() });
        Ok(edits)
    })
}

pub fn add_project(suite: &Doc, name: &str, key: &str, file: &Path) -> P<Vec<Edit>> {
    let mut edits = add_file(suite, name, key, file)?;
    edits.extend(read(suite, |root, lines| {
        let line = format!("<testItem key=\"{key}\" enabled=\"True\" timeout=\"0\" stopOnError=\"True\" description=\"\" />");
        Ok(put(suite, lines, order(root)?, usize::MAX, &line))
    })?);
    Ok(edits)
}

pub fn remove_project(suite: &Doc, index: usize) -> P<Vec<Edit>> {
    let (key, mut edits) = read(suite, |root, lines| {
        let list = order(root)?;
        let key = elements(list).nth(index).and_then(|n| n.attribute("key")).ok_or(t!("that project is no longer there"))?;
        Ok((key.to_string(), take(suite, lines, list, index..index + 1)?))
    })?;
    edits.extend(remove_file(suite, &key)?);
    Ok(edits)
}

/// Text of a keyword test without steps, as TestComplete writes one.
pub fn new_test(mut id: impl FnMut() -> String) -> String {
    let lines = [
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string(),
        "<Root signature=\"{B9D9273E-7266-43E0-BF02-97F168593604}\" version=\"15.0\">".into(),
        format!("\t<TestData Description=\"\" Key=\"{}\" Type=\"{{79147B28-EE20-4294-B773-1D3787FBF37B}}\">", id()),
        "\t\t<Data>".into(), "\t\t\t<Extenders>".into(), "\t\t\t\t<NodeBitmaps />".into(), "\t\t\t</Extenders>".into(), "\t\t</Data>".into(),
        "\t</TestData>".into(),
        format!("\t<Parameters Key=\"{}\" />", id()),
        "</Root>".into(),
    ];
    lines.iter().map(|l| format!("{l}\r\n")).collect()
}

/// Text of a copy of a keyword test: with its own identifiers, and naming itself by its new name.
pub fn copy_test(original: &Doc, old: &str, new: &str, mut id: impl FnMut() -> String) -> P<String> {
    let mut edits = read(original, |root, lines| {
        let own = [child(root, "TestData"), child(root, "Variables"), child(root, "Parameters")];
        Ok(own.iter().flatten().filter_map(|n| n.attribute_node("Key")).map(|a| {
            let r = a.range_value();
            Edit { range: r.start + lines.offset..r.end + lines.offset, text: id() }
        }).collect::<Vec<_>>())
    })?;
    // `KeywordTests.Old.Variables.X` is how a test names its own variables.
    let (text, mark) = (original.text(), format!("keywordtests.{}.", old.to_ascii_lowercase()));
    let lower = text.to_ascii_lowercase();
    edits.extend(lower.match_indices(&mark).map(|(i, m)| Edit { range: i + "keywordtests.".len()..i + m.len() - 1, text: new.into() }));
    edits.sort_by_key(|e| std::cmp::Reverse(e.range.start));
    let mut out = text.to_string();
    edits.into_iter().for_each(|e| out.replace_range(e.range, &e.text));
    Ok(out)
}

/// A test is called by its name from scripts: only letters without accents, digits and `_`.
pub fn valid_test_name(name: &str) -> P<&str> {
    valid_name("test", name)
}

/// The same for a script or a table: `what` is how it is called.
pub fn valid_name<'a>(what: &str, name: &'a str) -> P<&'a str> {
    let name = name.trim();
    let start = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    if !start || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(tf!("the name of the {what} can only have letters without accents, numbers and _, and cannot begin with a number"; what = what));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty list can be written in several ways, and with something in it all of them are the same.
    #[test]
    fn the_first_one_of_a_list_is_added() {
        for empty in ["<children />", "<children/>", "<children></children>", "<children>\r\n\t</children>"] {
            let mut d = Doc::create(Path::new("L.tcXmls"));
            d.apply(vec![Edit { range: 0..0, text: format!("<Root>\r\n\t{empty}\r\n</Root>\r\n") }]).unwrap();
            let edits = crate::regions::add(&d, "A", "A.x", "{1}").unwrap();
            d.apply(edits).unwrap();
            assert_eq!(d.text(), "<Root>\r\n\t<children>\r\n\t\t<child name=\"A\" key=\"{1}\" path=\"A.x\" />\r\n\t</children>\r\n</Root>\r\n", "{empty}");
        }
    }

    #[test]
    fn ways_between_files() {
        let r = |a: &str, b: &str| relative(Path::new(a), Path::new(b));
        assert_eq!(r(r"C:\s\P\KeywordTests\K.tcKDT", r"C:\s\KeywordTestCases\Customers\T.tcKDTest"), r"..\..\KeywordTestCases\Customers\T.tcKDTest");
        assert_eq!(r(r"C:\s\P\K\K.tcKDT", r"c:\S\p\k\T.tcKDTest"), "T.tcKDTest");
        assert_eq!(r(r"C:\s\K.tcKDT", r"D:\T.tcKDTest"), r"D:\T.tcKDTest");
    }

    #[test]
    fn copied_entries_have_their_own_ids() {
        let mut n = 0;
        let out = with_new_ids("<testItem name=\"a\" key=\"{1}\">\n\t<param0 name=\"key\" key=\"{9}\" />\n\t<testItem name=\"b\" key=\"{2}\" />\n</testItem>", || { n += 1; format!("n{n}") });
        assert_eq!(out, "<testItem name=\"a\" key=\"n1\">\n\t<param0 name=\"key\" key=\"{9}\" />\n\t<testItem name=\"b\" key=\"n2\" />\n</testItem>");
    }

    /// As TestComplete 15.86 writes an entry that chooses by tags, with one of them and with an expression; and the other tags that it may have later.
    #[test]
    fn an_entry_chooses_by_tags() {
        let mut d = Doc::create(Path::new("P.mds"));
        d.apply(vec![Edit { range: 0..0, text: "<Root>\r\n\t<testItems>\r\n\t\t<children />\r\n\t</testItems>\r\n</Root>\r\n".into() }]).unwrap();
        for (i, text) in ["@fast", "@fast and not @\"b\""].iter().enumerate().take(1).chain([(1, &"@fast and not @web")]) {
            let edits = insert_items(&d, &[], i, &new_tagged(&format!("{{{i}}}"), text).unwrap()).unwrap();
            d.apply(edits).unwrap();
        }
        let said = |d: &Doc| crate::suite::items(d).iter().map(|i| (i.name.clone(), i.moniker.clone(), i.tags().unwrap().to_string(), i.parameters.len())).collect::<Vec<_>>();
        let of = |n: &str, m: &str, p| (n.to_string(), m.to_string(), n.to_string(), p);
        assert_eq!(said(&d), [of("@fast", "*|@fast", 0), of("@fast and not @web", "*|*", 1)]);
        assert!(d.text().contains("\t\t\t\t\t<param0 name=\"Expression\" type=\"1\" localVarName=\"\" value=\"@fast and not @web\" />\r\n"), "{}", d.text());
        for (i, text) in [(0, "@a or @b"), (1, "@c")] {
            let edits = with_tags(&d, &[i], text).unwrap();
            d.apply(edits).unwrap();
        }
        assert_eq!(said(&d), [of("@a or @b", "*|*", 1), of("@c", "*|@c", 0)]);
        assert!(new_tagged("{1}", " ").is_err() && new_tagged("{1}", "@a and").is_err() && with_tags(&d, &[5], "@a").is_err());
    }
}
