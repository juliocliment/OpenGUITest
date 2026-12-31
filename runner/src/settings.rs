//! What is said in the order goes first; then, `conf\runner.ini`, from the folder of the program and with its name; and then, what is
//! usual. The file is not needed.

use openguitest_formats::ini;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a run may keep away from the computer of whoever launches it. Nothing, unless it is asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Away {
    /// Printers that may be used, and the one that takes the place of any other: the last one.
    pub printers: Vec<String>,
    /// The documents and the pages that the program opens with other programs are written down instead.
    pub documents: bool,
    /// Where what the tests write goes, out of the folder of the program.
    pub files: Option<PathBuf>,
    /// The tests do not reach databases nor services of other computers.
    pub network: bool,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub away: Away,
    /// `None`: what each project says or, with the own settings, the usual one.
    pub on_error: Option<OnError>,
    /// The tests that fail are run again at the end.
    pub retry: bool,
    /// Whether the windows that a failed test leaves open are closed before the next one.
    pub close_windows: bool,
    /// Adds to the maps the controls that the tests use and that are not there.
    pub fill_map: bool,
    /// Whether the pictures of controls are looked for also as they would be with another scale of the screen.
    pub any_scale: bool,
    /// A control of the map that has changed is looked for by what is most like it.
    pub heal: bool,
    pub formats: Formats,
    pub pictures: Pictures,
    pub follow: Follow,
    /// Longest wait for a control, in projects that do not say it.
    pub wait: Duration,
    /// Longest time for a test, in minutes; 0, without limit.
    pub longest: u64,
    /// Seconds for the whole run; 0, without limit.
    pub whole: u64,
    /// By how much the waiting times are multiplied, for slow computers.
    pub patience: f64,
    /// The least that each action lasts, with all that it has needed, when the real mouse is not used: so that what is done can be seen, also in a
    /// program that is very quick.
    pub pace: Duration,
    /// With the real mouse and keyboard, instead of messages.
    pub physical: bool,
    /// Processor for the program, in percentage of a core, to imitate a slow computer. `None`: all of it.
    pub processor: Option<u32>,
    pub place: Place,
    /// The program that runs the scripts of Python. `None`: one that is installed.
    pub python: Option<String>,
    /// The folder of the Java that has the classes of `JavaClasses`, or its java.exe. `None`: one that is installed.
    pub java: Option<String>,
    /// Folder with the suites, to find them by their name.
    pub suites: Option<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            away: Away::default(), on_error: None, retry: false, close_windows: false, fill_map: true, any_scale: true, heal: false, formats: Formats::default(), pictures: Pictures::default(), follow: Follow::default(), wait: Duration::from_secs(10),
            longest: 0, whole: 0, patience: 1.0, pace: Duration::from_millis(400), physical: false, processor: None, place: Place::default(), python: None, java: None, suites: None,
        }
    }
}

/// Where the status window goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Place {
    /// Corner of the main screen: at the right, and at the bottom.
    Corner { right: bool, bottom: bool },
    /// Its upper left corner, in pixels.
    At(i32, i32),
    Hidden,
    /// The upper right corner.
    #[default]
    Usual,
}

impl std::str::FromStr for Place {
    type Err = String;
    fn from_str(s: &str) -> Result<Place, String> {
        let low = s.trim().to_lowercase();
        if let Some((x, y)) = low.split_once(',') {
            if let (Ok(x), Ok(y)) = (x.trim().parse(), y.trim().parse()) {
                return Ok(Place::At(x, y));
            }
        }
        Ok(match low.as_str() {
            "top-right" => Place::Corner { right: true, bottom: false },
            "top-left" => Place::Corner { right: false, bottom: false },
            "bottom-right" => Place::Corner { right: true, bottom: true },
            "bottom-left" => Place::Corner { right: false, bottom: true },
            "no" => Place::Hidden,
            _ => return Err(format!("status window: '{s}' is not top-right, top-left, bottom-right, bottom-left, x,y or no")),
        })
    }
}

/// What a run leaves in its folder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Formats {
    /// `log.txt`: what is seen on the console.
    pub log: bool,
    /// `report.html`, with its pictures.
    pub html: bool,
    /// `junit.xml`, with its pictures.
    pub junit: bool,
    /// `<suite>.tclogx` and `<suite>.htmlx`, as TestExecute.
    pub tclogx: bool,
    pub htmlx: bool,
    /// In the `Log` folder of the suite, as TestComplete.
    pub tclog: bool,
}

impl Default for Formats {
    fn default() -> Formats {
        Formats { log: false, html: true, junit: true, tclogx: false, htmlx: false, tclog: true }
    }
}

impl std::str::FromStr for Formats {
    type Err = String;
    fn from_str(s: &str) -> Result<Formats, String> {
        let mut f = Formats { log: false, html: false, junit: false, tclogx: false, htmlx: false, tclog: false };
        for one in s.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()) {
            match one.as_str() {
                "all" => f = Formats { log: true, html: true, junit: true, tclogx: true, htmlx: true, tclog: true },
                "log" => f.log = true,
                "html" => f.html = true,
                "junit" => f.junit = true,
                "tclogx" => f.tclogx = true,
                "htmlx" => f.htmlx = true,
                "tclog" => f.tclog = true,
                "testexecute" => (f.tclogx, f.htmlx) = (true, true),
                other => return Err(format!("unknown format '{other}': log, html, junit, tclog, tclogx, htmlx, testexecute or all")),
            }
        }
        if f == (Formats { log: false, html: false, junit: false, tclogx: false, htmlx: false, tclog: false }) {
            return Err("at least one format is needed for the result".into());
        }
        Ok(f)
    }
}

/// When a picture of the program is taken.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Pictures {
    /// Only in the first errors of each test.
    #[default]
    Errors,
    /// In everything that is written in the log.
    Log,
    /// Also before each click, key and text: they are written in the log for it.
    Steps,
}

impl std::str::FromStr for Pictures {
    type Err = String;
    fn from_str(s: &str) -> Result<Pictures, String> {
        Ok(match s.trim().to_lowercase().as_str() {
            "errors" => Pictures::Errors,
            "log" => Pictures::Log,
            "steps" => Pictures::Steps,
            other => return Err(format!("pictures: '{other}' is not errors, log or steps")),
        })
    }
}

/// Whose settings are followed: errors, pauses and windows in the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Follow {
    /// What each project and its suite say, as TestComplete does.
    #[default]
    Projects,
    /// Those of here: it only waits for the program, and touches a window only when a test says so.
    Own,
}

impl std::str::FromStr for Follow {
    type Err = String;
    fn from_str(s: &str) -> Result<Follow, String> {
        Ok(match s.trim().to_lowercase().as_str() {
            "project" => Follow::Projects,
            "own" => Follow::Own,
            other => return Err(format!("settings: '{other}' is not project or own")),
        })
    }
}

/// What to do when a test fails.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OnError {
    /// Everything runs: also the rest of that test.
    Continue,
    /// That test ends at its first error, and the next one runs.
    Test,
    /// The rest of its project does not run.
    Project,
    /// Nothing else runs.
    #[default]
    Suite,
}

impl std::str::FromStr for OnError {
    type Err = String;
    fn from_str(s: &str) -> Result<OnError, String> {
        Ok(match s.trim().to_lowercase().as_str() {
            "continue" => OnError::Continue,
            "test" => OnError::Test,
            "project" => OnError::Project,
            "suite" => OnError::Suite,
            other => return Err(format!("when a test fails: '{other}' is not continue, test, project or suite")),
        })
    }
}

pub fn parse_list(text: &str) -> Vec<String> {
    text.split(',').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect()
}

pub fn parse_folder(text: &str) -> Result<Option<PathBuf>, String> {
    let folder = expanded(text.trim());
    if folder.as_os_str().is_empty() || folder.is_absolute() { Ok(Some(folder).filter(|f| f.is_absolute())) } else { Err(format!("'{text}' is not the whole path of a folder")) }
}

pub fn parse_yes(text: &str) -> Result<bool, String> {
    match text.trim().to_lowercase().as_str() {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err(format!("'{text}' is not 'yes' or 'no'")),
    }
}

pub fn parse_input(text: &str) -> Result<bool, String> {
    match text.trim().to_lowercase().as_str() {
        "direct" => Ok(false),
        "physical" => Ok(true),
        _ => Err(format!("input: '{text}' is not 'direct' or 'physical'")),
    }
}

/// Never less than usual: it would only bring failures.
pub fn parse_patience(text: &str) -> Result<f64, String> {
    let n = text.trim().replace(',', ".").parse::<f64>().ok().filter(|n| (1.0..=20.0).contains(n));
    n.ok_or_else(|| format!("patience: '{text}' is not a number between 1 and 20"))
}

/// Milliseconds, up to a minute.
pub fn parse_pace(text: &str) -> Result<Duration, String> {
    let n = text.trim().parse::<u64>().ok().filter(|n| *n <= 60_000);
    n.map(Duration::from_millis).ok_or_else(|| format!("pace: '{text}' is not a number of milliseconds between 0 and 60000"))
}

/// Seconds, with decimals.
pub fn parse_wait(text: &str) -> Result<Duration, String> {
    let n = text.trim().replace(',', ".").parse::<f64>().ok().filter(|n| (0.0..=3600.0).contains(n));
    n.map(Duration::from_secs_f64).ok_or_else(|| format!("wait: '{text}' is not a number of seconds"))
}

pub fn path() -> PathBuf {
    let own = std::env::current_exe().unwrap_or_default();
    let name = own.file_stem().unwrap_or_default().to_string_lossy();
    // It was called `runner` before: the settings that somebody has go on being those.
    ini::place(own.parent().unwrap_or(Path::new("")), if name.eq_ignore_ascii_case("OpenGUITestRunner") { "runner" } else { &name })
}

/// Leaves a value in the file, or takes it away. It is only a convenience: when it cannot be written, nothing happens.
pub fn keep(section: &str, key: &str, value: Option<String>) {
    let before = ini::begun(&path());
    let after = ini::with(&before, section, key, value.as_slice());
    if after != before {
        let _ = ini::write(&path(), &after);
    }
}

impl Settings {
    pub fn load() -> Result<Settings, String> {
        let file = path();
        if !file.exists() {
            return Ok(Settings::default());
        }
        crate::project::read_text(&file).and_then(|t| Settings::parse(&t)).map_err(|e| format!("{}: {e}", file.display()))
    }

    fn parse(text: &str) -> Result<Settings, String> {
        let mut s = Settings::default();
        for (section, key, value) in ini::values(text) {
            match (section.as_str(), key.as_str()) {
                ("run", "settings") => s.follow = value.parse()?,
                ("run", "on_error") => s.on_error = Some(value.parse()?),
                ("run", "retry") => s.retry = parse_yes(value)?,
                ("run", "max_test") => s.longest = value.parse().map_err(|_| "'max_test' needs the minutes".to_string())?,
                ("run", "max_run") => s.whole = value.parse().map_err(|_| "'max_run' needs the seconds".to_string())?,
                ("run", "wait") => s.wait = parse_wait(value)?,
                ("run", "python") => s.python = Some(value.trim().to_string()).filter(|v| !v.is_empty()),
                ("run", "java") => s.java = Some(value.trim().to_string()).filter(|v| !v.is_empty()),
                ("run", "patience") => s.patience = parse_patience(value)?,
                ("run", "pace") => s.pace = parse_pace(value)?,
                ("run", "close_windows") => s.close_windows = parse_yes(value)?,
                ("run", "any_scale") => s.any_scale = parse_yes(value)?,
                ("run", "heal") => s.heal = parse_yes(value)?,
                ("run", "fill_map") => s.fill_map = parse_yes(value)?,
                ("run", "input") => s.physical = parse_input(value)?,
                ("run", "suites") => s.suites = Some(value.into()).filter(|v: &String| !v.is_empty()),
                ("isolation", "printers") => s.away.printers = parse_list(value),
                ("isolation", "hold_documents") => s.away.documents = parse_yes(value)?,
                ("isolation", "files") => s.away.files = parse_folder(value)?,
                ("isolation", "only_local") => s.away.network = parse_yes(value)?,
                ("window", "position") => s.place = value.parse()?,
                ("report", "formats") => s.formats = value.parse()?,
                ("report", "pictures") => s.pictures = value.parse()?,
                _ => return Err(format!("'{key}' is not known in [{section}]")),
            }
        }
        Ok(s)
    }
}

/// A path with its environment variables.
pub fn expanded(text: &str) -> PathBuf {
    Path::new(&openguitest_formats::apps::expanded(text, None)).into()
}

/// Why something that names a variable that Windows does not have cannot be done, said so that it is known what to do. `what`: what cannot be done.
pub fn undefined(text: &str, what: &str) -> Option<String> {
    let all: Vec<String> = openguitest_formats::apps::undefined(text).iter().map(|v| format!("%{v}%")).collect();
    let (one, them) = match all.len() {
        0 => return None,
        1 => ("The environment variable", ("is", "it")),
        _ => ("The environment variables", ("are", "them")),
    };
    Some(format!("{one} {} {} not defined on this computer: {what}. Define {} in Windows and open again the program from which the tests are run, that only has those of when it was opened", all.join(", "), them.0, them.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_the_project_is_valid() {
        let s = Settings::parse(include_str!("../runner.ini")).unwrap();
        // It only explains: everything is as usual.
        assert!(s.suites.is_none() && ini::values(include_str!("../runner.ini")).count() == 0);
    }

    #[test]
    fn without_a_file_everything_is_as_usual() {
        let s = Settings::parse("").unwrap();
        assert_eq!((s.wait, s.longest, s.patience, s.physical, s.follow, s.suites), (Duration::from_secs(10), 0, 1.0, false, Follow::Projects, None));
        for wrong in ["[Other]\nx=1", "loose", "[Run]\nmax_test=x", "[Run]\nmax_run=x"] {
            assert!(Settings::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn nothing_is_kept_away_without_asking() {
        assert_eq!(Settings::parse("").unwrap().away, Away::default());
        assert_eq!(Settings::parse(include_str!("../runner.ini")).unwrap().away, Away::default());
        let s = Settings::parse("[Isolation]\nprinters=A, B\nhold_documents=yes\nfiles=C:\\x\nonly_local=yes").unwrap().away;
        assert_eq!(s, Away { printers: vec!["A".into(), "B".into()], documents: true, files: Some("C:\\x".into()), network: true });
        assert!(Settings::parse("[Isolation]\nfiles=x").is_err());
    }

    #[test]
    fn what_to_do_when_a_test_fails() {
        let s = |x: &str| Settings::parse(&format!("[Run]\non_error={x}")).map(|s| s.on_error);
        assert_eq!((s("project"), s("Suite")), (Ok(Some(OnError::Project)), Ok(Some(OnError::Suite))));
        assert!(s("never").is_err());
        let usual = Settings::parse("").unwrap();
        assert_eq!((usual.on_error, usual.close_windows, usual.retry), (None, false, false));
        assert!(Settings::parse("[Run]\nclose_windows=yes").unwrap().close_windows && Settings::parse("[Run]\nretry=yes").unwrap().retry);
    }

    #[test]
    fn the_real_mouse_is_only_used_when_it_is_asked_for() {
        let s = |x: &str| Settings::parse(&format!("{x}")).map(|s| s.physical);
        assert_eq!((s(""), s("[Run]\ninput=physical"), s("[Run]\ninput=direct")), (Ok(false), Ok(true), Ok(false)));
        assert!(s("[Run]\ninput=other").is_err());
    }

    #[test]
    fn the_pace_is_in_milliseconds() {
        assert_eq!((Settings::parse("[Run]\npace=0").unwrap().pace, Settings::default().pace), (Duration::ZERO, Duration::from_millis(400)));
        assert!(parse_pace("-1").is_err() && parse_pace("0.3").is_err() && parse_pace("70000").is_err());
    }

    #[test]
    fn patience_only_makes_waits_longer() {
        assert_eq!((parse_patience("2,5"), parse_patience("3")), (Ok(2.5), Ok(3.0)));
        assert!(parse_patience("0.5").is_err() && parse_patience("x").is_err());
        assert_eq!(Settings::parse("[Run]\npatience=4").unwrap().patience, 4.0);
    }

    #[test]
    fn places_of_the_status_window() {
        let p = |x: &str| x.parse::<Place>();
        assert_eq!((p("Bottom-Left"), p("-300, 20"), p("no")), (Ok(Place::Corner { right: false, bottom: true }), Ok(Place::At(-300, 20)), Ok(Place::Hidden)));
        assert!(p("middle").is_err() && p("1,x").is_err());
    }

    #[test]
    fn whose_settings_are_followed() {
        let of = |x: &str| Settings::parse(&format!("[Run]\n{x}")).map(|s| s.follow);
        assert_eq!((of("").unwrap(), of("settings=own").unwrap()), (Follow::Projects, Follow::Own));
        assert!(of("settings=none").is_err());
    }

    #[test]
    fn when_there_are_pictures() {
        let of = |x: &str| Settings::parse(&format!("[Report]\n{x}")).map(|s| s.pictures);
        assert_eq!((of("").unwrap(), of("pictures=steps").unwrap(), of("pictures= Log").unwrap()), (Pictures::Errors, Pictures::Steps, Pictures::Log));
        assert!(of("pictures=always").is_err());
    }

    #[test]
    fn formats_of_the_result() {
        let f = |x: &str| x.parse::<Formats>();
        assert_eq!(f("junit, testexecute"), Ok(Formats { log: false, html: false, junit: true, tclogx: true, htmlx: true, tclog: false }));
        assert!(f("all").is_ok_and(|f| f.log && f.html && f.junit && f.tclogx && f.htmlx));
        assert!(f("pdf").is_err() && f("").is_err());
    }
}
