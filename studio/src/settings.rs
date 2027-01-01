//! What is said in the order goes first, as `--key=value`; then, `conf\OpenGUITestStudio.ini`, from the folder of the program;
//! and then, what is usual. The file is not needed. What changes in the window is written in it too, without touching the rest.
//! How the tests are run is not here, but in `runner.ini`: they run in the same way from the editor and without it.

use crate::agents;
use openguitest_formats::{ini, lang};
use std::path::{Component, Path, PathBuf};

/// Those of the runner that can be said also when the editor is opened, only for that time.
const RUN: &[&str] = &["settings", "on_error", "close_windows", "retry", "fill_map", "any_scale", "heal", "max_test", "pictures"];

const KEYS: [(&str, &[&str]); 4] = [
    ("Editor", &["open", "runner", "program", "language", "theme", "steps", "description", "operations", "projects", "values", "tree", "invisibles", "front", "zoom", "graphics", "updates", "update_window"]),
    ("Agents", &["agents", "agent_run", "agent_edit", "agent_save", "agent_folders", "agent_read_folders", "agent_options"]),
    ("Run", RUN),
    ("State", &["suite", "tab", "test", "window", "maximized", "columns", "suite_columns", "plan_columns", "folded_operations", "used_operations", "checked", "newest"]),
];

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
    fn LCIDToLocaleName(language: u32, name: *mut u16, size: i32, flags: u32) -> i32;
}

/// The code of the language of Windows, without the country.
fn of_windows() -> String {
    let mut name = [0u16; 85];
    // SAFETY: it does not write more than what is said, that is what there is.
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage().into(), name.as_mut_ptr(), name.len() as i32, 0) };
    String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize]).split('-').next().unwrap_or("").to_lowercase()
}

/// Whether the programs have light colours in Windows, as when it does not say.
pub fn windows_is_light() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), wide("AppsUseLightTheme"));
    let (mut value, mut size) = (1u32, 4u32);
    // SAFETY: both names end in zero, and there is room for the four bytes of the value.
    let failed = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut value).cast(), &mut size) };
    failed != 0 || value != 0
}

/// The names of the variables that Windows keeps, for this user and for all of them. What only the program that opened Studio has is not there in another run.
pub fn windows_variables() -> Vec<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegEnumValueW, RegOpenKeyExW};
    let mut out = vec![];
    for (root, path) in [(HKEY_CURRENT_USER, "Environment"), (HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment")] {
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut key = std::ptr::null_mut();
        // SAFETY: the path ends in zero, and the key is closed below.
        if unsafe { RegOpenKeyExW(root, path.as_ptr(), 0, KEY_READ, &mut key) } != 0 {
            continue;
        }
        for i in 0.. {
            // The longest name of a value, and its zero.
            let mut name = [0u16; 16384];
            let mut size = name.len() as u32;
            // SAFETY: the size is that of the name, and nothing else is asked.
            if unsafe { RegEnumValueW(key, i, name.as_mut_ptr(), &mut size, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) } != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..size as usize]));
        }
        // SAFETY: it has been opened above, and is not used any more.
        unsafe { RegCloseKey(key) };
    }
    out
}

/// Values of the file and of the order: those come later, and the last one counts.
fn values(text: &str, order: &[(String, String)]) -> Vec<(String, String)> {
    let own = |k: &str| order.iter().any(|(o, _)| o == k);
    let mut out: Vec<_> = ini::values(text).map(|(_, k, v)| (k, v.to_string())).filter(|(k, _)| !own(k)).collect();
    out.extend_from_slice(order);
    out
}

/// Splits what the order says: `--key=value` on one side, and the rest on the other.
pub fn order(args: impl Iterator<Item = String>) -> Result<(Vec<(String, String)>, Vec<String>), String> {
    let (mut given, mut rest) = (vec![], vec![]);
    for a in args {
        match a.strip_prefix("--").map(|a| a.split_once('=')) {
            None => rest.push(a),
            Some(Some((k, v))) if KEYS.iter().any(|s| s.1.contains(&k)) => given.push((k.to_string(), v.trim().to_string())),
            Some(_) => return Err(tf!("unknown option {a}"; a = a)),
        }
    }
    Ok((given, rest))
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Settings {
    pub open: Option<PathBuf>,
    /// Folder of the runner, when it is not next to the editor.
    pub runner: Option<PathBuf>,
    /// The program that is tested, when it is not the one that the maps say.
    pub program: Option<String>,
    /// What draws the window: `opengl`, `directx` or `software`; empty to try them in this order.
    pub graphics: String,
    /// What the agents of AI can do.
    pub agents: crate::agents::Allowed,
    /// What the order said.
    order: Vec<(String, String)>,
}

impl Settings {
    pub fn file() -> Option<PathBuf> {
        std::env::current_exe().ok().and_then(|e| Some(ini::place(e.parent()?, &e.file_stem()?.to_string_lossy())))
    }

    pub fn load(order: Vec<(String, String)>) -> Settings {
        let read = |f: PathBuf| std::fs::read(f).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        Settings::parse(&Settings::file().map(read).unwrap_or_default(), order)
    }

    /// What was said when it was opened.
    pub fn given(&self) -> Vec<(String, String)> {
        self.order.clone()
    }

    /// The same, as its file is now.
    pub fn again(&self) -> Settings {
        Settings::load(self.order.clone())
    }

    /// Where the runner is: next to the editor, unless it is said otherwise.
    pub fn runner_folder(&self) -> PathBuf {
        let own = || std::env::current_exe().ok().and_then(|e| e.parent().map(Into::into)).unwrap_or_default();
        self.runner.clone().unwrap_or_else(own)
    }

    /// The settings of that runner.
    pub fn runner_file(&self) -> PathBuf {
        ini::place(&self.runner_folder(), "runner")
    }

    pub fn parse(text: &str, order: Vec<(String, String)>) -> Settings {
        let mut out = Settings::default();
        for (key, value) in values(text, &order).into_iter().filter(|v| !v.1.is_empty()) {
            match key.as_str() {
                "runner" => out.runner = Some(value.into()),
                "open" => out.open = Some(value.into()),
                "program" => out.program = Some(value),
                "graphics" if value != "auto" => out.graphics = value,
                // What is not understood does not allow anything.
                "agents" => out.agents.off = !yes(&value),
                "agent_run" => out.agents.run = yes(&value),
                "agent_edit" => out.agents.edit = yes(&value),
                "agent_save" => out.agents.save = yes(&value),
                "agent_folders" => out.agents.folders = agents::folders(&value),
                "agent_read_folders" => out.agents.read_folders = agents::folders(&value),
                "agent_options" => out.agents.options = agents::words(&value),
                _ => {}
            }
        }
        out.order = order;
        out
    }
}

/// What is chosen in the window, and what is remembered from one time to the next.
#[derive(Debug, Default)]
pub struct Recent {
    /// Where it is kept; without a file, only while the program is open.
    file: Option<PathBuf>,
    /// Where it comes from, also when it is not written.
    source: Option<PathBuf>,
    /// What the order said is only for this time: it is not written.
    order: Vec<(String, String)>,
    /// The last one first.
    pub suites: Vec<PathBuf>,
    /// Names of the tabs that were left open; a script ends in a point.
    pub tabs: Vec<String>,
    /// The one that was being seen.
    pub test: Option<String>,
    /// Width and height of the window when it does not take the whole screen.
    pub size: Option<[f32; 2]>,
    pub maximized: bool,
    /// The steps in sentences instead of columns.
    pub phrases: bool,
    /// Without the column with the description of each step.
    pub no_description: bool,
    /// The projects are put away, and unfold from a strip.
    pub no_projects: bool,
    /// The same, with the operations that are next to the steps.
    pub no_palette: bool,
    /// Groups of that bar that are folded; nothing while nobody has folded or unfolded any.
    pub folded_operations: Option<Vec<String>>,
    /// The kinds of step that were added last, the last one first.
    pub used_operations: Vec<String>,
    /// Where the columns of the steps begin, as parts of the width.
    pub columns: Vec<f32>,
    /// The same, for the projects of a suite and for the plan of a project.
    pub suite_columns: Vec<f32>,
    pub plan_columns: Vec<f32>,
    /// Without the panel of the right.
    pub no_values: bool,
    /// The spaces, the tabs and the ends of the lines of a script are seen.
    pub invisibles: bool,
    /// In a pause of a run, the window stays where it was.
    pub no_front: bool,
    /// The tests and the scripts of the tree by their names, and not as they are in their lists.
    pub by_name: bool,
    /// Its code, such as `es`; without it, the one of Windows.
    pub language: Option<String>,
    /// Light colours or dark ones; without it, those of Windows.
    pub light: Option<bool>,
    /// Whether there is a later version is looked at once a day.
    pub updates: bool,
    /// Its window does not open by itself.
    pub no_update_window: bool,
    /// The last day that it was, and the later version that there was.
    pub checked: Option<String>,
    pub newest: Option<String>,
    /// How big everything is, in percentage; nothing for the usual size.
    pub zoom: Option<u32>,
}

impl Recent {
    const MOST: usize = 8;

    /// `keep` says whether it can be written.
    pub fn load(file: PathBuf, order: Vec<(String, String)>, keep: bool) -> Recent {
        let mut out = Recent { maximized: true, updates: true, ..Default::default() };
        for (key, value) in values(&std::fs::read_to_string(&file).unwrap_or_default(), &order) {
            let value = value.as_str();
            match key.as_str() {
                "suite" if Path::new(value).is_file() => out.suites.push(value.into()),
                "test" if !value.is_empty() => out.test = Some(value.into()),
                "tab" if !value.is_empty() => out.tabs.push(value.into()),
                "window" => out.size = value.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?])),
                "steps" => out.phrases = value == "sentences",
                "description" => out.no_description = value == "no",
                "projects" => out.no_projects = value == "no",
                "operations" => out.no_palette = value == "no",
                "folded_operations" => out.folded_operations = Some(value.split(',').map(str::trim).filter(|v| !v.is_empty() && *v != "none").map(Into::into).collect()),
                "used_operations" => out.used_operations = value.split(',').map(str::trim).filter(|v| !v.is_empty()).map(Into::into).collect(),
                "columns" => out.columns = value.split_whitespace().filter_map(|n| n.parse().ok()).collect(),
                "suite_columns" => out.suite_columns = value.split_whitespace().filter_map(|n| n.parse().ok()).collect(),
                "plan_columns" => out.plan_columns = value.split_whitespace().filter_map(|n| n.parse().ok()).collect(),
                "values" => out.no_values = value == "no",
                "invisibles" => out.invisibles = yes(value),
                "tree" => out.by_name = value == "name",
                "front" => out.no_front = value == "no",
                "language" => out.language = Some(value.to_lowercase()).filter(|v| v == "en" || lang::all().iter().any(|l| l.code == *v)),
                "theme" => out.light = match value { "light" => Some(true), "dark" => Some(false), _ => None },
                "zoom" => out.zoom = value.parse().ok().filter(|z| (60..=250).contains(z)),
                "updates" => out.updates = value != "no",
                "update_window" => out.no_update_window = value == "no",
                "checked" if !value.is_empty() => out.checked = Some(value.into()),
                "newest" if !value.is_empty() => out.newest = Some(value.into()),
                "maximized" => out.maximized = yes(value),
                _ => {}
            }
        }
        out.source = Some(file.clone());
        out.file = keep.then_some(file);
        out.order = order;
        out
    }

    /// From now on, all is said in the chosen language. Whether it was in another one.
    pub fn speak(&self) -> bool {
        let before = lang::chosen();
        lang::choose(&self.language.clone().unwrap_or_else(of_windows));
        before != lang::chosen()
    }

    /// The file that it is written in, when there is one.
    pub fn source(&self) -> Option<PathBuf> {
        self.file.clone().or_else(|| self.source.clone())
    }

    /// A kind of step that has just been added.
    pub fn use_operation(&mut self, id: &str) {
        self.used_operations.retain(|u| u != id);
        self.used_operations.insert(0, id.into());
        self.used_operations.truncate(crate::steps::FREQUENT);
        self.save();
    }

    pub fn add(&mut self, suite: &Path) {
        let key = real(suite);
        if self.suites.first().is_none_or(|s| real(s) != key) {
            self.test = None;
            self.tabs.clear();
        }
        self.suites.retain(|s| real(s) != key);
        self.suites.insert(0, suite.into());
        self.suites.truncate(Self::MOST);
        self.save();
    }

    /// What is chosen in the window, as the file says it now: somebody has changed it by hand.
    pub fn read_again(&mut self) {
        let Some(file) = &self.file else { return };
        let now = Recent::load(file.clone(), self.order.clone(), false);
        (self.no_palette, self.no_projects, self.no_description) = (now.no_palette, now.no_projects, now.no_description);
        (self.phrases, self.no_values, self.invisibles, self.light, self.no_front, self.by_name) = (now.phrases, now.no_values, now.invisibles, now.light, now.no_front, now.by_name);
        (self.updates, self.no_update_window) = (now.updates, now.no_update_window);
        (self.zoom, self.language) = (now.zoom, now.language);
    }

    /// Each value, with nothing for those that are as usual.
    fn written(&self) -> Vec<(&'static str, Vec<String>)> {
        let when = |on: bool, v: &str| if on { vec![v.to_string()] } else { vec![] };
        let text = |v: &str| when(!v.is_empty(), v);
        let columns = |c: &[f32]| text(&c.iter().map(|c| format!("{c:.3}")).collect::<Vec<_>>().join(" "));
        vec![
            ("language", self.language.clone().into_iter().collect()),
            ("theme", self.light.map(|l| if l { "light" } else { "dark" }.to_string()).into_iter().collect()), ("steps", when(self.phrases, "sentences")), ("description", when(self.no_description, "no")), ("operations", when(self.no_palette, "no")), ("projects", when(self.no_projects, "no")), ("values", when(self.no_values, "no")), ("invisibles", when(self.invisibles, "yes")), ("tree", when(self.by_name, "name")), ("front", when(self.no_front, "no")),
            ("zoom", self.zoom.filter(|z| *z != 100).map(|z| z.to_string()).into_iter().collect()),
            ("updates", when(!self.updates, "no")), ("update_window", when(self.no_update_window, "no")), ("checked", self.checked.clone().into_iter().collect()), ("newest", self.newest.clone().into_iter().collect()),
            ("suite", self.suites.iter().map(|s| s.display().to_string()).collect()), ("tab", self.tabs.clone()), ("test", self.test.clone().into_iter().collect()),
            ("window", self.size.map(|[w, h]| format!("{w}x{h}")).into_iter().collect()), ("maximized", when(!self.maximized, "no")),
            ("folded_operations", self.folded_operations.iter().map(|f| if f.is_empty() { "none".into() } else { f.join(", ") }).collect()),
            ("used_operations", text(&self.used_operations.join(", "))),
            ("columns", columns(&self.columns)), ("suite_columns", columns(&self.suite_columns)), ("plan_columns", columns(&self.plan_columns)),
        ]
    }

    pub fn save(&self) {
        let Some(file) = &self.file else { return };
        let before = ini::begun(file);
        let mut text = before.clone();
        for (key, values) in self.written() {
            let section = KEYS.iter().find(|s| s.1.contains(&key)).map_or("State", |s| s.0);
            // What it says already is left as it was written.
            let now: Vec<&str> = ini::values(&text).filter(|v| v.1 == key).map(|v| v.2).collect();
            if !self.order.iter().any(|o| o.0 == key) && now != values {
                text = ini::with(&text, section, key, &values);
            }
        }
        // Losing it only costs opening the suite by hand.
        if text != before {
            let _ = ini::write(file, &text);
        }
    }
}

/// One of the files, to see and change what it says one by one.
#[derive(Debug, Default, Clone)]
pub struct Choices {
    file: Option<PathBuf>,
    /// What the order said, that goes first and is not written.
    given: Vec<(String, String)>,
    text: String,
}

impl Choices {
    pub fn load(file: Option<PathBuf>, given: Vec<(String, String)>) -> Choices {
        let text = file.as_ref().and_then(|f| std::fs::read(f).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        Choices { file, given, text }
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub fn given(&self, key: &str) -> bool {
        self.given.iter().any(|g| g.0 == key)
    }

    /// What the file says; nothing when it leaves it as usual.
    pub fn written(&self, key: &str) -> Option<String> {
        ini::values(&self.text).filter(|v| v.1 == key && !v.2.is_empty()).last().map(|v| v.2.to_string())
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.given.iter().rev().find(|g| g.0 == key).map(|g| g.1.clone()).or_else(|| self.written(key))
    }

    pub fn is(&self, key: &str, value: &str) -> bool {
        self.get(key).is_some_and(|v| v.eq_ignore_ascii_case(value))
    }

    pub fn set(&mut self, section: &str, key: &str, value: Option<&str>) -> Result<(), String> {
        let file = self.file.clone().ok_or(t!("there is nowhere to keep the settings"))?;
        // Somebody may have written in it meanwhile.
        self.text = ini::begun(&file);
        let text = ini::with(&self.text, section, key, &value.map(String::from).into_iter().collect::<Vec<_>>());
        if text != self.text {
            ini::write(&file, &text).map_err(|e| tf!("{} cannot be written: {e}", file.display(); e = e))?;
            self.text = text;
        }
        Ok(())
    }

    /// Those that the editor uses, when this is its file.
    pub fn settings(&self) -> Settings {
        Settings::parse(&self.text, self.given.clone())
    }
}

/// What a run may leave, as the runner calls it, and what it is.
pub const FORMATS: [(&str, &str); 6] = [
    ("tclog", n!("The log, in the format of TestComplete")), ("html", n!("A report in HTML")), ("junit", n!("JUnit, for Jenkins and others")), ("log", n!("A text with the same as the console")),
    ("tclogx", n!("The .tclogx of TestExecute")), ("htmlx", n!("The .htmlx of TestExecute")),
];

/// Those of a list, in the order of `FORMATS`.
pub fn formats(text: &str) -> Vec<&'static str> {
    let said: Vec<String> = text.split(',').map(|f| f.trim().to_lowercase()).collect();
    let has = |n: &str| said.iter().any(|s| s == n);
    FORMATS.iter().map(|f| f.0).filter(|f| has(f) || has("all") || has("testexecute") && f.ends_with('x')).collect()
}

fn yes(text: &str) -> bool {
    text.eq_ignore_ascii_case("yes")
}

/// Real location in lower case. Without the `\\?\` prefix, so that a missing folder compares too.
fn real(path: &Path) -> PathBuf {
    let full = std::fs::canonicalize(path).or_else(|_| std::path::absolute(path)).unwrap_or_else(|_| path.into());
    let text = full.to_string_lossy().to_lowercase();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    Path::new(text).components().filter(|c| *c != Component::CurDir).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_goes_before_the_file() {
        let given = |a: &[&str]| order(a.iter().map(|a| a.to_string()));
        let (o, rest) = given(&["--theme=light", "a.pjs", "--runner=C:\\b", "First"]).unwrap();
        assert_eq!(rest, ["a.pjs", "First"]);
        assert!(given(&["--nothing=1"]).is_err() && given(&["--theme"]).is_err());
        let s = Settings::parse("[Editor]\nrunner = C:\\a\nopen=x.pjs\nprogram=", o.clone());
        assert_eq!((s.runner, s.open, s.program), (Some("C:\\b".into()), Some("x.pjs".into()), None));
        // And it is not written.
        let file = std::env::temp_dir().join(format!("studio-order-{}.ini", std::process::id()));
        std::fs::write(&file, "[Editor]\r\ntheme=dark\r\n").unwrap();
        let mut r = Recent::load(file.clone(), o, true);
        assert_eq!(r.light, Some(true));
        r.phrases = true;
        r.save();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[Editor]\r\ntheme=dark\r\nsteps=sentences\r\n");
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn the_file_that_comes_with_the_program_is_all_as_usual() {
        let text = include_str!("../OpenGUITestStudio.ini");
        assert_eq!(Settings::parse(text, vec![]), Settings::default());
        assert_eq!(ini::values(text).count(), 0);
        // Everything that can be written in it is explained.
        for (_, keys) in &KEYS[..2] {
            keys.iter().for_each(|k| assert!(text.contains(&format!("\n;{k}=")), "{k}"));
        }
    }

    #[test]
    fn the_last_suites_are_remembered() {
        let dir = std::env::temp_dir().join(format!("studio-recent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let suite = |n: usize| dir.join(format!("{n}.pjs"));
        (0..10).for_each(|n| std::fs::write(suite(n), "").unwrap());
        let file = dir.join("s.ini");
        std::fs::write(&file, "; Mine\r\n[Editor]\r\n; where it is\r\nrunner=C:\\x\r\n").unwrap();
        let mut r = Recent::load(file.clone(), vec![], true);
        assert!(r.suites.is_empty() && r.maximized && r.updates);
        (0..10).for_each(|n| r.add(&suite(n)));
        r.test = Some("A = B".into());
        r.tabs = vec!["Ñ".into(), "Tools.".into()];
        r.add(&dir.join("./9.PJS"));
        (r.size, r.maximized) = (Some([1200.0, 800.5]), false);
        (r.light, r.zoom) = (Some(true), Some(120));
        (r.phrases, r.no_values, r.columns) = (true, true, vec![0.25, 0.5, 0.75]);
        (r.invisibles, r.updates, r.no_update_window, r.no_front, r.by_name) = (true, false, true, true, true);
        (r.suite_columns, r.plan_columns) = (vec![0.5], vec![0.25, 0.75]);
        r.save();
        // What was written by hand stays, and saving again changes nothing.
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("; Mine\r\n[Editor]\r\n; where it is\r\nrunner=C:\\x\r\ntheme=light\r\n"), "{text}");
        r.save();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        std::fs::remove_file(suite(8)).unwrap();
        let again = Recent::load(file.clone(), vec![], false);
        assert_eq!((again.suites.len(), again.test.as_deref(), again.size, again.maximized), (7, Some("A = B"), Some([1200.0, 800.5]), false));
        assert_eq!((again.tabs.join(" "), again.zoom, again.light), ("Ñ Tools.".into(), Some(120), Some(true)));
        assert_eq!((again.phrases, again.no_values, again.columns.as_slice()), (true, true, &[0.25, 0.5, 0.75][..]));
        assert_eq!((again.suite_columns.as_slice(), again.plan_columns.as_slice()), (&[0.5][..], &[0.25, 0.75][..]));
        assert!(again.invisibles && again.no_front && again.by_name && !again.updates && again.no_update_window && text.contains("\r\nupdates=no\r\nupdate_window=no\r\n"));
        // Another suite: that test is not of it. This one is not written.
        let mut again = again;
        again.add(&suite(3));
        assert_eq!((again.suites[0].clone(), again.test.clone(), again.tabs.len()), (suite(3), None, 0));
        assert_eq!(Recent::load(file.clone(), vec![], false).test.as_deref(), Some("A = B"));
        // What somebody changes by hand meanwhile.
        std::fs::write(&file, text.replace("theme=light", "theme=dark").replace("zoom=120", "zoom=90")).unwrap();
        r.read_again();
        assert_eq!((r.light, r.zoom, r.suites.len()), (Some(false), Some(90), 8));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_setting_is_seen_and_changed_alone() {
        let dir = std::env::temp_dir().join(format!("studio-choices-{}", std::process::id()));
        let runner = dir.join("conf/runner.ini");
        let mut new = Choices::load(Some(runner.clone()), vec![]);
        new.set("Run", "max_test", Some("9")).unwrap();
        new.set("Run", "retry", Some("yes")).unwrap();
        assert_eq!(std::fs::read_to_string(&runner).unwrap(), "[Run]\r\nmax_test=9\r\nretry=yes\r\n");
        let mut c = Choices::load(Some(runner.clone()), vec![("retry".into(), "no".into())]);
        assert!(c.is("retry", "no") && c.given("retry") && c.written("retry").as_deref() == Some("yes"));
        c.set("Run", "max_test", None).unwrap();
        assert_eq!((c.get("max_test"), Choices::load(Some(dir.clone()), vec![]).set("Run", "x", Some("1")).is_err()), (None, true));
        assert_eq!((formats("junit, testexecute"), formats("all").len()), (vec!["junit", "tclogx", "htmlx"], 6));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A new version only brings the example: what is chosen goes in a file apart, with its explanations.
    #[test]
    fn the_first_change_begins_from_the_example() {
        let dir = std::env::temp_dir().join(format!("openguitest-example-{}", std::process::id()));
        let file = ini::place(&dir, "OpenGUITestStudio");
        let example = include_str!("../OpenGUITestStudio.ini");
        ini::write(&ini::example(&file), example).unwrap();
        let mut c = Choices::load(Some(file.clone()), vec![]);
        c.set("Editor", "theme", Some("dark")).unwrap();
        let now = std::fs::read_to_string(&file).unwrap();
        assert!(now.contains("theme=dark") && now.contains("; Colours: auto") && Recent::load(file.clone(), vec![], true).light == Some(false));
        assert_eq!(std::fs::read_to_string(ini::example(&file)).unwrap(), example);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
