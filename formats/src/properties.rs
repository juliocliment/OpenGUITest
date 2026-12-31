//! Settings of a project (`settings` of a `.mds`) that are worth changing. TestComplete keeps more than a hundred, and nearly
//! all of them are the same in all the projects.

use crate::edit::read;
use crate::keyword::{Field, Format};
use crate::xml::{Doc, Edit};
use roxmltree::Node;

type P<T> = Result<T, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Errors,
    Runtime,
    Unexpected,
    Overlapping,
    /// Of the scenarios of Gherkin.
    Scenarios,
}

/// One of them: how it is called in the file and in TestComplete, and its place in its window.
#[derive(Debug, PartialEq, Eq)]
pub struct Known {
    pub id: &'static str,
    pub name: &'static str,
    pub group: Group,
    /// Another setting, of older versions, that says whether it stops: it always goes with this one.
    also: Option<&'static str>,
}

const fn known(id: &'static str, name: &'static str, group: Group, also: Option<&'static str>) -> Known {
    Known { id, name, group, also }
}

pub const AUTO_WAIT: &str = "Playback_Runtime_AutoWaitTimeout";

pub const EXAMPLES_ARE_TESTS: &str = "Gherkin_ExamplesAreTestCases";
pub const STOP_OUTLINE: &str = "Gherkin_StopScenarioOutlineIfExampleFails";

pub const KNOWN: [Known; 9] = [
    known(AUTO_WAIT, "Auto-wait timeout", Group::Runtime, None),
    known("Playback_Runtime_DelayBetweenEvents", "Delay between events", Group::Runtime, None),
    known("Playback_ErrHandling_OnError", "On error", Group::Errors, Some("Playback_StopOnError")),
    known("Playback_ErrHandling_OnObjectRecognitionError", "On object recognition error", Group::Errors, Some("Playback_StopOnObjectRecognitionError")),
    known("Playback_UnexpectedWndHandling_IgnoreUnexpectedWindow", "Ignore unexpected window", Group::Unexpected, None),
    known("Playback_UnexpectedWndHandling_StopExecution", "Stop execution", Group::Unexpected, None),
    known("Playback_OverlappingWindow_IgnoreOverlappingWindow", "Ignore overlapping window", Group::Overlapping, None),
    known(EXAMPLES_ARE_TESTS, "Treat each example in Scenario Outline as a separate test case", Group::Scenarios, None),
    known(STOP_OUTLINE, "Stop the entire Scenario Outline if any example fails", Group::Scenarios, None),
];

#[derive(Debug, Clone)]
pub struct Property {
    pub known: &'static Known,
    /// A number, `True` or `False`, or the position of one of its `choices`.
    pub field: Field,
}

fn setting<'a, 'b>(root: Node<'a, 'b>, id: &str) -> Option<Node<'a, 'b>> {
    root.children().find(|n| n.has_tag_name("settings"))?.children().find(|n| n.has_tag_name("setting") && n.attribute("name") == Some(id))
}

/// Those that a project has.
pub fn all(doc: &Doc) -> Vec<Property> {
    doc.read(|root, offset| {
        KNOWN.iter().filter_map(|known| {
            let n = setting(root, known.id)?;
            let field = match n.attribute("type")? {
                "1" => Field::attribute(n, offset, "value", known.id, Format::Bool)?,
                "2" => Field::attribute(n, offset, "value", known.id, Format::Int)?,
                "6" => {
                    let rows = n.descendants().filter(|r| r.has_tag_name("row")).enumerate();
                    let mut field = Field::attribute(n, offset, "rowIndex", known.id, Format::Int)?;
                    field.choices = rows.map(|(i, r)| (i.to_string(), r.attribute("val0").unwrap_or("").to_string())).collect();
                    field
                }
                _ => return None,
            };
            Some(Property { known, field })
        }).collect()
    })
}

/// The libraries of .NET that `dotNET` has in a project, by their name or their file: those of its page `CLR Bridge`.
pub fn libraries(doc: &Doc) -> Vec<String> {
    rows(doc, "CLRBridge_SelectedComponents")
}

/// The first value of each row of a setting that is a list.
fn rows(doc: &Doc, id: &str) -> Vec<String> {
    doc.read(|root, _| {
        let rows = setting(root, id).into_iter().flat_map(|n| n.descendants()).filter(|r| r.has_tag_name("row"));
        rows.filter_map(|r| r.attribute("val0")).filter(|v| !v.trim().is_empty()).map(String::from).collect()
    })
}

/// What a project says in its page `Java Bridge`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Java {
    /// The classes that `JavaClasses` has, by their whole name.
    pub classes: Vec<String>,
    /// The folders and the `.jar` files where they are, from the folder of the project or with their whole path.
    pub paths: Vec<String>,
}

pub fn java(doc: &Doc) -> Java {
    Java { classes: rows(doc, "JavaBridge_Classes"), paths: rows(doc, "JavaBridge_ClassPaths") }
}

/// Changes one, and what goes with it.
pub fn set(doc: &Doc, property: &Property, value: &str) -> P<Vec<Edit>> {
    let field = &property.field;
    if field.format == Format::Int && value.trim().parse::<u32>().ok().filter(|n| *n <= i32::MAX as u32).is_none() {
        return Err(t!("it has to be a whole number, 0 or more").into());
    }
    if !field.choices.is_empty() && !field.choices.iter().any(|(i, _)| i == value.trim()) {
        return Err(t!("it is not one of the options").into());
    }
    let mut edits = field.set(value.trim())?;
    if let Some(also) = property.known.also {
        // The first choice of all of them is to go on.
        let stops = if value.trim() == "0" { "False" } else { "True" };
        edits.extend(read(doc, |root, lines| {
            let a = setting(root, also).and_then(|n| n.attribute_node("value")).filter(|a| a.value() != stops);
            Ok(a.map(|a| Edit { range: a.range_value().start + lines.offset..a.range_value().end + lines.offset, text: stops.into() }).into_iter().collect::<Vec<_>>())
        })?);
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Root>
	<settings key="{S}">
		<setting name="Playback_ErrHandling_OnError" type="6" rowIndex="1" colIndex="1">
			<columns>
				<column type="5" enabled="True" />
			</columns>
			<data>
				<row val0="Continue running" val1="0" />
				<row val0="Stop project" val1="1" />
			</data>
		</setting>
		<setting name="Playback_OverlappingWindow_IgnoreOverlappingWindow" type="1" value="True" />
		<setting name="Playback_Runtime_AutoWaitTimeout" type="2" value="5000" />
		<setting name="Playback_StopOnError" type="1" value="True" />
	</settings>
</Root>
"#;

    fn doc() -> Doc {
        let mut d = Doc::create(std::path::Path::new("P.mds"));
        d.apply(vec![Edit { range: 0..0, text: PROJECT.into() }]).unwrap();
        d
    }

    #[test]
    fn the_settings_of_a_project_are_changed() {
        let read = |d: &Doc| all(d).iter().map(|p| (p.known.name, p.field.value.clone())).collect::<Vec<_>>();
        assert_eq!(read(&doc()), [("Auto-wait timeout", "5000".to_string()), ("On error", "1".into()), ("Ignore overlapping window", "True".into())]);
        assert_eq!(all(&doc())[1].field.choices[1], ("1".to_string(), "Stop project".to_string()));
        for (i, value, changes) in [
            (0, "8000", &[("value=\"5000\"", "value=\"8000\"")][..]), (2, "False", &[("IgnoreOverlappingWindow\" type=\"1\" value=\"True\"", "IgnoreOverlappingWindow\" type=\"1\" value=\"False\"")]),
            // Both at the same time, as TestComplete keeps them.
            (1, "0", &[("rowIndex=\"1\"", "rowIndex=\"0\""), ("StopOnError\" type=\"1\" value=\"True\"", "StopOnError\" type=\"1\" value=\"False\"")]),
        ] {
            let mut d = doc();
            let edits = set(&d, &all(&d)[i], value).unwrap();
            d.apply(edits).unwrap();
            assert_eq!(d.text(), changes.iter().fold(PROJECT.to_string(), |t, (a, b)| t.replace(a, b)));
        }
        let d = doc();
        for (i, bad) in [(0, "-1"), (0, "5 s"), (0, ""), (1, "2"), (2, "quizá")] {
            assert!(set(&d, &all(&d)[i], bad).is_err(), "{bad}");
        }
    }

    /// As TestComplete 15.86 keeps them: some by their name and others by their file.
    #[test]
    fn the_libraries_of_net_are_read() {
        let mut d = Doc::create(std::path::Path::new("P.mds"));
        d.apply(vec![Edit { range: 0..0, text: r#"<Root><settings><setting name="CLRBridge_SelectedComponents" type="6" rowIndex="-1" colIndex="1"><columns><column type="5" enabled="True" /><column type="1" enabled="True" /></columns><data><row val0="System, Version=4.0.0.0" val1="True" /><row val0="C:\a\B.dll" val1="False" /></data></setting></settings></Root>"#.into() }]).unwrap();
        assert_eq!(libraries(&d), ["System, Version=4.0.0.0", r"C:\a\B.dll"]);
    }

    #[test]
    fn the_classes_of_java_are_read() {
        let mut d = Doc::create(std::path::Path::new("P.mds"));
        d.apply(vec![Edit { range: 0..0, text: r#"<Root><settings><setting name="JavaBridge_ClassPaths" type="6" rowIndex="0" colIndex="0"><columns><column type="5" enabled="True" /></columns><data><row val0="..\lib\a.jar" /></data></setting><setting name="JavaBridge_Classes" type="6" rowIndex="1" colIndex="0"><columns><column type="5" enabled="True" /></columns><data><row val0="java.io.File" /><row val0="com.acme.Box" /></data></setting></settings></Root>"#.into() }]).unwrap();
        assert_eq!(java(&d), Java { classes: vec!["java.io.File".into(), "com.acme.Box".into()], paths: vec![r"..\lib\a.jar".into()] });
    }
}
