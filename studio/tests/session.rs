//! Editing a small suite made up for the test.

use openguitest_studio::session::{Place, Problem, Session};
use openguitest_studio::settings::Settings;
use std::path::PathBuf;

const SUITE: &str = include_str!("../../formats/tests/fixture/S.pjs");
const PROJECT: &str = include_str!("../../formats/tests/fixture/P.mds");
const LIST: &str = include_str!("../../formats/tests/fixture/K.tcKDT");
const TEST: &str = include_str!("../../formats/tests/fixture/First.tcKDTest");

struct Fixture {
    dir: PathBuf,
    session: Session,
}

impl Fixture {
    fn new(name: &str, read_only: bool) -> Fixture {
        let dir = std::env::temp_dir().join(format!("openguitest-studio-{name}-{}", std::process::id()));
        for (file, text) in [("S/S.pjs", SUITE), ("P/P.mds", PROJECT), ("P/K/K.tcKDT", LIST), ("P/K/First.tcKDTest", TEST)] {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text.replace('\n', "\r\n")).unwrap();
        }
        let mut permissions = dir.join("P/K/First.tcKDTest").metadata().unwrap().permissions();
        permissions.set_readonly(read_only);
        std::fs::set_permissions(dir.join("P/K/First.tcKDTest"), permissions).unwrap();
        let mut session = Session::new(Settings::default());
        session.open_suite(&dir.join("S/S.pjs")).unwrap();
        session.open_test(&dir.join("P/K/First.tcKDTest")).unwrap();
        Fixture { dir, session }
    }
    fn test(&self) -> PathBuf {
        self.dir.join("P/K/First.tcKDTest")
    }
    fn delay(&self) -> Place {
        Place::Step(self.test(), vec![0], 0)
    }
    fn on_disk(&self, file: &str) -> String {
        std::fs::read_to_string(self.dir.join(file)).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn edits_are_saved_undone_and_redone_across_files() {
    let mut f = Fixture::new("edit", false);
    let (delay, who, enabled) = (f.delay(), Place::ItemParameter(0, vec![0, 0], 0), Place::ItemEnabled(0, vec![0, 0]));
    assert_eq!(f.session.field(&who).unwrap().value, "A & B");
    f.session.set(&delay, "500").unwrap();
    f.session.set(&who, "<C>").unwrap();
    f.session.set(&enabled, "False").unwrap();
    assert!(f.session.set(&delay, "half").is_err());
    assert_eq!(f.session.modified().len(), 2);
    assert!(f.on_disk("P/K/First.tcKDTest").contains("2000"));

    assert_eq!(f.session.save_all(), Ok(2));
    assert_eq!(f.on_disk("P/K/First.tcKDTest"), TEST.replace('\n', "\r\n").replace("2000", "500"));
    let expected = PROJECT.replace('\n', "\r\n").replace("A &amp; B", "&lt;C&gt;")
        .replace(r#"name="First" key="{F}" group="False" enabled="True""#, r#"name="First" key="{F}" group="False" enabled="False""#);
    assert_eq!(f.on_disk("P/P.mds"), expected);

    for _ in 0..3 {
        f.session.undo().unwrap();
    }
    assert!(f.session.undo().is_none());
    assert_eq!(f.session.field(&delay).unwrap().value, "2000");
    assert_eq!(f.session.field(&who).unwrap().value, "A & B");
    f.session.redo().unwrap();
    assert_eq!(f.session.field(&delay).unwrap().value, "500");
    f.session.undo().unwrap();
    f.session.save_all().unwrap();
    assert_eq!(f.on_disk("P/P.mds"), PROJECT.replace('\n', "\r\n"));
}

#[test]
fn read_only_files_cannot_be_changed() {
    let mut f = Fixture::new("closed", true);
    let place = f.delay();
    assert!(f.session.set(&place, "500").unwrap_err().contains("read-only"));
    assert!(f.session.modified().is_empty());
    assert!(matches!(f.session.save(&f.test(), true), Err(Problem::Other(_))));
}

#[test]
fn changes_made_by_others_are_noticed() {
    let mut f = Fixture::new("others", false);
    let place = f.delay();
    f.session.set(&place, "500").unwrap();
    std::fs::write(f.test(), TEST.replace("2000", "3000")).unwrap();
    assert_eq!(f.session.save_all(), Err(Problem::ChangedOnDisk(f.test())));
    assert!(f.on_disk("P/K/First.tcKDTest").contains("3000"));
    f.session.reload(&f.test()).unwrap();
    assert_eq!(f.session.field(&place).unwrap().value, "3000");
    assert!(!f.session.can_undo() && f.session.modified().is_empty());
}

#[test]
fn the_program_is_the_one_that_the_projects_open() {
    let dir = std::env::temp_dir().join(format!("openguitest-program-{}", std::process::id()));
    let process = |name: &str, inside: usize| {
        let child = "<Child Name=\"x\" Key=\"{0}\"/>".repeat(inside);
        format!("<Child Name=\"{name}\" Key=\"{{1}}\"><Properties><Property Name=\"ProcessName\"><Value Value=\"{name}\"/></Property></Properties><Children>{child}</Children></Child>")
    };
    // The browser has more controls than any of the others.
    let map = format!("<Root><Nodes Name=\"NameMapping\"><Children>{}{}{}</Children></Nodes><LogicalNodes/></Root>", process("Tested", 2), process("browser", 9), process("Other", 1));
    let apps = |files: &[&str]| format!("<Root><children>{}</children></Root>", files.iter().map(|f| format!(
        "<child key=\"{{{f}}}\"><config nodeName=\"A\"><runModeParams activeRunMode=\"Simple\"><param name=\"Simple\" fileName=\"{f}\" filePath=\"\" parameters=\"\" workFolder=\"\"/></runModeParams></config></child>")).collect::<String>());
    let write = |file: &str, text: &str| {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    for p in ["P", "Q"] {
        write(&format!("{p}/{p}.mds"), &format!("<Root key=\"{{{p}}}\"><children><child name=\"Map\" key=\"{{4}}\" path=\"Map.tcNM\"/><child name=\"TestedApps\" key=\"{{7}}\" path=\"Apps.tcTAs\"/></children></Root>"));
        write(&format!("{p}/Map.tcNM"), &map);
    }
    write("S/S.pjs", "<Root><children><child name=\"P\" key=\"{1}\" path=\"..\\P\\P.mds\"/><child name=\"Q\" key=\"{2}\" path=\"..\\Q\\Q.mds\"/></children><testItems><children><testItem key=\"{1}\" enabled=\"True\"/><testItem key=\"{2}\" enabled=\"True\"/></children></testItems></Root>");
    let program = |own: &[&str], other: &[&str], settings: Settings| {
        write("P/Apps.tcTAs", &apps(own));
        write("Q/Apps.tcTAs", &apps(other));
        let mut s = Session::new(settings);
        s.open_suite(&dir.join("S/S.pjs")).unwrap();
        let p = &s.suite.as_ref().unwrap().projects;
        s.program(0).unwrap_or_else(|| panic!("{:?}", p.iter().map(|p| (&p.name, &p.maps, p.extras.len(), &p.problems)).collect::<Vec<_>>()))
    };
    let usual = Settings::default;
    let mut forced = usual();
    forced.program = Some("Forced".into());
    // Its own, though it opens a console and a script too; then, that of another project; and then, only the map.
    assert_eq!(program(&["cmd.exe", "browser.bat", "TESTED.exe"], &["Other.exe"], usual()), "Tested");
    assert_eq!(program(&["cmd.exe"], &["Other.exe"], usual()), "Other");
    assert_eq!(program(&["cmd.exe"], &[], usual()), "browser");
    assert_eq!(program(&["Tested.exe"], &[], forced), "Forced");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_project_has_scripts_of_its_language() {
    use openguitest_studio::languages::Language;
    let dir = std::env::temp_dir().join(format!("openguitest-language-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new(Settings::default());
    let suite = s.create_suite(Some(&dir), "S", &[]).unwrap();
    let project = dir.join("S").join("S.mds");
    for (language, name, begins) in [(None, "A.sd", "procedure"), (Some(Language::JavaScript), "B.js", "function"), (Some(Language::JScript), "C.sj", "function"), (Some(Language::VBScript), "D.svb", "Sub"), (Some(Language::Python), "E.py", "def")] {
        // The project is changed by hand: here they are made of DelphiScript.
        let text = std::fs::read_to_string(&project).unwrap();
        let at = text.find("<config language=\"").unwrap() + 18;
        std::fs::write(&project, format!("{}{}{}", &text[..at], Language::id(language), &text[at + 38..])).unwrap();
        s.open_suite(&suite).unwrap();
        assert_eq!(s.suite.as_ref().unwrap().projects[0].language, language);
        let file = s.create_script(0, &name[..1], &dir.join("S").join("Script"), None).unwrap();
        assert!(file.ends_with(name) && s.script_text(&file).unwrap().trim_start_matches('\u{feff}').starts_with(begins), "{}", file.display());
        let test = s.create_test(0, &format!("T{}", &name[..1]), &dir.join("S").join("KeywordTests"), None, None).unwrap();
        s.insert_steps(&test, &[], 0, &openguitest_studio::steps::create("message", &Default::default()).unwrap()).unwrap();
        s.save_all().map_err(|_| "not saved").unwrap();
        let written = std::fs::read_to_string(&test).unwrap();
        assert!(written.contains(Language::id(language)) && (language.is_none() || !written.contains(Language::id(None))), "{written}");
    }
    // One of another language does not go in.
    std::fs::write(dir.join("Loose.sj"), "function x() {}").unwrap();
    assert!(s.add_part(0, openguitest_studio::suite::ListKind::Scripts, &dir.join("Loose.sj")).unwrap_err().contains("JScript"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The suite that is read while the window opens is the one that is opened, and only once.
#[test]
fn a_suite_is_read_before_it_is_opened() {
    let f = Fixture::new("before", false);
    let suite = f.dir.join("S/S.pjs");
    openguitest_studio::session::read_before(&suite);
    // The one that was asked for, although another one is opened: that one is read as always.
    let mut s = Session::new(Settings::default());
    assert!(s.open_suite(&f.dir.join("S/None.pjs")).is_err());
    openguitest_studio::session::read_before(&suite);
    s.open_suite(&suite).unwrap();
    assert_eq!(s.suite.as_ref().unwrap().projects.len(), 1);
    // Later it is read again, with what there is then.
    std::fs::remove_file(&suite).unwrap();
    assert!(s.open_suite(&suite).is_err());
}
