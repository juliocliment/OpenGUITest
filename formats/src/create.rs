//! New projects and suites. A project is made from another one: its settings, its name mapping, its scripts and its
//! programs, without its tests nor its tables. The first one of all is empty, with the form that TestComplete 15 gives to its files.

use crate::edit::{elements, read};
use crate::lists::{relative, take};
use crate::suite::{has_extension, placed, resolve};
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;
use std::path::{Path, PathBuf};

type P<T> = Result<T, String>;

/// A name that a file of Windows can have.
pub fn valid_file_name(name: &str) -> P<&str> {
    let name = name.trim();
    if name.is_empty() || name.ends_with('.') || name.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)) {
        return Err(t!("the name cannot be empty, end in a dot or have \\ / : * ? \" < > |").into());
    }
    Ok(name)
}

fn value(n: Node, name: &str, offset: usize, text: String) -> Option<Edit> {
    let r = n.attribute_node(name)?.range_value();
    Some(Edit { range: r.start + offset..r.end + offset, text })
}

/// A document with a text that is not in the disk.
fn loose(path: &Path, text: String) -> P<Doc> {
    let mut doc = Doc::create(path);
    doc.apply(vec![Edit { range: 0..0, text }])?;
    Ok(doc)
}

/// Lists without what they have, but for the files that `keep` says.
fn without(doc: &Doc, keep: &dyn Fn(&str) -> bool) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let Some(list) = root.children().find(|c| c.has_tag_name("children")) else { return Ok(vec![]) };
        let all: Vec<_> = elements(list).collect();
        let out: Vec<usize> = (0..all.len()).filter(|i| !placed(all[*i]).attribute("path").is_some_and(keep)).collect();
        if out.is_empty() {
            return Ok(vec![]);
        }
        if out.len() == all.len() {
            return take(doc, lines, list, 0..all.len());
        }
        Ok(out.into_iter().map(|i| Edit { range: lines.of(all[i]), text: String::new() }).collect())
    })
}

/// Files of a new project like `from`, in a folder that does not exist yet: the project is the first one. `text` gives what
/// a file has now.
pub fn project(from: &Path, folder: &Path, name: &str, text: &dyn Fn(&Path) -> P<String>, id: &mut dyn FnMut() -> String) -> P<Vec<(PathBuf, String)>> {
    let source = loose(from, text(from)?)?;
    let home = from.parent().unwrap_or(Path::new("")).to_path_buf();
    let target = folder.join(format!("{name}.mds"));
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    // Lists of files inside the project, with the key they have now.
    let mut pending: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    let mut edits = read(&source, |root, lines| {
        let mut edits = Vec::new();
        for n in elements(root).filter(|n| ["testItems", "variables", "settings", "analysis", "issueTracking"].contains(&n.tag_name().name())) {
            edits.extend(value(n, "key", lines.offset, id()));
        }
        let parts = root.children().find(|c| c.has_tag_name("children")).ok_or(t!("it is not a project"))?;
        for n in parts.descendants().filter(|n| n.has_tag_name("child")) {
            let (key, way) = (id(), placed(n).attribute("path").unwrap_or(""));
            let file = resolve(from, way);
            edits.extend(value(n, "key", lines.offset, key.clone()));
            match file.strip_prefix(&home) {
                Ok(inside) => pending.push((file.clone(), folder.join(inside), key)),
                Err(_) => edits.extend(value(placed(n), "path", lines.offset, escape(&relative(&target, &file)))),
            }
        }
        if let Some(list) = root.children().find(|c| c.has_tag_name("testItems")).and_then(|t| t.children().find(|c| c.has_tag_name("children"))) {
            let count = elements(list).count();
            if count > 0 {
                edits.extend(take(&source, lines, list, 0..count)?);
            }
        }
        Ok(edits)
    })?;
    edits.sort_by_key(|e| e.range.start);
    files.push((target.clone(), changed(&source, edits)?));
    while let Some((file, to, key)) = pending.pop() {
        let doc = loose(&file, text(&file).map_err(|e| tf!("the project to start from lacks a file: {e}"; e = e))?);
        // The name mapping, and what is not known, as they are.
        let known = ["tcKDT", "tcTbls", "tcScript", "tcStores", "tcTAs", "tcAX"].iter().any(|e| has_extension(&file, e));
        if !known {
            files.push((to, text(&file)?));
            continue;
        }
        let doc = doc?;
        let mut edits = Vec::new();
        if has_extension(&file, "tcKDT") || has_extension(&file, "tcTbls") {
            edits = without(&doc, &|_| false)?;
        } else if has_extension(&file, "tcTAs") || has_extension(&file, "tcAX") {
            // The keys of what they have are of one project only.
            doc.read(|root, offset| {
                edits.extend(value(root, "key", offset, key));
                for n in root.descendants().filter(|n| n.has_tag_name("child")) {
                    edits.extend(value(n, "key", offset, id()));
                }
            });
        } else {
            let stores = has_extension(&file, "tcStores");
            let keep = |way: &str| !stores || has_extension(Path::new(way), "tcTbls");
            edits.extend(without(&doc, &keep)?);
            doc.read(|root, offset| {
                for n in root.descendants().filter(|n| n.has_tag_name("child")) {
                    let way = placed(n).attribute("path").unwrap_or("");
                    if !keep(way) {
                        continue;
                    }
                    let (used, key) = (resolve(&file, way), id());
                    edits.extend(value(n, "key", offset, key.clone()));
                    if let Some(inside) = used.strip_prefix(&home).ok().filter(|_| stores) {
                        pending.push((used.clone(), folder.join(inside), key));
                        continue;
                    }
                    // The scripts are the same files, seen from another place and with another key.
                    edits.extend(value(placed(n), "path", offset, escape(&relative(&to, &used))));
                }
            });
        }
        files.push((to, changed(&doc, edits)?));
    }
    Ok(files)
}

fn changed(doc: &Doc, edits: Vec<Edit>) -> P<String> {
    let mut copy = loose(&doc.path, doc.text().into())?;
    copy.apply(edits)?;
    Ok(copy.text().into())
}

/// Its files end their lines as those of Windows.
fn windows(text: &str) -> String {
    text.replace('\n', "\r\n")
}

/// Text of an empty map of names.
pub fn map(id: &mut dyn FnMut() -> String) -> String {
    let (nodes, sys) = (id(), id());
    windows(&format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<Root Signature="{{5DCBAC3B-D39C-497C-9BE8-744CBADD37AA}}" NameMappingVersion="7" SaveImages="0">
	<Storages Current="0">
		<Child Name="Default Configuration" />
	</Storages>
	<Nodes Name="NameMapping" Key="{nodes}">
		<Children>
			<Child Name="Sys" Key="{sys}">
				<Properties>
					<Property Name="Name">
						<Value Value="Sys" />
					</Property>
				</Properties>
			</Child>
		</Children>
	</Nodes>
	<LogicalNodes Name="Aliases" Owner="{nodes}" />
</Root>
"#))
}

const APPS: &str = "{90D101C8-80C7-48D4-9055-2E451B9BCD75}";

/// Text of a list of programs without any, with the key that it has in its project.
pub fn programs(key: &str) -> String {
    windows(&format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Root signature=\"{APPS}\" version=\"1400\" key=\"{key}\" typeId=\"{APPS}\">\n\t<config nodeName=\"TestedApps\" />\n\t<testData />\n\t<data />\n\t<children />\n</Root>\n"))
}

/// How a project runs, as TestComplete leaves it at the beginning. The rest of its settings are the usual ones.
const SETTINGS: &str = r#"		<settingsVersion value="15.49" />
		<setting name="Gherkin_ExamplesAreTestCases" type="1" value="False" />
		<setting name="Gherkin_StopScenarioOutlineIfExampleFails" type="1" value="False" />
		<setting name="Playback_ErrHandling_OnError" type="6" rowIndex="0" colIndex="1">
			<columns>
				<column type="5" enabled="True" />
				<column type="2" enabled="True" />
			</columns>
			<data>
				<row val0="Continue running" val1="0" />
				<row val0="Stop project" val1="1" />
				<row val0="Stop current item" val1="2" />
				<row val0="Stop and rerun current item" val1="4" />
			</data>
		</setting>
		<setting name="Playback_ErrHandling_OnObjectRecognitionError" type="6" rowIndex="0" colIndex="1">
			<columns>
				<column type="5" enabled="True" />
				<column type="2" enabled="True" />
			</columns>
			<data>
				<row val0="Continue running" val1="0" />
				<row val0="Stop project" val1="1" />
				<row val0="Stop current item" val1="2" />
			</data>
		</setting>
		<setting name="Playback_OverlappingWindow_IgnoreOverlappingWindow" type="1" value="False" />
		<setting name="Playback_Runtime_AutoWaitTimeout" type="2" value="10000" />
		<setting name="Playback_Runtime_DelayBetweenEvents" type="2" value="100" />
		<setting name="Playback_UnexpectedWndHandling_IgnoreUnexpectedWindow" type="1" value="False" />
		<setting name="Playback_UnexpectedWndHandling_StopExecution" type="1" value="False" />
"#;

/// Files of an empty project in a folder: the project is the first one. It has where to put its tests, its scripts, its map of names, its
/// programs and its tables.
pub fn blank_project(folder: &Path, name: &str, id: &mut dyn FnMut() -> String) -> Vec<(PathBuf, String)> {
    const SCRIPT: &str = "{9252F941-DB23-4FCA-AA50-858B33BB4A19}";
    const TESTS: &str = "{9576DAFD-0ADD-41A8-9897-C72F150AF6BB}";
    const STORES: &str = "{5238AF17-5FE2-48FF-8BCC-9803A975A4F4}";
    let [script, tests, names, apps, stores, items, variables, settings] = std::array::from_fn(|_| id());
    let project = format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<Root signature="{{362A8EE5-675E-43A9-869D-06ECE80B0CB4}}" version="15.0">
	<children>
		<folder name="Advanced" moniker="{{69583268-92F3-49FA-B573-C831F5ABC27B}}">
			<child name="Script" key="{script}" type="Script" typeId="{SCRIPT}" pluginName="Script" path="Script\Script.tcScript" />
		</folder>
		<child name="KeywordTests" key="{tests}" type="Keyword Testing" typeId="{TESTS}" pluginName="Keyword Testing" path="KeywordTests\KeywordTests.tcKDT" />
		<child name="NameMapping" key="{names}" type="Name Mapping" typeId="{{5DCBAC3B-D39C-497C-9BE8-744CBADD37AA}}" pluginName="NameMapping" path="NameMapping.tcNM" />
		<child name="TestedApps" key="{apps}" type="Tested Applications" typeId="{APPS}" pluginName="" path="TestedApps\TestedApps.tcTAs" />
		<child name="Stores" key="{stores}" type="Stores" typeId="{STORES}" pluginName="Stores" path="Stores\Stores.tcStores" />
	</children>
	<config language="{{9E432E59-33EF-4EAA-95C6-63FC35AF69EE}}" />
	<testItems key="{items}" version="14">
		<children />
	</testItems>
	<variables key="{variables}" />
	<settings key="{settings}">
{SETTINGS}	</settings>
</Root>
"#);
    let list = |signature: &str, version: &str| windows(&format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Root signature=\"{signature}\" version=\"{version}\">\n\t<children />\n</Root>\n"));
    vec![
        (folder.join(format!("{name}.mds")), windows(&project)),
        (folder.join(r"KeywordTests\KeywordTests.tcKDT"), list(TESTS, "15.0")),
        (folder.join(r"Script\Script.tcScript"), list(SCRIPT, "11.40")),
        (folder.join("NameMapping.tcNM"), map(id)),
        (folder.join(r"TestedApps\TestedApps.tcTAs"), programs(&apps)),
        (folder.join(r"Stores\Stores.tcStores"), list(STORES, "15.0")),
    ]
}

/// Text of a suite without projects.
pub fn blank_suite(id: &mut dyn FnMut() -> String) -> String {
    let [suite, items, variables, analysis] = std::array::from_fn(|_| id());
    windows(&format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<Root signature="{{24B6FA0B-0143-461A-9758-AEB9E9A9428B}}" version="15.0" key="{suite}">
	<children />
	<testItems key="{items}">
		<children />
	</testItems>
	<variables key="{variables}" />
	<analysis key="{analysis}" />
</Root>
"#))
}

/// Text of a new suite without projects, with the form of another one.
pub fn suite(from: &Path, text: String, id: &mut dyn FnMut() -> String) -> P<String> {
    let doc = loose(from, text)?;
    let mut edits = without(&doc, &|_| false)?;
    edits.extend(read(&doc, |root, lines| {
        let mut edits: Vec<Edit> = value(root, "key", lines.offset, id()).into_iter().collect();
        for n in elements(root) {
            match n.tag_name().name() {
                "testItems" => {
                    edits.extend(value(n, "key", lines.offset, id()));
                    if let Some(list) = n.children().find(|c| c.has_tag_name("children")).filter(|l| elements(*l).next().is_some()) {
                        edits.extend(take(&doc, lines, list, 0..elements(list).count())?);
                    }
                }
                "analysis" => edits.extend(value(n, "key", lines.offset, id())),
                "variables" => {
                    // Those of the other suite are its own.
                    let end = doc.new_line();
                    edits.push(Edit { range: lines.of(n), text: format!("\t<variables key=\"{}\" />{end}", id()) });
                }
                _ => {}
            }
        }
        Ok(edits)
    })?);
    changed(&doc, edits)
}
