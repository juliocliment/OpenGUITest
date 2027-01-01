//! DelphiScript behaviour the suites depend on.

use crate::project::Project;
use crate::report::{Level, Log};
use crate::runtime::{Config, Runtime};
use crate::syntax::parse_unit;
use crate::value::{Flow, Res, Value};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

fn runtime(units: &[(&str, &str)]) -> Runtime {
    let units = units.iter().map(|(n, s)| (n.to_lowercase(), Rc::new(parse_unit(n, s).unwrap()))).collect();
    let project = Project {
        kept: vec![],
        name: "p".into(), dir: "C:\\p".into(), items: vec![], loose: vec![], variables: vec![], notes: Default::default(), units, key: String::new(), unit_keys: HashMap::new(), keywords: HashMap::new(),
        keyword_keys: HashMap::new(), apps: Default::default(), handlers: vec![], xmls: HashMap::new(), databases: HashMap::new(), features: vec![], stops_outlines: false, examples_are_tests: false, unit_names: vec![], chosen: None, libraries: vec![], java: Default::default(), tables: HashMap::new(), pictures: HashMap::new(), files: vec![], files_list: None, regions: vec![], regions_list: None, objects: vec![], objects_list: None, images: HashMap::new(), xmls_list: None, map: Default::default(), map_file: None, wait: None, playback: Default::default(), problems: vec![],
    };
    // Those that open windows are also run with the real mouse, in a computer where nobody is working: OPENGUITEST_INPUT=physical.
    let physical = std::env::var("OPENGUITEST_INPUT").is_ok_and(|i| i == "physical");
    let settings = crate::settings::Settings { pace: Duration::ZERO, physical, ..Default::default() };
    Runtime::new(project, Config { auto_wait: Duration::ZERO.into(), playback: None, settings }, Log::new(true))
}

/// With each unit in the language of its file.
pub fn runtime_of(files: &[(&str, &str)]) -> Runtime {
    let mut rt = runtime(&[]);
    rt.project.units = files.iter().map(|(file, text)| {
        let path = std::path::Path::new(file);
        let name = path.file_stem().unwrap().to_str().unwrap();
        (name.to_lowercase(), Rc::new(openguitest_formats::languages::unit(path, name, text).unwrap()))
    }).collect();
    rt
}

fn run(src: &str, args: Vec<Value>) -> Result<String, Flow> {
    let rt = runtime(&[("U", src)]);
    let r = rt.find_routine(Some("u"), "f").unwrap();
    rt.call(&r, args).map(|v| v.text())
}

fn ok(src: &str) -> String {
    run(src, vec![]).unwrap()
}

fn error(src: &str) -> String {
    match run(src, vec![]) {
        Err(Flow::Error(m)) => m,
        other => panic!("{other:?}"),
    }
}

#[test]
fn texts_and_numbers() {
    assert_eq!(ok("function f; begin result := 'it''s'#13#10'b' + inttostr(3); end;"), "it's\r\nb3");
    assert_eq!(ok("function f; begin result: = 7 div 2 + 7 mod 4 * 2; end;"), "9");
    assert_eq!(ok("function f; begin f := 5 / 2; end;"), "2,5");
    assert_eq!(ok("function f; begin result := ('12' = 12) and not ('a' = 'A'); end;"), "True");
    assert_eq!(ok("function f; begin result := copy('abcdef', 2, 3) + trim('  x '); end;"), "bcdx");
}

#[test]
fn control_flow() {
    assert_eq!(ok("function f; var i, s: integer; begin s := 0; for i := 0 to 10 do begin if i = 3 then continue; if i > 5 then break; s := s + i; end; result := s; end;"), "12");
    assert_eq!(ok("function f; var i; begin i := 0; repeat Inc(i, 2) until i >= 5; Dec(i); result := i; end;"), "5");
    assert_eq!(ok("function f; begin case 7 of 1, 2: result := 'a'; 5..9: result := 'b'; else result := 'c'; end; end;"), "b");
    assert_eq!(ok("function f; var i; begin i := 0; while true do begin inc(i); if i = 4 then begin result := i; exit; end; end; end;"), "4");
}

/// As TestComplete 15.86 does it: what is between numbers that are written is not done as what has a variable.
#[test]
fn whole_numbers_and_decimals_of_delphiscript() {
    let of = |code: &str| ok(&format!("function f; var a, b, i, r; begin {code} result := VarToStr(VarType(r)) + ':' + VarToStr(r); end;"));
    for (a, op, b, written, held) in [
        ("10", "/", "2", "3:5", "5:5"),
        ("7", "/", "2", "5:3,5", "5:3,5"),
        ("65536", "*", "65536", "5:4294967296", "3:0"),
        ("2147483647", "+", "1", "5:2147483648", "3:-2147483648"),
        ("2147483647", "*", "2", "5:4294967294", "3:-2"),
        ("1", "shl", "31", "3:-2147483648", "3:-2147483648"),
        ("1", "shl", "32", "3:1", "3:1"),
        ("1", "shl", "33", "3:2", "3:2"),
        ("8", "shr", "33", "3:4", "3:4"),
        ("1.5", "*", "2", "3:3", "5:3"),
        ("1.5", "+", "1.5", "3:3", "5:3"),
        ("2.5", "-", "0.5", "3:2", "5:2"),
        ("3000000000", "+", "1", "3:-1294967295", "3:-1294967295"),
        ("3000000000", "-", "1", "3:-1294967297", "3:-1294967297"),
        ("3000000000", "*", "2", "5:-2589934592", "3:1705032704"),
        ("100000", "*", "100000", "5:10000000000", "3:1410065408"),
        ("7", "mod", "2", "3:1", "3:1"),
    ] {
        assert_eq!(of(&format!("r := {a} {op} {b};")), written, "{a} {op} {b}, written");
        assert_eq!(of(&format!("a := {a}; b := {b}; r := a {op} b;")), held, "{a} {op} {b}, held");
    }
    for (code, told) in [
        ("r := 3000000000;", "3:-1294967296"), ("r := 2147483648;", "3:-2147483648"), ("r := -2147483648;", "3:-2147483648"),
        ("a := -8; b := 1; r := a shr b;", "3:2147483644"), ("a := -7; b := 2; r := a div b;", "3:-3"), ("a := -7; b := 2; r := a mod b;", "3:-1"),
        ("a := 10 / 2; r := a + 1;", "3:6"), ("a := 10; b := 2; a := a / b; r := a + 2147483647;", "5:2147483652"),
        ("a := 2147483647; b := 0 - 2; r := a * b;", "3:2"), ("a := -2147483647; b := 2; r := a - b;", "3:2147483647"), ("a := -2147483647; r := -a;", "3:2147483647"),
        ("r := 1.5 * 2 * 1000000000;", "5:3000000000"),
        // Bit by bit, also with a decimal: a way to stop waiting that the scripts use.
        ("a := 5000; b := true; r := a / 2 and b;", "3:2500"), ("a := 5000; b := false; if 100 < a / 2 and not b then r := 1 else r := 0;", "3:1"), ("a := 5000; b := false; if 100 < a * 0.5 and not b then r := 1 else r := 0;", "3:1"),
        ("a := 8; r := (a / 2) and 1;", "3:0"), ("a := 8; r := (a / 2) or 1;", "3:5"), ("a := 8; r := (a / 2) xor 5;", "3:1"), ("a := 8; r := not (a / 2);", "3:-5"), ("a := 2.5; r := not a;", "3:-3"),
        ("a := 2.5; r := a and 7;", "3:2"), ("a := 3.5; r := a and 7;", "3:4"), ("a := 2.5; b := 1.5; r := a and b;", "3:2"), ("a := 2.5; r := a and true;", "3:2"),
        // There is no zero with a minus.
        ("a := 0; b := -5; r := a / b;", "5:0"), ("a := 0; b := -5; if a / b < 0 then r := 1 else r := 0;", "3:0"), ("a := 0; b := a / 2; r := -b;", "5:0"), ("a := 0; r := a * -1.5;", "5:0"),
        ("r := $FFFFFFFF;", "3:-1"), ("r := $80000000;", "3:-2147483648"), ("a := 9; b := 4.0; r := a mod b;", "3:1"),
        ("a := 2147483647; Inc(a); r := a;", "3:-2147483648"), ("a := -2147483647; Dec(a); Dec(a); r := a;", "3:2147483647"), ("a := 1.5; Inc(a); r := a;", "5:2,5"), ("a := 2147483647; r := Succ(a);", "3:-2147483648"),
        ("a := 65536; r := Sqr(a);", "5:4294967296"), ("a := -2147483647; Dec(a); r := Abs(a);", "5:2147483648"),
        ("a := 7; r := 0; for i := 1 to a / 2 do r := r + 1;", "3:3"), ("a := 5; r := 0; for i := 1 to a / 2 do r := r + 1;", "3:2"), ("a := 10; r := aqString.Format('%d', a / 2);", "8:5"), ("a := 5; r := IntToStr(a / 2);", "8:2"),
    ] {
        assert_eq!(of(code), told, "{code}");
    }
}

/// What DelphiScript does in TestComplete and is not as in Delphi, or was not here: `private/tests/ask_language.py`.
#[test]
fn delphiscript_is_as_in_testcomplete() {
    let of = |vars: &str, code: &str| ok(&format!("function f; var {vars}; begin {code} end;"));
    assert_eq!(of("i, r", "r := ''; for i := 1 to 3 do r := r + IntToStr(i); result := r + '|' + IntToStr(i);"), "123|4");
    assert_eq!(of("i, r", "r := ''; for i := 3 downto 1 do r := r + IntToStr(i); result := r + '|' + IntToStr(i);"), "321|0");
    assert_eq!(of("i, r", "i := 9; r := 'none'; for i := 3 to 1 do r := 'some'; result := r + IntToStr(i);"), "none3");
    assert_eq!(of("i, r", "r := ''; for i := 1 to 6 do begin r := r + IntToStr(i); i := i + 1; end; result := r;"), "135");
    assert_eq!(of("i, n, r", "r := ''; n := 3; for i := 1 to n do begin n := 5; r := r + IntToStr(i); end; result := r;"), "123");
    assert_eq!(of("a, b", "a := CreateVariantArray(0, 1); a[0] := 1; b := a; b[0] := 2; result := VarToStr(a[0]) + VarToStr(b[0]) + VarToStr(VarArrayHighBound(a, 1));"), "121");
    assert_eq!(of("s", "s := 'abcd'; s[2] := 'x'; Delete(s, 3, 1); Insert('yz', s, 2); result := s;"), "ayzxd");
    assert_eq!(of("n", "n := 2147483647; result := VarToStr(n + 1) + VarToStr(-n - 2) + VarToStr(n * 2) + VarToStr(n + 0) + VarToStr(65536 * 65536);"), "-21474836482147483647-221474836474294967296");
    assert_eq!(of("s", "with aqString do result := ToUpper('a') + ListSeparator;"), "A|");
    assert_eq!(of("s", "result := VarToStr(true = 1) + VarToStr(true = -1) + VarToStr(false = 0) + VarToStr(VarType(Now)) + VarToStr(VarType(4 / 2)) + IntToStr(2.6) + VarToStr(StrToInt('$1F'));"), "falsetruetrue53331");
    assert_eq!(of("s", "result := VarToStr(aqConvert.DateTimeToStr(Now) = DateTimeToStr(Now)) + VarToStr(DateToStr(Date) = aqConvert.DateTimeToStr(aqDateTime.Today));"), "truetrue");
    assert!(error("function f; var a; begin a := CreateVariantArray(0, 1); a[5] := 1; end;").contains("index out of bounds"));
}

/// Lists of two and three sides, that begin where they are told; each variable has its own, and VBScript has them as its own ones.
#[test]
fn lists_have_several_sides() {
    let code = "a := CreateVariantArray2(0, 1, 5, 7); a[1, 7] := 'x'; b := a; b[1, 7] := 'y'; c := CreateVariantArray3(1, 2, 1, 2, 0, 0); c[2, 2, 0] := 4;
        result := VarToStr(a[1, 7]) + VarToStr(b[1, 7]) + VarToStr(a[0, 5]) + VarToStr(c[2, 2, 0]) + VarToStr(VarArrayLowBound(a, 2)) + VarToStr(VarArrayHighBound(a, 2)) + VarToStr(VarArrayHighBound(c, 1)) + VarToStr(VarType(a));";
    assert_eq!(ok(&format!("function f; var a, b, c; begin {code} end;")), "xy45728204");
    for wrong in ["a[2, 5] := 1", "a[0, 4] := 1", "a[0] := 1", "b := a[0, 8]", "a := CreateVariantArray2(0, 1)", "a := CreateVariantArray2(1, 0, 1, 1)", "b := VarArrayHighBound(a, 3)"] {
        assert!(!error(&format!("function f; var a, b; begin a := CreateVariantArray2(0, 1, 5, 7); {wrong}; end;")).is_empty(), "{wrong}");
    }
}

/// Only what was read as binary is saved as binary, and what a script says as true is -1 in Excel.
#[test]
fn some_steps_are_as_strict_as_there() {
    use openguitest_formats::keyword::Kind;
    let home = std::env::temp_dir().join(format!("openguitest-strict-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let (from, to, book) = (home.join("a.bin"), home.join("b.bin"), home.join("c.xlsx"));
    std::fs::write(&from, [0u8, 200, 13, 10, 255]).unwrap();
    let rt = runtime(&[("U", "function f; begin end;")]);
    rt.log.start("P", "T");
    let run = |kind: Kind, args: &[(&'static str, Value)]| crate::steps::run(&rt, &kind, args.to_vec()).unwrap();
    let name = |p: &std::path::Path| ("FileName", Value::str(p.to_string_lossy()));
    let errors = || rt.log.results.borrow()[0].count(Level::Error);
    assert!(run(Kind::Save, &[name(&to), ("Content", Value::str("text")), ("Encoding", Value::Int(3))]).same(&Value::Bool(false)) && errors() == 1 && !to.exists());
    let read = run(Kind::Load, &[name(&from), ("Encoding", Value::Int(3))]);
    assert!(run(Kind::Save, &[name(&to), ("Content", read), ("Encoding", Value::Int(3))]).same(&Value::Bool(true)) && errors() == 1);
    assert_eq!(std::fs::read(&to).unwrap(), [0, 200, 13, 10, 255]);
    run(Kind::ExcelWrite, &[name(&book), ("Cell", Value::str("Sheet1!A1")), ("Value", Value::Bool(true))]);
    assert_eq!(run(Kind::ExcelRead, &[name(&book), ("Cell", Value::str("Sheet1!A1"))]).text(), "-1");
    // The log, in a folder that is not there.
    let code = |file: &str| format!("function f; begin result := Log.SaveResultsAs('{}', 5); end;", home.join(file).display());
    assert_eq!((ok(&code(r"none\log.xml")), home.join("none").exists()), ("False".into(), false));
    assert_eq!((ok(&code("log.xml")), home.join("log.xml").is_file()), ("True".into(), true));
    std::fs::remove_dir_all(&home).unwrap();
}

/// Without going to the row, or going from one to the next among those of a filter that is not in use.
#[test]
#[ignore = "needs ADO"]
fn rows_are_looked_for() {
    let home = std::env::temp_dir().join(format!("openguitest-look-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let file = home.join("rows.xml");
    let code = format!("function f; var r, d, v, all; begin r := Sys.OleObject('ADODB.Recordset'); r.CursorLocation := 3; r.Fields.Append('Id', 3); r.Fields.Append('Name', 200, 20); r.Open;
        r.AddNew; r.Fields.Item('Id').Value := 1; r.Fields.Item('Name').Value := 'one'; r.AddNew; r.Fields.Item('Id').Value := 2; r.Fields.Item('Name').Value := 'two'; r.AddNew; r.Fields.Item('Id').Value := 3; r.Fields.Item('Name').Value := 'two'; r.Update; r.Save('{0}', 1);
        d := ADO.CreateADODataSet; d.LoadFromFile('{0}'); d.First;
        v := d.Lookup('Name', 'two', 'Id;Name'); all := VarToStr(v[0]) + VarToStr(v[1]) + VarToStr(d.Lookup('Id', 3, 'Name')) + VarToStr(VarType(d.Lookup('Id', 9, 'Name'))) + VarToStr(d.RecNo) + '|';
        all := all + VarToStr(d.FindNext) + VarToStr(d.RecNo) + '|'; d.Filter := 'Name=' + QuotedStr('two'); d.First;
        all := all + VarToStr(d.FindFirst) + VarToStr(d.RecNo) + VarToStr(d.FindNext) + VarToStr(d.RecNo) + VarToStr(d.FindNext) + VarToStr(d.Found) + VarToStr(d.RecNo) + VarToStr(d.FindPrior) + VarToStr(d.RecNo) + VarToStr(d.FindLast) + VarToStr(d.RecNo) + '|';
        d.Filter := 'Id=7'; all := all + VarToStr(d.FindFirst) + VarToStr(d.RecNo) + VarToStr(d.RecordCount); d.Close; result := all; end;", file.display());
    let said = ok(&code);
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(said, "2twotwo11|true2|true2true3falsefalse3true2true3|false33");
}

/// The format of a file is that of its ending, or what the script says.
#[test]
fn a_picture_is_saved_in_its_format() {
    let home = std::env::temp_dir().join(format!("openguitest-formats-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("a.png"), crate::screen::Picture { left: 0, top: 0, width: 4, height: 2, rgb: vec![90; 24] }.png().unwrap()).unwrap();
    let code = format!("function f; var p, q, c; begin p := Utils.Picture; p.LoadFromFile('{0}a.png'); p.SaveToFile('{0}b.bmp'); q := Utils.Picture; result := VarToStr(q.LoadFromFile('{0}b.bmp')) + VarToStr(p.Compare(q)) + VarToStr(p.Difference(q) = nil);
        c := p.CreatePictureConfiguration('jpeg'); c.Quality := 50; p.SaveToFile('{0}c.png', c); q.LoadFromFile('{0}c.png'); result := result + VarToStr(p.Compare(q, false, 0, true, 40)); end;", format!("{}\\", home.display()));
    let said = ok(&code);
    let begins = |f: &str| std::fs::read(home.join(f)).unwrap()[..2].to_vec();
    assert_eq!((said.as_str(), begins("b.bmp"), begins("c.png")), ("truetruetruetrue", b"BM".to_vec(), vec![0xff, 0xd8]));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn exceptions() {
    assert_eq!(ok("function f; begin result := ''; try try raise 'boom'; finally result := result + '1'; end; except result := result + ExceptionMessage; end; end;"), "1boom");
    assert!(error("function f; begin nada.Click; end;").contains("'nada' does not exist"));
    assert!(error("function f; begin result := 1 / 0; end;").contains("Division by zero"));
}

#[test]
fn parameters() {
    // Defaults, "var" parameters and ',' as separator.
    let src = "procedure g(var a: integer, b: integer = 5); begin a := a + b; end; function f; var x; begin x := 1; g(x); g(x, 2); result := x; end;";
    assert_eq!(ok(src), "8");
    assert!(error("procedure g(a); begin end; function f; begin g; end;").contains("the parameter a is missing"));
}

#[test]
fn units_and_globals() {
    let rt = runtime(&[("Main", "uses Lib; function f; begin Lib.add(2); add(3); result := total + K; end;"), ("Lib", "const K = 100; var total; procedure add(n); begin total := total + n; end;")]);
    // The total of a unit is shared by its callers.
    let r = rt.find_routine(Some("main"), "f").unwrap();
    assert_eq!(rt.call(&r, vec![]).unwrap().text(), "105");
}

#[test]
fn library() {
    assert_eq!(ok("function f; begin result := Utilities.StringReplace('a:x:x', ':x', 'b', MkSet(Utilities.rfReplaceAll)); end;"), "abb");
    assert_eq!(ok("function f; begin result := StringReplace('aAa', 'a', 'b', rfReplaceAll) + StringReplace('aAa', 'a', 'b', MkSet(rfReplaceAll, rfIgnoreCase)) + VarToStr(CompareText('c', 'A')) + VarToStr(1.5e2) + VarToStr(2E-1); end;"), "bAabbb21500,2");
    assert_eq!(ok("function f; begin aqString.ListSeparator := ';'; result := aqString.GetListItem('a;b;c', aqString.GetListLength('a;b;c') - 1); end;"), "c");
    assert_eq!(ok("function f; begin result := aqString.Format('%u de %s', 3, 'x') + inttostr(aqString.Find('hola', 'LA', 0, false)); end;"), "3 de x2");
    assert_eq!(ok("function f; begin result := aqConvert.DateTimeToFormatStr(aqDateTime.AddDays('28/02/2026', 1), '%d%m%Y'); end;"), "01032026");
    assert_eq!(ok("function f; begin result := aqEnvironment.GetEnvironmentVariable('SystemDrive') + '\\Program'; end;"), std::env::var("SystemDrive").unwrap() + "\\Program");
}

#[test]
fn the_longest_wait_can_be_changed() {
    assert_eq!(ok("function f; var t; begin Options.Run.Timeout := 700; t := Options.Run.Timeout; Options.Run.Timeout := t + 1; result := Options.Run.Timeout; end;"), "701");
}

/// Only when it is asked for.
#[test]
fn scripts_can_be_kept_in_this_computer() {
    let mut rt = runtime(&[("U", "procedure web; begin aqHttp.CreateRequest('GET', 'http://example.com/').Send; end; \
        procedure query; var q; begin q := ADO.CreateADOQuery; q.ConnectionString := 'Data Source=db.example.com'; q.Open; end; \
        procedure connection; var c; begin c := ADO.CreateConnection; c.ConnectionString := 'Data Source=db.example.com'; end;")]);
    let run = |rt: &Runtime, name: &str| match rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]) {
        Err(Flow::Error(m)) => m,
        other => format!("{other:?}"),
    };
    assert!(!run(&rt, "connection").contains("blocked"));
    rt.config.settings.away.network = true;
    for name in ["web", "query", "connection"] {
        assert!(run(&rt, name).contains("blocked"), "{name}");
    }
}

#[test]
fn files_are_written_where_the_test_says() {
    let folder = std::env::temp_dir().join(format!("openguitest-files-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.txt"), "x").unwrap();
    let f = folder.display();
    assert_eq!(ok(&format!("function f; begin aqFileSystem.CopyFile('{f}\\a.txt', '{f}\\b.txt'); aqFileSystem.DeleteFile('{f}\\a.*'); result := aqFile.Exists('{f}\\a.txt'); end;")), "False");
    assert_eq!(std::fs::read_to_string(folder.join("b.txt")).unwrap(), "x");
    std::fs::remove_dir_all(&folder).unwrap();
    // As Windows says.
    let documents = ok("function f; begin result := WshShell.SpecialFolders('mydocuments'); end;");
    assert!(std::path::Path::new(&documents).is_dir(), "{documents}");
}

#[test]
fn processes_are_the_ones_of_the_computer() {
    let me = std::env::current_exe().unwrap();
    let me = crate::process::name_of(&me.to_string_lossy()).to_string();
    // Almost all its name: the tests of the other programs begin in the same way, and may end meanwhile.
    assert_eq!(ok(&format!("function f; begin result := Sys.WaitProcess('{me}', 0).Exists and Sys.FindChild('ProcessName', 'regexp:{}.*').Exists; end;", &me[..me.len() - 1])), "True");
    assert_eq!(ok("function f; begin result := Sys.Process('no such program').Exists or Sys.FindChild('ProcessName', 'no such *').Exists; end;"), "False");
    // One that is closed because it is told, and no longer there.
    use crate::process::pretended::{self, One};
    pretended::open(&[One { pid: 11, name: "sample", path: r"C:\sample.exe" }, One { pid: 12, name: "other", path: r"C:\other.exe" }]);
    assert_eq!(ok("function f; var p; begin p := Sys.FindChild('ProcessName', 'sample'); p.Terminate; result := p.Exists; end;"), "False");
    assert_eq!(crate::process::all().iter().map(|p| p.0).collect::<Vec<_>>(), [12]);
}

/// Nobody opens the program for a test: without it, there is an error that says why.
#[test]
fn a_test_needs_its_program_open() {
    let mut rt = runtime(&[("U", "procedure go; begin Aliases.Program.FormA.Click; end; function asks; begin result := VarToStr(Aliases.Program.WaitAliasChild('FormA', 5).Exists) + VarToStr(Aliases.Program.FormA.Visible) + Aliases.Program.FormA.FullName + VarToStr(aqObject.IsSupported(Aliases.Program.FormA, 'x')) + VarToStr(aqObject.CheckProperty(Aliases.Program.FormA, 'Enabled', 0, True)); end; function there; begin result := Aliases.Program.Exists; end;")]);
    let map = roxmltree::Document::parse(r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Children><Child Name="Program" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="NoSuchProgram"/></Property></Properties>
        <Children><Child Name="FormA" Key="{2}"><Properties><Property Name="ObjectIdentifier"><Value Value="FormA"/></Property></Properties></Child></Children></Child></Children></Child></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="Program" Owner="{1}"><Child Name="FormA" Owner="{2}"/></Child></LogicalNodes></Root>"#).unwrap();
    rt.project.map = openguitest_formats::names::NameMap::load(map.root_element()).unwrap();
    let call = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]);
    assert_eq!(call("there").unwrap().text(), "False");
    rt.log.start("P", "T");
    rt.config.auto_wait.set(Duration::from_millis(20));
    assert!(call("go").is_ok());
    assert_eq!(call("asks").unwrap().text(), "falseNon-existent objecttruefalse");
    let log = rt.log.results.borrow();
    let e = &log[0].entries[0];
    assert!(e.level == Level::Error && e.text == "The object \"FormA\" does not exist." && e.detail.contains("the application is not running"), "{} {}", e.text, e.detail);
}

/// A script is waited for, and what it does is there for the next step.
#[test]
fn programs_of_the_project_are_opened() {
    let folder = std::env::temp_dir().join(format!("openguitest-apps-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("a b")).unwrap();
    std::fs::write(folder.join("a b\\make.bat"), "@echo %1 > \"%~dp0made.txt\"\r\n@cd >> \"%~dp0made.txt\"").unwrap();
    let mut rt = runtime(&[]);
    rt.config.auto_wait = Duration::from_secs(20).into();
    let app = |name: &str, folder: String, file: &str| crate::project::TestedApp { name: name.into(), file: file.into(), folder, parameters: "\"x y\"".into(), work: String::new(), launch: true, count: 1, mode: "Simple".into() };
    *rt.project.apps.get_mut() = vec![app("make", format!("{}\\a b\\", folder.display()), "make.bat"), app("none", "%NoSuchVariable%\\".into(), "x.exe"), app("gone", folder.display().to_string(), "x.bat")];
    crate::process::pretended::write_down();
    crate::app::run_tested_app(&rt, "Make", None, false).unwrap();
    let bat = folder.join("a b\\make.bat");
    let made = crate::process::pretended::written();
    assert!(made.len() == 1 && made[0].0 == format!("cmd.exe /c \"\"{}\" \"x y\"\"", bat.display()) && made[0].1.trim_end_matches('\\').ends_with("a b"), "{made:?}");
    let failed = |name: &str| match crate::app::run_tested_app(&rt, name, None, false) {
        Err(Flow::Error(m)) => m,
        _ => String::new(),
    };
    let none = failed("none");
    assert!(none.starts_with("The environment variable %NoSuchVariable% is not defined on this computer: none cannot be opened, its path is %NoSuchVariable%\\x.exe."), "{none}");
    // Also that of the working folder; one in the parameters is only a warning.
    let with = |parameters: &str, work: &str| crate::project::TestedApp { parameters: parameters.into(), work: work.into(), ..app("other", format!("{}\\a b\\", folder.display()), "make.bat") };
    rt.project.apps.get_mut().extend([with("", "%NoSuchFolder%\\w"), crate::project::TestedApp { name: "warned".into(), ..with("%NoSuchParameter%", "") }]);
    let failed = |name: &str| match crate::app::run_tested_app(&rt, name, None, false) {
        Err(Flow::Error(m)) => m,
        _ => String::new(),
    };
    assert!(failed("other").contains("%NoSuchFolder% is not defined"), "{}", failed("other"));
    rt.log.start("P", "T");
    crate::app::run_tested_app(&rt, "warned", None, false).unwrap();
    let warned = rt.log.results.borrow().iter().flat_map(|t| &t.entries).filter(|e| e.level == Level::Warning && e.text.contains("%NoSuchParameter% is not defined")).count();
    assert_eq!(warned, 1);
    assert!(failed("gone").contains("does not exist"));
    // With another way to open it, never as if it were the usual one.
    rt.project.apps.borrow_mut().extend([("RunAs", "as"), ("Debug", "looked")].map(|(mode, name)| crate::project::TestedApp { name: name.into(), mode: mode.into(), ..with("", "") }));
    let failed = |name: &str| match crate::app::run_tested_app(&rt, name, None, false) {
        Err(Flow::Error(m)) => m,
        _ => String::new(),
    };
    assert!(failed("as").contains("as another user"), "{}", failed("as"));
    assert_eq!(failed("looked"), "");
    assert!(rt.log.results.borrow().iter().flat_map(|t| &t.entries).any(|e| e.level == Level::Warning && e.text.contains("looked") && e.text.contains("Debug")));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn objects_of_windows() {
    assert_eq!(ok("function f; var d; begin d := Sys.OleObject('Scripting.Dictionary'); d.Add('a', 3); d.Item('b') := 4; result := d.Item('a') + d.Item('b') + d.Count; end;"), "9");
    assert!(error("function f; begin Sys.OleObject('No.Such.Thing'); end;").contains("No.Such.Thing"));
}

#[test]
fn requests_go_through_windows() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let asked = std::thread::spawn(move || {
        let mut c = l.accept().unwrap().0;
        let (mut all, mut b) = (Vec::new(), [0u8; 4096]);
        while !String::from_utf8_lossy(&all).contains("ñ}") {
            let n = c.read(&mut b).unwrap();
            assert!(n > 0, "{}", String::from_utf8_lossy(&all));
            all.extend(&b[..n]);
        }
        let body = "{\"año\":1}";
        c.write_all(format!("HTTP/1.1 404 No\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
        String::from_utf8_lossy(&all).into_owned()
    });
    let src = format!("function f; var r, a; begin r := aqHttp.CreateRequest('POST', 'http://localhost:{port}/a b?c=d'); r.SetHeader('X-One', 'two'); a := r.Send('{{ñ}}'); result := inttostr(a.StatusCode) + a.Text; end;");
    assert_eq!(ok(&src), "404{\"año\":1}");
    let asked = asked.join().unwrap();
    assert!(asked.starts_with("POST /a%20b?c=d HTTP/1.1") && asked.contains("X-One: two"), "{asked}");
}

#[test]
fn menu_captions_without_key_marks() {
    assert_eq!(crate::app::menu_text("&Open && close"), "Open & close");
}

#[test]
fn random_stays_under_its_limit() {
    assert_eq!(ok("function f; var i, n: integer; begin result := true; for i := 1 to 200 do begin n := Random(5); if (n < 0) or (n > 4) then result := false; end; end;"), "True");
}

#[test]
fn what_is_written_can_go_to_another_folder() {
    let work = std::env::temp_dir().join(format!("openguitest-test-{}", std::process::id()));
    let mut rt = runtime(&[]);
    let map = roxmltree::Document::parse(r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Children><Child Name="Program" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="Program"/></Property></Properties></Child></Children></Child></Nodes><LogicalNodes Name="Aliases"/></Root>"#).unwrap();
    rt.project.map = openguitest_formats::names::NameMap::load(map.root_element()).unwrap();
    *rt.project.apps.get_mut() = vec![crate::project::TestedApp { mode: "Simple".into(), launch: true, count: 1, name: "Program".into(), file: "Program.exe".into(), folder: "C:\\repo\\Program\\".into(), parameters: String::new(), work: String::new() }];
    // Without asking for it, everything stays where it is.
    assert_eq!(crate::host::writable(&rt, "C:\\x\\a.pdf").unwrap(), std::path::Path::new("C:\\x\\a.pdf"));
    rt.config.settings.away.files = Some(work.clone());
    assert_eq!(crate::host::writable(&rt, "C:\\repo\\Program\\a.txt").unwrap(), std::path::Path::new("C:\\repo\\Program\\a.txt"));
    let to = crate::host::writable(&rt, "C:\\repo\\Program\\..\\Test\\a.pdf").unwrap();
    assert_eq!(to, work.join("C\\repo\\Test\\a.pdf"));
    assert_eq!(crate::host::readable(&rt, "C:\\repo\\Test\\a.pdf"), std::path::Path::new("C:\\repo\\Test\\a.pdf"));
    std::fs::write(&to, "x").unwrap();
    assert_eq!(crate::host::readable(&rt, "C:\\repo\\Test\\a.pdf"), to);
    assert!(crate::host::writable(&rt, "\\\\server\\share\\a").is_err());
    // What the program opens is a copy, and the first one is not touched.
    let own = std::env::temp_dir().join(format!("openguitest-lent-{}.txt", std::process::id()));
    std::fs::write(&own, "y").unwrap();
    let lent = crate::host::lent(&rt, &own.to_string_lossy()).unwrap();
    assert!(lent != own && std::fs::read_to_string(&lent).unwrap() == "y");
    assert_eq!(crate::host::lent(&rt, "C:\\repo\\none.txt").unwrap(), std::path::Path::new("C:\\repo\\none.txt"));
    std::fs::remove_file(own).unwrap();
    std::fs::remove_dir_all(work).unwrap();
}

#[test]
fn regions_are_made_from_a_control() {
    assert!(error("function f; begin Regions.CreateRegionInfo('x', 1, 2, 3, 4, false); end;").contains("needs a control"));
}

#[test]
fn amounts_with_their_currency_are_numbers() {
    assert_eq!(ok("function f; var t: OleVariant; begin t := '-1.195,66 €'; result := -t; end;"), "1195,66");
    assert!(error("function f; var t: OleVariant; begin t := 'x €'; result := -t; end;").contains("Could not convert"));
}

#[test]
fn and_between_a_number_and_a_boolean_is_bit_by_bit() {
    let loops = "function f; var found: boolean; n: integer; begin found := false; n := 0; while (n < 5000 and not found) do begin n := n + 1; if n = 3 then found := true; end; result := n; end;";
    assert_eq!(ok(loops), "3");
    assert_eq!(ok("function f; begin result := (6 and true) + (6 and false); end;"), "6");
}

#[test]
fn a_point_separates_thousands_in_texts() {
    use crate::value::parse_float;
    assert_eq!((parse_float("10.000"), parse_float("-1.234.567"), parse_float("1.5"), parse_float("0.125")), (Some(10000.0), Some(-1234567.0), Some(1.5), Some(0.125)));
    assert_eq!(ok("function f; begin result := StrToInt('10.000') + 1000; end;"), "11000");
}

/// Each one is what TestComplete 15.86 answers, with Windows in Spanish; `!` is an error.
#[test]
fn odd_arguments_are_as_in_testcomplete() {
    let wrong = |all: &[(&str, &str)]| for (call, why) in all {
        let said = error(&format!("function f; begin result := {call}; end;"));
        assert!(said.contains(why), "{call}: {said}");
    };
    let right = |all: &[(&str, &str)]| for (call, wanted) in all {
        assert_eq!(ok(&format!("function f; begin result := VarToStr({call}); end;")), *wanted, "{call}");
    };
    const NEGATIVE: &str = "Invalid negative parameters.";
    const RANGE: &str = "One or more arguments are out of range.";
    // Places of a text and of a list. First what is negative.
    wrong(&[("aqString.SubString('abc', -1, 2)", NEGATIVE), ("aqString.SubString('abc', 100, -5)", NEGATIVE), ("aqString.SubString('abc', 7, 1)", RANGE), ("aqString.SubString('$FF', 3, 2147483647)", RANGE),
        ("aqString.Remove('abc', 1, -5)", NEGATIVE), ("aqString.Remove('abc', 7, 0)", RANGE), ("aqString.Remove('abc', 3, 1)", RANGE), ("aqString.SubString('', 0, 3)", RANGE), ("aqString.Insert('abc', 'x', -1)", NEGATIVE), ("aqString.Insert('abc', 'x', 4)", RANGE),
        ("aqString.GetChar('abc', -1)", NEGATIVE), ("aqString.GetChar('abc', 3)", RANGE), ("aqString.Find('abc', 'a', -1)", NEGATIVE), ("aqString.Contains('abc', 'a', -5)", NEGATIVE),
        ("aqString.GetListItem('a|b', -1)", RANGE), ("aqString.GetListItem('a|b', 2)", RANGE), ("aqString.AddListItem('a', 'b', -5)", RANGE), ("aqString.ChangeListItem('a', 'b', -1)", RANGE), ("aqString.DeleteListItem('a', -5)", RANGE)]);
    right(&[("aqString.SubString('0', 12, 0)", ""), ("aqString.SubString('12,5', 3, 65536)", "5"), ("aqString.Remove('10:30', 3, 13)", "10:"), ("aqString.Insert('ab', 'c', 2)", "abc"), ("aqString.Find('abc', 'a', 100)", "-1"),
        ("aqString.Quote('\"q\"')", "\"q\""), ("aqString.Quote('\"')", "\"\"\"")]);
    // A text that has to be a number, and that is read as Windows does.
    wrong(&[("IntToStr('abc')", "Parameter type mismatch"), ("aqConvert.IntToStr('$FF')", "Parameter type mismatch"), ("aqConvert.StrToInt('')", "is not a number"), ("aqConvert.StrToInt64(' ')", "is not a number"), ("aqConvert.VarToInt('')", "is not a number"), ("StrToFloat('$FF')", "is not a number")]);
    right(&[("IntToStr('12,5')", "12"), ("IntToStr(' 7 ')", "7"), ("IntToStr(true)", "-1"), ("aqConvert.IntToStr(0.5)", "0"), ("aqConvert.IntToStr(1234567.891)", "1234568"), ("aqConvert.IntToStr('1e3')", "1000"),
        ("StrToInt('12.5')", "125"), ("aqConvert.StrToFloat('12.5')", "125"), ("aqConvert.VarToInt('12.5')", "125"), ("aqConvert.StrToInt64('€ 1.234,50')", "1234"), ("aqConvert.StrToInt('0x1F')", "31")]);
    right(&[("StrToIntDef('$FF', 1)", "255"), ("StrToIntDef('12.5', 1)", "1"), ("StrToIntDef('12,5', 1)", "1"), ("StrToIntDef(' 7 ', 1)", "1"), ("StrToIntDef('-7', 1)", "-7"), ("StrToIntDef('9999999999', 1)", "1")]);
    // Dates and times.
    wrong(&[("aqConvert.StrToDateTime('C:')", "cannot be parsed"), ("aqConvert.StrToDate('25:00')", "cannot be parsed"), ("StrToTime('a')", "cannot be parsed")]);
    right(&[("StrToDate('31/12/2026 23:59:59')", "31/12/2026"), ("StrToTime('31/12/2026 23:59:59')", "30/12/1899 23:59:59"), ("StrToTime('01/02/2020')", "30/12/1899"), ("aqConvert.StrToTime('12.5')", "30/12/1899 12:05:00")]);
    right(&[("DateTimeToStr(-1.25)", "29/12/1899 6:00:00"), ("DateToStr(-1.25)", "29/12/1899"), ("TimeToStr(-1.25)", "6:00:00"), ("DayOfWeek(-1.25)", "6"), ("aqDateTime.GetDayOfWeek(-1.25)", "6"), ("aqDateTime.GetDayOfYear(-1.25)", "363"),
        ("aqDateTime.AddDays(-1.25, 13)", "11/01/1900 6:00:00"), ("aqDateTime.AddDays(-1.25, -400)", "24/11/1898 6:00:00"), ("aqDateTime.AddHours(-1.25, 12)", "29/12/1899 18:00:00"), ("aqDateTime.AddMinutes(-1.25, -400)", "28/12/1899 23:20:00"),
        ("aqDateTime.AddMonths(-1.25, 100)", "29/04/1908 6:00:00"), ("aqDateTime.AddTime(-1.25, 1, 1000, -400, 13)", "09/02/1900 15:20:13"), ("aqDateTime.TimeInterval(aqDateTime.SetTimeElements(5, 6, 7), -1.25)", "30/12/1899 23:06:07"),
        ("IncMonth(aqDateTime.SetDateTimeElements(2024, 1, 31, 23, 59, 58), 2)", "45382,9999768519"), ("IncMonth(1.75, -1)", "-30,75")]);
    right(&[("EncodeTime(1, 65536, -2147483647, 0)", "4,16782407407407E-02")]);
    // Numbers.
    right(&[("Round(1000000000000.5)", "-727379968"), ("Trunc(123456789012.0)", "-1097262572"), ("Trunc(-2.5)", "-2"), ("Int(-0.004)", "0"), ("VarType(Abs(0))", "5"), ("VarType(Sqrt(4))", "3"), ("VarType(Sqrt(2.5))", "5"), ("VarType(Exp(0))", "3"), ("Sqrt(-2.5)", "-nan(ind)"), ("Ln(-0.004)", "-nan(ind)"), ("Ln(0)", "-inf"),
        ("Chr(8364)", "¬"), ("Ord('')", "0"), ("Ord('€')", "8364"), ("IntToHex(-5, 2)", "FFFFFFFB"), ("IntToHex(0, -5)", "0"), ("Length(IntToHex(-1, 65536))", "65536")]);
    wrong(&[("IntToHex(1, 2147483647)", "Integer overflow"), ("aqConvert.CurrencyToStr(0)", "The parameter is incorrect."), ("aqConvert.CurrencyToStr(-0.004)", "The parameter is incorrect.")]);
    // Paths, by where the program is.
    let here = std::env::current_dir().unwrap();
    let (drive, folder) = (here.to_string_lossy()[..2].to_string(), |p: &std::path::Path| format!("{}\\", p.to_string_lossy().trim_end_matches('\\')));
    right(&[("aqFileSystem.GetFileDrive('file')", &drive), ("aqFileSystem.GetFileDrive('a/b/c.x')", &drive), ("aqFileSystem.GetFileDrive('\\\\srv\\sh\\a.txt')", ""), ("aqFileSystem.IncludeTrailingBackSlash('')", ".\\"),
        ("aqFileSystem.GetFileFolder('a')", &folder(&here)), ("aqFileSystem.GetFileFolder('')", &folder(here.parent().unwrap())), ("aqFileSystem.GetFileFolder('C:/a/b.txt')", "C:\\a\\"), ("aqFileSystem.GetFileFolder('C:')", "C:\\")]);
    wrong(&[("aqFileSystem.GetFileFolder('01/02/2020')", "Wrong file path."), ("aqFileSystem.GetFileFolder('a|b')", "Wrong file path."), ("aqFileSystem.GetFileFolder('10:30')", "Wrong file path.")]);
}

/// 1,248 conditions of steps If, asked to TestComplete 15.86: for each value of the left, how it goes with each one of the right. An `x` is different and nothing else: neither less nor greater.
#[test]
fn conditions_of_steps_are_as_in_testcomplete() {
    let s = |t: &str| Value::str(t);
    let right = [Value::Int(5), Value::Int(0), Value::Float(2.5), s("5"), s("05"), s("abc"), s("ABC"), s(""), s("True"), s("2,5"), s("2.5"), Value::Bool(true), Value::Bool(false)];
    for (left, told) in [
        (Value::Int(5), "=>>==xxxx><>>"),
        (Value::Float(2.5), "<>=<<xxxx=<>>"),
        (s("5"), "=>>=><<><>>=>"),
        (s("05"), "=>><=<<><<<=>"),
        (s("5,0"), "=>>>><<><>>=>"),
        (s("5.0"), ">>>>><<><>>=>"),
        (s("abc"), "xxx>>=>>>>>xx"),
        (s(""), "xxx<<<<=<<<xx"),
        (Value::Bool(true), "<<<==xxx====>"),
        (s("True"), "xxx>><>>=>>=>"),
        (s("true"), "xxx>>>>>>>>=>"),
        (Value::Empty, "xxxxxxxxxxxxx"),
        (s("2,5"), "<>=<><<><=<=>"),
        (s("ABC"), "xxx>><=><>>xx"),
        (Value::Int(0), "<=<<<xxxx<<>="),
        (Value::Bool(false), "<=<<<xxx<<<<="),
    ] {
        for (right, told) in right.iter().zip(told.chars()) {
            let said: String = (0..6).filter(|c| crate::host::holds(*c, &left, right).unwrap()).map(|c| ["=", "!", ">", "<", "g", "l"][c as usize]).collect();
            assert_eq!(said, match told { '=' => "=gl", '>' => "!>g", '<' => "!<l", _ => "!" }, "{left:?} and {right:?}");
        }
    }
    // A null, as that of an empty field of a database, is only different. On the right it is not measured.
    for other in &right {
        for (a, b) in [(&Value::Null, other), (other, &Value::Null)] {
            assert_eq!((0..6).filter(|c| crate::host::holds(*c, a, b).unwrap()).collect::<Vec<_>>(), [1], "{a:?} and {b:?}");
        }
    }
}

/// Values of different kinds in DelphiScript, from 2,500 operations asked to TestComplete 15.86: the kind of what they give, and how it is written.
#[test]
fn values_of_different_kinds_in_delphiscript() {
    for (a, op, b, told) in [
        ("5", "+", "'12'", "5:17"), ("'12'", "-", "5", "5:7"), ("'12'", "*", "'2,5'", "5:30"), ("'12'", "+", "5", "5:17"), ("'12'", "+", "'12'", "8:1212"), ("'12.5'", "*", "2", "5:250"), ("'12'", "/", "5", "5:2,4"), ("'12'", "div", "2.5", "3:6"), ("-3", "mod", "'12'", "3:-3"),
        ("5", "+", "true", "3:4"), ("true", "-", "5", "3:-6"), ("true", "+", "true", "5:-2"), ("true", "*", "false", "5:0"), ("2.5", "-", "true", "5:3,5"), ("'12'", "-", "true", "5:13"), ("5", "/", "true", "5:-5"),
        ("5", "+", "Unassigned", "3:5"), ("true", "+", "Unassigned", "5:-1"), ("'abc'", "+", "Unassigned", "8:abc"), ("Unassigned", "+", "Unassigned", "0:"), ("'12'", "-", "Unassigned", "5:12"), ("Unassigned", "shl", "Unassigned", "0:"),
        ("'12'", "and", "5", "3:4"), ("5", "or", "'2,5'", "3:7"), ("'12'", "xor", "'12'", "3:0"), ("'12'", "and", "true", "11:true"), ("true", "xor", "'12'", "11:false"), ("true", "and", "5", "3:5"), ("0", "and", "'abc'", "3:0"), ("true", "or", "'abc'", "11:true"), ("false", "or", "Unassigned", "11:false"),
        ("5", "and", "Unassigned", "3:0"), ("'12'", "shl", "true", "3:0"), ("true", "shl", "5", "3:-32"),
        ("true", "=", "2.5", "11:false"), ("true", "=", "'12'", "11:true"), ("true", "=", "-1", "11:true"), ("true", ">", "false", "11:true"), ("true", ">", "-3", "11:true"), ("true", ">", "0", "11:false"), ("'12'", ">", "false", "11:true"), ("5", "<", "'12'", "11:true"), ("'5'", "<", "'12'", "11:false"),
        ("0", "=", "Unassigned", "11:false"), ("0", "<>", "Unassigned", "11:true"), ("0", "<=", "Unassigned", "11:true"), ("0", "<", "Unassigned", "11:false"), ("false", "=", "Unassigned", "11:true"), ("''", "=", "Unassigned", "11:true"), ("'abc'", ">", "Unassigned", "11:true"), ("5", ">", "Unassigned", "11:true"),
    ] {
        let said = ok(&format!("function f; var a, b, r; begin a := {a}; b := {b}; r := a {op} b; result := VarToStr(VarType(r)) + ':' + VarToStr(r); end;"));
        assert_eq!(said, told, "{a} {op} {b}");
    }
    for (code, told) in [("not a", "-13"), ("-a", "-12")] {
        assert_eq!(ok(&format!("function f; var a; begin a := '12'; result := VarToStr({code}); end;")), told);
    }
    assert_eq!(ok("function f; var a; begin result := VarToStr(not a) + VarToStr(-true) + VarToStr(nil = 0) + VarToStr(nil + 1) + VarToStr('12.5' + 1) + VarToStr('12.5' * 2); end;"), "-1-1true1126250");
    // First what it is divided by.
    for (code, why) in [("'abc' - 5", "(OleStr) into type (Double): 'abc'"), ("5 * ''", "into type (Double): ''"), ("'abc' = 5", "into type (Double): 'abc'"), ("5 < 'abc'", "into type (Double): 'abc'"), ("'abc' = true", "into type (Boolean): 'abc'"), ("true and 'abc'", "into type (Boolean): 'abc'"), ("'abc' and 0", "'abc'"),
        ("'abc' / 0", "Division by zero"), ("5 / Unassigned", "Division by zero"), ("5 / ''", "into type (Double): ''"), ("not 'abc'", "Invalid variant type conversion")] {
        let (left, right) = code.split_once(' ').unwrap();
        let said = if left == "not" { error(&format!("function f; var a; begin a := {right}; result := not a; end;")) } else { let (op, right) = right.split_once(' ').unwrap(); error(&format!("function f; var a, b; begin a := {left}; b := {right}; result := a {op} b; end;")) };
        assert!(said.contains(why), "{code}: {said}");
    }
    // A text is only joined to another one, and to what has no value.
    for other in ["1", "2.5", "true", "0"] {
        for code in [format!("'a' + {other}"), format!("{other} + 'a'"), format!("'' + {other}")] {
            assert!(error(&format!("function f; begin result := {code}; end;")).contains("Could not convert variant of type (OleStr) into type (Double)"), "{code}");
            let (left, right) = code.split_once(" + ").unwrap();
            assert!(error(&format!("function f; var a, b; begin a := {left}; b := {right}; result := a + b; end;")).contains("into type (Double)"), "{code}, held");
        }
    }
    for code in ["'On: ' + aqDateTime.Today", "aqDateTime.Now + ' is now'"] {
        assert!(error(&format!("function f; begin result := {code}; end;")).contains("into type (Date)"), "{code}");
    }
    assert_eq!(ok("function f; var a; begin result := 'a' + a + IntToStr(1) + VarToStr(true); end;"), "a1true");
}

/// A null is that of an empty field of a database, from 160 questions to TestComplete 15.86.
#[test]
fn a_null_is_less_than_anything() {
    let of = |code: &str| ok(&format!("function f; var b; begin b := Null; result := VarToStr({code}); end;"));
    for (code, told) in [("b = 0", "true"), ("b <> 0", "false"), ("b = ''", "false"), ("b <> ''", "true"), ("b = 5", "false"), ("b = true", "false"), ("b = Unassigned", "false"), ("b = b", "true"), ("b <> b", "false"), ("b < 'abc'", "true"), ("b < ''", "true"), ("b < 0", "true"),
        ("b < true", "true"), ("b < Unassigned", "true"), ("b < b", "false"), ("b > ''", "false"), ("b > true", "false"), ("b > b", "false"), ("5 > b", "true"), ("VarType(b + 1)", "1"), ("VarType(b + 'a')", "1"), ("b", "")] {
        assert_eq!(of(code), told, "{code}");
    }
    // To check it, only that something else is not one.
    let values = [Value::str("abc"), Value::str(""), Value::Int(5), Value::Int(0), Value::Bool(true), Value::Null];
    for code in 0..16 {
        for v in &values {
            let is = |a: &Value, b: &Value| crate::host::check_condition(code, a, b, true).unwrap();
            assert!(!is(&Value::Null, v), "{code} {v:?}");
            assert_eq!(is(v, &Value::Null), code == 1 && !matches!(v, Value::Null), "{v:?} {code}");
        }
    }
}

/// A regular expression that is not right is not in any text, and the log says it: the script goes on.
#[test]
fn a_wrong_expression_is_an_error_in_the_log() {
    for (code, told) in [("aqString.StrMatches('(', '(')", "false"), ("aqString.StrMatches('[z-a]', 'b')", "false"), ("aqObject.CompareProperty('x', cmpMatches, '(', true, lmNone)", "false"), ("aqObject.CompareProperty('x', cmpNotMatches, '[z-a]', true, lmNone)", "true"), ("aqString.StrMatches('\\', '\\')", "")] {
        let rt = runtime(&[("U", &format!("function f; begin result := VarToStr({code}); end;"))]);
        rt.log.start("p", "t");
        let said = rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).unwrap().text();
        let errors: Vec<_> = rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Error).map(|e| e.text.clone()).collect();
        if told.is_empty() {
            assert_eq!((said.as_str(), errors.len()), ("false", 0), "{code}");
        } else {
            assert_eq!((said.as_str(), &errors[..]), (told, &["An error occurred while creating a regular expression.".to_string()][..]), "{code}");
        }
    }
}

/// `nil` is a zero for a number, also in a variable, and `Unassigned` is not. With a text and an object that is not there, it is nothing.
#[test]
fn a_variable_with_nil_is_zero() {
    let said = ok("var g; function f; var a, b, c; begin a := nil; b := Unassigned; c := a; g := nil; result := VarToStr(a = 0) + VarToStr(a <> 0) + VarToStr(a = nil) + VarToStr(c = 0) + VarToStr(g = 0) + ' ' + VarToStr(b = 0) + VarToStr(b = '') + VarToStr(b = Unassigned) + VarToStr(a = '');
        a := Unassigned; g := b; result := result + ' ' + VarToStr(a = 0) + VarToStr(g = 0); a := 0; result := result + VarToStr(a = nil); end;");
    assert_eq!(said, "truefalsetruetruetrue falsetruetruetrue falsefalsetrue");
}

/// The value that is checked is turned into the kind of the expected one, asked to TestComplete 15.86 with `CompareProperty`.
#[test]
fn a_checked_value_takes_the_kind_of_the_expected_one() {
    let s = |t: &str| Value::str(t);
    let (i, f, b, no) = (Value::Int, Value::Float, Value::Bool, || Value::Empty);
    for (actual, code, expected, told) in [
        (b(true), 0, i(5), false), (i(5), 0, b(true), true), (s("12"), 0, b(true), true), (b(false), 0, i(0), true), (b(true), 3, b(false), true), (i(0), 2, b(true), true), (i(5), 3, b(false), true),
        (i(5), 2, s("12"), true), (i(5), 3, s("12"), false), (s("12"), 2, i(5), true), (s("12"), 2, f(2.5), true), (b(true), 3, s("12"), true), (b(true), 3, s("abc"), true), (b(true), 0, s("abc"), false),
        (s("12.5"), 0, f(12.5), false), (s("12,5"), 0, f(12.5), true), (f(2.5), 0, i(2), true), (i(2), 0, f(2.5), false), (s("abc"), 0, i(5), false), (s("abc"), 3, i(5), false), (s(""), 0, i(0), false), (s("abc"), 1, i(5), true),
        (no(), 0, i(0), true), (no(), 0, s(""), true), (no(), 0, no(), false), (i(5), 0, no(), false), (i(5), 2, no(), false), (s(""), 0, no(), false),
        (s("12"), 6, i(2), false), (s("abc"), 6, s(""), false), (s(""), 6, s(""), false), (s("abc"), 8, s(""), false), (s("abc"), 6, no(), false), (f(2.5), 6, i(5), false), (i(5), 8, i(5), false), (b(true), 6, b(true), false),
        // With what is not a text, neither a condition nor its opposite; with an empty one, the opposite.
        (b(true), 7, b(true), false), (s("12"), 7, i(33), false), (f(33.06), 9, f(2.5), false), (s("abc"), 7, i(0), false), (s("abc"), 11, i(0), false), (s("abc"), 13, i(0), false), (s("abc"), 7, no(), false), (s("abc"), 7, s(""), true), (s(""), 9, s(""), true), (i(5), 7, s("12"), true), (i(12), 9, s("12"), false),
        // Nothing is in an empty text, nor is an empty text in any.
        (s("abc"), 12, s(""), false), (s(""), 12, s(""), false), (s(""), 12, s("abc"), false), (s("abc"), 13, s(""), true), (s("abc"), 14, s(""), false), (s(""), 14, s("abc"), false), (s(""), 15, s("abc"), true), (s("b"), 14, s("abc"), true), (s("b"), 14, i(5), false), (s("b"), 15, i(5), false),
        // A text that is not a number is greater than one.
        (s("abc"), 2, i(5), true), (s("abc"), 4, b(true), true), (s("abc"), 2, f(2.5), true), (s("abc"), 5, i(5), false), (s(""), 2, i(5), true),
        // What is not a number is neither equal nor different.
        (f(f64::NAN), 0, i(0), false), (f(f64::NAN), 1, i(0), false), (f(f64::NAN), 0, f(0.0), false), (f(f64::NAN), 0, f(f64::NAN), false), (i(0), 1, f(f64::NAN), false),
        // A true is `-1`, also to look in it.
        (b(true), 6, s("-1"), true), (b(true), 7, s("-1"), false), (b(true), 6, s("True"), false), (b(true), 9, s("True"), true), (b(false), 8, s("0"), true), (b(true), 0, s("-1"), true), (b(true), 0, s("True"), false), (f(2.5), 6, s("2,5"), true), (s("abc"), 8, s("ab"), true),
    ] {
        assert_eq!(crate::host::check_condition(code, &actual, &expected, true).unwrap(), told, "{actual:?} {code} {expected:?}");
    }
}

#[test]
fn an_empty_value_is_zero_as_a_number() {
    assert_eq!(ok("function f; var v: OleVariant; begin result := IntToStr(v) + '/' + VarToStr(v) + '/' + IntToStr(7); end;"), "0//7");
}

#[test]
fn a_test_can_end_at_its_first_error() {
    let script = "function f; var i: integer; begin for i := 1 to 5 do begin Log.Message('m'); if i = 2 then Log.Error('e'); end; end;";
    for (stops, entries) in [(false, 6), (true, 3)] {
        let rt = runtime(&[("U", script)]);
        rt.log.start("p", "t");
        rt.log.stops.set(stops);
        let r = rt.find_routine(None, "f").unwrap();
        assert_eq!(matches!(rt.call(&r, vec![]), Err(Flow::Stop { all: false })), stops);
        assert_eq!(rt.log.results.borrow()[0].entries.len(), entries);
    }
}

#[test]
fn a_loop_without_end_is_cut() {
    let rt = runtime(&[("U", "function f; begin while true do Delay(1); end;")]);
    rt.log.start("p", "t");
    rt.log.until.set(Some(std::time::Instant::now() + Duration::from_millis(50)));
    let r = rt.find_routine(None, "f").unwrap();
    assert!(matches!(rt.call(&r, vec![]), Err(Flow::Stop { all: false })));
    assert!(rt.log.results.borrow()[0].entries[0].text.contains("longest time"));
}

#[test]
fn a_property_is_compared_in_the_type_of_the_expected_value() {
    let check = |code, actual: &str, expected| crate::host::check_condition(code, &Value::str(actual), &expected, true).unwrap();
    assert!(check(0, "33,06", Value::Int(33)) && !check(0, "33,60", Value::Int(33)));
    assert!(!check(0, "33,06", Value::Float(33.0)) && check(0, "33,06", Value::Float(33.06)));
    let day = crate::dates::parse("24/12/2026").unwrap();
    assert!(check(0, "24/12/26", Value::Date(day)) && !check(0, "25/12/26", Value::Date(day)) && !check(0, "", Value::Date(day)));
    assert!(!check(0, "", Value::Int(33)) && !check(0, "abc", Value::Int(33)) && check(6, "33,06", Value::str("6")) && !check(6, "33,06", Value::Int(6)));
    // The codes of TestComplete, each one with its opposite; the pattern can be of a part, and the last ones look for the value in the expected one.
    for (code, good, bad) in [(6, "ell", "zz"), (8, "He", "lo"), (10, "lo", "He"), (12, "^H.l", "^e"), (14, "x|Hello", "Hell")] {
        let of = |code, expected: &str| check(code, "Hello", Value::str(expected));
        assert_eq!([of(code, good), of(code, bad), of(code + 1, good), of(code + 1, bad)], [true, false, false, true], "{code}");
    }
    let folded = |code, expected: &str| crate::host::check_condition(code, &Value::str("Hello"), &Value::str(expected), false).unwrap();
    assert!(folded(8, "hE") && folded(12, r"^h\S+$") && folded(14, "xHELLO"));
}

/// A script that touches the database or another service right after a click: the program ends first.
#[test]
fn outside_the_program_everything_waits_for_it() {
    for (code, what) in [("ADO.CreateConnection.State", "a connection"), ("ADO.CreateADOQuery.RecordCount", "a query")] {
        let rt = runtime(&[("U", &format!("function f; begin result := {code}; end;"))]);
        rt.unsettled.set(true);
        let f = rt.find_routine(Some("u"), "f").unwrap();
        let _ = rt.call(&f, vec![]);
        assert!(!rt.unsettled.get(), "{what}");
    }
}

#[test]
fn each_project_waits_what_it_says() {
    let file = std::env::temp_dir().join(format!("openguitest-wait-{}.mds", std::process::id()));
    let wait = |settings: &str| {
        std::fs::write(&file, format!("<Root><children /><settings>{settings}</settings></Root>")).unwrap();
        Project::load(&file).unwrap().wait
    };
    assert_eq!(wait("<setting name=\"Playback_Runtime_AutoWaitTimeout\" type=\"2\" value=\"3500\" />"), Some(Duration::from_millis(3500)));
    assert_eq!(wait("<setting name=\"Playback_Runtime_DelayBetweenEvents\" type=\"2\" value=\"200\" />"), None);
    std::fs::remove_file(file).unwrap();
}

/// Steps that write down which ones they are: 0, 1 [1/0, 1/1], else [2/0], 3 (loop) [3/0], 4.
fn run_part(from: &[usize], to: &[usize]) -> Result<Vec<String>, Flow> {
    use crate::project::{Arg, Cond, KeywordTest, Kind, Named, Op};
    let op = |kind, children| Op { kind, wait: None, children };
    let say = |t: &str| op(Kind::Message(0, vec![Named { name: "MessageText".into(), arg: Arg::Value(Value::str(t)) }]), vec![]);
    let never = || Cond::Compare(0, Arg::Value(Value::Int(1)), Arg::Value(Value::Int(2)));
    let ops = vec![
        say("0"),
        op(Kind::If(never()), vec![say("1/0"), say("1/1")]),
        op(Kind::Else, vec![say("2/0")]),
        op(Kind::While(never()), vec![say("3/0")]),
        op(Kind::Group("g".into()), vec![say("4/0"), say("4/1")]),
        say("5"),
    ];
    let mut rt = runtime(&[]);
    rt.project.keywords.insert("t".into(), Rc::new(KeywordTest { name: "t".into(), tags: vec![], params: vec![], variables: vec![], ops }));
    rt.log.start("p", "t");
    crate::keyword::run_part(&rt, "t", vec![], crate::keyword::Part { from, to })?;
    rt.log.finish();
    let all = rt.log.results.borrow();
    Ok(all[0].entries.iter().filter(|e| e.level == crate::report::Level::Message).map(|e| e.text.clone()).collect())
}

#[test]
fn what_goes_wrong_is_caught() {
    use crate::project::{Arg, KeywordTest, Kind, Named, Op};
    let op = |kind, children| Op { kind, wait: None, children };
    let say = |arg| op(Kind::Message(0, vec![Named { name: "MessageText".into(), arg }]), vec![]);
    let text = |t: &str| say(Arg::Value(Value::str(t)));
    let bad = || op(Kind::Code(openguitest_formats::syntax::parse_snippet("Project.Variables.Lost").unwrap()), vec![]);
    let run = |ops| {
        let mut rt = runtime(&[]);
        rt.project.keywords.insert("t".into(), Rc::new(KeywordTest { name: "t".into(), tags: vec![], params: vec![], variables: vec![], ops }));
        rt.log.start("p", "t");
        let done = crate::keyword::run_part(&rt, "t", vec![], crate::keyword::Part { from: &[], to: &[] });
        rt.log.finish();
        let all = rt.log.results.borrow();
        (done.is_ok(), all[0].entries.iter().map(|e| e.text.clone()).collect::<Vec<_>>())
    };
    let caught = "An error occurred while executing the code snippet: the project variable 'Lost' does not exist";
    // Nothing goes wrong: the `Catch` does nothing, and the `Finally`, always.
    assert_eq!(run(vec![op(Kind::Try, vec![text("a")]), op(Kind::Catch(1), vec![text("b")]), op(Kind::Finally, vec![text("c")]), text("d")]), (true, vec!["a".into(), "c".into(), "d".into()]));
    // What has gone wrong is the last result, and the test goes on.
    assert_eq!(run(vec![op(Kind::Try, vec![bad(), text("a")]), op(Kind::Catch(1), vec![say(Arg::LastResult)]), op(Kind::Finally, vec![text("c")]), text("d")]), (true, vec![caught.into(), "c".into(), "d".into()]));
    // Without a `Catch` it goes on being wrong after the `Finally`.
    let (right, said) = run(vec![op(Kind::Try, vec![bad()]), op(Kind::Finally, vec![text("c")]), text("d")]);
    assert!(!right && said.contains(&"c".to_string()) && !said.contains(&"d".to_string()), "{said:?}");
    // In a routine too, but in TestComplete it makes the test fail: that is said, once.
    let routine = || op(Kind::Script { unit: "U".into(), routine: "f".into(), args: vec![] }, vec![]);
    let mut rt = runtime(&[("U", "function f; begin Result := Project.Variables.Lost; end;")]);
    let ops = vec![op(Kind::Try, vec![routine(), text("a")]), op(Kind::Catch(1), vec![say(Arg::LastResult)]), op(Kind::Try, vec![routine()]), op(Kind::Catch(1), vec![]), text("d")];
    rt.project.keywords.insert("t".into(), Rc::new(KeywordTest { name: "t".into(), tags: vec![], params: vec![], variables: vec![], ops }));
    rt.log.start("p", "t");
    assert!(crate::keyword::run_part(&rt, "t", vec![], crate::keyword::Part { from: &[], to: &[] }).is_ok());
    rt.log.finish();
    {
        let all = rt.log.results.borrow();
        let said: Vec<_> = all[0].entries.iter().map(|e| (e.level, e.text.as_str())).collect();
        assert!(matches!(said[..], [(crate::report::Level::Warning, warned), (_, caught), (_, "d")] if warned.contains("In TestComplete") && caught.starts_with("the project variable 'Lost' does not exist")), "{said:?}");
    }
    // What goes wrong inside the `Catch` is another thing.
    let (right, said) = run(vec![op(Kind::Try, vec![bad()]), op(Kind::Catch(1), vec![bad()]), op(Kind::Finally, vec![text("c")]), text("d")]);
    println!("{right} {said:?}");
    assert!(!right && !said.contains(&"d".to_string()));
}

#[test]
fn a_test_can_run_only_from_a_step_to_another() {
    assert_eq!(run_part(&[], &[]).unwrap(), ["0", "2/0", "4/0", "4/1", "5"]);
    // Entering an "If" does not look at its condition, and its "Else" is not run after it.
    assert_eq!(run_part(&[1, 1], &[]).unwrap(), ["1/1", "4/0", "4/1", "5"]);
    assert_eq!(run_part(&[1], &[2]).unwrap(), ["2/0"]);
    assert_eq!(run_part(&[2], &[2]).unwrap(), ["2/0"]);
    assert_eq!(run_part(&[2, 0], &[4, 0]).unwrap(), ["2/0", "4/0"]);
    assert_eq!(run_part(&[4, 1], &[4]).unwrap(), ["4/1"]);
    assert_eq!(run_part(&[], &[0]).unwrap(), ["0"]);
    for (from, to) in [(&[3, 0][..], &[][..]), (&[9], &[]), (&[5], &[4, 1])] {
        assert!(run_part(from, to).is_err(), "{from:?} {to:?}");
    }
}

/// An action of a test, from the program to the files that are read by people, the editor and Jenkins.
#[test]
fn each_step_leaves_its_picture() {
    use crate::report::Level;
    use crate::settings::Pictures;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;
    struct Edit;
    impl crate::value::Object for Edit {
        fn describe(&self) -> String {
            "Aliases.X.Edit".into()
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn invoke(&self, _: &Runtime, _: &str, _: &[Value]) -> Result<Value, Flow> {
            Ok(Value::Empty)
        }
    }
    // Where nobody sees it.
    let window = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("EDIT"), w!("one"), WS_POPUP | WS_VISIBLE, -4000, -4000, 120, 30, None, None, None, None) }.unwrap();
    let folder = std::env::temp_dir().join(format!("openguitest-steps-{}", std::process::id()));
    crate::status::begin(1);
    crate::status::app(std::process::id(), "Program");
    let files = |when: Pictures| {
        let rt = runtime(&[]);
        rt.log.keep_pictures(when, &folder);
        rt.log.start("p", "t");
        crate::app::note(&rt, &Edit, None, "Click", &[Value::Int(3), Value::Int(4)]);
        unsafe { SetWindowTextW(window, w!("other")) }.unwrap();
        crate::app::note(&rt, &Edit, None, "Keys", &[Value::str("my password")]);
        // This one does nothing in the program.
        crate::app::note(&rt, &Edit, None, "Caption", &[]);
        rt.log.add(Level::Checkpoint, "well", "");
        rt.log.finish();
        rt.log.save(&folder, "s").unwrap();
        crate::tclog::export(&rt.log, "s", &folder.join("s.htmlx"), &folder, true).unwrap();
        let said: Vec<String> = rt.log.results.borrow()[0].entries.iter().map(|e| e.text.clone()).collect();
        let pictures = std::fs::read_dir(folder.join("pictures")).map_or(0, |d| d.count());
        rt.log.drop_pictures(&folder);
        (said, pictures)
    };
    let (said, pictures) = files(Pictures::Steps);
    let read = |name: &str| String::from_utf8_lossy(&std::fs::read(folder.join(name)).unwrap()).into_owned();
    assert_eq!(said, ["Aliases.X.Edit.Click(3, 4)", "Aliases.X.Edit.Keys(…)", "well"]);
    // What is checked is seen as it was before pressing the keys, and that is not kept again. Unless another test of this same
    // process opens a window meanwhile.
    assert!([2, 3].contains(&pictures), "{pictures}");
    assert!(read("junit.xml").matches("[[ATTACHMENT|").count() == 3 && read("junit.xml").contains("pictures\\0-0.png]]"));
    assert_eq!(read("report.html").matches("<img src=\"pictures/").count(), pictures);
    let page = read("s.htmlx");
    assert!(page.contains("PK\u{1}\u{2}") && page.matches("pictures/0-0.png").count() >= 2 && page.matches("PNG\r\n").count() == pictures);
    assert!(!folder.join("pictures").exists());
    // What is done is always written; its pictures, only when they are wanted.
    assert_eq!(files(Pictures::Log), (said.clone(), 1));
    assert_eq!(files(Pictures::Errors), (said, 0));
    unsafe { DestroyWindow(window) }.unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}

/// Copies the suite of the tests of `formats` to a folder, with other scripts.
fn small_suite(name: &str, script: &str, variables: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("openguitest-{name}-{}", std::process::id()));
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../formats/tests/fixture");
    for (file, to) in [("S.pjs", "S/S.pjs"), ("P.mds", "P/P.mds"), ("K.tcKDT", "P/K/K.tcKDT"), ("First.tcKDTest", "P/K/First.tcKDTest"), ("Map.tcNM", "P/Map.tcNM"), ("Script.tcScript", "P/Script/Script.tcScript"), ("More.sd", "P/Script/More.sd")] {
        let to = dir.join(to);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(from.join(file), to).unwrap();
    }
    std::fs::write(dir.join("P/Script/Tools.sd"), script).unwrap();
    let suite = std::fs::read_to_string(dir.join("S/S.pjs")).unwrap();
    std::fs::write(dir.join("S/S.pjs"), suite.replace("</Root>", &format!("<variables key=\"{{V}}\"><data Version=\"4\"><Items>{variables}</Items></data></variables></Root>"))).unwrap();
    dir
}

/// What somebody runs first: nothing is missing in it, and its paths are worth in any computer.
#[test]
fn the_examples_are_right() {
    crate::python::pretended::UNREAD.set(true);
    examples();
}

/// The same, with the scripts of Python.
#[test]
#[ignore = "needs Python"]
fn the_examples_of_python_are_right() {
    examples();
}

fn examples() {
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let mut count = 0;
    for example in std::fs::read_dir(home).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()) {
        let name = example.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(crate::check::run(&[example.join(format!("{name}.pjs"))]), Ok(true), "{name}");
        for project in std::fs::read_dir(&example).unwrap().map(|e| e.unwrap().path().join("TestedApps/TestedApps.tcTAs")).filter(|p| p.is_file()) {
            let apps = std::fs::read_to_string(&project).unwrap();
            let paths: Vec<_> = apps.split("filePath=\"").skip(1).map(|p| p.split('"').next().unwrap()).collect();
            assert!(!paths.is_empty() && paths.iter().all(|p| *p == r"..\..\App\"), "{}: {paths:?}", project.display());
            count += 1;
        }
    }
    assert!(count > 0);
}

#[test]
fn what_is_not_in_the_plan_can_be_run() {
    let dir = small_suite("loose", "procedure Needs(a); begin end;\n// @fast @web\nprocedure One; begin end;\n// @fast\nprocedure Two(a = 1); begin end;", "");
    let suite = dir.join("S/S.pjs").to_string_lossy().into_owned();
    let of = |given: &[&str]| crate::options(&[&[suite.as_str()], given].concat().iter().map(|a| a.to_string()).collect::<Vec<_>>());
    let runs = |given: &[&str]| {
        let o = of(given).unwrap();
        crate::look_over(&o)?;
        let p = crate::load(&o, &dir.join("P/P.mds"))?;
        let list = p.runnable();
        assert!(list.iter().all(|(_, i)| p.target(&i.moniker).is_some()));
        Ok::<_, String>(list.into_iter().map(|(n, _)| n).collect::<Vec<_>>().join(", "))
    };
    assert_eq!(runs(&[]).unwrap(), "Group / First");
    assert_eq!(runs(&["--item", "script|tools|two", "--item", "KeywordTests|First"]).unwrap(), "Tools.Two, First");
    assert_eq!(runs(&["--tags", "@fast"]).unwrap(), "Tools.One, Tools.Two");
    assert_eq!(runs(&["--tags", "@fast and not @web", "--item", "KeywordTests|First"]).unwrap(), "First, Tools.Two");
    let test = dir.join("P/K/First.tcKDTest");
    std::fs::write(&test, std::fs::read_to_string(&test).unwrap().replace("<TestData>", "<TestData Tags=\"@web-shop @fast\">")).unwrap();
    assert_eq!(runs(&["--tags", "@fast"]).unwrap(), "First, Tools.One, Tools.Two");
    assert_eq!(runs(&["--tags", "@web-shop"]).unwrap(), "First");
    assert!(runs(&["--tags", "@none"]).unwrap_err().contains("those tags"));
    assert!(runs(&["--item", "KeywordTests|Lost"]).unwrap_err().contains("there is no"));
    assert!(runs(&["--item", "Script|Tools|Needs"]).unwrap_err().contains("the parameter a"));
    assert!(of(&["--tags", "fast"]).is_err() && of(&["--variable", "1a=2"]).is_err() && of(&["--variable", "a"]).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Measured in TestComplete 15.86: a variable keeps its own kind, is read when the test begins, and gives nothing when it does not exist.
#[test]
fn a_parameter_of_the_plan_takes_a_variable() {
    let dir = small_suite("planned", "", "");
    let mds = dir.join("P/P.mds");
    let own = std::fs::read_to_string(&mds).unwrap();
    let given = |attributes: &str| {
        std::fs::write(&mds, own.replace(r#"type="1" localVarName="" value="A &amp; B""#, attributes)).unwrap();
        let o = crate::options(&[dir.join("S/S.pjs").to_string_lossy().into_owned()]).unwrap();
        let p = crate::load(&o, &mds).unwrap();
        let rt = runtime(&[]);
        rt.variables.borrow_mut().insert("count".into(), Value::Int(77));
        rt.suite.variables.borrow_mut().insert("shared".into(), Value::str("of the suite"));
        let item = p.runnable().into_iter().next().unwrap().1;
        crate::keyword::planned(&rt, &p.keywords["first"], &item.params).remove(0).unwrap()
    };
    assert!(matches!(given(r#"type="1" localVarName="" value="x""#), Value::Str(s) if &*s == "x"));
    // The parameter is a text or a yes or no, and what comes is a number.
    for kind in [1, 2] {
        assert!(matches!(given(&format!(r#"type="{kind}" localVarName="Count" localVarLevel="1" value="""#)), Value::Int(77)));
    }
    assert_eq!(given(r#"type="3" localVarName="shared" localVarLevel="0" value="""#).text(), "of the suite");
    assert!(matches!(given(r#"type="0" localVarName="none" localVarLevel="1" value="""#), Value::Empty));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_suite_has_variables_too() {
    let list = r#"<Variable Name="Shared" Type="Integer" Local="False"><DefValue IntValue="3" /></Variable><Variable Name="Text" Type="String" Local="False"><DefValue StrValue="a" /></Variable>"#;
    let dir = small_suite("suitevars", "", list);
    let suite = dir.join("S/S.pjs");
    let args: Vec<String> = [&*suite.to_string_lossy(), "--suite-variable", "shared=7", "--suite-variable", "New=x=y"].iter().map(|a| a.to_string()).collect();
    let o = crate::options(&args).unwrap();
    let shared = crate::suites(&o, &crate::chosen(&o).unwrap()).unwrap().into_values().next().unwrap();
    let call = |code: &str| {
        let mut rt = runtime(&[("U", &format!("function f; begin {code} end;"))]);
        rt.suite = shared.clone();
        rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text())
    };
    assert_eq!(call("result := ProjectSuite.Variables.Shared + 1;").unwrap(), "8");
    assert_eq!(call("result := ProjectSuite.Variables.New + ProjectSuite.Variables.VariableByName('Text');").unwrap(), "x=ya");
    // What a project leaves in them is there for the next one.
    call("ProjectSuite.Variables.Shared := 9;").unwrap();
    assert_eq!(call("result := ProjectSuite.Variables.Shared;").unwrap(), "9");
    assert_eq!(call("result := ProjectSuite.FileName;").unwrap(), suite.to_string_lossy().replace('/', "\\"));
    assert!(call("result := ProjectSuite.Path;").unwrap().ends_with("\\S\\"));
    // Those declared go first, in their order.
    assert_eq!(call("result := ProjectSuite.Variables.GetVariableName(1) + ProjectSuite.Variables.GetVariableType(0) + ProjectSuite.Variables.GetVariableType('new') + VarToStr(ProjectSuite.Variables.VariableCount);").unwrap(), "TextIntegerString3");
    assert_eq!(call("result := ProjectSuite.Variables.GetVariableDefaultValue('Shared');").unwrap(), "3");
    assert_eq!(call("ProjectSuite.Variables.AddVariable('n', 'Integer'); result := ProjectSuite.Variables.n + 1; ProjectSuite.Variables.RemoveVariable('n');").unwrap(), "1");
    for wrong in ["GetVariableName(9)", "GetVariableType('Lost')", "AddVariable('text', 'String')"] {
        assert!(call(&format!("ProjectSuite.Variables.{wrong};")).is_err(), "{wrong}");
    }
    // Seen and changed in a pause.
    let mut rt = runtime(&[]);
    rt.suite = shared.clone();
    assert!(rt.project_values().iter().any(|v| v.scope == "suite" && v.name == "Shared" && v.value == "9"));
    rt.set_shown("suite", "Shared", "4").unwrap();
    assert!(rt.set_shown("suite", "Shared", "x").is_err());
    assert_eq!(call("result := ProjectSuite.Variables.Shared;").unwrap(), "4");
    assert!(matches!(call("result := ProjectSuite.Variables.Lost;"), Err(Flow::Error(e)) if e.contains("the suite variable 'Lost' does not exist")));
    assert_eq!(ok("function f; begin result := Project.FileName; end;").as_str(), "C:\\p\\p.mds");
    let wrong = crate::options(&[args[0].clone(), "--suite-variable".into(), "Shared=x".into()]).unwrap();
    assert!(crate::look_over(&wrong).unwrap_err().contains("whole number"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// Every option is explained, and one that is not is told apart from one without its value.
#[test]
fn options_are_the_ones_of_the_help() {
    let said = |a: &[&str]| crate::options(&a.iter().map(|a| a.to_string()).collect::<Vec<_>>()).map_or_else(|e| e, |_| String::new());
    for f in crate::FLAGS {
        assert_eq!(said(&["s.pjs", f]), "", "{f}");
    }
    assert!(said(&["s.pjs", "--no-prepare"]).contains("unknown option") && said(&["s.pjs", "--wait"]).contains("the value of"));
    assert_eq!(said(&["s.pjs", "--files", "C:\\x", "--printers", "A,B", "--suites", "%TEMP%", "--wait", "3"]), "");
}

/// Runs with orders: each one, when it is stopped, after looking at how it is.
pub type Orders = Vec<(&'static str, Box<dyn Fn(&crate::debug::Paused) + Send>)>;

fn debugged(first: &str, orders: Orders, run: impl FnOnce(&mut Runtime)) {
    let rt = runtime(&[("U", "function g(n);\nvar k;\nbegin\n  k := n + 1;\n  if k > 5 then\n    result := k\n  else\n    result := 0;\nend;\nfunction f;\nbegin\n  result := g(2);\n  result := result + g(7);\nend;")]);
    debugged_in(rt, first, orders, run)
}

pub fn debugged_in(mut rt: Runtime, first: &str, orders: Orders, run: impl FnOnce(&mut Runtime)) {
    let d = std::sync::Arc::new(crate::debug::Debugger::new());
    d.tell(Some(first));
    rt.debug = Some(d.clone());
    let other = std::thread::spawn(move || {
        let mut turn = 0;
        for (order, look) in orders {
            let limit = std::time::Instant::now() + Duration::from_secs(120);
            let p = loop {
                if let Some(p) = d.paused().filter(|p| p.turn > turn) {
                    break p;
                }
                assert!(std::time::Instant::now() < limit, "it does not stop before «{order}»");
                std::thread::sleep(Duration::from_millis(2));
            };
            turn = p.turn;
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| look(&p))).is_err() {
                // Without this, the other side would wait for ever.
                d.tell(None);
                panic!("before «{order}»");
            }
            d.tell(Some(order));
        }
    });
    run(&mut rt);
    other.join().unwrap();
}

#[test]
fn the_scripts_of_other_languages_stop_at_their_lines() {
    let js = "function g(n) {\n  var k = 0, o = { a: [1] };\n  k = n + 1;\n  if (k > 5)\n    return k;\n  return 0;\n}\nfunction f() {\n  var r = g(2);\n  r = r + g(7);\n  return r;\n}";
    let vb = "Function g(n)\r\n  Dim k, o\r\n  k = n + 1\r\n  If k > 5 Then\r\n    g = k : Exit Function\r\n  End If\r\n  g = 0\r\nEnd Function\r\nFunction f\r\n  r = g(2)\r\n  r = r + g(7)\r\n  f = r\r\nEnd Function";
    for (file, code, [stop, second, last], (first, end)) in [("U.js", js, [3, 4, 6], (9, 11)), ("U.sj", js, [3, 4, 6], (9, 11)), ("U.svb", vb, [3, 4, 7], (10, 12))] {
        let rt = runtime_of(&[(file, code)]);
        let at = |lines: Vec<(&'static str, u32)>| Box::new(move |p: &crate::debug::Paused| {
            assert_eq!(p.stack.iter().map(|x| (x.0.as_str(), x.1.clone().unwrap_err())).collect::<Vec<_>>(), lines);
        });
        let value = |p: &crate::debug::Paused, name: &str| p.values.iter().find(|v| v.name == name).map(|v| v.value.clone());
        let bad = if file == "U.svb" { "eval\t1 +" } else { "eval\tnothing.x" };
        debugged_in(rt, &format!("breaks\tline|U|{stop}"), vec![
            ("over", at(vec![("U.f", first), ("U.g", stop)])),
            ("set\tlocal\tk\t9", Box::new(move |p| {
                assert_eq!((value(p, "n"), value(p, "k")), (Some("2".into()), Some("3".into())));
                assert!(p.stack.last().unwrap().1 == Err(second) && (file == "U.svb" || file == "U.sj" || value(p, "o") == Some("{\"a\":[1]}".into())), "{:?}", p.values);
            })),
            ("set\tlocal\tk\tx", Box::new(move |p| assert!(value(p, "k") == Some("9".into()) && p.answer.is_none(), "{:?}", p.answer))),
            ("eval\tk * 2", Box::new(|p| assert!(p.answer.as_ref().unwrap().1.contains("is not a whole number")))),
            (bad, Box::new(|p| assert_eq!(p.answer, Some(("k * 2".into(), "18".into(), false))))),
            ("eval\tk = 3", Box::new(|p| assert!(p.answer.as_ref().unwrap().2, "{:?}", p.answer))),
            ("watch\tn + 100\tlost.x", Box::new(move |p| assert_eq!(value(p, "k"), Some("3".into())))),
            ("watch", Box::new(|p| assert_eq!((p.values[0].scope, p.values[0].value.as_str(), p.values[1].kind), ("watch", "102", "error")))),
            ("over", Box::new(|_| {})),
            ("out", at(vec![("U.f", first), ("U.g", last)])),
            ("over", at(vec![("U.f", first + 1)])),
            // The next call stops where it was told to.
            ("out", at(vec![("U.f", first + 1), ("U.g", stop)])),
            ("go", at(vec![("U.f", end)])),
        ], |rt| assert_eq!(rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).unwrap().text(), "8", "{file}"));
    }
}

/// Told to end while it goes step by step, what cleans up runs without stopping.
#[test]
fn what_cleans_up_after_a_stop_does_not_stop() {
    let rt = runtime(&[("U", "function f;\nbegin\n  try\n    Project.Variables.A := 1;\n    Project.Variables.A := 2;\n  finally\n    Project.Variables.B := 1;\n    Project.Variables.B := 2;\n  end;\nend;")]);
    rt.variables.borrow_mut().extend([("a".into(), Value::Int(0)), ("b".into(), Value::Int(0))]);
    let d = crate::debug::Debugger::new();
    for line in ["breaks\tline|U|7", "pause"] {
        d.tell(Some(line));
    }
    let at = |n| crate::debug::Place::Line("u".into(), n);
    let mut rt = rt;
    rt.debug = Some(std::sync::Arc::new(d));
    assert!(crate::debug::may_stop(&rt, &at(4)) && crate::debug::may_stop(&rt, &at(7)));
    rt.debug.as_ref().unwrap().end_for_tests();
    assert!(!crate::debug::may_stop(&rt, &at(4)) && !crate::debug::may_stop(&rt, &at(7)));
    assert!(rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).is_ok());
}

/// One with a condition only stops when it is true, and when it cannot be known.
#[test]
fn a_place_with_a_condition_stops_when_it_is_true() {
    let js = "function f() {\n  var s = 0;\n  for (var i = 1; i <= 9; i++) {\n    s = s + i;\n  }\n  return s;\n}";
    let vb = "Function f\r\n  s = 0\r\n  For i = 1 To 9\r\n    s = s + i\r\n  Next\r\n  f = s\r\nEnd Function";
    let own = "function f;\nvar i, s;\nbegin\n  s := 0;\n  for i := 1 to 9 do\n    s := s + i;\n  result := s;\nend;";
    for (file, code, line, equal) in [("U.js", js, 4, "=="), ("U.sj", js, 4, "=="), ("U.svb", vb, 4, "="), ("U.sd", own, 6, "=")] {
        let value = |p: &crate::debug::Paused, name: &str| p.values.iter().find(|v| v.name == name).map(|v| v.value.clone());
        let whole = |rt: &mut Runtime| assert_eq!(rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).unwrap().text(), "45", "{file}");
        debugged_in(runtime_of(&[(file, code)]), &format!("breaks\tline|U|{line}|i {equal} 7"), vec![
            ("go", Box::new(move |p| assert_eq!((value(p, "i"), p.answer.is_none()), (Some("7".into()), true), "{file}: {:?}", p.values))),
        ], whole);
        let each = |n: usize| -> (&'static str, Box<dyn Fn(&crate::debug::Paused) + Send>) {
            ("go", Box::new(move |p| assert!(value(p, "i") == Some(n.to_string()) && p.answer.as_ref().is_some_and(|a| a.0 == "lost.x" && a.2), "{file}: {:?}", p.answer)))
        };
        debugged_in(runtime_of(&[(file, code)]), &format!("breaks\tline|U|{line}|lost.x"), (1..=9).map(each).collect(), whole);
    }
}

#[test]
fn a_script_stops_at_its_lines() {
    let at = |lines: &'static [u32]| Box::new(move |p: &crate::debug::Paused| assert_eq!(p.stack.iter().map(|x| x.1.clone().unwrap_err()).collect::<Vec<_>>(), lines));
    let value = |p: &crate::debug::Paused, name: &str| p.values.iter().find(|v| v.name == name).unwrap().value.clone();
    debugged("breaks\tline|U|4", vec![
        ("over", at(&[12, 4])),
        ("set\tlocal\tk\t9", Box::new(move |p| assert_eq!((p.stack[1].1.clone(), value(p, "n"), value(p, "k")), (Err(5), "2".into(), "3".into())))),
        ("eval\tk * 2", Box::new(move |p| assert_eq!(value(p, "k"), "9"))),
        ("set\tlocal\tk\tx", Box::new(|p| assert_eq!(p.answer, Some(("k * 2".into(), "18".into(), false))))),
        ("eval\tnothing.x", Box::new(|p| assert!(p.answer.as_ref().unwrap().1.contains("is not a whole number")))),
        ("watch\tn + 100", Box::new(|p| assert!(p.answer.as_ref().unwrap().2))),
        ("breaks", Box::new(|p| assert_eq!((p.values[0].scope, p.values[0].value.as_str()), ("watch", "102")))),
    ], |rt| {
        let d = rt.debug.clone().unwrap();
        // Those that come after the last look.
        std::thread::spawn(move || {
            // What is watched is only there in the last one. A busy computer takes longer than any fixed time.
            let limit = std::time::Instant::now() + Duration::from_secs(120);
            while !d.paused().is_some_and(|p| p.values.iter().any(|v| v.scope == "watch")) {
                assert!(std::time::Instant::now() < limit);
                std::thread::sleep(Duration::from_millis(2));
            }
            std::thread::sleep(Duration::from_millis(400));
            d.tell(Some("out"));
        });
        let r = rt.find_routine(Some("u"), "f").unwrap();
        let d = rt.debug.clone().unwrap();
        std::thread::spawn(move || {
            // Out of `g`, in the next line of `f`.
            let limit = std::time::Instant::now() + Duration::from_secs(120);
            while !d.paused().is_some_and(|p| p.stack.len() == 1 && p.stack[0].1 == Err(13)) {
                assert!(std::time::Instant::now() < limit);
                std::thread::sleep(Duration::from_millis(2));
            }
            d.tell(Some("go"));
        });
        assert_eq!(rt.call(&r, vec![]).unwrap().text(), "17");
    });
}

/// The button of the window of a run that somebody follows makes the same pause as theirs, and both can go on.
#[test]
fn the_window_and_who_follows_the_run_share_the_pause() {
    use crate::hold::Now;
    for ends in ["window", "other"] {
        let mut rt = runtime(&[("U", "function f;\nvar i;\nbegin\n  result := 0;\n  while result < 1 do begin\n    Delay(1);\n    if Project.Variables.Go = 1 then result := 1;\n  end;\nend;")]);
        rt.variables.borrow_mut().insert("go".into(), Value::Int(0));
        let d = std::sync::Arc::new(crate::debug::Debugger::new());
        d.tell(Some("breaks"));
        rt.debug = Some(d.clone());
        let other = std::thread::spawn(move || {
            // Asked for and taken back.
            d.turn();
            d.turn();
            d.turn();
            let limit = std::time::Instant::now() + Duration::from_secs(120);
            while d.now() != Now::Paused {
                assert!(std::time::Instant::now() < limit);
                std::thread::sleep(Duration::from_millis(1));
            }
            let seen = !d.paused().unwrap().stack.is_empty();
            d.tell(Some("set\tproject\tGo\t1"));
            if ends == "window" { d.turn() } else { d.tell(Some("go")) }
            seen
        });
        rt.log.start("p", "f");
        assert_eq!(rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap().text(), "1");
        assert!(other.join().unwrap() && rt.debug.as_ref().unwrap().now() == Now::Runs);
        rt.log.finish();
        assert_eq!(rt.log.results.borrow()[0].entries.iter().filter(|e| e.text.starts_with("paused by the user for")).count(), 1);
    }
}

#[test]
fn without_anybody_it_does_not_stop() {
    let mut rt = runtime(&[("U", "function f;\nbegin\n  result := 1;\nend;")]);
    let d = std::sync::Arc::new(crate::debug::Debugger::new());
    d.tell(Some("breaks\tline|U|3"));
    d.tell(None);
    rt.debug = Some(d);
    let r = rt.find_routine(Some("u"), "f").unwrap();
    assert!(matches!(rt.call(&r, vec![]), Ok(Value::Int(1))));
}

#[test]
fn the_rows_of_a_file_are_gone_through() {
    let file = std::env::temp_dir().join(format!("openguitest-ddt-{}.csv", std::process::id()));
    std::fs::write(&file, "City,People\nElche,240000\nAlcoy,59000\n").unwrap();
    let src = format!("var seen;\nprocedure each;\nbegin\n  seen := seen + DDT.CurrentDriver.Value['City'] + ' ';\nend;\nfunction f;\nvar d, t, i;\nbegin\n  d := DDT.CSVDriver('{}');\n  Project.Variables.AddVariable('T', 'Table');\n  t := Project.Variables.VariableByName['T'];\n  for i := 0 to d.ColumnCount - 1 do t.AddColumn(d.ColumnName[i]);\n  t.RowCount := 0;\n  while not DDT.CurrentDriver.EOF do begin\n    t.RowCount := t.RowCount + 1;\n    for i := 0 to d.ColumnCount - 1 do t.Item(i, t.RowCount - 1) := d.Value[i];\n    d.Next;\n  end;\n  d.First;\n  seen := '';\n  d.DriveMethod('U.each');\n  DDT.CloseDriver(d.Name);\n  result := seen + IntToStr(t.RowCount) + ' ' + t.ColumnName(1) + ' ' + IntToStr(t.Item('People', 1) + 1);\nend;", file.display());
    let r = run(&src, vec![]);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(r.unwrap(), "Elche Alcoy 2 People 59001");
    assert!(error("function f; begin result := DDT.CurrentDriver.EOF; end;").contains("no open data source"));
}

/// Every helper that `check` takes for good is there: whatever it says of these values, it is not that it does not exist.
#[test]
fn helpers_are_all_there() {
    let rt = runtime(&[]);
    // What the editor offers of the others too, but what stops the run, looks at the programs that are open or, as `WshShell`, does things in Windows. Of `WMI`, what goes through all the computer takes minutes.
    let others = openguitest_formats::members::OBJECTS.iter().filter(|o| !["Sys", "Runner", "Regions", "WshShell"].contains(&o.0));
    for (object, members) in crate::aq::MEMBERS.iter().chain(others) {
        for m in members.split_whitespace().filter(|m| *m != "SetCurrentFolder" && !(*object == "WMI" && (m.starts_with("Post") || *m == "CreateProcess"))) {
            let Some(Value::Obj(o)) = crate::host::global(&object.to_lowercase()) else { panic!("{object}") };
            if let Err(Flow::Error(e)) = o.invoke(&rt, m, &[Value::str(r"Z:\\not\\there"), Value::Int(0), Value::Int(0)]) {
                assert!(!e.contains("not implemented"), "{e}");
            }
        }
    }
    assert!(crate::aq::has("aqFile", "GetSize") == Some(true) && crate::aq::has("aqFile", "Nothing") == Some(false) && crate::aq::has("Log", "x").is_none());
}

/// The same, with what they give: what the editor offers of it is there.
#[test]
fn what_is_given_is_all_there() {
    use openguitest_formats::members::all_of;
    let rt = runtime(&[]);
    let own = std::env::current_exe().unwrap();
    let (own, mut lost) = (own.display(), Vec::new());
    let given = |code: &str| match rt.eval(&crate::syntax::parse_expression(code).unwrap()) {
        Ok(Value::Obj(o)) => o,
        other => panic!("{code}: {:?}", other.map(|v| v.text())),
    };
    for (code, name) in [
        ("Sys.OSInfo", "OSInfo"), ("Utils.Picture", "Picture"), ("Utils.Point", "Point"), ("Utils.Rect", "Rect"), ("Utils.Size", "Size"), ("Utils.Timers", "Timers"), ("Utils.Timers.Add(100000, 'a.b', false)", "Timer"),
        (&format!("aqFile.OpenTextFile('{own}', aqFile.faRead, aqFile.ctANSI)"), "TextFile"), (&format!("aqFile.OpenBinaryFile('{own}', aqFile.faRead)"), "BinaryFile"),
        (&format!("aqFileSystem.GetFileInfo('{own}').ParentFolder"), "Folder"), (&format!("aqFileSystem.GetFileInfo('{own}').ParentFolder.Files"), "FileItems"), (&format!("aqFileSystem.GetFileInfo('{own}').Drive"), "Drive"), ("aqFileSystem.Drives", "Drives"),
        ("aqHttp.CreateGetRequest('http://localhost:1/')", "HttpRequest"), ("aqObject.GetProperties(Utils)", "Properties"), ("aqObject.GetMethods(Utils)", "Methods"), ("aqObject.GetMethods(Utils).Next", "Method"),
        ("ADO.CreateADOQuery.Parameters", "Parameters"), ("ADO.CreateADOQuery.Parameters.ParamByName('a')", "Parameter"), ("HISUtils.RegExpr", "RegExpr"), ("HISUtils.StopWatch", "StopWatch"),
        ("Log.CallStackSettings", "CallStackSettings"), ("Options.Run", "RunOptions"), ("XML.CreateCheckpointOptions", "XmlCheckpointOptions"), ("DLL.Options", "DLLOptions"), ("Project.TestItems", "TestItems"), ("Project.Logs", "Logs"),
    ] {
        let o = given(code);
        for (m, _) in all_of(name).into_iter().filter(|m| !["Copy", "Delete", "Move", "SaveToClipboard", "SaveToFile", "Send", "SetAttributes"].contains(&m.0)) {
            // Without its name, it is another error.
            if let Err(Flow::Error(e)) = o.invoke(&rt, m, if m == "ParamByName" { &[Value::Null] } else { &[] }) {
                if ["not implemented", "has no '", "Undeclared identifier"].iter().any(|w| e.contains(w)) {
                    lost.push(format!("{name}.{m}: {e}"));
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn helpers_of_texts_and_dates() {
    let is = |code: &str, wanted: &str| assert_eq!(ok(&format!("function f; begin result := {code}; end;")), wanted, "{code}");
    is("aqString.AddListItem('a|b', 'c')", "a|b|c");
    is("aqString.AddListItem('a|b', 'c', 0)", "c|a|b");
    is("aqString.ChangeListItem('a|b', 'c', 1)", "a|c");
    is("aqString.DeleteListItem('a|b|c', 1)", "a|c");
    is("aqString.FindLast('abcabc', 'bc')", "4");
    is("aqString.FindLast('abc', 'B')", "-1");
    is("aqString.FindLast('abc', 'B', false)", "1");
    is("aqString.GetChar('abc', 1)", "b");
    is("aqString.Insert('ad', 'bc', 1)", "abcd");
    is("aqString.Quote('a')", "\"a\"");
    is("aqString.Unquote(aqString.Quote('a'))", "a");
    is("aqString.StrMatches('[0-9]+', 'a12')", "True");
    is("aqConvert.TimeIntervalToStr(aqDateTime.TimeInterval('02/01/2026 10:00:05', '01/01/2026 09:00:00'))", "1:01:00:05");
    is("aqConvert.StrToTime('1:05 pm') = aqDateTime.SetTimeElements(13, 5, 0)", "True");
    is("aqConvert.CurrencyToFormatStr(-1234.5, 2, -1, -1, -1)", "(1.234,50 €)");
    is("aqDateTime.Compare('01/01/2026', '02/01/2026')", "-1");
    // It was a Saturday, the day 360.
    is("aqDateTime.GetDayOfWeek('26/12/2026')", "7");
    is("aqDateTime.GetDayOfYear('26/12/2026')", "360");
    is("aqDateTime.IsLeapYear(2028)", "True");
    is("aqDateTime.SetDateElements(2026, 12, 26)", "26/12/2026");
    is("aqDateTime.AddTime('26/12/2026', 1, 2, 3, 4)", "27/12/2026 2:03:04");
    is("aqObject.GetVarType('a')", "8");
    is("aqUtils.IsValidIdent('9a')", "False");
    is("aqEnvironment.GetWinMajorVersion", "10");
    assert!(error("function f; begin aqDateTime.SetDateElements(2026, 2, 31); end;").contains("invalid date or time"));
    assert!(ok("function f; begin aqPerformance.Start('x'); result := aqPerformance.Check(60000, 'y', 'x'); end;") == "True");
}

#[test]
fn helpers_of_files() {
    let home = std::env::temp_dir().join(format!("openguitest-aq-{}", std::process::id()));
    std::fs::create_dir_all(home.join("sub")).unwrap();
    let path = home.display().to_string();
    let is = |code: &str, wanted: &str| assert_eq!(ok(&format!("function f; var p, t; begin p := '{path}\\'; {code} end;")), wanted, "{code}");
    is("result := aqFile.Create(p + 'a.txt');", "0");
    is("result := aqFile.WriteToTextFile(p + 'a.txt', 'ñ€'#13#10'two', aqFile.ctANSI, true);", "True");
    assert_eq!(std::fs::read(home.join("a.txt")).unwrap(), [0xf1, 0x80, 13, 10, b't', b'w', b'o']);
    is("aqFile.WriteToTextFile(p + 'a.txt', '!', aqFile.ctANSI); result := aqFile.ReadWholeTextFile(p + 'a.txt', aqFile.ctANSI);", "ñ€\r\ntwo!");
    is("result := aqFile.WriteToTextFile(p + 'none.txt', 'x', aqFile.ctUTF8);", "False");
    // It is written over what there is from there, and the cursor goes with it.
    is("t := aqFile.OpenTextFile(p + 'a.txt', aqFile.faReadWrite, aqFile.ctANSI); t.SetPosition(1, 0); t.Write('T'); result := t.ReadAll; t.Close;", "wo!");
    is("t := aqFile.OpenTextFile(p + 'a.txt', aqFile.faRead, aqFile.ctANSI); t.SkipLine(1); result := t.ReadToSymbol('o') + inttostr(t.Line) + inttostr(t.Column) + inttostr(t.LinesCount);", "Tw122");
    is("t := aqFile.OpenTextFile(p + 'a.txt', aqFile.faRead, aqFile.ctANSI); result := t.ReadLine + '/' + t.ReadLine; if not t.IsEndOfFile then result := 'more';", "ñ€/Two!");
    // Something called so is not written over, unless it is said.
    is("aqFileSystem.CopyFile(p + 'a.txt', p + 'sub\\'); aqFile.Copy(p + 'a.txt', p + 'sub\\'); result := aqFileSystem.FindFiles(p, '*.txt', true).Count;", "3");
    assert!(home.join("sub/Copy of a.txt").is_file());
    is("aqFileSystem.CopyFile(p + 'a.txt', p + 'sub\\a.txt', false); result := aqFileSystem.GetFolderInfo(p + 'sub').Files.Count;", "2");
    is("result := aqFile.Compare(p + 'a.txt', p + 'sub\\a.txt');", "True");
    is("t := aqFileSystem.GetFolderInfo(p).Files; result := ''; while t.HasNext do result := result + t.Next.NameWithoutExtension;", "a");
    is("result := aqFileSystem.GetFileInfo(p + 'a.txt').Size = aqFile.GetSize(p + 'a.txt');", "True");
    is("aqFile.SetLastWriteTime(p + 'a.txt', '01/07/2026 10:20:30'); result := aqFile.GetLastWriteTime(p + 'a.txt');", "01/07/2026 10:20:30");
    is("aqFileSystem.ChangeAttributes(p + 'a.txt', aqFileSystem.faReadOnly, aqFileSystem.fattrSet); result := aqFileSystem.CheckAttributes(p + 'a.txt', aqFileSystem.faReadOnly);", "True");
    is("aqFileSystem.ChangeAttributes(p + 'a.txt', aqFileSystem.faReadOnly, aqFileSystem.fattrFree); result := aqFile.Rename(p + 'a.txt', p + 'b.txt');", "True");
    assert!(home.join("b.txt").is_file() && !home.join("a.txt").exists());
    is("aqFileSystem.CopyFolder(p + 'sub', p + 'new'); result := aqFileSystem.FindFolders(p, '*').Count;", "2");
    is("result := aqFileSystem.DeleteFolder(p + 'new');", "False");
    is("result := aqFileSystem.DeleteFolder(p + 'new', true);", "True");
    is("result := aqFileSystem.DeleteFile(p + 'sub\\*.txt');", "True");
    is("result := aqFileSystem.FindFiles(p + 'sub', '*') = nil;", "True");
    is("result := aqFileSystem.GetFileFolder(p + 'x.y') + aqFileSystem.GetFileNameWithoutExtension(p + 'x.y') + aqFileSystem.GetFileDrive(p);", &format!("{path}\\x{}", &path[..2]));
    is("result := aqFileSystem.GetDriveInfo(p).TotalSize > aqFileSystem.GetDriveInfo(p).FreeSpace;", "True");
    std::fs::remove_dir_all(&home).unwrap();
}

/// The program knows of them as when somebody writes them, also the days that a month does not have and the first one that it takes.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn counters_and_dates() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let mut program = std::process::Command::new(exe).arg("forms").spawn().unwrap();
    let rt = runtime(&[("U", r"
        procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
        procedure Day(w, date, said);
        begin
          w.WinFormsObject('day').wDate := date;
          Check(date, w.WinFormsObject('status').wText, 'Day: ' + said + ' 10:30'); Check('read', w.WinFormsObject('day').wDate, StrToDate(date));
        end;
        function f; var w;
        begin
          Sys.WaitProcess('openguitest-sample', 10000);
          w := Sys.Process('openguitest-sample').WaitWindow('*', 'Sample (Forms)', 1, 10000);
          w.WinFormsObject('count').wValue := 7;      Check('count', w.WinFormsObject('status').wText, 'Count: 7'); Check('its value', w.WinFormsObject('count').wValue, 7);
          Day(w, '11/02/1999', '1999-02-11'); Day(w, '31/03/2020', '2020-03-31'); Day(w, '29/02/2024', '2024-02-29'); Day(w, '01/01/1990', '1990-01-01');
          w.WinFormsObject('day').wTime := '08:15:00'; Check('time', w.WinFormsObject('status').wText, 'Day: 1990-01-01 08:15');
        end;")]);
    let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
    let _ = program.kill();
    done.unwrap();
}

/// Both tests open the same program: one would use the window of the other.
static SAMPLE_FX: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A program with JavaFX, from its map and without it, and with its controls repeated, hidden and one inside another.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/fx.ps1"]
fn a_program_with_javafx() {
    const MAP: &str = r#"<Root><Nodes Name="NameMapping"><Children><Child Name="Sys" Key="{0}"><Children><Child Name="fx" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="javaw"/></Property></Properties><Children>
        <Child Name="stage" Key="{2}"><Properties><Property Name="JavaFullClassName"><Value Value="javafx.stage.Stage"/></Property><Property Name="JavaFXObjectText"><Value Value="Sample*"/></Property></Properties><Children>
        <Child Name="scene" Key="{3}"><Properties><Property Name="JavaFullClassName"><Value Value="javafx.scene.Scene"/></Property><Property Name="JavaFXObjectText"><Value Value=""/></Property></Properties><Children>
        <Child Name="save" Key="{4}"><Properties><Property Name="JavaFXObjectName"><Value Value="save"/></Property></Properties></Child>
        <Child Name="second" Key="{5}"><Properties><Property Name="JavaFullClassName"><Value Value="javafx.scene.control.Button"/></Property><Property Name="JavaFXObjectText"><Value Value="Add"/></Property><Property Name="JavaFXObjectIndex"><Value Value="2" Type="0"/></Property></Properties></Child>
        <Child Name="late" Key="{7}"><Properties><Property Name="JavaFXObjectName"><Value Value="late"/></Property></Properties></Child>
        <Child Name="nobody" Key="{6}"><Properties><Property Name="JavaFXObjectName"><Value Value="nobody"/></Property></Properties></Child>
        </Children></Child></Children></Child></Children></Child></Children></Child></Children></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="Fx" Owner="{1}"><Child Name="Scene" Owner="{3}"><Child Name="Save" Owner="{4}"/><Child Name="Second" Owner="{5}"/><Child Name="Late" Owner="{7}"/><Child Name="Nobody" Owner="{6}"/></Child></Child></LogicalNodes></Root>"#;
    const SCRIPT: &str = r"
        procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
        function f; var s, o, status, i;
        begin
          for i := 1 to 100 do if not Aliases.Fx.Scene.Exists then Delay(100);
          s := Sys.Process('javaw').JavaFXObject('Stage', 'Sample (JavaFX)').JavaFXObject('Scene', '');
          status := s.JavaFXObject('status');
          Check('by the map', Aliases.Fx.Scene.Save.JavaFXObjectText, 'Save'); Check('not there', Aliases.Fx.Scene.Nobody.Exists, False);
          Check('name', s.JavaFXObject('save').FullName, 'Sys.Process(''javaw'').JavaFXObject(''Stage'', ''Sample (JavaFX)'').JavaFXObject(''Scene'', '''').JavaFXObject(''save'')');
          Check('the last of several', s.JavaFXObject('Button', 'Add').JavaFXObjectIndex, 3); Check('its name', s.JavaFXObject('Button', 'Add', 1).Name, 'JavaFXObject(''Button'', ''Add'', 1)');
          Check('children', s.ChildCount, 24); Check('the first child', s.Child(0).JavaFXObjectName, 'tabs'); Check('inside', s.JavaFXObject('tabs').ChildCount, 4);
          Check('parent', s.JavaFXObject('save').Parent.JavaClassName, 'Scene'); Check('class', s.JavaFXObject('save').JavaFullClassName, 'javafx.scene.control.Button');
          Check('any depth', Sys.Process('javaw').FindChild('JavaFXObjectName', 'second', 20).JavaFXObjectText, 'In the second'); Check('one level', Sys.Process('javaw').FindChild('JavaFXObjectName', 'second').Exists, False);
          Check('seen', s.JavaFXObject('save').VisibleOnScreen, True); Check('hidden', s.JavaFXObject('hidden').Visible, False);
          Check('inside a hidden one', s.JavaFXObject('inside').Visible, True); Check('but not seen', s.JavaFXObject('inside').VisibleOnScreen, False); Check('off', s.JavaFXObject('off').Enabled, False);
          Aliases.Fx.Scene.Second.ClickButton; Check('click', status.JavaFXObjectText, 'Add 2');
          s.JavaFXObject('customer').SetText('Eva'); s.JavaFXObject('secret').Keys('Ab1ñ[BS]'); Aliases.Fx.Scene.Save.Click(3, 3); Check('texts', status.JavaFXObjectText, 'Saved: Eva/Ab1');
          s.JavaFXObject('customer').Keys('[End]x[Home]y'); Check('keys', s.JavaFXObject('customer').wText, 'yEvax'); s.JavaFXObject('customer').Keys('^aLeo'); Check('all chosen', s.JavaFXObject('customer').wText, 'Leo');
          s.JavaFXObject('twice').DblClick; Check('twice', status.JavaFXObjectText, 'Twice PRIMARY');
          s.JavaFXObject('agree').ClickButton(cbChecked); Check('checked', s.JavaFXObject('agree').wState, 1); s.JavaFXObject('agree').ClickButton(cbChecked); Check('once', s.JavaFXObject('agree').wState, 1);
          s.JavaFXObject('big').ClickButton; Check('radio', s.JavaFXObject('small').wChecked, False);
          s.JavaFXObject('city').ClickItem('Madrid'); Check('combo', status.JavaFXObjectText, 'City: Madrid'); Check('its text', s.JavaFXObject('city').wText, 'Madrid'); Check('its item', s.JavaFXObject('city').wSelectedItem, 1);
          s.JavaFXObject('colours').ClickItem('Blue'); Check('list', status.JavaFXObjectText, 'Colour: Blue'); s.JavaFXObject('colours').ClickItem(0); Check('by position', status.JavaFXObjectText, 'Colour: Red');
          Check('items', s.JavaFXObject('colours').wItemCount, 3); Check('an item', s.JavaFXObject('colours').wItem(1), 'Green'); Check('its only column', s.JavaFXObject('colours').wItem(1, 0), 'Green');
          i := ''; try s.JavaFXObject('colours').wItem(1, 1); except i := ExceptionMessage; end; Check('no columns', Pos('the control has no columns', i) > 0, True);
          s.JavaFXObject('tabs').ClickTab('Second'); Check('tab', s.JavaFXObject('tabs').wFocusedTab, 1); Check('what it has', s.JavaFXObject('tabs').JavaFXObject('second').VisibleOnScreen, True);
          Check('of Java', s.JavaFXObject('save').getStyleClass.toString, 'button'); Check('a method', s.JavaFXObject('save').lookup('.text').getText, 'Save');
          s.JavaFXObject('window').ClickButton; o := Sys.Process('javaw').WaitJavaFXObject('Stage', 'Other', 5000); Check('another window', o.Exists, True);
          o.JavaFXObject('Scene', '').JavaFXObject('close').ClickButton; Check('closed', Sys.Process('javaw').WaitJavaFXObject('Stage', 'Other', 0).Exists, False);
          o := s.JavaFXObject('bar').JavaFXMenu; Check('menus', o.Count, 2); Check('its text', o.Items(0).Caption, '_File'); Check('its entries', o.Items(0).SubMenu.Count, 4); Check('off', o.Items(0).SubMenu.Items(3).Enabled, False);
          Check('a line', o.Items(0).SubMenu.Items(2).IsSeparator, True); Check('without more', VarToStr(o.Items(0).SubMenu.Items(0).SubMenu), '');
          o.Click('_File|_New'); Check('entry', status.JavaFXObjectText, 'Menu _New'); o.Click('_File|Recent|Two.txt'); Check('deeper', status.JavaFXObjectText, 'Menu Two.txt'); o.Click('[1]|[0]'); Check('by position', status.JavaFXObjectText, 'Menu Undo');
          o.Click('Edit|Late|Just now'); Check('filled when it unfolds', status.JavaFXObjectText, 'Menu Just now');
          i := ''; try o.Click('_File|Off'); except i := ExceptionMessage; end; Check('disabled', Pos('the menu item ''Off'' is disabled', i), 1);
          i := ''; try o.Click('File|_New'); except i := ExceptionMessage; end; Check('as it is written', Pos('the menu has no ''File'': it has ''_File'', ''Edit''', i), 1);
          o := s.JavaFXObject('said').JavaFXPopupMenu; o.Click('More|Deep'); Check('popup', status.JavaFXObjectText, 'Menu Deep'); o.Click('Bold'); Check('box', status.JavaFXObjectText, 'Bold true'); Check('checked', o.Items(3).Checked, True);
          o.Check('Bold', True); Check('it was', o.Items(3).Checked, True); o.Check('Bold', False); Check('and not now', o.Items(3).Checked, False);
          s.JavaFXObject('said').ClickR; s.JavaFXObject('said').JavaFXPopupMenu.Click('Copy it'); Check('open', status.JavaFXObjectText, 'Copied'); Check('closed again', Sys.Process('javaw').ChildCount, 1);
          s.JavaFXObject('drop').ClickButton; s.JavaFXObject('drop').JavaFXPopupMenu.Click('Second'); Check('of a button', status.JavaFXObjectText, 'Menu Second'); Check('none', VarToStr(s.JavaFXObject('save').JavaFXPopupMenu), '');
          Options.Run.Timeout := 5000; s.JavaFXObject('remake').ClickButton; Aliases.Fx.Scene.Late.ClickButton; Check('made again', status.JavaFXObjectText, 'Late');
          s.JavaFXObject('slow').ClickButton; Check('busy', status.JavaFXObjectText, 'Slow done');
          Sys.Process('javaw').Close; Check('ended', Sys.Process('javaw').Exists, False);
        end;";
    let find = |name: &str| std::env::current_exe().unwrap().ancestors().map(|f| f.join(name)).find(|f| f.is_file()).expect("fx.ps1");
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    let java = std::fs::read_to_string(find("openguitest-fx.java")).unwrap();
    let mut program = std::process::Command::new(java).args(std::fs::read_to_string(find("openguitest-fx.args")).unwrap().lines()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let mut rt = runtime(&[("U", SCRIPT)]);
    rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
    let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
    let _ = program.kill();
    done.unwrap();
}

/// The same in Java: next to where it was, and never one that the map knows by another name.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/swing.ps1"]
fn a_control_of_java_that_has_changed_is_healed() {
    const MAP: &str = r#"<Root><Nodes Name="NameMapping"><Children><Child Name="Sys" Key="{0}"><Children><Child Name="j" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="javaw"/></Property></Properties><Children>
        <Child Name="frame" Key="{2}"><Properties><Property Name="AWTComponentName"><Value Value="MainFrame"/></Property></Properties><Children>
        <Child Name="root" Key="{3}"><Properties><Property Name="JavaFullClassName"><Value Value="javax.swing.JRootPane"/></Property></Properties><Children>
        <Child Name="layers" Key="{4}"><Properties><Property Name="AWTComponentName"><Value Value="null.layeredPane"/></Property></Properties><Children>
        <Child Name="all" Key="{5}"><Properties><Property Name="AWTComponentName"><Value Value="all"/></Property></Properties><Children>
        <Child Name="save" Key="{6}"><Properties><Property Name="JavaFullClassName"><Value Value="javax.swing.JButton"/></Property><Property Name="AWTComponentName"><Value Value="btnSave"/></Property></Properties></Child>
        <Child Name="ask" Key="{7}"><Properties><Property Name="AWTComponentName"><Value Value="ask"/></Property></Properties></Child>
        <Child Name="asking" Key="{8}"><Properties><Property Name="JavaFullClassName"><Value Value="javax.swing.JButton"/></Property><Property Name="AWTComponentName"><Value Value="btnAsk"/></Property></Properties></Child>
        </Children></Child></Children></Child></Children></Child></Children></Child></Children></Child></Children></Child></Children></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="J" Owner="{1}"><Child Name="All" Owner="{5}"/></Child></LogicalNodes></Root>"#;
    let find = |name: &str| std::env::current_exe().unwrap().ancestors().map(|f| f.join(name)).find(|f| f.is_file()).expect("swing.ps1");
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    let java = std::fs::read_to_string(find("openguitest-swing.java")).unwrap();
    let mut program = std::process::Command::new(java).args(std::fs::read_to_string(find("openguitest-swing.args")).unwrap().lines()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let mut rt = runtime(&[("U", "function f; var a; begin a := Aliases.J.All; a.WaitProperty('Exists', true, 20000); a.Save.ClickButton; result := a.Save.AWTComponentName; a.Asking.ClickButton; end;")]);
    rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
    rt.config.auto_wait = Duration::from_secs(2).into();
    rt.config.settings.heal = true;
    rt.log.start("p", "t");
    let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
    let _ = program.kill();
    let _ = program.wait();
    let log = rt.log.results.borrow();
    let of = |level: Level| log[0].entries.iter().filter(|e| e.level == level).map(|e| e.text.clone()).collect::<Vec<_>>();
    assert_eq!(done.map(|v| v.text()).map_err(|_| ()), Ok("save".into()));
    assert_eq!(of(Level::Warning), ["Object 'save' was replaced with a similar object"]);
    assert!(of(Level::Error).iter().any(|e| e.contains("does not exist")), "{:?}", of(Level::Error));
}

/// A program with Swing and AWT, with the names that TestComplete gives to its controls.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/swing.ps1"]
fn a_program_with_swing() {
    const MAP: &str = r#"<Root><Nodes Name="NameMapping"><Children><Child Name="Sys" Key="{0}"><Children><Child Name="j" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="javaw"/></Property></Properties><Children>
        <Child Name="frame" Key="{2}"><Properties><Property Name="AWTComponentName"><Value Value="MainFrame"/></Property></Properties><Children>
        <Child Name="root" Key="{3}"><Properties><Property Name="JavaFullClassName"><Value Value="javax.swing.JRootPane"/></Property><Property Name="AWTComponentAccessibleName"><Value Value=""/></Property><Property Name="AWTComponentIndex"><Value Value="0" Type="0"/></Property></Properties><Children>
        <Child Name="layers" Key="{4}"><Properties><Property Name="AWTComponentName"><Value Value="null.layeredPane"/></Property></Properties><Children>
        <Child Name="all" Key="{5}"><Properties><Property Name="AWTComponentName"><Value Value="all"/></Property></Properties><Children>
        <Child Name="save" Key="{6}"><Properties><Property Name="AWTComponentName"><Value Value="save"/></Property></Properties></Child>
        <Child Name="second" Key="{7}"><Properties><Property Name="JavaFullClassName"><Value Value="javax.swing.JButton"/></Property><Property Name="AWTComponentAccessibleName"><Value Value="Add"/></Property><Property Name="AWTComponentIndex"><Value Value="3" Type="0"/></Property></Properties></Child>
        </Children></Child></Children></Child></Children></Child></Children></Child></Children></Child></Children></Child></Children></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="J" Owner="{1}"><Child Name="All" Owner="{5}"><Child Name="Save" Owner="{6}"/><Child Name="Second" Owner="{7}"/></Child></Child></LogicalNodes></Root>"#;
    const SCRIPT: &str = r"
        procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
        function f; var p, s, o, a, status, i;
        begin
          for i := 1 to 100 do if not Aliases.J.All.Exists then Delay(100);
          p := Sys.Process('javaw');
          s := p.SwingObject('MainFrame').SwingObject('JRootPane', '', 0).SwingObject('null.layeredPane').SwingObject('all');
          status := s.SwingObject('status');
          Check('by the map', Aliases.J.All.Save.AWTComponentAccessibleName, 'Save');
          Check('name', s.SwingObject('save').FullName, 'Sys.Process(''javaw'').SwingObject(''MainFrame'').SwingObject(''JRootPane'', '''', 0).SwingObject(''null.layeredPane'').SwingObject(''all'').SwingObject(''save'')');
          Check('without a name', s.SwingObject('JButton', 'Add', 2).Name, 'SwingObject(''JButton'', ''Add'', 2)'); Check('the last of several', s.SwingObject('JButton', 'Add').AWTComponentIndex, 3);
          Check('children', s.ChildCount, 19); Check('the first child', s.Child(0).AWTComponentName, 'status'); Check('class', s.SwingObject('save').JavaClassName, 'JButton'); Check('of the window', p.SwingObject('MainFrame').WndClass, 'SunAwtFrame');
          Check('any depth', p.FindChild('AWTComponentName', 'lines', 20).wRowCount, 2); Check('off', s.SwingObject('off').Enabled, False); Check('seen', s.SwingObject('save').VisibleOnScreen, True);
          Aliases.J.All.Second.ClickButton; Check('click', status.AWTComponentAccessibleName, 'Add 2');
          s.SwingObject('customer').SetText('Eva'); s.SwingObject('customer').Keys('[End] Rñ[BS]x[Home]y'); Check('keys', s.SwingObject('customer').wText, 'yEva Rx'); s.SwingObject('customer').Keys('^aLeo'); Check('all chosen', s.SwingObject('customer').wText, 'Leo');
          s.SwingObject('city').ClickItem('Madrid'); Check('combo', s.SwingObject('city').wText, 'Madrid'); Check('items', s.SwingObject('city').wItemList, 'Alicante|Madrid|Málaga');
          s.SwingObject('vip').ClickButton(cbChecked); s.SwingObject('vip').ClickButton(cbChecked); Check('checked', s.SwingObject('vip').wState, 1); s.SwingObject('vip').wState := cbUnchecked; Check('not now', s.SwingObject('vip').wState, 0);
          s.SwingObject('card').ClickButton; Check('radio', s.SwingObject('card').wChecked, True);
          o := p.FindChild('AWTComponentName', 'extras', 20); o.ClickItem('Baby seat'); Check('list', o.wSelectedItem, 1);
          Check('an item', o.wItem(1), 'Baby seat'); i := ''; try o.wItem(1, 1); except i := ExceptionMessage; end; Check('no columns', Pos('the control has no columns', i) > 0, True);
          i := p.FindChild('AWTComponentName', 'lines', 20); Check('a column', i.wItem(1, 1), '40'); Check('by its name', i.wItem(0, 'Item'), 'Car');
          i := ''; try p.FindChild('AWTComponentName', 'lines', 20).wItem(0, 2); except i := ExceptionMessage; end; Check('without that column', Pos('the table has no cell (0, 2)', i) > 0, True);
          s.SwingObject('own').ClickButton; Check('of the program', status.AWTComponentAccessibleName, 'Own pressed');
          s.SwingObject('save').Click(4, 4); Check('saved', status.AWTComponentAccessibleName, 'Saved: Leo, Madrid, false, card, Baby seat');
          o := s.SwingObject('tabs'); Check('tabs', o.wTabCount, 3); i := p.FindChild('AWTComponentName', 'lines', 20); Check('cell', i.wValue(1, 'Price'), '40'); i.ClickCell(1, 'Item'); Check('its row', i.getSelectedRow, 1);
          o.ClickTab('Fleet'); Check('tab', o.wFocusedTab, 2); i := p.FindChild('AWTComponentName', 'fleet', 20); i.ClickItem('|Fleet|Cars|Big'); Check('tree', i.getLeadSelectionPath.toString, '[Fleet, Cars, Big]');
          s.SwingObject('level').wPosition := 55; Check('slider', status.AWTComponentAccessibleName, 'Level 55'); s.SwingObject('count').wValue := 4; Check('counter', status.AWTComponentAccessibleName, 'Count 4');
          o := p.FindChild('AWTComponentName', 'bar', 20).SwingMenu; Check('menus', o.Count, 2); o.Click('File|New'); Check('entry', status.AWTComponentAccessibleName, 'New chosen'); o.Click('File|Recent|One.txt'); Check('deeper', status.AWTComponentAccessibleName, 'One.txt chosen');
          i := ''; try o.Click('File|Never'); except i := ExceptionMessage; end; Check('disabled', Pos('the menu item ''Never'' is disabled', i), 1); o.Check('Edit|Bold', True); Check('box', o.Items(1).SubMenu.Items(0).Checked, True);
          status.SwingPopupMenu.Click('Copy it'); Check('popup', status.AWTComponentAccessibleName, 'Copy it chosen'); status.ClickR; status.SwingPopupMenu.Click('Copy it'); Check('open', status.AWTComponentAccessibleName, 'Copy it chosen');
          s.SwingObject('ask').ClickButton; o := p.FindChild('JavaClassName', 'JDialog'); Check('dialog', o.Exists, True); Check('waits', s.SwingObject('save').Enabled, False);
          o.FindChild('AWTComponentAccessibleName', 'No', 20).ClickButton; Check('answer', status.AWTComponentAccessibleName, 'No');
          a := Runner.CallObjectMethodAsync(s.SwingObject('own'), 'question', 'Really?'); Check('goes on', a.Completed, False); o := p.FindChild('JavaClassName', 'JDialog'); Check('its window', o.Exists, True);
          o.FindChild('AWTComponentAccessibleName', 'No', 20).ClickButton; a.WaitForCompletion(10000); Check('ended', a.Completed, True); Check('what it gives', a.ReturnValue, 'said 1');
          a := Runner.CallObjectMethodAsync(s.SwingObject('own'), 'nothing'); i := ''; try a.WaitForCompletion(10000); except i := ExceptionMessage; end; Check('goes wrong', Pos('has no ''nothing''', i) > 0, True);
          a := p.AWTObject('AwtFrame'); Check('of AWT', a.AWTObject('send').Name, 'AWTObject(''send'')'); a.AWTObject('who').SetText('Bo'); a.AWTObject('agree').ClickButton; a.AWTObject('day').ClickItem('Tuesday'); a.AWTObject('pets').ClickItem('Dog');
          a.AWTObject('send').ClickButton; Check('all of AWT', a.AWTObject('said').AWTComponentAccessibleName, 'Sent Bo true Tuesday Dog'); a.MainMenu.Click('[0]|[0]'); Check('its menu', a.AWTObject('said').AWTComponentAccessibleName, 'New chosen');
          i := aqObject.GetProperties(a); o := aqObject.GetMethods(a); Check('members', (i.Count > 20) and (o.Count > 20), True);
          p.Terminate;
        end;";
    let find = |name: &str| std::env::current_exe().unwrap().ancestors().map(|f| f.join(name)).find(|f| f.is_file()).expect("swing.ps1");
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    let java = std::fs::read_to_string(find("openguitest-swing.java")).unwrap();
    let mut program = std::process::Command::new(java).args(std::fs::read_to_string(find("openguitest-swing.args")).unwrap().lines()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let mut rt = runtime(&[("U", SCRIPT)]);
    rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
    let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
    let _ = program.kill();
    done.unwrap();
}

/// How to open one of the samples of Java, with what its script of `runner/sample` left: `swt`.
fn java_sample(kind: &str) -> std::process::Command {
    let read = |end: &str| {
        let name = format!("openguitest-{kind}.{end}");
        std::fs::read_to_string(std::env::current_exe().unwrap().ancestors().map(|f| f.join(&name)).find(|f| f.is_file()).unwrap_or_else(|| panic!("{kind}.ps1"))).unwrap()
    };
    let mut c = std::process::Command::new(read("java"));
    c.args(read("args").lines()).stderr(std::process::Stdio::null());
    c
}

/// A program with SWT, with the names that TestComplete gives to its controls.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/swt.ps1"]
fn a_program_with_swt() {
    const MAP: &str = r#"<Root><Nodes Name="NameMapping"><Children><Child Name="Sys" Key="{0}"><Children><Child Name="j" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="javaw"/></Property></Properties><Children>
        <Child Name="shell" Key="{2}"><Properties><Property Name="JavaFullClassName"><Value Value="org.eclipse.swt.widgets.Shell"/></Property><Property Name="WndCaption"><Value Value="Sample (*"/></Property></Properties><Children>
        <Child Name="save" Key="{3}"><Properties><Property Name="JavaClassName"><Value Value="Button"/></Property><Property Name="WndCaption"><Value Value="Save"/></Property></Properties></Child>
        <Child Name="second" Key="{4}"><Properties><Property Name="JavaFullClassName"><Value Value="org.eclipse.swt.widgets.Button"/></Property><Property Name="WndCaption"><Value Value="Add"/></Property><Property Name="Index"><Value Value="6" Type="0"/></Property></Properties></Child>
        </Children></Child></Children></Child></Children></Child></Children></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="J" Owner="{1}"><Child Name="Shell" Owner="{2}"><Child Name="Save" Owner="{3}"/><Child Name="Second" Owner="{4}"/></Child></Child></LogicalNodes></Root>"#;
    const SCRIPT: &str = r"
        procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
        function f; var p, s, o, n, status, i, lines, customer;
        begin
          for i := 1 to 200 do if not Aliases.J.Shell.Exists then Delay(100);
          p := Sys.Process('javaw'); s := p.SWTObject('Shell', 'Sample (SWT)'); status := s.SWTObject('Label', 'Ready');
          Check('by the map', Aliases.J.Shell.Save.WndCaption, 'Save'); Check('name', s.SWTObject('Button', 'Save').FullName, 'Sys.Process(''javaw'').SWTObject(''Shell'', ''Sample (SWT)'').SWTObject(''Button'', ''Save'')');
          Check('with its index', s.SWTObject('Button', 'Add').Name, 'SWTObject(''Button'', ''Add'', 5)'); Check('counted by its window', s.SWTObject('CCombo', '').Name + s.SWTObject('Spinner', '').Name, 'SWTObject(''CCombo'', '''', 2)SWTObject(''Spinner'', '''', 1)'); Check('no other index', s.WaitSWTObject('Button', 'Add', 1, 0).Exists, False); Check('with stars', s.SWTObject('B*', 'Sa?e').JavaClassName, 'Button'); Check('full class', s.SWTObject('Button', 'Save').JavaFullClassName, 'org.eclipse.swt.widgets.Button');
          Check('children', s.ChildCount, 23); Check('the first child', s.Child(0).Name + s.Child(22).Name, 'SWTObject(''Label'', ''Customer'')SWTObject(''Label'', ''Ready'')'); Check('inside of others', s.SWTObject('Spinner', '').ChildCount, 2); Check('its header', p.FindChild('JavaClassName', 'Table', 20).Child(0).WndClass, 'SysHeader32'); Check('hidden too', p.SWTObject('Shell', '').SWTObject('List', '').Visible, False); Check('not of AWT', aqObject.IsSupported(s, 'AWTComponentIndex'), False); Check('of the window', s.SWTObject('Button', 'Save').WndClass, 'Button'); Check('parent', s.SWTObject('Button', 'Save').Parent.JavaClassName, 'Shell');
          Check('any depth', p.FindChild('JavaClassName', 'Table', 20).wRowCount, 2); Check('off', s.SWTObject('Button', 'Off').Enabled, False); Check('seen', s.SWTObject('Button', 'Save').VisibleOnScreen, True); Check('not there', p.WaitSWTObject('Shell', 'Other', 1, 100).Exists, False);
          Aliases.J.Shell.Second.ClickButton; Check('click', status.wText, 'Add 2'); s.SWTObject('Button', 'Add', 5).Click; Check('the other', status.wText, 'Add 1');
          customer := s.SWTObject('Text', '', 1); customer.SetText('Eva'); customer.Keys('[End] Rñ[BS]x[Home]y'); Check('keys', customer.wText, 'yEva Rx'); customer.Keys('^aLeo'); Check('all chosen', customer.wText, 'Leo'); Check('native', customer.getText, 'Leo');
          o := s.SWTObject('Combo', ''); o.ClickItem('Madrid'); Check('combo', o.wText, 'Madrid'); Check('items', o.wItemList, 'Alicante'#13#10'Madrid'#13#10'Málaga'); Check('which', o.wSelectedItem, 1);
          o := s.SWTObject('CCombo', ''); o.ClickItem('Green'); Check('its own combo', o.wText, 'Green'); Check('and the program knows', status.wText, 'Green');
          o := s.SWTObject('Button', 'VIP'); o.ClickButton(cbChecked); o.ClickButton(cbChecked); Check('checked', o.wState, 1); o.wState := cbUnchecked; Check('not now', o.wState, 0);
          o := s.SWTObject('Group', 'Payment').SWTObject('Button', 'Card'); o.ClickButton; Check('radio', o.wChecked, True); o := s.SWTObject('Button', 'Hold'); o.ClickButton; Check('toggle', status.wText + VarToStr(o.wState), 'Hold true1');
          o := s.SWTObject('List', ''); o.DblClickItem('Chains'); Check('twice', status.wText, 'Opened Chains'); o.ClickItem('Baby seat'); Check('list', o.wSelectedItem, 1); Check('an item', o.wItem(1), 'Baby seat');
          s.SWTObject('Button', 'Save').Click(8, 8); Check('saved', status.wText, 'Saved: Leo, Madrid, false, card, Baby seat');
          lines := p.FindChild('JavaClassName', 'Table', 20); Check('columns', lines.wColumnCount, 2); Check('a column', lines.wItem(1, 1), '40'); Check('cell', lines.wValue(1, 'Price'), '40'); lines.ClickCell(1, 'Price'); Check('its row', lines.getSelectionIndex, 1);
          lines.ClickItem('Car'); Check('by its text', lines.wSelectedItem, 0); lines.DblClickCell(1, 'Item'); Check('opened', status.wText, 'Opened Fuel'); Check('of Java', lines.getItem(1).getText(1), '40');
          o := s.SWTObject('TabFolder', ''); Check('tabs', o.wTabCount, 4); o.ClickTab('Fleet'); Check('tab', o.wFocusedTab, 2); Check('its page', o.SWTObject('Tree', '').Visible, True); Check('not the other', lines.Visible, False);
          o := o.SWTObject('Tree', ''); o.ExpandItem('|Fleet'); Check('unfolded', status.wText, 'Unfolded Fleet'); o.ClickItem('|Fleet|Cars|Big'); Check('tree', o.wText + VarToStr(o.wSelectedItem), 'Big3'); o.CollapseItem('|Fleet'); Check('folded', o.wItemCount, 1);
          s.SWTObject('TabFolder', '').ClickTab('Costs'); o := nil; for i := 0 to s.SWTObject('TabFolder', '').ChildCount - 1 do if s.SWTObject('TabFolder', '').Child(i).JavaClassName = 'Tree' then o := s.SWTObject('TabFolder', '').Child(i);
          Check('with columns', o.WndClass + VarToStr(o.wItemCount) + o.Parent.JavaClassName, 'SysTreeView321TabFolder'); o.ClickItem('|Year|Taxes'); Check('its item', o.wText, 'Taxes'); Check('its own header', o.Child(0).WndClass, 'SysHeader32');
          s.SWTObject('TabFolder', '').ClickTab('Notes'); o := s.SWTObject('TabFolder', '').SWTObject('Text', ''); o.SetText('three'); Check('several lines', o.wText, 'three');
          s.SWTObject('Scale', '').wPosition := 55; Check('slider', status.wText, 'Level 55'); s.SWTObject('Spinner', '').wValue := 4; Check('counter', status.wText, 'Count 4'); Check('limits', s.SWTObject('Spinner', '').wMax, 9);
          i := ''; try s.SWTObject('Spinner', '').wValue := 2.7; except i := ExceptionMessage; end; Check('decimals', Pos('does not have so many decimals', i) > 0, True); Check('as it was', s.SWTObject('Spinner', '').wValue, 4);
          i := ''; try s.SWTObject('ProgressBar', '').wValue := 80; except i := ExceptionMessage; end; Check('a bar', Pos('only moved by its program', i) > 0, True); Check('still there', s.SWTObject('ProgressBar', '').wValue, 30);
          Check('its buttons', s.SWTObject('ToolBar', '').wButtonCount, 2); s.SWTObject('ToolBar', '').ClickItem('Mail'); Check('bar', status.wText, 'Mail pressed'); o := s.SWTObject('DateTime', ''); Check('day', aqConvert.DateTimeToFormatStr(o.wDate, '%Y-%m-%d'), '2025-05-06'); o.wDate := EncodeDate(2024, 2, 29); Check('other day', o.getDay, 29);
          o := s.MainMenu; Check('menus', o.Count, 2); Check('caption', o.Items(0).Caption, 'File'); o.Click('File|New'); Check('entry', status.wText, 'New chosen'); o.Click('File|Recent|One.txt'); Check('deeper', status.wText, 'One.txt chosen'); o.Click('[0]|[0]'); Check('by its place', status.wText, 'New chosen');
          i := ''; try o.Click('File|Never'); except i := ExceptionMessage; end; Check('disabled', Pos('the menu item ''Never'' is disabled', i), 1); o.Check('Edit|Bold', True); Check('box', o.Items(1).SubMenu.Items(0).Checked, True); o.Check('Edit|Bold', True); Check('still', o.Items(1).SubMenu.Items(0).Checked, True);
          status.PopupMenu.Click('Copy it'); Check('popup', status.wText, 'Copy it chosen'); customer.SetText('x'); status.ClickR; status.PopupMenu.Click('Copy it'); Check('open', status.wText, 'Copy it chosen');
          s.SWTObject('Button', 'Ask').ClickButton; o := p.WaitWindow('#32770', 'Question', 1, 10000); Check('dialog', o.Exists, True);
          Check('also looked for', p.FindChild('WndCaption', 'Question').WndClass, '#32770'); Check('inside of it', p.FindChild('WndCaption', '*No', 5).WndClass, 'Button'); i := p.FindAll('WndClass', '#32770', 1); Check('all of them', VarArrayHighBound(i, 1), 1);
          n := ''; for i := 0 to p.ChildCount - 1 do n := n + p.Child(i).Name; Check('among the others', (Pos('Window(''#32770'', ''Question''', n) > 0) and (Pos('SWTObject(''Shell'', ''Sample (SWT)'')', n) > 0) and (Pos('tooltips_class32', n) > 0), True);
          Check('while it is open', status.wText, 'Copy it chosen'); o.Window('Button', '*No').Click; Check('answer', status.WaitProperty('WndCaption', 'No', 10000), True);
          s.SWTObject('Button', 'More...').ClickButton; o := p.WaitSWTObject('Shell', 'More', 10000); Check('its own dialog', o.Exists, True); o.SWTObject('Button', '&Close it').ClickButton; Check('closed', status.WaitProperty('WndCaption', 'Closed', 10000), True);
          i := aqObject.GetProperties(customer); o := aqObject.GetMethods(customer); Check('members', (i.Count > 20) and (o.Count > 20), True);
          Check('nothing of Swing', s.WaitSwingObject('x', 0).Exists, False); s.Close; for i := 1 to 100 do if p.Exists then Delay(100); Check('closed', p.Exists, False);
        end;";
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    let mut program = java_sample("swt").spawn().unwrap();
    let mut rt = runtime(&[("U", SCRIPT)]);
    rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
    let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
    let _ = program.kill();
    done.unwrap();
}

/// Windows of SWT with one of AWT inside and another of Swing, and the other way: each program is seen as what its own windows are.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/swt.ps1"]
fn programs_with_swt_and_swing_at_once() {
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    for (how, script) in [
        ("with-swing", "function f; var p, s, i; begin for i := 1 to 200 do if not Sys.Process('javaw').WaitSWTObject('Shell', 'Sample (SWT)', 0).Exists then Delay(100);
            s := Sys.Process('javaw').SWTObject('Shell', 'Sample (SWT)'); s.SWTObject('Button', 'Save').ClickButton; result := s.Child(s.ChildCount - 1).wText;
            p := Sys.Process('javaw'); p.FindChild('AWTComponentName', 'pressAwt', 20).Click; result := result + ' ' + p.FindChild('AWTComponentName', 'ofAwt', 20).AWTComponentAccessibleName;
            p.SwingObject('JFrame', 'Other', 0).FindChild('AWTComponentName', 'own', 20).ClickButton; result := result + ' ' + p.FindChild('AWTComponentName', 'own', 20).AWTComponentAccessibleName; end;"),
        ("inside-swing", "function f; var s, i; begin for i := 1 to 200 do if not Sys.Process('javaw').FindChild('AWTComponentName', 'press', 20).Exists then Delay(100);
            s := Sys.Process('javaw'); s.FindChild('AWTComponentName', 'press', 20).ClickButton; result := s.FindChild('AWTComponentName', 'press', 20).AWTComponentAccessibleName; end;"),
    ] {
        let mut program = java_sample("swt").arg(how).spawn().unwrap();
        let rt = runtime(&[("U", script)]);
        let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
        let ended = program.try_wait();
        let _ = program.kill();
        let _ = program.wait();
        assert!(matches!(ended, Ok(None)), "{how}: {ended:?}");
        assert_eq!(done.unwrap().text(), if how == "with-swing" { "Saved: Ana, , false, none, null Pressed Done" } else { "Pressed" });
    }
}

/// A program of Swing that shows something of SWT, whose thread does not attend: it is waited for once, and not each time that something is looked for.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/swt.ps1"]
fn a_thread_of_swt_that_does_not_attend_is_not_waited_for() {
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    let rt = runtime(&[("U", "procedure wait; var i; begin for i := 1 to 200 do if not Sys.Process('javaw').FindChild('AWTComponentName', 'press', 20).Exists then Delay(100); end;
        function f; var i; begin for i := 1 to 30 do Sys.Process('javaw').FindChild('AWTComponentName', 'press', 20); Sys.Process('javaw').FindChild('AWTComponentName', 'press', 20).ClickButton; result := Sys.Process('javaw').FindChild('AWTComponentName', 'press', 20).AWTComponentAccessibleName; end;")]);
    let mut program = java_sample("swt").args(["inside-swing", "busy"]).spawn().unwrap();
    let ready = rt.call(&rt.find_routine(Some("u"), "wait").unwrap(), vec![]);
    let begun = std::time::Instant::now();
    let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
    let _ = program.kill();
    let _ = program.wait();
    ready.unwrap();
    assert_eq!(done.unwrap().text(), "Pressed");
    // A second for each one of them would be more than half a minute.
    assert!(begun.elapsed() < Duration::from_secs(20), "{:?}", begun.elapsed());
}

/// The same program made with WinForms and with WPF, used as somebody would without the mouse.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn programs_that_are_not_of_delphi() {
    const MAP: &str = r#"<Root><Nodes Name="NameMapping"><Children><Child Name="Sys" Key="{0}"><Children><Child Name="sample" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="openguitest-sample"/></Property></Properties>
        <Children><Child Name="Main" Key="{2}"><Properties><Property Name="WndClass"><Value Value="CLASS"/></Property><Property Name="WndCaption"><Value Value="Sample (*"/></Property></Properties><Children>CONTROLS</Children></Child>
        </Children></Child></Children></Child></Children></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="Sample" Owner="{1}"><Child Name="Main" Owner="{2}"/></Child></LogicalNodes></Root>"#;
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    // By what TestComplete writes in its maps, and by the own names of WinForms and WPF.
    let seen = |name: &str, id: &str| format!(r#"<Child Name="{name}" Key="{{{name}}}"><Properties><Property Name="FrameworkId"><Value Value="0"/></Property><Property Name="ObjectIdentifier"><Value Value="{id}"/></Property></Properties></Child>"#);
    for (kind, class, own) in [("forms", "WindowsForms10.Window.8.*", "WinFormsControlName"), ("wpf", "HwndWrapper*", "WPFControlName")] {
        let mut controls: String = [("Customer", "Customer"), ("Secret", "Secret"), ("City", "City"), ("Vip", "VIP"), ("Extras", "Extras"), ("Card", "Card"), ("Tabs", "tabs"), ("Lines", "lines"), ("Notes", "Notes_text"), ("Save", "Save"), ("Ask", "Ask"), ("File", "File")]
            .iter().map(|(n, i)| seen(n, i)).collect();
        controls += &format!(r#"<Child Name="Status" Key="{{Status}}"><Properties><Property Name="{own}"><Value Value="status"/></Property></Properties></Child>"#);
        let map = MAP.replace("CLASS", class).replace("CONTROLS", &controls);
        let menu = if kind == "forms" { "w.StripMainMenu" } else { "w.FindChild('ClassName', 'Menu').WPFMenu" };
        let menu = format!("w.Save.Click; {menu}.Click('File|New'); Check('its menu', w.Status.wText, 'New chosen'); Check('its entries', {menu}.Count, 1);
              // One that opens a window that has to be closed before going on.
              {menu}.Click('File|About'); dlg := Sys.Process('openguitest-sample').WaitWindow('#32770', 'About', 1, 5000); Check('its window', dlg.Exists, true);
              dlg.UIAObject('2').Click; Check('closed', dlg.WaitProperty('Exists', false, 3000), true);");
        let mut rt = runtime(&[("U", &r"
            procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
            function f; var w, dlg;
            begin
              w := Aliases.Sample.Main;
              Check('window', w.WaitProperty('Exists', true, 10000), true);
              Check('its type', w.City.ClrClassName, 'ComboBox'); Check('by its type', w.FindChild('ClrClassName', 'textbox', 20).Exists, true);
              Check('its whole type', aqObject.IsSupported(w.City, 'ClrFullClassName'), true);
              if FORMS then Check('whole type', w.City.ClrFullClassName, 'System.Windows.Forms.ComboBox') else Check('whole type', w.City.ClrFullClassName, 'System.Windows.Controls.ComboBox');
              w.Customer.SetText('Ana');           Check('text', w.Customer.wText, 'Ana');
              w.Customer.Keys('[End] Ruiz');            Check('keys', w.Customer.wText, 'Ana Ruiz');
              w.Customer.Keys('^a');               w.Customer.Keys('Eva');   Check('chord', w.Customer.wText, 'Eva');
              w.Customer.Keys('[Home]J');          Check('special key', w.Customer.wText, 'JEva');
              Check('items', w.City.wItemCount, 3); Check('an item', w.City.wItem(1), 'Madrid');
              dlg := ''; try w.Extras.wItem(1, 1); except dlg := ExceptionMessage; end; Check('no columns: ' + dlg, (Pos('the control has no columns', dlg) > 0) or (Pos('the grid has no cell (1, 1)', dlg) > 0), true);
              w.City.ClickItem('Madrid');          Check('combo', w.City.wText, 'Madrid');
              w.City.ClickItem(2);                 Check('by number', w.City.wText, 'Málaga');
              Check('chosen', w.City.wSelectedItem, 2);
              w.Vip.ClickButton(1);                Check('check', w.Vip.wState, 1);
              w.Vip.ClickButton(1);                Check('same', w.Vip.wState, 1);
              w.Extras.ClickItem('Chains');        Check('list', w.Extras.wText, 'Chains');
              w.Card.Click;                        Check('radio', w.Card.wChecked, true);
              w.Save.Click(5, 5);                  Check('button', w.Status.wText, 'Saved: JEva, Málaga, True, card, Chains');
              Check('rows', w.Lines.wRowCount, 2); Check('columns', w.Lines.wColumnCount, 2);
              Check('cell', w.Lines.wValue(1, 'Price'), '40'); Check('cell 0', w.Lines.wValue(0, 0), 'Car');
              Check('hidden', w.Notes.Exists and w.Notes.VisibleOnScreen, false);
              w.Tabs.ClickTab('Notes');            Check('tab', w.Tabs.wSelectedItem, 1);
              w.Notes.SetText('one');              Check('inside a tab', w.Notes.wText, 'one');
              w.File.ClickItem('New');             Check('menu', w.Status.wText, 'New chosen');
              MENU
              Check('class', w.Save.ClassName <> '', true); Check('enabled', w.Save.Enabled, true); Check('find', w.FindChild('ControlType', 'ComboBox').wText, 'Málaga');
              w.Ask.Click;
              dlg := Sys.Process('openguitest-sample').Window('#32770', 'Question');
              if not dlg.Exists then begin Delay(500); dlg := Sys.Process('openguitest-sample').Window('#32770', 'Question'); end;
              Check('dialog', dlg.Exists, true);
              dlg.UIAObject('6').Click;            Check('answer', w.Status.WaitProperty('wText', 'Yes', 3000), true);
              Check('missing', w.UIAObject('nothing').Exists, false);
              Check('waited', w.WaitUIAObject('nothing', 100).Exists, false); Check('there', w.WaitUIAObject('status', 3000).Exists, true);
              // In the same measures as the windows, whatever the scale of the screen: that is where the mouse goes.
              result := IntToStr(w.Save.Left) + ' ' + IntToStr(w.Save.Top) + ' ' + IntToStr(w.Save.Width);
            end;".replace("MENU", &menu).replace("FORMS", if kind == "forms" { "true" } else { "false" }))]);
        let doc = roxmltree::Document::parse(&map).unwrap();
        rt.project.map = openguitest_formats::names::NameMap::load(doc.root_element()).unwrap();
        rt.config.auto_wait = Duration::from_secs(5).into();
        let mut open = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        let routine = rt.find_routine(Some("u"), "f").unwrap();
        rt.log.start("p", "t");
        let begun = std::time::Instant::now();
        let r = rt.call(&routine, vec![]);
        let window = crate::process::find("openguitest-sample").map(crate::app::first_window);
        println!("{kind}: {:.1} s; {:?} in {window:?}", begun.elapsed().as_secs_f32(), r.as_ref().map(|v| v.text()));
        let _ = open.kill();
        let _ = open.wait();
        assert!(r.is_ok(), "{kind}: {:?}", r.err());
        // The menu is said by whose it is: in WinForms the accessibility gives it the text of the label before it.
        let member = if kind == "forms" { "Main.StripMainMenu" } else { ".WPFMenu" };
        let said: Vec<_> = rt.log.results.borrow().last().unwrap().entries.iter().filter(|e| e.text.contains("Menu.Click(")).map(|e| (e.text.clone(), e.detail.clone())).collect();
        println!("{said:?}");
        assert!(!said.is_empty() && said.iter().all(|(t, d)| t.contains(&format!("{member}.Click(")) && d.contains("Sys.Process(") && d.trim_end_matches(')').ends_with(member.trim_start_matches("Main"))), "{kind}: {said:?}");
    }
}

/// A button that has another name now is found by what is most like it, and the log says it. One that has gone is still an error.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_control_that_has_changed_is_healed() {
    const MAP: &str = r#"<Root><Nodes Name="NameMapping"><Children><Child Name="Sys" Key="{0}"><Children><Child Name="sample" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="openguitest-sample"/></Property></Properties>
        <Children><Child Name="Main" Key="{2}"><Properties><Property Name="WndCaption"><Value Value="Sample (*"/></Property><Property Name="WndClass"><Value Value="*"/></Property></Properties><Children>
        <Child Name="Save" Key="{3}"><Properties><Property Name="OWN"><Value Value="saveButton"/></Property></Properties></Child>
        <Child Name="Ask" Key="{4}"><Properties><Property Name="OWN"><Value Value="ask"/></Property></Properties></Child>
        <Child Name="Remove" Key="{5}"><Properties><Property Name="OWN"><Value Value="removeButton"/></Property></Properties></Child>
        <Child Name="Status" Key="{6}"><Properties><Property Name="OWN"><Value Value="status"/></Property></Properties></Child>
        </Children></Child></Children></Child></Children></Child></Children></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="Sample" Owner="{1}"><Child Name="Main" Owner="{2}"/></Child></LogicalNodes></Root>"#;
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    for (kind, own) in [("forms", "WinFormsControlName"), ("wpf", "WPFControlName")] {
        let mut open = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        let run = |heal: bool, code: &str| {
            let mut rt = runtime(&[("U", &format!("function f; var w; begin w := Aliases.Sample.Main; w.WaitProperty('Exists', true, 20000); {code} end;"))]);
            rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&MAP.replace("OWN", own)).unwrap().root_element()).unwrap();
            rt.config.auto_wait = Duration::from_secs(2).into();
            rt.config.settings.heal = heal;
            rt.log.start("p", "t");
            let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text()).unwrap_or_default();
            let log = rt.log.results.borrow();
            let of = |level: Level| log[0].entries.iter().filter(|e| e.level == level).map(|e| e.text.clone()).collect::<Vec<_>>();
            (said, of(Level::Warning), of(Level::Error))
        };
        let save = "w.Save.Click; w.Status.WaitProperty('wText', 'Saved*', 5000); result := Copy(w.Status.wText, 1, 5) + ' ' + VarToStr(w.Save.Exists);";
        let (off, on, gone) = (run(false, save), run(true, save), run(true, "w.Remove.Click;"));
        let _ = open.kill();
        let _ = open.wait();
        // Without it, and the one that is nowhere: an error, and nothing in its place.
        assert!(off.1.is_empty() && off.2.iter().any(|e| e.contains("does not exist")) && off.0.starts_with("Ready"), "{kind}: {off:?}");
        assert!(gone.1.is_empty() && gone.2.iter().any(|e| e.contains("does not exist")), "{kind}: {gone:?}");
        assert!(on.0.eq_ignore_ascii_case("Saved True") && on.1 == ["Object 'Save' was replaced with a similar object"] && on.2.is_empty(), "{kind}: {on:?}");
    }
}

/// One whose texts say nothing now is found by the picture that the map has of it.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_control_that_has_changed_is_healed_by_its_picture() {
    const MAP: &str = r#"<Root><Nodes Name="NameMapping"><Children><Child Name="Sys" Key="{0}"><Children><Child Name="sample" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="openguitest-sample"/></Property></Properties>
        <Children><Child Name="Main" Key="{2}"><Properties><Property Name="WndCaption"><Value Value="Sample (*"/></Property><Property Name="WndClass"><Value Value="*"/></Property></Properties><Children>
        <Child Name="Save" Key="{3}"><Image FileName="77" Left="0" Top="0" Right="WIDE" Bottom="HIGH"/><Properties><Property Name="WinFormsControlName"><Value Value="NAME"/></Property></Properties></Child>
        <Child Name="Status" Key="{4}"><Properties><Property Name="WinFormsControlName"><Value Value="status"/></Property></Properties></Child>
        </Children></Child></Children></Child></Children></Child></Children></Nodes>
        <LogicalNodes Name="Aliases"><Child Name="Sample" Owner="{1}"><Child Name="Main" Owner="{2}"/></Child></LogicalNodes></Root>"#;
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let folder = std::env::temp_dir().join(format!("openguitest-healed-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("Images")).unwrap();
    std::fs::write(folder.join("Images/Images.NMimg"), "<Root><Images><Image File=\"1.png\" Checksum=\"77\" /></Images></Root>").unwrap();
    let mut open = std::process::Command::new(&exe).arg("forms").spawn().unwrap();
    let run = |map: String, code: &str| {
        let mut rt = runtime(&[("U", &format!("function f; var w, b; begin w := Aliases.Sample.Main; w.WaitProperty('Exists', true, 20000); b := w.Save; {code} end;"))]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap().with_pictures(&folder.join("Map.tcNM"));
        rt.config.auto_wait = Duration::from_secs(2).into();
        rt.config.settings.heal = true;
        rt.log.start("p", "t");
        let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text()).unwrap_or_default();
        let warned = rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Warning).map(|e| e.text.clone()).collect::<Vec<_>>();
        (said, warned)
    };
    let of = |name: &str, wide: usize, high: usize| MAP.replace("NAME", name).replace("WIDE", &wide.to_string()).replace("HIGH", &high.to_string());
    let place = run(of("save", 1, 1), "b.WaitProperty('VisibleOnScreen', true, 5000); result := IntToStr(b.ScreenLeft) + ' ' + IntToStr(b.ScreenTop) + ' ' + IntToStr(b.Width) + ' ' + IntToStr(b.Height);").0;
    let n: Vec<i32> = place.split(' ').filter_map(|n| n.parse().ok()).collect();
    let before = crate::screen::capture(open.id()).and_then(|s| s.part([n[0], n[1], n[2], n[3]])).unwrap();
    std::fs::write(folder.join("Images/1.png"), before.png().unwrap()).unwrap();
    let code = "b.Click; w.Status.WaitProperty('wText', 'Saved*', 5000); result := Copy(w.Status.wText, 1, 5);";
    let (found, none) = (run(of("proceed", before.width, before.height), code), run(of("proceed", 9999, 9999), code));
    let _ = open.kill();
    let _ = open.wait();
    std::fs::remove_dir_all(folder).unwrap();
    assert_eq!(found, ("Saved".into(), vec!["Object 'Save' was replaced with a similar object".to_string()]));
    assert!(none.1.is_empty(), "{none:?}");
}

/// What a modal window does not let be done has not been done: the log has its error and not that action, that is only there once it is done.
fn only_the_error_is_logged(name: &str, program: &mut std::process::Command, script: &str) {
    struct Open(std::process::Child);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let _open = Open(program.stderr(std::process::Stdio::null()).spawn().unwrap());
    let rt = runtime(&[("U", script)]);
    let call = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text());
    let events = || rt.log.results.borrow().last().unwrap().entries.iter().filter(|e| e.level == Level::Event).map(|e| e.text.clone()).collect::<Vec<_>>();
    rt.log.start("p", "t");
    rt.config.auto_wait.set(Duration::from_secs(20));
    call("open").unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let before = events();
    assert!(!before.is_empty(), "{name}");
    rt.config.auto_wait.set(Duration::from_secs(1));
    for what in script.lines().filter_map(|l| l.trim().strip_prefix("procedure no_")?.split(';').next()) {
        let Err(Flow::Error(why)) = call(&format!("no_{what}")) else { panic!("{name}, {what}: it was done") };
        assert!(why.contains("a modal window is open"), "{name}, {what}: {why}");
        assert_eq!(events(), before, "{name}, {what}");
    }
    rt.config.auto_wait.set(Duration::from_secs(20));
    call("close").unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let closed = events().len();
    call("after").unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert_eq!(events().len(), closed + 1, "{name}: {:?}", events());
}

#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn an_action_that_a_modal_window_prevents_is_not_logged() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    for (kind, title, menu) in [("forms", "Forms", "w.StripMainMenu"), ("wpf", "WPF", "w.FindChild('ClassName', 'Menu').WPFMenu")] {
        only_the_error_is_logged(kind, std::process::Command::new(&exe).arg(kind), &r"
            function w; begin Sys.WaitProcess('openguitest-sample', 20000); result := Sys.Process('openguitest-sample').WaitWindow('*', 'Sample (TITLE)', 1, 20000); end;
            function d; begin result := Sys.Process('openguitest-sample').WaitWindow('#32770', 'Question', 1, 20000); end;
            procedure open; begin w.WaitUIAObject('ask', 20000).Click; if not d.Exists then raise 'no dialog'; end;
            procedure no_click; begin w.UIAObject('save').Click; end;
            procedure no_button; begin w.UIAObject('save').ClickButton; end;
            procedure no_text; begin w.UIAObject('customer').SetText('x'); end;
            procedure no_value; begin w.UIAObject('customer').wText := 'x'; end;
            procedure no_keys; begin w.UIAObject('customer').Keys('x'); end;
            procedure no_item; begin w.UIAObject('city').ClickItem('Madrid'); end;
            procedure no_check; begin w.UIAObject('vip').wState := 1; end;
            procedure no_menu; begin MENU.Click('File|New'); end;
            procedure no_end; begin w.Close; end;
            procedure close; begin d.UIAObject('6').Click; if not w.UIAObject('status').WaitProperty('wText', 'Yes', 20000) then raise 'still there'; end;
            procedure after; begin w.UIAObject('save').Click; end;".replace("TITLE", title).replace("MENU", menu));
    }
}

#[test]
#[ignore = "opens windows for a moment; first, runner/sample/fx.ps1, swing.ps1 and swt.ps1"]
fn an_action_that_a_modal_window_of_java_prevents_is_not_logged() {
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    only_the_error_is_logged("swing", &mut java_sample("swing"), r"
        function s(name); begin result := Sys.Process('javaw').FindChild('AWTComponentName', name, 20); end;
        procedure open; var i; begin for i := 1 to 200 do if not s('ask').Exists then Delay(100); s('ask').ClickButton; if not Sys.Process('javaw').WaitSwingObject('JDialog', 'Question', 0, 20000).Exists then raise 'no dialog'; end;
        procedure no_click; begin s('save').Click; end;
        procedure no_text; begin s('customer').SetText('x'); end;
        procedure no_keys; begin s('customer').Keys('x'); end;
        procedure no_item; begin s('city').ClickItem('Madrid'); end;
        procedure no_check; begin s('vip').wState := 1; end;
        procedure no_menu; begin s('bar').SwingMenu.Click('File|New'); end;
        procedure close; begin Sys.Process('javaw').FindChild('JavaClassName', 'JDialog').FindChild('AWTComponentAccessibleName', 'No', 20).ClickButton; if not s('status').WaitProperty('AWTComponentAccessibleName', 'No', 20000) then raise 'still there'; end;
        procedure after; begin s('save').ClickButton; end;");
    only_the_error_is_logged("fx", &mut java_sample("fx"), r"
        function s(name); begin result := Sys.Process('javaw').JavaFXObject('Stage', 'Sample (JavaFX)').JavaFXObject('Scene', '').JavaFXObject(name); end;
        procedure open; var i; begin for i := 1 to 200 do if not Sys.Process('javaw').FindChild('JavaFXObjectName', 'drop', 20).Exists then Delay(100);
            s('drop').JavaFXPopupMenu.Click('Modal'); if not Sys.Process('javaw').WaitJavaFXObject('Stage', 'Modal', 20000).Exists then raise 'no dialog'; end;
        procedure no_click; begin s('save').Click; end;
        procedure no_text; begin s('customer').SetText('x'); end;
        procedure no_keys; begin s('customer').Keys('x'); end;
        procedure no_item; begin s('city').ClickItem('Madrid'); end;
        procedure no_check; begin s('agree').wState := 1; end;
        procedure no_menu; begin s('bar').JavaFXMenu.Click('_File|_New'); end;
        procedure close; begin Sys.Process('javaw').JavaFXObject('Stage', 'Modal').JavaFXObject('Scene', '').JavaFXObject('close').ClickButton; end;
        procedure after; begin s('save').ClickButton; end;");
    only_the_error_is_logged("swt", &mut java_sample("swt"), r"
        function s(class, text); begin result := Sys.Process('javaw').SWTObject('Shell', 'Sample (SWT)').SWTObject(class, text); end;
        procedure open; var i; begin for i := 1 to 200 do if not Sys.Process('javaw').WaitSWTObject('Shell', 'Sample (SWT)', 0).Exists then Delay(100); s('Button', 'More...').ClickButton; if not Sys.Process('javaw').WaitSWTObject('Shell', 'More', 20000).Exists then raise 'no dialog'; end;
        procedure no_click; begin s('Button', 'Save').Click; end;
        procedure no_text; begin s('Text', '').SetText('x'); end;
        procedure no_keys; begin s('Text', '').Keys('x'); end;
        procedure no_item; begin s('Combo', '').ClickItem('Madrid'); end;
        procedure no_check; begin s('Button', 'VIP').wState := 1; end;
        procedure no_menu; begin Sys.Process('javaw').SWTObject('Shell', 'Sample (SWT)').MainMenu.Click('File|New'); end;
        procedure close; begin Sys.Process('javaw').SWTObject('Shell', 'More').SWTObject('Button', '&Close it').ClickButton; end;
        procedure after; begin s('Button', 'Save').ClickButton; end;");
}

/// A control of what the inspector says, by its name in the map.
fn look(list: &serde_json::Value, name: &str) -> Option<serde_json::Value> {
    list.as_array()?.iter().find_map(|c| if c["map"]["name"] == name { Some(c.clone()) } else { look(&c["children"], name) })
}

/// As in TestComplete 15.86: the cell of a column, and twice on a row, that WinForms only takes with the mouse over it.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_list_with_columns_is_used() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let mut rt = runtime(&[("U", "function f; var w, l, s; begin w := Sys.Process('openguitest-sample').WinFormsObject('Sample*'); l := w.WinFormsObject('trips'); s := w.WinFormsObject('said');
        result := VarToStr(l.wItemCount) + ' ' + l.wItem(1, 1) + ' ' + l.wItem(0, 'Days') + ' ' + l.wItem(1) + ' '; l.DblClickItem('Eva'); s.WaitProperty('wText', 'opened*', 3000); result := result + s.wText + ' ';
        l.DblClickItem('Ana', 0); s.WaitProperty('wText', 'opened Ana', 3000); result := result + s.wText + ' ' + l.ClrFullClassName; end;")]);
    rt.config.auto_wait = Duration::from_secs(5).into();
    let mut open = std::process::Command::new(&exe).arg("columns").spawn().unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    let _ = open.kill();
    let _ = open.wait();
    assert_eq!(said.map_err(|_| ()).unwrap(), "2 Vigo 3 Eva opened Eva opened Ana System.Windows.Forms.ListView");
}

/// A form of WinForms that is called as those of Delphi, from the alias of its program.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_form_goes_by_its_name_from_an_alias() {
    const MAP: &str = r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Child Name="App" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="openguitest-sample"/></Property></Properties></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{1}"/></LogicalNodes></Root>"#;
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let mut rt = runtime(&[("U", "function f; var w; begin w := Aliases.App.Form1; w.WaitProperty('Exists', true, 20000); result := w.Name + w.said.wText + VarToStr(w.Exists); Options.Run.Timeout := 1000; result := result + VarToStr(Aliases.App.Form2.Exists); Options.Run.Timeout := 20000;
        // It comes later, and it is of the process although another one has opened it.
        w := Sys.Process('openguitest-sample').Later; result := result + ' ' + w.fine.FullName; end;
        function g; begin result := VarToStr(aqObject.IsSupported(Sys.Process('openguitest-sample'), 'Nothing')); end;")]);
    rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
    rt.config.auto_wait = Duration::from_secs(20).into();
    let mut open = std::process::Command::new(&exe).arg("columns").spawn().unwrap();
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    // Whether it has it is not waited for.
    let begun = std::time::Instant::now();
    let other = rt.call(&rt.find_routine(Some("u"), "g").unwrap(), vec![]).map(|v| v.text());
    let waited = begun.elapsed();
    let _ = (open.kill(), open.wait());
    assert_eq!(said.map_err(|e| format!("{e:?}")).as_deref(), Ok("WinFormsObject(\"Form1\")nothingtruefalse Sys.Process(\"openguitest-sample\").WinFormsObject(\"Later\").WinFormsObject(\"fine\")"));
    assert!(matches!(other, Ok(t) if t == "false") && waited < Duration::from_secs(10), "{waited:?}");
}

/// Each way of asking for an object waits for it, in WinForms and in WPF: each one is asked for before it is there.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn what_takes_long_to_come_is_waited_for() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    for (kind, property, ways) in [
        ("forms", "WinFormsControlName", ["w.WinFormsObject('late0')", "w.late1", "w.Window('*BUTTON*', 'late2', 1)", "w.UIAObject('late3')", "p.WinFormsObject('late4')", "Aliases.App.Form.Late", "p.late6", "w.WinFormsObject('Button', 'late7')"]),
        ("wpf", "WPFControlName", ["w.WPFObject('late0')", "w.WPFObject('StackPanel', '', 1).late1", "w.WPFObject('StackPanel', '', 1).WPFObject('late2')", "w.UIAObject('late3')", "p.WPFObject('HwndSource: late4')", "Aliases.App.Form.Late", "p.WPFObject('HwndSource: late6').WPFObject('late6')", "p.WPFObject('HwndSource: MainForm').WPFObject('MainForm').WPFObject('StackPanel', '', 1).WPFObject('Button', 'late7', 6)"]),
    ] {
        let map = format!(r#"<Root><Nodes><Child Name="Sys" Key="{{0}}"><Child Name="App" Key="{{1}}"><Properties><Property Name="ProcessName"><Value Value="openguitest-sample"/></Property></Properties><Child Name="Form" Key="{{2}}"><Properties><Property Name="WndCaption"><Value Value="Sample (Late)"/></Property></Properties><Child Name="Late" Key="{{3}}"><Properties><Property Name="{property}"><Value Value="late5"/></Property></Properties></Child></Child></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{{1}}"><Child Name="Form" Owner="{{2}}"><Child Name="Late" Owner="{{3}}"/></Child></Child></LogicalNodes></Root>"#);
        let all: String = ways.iter().map(|w| format!("o := {w}; result := result + VarToStr(o.Exists) + ' ' + VarToStr(o.Visible) + '|';")).collect();
        let own = if kind == "forms" { "WinFormsObject" } else { "WPFObject" };
        let mut rt = runtime(&[("U", &format!("function f; var p, w, o; begin p := Sys.WaitProcess('openguitest-sample', 20000); w := p.Window('*', 'Sample (Late)', 1); {all} end;
            // By how it is called, as `Name` gives it.
            function g; begin result := Sys.Process('openguitest-sample').Window('*', 'Sample (Late)', 1).FindChild('Name', '*{own}*late3*', 20).Name; end;"))]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap();
        rt.config.auto_wait = Duration::from_secs(15).into();
        let mut open = std::process::Command::new(&exe).args(["late", kind, "2000"]).spawn().unwrap();
        let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"));
        let called = rt.call(&rt.find_routine(Some("u"), "g").unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"));
        let _ = (open.kill(), open.wait());
        assert_eq!(said.as_deref(), Ok("true true|".repeat(8).as_str()), "{kind}");
        assert_eq!(called, Ok(format!("{own}(\"late3\")")), "{kind}");
    }
}

/// What a step asks of a control that comes in time is asked of it, and not answered without it.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_step_waits_for_what_takes_long_to_come() {
    const MAP: &str = r#"<Root><Nodes><Child Name="Sys" Key="{0}"><Child Name="App" Key="{1}"><Properties><Property Name="ProcessName"><Value Value="openguitest-sample"/></Property></Properties><Child Name="Form" Key="{2}"><Properties><Property Name="WndCaption"><Value Value="Sample (Late)"/></Property></Properties><Child Name="Late" Key="{3}"><Properties><Property Name="WinFormsControlName"><Value Value="late0"/></Property></Properties></Child></Child></Child></Child></Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{1}"><Child Name="Form" Owner="{2}"><Child Name="Late" Owner="{3}"/></Child></Child></LogicalNodes></Root>"#;
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    for code in ["Aliases.App.Form.Late.Exists", "Aliases.App.Form.Late.WaitProperty('Enabled', true, 300)", "Sys.Process('openguitest-sample').WinFormsObject('MainForm').WinFormsObject('late0').Exists"] {
        let mut rt = runtime(&[]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(MAP).unwrap().root_element()).unwrap();
        rt.config.auto_wait = Duration::from_secs(20).into();
        let mut open = std::process::Command::new(&exe).args(["late", "forms", "4000"]).spawn().unwrap();
        let said = rt.eval(&crate::syntax::parse_expression(code).unwrap()).map(|v| v.text().to_lowercase()).map_err(|e| format!("{e:?}"));
        let _ = (open.kill(), open.wait());
        assert_eq!(said.as_deref(), Ok("true"), "{code}");
    }
}

/// How long each way of asking for what is not there takes, as in TestComplete: the time of the project, in any kind of program. Whether it has it is said at once.
fn waited_in_vain(process: &str, window: &str) -> Vec<(String, bool)> {
    let ways = ["c.NoSuch", "c.NoSuch.Exists", "c.NoSuch(1)", "p.NoSuch", "aqObject.GetPropertyValue(c, 'NoSuch')", "c.Window('NoClass', '*', 1)", "aqObject.IsSupported(c, 'NoSuch')", "c.Visible"];
    let all: String = ways.iter().map(|w| format!("t := Win32API.GetTickCount; d := {w}; result := result + VarToStr(Win32API.GetTickCount - t) + ' ';")).collect();
    let mut rt = runtime(&[("U", &format!("function f; var p, c, t, d; begin p := Sys.WaitProcess('{process}', 20000); c := {window}; {all} end;
        function ready; var p, c; begin p := Sys.WaitProcess('{process}', 20000); c := {window}; result := c.WaitProperty('Visible', true, 20000); end;"))]);
    rt.config.auto_wait = Duration::from_secs(20).into();
    // It is found with time enough, and then the time is that of the test.
    let ready = rt.call(&rt.find_routine(Some("u"), "ready").unwrap(), vec![]).map(|v| v.text());
    assert!(ready.as_ref().is_ok_and(|r| r.eq_ignore_ascii_case("true")), "{process}: {ready:?}");
    rt.config.auto_wait = Duration::from_secs(3).into();
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text()).unwrap_or_else(|e| panic!("{process}: {e:?}"));
    println!("{process}: {said}");
    ways.iter().zip(said.split(' ')).map(|(w, t)| {
        let t = t.parse::<u64>().unwrap();
        // Twice the time would be another thing that TestComplete does not do.
        assert!(t < 5800, "{process}, {w}: {t} ms");
        (w.to_string(), t >= 2900)
    }).collect()
}

const WAITED: [bool; 8] = [true, true, true, true, true, true, false, false];

#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1 and swing.ps1"]
fn what_is_not_there_is_waited_for() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let sample = |kind: &str| { let mut c = std::process::Command::new(&exe); c.arg(kind); c };
    for (mut program, process, window) in [
        (sample("forms"), "openguitest-sample", "p.Window('*', 'Sample (*', 1)"), (sample("wpf"), "openguitest-sample", "p.Window('*', 'Sample (*', 1)"),
        (std::process::Command::new("charmap.exe"), "charmap", "p.Window('#32770', '*', 1)"), (java_sample("swing"), "javaw", "p.SwingObject('MainFrame')"),
    ] {
        let mut open = program.spawn().unwrap();
        let waited = std::panic::catch_unwind(|| waited_in_vain(process, window));
        let _ = (open.kill(), open.wait());
        let waited = waited.unwrap();
        assert_eq!(waited.iter().map(|w| w.1).collect::<Vec<_>>(), WAITED, "{process}: {waited:?}");
    }
}

#[test]
#[ignore = "needs a program that is open"]
fn what_a_program_of_delphi_does_not_have_is_waited_for() {
    let waited = waited_in_vain(&std::env::var("OPENGUITEST_PROCESS").expect("OPENGUITEST_PROCESS"), "p.Window('*', '*', 1)");
    assert_eq!(waited.iter().map(|w| w.1).collect::<Vec<_>>(), WAITED, "{waited:?}");
}

/// What is read of a window, and used by its text. Windows reads it, with the languages that it has.
/// A set as the editor makes it, with the picture of a control and with a part of it.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_picture_that_has_been_taken_is_found() {
    use openguitest_formats::images;
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let home = std::env::temp_dir().join(format!("openguitest-taken-{}", std::process::id()));
    std::fs::create_dir_all(home.join("Data")).unwrap();
    let picture = home.join("Data").join("Save.png");
    let mut rt = runtime(&[("U", &format!("procedure take; begin Sys.Process('openguitest-sample').WaitWinFormsObject('Sample*', 60000).WinFormsObject('save').Picture.SaveToFile('{}'); end;
        function f; var w, s; begin w := Sys.Process('openguitest-sample').WinFormsObject('Sample*'); s := w.WinFormsObject('status'); w.WinFormsObject('customer').SetText('Eva');
            ImageRepository.Shop.Save.Click; s.WaitProperty('wText', 'Saved: Eva*', 3000); result := s.wText + '|'; w.WinFormsObject('customer').SetText('Leo');
            // With the real mouse over it, or with the focus, a button is drawn in another way.
            w.WinFormsObject('customer').Click; result := result + VarToStr(ImageRepository.Shop.Save.Exists) + '|';
            ImageRepository.Shop.Middle.Click; s.WaitProperty('wText', 'Saved: Leo*', 3000); result := result + s.wText; end;", picture.display()))]);
    rt.config.auto_wait = Duration::from_secs(5).into();
    let mut open = std::process::Command::new(&exe).arg("forms").spawn().unwrap();
    let taken = rt.call(&rt.find_routine(Some("u"), "take").unwrap(), vec![]).map(|_| ()).map_err(|e| format!("{e:?}"));
    let head = std::fs::read(&picture).unwrap_or_default();
    let side = |at: usize| head.get(at..at + 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()) as usize);
    let size = (side(16), side(20));
    let mut set = openguitest_formats::xml::Doc::create(&home.join("Shop.tcIRIS"));
    set.apply(vec![openguitest_formats::xml::Edit { range: 0..0, text: images::new_set("{B}", "Shop") }]).unwrap();
    let mut items = vec![];
    if size.0 > 12 && size.1 > 12 {
        for (name, area) in [("Save", [0, 0, size.0, size.1]), ("Middle", [5, 5, size.0 - 10, size.1 - 10])] {
            let edits = images::add(&set, name, "{C}", &picture, size, area).unwrap();
            set.apply(edits).unwrap();
        }
        items = images::items(&set);
    }
    rt.project.images.insert("shop".into(), Rc::new(items));
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    let _ = open.kill();
    let _ = open.wait();
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(taken, Ok(()));
    let said = said.map_err(|e| format!("{e:?}")).unwrap();
    assert!(said.starts_with("Saved: Eva") && said.contains("|true|Saved: Leo"), "{size:?} {said}");
}

#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn the_text_of_the_screen_is_read_and_used() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    for physical in [false, runtime(&[]).config.settings.physical] {
        let mut rt = runtime(&[("U", "function f; var w, t, b, s; begin w := Sys.Process('openguitest-sample').WinFormsObject('Sample*'); s := w.WinFormsObject('status'); t := OCR.Recognize(w);
            Log.Message(t.FullText); b := t.BlockByText('Save'); b.Click; s.WaitProperty('wText', 'Saved*', 3000); result := b.Text + '|' + s.wText + '|';
            OCR.Recognize(w).BlockByText('File').SendKeys('Eva', toBottom, 28); w.WinFormsObject('customer').WaitProperty('wText', 'Eva', 3000); result := result + w.WinFormsObject('customer').wText + '|' + VarToStr(b.Bounds.Width > 10) + VarToStr(b.Bounds.Left < 60) + VarToStr(b.Exists) + '|';
            OCR.Recognize(w.WinFormsObject('card')).BlockByText('C?rd', spLeftMost).Click; w.WinFormsObject('card').WaitProperty('wChecked', true, 3000); result := result + VarToStr(w.WinFormsObject('card').wChecked);
            OCR.Recognize(w).CheckText('*Cash*Card*'); result := result + '|' + VarToStr(Log.ErrCount); end;")]);
        rt.config.settings.physical = physical;
        rt.config.auto_wait = Duration::from_secs(5).into();
        let mut open = std::process::Command::new(&exe).arg("forms").spawn().unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
        let _ = open.kill();
        let _ = open.wait();
        assert_eq!(said.unwrap(), "Save|Saved: , , False, ?, |Eva|truetruetrue|true|0");
    }
}

/// A keyword test with the steps that read a text, made as the editor does: each one, what it does, and its values.
fn reading(rt: &mut Runtime, steps: &[(&str, &str, &[(&str, &str)])]) -> Vec<String> {
    let mut all = String::new();
    for (object, action, values) in steps {
        let near = openguitest_formats::steps::Near { object: Some(object.to_string()), ..Default::default() };
        // One that TestComplete does not offer, and one of an older version, without a point.
        let mut text = match *action {
            "Check" => openguitest_formats::steps::create("check-ocr", &near).unwrap(),
            "Exists" => openguitest_formats::steps::of_ocr(object, "Bounds").unwrap().replace("\"Bounds\"", "\"Exists\""),
            "Old" => openguitest_formats::steps::of_ocr(object, "Bounds").unwrap().replace("\"Bounds\" InvokeKind=\"1\"", "\"Click\""),
            _ => openguitest_formats::steps::of_ocr(object, action).unwrap(),
        };
        for (name, value) in *values {
            let from = text.find(&format!("Name=\"{name}\"")).unwrap_or_else(|| panic!("{action} has no {name}"));
            let from = from + text[from..].find(" ValueValue=\"").unwrap() + " ValueValue=\"".len();
            let to = from + text[from..].find('"').unwrap();
            text.replace_range(from..to, value);
        }
        all += &(text + SAY_LAST);
    }
    let file = std::env::temp_dir().join(format!("openguitest-reading-{}-{:?}.tcKDTest", std::process::id(), std::thread::current().id()));
    std::fs::write(&file, format!("<Root><TestData><Children>{all}</Children></TestData><Parameters /></Root>")).unwrap();
    rt.project.keywords.insert("t".into(), Rc::new(crate::project::load_keyword("T", &file).unwrap()));
    std::fs::remove_file(file).unwrap();
    rt.log.start("p", "t");
    crate::keyword::run(rt, "T", vec![]).unwrap();
    rt.log.finish();
    let results = rt.log.results.borrow();
    results.last().unwrap().entries.iter().map(|e| format!("{:?} {}", e.level, e.text)).collect()
}

/// What is read is pretended, and so is the control: the clicks are written down.
#[test]
fn the_steps_that_read_a_text() {
    use crate::value::{Object, fail};
    struct Drawn(std::cell::RefCell<Vec<String>>);
    impl Object for Drawn {
        fn describe(&self) -> String {
            "drawn".into()
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
            match name {
                // Twice as big as its picture, as with another scale of the screen.
                "Width" => return Ok(Value::Int(400)),
                "Height" => return Ok(Value::Int(200)),
                _ => self.0.borrow_mut().push(format!("{name} {}", a.iter().map(Value::text).collect::<Vec<_>>().join(" "))),
            }
            if name == "ClickM" { fail("no middle button here") } else { Ok(Value::Empty) }
        }
    }
    crate::ocr::pretended::put("drawn", Some(&[("Total", [10.0, 10.0, 20.0, 10.0]), ("Save", [10.0, 40.0, 40.0, 10.0]), ("Save", [100.0, 40.0, 60.0, 20.0]), ("Save", [140.0, 80.0, 20.0, 10.0])]), (200, 100));
    let mut rt = runtime(&[]);
    // With the real mouse nobody asks Windows what is at a point. The control is not one of Windows, and nothing moves.
    rt.config.settings.physical = true;
    let drawn = Rc::new(Drawn(Default::default()));
    rt.variables.borrow_mut().insert("shop".into(), Value::Obj(drawn.clone()));
    const SHOP: &str = "Project.Variables.Shop";
    let mut run = |action: &str, values: &[(&str, &str)]| (reading(&mut rt, &[(SHOP, action, values)]), drawn.0.take().join("; "));
    let done = |s: &str| (vec!["Message True".to_string()], s.to_string());
    assert_eq!(run("Click", &[("Selected Text", "T?tal")]), done("Click 40 30 0"));
    assert_eq!(run("Old", &[("Selected Text", "T?tal")]), done("Click 40 30"));
    // In a point of the text, with a key held down.
    assert_eq!(run("DblClickR", &[("Selected Text", "Total"), ("x", "2"), ("y", "3"), ("Shift", "8192")]), done("DblClickR 24 26 8192"));
    assert_eq!(run("Exists", &[("Selected Text", "Total")]), done(""));
    // Which one: near the middle, left, right, top, bottom, large and small.
    for (how, at) in [("-11", "260 100"), ("-12", "60 90"), ("-13", "260 100"), ("-14", "60 90"), ("-15", "300 170"), ("-16", "260 100"), ("-17", "300 170")] {
        assert_eq!(run("ClickR", &[("Selected Text", "Save"), ("Selected Preferences", how)]), done(&format!("ClickR {at} 0")), "{how}");
    }
    // Without saying which one it is the first, and it is said.
    let (said, at) = run("DblClick", &[("Selected Text", "S*")]);
    assert!(said.len() == 2 && said[0].contains("in 3 places") && said[0].starts_with("Warning") && at == "DblClick 60 90 0", "{said:?} {at}");
    for (side, at) in [("-18", "10 30"), ("-19", "40 10"), ("-20", "70 30"), ("-21", "40 50")] {
        assert_eq!(run("ClickNextTo", &[("Selected Text", "Total"), ("Direction", side), ("Offset", "5")]), done(&format!("Click {at}")), "{side}");
    }
    assert_eq!(run("Drag", &[("Selected Text", "Total"), ("x", "2"), ("y", "3"), ("ToX", "50"), ("ToY", "-7")]), done("Drag 24 26 50 -7 0"));
    assert_eq!(run("HoverMouse", &[("Selected Text", "Total")]), done("HoverMouse 40 30"));
    assert_eq!(run("Text", &[("Selected Text", "T*")]), (vec!["Message Total".to_string()], String::new()));
    // A side that is not one, what the control does not do and a text that is not there: an error, and nothing that looks right.
    for (action, values, why) in [
        ("ClickNextTo", &[("Selected Text", "Total"), ("Direction", "3")][..], "is not a direction"), ("ClickM", &[("Selected Text", "Total")], "no middle button here"),
        ("Click", &[("Selected Text", "Lost")], "'Lost' has not been recognized"), ("Exists", &[("Selected Text", "Lost")], "'Lost' has not been recognized"), ("SendKeys", &[("Selected Text", "")], "has not been recognized"),
    ] {
        let (said, _) = run(action, values);
        assert!(said.len() == 2 && said[0].starts_with("Error") && said[0].contains(why) && said[1] == "Message False", "{action}: {said:?}");
    }
    let check = |rt: &mut Runtime, object: &str, wanted: &str| reading(rt, &[(object, "Check", &[("Text", wanted)])]);
    assert_eq!(check(&mut rt, SHOP, "*Total*Save*"), ["Checkpoint recognized text equal to '*Total*Save*'", "Message "]);
    assert_eq!(check(&mut rt, SHOP, "Total"), ["Error recognized text is not 'Total'", "Message "]);
    assert_eq!((check(&mut rt, SHOP, "*TOTAL*")[0].as_str(), check(&mut rt, SHOP, "")[0].as_str()), ("Checkpoint recognized text equal to '*TOTAL*'", "Error recognized text is not ''"));
    // What does not say which one of several.
    for how in ["3", "0", "-9", "-20"] {
        let said = reading(&mut rt, &[(SHOP, "Click", &[("Selected Text", "Save"), ("Selected Preferences", how)])]);
        assert!(said.len() == 2 && said[0].starts_with("Error") && said[0].contains("does not say which one") && said[1] == "Message False" && drawn.0.take().is_empty(), "{how}: {said:?}");
    }
    // A program that is not open, and a window that is hidden: neither is read.
    let hidden = unsafe { windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(Default::default(), windows::core::w!("Static"), windows::core::w!("Total"), Default::default(), 0, 0, 90, 40, None, None, None, None) }.unwrap();
    for (object, why) in [("Sys.Process('openguitest-nothing').WinFormsObject('A')", "not running"), (&format!("Sys.FindId({})", hidden.0 as isize), "visible")] {
        for (action, values, last) in [("Click", ("Selected Text", "Total"), "Message False"), ("Exists", ("Selected Text", "Total"), "Message False"), ("Check", ("Text", "*"), "Message ")] {
            let said = reading(&mut rt, &[(object, action, &[values])]);
            assert!(said.len() == 2 && said[0].starts_with("Error") && said[0].contains(why) && said[1] == last, "{object} {action}: {said:?}");
        }
    }
    unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hidden) }.unwrap();
    // Without a text, an empty one and `*` are right, as in TestComplete, but it is said.
    crate::ocr::pretended::put("drawn", Some(&[]), (200, 100));
    for (wanted, how) in [("", "Checkpoint"), ("*", "Checkpoint"), ("*x*", "Error")] {
        let said = check(&mut rt, SHOP, wanted);
        assert!(said.len() == 3 && said[0] == "Warning no text has been read" && said[1].starts_with(how), "{wanted}: {said:?}");
    }
    // A Windows without a language to read with.
    crate::ocr::pretended::put("drawn", None, (200, 100));
    for said in [check(&mut rt, SHOP, "*"), reading(&mut rt, &[(SHOP, "Exists", &[("Selected Text", "Total")])])] {
        assert!(said.len() == 2 && said[0].starts_with("Error Windows has no language to read texts with"), "{said:?}");
    }
}

/// In a script too: what it gives does not exist, and the script goes on.
#[test]
fn which_text_of_several_has_to_be_one_of_those_that_there_are() {
    struct Drawn;
    impl crate::value::Object for Drawn {
        fn describe(&self) -> String {
            "drawn".into()
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
            crate::value::fail(name)
        }
    }
    crate::ocr::pretended::put("drawn", Some(&[("Save", [10.0, 10.0, 20.0, 10.0])]), (200, 100));
    let rt = runtime(&[("U", "function f(o); var d; begin d := OCR.Recognize(o); result := VarToStr(d.BlockByText('Save', 3).Exists) + VarToStr(d.BlockByText('Save', -17).Exists) + VarToStr(d.DetectTable(-20).RowCount) + VarToStr(Log.ErrCount); end;")]);
    rt.log.start("p", "t");
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::obj(Drawn)]).unwrap().text();
    assert_eq!(said, "falsetrue02");
}

/// What a step looks for before its program has it is looked for again, also when all that is wanted is its picture. It was waited for until the time was over, without asking.
#[test]
fn a_control_that_is_not_there_yet_is_asked_for_again() {
    let mut rt = runtime(&[]);
    rt.config.auto_wait = Duration::from_secs(2).into();
    let why = crate::app::picture_of_one_to_come(&rt, "openguitest-nothing", "Sample*");
    assert!(why.contains("the process openguitest-nothing is not running"), "{why}");
}

/// An action that is not done here is an error.
#[test]
fn what_cannot_be_done_with_a_text_is_said() {
    let folder = std::env::temp_dir().join(format!("openguitest-ocr-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let step = openguitest_formats::steps::of_ocr("Sys.Desktop", "Click").unwrap().replace("Action=\"Click\"", "Action=\"DragM\"");
    let (said, end) = keyword_test(&folder, "", &(step + SAY_LAST));
    assert!(end.is_none() && said.len() == 2 && said[0].0 == Level::Error && said[0].1.contains("'DragM' is not implemented") && said[1].1 == "False", "{said:?} {end:?}");
    std::fs::remove_dir_all(folder).unwrap();
}

/// The same with a window, read by Windows. Its objects are written in JScript, as TestComplete does.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn the_steps_that_read_a_text_use_a_window() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let mut rt = runtime(&[("U", "function f; var w; begin w := Sys.Process('openguitest-sample').WinFormsObject('Sample*'); w.WinFormsObject('customer').WaitProperty('wText', 'Eva', 5000); w.WinFormsObject('status').WaitProperty('wText', 'Saved: Eva*', 5000);
        result := w.WinFormsObject('customer').wText + '|' + w.WinFormsObject('status').wText; end;")]);
    rt.config.auto_wait = Duration::from_secs(60).into();
    let mut open = std::process::Command::new(&exe).arg("forms").spawn().unwrap();
    const FORM: &str = "Sys.Process('openguitest-sample').WinFormsObject('Sample*')";
    let said = reading(&mut rt, &[
        (FORM, "SendKeys", &[("Selected Text", "File"), ("Keys", "Eva"), ("Direction", "-21"), ("Offset", "28")]), (FORM, "Click", &[("Selected Text", "Save"), ("Selected Preferences", "-12")]),
        (FORM, "Check", &[("Text", "*Cash*Card*")]), (FORM, "Check", &[("Text", "*Nothing like it*")]), (FORM, "Click", &[("Selected Text", "Nothing like it")]),
    ]);
    let after = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    let _ = open.kill();
    let _ = open.wait();
    let said: Vec<_> = said.iter().filter(|s| !s.starts_with("Event")).collect();
    assert!(after.as_ref().is_ok_and(|a| a.starts_with("Eva|Saved: Eva")), "{after:?} {said:?}");
    assert!(said.iter().filter(|s| s.starts_with("Error")).count() == 2 && said.iter().filter(|s| s.starts_with("Checkpoint")).count() == 1, "{said:?}");
}

/// A table that is only drawn, read by Windows.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_drawn_table_is_read() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let mut rt = runtime(&[("U", "function f; var w, d, t, i, j; begin w := Sys.Process('openguitest-sample').WinFormsObject('MainForm'); d := OCR.Recognize(w.WinFormsObject('drawn')); t := d.AsTable; result := VarToStr(t.RowCount) + 'x' + VarToStr(t.ColumnCount) + ' ';
        for i := 0 to t.RowCount - 1 do for j := 0 to t.ColumnCount - 1 do result := result + t.Cell(i, j).Text + ';'; result := result + ' ' + t.Column(2).Text + ' ' + VarToStr(d.DetectTable(spLargest, false).RowCount) + ' ' + VarToStr(t.Bounds.Width > 200);
        t.Cell(1, 0).Click; w.WinFormsObject('where').WaitProperty('wText', 'row*', 60000); result := result + ' ' + w.WinFormsObject('where').wText; OCR.Recognize(w.WinFormsObject('where')).DetectTable; result := result + ' ' + VarToStr(Log.ErrCount); end;")]);
    rt.config.auto_wait = Duration::from_secs(60).into();
    rt.log.start("P", "T");
    let mut open = std::process::Command::new(&exe).arg("drawn").spawn().unwrap();
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    let _ = open.kill();
    let _ = open.wait();
    assert_eq!(said.unwrap(), "3x3 Coffee;250;Seville;Sugar;480;Bilbao;Milk;175;Madrid; City 4 true row 2 1");
}

/// The button of a dialog that Windows draws, with the panel that TestComplete puts in the map between it and the dialog. From the 28th to the 29th of December
/// of 2026 it was not found, and the tests waited for it until they failed.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn the_button_of_a_dialog_of_windows_is_pressed() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let level = |name: &str, key: u8, properties: &[(&str, &str)]| {
        let inside: String = properties.iter().map(|(k, v)| format!("<Property Name=\"{k}\"><Value Value=\"{v}\"/></Property>")).collect();
        format!("<Child Name=\"{name}\" Key=\"{{{key}}}\"><Properties>{inside}</Properties><Children>")
    };
    // What it says depends on the language of Windows.
    let mut said = Vec::new();
    for caption in ["OK", "Aceptar"] {
        let mut open = std::process::Command::new(&exe).arg("task").spawn().unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        let levels = [
            level("Sys", 0, &[]), level("App", 1, &[("ProcessName", "openguitest-sample")]), level("dlg", 2, &[("WndClass", "#32770"), ("WndCaption", "Sample (Task)")]),
            level("Panel", 3, &[("FrameworkId", "DirectUI"), ("ClassName", "TaskDialog"), ("ObjectIdentifier", "Sample*"), ("ObjectGroupIndex", "1")]),
            level("Sink", 4, &[("WndClass", "CtrlNotifySink"), ("WndCaption", ""), ("Index", "7")]), level("btnOK", 5, &[("WndClass", "Button"), ("WndCaption", caption)]),
        ];
        let map = format!("<Root><Nodes>{}{}</Nodes><LogicalNodes Name=\"Aliases\"><Child Name=\"App\" Owner=\"{{1}}\"><Child Name=\"dlg\" Owner=\"{{2}}\"><Child Name=\"Panel\" Owner=\"{{3}}\"/><Child Name=\"btnOK\" Owner=\"{{5}}\"/></Child></Child></LogicalNodes></Root>",
            levels.concat(), "</Children></Child>".repeat(levels.len()));
        let mut rt = runtime(&[("U", "function f; begin result := Aliases.App.dlg.Exists and Aliases.App.dlg.Panel.Exists; Aliases.App.dlg.Panel.Click(5, 5); if Aliases.App.dlg.btnOK.WaitProperty('Exists', true, 1000) then Aliases.App.dlg.btnOK.Click; end;")]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap();
        let there = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
        std::thread::sleep(Duration::from_millis(500));
        said.push(open.try_wait().unwrap().and_then(|s| s.code()));
        let _ = open.kill();
        let _ = open.wait();
        assert_eq!(there.map_err(|e| format!("{e:?}")).as_deref(), Ok("True"));
    }
    assert!(said.contains(&Some(1)), "{said:?}");
}

/// Two of the same program: by its name, the one that was opened before; the other one, by its position or as it was given (`private/tests/ask_copies.py`).
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn two_copies_of_a_program_are_told_apart() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let mut open: Vec<_> = ["forms", "wpf"].iter().map(|kind| {
        let p = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(2500));
        p
    }).collect();
    let rt = runtime(&[("U", "function f; var a, b, n; begin n := 'openguitest-sample'; a := Sys.Process(n); b := Sys.Process(n, 2);
        result := a.FullName + ' ' + b.FullName + ' ' + VarToStr(a.Index) + VarToStr(b.Index) + VarToStr(Sys.WaitProcess(n, 0, 3).Exists);
        result := result + ' ' + VarToStr(a.WaitWinFormsObject('save', 3000).Exists) + VarToStr(b.Window('*', 'Sample (Forms)').Exists) + VarToStr(b.WaitWPFObject('save', 3000).Exists);
        result := result + ' ' + VarToStr(a.WaitWinFormsObject('save', 3000).Exists) + ' ' + b.WPFObject('save').FullName;
        a.Terminate; result := result + ' ' + VarToStr(Sys.WaitProcess(n, 0, 2).Exists) + VarToStr(Sys.Process(n).WaitWPFObject('save', 3000).Exists); end;")]);
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    for p in &mut open {
        let _ = (p.kill(), p.wait());
    }
    assert_eq!(said.unwrap(), "Sys.Process('openguitest-sample') Sys.Process('openguitest-sample', 2) 12false truefalsetrue true Sys.Process(\"openguitest-sample\", 2).WPFObject(\"HwndSource: MainForm\").WPFObject(\"MainForm\").WPFObject(\"StackPanel\", \"\", 1).WPFObject(\"save\") falsetrue");
}

/// Controls of .NET that the map tells by their type, and those without a name of WinForms, that are called by their class and their caption.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn controls_are_told_by_their_type() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    const FORMS: &str = "w := Sys.Process('openguitest-sample').WinFormsObject('MainForm'); w.WaitProperty('Exists', true, 5000); c := w.WinFormsObject('count');
        Check('the edit', a.Inner.Name, 'WinFormsObject(\"UpDownEdit\", \"\")'); Check('its text', a.Inner.wText, 1); a.Inner.SetText('3'); Check('it is that one', c.wValue, 3);
        Check('whole', a.Inner.FullName, 'Sys.Process(\"openguitest-sample\").WinFormsObject(\"MainForm\").WinFormsObject(\"count\").WinFormsObject(\"UpDownEdit\", \"\")');
        Check('by the last part', a.Short.Name, 'WinFormsObject(\"UpDownButtons\", \"\")'); Check('with its caption', a.Page.Name, 'WinFormsObject(\"TabPage\", \"Lines\")');
        Check('another caption', a.NoPage.Exists, false); Check('the second one', a.Second.Name <> a.First.Name, true); Check('there is no third one', a.Third.Exists, false);
        Check('another type', a.Lost.Exists, false); Check('what is not known', a.Odd.Exists, false); Check('with a name', a.Grid.Name, 'WinFormsObject(\"lines\")');
        for i := 0 to c.ChildCount - 1 do names := names + c.Child(i).Name; Check('inside', names, 'WinFormsObject(\"UpDownButtons\", \"\")WinFormsObject(\"UpDownEdit\", \"\")');
        Check('from a script', w.WinFormsObject('UpDownEdit', '').wText, 3); Check('waited', w.WaitWinFormsObject('TabPage', 'L*', 1, 1000).Exists, true); Check('another', w.WinFormsObject('TabPage', 'Nothing').Exists, false);
        Check('as before', w.UIAObject('Count').Exists, true); Check('its form', w.ClrFullClassName, 'System.Windows.Forms.Form'); Check('found', w.FindChild('ClrFullClassName', '*UpDownEdit', 9).wText, 3);";
    const WPF: &str = "w := Sys.Process('openguitest-sample').WaitWindow('*', 'Sample (WPF)', 1, 5000); Check('the box', a.Box.wState, 0); Check('of the program', a.Asker.ObjectIdentifier, 'Ask');
        Check('another type', a.Lost.Exists, false); Check('found', w.FindChild('ClrFullClassName', 'WpfAsker', 20).ObjectIdentifier, 'Ask'); Check('not found', w.FindChild('ClrFullClassName', 'Button', 20).Exists, false);";
    let forms: [(&str, &[(&str, &str)]); 11] = [
        ("Inner", &[("ClrFullClassName", "System.Windows.Forms.UpDownBase+UpDownEdit")]), ("Short", &[("ClrClassName", "UpDownButtons"), ("WndCaption", "")]),
        ("Page", &[("ClrClassName", "TabPage"), ("WndCaption", "Lines")]), ("NoPage", &[("ClrClassName", "TabPage"), ("WndCaption", "Other")]),
        ("First", &[("ClrFullClassName", "System.Windows.Forms.TextBox"), ("WndCaption", ""), ("Index", "1")]), ("Second", &[("ClrFullClassName", "System.Windows.Forms.TextBox"), ("WndCaption", ""), ("Index", "2")]),
        ("Third", &[("ClrFullClassName", "System.Windows.Forms.TextBox"), ("WndCaption", ""), ("Index", "3")]), ("Lost", &[("ClrFullClassName", "System.Windows.Forms.ListView")]),
        ("Odd", &[("ClrFullClassName", "System.Windows.Forms.UpDownBase+UpDownEdit"), ("Unheard", "1")]), ("Grid", &[("ClrFullClassName", "System.Windows.Forms.DataGridView")]), ("Box", &[("ClrClassName", "CheckBox")]),
    ];
    let wpf: [(&str, &[(&str, &str)]); 3] = [("Box", &[("ClrFullClassName", "System.Windows.Controls.CheckBox")]), ("Asker", &[("ClrFullClassName", "WpfAsker")]), ("Lost", &[("ClrFullClassName", "Button")])];
    for (kind, window, controls, script) in [("forms", "MainForm", &forms[..], FORMS), ("wpf", "HwndWrapper*", &wpf[..], WPF)] {
        let list = |all: &[(&str, &str)]| all.iter().map(|(k, v)| format!(r#"<Property Name="{k}"><Value Value="{v}"/></Property>"#)).collect::<String>();
        let nodes: String = controls.iter().map(|(n, all)| format!(r#"<Child ExtendedFind="True" Name="{n}" Key="{{{n}}}"><Properties>{}</Properties></Child>"#, list(all))).collect();
        let aliases: String = controls.iter().map(|(n, _)| format!(r#"<Child Name="{n}" Owner="{{{n}}}"/>"#)).collect();
        let own = if kind == "forms" { "WinFormsControlName" } else { "WndClass" };
        let map = format!(r#"<Root><Nodes><Child Name="Sys" Key="{{0}}"><Child Name="App" Key="{{1}}"><Properties>{}</Properties><Child Name="Main" Key="{{2}}"><Properties>{}</Properties>{nodes}</Child></Child></Child></Nodes>
            <LogicalNodes Name="Aliases"><Child Name="App" Owner="{{1}}"><Child Name="Main" Owner="{{2}}">{aliases}</Child></Child></LogicalNodes></Root>"#, list(&[("ProcessName", "openguitest-sample")]), list(&[(own, window)]));
        let mut rt = runtime(&[("U", &format!("procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
            function f; var w, a, c, i, names; begin a := Aliases.App.Main; a.WaitProperty('Exists', true, 10000); names := ''; {script} end;"))]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap();
        rt.config.auto_wait = Duration::from_secs(5).into();
        let mut open = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
        let _ = (open.kill(), open.wait());
        assert!(done.is_ok(), "{kind}: {:?}", done.err());
    }
}

/// What the map has around a control and the accessibility does not show is passed through; what comes later is found at once, and what cannot be checked is said.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn what_cannot_be_seen_around_a_control_does_not_hide_it() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let node = |name: &str, all: &[(&str, &str)], inside: &str| format!(r#"<Child Name="{name}" Key="{{{name}}}"><Properties>{}</Properties>{inside}</Child>"#, all.iter().map(|(k, v)| format!(r#"<Property Name="{k}"><Value Value="{v}"/></Property>"#)).collect::<String>());
    let wpf = |n: &str| format!("System.Windows.Controls.{n}");
    let (stack, border) = (wpf("StackPanel"), wpf("Border"));
    let inner = node("Save", &[("WPFControlName", "save")], "") + &node("Several", &[("WPFControlName", "c*")], "");
    let main = node("Panel", &[("ClrFullClassName", &stack)], &node("Edge", &[("ClrFullClassName", &border), ("WPFControlOrdinalNo", "2")], &inner))
        + &node("Tabs", &[("ClrFullClassName", &wpf("TabControl"))], &(node("Outside", &[("WPFControlName", "save")], "") + &node("Box", &[("ClrFullClassName", &wpf("TextBox"))], "")))
        + &node("Grid", &[("ClrFullClassName", &wpf("DataGrid"))], "") + &node("Odd", &[("ClrFullClassName", &wpf("Button")), ("Unheard", "1")], "")
        + &node("Card", &[("ClrFullClassName", &wpf("RadioButton")), ("WPFControlOrdinalNo", "2")], "") + &node("NoCard", &[("ClrFullClassName", &wpf("RadioButton")), ("WPFControlIndex", "3")], "")
        + &node("Tab", &[("ClrFullClassName", &wpf("TabItem")), ("WPFControlText", "Notes"), ("WPFControlOrdinalNo", "2")], "")
        + &node("Row", &[("ClrFullClassName", &wpf("DataGridRow")), ("WPFControlOrdinalNo", "2")], &node("InRow", &[("ClrFullClassName", &wpf("DataGridCell")), ("WPFControlOrdinalNo", "1")], ""))
        + &node("Row9", &[("ClrFullClassName", &wpf("DataGridRow")), ("WPFControlOrdinalNo", "9")], &node("NoRow", &[("WPFControlName", "ask")], ""))
        + &node("Away", &[("ClrFullClassName", &wpf("Expander"))], &node("Moved", &[("WPFControlName", "vip")], ""))
        + &node("Rows", &[("ClrFullClassName", &wpf("DataGridRow"))], &node("Each", &[("ClrFullClassName", &wpf("DataGridCell")), ("WPFControlOrdinalNo", "1")], ""));
    let settings = node("Settings", &[("RootVisual.ClrClassName", "Window"), ("WndCaption", "Settings")], &node("View2", &[("ClrFullClassName", "System.Windows.Window")], &node("Closed", &[("WPFControlName", "save")], "")))
        + &node("Other", &[("RootVisual.ClrClassName", "SettingsWindow"), ("WndCaption", "Sample (WPF)")], &node("View3", &[("ClrFullClassName", "System.Windows.Window")], &node("Strange", &[("WPFControlName", "save")], "")));
    let program = [("ProcessName", "openguitest-sample")];
    let top = node("Root", &[("RootVisual.ClrClassName", "Window"), ("WndCaption", "Sample (WPF)")], &node("View", &[("ClrFullClassName", "System.Windows.Window")], &main)) + &settings;
    let alias = |name: &str, inside: &str| format!(r#"<Child Name="{name}" Owner="{{{name}}}">{inside}</Child>"#);
    let aliases = ["Save", "Several", "Outside", "Box", "Card", "NoCard", "Tab", "InRow", "NoRow", "Moved", "Each", "Closed", "Strange", "Root", "Settings", "Grid", "Odd"].map(|n| alias(n, "")).concat();
    let drawn = node("Form", &[("WinFormsControlName", "MainForm")], &(node("Second", &[("ClrClassName", "Button"), ("WndCaption", "Same"), ("Index", "2")], "") + &node("First", &[("ClrClassName", "Button"), ("WndCaption", "Same"), ("Index", "1")], "")));
    for (kind, tree, names, script, warnings) in [
        ("wpf", top, aliases, "a.Save.WaitProperty('Exists', true, 10000); Check('behind the panels', a.Save.wText + a.Save.ObjectIdentifier, 'SaveSave'); Check('not in the tabs', a.Outside.Exists, false);
            Check('several', a.Several.Exists, true); Check('again', a.Several.Exists, true); Check('not known', a.Odd.Exists, false); Check('nor again', a.Odd.Exists, false);
            Check('its place', a.Card.ObjectIdentifier, 'Card'); Check('it says it', VarToStr(a.Card.WPFControlOrdinalNo) + VarToStr(a.Card.WPFControlIndex), '22'); Check('another place', a.NoCard.Exists, false); Check('by its text', a.Tab.Exists, true);
            Check('a level in its place', a.InRow.Exists, true); Check('a level in no place', a.NoRow.Exists, true);
            Check('moved', a.Moved.Exists, true); Check('moved again', a.Moved.Exists, true); Check('in each one', a.Each.Exists, true); Check('in each one again', a.Each.Exists, true);
            Check('another window', a.Closed.Exists, false); Check('another kind of window', a.Strange.Exists, false); Check('the window', a.Root.Exists, true); Check('no window', a.Settings.Exists, false);
            w := Sys.Process('openguitest-sample').Window('*', 'Sample (WPF)'); Check('the grid', a.Grid.Exists, true); Check('not yet', a.Box.Exists, false); w.WPFObject('tabs').ClickTab('Notes'); Check('it has come', a.Box.Exists, true);
            Check('away', a.Grid.Exists, false);", vec!["Several is in ", "Odd is taken as not there: the name mapping tells it by Unheard", "NoRow is used, although Row9 is not there", "Moved is used, although Away is not there", "Each is in 2 places"]),
        ("drawn", drawn, alias("Second", "") + &alias("First", ""), "a.Second.WaitProperty('Exists', true, 10000); Check('called', a.Second.Name, 'WinFormsObject(\"Button\", \"Same\", 2)'); Check('the hidden one', a.First.Exists, true); Check('is not shown', a.First.VisibleOnScreen, false);
            w := Sys.Process('openguitest-sample').WinFormsObject('MainForm'); Check('by its name', w.WinFormsObject('Button', 'Same', 2).Handle, a.Second.Handle); 
            // As TestComplete 15.86 said it: those that are not shown count, and go first.
            Check('without a number', w.WinFormsObject('Button', 'Same').Name, 'WinFormsObject(\"Button\", \"Same\", 1)'); Check('the first one', w.WinFormsObject('Button', 'Same', 1).Visible, false);
            Check('there is no third one', w.WinFormsObject('Button', 'Same', 3).Exists, false);
            Check('its children', w.ChildCount, 4); Check('in their order', w.Child(0).Name + w.Child(1).Name + w.Child(2).Name + w.Child(3).Name, 'WinFormsObject(\"drawn\")WinFormsObject(\"where\")WinFormsObject(\"Button\", \"Same\", 1)WinFormsObject(\"Button\", \"Same\", 2)');
            Check('the hidden child', VarToStr(w.Child(2).Visible) + VarToStr(w.Child(3).Visible), 'falsetrue'); Check('no more', w.Child(4).Exists, false);
            // As TestComplete 15.86 said it: all of them give the hidden ones, in the order of the children.
            c := w.FindAllChildren('WndCaption', 'Same', 1); Check('all of them', VarToStr(VarArrayHighBound(c, 1)) + c[0].Name + c[1].Name, '1' + 'WinFormsObject(\"Button\", \"Same\", 1)' + 'WinFormsObject(\"Button\", \"Same\", 2)');
            c := w.FindAll('WndCaption', 'Same', 1); Check('all of them', VarToStr(VarArrayHighBound(c, 1)) + c[0].Name + c[1].Name, '1' + 'WinFormsObject(\"Button\", \"Same\", 1)' + 'WinFormsObject(\"Button\", \"Same\", 2)');
            c := Sys.Process('openguitest-sample').FindAllChildren('WndCaption', 'Same', 2); Check('all of them', VarToStr(VarArrayHighBound(c, 1)) + c[0].Name + c[1].Name, '1' + 'WinFormsObject(\"Button\", \"Same\", 1)' + 'WinFormsObject(\"Button\", \"Same\", 2)');
            Check('each one', w.Find('WndCaption', 'Same', 1).Name + w.FindEx('WndCaption', 'Same', 1, true, 1000).Name + w.FindChildEx('WndCaption', 'Same', 1, true, 1000).Name + w.WaitWinFormsObject('Button', 'Same', 1, 1000).Name, 'WinFormsObject(\"Button\", \"Same\", 1)' + 'WinFormsObject(\"Button\", \"Same\", 1)' + 'WinFormsObject(\"Button\", \"Same\", 1)' + 'WinFormsObject(\"Button\", \"Same\", 1)');
            Check('kept with what it has', Objects.Save(w, 'form', 'ChildCount;Visible', '', true), true); Check('the same', Objects.form.Check(w), true);
            Check('with the hidden one', Objects.form.ChildCount, 4); Check('that is hidden', Objects.form.Children(2).PropertyByName('Visible').Value, false); Check('found', w.FindChild('WndCaption', 'Same', 1).Visible, false);
            Check('the only one', w.FindChild('WndCaption', 'nothing', 1).Exists, false);", vec![]),
    ] {
        let map = format!(r#"<Root><Nodes>{}</Nodes><LogicalNodes Name="Aliases">{}</LogicalNodes></Root>"#, node("Sys", &[], &node("App", &program, &tree)), alias("App", &names));
        let mut rt = runtime(&[("U", &format!("procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
            function f; var w, a, c; begin a := Aliases.App; {script} end;"))]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap();
        rt.config.auto_wait = Duration::from_secs(5).into();
        let home = std::env::temp_dir().join(format!("openguitest-hidden-{}", std::process::id()));
        rt.project.dir = home.clone();
        let mut open = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        rt.log.start("p", "t");
        let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
        rt.log.finish();
        let _ = (open.kill(), open.wait(), std::fs::remove_dir_all(home));
        let said: Vec<String> = rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Warning).map(|e| e.text.clone()).collect();
        assert!(done.is_ok(), "{kind}: {:?} {said:?}", done.err());
        assert!(said.len() == warnings.len() && warnings.iter().all(|w| said.iter().any(|s| s.contains(w))), "{kind}: {said:?}");
    }
}

/// A window by the name that its program gives it, what is directly inside of it in the same way, and what can be done with a window and not with a control, as TestComplete
/// 15.86 does it. And one that is asked to close and stays.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_window_goes_by_its_name_and_is_made_big_or_small() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    const FORMS: &str = "Check('by its name', b.MainForm.Name + b.mainform.Name, 'WinFormsObject(\"MainForm\")WinFormsObject(\"MainForm\")'); c := b.MainForm; Check('inside', c.save.Name + c.Customer.Name + c.count.Name, 'WinFormsObject(\"save\")WinFormsObject(\"customer\")WinFormsObject(\"count\")');
        Check('no deeper', c.tabs.lines.Exists, false); Check('not one of its own', VarToStr(aqObject.IsSupported(b, 'MainForm')) + VarToStr(aqObject.IsSupported(c, 'customer')) + VarToStr(aqObject.IsSupported(c, 'Text')), 'falsefalsetrue'); Check('its own goes first', c.Width > 100, true);
        c.Minimize; Check('small', c.WindowState.OleValue, 'Minimized'); c.Restore; Check('as it was', c.WindowState.OleValue, 'Normal'); c.Maximize; Check('big', c.WindowState.OleValue, 'Maximized'); c.Restore;
        c.Position(50, 60, 500, 400); Check('moved', c.Left, 50); c.customer.Maximize; Log.Message('after');
        Check('no property', VarToStr(aqObject.CheckProperty(c, 'customer', cmpNotEqual, 'x')) + VarToStr(aqObject.CheckProperty(c, 'customer', cmpNotContains, 'x')) + VarToStr(aqObject.CheckProperty(c, 'customer.wText', cmpEqual, '')) + VarToStr(c.WaitProperty('customer', 'x', 100)), 'falsefalsefalsefalse');
        Check('its value', aqObject.GetPropertyValue(c, 'customer').Name, c.customer.Name); Check('a path of its own', aqObject.CheckProperty(c, 'Controls.Count', cmpGreater, 3), true);
        c.save.PerformClick; c.ask.ClickButton; d := b.WaitWindow('#32770', 'Question', 1, 5000); d.Close(300); Check('it stays', d.Exists, true); Log.LockEvents(0); d.Close(200); Log.UnlockEvents; d.UIAObject('6').Click; c.Close; Check('closed', b.WaitProperty('Exists', false, 5000), true);";
    const WPF: &str = "Check('not by its name', b.MainForm.Exists, false); c := b.WaitWindow('*', 'Sample (WPF)', 1, 5000); Check('what it shows', c.mainform.ObjectIdentifier, c.ObjectIdentifier); Check('behind a panel', c.customer.Exists, false);
        Check('inside', c.WPFObject('tabs').lines.Exists, true); d := c.Width; c.Maximize; Check('big', c.Width > d, true); c.Restore; Check('as it was', c.Width, d); c.Minimize; Check('small', c.Left < -1000, true); c.Restore; Check('again', c.Width, d);";
    for (kind, script) in [("forms", FORMS), ("wpf", WPF)] {
        let mut rt = runtime(&[("U", &format!("procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
            function f; var b, c, d; begin b := Sys.WaitProcess('openguitest-sample', 10000); b.WaitWindow('*', 'Sample (*', 1, 20000); {script} end;"))]);
        rt.config.auto_wait = Duration::from_secs(3).into();
        let mut open = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        rt.log.start("p", "t");
        let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
        rt.log.finish();
        let _ = (open.kill(), open.wait());
        let said: Vec<(Level, String)> = rt.log.results.borrow()[0].entries.iter().map(|e| (e.level, e.text.clone())).collect();
        assert!(done.is_ok(), "{kind}: {:?} {said:#?}", done.err());
        let has = |level: Level, text: &str| said.iter().any(|s| s.0 == level && s.1.contains(text));
        assert!(has(Level::Event, ".Minimize") && has(Level::Event, ".Maximize") && has(Level::Event, ".Restore"), "{said:#?}");
        if kind == "forms" {
            assert!(has(Level::Error, "Unable to find the object Maximize") && has(Level::Message, "'Question' is still open after 300 ms") && !has(Level::Event, "'Question', 1).Close") && has(Level::Event, ".Close") && has(Level::Event, ".Position(50, 60, 500, 400)"), "{said:#?}");
            // The one that is not written does not change the one before it.
            assert!(has(Level::Event, "\"ask\").ClickButton") && said.iter().filter(|s| s.0 == Level::Message && s.1.contains("is still open after")).count() == 2, "{said:#?}");
            assert!(has(Level::Error, "does not have a property named \"customer\"") && has(Level::Error, "Invalid property name."), "{said:#?}");
        }
    }
}

/// A process that is asked to close and stays is not said to be closed.
#[test]
fn a_process_that_stays_is_said() {
    use crate::process::pretended::{One, open};
    open(&[One { pid: 5, name: "sample", path: r"C:\one.exe" }]);
    let rt = runtime(&[("U", "procedure f; begin Sys.Process('sample').Close(40); end;")]);
    rt.log.start("p", "t");
    rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap();
    rt.log.finish();
    let said: Vec<_> = rt.log.results.borrow()[0].entries.iter().map(|e| (e.level, e.text.clone())).collect();
    assert_eq!(said, [(Level::Message, "sample.Close: the process is still open after 40 ms".to_string())]);
    // The longest time of the test ends the wait.
    let begun = std::time::Instant::now();
    let rt = runtime(&[("U", "procedure f; begin Sys.Process('sample').Close; end;")]);
    rt.log.start("p", "t");
    rt.log.until.set(Some(begun + Duration::from_millis(50)));
    assert!(matches!(rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]), Err(Flow::Stop { .. })) && begun.elapsed() < Duration::from_secs(20));
}

/// A window in the way, when the project stops at the first error: one error here, and the three of TestComplete in its log.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn an_unexpected_window_is_said_as_in_testcomplete() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let home = std::env::temp_dir().join(format!("openguitest-unexpected-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("S.pjs"), "<?xml version=\"1.0\"?><Root key=\"{6511DB44-0000-0000-0000-000000000001}\"/>").unwrap();
    let mut rt = runtime(&[("U", "function f; var w; begin w := Sys.WaitProcess('openguitest-sample', 10000).WaitWinFormsObject('MainForm', 20000); w.ask.ClickButton; Sys.Process('openguitest-sample').WaitWindow('#32770', 'Question', 1, 5000); w.save.ClickButton; Log.Message('no'); end;")]);
    rt.config.auto_wait = Duration::from_secs(1).into();
    rt.config.playback = Some(Default::default());
    *rt.log.keeper.borrow_mut() = Some(crate::tclog::Keeper::new(&home.join("S.pjs"), &home.join("out")));
    let mut open = std::process::Command::new(&exe).arg("forms").spawn().unwrap();
    rt.log.start("p", "t");
    (rt.log.stops.set(true), rt.log.told_to_stop.set(true));
    let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
    let errors = rt.log.finish();
    let _ = (open.kill(), open.wait());
    let all = rt.log.results.borrow();
    let last = all[0].entries.last().unwrap();
    assert!(matches!(done, Err(Flow::Stop { .. })) && errors == 1, "{errors}");
    assert_eq!(last.said.as_deref(), Some("Unexpected window: 'Question'"));
    assert_eq!(last.also.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), [crate::said::NOT_CLOSED, crate::said::PREVENTED, crate::said::STOPPED]);
    drop(all);
    // Whoever answers its event keeps the error out: nothing stops, the window is closed and there is no error of any kind.
    rt.project.units.insert("h".into(), Rc::new(parse_unit("H", "procedure Kept(Sender, Window, LogParams); begin LogParams.Locked := true; end;").unwrap()));
    rt.project.unit_keys.insert("{K}".into(), "h".into());
    rt.project.handlers = vec![("G".into(), openguitest_formats::events::Handler { event: "OnUnexpectedWindow".into(), name: "Kept".into(), moniker: "{K}Kept".into() })];
    let mut open = std::process::Command::new(&exe).arg("forms").spawn().unwrap();
    rt.log.start("p", "kept");
    let done = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
    let errors = rt.log.finish();
    let _ = (open.kill(), open.wait());
    let all = rt.log.results.borrow();
    assert!(done.is_ok() && errors == 0 && all[1].entries.iter().all(|e| e.also.is_empty()), "{:?} {:?}", done.err(), all[1].entries.iter().map(|e| (&e.text, &e.also)).collect::<Vec<_>>());
    drop(all);
    let _ = std::fs::remove_dir_all(home);
}

/// A step on a control of a big window, when the map has around it something that is not there: the window is not read again in each one.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_level_that_is_not_there_does_not_make_each_step_slow() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let node = |name: &str, what: &str, value: &str, inside: &str| format!(r#"<Child Name="{name}" Key="{{{name}}}"><Properties><Property Name="{what}"><Value Value="{value}"/></Property></Properties>{inside}</Child>"#);
    let level = |name: &str, kind: &str, inside: &str| node(name, "ClrFullClassName", kind, &node(inside, "WPFControlName", "b1500", ""));
    let map = format!(r#"<Root><Nodes>{}</Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{{App}}"><Child Name="Plain" Owner="{{Plain}}"/><Child Name="Behind" Owner="{{Behind}}"/><Child Name="Gone" Owner="{{Gone}}"/></Child></LogicalNodes></Root>"#,
        node("Sys", "Name", "Sys", &node("App", "ProcessName", "openguitest-sample", &node("Main", "WndClass", "HwndWrapper*", &(node("Plain", "WPFControlName", "b1500", "") + &level("Panel", "System.Windows.Controls.WrapPanel", "Behind") + &level("Lost", "System.Windows.Controls.Expander", "Gone"))))));
    let time = |name: &str| format!("x := Aliases.App.{name}.Exists; if not x then raise '{name}'; x := Aliases.App.{name}.Exists; aqPerformance.Start('t'); for i := 1 to 10 do x := Aliases.App.{name}.Exists; result := result + VarToStr(aqPerformance.Value('t') / 10) + ' ';");
    let mut rt = runtime(&[("U", &format!("function f; var i, x, w; begin Aliases.App.Plain.WaitProperty('Exists', true, 20000); result := ''; {} end;", ["Plain", "Behind", "Gone"].map(time).concat() + "w := Sys.Process('openguitest-sample').WaitWindow('HwndWrapper*', '*', 1, 1000); Options.Run.Timeout := 0; aqPerformance.Start('t'); for i := 1 to 10 do x := w.nosuch.Exists; result := result + VarToStr(aqPerformance.Value('t') / 10);"))]);
    rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap();
    rt.config.auto_wait = Duration::from_secs(5).into();
    let mut open = std::process::Command::new(&exe).arg("many").spawn().unwrap();
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    let _ = (open.kill(), open.wait());
    println!("plain, behind a panel, in one that is not there, and a name that is nothing, ms: {said:?}");
    assert!(said.is_ok());
}

/// One that is told by its place is another one when something comes before it, in a window that had already been read.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn a_place_is_that_of_now() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let node = |name: &str, all: &[(&str, &str)], inside: &str| format!(r#"<Child Name="{name}" Key="{{{name}}}"><Properties>{}</Properties>{inside}</Child>"#, all.iter().map(|(k, v)| format!(r#"<Property Name="{k}"><Value Value="{v}"/></Property>"#)).collect::<String>());
    for place in ["WPFControlOrdinalNo", "WPFControlIndex", "Index"] {
        let inside = node("First", &[("WPFControlName", "b0")], "") + &node("Third", &[("ClrFullClassName", "System.Windows.Controls.Button"), (place, "3")], "");
        let map = format!(r#"<Root><Nodes>{}</Nodes><LogicalNodes Name="Aliases"><Child Name="App" Owner="{{App}}"><Child Name="First" Owner="{{First}}"/><Child Name="Third" Owner="{{Third}}"/></Child></LogicalNodes></Root>"#,
            node("Sys", &[], &node("App", &[("ProcessName", "openguitest-sample")], &node("Main", &[("WndClass", "HwndWrapper*")], &inside))));
        let mut rt = runtime(&[("U", "function f; var a; begin a := Aliases.App; a.First.WaitProperty('Exists', true, 20000); result := a.Third.wText + a.Third.ObjectIdentifier; a.First.Click; result := result + ' ' + a.Third.ObjectIdentifier; end;")]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap();
        // The first time the program and what asks it for the types begin slowly.
        rt.config.auto_wait = Duration::from_secs(20).into();
        rt.log.start("P", "T");
        let mut open = std::process::Command::new(&exe).arg("many").spawn().unwrap();
        let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
        let _ = (open.kill(), open.wait());
        let log: Vec<String> = rt.log.results.borrow().iter().flat_map(|r| &r.entries).map(|e| format!("{:?} {} {}", e.level, e.text, e.detail)).collect();
        assert_eq!(said.map_err(|e| format!("{e:?}")).as_deref(), Ok("22 1"), "{place} {log:#?}");
    }
}

/// How long it takes to look at a whole window for something, by its name and by its type: what is not there is looked for everywhere.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/sample.ps1"]
fn looking_by_type_does_not_take_long() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    for (kind, own, named) in [("forms", "WinFormsObject('Sample*')", "WinFormsControlName"), ("wpf", "Window('*', 'Sample (WPF)')", "WPFControlName")] {
        let node = |name: &str, key: u8, what: &str, value: &str| format!(r#"<Child Name="{name}" Key="{{{key}}}"><Properties><Property Name="{what}"><Value Value="{value}"/></Property></Properties></Child>"#);
        let map = format!(r#"<Root><Nodes><Child Name="Sys" Key="{{0}}"><Child Name="App" Key="{{1}}"><Properties><Property Name="ProcessName"><Value Value="openguitest-sample"/></Property></Properties>{}{}</Child></Child></Nodes>
            <LogicalNodes Name="Aliases"><Child Name="App" Owner="{{1}}"><Child Name="ByName" Owner="{{2}}"/><Child Name="ByType" Owner="{{3}}"/></Child></LogicalNodes></Root>"#,
            node("ByName", 2, named, "lost"), node("ByType", 3, "ClrFullClassName", "Nothing.Lost"));
        let time = |what: &str| format!("aqPerformance.Start('t'); for i := 1 to 20 do begin {what} end; result := result + VarToStr(aqPerformance.Value('t') / 20) + ' ';");
        let all = [time("x := Aliases.App.ByName.Exists;"), time("x := Aliases.App.ByType.Exists;"), time("x := w.FindChild('ControlName', 'lost', 20).Exists;"), time("x := w.FindChild('ClrClassName', 'Lost', 20).Exists;"),
            time("x := w.FindChild('ClrFullClassName', 'Nothing.Lost', 20).Exists;")].concat();
        let mut rt = runtime(&[("U", &format!("function f; var w, i, x; begin w := Sys.Process('openguitest-sample').{own}; w.Exists; Options.Run.Timeout := 0; result := ''; {all} end;"))]);
        rt.project.map = openguitest_formats::names::NameMap::load(roxmltree::Document::parse(&map).unwrap().root_element()).unwrap();
        rt.config.auto_wait = Duration::from_secs(5).into();
        let mut open = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(2500));
        let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
        let _ = (open.kill(), open.wait());
        println!("{kind}, ms: {said:?}");
        assert!(said.is_ok());
    }
}

/// What the inspector says of each control is enough to find that very one through the map.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn controls_of_other_programs_are_found_by_their_map() {
    use openguitest_formats::{mapping, xml::Doc};
    use serde_json::{Value as Json, json};
    const EMPTY: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Root>\n\t<Nodes Name=\"NameMapping\">\n\t\t<Children>\n\t\t\t<Child Name=\"Sys\" Key=\"{S}\">\n\t\t\t</Child>\n\t\t</Children>\n\t</Nodes>\n\t<LogicalNodes Name=\"Aliases\" />\n</Root>\n";
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let file = std::env::temp_dir().join(format!("openguitest-seen-{}.tcNM", std::process::id()));
    for kind in ["forms", "wpf"] {
        let mut open = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        let mut seen = crate::uia::Seen::new(open.id()).unwrap();
        let tree = (0..50).find_map(|_| {
            std::thread::sleep(Duration::from_millis(200));
            seen.answer(&json!({"do": "tree"})).ok().filter(|t| t.as_array().is_some_and(|a| !a.is_empty()))
        }).unwrap();
        std::fs::write(&file, EMPTY).unwrap();
        let (mut doc, mut n) = (Doc::open(&file).unwrap(), 0);
        let mut all: Vec<(String, Vec<i64>)> = Vec::new();
        fn walk(list: &Json, above: &[mapping::Control], what: &mut dyn FnMut(&[mapping::Control], &Json)) {
            let of = |c: &Json| mapping::Control { class: c["map"]["class"].as_str().unwrap().into(), name: c["map"]["name"].as_str().unwrap().into() };
            for c in list.as_array().unwrap() {
                let chain = [above, &[of(c)]].concat();
                let alone = list.as_array().unwrap().iter().filter(|o| of(o) == of(c)).count() == 1;
                if alone && !of(c).name.is_empty() {
                    what(&chain, c);
                }
                if alone {
                    walk(&c["children"], &chain, what);
                }
            }
        }
        walk(&tree, &[], &mut |chain, c| {
            let done = mapping::add(&doc, "openguitest-sample", chain, || { n += 1; format!("{{{n}}}") }).unwrap();
            doc.apply(done.edits).unwrap();
            all.push((done.alias, ["x", "y", "width", "height"].iter().map(|k| c[k].as_i64().unwrap()).collect()));
        });
        // What the inspector offers for them are the names of TestComplete.
        let list = look(&tree, "Extras").unwrap();
        let said = seen.answer(&json!({"do": "members", "object": list["object"]})).unwrap();
        assert!(["ClickItem", "wItemCount", "Click"].iter().all(|n| said.as_array().unwrap().iter().any(|m| m["name"] == *n && m["kind"] == "testcomplete")));
        assert_eq!(seen.answer(&json!({"do": "get", "object": list["object"], "member": "wItemCount"})).unwrap()["value"], "3");
        let grid = look(&tree, if kind == "wpf" { "Lines_grid" } else { "DataGridView" }).unwrap();
        assert_eq!(seen.answer(&json!({"do": "rows", "object": grid["object"]})).unwrap(), json!({"columns": ["Item", "Price"], "rows": [["Car", "100"], ["Fuel", "40"]]}));
        let mut rt = runtime(&[]);
        rt.project.map = doc.read(|root, _| openguitest_formats::names::NameMap::load(root)).unwrap();
        let mut wrong = Vec::new();
        for (alias, place) in &all {
            let mut at: Rc<dyn crate::value::Object> = Rc::new(crate::app::AliasRoot);
            for part in alias.split('.').skip(1) {
                let Ok(Value::Obj(o)) = at.invoke(&rt, part, &[]) else { panic!("{alias}") };
                at = o;
            }
            let found: Vec<i64> = ["Left", "Top", "Width", "Height"].iter().map(|k| at.invoke(&rt, k, &[]).ok().and_then(|v| v.to_int().ok()).unwrap_or(-1)).collect();
            if found != *place {
                wrong.push(format!("{alias} {place:?} {found:?}"));
            }
        }
        println!("{kind}: {} controls, {} wrong\n{}", all.len(), wrong.len(), wrong.join("\n"));
        let _ = open.kill();
        let _ = open.wait();
        let _ = std::fs::remove_file(&file);
        assert!(wrong.is_empty() && all.len() > 25);
    }
}

/// What is done with the sample is told to the recorder as its hooks would, while the runner does it: without the real mouse.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn what_is_done_with_other_programs_is_recorded() {
    use crate::record::{Raw, Recorder};
    /// Closed whatever happens.
    struct Open(std::process::Child);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    use serde_json::json;
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    for kind in ["forms", "wpf"] {
        let open = Open(std::process::Command::new(&exe).arg(kind).spawn().unwrap());
        let rt = runtime(&[("U", "procedure f(name, what, value); var c; begin c := Sys.Process('openguitest-sample').UIAObject(name);
            if what = 'click' then c.Click; if what = 'choose' then c.ClickItem(value); if what = 'write' then c.SetText(value); end;")]);
        let mut seen = crate::uia::Seen::new(open.0.id()).unwrap();
        let (mut recorder, mut slowest) = (Recorder::default(), Duration::ZERO);
        let act = |name: &str, what: &str, value: &str| {
            let r = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::str(name), Value::str(what), Value::str(value)]);
            assert!(r.is_ok(), "{kind} {name}: {:?}", r.err());
            std::thread::sleep(Duration::from_millis(250));
        };
        // Where, and what the runner does meanwhile.
        let steps: Vec<(&str, &str, &str, &str)> = vec![
            ("Customer", "Customer", "click", ""), ("", "Customer", "write", "Ana"), ("VIP", "VIP", "click", ""), ("City", "City", "choose", "Madrid"), ("Chains", "Extras", "choose", "Chains"),
            ("Card", "Card", "click", ""), ("Notes", "tabs", "choose", "Notes"), ("File", "File", "click", ""), ("New", "New", "click", ""), ("Save", "Save", "click", ""),
        ];
        let done = crate::inspect::real(|| {
            for (at, name, what, value) in steps {
                let tree = (0..40).find_map(|_| {
                    let t = seen.answer(&json!({"do": "tree"})).ok().filter(|t| at.is_empty() || look(t, at).is_some());
                    if t.is_none() { std::thread::sleep(Duration::from_millis(150)); }
                    t
                }).unwrap_or_else(|| panic!("{kind}: {at}"));
                let known = || std::sync::mpsc::sync_channel(1).0;
                if at.is_empty() {
                    recorder.note(&mut seen, Raw::Key { code: 0x41, scan: 0, known: known() });
                    act(name, what, value);
                    continue;
                }
                let c = look(&tree, at).unwrap();
                let n = |k: &str| c[k].as_i64().unwrap() as i32;
                let (x, y) = (n("x") + n("width").min(60) / 2, n("y") + n("height") / 2);
                let begun = std::time::Instant::now();
                recorder.note(&mut seen, Raw::Down { x, y, right: false, known: known() });
                slowest = slowest.max(begun.elapsed());
                if !name.is_empty() { act(name, what, value); }
                recorder.note(&mut seen, Raw::Up { x, y });
            }
            recorder.end(&mut seen);
            recorder.take(&mut seen)
        });
        drop(open);
        let said: Vec<String> = done["steps"].as_array().unwrap().iter().map(|s| {
            let args: Vec<String> = s["args"].as_array().unwrap().iter().filter(|a| !a[0].as_str().unwrap().starts_with("Client")).map(|a| a[1].to_string().replace('"', "")).collect();
            format!("{} {} {}", s["at"]["chain"].as_array().unwrap().last().unwrap()["name"].as_str().unwrap(), s["step"].as_str().unwrap(), args.join(",")).trim().to_string()
        }).collect();
        println!("{kind}: {said:?} {}, {} ms", done["missed"], slowest.as_millis());
        assert_eq!(said, ["Customer click", "Customer write Ana", "VIP check-box 1", "City choose Madrid", "Extras choose Chains", "Card button", if kind == "wpf" { "Tabs tab Notes" } else { "tabs tab Notes" },
            if kind == "wpf" { "main-menu File|New" } else { "Sample (Forms) main-menu File|New" }, "Save button"], "{kind}");
    }
}

/// A control of a program of Java as the inspector would keep it, with what is inside, compared at once with what the tests see: it is the same.
fn kept_as_it_is(rt: &Runtime, eyes: &mut crate::app::fx_look::Look, object: &serde_json::Value, code: &str) -> openguitest_formats::objects::Kept {
    use crate::inspect::Program;
    use openguitest_formats::xml::{Doc, Edit};
    let said = eyes.answer(&serde_json::json!({"do": "store", "object": object, "inside": true})).unwrap();
    let mut d = Doc::create(std::path::Path::new("x.tcObject"));
    d.apply(vec![Edit { range: 0..0, text: said["file"].as_str().unwrap().into() }]).unwrap();
    let kept = openguitest_formats::objects::read(&d).unwrap();
    let found = rt.call(&parse_unit("W", &format!("function w; begin result := {code}; end;")).unwrap().routines[0], vec![]).unwrap();
    let Value::Obj(o) = found else { panic!("{code}") };
    let live = crate::objects::Control::new(rt, crate::app::arrived(rt, &o).unwrap());
    assert_eq!(crate::objects::differences(&kept.chosen().unwrap(), &live).unwrap(), []);
    kept
}

/// The sample with JavaFX as the inspector shows it, and what is done with it told to the recorder, without the real mouse. What is recorded enters in a map, and the map finds it.
#[test]
#[ignore = "opens a window for a moment; first, runner/sample/fx.ps1"]
fn a_program_with_javafx_is_inspected_and_recorded() {
    use crate::inspect::Program;
    use crate::record::{Raw, Recorder};
    use openguitest_formats::{mapping, xml::{Doc, Edit}};
    use serde_json::{Value as Json, json};
    struct Open(std::process::Child);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    fn part<'a>(list: &'a Json, name: &str) -> Option<&'a Json> {
        list.as_array()?.iter().find_map(|c| if c["name"] == name || c["text"] == name { Some(c) } else { part(&c["children"], name) })
    }
    let find = |name: &str| std::env::current_exe().unwrap().ancestors().map(|f| f.join(name)).find(|f| f.is_file()).expect("fx.ps1");
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    let java = std::fs::read_to_string(find("openguitest-fx.java")).unwrap();
    let open = Open(std::process::Command::new(java).args(std::fs::read_to_string(find("openguitest-fx.args")).unwrap().lines()).arg("top").stderr(std::process::Stdio::null()).spawn().unwrap());
    let mut rt = runtime(&[("U", "procedure f(name, what, value); var c; begin c := Sys.Process('javaw').JavaFXObject('Stage', '*').JavaFXObject('Scene', '').JavaFXObject(name);
        if what = 'click' then c.Click; if what = 'double' then c.DblClick; if what = 'menu' then c.ClickR; if what = 'pick' then c.JavaFXPopupMenu.Click(value); if what = 'bar' then c.JavaFXMenu.Click(value); if what = 'unfold' then c.Child(1).ClickButton; if what = 'choose' then c.ClickItem(value); if what = 'tab' then c.ClickTab(value); if what = 'write' then c.SetText(value); end;")]);
    for _ in patience() {
        if crate::java::seen_inside(open.0.id()) { break; }
        std::thread::sleep(Duration::from_millis(100));
    }
    *rt.agent.borrow_mut() = Some(crate::agent::Agent::attach(open.0.id()).unwrap());
    let act = |name: &str, what: &str, value: &str| {
        let r = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::str(name), Value::str(what), Value::str(value)]);
        assert!(r.is_ok(), "{name}: {:?}", r.err());
    };
    let done = crate::inspect::real(|| {
        let mut eyes = crate::app::fx_look::Look::new(&rt);
        let mut recorder = Recorder::default();
        let tree = (0..50).find_map(|_| {
            std::thread::sleep(Duration::from_millis(100));
            eyes.answer(&json!({"do": "tree", "hidden": false})).ok().filter(|t| part(t, "save").is_some())
        }).expect("no window");
        // What is hidden is not there unless it is asked for, and what is inside a scene hangs from it.
        assert!(part(&tree, "hidden").is_none() && part(&eyes.answer(&json!({"do": "tree", "hidden": true})).unwrap(), "hidden").is_some());
        assert_eq!((&tree[0]["class"], &tree[0]["children"][0]["class"]), (&json!("Stage"), &json!("Scene")));
        let save = part(&tree, "save").unwrap()["object"].clone();
        let k = kept_as_it_is(&rt, &mut eyes, &part(&tree, "customer").unwrap()["object"], "Sys.Process('javaw').JavaFXObject('Stage', '*').JavaFXObject('Scene', '').JavaFXObject('customer')");
        assert_eq!((k.name.as_str(), k.kind.as_str(), k.properties.iter().filter(|p| p.category == "Extended").map(|p| (p.name.as_str(), p.value.as_str())).collect::<Vec<_>>()), ("JavaFXObject(\"customer\")", "3", vec![("wSelection", ""), ("wText", "Ana")]));
        let members = eyes.answer(&json!({"do": "members", "object": save})).unwrap();
        let member = |n: &str| members.as_array().unwrap().iter().find(|m| m["name"] == n).unwrap_or_else(|| panic!("{n}")).clone();
        assert_eq!((member("text")["value"].clone(), member("text")["writable"].clone(), member("JavaFXObjectName")["value"].clone(), member("fire")["kind"].clone()), (json!("Save"), json!(true), json!("save"), json!("method")));
        assert_eq!(eyes.answer(&json!({"do": "get", "object": save, "member": "scene.root.visible"})).unwrap()["value"], "True");
        assert!(eyes.answer(&json!({"do": "get", "object": save, "member": "fire"})).is_err());
        assert!(eyes.answer(&json!({"do": "picture", "object": save})).unwrap()["png"].as_str().is_some_and(|p| p.starts_with("89504e47")));
        // Where, and what the runner does meanwhile.
        for (at, name, what, value) in [("customer", "customer", "click", ""), ("", "customer", "write", "Eva"), ("agree", "agree", "click", ""), ("city", "city", "choose", "Madrid"), ("Blue", "colours", "choose", "Blue"), ("Second", "tabs", "tab", "Second"),
            ("big", "big", "click", ""), ("Add", "", "", ""), ("twice", "", "", ""), ("twice", "twice", "double", ""), ("said", "said", "menu", ""), ("Copy it", "said", "pick", "Copy it"), ("_File", "bar", "unfold", ""), ("_New", "bar", "bar", "_File|_New"), ("save", "save", "click", "")] {
            let known = || std::sync::mpsc::sync_channel(1).0;
            if at.is_empty() {
                recorder.note(&mut eyes, Raw::Key { code: 0x41, scan: 0, known: known() });
                act(name, what, value);
                continue;
            }
            let tree = eyes.answer(&json!({"do": "tree"})).unwrap();
            let c = part(&tree, at).unwrap_or_else(|| panic!("{at}"));
            let n = |k: &str| c[k].as_i64().unwrap() as i32;
            let (x, y) = (n("x") + n("width") / 2, n("y") + n("height") / 2);
            recorder.note(&mut eyes, Raw::Down { x, y, right: false, known: known() });
            if !name.is_empty() { act(name, what, value); }
            recorder.note(&mut eyes, Raw::Up { x, y });
        }
        let tree = eyes.answer(&json!({"do": "tree"})).unwrap();
        let c = part(&tree, "status").unwrap();
        let n = |k: &str| c[k].as_i64().unwrap() as i32;
        recorder.note(&mut eyes, Raw::Check { x: n("x") + 3, y: n("y") + 3 });
        recorder.end(&mut eyes);
        recorder.take(&mut eyes)
    });
    let mut map = Doc::create(std::path::Path::new("m.tcNM"));
    map.apply(vec![Edit { range: 0..0, text: include_str!("../../formats/tests/fixture/Map.tcNM").into() }]).unwrap();
    let mut n = 0;
    let said: Vec<String> = done["steps"].as_array().unwrap().iter().map(|s| {
        let chain: Vec<mapping::Control> = s["at"]["chain"].as_array().unwrap().iter().map(|c| mapping::Control { class: c["class"].as_str().unwrap().into(), name: c["name"].as_str().unwrap().into() }).collect();
        let mapped = mapping::add(&map, "javaw", &chain, || { n += 1; format!("{{FX{n}}}") }).unwrap();
        map.apply(mapped.edits).unwrap();
        let args: Vec<String> = s["args"].as_array().unwrap().iter().filter(|a| !a[0].as_str().unwrap().starts_with("Client")).map(|a| a[1].to_string().replace('"', "")).collect();
        format!("{} {} {}", mapped.alias.rsplit('.').next().unwrap(), s["step"].as_str().unwrap(), args.join(",")).trim().to_string()
    }).collect();
    assert_eq!(said, ["customer click", "customer write Eva", "agree check-box 1", "city choose Madrid", "colours choose Blue", "tabs tab Second", "big button", "buttonAdd button", "twice double-click", "said click", "said main-menu Copy it", "bar main-menu _File|_New", "save button", "status check-property JavaFXObjectText,Saved: Eva/"], "{}", done["missed"]);
    // And back: the runner finds all of them by that map.
    rt.project.map = map.read(|root, _| openguitest_formats::names::NameMap::load(root)).unwrap();
    rt.project.units.insert("v".into(), Rc::new(parse_unit("v", "function f; var s; begin s := Aliases.javaw.stageSampleJavaFX.scene; result := s.customer.wText + VarToStr(s.buttonAdd.JavaFXObjectIndex) + s.city.wText + s.big.JavaFXObjectText; end;").unwrap()));
    assert_eq!(rt.call(&rt.find_routine(Some("v"), "f").unwrap(), vec![]).unwrap().text(), "Eva1MadridBig");
}

#[test]
#[ignore = "opens windows for a moment; first, runner/sample/swing.ps1"]
fn a_program_with_swing_is_inspected_and_recorded() {
    use crate::inspect::Program;
    use crate::record::{Raw, Recorder};
    use openguitest_formats::{mapping, xml::{Doc, Edit}};
    use serde_json::{Value as Json, json};
    struct Open(std::process::Child);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    fn part<'a>(list: &'a Json, name: &str) -> Option<&'a Json> {
        list.as_array()?.iter().find_map(|c| if c["name"] == name || c["text"] == name && name.starts_with(char::is_uppercase) && c["class"] != "JFrame" { Some(c) } else { part(&c["children"], name) })
    }
    let find = |name: &str| std::env::current_exe().unwrap().ancestors().map(|f| f.join(name)).find(|f| f.is_file()).expect("swing.ps1");
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    let java = std::fs::read_to_string(find("openguitest-swing.java")).unwrap();
    let open = Open(std::process::Command::new(java).args(std::fs::read_to_string(find("openguitest-swing.args")).unwrap().lines()).stderr(std::process::Stdio::null()).spawn().unwrap());
    let mut rt = runtime(&[("U", "procedure f(name, what, value); var c; begin c := Sys.Process('javaw').FindChild('AWTComponentName', name, 20);
        if what = 'click' then c.Click; if what = 'menu' then c.ClickR; if what = 'pick' then c.SwingPopupMenu.Click(value); if what = 'bar' then c.SwingMenu.Click(value); if what = 'unfold' then c.Child(1).doClick; if what = 'choose' then c.ClickItem(value); if what = 'tab' then c.ClickTab(value); if what = 'write' then c.SetText(value);
        if what = 'behind' then begin c.setFocusableWindowState(False); c.setVisible(False); c.setVisible(True); end; end;")]);
    for _ in patience() {
        if crate::java::seen_inside(open.0.id()) { break; }
        std::thread::sleep(Duration::from_millis(100));
    }
    *rt.agent.borrow_mut() = Some(crate::agent::Agent::attach(open.0.id()).unwrap());
    let act = |name: &str, what: &str, value: &str| {
        let r = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::str(name), Value::str(what), Value::str(value)]);
        assert!(r.is_ok(), "{name}: {:?}", r.err());
    };
    let done = crate::inspect::real(|| {
        let mut eyes = crate::app::fx_look::Look::new(&rt);
        let mut recorder = Recorder::default();
        let tree = (0..50).find_map(|_| {
            std::thread::sleep(Duration::from_millis(100));
            eyes.answer(&json!({"do": "tree", "hidden": false})).ok().filter(|t| part(t, "save").is_some() && part(t, "who").is_some())
        }).expect("no window");
        // The keyboard would be of the last window that was opened.
        act("AwtFrame", "behind", "");
        // The pages that are not seen are not there unless they are asked for.
        assert!(part(&tree, "fleet").is_none() && part(&eyes.answer(&json!({"do": "tree", "hidden": true})).unwrap(), "fleet").is_some());
        let save = part(&tree, "save").unwrap()["object"].clone();
        let k = kept_as_it_is(&rt, &mut eyes, &part(&tree, "customer").unwrap()["object"], "Sys.Process('javaw').FindChild('AWTComponentName', 'customer', 20)");
        assert_eq!((k.name.as_str(), k.kind.as_str(), k.properties.iter().filter(|p| p.category == "Extended").map(|p| (p.name.as_str(), p.value.as_str())).collect::<Vec<_>>()), ("SwingObject(\"customer\")", "3", vec![("wSelection", ""), ("wText", "Ana")]));
        let members = eyes.answer(&json!({"do": "members", "object": save})).unwrap();
        let member = |n: &str| members.as_array().unwrap().iter().find(|m| m["name"] == n).unwrap_or_else(|| panic!("{n}")).clone();
        assert_eq!((member("text")["value"].clone(), member("text")["writable"].clone(), member("AWTComponentName")["value"].clone(), member("doClick")["kind"].clone()), (json!("Save"), json!(true), json!("save"), json!("method")));
        assert!(eyes.answer(&json!({"do": "get", "object": save, "member": "doClick"})).is_err());
        assert!(eyes.answer(&json!({"do": "picture", "object": save})).unwrap()["png"].as_str().is_some_and(|p| p.starts_with("89504e47")));
        // Where, and what the runner does meanwhile.
        for (at, name, what, value) in [("customer", "customer", "click", ""), ("", "customer", "write", "Eva"), ("vip", "vip", "click", ""), ("city", "city", "choose", "Madrid"), ("extras", "extras", "choose", "Baby seat"), ("tabs", "tabs", "tab", "Fleet"),
            ("card", "card", "click", ""), ("own", "own", "click", ""), ("Add", "", "", ""), ("status", "status", "menu", ""), ("Copy it", "status", "pick", "Copy it"), ("Edit", "bar", "", ""), ("save", "save", "click", ""), ("agree", "agree", "click", ""), ("send", "send", "click", "")] {
            let known = || std::sync::mpsc::sync_channel(1).0;
            if at.is_empty() {
                recorder.note(&mut eyes, Raw::Key { code: 0x41, scan: 0, known: known() });
                act(name, what, value);
                continue;
            }
            let tree = eyes.answer(&json!({"do": "tree"})).unwrap();
            let c = part(&tree, at).unwrap_or_else(|| panic!("{at}"));
            let n = |k: &str| c[k].as_i64().unwrap() as i32;
            // The titles of the tabs are above, and the items of a list, from the top.
            let (x, y) = if what == "tab" { (n("x") + n("width") - 9, n("y") + 9) } else { (n("x") + n("width") / 2, n("y") + n("height") / 2) };
            recorder.note(&mut eyes, Raw::Down { x, y, right: what == "menu", known: known() });
            if !what.is_empty() { act(name, what, value); }
            recorder.note(&mut eyes, Raw::Up { x, y });
        }
        let tree = eyes.answer(&json!({"do": "tree"})).unwrap();
        let c = part(&tree, "status").unwrap();
        let n = |k: &str| c[k].as_i64().unwrap() as i32;
        recorder.note(&mut eyes, Raw::Check { x: n("x") + 3, y: n("y") + 3 });
        recorder.end(&mut eyes);
        recorder.take(&mut eyes)
    });
    let mut map = Doc::create(std::path::Path::new("m.tcNM"));
    map.apply(vec![Edit { range: 0..0, text: include_str!("../../formats/tests/fixture/Map.tcNM").into() }]).unwrap();
    let mut n = 0;
    let said: Vec<String> = done["steps"].as_array().unwrap().iter().map(|s| {
        let chain: Vec<mapping::Control> = s["at"]["chain"].as_array().unwrap().iter().map(|c| mapping::Control { class: c["class"].as_str().unwrap().into(), name: c["name"].as_str().unwrap().into() }).collect();
        let mapped = mapping::add(&map, "javaw", &chain, || { n += 1; format!("{{SW{n}}}") }).unwrap();
        map.apply(mapped.edits).unwrap();
        let args: Vec<String> = s["args"].as_array().unwrap().iter().filter(|a| !a[0].as_str().unwrap().starts_with("Client")).map(|a| a[1].to_string().replace('"', "")).collect();
        format!("{} {} {}", mapped.alias.trim_start_matches("Aliases.javaw.").trim_start_matches("MainFrame.RootPane.null_layeredPane.all."), s["step"].as_str().unwrap(), args.join(",")).trim().to_string()
    }).collect();
    assert_eq!(said, ["customer click", "customer write Eva", "vip check-box 1", "city choose Madrid", "ScrollPane.Viewport.extras choose Baby seat", "tabs tab Fleet", "card button", "own click", "Button button", "status right-click", "status main-menu Copy it", "save button", "AwtFrame.agree check-box 1", "AwtFrame.send button", "status check-property AWTComponentAccessibleName,Saved: Eva, Madrid, true, card, Baby seat"], "{}", done["missed"]);
    // And back: the runner finds all of them by that map.
    rt.project.map = map.read(|root, _| openguitest_formats::names::NameMap::load(root)).unwrap();
    rt.project.units.insert("v".into(), Rc::new(parse_unit("v", "function f; var s; begin s := Aliases.javaw.MainFrame.RootPane.null_layeredPane.all; result := s.customer.wText + s.city.wText + VarToStr(s.Button.AWTComponentIndex); end;").unwrap()));
    assert_eq!(rt.call(&rt.find_routine(Some("v"), "f").unwrap(), vec![]).unwrap().text(), "EvaMadrid2");
}

#[test]
#[ignore = "opens windows for a moment; first, runner/sample/swt.ps1"]
fn a_program_with_swt_is_inspected_and_recorded() {
    use crate::inspect::Program;
    use crate::record::{Raw, Recorder};
    use openguitest_formats::{mapping, xml::{Doc, Edit}};
    use serde_json::{Value as Json, json};
    struct Open(std::process::Child);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    /// By its class and its text: `Button:Save`, `List:`.
    fn part<'a>(list: &'a Json, name: &str) -> Option<&'a Json> {
        list.as_array()?.iter().find_map(|c| if format!("{}:{}", c["class"].as_str()?, c["text"].as_str()?) == name { Some(c) } else { part(&c["children"], name) })
    }
    let _alone = SAMPLE_FX.lock().unwrap_or_else(|e| e.into_inner());
    let open = Open(java_sample("swt").spawn().unwrap());
    let mut rt = runtime(&[("U", "procedure f(name, what, value); var c, n; begin n := Pos(':', name); if name = 'Costs' then for n := 0 to 9 do begin c := Sys.Process('javaw').SWTObject('Shell', 'Sample (SWT)').SWTObject('TabFolder', '').Child(n); if (c.JavaClassName = 'Tree') and c.Visible then break; end else if name = 'List:' then c := Sys.Process('javaw').SWTObject('Shell', 'Sample (SWT)').SWTObject('List', '') else if name = 'Text:' then c := Sys.Process('javaw').SWTObject('Shell', 'Sample (SWT)').SWTObject('Text', '', 1) else if n = Length(name) then c := Sys.Process('javaw').FindChild('JavaClassName', Copy(name, 1, n - 1), 20) else c := Sys.Process('javaw').FindChild('WndCaption', Copy(name, n + 1, 99), 20);
        if what = 'click' then c.Click; if what = 'menu' then c.ClickR; if what = 'pick' then c.PopupMenu.Click(value); if what = 'choose' then c.ClickItem(value); if what = 'tab' then c.ClickTab(value); if what = 'write' then c.SetText(value); if what = 'row' then c.ClickItem(value); end;")]);
    for _ in patience() {
        if crate::java::seen_inside(open.0.id()) { break; }
        std::thread::sleep(Duration::from_millis(100));
    }
    *rt.agent.borrow_mut() = Some(crate::agent::Agent::attach(open.0.id()).unwrap());
    let act = |name: &str, what: &str, value: &str| {
        let r = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::str(name), Value::str(what), Value::str(value)]);
        assert!(r.is_ok(), "{name}: {:?}", r.err());
    };
    let done = crate::inspect::real(|| {
        let mut eyes = crate::app::fx_look::Look::new(&rt);
        let mut recorder = Recorder::default();
        let tree = patience().find_map(|_| {
            std::thread::sleep(Duration::from_millis(100));
            eyes.answer(&json!({"do": "tree", "hidden": false})).ok().filter(|t| part(t, "Label:Ready").is_some())
        }).expect("no window");
        // The pages that are not seen are not there unless they are asked for.
        assert!(part(&tree, "Tree:").is_none() && part(&tree, "Table:").is_some() && part(&eyes.answer(&json!({"do": "tree", "hidden": true})).unwrap(), "Tree:").is_some());
        let save = part(&tree, "Button:Save").unwrap()["object"].clone();
        // The whole window.
        assert!(kept_as_it_is(&rt, &mut eyes, &tree[0]["object"], "Sys.Process('javaw').SWTObject('Shell', 'Sample (SWT)')").count() > 10);
        let members = eyes.answer(&json!({"do": "members", "object": save})).unwrap();
        let member = |n: &str| members.as_array().unwrap().iter().find(|m| m["name"] == n).unwrap_or_else(|| panic!("{n}")).clone();
        assert_eq!((member("text")["value"].clone(), member("text")["writable"].clone(), member("JavaClassName")["value"].clone(), member("setFocus")["kind"].clone()), (json!("Save"), json!(true), json!("Button"), json!("method")));
        assert!(eyes.answer(&json!({"do": "get", "object": save, "member": "setFocus"})).is_err());
        assert!(eyes.answer(&json!({"do": "picture", "object": save})).unwrap()["png"].as_str().is_some_and(|p| p.starts_with("89504e47")));
        // Where, and what the runner does meanwhile.
        for (at, name, what, value) in [("Text:", "Text:", "click", ""), ("", "Text:", "write", "Eva"), ("Button:VIP", "Button:VIP", "click", ""), ("Combo:", "Combo:", "choose", "Madrid"), ("List:", "List:", "choose", "Baby seat"),
            ("Table:", "Table:", "row", "Fuel"), ("TabFolder:", "TabFolder:", "tab", "Costs"), ("Tree:", "Costs", "row", "|Year|Taxes"), ("Button:Card", "Button:Card", "click", ""), ("Button:Add", "", "", ""), ("Button:Save", "Button:Save", "click", "")] {
            let known = || std::sync::mpsc::sync_channel(1).0;
            if at.is_empty() {
                recorder.note(&mut eyes, Raw::Key { code: 0x41, scan: 0, known: known() });
                act(name, what, value);
                continue;
            }
            let tree = eyes.answer(&json!({"do": "tree"})).unwrap();
            let c = part(&tree, at).unwrap_or_else(|| panic!("{at}"));
            let n = |k: &str| c[k].as_i64().unwrap() as i32;
            let (x, y) = if what == "tab" { (n("x") + n("width") - 9, n("y") + 9) } else { (n("x") + n("width") / 2, n("y") + n("height") / 2) };
            recorder.note(&mut eyes, Raw::Down { x, y, right: what == "menu", known: known() });
            if !what.is_empty() { act(name, what, value); }
            recorder.note(&mut eyes, Raw::Up { x, y });
        }
        let tree = eyes.answer(&json!({"do": "tree"})).unwrap();
        let c = tree.as_array().unwrap()[0]["children"].as_array().unwrap().iter().find(|c| c["text"].as_str().unwrap().starts_with("Saved")).unwrap();
        let n = |k: &str| c[k].as_i64().unwrap() as i32;
        let (x, y) = (n("x") + 3, n("y") + 3);
        recorder.note(&mut eyes, Raw::Check { x, y });
        for at in ["Button:Card", "Label:two\r\nlines"] {
            let c = part(&tree, at).unwrap_or_else(|| panic!("{at}"));
            recorder.note(&mut eyes, Raw::Check { x: c["x"].as_i64().unwrap() as i32 + 3, y: c["y"].as_i64().unwrap() as i32 + 3 });
        }
        // Its menus are of Windows. That of the bar is known without unfolding it, and here only one with others inside is pressed; that of a control is on the screen.
        let sender = || std::sync::mpsc::sync_channel(1).0;
        recorder.note(&mut eyes, Raw::Down { x, y, right: true, known: sender() });
        let status = format!("Label:{}", c["text"].as_str().unwrap());
        act(&status, "menu", "");
        recorder.note(&mut eyes, Raw::Up { x, y });
        let (x, y) = patience().find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            crate::app::menu_on_screen(open.0.id())
        }).expect("no menu");
        recorder.note(&mut eyes, Raw::Down { x, y, right: false, known: sender() });
        act(&status, "pick", "Copy it");
        recorder.end(&mut eyes);
        recorder.take(&mut eyes)
    });
    let mut map = Doc::create(std::path::Path::new("m.tcNM"));
    map.apply(vec![Edit { range: 0..0, text: include_str!("../../formats/tests/fixture/Map.tcNM").into() }]).unwrap();
    let mut n = 0;
    let said: Vec<String> = done["steps"].as_array().unwrap().iter().map(|s| {
        let chain: Vec<mapping::Control> = s["at"]["chain"].as_array().unwrap().iter().map(|c| mapping::Control { class: c["class"].as_str().unwrap().into(), name: c["name"].as_str().unwrap().into() }).collect();
        let mapped = mapping::add(&map, "javaw", &chain, || { n += 1; format!("{{SW{n}}}") }).unwrap();
        map.apply(mapped.edits).unwrap();
        let args: Vec<String> = s["args"].as_array().unwrap().iter().filter(|a| !a[0].as_str().unwrap().starts_with("Client")).map(|a| a[1].to_string().replace('"', "")).collect();
        format!("{} {} {}", mapped.alias.trim_start_matches("Aliases.javaw."), s["step"].as_str().unwrap(), args.join(",")).trim().to_string()
    }).collect();
    assert_eq!(said, ["Shell.Text click", "Shell.Text write Eva", "Shell.Button check-box 1", "Shell.Combo choose Madrid", "Shell.List choose Baby seat", "Shell.TabFolder.Table choose Fuel", "Shell.TabFolder tab Costs", "Shell.TabFolder.Tree choose |Year|Taxes",
        "Shell.Group.Button button", "Shell.Button2 button", "Shell.Button3 button", "Shell.Label check-property WndCaption,Saved: Eva, Madrid, true, card, Baby seat", "Shell.Group.Button check-property wChecked,true", "Shell.Label2 check-property WndCaption,two\\r\\nlines", "Shell.Label right-click", "Shell menu Copy it"], "{}", done["missed"]);
    // And back: the runner finds all of them by that map.
    rt.project.map = map.read(|root, _| openguitest_formats::names::NameMap::load(root)).unwrap();
    rt.project.units.insert("v".into(), Rc::new(parse_unit("v", "function f; var s; begin s := Aliases.javaw.Shell; result := s.Text.wText + s.Combo.wText + s.Button2.WndCaption + VarToStr(s.Button2.Index) + s.TabFolder.Table.JavaClassName + s.TabFolder.Tree.wText; end;").unwrap()));
    assert_eq!(rt.call(&rt.find_routine(Some("v"), "f").unwrap(), vec![]).unwrap().text(), "EvaMadridAdd5TableTaxes");
}

/// The order, the folders and the numbers are those that TestComplete gives to the same script (`private/tests/ask_log.py`).
#[test]
fn messages_have_looks_folders_and_counts() {
    use crate::report::Look;
    let rt = runtime(&[("U", "function f; var a, one, two, three; begin
        a := Log.CreateNewAttributes; result := VarToStr(a.Bold) + VarToStr(a.BackColor);
        a.Bold := True; a.StrikeOut := True; a.BackColor := clYellow; a.FontColor := clRed; Log.Message('all', '', pmHighest, a); Log.Warning('plain', 'more');
        one := Log.CreateFolder('one', 'of one', pmHigher, a); two := Log.CreateFolder('two'); Log.Message('after');
        Log.PushLogFolder(one); Log.Message('in one'); Log.Warning('careful'); three := Log.AppendFolder('three'); Log.Message('in three'); Log.Message('in two', '', pmNormal, nil, nil, two);
        Log.PopLogFolder; Log.Message('in one again'); Log.PopLogFolder; Log.PopLogFolder; Log.Message('out'); Log.Message('nowhere', '', pmNormal, nil, nil, 9999);
        result := result + ' ' + VarToStr(one) + ' ' + VarToStr(two) + ' ' + VarToStr(three) + ' ' + VarToStr(Log.MsgCount) + ' ' + VarToStr(Log.WrnCount) + ' ' + VarToStr(Log.FolderMsgCount(one)) + ' ' + VarToStr(Log.FolderWrnCount(one)) + ' ' + VarToStr(Log.FolderMsgCount(9999)) + ' ' + VarToStr(Log.FolderCount);
        Log.LockEvents(2); Log.Event('1'); Log.Event('2'); Log.Event('3'); Log.Message('between'); Log.Warning('lets them out'); Log.Event('4'); Log.UnlockEvents; Log.Event('free'); end;")]);
    rt.log.start("p", "t");
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    assert_eq!(said.unwrap(), "false-16777211 2 3 7 8 2 3 1 0 3");
    let all = rt.log.results.borrow();
    let seen: Vec<String> = all[0].entries.iter().map(|e| format!("{}{}", ".".repeat(e.depth), e.text)).collect();
    assert_eq!(seen, ["all", "plain", "one", ".in one", ".careful", ".three", "..in three", ".in one again", "two", ".in two", "after", "out", "nowhere", "between", "2", "3", "lets them out", "free"]);
    let look = Look { priority: 500, back: Some(0xffff), font: Some(0xff), style: 9, case: false };
    assert_eq!((all[0].entries[0].look, all[0].entries[1].look, all[0].entries[2].look), (look, Look::default(), Look { priority: 400, ..look }));
    let page = crate::page::html(&all, &[], "s", "");
    assert!(page.contains("<span style=\"background:#ffff00;color:#ff0000;font-weight:bold;text-decoration:line-through\">all</span><span class=\"p\" title=\"Priority: Highest\">▲▲</span>"), "{page}");
}

/// The step leaves its attributes, and the one that comes next takes them.
#[test]
fn the_steps_of_the_log_have_attributes() {
    use crate::project::{Arg, KeywordTest, Kind, Named, Op};
    let op = |kind| Op { kind, wait: None, children: vec![] };
    let say = |level: u8, all: Vec<Arg>| op(Kind::Message(level.into(), all.into_iter().zip(["MessageText", "AdditionalInformation", "Priority", "Attrib", "Picture", "FolderId"]).map(|(arg, n)| Named { name: n.into(), arg }).collect()));
    let v = |v: Value| Arg::Value(v);
    let ops = vec![
        op(Kind::LogAttributes(vec![("Bold".into(), Value::Bool(true)), ("Italic".into(), Value::Bool(false)), ("FontColor".into(), Value::Int(255))])),
        say(1, vec![v(Value::str("red")), v(Value::str("more")), v(Value::Int(400)), Arg::LastResult, v(Value::Int(0)), v(Value::Int(-1))]),
        say(0, vec![v(Value::str("plain")), v(Value::str("")), v(Value::Int(300)), v(Value::Empty), v(Value::Empty), v(Value::Int(-1))]),
    ];
    let mut rt = runtime(&[]);
    rt.project.keywords.insert("t".into(), Rc::new(KeywordTest { name: "t".into(), tags: vec![], params: vec![], variables: vec![], ops }));
    rt.log.start("p", "t");
    crate::keyword::run(&rt, "t", vec![]).unwrap();
    let all = rt.log.results.borrow();
    let seen: Vec<_> = all[0].entries.iter().map(|e| (e.level, e.text.as_str(), e.look.priority, e.look.font, e.look.style)).collect();
    assert_eq!(seen, [(crate::report::Level::Error, "red", 400, Some(255), 1), (crate::report::Level::Message, "plain", 300, None, 0)]);
}

/// What a script asks of the plan while it runs.
#[test]
fn the_plan_is_asked_for() {
    use crate::project::{Arg, TestItem};
    let mut rt = runtime(&[("U", "function f; var t; begin t := Project.TestItems; result := VarToStr(t.ItemCount) + ' ' + t.Current.Name + ' ' + VarToStr(t.Current.Iteration) + ' ' + t.Current.Parent.Name + ' ' + \
        VarToStr(t.TestItem(0).Iteration) + VarToStr(t.TestItem(1).Iteration) + ' ' + VarToStr(t.TestItem(0).TestItem(0).StopOnError) + ' ' + t.Current.ElementToBeRun.ParamName(0) + '=' + VarToStr(t.Current.ElementToBeRun.ParamValue(0)); end; \
        procedure none; begin Project.TestItems.TestItem(9); end; procedure h; begin Runner.Halt('enough'); end;")]);
    let item = |name: &str, children: Vec<TestItem>| TestItem {
        name: name.into(), enabled: true, group: !children.is_empty(), count: 3, case: true, timeout: 0, on_error: None, on_exception: 2, description: String::new(), moniker: if children.is_empty() { "x".into() } else { String::new() },
        params: vec![("P".into(), Arg::Value(Value::Int(7)))], children,
    };
    rt.project.items = vec![item("Group", vec![item("A", vec![])]), item("B", vec![])];
    let path = crate::plan::place(&rt.project.items, &rt.project.items[0].children[0]).unwrap();
    assert_eq!(path, [0, 0]);
    rt.now = Some(crate::plan::Now { times: vec![1, 2], path }).into();
    rt.log.start("p", "t");
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]);
    assert_eq!(call("f").unwrap().text(), "2 A 2 Group 10 3 P=7");
    assert!(matches!(call("none"), Err(Flow::Error(e)) if e.contains("there are 2")));
    assert!(matches!(call("h"), Err(Flow::Stop { all: true })));
    assert!(rt.log.results.borrow().last().unwrap().entries.iter().any(|e| e.level == crate::report::Level::Error && e.text == "enough"));
}

/// The same in the other languages, each one with its way of writing an index.
#[test]
fn the_plan_is_asked_for_in_every_language() {
    the_plan_is_asked_for_in(false);
}

#[test]
#[ignore = "needs Python"]
fn the_plan_is_asked_for_in_python() {
    the_plan_is_asked_for_in(true);
}

fn the_plan_is_asked_for_in(python: bool) {
    let codes = [
        ("U.js", "function f() { return Project.TestItems.TestItem(0).Name + ' ' + Project.TestItems.Current.Iteration + ' ' + (Project.TestItems.Current.Parent == null); }\nfunction h() { try { Runner.Halt('enough'); } catch (e) {} Log.Message('after'); }"),
        ("U.sj", "function f() { return Project.TestItems.TestItem(0).Name + ' ' + Project.TestItems.Current.Iteration + ' ' + (Project.TestItems.Current.Parent == null); }\nfunction h() { try { Runner.Halt('enough'); } catch (e) {} Log.Message('after'); }"),
        ("U.svb", "Function f\n  f = Project.TestItems.TestItem(0).Name & \" \" & Project.TestItems.Current.Iteration & \" true\"\nEnd Function\nSub h\n  On Error Resume Next\n  Runner.Halt \"enough\"\n  Log.Message \"after\"\nEnd Sub"),
        ("U.py", "def f():\n    return Project.TestItems.TestItem[0].Name + ' ' + str(Project.TestItems.Current.Iteration) + ' ' + str(Project.TestItems.Current.Parent is None).lower()\ndef h():\n    try:\n        Runner.Halt('enough')\n    except Exception:\n        pass\n    Log.Message('after')"),
    ];
    for (file, code) in codes.into_iter().filter(|c| (c.0 == "U.py") == python) {
        let mut rt = runtime_of(&[(file, code)]);
        rt.project.items = vec![crate::project::TestItem { name: "A".into(), enabled: true, group: false, count: 1, case: true, timeout: 0, on_error: None, on_exception: 2, description: String::new(), moniker: "x".into(), params: vec![], children: vec![] }];
        rt.now = Some(crate::plan::Now { path: vec![0], times: vec![1] }).into();
        rt.log.start("p", "t");
        let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]);
        assert_eq!(call("f").map(|v| v.text()).map_err(|e| format!("{e:?}")), Ok("A 1 true".into()), "{file}");
        let done = call("h");
        assert!(matches!(done, Err(Flow::Stop { all: true })), "{file} {done:?}");
        let said: Vec<String> = rt.log.results.borrow().last().unwrap().entries.iter().map(|e| e.text.clone()).collect();
        assert_eq!(said, ["enough"], "{file}");
        let _ = crate::engine::stopped();
    }
}

/// Some 300 expressions, each one with what it gives in TestComplete: `private/tests/ask_constants.py` asks for them.
#[test]
fn expressions_give_what_they_give_in_testcomplete() {
    let asked = include_str!("asked.txt").replace("\r\n", "\n");
    let part = |name: &str| asked.split_once(&format!("[{name}]\n")).unwrap().1.lines().take_while(|l| !l.starts_with('[')).map(String::from).collect::<Vec<_>>();
    let mut wrong = Vec::new();
    let js: Vec<(String, String)> = part("js").iter().map(|l| l.rsplit_once(" = ").map(|(a, b)| (a.into(), b.into())).unwrap()).collect();
    assert!(js.len() > 200);
    let code: String = js.iter().enumerate().map(|(i, (e, _))| format!("function f{i}() {{ try {{ var v = {e}; return typeof v + ' [' + aqConvert.VarToStr(v) + ']'; }} catch (e) {{ return '! ' + e.message; }} }}\n")).collect();
    let rt = runtime_of(&[("U.js", &code)]);
    for (i, (e, expected)) in js.iter().enumerate() {
        let said = rt.call(&rt.find_routine(Some("u"), &format!("f{i}")).unwrap(), vec![]).map(|v| v.text()).unwrap_or_else(|e| format!("{e:?}"));
        if said != *expected {
            wrong.push(format!("{e}: {said}, and it is {expected}"));
        }
    }
    let own: Vec<(String, String)> = part("delphi").iter().map(|l| l.rsplit_once(" = ").map(|(a, b)| (a.into(), b.into())).unwrap()).collect();
    assert!(own.len() > 70);
    for (e, expected) in own.iter().cloned().chain(part("errors").into_iter().map(|e| (e, "!".into()))) {
        let rt = runtime(&[("U", &format!("function f; begin result := {e}; end;"))]);
        let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map_or("!".into(), |v| v.text());
        if said != expected {
            wrong.push(format!("{e}: {said}, and it is {expected}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The same with files, folders and dates, one after another in a folder: `private/tests/ask_files.py` asks for them.
#[test]
fn files_and_dates_are_as_in_testcomplete() {
    let home = std::env::temp_dir().join(format!("openguitest-asked-{}", std::process::id())).join("work");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(r"sub\deep")).unwrap();
    for (name, bytes) in [("a.txt", &b"one\r\ntwo\r\n"[..]), ("b.TXT", "ñ€".as_bytes()), (r"sub\c.dat", b"12345"), (r"sub\deep\d.txt", b"")] {
        std::fs::write(home.join(name), bytes).unwrap();
    }
    let folder = format!("{}\\", home.display());
    let asked = include_str!("asked_files.txt").replace("\r\n", "\n");
    let asked: Vec<(&str, String)> = asked.lines().skip(1).map(|l| l.rsplit_once(" = ").map(|(a, b)| (a, b.replace("{W}", &folder))).unwrap()).collect();
    assert!(asked.len() > 140);
    let code: String = asked.iter().enumerate().map(|(i, (e, _))| format!("function f{i}() {{ try {{ var v = {e}; return (typeof v + ' [' + aqConvert.VarToStr(v) + ']').replace(/\\r/g, '<CR>').replace(/\\n/g, '<LF>'); }} catch (e) {{ return '! ' + e.message; }} }}\n")).collect();
    let own = format!("var W = {}, D = aqDateTime.SetDateTimeElements(2030, 4, 5, 6, 7, 8);\n\
        function count(f) {{ if (f == null) return 'null'; var all = []; while (f.HasNext()) all.push(f.Next().Name.toLowerCase()); return all.sort().join('+'); }}\n\
        function lines(path) {{ var f = aqFile.OpenTextFile(path, aqFile.faRead, aqFile.ctANSI), r = f.LinesCount + ':'; while (!f.IsEndOfFile()) r += '[' + f.ReadLine() + ']'; f.Close(); return r; }}\n\
        function written(path) {{ var f = aqFile.OpenTextFile(path, aqFile.faWrite, aqFile.ctANSI, true); f.Write('a'); f.WriteLine('b'); f.WriteLine('c'); f.Close(); return 'done'; }}\n", serde_json::json!(folder));
    let rt = runtime_of(&[("U.js", &(own + &code))]);
    let mut wrong = Vec::new();
    for (i, (e, expected)) in asked.iter().enumerate() {
        let said = rt.call(&rt.find_routine(Some("u"), &format!("f{i}")).unwrap(), vec![]).map(|v| v.text()).unwrap_or_else(|e| format!("{e:?}"));
        if said != *expected {
            wrong.push(format!("{e}: {said}, and it is {expected}"));
        }
    }
    let _ = std::fs::remove_dir_all(home.parent().unwrap());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The objects of the scripts, one thing after another: `private/tests/ask_rest.py` asks for them.
#[test]
fn objects_are_as_in_testcomplete() {
    objects_are_as_in_it(false);
}

/// Those of ADO, that is of Windows and does not like to be used by several tests at the same time.
#[test]
#[ignore = "needs ADO"]
fn objects_of_ado_are_as_in_testcomplete() {
    objects_are_as_in_it(true);
}

fn objects_are_as_in_it(ado: bool) {
    let home = std::env::temp_dir().join(format!("openguitest-objects-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(r"Stores\Files")).unwrap();
    std::fs::write(home.join(r"Stores\Files\people.xlsx"), "x").unwrap();
    let folder = format!("{}\\", home.display());
    // Windows says it in its own language, that is not the same in every computer.
    let denied = windows::core::HRESULT::from_win32(5).message().trim_end_matches(['.', '\r', '\n', ' ']).to_string();
    let asked = include_str!("asked_objects.txt").replace("\r\n", "\n");
    let asked: Vec<(&str, String)> = asked.lines().skip(1).map(|l| l.split_once(" => ").map_or((l, "done".into()), |(a, b)| (a, b.replace("{W}", &folder).replace("{DENIED}", &denied)))).collect();
    let place = |begins: &str| asked.iter().position(|a| a.0.starts_with(begins)).unwrap();
    let own = place(". a := Sys.OleObject('ADODB")..place("= Sys.ChildCount");
    let asked: Vec<_> = asked.iter().enumerate().filter(|(i, _)| own.contains(i) == ado).map(|(_, a)| a.clone()).collect();
    assert!(asked.len() > 100);
    let quoted = |t: &str| format!("'{}'", t.replace('\'', "''"));
    let line = |i: usize, l: &str| {
        let code = l[2..].replace("{W}", &folder);
        let done = if l.starts_with('=') { format!("Say({}, Told({code}))", quoted(&i.to_string())) } else { format!("{code}; Say({}, 'done')", quoted(&i.to_string())) };
        format!("  try {done}; except Say({}, '! ' + ExceptionMessage); end;\n", quoted(&i.to_string()))
    };
    let body: String = asked.iter().enumerate().map(|(i, (l, _))| line(i, l)).collect();
    let code = format!("var a, b, c, d, e, all;\nprocedure Say(n, t); begin all := all + n + ' ' + t + #1; end;\n\
        function Told(v); var k; begin k := aqObject.GetVarType(v); if (k = 2) or (k = 3) or (k = 5) or (k = 20) then result := '[n] ' else result := '[' + VarToStr(k) + '] '; if k = 9 then result := result + 'object' else if k < 8192 then result := result + VarToStr(v); end;\n\
        function f;\nbegin\n  all := '';\n{body}  result := all;\nend;");
    let mut rt = runtime(&[("U", &code)]);
    rt.project.dir = home.clone();
    rt.project.files = vec![("people1".into(), home.join(r"Stores\Files\people.xlsx"))];
    rt.project.pictures.insert("people1".into(), home.join(r"Stores\Files\people.xlsx"));
    rt.project.xmls.insert("xmlcheckpoint1".into(), home.join("none"));
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap().text();
    let said: Vec<&str> = said.split('\u{1}').collect();
    let mut wrong = Vec::new();
    for (i, (l, expected)) in asked.iter().enumerate() {
        let got = said[i].split_once(' ').map_or("", |s| s.1).replace('\r', "").replace('\n', "<LF>");
        let got = got.rsplit_once(" [U.f:").map_or(got.as_str(), |g| g.0);
        if got.trim_end() != expected.trim_end() {
            wrong.push(format!("{l}: {got}, and it is {expected}"));
        }
    }
    let _ = std::fs::remove_dir_all(&home);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A timer calls its routine while something is waited for, until it is told not to; and not inside of itself.
#[test]
fn timers_call_their_routine() {
    let code = "var n; procedure Tick; begin n := n + 1; aqUtils.Delay(20); end;\nfunction f; var t, a; begin n := 0; t := Utils.Timers.Add(30, 'U.Tick', true); while n < 3 do aqUtils.Delay(10); t.Enabled := false; a := n; aqUtils.Delay(120); result := (a >= 3) and (n = a); Utils.Timers.Clear; end;\n\
        function g; var t, i; begin n := 0; t := Utils.Timers.Add(20, 'U.Tick', true); for i := 1 to 100000000 do if n > 1 then break; result := n; end;";
    let rt = runtime(&[("U", code)]);
    rt.log.start("P", "T");
    let run = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).unwrap().text();
    assert_eq!(run("f"), "True");
    // Also between two lines.
    assert_eq!(run("g"), "2");
}

/// What is added to `Files` and to `XML` goes to their lists, as TestComplete leaves them.
#[test]
fn what_is_added_goes_to_the_project() {
    let home = std::env::temp_dir().join(format!("openguitest-stores-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(r"Stores\XML")).unwrap();
    let list = |signature: &str| format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{signature}\" version=\"15.0\">\r\n\t<children>\r\n\t</children>\r\n</Root>\r\n");
    let (files, xmls) = (home.join(r"Stores\Files.tcFiles"), home.join(r"Stores\XML\XML.tcXmls"));
    std::fs::write(&files, list("{AA2F3067-5C9B-4CCF-89D4-1F93CE1C510F}")).unwrap();
    std::fs::write(&xmls, list("{CCCFA5F5-AB3B-408F-95C9-61DE90C5FAD5}")).unwrap();
    std::fs::write(home.join("one.txt"), "one").unwrap();
    let code = format!("procedure f; var d; begin Files.Add('{0}\\one.txt', 'One'); Files.Add('{0}\\one.txt', 'Two', false); Files.Remove('Two'); d := Sys.OleObject('MSXML2.DOMDocument.6.0'); d.loadXML('<a/>'); XML.CreateXML('Doc', d, XML.CreateCheckpointOptions); end;", home.display());
    let mut rt = runtime(&[("U", &code)]);
    rt.project.dir = home.clone();
    (rt.project.files_list, rt.project.xmls_list) = (Some(files.clone()), Some(xmls.clone()));
    rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap();
    let text = |f: &std::path::Path| std::fs::read_to_string(f).unwrap();
    assert!(text(&files).contains(r#"FileName="Files\one.txt""#) && !text(&files).contains("Two") && home.join(r"Stores\Files\one.txt").is_file(), "{}", text(&files));
    assert!(text(&xmls).contains(r#"path="Doc\Doc.tcXmlCheckpoint""#) && text(&home.join(r"Stores\XML\Doc\Doc.xml")).starts_with("<a/>"), "{}", text(&xmls));
    std::fs::remove_dir_all(&home).unwrap();
}

/// What is run by its tags goes in the order of the project: first its scripts or first its tests.
#[test]
fn the_order_is_that_of_the_project() {
    let home = std::env::temp_dir().join(format!("openguitest-order-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let list = |name: &str| format!("<Root><children><child name=\"{name}\" key=\"{{{name}}}\" path=\"{name}\"/></children></Root>");
    std::fs::write(home.join("K.tcKDT"), list("Test").replace("path=\"Test\"", "path=\"Test.tcKDTest\"")).unwrap();
    std::fs::write(home.join("S.tcScript"), list("Unit").replace("path=\"Unit\"", "path=\"Unit.sd\"")).unwrap();
    std::fs::write(home.join("Test.tcKDTest"), "<Root><TestData Tags=\"@a\"><Children /></TestData></Root>").unwrap();
    std::fs::write(home.join("Unit.sd"), "//@a\nprocedure One;\nbegin\nend;\n").unwrap();
    let order = |parts: [&str; 2]| {
        let parts = parts.map(|p| format!("<child name=\"{p}\" key=\"{{{p}}}\" path=\"{p}\"/>")).concat();
        std::fs::write(home.join("P.mds"), format!("<Root key=\"{{P}}\"><children>{parts}</children></Root>")).unwrap();
        let p = Project::load(&home.join("P.mds")).unwrap();
        assert!(p.problems.is_empty(), "{:?}", p.problems);
        p.loose.iter().map(|l| l.path.clone()).collect::<Vec<_>>()
    };
    let found = [order(["K.tcKDT", "S.tcScript"]), order(["S.tcScript", "K.tcKDT"])];
    std::fs::remove_dir_all(&home).unwrap();
    assert_eq!(found, [["KeywordTests|Test", "Script|Unit|One"], ["Script|Unit|One", "KeywordTests|Test"]]);
}

/// A comparison that is told to say nothing leaves nothing for the next message, that in the log of TestComplete had the sentence of the comparison.
#[test]
fn what_is_not_said_does_not_reach_the_next_message() {
    let home = std::env::temp_dir().join(format!("openguitest-unsaid-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("S.pjs"), "<Root key=\"{5}\"/>").unwrap();
    std::fs::write(home.join("a"), "a").unwrap();
    std::fs::write(home.join("b"), "b").unwrap();
    let rt = runtime(&[("U", "procedure f(h); begin Files.Compare(h + '\\a', h + '\\b', 0, False); Log.Message('mine'); end;")]);
    *rt.log.keeper.borrow_mut() = Some(crate::tclog::Keeper::new(&home.join("S.pjs"), &home.join("out")));
    rt.log.start("p", "t");
    rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::str(home.display().to_string())]).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
    let all = rt.log.results.borrow();
    assert_eq!(all[0].entries.iter().map(|e| (e.text.as_str(), e.said.clone())).collect::<Vec<_>>(), [("mine", None)]);
}

/// A locked session is said in the log, once in each test and before the error that it may bring, and also that somebody has signed in.
#[test]
fn a_locked_session_is_said() {
    let rt = runtime(&[("U", "procedure f; begin Log.Message('before'); Log.Error('bad'); Log.Error('worse'); end;")]);
    let written = |rt: &Runtime| rt.log.results.borrow().last().unwrap().entries.iter().map(|e| e.text.split(':').next().unwrap().to_string()).collect::<Vec<_>>();
    let run = |ask: fn() -> bool| {
        rt.events.session.ask.set(ask);
        rt.log.start("p", "t");
        rt.begin_test("t", false).unwrap();
        rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap();
        written(&rt)
    };
    let locked = "The session of Windows is locked";
    assert_eq!(run(|| false), ["before", "bad", "worse"]);
    assert_eq!([run(|| true), run(|| true)], [[locked, "before", "bad", "worse"], [locked, "before", "bad", "worse"]]);
    assert_eq!(run(|| false), ["The session of Windows is no longer locked", "before", "bad", "worse"]);
    // In the middle of a test, just before its first error.
    rt.log.start("p", "t");
    rt.begin_test("t", false).unwrap();
    rt.events.session.ask.set(|| true);
    rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap();
    assert_eq!(written(&rt), ["before", locked, "bad", "worse"]);
}

/// What is read of our own objects is read also in Python, where a method that is not called is another thing.
#[test]
#[ignore = "needs Python"]
fn python_reads_the_properties() {
    let rt = runtime_of(&[("U.py", "def f():\n    out = []\n    out.append(Log.ErrCount + Log.MsgCount + Log.FolderErrCount)\n    out.append(Sys.CPUCount > 0)\n    out.append(Options.Run.Timeout >= 0)\n    out.append(aqFile.ctUTF8 + aqFile.ctANSI)\n    \
        out.append(aqFileSystem.faHidden + aqString.stAll)\n    out.append(Files.LastError)\n    out.append(WMI.ComputerName)\n    out.append(Project.ConfigPath)\n    out.append(Log.CallStackSettings.EnableStackOnError)\n    return repr(out)\n")]);
    rt.log.start("p", "t");
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"));
    assert_eq!(said.as_deref(), Ok(r"[0, True, True, 42, 5, '', '.', 'C:\\p\\', True]"));
}

/// What is asked for without waiting, and what is only remembered.
#[test]
fn what_is_called_without_waiting_is_done() {
    let rt = runtime(&[("U", "function f; var d, r; begin d := Sys.OleObject('Scripting.Dictionary'); Runner.CallObjectMethodAsync(d, 'Add', 'a', 7); r := Runner.CallObjectMethodAsync(d, 'Exists', 'a'); r.WaitForCompletion(100); \
        Runner.SetObjectPropertyAsync(d, 'Item', 'b', 8); result := VarToStr(r.Completed) + VarToStr(r.ReturnValue) + VarToStr(d.Item('b')); end; \
        function g; begin result := VarToStr(Log.CallStackSettings.EnableStackOnError) + VarToStr(Log.CallStackSettings.EnableStackOnMessage); Log.CallStackSettings.EnableStackOnMessage := True; result := result + VarToStr(Log.CallStackSettings.EnableStackOnMessage); end;")]);
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]).unwrap().text();
    assert_eq!((call("f"), call("g")), ("truetrue8".into(), "truefalsetrue".into()));
    crate::host::forget_stacks(&rt);
    assert_eq!(call("g"), "truefalsetrue");
}

/// Methods that do not end until the window that they open is closed: the script goes on and closes it, and then has what they give.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn a_method_that_opens_a_modal_window_does_not_stop_the_script() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    // A dialog of Windows answers to its buttons by their numbers: 6 is Yes, and 7, No.
    const SCRIPT: &str = r"
        function Answer(p, id); var d; begin d := p.WaitWindow('#32770', 'Question', -1, 60000); if not d.Exists then raise 'without its window'; d.Window('Button', '*', id).ClickButton; end;
        function f; var p, a, r;
        begin
          p := Sys.Process('openguitest-sample'); a := p.KINDObject('ask');
          r := Runner.CallObjectMethodAsync(a, 'Question', 'Really?');
          result := VarToStr(r.Completed) + '|' + VarToStr(r.ReturnValue); r.WaitForCompletion(50); result := result + '|' + VarToStr(r.Completed);
          Answer(p, 1); r.WaitForCompletion(60000); result := result + '|' + VarToStr(r.Completed) + '|' + VarToStr(r.ReturnValue); PLUS
        end;";
    const PLUS: &str = r"
          r := Runner.SetObjectPropertyAsync(a, 'Slow', 'Now?'); result := result + '|' + VarToStr(r.Completed); Answer(p, 2); r.WaitForCompletion(-1); result := result + '|' + a.Text;
          r := Runner.CallObjectMethodAsync(a, 'Broken'); try r.WaitForCompletion(60000); except result := result + '|' + VarToStr(Pos('broken', ExceptionMessage) > 0); end;
          Runner.CallObjectMethodAsync(a, 'Broken');";
    for (kind, name, plus, wanted) in [("forms", "WinForms", PLUS, "false||false|true|said Yes|false|said No|true"), ("wpf", "WPF", "", "false||false|true|said Yes")] {
        let mut rt = runtime(&[("U", &SCRIPT.replace("KIND", name).replace("PLUS", plus))]);
        rt.config.auto_wait = Duration::from_secs(60).into();
        rt.log.start("P", "T");
        let mut open = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        rt.begin_test("t", false).unwrap();
        let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
        rt.end_test();
        let _ = open.kill();
        let _ = open.wait();
        assert_eq!(said.unwrap(), wanted, "{kind}");
        // The last one, that the script did not ask about.
        let errors = rt.log.results.borrow().iter().flat_map(|r| &r.entries).filter(|e| e.level == Level::Error).map(|e| e.text.clone()).collect::<Vec<_>>();
        assert_eq!(errors.iter().filter(|e| e.contains("Broken") && e.contains("broken")).count(), usize::from(!plus.is_empty()), "{errors:?}");
    }
}

/// While something is waited for: the computer of the tests may be a slow one, with many other things to do. Whoever asks goes on as soon as it comes.
fn patience() -> impl Iterator<Item = ()> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
    std::iter::from_fn(move || (std::time::Instant::now() < end).then_some(()))
}

/// The frame that shows where an object is.
#[test]
#[ignore = "draws in the screen for a moment"]
fn an_object_is_highlighted() {
    let rt = runtime(&[("U", "procedure f; begin Sys.HighlightObject(Sys.Desktop, 2, clBlue); end;")]);
    let begun = std::time::Instant::now();
    rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap();
    assert!((400..2000).contains(&begun.elapsed().as_millis()), "{:?}", begun.elapsed());
}

/// Windows answers about this computer, and only about it.
#[test]
fn windows_says_what_there_is() {
    let rt = runtime(&[("U", "function f; begin result := VarToStr(WMI.ProcessExists('explorer.exe.no')) + ' ' + WMI.GetEnvironmentVariable('OS') + ' ' + VarToStr(WMI.Service.ExecQuery('SELECT Name FROM Win32_OperatingSystem').Count); end; \
        function g; begin result := '[' + WMI.GetServiceState('It is not there') + ']'; WMI.WaitForServiceState('It is not there', 'Running', 100); end; procedure h; begin WMI.ComputerName := 'other'; end;")]);
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]);
    assert_eq!(call("f").unwrap().text(), "false Windows_NT 1");
    rt.log.start("p", "t");
    assert_eq!(call("g").unwrap().text(), "[]");
    assert!(rt.log.results.borrow().last().unwrap().entries.iter().any(|e| e.text == "The \"It is not there\" service is not registered."));
    assert!(matches!(call("h"), Err(Flow::Error(e)) if e.contains("only answers for this computer")));
}

/// The step that runs what has some tags: tests first, and then routines.
#[test]
fn a_step_runs_what_has_its_tags() {
    use crate::project::{Arg, KeywordTest, Kind, Loose, Named, Op, TestItem};
    let op = |kind| Op { kind, wait: None, children: vec![] };
    let by = |tag: &str, expression: &str| op(Kind::Tagged(tag.into(), vec![Named { name: "Expression".into(), arg: Arg::Value(Value::str(expression)) }]));
    let mut rt = runtime(&[("U", "procedure r; begin Log.Message('routine'); end;")]);
    let mut add = |name: &str, ops| rt.project.keywords.insert(name.into(), Rc::new(KeywordTest { name: name.into(), tags: vec![], params: vec![], variables: vec![], ops }));
    add("one", vec![op(Kind::Message(0, vec![Named { name: "MessageText".into(), arg: Arg::Value(Value::str("test")) }]))]);
    add("tag", vec![by("@fast", "")]);
    add("some", vec![by("", "@fast and not @web")]);
    add("none", vec![by("@other", "")]);
    let item = TestItem { name: String::new(), enabled: true, group: false, count: 1, case: true, timeout: 0, on_error: None, on_exception: 2, description: String::new(), moniker: String::new(), params: vec![], children: vec![] };
    let tags = |t: &str| t.split(' ').map(|t| t.trim_start_matches('@').to_string()).collect();
    rt.project.loose = [("KeywordTests|one", "@fast"), ("Script|U|r", "@fast @web")].map(|(path, t)| Loose { path: path.into(), item: item.clone(), tags: tags(t), needs: None }).into();
    let said = |name: &str| {
        rt.log.start("p", name);
        let done = crate::keyword::run(&rt, name, vec![]).is_ok();
        (done, rt.log.results.borrow().last().unwrap().entries.iter().filter(|e| e.level == crate::report::Level::Message).map(|e| e.text.clone()).collect::<Vec<_>>().join(" "))
    };
    assert_eq!((said("tag"), said("some"), said("none").0), ((true, "test routine".into()), (true, "test".into()), false));
    // The same from the plan: with the tag in the entry, or with an expression as its parameter.
    let planned = |moniker: &str, expression: &str| {
        let params = if expression.is_empty() { vec![] } else { vec![("Expression".to_string(), Arg::Value(Value::str(expression)))] };
        rt.log.start("p", moniker);
        let done = crate::execute(&rt, &TestItem { moniker: moniker.into(), params, ..item.clone() }, Default::default());
        let why = match done { Err(Flow::Error(m)) => m, _ => String::new() };
        why + &rt.log.results.borrow().last().unwrap().entries.iter().filter(|e| e.level == crate::report::Level::Message).map(|e| e.text.clone()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!([planned("*|@fast", ""), planned("*|*", "@fast and not @web"), planned("*|*", "@web")], ["test routine", "test", "routine"]);
    assert!(planned("*|@other", "").contains("There are no tests") && planned("*|*", "@fast and").contains("\"@fast and\" expression is invalid"));
    assert_eq!((rt.project.source("*|@fast").label, rt.project.source("*|*").label), ("Tags - @fast".into(), "Tags - [Tag Expression]".into()));
    // What needs a value is left out, and nothing is begun again from inside.
    rt.project.loose[1].needs = Some("p".into());
    rt.project.loose.push(Loose { path: "KeywordTests|tag".into(), item, tags: tags("@fast"), needs: None });
    rt.log.start("p", "tag");
    crate::keyword::run(&rt, "tag", vec![]).unwrap();
    assert_eq!(rt.log.results.borrow().last().unwrap().entries.iter().filter(|e| e.level == crate::report::Level::Message).count(), 1);
}

#[test]
fn members_are_gone_through() {
    let rt = runtime(&[("U", "function f; var all, m, a; begin all := aqObject.GetProperties(aqString); m := all.Next; result := VarToStr(all.Count) + ' ' + m.Name + '=' + VarToStr(m.Value) + ' ' + VarToStr(m.Access) + ' ' + VarToStr(m.ParamCount);
        while all.HasNext do m := all.Next; result := result + ' ' + m.Name; all := aqObject.GetMethods(aqString); all.Skip(1); result := result + ' ' + all.Next.Name + ' ' + all.Item(0).Name;
        a := Log.CreateNewAttributes; all := aqObject.GetProperties(a); all.Skip(2); m := all.Next; m.Value := True; result := result + ' ' + m.Name + ' ' + VarToStr(a.Bold); end;
        function g; begin aqObject.GetMethods('x'); end;")]);
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]).map(|v| v.text());
    assert_eq!(call("f").unwrap(), "5 ListSeparator=| 6 0 StTrailing ChangeListItem AddListItem Bold true");
    assert!(call("g").is_err());
}

#[test]
fn options_and_the_shell_of_windows() {
    let rt = runtime(&[("U", "function f; begin result := VarToStr(WshShell.ExpandEnvironmentStrings('%OS%')) + ' ' + VarToStr(Options.Run.Delay);
        Options.Run.Delay := 5; Options.Run.Timeout := 700; result := result + ' ' + VarToStr(Options.Run.Delay) + ' ' + VarToStr(Options.Run.Timeout) + ' ' + VarToStr(Options.Run.PressEsc); end;
        function g; begin result := Options.Run.NoSuchThing; end;")]);
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]).map(|v| v.text());
    assert_eq!(call("f").unwrap(), "Windows_NT 0 5 700 true");
    assert!(matches!(call("g"), Err(Flow::Error(m)) if m.contains("NoSuchThing")));
}

/// It changes what somebody has copied, and leaves the text that there was.
#[test]
#[ignore = "uses the clipboard"]
fn the_clipboard_has_a_text_or_a_picture() {
    use crate::clipboard::{Content, read, write};
    let before = read().unwrap();
    let rt = runtime(&[("U", "function f; var p; begin Sys.Clipboard := 'año €'; result := Sys.Clipboard; p := Sys.Desktop.Picture(0, 0, 20, 10); Sys.Clipboard := p;
        result := result + ' ' + VarToStr(Sys.Clipboard.Size.Width) + 'x' + VarToStr(Sys.Clipboard.Size.Height) + ' ' + VarToStr(Sys.Clipboard.Compare(p)); Sys.Clipboard := ''; result := result + '[' + Sys.Clipboard + ']'; end;")]);
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    write(&before).unwrap();
    drop::<Content>(before);
    assert_eq!(said.unwrap(), "año € 20x10 true[]");
}

#[test]
fn stored_files_are_compared_from_the_scripts() {
    let folder = std::env::temp_dir().join(format!("openguitest-kept-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (n, text) in [("stored", "abc"), ("same", "abc"), ("other", "abXY")] {
        std::fs::write(folder.join(n), text).unwrap();
    }
    let mut rt = runtime(&[("U", "function f(d); begin result := VarToStr(Files.Report.Check(d + '\\same')) + VarToStr(Files.Report.Check(d + '\\other')) + VarToStr(Files.Report.Check(d + '\\other', 1)) + VarToStr(Files.Report.Check(d + '\\other', 2)) + VarToStr(Files.Compare(d + '\\same', d + '\\stored')); end;")]);
    rt.project.pictures.insert("report".into(), folder.join("stored"));
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::str(folder.display().to_string())]).map(|v| v.text());
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(said.unwrap(), "truefalsefalsetruetrue");
}

/// The menu that Windows draws, what is checked while it is recorded, and a dialog of Windows as it is seen from a program of Delphi.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn menus_checks_and_dialogs_are_recorded() {
    use crate::record::{Delphi, Raw, Recorder};
    use serde_json::json;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    struct Open(std::process::Child);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let open = Open(std::process::Command::new(&exe).arg("classic").spawn().unwrap());
    let rt = runtime(&[("U", "function f(path); var w; begin w := Sys.Process('openguitest-sample').Window('*', 'Sample*'); w.MainMenu.Click(path); result := w.UIAObject('status').wText; end;
        procedure g; begin Sys.Process('openguitest-sample').UIAObject('Ask').Click; end;")]);
    rt.config.auto_wait.set(Duration::from_secs(5));
    let mut seen = crate::uia::Seen::new(open.0.id()).unwrap();
    let mut tree = json!([]);
    for _ in patience() {
        tree = seen.answer(&json!({"do": "tree"})).unwrap();
        if look(&tree, "Save").is_some() { break; }
        std::thread::sleep(Duration::from_millis(200));
    }
    let f = |path: &str| rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::str(path)]).map(|v| v.text());
    assert_eq!((f("File|New").unwrap(), f("File|More|Deep").unwrap(), f("Direct").unwrap()), ("New chosen".into(), "Deep chosen".into(), "Direct chosen".into()));
    assert!(matches!(f("File|Off"), Err(Flow::Error(m)) if m.contains("is disabled")) && matches!(f("File|None"), Err(Flow::Error(m)) if m.contains("'None'")));

    let known = || std::sync::mpsc::sync_channel(1).0;
    let said = |done: &serde_json::Value| done["steps"].as_array().unwrap().iter().map(|s| {
        let args: Vec<String> = s["args"].as_array().unwrap().iter().map(|a| a[1].to_string().replace('"', "")).collect();
        format!("{} {} {}", s["at"]["chain"].as_array().unwrap().last().unwrap()["name"].as_str().unwrap(), s["step"].as_str().unwrap(), args.join(","))
    }).collect::<Vec<_>>();
    let done = crate::inspect::real(|| unsafe {
        let window = FindWindowW(None, windows::core::w!("Sample (Forms)")).unwrap();
        let mut recorder = Recorder::default();
        let middle = |menu: HMENU, of: Option<HWND>, i: u32| { let mut r = RECT::default(); GetMenuItemRect(of, menu, i, &mut r).unwrap();
            ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
        };
        let bar = GetMenu(window);
        // One of the bar that does something by itself, and one that only unfolds.
        for i in [1, 0] {
            let (x, y) = middle(bar, Some(window), i);
            recorder.note(&mut seen, Raw::Down { x, y, right: false, known: known() });
            recorder.note(&mut seen, Raw::Up { x, y });
        }
        // It is unfolded as with the keyboard.
        PostMessageW(Some(window), WM_SYSCOMMAND, WPARAM(SC_KEYMENU as usize), LPARAM('f' as isize)).unwrap();
        let unfolded = || FindWindowW(windows::core::w!("#32768"), None).ok().filter(|h| IsWindowVisible(*h).as_bool());
        // Its first entry, in the real pixels of the screen. It is seen a little before it can say what is in it.
        let (x, y) = patience().find_map(|()| {
            std::thread::sleep(Duration::from_millis(20));
            let (popup, mut r) = (unfolded()?, RECT::default());
            GetWindowRect(popup, &mut r).ok()?;
            let at = ((r.left + r.right) / 2, r.top + (r.bottom - r.top) / 6);
            (crate::record::menu_path(popup, windows::Win32::Foundation::POINT { x: at.0, y: at.1 }) == Some(Some("New".into()))).then_some(at)
        }).expect("the menu is not unfolded");
        recorder.note(&mut seen, Raw::Down { x, y, right: false, known: known() });
        PostMessageW(Some(window), WM_CANCELMODE, WPARAM(0), LPARAM(0)).unwrap();
        assert!(patience().any(|()| { std::thread::sleep(Duration::from_millis(20)); unfolded().is_none() }), "the menu is not folded");
        let tree = seen.answer(&json!({"do": "tree"})).unwrap();
        for name in ["status", "VIP", "City", "Secret", "DataGridView"] {
            let c = look(&tree, name).unwrap();
            let n = |k: &str| c[k].as_i64().unwrap() as i32;
            recorder.note(&mut seen, Raw::Check { x: n("x") + 12, y: n("y") + n("height") / 2 });
        }
        recorder.end(&mut seen);
        recorder.take(&mut seen)
    });
    println!("{:?} {}", said(&done), done["missed"]);
    assert_eq!(said(&done), ["Sample (Forms) main-menu Direct", "Sample (Forms) main-menu File|New", "status check-property wText,Direct chosen", "VIP check-property wState,0", "City check-property wText,",
        "DataGridView check-property wRowCount,2"]);

    // From a program of Delphi, the same dialog would be of Windows.
    rt.call(&rt.find_routine(Some("u"), "g").unwrap(), vec![]).unwrap();
    let mut delphi = Delphi::new(&rt);
    let done = crate::inspect::real(|| {
        let c = patience().find_map(|()| {
            std::thread::sleep(Duration::from_millis(20));
            let tree = seen.answer(&json!({"do": "tree"})).unwrap();
            tree.as_array().unwrap().iter().find(|w| w["text"] == "Question").and_then(|w| look(&w["children"], "&Sí").or_else(|| look(&w["children"], "&Yes")))
        }).expect("the question is not seen");
        let n = |k: &str| c[k].as_i64().unwrap() as i32;
        let (x, y) = (n("x") + n("width") / 2, n("y") + n("height") / 2);
        let mut recorder = Recorder::default();
        recorder.note(&mut delphi, Raw::Down { x, y, right: false, known: known() });
        recorder.note(&mut delphi, Raw::Up { x, y });
        recorder.end(&mut delphi);
        recorder.take(&mut delphi)
    });
    println!("{done}");
    assert_eq!(done["steps"][0]["step"], "button");
    assert_eq!(done["steps"][0]["at"]["chain"][0], json!({"class": "Window:#32770", "name": "Question"}));
}

/// What would be checked of the controls of a program of Delphi that is open: OPENGUITEST_PROCESS and OPENGUITEST_CONTROLS (names, with commas).
#[test]
#[ignore = "needs a program that is open"]
fn what_is_checked_in_a_program_of_delphi() {
    use crate::record::{Delphi, Raw, Recorder};
    let pid = crate::process::find(&std::env::var("OPENGUITEST_PROCESS").expect("OPENGUITEST_PROCESS")).expect("closed");
    // First, as the editor asks: to the runner, in another process.
    let runner = std::env::current_exe().unwrap().ancestors().map(|f| f.join("OpenGUITestRunner.exe")).find(|f| f.is_file()).expect("OpenGUITestRunner.exe");
    let mut inspector = std::process::Command::new(runner).args(["inspect", &pid.to_string()]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(&mut inspector.stdin.take().unwrap(), b"{\"id\":1,\"do\":\"tree\"}\n").unwrap();
    let said = String::from_utf8(inspector.wait_with_output().unwrap().stdout).unwrap();
    assert!(said.contains("\"ok\":[{"), "{said}");
    let rt = runtime(&[]);
    *rt.agent.borrow_mut() = Some(crate::agent::Agent::attach(pid).unwrap());
    let names = std::env::var("OPENGUITEST_CONTROLS").expect("OPENGUITEST_CONTROLS");
    let mut eyes = Delphi::new(&rt);
    {
        use crate::inspect::Program;
        let tree = eyes.answer(&serde_json::json!({"do": "tree"})).unwrap();
        fn by_name(list: &serde_json::Value, name: &str) -> Option<u64> {
            list.as_array()?.iter().find_map(|c| if c["name"] == name { c["object"].as_u64() } else { by_name(&c["children"], name) })
        }
        for name in names.split(',') {
            let Some(o) = by_name(&tree, name) else { println!("{name}: not there"); continue };
            let place = eyes.answer(&serde_json::json!({"do": "where", "object": o})).unwrap();
            let n = |i: usize| place["area"][i].as_i64().unwrap() as i32;
            let mut recorder = Recorder::default();
            recorder.note(&mut eyes, Raw::Check { x: n(0) + n(2) / 2, y: n(1) + n(3) / 2 });
            let done = recorder.take(&mut eyes);
            let step = &done["steps"][0];
            println!("{name}: {} {} {}", step["at"]["chain"].as_array().and_then(|c| c.last()).map_or(serde_json::Value::Null, |c| c["name"].clone()), step["args"], done["missed"]);
        }
    }
}

/// `Validate` only does what answers it, with the object and what it is given; and without anybody, it says so.
#[test]
fn an_object_is_validated_by_whoever_answers() {
    use crate::process::pretended::{self, One};
    pretended::open(&[One { pid: 11, name: "waiting", path: r"C:\w\waiting.exe" }]);
    let mut rt = runtime(&[("U", "procedure Look(Sender, Obj, VParams); begin Log.Message(Sender.Name + ' ' + Obj.ProcessName + ' ' + VarToStr(VParams)); end; procedure f; begin Sys.Process('waiting').Validate(7); end;")]);
    rt.log.start("p", "t");
    let said = |rt: &Runtime| rt.log.results.borrow()[0].entries.iter().map(|e| (e.level, e.text.clone())).collect::<Vec<_>>();
    rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap();
    assert!(matches!(&said(&rt)[..], [(Level::Warning, m)] if m.contains("nothing has been validated")), "{:?}", said(&rt));
    rt.project.unit_keys.insert("{K}".into(), "u".into());
    rt.project.handlers = vec![("G".into(), openguitest_formats::events::Handler { event: "OnValidate".into(), name: "Look".into(), moniker: "{K}Look".into() })];
    rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap();
    assert_eq!(said(&rt)[1..], [(Level::Message, "G waiting 7".to_string())]);
}

/// A step on a process does what it says, on the one that it says, and nothing when that is not done here.
#[test]
fn a_step_on_a_process_does_only_what_it_says() {
    use crate::app::act_process;
    use crate::process::pretended::{self, One};
    let name = "waiting";
    pretended::open(&[One { pid: 11, name: "Waiting", path: r"C:\w\waiting.exe" }, One { pid: 12, name: "waiting", path: r"C:\w\waiting.exe" }, One { pid: 13, name: "other", path: r"C:\other.exe" }]);
    let there = || crate::process::all().iter().map(|p| p.0).collect::<Vec<_>>();
    let rt = runtime(&[]);
    rt.log.start("p", "t");
    let why = |r: Res<Value>| match r { Err(Flow::Error(m)) => m, r => panic!("{r:?}") };
    assert!(act_process(&rt, name, 1, "Exists", &[]).unwrap().same(&Value::Bool(true)));
    assert!(matches!(act_process(&rt, name, 1, "MemUsage", &[]).unwrap(), Value::Int(n) if n > 0) && matches!(act_process(&rt, name, 2, "Index", &[]).unwrap(), Value::Int(2)));
    assert!(why(act_process(&rt, name, 1, "SuspendAll", &[])).contains("nothing was done"));
    let dump = std::env::temp_dir().join(format!("openguitest-step-{}.dmp", std::process::id()));
    act_process(&rt, name, 1, "SaveDumpToFile", &[Value::str(dump.display().to_string()), Value::Bool(false)]).unwrap();
    assert_eq!(std::fs::read_to_string(&dump).unwrap(), "11 false");
    std::fs::remove_file(&dump).unwrap();
    // The one of the log goes with the run, and not in the folder of the temporary files.
    act_process(&rt, name, 2, "SaveDumpToLog", &[Value::Bool(true)]).unwrap();
    assert!(rt.log.results.borrow()[0].entries.iter().any(|e| e.level == Level::Message && e.text == "The memory of waiting") && !std::env::temp_dir().join("waiting-12.dmp").exists());
    let text = |what: &str, a: &[Value]| act_process(&rt, name, 1, what, a).unwrap().text();
    assert_eq!((text("SessionId", &[]).as_str(), text("VMSize", &[]).as_str(), text("System", &[]).as_str(), text("MappedName", &[]).as_str()), ("7", "7", "False", ""));
    assert!(matches!(act_process(&rt, name, 1, "FindId", &[Value::Int(11)]).unwrap(), Value::Obj(o) if o.invoke(&rt, "Id", &[]).unwrap().same(&Value::Int(11))));
    assert!(why(act_process(&rt, name, 3, "Terminate", &[])).contains("there are not 3"));
    assert_eq!(there(), [11, 12, 13]);
    act_process(&rt, name, 2, "Terminate", &[]).unwrap();
    assert_eq!(there(), [11, 13]);
    act_process(&rt, name, 1, "Terminate", &[]).unwrap();
    assert_eq!(there(), [13]);
    // As before, closing what is not there is not an error; anything else on it, yes.
    act_process(&rt, name, 1, "Close", &[Value::Int(100)]).unwrap();
    assert!(rt.log.results.borrow()[0].entries.iter().all(|e| e.level != Level::Error));
    assert!(why(act_process(&rt, name, 1, "Terminate", &[])).contains("is not running"));
}

#[test]
fn a_picture_that_a_test_gives_is_kept() {
    let folder = std::env::temp_dir().join(format!("openguitest-given-{}", std::process::id()));
    let rt = runtime(&[("U", "function f; begin result := Log.Picture('x.png', 'one'); Log.Message('after'); end;")]);
    // Even when the run only keeps those of the errors.
    rt.log.keep_pictures(crate::settings::Pictures::Errors, &folder);
    rt.log.start("p", "t");
    let picture = crate::screen::Picture { left: 0, top: 0, width: 2, height: 1, rgb: vec![255, 0, 0, 0, 0, 255] };
    let file = rt.log.add_picture("Before".into(), "details".into(), &picture);
    // What is not a picture is said, and the script goes on.
    rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).unwrap();
    rt.log.enabled.set(false);
    assert_eq!(rt.log.add_picture("quiet".into(), String::new(), &picture), "");
    let results = rt.log.results.borrow();
    let e = &results[0].entries;
    assert_eq!(e.iter().map(|e| (e.level, e.text.as_str(), e.picture.is_some())).collect::<Vec<_>>()[0], (Level::Message, "Before", true));
    assert!(e.len() == 3 && e[1].level == Level::Error && e[1].text.contains("'one'") && e[2].text == "after", "{:?}", e.iter().map(|e| &e.text).collect::<Vec<_>>());
    drop(rt.log.results.borrow());
    let end = std::time::Instant::now() + Duration::from_secs(120);
    let read = loop {
        match crate::screen::load(std::path::Path::new(&file)) {
            Ok(p) => break p,
            Err(e) => assert!(std::time::Instant::now() < end, "{e}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!((read.width, read.height, read.rgb), (2, 1, picture.rgb));
    // With the session locked there is nothing to see.
    if let Some(d) = crate::screen::desktop() {
        assert!(d.width > 0 && d.rgb.len() == d.width * d.height * 3);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_run_is_cut_at_its_longest_time_also_in_a_pause() {
    let rt = runtime(&[("U", "function f; begin try Delay(60000); Log.Message('no'); finally Log.Message('clean'); end; end;")]);
    rt.log.start("p", "t");
    let begun = std::time::Instant::now();
    rt.log.limit.set(Some(begun + Duration::from_millis(100)));
    assert!(matches!(rt.call(&rt.find_routine(None, "f").unwrap(), vec![]), Err(Flow::Stop { all: false })));
    assert!(begun.elapsed() < Duration::from_secs(50) && rt.log.expired());
    // What it cleans is done, and it is said once.
    let said: Vec<String> = rt.log.results.borrow()[0].entries.iter().map(|e| e.text.clone()).collect();
    assert!(said.len() == 2 && said[0].contains("longest time") && said[1] == "clean", "{said:?}");
}

#[test]
fn events_are_answered() {
    use openguitest_formats::events::Handler;
    let script = "var seen: string;
procedure Start(Sender); begin seen := seen + Sender.Name + ' start;'; Log.Message('from Start'); end;
procedure Stop; begin seen := seen + 'stop;'; end;
procedure Said(Sender; LogParams); begin LogParams.MessageText := '[' + LogParams.MessageText + ']'; if LogParams.Str = '[secret]' then LogParams.Locked := True; LogParams.FontStyle.Bold := True; if LogParams.Str <> '[inside]' then Log.Message('inside'); end;
procedure Wrong(Sender; LogParams); begin Project.Variables.Lost; end;
procedure Case1(Sender; P); begin seen := seen + P.Name + ';'; end;
procedure Case2(Sender; P); begin seen := seen + P.Name + ' ' + P.StatusAsText + ' ' + P.FirstErrorMessage + ';'; end;
procedure Halt; begin Runner.Stop; end;
procedure f; begin Log.Message('a'); Log.Message('secret'); Log.Error('e'); aqTestCase.Begin('inner'); Log.Message('b'); aqTestCase.End; end;
procedure Again; begin Log.Message('again'); end;";
    let mut rt = runtime(&[("U", script)]);
    rt.project.unit_keys.insert("{K}".into(), "u".into());
    let to = |event: &str, name: &str| ("GeneralEvents".to_string(), Handler { event: event.into(), name: name.into(), moniker: format!("{{K}}{name}") });
    rt.project.handlers = vec![to("OnStartTest", "Start"), to("OnStopTest", "Stop"), to("OnLogMessage", "Said"), to("OnLogError", "Wrong"), to("OnStartTestCase", "Case1"), to("OnStopTestCase", "Case2"), to("OnLogWarning", "Halt")];
    let go = |name: &str, case: bool| {
        rt.log.start("p", name);
        let done = rt.begin_test(name, case).and_then(|_| rt.call(&rt.find_routine(None, name).unwrap(), vec![]).map(drop));
        let over = rt.end_test();
        rt.log.finish();
        (matches!(done, Err(Flow::Stop { all: true })), over, rt.log.results.borrow().last().unwrap().entries.iter().filter(|e| e.level != Level::Folder).map(|e| e.text.clone()).collect::<Vec<_>>())
    };
    let (stopped, over, said) = go("f", true);
    assert!(!stopped && !over);
    // What a handler writes of its own event is told to it too; what goes wrong in it is an error, and the test goes on.
    assert_eq!(said, ["[inside]", "[from Start]", "[inside]", "[a]", "[inside]", "OnLogError, in Wrong: the project variable 'Lost' does not exist [U.Wrong:5]", "e", "[inside]", "[b]"]);
    let seen = rt.eval(&crate::syntax::parse_expression("u.seen").unwrap()).unwrap().text();
    assert_eq!(seen, "GeneralEvents start;f;inner;inner Ok ;f Error OnLogError, in Wrong: the project variable 'Lost' does not exist [U.Wrong:5];stop;");
    // One that makes its event happen again and again ends the run, as in TestComplete.
    rt.project.handlers = vec![to("OnLogMessage", "Again")];
    rt.log.start("p", "again");
    rt.begin_test("f", false).unwrap();
    assert!(matches!(rt.call(&rt.find_routine(None, "f").unwrap(), vec![]), Err(Flow::Stop { all: true })));
    rt.end_test();
    let said: Vec<String> = rt.log.results.borrow().last().unwrap().entries.iter().map(|e| e.text.clone()).collect();
    assert!(said.len() < 20 && said.iter().filter(|s| s.contains("again and again")).count() == 1, "{said:?}");
}

/// With the buttons of its window: what is asked for is done between two lines, and it is said in the log.
#[test]
fn who_looks_at_a_run_can_pause_it_and_end_it() {
    use crate::hold::Now;
    for (name, script) in [("dl", "procedure f; var i; begin Log.Message('first'); for i := 1 to 100000000 do Delay(1); Log.Message('never'); end;"), ("wait", "procedure f; begin Log.Message('first'); Delay(100000000); Log.Message('never'); end;")] {
        let rt = runtime(&[("U", script)]);
        let hold = rt.log.hold.clone();
        // The time that it waits is not of the test.
        rt.log.until.set(Some(std::time::Instant::now() + Duration::from_secs(3600)));
        let until = rt.log.until.get();
        let pauses = name == "dl";
        let other = std::thread::spawn(move || {
            if pauses {
                hold.turn();
                while hold.now() != Now::Paused {
                    std::thread::sleep(Duration::from_millis(1));
                }
                std::thread::sleep(Duration::from_millis(30));
                hold.turn();
                while hold.now() != Now::Runs {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            std::thread::sleep(Duration::from_millis(50));
            hold.stop();
        });
        rt.log.start("p", "f");
        let done = rt.begin_test("f", false).and_then(|_| rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).map(drop));
        other.join().unwrap();
        rt.end_test();
        assert!(matches!(done, Err(Flow::Stop { all: true })), "{name}");
        assert_eq!(rt.log.until.get() > until, pauses);
        assert!(rt.log.finish() == 1);
        let results = rt.log.results.borrow();
        let said: Vec<&str> = results[0].entries.iter().map(|e| e.text.as_str()).collect();
        assert!(said.iter().filter(|s| s.contains("aborted by the user")).count() == 1 && !said.contains(&"never"), "{said:?}");
        assert_eq!(said.contains(&"paused by the user for 0 s"), pauses, "{said:?}");
        // Those that come later say why they have not run.
        let later = [("p".to_string(), "later".to_string())];
        assert!(crate::report::plain(&results, &later, 0).contains("not run: the run was aborted by the user") && crate::report::junit(&results, &later, "s", std::path::Path::new("x")).contains("not run: the run was aborted by the user"));
    }
}

#[test]
fn a_handler_can_end_the_run() {
    use openguitest_formats::events::Handler;
    let mut rt = runtime(&[("U", "procedure Halt; begin Runner.Stop; end; procedure g; begin Log.Warning('w'); Log.Message('never'); end;")]);
    rt.project.unit_keys.insert("{K}".into(), "u".into());
    rt.project.handlers = vec![("G".into(), Handler { event: "OnLogWarning".into(), name: "Halt".into(), moniker: "{K}Halt".into() })];
    let go = |name: &str, case: bool| {
        rt.log.start("p", name);
        let done = rt.begin_test(name, case).and_then(|_| rt.call(&rt.find_routine(None, name).unwrap(), vec![]).map(drop));
        let over = rt.end_test();
        rt.log.finish();
        (matches!(done, Err(Flow::Stop { all: true })), over, rt.log.results.borrow().last().unwrap().entries.iter().map(|e| e.text.clone()).collect::<Vec<_>>())
    };
    let (stopped, _, said) = go("g", false);
    assert!(stopped && said.contains(&"w".to_string()) && !said.iter().any(|s| s.contains("never")), "{said:?}");
}

#[test]
fn a_test_answers_an_event_and_folders_can_be_kept_out() {
    use crate::project::{Arg, KeywordTest, Kind, Named, Op};
    use openguitest_formats::events::Handler;
    let say = |arg| Op { kind: Kind::Message(0, vec![Named { name: "MessageText".into(), arg }]), wait: None, children: vec![] };
    let mut rt = runtime(&[("U", "procedure Shut(Sender; LogParams); begin LogParams.Locked := LogParams.Str = 'closed'; end; procedure f; begin end;")]);
    rt.project.unit_keys.insert("{K}".into(), "u".into());
    rt.project.keyword_keys.insert("{T}".into(), "Answer".into());
    // It is given only what it has.
    rt.project.keywords.insert("answer".into(), Rc::new(KeywordTest { name: "Answer".into(), tags: vec![], params: vec![("Other".into(), Value::str("x"))], variables: vec![], ops: vec![say(Arg::Value(Value::str("begun")))] }));
    // With the steps of the log: a group of steps does not have a folder there.
    let folder = |name: &str| [Op { kind: Kind::PushFolder(vec![Named { name: "MessageText".into(), arg: Arg::Value(Value::str(name)) }]), wait: None, children: vec![] }, say(Arg::Value(Value::str(name))), Op { kind: Kind::PopFolder, wait: None, children: vec![] }];
    rt.project.keywords.insert("t".into(), Rc::new(KeywordTest { name: "t".into(), tags: vec![], params: vec![], variables: vec![], ops: folder("open").into_iter().chain(folder("closed")).collect() }));
    rt.project.handlers = vec![
        ("G".into(), Handler { event: "OnStartTest".into(), name: "Answer".into(), moniker: "KDT\\{t}".into() }),
        ("G".into(), Handler { event: "OnLogCreateNode".into(), name: "Shut".into(), moniker: "{K}Shut".into() }),
    ];
    rt.log.start("p", "t");
    rt.begin_test("t", true).unwrap();
    crate::keyword::run_part(&rt, "t", vec![], crate::keyword::Part { from: &[], to: &[] }).unwrap();
    rt.end_test();
    rt.log.finish();
    let all = rt.log.results.borrow();
    let said: Vec<(&str, usize)> = all[0].entries.iter().map(|e| (e.text.as_str(), e.depth as usize)).collect();
    assert_eq!(said, [("begun", 0), ("open", 0), ("open", 1), ("closed", 0)]);
}

#[test]
fn files_and_links_go_with_the_results() {
    use openguitest_formats::events::Handler;
    let folder = std::env::temp_dir().join(format!("openguitest-attached-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (one, two) = (folder.join("one.txt"), folder.join("two.csv"));
    std::fs::write(&one, "1").unwrap();
    std::fs::write(&two, "2").unwrap();
    let script = format!("procedure Swap(Sender; LogParams; LogFileParams); begin if LogParams.Str = 'swap' then LogFileParams.SourceFileName := '{}'; if LogParams.Str = 'no' then LogParams.Locked := True; end;
function f; begin result := Log.File('{1}'); Log.File('{1}', 'swap', 'more'); Log.File('{1}', 'no'); try Log.File('Z:\\none.txt', 'lost'); except Log.Message(ExceptionMessage); end; Log.Link('https://example.com/a?b=1&c', 'page'); Log.Link('javascript:x'); end;", two.display(), one.display());
    let mut rt = runtime(&[("U", &script)]);
    rt.project.unit_keys.insert("{K}".into(), "u".into());
    rt.project.handlers = vec![("G".into(), Handler { event: "OnLogFile".into(), name: "Swap".into(), moniker: "{K}Swap".into() })];
    let results = folder.join("results");
    rt.log.formats.set("html,junit".parse().unwrap());
    rt.log.keep_pictures(crate::settings::Pictures::Errors, &results);
    rt.log.start("p", "t");
    let kept = rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).unwrap().text();
    rt.log.finish();
    // A copy: the first one may change.
    std::fs::write(&one, "changed").unwrap();
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "1");
    assert_eq!(std::fs::read_to_string(results.join("files/0-1.csv")).unwrap(), "2");
    rt.log.save(&results, "s").unwrap();
    let said: Vec<String> = rt.log.results.borrow()[0].entries.iter().map(|e| e.text.clone()).collect();
    assert!(said.len() == 5 && said[0] == "one.txt" && said[1] == "swap" && said[2].contains("'Z:\\none.txt' could not be kept") && said[3] == "page" && said[4] == "javascript:x", "{said:?}");
    let page = std::fs::read_to_string(results.join("report.html")).unwrap();
    assert!(page.contains("href=\"files/0-0.txt\"") && page.contains("href=\"https://example.com/a?b=1&amp;c\"") && !page.contains("href=\"javascript"));
    let junit = std::fs::read_to_string(results.join("junit.xml")).unwrap();
    assert!(junit.contains("files\\0-0.txt]]") && junit.contains("https://example.com/a?b=1&amp;c"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn what_goes_over_its_time_can_be_answered() {
    use openguitest_formats::events::Handler;
    let script = "var seen: string; var n: integer;
procedure Late(Sender; Params); begin seen := seen + Params.Source + ' ' + Params.Name + ';'; n := n + 1; if n > 2 then Params.Break := True; end;
function f; var i; begin for i := 1 to 20 do aqUtils.Delay(10); result := 'whole'; end;";
    let mut rt = runtime(&[("U", script)]);
    rt.project.unit_keys.insert("{K}".into(), "u".into());
    rt.project.handlers = vec![("G".into(), Handler { event: "OnTimeout".into(), name: "Late".into(), moniker: "{K}Late".into() })];
    let go = |name: &str, project: bool| {
        rt.log.start("p", name);
        rt.begin_test(name, false).unwrap();
        // It is already over: when it is looked at, it is seen.
        let limit = Some(std::time::Instant::now());
        rt.log.item.set(limit.filter(|_| !project));
        rt.log.project.set(limit.filter(|_| project));
        let done = rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).is_ok();
        rt.end_test();
        (done, rt.events.cut.get(), rt.events.closed.get(), rt.log.finish())
    };
    // It is an error in all of them, and without the break the test goes on, as in TestComplete.
    assert_eq!(go("patient", false), (true, false, false, 1));
    assert_eq!(go("patient", true), (true, false, false, 1));
    assert_eq!(go("one", false), (false, true, false, 1));
    assert_eq!(go("two", true), (false, true, true, 1));
    let seen = rt.eval(&crate::syntax::parse_expression("u.seen").unwrap()).unwrap().text();
    assert_eq!(seen, "Project patient;Project Suite p;Project one;Project Suite p;");
}

/// The sample that TestComplete 15.86 saved has the same shape as these.
#[test]
fn rows_are_gone_through_and_labels_are_jumped_to() {
    let folder = std::env::temp_dir().join(format!("openguitest-rows-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("people.csv"), "Name,Age\n\"Ana, P\",3\nLuis,4\nEva,5\n").unwrap();
    let run = |ops: &str| {
        let test = folder.join("T.tcKDTest");
        let code = |c: &str| format!(r#"<Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="{c}" /></Operation>"#);
        let ops = ops.replace("[row]", &code("Log.Message(KeywordTests.T.Variables.V.Value('Name') + VarToStr(KeywordTests.T.Variables.V.Value('Age')))")).replace("[a]", &code("Log.Message('a')")).replace("[b]", &code("Log.Message('b')"))
            .replace("[next]", &code("KeywordTests.T.Variables.N := KeywordTests.T.Variables.N + 1"))
            .replace("[go]", r#"<Operation Type="{6F092AB6-0}"><Data LabelName="Here" /></Operation>"#).replace("[here]", r#"<Operation Type="{F503A89E-0}"><Data Name="Here" /></Operation>"#)
            .replace("[loop]", r#"<Operation Type="{94838C49-0}"><Data VariableType="4" VariableName="V"><Records FromBegin="True" ToEnd="True" StartRecord="1" StopIndex="1" /></Data><Children>"#)
            .replace("[some]", r#"<Operation Type="{94838C49-0}"><Data VariableType="4" VariableName="V"><Records FromBegin="False" ToEnd="False" StartRecord="2" StopIndex="2" /></Data><Children>"#)
            .replace("[group]", r#"<Operation Type="{D993D251-0}"><Data GroupName="g" /><Children>"#).replace("[try]", r#"<Operation Type="{457A3880-0}"><Data /><Children>"#).replace("[finally]", r#"<Operation Type="{4B9A062D-0}"><Data /><Children>"#)
            .replace("[if]", r#"<Operation Type="{EEDC9229-0}"><Data><Root Type="1" Operator="4"><Left ParamType="{83D6F80C-0}" VariableType="4" VariableName="N" /><Right VarType="3" ValueType="1" ValueValue="3" /></Root></Data><Children>"#).replace("[end]", "</Children></Operation>");
        let text = format!(r#"<Root><TestData><Children>{ops}</Children></TestData><Variables><Items><Variable Name="N" Type="Integer"><DefValue IntValue="1" /></Variable><Variable Name="V" Type="DB Table" Local="False"><DefValue Kind="{{CE6E0605-AE4F-45D5-8174-7C99555F214B}}"><ConnectionInfo FileName="{}" UseOLEDB="False" Delimiters="," UniteDelimiters="False" HasColumnNames="True" TextQualifier="&quot;" /></DefValue></Variable></Items></Variables><Parameters /></Root>"#, folder.join("people.csv").display());
        std::fs::write(&test, text).unwrap();
        let mut rt = runtime(&[]);
        rt.project.keywords.insert("t".into(), Rc::new(crate::project::load_keyword("T", &test).unwrap()));
        rt.log.start("p", "t");
        let done = crate::keyword::run(&rt, "t", vec![]);
        rt.log.finish();
        let said = rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Message).map(|e| e.text.clone()).collect::<Vec<_>>().join(" ");
        match done {
            Ok(_) => said,
            Err(Flow::Error(m)) => format!("{said} !{m}"),
            Err(_) => "stopped".into(),
        }
    };
    assert_eq!(run("[loop][row][end][b]"), "Ana, P3 Luis4 Eva5 b");
    assert_eq!(run("[some][row][end][loop][a][end]"), "Luis4 a a a");
    // Out of a loop, over what is in between, and back.
    assert_eq!(run("[loop][row][go][end][a][here][b]"), "Ana, P3 b");
    assert_eq!(run("[here][a][next][if][go][end][b]"), "a a b");
    // Into a group, and out of a `Try`, without its `Finally`: it is what TestComplete does.
    assert_eq!(run("[go][a][group][b][here][b][end][a]"), "b a");
    assert_eq!(run("[try][go][a][end][finally][b][end][a][here][a]"), "a");
    // Inside of a condition and of a loop too: what is left of it is done once.
    assert_eq!(run("[go][if][a][here][b][end][a]"), "b a");
    assert_eq!(run("[go][loop][a][here][b][end][a]"), "b a");
    assert!(run("[a][go][b]").contains("there is no label 'Here'"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// A keyword test with these variables and steps: what it writes, and what has gone wrong.
fn keyword_test(folder: &std::path::Path, variables: &str, ops: &str) -> (Vec<(Level, String)>, Option<String>) {
    let test = folder.join("T.tcKDTest");
    std::fs::write(&test, format!("<Root><TestData><Children>{ops}</Children></TestData><Variables><Items>{variables}</Items></Variables><Parameters /></Root>")).unwrap();
    let mut rt = runtime(&[]);
    rt.config.auto_wait.set(std::time::Duration::ZERO);
    rt.project.keywords.insert("t".into(), Rc::new(crate::project::load_keyword("T", &test).unwrap()));
    rt.log.start("p", "t");
    let done = crate::keyword::run(&rt, "t", vec![]);
    rt.log.finish();
    let said = rt.log.results.borrow()[0].entries.iter().map(|e| (e.level, e.text.clone())).collect();
    (said, if let Err(Flow::Error(m)) = done { Some(m) } else { None })
}

const SAY_LAST: &str = r#"<Operation Type="{BFB3C418-0}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" ParamType="{D44DB91E-FD74-4F67-BE3D-951A1238A9AD}" /></Parameters></Data></Operation>"#;

/// What a test writes in the log is the same when it is a script, in every language.
fn a_test_is_the_same_as_a_script(python: bool) {
    use openguitest_formats::{keyword::KeywordTest, languages::{self, Language}, to_script, xml::Doc};
    let folder = std::env::temp_dir().join(format!("openguitest-to-script-{}-{python}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let say = |t: &str| format!(r#"<Operation Type="{{BFB3C418-0}}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" ValueType="6" ValueValue="{t}" /></Parameters></Data></Operation>"#);
    let own = r#"ParamType="{83D6F80C-4323-4034-92E3-FD2A65D2E6FC}" VariableType="4" VariableName="N""#;
    let n = format!(r#"<Operation Type="{{BFB3C418-0}}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" {own} /></Parameters></Data></Operation>"#);
    let turns = |from: i32, to: i32, by: i32, inside: &str| format!(r#"<Operation Type="{{60B8EBE8-0}}"><Data><Parameters><Parameter Name="Loop Variable" {own} /><Parameter Name="Start Value" ValueType="1" ValueValue="{from}" /><Parameter Name="End Value" ValueType="1" ValueValue="{to}" /><Parameter Name="Step" ValueType="1" ValueValue="{by}" /></Parameters></Data><Children>{inside}</Children></Operation>"#);
    let cond = |kind: &str, operator: i32, inside: &str| format!(r#"<Operation Type="{{{kind}-0}}"><Data><Root Type="1" Operator="{operator}"><Left {own} /><Right ValueType="1" ValueValue="5" /></Root></Data><Children>{inside}</Children></Operation>"#);
    let set = |code: &str| format!(r#"<Operation Type="{{6F20B0D8-0}}"><Data VariableType="4" VariableName="N"><Parameters><Parameter Name="NewValue" ParamType="{{2B146992-A675-4CF3-9B71-7EE4A1CA11B2}}" Expression="{code}" /></Parameters></Data></Operation>"#);
    let off = |step: String| step.replacen("</Data>", "<CommonData Disabled=\"True\" /></Data>", 1);
    let other = |inside: &str| format!(r#"<Operation Type="{{92F2155F-0}}"><Data /><Children>{inside}</Children></Operation>"#);
    let compare = r#"<Operation Type="{CDD7459C-0}"><Data><Parameters><Parameter Name="Property" ValueType="1" ValueValue="3" /><Parameter Name="Condition" ValueType="1" ValueValue="0" /><Parameter Name="Value" ValueType="1" ValueValue="3" /></Parameters></Data></Operation>"#;
    // To what the step before it gives, with something inside that gives another thing; and one that fails, with a condition of code.
    let give = r#"<Operation Type="{DCEB53DA-0}"><Data CodeExpression="aqConvert.StrToInt(SAID)" /></Operation>"#;
    let asked = turns(1, 77, 1, &(n.clone() + &give.replace("SAID", "0"))).replace(r#"ValueType="1" ValueValue="77""#, r#"ParamType="{D44DB91E-FD74-4F67-BE3D-951A1238A9AD}""#);
    let code = r#"<Operation Type="{EEDC9229-0}"><Data><Root Type="1" Operator="0"><Left ParamType="{2B146992-A675-4CF3-9B71-7EE4A1CA11B2}" Expression="KeywordTests.T.Variables.N &gt; 1" /><Right ValueType="7" ValueValue="True" /></Root></Data><Children>SAY</Children></Operation>"#.replace("SAY", &say("more than one"));
    let steps = [
        give.replace("SAID", "3"), asked, code, compare.replacen(r#"ValueValue="3""#, r#"ValueValue="4""#, 1),
        n.clone(), turns(1, 5, 2, &n), turns(3, 1, -1, &n), turns(1, 0, 1, &say("never")), set("KeywordTests.T.Variables.N + 2"), n.clone(),
        cond("EEDC9229", 0, &say("is five")), other(&say("is not five")), cond("BE98E2BD", 2, &(set("KeywordTests.T.Variables.N - 1") + &n)),
        cond("EEDC9229", 4, &say("is less")), other(&say("is not less")), off(say("off")), off(turns(1, 2, 1, &say("off"))), compare.into(), SAY_LAST.into(), say("it's \\ &quot;this&quot;"),
    ].concat();
    let variable = r#"<Variable Name="N" Type="Integer"><DefValue IntValue="7" /></Variable>"#;
    let (said, wrong) = keyword_test(&folder, variable, &steps);
    assert!(wrong.is_none() && said.len() > 12, "{said:?} {wrong:?}");
    let doc = Doc::open(&folder.join("T.tcKDTest")).unwrap();
    let test = KeywordTest::read(&doc).unwrap();
    for l in Language::ALL.into_iter().filter(|l| (*l == Some(Language::Python)) == python) {
        let made = to_script::write(&test, "T", "T", "U", l, &HashMap::new());
        assert!(made.left.is_empty(), "{:?}", made.left);
        let text = to_script::joined("", l, &made).unwrap();
        let rt = runtime_of(&[(&format!("U.{}", Language::ending(l)), &text)]);
        rt.log.start("p", "t");
        let done = rt.call(&rt.find_routine(Some("u"), "T").unwrap(), vec![]).map(|v| v.text());
        rt.log.finish();
        let now: Vec<(Level, String)> = rt.log.results.borrow()[0].entries.iter().map(|e| (e.level, e.text.clone())).collect();
        assert!(done.is_ok(), "{} {done:?}\n{text}", languages::Language::called(l));
        let low = |all: &[(Level, String)]| all.iter().map(|e| (e.0, e.1.to_lowercase())).collect::<Vec<_>>();
        assert_eq!(low(&now), low(&said), "{}\n{text}", languages::Language::called(l));
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_test_as_a_script_writes_the_same() {
    a_test_is_the_same_as_a_script(false);
}

#[test]
#[ignore = "needs Python"]
fn a_test_as_a_script_of_python_writes_the_same() {
    a_test_is_the_same_as_a_script(true);
}

/// With a table that was never filled, any control would be right: it is an error, that says why.
#[test]
fn a_table_with_nothing_is_not_right() {
    let file = std::env::temp_dir().join(format!("openguitest-nothing-{}.tcTbl", std::process::id()));
    std::fs::write(&file, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{F1D3EE30-C2A8-4AFF-801C-1D39E2C902F0}\" version=\"14.0\" />").unwrap();
    let mut rt = runtime(&[("U", "function f; begin result := Tables.Empty.Check; end;")]);
    rt.project.tables.insert("empty".into(), file.clone());
    let done = rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).map(|v| v.text());
    assert!(matches!(&done, Err(Flow::Error(e)) if e.contains("there is nothing to compare with")), "{done:?}");
    std::fs::remove_file(file).unwrap();
}

/// A decimal that is not a number is kept in a step as Windows writes it.
#[test]
fn a_step_has_what_is_not_a_number() {
    let folder = std::env::temp_dir().join(format!("openguitest-nan-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (written, said) in [("-nan(ind)", "-nan(ind)"), ("-inf", "-inf"), ("2.5", "2,5")] {
        let step = format!(r#"<Operation Type="{{BFB3C418-0}}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" VarType="5" ValueType="3" ValueValue="{written}" /></Parameters></Data></Operation>"#);
        assert_eq!(keyword_test(&folder, "", &step).0[0].1, said);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// That something does not exist is only met when it has been looked for: a name that is wrong, or an expression that fails, is an error of the test.
#[test]
fn a_wrong_name_is_not_something_that_does_not_exist() {
    let folder = std::env::temp_dir().join(format!("openguitest-missing-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let say = r#"<Operation Type="{BFB3C418-0}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" ValueType="6" ValueValue="done" /></Parameters></Data></Operation>"#;
    let run = |mode: &str, code: &str| keyword_test(&folder, "", &format!(r#"<Operation Type="{{A41774FA-0}}"><Data CheckMode="{{{mode}-0}}"><ObjectSyntax Code="{code}" /></Data><Children>{say}</Children></Operation>"#));
    let not_exists = "73E6B7BF";
    // A program that nobody has opened is not there.
    let there = run(not_exists, "Sys.Process('openguitest-nothing').Window('A')");
    assert!(there.1.is_none() && there.0.len() == 1 && there.0[0].1 == "done", "{there:?}");
    for wrong in ["Aliases.Mispelled.Main", "Sys.Process(aqConvert.StrToInt('x'))"] {
        let r = run(not_exists, wrong);
        assert!(r.1.is_some() && r.0.iter().all(|e| e.1 != "done"), "{wrong}: {r:?}");
    }
    // Whether it is seen, or enabled, cannot be asked of what is not there: neither its `Else` nor what follows is run.
    let other = format!(r#"<Operation Type="{{92F2155F-0}}"><Data /><Children>{say}</Children></Operation>{say}"#);
    for mode in ["C0FB15D7", "0C953BA0", "D20EFEF6", "6AAAB843"] {
        for code in ["Sys.Process('openguitest-nothing').Window('A')", "Sys.WaitProcess('openguitest-nothing', 0)", "Aliases.Mispelled.Main"] {
            let r = keyword_test(&folder, "", &format!(r#"<Operation Type="{{A41774FA-0}}"><Data CheckMode="{{{mode}-0}}"><ObjectSyntax Code="{code}" /></Data><Children>{say}</Children></Operation>{other}"#));
            assert!(r.1.is_some() && r.0.iter().all(|e| e.1 != "done"), "{mode} {code}: {r:?}");
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// It repeats what it has inside, and nobody knows in which time it is: TestComplete writes it so when no variable is chosen.
#[test]
fn a_loop_without_a_variable_repeats() {
    let folder = std::env::temp_dir().join(format!("openguitest-loop-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let say = r#"<Operation Type="{BFB3C418-0}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" ValueType="6" ValueValue="once more" /></Parameters></Data></Operation>"#;
    let number = |name: &str, n: i32| format!(r#"<Parameter Name="{name}" DefVarType="0" VarType="3" ValueType="1" ValueValue="{n}" />"#);
    let r = keyword_test(&folder, "", &format!(r#"<Operation Type="{{60B8EBE8-0}}"><Data><Parameters><Parameter Name="Loop Variable" DefVarType="0" ParamType="{{83D6F80C-4323-4034-92E3-FD2A65D2E6FC}}" VariableType="0" VariableName=""><Restrictions><PermittedType Key="{{83D6F80C-4323-4034-92E3-FD2A65D2E6FC}}" /></Restrictions></Parameter>{}{}{}</Parameters></Data><Children>{say}</Children></Operation>"#,
        number("Start Value", 0), number("End Value", 2), number("Step", 1)));
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(r.1.is_none() && r.0.iter().filter(|e| e.1 == "once more").count() == 3, "{r:?}");
}

/// The others run, and the test is never right.
#[test]
fn a_step_that_is_not_known_does_not_take_the_others_away() {
    let folder = std::env::temp_dir().join(format!("openguitest-unknown-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let say = |t: &str| format!(r#"<Operation Type="{{BFB3C418-0}}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" ValueType="6" ValueValue="{t}" /></Parameters></Data></Operation>"#);
    let code = |c: &str| format!(r#"<Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="{c}" /></Operation>"#);
    let odd = |inside: &str| format!(r#"<Operation Type="{{12345678-0}}"><Data /><Children>{inside}</Children></Operation>"#);
    let other = format!(r#"<Operation Type="{{92F2155F-0}}"><Data /><Children>{}</Children></Operation>"#, say("else"));
    let texts = |r: &(Vec<(Level, String)>, Option<String>)| r.0.iter().map(|e| format!("{:?} {}", e.0, e.1)).collect::<Vec<_>>();
    let r = keyword_test(&folder, "", &(say("before") + &odd("") + &say("after")));
    assert_eq!((texts(&r), &r.1), (["Message before", "Error unknown kind of step {12345678-0}: it has not been run", "Message after"].map(String::from).to_vec(), &None));
    // What it has inside is not run, even if it cannot be read, nor the Else that depended on it.
    let r = keyword_test(&folder, "", &(odd(&(say("in") + &code("a := := 1") + &odd(&say("deeper")))) + &other + &say("after")));
    assert_eq!((texts(&r), &r.1), (["Error unknown kind of step {12345678-0}: it has not been run, nor the 4 steps inside it, nor its Else", "Message after"].map(String::from).to_vec(), &None));
    let check = r#"<Operation Type="{A41774FA-0}"><Data CheckMode="{99999999-0}"><ObjectSyntax Code="Aliases.App" /></Data><Children /></Operation>"#;
    let r = keyword_test(&folder, "", &(check.to_string() + &other));
    assert_eq!((texts(&r), &r.1), (vec!["Error unknown check of an object: it has not been run, nor its Else".to_string()], &None));
    // One of a plug-in is said by its name.
    let r = keyword_test(&folder, "", r#"<Operation Moniker="Company|Odd step"><Data /></Operation>"#);
    assert!(r.0[0].1.contains("Company|Odd step"), "{r:?}");
    // The last result of an earlier step does not pass for that of this one, until another step leaves its own.
    let r = keyword_test(&folder, "", &(code("IntToStr(2)") + &odd("") + SAY_LAST + &say("after")));
    assert!(r.0.len() == 1 && r.1.as_ref().is_some_and(|m| m.contains("the last result is not known")), "{r:?}");
    let r = keyword_test(&folder, "", &(odd("") + &code("IntToStr(2)") + SAY_LAST));
    assert_eq!((texts(&r)[1..].to_vec(), &r.1), (vec!["Message 2".to_string()], &None));
    // Nor is it hidden by a Try or by a log that is turned off.
    let r = keyword_test(&folder, "", &format!(r#"{}<Operation Type="{{457A3880-0}}"><Data /><Children>{}</Children></Operation>{}"#, code("Log.Enabled := False"), odd(""), say("off")));
    assert_eq!((r.0.iter().map(|e| e.0).collect::<Vec<_>>(), &r.1), (vec![Level::Error], &None));
    // A label inside of it is not reached, and a disabled one does nothing.
    let label = r#"<Operation Type="{F503A89E-0}"><Data Name="here" /></Operation>"#;
    let r = keyword_test(&folder, "", &(r#"<Operation Type="{6F092AB6-0}"><Data LabelName="here" /></Operation>"#.to_string() + &odd(label)));
    assert!(r.1.as_ref().is_some_and(|m| m.contains("there is no label")), "{r:?}");
    let r = keyword_test(&folder, "", &(odd(&say("in")).replace("<Data />", r#"<Data><CommonData Disabled="True" /></Data>"#) + &say("after")));
    assert_eq!((texts(&r), &r.1), (vec!["Message after".to_string()], &None));
    // «On error» counts as with any other error, and a test cannot begin inside of it.
    let mut rt = runtime(&[]);
    std::fs::write(folder.join("T.tcKDTest"), format!("<Root><TestData><Children>{}{}</Children></TestData><Variables><Items /></Variables><Parameters /></Root>", odd(&say("in")), say("after"))).unwrap();
    rt.project.keywords.insert("t".into(), Rc::new(crate::project::load_keyword("T", &folder.join("T.tcKDTest")).unwrap()));
    rt.log.start("p", "t");
    rt.log.stops.set(true);
    assert!(matches!(crate::keyword::run(&rt, "t", vec![]), Err(Flow::Stop { all: false })));
    assert_eq!(rt.log.results.borrow()[0].entries.len(), 1);
    assert!(matches!(crate::keyword::run_part(&rt, "t", vec![], crate::keyword::Part { from: &[0, 0], to: &[] }), Err(Flow::Error(m)) if m.contains("not run")));
    std::fs::remove_dir_all(folder).unwrap();
}

/// It is said before running anything too.
#[test]
fn check_says_which_steps_are_not_known() {
    let dir = small_suite("looked-over", "", "");
    let suite = [dir.join("S/S.pjs")];
    let before = crate::check::findings(&suite).unwrap().0;
    let test = dir.join("P/K/First.tcKDTest");
    let text = std::fs::read_to_string(&test).unwrap();
    std::fs::write(&test, text.replacen("<Children>", r#"<Children><Operation Type="{12345678-0}"><Data /></Operation>"#, 1)).unwrap();
    let after = crate::check::findings(&suite).unwrap().0;
    let new: Vec<_> = after.iter().filter(|p| !before.contains(p)).collect();
    assert!(new.len() == 1 && new[0].contains("unknown kind of step {12345678-0}") && new[0].contains("used by First"), "{after:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// The same that Studio says of them.
#[test]
fn check_says_which_steps_of_the_scenarios_have_no_function() {
    let dir = std::env::temp_dir().join(format!("openguitest-answers-{}", std::process::id()));
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/CoffeeShop");
    fn copy(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().map(|e| e.unwrap()) {
            let to = to.join(e.file_name());
            if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).map(|_| ()).unwrap() }
        }
    }
    copy(&from.join("Till"), &dir.join("Till"));
    let project = [dir.join("Till/Till.mds")];
    let orders = dir.join("Till/Scenarios/Orders.feature");
    assert_eq!(crate::check::findings(&project).unwrap().0, Vec::<String>::new());
    let text = std::fs::read_to_string(&orders).unwrap();
    std::fs::write(&orders, text.trim_end().to_string() + "\n\n  Scenario: Nobody\n    Given something that nobody does\n").unwrap();
    let line = std::fs::read_to_string(&orders).unwrap().lines().count();
    let (problems, warnings) = crate::check::findings(&project).unwrap();
    let said = format!("Till: Orders, line {line}: no function answers 'Given something that nobody does'");
    assert!(problems == [said.clone()], "{problems:?} {warnings:?}");
    // Two functions for it, in the script that already has some.
    let script = std::fs::read_dir(dir.join("Till/Script")).unwrap().map(|e| e.unwrap().path()).find(|p| std::fs::read_to_string(p).is_ok_and(|t| t.lines().any(openguitest_formats::gherkin::begins))).unwrap();
    let code = std::fs::read_to_string(&script).unwrap();
    let with = |more: &str| {
        std::fs::write(&script, format!("{code}\n{more}\n")).unwrap();
        crate::check::findings(&project).unwrap()
    };
    let twice = with("Given(\"something that nobody does\", function () {});\nGiven(\"something that .* does\", function () {});").0;
    assert!(twice.len() == 1 && twice[0].contains("2 functions answer"), "{twice:?}");
    assert!(with("Given(\"something that nobody does\", function () {});").0.is_empty());
    // One whose text is made while it runs may be the one that is missing.
    let (problems, warnings) = with("Given(text, function () {});");
    assert!(problems.is_empty() && warnings.iter().any(|w| w.contains("whose text can be read")), "{problems:?} {warnings:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Each run of a test begins at the first row, and not where the one before got to. The rows are not asked for again unless the test does it.
#[test]
fn the_rows_of_a_file_begin_again_in_each_run() {
    let folder = std::env::temp_dir().join(format!("openguitest-again-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("people.csv");
    std::fs::write(&file, "Name\nAna\nLuis\n").unwrap();
    let code = |c: &str| format!(r#"<Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="{c}" /></Operation>"#);
    let row = code("Log.Message(VarToStr(KeywordTests.T.Variables.V.IsEOF) + KeywordTests.T.Variables.V.Value('Name'))") + &code("KeywordTests.T.Variables.V.Next");
    let text = format!(r#"<Root><TestData><Children>{row}{row}{}</Children></TestData><Variables><Items><Variable Name="V" Type="DB Table" Local="False"><DefValue Kind="{{CE6E0605-AE4F-45D5-8174-7C99555F214B}}"><ConnectionInfo FileName="{}" Delimiters="," HasColumnNames="True" /></DefValue></Variable></Items></Variables><Parameters /></Root>"#,
        code("Log.Message(KeywordTests.T.Variables.V.IsEOF)"), file.display());
    std::fs::write(folder.join("T.tcKDTest"), text).unwrap();
    let mut rt = runtime(&[]);
    rt.project.keywords.insert("t".into(), Rc::new(crate::project::load_keyword("T", &folder.join("T.tcKDTest")).unwrap()));
    rt.log.start("p", "t");
    crate::keyword::run(&rt, "t", vec![]).unwrap();
    std::fs::remove_file(&file).unwrap();
    crate::keyword::run(&rt, "t", vec![]).unwrap();
    rt.log.finish();
    let said: Vec<String> = rt.log.results.borrow()[0].entries.iter().filter(|e| e.level == Level::Message).map(|e| e.text.to_lowercase()).collect();
    assert_eq!(said, ["falseana", "falseluis", "true"].repeat(2));
    std::fs::remove_dir_all(folder).unwrap();
}

/// A table that has its rows in the test: the loop did nothing, and the test was right. In the older versions, it was not taken as a table.
#[test]
fn rows_come_from_the_variable_itself() {
    let folder = std::env::temp_dir().join(format!("openguitest-inside-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let code = |c: &str| format!(r#"<Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="{c}" /></Operation>"#);
    let each = format!(r#"<Operation Type="{{94838C49-0}}"><Data VariableType="4" VariableName="V"><Records FromBegin="True" ToEnd="True" StartRecord="1" StopIndex="1" /></Data><Children>{}</Children></Operation>"#,
        code("Log.Message(KeywordTests.T.Variables.V.Value('Name') + VarToStr(KeywordTests.T.Variables.V.Value('Age')))"));
    let ops = each.clone() + &code("KeywordTests.T.Variables.V.Item('Name', 0) := 'Eva'") + &each;
    for (kind, names) in [("Table", ["Ann", "Bob"]), ("{4AD4881B-176C-4C96-8288-FBBB7E3D1FE3}", ["41006E006E00", "42006F006200"])] {
        let variable = format!(r#"<Variable Name="V" Type="{kind}" Local="False"><DefValue RowCount="2" ColumnCount="2"><Columns ColumnName0="Name" ColumnName1="Age" /><Row No="0" Cell0="{}" Cell1Type="3" Cell1="30" /><Row No="1" Cell0="{}" Cell1Type="3" Cell1="7" /></DefValue></Variable>"#, names[0], names[1]);
        let r = keyword_test(&folder, &variable, &ops);
        assert_eq!((r.0.iter().map(|e| e.1.as_str()).collect::<Vec<_>>(), &r.1), (vec!["Ann30", "Bob7", "Eva30", "Bob7"], &None), "{kind}");
        // A type that is not known is said, once.
        let r = keyword_test(&folder, &variable.replace("Cell1Type=\"3\"", "Cell1Type=\"7\""), &each);
        let warned: Vec<_> = r.0.iter().filter(|e| e.0 == Level::Warning).collect();
        assert!(warned.len() == 1 && warned[0].1.contains("table V") && warned[0].1.contains("7 in Age"), "{r:?}");
        let _ = keyword_test(&folder, &variable, &ops);
        // A cell that is not written is an empty text, and not nothing. What a script changes while the test does not run is there when it runs, and not in the value of its file.
        let cells = code("Log.Message(IntToStr(VarType(KeywordTests.T.Variables.V.Item('Age', 0))) + IntToStr(VarType(KeywordTests.T.Variables.V.Item('Age', 1))))");
        let r = keyword_test(&folder, &variable.replace(" Cell1Type=\"3\" Cell1=\"30\"", "").replace("Cell1Type=\"3\" Cell1=\"7\"", "Cell1Type=\"0\""), &cells);
        assert_eq!((r.0.iter().map(|e| e.1.as_str()).collect::<Vec<_>>(), &r.1), (vec!["80"], &None));
        let _ = keyword_test(&folder, &variable, &cells);
        let mut rt = runtime(&[("U", "function f; var v; begin v := KeywordTests.T.Variables; v.V.Item('Name', 0) := 'Eva'; v.GetVariableDefaultValue('V').Item('Name', 1) := 'Zoe';
            result := v.V.Item('Name', 0) + v.GetVariableDefaultValue('v').Item('Name', 0) + v.GetVariableDefaultValue(0).Item('Name', 1) + v.V.Item('Name', 1); end;
            procedure g; begin KeywordTests.T.Variables.GetVariableDefaultValue('None'); end;
            function h; begin Project.Variables.V.Item('Name', 0) := 'Eva'; result := Project.Variables.V.Item('Name', 0) + Project.Variables.GetVariableDefaultValue('V').Item('Name', 0); end;")]);
        rt.project.keywords.insert("t".into(), Rc::new(crate::project::load_keyword("T", &folder.join("T.tcKDTest")).unwrap()));
        let own = crate::project::load_keyword("T", &folder.join("T.tcKDTest")).unwrap().variables;
        rt.variables.borrow_mut().insert("v".into(), own[0].1.clone());
        rt.project.variables = own;
        let call = |name: &str| rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text());
        assert_eq!((call("f").unwrap(), call("h").unwrap(), call("g").is_err()), ("EvaAnnBobBob".into(), "EvaAnn".into(), true));
        // What a run changes in it is not there in the next one.
        let test = crate::project::load_keyword("T", &folder.join("T.tcKDTest")).unwrap();
        let first = |v: &Value| if let Value::Obj(o) = v { o.invoke(&runtime(&[]), "Item", &[Value::str("Name"), Value::Int(0)]).unwrap().text() } else { String::new() };
        let Value::Obj(mine) = crate::data::begun(&test.variables[0].1) else { panic!() };
        mine.assign(&runtime(&[]), "Item", &[Value::str("Name"), Value::Int(0)], Value::str("Eva")).unwrap();
        assert_eq!((first(&Value::Obj(mine)), first(&test.variables[0].1)), ("Eva".into(), "Ann".into()));
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// A loop goes through all the rows that a table says, also those that are not written. One that says what cannot be true fails: with fewer rows the test would be right.
#[test]
fn a_loop_has_all_the_rows_that_the_table_says() {
    let folder = std::env::temp_dir().join(format!("openguitest-sizes-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let code = |c: &str| format!(r#"<Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="{c}" /></Operation>"#);
    let each = format!(r#"<Operation Type="{{94838C49-0}}"><Data VariableType="4" VariableName="V"><Records FromBegin="True" ToEnd="True" StartRecord="1" StopIndex="1" /></Data><Children>{}</Children></Operation>"#,
        code("KeywordTests.T.Variables.N := KeywordTests.T.Variables.N + 1"));
    let ops = each + &code("Log.Message(IntToStr(KeywordTests.T.Variables.N))");
    let table = |high: &str, no: &str| format!(r#"<Variable Name="N" Type="Integer" Local="False"><DefValue IntValue="0" /></Variable><Variable Name="V" Type="Table" Local="False"><DefValue RowCount="{high}" ColumnCount="10"><Columns /><Row No="{no}" Cell0="a" /></DefValue></Variable>"#);
    let r = keyword_test(&folder, &table("500", "3"), &ops);
    assert_eq!((r.0.iter().map(|e| e.1.as_str()).collect::<Vec<_>>(), &r.1), (vec!["500"], &None));
    for (high, no) in [("150000", "0"), ("2", "7")] {
        let r = keyword_test(&folder, &table(high, no), &ops);
        assert!(r.1.as_ref().is_some_and(|e| e.contains("the table V is not right")), "{r:?}");
    }
    // `check` says it before.
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../formats/tests/fixture/converted12/Tea.mds");
    let text = std::fs::read_to_string(from).unwrap().replace("<Variable Name=\"Kind\"", &format!("{}<Variable Name=\"Kind\"", table("150000", "0")));
    let project = folder.join("Tea.mds");
    std::fs::write(&project, text).unwrap();
    let found = crate::check::findings(&[project]).unwrap().0;
    assert!(found.iter().any(|f| f.contains("Tea: the table V is not right")), "{found:?}");
    std::fs::remove_dir_all(folder).unwrap();
}

/// As TestComplete 15.86 takes them from the same files: numbers of Excel are decimals, dates are dates and what is empty is Null.
#[test]
fn rows_come_from_excel_and_from_a_database() {
    let folder = std::env::temp_dir().join(format!("openguitest-tables-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let book = folder.join("people.xlsx");
    let s = |t: &str| Value::str(t);
    let cells = [(1, 1, s("Name")), (1, 2, s("Age")), (1, 3, s("Mixed")), (2, 1, s("Ann")), (2, 2, Value::Int(30)), (2, 3, Value::Float(1.5)), (3, 1, s("Bob")), (3, 3, s("x"))];
    crate::workbook::write(&book, &book, Some("People"), &cells, true).unwrap();
    let variable = |name: &str, kind: &str, info: &str| format!(r#"<Variable Name="{name}" Type="DB Table" Local="False"><DefValue Kind="{kind}"><ConnectionInfo {info} /></DefValue></Variable>"#);
    let excel = "{94ACFE87-8AC5-4220-8268-52323FBEB9FB}";
    let sheet = |file: &str, header: &str| variable("V", excel, &format!(r#"FileName="{}" Table="People$" HasColumnNames="{header}""#, folder.join(file).display()));
    let of = |c: &str| format!(r#"<Operation Type="{{BFB3C418-0}}"><Data MessageType="0"><Parameters><Parameter Name="MessageText" ParamType="{{874735FC-322E-4380-A0DD-AB0206EE8AA0}}" VariableType="4" VariableName="V" ColumnName="{c}" /></Parameters></Data></Operation>"#);
    let kind = |c: &str| format!(r#"<Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="Log.Message(IntToStr(VarType(KeywordTests.T.Variables.V.Value('{c}'))))" /></Operation>"#);
    let each = |ops: &str| format!(r#"<Operation Type="{{94838C49-0}}"><Data VariableType="4" VariableName="V"><Records FromBegin="True" ToEnd="True" StartRecord="1" StopIndex="1" /></Data><Children>{ops}</Children></Operation>"#);
    let texts = |r: &(Vec<(Level, String)>, Option<String>)| r.0.iter().map(|e| e.1.clone()).collect::<Vec<_>>();
    let all = of("Name") + &each(&(of("Name") + &of("Age") + &kind("Age") + &of("Mixed") + &kind("Mixed")));
    let r = keyword_test(&folder, &sheet("people.xlsx", "True"), &all);
    assert_eq!((texts(&r), &r.1), (["Ann", "Ann", "30", "5", "1,5", "8", "Bob", "", "1", "x", "8"].map(String::from).to_vec(), &None));
    let r = keyword_test(&folder, &sheet("people.xlsx", "False"), &each(&of("F1")));
    assert_eq!(texts(&r), ["Name", "Ann", "Bob"]);
    // The older versions wrote its type in another way: it was not taken as data, and the loop failed without saying why.
    let r = keyword_test(&folder, &sheet("people.xlsx", "True").replace("DB Table", "{8ECBD24A-6DA1-4476-A473-EE3A52F06A83}"), &each(&of("Name")));
    assert_eq!((texts(&r), &r.1), (vec!["Ann".to_string(), "Bob".into()], &None));
    // After the last one there is no row, and what is not there is said.
    for (variables, ops, why) in [
        (sheet("people.xlsx", "True"), each("") + &of("Name"), "has no row"), (sheet("people.xlsx", "True"), of("Lost"), "there is no column 'Lost'"),
        (sheet("lost.xlsx", "True"), each(""), "the rows of the variable 'V' cannot be read: the file "), (sheet("lost.xlsx", "True"), of("Name"), "lost.xlsx does not exist"),
        (variable("V", "{CE6E0605-AE4F-45D5-8174-7C99555F214B}", r#"FileName="C:\Nowhere\lost.csv" Delimiters="," HasColumnNames="True""#), each(""), r"variable 'V' cannot be read: the file C:\Nowhere\lost.csv does not exist"),
        (variable("V", "{E41F84FB-BBB7-46FA-9587-43A7135BCA8D}", r#"ConnectionString="Provider=Any;Data Source=C:\Nowhere\lost.mdb;Mode=Read" Table="T""#), each(""), r"variable 'V' cannot be read: the file C:\Nowhere\lost.mdb does not exist"),
        (r#"<Variable Name="V" Type="Integer"><DefValue IntValue="1" /></Variable>"#.into(), each(""), "needs a variable that is a table, and 'V' is not"), (variable("V", excel, r#"FileName="a.xls" Table="A$" HasColumnNames="True" Secret="x""#), each(""), "not known here: Secret"),
        (r#"<Variable Name="V" Type="DB Table" Local="False"><DefValue /></Variable>"#.into(), each(""), "not said where"),
    ] {
        let r = keyword_test(&folder, &variables, &ops);
        assert!(r.1.as_ref().is_some_and(|m| m.contains(why)), "{why}: {r:?}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// What each `Catch` leaves, as TestComplete 15.86 did.
#[test]
fn a_catch_leaves_what_it_is_asked_for() {
    let folder = std::env::temp_dir().join(format!("openguitest-caught-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let left = |kind: &str| {
        let ops = format!(r#"<Operation Type="{{457A3880-0}}"><Data /><Children><Operation Type="{{DCEB53DA-0}}"><Data CodeExpression="Project.Variables.Lost" /></Operation></Children></Operation><Operation Type="{{DA0842B1-0}}"><Data{kind} /><Children>{SAY_LAST}</Children></Operation>"#);
        let (said, wrong) = keyword_test(&folder, "", &ops);
        assert!(wrong.is_none());
        said.last().unwrap().1.clone()
    };
    let what = "An error occurred while executing the code snippet: the project variable 'Lost' does not exist";
    assert_eq!((left(""), left(r#" CatchLastResultType="1""#), left(r#" CatchLastResultType="0""#)), (what.into(), what.into(), "-2147418113".into()));
    assert_eq!(left(r#" CatchLastResultType="2""#), format!("Exception(-2147418113) \n{what}"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// A program is found by several of its properties, and what is not found ends the test unless it is caught.
#[test]
fn objects_are_looked_for_by_their_properties() {
    let folder = std::env::temp_dir().join(format!("openguitest-found-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    use crate::process::pretended::{self, One};
    let (own, exe) = ("finding", r"C:\f\finding.exe");
    pretended::open(&[One { pid: 5, name: "another", path: r"C:\another.exe" }, One { pid: 11, name: "finding", path: exe }]);
    let find = |wanted: &[(&str, &str)], action: &str| {
        let list: String = wanted.iter().map(|(n, v)| format!(r#"<Item Name="{n}" Value="{v}" />"#)).collect();
        format!(r#"<Operation Type="{{1C967ED8-0}}"><Data Action="{action}" InvokeKind="1"><ObjectSyntax Code="Sys" /><PropertyList>{list}</PropertyList></Data></Operation>"#)
    };
    let upper = own.to_uppercase();
    let r = keyword_test(&folder, "", &(find(&[("ProcessName", &upper), ("Index", "1"), ("ProcessType", "x*")], "Path") + SAY_LAST));
    assert!(r.1.is_none() && r.0.last().unwrap().1.eq_ignore_ascii_case(exe), "{r:?}");
    for wanted in [[("ProcessName", own), ("Index", "2")], [("ProcessName", own), ("NoSuch", "x")]] {
        let r = keyword_test(&folder, "", &(find(&wanted, "Exists") + SAY_LAST));
        assert!(r.0.is_empty() && r.1.as_ref().is_some_and(|m| m.contains("has nothing with ProcessName")), "{r:?}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// What a step without anything on the screen leaves, and what it writes in the log.
fn plain_step(rt: &Runtime, id: &str, args: &[(&str, Value)]) -> (Value, Vec<String>) {
    let near = openguitest_formats::steps::Near { file: Some("book".into()), pdf: Some("book".into()), ..Default::default() };
    let text = openguitest_formats::steps::create(id, &near).unwrap();
    let file = std::env::temp_dir().join(format!("openguitest-one-{id}-{}.tcKDTest", std::process::id()));
    std::fs::write(&file, format!("<Root><TestData><Children>{text}</Children></TestData><Parameters /></Root>")).unwrap();
    let test = crate::project::load_keyword("T", &file).unwrap();
    std::fs::remove_file(file).unwrap();
    let crate::project::Kind::Plain(what, own) = &test.ops[0].kind else { panic!("{id}") };
    // With the values of the template, and these over them.
    let mut all: Vec<(&str, Value)> = own.iter().map(|a| (a.name.as_str(), match &a.arg { crate::project::Arg::Value(v) => v.clone(), _ => Value::Empty })).collect();
    for (n, v) in args {
        match all.iter_mut().find(|a| a.0 == *n) {
            Some(a) => a.1 = v.clone(),
            None => all.push((n, v.clone())),
        }
    }
    rt.log.start("p", id);
    // What ends the test, as one more line.
    let (v, lost) = match crate::steps::run(rt, what, all) {
        Ok(v) => (v, None),
        Err(Flow::Error(m)) => (Value::Empty, Some(format!("Ends {m}"))),
        Err(_) => panic!("{id}"),
    };
    rt.log.finish();
    let said: Vec<String> = rt.log.results.borrow().last().unwrap().entries.iter().map(|e| format!("{:?} {}", e.level, e.text)).chain(lost).collect();
    (v, said)
}

#[test]
fn files_and_workbooks_have_their_steps() {
    let folder = std::env::temp_dir().join(format!("openguitest-plain-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let at = |n: &str| Value::str(folder.join(n).to_string_lossy());
    let mut rt = runtime(&[]);
    let s = |t: &str| Value::str(t);
    // As binary, only what has been read in that way.
    std::fs::write(folder.join("t.bin"), [0, 0xf1, 98, 0xff, 99, 97]).unwrap();
    plain_step(&rt, "load-file", &[("FileName", at("t.bin")), ("Encoding", Value::Int(3))]);
    for (encoding, size) in [(0, 6), (1, 14), (2, 12), (3, 6)] {
        let text = if encoding == 3 { "\u{0}ñb\u{ff}ca" } else { "año €1" };
        let (done, said) = plain_step(&rt, "save-file", &[("FileName", at("t.txt")), ("Content", s(text)), ("Encoding", Value::Int(encoding))]);
        assert!(matches!(done, Value::Bool(true)) && said.is_empty() && std::fs::metadata(folder.join("t.txt")).unwrap().len() == size, "{encoding}");
        assert_eq!(plain_step(&rt, "load-file", &[("FileName", at("t.txt")), ("Encoding", Value::Int(encoding))]).0.text(), text);
    }
    // What goes wrong is said, and the test goes on.
    let (done, said) = plain_step(&rt, "save-file", &[("FileName", at("none/t.txt")), ("Content", s("x"))]);
    assert!(matches!(done, Value::Bool(false)) && said.len() == 1 && said[0].starts_with("Error"), "{said:?}");
    assert!(plain_step(&rt, "load-file", &[("FileName", at("lost.txt"))]).1[0].starts_with("Ends"));
    // As TestComplete: what the step says goes before what the file is.
    std::fs::write(folder.join("utf8.txt"), "ñ").unwrap();
    assert_eq!(["0", "2"].map(|e| plain_step(&rt, "load-file", &[("FileName", at("utf8.txt")), ("Encoding", s(e))]).0.text()), ["Ã±", "ñ"]);

    std::fs::write(folder.join("a"), "abc").unwrap();
    std::fs::write(folder.join("b"), "abd").unwrap();
    let compared = |more: &[(&str, Value)]| {
        let (v, said) = plain_step(&rt, "compare-files", &[&[("File1", at("a")), ("File2", at("b"))], more].concat());
        (v.text(), said.first().map(|l| l.split(' ').next().unwrap().to_string()).unwrap_or_default())
    };
    let t = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(compared(&[]), t("False", "Warning"));
    assert_eq!(compared(&[("MessageType", Value::Int(3))]), t("False", "Error"));
    assert_eq!(compared(&[("ReportDifference", Value::Bool(false))]), t("False", ""));
    assert_eq!(compared(&[("HashValue", Value::Int(1))]), t("False", "Warning"));
    // The number is that of TestComplete, that says nothing when it is allowed.
    assert_eq!(compared(&[("HashValue", Value::Int(-1_424_388_927))]), t("True", ""));
    let hash = |a: &str, b: &str| crate::keyword::files(&rt, "CalculateHashValue", &[at(a), at(b)]).unwrap().unwrap().to_int().unwrap();
    assert_eq!((hash("a", "b"), hash("a", "a")), (-1_424_388_927, 31i32.wrapping_pow(3).wrapping_mul(96354).wrapping_add(96354).into()));
    assert_eq!(compared(&[("File2", at("a"))]), t("True", "Message"));

    // The file and the sheet are made with their first row.
    let row = |values: &[(&str, Value)]| plain_step(&rt, "excel-row", &[&[("FileName", at("b.xlsx")), ("Sheet", s("People"))], values].concat());
    assert!(matches!(row(&[("ColumnA", s("Ana")), ("ColumnC", Value::Int(3))]).0, Value::Bool(true)));
    row(&[("ColumnA", s("Luis"))]);
    let cell = |c: &str| plain_step(&rt, "excel-read", &[("FileName", at("b.xlsx")), ("Cell", s(c))]).0;
    assert_eq!((cell("People!A2").text(), cell("People!C1").text(), cell("People!Z9").text()), ("Luis".into(), "3".into(), String::new()));
    assert!(matches!(cell("People!C1"), Value::Int(3)) && cell("People!Z9").is_empty(), "{:?}", crate::spreadsheet::read(&folder.join("b.xlsx")).unwrap());
    std::fs::copy(folder.join("b.xlsx"), folder.join("stored.xlsx")).unwrap();
    assert!(matches!(plain_step(&rt, "excel-write", &[("FileName", at("b.xlsx")), ("Cell", s("People!C1")), ("Value", Value::Int(4))]).0, Value::Bool(true)));
    // The sheet is made; to read, it has to be there, and said as it is.
    assert!(["People!C1", "people!C1", "C1", "Lost!C1"].map(|c| plain_step(&rt, "excel-read", &[("FileName", at("b.xlsx")), ("Cell", s(c))]).1.is_empty()) == [true, false, false, false]);
    std::fs::copy(folder.join("b.xlsx"), folder.join("c.xlsx")).unwrap();
    assert!(matches!(plain_step(&rt, "excel-write", &[("FileName", at("c.xlsx")), ("Cell", s("Lost!C1")), ("Value", s("x"))]).0, Value::Bool(true)) && crate::spreadsheet::read(&folder.join("c.xlsx")).unwrap().len() == 2);
    rt.project.pictures.insert("book".into(), folder.join("stored.xlsx"));
    let (done, said) = plain_step(&rt, "check-excel", &[("FileName", at("b.xlsx"))]);
    assert!(matches!(done, Value::Bool(false)) && said[0].contains("People!C1: it has '4' instead of '3'"), "{said:?}");
    assert!(plain_step(&rt, "check-excel", &[("FileName", at("stored.xlsx"))]).1[0].starts_with("Checkpoint"));

    // Counters of time.
    plain_step(&rt, "counter-start", &[]);
    assert!(plain_step(&rt, "counter-start", &[]).1[0].starts_with("Warning") && plain_step(&rt, "counter-start", &[("WarnIfExists", Value::Bool(false))]).1.is_empty());
    std::thread::sleep(Duration::from_millis(15));
    assert!(plain_step(&rt, "counter-value", &[]).0.to_int().unwrap() >= 15);
    assert!(plain_step(&rt, "counter-check", &[("MaxExecTime", Value::Int(60_000))]).1[0].starts_with("Checkpoint 60000: ") && plain_step(&rt, "counter-check", &[("MaxExecTime", Value::Int(1))]).1[0].starts_with("Error"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_request_is_a_step_too() {
    use std::io::{Read, Write};
    let rt = runtime(&[]);
    let ask = |answer: &'static str, more: &[(&str, Value)]| {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://localhost:{}/x", l.local_addr().unwrap().port());
        let asked = std::thread::spawn(move || {
            let mut c = l.accept().unwrap().0;
            let mut b = [0u8; 4096];
            let n = c.read(&mut b).unwrap();
            c.write_all(format!("HTTP/1.1 {answer}\r\nX-Two: 2\r\nContent-Length: 2\r\n\r\nok").as_bytes()).unwrap();
            String::from_utf8_lossy(&b[..n]).into_owned()
        });
        let (v, said) = plain_step(&rt, "request", &[&[("URL", Value::str(&url))], more].concat());
        (v, said.into_iter().filter(|s| s.starts_with("Error")).collect::<Vec<_>>(), asked.join().unwrap())
    };
    let (v, wrong, asked) = ask("200 Fine", &[("Header:X-One", Value::str("1")), ("User", Value::str("ann")), ("Password", crate::secret::Password::given("p", "a:b".into())), ("CheckStatusCode", Value::Int(0))]);
    let Value::Obj(o) = v else { panic!() };
    let of = |n: &str, a: &[Value]| o.invoke(&rt, n, a).unwrap().text();
    assert_eq!((of("StatusCode", &[]), of("StatusText", &[]), of("Text", &[]), of("GetHeader", &[Value::str("x-two")])), ("200".into(), "Fine".into(), "ok".into(), "2".into()));
    // `ann:a:b`, and nowhere in the log.
    assert!(wrong.is_empty() && asked.starts_with("GET /x") && asked.contains("X-One: 1") && asked.contains("Authorization: Basic YW5uOmE6Yg=="), "{asked}");
    assert!(ask("404 No", &[("CheckStatusCode", Value::Int(-1))]).1.is_empty() && ask("404 No", &[("CheckStatusCode", Value::Int(404))]).1.is_empty());
    assert!(ask("404 No", &[]).1[0].contains("answered 404") && ask("200 Fine", &[("CheckStatusCode", Value::Int(201))]).1[0].contains("instead of 201"));
    assert!(plain_step(&rt, "request", &[("URL", Value::str("example.com"))]).1[0].contains("http://"));
}

/// Seen in TestComplete: a pile of texts, over its own one, that the tests share.
#[test]
fn the_indicator_and_the_status_codes() {
    let src = "function f; var s; begin s := Indicator.Text; Indicator.PushText('one'); Indicator.PushText(2); s := s + ' ' + Indicator.Text; Indicator.PopText; s := s + ' ' + Indicator.Text; Indicator.PopText(); Indicator.PopText(); s := s + ' ' + Indicator.Text; \
        Indicator.PushText('a'); Indicator.PushText('b'); Indicator.Clear(); Indicator.Hide(); Indicator.Show(); result := s + ' ' + Indicator.Text; end;";
    assert_eq!(ok(&src.replace("\\\n", "")), "Playback 2 one Playback Playback");
    assert_eq!(ok("function f; begin result := inttostr(aqHttpStatusCode.OK + aqHttpStatusCode.NotFound); end;"), "604");
}

/// The steps of the indicator, made as the editor does.
#[test]
fn the_indicator_has_its_steps() {
    let near = openguitest_formats::steps::Near::default();
    let step = |id: &str, text: &str| openguitest_formats::steps::create(id, &near).unwrap().replace("ValueValue=\"\"", &format!("ValueValue=\"{text}\""));
    let file = std::env::temp_dir().join(format!("openguitest-indicator-{}.tcKDTest", std::process::id()));
    let steps = [step("push-indicator", "one"), step("push-indicator", "two"), step("pop-indicator", "")].concat();
    std::fs::write(&file, format!("<Root><TestData><Children>{steps}</Children></TestData><Parameters /></Root>")).unwrap();
    let mut rt = runtime(&[]);
    rt.project.keywords.insert("t".into(), std::rc::Rc::new(crate::project::load_keyword("T", &file).unwrap()));
    std::fs::remove_file(file).unwrap();
    rt.log.start("p", "t");
    crate::keyword::run(&rt, "T", vec![]).unwrap();
    assert_eq!(*rt.log.indicator.borrow(), ["one"]);
}

/// What each one leaves and says was seen in TestComplete 15.86.
#[test]
fn a_pdf_has_its_steps() {
    let folder = std::env::temp_dir().join(format!("openguitest-pdf-steps-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let pdf = |total: &str| {
        let content = format!("BT /F 10 Tf 50 700 Td (Order 7) Tj 0 -20 Td (Total) Tj 200 0 Td ({total}) Tj ET");
        format!("%PDF-1.4\n1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj\n2 0 obj <</Type /Pages /Kids [3 0 R] /Resources <</Font <</F 5 0 R>>>>>> endobj\n3 0 obj <</Type /Page /Contents 4 0 R>> endobj\n4 0 obj <</Length {}>> stream\n{content}\nendstream endobj\n5 0 obj <</Type /Font /Subtype /TrueType /FirstChar 32 /Widths [{}]>> endobj\n", content.len(), "600 ".repeat(200))
    };
    let at = |n: &str| Value::str(folder.join(n).to_string_lossy());
    for (n, t) in [("one.pdf", pdf("12")), ("two.pdf", pdf("13")), ("not.pdf", "nothing".into())] {
        std::fs::write(folder.join(n), t).unwrap();
    }
    let mut content = openguitest_formats::pdf::Pdf::open(&folder.join("one.pdf")).unwrap().content();
    let mut rt = runtime(&[]);
    std::fs::write(folder.join("kept.json"), content.stored()).unwrap();
    rt.project.pictures.insert("book".into(), folder.join("kept.json"));
    // `plain_step` compares with that one.
    let check = |n: &str| plain_step(&rt, "check-pdf", &[("FileName", at(n))]);
    assert_eq!(plain_step(&rt, "pdf-text", &[("PathToPDF", at("one.pdf"))]).0.text(), "Order 7\nTotal\n12");
    let (done, said) = check("one.pdf");
    assert!(matches!(done, Value::Bool(true)) && said[0].starts_with("Checkpoint"), "{said:?}");
    let (done, said) = check("two.pdf");
    assert!(matches!(done, Value::Bool(false)) && said.len() == 1 && said[0].contains("it says '13' instead of '12'"), "{said:?}");
    content.entries[2].ignored = true;
    std::fs::write(folder.join("kept.json"), content.stored()).unwrap();
    assert!(matches!(check("two.pdf").0, Value::Bool(true)));
    assert!(check("not.pdf").1[0].starts_with("Ends") && check("lost.pdf").1[0].starts_with("Ends") && plain_step(&rt, "pdf-text", &[("PathToPDF", at("not.pdf"))]).1[0].starts_with("Ends"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// As TestComplete 15.86 answers with the same pictures.
#[test]
fn pictures_are_compared_and_read() {
    let folder = std::env::temp_dir().join(format!("openguitest-pictures-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let make = |name: &str, width: usize, dots: &[(usize, [u8; 3])]| {
        let mut rgb = vec![240; width * 10 * 3];
        dots.iter().for_each(|(i, c)| rgb[i * 3..i * 3 + 3].copy_from_slice(c));
        let p = crate::screen::Picture { left: 0, top: 0, width, height: 10, rgb };
        std::fs::write(folder.join(name), p.png().unwrap()).unwrap();
    };
    make("a.png", 20, &[(30, [200, 30, 30])]);
    make("few.png", 20, &[(30, [200, 30, 30]), (0, [0, 0, 255]), (1, [0, 0, 255])]);
    make("wide.png", 21, &[]);
    let at = |n: &str| Value::str(folder.join(n).to_string_lossy());
    let mut rt = runtime(&[]);
    rt.project.pictures.insert("kept".into(), folder.join("a.png"));
    let step = |one: &str, other: &str, more: &[(&str, Value)]| {
        let (v, said) = plain_step(&rt, "compare-pictures", &[&[("Picture1", if one == "Kept" { Value::str(one) } else { at(one) }), ("Picture2", at(other))], more].concat());
        (v.text(), said.first().map(|s| s.split(' ').next().unwrap_or("").to_string()).unwrap_or_default())
    };
    let t = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(step("Kept", "a.png", &[]), t("True", "Message"));
    assert_eq!(step("a.png", "few.png", &[]), t("False", "Warning"));
    assert_eq!((step("a.png", "few.png", &[("PixelTolerance", Value::Int(1))]), step("a.png", "few.png", &[("PixelTolerance", Value::Int(2))])), (t("False", "Warning"), t("True", "Message")));
    assert_eq!((step("a.png", "few.png", &[("MessageType", Value::Int(0))]), step("a.png", "few.png", &[("MessageType", Value::Int(3))])), (t("False", ""), t("False", "Error")));
    assert_eq!(step("few.png", "a.png", &[("Transparent", Value::Bool(true))]), t("True", "Message"));
    assert_eq!((step("a.png", "wide.png", &[("PixelTolerance", Value::Int(5000))]), step("a.png", "lost.png", &[])), (t("False", "Warning"), t("False", "Error")));
    let src = format!("function f; var p, q, r; begin p := Utils.Picture; q := Utils.Picture; r := Utils.Rect; r.Left := 1; r.Right := 11; result := VarToStr(p.Size.Width) + ' ' + VarToStr(p.LoadFromFile('{0}\\a.png')) + ' ' + VarToStr(p.Size.Width) + ' ' \
        + VarToStr(p.Pixels(10, 1)) + ' ' + VarToStr(q.LoadFromFile('{0}\\lost.png')) + ' ' + VarToStr(q.LoadFromFile('{0}\\few.png')) + ' ' + VarToStr(p.Compare(q)) + ' ' + VarToStr(p.Compare(q, false, 2)) + ' ' + VarToStr(r.Width) + ' ' + VarToStr(Sys.HostName <> ''); end;", folder.display());
    assert_eq!(ok(&src), "0 true 20 1973960 false true false true 10 true");
    std::fs::remove_dir_all(folder).unwrap();
}

/// As in TestComplete 15.86: what is repeated, a group or a test, repeats also what it has inside, and each one knows which of its times it is.
#[test]
fn what_is_inside_is_repeated_too() {
    let item = |name: &str, group: bool, count: u32, children: Vec<crate::project::TestItem>| crate::project::TestItem {
        name: name.into(), enabled: name != "off", group, count, case: true, timeout: u64::from(name == "G"), on_error: None, on_exception: 2, description: String::new(), moniker: if group { String::new() } else { "{K}f".into() }, params: vec![], children,
    };
    let mut rt = runtime(&[]);
    rt.project.items = vec![item("a", false, 2, vec![item("b", false, 1, vec![]), item("c", false, 2, vec![])]), item("off", false, 3, vec![]), item("G", true, 2, vec![item("d", false, 1, vec![])]), item("e", false, 1, vec![])];
    let turns = rt.project.turns();
    let said: Vec<_> = turns.iter().map(|t| format!("{} {:?} {}", t.name, t.times, t.at)).collect();
    assert_eq!(said, ["a [1] 0", "a / b [1, 1] 1", "a / c [1, 1] 2", "a / c [1, 2] 2", "a [2] 0", "a / b [2, 1] 1", "a / c [2, 1] 2", "a / c [2, 2] 2", "G / d [1, 1] 3", "G / d [2, 1] 3", "e [1] 4"]);
    // Each time that a group runs has its own longest time.
    assert!(turns[8].within.len() == 1 && turns[9].within.len() == 1 && turns[8].within[0].0 != turns[9].within[0].0 && turns[10].within.is_empty());
}

/// The time of a group is that of all it has inside, and is said once, in the test that is running then.
#[test]
fn a_group_has_its_longest_time() {
    let item = |name: &str, group: bool, timeout: u64, children: Vec<crate::project::TestItem>| crate::project::TestItem {
        name: name.into(), enabled: true, group, count: 1, case: true, timeout, on_error: None, on_exception: 2, description: String::new(), moniker: if group { String::new() } else { "{K}f".into() }, params: vec![], children,
    };
    let mut rt = runtime(&[]);
    rt.project.items = vec![item("G", true, 5, vec![item("a", false, 0, vec![]), item("H", true, 2, vec![item("b", false, 0, vec![])]), item("c", false, 0, vec![])]), item("d", false, 0, vec![])];
    let minutes: Vec<Vec<u64>> = rt.project.turns().iter().map(|t| t.within.iter().map(|g| g.1).collect()).collect();
    assert_eq!((minutes, rt.project.runnable().len()), (vec![vec![5], vec![5, 2], vec![5], vec![]], 4));
    rt.log.start("P", "a");
    let now = std::time::Instant::now();
    *rt.log.groups.borrow_mut() = vec![(1, now + Duration::from_secs(60)), (2, now)];
    std::thread::sleep(Duration::from_millis(5));
    // The test goes on.
    assert!(rt.over().is_ok() && rt.over().is_ok());
    let all = rt.log.results.borrow();
    assert!(all[0].count(Level::Error) == 1 && all[0].entries[0].text.contains("the group of this test") && rt.log.groups.borrow().len() == 1);
}

#[test]
fn a_page_goes_in_a_single_file() {
    let page = r##"<a href="#t0">x</a><a href="pictures/a%20b.png"><img src="pictures/a%20b.png"></a><a href="b.txt">b</a>"##;
    let all = crate::report::web_archive(&[("index.htm".into(), page.into()), ("pictures/a b.png".into(), vec![0; 100]), ("b.txt".into(), b"b".to_vec())]);
    // With an address, the links of the page would go there and not to its other parts.
    assert!(all.starts_with("From: ") && !all.contains("Content-Location") && all.contains("Content-Type: image/png\r\nContent-Transfer-Encoding: base64\r\nContent-ID: <part1@openguitest>\r\n\r\nAAAA"), "{all}");
    let wanted = r##"<a href="#t0">x</a><span class="zoom" tabindex="0"><img src="cid:part1@openguitest"></span><a href="cid:part2@openguitest">b</a>"##;
    assert!(all.replace("\r\n", "").contains(&crate::steps::base64(wanted.as_bytes())), "{all}");
    assert!(all.trim_end().ends_with("--") && all.lines().all(|l| l.len() <= 100));
}

/// What a script keeps in the registry stays there with its type, and what is opened to be read is not changed.
#[test]
fn values_are_kept_in_the_registry() {
    let key = format!(r"Software\OpenGUITestTest{}", std::process::id());
    let rt = runtime(&[("U", "function f(k); var a, b; begin a := Storages.Registry(k); a.SetOption('text', 'año'); a.SetOption('n', -3); a.SetOption('half', 1.5); b := a.GetSubSection('One'); b.SetOption('x', 'y');
        result := a.GetOption('text', '') + ' ' + VarToStr(a.GetOption('n', 0)) + ' ' + VarToStr(a.GetOption('half', 0.5)) + ' ' + VarToStr(a.GetOption('no', 9)) + ' ' + VarToStr(a.OptionCount) + ' ' + a.GetSectionName(0) + ' ' + b.GetOption('x', '');
        b := Storages.Registry(k, HKEY_CURRENT_USER, 0, True); try b.SetOption('z', 1); except result := result + ' ' + ExceptionMessage; end;
        b.DeleteSubSection('One'); result := result + ' ' + VarToStr(b.SectionCount); a.DeleteSubSection('One'); a.RemoveOption('n'); result := result + ' ' + VarToStr(a.SectionCount) + ' ' + VarToStr(a.OptionCount); a.Clear; result := result + ' ' + VarToStr(a.OptionCount); end;
        function g(k); begin Storages.Registry(k + 'No', HKEY_CURRENT_USER, 0, True); end;")]);
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![Value::str(&key)]).map(|v| v.text());
    let said = call("f");
    let _ = unsafe { windows::Win32::System::Registry::RegDeleteTreeW(windows::Win32::System::Registry::HKEY_CURRENT_USER, &windows::core::HSTRING::from(&key)) };
    let said = said.unwrap();
    assert!(said.starts_with("año -3 1") && said.contains(" 9 3 One y Failed to set data for 'z'") && said.ends_with(" 1 0 2 0"), "{said}");
    assert!(matches!(call("g"), Err(Flow::Error(m)) if m.contains("Unable to open the  registry key")));
}

/// In JavaScript and in JScript the lists are objects of their engine, and the others give ours.
#[test]
fn something_is_looked_for_by_several_properties() {
    use crate::process::pretended::{One, open};
    open(&[One { pid: 5, name: "sample", path: r"C:\one.exe" }, One { pid: 6, name: "sample", path: r"C:\two.exe" }]);
    let code = |many: &str, one: &str| format!("function f() {{ return {many} + ' ' + {one}; }}");
    let two = "Sys.FindChild(['ProcessName', 'Id'], ['SAMPLE', 6]).Id + ' ' + Sys.FindAllChildren(['ProcessName', 'Path'], ['sample', '*one*']).length";
    let rt = runtime_of(&[("A.js", &code(two, "Sys.FindChild(['ProcessName'], ['sample']).Id")), ("B.sj", &code("Sys.FindChild(['ProcessName', 'Id'], ['SAMPLE', 6]).Id", "Sys.FindChild('ProcessName', 'sample').Id"))]);
    let call = |u: &str| rt.call(&rt.find_routine(Some(u), "f").unwrap(), vec![]).unwrap().text();
    assert_eq!((call("a"), call("b")), ("6 1 5".into(), "6 5".into()));
}

/// As in TestComplete 15.86: the copies of that same file that are open count, and only those that are missing are opened; and all of them are ended.
#[test]
fn a_program_that_is_open_is_not_opened_again() {
    use crate::process::pretended::{One, open};
    let mut rt = runtime(&[("U", "function f; begin result := VarToStr(TestedApps.App.Run.Id) + ' ' + VarToStr(TestedApps.App.Run(1, False).Id) + ' ' + VarToStr(TestedApps.App.Run(2).Id); end;
        function g; begin result := VarToStr(TestedApps.App.Terminate) + ' ' + VarToStr(Sys.WaitProcess('App', 0).Exists) + ' ' + VarToStr(TestedApps.App.Terminate) + ' ' + VarToStr(TestedApps.App.Close); end;")]);
    *rt.project.apps.get_mut() = vec![crate::project::TestedApp { mode: "Simple".into(), name: "App".into(), file: "App.exe".into(), folder: "C:\\Any\\In\\..".into(), parameters: String::new(), work: String::new(), launch: true, count: 1 }];
    let one = |pid, path| One { pid, name: "App", path };
    // The one of another folder is another program.
    open(&[one(7, "C:\\Other\\App.exe"), one(8, "C:\\Any\\In\\..\\App.exe"), one(9, "c:\\any\\in\\..\\app.exe")]);
    rt.log.start("P", "T");
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]).unwrap().text();
    assert_eq!(call("f"), "8 8 8");
    assert_eq!(call("g"), "true true true false");
    let log = rt.log.results.borrow();
    let warnings: Vec<_> = log[0].entries.iter().filter(|e| e.level == Level::Warning).map(|e| e.text.as_str()).collect();
    assert_eq!(warnings, ["App was open already (2): it is not opened again"; 3].iter().chain(&["App is not open: there is nothing to close"; 2]).copied().collect::<Vec<_>>());
    drop(log);
    assert_eq!([(0, 1, false), (1, 1, false), (2, 3, false), (3, 2, false), (2, 3, true)].map(|(open, wanted, more)| crate::app::missing_copies(open, wanted, more)), [1, 0, 1, 0, 3]);
}

/// `TestedApps` from a script: it is looked at, added to and changed, and what is changed is what is opened.
#[test]
fn the_programs_of_the_project_change_from_a_script() {
    let mut rt = runtime(&[("U", "function f(p); var a; begin result := VarToStr(TestedApps.Count) + VarToStr(TestedApps.Find('C:\\Any\\One.exe')) + VarToStr(TestedApps.Find('One.exe')) + ' ' + TestedApps.One.Path + ' ' + TestedApps.Items(0).FullFileName;
        result := result + ' ' + VarToStr(TestedApps.Add(p, '1', 1, True)) + VarToStr(TestedApps.Add(p, '2', 2, False)); a := TestedApps.Items(1); result := result + ' ' + a.ItemName + ' ' + TestedApps.Items(2).ItemName + ' ' + VarToStr(TestedApps.Items(2).Count);
        TestedApps.One.Launch := False; a.Params.ActiveParams.CommandLineParameters := '\"changed\"'; TestedApps.RunAll; TestedApps.CloseAll;
        result := result + ' ' + VarToStr(TestedApps.Delete(9)) + VarToStr(TestedApps.Delete(0)) + VarToStr(TestedApps.Count); TestedApps.Clear; result := result + VarToStr(TestedApps.Count); end;
        function g; begin TestedApps.Items(7); end;")]);
    rt.config.auto_wait = Duration::from_secs(20).into();
    *rt.project.apps.get_mut() = vec![crate::project::TestedApp { mode: "Simple".into(), name: "One".into(), file: "One.exe".into(), folder: "C:\\Any".into(), parameters: String::new(), work: String::new(), launch: true, count: 1 }];
    let folder = std::env::temp_dir().join(format!("openguitest-tested-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("make.bat"), "@echo %~1 >> \"%~dp0made.txt\"").unwrap();
    let call = |n: &str, a: Vec<Value>| rt.call(&rt.find_routine(Some("u"), n).unwrap(), a).map(|v| v.text());
    crate::process::pretended::write_down();
    let said = call("f", vec![Value::str(folder.join("make.bat").to_string_lossy())]);
    let made = crate::process::pretended::written();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(said.unwrap(), r"10-1 C:\Any\ C:\Any\One.exe 12 make make1 2 falsetrue20");
    // Only the one that is opened with all of them, and as it has been changed.
    assert!(made.len() == 1 && made[0].0.ends_with(" \"changed\"\""), "{made:?}");
    assert!(matches!(call("g", vec![]), Err(Flow::Error(m)) if m.starts_with("Invalid index of the tested application: '7'")));
}

/// An object in a file, as TestComplete writes it; what is not of a program is not.
#[test]
fn an_object_is_saved_in_a_file() {
    let rt = runtime(&[("U", "function f(p); begin result := aqObject.SaveObjectSnapshotToFile(Sys, p + '\\new\\a.xml', False, False, 'CPUCount;NoSuch;OSInfo'); end; function g(p); begin result := aqObject.SaveObjectSnapshotToFile(Log, p + '\\b.xml'); end; function h(p); begin aqObject.SaveObjectSnapshotToFile(5, p + '\\c.xml'); end;")]);
    rt.log.start("p", "t");
    let folder = std::env::temp_dir().join(format!("openguitest-snapshot-{}", std::process::id()));
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![Value::str(folder.to_string_lossy())]).map(|v| v.text());
    let (f, g, h) = (call("f"), call("g"), call("h"));
    let made = std::fs::read_to_string(folder.join(r"new\a.xml"));
    let none = folder.join("b.xml").exists();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!((f.unwrap().as_str(), g.unwrap().as_str(), none), ("True", "False", false));
    assert!(matches!(h, Err(Flow::Error(m)) if m.starts_with("Parameter type mismatch")));
    let made = made.unwrap();
    let doc = roxmltree::Document::parse(&made).unwrap();
    let value = |n: &str| doc.descendants().find(|p| p.has_tag_name("property") && p.attribute("name") == Some(n)).map(|p| (p.attribute("type").unwrap().to_string(), p.attribute("value").unwrap().to_string()));
    assert_eq!((value("Name"), value("NoSuch"), value("OSInfo").map(|v| v.0)), (Some(("2".into(), "Sys".into())), None, Some("7".into())));
    assert_eq!((value("CPUCount").unwrap().0.as_str(), made.matches("\"CPUCount\"").count(), value("Exists").unwrap().1.as_str()), ("1", 1, "True"));
    assert!(rt.log.results.borrow().iter().flat_map(|r| &r.entries).any(|e| e.level == Level::Error && e.text.contains("Unable to save a snapshot")));
}

/// The functions of Windows and those of a library, with structures and texts, in all the languages.
#[test]
fn libraries_are_called_from_the_scripts() {
    let rt = runtime_of(&[("U.sd", "function f; var p, d, l, t; begin p := Win32API.TRect; result := VarToStr(Win32API.SetRect(p, 1, 2, 30, 40)) + ' ' + VarToStr(p.right) + ' ' + VarToStr(Win32API.OffsetRect(p, 5, 5)) + ' ' + VarToStr(p.Left) + ' ';
        d := DLL.DefineDLL('user32'); d.DefineProc('CharLowerW', vt_lpwstr, vt_lpwstr); d.DefineAlias('Lower', 'CharLowerW'); DLL.DefineType('MyPoint', vt_i4, 'X', vt_i4, 'Y');
        d.DefineProc('PtInRect', vt_ptr, 'MyPoint', vt_b4); l := DLL.Load('user32.dll'); t := DLL.New('MyPoint', 2); t.Item(1).X := 20; t.Item(1).Y := 20; result := result + VarToStr(l.PtInRect(p, t.Item(1))) + ' ' + VarToStr(l.PtInRect(p, t)) + ' ' + l.Lower('ÑandÚ') + ' ';
        t := DLL.New('LPWSTR', 4); t.Text := 'abcdef'; result := result + t.Text + VarToStr(t.Count) + ' '; t := Win32API.LOGFONT; t.lfFaceName := 'Arial'; result := result + t.lfFaceName + VarToStr(t.lfHeight); end;
        function g; begin Win32API.ExitProcess(0); end; function h; begin DLL.New('MyPoint').Z := 1; end; function k; begin Win32API.MulDiv(1, 2); end;"),
        ("J.sj", "function f() { var p = Win32API.POINT(); p.x = 3; return [Win32API.MB_YESNO, Win32API.MulDiv(10, 6, 4), Win32API.GetCurrentProcessId() > 0, p.x, vt_i4, Win32API.CharUpper('ñ')].join(' '); }"),
        ("V.svb", "Function f\n f = Win32API.MB_YESNO & \" \" & Win32API.MulDiv(10, 6, 4) & \" \" & vt_lpwstr\nEnd Function")]);
    let call = |u: &str, n: &str| rt.call(&rt.find_routine(Some(u), n).unwrap(), vec![]).map(|v| v.text());
    assert_eq!(call("u", "f").unwrap(), "true 30 true 6 true false ñandú abcd4 Arial0");
    assert!(matches!(call("u", "g"), Err(Flow::Error(m)) if m.contains("would end the run")) && matches!(call("u", "h"), Err(Flow::Error(m)) if m.contains("Undeclared identifier: Z")) && matches!(call("u", "k"), Err(Flow::Error(m)) if m.contains("Wrong number of parameters")));
    assert_eq!(call("j", "f").unwrap(), "4 15 true 3 3 Ñ");
    assert_eq!(call("v", "f").unwrap(), "4 15 31");
}

/// The functions of Windows that call a routine of the script: by its name, as a function of JavaScript, with a structure, and what the routine does wrong.
#[test]
fn windows_calls_the_routines_of_the_scripts() {
    let rt = runtime_of(&[("U.sd", "var n, last; function Each(h, p); begin n := n + p; last := h; result := n < 3; end; function Kinds(t); begin n := n + 1; last := t; result := n < 2; end;
        function f; begin n := 0; result := VarToStr(Win32API.EnumSystemCodePages('U.Kinds', 1)) + VarToStr(n) + VarToStr(last <> ''); n := 0; Win32API.EnumSystemCodePages('Kinds', 1); result := result + VarToStr(n); end;
        function Wrong(t); begin n := n + 1; result := aqConvert.StrToInt('x'); end; function g; begin n := 0; try Win32API.EnumSystemCodePages('U.Wrong', 1); except result := ExceptionMessage + VarToStr(n); end; end;
        function h; begin Win32API.EnumWindows('U.Nobody', 0); end; function k; begin Win32API.SetTimer(0, 0, 10, 'U.Each'); end;
        function Bit(o, p); begin n := n + 1; result := 1; end; function m; begin n := 0; result := Win32API.EnumObjects(Win32API.GetDC(0), 1, DLL.Callback('U.Bit', vt_ptr, vt_ptr, vt_i4), 0) = 1; result := result and (n > 1); end;"),
        ("J.sj", "function f() { var all = [], one = ''; Win32API.EnumSystemLocales(function (t) { all.push(t); return all.length < 3; }, 1); Win32API.EnumFontFamiliesEx(Win32API.GetDC(0), Win32API.LOGFONT(), function (l, m, t, p) { one = l.lfFaceName.length > 0 && m.tmHeight > 0 && p == -7; return 0; }, -7, 0); return [all.length, all[0].length, one].join(' '); }")]);
    let call = |u: &str, n: &str| rt.call(&rt.find_routine(Some(u), n).unwrap(), vec![]).map(|v| v.text());
    assert_eq!(call("u", "f").unwrap(), "true2true2");
    assert_eq!(call("u", "g").unwrap(), "EnumSystemCodePages\r\n'x' is not a number [U.Wrong:3]1");
    assert!(matches!(call("u", "h"), Err(Flow::Error(m)) if m.contains("the routine 'U.Nobody' does not exist")) && matches!(call("u", "k"), Err(Flow::Error(m)) if m.contains("cannot be given to it")));
    assert_eq!(call("u", "m").unwrap(), "True");
    assert_eq!(call("j", "f").unwrap(), "3 8 true");
}

/// What a library has of OLE, what goes by reference and the routines that it calls: with the program where it is asked for, that only knows what comes by its input.
const OF_OLE: &str = "var n, seen, inner; function Each(t); begin n := n + 1; seen := seen + t + ','; inner.Item(0).V := inner.Item(0).V + 5; seen := seen + VarToStr(k.MulDiv(n, 6, 3)) + ' '; result := n < 3; end; var k;
    function Bad(t); begin n := n + 1; result := aqConvert.StrToInt('x'); end;
    function f(narrow); var e, d, o, v, s, t, id, a, b; begin e := DLL.DefineEnvironment(narrow); n := 0; seen := '';
        d := e.DefineDLL('oleaut32'); d.DefineProc('SysAllocString', vt_lpwstr, vt_bstr); d.DefineProc('SysStringLen', vt_bstr, vt_ui4); d.DefineProc('VarBstrCat', vt_bstr, vt_bstr, vt_byref or vt_bstr, vt_ui4); d.DefineProc('VarAdd', vt_byref or vt_variant, vt_byref or vt_variant, vt_byref or vt_variant, vt_ui4); d.DefineProc('VarCyFromR8', vt_r8, vt_byref or vt_cy, vt_ui4); d.DefineProc('VarI4FromStr', vt_lpwstr, vt_ui4, vt_ui4, vt_byref or vt_i4, vt_ui4);
        o := e.Load('oleaut32.dll'); result := o.SysAllocString('añb') + VarToStr(o.SysStringLen('abcd')) + VarToStr(o.SysStringLen(nil)) + ' '; o.VarBstrCat('one', 'two', s); result := result + s + ' ';
        o.VarAdd(2, 0.5, v); result := result + VarToStr(v) + ' '; o.VarAdd('a', 'b', v); result := result + v + ' '; o.VarCyFromR8(12.25, a); result := result + VarToStr(a) + ' '; t := 7; o.VarI4FromStr('-41', 0, 0, t); result := result + VarToStr(t) + ' ';
        id := e.DefineType('MyLong', vt_i4, 'V'); inner := e.New('MyLong', 2); o.VarI4FromStr('6', 0, 0, inner.Item(1)); result := result + VarToStr(inner.Item(1).V) + ' ';
        d := e.DefineDLL('kernel32'); d.DefineProc('EnumSystemCodePagesW', vt_ptr, vt_ui4, vt_b4); d.DefineProc('MulDiv', vt_i4, vt_i4, vt_i4, vt_i4); k := e.Load('kernel32.dll'); result := result + VarToStr(k.EnumSystemCodePagesW(DLL.Callback('U.Each', vt_lpwstr, vt_b4), 1)) + VarToStr(n) + VarToStr(inner.Item(0).V) + VarToStr(Pos(',2 ', seen) > 0) + VarToStr(Pos(',6 ', seen) > 0) + ' ';
        n := 0; try k.EnumSystemCodePagesW(DLL.Callback('U.Bad', vt_lpwstr, vt_b4), 1); except result := result + ExceptionMessage + VarToStr(n); end;
        try d.DefineProc('X', vt_dispatch, vt_void); except result := result + ' refused'; end; result := result + VarToStr(k.MulDiv(9, 2, 3)); DLL.DefineEnvironment(False); end;";
const OF_OLE_SAYS: &str = "añb40 onetwo 2,5 ab 12,25 -41 6 true315truetrue 'x' is not a number [U.Bad:2]1 refused6";

#[test]
fn libraries_give_texts_of_ole_and_variants_and_call_routines() {
    let rt = runtime(&[("U", OF_OLE)]);
    assert_eq!(rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![Value::Bool(false)]).map(|v| v.text()).unwrap(), OF_OLE_SAYS);
}

/// In VBScript, what goes by reference comes back to the variable; and a routine that is called from another thread is not run, and it is said.
#[test]
fn libraries_write_in_the_variables_and_only_call_while_they_run() {
    let rt = runtime_of(&[("V.svb", "Function f\n Dim d, l, x, y\n Set d = DLL.DefineDLL(\"oleaut32\")\n d.DefineProc \"VarI4FromStr\", vt_lpwstr, vt_ui4, vt_ui4, vt_byref or vt_i4, vt_ui4\n Set l = DLL.DefineEnvironment(False).Load(\"oleaut32.dll\")\n x = 5\n y = l.VarI4FromStr(\"-41\", 0, 0, x)\n f = x & \" \" & y\nEnd Function"),
        ("J.sj", "function f() { var d = DLL.DefineDLL('kernel32'), n = 0; d.DefineProc('CreateThread', vt_ptr, vt_ptr, vt_ptr, vt_ptr, vt_ui4, vt_ptr, vt_ptr); d.DefineProc('WaitForSingleObject', vt_ptr, vt_ui4, vt_ui4); d.DefineProc('EnumSystemCodePagesW', vt_ptr, vt_ui4, vt_b4);
            var l = DLL.DefineEnvironment(false).Load('kernel32.dll'); l.EnumSystemCodePagesW(DLL.Callback(function (t) { n++; return n < 4; }, vt_lpwstr, vt_b4), 1); var h = l.CreateThread(0, 0, DLL.Callback(function (p) { n = 100; return 0; }, vt_ptr, vt_ui4), 0, 0, 0); return l.WaitForSingleObject(h, 20000) + ' ' + n; }")]);
    rt.log.start("p", "t");
    let call = |u: &str| rt.call(&rt.find_routine(Some(u), "f").unwrap(), vec![]).map(|v| v.text()).unwrap();
    assert_eq!((call("v").as_str(), call("j").as_str()), ("-41 0", "0 4"));
    let said = |e: &crate::report::Entry| e.level == Level::Error && e.text.contains("from another thread");
    assert_eq!(rt.log.results.borrow().iter().flat_map(|r| &r.entries).filter(|e| said(e)).count(), 1);
}

/// The same with each kind of library in its program, and with one made for it, that gives a variant and takes another one whole.
#[test]
#[ignore = "opens other programs"]
fn libraries_of_both_kinds_have_ole_and_routines() {
    crate::library::tests::APART.set(true);
    let dir = std::env::temp_dir().join(format!("openguitest-native-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("own.rs"), r##"#![cfg_attr(target_arch = "x86", no_std)]
#[cfg(target_arch = "x86")] #[panic_handler] fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
#[cfg(target_arch = "x86")] #[unsafe(no_mangle)] pub extern "system" fn _DllMainCRTStartup(_: usize, _: u32, _: usize) -> i32 { 1 }
#[cfg(target_arch = "x86")] #[unsafe(no_mangle)] pub static _fltused: i32 = 0;
#[repr(C)] #[derive(Clone, Copy)] pub struct Variant { kind: u16, rest: [u16; 3], value: [usize; 2] }
#[repr(C)] pub struct Two { a: i32, b: *const Two, c: f64 }
#[unsafe(no_mangle)] pub extern "system" fn Next(v: Variant, by: i32) -> Variant { Variant { value: [v.value[0].wrapping_add(by as usize), 0], ..v } }
#[unsafe(no_mangle)] pub extern "system" fn Through(f: extern "system" fn(i32, f64, i64, *mut Two, f32) -> i32, t: *mut Two) -> i32 {
    let mut two = Two { a: 4, b: core::ptr::null(), c: 0.5 };
    let one = f(-3, 1.5, -5_000_000_000, &mut two, 0.25);
    unsafe { (*t).a = two.a; (*t).c = two.c };
    f(one, 0.0, 0, core::ptr::null_mut(), 0.0)
}
"##).unwrap();
    let code = format!("{OF_OLE} var got; function Took(a, b, c, t, d); begin got := got + VarToStr(a) + ' ' + VarToStr(b) + ' ' + VarToStr(c) + ' ' + VarToStr(d) + ';'; result := 9; if a = -3 then begin got := got + VarToStr(t.A) + VarToStr(t.C) + ';'; t.A := 11; t.C := 2.5; end; end;
        function g(narrow, p); var e, d, l, id, t; begin got := ''; e := DLL.DefineEnvironment(narrow); d := e.DefineDLL('own'); id := e.DefineType('Two', vt_i4, 'A', vt_ptr, 'B', vt_r8, 'C'); d.DefineProc('Next', vt_variant, vt_i4, vt_variant); d.DefineProc('Through', vt_ptr, id, vt_i4); l := e.Load(p, 'own'); t := e.New('Two');
        result := VarToStr(l.Next(40, 2)) + ' ' + VarToStr(l.Through(DLL.Callback('U.Took', vt_i4, vt_r8, vt_i8, vt_byref or id, vt_r4, vt_i4), t)) + ' ' + VarToStr(t.A) + VarToStr(t.C) + ' ' + got; DLL.DefineEnvironment(False); end;");
    let rt = runtime(&[("U", &code)]);
    let call = |n: &str, a: Vec<Value>| rt.call(&rt.find_routine(Some("u"), n).unwrap(), a).map(|v| v.text());
    for (narrow, target) in [(false, "x86_64-pc-windows-gnu"), (true, "i686-pc-windows-msvc")] {
        assert_eq!(call("f", vec![Value::Bool(narrow)]).unwrap(), OF_OLE_SAYS, "{narrow}");
        let made = dir.join(format!("{target}.dll"));
        let mut order = std::process::Command::new("rustc");
        order.args(["--edition=2024", "--crate-type=cdylib", "-Cpanic=abort", "-Copt-level=1", "--target", target]);
        if narrow {
            // Without a C runtime, that may not be here.
            order.args(["-Clinker=rust-lld", "-Clinker-flavor=lld-link", "-Clink-arg=/NODEFAULTLIB", "-Clink-arg=/ENTRY:_DllMainCRTStartup", "-Clink-arg=/SAFESEH:NO"]);
        }
        let made_it = order.arg(dir.join("own.rs")).arg("-o").arg(&made).output().unwrap();
        assert!(made_it.status.success(), "{}", String::from_utf8_lossy(&made_it.stderr));
        assert_eq!(call("g", vec![Value::Bool(narrow), Value::str(made.to_string_lossy())]).unwrap(), "42 9 112,5 -3 1,5 -5000000000 0,25;40,5;9 0 0 0;", "{narrow}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// `Regions` from a script, as TestComplete 15.86 does: what is added goes also to the list of the project.
#[test]
fn pictures_are_kept_and_looked_for() {
    let folder = std::env::temp_dir().join(format!("openguitest-regions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("Regions")).unwrap();
    let make = |name: &str, width: usize, height: usize, dots: &[usize]| {
        let mut rgb = vec![240; width * height * 3];
        dots.iter().for_each(|i| rgb[i * 3..i * 3 + 3].copy_from_slice(&[9, 9, 9]));
        std::fs::write(folder.join(name), crate::screen::Picture { left: 0, top: 0, width, height, rgb }.png().unwrap()).unwrap();
    };
    make("Regions/logo.png", 10, 8, &[34, 45]);
    // The same two dots, alone.
    make("dots.png", 2, 2, &[0, 3]);
    let list = folder.join("Regions.tcRegions");
    std::fs::write(&list, r#"<?xml version="1.0" encoding="UTF-8"?>
<Root signature="{DA6D7EF7-5B05-4735-AAF0-A85E47D47989}" version="15.0">
	<children>
		<child name="logo" key="{1}">
			<data caption="logo" ID="{1}" FileName="Regions\logo.png" Update="False" />
		</child>
	</children>
</Root>"#).unwrap();
    let mut rt = runtime(&[("U", "function f(d); var r; begin result := VarToStr(Regions.Count) + VarToStr(Regions.Contains('LOGO')) + ' ' + VarToStr(Regions.logo.Check(d + '\\Regions\\logo.png')) + VarToStr(Regions.logo.Check(d + '\\dots.png')) + ' ';
        r := Regions.Find('logo', d + '\\dots.png'); result := result + VarToStr(r.Left) + ',' + VarToStr(r.Top) + ',' + VarToStr(r.Right) + ' ' + VarToStr(aqObject.GetVarType(Regions.FindRegion('logo', d + '\\dots.png'))) + ' ';
        result := result + VarToStr(Regions.AddPicture(d + '\\dots.png', 'dots')) + VarToStr(Regions.AddPicture('none', 'x')) + VarToStr(Regions.AddPicture('logo', 'dots')) + ' ' + Regions.NamesList(';') + ' ' + VarToStr(Regions.GetPicture('dots').Size.Width) + ' ' + VarToStr(Regions.Compare('dots', 'logo')); end;
        function g; begin result := VarToStr(Regions.Remove('zz')) + VarToStr(Regions.Remove('dots')) + VarToStr(Regions.Count); Regions.dots.Check('logo'); end;")]);
    rt.project.regions = vec![("logo".into(), folder.join(r"Regions\logo.png"))];
    rt.project.pictures.insert("logo".into(), folder.join(r"Regions\logo.png"));
    rt.project.regions_list = Some(list.clone());
    rt.log.start("p", "t");
    let call = |n: &str, a: Vec<Value>| rt.call(&rt.find_routine(Some("u"), n).unwrap(), a).map(|v| v.text());
    let (f, after, g) = (call("f", vec![Value::str(folder.to_string_lossy())]), std::fs::read_to_string(&list).unwrap(), call("g", vec![]));
    let end = std::fs::read_to_string(&list).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(f.unwrap(), "1true truefalse 4,3,6 1 truefalsetrue logo;dots 10 true");
    assert!(after.contains("FileName=\"Regions\\dots.png\"") && !end.contains("dots") && g.is_err(), "{after}");
}

/// What only the real mouse and keyboard can do is done with them, also in a run that does not use them; and nothing is left pressed. The mouse goes back to where it was.
#[test]
#[ignore = "uses the real mouse and keyboard for a moment, on a window of its own"]
fn the_desktop_is_used_with_the_real_mouse() {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*};
    static PRESSED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    extern "system" fn own(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if [WM_MBUTTONDOWN, WM_MBUTTONUP].contains(&m) {
            PRESSED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    let rt = runtime(&[("U", "procedure f; begin Sys.Desktop.KeyDown(135); Sys.Desktop.MouseDown(4, 120, 120); end; procedure g; begin Sys.Desktop.MouseUp(4, 122, 122); end; procedure h; begin Sys.Desktop.MouseDown(9, 1, 1); end;")]);
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]).map(|_| ());
    let down = |k: i32| unsafe { GetAsyncKeyState(k) } as u16 & 0x8000 != 0;
    let mut before = POINT::default();
    let (first, held, kept, then, wrong) = crate::screen::real(|| unsafe {
        GetCursorPos(&mut before).unwrap();
        let class = windows::core::w!("OpenGUITestHand");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(own), lpszClassName: class, ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, None, WS_POPUP | WS_VISIBLE, 60, 60, 160, 160, None, None, None, None).unwrap();
        let attend = || {
            std::thread::sleep(Duration::from_millis(80));
            let mut m = MSG::default();
            while PeekMessageW(&mut m, Some(h), 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        };
        attend();
        let first = call("f");
        attend();
        // 135 is F24, that no keyboard has.
        let held = (down(135), down(4));
        let then = call("g");
        attend();
        let kept = (down(135), down(4));
        crate::app::release_held();
        std::thread::sleep(Duration::from_millis(50));
        let wrong = call("h");
        let _ = SetCursorPos(before.x, before.y);
        DestroyWindow(h).unwrap();
        (first, held, kept, then, wrong)
    });
    assert!(first.is_ok() && then.is_ok() && wrong.is_err(), "{first:?} {then:?}");
    assert_eq!((held, kept, down(135), PRESSED.load(std::sync::atomic::Ordering::SeqCst)), ((true, true), (true, false), false, 2));
}

/// The same calls to libraries of 64 bits and of 32, each kind in its own program: numbers of all sizes, texts, structures with others and with texts inside, and what a function leaves in them.
#[test]
fn libraries_of_both_kinds_are_called_the_same() {
    let code = "function f(narrow); var d, k, m, u, a, b, c, t; begin DLL.DefineEnvironment(narrow);
        d := DLL.DefineDLL('msvcrt'); d.DefineProc('pow', vt_r8, vt_r8, vt_r8); d.DefineProc('strlen', vt_lpstr, vt_i4); d.DefineProc('_i64tow', vt_i8, vt_lpwstr, vt_i4, vt_lpwstr); d.DefineProc('_atoi64', vt_lpstr, vt_i8); d.DefineProc('strchr', vt_lpstr, vt_i4, vt_lpstr); d.DefineProc('memcpy', vt_ptr, vt_ptr, vt_i4, vt_void);
        m := DLL.Load('msvcrt.dll'); result := VarToStr(m.pow(2, 0.5) > 1.414) + ' ' + VarToStr(m.pow(2, 10)) + ' ' + VarToStr(m.strlen('año')) + ' ' + m._i64tow(aqConvert.StrToInt64('-5000000000'), DLL.New('LPWSTR', 40), 10) + ' ' + VarToStr(m._atoi64('123456789012')) + ' ' + m.strchr('one,two', 44) + ' ';
        d := DLL.DefineDLL('user32'); d.DefineProc('SetRect', vt_ptr, vt_i4, vt_i4, vt_i4, vt_i4, vt_b4); d.DefineProc('PtInRect', vt_ptr, 'POINT', vt_b4); d.DefineProc('RegisterClassW', vt_ptr, vt_ui2); d.DefineProc('GetClassInfoW', vt_ptr, vt_lpwstr, vt_ptr, vt_b4); d.DefineProc('CharUpperW', vt_lpwstr, vt_lpwstr);
        u := DLL.Load('user32.dll'); a := Win32API.TRect; u.SetRect(a, 1, 2, 30, 40); b := Win32API.TPoint; b.x := 29; b.y := 39; result := result + VarToStr(a.Right) + VarToStr(u.PtInRect(a, b)); b.x := 30; result := result + VarToStr(u.PtInRect(a, b)) + ' ' + u.CharUpperW('ñu') + ' ';
        d := DLL.DefineDLL('kernel32'); d.DefineProc('GetModuleHandleW', vt_ptr, vt_ptr); k := DLL.Load('kernel32.dll'); c := Win32API.WNDCLASS; c.hInstance := k.GetModuleHandleW(0); c.lpszMenuName := 'OwnMenu'; c.lpszClassName := 'OwnClass'; c.cbWndExtra := 24; result := result + VarToStr(u.RegisterClassW(c) > 0); t := Win32API.WNDCLASS; result := result + VarToStr(u.GetClassInfoW(c.hInstance, 'OwnClass', t)) + VarToStr(t.cbWndExtra) + t.lpszMenuName + ' ';
        DLL.DefineType('Inner', vt_i2, 'A', vt_r8, 'B', vt_lpwstr, 'S'); DLL.DefineType('Outer', vt_ui1, 'N', vt_ptr, 'Next', 'Inner', 'In'); a := DLL.New('Outer', 2); b := DLL.New('Outer'); a.Item(1).N := 7; a.Item(1).In.B := 2.5; a.Item(1).In.S := 'hé'; a.Item(1).Next := b; b.In.A := -3;
        k := DLL.New('Outer'); d := DLL.DefineDLL('msvcrt'); d.DefineAlias('Copy', 'memcpy'); if narrow then m.Copy(k, a.Item(1), 32) else m.Copy(k, a.Item(1), 40); result := result + VarToStr(k.N) + ' ' + VarToStr(k.In.B) + ' ' + k.In.S + ' ' + VarToStr(k.In.A) + ' ' + VarToStr(k.Next <> 0) + ' ';
        d := DLL.DefineDLL('kernel32'); d.DefineProc('GetNativeSystemInfo', vt_ptr, vt_void); d.DefineProc('IsWow64Process', vt_ptr, vt_ptr, vt_b4); d.DefineProc('GetCurrentProcess', vt_ptr); d.DefineProc('SetLastError', vt_ui4, vt_void); DLL.DefineType('Flag', vt_b4, 'V');
        k := DLL.Load('kernel32.dll'); t := DLL.New('Flag'); k.IsWow64Process(k.GetCurrentProcess, t); k.SetLastError(87); result := result + VarToStr(t.V) + VarToStr(Win32API.GetLastError); DLL.DefineEnvironment(False); end;
        function g(narrow); var d, k, m; begin DLL.DefineEnvironment(narrow); d := DLL.DefineDLL('kernel32'); d.DefineProc('ExitProcess', vt_ui4, vt_void); d.DefineProc('MulDiv', vt_i4, vt_i4, vt_i4, vt_i4); d.DefineProc('lstrcpyW', vt_ptr, vt_ptr, vt_void); d.DefineProc('RtlZeroMemory', vt_ptr, vt_ptr, vt_void); k := DLL.Load('kernel32.dll'); DLL.DefineEnvironment(False); result := '';
        try k.ExitProcess(7); except result := ExceptionMessage; end; result := result + '|' + VarToStr(k.MulDiv(10, 6, 4)) + '|'; try k.RtlZeroMemory(16, 64); except result := result + ExceptionMessage; end; result := result + '|' + VarToStr(k.MulDiv(10, 6, 4)); end;";
    let rt = runtime(&[("U", code)]);
    let call = |n: &str, narrow: bool| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![Value::Bool(narrow)]).map(|v| v.text()).unwrap();
    assert_eq!(call("f", false), "true 1024 3 -5000000000 123456789012 ,two 30truefalse ÑU truetrue24OwnMenu 7 2,5 hé 0 true false87");
}

/// The same, each kind in its own program, that may fail without taking the run with it.
#[test]
#[ignore = "opens other programs"]
fn libraries_that_fail_do_not_take_the_run_with_them() {
    crate::library::tests::APART.set(true);
    let code = "function f(narrow); var d, k, m, u, a, b, c, t; begin DLL.DefineEnvironment(narrow);
        d := DLL.DefineDLL('msvcrt'); d.DefineProc('pow', vt_r8, vt_r8, vt_r8); d.DefineProc('strlen', vt_lpstr, vt_i4); d.DefineProc('_i64tow', vt_i8, vt_lpwstr, vt_i4, vt_lpwstr); d.DefineProc('_atoi64', vt_lpstr, vt_i8); d.DefineProc('strchr', vt_lpstr, vt_i4, vt_lpstr); d.DefineProc('memcpy', vt_ptr, vt_ptr, vt_i4, vt_void);
        m := DLL.Load('msvcrt.dll'); result := VarToStr(m.pow(2, 0.5) > 1.414) + ' ' + VarToStr(m.pow(2, 10)) + ' ' + VarToStr(m.strlen('año')) + ' ' + m._i64tow(aqConvert.StrToInt64('-5000000000'), DLL.New('LPWSTR', 40), 10) + ' ' + VarToStr(m._atoi64('123456789012')) + ' ' + m.strchr('one,two', 44) + ' ';
        d := DLL.DefineDLL('user32'); d.DefineProc('SetRect', vt_ptr, vt_i4, vt_i4, vt_i4, vt_i4, vt_b4); d.DefineProc('PtInRect', vt_ptr, 'POINT', vt_b4); d.DefineProc('RegisterClassW', vt_ptr, vt_ui2); d.DefineProc('GetClassInfoW', vt_ptr, vt_lpwstr, vt_ptr, vt_b4); d.DefineProc('CharUpperW', vt_lpwstr, vt_lpwstr);
        u := DLL.Load('user32.dll'); a := Win32API.TRect; u.SetRect(a, 1, 2, 30, 40); b := Win32API.TPoint; b.x := 29; b.y := 39; result := result + VarToStr(a.Right) + VarToStr(u.PtInRect(a, b)); b.x := 30; result := result + VarToStr(u.PtInRect(a, b)) + ' ' + u.CharUpperW('ñu') + ' ';
        d := DLL.DefineDLL('kernel32'); d.DefineProc('GetModuleHandleW', vt_ptr, vt_ptr); k := DLL.Load('kernel32.dll'); c := Win32API.WNDCLASS; c.hInstance := k.GetModuleHandleW(0); c.lpszMenuName := 'OwnMenu'; c.lpszClassName := 'OwnClass'; c.cbWndExtra := 24; result := result + VarToStr(u.RegisterClassW(c) > 0); t := Win32API.WNDCLASS; result := result + VarToStr(u.GetClassInfoW(c.hInstance, 'OwnClass', t)) + VarToStr(t.cbWndExtra) + t.lpszMenuName + ' ';
        DLL.DefineType('Inner', vt_i2, 'A', vt_r8, 'B', vt_lpwstr, 'S'); DLL.DefineType('Outer', vt_ui1, 'N', vt_ptr, 'Next', 'Inner', 'In'); a := DLL.New('Outer', 2); b := DLL.New('Outer'); a.Item(1).N := 7; a.Item(1).In.B := 2.5; a.Item(1).In.S := 'hé'; a.Item(1).Next := b; b.In.A := -3;
        k := DLL.New('Outer'); d := DLL.DefineDLL('msvcrt'); d.DefineAlias('Copy', 'memcpy'); if narrow then m.Copy(k, a.Item(1), 32) else m.Copy(k, a.Item(1), 40); result := result + VarToStr(k.N) + ' ' + VarToStr(k.In.B) + ' ' + k.In.S + ' ' + VarToStr(k.In.A) + ' ' + VarToStr(k.Next <> 0) + ' ';
        d := DLL.DefineDLL('kernel32'); d.DefineProc('GetNativeSystemInfo', vt_ptr, vt_void); d.DefineProc('IsWow64Process', vt_ptr, vt_ptr, vt_b4); d.DefineProc('GetCurrentProcess', vt_ptr); d.DefineProc('SetLastError', vt_ui4, vt_void); DLL.DefineType('Flag', vt_b4, 'V');
        k := DLL.Load('kernel32.dll'); t := DLL.New('Flag'); k.IsWow64Process(k.GetCurrentProcess, t); k.SetLastError(87); result := result + VarToStr(t.V) + VarToStr(Win32API.GetLastError); DLL.DefineEnvironment(False); end;
        function g(narrow); var d, k, m; begin DLL.DefineEnvironment(narrow); d := DLL.DefineDLL('kernel32'); d.DefineProc('ExitProcess', vt_ui4, vt_void); d.DefineProc('MulDiv', vt_i4, vt_i4, vt_i4, vt_i4); d.DefineProc('lstrcpyW', vt_ptr, vt_ptr, vt_void); d.DefineProc('RtlZeroMemory', vt_ptr, vt_ptr, vt_void); k := DLL.Load('kernel32.dll'); DLL.DefineEnvironment(False); result := '';
        try k.ExitProcess(7); except result := ExceptionMessage; end; result := result + '|' + VarToStr(k.MulDiv(10, 6, 4)) + '|'; try k.RtlZeroMemory(16, 64); except result := result + ExceptionMessage; end; result := result + '|' + VarToStr(k.MulDiv(10, 6, 4)); end;";
    let rt = runtime(&[("U", code)]);
    let call = |n: &str, narrow: bool| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![Value::Bool(narrow)]).map(|v| v.text()).unwrap();
    let begun = std::time::Instant::now();
    assert_eq!(call("f", false), "true 1024 3 -5000000000 123456789012 ,two 30truefalse ÑU truetrue24OwnMenu 7 2,5 hé 0 true false87");
    {
        assert_eq!(call("f", true), "true 1024 3 -5000000000 123456789012 ,two 30truefalse ÑU truetrue24OwnMenu 7 2,5 hé 0 true true87");
    }
    for narrow in [false, true] {
        let said = call("g", narrow);
        let parts: Vec<&str> = said.split('|').collect();
        assert!(parts.len() == 4 && parts[0].contains("(code 0x00000007)") && parts[1] == "15" && parts[2].contains("(code 0xC0000005)") && parts[3] == "15", "{said}");
    }
    assert!(begun.elapsed() < Duration::from_secs(120));
}

/// `Database Table Checkpoint` and `DBTables`, with a recordset kept in a file: its provider comes with Windows.
#[test]
fn rows_of_a_database_are_compared() {
    use openguitest_formats::dbtable::{Cell, Column, DbTable, Sort, data};
    let dir = std::env::temp_dir().join(format!("guitest-dbtable-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let put = |price: f64| {
        let date = |d: &str| Value::Date(crate::dates::parse(d).unwrap());
        crate::com::pretended::put("Cars", Ok((["Id", "Name", "Price", "Sold"].map(String::from).to_vec(), vec![
            vec![Value::Int(1), Value::str("Uno"), Value::Float(price), date("2020-01-02T00:00:00")], vec![Value::Int(2), Value::str("Dos"), Value::Null, date("2021-03-04T05:06:07")],
        ])));
    };
    put(10.5);
    let cell = |sort, text: &str| Cell { sort, text: text.into() };
    let kept = DbTable {
        name: "Cars".into(), connection: "Provider=None".into(), login: String::new(), query: true, source: "Cars".into(), only: None,
        columns: [("Id", true), ("Name", false), ("Price", false), ("Sold", false)].map(|(n, key)| Column { name: n.into(), key }).into(),
        rows: vec![
            vec![cell(Sort::Integer, "1"), cell(Sort::Text, "Uno"), cell(Sort::Double, "10.5"), cell(Sort::Date, "2020-01-02T00:00:00.000Z")],
            vec![cell(Sort::Integer, "2"), cell(Sort::Text, "Dos"), cell(Sort::Null, ""), cell(Sort::Date, "2021-03-04T05:06:07.000Z")],
        ],
    };
    let file = dir.join("Cars.tcBTable");
    std::fs::write(data(&file), kept.written()).unwrap();
    let mut rt = runtime(&[("U", "function f; begin result := DBTables.Cars.RowCount + DBTables.Cars.ColumnCount; result := VarToStr(result) + ' ' + DBTables.Cars.Values(0, 1) + ' ' + VarToStr(DBTables.Cars.Values(0, 2)) + ' ' + VarToStr(DBTables.Cars.ColumnIndex('price')); end;
        function out; begin DBTables.Cars.Values(9, 0); end; function quiet; begin result := DBTables.Cars.Compare(false); end; function warned; begin result := DBTables.Cars.Compare; end;")]);
    rt.project.databases.insert("cars".into(), file);
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]).map(|v| v.text());
    let look = |name: &str| {
        rt.log.start("p", name);
        let r = crate::databases::check(&rt, name);
        let all = rt.log.results.borrow();
        let last = all.last().unwrap().entries.last().map(|e| (e.level, e.text.clone(), e.new.is_some()));
        (r, last)
    };
    assert_eq!(call("f").unwrap(), "6 Uno 10,5 2");
    let out = call("out").unwrap_err();
    assert!(matches!(&out, Flow::Error(m) if m.contains("The row index is out of bounds.")), "{out:?}");
    let (r, said) = look("Cars");
    assert!(r.unwrap() && said.as_ref().unwrap().0 == Level::Checkpoint, "{said:?}");
    put(11.0);
    let (r, said) = look("cars");
    let said = said.unwrap();
    assert!(!r.unwrap() && said.0 == Level::Error && said.2 && said.1.contains("The \"Price\" field of row 0 contains a value (11) that differs from the stored one (10,5)."), "{said:?}");
    rt.log.start("p", "quiet");
    assert_eq!((call("quiet").unwrap(), rt.log.results.borrow().last().unwrap().entries.len()), ("False".into(), 0));
    assert_eq!((call("warned").unwrap(), rt.log.results.borrow().last().unwrap().entries.last().unwrap().level), ("False".into(), Level::Warning));
    assert!(look("nosuch").0.is_err());
    crate::com::pretended::put("Cars", Err("it is not there".into()));
    assert!(look("cars").0.is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A recordset, as ADO keeps it.
/// The same rows, read with ADO: its provider for files comes with Windows.
#[test]
#[ignore = "needs ADO"]
fn rows_are_read_with_ado() {
    let file = std::env::temp_dir().join(format!("guitest-cars-{}.xml", std::process::id()));
    std::fs::write(&file, CARS.replace("PRICE", "10.5")).unwrap();
    let rt = runtime(&[]);
    let (columns, rows) = crate::com::rows(&rt, "Provider=MSPersist", &file.display().to_string(), false).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(columns, ["Id", "Name", "Price", "Sold"]);
    assert_eq!(rows.iter().map(|r| r.iter().map(Value::text).collect::<Vec<_>>().join("|")).collect::<Vec<_>>(), ["1|Uno|10,5|02/01/2020", "2|Dos||04/03/2021 5:06:07"]);
}

const CARS: &str = "<xml xmlns:s='uuid:BDC6E3F0-6DA3-11d1-A2A3-00AA00C14882' xmlns:dt='uuid:C2F41010-65B3-11d1-A29F-00AA00C14882' xmlns:rs='urn:schemas-microsoft-com:rowset' xmlns:z='#RowsetSchema'>
<s:Schema id='RowsetSchema'><s:ElementType name='row' content='eltOnly'>
<s:AttributeType name='Id' rs:number='1'><s:datatype dt:type='int' dt:maxLength='4' rs:fixedlength='true' rs:maybenull='false'/></s:AttributeType>
<s:AttributeType name='Name' rs:number='2' rs:nullable='true'><s:datatype dt:type='string' dt:maxLength='20'/></s:AttributeType>
<s:AttributeType name='Price' rs:number='3' rs:nullable='true'><s:datatype dt:type='float' dt:maxLength='8' rs:fixedlength='true'/></s:AttributeType>
<s:AttributeType name='Sold' rs:number='4' rs:nullable='true'><s:datatype dt:type='dateTime' rs:dbtype='variantdate' dt:maxLength='16' rs:fixedlength='true'/></s:AttributeType>
<s:extends type='rs:rowbase'/></s:ElementType></s:Schema>
<rs:data><z:row Id='1' Name='Uno' Price='PRICE' Sold='2020-01-02T00:00:00'/><z:row Id='2' Name='Dos' Sold='2021-03-04T05:06:07'/></rs:data></xml>";

/// Without classes in the project, or without Java, it is said; the text of a PDF does not need either.
#[test]
fn classes_of_java_that_cannot_be_reached_are_said() {
    let mut rt = runtime(&[("U", "function f; begin result := JavaClasses.java_util.ArrayList.newInstance.size; end; function g; begin JavaClasses.org_apache_pdfbox_util.PDFTextStripper.newInstance.setStartPage(1); JavaClasses.org_apache_pdfbox_pdmodel.PDDocument.load_3('Z:\\nothing.pdf'); end;")]);
    let error = |rt: &Runtime, n: &str| match rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]) { Err(Flow::Error(m)) => m, _ => panic!("{n}") };
    assert!(error(&rt, "f").starts_with("JavaClasses.java_util is not there: the project has no class in its page Java Bridge"));
    rt.project.java.classes = vec!["java.util.ArrayList".into(), "org.apache.pdfbox.pdmodel.PDDocument".into()];
    rt.config.settings.java = Some(r"Z:\nothing".into());
    assert!(error(&rt, "f").starts_with(r"JavaClasses: there is no Java in Z:\nothing"));
    assert!(error(&rt, "g").contains("nothing.pdf"));
}

/// `JavaClasses`, with classes of Java and one that is made here: constructors, methods with the same name, lists, exceptions, and what is not as it has to be.
#[test]
#[ignore = "opens other programs"]
fn classes_of_java_are_used_from_the_scripts() {
    let dir = std::env::temp_dir().join(format!("openguitest-classes-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(dir.join("Box.java"), "package com.acme; import java.util.*; public class Box { public static int made; public String _note = \"n\"; private int size; public static final long BIG = 5000000000L; public enum Color { RED, GREEN }
        public Box() { this(1); } public Box(int n) { size = n; made++; } public Box(String s) { this(s.length()); } public int size() { return size; } public Color color(Color c) { return c == Color.RED ? Color.GREEN : null; }
        public static String of(java.net.URL u) { return \"url\"; } public static String of(int n, int m) { return \"two\"; } public static String of(String s) { return \"text\"; } public static String of(java.io.File f) { return \"file\"; } public static String of(byte[] b) { return \"bytes\" + b.length; }
        public int[][] grid() { return new int[][] {{1, 2}, {3, 4}}; } public Object any(Object o) { return o; } public String kind(Object o) { return o == null ? \"none\" : o.getClass().getSimpleName(); } public Date day(Date d) { return new Date(d.getTime() + 86400000L); } public double half(double d) { System.out.println(d); return d / 2; } public void nothing() { }
        public java.math.BigDecimal price() { return new java.math.BigDecimal(\"12.50\"); } public static class Lid { public static String name() { return \"lid\"; } } public void stop() { System.exit(3); } public void forever() { while (true) ; } }").unwrap();
    let made = std::process::Command::new("javac").args(["--release", "8", "-Xlint:-options", "-d"]).arg(dir.join("lib")).arg(dir.join("Box.java")).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let good = [
        ("r(b.size) + r(B.newInstance_2(7).size()) + r(B.newInstance_3('abc').size) + r(B.made)", "1733"), ("B.of_2(o).OleValue + B.of_3('x').OleValue + B.of_5(1, 2).OleValue + B.of_3(1, 2).OleValue", "filetexttwotwo"),
        ("b.znote.OleValue + r(B.BIG) + b.color('red').OleValue + b.color(0).name.OleValue + r(b.color(1) = nil)", "n5000000000GREENGREENtrue"),
        ("r(b.grid.Length) + r(b.grid.Items(1).Items(0)) + r(b.half(5)) + r(b.half('3,5' = ''))", "232,50"), ("b.kind(1).OleValue + b.kind('a').OleValue + b.kind(1.5).OleValue + b.kind(true).OleValue + b.kind(B.BIG).OleValue", "IntegerStringDoubleBooleanLong"),
        ("VarToStr(b.day(aqConvert.StrToDate('01/02/2024')).OleValue)", "02/02/2024"), ("r(b.price.OleValue) + b.price.toString.OleValue + b.nothing + B.Lid.name.OleValue", "12,512.50lid"),
        ("r(l.add(b)) + r(l.add('x')) + r(l.size) + r(l.get(0).size) + l.get(1).OleValue + l.iterator.next.JavaClassName", "truetrue21xBox"), ("l.JavaFullClassName + r(aqObject.GetPropertyValue(l, 'JavaClassName'))", "java.util.ArrayListArrayList"),
    ];
    let wrong = [("b.nosuch", "Undeclared identifier: nosuch"), ("JavaClasses.java_util.HashMap", "Undeclared identifier: HashMap"), ("JavaClasses.java_text", "Undeclared identifier: java_text. The classes"), ("b.size(1)", "Wrong number of parameters"), ("b.half('x')", "Parameter type mismatch"), ("b.any(Log)", "Parameter type mismatch"),
        ("l.get(9)", "java.lang.IndexOutOfBoundsException: "), ("b.stop", "JavaClasses: the Java of the scripts has ended")];
    let code: String = good.iter().map(|g| g.0).chain(wrong.iter().map(|w| w.0)).enumerate().map(|(i, c)| format!("function f{i}; begin start; result := {}; end; ", c.replace("B.", "JavaClasses.com_acme.Box."))).collect();
    let mut rt = runtime(&[("U", &format!("var b, l, o; procedure start; begin b := JavaClasses.com_acme.Box.newInstance; l := JavaClasses.java_util.ArrayList.newInstance; o := JavaClasses.java_io.File.newInstance('a'); end; function r(v); begin result := VarToStr(v); end; {code} function last; begin start; b.forever; end;"))]);
    rt.project.dir = dir.clone();
    rt.project.java = openguitest_formats::properties::Java { classes: ["com.acme.Box", "java.util.ArrayList", "java.io.File", "com.acme.None"].map(String::from).to_vec(), paths: vec!["lib".into()] };
    rt.log.start("p", "t");
    let call = |i: usize| rt.call(&rt.find_routine(Some("u"), &format!("f{i}")).unwrap(), vec![]).map(|v| v.text());
    for (i, (code, says)) in good.iter().enumerate() {
        assert_eq!(call(i).unwrap(), *says, "{code}");
    }
    for (i, (code, says)) in wrong.iter().enumerate() {
        assert!(matches!(call(good.len() + i), Err(Flow::Error(m)) if m.starts_with(says)), "{code}");
    }
    let said = rt.log.results.borrow().iter().flat_map(|r| &r.entries).filter(|e| e.level == Level::Warning && e.text.starts_with("Java Bridge: the class com.acme.None")).count();
    assert_eq!(said, 1);
    // It is opened again after it has ended.
    assert_eq!(call(0).unwrap(), "1733");
    // One that does not end is cut with the test.
    rt.log.until.set(Some(std::time::Instant::now() + Duration::from_millis(1500)));
    assert!(rt.call(&rt.find_routine(Some("u"), "last").unwrap(), vec![]).is_err());
    crate::classes::close();
    std::fs::remove_dir_all(&dir).ok();
}

/// `dotNET`, with what TestComplete 15.86 says: the names of what is repeated, what is given as an object and what is given as it is.
#[test]
fn types_of_net_are_used() {
    let all = ["r(b.Length) + b.ToString().OleValue + r(b.Chars(1))", "r(dotNET.System.Math.Max_5(3, 4)) + r(dotNET.System.Math.Abs_4(-3)) + r(dotNET.System.Int64.MaxValue)",
        // With other parameters than those of its number, the first one that has as many.
        "dotNET.System.DateTime.zctor_4(2024, 2, 3).ToString_3('dd-MM-yyyy').OleValue + r(dotNET.System.DateTime.zctor_3(2024, 2, 3).OleValue)",
        "dotNET.System_IO.Path.Combine('a', 'b').OleValue + dotNET.System_IO.Path.GetExtension('a.txt') + r(dotNET.System_IO.Path.GetExtension('a.txt') = '.txt')",
        "r(l.Add('x')) + r(l.Add(5)) + r(l.Add(b)) + l.Item(0).OleValue + r(l.Item(1).OleValue) + l.Item(2).ToString().OleValue + r(l.Count) + r(l.Contains(5))",
        "dotNET.System.DayOfWeek.Monday.OleValue + dotNET.System.Environment.GetFolderPath('System').ClrFullClassName + r(dotNET.System.Environment.GetFolderPath(37).OleValue = dotNET.System.Environment.GetFolderPath('System').OleValue)",
        "r(dotNET.System.Environment.GetEnvironmentVariable('nosuch') = nil)", "r(dotNET.System.Int32.TryParse('12', d)) + r(d)", "r(aqObject.GetPropertyValue(l, 'Count')) + r(VarArrayHighBound(l.ToArray().OleValue, 1))",
        "dotNET.System_Text.Encoding.UTF8.GetString(dotNET.System_Text.Encoding.UTF8.GetBytes_2('añ')).OleValue", "aqObject.GetMethods(b).Next.Name"];
    let wrong = ["dotNET.nosuch", "dotNET.System.IO", "l.nosuch", "l.Add(1, 2)", "l.Item(9)", "dotNET.System.Int32.Parse('x')", "dotNET.System.Uri", "dotNET.System.String.Format_4('{0}', 'a', 'b')"];
    let routine = |i: usize, e: &str| format!("function f{i}; begin start; result := {e}; end;\n");
    let code: String = all.iter().chain(&wrong).enumerate().map(|(i, e)| routine(i, e)).collect();
    let mut rt = runtime(&[("U", &format!("var b, l, d; procedure start; begin b := dotNET.System_Text.StringBuilder.zctor_3('abc'); b.Length := 2; l := dotNET.System_Collections.ArrayList.zctor(); end; function r(v); begin result := VarToStr(v) + ' '; end;\n{code}"))]);
    let call = |rt: &Runtime, i: usize| rt.call(&rt.find_routine(Some("u"), &format!("f{i}")).unwrap(), vec![]).map(|v| v.text());
    let said: Vec<String> = (0..all.len()).map(|i| call(&rt, i).unwrap_or_else(|e| panic!("{}: {e:?}", all[i]))).collect();
    assert_eq!(said[..10], ["2 ab98 ", "4 3 9223372036854775807 ", "03-02-202403/02/2024 ", "a\\b.txtfalse ", "0 1 2 x5 ab3 true ", "MondaySystem.Stringtrue ", "true ", "true 12 ", "0 -1 ", "añ"]);
    let bad: Vec<String> = (all.len()..all.len() + wrong.len()).map(|i| match call(&rt, i) { Err(Flow::Error(m)) => m, r => panic!("{r:?}") }).collect();
    for (m, part) in bad.iter().zip(["Undeclared identifier: nosuch", "Undeclared identifier: IO", "Undeclared identifier: nosuch", "Wrong number of parameters", "System.ArgumentOutOfRangeException", "System.FormatException", "Undeclared identifier: Uri", ""]) {
        assert!(m.contains(part), "{m}");
    }
    // The libraries that the project adds, and one that is not there.
    rt.project.libraries = vec!["System, Version=4.0.0.0, Culture=neutral, PublicKeyToken=b77a5c561934e089".into(), "nosuch.dll".into()];
    rt.log.start("p", "libraries");
    assert!(call(&rt, all.len() + 6).is_ok());
    assert!(rt.log.results.borrow().last().unwrap().entries.iter().any(|e| e.level == Level::Warning && e.text.contains("nosuch.dll")));
}

/// Expressions that point back to a part of what they have found, with what TestComplete 15.86 finds.
#[test]
fn expressions_point_back() {
    let find = |expression: &str, modifiers: &str, text: &str| {
        let src = format!("function f; var a; begin a := HISUtils.RegExpr; a.ModifierStr := '{modifiers}'; a.Expression := '{expression}'; if a.Exec('{text}') then result := a.Match(0) + '|' + a.Match(1) + '|' + VarToStr(a.MatchPos(0)) else result := 'no'; end;");
        ok(&src)
    };
    for (expression, modifiers, text, found) in [
        (r"(\w)\1", "", "hello", "ll|l|3"), (r"(a|b)(c?)\1\2x", "", "zz acacx", "acacx|a|4"), (r"(a|b)(c?)\1\2x", "", "zz acabx", "no"), (r#"(["])(.*?)\1"#, "", r#"say "its" now"#, "\"its\"|\"|5"),
        (r"^(\d+)-\1$", "", "12-12", "12-12|12|1"), (r"^(\d+)-\1$", "", "12-13", "no"), (r"(\w+) \1", "i", "the THE cat", "the THE|the|1"), (r"(\w+) \1", "", "the THE cat", "no"), (r"(x)?\1y", "", "ay", "no"), (r"\2(a)(b)", "", "ab", "no"),
        (r"((\w)\2)+\1", "", "aabbbb", "aabbbb|bb|1"), (r"(\w{2,3}?)[-_]\1\b", "", "abc-bc abc_abc", "bc-bc|bc|2"), (r"(?:x|(y))z\1", "", "yzy", "yzy|y|1"),
    ] {
        assert_eq!(find(expression, modifiers, text), found, "{expression} in {text}");
    }
    assert_eq!(ok(r"function f; var a; begin a := HISUtils.RegExpr; a.Expression := '(\w+) \1'; result := a.Replace('go go, there there', '-'); end;"), "-, -");
    // One that would take for ever ends, and says that it is not known.
    assert!(error(&format!(r"function f; var a; begin a := HISUtils.RegExpr; a.Expression := '(a*)*\1b'; result := a.Exec('{}'); end;", "a".repeat(60))).contains("takes too long"));
}

/// `slPacker`, and how a picture is kept.
#[test]
fn files_are_packed() {
    let dir = std::env::temp_dir().join(format!("guitest-packer-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("in/sub")).unwrap();
    std::fs::write(dir.join("in/a.txt"), "a".repeat(5000)).unwrap();
    std::fs::write(dir.join("in/sub/b.txt"), "b").unwrap();
    let d = dir.display();
    let src = format!("function f; var l; begin l := slPacker.GetFileListFromFolder('{d}\\in'); result := l + VarToStr(slPacker.Pack(l, '{d}\\in', '{d}\\one.zip')) + VarToStr(slPacker.Pack('nosuch', '{d}\\in', '{d}\\two.zip')) + VarToStr(slPacker.Pack('{d}\\in\\a.txt', '{d}\\in', '{d}\\two.zip')); end;");
    assert_eq!(ok(&src), "a.txt\r\nsub\r\ntruefalsefalse");
    let zip = std::fs::read(dir.join("one.zip")).unwrap();
    let has = |t: &str| zip.windows(t.len()).any(|w| w == t.as_bytes());
    assert!(zip.starts_with(b"PK") && zip.len() < 1000 && has("a.txt") && has("sub/b.txt") && !dir.join("two.zip").exists());
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(ok("function f; var a; begin a := Log.CreatePictureConfiguration('png'); a.CompressionLevel := 9; result := VarToStr(a.CompressionLevel) + VarToStr(a.Interlaced) + VarToStr(BuiltIn.GetOrd('A')); end;"), "9false65");
    assert_eq!(error("function f; var a; begin a := Log.CreatePictureConfiguration('png'); a.CompressionLevel := 10; end;").split(" [").next().unwrap(), "Invalid compression level value for PNG pictures: 10");
}

/// Who called whom, in an error and, when the script says it, in the rest: the routines with what they were given, the lines from 0 and the steps of a test in their order.
/// As TestComplete wrote it.
#[test]
fn messages_say_who_called_them() {
    use crate::project::{Arg, KeywordTest, Kind, Named, Op};
    let code = "procedure Third(t);\nbegin\n  Log.Error('error');\n  Log.Message('message');\nend;\n\nprocedure First(a);\nbegin\n  Third('it''s \"x\"');\n  Third(2.5);\n  Third(true);\n  Third(aqDateTime.SetDateTimeElements(2030, 4, 5, 6, 7, 8));\n  Log.CallStackSettings.EnableStackOnMessage := true;\n  Log.CallStackSettings.EnableStackOnError := false;\n  Third('two');\nend;\n";
    let mut rt = runtime(&[("Helpers", code)]);
    rt.project.unit_keys.insert("{1}".into(), "Helpers".into());
    let of = |rt: &Runtime| {
        let all = rt.log.results.borrow();
        all.last().unwrap().entries.iter().map(|e| (e.stacked, e.from.iter().map(|c| format!("{} {}", c.line, c.text)).collect::<Vec<_>>().join(" < "))).collect::<Vec<_>>()
    };
    rt.log.start("P", "one");
    rt.call(&rt.find_routine(Some("helpers"), "First").unwrap(), vec![Value::Int(7)]).unwrap();
    let said = of(&rt);
    assert_eq!(said.len(), 10);
    assert_eq!(said[0], (true, "2 Third('it's \"x\"') < 8 First(7)".into()));
    assert_eq!(said[1], (false, "3 Third('it's \"x\"') < 8 First(7)".into()));
    assert!(said[2].1.starts_with("2 Third(") && said[4].1.starts_with("2 Third(True)") && said[6].1.contains("2030") && !said[8].0, "{said:?}");
    assert_eq!(said[9], (true, "3 Third('two') < 14 First(7)".into()));
    // What a test changes does not reach the next one.
    crate::host::forget_stacks(&rt);
    // From a keyword test: its step, counting those that are inside of the ones before.
    let op = |kind: Kind, children: Vec<Op>| Op { kind, wait: None, children };
    let call = || op(Kind::Script { unit: "Helpers".into(), routine: "Third".into(), args: vec![Named { name: "t".into(), arg: Arg::Value(Value::Int(1)) }] }, vec![]);
    let nothing = || op(Kind::Comment, vec![]);
    let test = KeywordTest { name: "Alpha".into(), tags: vec![], params: vec![], variables: vec![], ops: vec![nothing(), op(Kind::Group("G".into()), vec![nothing(), call()]), call()] };
    rt.project.keywords.insert("alpha".into(), std::rc::Rc::new(test));
    rt.project.keyword_keys.insert("{2}".into(), "Alpha".into());
    rt.log.start("P", "two");
    crate::keyword::run(&rt, "Alpha", vec![]).unwrap();
    let said: Vec<_> = of(&rt).into_iter().filter(|s| !s.1.is_empty() && s.0).collect();
    assert_eq!(said, [(true, "2 Third(1) < 3 Alpha()".into()), (true, "2 Third(1) < 4 Alpha()".into())]);
    // VBScript says only the names. Written by TestComplete 15.86 for this script.
    let script = "Sub Third(t)\r\n  Log.Error \"error \" & t\r\nEnd Sub\r\n\r\nFunction Second(a, b)\r\n  Third a\r\nEnd Function\r\n\r\nSub First\r\n  Second \"one\", 2.5\r\n  Third True\r\n  Log.CallStackSettings.EnableStackOnMessage = True\r\n  Log.Message \"last\"\r\nEnd Sub\r\n";
    let rt = runtime_of(&[("U.svb", script)]);
    rt.log.start("P", "three");
    rt.call(&rt.find_routine(Some("u"), "First").unwrap(), vec![]).unwrap();
    assert_eq!(of(&rt), [(true, "1 Third < 5 Second < 9 First".into()), (true, "1 Third < 10 First".into()), (true, "12 First".into())]);
    // One that ends with an error that is caught; one of another unit, that comes back; and a function without parentheses.
    let own = "Option Explicit\r\nFunction Bad\r\n  Bad = 1 / 0\r\nEnd Function\r\nFunction Good(n)\r\n  Dim i\r\n  i = n\r\n  If n > 0 Then\r\n    i = Good(n - 1)\r\n    Exit Function\r\n  End If\r\n  Log.Error \"deep\"\r\nEnd Function\r\nSub Main\r\n  On Error Resume Next\r\n  Bad\r\n  Log.Error \"caught\"\r\n  Good 2\r\n  W.Away\r\n  Log.Error \"back\"\r\nEnd Sub\r\nSub Near\r\n  Log.Error \"near\"\r\nEnd Sub\r\n";
    let rt = runtime_of(&[("U.svb", &format!("'USEUNIT W\r\n{own}")), ("W.svb", "'USEUNIT U\r\nSub Away\r\n  U.Near\r\nEnd Sub\r\n")]);
    rt.log.start("P", "three");
    rt.call(&rt.find_routine(Some("u"), "Main").unwrap(), vec![]).unwrap();
    assert_eq!(of(&rt).into_iter().map(|s| s.1).collect::<Vec<_>>(), ["17 Main", "12 Good < 9 Good < 9 Good < 18 Main", "23 Near < 2 Away < 19 Main", "20 Main"]);
    // JavaScript says only the names, and those without one.
    let script = "function Third(t) {\n  Log.Error(t);\n}\nclass Box {\n  Do(n) { Third(n); }\n}\nfunction First() {\n  let f = (x) => { Third(x); };\n  f(1);\n  new Box().Do(2);\n  [3].forEach(function (n) { Third(n); });\n}\n";
    let rt = runtime_of(&[("U.js", script)]);
    rt.log.start("P", "three");
    rt.call(&rt.find_routine(Some("u"), "First").unwrap(), vec![]).unwrap();
    assert_eq!(of(&rt).into_iter().map(|s| s.1).collect::<Vec<_>>(), ["1 Third < 7 f < 8 First", "1 Third < 4 Do < 9 First", "1 Third < 10  < 10 First"]);
}

/// What only its program knows of a control, in the .NET Framework of 64 and of 32 bits and in the modern .NET, when it is installed.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn a_program_of_net_is_seen_from_inside() {
    let folder = std::env::current_exe().unwrap().ancestors().find(|f| f.join("openguitest-sample.exe").is_file()).expect("sample.ps1").to_path_buf();
    let modern = std::path::Path::new(r"C:\Program Files\dotnet\dotnet.exe");
    for (program, name) in [("openguitest-sample.exe", "openguitest-sample"), ("openguitest-sample32.exe", "openguitest-sample32"), ("modern", "dotnet")] {
        if program == "modern" && !modern.is_file() {
            println!("without the modern .NET");
            continue;
        }
        for kind in ["forms", "wpf"] {
            let own = if kind == "forms" { "
                Check('colour', w.WinFormsObject('save').BackColor.Name, 'Control'); s := w.WinFormsObject('status'); Check('enumerated', s.TextAlign, 'TopLeft'); Check('its value', s.TextAlign.OleValue, 'TopLeft');
                s.BackColor := w.WinFormsObject('customer').BackColor; Check('put', s.BackColor.Name, 'Window'); s.TextAlign := 'MiddleCenter'; Check('by its name', s.TextAlign, 'MiddleCenter');
                Check('data', w.WinFormsObject('customer').Parent.Controls.Count > 5, true); Check('method', w.WinFormsObject('customer').FindForm().Text, 'Sample (Forms)');
                c := w.WinFormsObject('city'); Check('indexed', c.Items.Item(1), 'Madrid'); c.SelectedIndex := 1; Check('its event', c.wText, 'Madrid');
                Check('type', s.GetType().FullName, 'System.Windows.Forms.Label'); w.WinFormsObject('save').PerformClick(); Check('done', Pos('Saved', s.wText) = 1, true);
                // It opens a window that waits for its answer: the test goes on.
                w.WinFormsObject('ask').PerformClick();" } else { "
                Check('colour', w.WPFObject('status').Foreground.Color.ToString(), '#FF000000'); s := w.WPFObject('status'); s.FontSize := 20; Check('put', s.FontSize, 20);
                Check('type', w.WPFObject('save').GetType().FullName, 'System.Windows.Controls.Button'); Check('content', w.WPFObject('save').Content, 'Save');
                c := w.WPFObject('city'); Check('indexed', c.Items.GetItemAt(1), 'Madrid'); c.SelectedIndex := 1; Check('its event', c.wText, 'Madrid'); s.Text := 'mine'; Check('its text', s.wText, 'mine');
                Check('parent', w.WPFObject('customer').Parent.Children.Count, 12); w.WPFObject('ask').Command := nil;" };
            let ended = if kind == "forms" { "dlg := Sys.Process('PROGRAM').WaitWindow('#32770', 'Question', 1, 5000); Check('dialog', dlg.Exists, true); dlg.UIAObject('6').Click; Check('answer', s.WaitProperty('wText', 'Yes', 3000), true);" } else { "" };
            let mut rt = runtime(&[("U", &r"
                procedure Check(what, is, wanted); begin if VarToStr(is) <> VarToStr(wanted) then raise what + ': ' + VarToStr(is) + ' / ' + VarToStr(wanted); end;
                function f; var w, s, c, dlg, i;
                begin
                  Sys.WaitProcess('PROGRAM', 10000);
                  w := Sys.Process('PROGRAM').WaitWindow('*', 'Sample (*', 1, 10000); w := Sys.Process('PROGRAM').WinFormsObject('Sample*');
                  OWN
                  ENDED
                  Check('not there', aqObject.IsSupported(s, 'NoSuchThing'), false);
                  for i := 1 to 100 do s.Tag;
                  result := 'right';
                end;".replace("OWN", own).replace("ENDED", ended).replace("PROGRAM", name))]);
            rt.config.auto_wait = Duration::from_secs(5).into();
            let mut order = if program == "modern" { std::process::Command::new(modern) } else { std::process::Command::new(folder.join(program)) };
            if program == "modern" {
                order.arg(folder.join("openguitest-sample.dll"));
            }
            let mut open = order.arg(kind).spawn().unwrap();
            std::thread::sleep(Duration::from_millis(1500));
            let begun = std::time::Instant::now();
            let r = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]);
            // What the inspector shows: the same, with the objects to go on.
            let shown = (|| {
                let mut seen = crate::uia::Seen::new(open.id()).ok()?;
                let tree = seen.answer(&serde_json::json!({"do": "tree"})).ok()?;
                fn save(list: &serde_json::Value) -> Option<u64> {
                    list.as_array()?.iter().find_map(|c| if c.to_string().contains("\"save\"") { save(&c["children"]).or(c["object"].as_u64()) } else { None })
                }
                let mut look = |o: &serde_json::Value| seen.answer(&serde_json::json!({"do": "members", "object": o})).ok();
                let all = look(&save(&tree)?.into())?;
                let one = |all: &serde_json::Value, name: &str| all.as_array().and_then(|a| a.iter().find(|m| m["name"] == name).cloned());
                let colour = one(&all, if kind == "forms" { "BackColor" } else { "Background" })?;
                let inside = look(&colour["object"])?;
                Some((colour["value"].as_str()?.to_string(), one(&inside, if kind == "forms" { "Name" } else { "Opacity" })?["value"].as_str()?.to_string(), one(&all, "wText").is_some() || one(&all, "Click").is_some()))
            })();
            println!("inspector: {shown:?}");
            println!("{program} {kind}: {:?} in {:.1} s", r.as_ref().map(|v| v.text()), begun.elapsed().as_secs_f32());
            let _ = open.kill();
            let _ = open.wait();
            assert!(r.is_ok(), "{program} {kind}: {:?}", r.err());
            assert!(shown.is_some_and(|s| s.2 && s.1 == if kind == "forms" { "Control" } else { "1" }));
        }
    }
}

/// A project that opens its program, has a test that only fails the first time, another one that always does, and closes it.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn a_project_that_closes_its_program_is_repeated_with_it() {
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let dir = std::env::temp_dir().join(format!("openguitest-again-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Script")).unwrap();
    let items: String = ["Before", "Opens", "Unstable", "Wrong", "Closes"].iter().map(|n| format!(r#"<testItem name="{n}" key="{{{n}}}" group="False" enabled="True" testMoniker="{{U}}{n}" count="1"><testParameters /><children /></testItem>"#)).collect();
    std::fs::write(dir.join("P.mds"), format!(r#"<?xml version="1.0" encoding="UTF-8"?><Root key="{{P}}"><children><child name="Script" key="{{S}}" path="Script\Script.tcScript" /></children><testItems><children>{items}</children></testItems><variables key="{{V}}" /></Root>"#)).unwrap();
    std::fs::write(dir.join("Script/Script.tcScript"), r#"<?xml version="1.0" encoding="UTF-8"?><Root><children><child name="U" key="{U}" path="U.sd" /></children></Root>"#).unwrap();
    std::fs::write(dir.join("ran.txt"), "").unwrap();
    let note = |n: &str| format!("aqFile.WriteToTextFile('{}', '{n} ', 22, false);", dir.join("ran.txt").display());
    std::fs::write(dir.join("Script/U.sd"), format!(r"
        procedure There; begin if not Sys.WaitProcess('openguitest-sample', 0).Exists then raise 'it is not open'; Sys.Process('openguitest-sample').WaitWindow('*', '*', 1, 10000); end;
        procedure Before; begin {} end;
        procedure Opens; begin {} WshShell.Run('{}'); Sys.WaitProcess('openguitest-sample', 10000).WaitWindow('*', '*', 1, 10000); end;
        procedure Unstable; begin {} There; if not aqFile.Exists('{mark}') then begin aqFile.WriteToTextFile('{mark}', 'x', 22, true); raise 'the first time'; end; end;
        procedure Wrong; begin {} There; raise 'always'; end;
        procedure Closes; begin {} Sys.Process('openguitest-sample').Terminate; end;", note("Before"), note("Opens"), exe.display(), note("Unstable"), note("Wrong"), note("Closes"), mark = dir.join("mark.txt").display())).unwrap();
    let o = crate::options(&[dir.join("P.mds").to_string_lossy().into_owned(), "--results".into(), dir.join("results").to_string_lossy().into_owned()]).unwrap();
    let settings = crate::settings::Settings { pace: Duration::ZERO, retry: true, ..Default::default() };
    assert_eq!(crate::passes(&o, &settings), Ok(false));
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert_eq!(ran.trim_start_matches('\u{feff}').trim(), "Before Opens Unstable Wrong Closes Opens Unstable Closes Opens Wrong Closes");
    // The unstable one has gone right, and the other one has not.
    let again = |n: &str| std::fs::read_to_string(dir.join(format!("results/repeated/{n}/report.html"))).unwrap();
    assert!(!again("3-P___Unstable").contains("the first time") && again("4-P___Wrong").contains("always"));
    let _ = std::env::set_current_dir(std::env::temp_dir());
    std::fs::remove_dir_all(dir).unwrap();
}

/// An object that TestComplete wrote, with a made-up name.
const BOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../formats/tests/fixture/Box.tcObject");

/// A control of a program, for what is compared with `Objects`: how it is called, what it says and what it has inside.
struct Shown(Vec<(&'static str, Value)>, Vec<(&'static str, Shown)>);

impl crate::objects::Live for &Shown {
    fn read(&self, name: &str) -> Res<Value> {
        self.0.iter().find(|p| p.0 == name).map(|p| p.1.clone()).ok_or_else(|| Flow::Error(format!("it has no '{name}'")))
    }
    fn inside(&self) -> Res<Vec<(String, Self)>> {
        Ok(self.1.iter().map(|c| (c.0.to_string(), &c.1)).collect())
    }
    fn called(&self, _name: &str) -> Res<Option<Self>> {
        Ok(None)
    }
}

/// A file that TestComplete wrote, compared with a control as it was and with others: what cannot be read, or is not there, is never the same.
#[test]
fn a_stored_object_is_compared_with_a_control() {
    use openguitest_formats::objects::{open, sort};
    let mut kept = open(std::path::Path::new(BOX)).unwrap();
    let usual = |caption: &str| vec![("Enabled", Value::Bool(true)), ("Visible", Value::Bool(true)), ("WndCaption", Value::str(caption))];
    let edit = |text: &str| Shown([usual(text), vec![("wText", Value::str(text)), ("wSelection", Value::str(""))]].concat(), vec![]);
    // The arrows and the box are in another order, and the text of the box is in its name.
    let shown = |text: &str| Shown(usual(""), vec![("WinFormsObject(\"UpDownEdit\", \"1\")", edit(text)), ("WinFormsObject(\"UpDownButtons\", \"\")", Shown(usual(""), vec![]))]);
    let of = |k: &_, s: &Shown| crate::objects::differences(k, &s).unwrap();
    assert_eq!(of(&kept, &shown("1")), []);
    let changed = of(&kept, &shown("3"));
    let said: Vec<_> = changed.iter().map(|d| (d.object.as_str(), d.property.as_deref(), d.stored.as_str(), d.now.as_deref())).collect();
    let name = "WinFormsObject(\"UpDownEdit\", \"\")";
    assert_eq!(said, [(name, Some("WndCaption"), "1", Ok("3")), (name, Some("wText"), "1", Ok("3"))]);
    // Without what it had inside: each one is said.
    let alone = Shown(usual(""), vec![]);
    assert_eq!(of(&kept, &alone).iter().filter(|d| d.property.is_none()).count(), 2);
    // A property that cannot be read, also with nothing stored in it.
    let silent = Shown(vec![("Enabled", Value::Bool(true)), ("Visible", Value::Bool(true))], shown("1").1);
    let lost = of(&kept, &silent);
    assert!(lost.len() == 1 && lost[0].property.as_deref() == Some("WndCaption") && lost[0].now.is_err(), "{lost:?}");
    // What is not chosen is not looked at; a control that is, has to be there though nothing of it is compared.
    kept.properties[2].selected = false;
    assert_eq!(of(&kept, &silent), []);
    kept.children[0].properties.iter_mut().for_each(|p| p.selected = false);
    assert_eq!(of(&kept, &alone).len(), 2);
    kept.children[0].selected = false;
    assert_eq!(of(&kept, &alone).len(), 1);
    // By their type, and what was an object is not compared, but said.
    let mut one = kept.children[1].clone();
    one.properties.truncate(1);
    let mut with = |sort: &str, value: &str, now: Value| {
        (one.properties[0].sort, one.properties[0].value) = (sort.into(), value.into());
        of(&one, &Shown(vec![("Enabled", now)], vec![])).is_empty()
    };
    assert!(with(sort::DECIMAL, "0.333333333333333", Value::Float(1.0 / 3.0 - 3e-16)) && with(sort::DECIMAL, "2,5", Value::Float(2.5)) && with(sort::DECIMAL, "NaN", Value::Float(f64::NAN)) && with(sort::INTEGER, "3", Value::Float(3.0)) && with(sort::TEXT, "True", Value::Bool(true)));
    assert!(!with(sort::DECIMAL, "0.3333", Value::Float(1.0 / 3.0)) && !with(sort::INTEGER, "0", Value::Empty) && !with(sort::BOOLEAN, "True", Value::Bool(false)) && !with(sort::TEXT, "a", Value::str("A")));
    // What is not a number and what has no end come back as they were kept, and nothing else is taken for them.
    let odd = [f64::NAN, -f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    for n in odd {
        let written = crate::snapshot::valued(&Value::Float(n)).1;
        assert!(with(sort::DECIMAL, &written, Value::Float(n)), "{written}");
        for other in [1.0, if n.is_nan() { f64::INFINITY } else { -n }] {
            assert!(!with(sort::DECIMAL, &written, Value::Float(other)) && !with(sort::DECIMAL, "1", Value::Float(n)), "{written} and {other}");
        }
    }
    assert!(!with(sort::OBJECT, "(Object)", crate::host::global("log").unwrap()) && !with(sort::TEXT, "(Object)", crate::host::global("log").unwrap()));
}

/// Two controls with the same class are not mixed up: with other texts and no number, neither of them is the one that was stored.
#[test]
fn a_stored_object_is_not_taken_for_another_one() {
    use openguitest_formats::objects::Kept;
    let kept = |name: &str| Kept { selected: true, children: vec![Kept { name: name.into(), selected: true, ..Default::default() }], ..Default::default() };
    let none = || Shown(vec![], vec![]);
    let two = Shown(vec![], vec![("WPFObject(\"Label\", \"one\")", none()), ("WPFObject(\"Label\", \"two\")", none())]);
    let there = |name: &str| crate::objects::differences(&kept(name), &&two).unwrap().is_empty();
    assert!(there("WPFObject(\"Label\", \"two\")") && there("WPFObject(\"Label\", \"\", 2)"));
    assert!(!there("WPFObject(\"Label\", \"three\")") && !there("WPFObject(\"Label\", \"\", 3)") && !there("WPFObject(\"Button\", \"one\")"));
    // One that has several with the same name uses each one once.
    let same = Shown(vec![], vec![("WPFObject(\"Label\", \"one\")", none())]);
    let mut twice = kept("WPFObject(\"Label\", \"one\")");
    twice.children.push(twice.children[0].clone());
    assert_eq!(crate::objects::differences(&twice, &&same).unwrap().len(), 1);
}

/// `Objects` in the scripts: what there is, one as it was, what is wrong, and what goes to the project and away from it.
#[test]
fn the_objects_of_a_project_are_used_from_a_script() {
    let home = std::env::temp_dir().join(format!("openguitest-stored-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(r"Stores\Objects")).unwrap();
    let list = home.join(r"Stores\Objects.tcObjects");
    let box_file = home.join(r"Stores\Objects\amount.tcObject");
    std::fs::copy(BOX, &box_file).unwrap();
    std::fs::copy(BOX, home.join("other.tcObject")).unwrap();
    std::fs::write(home.join("wrong.tcObject"), "<Root />").unwrap();
    let item = "\t\t<child name=\"amount\" key=\"{1}\">\r\n\t\t\t<data signature=\"{5EFCFFBB-0DF6-45A2-ADB2-4FD0BF2A280B}\" version=\"15.0\" caption=\"amount\" ID=\"{1}\" FileName=\"Objects\\amount.tcObject\" Update=\"False\" />\r\n\t\t</child>\r\n";
    std::fs::write(&list, openguitest_formats::lists::new_objects_list().replace("<children />", &format!("<children>\r\n{item}\t</children>"))).unwrap();
    let code = format!("function f; var o, r; begin o := Objects.amount;
        r := o.Name + ' ' + VarToStr(o.ChildCount) + ' ' + VarToStr(o.PropertyCount) + ' ' + o.Properties(0).Name + '=' + VarToStr(o.Properties(0).Value) + ' ' + o.Children(1).PropertyByName('wText').Value + ' ' + o.ChildByName(o.Children(0).Name).Name;
        r := r + '|' + VarToStr(Objects.Count) + ' ' + Objects.NameByIndex(0) + ' ' + VarToStr(Objects.Contains('AMOUNT')) + VarToStr(Objects.Contains('none')) + ' ' + Objects.StoredObject('amount').Name;
        r := r + '|' + VarToStr(Objects.Add('{0}\\other.tcObject', 'other')) + VarToStr(Objects.Add('{0}\\wrong.tcObject', 'wrong')) + ' ' + Objects.NamesList(',') + ' ' + VarToStr(Objects.LastError <> '');
        r := r + '|' + VarToStr(Objects.Remove('amount')) + ' ' + VarToStr(o.ChildCount) + ' ' + Objects.NamesList(','); result := r; end;
        procedure two; begin Objects.other.Check(Sys, 1); end; procedure text; begin Objects.other.Check('x'); end; procedure none; begin Objects.none.Check(Sys); end;
        procedure turned; begin Objects.Compare('other', Sys); end; procedure loads; begin Objects.Load('x'); end;", home.display());
    let mut rt = runtime(&[("U", &code)]);
    rt.log.start("p", "t");
    rt.project.dir = home.clone();
    rt.project.objects_list = Some(list.clone());
    rt.project.objects = vec![("amount".into(), box_file.clone())];
    let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]).map(|v| v.text());
    let said = call("f");
    let wrong = ["two", "text", "none", "turned", "loads"].map(|n| match call(n) { Err(Flow::Error(m)) => m, other => format!("{other:?}") });
    let now = std::fs::read_to_string(&list).unwrap();
    let files = [box_file.exists(), home.join(r"Stores\Objects\other.tcObject").is_file()];
    std::fs::remove_dir_all(&home).unwrap();
    assert_eq!(said.unwrap(), "WinFormsObject(\"amount\") 2 3 Enabled=true 1 WinFormsObject(\"UpDownButtons\", \"\")|1 amount truefalse WinFormsObject(\"amount\")|truefalse amount,other true|true 2 other");
    assert!(wrong[0].starts_with("Wrong number of parameters") && wrong[1].starts_with("Type mismatch") && wrong[2].contains("no item named \"none\"") && wrong[3].starts_with("Type mismatch") && wrong[4].contains("not implemented"), "{wrong:?}");
    assert_eq!(files, [false, true]);
    assert!(now.contains("FileName=\"Objects\\other.tcObject\" Update=\"False\"") && !now.contains("amount"), "{now}");
}

/// One that is not there is an error of the test and not an exception, and it is not the same.
#[test]
fn a_stored_object_is_not_compared_with_nothing() {
    let mut rt = runtime(&[("U", "function f; var a; begin a := Sys.WaitProcess('openguitest-no-such', 0); result := VarToStr(Objects.amount.Check(a)) + VarToStr(Objects.Compare(a, 'amount')) + VarToStr(Objects.Save(a, 'new')) + VarToStr(Objects.Update(a, 'amount')) + VarToStr(Objects.Compare(a, 'no')) + VarToStr(Objects.Save(a, 'new', 'Enabled', 'Visible')); end;")]);
    rt.log.start("p", "t");
    rt.project.objects = vec![("amount".into(), BOX.into())];
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap().text();
    assert_eq!(said, "falsefalsefalsefalsefalsefalse");
    let results = rt.log.results.borrow();
    let errors: Vec<&str> = results.iter().flat_map(|r| &r.entries).filter(|e| e.level == Level::Error).map(|e| e.text.as_str()).collect();
    assert_eq!(errors.len(), 6, "{errors:?}");
    assert!(errors[0].contains("cannot be compared") && errors[5].starts_with("Either the \"PropNames\""), "{errors:?}");
}

/// One in which everything has been left out checks nothing, and it is not right because of it.
#[test]
fn a_stored_object_without_anything_to_compare_is_not_right() {
    let mut rt = runtime(&[("U", "function f; begin result := VarToStr(Objects.empty.Check(Sys.WaitProcess('openguitest-no-such', 0))); end;")]);
    rt.log.start("p", "t");
    let file = std::env::temp_dir().join(format!("openguitest-empty-{}.tcObject", std::process::id()));
    std::fs::write(&file, include_str!("../../formats/tests/fixture/Box.tcObject").replace("selected=\"True\"", "selected=\"False\"")).unwrap();
    rt.project.objects = vec![("empty".into(), file.clone())];
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text());
    std::fs::remove_file(file).unwrap();
    assert_eq!(said.unwrap(), "false");
    assert!(rt.log.results.borrow().iter().flat_map(|r| &r.entries).any(|e| e.level == Level::Error && e.text.contains("nothing of it is chosen")));
}

/// `check` says which ones cannot be compared, and where one that is not there is used.
#[test]
fn check_says_the_objects_that_are_missing() {
    let home = std::env::temp_dir().join(format!("openguitest-lost-objects-{}", std::process::id()));
    std::fs::create_dir_all(home.join("Objects")).unwrap();
    std::fs::copy(BOX, home.join(r"Objects\right.tcObject")).unwrap();
    std::fs::write(home.join(r"Objects\old.tcObject"), "<Root identifier=\"Stores.Objects\" version=\"9\" />").unwrap();
    let item = |n: &str| format!("<child name=\"{n}\" key=\"{{{n}}}\"><data FileName=\"Objects\\{n}.tcObject\" /></child>");
    std::fs::write(home.join("Objects.tcObjects"), format!("<Root><children>{}{}{}</children></Root>", item("right"), item("old"), item("lost"))).unwrap();
    let list = |name: &str, path: &str| format!("<Root><children><child name=\"{name}\" key=\"{{{name}}}\" path=\"{path}\"/></children></Root>");
    std::fs::write(home.join("S.tcStores"), list("Objects", "Objects.tcObjects")).unwrap();
    std::fs::write(home.join("S.tcScript"), list("U", "U.sd")).unwrap();
    std::fs::write(home.join("P.mds"), "<Root key=\"{P}\"><children><child name=\"Stores\" key=\"{1}\" path=\"S.tcStores\"/><child name=\"Script\" key=\"{2}\" path=\"S.tcScript\"/></children></Root>").unwrap();
    std::fs::write(home.join("S.pjs"), list("P", "P.mds")).unwrap();
    let say = |code: &str| {
        std::fs::write(home.join("U.sd"), format!("procedure f;\nbegin\n  {code}\nend;\n")).unwrap();
        crate::check::findings(&[home.join("P.mds")]).unwrap()
    };
    let (problems, _) = say("Objects.right.Check(Sys); Objects.none.Check(Sys);");
    let (sure, unsure) = say("Objects.Save(Sys, 'no' + 'ne'); Objects.none.Check(Sys);");
    std::fs::remove_dir_all(&home).unwrap();
    let has = |all: &[String], t: &str| all.iter().any(|p| p.contains(t));
    assert!(has(&problems, "the object none is missing (used by U, line 3)") && has(&problems, "the object old cannot be compared") && has(&problems, "the object lost cannot be compared") && !has(&problems, "right"), "{problems:?}");
    assert!(!has(&sure, "none") && has(&unsure, "the object none is missing"), "{sure:?} {unsure:?}");
}

/// The controls of a real program are kept and compared: with all that they have, with some properties, with what is inside, and with a file of TestComplete. The inspector
/// offers the same.
#[test]
#[ignore = "opens windows for a moment; first, runner/sample/sample.ps1"]
fn the_controls_of_a_program_are_stored_and_compared() {
    use openguitest_formats::objects::{Kept, open, read};
    use serde_json::json;
    let exe = std::env::current_exe().unwrap().ancestors().map(|f| f.join("openguitest-sample.exe")).find(|f| f.is_file()).expect("sample.ps1");
    let home = std::env::temp_dir().join(format!("openguitest-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("box.tcObject"), include_str!("../../formats/tests/fixture/Box.tcObject").replace("amount", "count")).unwrap();
    let code = "function f; var p, w, c, t, r, o; begin
        p := Sys.Process('openguitest-sample'); t := p.KINDObject('customer'); c := p.KINDObject('OTHER'); t.SetText('Ana');
        r := VarToStr(Objects.Save(t, 'some', 'wText;Enabled')) + VarToStr(Objects.some.Check(t)) + VarToStr(Objects.Save(c, 'whole', '', '', true)) + VarToStr(Objects.whole.Check(c)) + VarToStr(Objects.Save(c, 'without', '', 'Handle,Id'));
        o := Objects.some; t.SetText('Eva'); r := r + ' ' + VarToStr(Objects.Compare(t, 'some')) + VarToStr(Objects.some.Check(t)) + ' ';
        r := r + VarToStr(Objects.Update(t, 'some')) + VarToStr(Objects.some.Check(t)) + VarToStr(o.PropertyByName('wText').Value = 'Ana');
        result := r + ' ' + VarToStr(Objects.Save(t, 'no', 'NoSuchThing;Enabled')) + VarToStr(Objects.Save(t, 'no', 'Click')) + VarToStr(Objects.Contains('no')) + VarToStr(Objects.some.Check(c)); end;
        function g; begin result := VarToStr(Objects.box.Check(Sys.Process('openguitest-sample').WinFormsObject('count'))); end;
        function m; var p; begin p := Sys.Process('openguitest-sample'); result := VarToStr(Objects.Save(p.WinFormsObject('count'), ' inner', 'wText', '', true)) + VarToStr(Objects.Contains('inner'));
        Objects.Save(p.WinFormsObject('save'), 'k_button', 'Enabled'); Objects.Save(p.WinFormsObject('vip'), 'k_check', 'Enabled'); Objects.Save(p.WinFormsObject('cash'), 'k_radio', 'Enabled');
        Objects.Save(p.WinFormsObject('city'), 'k_combo', 'Enabled;wItemList'); Objects.Save(p.WinFormsObject('customer'), 'k_text', 'Enabled'); result := result + VarToStr(Objects.k_combo.Check(p.WinFormsObject('city'))); end;";
    for (kind, method, other) in [("forms", "WinForms", "count"), ("wpf", "WPF", "tabs")] {
        let mut rt = runtime(&[("U", &code.replace("KIND", method).replace("OTHER", other))]);
        rt.config.auto_wait = Duration::from_secs(10).into();
        rt.project.dir = home.join(kind);
        rt.project.objects = vec![("box".into(), home.join("box.tcObject"))];
        rt.log.start("P", "T");
        let mut program = std::process::Command::new(&exe).arg(kind).spawn().unwrap();
        let call = |n: &str| rt.call(&rt.find_routine(Some("u"), n).unwrap(), vec![]).map(|v| v.text());
        let waited = rt.call(&parse_unit("W", "procedure w; begin Sys.WaitProcess('openguitest-sample', 60000).WaitWindow('*', '*', 1, 60000); end;").unwrap().routines[0], vec![]);
        // It is there: what is not the same is not waited for long.
        rt.config.auto_wait.set(Duration::from_secs(1));
        let said = call("f");
        // As the first files, whose program did nothing yet.
        let made = if kind == "forms" { call("g").ok() } else { None };
        // A text that only what is inside has, a name with spaces, and what each control is for TestComplete.
        let more = if kind == "forms" { call("m").ok() } else { None };
        let stored = crate::inspect::real(|| {
            let mut seen = crate::uia::Seen::new(program.id()).unwrap();
            let tree = seen.answer(&json!({"do": "tree", "hidden": true})).unwrap();
            fn part(list: &serde_json::Value, name: &str) -> Option<u64> {
                list.as_array()?.iter().find_map(|c| if c["name"] == name { c["object"].as_u64() } else { part(&c["children"], name) })
            }
            let n = part(&tree, if kind == "forms" { "Count" } else { "Tabs" }).or_else(|| part(&tree, other)).unwrap_or_else(|| panic!("{tree}"));
            seen.answer(&json!({"do": "store", "object": n, "inside": true}))
        });
        let _ = program.kill();
        let _ = program.wait();
        waited.unwrap();
        let errors: Vec<String> = rt.log.results.borrow().iter().flat_map(|r| &r.entries).filter(|e| e.level == Level::Error).map(|e| format!("{} / {}", e.text, e.detail)).collect();
        println!("{kind}: {said:?} {made:?}\n{errors:#?}\n{}", stored.as_ref().map_or_else(Clone::clone, |s| s["file"].as_str().unwrap().into()));
        let folder = home.join(kind).join(r"Stores\Objects");
        println!("{}", std::fs::read_to_string(folder.join("whole.tcObject")).unwrap());
        assert_eq!(said.unwrap(), "truetruetruetruetrue falsefalse truetruetrue falsefalsefalsefalse", "{kind} {errors:#?}");
        assert!(kind != "forms" || made.as_deref() == Some("true"), "{errors:#?}");
        let has = |k: &Kept, n: &str| k.properties.iter().any(|p| p.name == n);
        let warned = rt.log.results.borrow().iter().flat_map(|r| &r.entries).filter(|e| e.level == Level::Warning && e.text == "Objects.Compare error" && e.detail.contains("wText")).count();
        assert_eq!(warned, 1, "{kind}");
        if kind == "forms" {
            assert_eq!(more.as_deref(), Some("truetruetrue"), "{errors:#?}");
            assert_eq!(["button", "check", "radio", "combo", "text"].map(|n| open(&folder.join(format!("k_{n}.tcObject"))).unwrap().kind), ["2", "2", "2", "1", "3"]);
            assert!(std::fs::read_to_string(folder.join("k_combo.tcObject")).unwrap().contains("isBinary=\"True\""));
        }
        let (some, whole, without) = (open(&folder.join("some.tcObject")).unwrap(), open(&folder.join("whole.tcObject")).unwrap(), open(&folder.join("without.tcObject")).unwrap());
        assert_eq!((some.properties.iter().map(|p| (p.name.as_str(), p.value.as_str())).collect::<Vec<_>>(), some.name.as_str()), (vec![("Enabled", "True"), ("wText", "Eva")], format!("{method}Object(\"customer\")").as_str()));
        assert!(whole.children.len() > 1 && has(&whole, "Handle") && whole.properties.iter().any(|p| p.category == ".NET") && !has(&without, "Handle") && without.children.is_empty(), "{kind}");
        // The inspector has them all, and only the usual ones are chosen.
        let mut d = openguitest_formats::xml::Doc::create(std::path::Path::new("x.tcObject"));
        d.apply(vec![openguitest_formats::xml::Edit { range: 0..0, text: stored.unwrap()["file"].as_str().unwrap().into() }]).unwrap();
        let k = read(&d).unwrap();
        assert!((&k.name, k.children.len()) == (&whole.name, whole.children.len()) && has(&k, "Handle") && k.chosen().unwrap().properties.iter().all(|p| ["Enabled", "Visible", "WndCaption"].contains(&p.name.as_str()) || p.category == "Extended"), "{kind}");
    }
    std::fs::remove_dir_all(&home).unwrap();
}

/// The same members in the other languages.
#[test]
fn the_objects_of_a_project_are_used_in_every_language() {
    let mut rt = runtime_of(&[
        ("J.js", "function f() { let o = Objects.amount, t = o.ChildCount + ' ' + Objects.Count() + ' ' + o.Properties(0).Name + '=' + o.Properties(0).Value + ' ' + o.Children(1).PropertyByName('wText').Value + ' ' + Objects.Contains('amount'); try { Objects.Compare('amount', 'amount'); } catch (e) { t += ' wrong'; } return t; }"),
        ("S.sj", "function f() { var o = Objects.amount; var t = o.ChildCount + ' ' + Objects.Count() + ' ' + o.Properties(0).Name + '=' + o.Properties(0).Value + ' ' + o.Children(1).PropertyByName('wText').Value + ' ' + Objects.Contains('amount'); try { Objects.Compare('amount', 'amount'); } catch (e) { t += ' wrong'; } return t; }"),
        ("C.scs", "function f() { var o = Objects.amount; var t = o.ChildCount + ' ' + Objects.Count() + ' ' + o.Properties(0).Name + '=' + o.Properties(0).Value + ' ' + o.Children(1).PropertyByName('wText').Value + ' ' + Objects.Contains('amount'); try { Objects.Compare('amount', 'amount'); } catch (e) { t += ' wrong'; } return t; }"),
        ("P.scpp", "function f() { var o = Objects.amount; var t = o.ChildCount + ' ' + Objects.Count() + ' ' + o.Properties(0).Name + '=' + o.Properties(0).Value + ' ' + o.Children(1).PropertyByName('wText').Value + ' ' + Objects.Contains('amount'); try { Objects.Compare('amount', 'amount'); } catch (e) { t += ' wrong'; } return t; }"),
        ("V.svb", "Function f\nDim o, t\nSet o = Objects.amount\nt = o.ChildCount & \" \" & Objects.Count & \" \" & o.Properties(0).Name & \"=\" & CStr(CInt(o.Properties(0).Value = True)) & \" \" & o.Children(1).PropertyByName(\"wText\").Value & \" \" & CStr(CInt(Objects.Contains(\"amount\") = True))\nOn Error Resume Next\nObjects.Compare \"amount\", \"amount\"\nIf Err.Number <> 0 Then t = t & \" wrong\"\nf = t\nEnd Function\n"),
    ]);
    rt.project.objects = vec![("amount".into(), BOX.into())];
    for unit in ["j", "s", "c", "p", "v"] {
        let said = rt.call(&rt.find_routine(Some(unit), "f").unwrap(), vec![]).map(|v| v.text());
        let said = said.unwrap_or_else(|e| format!("{e:?}")).to_lowercase();
        assert_eq!(said.replace("-1", "true"), "2 1 enabled=true 1 true wrong", "{unit}");
    }
}

/// The same in Python.
#[test]
#[ignore = "needs Python"]
fn the_objects_of_a_project_are_used_in_python() {
    let mut rt = runtime_of(&[("U.py", "def f():\n    o = Objects.amount\n    t = [o.ChildCount, Objects.Count(), o.Name, o.Properties(0).Name, o.Properties(0).Value, o.Children(1).PropertyByName('wText').Value, Objects.Contains('amount')]\n    try:\n        Objects.Compare('amount', 'amount')\n    except Exception:\n        t.append('wrong')\n    return repr(t)\n")]);
    rt.project.objects = vec![("amount".into(), BOX.into())];
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"));
    assert_eq!(said.as_deref(), Ok(r#"[2, 1, 'WinFormsObject("amount")', 'Enabled', True, '1', True, 'wrong']"#));
}

/// A folder with a project that keeps an object, whose file is not called as it is, and a loose file that nobody names.
fn kept_apart(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let home = std::env::temp_dir().join(format!("openguitest-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("Objects")).unwrap();
    std::fs::copy(BOX, home.join(r"Objects\box.tcObject")).unwrap();
    std::fs::write(home.join(r"Objects\loose.tcObject"), "mine").unwrap();
    let list = home.join("Objects.tcObjects");
    let item = "<children>\r\n\t\t<child name=\"amount\" key=\"{1}\">\r\n\t\t\t<data caption=\"amount\" ID=\"{1}\" FileName=\"Objects\\box.tcObject\" Update=\"False\" />\r\n\t\t</child>\r\n\t</children>";
    std::fs::write(&list, openguitest_formats::lists::new_objects_list().replace("<children />", item)).unwrap();
    (home, list)
}

/// A new object never takes the file of another one, nor a loose one; and taking one out leaves a file that others have.
#[test]
fn a_stored_object_has_its_own_file() {
    let (home, list) = kept_apart("own-file");
    let code = format!("function r(n); begin result := VarToStr(Objects.Remove(n)); end; function a(f, n); begin result := VarToStr(Objects.Add('{}\\' + f, n)); end;", home.display());
    let mut rt = runtime(&[("U", &code)]);
    rt.log.start("p", "t");
    rt.project.dir = home.clone();
    rt.project.objects_list = Some(list.clone());
    rt.project.objects = vec![("amount".into(), home.join(r"Objects\box.tcObject"))];
    let call = |n: &str, a: &[&str]| rt.call(&rt.find_routine(Some("u"), n).unwrap(), a.iter().map(Value::str).collect()).unwrap().text();
    let text = std::fs::read_to_string(BOX).unwrap();
    let (first, second) = (text.replace("amount", "first"), text.replace("amount", "second"));
    let read = |f: &str| std::fs::read_to_string(home.join(f)).unwrap_or_else(|_| "none".into());
    let keep = |name: &str, folder: &str, t: &str| crate::stores::keep_object(&rt, name, folder, t);
    keep("box", "", &first).unwrap();
    keep("loose", "", &first).unwrap();
    assert_eq!((read(r"Objects\box.tcObject"), read(r"Objects\box1.tcObject"), read(r"Objects\loose.tcObject"), read(r"Objects\loose1.tcObject")), (text.clone(), first.clone(), "mine".into(), first.clone()));
    // Over itself, with another key as in TestComplete; brought up to date, with the same one.
    let key = || std::fs::read_to_string(&list).unwrap().lines().find(|l| l.contains("name=\"amount\"")).unwrap().split("key=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
    keep("amount", "", &second).unwrap();
    let new = key();
    assert!(new != "{1}" && std::fs::read_to_string(&list).unwrap().contains(&format!("ID=\"{new}\"")) && read(r"Objects\box.tcObject") == second);
    crate::stores::renew_object(&home.join(r"Objects\box.tcObject"), &rt, "amount", &text).unwrap();
    assert_eq!((key(), read(r"Objects\box.tcObject")), (new, text.clone()));
    // A folder is that of the project, wherever the runner is.
    keep("apart", r"Other\In", &first).unwrap();
    assert!(read(r"Other\In\apart.tcObject") == first && std::fs::read_to_string(&list).unwrap().contains(r#"FileName="Other\In\apart.tcObject""#));
    // One of the folder is shared, and is only gone with the last one that has it.
    assert_eq!((call("a", &[r"Objects\box.tcObject", "twin"]), call("r", &["amount"]), read(r"Objects\box.tcObject")), ("true".into(), "true".into(), text.clone()));
    assert_eq!((call("r", &["twin"]), read(r"Objects\box.tcObject")), ("true".into(), "none".into()));
    // A copy of another one with a name that is taken, and what is not a name.
    std::fs::create_dir_all(home.join("from")).unwrap();
    std::fs::write(home.join(r"from\box1.tcObject"), &second).unwrap();
    assert_eq!((call("a", &[r"from\box1.tcObject", " more "]), read(r"Objects\box1.tcObject"), read(r"Objects\box11.tcObject")), ("true".into(), first.clone(), second));
    assert_eq!((call("a", &[r"from\box1.tcObject", "Save"]), call("a", &[r"from\box1.tcObject", "MORE"])), ("false".into(), "false".into()));
    assert!(rt.kept_object("more").is_some());
    // Without its list, nothing is left half done.
    let before = std::fs::read_dir(home.join("Objects")).unwrap().count();
    std::fs::write(&list, "<Root").unwrap();
    assert!(keep("lost", "", &first).is_err() && rt.kept_object("lost").is_none());
    assert_eq!(std::fs::read_dir(home.join("Objects")).unwrap().count(), before);
    std::fs::remove_dir_all(&home).unwrap();
}

/// `Files` and `Regions` in the same way: what is added does not take the file of another one.
#[test]
fn a_file_that_is_added_does_not_take_the_place_of_another_one() {
    let (home, _) = kept_apart("own-copies");
    std::fs::create_dir_all(home.join("Files")).unwrap();
    std::fs::create_dir_all(home.join("from")).unwrap();
    std::fs::write(home.join(r"Files\a.txt"), "old").unwrap();
    std::fs::write(home.join(r"from\a.txt"), "new").unwrap();
    std::fs::write(home.join("Files.tcFiles"), openguitest_formats::lists::new_files_list()).unwrap();
    let code = format!("function f; begin result := VarToStr(Files.Add('{0}\\from\\a.txt', 'second')) + VarToStr(Files.Remove('second', true)) + VarToStr(Files.Add('{0}\\Files\\a.txt', 'third')) + VarToStr(Files.Remove('third', true)); end;", home.display());
    let mut rt = runtime(&[("U", &code)]);
    rt.project.dir = home.clone();
    rt.project.files_list = Some(home.join("Files.tcFiles"));
    rt.project.files = vec![("first".into(), home.join(r"Files\a.txt"))];
    let said = rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).unwrap().text();
    let (old, copy) = (std::fs::read_to_string(home.join(r"Files\a.txt")), home.join(r"Files\a1.txt").exists());
    std::fs::remove_dir_all(&home).unwrap();
    assert_eq!((said.as_str(), old.unwrap().as_str(), copy), ("truetruetruetrue", "old", false));
}

/// How a value goes with others in each language, from 13,000 questions to TestComplete 15.86: a null is one more value, and what has no value is a zero or an empty text. In
/// DelphiScript, and in a step, neither of them is equal to anything.
#[test]
fn nothing_and_nulls_are_compared_by_each_language() {
    use openguitest_formats::languages::Language;
    // The value, with what it is compared, and which conditions are met, of 0 to 3, 6 and 7.
    let asked = [
        ("null", "null", "0"), ("null", "5", "1"), ("null", "''", "1"), ("null", "nothing", "1"), ("5", "null", "1"), ("''", "null", "1"), ("nothing", "null", "1"),
        ("0", "nothing", "0"), ("''", "nothing", "0"), ("no", "nothing", "0"), ("nothing", "nothing", "0"), ("5", "nothing", "12"), ("2.5", "nothing", "12"), ("'5'", "nothing", "12"), ("'abc'", "nothing", "12"), ("yes", "nothing", "13"),
        ("nothing", "0", "0"), ("nothing", "''", "07"), ("nothing", "5", "13"),
    ];
    for (file, nothing, yes, no) in [("U.sj", "undefined", "true", "false"), ("U.js", "undefined", "true", "false"), ("U.svb", "Empty", "True", "False")] {
        let own = |v: &str| match v { "nothing" => nothing.into(), "yes" => yes.into(), "no" => no.into(), v => v.replace('\'', "\"") };
        for (actual, expected, told) in asked {
            let (a, b) = (own(actual), own(expected));
            let calls: Vec<String> = [0, 1, 2, 3, 6, 7].iter().map(|c| format!("aqObject.CompareProperty({a}, {c}, {b}, {yes}, 0)")).collect();
            let code = if nothing == "Empty" {
                format!("Function f\n f = \"\"\n{}End Function", calls.iter().zip("012367".chars()).map(|(c, n)| format!(" If {c} Then f = f & \"{n}\"\n")).collect::<String>())
            } else {
                format!("function f() {{ var s = ''; {} return s; }}", calls.iter().zip("012367".chars()).map(|(c, n)| format!("if ({c}) s += '{n}';")).collect::<String>())
            };
            let rt = runtime_of(&[(file, &code)]);
            assert_eq!(rt.call(&rt.find_routine(None, "f").unwrap(), vec![]).unwrap().text(), told, "{file}: {a} and {b}");
        }
    }
    // The same is asked by nobody else.
    let rt = runtime(&[("U", "procedure f; begin end;")]);
    let met = |a: &Value, b: &Value| crate::host::checked_condition(&rt, 0, a, b, true).unwrap();
    assert!(!met(&Value::Null, &Value::Null) && !met(&Value::Int(0), &Value::Empty));
    {
        let _script = crate::host::Caller::new(Some(Language::JScript));
        assert!(met(&Value::Null, &Value::Null) && met(&Value::Int(0), &Value::Empty));
        let _step = crate::host::Caller::new(None);
        assert!(!met(&Value::Null, &Value::Null) && !met(&Value::Int(0), &Value::Empty));
    }
    assert!(!met(&Value::Null, &Value::Null));
}

/// What cannot be a text or a number is an error in the languages that are not DelphiScript, and each one writes a true in its way.
#[test]
fn what_is_converted_by_each_language() {
    for (file, nothing, yes) in [("U.sj", "undefined", "true"), ("U.js", "undefined", "true"), ("U.svb", "Empty", "True")] {
        let basic = file == "U.svb";
        let ask = |call: &str| {
            let code = if basic { format!("Function f\n f = {call}\nEnd Function") } else { format!("function f() {{ return {call}; }}") };
            let rt = runtime_of(&[(file, &code)]);
            match rt.call(&rt.find_routine(None, "f").unwrap(), vec![]) { Ok(v) => v.text(), Err(Flow::Error(e)) => format!("! {e}"), Err(_) => "stopped".into() }
        };
        for v in [yes, nothing] {
            assert!(ask(&format!("aqConvert.StrToFloat({v})")).contains("! The argument is not a number."), "{file} {v}");
        }
        assert!(ask("aqConvert.VarToBool(null)").contains("! The argument cannot be converted."), "{file}");
        let mismatch = windows::core::HRESULT(0x8002_0005_u32 as i32).message().trim_end().to_string();
        for call in ["aqConvert.IntToStr(null)", "aqString.GetLength(null)", "aqString.Concat(null, \"x\")", "aqString.Find(\"a5b\", null)", &format!("aqString.Compare(null, \"5\", {yes})")] {
            assert!(ask(call).contains(&format!("! {mismatch}")), "{file} {call}: {}", ask(call));
        }
        assert_eq!([ask(&format!("aqConvert.VarToStr({yes})")), ask("aqConvert.VarToStr(null)"), ask(&format!("aqConvert.IntToStr({nothing})")), ask(&format!("aqString.Concat({nothing}, \"x\")"))], [if basic { "True" } else { "true" }, "", "0", "x"], "{file}");
        if basic {
            assert_eq!([ask("TypeName(aqConvert.StrToCurrency(\"12\"))"), ask("aqObject.GetVarType(5)"), ask("aqObject.GetVarType(70000)"), ask("aqObject.GetVarType(CCur(5))"), ask("aqObject.GetVarType(\"a\")")], ["Currency", "2", "3", "6", "8"]);
        }
    }
    assert_eq!(ok("function f; begin result := aqConvert.VarToStr(true) + VarToStr(aqConvert.StrToFloat(true)); end;"), "true-1");
}

/// An expression that is not understood here may be right there: it is an error, and not that the text does not have it.
#[test]
fn an_expression_that_is_not_supported_has_no_answer() {
    let rt = runtime(&[("U", "procedure f; begin end;")]);
    for pattern in [r"(\w)\1", "a(?=b)"] {
        for code in [12, 13] {
            let e = crate::host::checked_condition(&rt, code, &Value::str("ab"), &Value::str(pattern), true).unwrap_err();
            assert!(format!("{e:?}").contains("is not supported"), "{pattern}: {e:?}");
        }
    }
}

/// From what TestComplete 15.86 answers: an empty field does not say whether a condition of DelphiScript is met, and the rest of the condition may.
#[test]
fn a_null_decides_nothing_in_delphiscript() {
    const EMPTY: &str = "a := Sys.OleObject('ADODB.Recordset'); a.Fields.Append('T', 200, 50, 32); a.Open; a.AddNew; b := a.Fields.Item('T').Value; c := 5;";
    let run = |code: &str| {
        let rt = runtime(&[("U", &format!("function f; var a, b, c; begin {EMPTY} result := ''; {code} end;"))]);
        rt.call(&rt.find_routine(Some("u"), "f").unwrap(), vec![]).map(|v| v.text()).map_err(|e| format!("{e:?}"))
    };
    for code in ["if b then result := 'in';", "if not b then result := 'in';", "if b and (c = 5) then result := 'in';", "if b xor (c = 5) then result := 'in';", "while b do result := 'in';", "repeat result := 'in'; until b;"] {
        assert!(run(code).is_err_and(|e| e.contains("Could not convert variant of type (Null) into type (Boolean)")), "{code}");
    }
    for code in ["if b or (c = 5) then result := 'in';", "if not (b = 5) then result := 'in';", "if not (b and false) then result := 'in';"] {
        assert_eq!(run(code).as_deref(), Ok("in"), "{code}");
    }
    for (code, kind) in [("b and true", 1), ("true and b", 1), ("b or false", 1), ("b xor true", 1), ("b and 5", 1), ("b or 5", 3), ("b and 0", 3), ("0 or b", 1), ("not b", 1), ("b and b", 1), ("b xor 'a'", 1), ("true or b", 11), ("b and false", 11)] {
        assert_eq!(run(&format!("result := aqObject.GetVarType({code});")), Ok(kind.to_string()), "{code}");
    }
    assert!(run("result := b and 'a';").is_err_and(|e| e.contains("(OleStr) into type (Boolean)")));
}
