//! A suite in the format of TestComplete 11 and before, with what each of its files has, and how it ends: `fixture/old` and `fixture/converted`. The same with one of 12, in
//! `fixture/old12` and `fixture/converted12`.

use openguitest_formats::convert::{Report, convert, file, is_old_file, suite_of};
use openguitest_formats::namemap::Map;
use openguitest_formats::suite::Suite;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture").join(name)
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().flat_map(|e| {
        let p = e.unwrap().path();
        if p.is_dir() { files(&p) } else { vec![p] }
    }).collect();
    all.sort();
    all
}

/// A folder of its own, that goes away.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let p = std::env::temp_dir().join(format!("openguitest-convert-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Place(p)
    }

    /// A copy of the old suite, where things can be changed.
    fn old(name: &str) -> Place {
        let p = Place::new(name);
        for f in files(&fixture("old")) {
            let to = p.0.join("old").join(f.strip_prefix(fixture("old")).unwrap());
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(f, to).unwrap();
        }
        p
    }

    fn convert(&self) -> Result<Report, String> {
        let mut n = 0;
        convert(&self.0.join("old/Shop.pjs"), &self.0.join("new"), &mut || {
            n += 1;
            format!("{{{n:08X}-1111-4000-8000-000000000000}}")
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn an_old_suite_is_converted_in_a_copy() {
    let p = Place::old("whole");
    let report = p.convert().unwrap();
    let names = |folder: &Path| files(folder).iter().map(|f| f.strip_prefix(folder).unwrap().to_path_buf()).collect::<Vec<_>>();
    assert_eq!(names(&p.0.join("new")), names(&fixture("converted")));
    for f in names(&fixture("converted")) {
        let (done, wanted) = (std::fs::read(p.0.join("new").join(&f)).unwrap(), std::fs::read(fixture("converted").join(&f)).unwrap());
        assert_eq!(String::from_utf8_lossy(&done), String::from_utf8_lossy(&wanted), "{}", f.display());
    }
    // The original is as it was.
    for f in names(&fixture("old")) {
        assert_eq!(std::fs::read(p.0.join("old").join(&f)).unwrap(), std::fs::read(fixture("old").join(&f)).unwrap(), "{}", f.display());
    }
    assert!(!report.whole() && report.written == p.0.join("new/Shop.pjs") && (report.files, report.converted.len()) == (18, 13));
    assert_eq!(report.left.iter().map(|l| l.0.as_path()).collect::<Vec<_>>(), [Path::new(r"Shop\KeywordTests\Strange.tcKDTest")], "a step that is not known");
    assert_eq!(report.unproven, [Path::new(r"Shop\NameMapping\NameMapping.tcNM")]);
    assert_eq!(report.missing, [(p.0.join("Other/Other.mds"), "Shop.pjs".into()), (r"Shop\Stores\Files\bill.txt".into(), r"Shop\Stores\Files.tcFiles".into())]);
    // All that is not in the new files is said.
    assert_eq!(report.lost.keys().collect::<Vec<_>>(), [
        "Variables/Type {00000063-0000-4000-8000-000000000000}, that stays as it was", "child list/*/config/runmodeparams/java/fixedversion", "child list/item2", "data/children/*/type info", "files", "folders/*/description", "settings",
        "test data",
    ]);
    let told = report.told();
    assert_eq!(told.iter().map(|t| t.1.len()).collect::<Vec<_>>(), [13, 1, 1, 2, 1, 8], "{told:?}");
}

/// Those of TestComplete 12 are only brought up to date.
#[test]
fn a_suite_of_12_is_brought_up_to_date() {
    let p = Place::new("twelve");
    let report = convert(&fixture("old12/Tea.pjs"), &p.0.join("new"), &mut || unreachable!("all its keys are there")).unwrap();
    for f in files(&fixture("converted12")) {
        let name = f.strip_prefix(fixture("converted12")).unwrap();
        let done = std::fs::read_to_string(p.0.join("new").join(name)).unwrap();
        assert_eq!(done, std::fs::read_to_string(&f).unwrap(), "{}", name.display());
    }
    assert!(report.whole() && (report.files, report.converted.len(), report.unproven.len()) == (9, 7, 1), "{report:?}");
    assert_eq!(report.lost.keys().collect::<Vec<_>>(), ["Nodes/*/ParallelWalk", "Nodes/*/TypeInfo", "extender"]);
}

/// A map that says something that is not known how to write stays as it was.
#[test]
fn a_map_with_more_than_it_is_known_is_left() {
    let id = &mut || String::new();
    let read = |f: &str| std::fs::read_to_string(fixture(f)).unwrap();
    let (new, old) = (read("old12/NameMapping.tcNM"), read("old/Shop/NameMapping/NameMapping.tcNM"));
    let of = |text: &str, id: &mut dyn FnMut() -> String| file(Path::new("N.tcNM"), text, id);
    assert!(of(&new, id).unwrap().unwrap().unproven && of(&old, id).unwrap().unwrap().unproven);
    assert!(of(&new.replace("Cookie=\"15\" PropertyType=\"0\"", "Cookie=\"15\" PropertyType=\"1\""), id).unwrap_err().contains("variable"));
    assert!(of(&new.replace("</Storages>", "<Child1 Name=\"Other\" /></Storages>"), id).unwrap_err().contains("configurations"));
    assert!(of(&new.replace("Type=\"0\" Value=\"1\"", "Type=\"3\" Value=\"1\""), id).unwrap_err().contains("type"));
    assert!(of(&old.replacen("name=\"cookie\" type=\"I\" value=\"3\"", "name=\"cookie\" type=\"I\" value=\"77\"", 1), id).unwrap_err().contains("value"));
    assert!(of(&read("Map.tcNM"), id).unwrap().is_none());
}

/// It is read as any other, also without the settings that TestComplete would add.
#[test]
fn what_is_converted_is_read() {
    let suite = Suite::load(&fixture("converted/Shop.pjs")).unwrap();
    assert_eq!(suite.projects.iter().map(|p| (&*p.name, p.enabled)).collect::<Vec<_>>(), [("Other", false), ("Shop", true)]);
    let shop = &suite.projects[1];
    assert!(shop.problems.is_empty(), "{:?}", shop.problems);
    assert_eq!(shop.keywords.iter().map(|k| &*k.name).collect::<Vec<_>>(), ["Buy", "Open", "Sell", "Strange"]);
    for (map, alias) in [("converted/Shop/NameMapping/NameMapping.tcNM", "Aliases.Till.Main"), ("converted12/NameMapping.tcNM", "Aliases.Kettle")] {
        let map = Map::load(&fixture(map)).unwrap();
        let last = map.objects.last().unwrap();
        assert_eq!((&*last.alias, last.criteria.len()), (alias, 2));
    }
    assert_eq!(shop.scripts.iter().map(|s| (&*s.name, s.folder.len())).collect::<Vec<_>>(), [("Kitchen", 1), ("Bar", 0)]);
    assert_eq!(shop.items.iter().map(|i| (&*i.name, i.children.len(), i.parameters.len())).collect::<Vec<_>>(), [("Group", 1, 0), ("Tea", 0, 2)]);
    assert_eq!(shop.variables.iter().map(|v| (&*v.name.value, &*v.field.value)).filter(|v| v.0 != "Prices").collect::<Vec<_>>(), [("Total", "2.5"), ("Waiter", "<Ana>"), ("Nothing", "")]);
    assert!(shop.properties.iter().any(|p| p.known.id == "Playback_ErrHandling_OnError" && p.field.value == "1"));
}

#[test]
fn a_copy_never_goes_over_something() {
    let p = Place::old("over");
    std::fs::create_dir(p.0.join("new")).unwrap();
    std::fs::write(p.0.join("new/mine.txt"), "mine").unwrap();
    assert!(p.convert().unwrap_err().contains("not empty"));
    assert_eq!(files(&p.0.join("new")).len(), 1);
    let id = &mut || String::new();
    let suite = p.0.join("old/Shop.pjs");
    for inside in ["old/new", "old/Shop/new", "OLD/../old/new"] {
        assert!(convert(&suite, &p.0.join(inside), id).unwrap_err().contains("inside"), "{inside}");
    }
    // One whose name begins in the same way is another folder.
    assert!(convert(&suite, &p.0.join("old2"), id).is_ok());
    assert!(convert(&p.0.join("old2/Shop.pjs"), &p.0.join("again"), id).unwrap().converted.is_empty(), "only what could not be converted is old");
    let now = fixture("converted12/Tea.pjs");
    assert!(convert(&now, &p.0.join("now"), id).unwrap_err().contains("already") && !p.0.join("now").exists());
    assert!(convert(&p.0.join("old/Shop/Script/Bar.sd"), &p.0.join("again2"), id).is_err() && !p.0.join("again2").exists());
}

#[test]
fn what_is_out_of_the_folder_is_said() {
    let p = Place::old("out");
    std::fs::create_dir(p.0.join("Other")).unwrap();
    std::fs::write(p.0.join("Other/Other.mds"), "<Root><children /></Root>").unwrap();
    std::fs::create_dir_all(p.0.join("old/.git")).unwrap();
    std::fs::write(p.0.join("old/.git/HEAD"), "x").unwrap();
    let report = p.convert().unwrap();
    assert_eq!(report.outside, [(p.0.join("Other/Other.mds"), PathBuf::from("Shop.pjs"))]);
    assert_eq!((report.missing.len(), &*report.skipped), (1, &[PathBuf::from(".git")][..]));
    assert!(!p.0.join("new/.git").exists());
}

#[test]
fn a_file_that_cannot_be_read_stays_as_it_was() {
    let p = Place::old("broken");
    let broken = "<?xml version=\"1.0\"?>\n<!DOCTYPE Nodes [\n]>\n<Nodes version=\"1\">\n\t<Node name=\"root\">\n</Nodes>\n";
    std::fs::write(p.0.join("old/Shop/Script/Script.tcScript"), broken).unwrap();
    let report = p.convert().unwrap();
    assert!(report.left.iter().any(|l| l.0 == Path::new(r"Shop\Script\Script.tcScript")), "{:?}", report.left);
    assert_eq!(std::fs::read_to_string(p.0.join("new/Shop/Script/Script.tcScript")).unwrap(), broken);
}

#[test]
fn old_files_are_recognised() {
    let old = fixture("old");
    assert!(is_old_file(&old.join("Shop.pjs")) && is_old_file(&old.join("Shop/Shop.mds")));
    assert!(!is_old_file(&fixture("converted/Shop.pjs")) && !is_old_file(&old.join("Shop/Script/Bar.sd")) && !is_old_file(&old.join("none.pjs")));
    assert_eq!(suite_of(&old.join("Shop/Shop.mds")), Some(old.join("Shop.pjs")));
    assert_eq!(suite_of(&fixture("P.mds")), None);
    // What is already right is not touched, nor is a test of now.
    let id = &mut || String::new();
    for f in ["Shop.pjs", "Shop/Shop.mds", "Shop/KeywordTests/Sell.tcKDTest"] {
        assert!(file(Path::new(f), &std::fs::read_to_string(fixture("converted").join(f)).unwrap(), id).unwrap().is_none(), "{f}");
    }
}

/// Changes a file of a copied suite.
fn change(file: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains(from), "{from}");
    std::fs::write(file, text.replacen(from, to, 1)).unwrap();
}

fn nothing() -> impl FnMut() -> String {
    || "{NEW}".into()
}

/// The logs are `Nodes` too, whatever the version. They stay with the original.
#[test]
fn the_logs_are_not_of_the_suite() {
    let p = Place::old("logs");
    let log = "<!DOCTYPE Nodes [\n]>\n<Nodes version=\"1\" />";
    for f in ["Log/Shop.pjs.tcLogs", "Log/1_1_2027/Description.tcLog", "Shop/Log/Shop.mds.tcLogs", "Shop/Shop.mds.tcLS", "Shop/Visualizer/a.tcVis"] {
        for home in ["old", "now"] {
            let f = p.0.join(home).join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, log).unwrap();
        }
    }
    let report = p.convert().unwrap();
    assert_eq!((report.converted.len(), report.left.len()), (13, 1), "{:?}", report.left);
    assert_eq!(report.skipped, [PathBuf::from("Log"), PathBuf::from(r"Shop\Log")]);
    assert!(!p.0.join("new/Log").exists() && p.0.join("new/Shop/Visualizer/a.tcVis").exists() && p.0.join("new/Shop/Shop.mds.tcLS").exists());
    // One of now is still already right.
    std::fs::copy(fixture("converted12/Tea.pjs"), p.0.join("now/Tea.pjs")).unwrap();
    assert!(convert(&p.0.join("now/Tea.pjs"), &p.0.join("other"), &mut nothing()).unwrap_err().contains("already"));
}

#[test]
fn a_file_in_another_encoding_is_said() {
    let p = Place::old("encoding");
    let utf16 = |f: &str, mark: bool| {
        let f = p.0.join("old").join(f);
        let text = std::fs::read_to_string(&f).unwrap();
        let bytes: Vec<u8> = mark.then_some(0xFEFF).into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
        std::fs::write(f, bytes).unwrap();
    };
    utf16("Shop/Events/Events.tcAX", true);
    utf16("Shop/Stores/Stores.tcStores", false);
    std::fs::write(p.0.join("old/Shop/KeywordTests/Buy.tcKDTest"), b"<Root a=\"caf\xe9\" />").unwrap();
    let report = p.convert().unwrap();
    let why: Vec<_> = report.left.iter().filter(|l| l.1.contains("UTF-8")).map(|l| l.0.to_str().unwrap()).collect();
    assert_eq!(why, [r"Shop\Events\Events.tcAX", r"Shop\KeywordTests\Buy.tcKDTest", r"Shop\Stores\Stores.tcStores"]);
    assert!(!report.whole());
}

/// A path that leads to the original would change it from the copy.
#[test]
fn the_copy_never_leads_to_the_original() {
    let p = Place::old("paths");
    let old = p.0.join("old");
    let whole = old.display().to_string();
    change(&old.join("Shop.pjs"), r"Shop\Shop.mds", r"..\OLD\Shop\Shop.mds");
    change(&old.join("Shop/Shop.mds"), r"Script\Script.tcScript", &format!(r"{}\Shop\Script\Script.tcScript", whole.to_uppercase()));
    change(&old.join("Shop/Stores/Files.tcFiles"), r"Files\menu.txt", &format!(r"{whole}\Shop\Stores\Files\menu.txt"));
    change(&old.join("Shop/TestedApps/TestedApps.tcTAs"), "C:/Shop/bin", &format!("{whole}/bin"));
    // One that is already right is looked at too.
    let data = format!("<?xml version=\"1.0\"?>\n<Root signature=\"{{B9D9273E-7266-43E0-BF02-97F168593604}}\" version=\"15.0\"><Variables><Variable><DefValue><ConnectionInfo FileName=\"{whole}\\Shop\\data.csv\" /></DefValue></Variable></Variables></Root>");
    std::fs::write(old.join("Shop/KeywordTests/Buy.tcKDTest"), data).unwrap();
    std::fs::create_dir(p.0.join("Other")).unwrap();
    std::fs::write(p.0.join("Other/Other.mds"), "<Root><children /></Root>").unwrap();
    change(&old.join("Shop.pjs"), r"..\Other\Other.mds", &format!(r"{}\Other\Other.mds", p.0.display()));
    let report = p.convert().unwrap();
    let new = |f: &str| std::fs::read_to_string(p.0.join("new").join(f)).unwrap();
    assert!(new("Shop.pjs").contains("path=\"Shop\\Shop.mds\""));
    assert!(new("Shop/Shop.mds").contains("path=\"Script\\Script.tcScript\""));
    assert!(new("Shop/Stores/Files.tcFiles").contains("FileName=\"Files\\menu.txt\""));
    assert!(new("Shop/KeywordTests/Buy.tcKDTest").contains("FileName=\"..\\data.csv\""));
    assert!(new("Shop/TestedApps/TestedApps.tcTAs").contains(&format!("filePath=\"{}\\bin\\\"", p.0.join("new").display())));
    assert_eq!(report.pointed.len(), 5, "{:?}", report.pointed);
    for f in files(&p.0.join("new")) {
        let text = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).to_lowercase();
        assert!(!text.contains(&format!("{}\\", whole.to_lowercase())), "{}", f.display());
    }
    assert_eq!(report.outside, [(p.0.join("Other/Other.mds"), PathBuf::from("Shop.pjs"))], "the copy still has it, and it is said");
    let suite = Suite::load(&report.written).unwrap();
    assert!(suite.projects.iter().any(|s| s.path == p.0.join("new/Shop/Shop.mds")) && suite.projects.iter().any(|s| s.path == p.0.join("Other/Other.mds")));
}

#[test]
fn a_test_in_one_line_is_converted() {
    let of = |text: &str| file(Path::new("T.tcKDTest"), text, &mut nothing());
    let root = "<Root signature=\"{B9D9273E-7266-43E0-BF02-97F168593604}\" version=\"12.0\">";
    let text = of(&format!("{root}<Variables Version=\"3\" /><TestData Key=\"{{1}}\" /><Parameters Key=\"{{2}}\" /></Root>")).unwrap().unwrap().text;
    assert_eq!(text, format!("{}<TestData Key=\"{{1}}\" /><Parameters Key=\"{{2}}\" /></Root>", root.replace("12.0", "15.0")));
    // Two changes of the same place are not possible in a right one.
    let twice = "<Variable Type=\"{123F0C0F-44B4-4BAF-B0E6-F3F89FD873B5}\"><Variable><DefValue StrValue=\"4100\" /></Variable></Variable>";
    let nested = twice.replace("<Variable><", "<Variable Type=\"{123F0C0F-44B4-4BAF-B0E6-F3F89FD873B5}\"><");
    assert!(of(&format!("{root}<Variables Version=\"3\">{nested}</Variables></Root>")).is_err());
}

/// What a file says of its own size is not believed.
#[test]
fn sizes_that_are_not_true_take_nothing() {
    let p = Place::old("sizes");
    let project = p.0.join("old/Shop/Shop.mds");
    change(&project, "name=\"rowcount\" type=\"I\" value=\"3\"/>\n\t\t\t\t\t</Node>", "name=\"rowcount\" type=\"I\" value=\"4000000000\"/>\n\t\t\t\t\t</Node>");
    change(&project, "name=\"columncount\" type=\"I\" value=\"2\"", "name=\"columncount\" type=\"I\" value=\"4000000000\"");
    change(&project, "name=\"colcount\" type=\"I\" value=\"2\"", "name=\"colcount\" type=\"I\" value=\"4000000000\"");
    let report = p.convert().unwrap();
    assert!(report.lost.contains_key("settings/clrbridge_selectedcomponents"), "{:?}", report.lost.keys());
    let text = std::fs::read_to_string(p.0.join("new/Shop/Shop.mds")).unwrap();
    assert!(text.contains("<Row No=\"2\" Cell1=\"3\" />") && text.len() < 100_000);
    // Nor when it is read.
    let suite = Suite::load(&report.written).unwrap();
    let table = suite.projects.iter().flat_map(|p| &p.variables).find_map(|v| v.inside.clone()).unwrap();
    assert!(table.rows.is_empty() && table.wrong.unwrap().contains("4000000000"));
}

/// What is out of the size that a table says is not of it, and is not lost without a word.
#[test]
fn the_cells_out_of_a_table_are_said() {
    let p = Place::old("cells");
    change(&p.0.join("old/Shop/Shop.mds"), "name=\"rowcount\" type=\"I\" value=\"3\"/>\n\t\t\t\t\t</Node>", "name=\"rowcount\" type=\"I\" value=\"1\"/>\n\t\t\t\t\t</Node>");
    let report = p.convert().unwrap();
    assert!(report.lost.contains_key("variables/*/*/defvalue/item1_2"), "{:?}", report.lost.keys());
    let text = std::fs::read_to_string(p.0.join("new/Shop/Shop.mds")).unwrap();
    assert!(text.contains("<Row No=\"0\"") && !text.contains("<Row No=\"2\""));
}

/// Only a run is left behind: a project that is in `Log`, or next to a log, is of the suite.
#[test]
fn a_folder_of_logs_with_something_of_the_suite_is_copied() {
    let p = Place::old("mixed");
    let old = p.0.join("old");
    let write = |f: &str, text: &str| {
        std::fs::create_dir_all(old.join(f).parent().unwrap()).unwrap();
        std::fs::write(old.join(f), text).unwrap();
    };
    write("Shop/Shop.mds.tcLogs", "x");
    write("Shop/Script/Description.tcLog", "x");
    write("Log/Shop.pjs.tcLogs", "x");
    write("Log/1/Description.tcLog", "x");
    write("Log/1/bill.txt", "x");
    write("Log/Tools/Tools.mds", "<Root version=\"15.0\"><children /></Root>");
    change(&old.join("Shop/Stores/Files.tcFiles"), r"Files\bill.txt", r"..\..\Log\1\bill.txt");
    change(&old.join("Shop.pjs"), r"..\Other\Other.mds", r"Log\Tools\Tools.mds");
    let report = p.convert().unwrap();
    assert_eq!(report.skipped, [PathBuf::from(r"Log\1")]);
    for f in ["Log/Tools/Tools.mds", "Log/Shop.pjs.tcLogs", "Shop/Shop.mds", "Shop/Script/Bar.sd"] {
        assert!(p.0.join("new").join(f).exists(), "{f}");
    }
    assert!(report.missing.is_empty(), "{:?}", report.missing);
    assert_eq!(report.outside, [(PathBuf::from(r"Log\1\bill.txt"), PathBuf::from(r"Shop\Stores\Files.tcFiles"))], "it is named, and it is not in the copy");
}

/// The rest of the paths that could lead to the original, and what is only said.
#[test]
fn the_other_paths_lead_to_the_copy_too() {
    let p = Place::old("ways");
    let old = p.0.join("old");
    let (whole, new) = (old.display().to_string(), p.0.join("new").display().to_string());
    let write = |f: &str, text: String| {
        std::fs::create_dir_all(old.join(f).parent().unwrap()).unwrap();
        std::fs::write(old.join(f), text).unwrap();
    };
    change(&old.join("Shop/TestedApps/TestedApps.tcTAs"), "C:/Shop/bin", r"..\..\..\Old\bin");
    let table = |at: &str| format!("<Root><Table Name=\"T\"><Source ConnectionString=\"Provider=X;Data Source={at}\\small.mdb;Password=a\" /></Table></Root>");
    write("Shop/Stores/DB/One.tcBTable", table(&whole.to_uppercase()));
    write("Shop/Stores/DB/Four.tcBTable.dbt", table(&whole));
    write("Shop/Stores/DB/Two.tcBTable", table(r"..\..\..\..\Old\data"));
    write("Shop/Stores/DB/Three.tcBTable", table(&format!("{whole}2")));
    write("Shop/Scenarios.tcTestCases", format!("<Scenarios><Feature Path=\"{whole}\\Shop\\a.feature\" /></Scenarios>"));
    write("Shop/a.feature", "Feature: A\n".into());
    write("menu.txt", "Tea".into());
    change(&old.join("Shop/Stores/Files.tcFiles"), r"Files\menu.txt", &format!(r"{whole}\menu.txt"));
    write("Shop/Set.tcIRIS", "<Root><data><item><image imageFileName=\"..\\..\\Old\\Shop\\Data\\a.png\" /></item></data></Root>".into());
    let data = format!("<Root signature=\"{{B9D9273E-7266-43E0-BF02-97F168593604}}\" version=\"15.0\"><Step Text=\"{whole}\\a.txt\" /><DefValue><ConnectionInfo ConnectionString=\"Extended Properties=&quot;Dbname={whole}\\b.fdb&quot;\" /></DefValue></Root>");
    write("Shop/KeywordTests/Buy.tcKDTest", data);
    write("Shop/Script/Bar.js", format!("// {}\nvar a = \"{}\\\\x\", b = '{}/y', c = '{whole}2', d = '{whole}.old';", whole.to_uppercase(), whole.replace('\\', "\\\\"), whole.replace('\\', "/")));
    let report = p.convert().unwrap();
    let read = |f: &str| std::fs::read_to_string(p.0.join("new").join(f)).unwrap();
    assert!(read("Shop/TestedApps/TestedApps.tcTAs").contains(r#"filePath="..\..\bin\""#), "{}", read("Shop/TestedApps/TestedApps.tcTAs"));
    assert!(read("Shop/Stores/DB/One.tcBTable").contains(&format!("Data Source={new}\\small.mdb;Password=a")));
    assert!(read("Shop/Stores/DB/Four.tcBTable.dbt").contains(&format!("Data Source={new}\\small.mdb")), "{}", read("Shop/Stores/DB/Four.tcBTable.dbt"));
    assert!(read("Shop/Stores/DB/Three.tcBTable").contains(&format!("Data Source={whole}2\\small.mdb")), "it is another folder");
    assert!(read("Shop/Stores/Files.tcFiles").contains(r#"FileName="..\..\menu.txt""#));
    assert!(read("Shop/Scenarios.tcTestCases").contains("Path=\"a.feature\""));
    assert!(read("Shop/Set.tcIRIS").contains(r#"imageFileName="Data\a.png""#));
    assert!(read("Shop/KeywordTests/Buy.tcKDTest").contains(&format!("Dbname={new}\\b.fdb")));
    // What somebody wrote, and a connection that begins where nobody knows, stay and are said.
    assert_eq!(report.written_in, [(PathBuf::from(r"Shop\KeywordTests\Buy.tcKDTest"), 1), (PathBuf::from(r"Shop\Script\Bar.js"), 3), (PathBuf::from(r"Shop\Stores\DB\Two.tcBTable"), 1)]);
    assert_eq!(read("Shop/Script/Bar.js"), std::fs::read_to_string(old.join("Shop/Script/Bar.js")).unwrap());
    assert!(!Report { written_in: vec![("a".into(), 1)], ..Report::default() }.whole());
}

#[test]
fn a_file_that_is_too_deep_is_left() {
    let id = &mut nothing();
    for deep in [500, 50_000] {
        let nodes = |name: &str| format!("<!DOCTYPE Nodes [\n]>\n<Nodes version=\"1\"><Node name=\"root\"><Node name=\"{name}\">{}{}</Node></Node></Nodes>", "<Node name=\"child list\">".repeat(deep), "</Node>".repeat(deep));
        let now = |root: &str| format!("{root}<children>{}{}</children></Root>", "<folder name=\"a\">".repeat(deep), "</folder>".repeat(deep));
        for (f, text) in [
            ("A.mds", nodes("test data")), ("A.tcScript", nodes("folders")), ("A.tcKDTest", nodes("testdata")), ("A.tcNM", nodes("data")),
            ("A.mds", now("<Root version=\"12.0\">")), ("A.tcKDTest", now("<Root signature=\"{}\" version=\"12.0\">")), ("A.tcNM", now("<Root NameMappingVersion=\"4\">")),
        ] {
            assert!(file(Path::new(f), &text, id).unwrap_err().contains("levels"), "{f} {deep}");
        }
    }
    // Near the limit there is room for all of them.
    let inside = |before: &str, after: &str, times: usize| format!("{}{}", before.repeat(times), after.repeat(times));
    let steps = inside("<Node name=\"child0\"><Node name=\"children\">", "</Node></Node>", 190);
    let text = format!("<!DOCTYPE Nodes [\n]>\n<Nodes version=\"1\"><Node name=\"root\"><Node name=\"testdata\"><Node name=\"children\">{steps}</Node></Node></Node></Nodes>");
    assert!(file(Path::new("A.tcKDTest"), &text, id).unwrap().is_some());
    let items = inside("<Node name=\"item0\"><Node name=\"child list\">", "</Node></Node>", 190);
    let text = format!("<!DOCTYPE Nodes [\n]>\n<Nodes version=\"1\"><Node name=\"root\"><Node name=\"test data\"><Node name=\"child list\">{items}</Node></Node></Node></Nodes>");
    assert!(file(Path::new("A.mds"), &text, id).unwrap().is_some());
}

#[test]
fn what_is_left_out_is_said() {
    let id = &mut nothing();
    let read = |f: &str| std::fs::read_to_string(fixture(f)).unwrap();
    let mut lost = |f: &str, from: &str, to: &str| {
        let text = read(f);
        assert!(text.contains(from), "{from}");
        file(Path::new(f), &text.replacen(from, to, 1), id).unwrap().unwrap().lost
    };
    let tea = lost("old12/Tea.mds", "A logical folder that is used", "Mine: what is used");
    assert_eq!(tea, ["folders/*/description"]);
    assert_eq!(lost("old12/Tea.mds", "<ref key=\"{0000000D", "<ref key=\"{000000FF"), ["folders/*/references/*"]);
    assert_eq!(lost("old12/Tea.mds", "<data path=\"NameMapping.tcNM\"", "<data path=\"NameMapping.tcNM\" more=\"x\""), ["children/*/data/more"]);
    let map = lost("old12/NameMapping.tcNM", "<Child0 Name=\"Kettle\" Owner", "<Child0 Name=\"Kettle\" Hidden=\"True\" Owner");
    assert_eq!(map, ["Nodes/*/ParallelWalk", "Nodes/*/TypeInfo", "LogicalNodes/*/Hidden"]);
    // The settings: one that is gone, with any value, is told with the others like it.
    let gone = "settings that TestComplete 15 does not have, or has in another way";
    assert_eq!(lost("old12/Tea.mds", "{0BE15905-46A9-40D6-9BE2-892EC4AABBD4}", "{CE44E748-E2AB-42C5-AB4C-E03D244313C2}"), [gone]);
    assert_eq!(lost("old12/Tea.mds", "{0BE15905-46A9-40D6-9BE2-892EC4AABBD4}", "{00000000-46A9-40D6-9BE2-892EC4AABBD4}"), ["settings/{00000000-46a9-40d6-9be2-892ec4aabbd4} = False"]);
    assert!(lost("old/Shop/Shop.mds", "{0be15905-46a9-40d6-9be2-892ec4aabbd4}", "{ce44e748-e2ab-42c5-ab4c-e03d244313c2}").contains(&gone.to_string()));
}

/// The three choices of the pictures that were taken are now two, and another setting.
#[test]
fn the_pictures_of_the_steps_keep_what_they_were() {
    let text = std::fs::read_to_string(fixture("old12/Tea.mds")).unwrap();
    let list = |chosen: u8| format!("<setting name=\"{{949057FA-CBDC-4A23-BB7F-9A25DCAE8729}}\" type=\"6\" rowIndex=\"{chosen}\" colIndex=\"0\"><columns><column type=\"5\" enabled=\"True\" /></columns><data><row val0=\"Off\" /><row val0=\"Capture images only\" /><row val0=\"Capture images and test object info\" /></data></setting>\n\t</settings>");
    for (chosen, row, more) in [(0, 0, false), (1, 1, false), (2, 1, true)] {
        let new = file(Path::new("Tea.mds"), &text.replace("</settings>", &list(chosen)), &mut nothing()).unwrap().unwrap().text;
        assert!(new.contains(&format!("name=\"Visualizer_RecordingCollectMode\" type=\"6\" rowIndex=\"{row}\"")) && !new.contains("test object info"));
        assert_eq!(new.contains("name=\"Visualizer_RecordingCaptureProperties\" type=\"1\" value=\"True\""), more);
    }
}

/// Other programs have `Nodes` too.
#[test]
fn a_document_of_others_is_opened() {
    let p = Place::new("others");
    let open = |name: &str, text: &str| {
        std::fs::write(p.0.join(name), text).unwrap();
        openguitest_formats::xml::Doc::open(&p.0.join(name)).map(drop)
    };
    assert_eq!(open("a.xml", "<Nodes version=\"2\"><n /></Nodes>"), Ok(()));
    assert_eq!(open("a.tcNM", "<Root><Nodes version=\"2\" /></Root>"), Ok(()));
    assert!(open("a.mds", "<?xml version=\"1.0\"?>\n<Nodes version=\"1\" />").is_err());
    assert!(open("b.xml", "<!DOCTYPE Nodes [\n]>\n<Nodes version=\"1\" />").is_err());
}

/// A window over the application is an error in TestComplete by default, and not here.
#[test]
fn a_project_that_does_not_say_what_to_do_with_a_window_over_it_is_said() {
    let p = Place::old("overlapping");
    assert_eq!(p.convert().unwrap().unsaid, [PathBuf::from(r"Shop\Shop.mds")]);
    change(&p.0.join("old/Shop/Shop.mds"), "{0be15905-46a9-40d6-9be2-892ec4aabbd4}", "{d5773345-4407-4a8a-ace6-0f0a9c8787c8}");
    std::fs::remove_dir_all(p.0.join("new")).unwrap();
    assert!(p.convert().unwrap().unsaid.is_empty());
    assert!(std::fs::read_to_string(p.0.join("new/Shop/Shop.mds")).unwrap().contains("name=\"Playback_OverlappingWindow_IgnoreOverlappingWindow\" type=\"1\" value=\"False\""));
}

/// Without being converted, a suite of the version 12 has its projects: it keeps the path of each file in another element, and was read as an empty one.
#[test]
fn a_suite_of_the_version_12_has_its_projects() {
    let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture/old12");
    let suite = std::fs::read_dir(&home).unwrap().map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|e| e == "pjs")).unwrap();
    let s = openguitest_formats::suite::Suite::load(&suite).unwrap();
    assert!(!s.projects.is_empty() && s.projects.iter().all(|p| p.problems.is_empty() && !p.items.is_empty()), "{:?}", s.projects.iter().map(|p| (&p.name, &p.problems, p.items.len())).collect::<Vec<_>>());
}
