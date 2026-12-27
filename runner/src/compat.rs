//! Command line of TestExecute, for whoever launches the suites with it:
//!   runner suite.pjs /run /exit /project:P /test:"Grupo|Test" /ExportLog:x.tclogx /ErrorLog:x.txt
//! The options of this program, such as `--results`, can be added.
//! Ends with its codes: 0 right, 1 with warnings, 2 with errors, 3 could not run, 4 cut by /Timeout.

pub struct Order {
    /// The same order for this program.
    pub args: Vec<String>,
    pub error_log: Option<String>,
}

pub fn is_order(args: &[String]) -> bool {
    args.iter().skip(1).any(|a| a.eq_ignore_ascii_case("/run") || a.eq_ignore_ascii_case("/r"))
}

pub fn translate(args: &[String]) -> Result<Order, String> {
    let mut order = Order { args: vec![args[0].clone(), "--quiet".into()], error_log: None };
    let mut rest = args[1..].iter();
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
            // Items by their path in the project. Loose tests, which are not items, are not launched.
            "/test" | "/t" if value.to_lowercase().starts_with("keywordtests|") || value.to_lowercase().starts_with("script|") => {
                return Err(format!("{a}: only the tests in the plan of the project can be run"));
            }
            "/test" | "/t" => add("--exact", value.split('|').map(str::trim).collect::<Vec<_>>().join(" / ")),
            "/exportlog" => add("--export-log", value),
            "/errorlog" => order.error_log = Some(value),
            "/unit" | "/routine" | "/tags" => return Err(format!("{name}: option not implemented")),
            // Seconds for the whole run. Out of its limits, TestExecute takes the nearest one.
            "/timeout" => {
                let seconds: u64 = value.trim().parse().map_err(|_| format!("{a}: it needs the seconds"))?;
                add("--max-run", seconds.clamp(30, 4_294_967).to_string());
            }
            // About its window, its licence or its format: nothing to do here.
            "/run" | "/r" | "/exit" | "/e" | "/silentmode" | "/forceconversion" | "/ns" | "/nologo" | "/donotshowlog" | "/accesskey"
            | "/onpremiseurl" | "/jenkinstcpluginversion" => {}
            _ => return Err(format!("{a}: unknown option")),
        }
    }
    Ok(order)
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
        assert_eq!(translate(&args("s.pjs /run --results r /exit")).unwrap().args.join(" "), "s.pjs --quiet --results r");
        assert_eq!(translate(&args("s.pjs /run /Timeout:5")).unwrap().args.join(" "), "s.pjs --quiet --max-run 30");
        assert!(translate(&args("s.pjs /run /Timeout:x")).is_err());
        assert!(!is_order(&args("run s.pjs --project P")));
    }
}
