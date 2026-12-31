//! Command line of TestExecute, for whoever launches the suites with it:
//!   runner suite.pjs /run /exit /project:P /test:"Grupo|Test" /ExportLog:x.tclogx /ErrorLog:x.txt
//! The options of this program, such as `--results`, can be added.
//! Ends with its codes: 0 right, 1 with warnings, 2 with errors, 3 could not run, 4 cut by /Timeout.

pub struct Order {
    /// The same order for this program.
    pub args: Vec<String>,
    pub error_log: Option<String>,
    /// What has been accepted without doing anything, and why, to be said.
    pub ignored: Vec<String>,
}

/// How the paths of what can be run without being in the plan begin.
const ALONE: [&str; 3] = ["keywordtests|", "script|", "scenarios|"];

pub fn is_order(args: &[String]) -> bool {
    args.iter().skip(1).any(|a| a.eq_ignore_ascii_case("/run") || a.eq_ignore_ascii_case("/r"))
}

pub fn translate(args: &[String]) -> Result<Order, String> {
    let mut order = Order { args: vec![args[0].clone(), "--quiet".into()], error_log: None, ignored: vec![] };
    let mut rest = args[1..].iter();
    // With both, TestExecute leaves the first one out.
    let tagged = args.iter().any(|a| a.to_lowercase().starts_with("/tags:"));
    // A routine goes with its unit.
    let (mut unit, mut routine) = (None, None);
    while let Some(a) = rest.next() {
        // This program's own options may go along: the standard reports, for example.
        if a.starts_with("--") {
            order.args.push(a.clone());
            if !crate::FLAGS.contains(&a.as_str()) {
                order.args.extend(rest.next().cloned());
            }
            continue;
        }
        let (name, value) = a.split_once(':').unwrap_or((a, ""));
        let value = value.trim_matches('"').to_string();
        let mut add = |option: &str, value: String| order.args.extend([option.to_string(), value]);
        match name.to_lowercase().as_str() {
            "/project" | "/p" => add("--project", value),
            "/test" | "/t" if tagged => {}
            "/test" | "/t" if value.trim().starts_with('@') => add("--tags", value),
            // Of the scenarios, those with a tag.
            "/test" | "/t" if value.to_lowercase().starts_with("scenarios|@") => add("--tags", value["scenarios|".len()..].into()),
            // A test, a routine or some scenarios that may not be in the plan.
            "/test" | "/t" if ALONE.iter().any(|p| value.to_lowercase().starts_with(p)) => add("--item", value),
            // Only a name is that of a keyword test.
            "/projectitem" | "/pi" if ALONE.iter().any(|p| value.to_lowercase().starts_with(p)) => add("--item", value),
            "/projectitem" | "/pi" => add("--item", format!("KeywordTests|{value}")),
            "/unit" | "/u" => unit = Some(value),
            "/routine" | "/rt" => routine = Some(value),
            "/tags" => add("--tags", value),
            "/prjvar" | "/pv" => add("--variable", variable(a)),
            "/psvar" | "/psv" => add("--suite-variable", variable(a)),
            // Items by their path in the plan.
            "/test" | "/t" => add("--exact", value.split('|').map(str::trim).collect::<Vec<_>>().join(" / ")),
            "/exportlog" => add("--export-log", value),
            "/exportsummary" => add("--export-summary", value),
            "/nosummary" => order.args.push("--no-summary".into()),
            "/errorlog" => order.error_log = Some(value),
            // Seconds for the whole run. Out of its limits, TestExecute takes the nearest one.
            "/timeout" => {
                let seconds: u64 = value.trim().parse().map_err(|_| format!("{a}: it needs the seconds"))?;
                add("--max-run", seconds.clamp(30, 4_294_967).to_string());
            }
            "/selfhealing" | "/sh" => order.args.push(match value.trim().to_lowercase().as_str() {
                "on" => "--heal",
                "off" => "--no-heal",
                _ => return Err(format!("{a}: it has to be On or Off")),
            }.into()),
            // About its window, its licence or its format: nothing to do here.
            "/run" | "/r" | "/exit" | "/e" | "/silentmode" | "/forceconversion" | "/ns" | "/nologo" | "/donotshowlog" | "/accesskey"
            | "/onpremiseurl" | "/jenkinstcpluginversion" => {}
            // The files that TestComplete calls XML are always left with the run, there are no pictures of its Visualizer, and nothing is said to anybody. The detailed
            // summary is not written by TestComplete 15.86 either.
            "/exportlogtoxmlalso" | "/skipvisualizerdata" | "/exportdetailedsummary" | "/usagestatistics" | "/disableexternalreporting" => {}
            // They do not change what the tests do here, but whoever wrote them may expect something of them.
            "/agpatcheroff" => order.ignored.push(format!("{a}: nothing is patched here, neither the applications of Silverlight")),
            "/forklimitunlimited" | "/forklimitbrowser" => order.ignored.push(format!("{a}: it says in which browsers web pages are looked for, and they are not tested here")),
            "/enablemodule" => {
                const MODULES: [&str; 8] = ["desktop", "mobile", "web", "intelligent quality", "intelligentquality", "iq", "devicecloud", "dc"];
                if !MODULES.contains(&value.trim().to_lowercase().as_str()) {
                    return Err(format!("{a}: it needs a module: Desktop, Mobile, Web, IntelligentQuality or DeviceCloud"));
                }
                order.ignored.push(format!("{a}: there are no modules here to turn on or off, and what is supported is always there"));
            }
            "/restserverport" => {
                value.trim().parse::<u16>().map_err(|_| format!("{a}: it needs the number of a port"))?;
                order.ignored.push(format!("{a}: the REST service of TestComplete is not here, and nobody listens on that port. The state of the run is in http://127.0.0.1:{}/status", crate::api::PORT));
            }
            "/install" | "/ip" | "/uninstall" | "/up" => return Err(format!("{a}: the plug-ins of TestComplete (.pls) cannot be installed or removed here, because they only work inside of it. Take this argument out to run the tests")),
            _ => return Err(format!("{a}: unknown option")),
        }
    }
    match (unit, routine) {
        (Some(u), Some(r)) => order.args.extend(["--item".into(), format!("Script|{u}|{r}")]),
        (None, None) => {}
        _ => return Err("/unit and /routine go together".into()),
    }
    Ok(order)
}

/// `name=value`, without the quotes that go around the value.
fn variable(a: &str) -> String {
    let given = a.split_once(':').map_or("", |s| s.1);
    let bare = |t: &str| t.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(t).to_string();
    let given = bare(given);
    given.split_once('=').map_or(given.clone(), |(n, v)| format!("{n}={}", bare(v)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn the_order_of_the_jenkins_plugin() {
        let a = args("s.pjs /run /SilentMode /ForceConversion /ns /exit /ExportLog:C:\\w\\1.tclogx /ExportLog:C:\\w\\1.htmlx /ErrorLog:C:\\w\\1.txt /Timeout:60 /project:P /test:G|T /DoNotShowLog /JenkinsTCPluginVersion:2.9");
        assert!(is_order(&a));
        let o = translate(&a).unwrap();
        let expected = "s.pjs|--quiet|--export-log|C:\\w\\1.tclogx|--export-log|C:\\w\\1.htmlx|--max-run|60|--project|P|--exact|G / T";
        assert_eq!(o.args.join("|"), expected);
        assert_eq!(o.error_log.as_deref(), Some("C:\\w\\1.txt"));
        assert!(translate(&args("s.pjs /run /unit:U")).is_err() && translate(&args("s.pjs /run /otra")).is_err());
        let said = |s: &str| translate(&args(s)).unwrap().args[2..].join(" ");
        assert_eq!(said("s.pjs /run /p:P /routine:R /unit:U"), "--project P --item Script|U|R");
        assert_eq!(said("s.pjs /run /t:KeywordTests|A /pi:B"), "--item KeywordTests|A --item KeywordTests|B");
        assert_eq!(said("s.pjs /run /t:@a /PrjVar:x=c:\\d=e /psv:y=\"z\""), "--tags @a --variable x=c:\\d=e --suite-variable y=z");
        assert_eq!(said("s.pjs /run /t:G|T /tags:@a"), "--tags @a");
        assert_eq!(translate(&args("s.pjs /run --results r /exit")).unwrap().args.join(" "), "s.pjs --quiet --results r");
        assert_eq!(translate(&args("s.pjs /run /Timeout:5")).unwrap().args.join(" "), "s.pjs --quiet --max-run 30");
        assert!(translate(&args("s.pjs /run /Timeout:x")).is_err());
        assert_eq!((said("s.pjs /run /SelfHealing:On"), said("s.pjs /run /SH:off")), ("--heal".into(), "--no-heal".into()));
        assert!(translate(&args("s.pjs /run /SelfHealing")).is_err());
        assert_eq!(translate(&args("s.pjs /run /ExportSummary:C:\\a\\s.xml /NoSummary")).unwrap().args[2..].join(" "), "--export-summary C:\\a\\s.xml --no-summary");
        assert_eq!(translate(&args("s.pjs /run /ExportLogToXMLAlso /SkipVisualizerData /ExportDetailedSummary:a.xml /UsageStatistics:Off /DisableExternalReporting")).unwrap().args.len(), 2);
        assert!(!is_order(&args("run s.pjs --project P")));
    }

    #[test]
    fn what_does_nothing_here_is_accepted_and_said() {
        let o = translate(&args("s.pjs /run /agpatcheroff /EnableModule:Desktop /enablemodule:IQ /ForkLimitUnlimited /ForkLimitBrowser /RestServerPort:2378 /p:P")).unwrap();
        assert_eq!(o.args.join(" "), "s.pjs --quiet --project P");
        assert_eq!(o.ignored.len(), 6);
        assert!(o.ignored[0].starts_with("/agpatcheroff: ") && o.ignored[5].contains("nobody listens"), "{:?}", o.ignored);
        assert!(translate(&args("s.pjs /run /p:P")).unwrap().ignored.is_empty());
        for (wrong, why) in [("/EnableModule:Other", "it needs a module"), ("/EnableModule", "it needs a module"), ("/RestServerPort:x", "the number of a port"), ("/install:C:\\p.pls", "cannot be installed"), ("/up:C:\\p.pls", "cannot be installed")] {
            assert!(translate(&args(&format!("s.pjs /run {wrong}"))).is_err_and(|e| e.starts_with(wrong) && e.contains(why)), "{wrong}");
        }
    }
}
