//! Events of a project (`.tcAX`): what happens while it runs, and the test or the routine that answers it.

use crate::edit::{child, elements, read};
use crate::lists::{put, take};
use crate::xml::{Doc, Edit, escape};
use roxmltree::Node;

type P<T> = Result<T, String>;

const GENERAL: &str = "{4C03E9F2-BB22-4E21-B2E7-E51B754FCBBA}";
const ENGINE: &str = "{F5856842-4323-49FD-B806-36E22179EF8A}";

/// An event of TestComplete, as its type library says it.
pub struct Known {
    pub name: &'static str,
    /// What its handler receives, after `Sender`.
    pub parameters: &'static str,
    pub about: &'static str,
    source: &'static str,
    id: u32,
    /// Whether the runner tells it.
    pub told: bool,
}

const fn known(name: &'static str, parameters: &'static str, source: &'static str, id: u32, told: bool, about: &'static str) -> Known {
    Known { name, parameters, about, source, id: 1_610_743_808 + id, told }
}

pub const EVENTS: [Known; 18] = [
    known("OnStartTest", "", ENGINE, 0, true, "Occurs when TestComplete starts running a test (whether it is run from the UI or command line, or as a project test item)."),
    known("OnStopTest", "", ENGINE, 1, true, "Occurs when TestComplete stops running a test or when the execution of a test item is over."),
    known("OnStartTestCase", "StartTestCaseParams", ENGINE, 2, true, "Occurs when TestComplete starts running a test case."),
    known("OnStopTestCase", "StopTestCaseParams", ENGINE, 3, true, "Occurs when TestComplete stops running a test case or when the execution of a test case is over."),
    known("OnLogMessage", "LogParams", GENERAL, 1, true, "Occurs when an informative message is posted to the test log."),
    known("OnLogEvent", "LogParams", GENERAL, 4, true, "Occurs when an event notification is posted to the test log."),
    known("OnLogWarning", "LogParams", GENERAL, 2, true, "Occurs when a warning message is posted to the test log."),
    known("OnLogError", "LogParams", GENERAL, 3, true, "Occurs when an error message is posted to the test log."),
    known("OnLogCheckpoint", "LogParams", GENERAL, 13, true, "Occurs when a checkpoint is posted to the test log."),
    known("OnLogPicture", "LogParams; LogFileParams", GENERAL, 5, true, "Occurs when an image is posted to the test log."),
    known("OnLogFile", "LogParams; LogFileParams", GENERAL, 6, true, "Occurs when a file is posted to the test log."),
    known("OnLogLink", "LogParams; LogLink", GENERAL, 7, true, "Occurs when a reference to a file is posted to the test log."),
    known("OnLogCreateNode", "LogParams", GENERAL, 8, true, "Occurs when a parent node is created in the test log."),
    known("OnLogCloseNode", "LogParams", GENERAL, 9, true, "Occurs when the currently active parent node is closed in the test log."),
    known("OnUnexpectedWindow", "Window; LogParams", GENERAL, 10, true, "Occurs when an unexpected window appears."),
    known("OnOverlappingWindow", "Window; OverlappingWindow; LogParams", GENERAL, 11, true, "Occurs when an overlapping window appears."),
    known("OnTimeout", "Params", GENERAL, 12, true, "Occurs when a timeout expires in a project or in a project suite."),
    known("OnValidate", "Obj; VParams", GENERAL, 0, true, "Occurs when an object's Validate method is called."),
];

pub fn find(name: &str) -> Option<&'static Known> {
    EVENTS.iter().find(|e| e.name.eq_ignore_ascii_case(name))
}

/// What answers an event.
#[derive(Debug, Clone, PartialEq)]
pub struct Handler {
    pub event: String,
    /// Name of the test, or of the routine.
    pub name: String,
    /// `KDT\{key}` or `{key}Routine`, as the entries of a plan.
    pub moniker: String,
}

/// A group of events: each one has a name, that its handlers receive in `Sender`.
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    pub name: String,
    pub events: Vec<String>,
    pub handlers: Vec<Handler>,
}

fn controls<'a, 'b>(root: Node<'a, 'b>) -> impl Iterator<Item = Node<'a, 'b>> {
    child(root, "children").into_iter().flat_map(|c| c.children()).filter(|c| c.has_tag_name("child")).filter_map(|c| child(c, "config"))
}

pub fn of(doc: &Doc) -> Vec<Control> {
    doc.read(|root, _| controls(root).map(|c| {
        let get = |n: Node, a: &str| n.attribute(a).unwrap_or("").to_string();
        Control {
            name: get(c, "nodeName"),
            events: c.children().filter(|e| e.has_tag_name("eventInfo")).map(|e| get(e, "infoEventName")).collect(),
            handlers: c.children().filter(|e| e.has_tag_name("handlerInfo")).map(|e| Handler { event: get(e, "handlerEventName"), name: get(e, "handlerName"), moniker: get(e, "handlerMoniker") }).collect(),
        }
    }).collect())
}

/// Each event once, though several controls have it.
pub fn names(controls: &[Control]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in controls.iter().flat_map(|c| c.events.iter().chain(c.handlers.iter().map(|h| &h.event))) {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(n)) {
            out.push(n.clone());
        }
    }
    out
}

/// Name of the control where an event would be answered: the one that has it, or the first one.
pub fn control_of(doc: &Doc, event: &str) -> String {
    let all = of(doc);
    all.iter().find(|c| c.events.iter().any(|e| e.eq_ignore_ascii_case(event))).or(all.first()).map_or(FIRST.into(), |c| c.name.clone())
}

fn info(what: &Known) -> String {
    format!(
        "<eventInfo infoTLBVer=\"version.dll\" infoGUID=\"{}\" infoID=\"{}\" infoControlName=\"{}\" infoEventName=\"{}\" infoEventRealName=\"{}\" infoDescription=\"{}\" />",
        what.source, what.id, if what.source == ENGINE { "Test Engine Events" } else { "General Events" }, what.name, what.name, escape(what.about),
    )
}

/// Puts events, that nothing answers yet, in the first control. Those that are already there are left as they are. `made` is as in `answer`.
pub fn add(doc: &Doc, events: &[&str], made: &str, id: &mut dyn FnMut() -> String) -> P<Vec<Edit>> {
    let all = of(doc);
    let mut new = Vec::new();
    for e in events {
        let what = find(e).ok_or_else(|| tf!("{event} is not an event of TestComplete"; event = e))?;
        if !all.iter().any(|c| c.events.iter().any(|x| x.eq_ignore_ascii_case(what.name))) {
            new.push(info(what));
        }
    }
    if new.is_empty() {
        return Ok(vec![]);
    }
    let ids: Vec<String> = (0..4).map(|_| id()).collect();
    read(doc, |root, lines| {
        let Some(config) = controls(root).next() else {
            let list = child(root, "children").ok_or(t!("list of events with an unknown form"))?;
            return Ok(put(doc, lines, list, usize::MAX, &control(&ids, made, &new)));
        };
        // They go before those that answer them.
        let at = elements(config).position(|n| n.has_tag_name("handlerInfo")).unwrap_or(usize::MAX);
        Ok(put(doc, lines, config, at, &new.join("\n")))
    })
}

/// Takes an event out, with what answers it.
pub fn remove(doc: &Doc, event: &str) -> P<Vec<Edit>> {
    read(doc, |root, lines| {
        let its = |n: &Node| [("eventInfo", "infoEventName"), ("handlerInfo", "handlerEventName")].iter().any(|(tag, a)| n.has_tag_name(*tag) && n.attribute(*a).is_some_and(|v| v.eq_ignore_ascii_case(event)));
        let mut edits = Vec::new();
        for c in controls(root) {
            let all = elements(c).count();
            if all > 0 && elements(c).all(|n| its(&n)) {
                // Without anything inside it is written in another way.
                edits.extend(take(doc, lines, c, 0..all)?);
            } else {
                edits.extend(elements(c).filter(its).map(|n| Edit { range: lines.of(n), text: String::new() }));
            }
        }
        Ok(edits)
    })
}

const FIRST: &str = "GeneralEvents";

fn control(ids: &[String], made: &str, inside: &[String]) -> String {
    format!(
        "<child key=\"{}\">\n\t<config nodeName=\"{FIRST}\" lastOpenedTLB=\"\" generatedCLSID=\"{}\" generatedTLBKey=\"{}\" generatedEventsKey=\"{}\" generatedTLBDesc=\"TestComplete {FIRST} Control - {made}\">\n\t\t{}\n\t</config>\n\t<testData />\n\t<data />\n</child>",
        ids[0], ids[1], ids[2], ids[3], inside.join("\n\t\t"),
    )
}

/// A test or a routine for an event, instead of the one that it had; nothing takes it away. What the control needs is added: `made` says when, as `27/12/2026 14:23:35`.
pub fn answer(doc: &Doc, event: &str, by: Option<(&str, &str)>, made: &str, id: &mut dyn FnMut() -> String) -> P<Vec<Edit>> {
    let what = find(event).ok_or_else(|| tf!("{event} is not an event of TestComplete"; event = event))?;
    let name = control_of(doc, event);
    let handler = by.map(|(name, moniker)| format!(
        "<handlerInfo handlerName=\"{}\" handlerMoniker=\"{}\" handlerEventName=\"{}\" handlerRealIID=\"{}\" handlerRealDispID=\"{}\" />",
        escape(name), escape(moniker), what.name, what.source, what.id,
    ));
    let ids: Vec<String> = (0..4).map(|_| id()).collect();
    read(doc, |root, lines| {
        let list = child(root, "children").ok_or(t!("list of events with an unknown form"))?;
        let Some(config) = controls(root).find(|c| c.attribute("nodeName") == Some(&name)) else {
            let Some(handler) = &handler else { return Ok(vec![]) };
            return Ok(put(doc, lines, list, usize::MAX, &control(&ids, made, &[info(what), handler.clone()])));
        };
        let has = |n: &Node, tag: &str, attribute: &str| n.has_tag_name(tag) && n.attribute(attribute).is_some_and(|v| v.eq_ignore_ascii_case(event));
        let old: Vec<Node> = elements(config).filter(|n| has(n, "handlerInfo", "handlerEventName")).collect();
        let mut edits: Vec<Edit> = old.iter().skip(usize::from(handler.is_some())).map(|n| Edit { range: lines.of(*n), text: String::new() }).collect();
        let there = elements(config).any(|n| has(&n, "eventInfo", "infoEventName"));
        match (&handler, old.first()) {
            (None, _) => {}
            (Some(h), Some(n)) => edits.push(Edit { range: n.range().start + lines.offset..n.range().end + lines.offset, text: h.clone() }),
            (Some(h), None) => {
                // The events go before those that answer them.
                let at = elements(config).position(|n| n.has_tag_name("handlerInfo"));
                match at.filter(|_| !there) {
                    Some(at) => {
                        edits.extend(put(doc, lines, config, at, &info(what)));
                        edits.extend(put(doc, lines, config, usize::MAX, h));
                    }
                    None => edits.extend(put(doc, lines, config, usize::MAX, &if there { h.clone() } else { format!("{}\n{h}", info(what)) })),
                }
            }
        }
        Ok(edits)
    })
}

/// Another name for a test in what it answers.
pub fn rename_test(doc: &Doc, key: &str, new: &str) -> Vec<Edit> {
    let moniker = format!("KDT\\{key}");
    doc.read(|root, offset| {
        controls(root).flat_map(|c| c.children()).filter(|n| n.attribute("handlerMoniker").is_some_and(|m| m.eq_ignore_ascii_case(&moniker))).filter_map(|n| n.attribute_node("handlerName"))
            .map(|a| Edit { range: a.range_value().start + offset..a.range_value().end + offset, text: escape(new) }).collect()
    })
}

/// How the routine that answers an event begins: `procedure GeneralEvents_OnLogError(Sender; LogParams);`.
pub fn routine(control: &str, event: &Known) -> (String, String) {
    let name = format!("{control}_{}", event.name);
    let parameters = if event.parameters.is_empty() { "Sender".to_string() } else { format!("Sender; {}", event.parameters) };
    let text = format!("procedure {name}({parameters});\nbegin\n\nend;\n");
    (name, text)
}

/// A new list, with nothing yet, for a project where it has this key.
pub fn new_list(key: &str) -> String {
    const TYPE: &str = "{E7ABA87F-E873-4452-9921-6F4BAAEB2BCC}";
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{TYPE}\" version=\"1400\" key=\"{key}\" typeId=\"{TYPE}\">\r\n\t<config nodeName=\"Events\" tlbHistory=\"\" />\r\n\t<testData />\r\n\t<data />\r\n\t<children />\r\n</Root>\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// As TestComplete 15.86 leaves it, with other keys.
    const SAVED: &str = "\t\t<child key=\"{I0}\">\r\n\t\t\t<config nodeName=\"GeneralEvents\" lastOpenedTLB=\"\" generatedCLSID=\"{I1}\" generatedTLBKey=\"{I2}\" generatedEventsKey=\"{I3}\" generatedTLBDesc=\"TestComplete GeneralEvents Control - 27/12/2026 14:23:35\">\r\n\
\t\t\t\t<eventInfo infoTLBVer=\"version.dll\" infoGUID=\"{4C03E9F2-BB22-4E21-B2E7-E51B754FCBBA}\" infoID=\"1610743811\" infoControlName=\"General Events\" infoEventName=\"OnLogError\" infoEventRealName=\"OnLogError\" infoDescription=\"Occurs when an error message is posted to the test log.\" />\r\n\
\t\t\t\t<handlerInfo handlerName=\"GeneralEvents_OnLogError\" handlerMoniker=\"{K}GeneralEvents_OnLogError\" handlerEventName=\"OnLogError\" handlerRealIID=\"{4C03E9F2-BB22-4E21-B2E7-E51B754FCBBA}\" handlerRealDispID=\"1610743811\" />\r\n\
\t\t\t</config>\r\n\t\t\t<testData />\r\n\t\t\t<data />\r\n\t\t</child>\r\n";

    #[test]
    fn events_are_answered_as_testcomplete_writes_it() {
        let mut d = Doc::create(Path::new("Events.tcAX"));
        d.apply(vec![Edit { range: 0..0, text: new_list("{E}") }]).unwrap();
        let mut n = -1;
        let mut id = || { n += 1; format!("{{I{n}}}") };
        let mut to = |d: &mut Doc, event: &str, by: Option<(&str, &str)>| {
            let edits = answer(d, event, by, "27/12/2026 14:23:35", &mut id).unwrap();
            d.apply(edits).unwrap();
        };
        to(&mut d, "OnStopTest", None);
        assert_eq!(d.text(), new_list("{E}"));
        let (name, text) = routine(&control_of(&d, "OnLogError"), find("onlogerror").unwrap());
        assert!(text.starts_with("procedure GeneralEvents_OnLogError(Sender; LogParams);"));
        // The keys of the first try are lost.
        let first = { let edits = answer(&d, "OnLogError", Some((&name, "{K}GeneralEvents_OnLogError")), "27/12/2026 14:23:35", &mut { let mut n = -1; move || { n += 1; format!("{{I{n}}}") } }).unwrap(); edits };
        d.apply(first).unwrap();
        assert!(d.text().contains(SAVED), "{}", d.text());
        // Another one in the same control, and another answer for the first.
        to(&mut d, "OnStartTest", Some(("Begin", "KDT\\{T}")));
        to(&mut d, "OnLogError", Some(("Other", "{K}Other")));
        let all = of(&d);
        assert_eq!((all.len(), all[0].events.join(" "), all[0].handlers.iter().map(|h| h.name.as_str()).collect::<Vec<_>>()), (1, "OnLogError OnStartTest".to_string(), vec!["Other", "Begin"]));
        let edits = rename_test(&d, "{t}", "Start");
        d.apply(edits).unwrap();
        assert_eq!(of(&d)[0].handlers[1].name, "Start");
        // Without an answer the event stays, as TestComplete leaves it.
        to(&mut d, "OnLogError", None);
        assert_eq!((of(&d)[0].events.len(), of(&d)[0].handlers.len()), (2, 1));
        // Some more that nothing answers go with the others, before the answers, and one is taken out with its answer.
        let edits = add(&d, &["OnStopTest", "onlogerror", "OnLogWarning"], "", &mut String::new).unwrap();
        d.apply(edits).unwrap();
        assert_eq!(of(&d)[0].events.join(" "), "OnLogError OnStartTest OnStopTest OnLogWarning");
        assert!(d.text().rfind("<eventInfo") < d.text().find("<handlerInfo"));
        for e in ["OnStartTest", "OnLogError", "OnStopTest", "OnLogWarning"] {
            let edits = remove(&d, e).unwrap();
            d.apply(edits).unwrap();
        }
        assert_eq!((of(&d)[0].events.len(), of(&d)[0].handlers.len()), (0, 0));
        // With none left, one can be put again.
        let edits = add(&d, &["OnStopTest"], "", &mut String::new).unwrap();
        d.apply(edits).unwrap();
        assert_eq!(of(&d)[0].events, ["OnStopTest"], "{}", d.text());
        let mut fresh = Doc::create(Path::new("Events.tcAX"));
        fresh.apply(vec![Edit { range: 0..0, text: new_list("{E}") }]).unwrap();
        let edits = add(&fresh, &["OnStopTest", "OnLogError"], "", &mut String::new).unwrap();
        fresh.apply(edits).unwrap();
        assert_eq!((of(&fresh)[0].name.as_str(), of(&fresh)[0].events.len()), ("GeneralEvents", 2));
        assert!(add(&d, &["OnNothing"], "", &mut String::new).is_err());
        assert!(answer(&d, "OnNothing", None, "", &mut String::new).is_err());
    }
}
