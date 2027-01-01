//! The window without a screen: clicks where a text is painted, types, and looks at the files.

use super::*;
use openguitest_studio::opened::{Order, Talk};
use serde_json::Value as Json;
use std::io::{BufRead, Read, Write};
use eframe::egui::{Event, PointerButton, Pos2, RawInput, Rect, Shape, vec2};

const FILES: [(&str, &str); 11] = [
    ("S/S.pjs", include_str!("../../formats/tests/fixture/S.pjs")),
    ("P/P.mds", include_str!("../../formats/tests/fixture/P.mds")),
    ("P/K/K.tcKDT", include_str!("../../formats/tests/fixture/K.tcKDT")),
    ("P/K/First.tcKDTest", include_str!("../../formats/tests/fixture/First.tcKDTest")),
    ("P/Map.tcNM", include_str!("../../formats/tests/fixture/Map.tcNM")),
    ("P/Script/Script.tcScript", include_str!("../../formats/tests/fixture/Script.tcScript")),
    ("P/Script/Tools.sd", include_str!("../../formats/tests/fixture/Tools.sd")),
    ("P/Script/More.sd", include_str!("../../formats/tests/fixture/More.sd")),
    ("P/Stores/Stores.tcStores", include_str!("../../formats/tests/fixture/Stores.tcStores")),
    ("P/Stores/Tables/Tables.tcTbls", include_str!("../../formats/tests/fixture/Tables.tcTbls")),
    ("P/Stores/Tables/Prices.tcTbl", include_str!("../../formats/tests/fixture/Prices.tcTbl")),
];

struct Screen {
    size: egui::Vec2,
    ctx: egui::Context,
    app: Studio,
    dir: PathBuf,
    /// What was painted last: text and place.
    texts: Vec<(String, Rect)>,
    /// Those that the edge of something cuts in the middle of a letter.
    halved: Vec<(String, Rect)>,
    time: f64,
    /// How many rows are pointed out because they have just come.
    fresh: usize,
    /// What has been asked to Windows for the main window.
    orders: Vec<egui::ViewportCommand>,
    /// All that has been seen since the last click: something may be there only for a moment.
    passed: std::collections::HashSet<String>,
}

/// Puts, or takes away, the mark of Windows in every file of a folder.
fn lock(folder: &std::path::Path, on: bool) {
    for f in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
        if f.is_dir() {
            lock(&f, on);
        } else {
            let mut p = f.metadata().unwrap().permissions();
            p.set_readonly(on);
            std::fs::set_permissions(&f, p).unwrap();
        }
    }
}

impl Screen {
    fn lock(&mut self) {
        lock(&self.dir, true);
        self.app.session.look_again();
    }

    fn new(name: &str) -> Screen {
        openguitest_studio::lang::choose("es");
        // Nobody runs anything in this computer, even if somebody does.
        openguitest_studio::runner::pretend(openguitest_studio::runner::PORT, Default::default());
        let dir = std::env::temp_dir().join(format!("openguitest-studio-ui-{name}-{}", std::process::id()));
        for (file, text) in FILES {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let ctx = egui::Context::default();
        // The settings of the runner are next to it.
        let mut settings = Settings::default();
        settings.runner = Some(dir.clone());
        let app = Studio::new(&ctx, settings, Some(dir.join("S/S.pjs")));
        let mut s = Screen { size: vec2(1600.0, 900.0), ctx, app, dir, texts: vec![], halved: vec![], passed: Default::default(), time: 0.0, fresh: 0, orders: vec![] };
        s.app.open_nodes.extend([Node::Project(0), Node::Tests(0)]);
        // It takes room from the steps: only for its own test.
        s.app.recent.no_palette = true;
        s.frame(vec![]);
        s.frame(vec![]);
        s
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.time), focused: true, events,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| self.app.window(ui));
        output.textures_delta.clear();
        self.orders.extend(output.viewport_output.remove(&egui::ViewportId::ROOT).into_iter().flat_map(|v| v.commands));
        self.texts.clear();
        fn look(shape: &Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Text(t) => out.push((t.galley.text().into(), t.visual_bounding_rect())),
                Shape::Vec(v) => v.iter().for_each(|s| look(s, out)),
                _ => {}
            }
        }
        self.halved.clear();
        for s in &output.shapes {
            let from = self.texts.len();
            look(&s.shape, &mut self.texts);
            let cut = |r: &Rect| r.is_finite() && r.intersects(s.clip_rect) && (r.left() < s.clip_rect.left() - 1.0 || r.right() > s.clip_rect.right() + 1.0);
            self.halved.extend(self.texts[from..].iter().filter(|t| cut(&t.1)).cloned());
        }
        self.passed.extend(self.texts.iter().map(|t| t.0.clone()));
        let good = theme::look().good;
        self.fresh = output.shapes.iter().filter(|s| matches!(&s.shape, Shape::Rect(r) if r.fill == good && r.rect.width() == 4.0)).count();
    }

    /// Where a button was painted in the last frames, since `forget`, or a part of the window.
    fn place(&self, name: &str) -> Option<Rect> {
        self.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", name.to_string()))))
    }

    fn forget(&self) {
        self.ctx.data_mut(|d| d.remove_by_type::<Rect>());
    }

    fn sees(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _)| t.contains(text))
    }

    /// Clicks the last thing painted with that text: what is on top.
    fn click(&mut self, text: &str) {
        let painted = self.texts.iter().rev().find(|(t, _)| t == text).map(|t| t.1);
        // The buttons with only an icon say their name apart.
        let tool = || self.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", text.to_string()))));
        let at = painted.or_else(tool).unwrap_or_else(|| panic!("«{text}» is not among {:?}", self.texts)).center();
        self.click_at(at);
    }

    /// The same, on the first one of several that say the same.
    fn click_first(&mut self, text: &str) {
        let at = self.texts.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("«{text}» is not seen in {:?}", self.texts)).1;
        self.click_at(at.center());
    }

    fn click_at(&mut self, at: Pos2) {
        self.passed.clear();
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        // Far enough in time not to be a double click with the next one.
        self.time += 1.0;
        self.frame(vec![]);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        self.frame(vec![]);
    }

    /// Replaces the contents of the box that shows a value.
    fn write(&mut self, old: &str, new: &str) {
        self.click(old);
        self.key(Key::A, Modifiers::COMMAND);
        self.frame(vec![Event::Text(new.into())]);
        self.frame(vec![]);
    }

    fn file(&self, i: usize) -> String {
        std::fs::read_to_string(self.dir.join(FILES[i].0)).unwrap()
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.app.quiet();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_value_of_a_step_is_changed_and_saved() {
    let mut s = Screen::new("step");
    s.click("First");
    assert!(s.sees("1 paso") && s.sees("Esperar 2 s"));
    s.click("Esperar 2 s");
    assert!(s.sees("Milisegundos"));
    s.write("2000", "750");
    // Saving takes what is still being typed.
    s.click("Guardar");
    assert!(s.sees("Guardado") && s.sees("Esperar 750 ms"));
    assert_eq!(s.file(3), FILES[3].1.replace("2000", "750"));
    assert_eq!(s.file(1), FILES[1].1);
    s.click("Deshacer");
    assert!(s.sees("Esperar 2 s"));
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(s.file(3), FILES[3].1);
}

#[test]
fn keys_go_to_the_boxes_and_run_the_test() {
    let mut s = Screen::new("keys");
    s.key(Key::F5, Modifiers::NONE);
    // What was opened last is the suite itself.
    assert!(s.sees("No se ha ejecutado"));
    s.app.filter = "fir".into();
    s.frame(vec![]);
    s.click("First");
    s.key(Key::F, Modifiers::CTRL);
    s.frame(vec![Event::Text("ESPERÁR".into())]);
    s.frame(vec![]);
    assert!(s.app.search == "ESPERÁR" && s.sees("Esperar 2 s"));
    // Also from a box. Without a runner in the settings it does not begin.
    s.key(Key::F5, Modifiers::NONE);
    assert!(s.sees("No se ha ejecutado"), "{:?}", s.app.message);
}

#[test]
fn tabs_keep_what_is_open() {
    let mut s = Screen::new("tabs");
    let go = |s: &mut Screen, name: &str| {
        s.app.go_to(name, None);
        s.frame(vec![]);
    };
    go(&mut s, "First");
    s.click("Esperar 2 s");
    assert_eq!(s.app.tabs_for_tests(), ["*~First"]);
    // One that has only been looked at gives its place.
    go(&mut s, "Tools.Wait");
    assert_eq!(s.app.tabs_for_tests(), ["*~Tools"]);
    s.app.fix_tab();
    go(&mut s, "Prices");
    assert_eq!(s.app.tabs_for_tests(), ["Tools", "*~Prices"]);
    // Back twice: the first test was in no tab any more, and it comes back on its step.
    s.key(Key::ArrowLeft, Modifiers::CTRL | Modifiers::ALT);
    assert_eq!(s.app.tabs_for_tests(), ["*Tools", "~Prices"]);
    s.click("Atrás");
    assert_eq!(s.app.tabs_for_tests(), ["Tools", "*~First"]);
    assert_eq!(s.app.step, Some(vec![0]));
    assert!(s.sees("Milisegundos"));
    s.click("Adelante");
    s.click("Adelante");
    assert_eq!(s.app.tabs_for_tests(), ["Tools", "*~Prices"]);
    assert!(!s.app.can_travel(false));
    // What is changed stays.
    go(&mut s, "First");
    s.click("Esperar 2 s");
    s.write("2000", "750");
    s.key(Key::S, Modifiers::CTRL);
    s.write("750", "900");
    s.key(Key::Tab, Modifiers::CTRL);
    assert_eq!(s.app.tabs_for_tests(), ["*Tools", "First"]);
    go(&mut s, "Prices");
    assert_eq!(s.app.tabs_for_tests(), ["Tools", "First", "*~Prices"]);
    s.key(Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(s.app.tabs_for_tests(), ["Tools", "*First", "~Prices"]);
    assert_eq!(s.app.step, Some(vec![0]));
    // Undoing shows the one that changes, and closing it does not lose what is not saved.
    s.key(Key::Tab, Modifiers::CTRL);
    s.click("Deshacer");
    assert_eq!(s.app.tabs_for_tests(), ["Tools", "*First", "~Prices"]);
    assert!(s.sees("Esperar 750 ms"));
    s.click("Rehacer");
    s.key(Key::W, Modifiers::CTRL);
    assert_eq!(s.app.tabs_for_tests(), ["Tools", "*~Prices"]);
    assert_eq!(s.app.session.modified().len(), 1);
    go(&mut s, "First");
    assert!(s.sees("Esperar 900 ms"));
    // With the mouse: the cross of the one that is being seen is the last one painted in the bar.
    let tab = s.texts.iter().filter(|(t, r)| t == "Tools" && r.top() < 90.0).map(|t| t.1.center()).next().unwrap();
    s.click_at(tab);
    assert_eq!(s.app.tabs_for_tests()[0], "*Tools");
    for _ in 0..3 {
        s.key(Key::W, Modifiers::CTRL);
    }
    assert!(s.app.tabs_for_tests().is_empty() && s.sees("Elige un test"), "{:?}", s.app.tabs_for_tests());
    s.key(Key::W, Modifiers::CTRL);
    s.key(Key::Tab, Modifiers::CTRL);
    // Everything can be reached again.
    s.click("Atrás");
    assert_eq!(s.app.tabs_for_tests().len(), 1);
}

#[test]
fn the_tab_of_a_test_that_is_removed_goes_away() {
    let mut s = Screen::new("tab removed");
    s.app.go_to("First", None);
    s.app.fix_tab();
    let folder = s.app.session.test_folders(0)[0].clone();
    s.app.rearrange(|a| a.session.create_test(0, "Second", &folder, None, None)).unwrap();
    s.app.go_to("Second", None);
    s.frame(vec![]);
    // It is a file that has not been saved: a change.
    assert_eq!(s.app.tabs_for_tests(), ["First", "*Second"]);
    s.app.travel(true);
    s.frame(vec![]);
    assert_eq!(s.app.tabs_for_tests(), ["First"]);
    s.key(Key::ArrowLeft, Modifiers::CTRL | Modifiers::ALT);
    assert_eq!(s.app.tabs_for_tests(), ["*First"]);
}

#[test]
fn everything_can_be_done_from_the_menus() {
    let mut s = Screen::new("menus");
    // The one at the top: there are buttons with the same name.
    let menu = |s: &mut Screen, name: &str, entry: &str| {
        let at = s.texts.iter().find(|(t, r)| t == name && r.top() < 30.0).unwrap_or_else(|| panic!("{name}")).1.center();
        s.click_at(at);
        s.click(entry);
        s.frame(vec![]);
    };
    s.click("First");
    s.click("Esperar 2 s");
    menu(&mut s, "Editar", "Duplicar el paso");
    assert_eq!(told(&s), ["Esperar 2 s", "Esperar 2 s"]);
    menu(&mut s, "Editar", "Deshacer");
    assert_eq!(told(&s), ["Esperar 2 s"]);
    menu(&mut s, "Editar", "Rehacer");
    s.click("Esperar 2 s");
    menu(&mut s, "Editar", "Borrar el paso");
    assert_eq!(told(&s), ["Esperar 2 s"]);
    // Copying and pasting arrive as events, that the window gives afterwards: here, by hand.
    s.click("Esperar 2 s");
    menu(&mut s, "Editar", "Copiar");
    s.frame(vec![Event::Copy]);
    let text = s.app.copied.clone();
    assert!(text.contains("<Operation"), "{text}");
    menu(&mut s, "Editar", "Pegar");
    s.frame(vec![Event::Paste(text)]);
    s.frame(vec![]);
    assert_eq!(told(&s).len(), 2);
    // In a box, they are for its text, and what is chosen in it is still there.
    s.click("Buscar en los pasos");
    s.frame(vec![Event::Text("esperar".into())]);
    s.key(Key::A, Modifiers::COMMAND);
    menu(&mut s, "Editar", "Cortar");
    s.frame(vec![Event::Cut]);
    assert_eq!((s.app.search.as_str(), told(&s).len()), ("", 2));
    menu(&mut s, "Editar", "Pegar");
    s.frame(vec![Event::Paste("2 s".into())]);
    assert_eq!((s.app.search.as_str(), told(&s).len()), ("2 s", 2));
    s.key(Key::Escape, Modifiers::NONE);
    menu(&mut s, "Editar", "Ir a un test, script, tabla, rutina u objeto…");
    s.frame(vec![Event::Text("f".into())]);
    assert_eq!(s.app.finder.as_ref().unwrap().search, "f");
    s.key(Key::Escape, Modifiers::NONE);
    assert!(s.app.finder.is_none());
    menu(&mut s, "Archivo", "Guardar todo");
    assert!(s.app.session.modified().is_empty());
    menu(&mut s, "Ver", "Ejecución");
    assert!(s.app.low() == Some(low_ui::Low::Run));
    menu(&mut s, "Ver", "Colores");
    s.click("Claros");
    s.frame(vec![]);
    assert!(s.app.is_light() && s.ctx.theme() == egui::Theme::Light);
    menu(&mut s, "Ejecutar", "Solo First");
    assert!(s.sees("No se ha ejecutado"));
    menu(&mut s, "Ayuda", "Atajos de teclado");
    assert!(s.sees("Mayús+F5") && s.sees("Meter en el de arriba"));
    s.click("Cerrar");
    s.key(Key::F1, Modifiers::NONE);
    s.frame(vec![]);
    s.key(Key::Escape, Modifiers::NONE);
    s.frame(vec![]);
    menu(&mut s, "Ayuda", "Licencia");
    s.frame(vec![]);
    assert!(s.texts.iter().any(|(t, _)| t.contains("GNU GENERAL PUBLIC LICENSE") && t.contains("END OF TERMS AND CONDITIONS")));
    s.click("Cerrar");
    s.frame(vec![]);
    menu(&mut s, "Ayuda", "Acerca de OpenGUITest Studio");
    assert!(s.sees(&format!("Versión {}", env!("OPENGUITEST_VERSION"))) && s.sees("github.com/juliocliment/OpenGUITest"));
    // The license can be read from there.
    s.click("GNU GPL, versión 3");
    s.frame(vec![]);
    assert!(s.sees("END OF TERMS AND CONDITIONS"));
    s.click("Cerrar");
    // What is new has its own window.
    menu(&mut s, "Ayuda", "Novedades");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Novedades") && s.sees("0.1.0 - 2026-12-27") && !s.sees("Comparación con TestComplete"), "{:?}", s.texts);
    s.key(Key::Escape, Modifiers::NONE);
    s.frame(vec![]);
    // Closing the suite asks when there is something to save.
    s.app.step = Some(vec![0]);
    s.key(Key::Delete, Modifiers::NONE);
    menu(&mut s, "Archivo", "Cerrar la suite");
    s.frame(vec![]);
    assert!(s.sees("Hay cambios sin guardar"));
    s.click("Descartar los cambios");
    assert!(s.app.session.suite.is_none() && s.sees("Abrir una suite o un proyecto…") && !s.sees("First"), "{:?}", s.texts);
    menu(&mut s, "Archivo", "Recientes");
}

#[test]
fn the_tree_and_the_plans_are_like_those_of_testcomplete() {
    let mut s = Screen::new("plan");
    // A test in a folder, that nobody runs, and the applications of the project.
    std::fs::write(s.dir.join("P/K/Helper.tcKDTest"), FILES[3].1).unwrap();
    std::fs::write(s.dir.join("P/K/K.tcKDT"), FILES[2].1.replace("\t</children>", "\t\t<folder name=\"Shared\">\n\t\t\t<child name=\"Helper\" key=\"{h}\" path=\"Helper.tcKDTest\" />\n\t\t</folder>\n\t</children>")).unwrap();
    std::fs::write(s.dir.join("P/P.mds"), FILES[1].1.replacen("\t</children>", "\t\t<child name=\"TestedApps\" key=\"{7}\" path=\"Apps.tcTAs\" />\n\t</children>", 1)).unwrap();
    std::fs::write(s.dir.join("P/Apps.tcTAs"), r#"<Root><children><child key="{a}"><config nodeName="MyApp"><runModeParams activeRunMode="Simple">
<param name="RunAs" userName="someone" password="secret" /><param name="Simple" fileName="My.exe" filePath="C:\Bin\" parameters="/fast" workFolder="" /></runModeParams></config></child></children></Root>"#).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.frame(vec![]);
    // The suite: its projects, and whether they run.
    assert!(s.sees("1 proyecto · 1 se ejecuta") && s.sees("1 test") && !s.sees("KeywordTests"));
    let row = s.texts.iter().filter(|(x, r)| x == "P" && r.left() > 400.0).last().unwrap().1;
    s.click_at(row.center());
    // The project: what it runs, and not the test that only helps.
    assert!(s.app.chosen == Some(Chosen::Project(0)) && s.sees("1 de 1 se ejecuta") && s.sees("who = A & B") && !s.sees("Helper"));
    // Its box disables it.
    let first = s.texts.iter().filter(|(x, r)| x == "First" && r.left() > 400.0).last().unwrap().1;
    let head = s.texts.iter().find(|(x, _)| x == "Se ejecuta").unwrap().1;
    let boxes = egui::pos2(head.center().x, first.center().y);
    s.click_at(boxes);
    assert_eq!(listed(&s, 0), ["Group", "  #First"]);
    assert!(s.sees("0 de 1 se ejecutan"));
    s.key(Key::Z, Modifiers::CTRL);
    // Twice on it opens it.
    s.click_at(first.center());
    assert!(s.app.chosen == Some(Chosen::Item(0, vec![0, 0])) && s.sees("A & B"));
    let press = |p, pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    for _ in 0..2 {
        s.frame(vec![press(first.center(), true)]);
        s.frame(vec![press(first.center(), false)]);
    }
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.chosen == Some(Chosen::Keyword(0, 0)) && s.sees("Esperar 2 s"), "{:?}", s.texts);
    // The tree has opened for it, with the folders and the parts of TestComplete.
    for t in ["KeywordTests   2", "Shared   1", "Map", "Script   2", "Stores", "TestedApps   1"] {
        assert!(s.sees(t), "{t}: {:?}", s.texts);
    }
    s.click("Shared   1");
    s.click("Helper");
    known(&mut s);
    assert!(s.sees("sin usar") && s.sees("Nadie lo usa en P"));
    // Nobody runs it, but it can be run by itself; the button still has the last one of the plan.
    let shown = Chosen::Keyword(0, s.app.session.suite.as_ref().unwrap().projects[0].keywords.iter().position(|k| k.name == "Helper").unwrap());
    s.app.run_this(&shown);
    s.frame(vec![]);
    assert!(!s.sees("no está en el plan"));
    assert_eq!(s.app.target(), Some(Chosen::Keyword(0, 0)));
    s.click("TestedApps   1");
    assert!(s.sees("C:\\Bin\\My.exe") && s.sees("/fast") && !s.sees("secret") && !s.sees("someone"), "{:?}", s.texts);
    // Looking for the name of an entry also finds its test.
    s.app.filter = "help".into();
    s.frame(vec![]);
    assert!(s.sees("Shared   1") && !s.sees("Script   2"));
}

#[test]
fn programs_are_edited_and_run_by_a_step() {
    let mut s = Screen::new("apps");
    const APPS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root>\r\n\t<children>\r\n\t\t<child key=\"{a}\">\r\n\t\t\t<config nodeName=\"MyApp\" count=\"1\">\r\n\t\t\t\t<runModeParams activeRunMode=\"Simple\">\r\n\t\t\t\t\t<param name=\"Debug\" parameters=\"/fast\" workFolder=\"\" />\r\n\t\t\t\t\t<param name=\"Simple\" fileName=\"My.exe\" filePath=\"C:\\Bin\\\" parameters=\"/fast\" workFolder=\"\" />\r\n\t\t\t\t</runModeParams>\r\n\t\t\t</config>\r\n\t\t</child>\r\n\t</children>\r\n</Root>\r\n";
    let file = s.dir.join("P/Apps.tcTAs");
    std::fs::write(&file, APPS).unwrap();
    std::fs::write(s.dir.join("P/P.mds"), FILES[1].1.replacen("\t</children>", "\t\t<child name=\"TestedApps\" key=\"{7}\" path=\"Apps.tcTAs\" />\n\t</children>", 1)).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.go_to("First", None);
    s.frame(vec![]);
    s.app.step = Some(vec![0]);
    // A step that opens it, with what TestComplete says of it.
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("run-app"));
    s.frame(vec![]);
    assert!(s.sees("Run TestedApp") && s.sees("Veces"), "{:?}", s.app.message);
    s.click("Ver el programa");
    wait_for(&mut s, "No está en este equipo: C:\\Bin\\My.exe");
    assert!(s.sees("Parámetros") && s.sees("Carpeta de trabajo") && !s.sees("Veces"));
    s.write("/fast", "/slow");
    s.key(Key::Enter, Modifiers::NONE);
    // The path is one, and it is kept in two places.
    let path = Place::AppPath(file.clone(), 0);
    for (typed, folder, program) in [(r"%Root%\a b\Other.bat", r"%Root%\a b\", "Other.bat"), (r#" "D:/x/y.exe" "#, "D:/x/", "y.exe"), ("cmd.exe", "", "cmd.exe")] {
        s.app.session.set(&path, typed).unwrap();
        assert_eq!(s.app.session.text_for_tests(&file).unwrap(), APPS.replace("/fast", "/slow").replace("My.exe", program).replace("filePath=\"C:\\Bin\\\"", &format!("filePath=\"{folder}\"")));
        s.key(Key::Z, Modifiers::CTRL);
    }
    for bad in ["", "  ", r"C:\Bin\"] {
        assert!(s.app.session.set(&path, bad).unwrap_err().contains("falta el programa"), "{bad}");
    }
    // The copy is below, and is the one that is seen.
    s.click("Duplicar el programa");
    s.frame(vec![]);
    let titles = |s: &Screen, t: &str| s.texts.iter().filter(|(x, _)| x == t).count();
    assert!(titles(&s, "MyApp_2") > titles(&s, "MyApp"), "{:?}", s.texts);
    s.click("MyApp");
    s.frame(vec![]);
    assert!(titles(&s, "MyApp") > titles(&s, "MyApp_2"), "{:?}", s.texts);
    let names = |s: &Screen| s.app.session.programs(&file).unwrap().iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&s), ["MyApp", "MyApp_2"]);
    s.app.session.add_program(&file, Path::new(r"C:\Tools\7 zip-x.bat")).unwrap();
    assert_eq!(names(&s)[2], "App_7_zip_x");
    // Two cannot have the same name, nor one that a script cannot write.
    let name = Place::App(file.clone(), 1, 0);
    assert!(s.app.session.set(&name, "myapp").unwrap_err().contains("ya hay un programa"));
    assert!(s.app.session.set(&name, "con espacios").is_err());
    assert!(s.app.session.set(&Place::App(file.clone(), 1, 5), "0").is_err());
    s.app.session.remove_program(&file, 2).unwrap();
    s.app.session.remove_program(&file, 1).unwrap();
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), APPS.replace("/fast", "/slow"));
    s.frame(vec![]);
    // Who uses it is there, without asking for it. One that nobody uses says so in the list.
    assert!(s.sees("Quién lo usa") && s.sees("First   1 paso") && !s.sees("Sin usar"), "{:?}", s.texts);
    s.app.session.add_program(&file, Path::new(r"C:\Tools\Lonely.exe")).unwrap();
    s.frame(vec![]);
    assert!(s.sees("Sin usar"), "{:?}", s.texts);
    // It is taken out after asking, and saying who will be without it.
    s.click("Quitar…");
    s.frame(vec![]);
    assert!(s.sees("Quitar MyApp") && s.sees("El programa no se toca") && !s.sees("Eliminar también"), "{:?}", s.texts);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.sees("Se usa en este sitio:") && s.sees("First") && names(&s).len() == 2, "{:?}", s.texts);
    s.click("Cancelar");
    assert_eq!(names(&s).len(), 2);
    s.click("Lonely");
    s.frame(vec![]);
    assert!(s.sees("Nadie en este proyecto"), "{:?}", s.texts);
    // A script may name it in any of these ways.
    let tools = s.dir.join("P/Script/Tools.sd");
    s.app.session.open_script(&tools).unwrap();
    let before = s.app.session.script_text(&tools).unwrap();
    for (line, uses) in [("TestedApps.Lonely.Run", true), ("TestedApps.Items['lonely'].Run", true), ("OpenApp(\"Lonely\")", true), ("TestedApps.Lonely2.Run", false), ("Lonely := 'Lonely 2'", false)] {
        s.app.session.set_script(&tools, &format!("{before}\nprocedure Opens;\nbegin\n  {line};\nend;\n")).unwrap();
        s.frame(vec![]);
        assert_eq!((s.sees("Sin usar"), s.sees("Nadie en este proyecto")), (!uses, !uses), "{line}");
    }
    s.app.session.set_script(&tools, &before).unwrap();
    s.click("Quitar…");
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    assert_eq!(names(&s), ["MyApp"], "{:?}", s.app.message);
    s.app.session.save_all().unwrap();
    // Another name: the step has to be told.
    s.app.session.set(&Place::App(file.clone(), 0, 0), "Other").unwrap();
    let test = s.dir.join(FILES[3].0);
    s.app.go_to("First", None);
    assert_eq!(s.app.problem(&test, &[1]).unwrap().1, "El proyecto no tiene el programa MyApp");
    s.app.session.set(&Place::Step(test.clone(), vec![1], 0), "Other").unwrap();
    assert!(s.app.problem(&test, &[1]).is_none());
    s.app.session.save_all().unwrap();
    assert!(s.file(3).contains(r#"Description="Runs the &quot;Other&quot; tested application." TestedApp="Other""#), "{}", s.file(3));
}

#[test]
fn a_program_that_is_open_says_its_process() {
    let mut s = Screen::new("openedapp");
    std::fs::write(s.dir.join("P/P.mds"), FILES[1].1.replacen("\t</children>", "\t\t<child name=\"TestedApps\" key=\"{7}\" path=\"Apps.tcTAs\" />\n\t</children>", 1)).unwrap();
    // This same one, that is surely open, and one that nobody has.
    let own = std::env::current_exe().unwrap();
    let one = |key: &str, name: &str, file: &str, folder: &str| format!(r#"<child key="{{{key}}}"><config nodeName="{name}"><runModeParams activeRunMode="Simple"><param name="Simple" fileName="{file}" filePath="{folder}\" parameters="" workFolder="" /></runModeParams></config></child>"#);
    let folder = own.parent().unwrap().display().to_string();
    let all = [one("a", "Mine", &own.file_name().unwrap().to_string_lossy(), &folder), one("b", "Nobody", "nobody has this.exe", &folder), one("c", "Batch", "x.bat", &folder)].concat();
    std::fs::write(s.dir.join("P/Apps.tcTAs"), format!("<Root><children>{all}</children></Root>")).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.go_to("@P/TestedApps", None);
    wait_for(&mut s, &format!("{} · 64 bits", own.file_name().unwrap().to_string_lossy()));
    assert!(s.texts.iter().any(|t| t.0 == std::process::id().to_string()) && s.sees("Memoria") && s.sees("Abierto desde") && s.sees("Traer al frente"), "{:?}", s.texts);
    // How much it works is known the second time.
    wait_for(&mut s, " %");
    s.click("Nobody");
    wait_for(&mut s, "No está abierto");
    assert!(!s.sees("Memoria"));
    s.click("Batch");
    wait_for(&mut s, "cuando es un .exe");
}

#[test]
fn a_process_is_stopped_after_asking() {
    let mut s = Screen::new("stopapp");
    // Two of a program with a name of its own, that nobody has opened.
    let exe = s.dir.join("pinging for tests.exe");
    let (one, two) = (4_100_000_001, 4_100_000_003);
    [one, two].iter().for_each(|id| openguitest_studio::processes::pretend(*id, &exe, "\"pinging for tests.exe\" -n 90 127.0.0.1"));
    let left = || openguitest_studio::processes::pretended("pinging for tests.exe").iter().map(|p| p.id).collect::<Vec<_>>();
    std::fs::write(s.dir.join("P/P.mds"), FILES[1].1.replacen("\t</children>", "\t\t<child name=\"TestedApps\" key=\"{7}\" path=\"Apps.tcTAs\" />\n\t</children>", 1)).unwrap();
    std::fs::write(s.dir.join("P/Apps.tcTAs"), format!(r#"<Root><children><child key="{{a}}"><config nodeName="MyApp"><runModeParams activeRunMode="Simple">
<param name="Simple" fileName="pinging for tests.exe" filePath="{}\" parameters="" workFolder="" /></runModeParams></config></child></children></Root>"#, s.dir.display())).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    let asked = played(&mut s, |_| (0, "abierto otra vez\n".into(), String::new()));
    s.app.go_to("@P/TestedApps", None);
    wait_for(&mut s, " · 2 procesos");
    // Without a window, how it was opened tells one from the other.
    assert!(s.sees("-n 90 127.0.0.1"), "{:?}", s.texts);
    s.click(&two.to_string());
    s.frame(vec![]);
    s.click("Detener…");
    s.frame(vec![]);
    assert!(s.sees(&format!("El proceso {} se termina ahora mismo", two)), "{:?}", s.texts);
    s.click("Cancelar");
    s.frame(vec![]);
    assert_eq!(left(), [one, two]);
    s.click("Detener…");
    s.frame(vec![]);
    s.click("Detener");
    wait_for(&mut s, &format!("({}) detenido", two));
    assert_eq!(left(), [one]);
    for _ in patience() {
        s.frame(vec![]);
        if !s.sees("procesos") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // And the other one, to open it again.
    s.click("Reiniciar…");
    s.frame(vec![]);
    s.click("Reiniciar");
    wait_for(&mut s, "abierto otra vez");
    assert!(left().is_empty() && asked.lock().unwrap().last().unwrap().ends_with("|MyApp"));
    wait_for(&mut s, "No está abierto");
}

#[test]
fn a_program_is_opened_by_the_runner() {
    let mut s = Screen::new("openapp");
    // A file that is there: the button is only for those. Nothing opens it: the runner is another one.
    let bat = s.dir.join("My.bat");
    std::fs::write(&bat, "exit").unwrap();
    std::fs::write(s.dir.join("P/P.mds"), FILES[1].1.replacen("\t</children>", "\t\t<child name=\"TestedApps\" key=\"{7}\" path=\"Apps.tcTAs\" />\n\t</children>", 1)).unwrap();
    std::fs::write(s.dir.join("P/Apps.tcTAs"), format!(r#"<Root><children><child key="{{a}}"><config nodeName="MyApp"><runModeParams activeRunMode="Simple">
<param name="Simple" fileName="My.bat" filePath="{}\" parameters="" workFolder="" /></runModeParams></config></child></children></Root>"#, s.dir.display())).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    let said = std::sync::Arc::new(std::sync::Mutex::new((0, String::new(), String::new())));
    let now = said.clone();
    let asked = played(&mut s, move |_| now.lock().unwrap().clone());
    let answers = |code: i32, output: &str, errors: &str| *said.lock().unwrap() = (code, output.into(), errors.into());
    s.app.go_to("@P/TestedApps", None);
    wait_for(&mut s, "Está en este equipo");
    let button = |s: &mut Screen| {
        // The other one is at the top, for the tests.
        let at = s.texts.iter().filter(|(t, r)| t == "Ejecutar" && r.top() > 150.0).last().unwrap().1.center();
        s.click_at(at);
    };
    answers(0, "configuración\nMy.bat abierto (proceso 7)\n", "");
    button(&mut s);
    wait_for(&mut s, "My.bat abierto (proceso 7)");
    assert_eq!(*asked.lock().unwrap().last().unwrap(), format!("open|{}|MyApp", s.app.session.suite.as_ref().unwrap().projects[0].path.display()));
    answers(2, "", "bloqueado: a.ini apunta a otro equipo\n");
    button(&mut s);
    wait_for(&mut s, "No se ha abierto: bloqueado: a.ini apunta a otro equipo");
    // What is on the disk is what opens.
    s.app.session.set(&Place::App(s.dir.join("P/Apps.tcTAs"), 0, 0), "Other").unwrap();
    s.frame(vec![]);
    button(&mut s);
    s.frame(vec![]);
    assert!(s.sees("Guarda antes los cambios: se abre lo que hay en el disco"), "{:?}", s.app.message);
}

#[test]
fn it_is_clear_that_nothing_can_be_changed() {
    let mut s = Screen::new("closed");
    assert!(!s.sees("Solo lectura: puedes verlo todo"));
    s.lock();
    s.frame(vec![]);
    assert!(s.sees("Solo lectura: puedes verlo todo") && !s.texts.iter().any(|(t, _)| t == "Añadir"));
    s.app.go_to("First", None);
    s.frame(vec![]);
    assert!(!s.sees("Añadir paso"));
    // Without the mark of Windows, as any other.
    lock(&s.dir, false);
    s.app.session.look_again();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(!s.sees("Solo lectura: puedes verlo todo") && s.sees("Añadir paso") && s.sees("Esperar 2 s"));
}

#[test]
fn everything_is_searched_and_leads_to_its_place() {
    let mut s = Screen::new("search");
    let said = |s: &mut Screen, text: &str| s.app.search_for_tests(text).groups.iter().map(|g| format!("{}: {}", g.name, g.hits.iter().map(|h| h.text.clone()).collect::<Vec<_>>().join(" | "))).collect::<Vec<_>>();
    // From the menu or with the keys, the box is ready.
    s.key(Key::F, Modifiers::CTRL | Modifiers::SHIFT);
    s.frame(vec![]);
    assert!(s.sees("Buscar en toda la suite"));
    s.frame(vec![Event::Text("wait".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees(" en ") && s.sees("Tools   script · P"), "{:?}", s.texts);
    // F4 goes one by one, and comes round.
    s.key(Key::F4, Modifiers::NONE);
    assert!(s.app.script.is_some() || s.app.table.is_some() || s.app.test.is_some());
    s.key(Key::F4, Modifiers::SHIFT);
    // A step, by its value and by the one that it shows.
    assert_eq!(said(&mut s, "2000"), ["First: Milisegundos: 2000"]);
    s.app.next_hit(1);
    s.frame(vec![]);
    assert!(s.app.step == Some(vec![0]) && s.app.chosen == Some(Chosen::Keyword(0, 0)));
    // What runs, with its values.
    assert_eq!(said(&mut s, "a & b"), ["P: First: who = A & B"]);
    s.app.next_hit(1);
    assert!(s.app.chosen == Some(Chosen::Item(0, vec![0, 0])));
    // A cell of a table.
    let cell = s.app.session.suite.as_ref().unwrap().projects[0].tables[0].path.clone();
    s.app.session.open_table(&cell).unwrap();
    let text = s.app.session.table(&cell).unwrap().rows[1][1].text.clone();
    assert!(!text.is_empty() && !said(&mut s, &text).is_empty());
    // What is not saved is found too, and a change of the suite does not lead to another place.
    s.app.close_low();
    s.app.go_to("First", Some(1));
    s.frame(vec![]);
    s.write("2000", "98765");
    assert_eq!(said(&mut s, "98765").len(), 1);
    assert!(said(&mut s, "2000").is_empty());
    s.frame(vec![]);
    assert!(s.sees("«2000» no está en la suite"));
    s.click("Cerrar la búsqueda");
    assert!(!s.sees("Palabra completa"));
}

#[test]
fn a_test_runs_from_its_menu() {
    let mut s = Screen::new("run menu");
    let secondary = |s: &mut Screen, at: Pos2| {
        s.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            s.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
        }
        s.frame(vec![]);
    };
    // On the tree, without opening it. There is no runner in the settings: it says so.
    let at = s.texts.iter().find(|(t, r)| t == "First" && r.left() < 290.0).unwrap().1.center();
    secondary(&mut s, at);
    assert!(s.sees("Test nuevo con los mismos pasos…"));
    s.click("Ejecutar este test");
    s.frame(vec![]);
    assert!(s.sees("No se ha ejecutado") && s.app.chosen == Some(Chosen::Suite), "{:?}", s.app.message);
    let at = s.texts.iter().find(|(t, r)| t == "P" && r.left() < 290.0).unwrap().1.center();
    secondary(&mut s, at);
    assert!(s.sees("Ejecutar este proyecto"));
    s.key(Key::Escape, Modifiers::NONE);
    // What is read only can be run, but not changed.
    s.lock();
    let at = s.texts.iter().find(|(t, r)| t == "First" && r.left() < 290.0).unwrap().1.center();
    secondary(&mut s, at);
    assert!(s.sees("Ejecutar este test") && s.sees("no se puede cambiar") && !s.sees("Quitar del proyecto"), "{:?}", s.texts);
    s.key(Key::Escape, Modifiers::NONE);
    s.app.message = None;
    s.app.go_to("First", None);
    s.frame(vec![]);
    s.click("Ejecutar lo último abierto");
    s.frame(vec![]);
    assert!(s.sees("No se ha ejecutado"));
}

#[test]
fn names_are_offered_while_a_script_is_typed() {
    let mut s = Screen::new("offers");
    s.app.go_to("Tools.Broken", None);
    s.frame(vec![]);
    s.frame(vec![]);
    let place = s.app.script.as_ref().unwrap().text.find("lost").unwrap();
    s.app.script.as_mut().unwrap().go_for_tests(place);
    s.frame(vec![]);
    s.frame(vec![]);
    let type_in = |s: &mut Screen, t: &str| t.chars().for_each(|c| s.frame(vec![Event::Text(c.into())]));
    let offered = |s: &Screen| s.app.script.as_ref().unwrap().offered.as_ref().map(|o| (o.all.list.iter().map(|o| o.name.clone()).collect::<Vec<_>>(), o.at));
    type_in(&mut s, "Aliases.");
    assert_eq!(offered(&s), Some((vec!["APP".into()], 0)));
    s.key(Key::Tab, Modifiers::NONE);
    type_in(&mut s, ".Form");
    assert_eq!(offered(&s).unwrap().0, ["FormA", "FormB"]);
    s.frame(vec![]);
    assert!(s.sees("FormB"));
    // The arrows are for the list, and not for the text.
    s.key(Key::ArrowDown, Modifiers::NONE);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    let text = |s: &Screen| s.app.script.as_ref().unwrap().text.clone();
    assert!(text(&s).contains("Log.Message(Aliases.APP.FormBlost);") && offered(&s).is_none(), "{}", text(&s));
    type_in(&mut s, ".Cli");
    assert!(offered(&s).is_some());
    s.key(Key::Escape, Modifiers::NONE);
    assert!(offered(&s).is_none());
    // Asked for, and chosen with the mouse.
    s.key(Key::Space, Modifiers::CTRL);
    s.frame(vec![]);
    s.click("ClickItemXY");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(text(&s).contains("FormB.ClickItemXYlost);") && offered(&s).is_none(), "{}", text(&s));
    // The box goes on, and a line break is one again.
    type_in(&mut s, "x");
    s.key(Key::Enter, Modifiers::NONE);
    assert!(text(&s).contains("FormB.ClickItemXYx\n"), "{}", text(&s));
}

#[test]
fn names_are_offered_in_the_code_of_a_step() {
    let mut s = Screen::new("code-offers");
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("code"));
    s.frame(vec![]);
    let test = s.app.test.clone().unwrap().0;
    let path = s.app.step.clone().unwrap();
    let place = Place::Step(test.clone(), path.clone(), 0);
    s.app.session.set(&place, "Log").unwrap();
    s.frame(vec![]);
    // Its box, and not the step in the list.
    let at = s.texts.iter().find(|(t, _)| t == "Log").unwrap().1.right_center();
    s.click_at(at + vec2(3.0, 0.0));
    s.key(Key::End, Modifiers::NONE);
    let type_in = |s: &mut Screen, t: &str| t.chars().for_each(|c| s.frame(vec![Event::Text(c.into())]));
    let typed = |s: &Screen| s.app.typing.as_ref().map(|t| t.text.clone()).unwrap_or_default();
    type_in(&mut s, ".Mess");
    assert!(s.app.completing.offered.is_some(), "{:?}", typed(&s));
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(typed(&s), "Log.Message");
    type_in(&mut s, "(Aliases.APP.Fo");
    s.frame(vec![]);
    s.click("FormB");
    s.frame(vec![]);
    assert_eq!(typed(&s), "Log.Message(Aliases.APP.FormB");
    // Esc closes the list, and not what is being typed.
    type_in(&mut s, ".Cl");
    s.key(Key::Escape, Modifiers::NONE);
    assert!(s.app.completing.offered.is_none() && typed(&s).ends_with(".Cl"), "{}", typed(&s));
    type_in(&mut s, "ick)");
    s.click("Esperar 2 s");
    assert_eq!(s.app.session.field(&place).unwrap().value, "Log.Message(Aliases.APP.FormB.Click)");
}

#[test]
fn a_script_does_not_jump_while_it_is_typed() {
    let mut s = Screen::new("steady");
    s.app.go_to("Tools.Wait", None);
    s.frame(vec![]);
    s.frame(vec![]);
    // The text is painted whole: its height says the one of its lines.
    let height = |s: &Screen| s.texts.iter().filter(|(t, _)| t.matches('\n').count() > 3).map(|(t, r)| (t.matches('\n').count(), r.height(), r.top())).next().unwrap();
    let before = height(&s);
    s.frame(vec![Event::Text("x".into())]);
    // In the very frame of the key.
    assert_eq!(height(&s), before);
    s.frame(vec![Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    let after = height(&s);
    assert!(after.0 == before.0 + 1 && (after.1 - before.1 - 19.0).abs() < 1.0 && after.2 == before.2, "{before:?} {after:?}");
    s.frame(vec![]);
    assert_eq!(height(&s), after);
    // With the other button, what was chosen is still there, and the menu acts on it.
    s.key(Key::A, Modifiers::COMMAND);
    let at = s.texts.iter().find(|(t, _)| t.matches('\n').count() > 3).unwrap().1.left_top() + vec2(60.0, 30.0);
    let secondary = |s: &mut Screen, entry: &str| {
        s.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            s.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
        }
        s.frame(vec![]);
        s.click(entry);
        s.frame(vec![]);
    };
    secondary(&mut s, "Cortar");
    s.frame(vec![Event::Cut]);
    assert_eq!(s.app.script.as_ref().unwrap().text, "");
    secondary(&mut s, "Pegar");
    s.frame(vec![Event::Paste("procedure A;\nbegin\nend;".into())]);
    s.frame(vec![]);
    assert_eq!(s.app.script.as_ref().unwrap().text, "procedure A;\nbegin\nend;");
    secondary(&mut s, "Seleccionar todo");
    s.frame(vec![Event::Text("z".into())]);
    s.frame(vec![]);
    assert_eq!(s.app.script.as_ref().unwrap().text, "z");
    secondary(&mut s, "Deshacer");
    assert_ne!(s.app.script.as_ref().unwrap().text, "z");
    // One that cannot be changed can be copied, but not typed in.
    s.lock();
    let text = s.app.script.as_ref().unwrap().text.clone();
    s.click_at(at);
    s.frame(vec![Event::Text("nothing".into())]);
    s.frame(vec![]);
    assert_eq!(s.app.script.as_ref().unwrap().text, text);
}

#[test]
fn parameters_are_changed_in_their_tab() {
    let mut s = Screen::new("sides");
    s.click("First");
    s.click("Parámetros (1)");
    s.frame(vec![]);
    for t in ["Nombre", "Tipo", "Opcional", "Valor de serie", "Descripción", "Se usa en"] {
        assert!(s.sees(t), "{t}: {:?}", s.texts);
    }
    // The steps, and the values of one, are not in the way.
    assert!(!s.sees("Añadir paso") && !s.sees("Operación"));
    // The new name reaches the plan of the project.
    s.write("who", "quien");
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("Nombre cambiado también en 1 archivo más"), "{:?}", s.app.message);
    // One that is not valid stays in its box, with the reason.
    s.write("quien", "dos palabras");
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("dos palabras") && s.sees("solo puede tener letras"));
    s.key(Key::Escape, Modifiers::NONE);
    assert!(s.sees("quien") && !s.sees("dos palabras"));
    s.click("Añadir parámetro");
    s.frame(vec![]);
    s.key(Key::Escape, Modifiers::NONE);
    s.click("Subir");
    let test = s.dir.join(FILES[3].0);
    let names = |s: &Screen| s.app.session.declared(&test, false).unwrap().iter().map(|d| format!("{} {}", d.field.name, d.kind)).collect::<Vec<_>>();
    assert_eq!((names(&s), s.app.declared_row), (vec!["Param1 texto".into(), "quien texto".into()], 0));
    s.app.session.retype_declared(&test, false, 1, Type::Int).unwrap();
    s.app.session.set(&Place::Optional(test.clone(), 1), "False").unwrap();
    s.app.session.set(&Place::DeclaredNote(test.clone(), false, 1), "Cuántos son").unwrap();
    s.app.session.save_all().unwrap();
    assert!(s.file(1).contains(r#"<param0 name="Param1" type="1" localVarName="" value="" />"#) && s.file(1).contains(r#"<param1 name="quien" type="0" localVarName="" value="0" />"#), "{}", s.file(1));
    let text = s.file(3);
    assert!(text.contains(r#"<Parameter0 Name="Param1""#) && text.contains(r#"<Parameter1 Name="quien""#) && text.contains(r#"IsOptional="False""#) && text.contains(r#"Description="Cuántos son""#), "{text}");
    // Another test begins with its steps; this one is as it was left.
    s.app.go_to("@", None);
    s.app.go_to("First", None);
    s.frame(vec![]);
    s.key(Key::ArrowLeft, Modifiers::CTRL | Modifiers::ALT);
    s.key(Key::ArrowRight, Modifiers::CTRL | Modifiers::ALT);
    // Going to a step shows the steps.
    s.click("Parámetros (2)");
    s.app.go_to("First", Some(1));
    s.frame(vec![]);
    assert!(s.app.side == declared_ui::Side::Steps && s.sees("Milisegundos"));
}

#[test]
fn integers_and_decimals_are_told_apart() {
    use openguitest_studio::keyword::Source;
    let mut s = Screen::new("numbers");
    s.click("First");
    s.click("Esperar 2 s");
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("check-property"));
    let test = s.dir.join(FILES[3].0);
    let i = s.app.session.test(&test).unwrap().steps[1].fields.iter().position(|f| f.name == "Value").unwrap();
    let place = Place::Step(test.clone(), vec![1], i);
    let hint = "los decimales de la pantalla no cuentan";
    s.app.session.assign(&place, Source::Int, "33").unwrap();
    s.frame(vec![]);
    assert!(s.sees("wText = 33") && !s.sees("33.0") && s.sees(hint), "{:?}", s.texts);
    s.app.session.set(&place, "34").unwrap();
    s.app.session.save_all().unwrap();
    assert!(s.file(3).contains(r#"VarType="3" ValueType="1" ValueValue="34""#));
    s.app.session.assign(&place, Source::Float, "33").unwrap();
    s.frame(vec![]);
    assert!(s.sees("wText = 33.0") && !s.sees(hint));
    // Another number is of the same kind.
    s.app.session.set(&place, "35").unwrap();
    s.app.session.save_all().unwrap();
    assert!(s.file(3).contains(r#"VarType="5" ValueType="3" ValueValue="35""#));
}

#[test]
fn steps_are_seen_in_columns_or_in_sentences() {
    let mut s = Screen::new("columns");
    s.click("First");
    s.click("Esperar 2 s");
    let ctx = s.ctx.clone();
    let test = s.dir.join(FILES[3].0);
    s.app.session.add_variable(&test, "contador", Type::Int).unwrap();
    for id in ["if", "click", "check-property", "for"] {
        s.app.run(&ctx, steps_ui::Action::Add(id));
        assert!(s.app.message.is_none(), "{id}: {:?}", s.app.message);
        s.app.step = Some(vec![0]);
    }
    s.frame(vec![]);
    // The instructions, as in TestComplete.
    for t in ["Objeto", "Operación", "Valor", "Descripción", "Delay", "2 s", "If", "LastResult = True", "Click", "Property Checkpoint", "For", "1 to 10"] {
        assert!(s.texts.iter().any(|(x, _)| x == t), "{t}: {:?}", s.texts);
    }
    // A column is made wider with the mouse.
    let edge = |s: &Screen| s.texts.iter().find(|(t, _)| t == "Operación").unwrap().1;
    let from = edge(&s);
    let at = egui::pos2(from.left() - 7.0, from.center().y);
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    s.frame(vec![Event::PointerMoved(at)]);
    s.frame(vec![button(at, true)]);
    for i in 1..=5 {
        s.frame(vec![Event::PointerMoved(at - vec2(i as f32 * 10.0, 0.0))]);
    }
    s.frame(vec![button(at - vec2(50.0, 0.0), false)]);
    s.frame(vec![]);
    let moved = from.left() - edge(&s).left();
    assert!((40.0..60.0).contains(&moved) && s.app.recent.columns.len() == 3, "{moved}");
    s.click("Ver los pasos en frases");
    assert!(s.app.recent.phrases && !s.sees("Operación") && s.sees("If LastResult = True"));
    s.click("Ver los pasos en columnas");
    assert!(s.sees("Operación"));
}

#[test]
fn it_goes_on_where_it_was() {
    use openguitest_studio::settings::Recent;
    let mut s = Screen::new("recent");
    let state = s.dir.join("estado");
    s.app.remember_from(Recent::load(state.clone(), vec![], true));
    s.app.go_to("Tools.", None);
    s.app.fix_tab();
    s.click("First");
    // Closing the window saves it.
    s.app = Studio::new(&s.ctx, Settings::default(), None);
    s.frame(vec![]);
    assert!(s.sees("Abrir una suite o un proyecto…") && !s.sees("First") && !s.sees("Recientes"));
    s.app.remember_from(Recent::load(state.clone(), vec![], true));
    s.app.recent.no_palette = true;
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Esperar 2 s"), "{:?}", s.texts);
    assert_eq!(s.app.tabs_for_tests(), ["Tools", "*~First"]);
    // From the beginning, with a suite of the list.
    s.app = Studio::new(&s.ctx, Settings::default(), None);
    s.app.recent = Recent::load(state, vec![], false);
    s.frame(vec![]);
    let at = s.texts.iter().find(|(t, _)| t.starts_with("S   ")).expect("the last suite is offered").1.center();
    s.click_at(at);
    assert!(s.sees("KeywordTests") || s.sees("1 proyecto · 1 se ejecuta"), "{:?}", s.texts);
}

/// The examples that come with the program are offered to who begins, after what is recent, and each suite only once.
#[test]
fn the_examples_are_offered_to_begin_with() {
    let mut s = Screen::new("examples");
    let recent = s.dir.join("S/S.pjs");
    let home = s.dir.join("program");
    let make = |name: &str| {
        let folder = home.join("examples").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(&recent, folder.join(format!("{name}.pjs"))).unwrap();
        folder.join(format!("{name}.pjs"))
    };
    let (coffee, tea) = (make("Coffee"), make("Tea"));
    // A log of a run is not one of them, nor is a loose file.
    std::fs::create_dir_all(home.join("examples/Coffee/Log")).unwrap();
    std::fs::write(home.join("examples/loose.pjs"), "").unwrap();
    assert_eq!(suite::examples(&home), [coffee.clone(), tea.clone()]);
    assert!(suite::examples(&home.join("nowhere")).is_empty());
    s.app = Studio::new(&s.ctx, Settings::default(), None);
    s.app.examples = suite::examples(&home);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Ejemplos") && !s.sees("Recientes") && s.texts.iter().any(|(t, _)| t.starts_with("Coffee   ")), "{:?}", s.texts);
    s.click("Abrir una suite o un proyecto…");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("2 de 2, recientes, cercanas y ejemplos") && s.sees("Ejemplo · "), "{:?}", s.texts);
    // Those that are recent go first; one that is an example too is only once.
    (s.app.creating, s.app.asking) = (None, None);
    s.app.recent.suites = vec![recent.clone(), tea.clone()];
    s.app.choose_suite();
    s.frame(vec![]);
    s.frame(vec![]);
    let top = |s: &Screen, name: &str| s.texts.iter().filter(|(t, _)| t == name).map(|t| t.1.top()).fold(0.0, f32::max);
    assert!(s.sees("3 de 3, recientes, cercanas y ejemplos") && top(&s, "S") < top(&s, "Tea") && top(&s, "Tea") < top(&s, "Coffee"), "{:?}", s.texts);
    s.frame(vec![Event::Text("coffee".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert_eq!(s.app.session.suite.as_ref().map(|x| file_id(&x.path)), Some(file_id(&coffee)), "{:?}", s.app.message);
}

#[test]
fn it_goes_to_a_step_by_name_and_number() {
    let mut s = Screen::new("goto");
    s.app.go_to("first", Some(1));
    s.frame(vec![]);
    assert!(s.sees("Milisegundos"));
    s.app.go_to("Nobody", None);
    s.frame(vec![]);
    assert!(s.sees("ningún test que se llame Nobody"));
}

#[test]
fn a_wrong_value_is_not_saved_and_is_not_lost_from_sight() {
    let mut s = Screen::new("wrong");
    s.click("First");
    s.click("Esperar 2 s");
    s.write("2000", "7x");
    s.click("Guardar");
    assert!(s.sees("tiene que ser un número entero") && s.sees("7x"));
    // Something else can be seen meanwhile, and saving leads to it again.
    s.click("S");
    assert!(!s.sees("7x") && s.app.half_typed());
    s.click("Guardar");
    s.frame(vec![]);
    assert!(s.sees("7x") && s.sees("tiene que ser un número entero"));
    s.click("7x");
    s.key(Key::Escape, Modifiers::NONE);
    assert!(s.sees("2000") && !s.sees("7x"));
    assert_eq!(s.file(3), FILES[3].1);
}

#[test]
fn the_values_of_the_list_of_tests_are_changed() {
    let mut s = Screen::new("item");
    s.app.choose(Chosen::Item(0, vec![0, 0]));
    s.frame(vec![]);
    s.write("A & B", "C  'D'");
    s.click("Activado");
    s.key(Key::S, Modifiers::CTRL);
    let expected = FILES[1].1.replace("A &amp; B", "C&#32;&#32;&apos;D&apos;")
        .replace(r#"name="First" key="{F}" group="False" enabled="True""#, r#"name="First" key="{F}" group="False" enabled="False""#);
    assert_eq!(s.file(1), expected);
    assert_eq!(s.file(3), FILES[3].1);
}

#[test]
fn a_file_changed_outside_is_asked_about() {
    let mut s = Screen::new("conflict");
    s.click("First");
    s.click("Esperar 2 s");
    s.write("2000", "750");
    let other = FILES[3].1.replace("2000", "3000");
    std::fs::write(s.dir.join(FILES[3].0), &other).unwrap();
    s.click("Guardar");
    s.frame(vec![]);
    assert!(s.sees("El archivo ha cambiado en el disco"));
    assert_eq!(s.file(3), other);
    s.click("Leerlo otra vez");
    assert!(s.sees("Esperar 3 s"));
    assert_eq!(s.file(3), other);
}

/// Steps of the test shown, as they are told.
fn told(s: &Screen) -> Vec<String> {
    fn walk(steps: &[Step], depth: usize, out: &mut Vec<String>) {
        for s in steps {
            out.push(format!("{}{}{}", "  ".repeat(depth), if s.disabled { "#" } else { "" }, describe::plain(&describe::step(s))));
            walk(&s.children, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(&s.app.session.test(&s.app.test.as_ref().unwrap().0).unwrap().steps, 0, &mut out);
    out
}

#[test]
fn steps_are_added_from_the_menu_and_edited_with_the_keyboard() {
    let mut s = Screen::new("steps");
    s.click("First");
    s.click("Esperar 2 s");
    s.click("Añadir paso");
    s.frame(vec![Event::Text("condicion".into())]);
    s.frame(vec![]);
    s.click("If ... Then   Si se cumple una condición");
    // With the keyboard, and without the accents: the second one that is found.
    s.key(Key::Insert, Modifiers::NONE);
    s.frame(vec![Event::Text("comentario".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    s.key(Key::Insert, Modifiers::NONE);
    s.frame(vec![Event::Text("pulsar celda".into())]);
    s.frame(vec![]);
    assert!(s.sees("2 de "));
    s.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(s.app.picker.as_ref().unwrap().at, 1);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(told(&s)[3].contains("dos veces"), "{:?}", told(&s));
    s.key(Key::Z, Modifiers::CTRL);
    s.app.step = Some(vec![1, 0]);
    // The comment goes inside the condition, which was selected.
    assert_eq!(told(&s), ["Esperar 2 s", "If LastResult = True", "  "]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Out);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("else"));
    s.frame(vec![]);
    assert_eq!(told(&s)[2..], ["", "Else"]);
    assert!(s.app.problem(&s.app.test.clone().unwrap().0, &[3]).is_none());
}

#[test]
fn steps_that_were_only_run_are_added_too() {
    let mut s = Screen::new("more-steps");
    s.click("First");
    let test = s.app.test.clone().unwrap().0;
    let add = |s: &mut Screen, id| {
        s.app.run(&s.ctx.clone(), steps_ui::Action::Add(id));
        s.frame(vec![]);
    };
    s.app.step = Some(vec![0]);
    add(&mut s, "try");
    add(&mut s, "compare");
    assert!(s.sees("Si no se cumple") && s.sees("dar un aviso"), "{:?}", s.texts);
    // It goes after what contains the step that is chosen, and not inside.
    s.app.step = Some(vec![1]);
    add(&mut s, "finally");
    assert_eq!(s.app.step, Some(vec![2]));
    assert!(s.app.problem(&test, &[2]).is_none());
    s.app.step = Some(vec![1]);
    add(&mut s, "catch");
    assert!(s.app.step == Some(vec![2]) && (1..4).all(|i| s.app.problem(&test, &[i]).is_none()));
    s.app.step = Some(vec![0]);
    add(&mut s, "finally");
    assert!(s.app.problem(&test, &[1]).is_some_and(|p| p.1.contains("Try")));
    // Without files in the project there is nothing to compare with.
    add(&mut s, "check-file");
    assert_eq!(s.app.message, Some((false, "el proyecto no tiene archivos en Files".into())));
    s.app.step = Some(vec![0]);
    s.app.message = None;
    add(&mut s, "close-process");
    assert_eq!(s.app.message, Some((false, "el proyecto no tiene programas en TestedApps".into())));
}

#[test]
fn steps_are_moved_copied_disabled_and_removed() {
    let mut s = Screen::new("shortcuts");
    s.click("First");
    s.click("Esperar 2 s");
    s.key(Key::D, Modifiers::CTRL);
    s.write("2000", "500");
    s.key(Key::Enter, Modifiers::NONE);
    s.click("Esperar 500 ms");
    assert_eq!(told(&s), ["Esperar 2 s", "Esperar 500 ms"]);
    s.key(Key::ArrowUp, Modifiers::ALT);
    assert_eq!(told(&s), ["Esperar 500 ms", "Esperar 2 s"]);
    s.key(Key::E, Modifiers::CTRL);
    assert_eq!(told(&s), ["#Esperar 500 ms", "Esperar 2 s"]);
    s.frame(vec![Event::Copy]);
    let text = s.app.copied.clone();
    s.frame(vec![Event::Paste(text)]);
    assert_eq!(told(&s), ["#Esperar 500 ms", "#Esperar 500 ms", "Esperar 2 s"]);
    s.key(Key::Delete, Modifiers::NONE);
    s.key(Key::E, Modifiers::CTRL);
    for _ in 0..6 {
        s.key(Key::Z, Modifiers::CTRL);
    }
    assert_eq!(told(&s), ["Esperar 2 s", "Esperar 2 s"]);
    s.key(Key::Z, Modifiers::CTRL);
    assert!(s.app.session.modified().is_empty());
    s.frame(vec![Event::Paste("hola".into())]);
    s.frame(vec![]);
    assert!(s.sees("lo copiado no son pasos"));
}

#[test]
fn steps_are_grouped_and_a_group_is_taken_apart() {
    let mut s = Screen::new("groups");
    s.click("First");
    s.click("Esperar 2 s");
    for ms in ["500", "700"] {
        s.key(Key::D, Modifiers::CTRL);
        s.write("2000", ms);
        s.key(Key::Enter, Modifiers::NONE);
        s.app.step = Some(vec![0]);
        s.frame(vec![]);
    }
    let flat = ["Esperar 2 s", "Esperar 700 ms", "Esperar 500 ms"];
    assert_eq!(told(&s), flat);
    // The two last ones, and the name is written at once.
    (s.app.step, s.app.anchor) = (Some(vec![1]), Some(2));
    s.key(Key::G, Modifiers::CTRL);
    s.frame(vec![]);
    s.frame(vec![Event::Text("Prepare".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert_eq!(told(&s), ["Esperar 2 s", "Prepare", "  Esperar 700 ms", "  Esperar 500 ms"]);
    // Disabled, what it has goes out disabled.
    s.app.step = Some(vec![1]);
    s.key(Key::E, Modifiers::CTRL);
    s.key(Key::G, Modifiers::CTRL | Modifiers::SHIFT);
    s.frame(vec![]);
    assert_eq!(told(&s), ["Esperar 2 s", "#Esperar 700 ms", "#Esperar 500 ms"]);
    assert_eq!((s.app.step.clone(), s.app.anchor), (Some(vec![1]), Some(2)));
    // From the list of steps to add, what is chosen goes in it too.
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("group"));
    s.frame(vec![]);
    assert_eq!(told(&s), ["Esperar 2 s", "Grupo", "  #Esperar 700 ms", "  #Esperar 500 ms"]);
    // Each thing is one change.
    // To group, take apart, disable, name and group.
    for _ in 0..5 {
        s.app.session.undo();
    }
    s.frame(vec![]);
    assert_eq!(told(&s), flat);
    // What is not a group cannot be taken apart, and an "Else" does not go without its "If".
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Ungroup);
    assert_eq!(s.app.message.as_ref().unwrap().1, "ese paso no es un grupo");
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("if"));
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("else"));
    s.app.run(&s.ctx.clone(), steps_ui::Action::Group);
    assert!(s.app.message.as_ref().unwrap().1.contains("no se puede separar de su «If»"), "{:?}", s.app.message);
}

#[test]
fn a_password_is_changed_and_never_seen() {
    let mut s = Screen::new("password");
    let written = "3800390041003100";
    let list = "<variables key=\"{V}\">\n\t\t<data Version=\"4\">\n\t\t<Items>\n\t\t\t<Variable Name=\"db_key\" Type=\"Password\" Local=\"False\">\n\t\t\t\t<DefValue StrValue=\"3800390041003100\" />\n\t\t\t</Variable>\n\t\t</Items>\n\t\t</data>\n\t</variables>";
    let (file, before) = (s.dir.join("P/P.mds"), FILES[1].1.replace("<variables key=\"{V}\" />", list));
    std::fs::write(&file, &before).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.chosen = Some(Chosen::Project(0));
    s.app.test = None;
    s.frame(vec![]);
    s.click("Variables (1)");
    s.frame(vec![]);
    let shown = |s: &Screen, t: &str| s.texts.iter().any(|(x, _)| x.contains(t));
    assert!(s.sees("contraseña") && s.sees("••••••••") && !shown(&s, written) && !shown(&s, "89A1"), "{:?}", s.texts);
    let now = |s: &Screen| openguitest_formats::secrets::read(&s.app.session.declared(&file, true).unwrap()[0].field.value);
    // Left with Esc, or without writing anything, it stays as it was. This one is not written as those of TestComplete.
    s.write("••••••••", "nothing");
    assert!(!shown(&s, "nothing"), "{:?}", s.texts);
    s.key(Key::Escape, Modifiers::NONE);
    assert!(now(&s).is_none() && s.app.session.modified().is_empty());
    for value in ["my key", "another"] {
        s.write("••••••••", value);
        s.key(Key::Enter, Modifiers::NONE);
        s.frame(vec![]);
        assert_eq!(now(&s).as_deref(), Some(value), "{:?}", s.app.message);
        assert!(s.sees("••••••••") && !shown(&s, value), "{:?}", s.texts);
    }
    s.click("••••••••");
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(now(&s).as_deref(), Some("another"));
    // It is undone as anything else, and what is being typed is saved too.
    s.key(Key::Z, Modifiers::CTRL);
    assert_eq!(now(&s).as_deref(), Some("my key"));
    s.write("••••••••", "ñ last");
    s.key(Key::S, Modifiers::CTRL);
    s.frame(vec![]);
    assert_eq!(now(&s).as_deref(), Some("ñ last"));
    let hidden = openguitest_formats::secrets::hide("ñ last").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before.replace(written, &hidden));
    // Never as it is.
    assert!(s.app.session.set(&Place::Variable(file.clone(), 0), "x").is_err() && s.app.session.retype_declared(&file, true, 0, openguitest_studio::edit::Type::Text).is_err());
    assert!(s.app.session.modified().is_empty() && std::fs::read_dir(s.dir.join("P")).unwrap().flatten().all(|f| f.path().extension().is_none_or(|e| e != "passwords")));
}

#[test]
fn a_step_is_dragged_into_another() {
    let mut s = Screen::new("drag");
    s.click("First");
    s.click("Esperar 2 s");
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("group"));
    s.frame(vec![]);
    let place = |s: &Screen, t: &str| s.texts.iter().find(|(x, r)| x == t && r.left() < 1200.0).unwrap().1.center();
    let (from, to) = (place(&s, "Esperar 2 s"), place(&s, "Grupo sin nombre"));
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    s.frame(vec![Event::PointerMoved(from)]);
    s.frame(vec![button(from, true)]);
    for i in 1..=5 {
        s.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 5.0))]);
    }
    s.frame(vec![button(to, false)]);
    s.frame(vec![]);
    assert_eq!(told(&s), ["Grupo sin nombre", "  Esperar 2 s"]);
    s.key(Key::ArrowLeft, Modifiers::ALT);
    assert_eq!(told(&s), ["Grupo sin nombre", "Esperar 2 s"]);
    s.key(Key::ArrowRight, Modifiers::ALT);
    assert_eq!(told(&s), ["Grupo sin nombre", "  Esperar 2 s"]);
}

#[test]
fn a_value_comes_from_a_new_variable() {
    let mut s = Screen::new("source");
    s.click("First");
    s.click("Esperar 2 s");
    s.click("Variables (0)");
    s.click("Añadir variable");
    s.frame(vec![]);
    // Its name is ready to be written over.
    s.frame(vec![Event::Text("espera".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("sin usar") && s.sees("espera") && !s.sees("Var1"), "{:?}", s.texts);
    s.click("Pasos");
    // The first list of kinds is the one of the milliseconds.
    let at = s.texts.iter().filter(|(t, r)| t == "123" && r.left() > 1200.0).map(|(_, r)| r.center()).next().unwrap();
    s.click_at(at);
    s.click("variable");
    s.click("elige una variable");
    s.click("espera");
    assert_eq!(told(&s), ["Esperar variable espera ms"]);
    s.click("Variables (1)");
    s.click("1 paso");
    s.frame(vec![]);
    assert!(s.app.search == "espera" && s.app.side == declared_ui::Side::Steps);
    s.app.search.clear();
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(3).contains(r#"VariableType="4" VariableName="espera""#) && s.file(3).contains("<Variables Version=\"4\" Key=\"{"));
    assert_eq!(s.file(1), FILES[1].1);
}

#[test]
fn a_new_parameter_reaches_the_list_of_tests() {
    let mut s = Screen::new("parameter");
    let test = s.dir.join(FILES[3].0);
    s.click("First");
    s.app.session.add_parameter(&test, "nuevo", Type::Int).unwrap();
    s.app.choose(Chosen::Item(0, vec![0, 0]));
    s.frame(vec![]);
    assert!(s.sees("nuevo"));
    assert_eq!(s.app.session.save_all(), Ok(2));
    assert!(s.file(1).contains(r#"<param1 name="nuevo" type="0" localVarName="" value="0" />"#));
    s.key(Key::Z, Modifiers::CTRL);
    assert_eq!(s.app.session.save_all(), Ok(2));
    assert_eq!((s.file(1), s.file(3)), (FILES[1].1.to_string(), FILES[3].1.to_string()));
}

/// Something does as the runner: it is given what it is asked for, and gives its code and what it says. What it has been asked for is kept, with bars.
fn played(s: &mut Screen, answer: impl Fn(&[String]) -> (i32, String, String) + Send + Sync + 'static) -> std::sync::Arc<std::sync::Mutex<Vec<String>>> {
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let (own, dir) = (asked.clone(), s.dir.join("runner"));
    openguitest_studio::opened::play(&dir, move |mut t| {
        own.lock().unwrap().push(t.args.join("|"));
        let (code, output, errors) = answer(&t.args);
        t.output.write_all(output.as_bytes()).unwrap();
        t.errors.write_all(errors.as_bytes()).unwrap();
        code
    });
    s.app.session.settings.runner = Some(dir);
    asked
}

/// A run, for who does as the runner.
struct Playing {
    /// Its folder.
    results: PathBuf,
    /// What it is asked for, without what is always said.
    rest: Vec<String>,
    talk: Talk,
}

/// What does as the runner waits here until the test lets it go on.
#[derive(Clone, Default)]
struct Gate(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Gate {
    fn open(&self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    fn wait(&self, talk: &Talk) {
        while !self.0.load(std::sync::atomic::Ordering::SeqCst) && !talk.is_over() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

impl Playing {
    fn junit(&self, text: &str) {
        std::fs::write(self.results.join("junit.xml"), text).unwrap();
    }
}

/// A runner that only writes results, and the status that it gives: nothing, until it is changed.
fn fake_runner(s: &mut Screen, run: impl Fn(Playing) -> i32 + Send + Sync + 'static) -> std::sync::Arc<std::sync::Mutex<String>> {
    static PORTS: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(1);
    let dir = s.dir.join("runner");
    std::fs::create_dir_all(&dir).unwrap();
    openguitest_studio::opened::play(&dir, move |talk| {
        if talk.args[0] != "run" {
            return 0;
        }
        let after = |name: &str, n: usize| talk.args.iter().position(|a| a == name).unwrap() + n;
        run(Playing { results: talk.args[after("--results", 1)].clone().into(), rest: talk.args[after("--calm", 2)..].to_vec(), talk })
    });
    s.app.session.settings.runner = Some(dir);
    let port = PORTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let status = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    openguitest_studio::runner::pretend(port, status.clone());
    s.app.running.test_setup = Some((port, 0, s.dir.join("results")));
    status
}

/// What the plan does not run is run by itself; and a run that is stopped keeps what it had done.
#[test]
fn a_test_out_of_the_plan_runs_and_one_that_is_stopped_keeps_its_log() {
    let mut s = Screen::new("alone");
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Vec<String>>::new()));
    let (own, deaf) = (asked.clone(), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
    let hears = deaf.clone();
    fake_runner(&mut s, move |mut r| {
        own.lock().unwrap().push(r.rest.clone());
        writeln!(r.talk.output, "── S").unwrap();
        let mut line = String::new();
        while r.talk.input.read_line(&mut line).is_ok_and(|n| n > 0) {
            if std::mem::take(&mut line).trim_end() == "stop" && !hears.load(std::sync::atomic::Ordering::SeqCst) {
                r.junit(r#"<testsuite name="S" tests="1" failures="1"><testcase classname="S.P" name="Helper" time="1"><failure message="x"/><system-out>    0.10  Event: Aliases.Shop.Main.drink.ClickItem(Latte)
    0.20    Error: aborted by the user</system-out></testcase></testsuite>"#);
                return 1;
            }
        }
        1
    });
    let begun = |s: &mut Screen| for _ in patience() {
        s.frame(vec![]);
        if s.app.begun_for_tests() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    s.app.session.create_test(0, "Helper", &s.dir.join("P/K"), None, None).unwrap();
    s.app.save_all(None);
    let helper = Chosen::Keyword(0, s.app.projects()[0].keywords.iter().position(|k| k.name == "Helper").unwrap());
    s.app.run_this(&helper);
    begun(&mut s);
    s.key(Key::F5, Modifiers::SHIFT);
    wait_for(&mut s, "Solo Helper: parado");
    assert!(asked.lock().unwrap()[0].windows(2).any(|a| a == ["--item", "KeywordTests|Helper"]) && matches!(s.app.chosen, Some(Chosen::Log(_))), "{asked:?}");
    // Its actions are told as the steps, and are found in both ways.
    s.frame(vec![]);
    s.click("Detalles");
    s.app.log.as_mut().unwrap().see(Some(0), Some(0));
    s.frame(vec![]);
    assert!(s.sees("Elegir «Latte» en drink (Main)") && s.sees("aborted by the user"), "{:?}", s.texts);
    // One that is disabled in the plan, and that does not hear: the second time it is closed, and there is no log to open.
    deaf.store(true, std::sync::atomic::Ordering::SeqCst);
    s.app.session.set(&Place::ItemEnabled(0, vec![0, 0]), "False").unwrap();
    s.app.save_all(None);
    s.app.go_to("First", None);
    s.key(Key::F5, Modifiers::NONE);
    begun(&mut s);
    s.app.stop_run();
    s.frame(vec![]);
    assert!(s.app.busy() && s.sees("Parando"), "{:?}", s.texts);
    s.app.stop_run();
    wait_for(&mut s, "parado antes de tener ningún resultado");
    assert!(asked.lock().unwrap()[1].windows(2).any(|a| a == ["--item", "KeywordTests|First"]) && matches!(s.app.chosen, Some(Chosen::Keyword(..))) && s.app.message.as_ref().is_none_or(|m| m.0), "{:?}", s.app.message);
}

/// With changes, a run asks whether to save them, and then runs with what was asked for.
#[test]
fn what_is_not_saved_is_saved_to_run() {
    let mut s = Screen::new("save and run");
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let own = asked.clone();
    fake_runner(&mut s, move |r| {
        own.lock().unwrap().extend(r.rest.clone());
        r.junit(r#"<testsuite name="S" tests="1"><testcase classname="S.P" name="Group / First" time="1"/></testsuite>"#);
        0
    });
    s.click("First");
    s.app.session.set(&Place::ItemEnabled(0, vec![0]), "True").unwrap();
    s.app.session.insert_steps(&s.dir.join(FILES[3].0), &[], 0, r#"<Operation Type="{5B065688}"><Data Comment="x" /></Operation>"#).unwrap();
    s.key(Key::F5, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("¿Guardar y ejecutar?") && asked.lock().unwrap().is_empty());
    // The keyboard is not for what is behind.
    let steps = |s: &Screen| s.app.session.test(&s.dir.join(FILES[3].0)).unwrap().steps.len();
    let all = steps(&s);
    s.app.step = Some(vec![0]);
    s.key(Key::Delete, Modifiers::NONE);
    s.frame(vec![]);
    assert!(steps(&s) == all && s.sees("¿Guardar y ejecutar?") && asked.lock().unwrap().is_empty());
    s.click("Guardar y ejecutar");
    wait_for(&mut s, "todo correcto, 1 test");
    assert!(s.app.session.modified().is_empty() && asked.lock().unwrap().iter().any(|a| a == "--exact"), "{asked:?}");
}

/// The tree with the keyboard, and what is looked for in it.
#[test]
fn the_tree_goes_with_the_keyboard() {
    let mut s = Screen::new("tree keys");
    let first = s.dir.join(FILES[3].0);
    s.app.session.open_test(&first).unwrap();
    s.app.session.set(&Place::Tags(first), "@smoke").unwrap();
    s.key(Key::F6, Modifiers::NONE);
    let at = |s: &Screen| s.app.tree_cursor();
    assert!(at(&s) == Some(Node::Suite), "{:?}", at(&s).is_some());
    s.key(Key::ArrowDown, Modifiers::NONE);
    assert!(at(&s) == Some(Node::Project(0)) && s.app.chosen != Some(Chosen::Project(0)));
    let open = s.app.open_nodes.contains(&Node::Project(0));
    if !open {
        s.key(Key::ArrowRight, Modifiers::NONE);
    }
    assert!(s.app.open_nodes.contains(&Node::Project(0)));
    s.key(Key::ArrowRight, Modifiers::NONE);
    assert!(at(&s) == Some(Node::Tests(0)));
    s.key(Key::Enter, Modifiers::NONE);
    if !s.app.open_nodes.contains(&Node::Tests(0)) {
        s.key(Key::Enter, Modifiers::NONE);
    }
    s.key(Key::ArrowDown, Modifiers::NONE);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.app.chosen == Some(Chosen::Keyword(0, 0)) && s.app.test.is_some(), "{:?}", s.app.chosen);
    // Out of it, and back: the steps, the values and the tree again.
    s.key(Key::ArrowLeft, Modifiers::NONE);
    assert!(at(&s) == Some(Node::Tests(0)));
    s.key(Key::ArrowLeft, Modifiers::NONE);
    assert!(!s.app.open_nodes.contains(&Node::Tests(0)));
    s.key(Key::F6, Modifiers::NONE);
    s.frame(vec![]);
    assert!(at(&s).is_none() && s.app.step == Some(vec![0]));
    s.key(Key::ArrowDown, Modifiers::NONE);
    assert!(s.app.step.is_some() && at(&s).is_none());
    s.key(Key::F6, Modifiers::NONE);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.ctx.memory(|m| m.focused().is_some()) && at(&s).is_none());
    s.key(Key::F6, Modifiers::NONE);
    assert!(at(&s).is_some());
    // By a tag, and by how it went.
    s.app.filter = "@smoke".into();
    s.frame(vec![]);
    assert!(s.sees("KeywordTests   1") && s.sees("First"), "{:?}", s.texts);
    s.app.filter = "@other".into();
    s.frame(vec![]);
    assert!(!s.sees("KeywordTests") && !s.sees("First   "), "{:?}", s.texts);
}

/// All the places where a run stops, with their conditions; and each file of scenarios in its tab.
#[test]
fn the_breakpoints_are_listed_and_each_feature_has_its_tab() {
    use openguitest_studio::languages::Language;
    let mut s = Screen::new("stops");
    s.click("First");
    s.click("Esperar 2 s");
    s.key(Key::F9, Modifiers::NONE);
    s.app.show_low(low_ui::Low::Stops);
    s.frame(vec![]);
    assert!(s.sees("First · paso 1") && s.sees("Puntos de parada (1)"), "{:?}", s.texts);
    s.click("Solo si… por ejemplo, i = 50");
    s.frame(vec![Event::Text("i = 7".into())]);
    s.frame(vec![]);
    assert_eq!(s.app.stops_told(), "breaks\tstep|first|0|i = 7");
    s.app.choose(Chosen::Suite);
    s.frame(vec![]);
    s.click("First · paso 1");
    s.frame(vec![]);
    assert!(s.app.test.is_some() && s.app.step == Some(vec![0]), "{:?}", s.app.step);
    s.click("Quitar todos");
    s.frame(vec![]);
    assert!(s.sees("No hay puntos de parada") && s.app.stops_told() == "breaks");
    // Two files, two tabs, and back from one to the other.
    let project = s.app.session.create_project_in(None, "Js", None, Some(Language::JavaScript)).unwrap();
    let p = s.app.projects().iter().position(|x| file_id(&x.path) == file_id(&project)).unwrap();
    s.app.session.create_scenarios(p).unwrap();
    for n in ["Login", "Orders"] {
        s.app.session.add_feature(p, n, None).unwrap();
    }
    let e = s.app.scenarios_at(p).unwrap();
    for i in [0, 1] {
        s.app.see_stored(p, e, i);
        s.app.fix_tab();
        s.frame(vec![]);
    }
    assert_eq!(s.app.tabs_for_tests().iter().filter(|t| ["Login", "Orders", "Scenarios"].iter().any(|n| t.contains(n))).count(), 2, "{:?}", s.app.tabs_for_tests());
    s.app.go_back(true);
    assert_eq!(s.app.stored_at, Some((p, e, 0)));
    s.app.next_tab(1);
    assert_eq!(s.app.stored_at, Some((p, e, 1)));
    // The list is another tab, and removing a file takes its own away.
    s.frame(vec![]);
    s.click("Todos");
    s.frame(vec![]);
    assert!(s.app.stored_at.is_none() && s.sees("Nombre del nuevo"), "{:?}", s.texts);
    s.app.rearrange(|s| s.session.remove_feature(p, 0)).unwrap();
    s.app.see_scenario(p, "Orders", None);
    assert!(s.app.stored_at == Some((p, e, 0)) && !s.app.tabs_for_tests().iter().any(|t| t.contains("Login")), "{:?}", s.app.tabs_for_tests());
    // The next time they are open again.
    let saved = s.app.recent.tabs.clone();
    assert!(saved.contains(&"@Js/Scenarios/Orders".to_string()), "{saved:?}");
    s.app.choose(Chosen::Suite);
    s.app.go_to("@Js/Scenarios/Orders", None);
    assert_eq!(s.app.stored_at, Some((p, e, 0)));
}

/// The arrow of a project runs it, and the bin of the logs asks which ones. Only the row of all the logs has it.
#[test]
fn the_tree_runs_a_project_and_deletes_the_logs() {
    let mut s = Screen::new("tree-buttons");
    fake_runner(&mut s, |r| {
        r.junit(r#"<testsuite name="S" tests="1"><testcase classname="S.P" name="Good" time="1"/></testsuite>"#);
        0
    });
    let button = |s: &Screen, name: &str| s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", name.to_string()))));
    s.frame(vec![]);
    assert!(button(&s, "Ejecutar P").is_some() && button(&s, "Eliminar registros…").is_none());
    s.click_at(button(&s, "Ejecutar P").unwrap().center());
    wait_for(&mut s, "todo correcto, 1 test");
    s.app.note_runs();
    s.frame(vec![]);
    let bin = button(&s, "Eliminar registros…").unwrap_or_else(|| panic!("{:?}", s.app.past.len()));
    s.click_at(bin.center());
    s.frame(vec![]);
    assert!(s.app.erasing.as_ref().is_some_and(|e| e.0 == Node::Logs), "{:?}", s.texts);
}

#[test]
fn a_run_stops_and_goes_on_step_by_step() {
    let mut s = Screen::new("debug");
    let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let own = told.clone();
    let status = fake_runner(&mut s, move |mut r| {
        let mut line = String::new();
        while r.talk.input.read_line(&mut line).is_ok_and(|n| n > 0) {
            let order = std::mem::take(&mut line).trim_end().to_string();
            let over = order == "over";
            // Always the same.
            if order != "aside" {
                own.lock().unwrap().push(order);
            }
            if over {
                break;
            }
        }
        r.junit(r#"<testsuite><testcase classname="S.P" name="Group / First" time="1"><system-out>    0.10  Message: end</system-out></testcase></testsuite>"#);
        0
    });
    s.click("First");
    let file = s.dir.join(FILES[3].0);
    // A stop, with a click on the number of the step.
    let first = s.texts.iter().find(|t| t.0 == "Esperar 2 s").unwrap().1;
    let number = s.texts.iter().find(|(t, r)| t == "1" && (r.center().y - first.center().y).abs() < 4.0 && r.left() > 250.0).unwrap().1.center();
    s.click_at(number);
    assert_eq!(s.app.stops_of(&file), [debug_ui::At::Step(vec![0])]);
    // It goes with its step when something comes before it.
    s.app.session.insert_steps(&file, &[], 0, r#"<Operation Type="{5B065688}"><Data Comment="x" /></Operation>"#).unwrap();
    s.frame(vec![]);
    assert_eq!(s.app.stops_of(&file), [debug_ui::At::Step(vec![1])]);
    s.key(Key::S, Modifiers::CTRL);
    s.app.step = None;
    s.key(Key::F5, Modifiers::NONE);
    let orders = |_: &Screen| told.lock().unwrap().clone();
    let ordered = |s: &mut Screen, n: usize| {
        for _ in patience() {
            s.frame(vec![]);
            if orders(s).len() >= n {
                return orders(s);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("{:?}", orders(s));
    };
    assert_eq!(ordered(&mut s, 1), ["breaks\tstep|first|1"]);
    let paused = |turn: u64, value: &str, answer: &str| format!(r#"{{"program":"openguitest","ended":false,"suite":"S · P","test":"First","number":1,"total":1,"passed":0,"failed":0,"action":"en pausa","action_seconds":0,"test_seconds":0,"total_seconds":1,"app_pid":0,"finished":[],"recent":["0.1 Message begun"{}],
        "paused":{{"turn":{turn},"stack":[{{"test":"First","step":[1]}}],"values":[{{"scope":"variable","name":"city","type":"texto","value":"{value}"}},{{"scope":"last","name":"LastResult","type":"vacío","value":""}}],"answer":{answer}}}}}"#, if turn > 3 { r#","0.4 Message told by the step""# } else { "" });
    *status.lock().unwrap() = paused(1, "Alicante", "null");
    wait_for(&mut s, "En pausa en First");
    s.frame(vec![]);
    // It goes to the step, and says what there is.
    assert_eq!(s.app.step, Some(vec![1]));
    // It is nearly half of the window, and its edge is dragged, up to a limit.
    let top = |s: &Screen| s.texts.iter().find(|t| t.0 == "En pausa en First").unwrap().1.top();
    let drag = |s: &mut Screen, by: f32| {
        // The edge is over the tabs, that are over the title.
        let from = Pos2::new(900.0, top(s) - 40.0);
        s.frame(vec![Event::PointerMoved(from)]);
        for (at, pressed) in [(from, true), (from + vec2(0.0, by), false)] {
            s.frame(vec![Event::PointerMoved(at)]);
            s.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        s.frame(vec![]);
        s.frame(vec![]);
    };
    let first = top(&s);
    assert!((430.0..560.0).contains(&first), "{first}");
    drag(&mut s, -100.0);
    assert!((top(&s) - first + 100.0).abs() < 9.0, "{} {first}", top(&s));
    drag(&mut s, 700.0);
    let least = top(&s);
    assert!((650.0..730.0).contains(&least), "{least}");
    drag(&mut s, -800.0);
    assert!(top(&s) > 200.0 && top(&s) < 330.0, "{}", top(&s));
    let back = first - top(&s);
    drag(&mut s, back);
    assert!(s.sees("Ahora: paso 2") && s.sees("Siguiente") && s.sees("city") && s.sees("Del test") && s.sees("Lo que hay en el registro") && s.sees("   0.1  begun"), "{:?}", s.texts);
    // With only one place there is no stack, and what is empty is not said.
    assert!(!s.sees("Pila de llamadas") && !s.sees("LastResult"), "{:?}", s.texts);
    s.click("Alicante");
    s.key(Key::A, Modifiers::COMMAND);
    s.frame(vec![Event::Text("a\\b".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ordered(&mut s, 2)[1], "set\tvariable\tcity\ta\\\\b");
    s.key(Key::F12, Modifiers::CTRL);
    s.frame(vec![Event::Text("1 + 1".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ordered(&mut s, 3)[2], "eval\t1 + 1");
    *status.lock().unwrap() = paused(3, "Elche", r#"{"asked":"1 + 1","said":"2","error":false}"#);
    wait_for(&mut s, "Elche");
    assert!(s.sees("1 + 1  →  2"), "{:?}", s.texts);
    s.click("Vigilar");
    assert_eq!(ordered(&mut s, 4)[3], "watch\t1 + 1");
    // The next step: what has changed goes first, with what it was, and only what is new in the log.
    s.click("Entrar");
    assert_eq!(ordered(&mut s, 5)[4], "into");
    *status.lock().unwrap() = paused(4, "Murcia", "null");
    wait_for(&mut s, "Cambiadas por el último paso");
    assert!(s.sees("Murcia   antes: Elche") && s.sees("Lo que dejó el último paso en el registro") && s.sees("   0.4  told by the step") && !s.sees("   0.1  begun"), "{:?}", s.texts);
    s.key(Key::F10, Modifiers::NONE);
    // It does not go away while the next one comes.
    s.frame(vec![]);
    *status.lock().unwrap() = "null".into();
    assert_eq!(ordered(&mut s, 7)[5..], ["watch\t1 + 1", "over"]);
    wait_for(&mut s, "todo correcto, 1 test");
}

/// While something is waited for: the computer of the tests may be a slow one, with many other things to do. Whoever asks goes on as soon as it comes.
fn patience() -> impl Iterator<Item = ()> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
    std::iter::from_fn(move || (std::time::Instant::now() < end).then_some(()))
}

/// The same, with something that may have come and gone already since the last click.
fn wait_for_a_moment(s: &mut Screen, text: &str) {
    if !s.passed.iter().any(|t| t.contains(text)) {
        wait_for(s, text);
    }
}

fn wait_for(s: &mut Screen, text: &str) {
    for _ in patience() {
        s.frame(vec![]);
        if s.sees(text) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("«{text}» does not appear among {:?}", s.texts.iter().map(|t| &t.0).collect::<Vec<_>>());
}

#[test]
fn an_error_of_a_run_leads_to_its_step() {
    let mut s = Screen::new("run");
    let gate = Gate::default();
    let own = gate.clone();
    fake_runner(&mut s, move |r| {
        own.wait(&r.talk);
        std::fs::write(r.results.join("options.txt"), r.rest.join("\n")).unwrap();
        r.junit(r#"<testsuite><testcase classname="S.P" name="Group / First" time="3.5"><failure message="x"/><system-out>    0.10  Folder: Inside
    2.10    Error: Aliases.X.Form.Button.Click: it does not exist
    3.20  Message: end</system-out></testcase><testcase classname="S.P" name="Later" time="0"><skipped/></testcase></testsuite>"#);
        1
    });
    s.click("First");
    s.click("Esperar 2 s");
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("group"));
    let place = Place::Step(s.dir.join(FILES[3].0), vec![1], 0);
    s.app.session.set(&place, "Inside").unwrap();
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    let place = Place::Step(s.dir.join(FILES[3].0), vec![1, 0], 0);
    s.app.session.set(&place, "Aliases.X.Form.Button").unwrap();
    s.frame(vec![]);
    // Not while there is something to save.
    s.click("Ejecutar");
    s.click("Solo First");
    s.frame(vec![]);
    assert!(s.sees("¿Guardar y ejecutar?") && !s.app.busy());
    s.click("Cancelar");
    s.frame(vec![]);
    assert!(!s.app.session.modified().is_empty() && !s.app.busy());
    s.key(Key::S, Modifiers::CTRL);
    let at = s.texts.iter().find(|(t, r)| t == "Ejecutar" && r.top() < 30.0).unwrap().1.center();
    s.click_at(at);
    s.click("Si falla un test");
    s.frame(vec![]);
    s.click("No ejecutar el resto de su proyecto");
    s.click_at(at);
    s.click("Con el ratón y el teclado de verdad");
    // The runner reads it by itself.
    assert_eq!(std::fs::read_to_string(s.dir.join("runner/conf/runner.ini")).unwrap(), "[Run]\r\non_error=project\r\n");
    s.click("Ejecutar");
    s.click("Solo First");
    // What the runner said last is not taken for another run.
    s.app.last_status(openguitest_studio::runner::Status { suite: "Old".into(), ..Default::default() });
    gate.open();
    wait_for(&mut s, "Solo First: 1 de 2 tests con errores, 1 sin ejecutar");
    assert!(s.sees("P · Later   sin ejecutar"));
    let folder = std::fs::read_dir(s.dir.join("results")).unwrap().next().unwrap().unwrap().path();
    let options = std::fs::read_to_string(folder.join("options.txt")).unwrap();
    assert_eq!(options.lines().collect::<Vec<_>>(), ["--project", "P", "--exact", "Group / First", "--formats", "tclog,html,junit", "--input", "physical"]);
    let row = s.texts.iter().find(|(t, _)| t.starts_with("Aliases.X.Form.Button.Click: it does not exist")).unwrap().1.center();
    s.click_at(row);
    assert_eq!(s.app.step, Some(vec![1, 0]));
}

#[test]
fn a_test_runs_from_a_step() {
    let mut s = Screen::new("part");
    let gate = Gate::default();
    let own = gate.clone();
    fake_runner(&mut s, move |r| {
        own.wait(&r.talk);
        std::fs::write(r.results.join("options.txt"), r.rest.join("\n")).unwrap();
        r.junit(r#"<testsuite><testcase classname="S.P" name="Group / First" time="1"><system-out>    0.10  Message: end</system-out></testcase></testsuite>"#);
        0
    });
    let options = |s: &Screen| {
        let mut all: Vec<_> = std::fs::read_dir(s.dir.join("results")).unwrap().map(|d| d.unwrap().path()).collect();
        all.sort();
        std::fs::read_to_string(all.last().unwrap().join("options.txt")).unwrap().lines().map(String::from).collect::<Vec<_>>()
    };
    s.click("First");
    s.click("Esperar 2 s");
    let ctx = s.ctx.clone();
    // A loop with a step inside, and a variable that is filled before it is used.
    s.app.run(&ctx, steps_ui::Action::Add("while"));
    s.app.run(&ctx, steps_ui::Action::Add("delay"));
    let file = s.dir.join(FILES[3].0);
    let set = |v: &str, value: &str| format!(r#"<Operation Type="{{6F20B0D8-2F7A-4F60-9DCD-35FFD1DD1716}}"><Data VariableType="4" VariableName="{v}"><Parameters><Parameter Name="NewValue" {value} /></Parameters></Data></Operation>"#);
    s.app.session.insert_steps(&file, &[], 0, &set("one", r#"ValueType="1" ValueValue="1""#)).unwrap();
    let n = s.app.session.test(&file).unwrap().steps.len();
    s.app.session.insert_steps(&file, &[], n, &set("two", r#"ParamType="{D4E8B1C5-0D5E-4A3E-9A5B-0A6D5B2A9C11}" Expression="KeywordTests.First.Variables.one + 1""#)).unwrap();
    s.key(Key::S, Modifiers::CTRL);
    s.app.step = Some(vec![2, 0]);
    s.key(Key::F10, Modifiers::CTRL);
    assert!(s.app.message.as_ref().is_some_and(|m| m.1.contains("dentro de un bucle")), "{:?}", s.app.message);
    s.app.step = Some(vec![n]);
    s.app.session.settings.program = Some("not open".into());
    s.key(Key::F5, Modifiers::CTRL | Modifiers::SHIFT);
    assert!(s.app.message.as_ref().is_some_and(|m| m.1.starts_with("not open no está abierto")), "{:?}", s.app.message);
    // One that nobody has opened.
    let own = 4_100_000_005u32;
    openguitest_studio::processes::pretend(own, std::path::Path::new(r"C:\Bin\tested by parts.exe"), "");
    s.app.session.settings.program = Some("tested by parts.exe".into());
    s.key(Key::F5, Modifiers::CTRL | Modifiers::SHIFT);
    assert!(s.app.message.as_ref().is_some_and(|m| m.1.starts_with("Ojo: one con su valor inicial")), "{:?}", s.app.message);
    gate.open();
    wait_for(&mut s, "todo correcto, 1 test");
    let (own, at) = (own.to_string(), n.to_string());
    assert_eq!(options(&s), ["--project", "P", "--exact", "Group / First", "--attach", &own, "--from", &at, "--formats", "tclog,html,junit"]);
    // Its log opens by itself, and the test goes on having its tab.
    let logs = |s: &Screen| s.app.tabs_for_tests().iter().filter(|t| t.starts_with(['*', '~']) && t.contains('/')).count();
    assert!(matches!(&s.app.chosen, Some(Chosen::Log(f)) if f.join("options.txt").is_file()) && s.app.tabs_for_tests().iter().any(|t| t == "First") && logs(&s) == 1, "{:?}", s.app.tabs_for_tests());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    s.app.go_to("First", None);
    s.frame(vec![]);
    // Only the first two, that fill it themselves.
    (s.app.step, s.app.anchor) = (Some(vec![1]), Some(0));
    s.click("Ejecutar");
    s.frame(vec![]);
    s.click("Solo los pasos elegidos");
    assert_eq!(s.app.message, None);
    wait_for(&mut s, "2 pasos de First, desde el 1: todo correcto");
    assert_eq!(options(&s)[4..10], ["--attach".to_string(), own, "--from".into(), "0".into(), "--to".into(), "1".into()]);
    // That of the new run takes the place of the other one.
    assert!(matches!(s.app.chosen, Some(Chosen::Log(_))) && logs(&s) == 1, "{:?}", s.app.tabs_for_tests());
}

#[test]
fn the_log_of_a_run_is_seen_with_its_totals() {
    let mut s = Screen::new("log");
    let results = s.dir.join("results");
    let mut png = Vec::new();
    let mut e = png::Encoder::new(&mut png, 4, 2);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&[200; 32]).unwrap();
    std::fs::create_dir_all(results.join("one/pictures")).unwrap();
    std::fs::write(results.join("one/pictures/0-3.png"), png).unwrap();
    std::fs::write(results.join("one/junit.xml"), r#"<testsuite name="S" tests="3" failures="1" skipped="1" time="63.5">
<testcase classname="S.P" name="Group / First" time="60.5" timestamp="2026-12-25T23:59:58"><properties><property name="error.0.steps" value="First 0"/></properties><failure message="x"/><system-out>    0.10  Folder: Quiet
    0.20    Message: hidden at first
    2.10  Folder: Loud
    2.20    Error: Aliases.X.Form.Button.Click: it does not exist
second line
[[ATTACHMENT|Z:\\another computer\\pictures\\0-3.png]]
    3.20  Checkpoint: well done</system-out></testcase>
<testcase classname="S.P" name="Good" time="3"><system-out>    0.10  Message: only this</system-out></testcase>
<testcase classname="S.P" name="Later" time="0"><skipped/></testcase></testsuite>"#).unwrap();
    let again = results.join("one/repeated/1-P___Group___First");
    std::fs::create_dir_all(&again).unwrap();
    std::fs::write(again.join("junit.xml"), r#"<testsuite name="S" tests="1"><testcase classname="S.P" name="Group / First" time="9"><system-out>    0.10  Message: well this time</system-out></testcase></testsuite>"#).unwrap();
    std::fs::create_dir_all(results.join("other")).unwrap();
    std::fs::write(results.join("other/junit.xml"), r#"<testsuite name="Another" tests="1"></testsuite>"#).unwrap();
    s.app.running.test_setup = Some((1, 0, results.clone()));
    s.app.note_runs();
    s.frame(vec![]);
    // Only the runs of this suite.
    assert_eq!(s.app.past.len(), 1);
    s.click("Registros de la suite");
    // Below its project, that begins unfolded.
    let row = s.texts.iter().find(|(t, _)| t.chars().filter(|c| *c == '/').count() == 2 && t.contains(":") && !t.contains('\\')).unwrap().1.center();
    s.click_at(row);
    assert!(s.app.open_nodes.contains(&Node::LogsOf("P".into())));
    let named = |s: &Screen| s.texts.iter().map(|t| t.0.clone()).filter(|t| ["Good", "Later"].contains(&t.as_str()) || t.starts_with("Group / First")).collect::<Vec<_>>();
    assert!(s.sees("Resumen de la ejecución") && s.sees("00:01:04") && s.sees("  (50 %)") && s.sees("25/12/2026 23:59:58"), "{:?}", s.texts);
    // What did not run is apart.
    assert_eq!(named(&s), ["Group / First   inestable: bien al repetirlo", "Good"]);
    // The boxes leave only some of them, and the names of the columns arrange them.
    s.click("Correctos: ");
    s.frame(vec![]);
    assert_eq!(named(&s), ["Good"]);
    s.click("Sin ejecutar: ");
    s.frame(vec![]);
    assert_eq!(named(&s), ["Later"]);
    s.click("Ejecutados: ");
    s.click("Duración");
    s.frame(vec![]);
    assert_eq!(named(&s)[..2], ["Group / First   inestable: bien al repetirlo", "Good"]);
    s.click("Duración ▼");
    s.frame(vec![]);
    assert_eq!(named(&s), ["Good", "Group / First   inestable: bien al repetirlo"]);
    s.click("General");
    s.frame(vec![]);
    assert!(s.sees(&results.join("one").display().to_string()));
    // From an error of the summary to its line, with its picture and all it says.
    s.click("Aliases.X.Form.Button.Click: it does not exist");
    // Its time, that goes on after midnight.
    assert!(s.sees("00:00:00") && s.sees("Imagen") && !s.sees("second line"), "{:?}", s.texts);
    s.click("Mensaje completo");
    s.frame(vec![]);
    assert!(s.sees("Aliases.X.Form.Button.Click: it does not exist\nsecond line") && !s.sees("Su imagen ya no está"));
    assert!(s.sees("Quiet") && !s.sees("hidden at first"));
    // The arrows go along what is seen.
    s.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(s.app.log.as_ref().unwrap().line, Some(4));
    s.key(Key::ArrowUp, Modifiers::NONE);
    s.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(s.app.log.as_ref().unwrap().line, Some(2));
    s.click("Quiet");
    s.key(Key::F, Modifiers::CTRL);
    s.frame(vec![Event::Text("HIDDEN".into())]);
    s.frame(vec![]);
    assert!(s.sees("hidden at first") && !s.sees("well done") && !s.sees("Loud"));
    s.click("Ver todo el registro");
    assert!(s.sees("well done"));
    // Its place is kept while something else is seen.
    s.app.open_item(0, &[0, 0]);
    s.frame(vec![]);
    s.app.go_back(true);
    s.frame(vec![]);
    assert_eq!(s.app.log.as_ref().map(|v| (v.test, v.line)), Some((Some(0), Some(0))));
    assert!(s.sees("inestable"));
    s.click("Ver la repetición");
    assert!(!s.app.log.as_ref().unwrap().details && s.sees("Resumen de la ejecución") && s.sees("  (100 %)"));
    s.click("Detalles");
    s.frame(vec![]);
    assert!(s.sees("Comprobaciones (0)") && s.sees("Sin errores"), "{:?}", s.texts);
    // And the tests that ran, with their groups at the left.
    assert!(s.sees("Tests") && s.texts.iter().any(|t| t.0 == "Group"), "{:?}", s.texts);
    s.app.go_back(true);
    s.frame(vec![]);
    s.key(Key::F8, Modifiers::NONE);
    s.click("Ir al paso");
    assert_eq!((s.app.step.clone(), s.app.test.is_some()), (Some(vec![0]), true));
}

#[test]
fn a_picture_of_the_log_is_seen_in_the_window() {
    let mut s = Screen::new("viewer");
    let folder = s.dir.join("results/one");
    std::fs::create_dir_all(folder.join("pictures")).unwrap();
    let mut said = String::new();
    for i in 0..3 {
        let mut png = Vec::new();
        let mut e = png::Encoder::new(&mut png, 400, 200);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&vec![200; 400 * 200 * 4]).unwrap();
        std::fs::write(folder.join(format!("pictures/0-{i}.png")), png).unwrap();
        said += &format!("    0.10  Message: seen {i}\n[[ATTACHMENT|Z:\\pictures\\0-{i}.png]]\n    0.20  Message: without it {i}\n");
    }
    std::fs::write(folder.join("junit.xml"), format!("<testsuite name=\"S\" tests=\"1\"><testcase classname=\"S.P\" name=\"T\" time=\"1\"><system-out>{said}</system-out></testcase></testsuite>")).unwrap();
    s.app.open_log(&folder);
    let v = s.app.log.as_mut().unwrap();
    v.see(Some(0), Some(0));
    v.details = true;
    v.viewer = Some(Default::default());
    s.frame(vec![]);
    s.frame(vec![]);
    let line = |s: &Screen| s.app.log.as_ref().unwrap().line;
    assert!(s.sees("1 de 3") && s.sees("Copiar") && s.sees("100 %"), "{:?}", s.texts);
    // Only through the messages with a picture, and it stops at the last one.
    for (key, at) in [(Key::ArrowRight, 2), (Key::ArrowRight, 4), (Key::ArrowRight, 4), (Key::ArrowLeft, 2)] {
        s.key(key, Modifiers::NONE);
        s.frame(vec![]);
        assert_eq!(line(&s), Some(at));
    }
    s.key(Key::Plus, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("125 %"), "{:?}", s.texts);
    s.key(Key::Num0, Modifiers::NONE);
    s.frame(vec![]);
    assert!(!s.sees("125 %") && s.sees("2 de 3"));
    s.key(Key::Escape, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.app.log.as_ref().unwrap().viewer.is_none() && !s.sees("2 de 3"));
    // And from the list, it is opened with its button.
    s.click("Ampliar la imagen");
    s.frame(vec![]);
    assert!(s.sees("2 de 3"));
}

#[test]
fn the_runs_of_each_project_are_with_it() {
    let mut s = Screen::new("project logs");
    let of = |suite: &str, projects: &[&str]| {
        let tests: String = projects.iter().map(|p| format!("<testcase classname=\"{suite}.{p}\" name=\"T\" time=\"1\"/>")).collect();
        format!("<testsuite name=\"{suite}\" tests=\"{}\">{tests}</testsuite>", projects.len())
    };
    let (suite, project) = { let u = s.app.session.suite.as_ref().unwrap(); (u.path.clone(), u.projects[0].path.clone()) };
    for (file, run, text) in [(&suite, "whole", of("S", &["P", "Q"])), (&project, "alone", of("Another", &["P"]))] {
        let folder = file.with_file_name("Log").join(run);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("junit.xml"), text).unwrap();
    }
    s.app.note_runs();
    s.frame(vec![]);
    let mut of: Vec<Option<&str>> = s.app.past.iter().map(|p| p.of_project()).collect();
    of.sort();
    // That of the project too, though another suite ran it.
    assert_eq!(of, [None, Some("P")]);
    s.click("Registros de la suite");
    s.frame(vec![]);
    assert!(s.sees("Registros de P"), "{:?}", s.texts);
    // The project is the whole run, and it is not said again; in that of the suite, each one has its row.
    let named = |s: &Screen, name: &str| s.texts.iter().filter(|(t, r)| t == name && r.left() > 300.0).count();
    for (file, seen) in [(&project, 1), (&suite, 1)] {
        let folder = file.with_file_name("Log").join(if file == &project { "alone" } else { "whole" });
        s.app.open_log(&folder);
        s.app.log.as_mut().unwrap().details = true;
        s.frame(vec![]);
        s.frame(vec![]);
        assert_eq!((named(&s, "P"), named(&s, "Q")), (seen, usize::from(file == &suite)), "{:?}", s.texts);
    }
}

#[test]
fn an_error_of_a_long_log_is_brought_into_view() {
    let mut s = Screen::new("longlog");
    let folder = s.dir.join("results/one");
    std::fs::create_dir_all(&folder).unwrap();
    let tests: String = (0..80).map(|t| {
        let lines: String = (0..200).map(|l| format!("    0.10  {}: line {l} of {t}\n", if (t, l) == (60, 150) { "Error" } else { "Message" })).collect();
        format!("<testcase classname=\"S.P\" name=\"T{t}\" time=\"1\"><system-out>{lines}</system-out></testcase>")
    }).collect();
    std::fs::write(folder.join("junit.xml"), format!("<testsuite name=\"S\" tests=\"80\" failures=\"1\">{tests}</testsuite>")).unwrap();
    s.app.open_log(&folder);
    s.app.next_error(true);
    for _ in 0..12 {
        s.frame(vec![]);
    }
    let seen = |s: &Screen, text: &str| s.texts.iter().filter(|(t, _)| t.starts_with(text)).map(|(_, r)| r.center().y).reduce(f32::min);
    // The row, and not the detail that is below.
    assert!(seen(&s, "line 150 of 60").is_some_and(|y| y > 200.0 && y < 700.0));
    assert!(seen(&s, "T60").is_some_and(|y| y > 200.0 && y < 700.0), "{:?}", seen(&s, "T60"));
}

/// Some other program has the port, and what it says looks like a run: it is not one, and the run is followed where it says.
#[test]
fn a_port_that_is_taken_does_not_stop_a_run() {
    let mut s = Screen::new("taken");
    const ELSEWHERE: u16 = 60001;
    let usual = fake_runner(&mut s, |mut r| {
        writeln!(r.talk.errors, "status port: {ELSEWHERE} (1 is taken by another program)").unwrap();
        while !r.results.join("end.txt").exists() && !r.talk.is_over() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        0
    });
    *usual.lock().unwrap() = r#"{"ended":false,"suite":"Not ours","test":"Nothing","number":2,"total":5}"#.into();
    openguitest_studio::runner::pretend(ELSEWHERE, std::sync::Arc::new(std::sync::Mutex::new(r#"{"program":"openguitest","ended":false,"suite":"S","test":"Followed","number":1,"total":1,"finished":[],"recent":[]}"#.into())));
    s.click("Ejecutar");
    s.click("Toda la suite");
    wait_for(&mut s, "Followed");
    assert!(!s.sees("Not ours"), "{:?}", s.texts);
    let results = std::fs::read_dir(s.dir.join("results")).unwrap().flatten().next().unwrap().path();
    std::fs::write(results.join("end.txt"), "").unwrap();
    for _ in patience() {
        s.frame(vec![]);
        if s.app.running_end().is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("it does not end");
}

#[test]
fn it_does_not_run_when_there_is_another_run() {
    let mut s = Screen::new("busy");
    let status = fake_runner(&mut s, |r| {
        std::fs::write(r.results.join("touched.txt"), "x").unwrap();
        0
    });
    // Someone else's run.
    *status.lock().unwrap() = r#"{"program":"openguitest","ended":false,"suite":"Another","test":"Long","number":2,"total":5,"finished":[],"recent":[]}"#.into();
    s.click("Ejecutar");
    s.click("Toda la suite");
    wait_for(&mut s, "Otra ejecución en marcha · Another · test 2 de 5");
    for _ in patience() {
        s.frame(vec![]);
        if s.app.running_end().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(s.app.running_end(), Some(openguitest_studio::runner::End::Busy("se está ejecutando Another".into())));
    // It is still seen after giving way to it.
    s.frame(vec![]);
    assert!(s.sees("Otra ejecución en marcha · Another"));
    // Paused in its window: it is known, although it was not begun here.
    let told = |held: bool| format!(r#"{{"program":"openguitest","ended":false,"suite":"Another","test":"Long","number":2,"total":5,"action":"x","held":{held},"finished":[],"recent":[]}}"#);
    *status.lock().unwrap() = told(true);
    wait_for(&mut s, "Otra ejecución en marcha · Another · en pausa en el test 2 de 5");
    assert!(s.sees("En pausa desde el recuadro de la ejecución") && s.sees("en pausa"), "{:?}", s.texts);
    *status.lock().unwrap() = told(false);
    wait_for(&mut s, "Otra ejecución en marcha · Another · test 2 de 5");
    let folder = std::fs::read_dir(s.dir.join("results")).unwrap().next().unwrap().unwrap().path();
    assert!(!folder.join("touched.txt").exists());
    // There is no log of it to open.
    assert!(!matches!(s.app.chosen, Some(Chosen::Log(_))));
}

#[test]
fn a_run_that_leaves_programs_open_ends_too() {
    let mut s = Screen::new("left open");
    // The program that stays has the output of the runner, and it does not close it.
    let kept = std::sync::Arc::new(std::sync::Mutex::new(None));
    let own = kept.clone();
    fake_runner(&mut s, move |r| {
        std::fs::write(r.results.join("asked.txt"), r.rest.join(" ")).unwrap();
        *own.lock().unwrap() = Some(r.talk.output);
        0
    });
    s.app.start_run(openguitest_studio::runner::Scope::Project(0), "P".into());
    for _ in patience() {
        s.frame(vec![]);
        if s.app.running_end().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(s.app.running_end(), Some(openguitest_studio::runner::End::Done(true)));
    assert!(kept.lock().unwrap().is_some());
    let folder = std::fs::read_dir(s.dir.join("results")).unwrap().next().unwrap().unwrap().path();
    assert_eq!(std::fs::read_to_string(folder.join("asked.txt")).unwrap(), "--project P --formats tclog,html,junit");
}

#[test]
fn the_objects_of_the_map_are_looked_up() {
    let mut s = Screen::new("map");
    s.click("First");
    s.click("Esperar 2 s");
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    let place = Place::Step(s.dir.join(FILES[3].0), vec![1], 0);
    s.app.session.set(&place, "Aliases.APP.FormA.Accept.Caption").unwrap();
    s.frame(vec![]);
    s.click("Ver en el inspector");
    s.frame(vec![]);
    // The property is not in the map: its object is shown.
    assert!(s.sees("Aliases.APP.FormA.Accept") && s.sees("ObjectIdentifier") && s.sees("btnOk"), "{:?}", s.texts);
    s.click("Ver dónde se usa");
    assert!(s.sees("En 1 paso de 1 test, "));
}

/// What the one that does as the inspector answers.
enum Told {
    /// In JSON.
    Ok(String),
    Error(&'static str),
    /// It goes away.
    Gone,
}

/// How many times something has been asked for, or whatever else has to be remembered.
type Memory = std::collections::HashMap<&'static str, usize>;

/// Answers as `runner inspect`, always the same but for what `own` says. When it is `busy`, the first time it does not answer, both for the tree and for the members.
fn inspector(busy: bool, own: fn(&Json, &mut Memory) -> Option<Told>) -> Order {
    let play = move |mut t: Talk| {
        let (mut asked, mut memory, mut line) = (0, Memory::new(), String::new());
        while t.input.read_line(&mut line).is_ok_and(|n| n > 0) {
            let q: Json = serde_json::from_str(&std::mem::take(&mut line)).unwrap();
            asked += 1;
            let told = if busy && [1, 4].contains(&asked) { Told::Error("the application does not answer") } else { own(&q, &mut memory).unwrap_or_else(|| usual(&q)) };
            let answer = match told {
                Told::Ok(v) => format!("{{\"id\":{},\"ok\":{v}}}", q["id"]),
                Told::Error(e) => format!("{{\"id\":{},\"error\":\"{e}\"}}", q["id"]),
                Told::Gone => return 0,
            };
            if writeln!(t.output, "{answer}").is_err() {
                return 0;
            }
        }
        0
    };
    Order::played(std::sync::Arc::new(play))
}

/// The windows, with something else next to the button.
fn windows_with(more: &str) -> Told {
    Told::Ok(format!(r#"[{{"object":10,"class":"TFormA","name":"FormA","text":"Window","visible":true,"enabled":true,"children":[{{"object":11,"class":"TPanel","name":"Panel1","visible":true,"enabled":true,"children":[{{"object":12,"class":"TButton","name":"btnOk","text":"OK","x":5,"y":6,"width":70,"height":20,"visible":true,"enabled":true,"children":[]}}{more}]}}]}}]"#))
}

/// What the button has. The last one is what `TestComplete` adds.
fn members_with(last: &str) -> Told {
    Told::Ok(format!(r#"[{{"name":"Caption","kind":"property","class":"TButton","type":"TCaption","writable":true,"value":"OK"}},{{"name":"Font","kind":"property","class":"TControl","type":"TFont","writable":true,"value":null,"object":20}},{{"name":"Click","kind":"method","class":"TButton","params":[]}},{{"name":"wState","kind":"testcomplete","class":"TButton","type":"","value":null}},{{"name":"{last}","kind":"testcomplete","class":"TButton","type":"","value":null}}]"#))
}

fn usual(q: &Json) -> Told {
    let ok = |t: &str| Told::Ok(t.into());
    match q["do"].as_str().unwrap() {
        "tree" if q["hidden"] == true => {
            // All the hidden ones at once would take minutes in a real one.
            assert_eq!(q["depth"], 1);
            ok(match q["object"].as_u64() {
                None => r#"[{"object":10,"class":"TFormA","name":"FormA","visible":true,"enabled":true,"children":[],"more":true},{"object":30,"class":"TFormB","name":"FormB","visible":false,"enabled":true,"children":[],"more":true}]"#,
                Some(10) => r#"[{"object":11,"class":"TPanel","name":"Panel1","visible":true,"enabled":true,"children":[],"more":true},{"object":13,"class":"TPanel","name":"Panel2","visible":false,"enabled":true,"children":[],"more":false}]"#,
                Some(11) => r#"[{"object":12,"class":"TButton","name":"btnOk","text":"OK","x":5,"y":6,"width":70,"height":20,"visible":true,"enabled":true,"children":[],"more":false}]"#,
                Some(30) => r#"[{"object":31,"class":"TEdit","name":"EditB","visible":false,"enabled":true,"children":[],"more":false}]"#,
                _ => "[]",
            })
        }
        "tree" => windows_with(""),
        "members" if q["object"] == 12 => members_with("ClickButton"),
        "members" => ok(r#"[{"name":"Size","kind":"property","class":"TFont","type":"Integer","writable":true,"value":"8"}]"#),
        "at" => ok("12"),
        "get" => {
            // Not an action.
            assert!(["wState", "wRowCount"].contains(&q["member"].as_str().unwrap()));
            ok(r#"{"value":"1","object":null}"#)
        }
        _ => ok("null"),
    }
}

fn fake_inspector() -> Order {
    inspector(true, |_, _| None)
}

/// The same one, with a control that the map does not have, which is the one under the mouse.
fn fake_with_new_control() -> Order {
    inspector(true, |q, _| new_control(q))
}

fn new_control(q: &Json) -> Option<Told> {
    if q["member"] == "Showing" {
        return Some(if q["object"] == 15 { Told::Error("no existe") } else { Told::Ok(r#"{"value":"True","object":null}"#.into()) });
    }
    Some(match q["do"].as_str().unwrap() {
        "tree" if q["hidden"] != true => windows_with(r#",{"object":14,"class":"TEdit","name":"edNew","x":5,"y":36,"width":70,"height":20,"visible":true,"enabled":true,"children":[]},{"object":15,"class":"TLabel","name":"lbNew","visible":true,"enabled":true,"children":[]}"#),
        "at" => Told::Ok(r#"{"object":14}"#.into()),
        "members" if q["object"] == 14 => members_with("ClickButton"),
        "members" => usual(&serde_json::json!({"do": "members", "object": 20})),
        _ => return None,
    })
}

/// What the open program says of a control is offered where the code names it; when the list is asked for, also without the inspector.
#[test]
fn the_open_program_says_what_can_be_typed() {
    let mut s = Screen::new("live-offers");
    s.app.inspect_for_tests(fake_inspector);
    s.app.go_to("Tools.Broken", None);
    s.frame(vec![]);
    s.frame(vec![]);
    let place = s.app.script.as_ref().unwrap().text.find("lost").unwrap();
    s.app.script.as_mut().unwrap().go_for_tests(place);
    s.frame(vec![]);
    s.frame(vec![]);
    "Aliases.APP.FormA.Accept.".chars().for_each(|c| s.frame(vec![Event::Text(c.into())]));
    s.key(Key::Escape, Modifiers::NONE);
    let list = |s: &Screen| s.app.script.as_ref().unwrap().offered.as_ref().map_or(vec![], |o| o.all.list.iter().map(|o| (o.name.clone(), o.about.clone())).collect::<Vec<_>>());
    s.key(Key::Space, Modifiers::CTRL);
    let told = |s: &Screen| list(s).iter().any(|o| o.0 == "Caption" && o.1 == "TCaption");
    // Meanwhile, what its class seems to have.
    assert!(!told(&s) && list(&s).iter().any(|o| o.0 == "ClickButton"), "{:?}", list(&s));
    for _ in patience() {
        s.frame(vec![]);
        if told(&s) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(told(&s), "{:?} {:?}", list(&s), s.app.inspector_message());
    // It is let go at once, and what is known stays.
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.inspected().0 == 0 || !s.app.inspector_open());
}

#[test]
fn all_the_programs_are_browsed_and_several_controls_mapped() {
    use openguitest_studio::processes::Listed;
    let mut s = Screen::new("browse");
    s.app.inspect_for_tests(fake_inspector);
    s.click("First");
    s.click("Inspector");
    s.frame(vec![]);
    wait_for(&mut s, "FormA   TFormA");
    assert!(!s.sees("Sin ventanas"));
    let own = std::process::id();
    let one = |id: u32, name: &str, title: &str| Listed { id, name: name.into(), title: title.into(), seen: !title.is_empty() };
    s.app.programs_for_tests(vec![one(7, "notes.exe", "Shopping"), one(own, "itself.exe", "The editor"), one(9, "service.exe", "")]);
    s.click("Todos los programas");
    s.frame(vec![]);
    // The one of the suite goes first, with what it has. The editor does not look at itself.
    assert!(s.sees("notes   7   Shopping") && s.sees("FormA   TFormA") && !s.sees("service") && !s.sees("itself"), "{:?}", s.texts);
    s.click("Sin ventanas");
    assert!(s.sees("service   9"));
    s.click("notes   7   Shopping");
    // Nobody has that number.
    assert!(s.sees("ese programa ya no está"), "{:?}", s.texts);

    // What is inside a control goes to the map, but for what is already there.
    s.app.point_for_tests(1, 1);
    wait_for(&mut s, "Caption");
    let at = s.texts.iter().find(|t| t.0.starts_with("Panel1   TPanel")).unwrap().1.center();
    s.click_at(at);
    s.frame(vec![]);
    s.click("Mapear lo que tiene dentro…");
    s.frame(vec![]);
    assert!(s.sees("Mapear lo que Panel1 tiene dentro") && s.sees("Aliases.APP.FormA.Accept") && s.sees("Mapear 0"), "{:?}", s.texts);
    s.click("Cancelar");
    assert!(!s.sees("Mapear lo que Panel1 tiene dentro"));
}

/// From the inspector, Studio goes to the programs of the project, to the one that has just been added, that stands out for a moment.
#[test]
fn a_program_added_from_the_inspector_is_shown() {
    let mut s = Screen::new("tested");
    s.app.inspect_for_tests(fake_inspector);
    s.click("First");
    s.click("Inspector");
    s.frame(vec![]);
    wait_for(&mut s, "FormA   TFormA");
    let own = std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().replace('-', "_");
    s.app.choose_process(std::process::id());
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Añadir a TestedApps");
    s.frame(vec![]);
    let Some(Chosen::Extra(p, e)) = s.app.chosen.clone() else { panic!("{:?}", s.app.message) };
    let programs = &s.app.projects()[p].extras[e].entries;
    assert_eq!(programs[s.app.app_row].name, own);
    assert!(s.app.app_row + 1 == programs.len() && s.sees(&own), "{:?}", s.texts);
    assert!(s.app.message.as_ref().is_some_and(|m| m.0 && m.1.contains("TestedApps")), "{:?}", s.app.message);
    // A click takes a second here, and it fades from then on: from the beginning.
    let list = s.app.projects()[p].extras[e].path.clone();
    s.app.show_added_program(p, &list);
    s.frame(vec![]);
    s.frame(vec![]);
    assert_eq!(s.fresh, 1);
    s.time += 7.0;
    s.frame(vec![]);
    assert_eq!(s.fresh, 0);
}

/// A program takes the variable of Windows that says the most of its path. A fixed one that could have it says so, and is changed there.
#[test]
fn the_path_of_a_program_takes_a_variable() {
    let mut s = Screen::new("variables");
    let program = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join(r"NoSuchTree\app-3\Tree.exe");
    let list = s.app.session.add_program_to(0, &program).unwrap();
    let path = |s: &Screen, i: usize| s.app.session.programs(&list).unwrap()[i].whole.as_ref().unwrap().value.clone();
    let short = r"%LocalAppData%\NoSuchTree\app-3\Tree.exe";
    assert_eq!(path(&s, 0), short);
    s.app.session.add_program(&list, std::path::Path::new(r"C:\NoSuchFolder\a.exe")).unwrap();
    s.app.show_added_program(0, &list);
    s.frame(vec![]);
    s.frame(vec![]);
    // One that Windows does not have.
    let place = Place::AppPath(list.clone(), 1);
    s.app.session.set(&place, r"%NoSuchThing%\a.exe").unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("No definida en Windows: %NoSuchThing%"), "{:?}", s.texts);
    s.key(Key::Z, Modifiers::CTRL);
    s.frame(vec![]);
    let link = "Cambiar la ruta";
    assert!(path(&s, 1) == r"C:\NoSuchFolder\a.exe" && !s.sees(link));
    // A fixed one of before.
    let place = Place::AppPath(list.clone(), 1);
    s.app.session.set(&place, &program.display().to_string()).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    s.click(link);
    s.frame(vec![]);
    assert!(path(&s, 1) == short && !s.sees(link), "{:?}", s.app.message);
    s.key(Key::Z, Modifiers::CTRL);
    assert_eq!(path(&s, 1), program.display().to_string());
}

/// Below 500 there is nothing; at the left, a button that the map has; at the right, one that it does not have.
fn fake_to_aim() -> Order {
    inspector(true, |q, _| aimed(q))
}

fn aimed(q: &Json) -> Option<Told> {
    let button = |object: u32, name: &str| format!(r#"{{"object":{object},"area":[{object},20,30,40],"chain":[{{"name":"FormA","class":"TFormA"}},{{"name":"Panel1","class":"TPanel"}},{{"name":"{name}","class":"TButton"}}],"twin":false,"windowed":true}}"#);
    let at = |name: &str| q[name].as_i64().unwrap();
    Some(Told::Ok(match q["do"].as_str().unwrap() {
        "at" if at("y") > 500 => "null".into(),
        "at" if at("x") < 800 => button(12, "btnOk"),
        "at" => button(14, "btnNew"),
        "where" => r#"{"area":[5,6,70,20],"visible":true}"#.into(),
        _ => return None,
    }))
}

#[test]
fn the_object_of_a_step_is_chosen_by_dragging_the_target() {
    let mut s = Screen::new("aim");
    s.app.inspect_for_tests(fake_to_aim);
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    s.frame(vec![]);
    let object = |s: &Screen| {
        let (file, _) = s.app.test.clone().unwrap();
        s.app.session.test(&file).unwrap().step(&[1]).unwrap().field("Object").unwrap().value.clone()
    };
    let before = object(&s);
    let press = |s: &mut Screen, at: Pos2, pressed: bool| s.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    let drag = |s: &mut Screen, to: Pos2| {
        let at = s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", "Elegir arrastrando".to_string())))).unwrap().center();
        s.frame(vec![Event::PointerMoved(at)]);
        press(s, at, true);
        s.frame(vec![]);
        s.frame(vec![Event::PointerMoved(to)]);
        let seen = s.app.pointed_for_tests().len();
        for _ in patience() {
            s.frame(vec![]);
            if s.app.pointed_for_tests().len() > seen {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        press(s, to, false);
    };
    // Where there is nothing, everything stays as it was.
    drag(&mut s, Pos2::new(700.0, 700.0));
    wait_for(&mut s, "Ahí no hay ningún control");
    assert_eq!((object(&s), s.app.pointed_for_tests().last()), (before.clone(), Some(&None)));
    // One of the map, with its frame while it is dragged and when it is let go.
    drag(&mut s, Pos2::new(700.0, 300.0));
    wait_for(&mut s, "Aliases.APP.FormA.Accept");
    for _ in patience() {
        if object(&s) == "Aliases.APP.FormA.Accept" {
            break;
        }
        s.frame(vec![]);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(object(&s), "Aliases.APP.FormA.Accept");
    assert!(s.app.pointed_for_tests().iter().filter(|a| **a == Some([12, 20, 30, 40])).count() >= 2, "{:?}", s.app.pointed_for_tests());
    // One that it does not have enters with it, and both are undone at once.
    drag(&mut s, Pos2::new(900.0, 300.0));
    wait_for(&mut s, "añadido al mapa de nombres");
    assert_eq!(object(&s), "Aliases.APP.FormA.btnNew");
    s.key(Key::Z, Modifiers::CTRL);
    assert_eq!(object(&s), "Aliases.APP.FormA.Accept");
    // A click is not enough: it says how it is done.
    let at = s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", "Elegir arrastrando".to_string())))).unwrap().center();
    s.click_at(at);
    s.frame(vec![]);
    assert!(s.sees("Mantén pulsada la mira"), "{:?}", s.app.message);
    // The program is let go, as no tab needs it.
    assert!(!s.app.inspector_open());
}

/// As `fake_to_aim`, and it says once what has been done with it.
fn fake_to_record() -> Order {
    inspector(true, |q, memory| {
        const NOTHING: &str = r#"{"steps":[],"missed":null}"#;
        let at = |name: &str| format!(r#"{{"object":12,"area":null,"chain":[{{"name":"FormA","class":"TFormA"}},{{"name":"Panel1","class":"TPanel"}},{{"name":"{name}","class":"TButton"}}],"twin":false,"windowed":true}}"#);
        Some(Told::Ok(match q["do"].as_str().unwrap() {
            "record" => {
                memory.remove("recorded");
                NOTHING.into()
            }
            "recorded" => {
                let times = memory.entry("recorded").or_default();
                *times += 1;
                match times {
                    1 => {
                        let steps = [
                            format!(r#"{{"step":"write","args":[["Text","a & b"]],"at":{}}}"#, at("btnNew")), format!(r#"{{"step":"cell","args":[["Row",3],["Column",1]],"at":{}}}"#, at("btnOk")),
                            format!(r#"{{"step":"check-box","args":[["State",0]],"at":{}}}"#, at("btnOk")), format!(r#"{{"step":"button","args":[],"at":{}}}"#, at("btnOk")),
                        ].join(",");
                        format!(r#"{{"steps":[{steps}],"missed":null}}"#)
                    }
                    2 => r#"{"steps":[],"missed":"un clic"}"#.into(),
                    _ => NOTHING.into(),
                }
            }
            _ => return aimed(q),
        }))
    })
}

/// With a script open, it is a new routine at its end, in its language, that is written all at once.
#[test]
fn what_is_done_with_the_program_becomes_a_routine() {
    let mut s = Screen::new("record-code");
    s.app.inspect_for_tests(fake_to_record);
    let file = s.app.session.suite.as_ref().unwrap().projects[0].scripts.iter().find(|x| x.name == "Tools").unwrap().path.clone();
    s.app.show_script(0, &file);
    s.frame(vec![]);
    let text = |s: &Screen| s.app.session.script_text(&file).unwrap();
    let before = text(&s);
    s.click("Grabar");
    wait_for_a_moment(&mut s, "Usa el programa");
    wait_for(&mut s, "4 pasos grabados");
    s.click("Comentario");
    s.frame(vec![Event::Text("Hasta aquí".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    s.click("Quitar el paso 2");
    s.frame(vec![]);
    // Nothing is written until the end.
    assert_eq!(text(&s), before);
    s.click("Parar");
    wait_for(&mut s, "Grabado en la rutina Test1: 4 pasos");
    let now = text(&s);
    let end = if before.contains("\r\n") { "\r\n" } else { "\n" };
    let body = ["  Aliases.APP.FormA.btnNew.SetText('a & b');", "  Aliases.APP.FormA.Accept.ClickButton(cbUnchecked);", "  Aliases.APP.FormA.Accept.ClickButton;", "  // Hasta aquí"].join(end);
    assert_eq!(now, format!("{}{end}{end}procedure Test1;{end}begin{end}{body}{end}end;{end}", before.trim_end()), "{:?}", s.app.message);
    assert_eq!(s.app.script.as_ref().unwrap().text, now);
    // In one go, it goes away.
    s.key(Key::Z, Modifiers::CTRL);
    s.frame(vec![]);
    assert_eq!(text(&s), before);
}

#[test]
fn what_is_done_with_the_program_becomes_steps() {
    let mut s = Screen::new("record");
    s.app.inspect_for_tests(fake_to_record);
    s.click("First");
    let file = s.dir.join(FILES[3].0);
    let steps = |s: &Screen| s.app.session.test(&file).unwrap().steps.iter().map(|x| describe::plain(&describe::step(x))).collect::<Vec<_>>();
    let before = steps(&s);
    s.app.step = Some(vec![0]);
    s.frame(vec![]);
    s.click("Grabar");
    wait_for_a_moment(&mut s, "Usa el programa");
    for _ in patience() {
        s.frame(vec![]);
        if steps(&s).len() == before.len() + 4 && s.sees("No se ha podido grabar un clic") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let all = s.app.session.test(&file).unwrap().clone();
    assert_eq!(all.steps.len(), before.len() + 4, "{:?} {:?}", steps(&s), s.texts);
    let value = |i: usize, name: &str| all.steps[i].field(name).unwrap().value.clone();
    // The one that the map did not have has entered in it.
    assert_eq!((value(1, "Object").as_str(), value(1, "Text").as_str()), ("Aliases.APP.FormA.btnNew", "a & b"));
    assert_eq!((value(2, "Object").as_str(), value(2, "Row").as_str(), value(2, "Column").as_str()), ("Aliases.APP.FormA.Accept", "3", "1"));
    assert_eq!(value(3, "State"), "cbUnchecked");
    assert!(matches!(&all.steps[4].kind, Kind::Action { method, .. } if method == "ClickButton") && s.app.step == Some(vec![4]));
    // A comment, after the last one.
    s.click("Comentario");
    s.frame(vec![Event::Text("Hasta aquí".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert!(s.app.session.test(&file).unwrap().steps.len() == before.len() + 5, "{:?}", s.texts.iter().rev().take(14).collect::<Vec<_>>());
    assert_eq!(s.app.session.test(&file).unwrap().steps[5].fields[0].value, "Hasta aquí");
    // In several lines, and in one in the list.
    s.click("Comentario");
    s.frame(vec![Event::Text("Una".into())]);
    s.key(Key::Enter, Modifiers::SHIFT);
    s.frame(vec![Event::Text("y dos".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(s.app.session.test(&file).unwrap().steps[6].fields[0].value, "Una\r\ny dos");
    assert!(s.sees("6 pasos grabados") && s.sees("Una · y dos"), "{:?}", s.texts);
    s.click("Quitar el paso 6");
    // Each one says what it does and can be taken out, the last one or another.
    assert!(s.sees("5 pasos grabados") && s.sees("Hasta aquí"), "{:?}", s.texts);
    let left = |s: &Screen| s.app.session.test(&file).unwrap().steps.iter().skip(1).map(|x| x.fields.iter().map(|f| f.value.clone()).collect::<Vec<_>>().join("|")).collect::<Vec<_>>();
    let mut wanted = left(&s);
    s.click("Quitar el paso 2");
    wanted.remove(1);
    assert_eq!(left(&s), wanted);
    s.click("Quitar el paso 4");
    wanted.remove(3);
    assert_eq!(left(&s), wanted);
    assert!(s.sees("3 pasos grabados") && s.app.step == Some(vec![3]), "{:?}", s.texts);
    // What is undone in the editor comes back to the list, what is taken out there leaves it, and the next one goes after them.
    s.app.session.undo();
    s.frame(vec![]);
    s.app.session.undo();
    s.frame(vec![]);
    s.app.session.remove_steps(&file, &Steps { parent: vec![], range: 1..2 }).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    wanted = left(&s);
    s.click("Comentario");
    s.frame(vec![Event::Text("Otro".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert!(s.sees("5 pasos grabados"), "{:?}", s.texts);
    wanted.push("Otro".into());
    assert_eq!(left(&s), wanted);
    // More than those that fit: only the last ones are seen.
    for i in 0..8 {
        s.click("Comentario");
        s.frame(vec![Event::Text(format!("Nota {i}"))]);
        s.key(Key::Enter, Modifiers::NONE);
    }
    s.frame(vec![]);
    assert!(s.sees("13 pasos grabados · los 10 últimos:"), "{:?}", s.texts);
    // The editor goes away while it is recorded, and comes back.
    assert_eq!(s.orders.iter().filter(|o| matches!(o, egui::ViewportCommand::Minimized(_))).collect::<Vec<_>>(), [&egui::ViewportCommand::Minimized(true)]);
    s.click("Parar");
    wait_for(&mut s, "Grabado: 13 pasos");
    // They stand out for a moment, and only they.
    s.frame(vec![]);
    assert_eq!((s.fresh, s.app.session.test(&file).unwrap().steps.len()), (13, before.len() + 13));
    s.time += 7.0;
    s.frame(vec![]);
    assert_eq!(s.fresh, 0);
    assert!(!s.app.recording() && s.orders.ends_with(&[egui::ViewportCommand::Minimized(false), egui::ViewportCommand::Focus]), "{:?}", s.orders);
}

/// It only says something when the next click was going to be a check.
fn fake_to_check() -> Order {
    inspector(true, |q, memory| {
        const NOTHING: &str = r#"{"steps":[],"missed":null}"#;
        const AT: &str = r#"{"object":12,"area":null,"chain":[{"name":"FormA","class":"TFormA"},{"name":"Panel1","class":"TPanel"},{"name":"btnOk","class":"TButton"}],"twin":false,"windowed":true}"#;
        const FORM: &str = r#"{"object":10,"area":null,"chain":[{"name":"FormA","class":"TFormA"}],"twin":false,"windowed":true}"#;
        Some(Told::Ok(match q["do"].as_str().unwrap() {
            "record" => {
                memory.insert("check", usize::from(q["check"] == true));
                NOTHING.into()
            }
            "recorded" if memory.insert("check", 0) == Some(1) => format!(r#"{{"steps":[{{"step":"check-property","args":[["Property","VisibleOnScreen"],["Value",true]],"at":{AT}}},{{"step":"main-menu","args":[["Item","File|It's"]],"at":{FORM}}}],"missed":null}}"#),
            "recorded" => NOTHING.into(),
            _ => return aimed(q),
        }))
    })
}

/// In TestComplete `ClickButton` takes no state there: the step is of code. In the others it goes on being the one of the boxes.
#[test]
fn a_box_of_winforms_is_checked_by_its_state() {
    let mut s = Screen::new("forms-box");
    s.click("First");
    let c = |class: &str, name: &str| openguitest_studio::mapping::Control { class: class.into(), name: name.into() };
    let chain = [c("Window:WindowsForms10.Window.8.*|WinForms:MainForm", "Title"), c("UIA:WinForm/WindowsForms10.BUTTON.*/casilla/window|WinForms:vip", "VIP")];
    let (alias, ..) = s.app.session.map_control(0, Some("app"), &chain, None).unwrap();
    assert_eq!(alias, "Aliases.APP.MainForm.vip");
    assert!(s.app.session.is_forms(0, &alias) && !s.app.session.is_forms(0, "Aliases.APP.FormA.Accept"));
    let step = |s: &Screen, of: &str| s.app.new_step("check-box", &steps::Near { object: Some(of.into()), ..Default::default() }).unwrap();
    assert!(step(&s, &alias).contains("CodeExpression=\"Aliases.APP.MainForm.vip.wState := cbChecked;\""));
    assert!(step(&s, "Aliases.APP.FormA.Accept").contains("Action=\"ClickButton\""));
}

#[test]
fn a_check_and_a_main_menu_are_recorded() {
    let mut s = Screen::new("check");
    s.app.inspect_for_tests(fake_to_check);
    s.click("First");
    let file = s.dir.join(FILES[3].0);
    let before = s.app.session.test(&file).unwrap().steps.len();
    s.app.step = Some(vec![before - 1]);
    s.frame(vec![]);
    s.click("Grabar");
    wait_for(&mut s, "Usa el programa");
    s.click("Comprobar");
    s.frame(vec![]);
    assert!(s.sees("Pulsa en lo que quieras comprobar"), "{:?}", s.texts);
    wait_for(&mut s, "2 pasos grabados");
    // The next click is again of the program.
    assert!(!s.sees("Pulsa en lo que quieras comprobar"));
    let all = s.app.session.test(&file).unwrap().clone();
    let value = |i: usize, name: &str| all.steps[before + i].field(name).unwrap().value.clone();
    assert_eq!((value(0, "Object").as_str(), value(0, "Property").as_str(), value(0, "Value").as_str()), ("Aliases.APP.FormA.Accept", "VisibleOnScreen", "True"));
    assert_eq!((&all.steps[before + 1].kind, all.steps[before + 1].fields[0].value.as_str()), (&Kind::Code, "Aliases.APP.FormA.MainMenu.Click('File|It''s');"));
}

#[test]
fn the_object_of_a_step_is_pointed_at_on_the_screen() {
    let mut s = Screen::new("light");
    s.app.inspect_for_tests(fake_to_aim);
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    s.frame(vec![]);
    let place = Place::Step(s.app.test.clone().unwrap().0, vec![1], 0);
    let see = |s: &mut Screen, what| s.app.run(&s.ctx.clone(), steps_ui::Action::Object(what));
    // What is more than the map has is left out.
    s.app.session.set(&place, "Aliases.APP.FormA.Accept.Font").unwrap();
    s.app.step = Some(vec![1]);
    see(&mut s, steps_ui::See::Light);
    for _ in patience() {
        s.frame(vec![]);
        if !s.app.pointed_for_tests().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(s.app.pointed_for_tests(), [Some([5, 6, 70, 20])], "{:?}", s.app.message);
    assert_eq!(s.app.message, Some((true, "Aliases.APP.FormA.Accept, que es lo que se encuentra de Aliases.APP.FormA.Accept.Font".into())));
    // One whose window is not open.
    s.app.session.set(&place, "Aliases.APP.FormB.btn").unwrap();
    see(&mut s, steps_ui::See::Light);
    wait_for(&mut s, "Aliases.APP.FormB.btn no se ve ahora en la aplicación");
    s.app.session.set(&place, "Nothing.Like.This").unwrap();
    see(&mut s, steps_ui::See::Light);
    assert!(s.app.message.as_ref().is_some_and(|m| m.1.contains("no tiene Nothing.Like.This")), "{:?}", s.app.message);
    // And with its properties, in the inspector.
    s.app.session.set(&place, "Aliases.APP.FormA.Accept").unwrap();
    see(&mut s, steps_ui::See::InProgram);
    wait_for(&mut s, "Caption");
    assert!(s.sees("btnOk   TButton") && s.sees("Resaltar") && s.sees("Arrastrar"));
    let seen = s.app.pointed_for_tests().len();
    s.click("Resaltar");
    for _ in patience() {
        s.frame(vec![]);
        if s.app.pointed_for_tests().len() > seen {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(s.app.pointed_for_tests().last(), Some(&Some([5, 6, 70, 20])));
}

#[test]
fn the_controls_of_an_open_program_are_inspected() {
    let mut s = Screen::new("live");
    s.app.inspect_for_tests(fake_inspector);
    s.click("First");
    s.click("Esperar 2 s");
    s.click("Inspector");
    s.frame(vec![]);
    wait_for_a_moment(&mut s, "La aplicación está ocupada: se vuelve a intentar…");
    wait_for(&mut s, "FormA   TFormA");
    assert!(!s.sees("La aplicación está ocupada"));
    // As when the mouse is over the button: its containers open.
    s.app.point_for_tests(1, 1);
    wait_for(&mut s, "Caption");
    assert!(s.sees("btnOk   TButton") && s.sees("Aliases.APP.FormA.Accept") && s.sees("TButton · 70×20 en 5, 6"), "{:?}", s.texts);
    let of = |s: &Screen, t: &str| s.texts.iter().rev().find(|(x, _)| x.starts_with(t)).unwrap_or_else(|| panic!("{t}")).1.center();
    wait_for(&mut s, "wState");
    // What a test seldom needs is not there until it is asked for.
    assert!(s.sees("Valores para los tests") && !s.sees("Font") && !s.sees("ClickButton"));
    s.click("Todo");
    s.frame(vec![]);
    // Into the font and back.
    let at = of(&s, "Font");
    s.click_at(at);
    wait_for(&mut s, "Size");
    s.click("Volver al control");
    wait_for(&mut s, "Caption");
    // A check with the value it has now.
    let at = of(&s, "Caption");
    s.frame(vec![Event::PointerMoved(at)]);
    for pressed in [true, false] {
        s.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
    }
    s.frame(vec![]);
    s.click("Comprobar este valor en el test");
    s.frame(vec![]);
    // Its names, one of them as a script would write it, and its methods apart: first, what the tests do with it.
    assert!(s.sees("Cómo se llama") && s.sees("Sys.Process('APP').VCLObject('FormA').VCLObject('Panel1').VCLObject('btnOk')"), "{:?}", s.texts);
    s.click("Métodos");
    s.frame(vec![]);
    s.frame(vec![]);
    let y = |s: &Screen, t: &str| s.texts.iter().find(|x| x.0.starts_with(t)).unwrap_or_else(|| panic!("{t} is not among {:?}", s.texts)).1.top();
    assert!(y(&s, "Acciones de los tests") < y(&s, "ClickButton") && y(&s, "ClickButton") < y(&s, "Métodos de TButton") && !s.sees("wState"));
    s.click("Métodos de TButton   1");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("ClickButton") && !s.texts.iter().any(|x| x.0 == "Click"), "{:?}", s.texts);
    s.click("Propiedades");
    // The small window, that goes on with the test in front.
    s.click("Inspector aparte");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.spying());
    // It has a tab of its own, and the test keeps the one it had.
    assert_eq!(s.app.tabs_for_tests(), ["First", "*Inspector de objetos"]);
    assert!(s.sees("Conectado con ") || s.texts.iter().any(|t| t.0.starts_with("Conectado con")), "{:?}", s.texts);
    s.click("en First");
    s.frame(vec![]);
    assert_eq!(told(&s), ["Esperar 2 s", "Comprobar que Caption de Accept (FormA) es igual a «OK»"]);
    assert_eq!(s.app.step, Some(vec![1]));
    // Here it is drawn inside the other one, over the bar.
    s.app.toggle_spy();
    s.frame(vec![]);
    // Coming back, everything is as it was; the program is let go with the tab.
    s.click("Inspector");
    s.frame(vec![]);
    assert!(s.sees("btnOk   TButton") && s.sees("Aliases.APP.FormA.Accept"), "{:?}", s.texts);
    s.click("Mapa de nombres");
    s.frame(vec![]);
    assert!(s.app.tabs_for_tests().contains(&"*Map".into()) && s.sees("5 objetos de P"), "{:?}", s.app.tabs_for_tests());
    // On the same object, and back to another one that is looked for in the program.
    assert!(s.texts.iter().filter(|t| t.0 == "Aliases.APP.FormA.Accept").count() == 1, "{:?}", s.texts);
    s.click("FormA");
    s.frame(vec![]);
    s.click("Aplicación abierta");
    s.frame(vec![]);
    wait_for(&mut s, "TFormA · ");
    assert!(s.sees("btnOk   TButton") && !s.sees("sin mapear   TButton"));
    for _ in 0..2 {
        s.key(Key::W, Modifiers::CTRL);
    }
    s.frame(vec![]);
    assert!(!s.app.inspector_open() || s.app.tabs_for_tests().len() == 1, "{:?}", s.app.tabs_for_tests());
}

#[test]
fn the_controls_are_read_again_when_the_windows_change() {
    let mut s = Screen::new("changes");
    // From the third time, with another window.
    s.app.inspect_for_tests(|| inspector(false, |q, memory| {
        if q["do"] != "tree" {
            return None;
        }
        let times = memory.entry("trees").or_default();
        *times += 1;
        (*times >= 2).then(|| Told::Ok(format!(r#"[{{"object":10,"class":"TFormA","name":"FormA","visible":true,"enabled":true,"children":[]}},{{"object":50,"class":"TFormNew","name":"New{times}","visible":true,"enabled":true,"children":[]}}]"#)))
    }));
    s.click("Inspector");
    s.frame(vec![]);
    wait_for(&mut s, "FormA   TFormA");
    let rest = |s: &mut Screen| for _ in 0..25 {
        s.frame(vec![]);
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    rest(&mut s);
    assert!(!s.sees("TFormNew"));
    s.app.change_for_tests(1);
    wait_for(&mut s, "New2   TFormNew");
    // Once for each change.
    rest(&mut s);
    assert!(s.sees("New2   TFormNew"), "{:?}", s.texts);
}

/// What is in the panel of the chosen step, whose list has to be unfolded with a click on its value.
fn choose_in(s: &mut Screen, list: &str, item: &str) {
    let at = s.texts.iter().find(|t| t.0 == list && t.1.left() > 1180.0).unwrap_or_else(|| panic!("{list} is not in the form: {:?}", s.texts)).1.center();
    s.click_at(at);
    s.frame(vec![]);
    s.frame(vec![]);
    let at = s.texts.iter().rev().find(|t| t.0 == item || t.0.starts_with(&format!("{item}   ·"))).unwrap_or_else(|| panic!("{item} is not among {:?}", s.texts)).1.center();
    s.click_at(at);
    s.frame(vec![]);
    s.frame(vec![]);
}

#[test]
fn a_step_is_changed_in_its_form() {
    let mut s = Screen::new("form");
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    let file = s.app.test.clone().unwrap().0;
    s.app.session.set(&Place::Step(file.clone(), vec![1], 0), "Aliases.APP.FormA.Accept").unwrap();
    s.app.session.set(&Place::Step(file.clone(), vec![1], 1), "17").unwrap();
    s.app.session.set_wait(&file, &[1], "5000").unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(["Tipo de acción", "On-Screen Action", "Objeto", "Operación", "Valores"].iter().all(|t| s.sees(t)), "{:?}", s.texts);
    let step = |s: &Screen| s.app.session.test(&file).unwrap().step(&[1]).unwrap().clone();
    // The bar has the same names: those of the form are painted later.
    choose_in(&mut s, "Click", "DblClick");
    let now = step(&s);
    assert!(matches!(&now.kind, Kind::Action { method, .. } if method == "DblClick"), "{:?}", s.app.message);
    assert_eq!((now.field("ClientX").unwrap().value.as_str(), now.field("Object").unwrap().value.as_str(), now.wait.as_deref()), ("17", "Aliases.APP.FormA.Accept", Some("5000")));
    // Another kind, that has an object too: it is the same one.
    choose_in(&mut s, "On-Screen Action", "Property Checkpoint");
    let now = step(&s);
    assert!(now.kind == Kind::CheckProperty && now.field("Object").unwrap().value == "Aliases.APP.FormA.Accept" && now.wait.as_deref() == Some("5000"), "{now:?}");
    assert!(!s.sees("Operación") || s.texts.iter().filter(|t| t.0 == "Operación").count() == 1, "only the name of the column");
    // One that has none: the form is another.
    choose_in(&mut s, "Property Checkpoint", "Comment");
    assert!(step(&s).kind == Kind::Comment && s.sees("Texto") && !s.sees("Espera al objeto"), "{:?}", s.texts);
    for _ in 0..3 {
        s.key(Key::Z, Modifiers::CTRL);
    }
    assert!(matches!(step(&s).kind, Kind::Action { method, .. } if method == "Click"));
    // With steps inside, only one that can have them.
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("group"));
    let group = s.app.step.clone().unwrap();
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("delay"));
    s.app.step = Some(group.clone());
    s.frame(vec![]);
    s.frame(vec![]);
    choose_in(&mut s, "Group", "Delay");
    assert!(s.app.message.as_ref().is_some_and(|m| !m.0 && m.1.contains("tiene otros pasos dentro")), "{:?}", s.app.message);
    choose_in(&mut s, "Group", "While Loop");
    let now = s.app.session.test(&file).unwrap().step(&group).unwrap().clone();
    assert!(now.kind == Kind::While && now.children.len() == 1, "{now:?}");
}

#[test]
fn an_operation_is_dragged_from_the_bar_to_its_place() {
    let mut s = Screen::new("palette");
    s.app.recent.no_palette = false;
    s.click("First");
    for id in ["comment", "group"] {
        s.app.run(&s.ctx.clone(), steps_ui::Action::Add(id));
    }
    let file = s.app.test.clone().unwrap().0;
    s.frame(vec![]);
    s.frame(vec![]);
    let kinds = |s: &Screen| s.app.session.test(&file).unwrap().steps.iter().map(|x| x.kind.clone()).collect::<Vec<_>>();
    let before = kinds(&s);
    // One of each kind: what it does is chosen later in the step, or looked for by its name.
    assert!(s.sees("On-Screen Action") && s.sees("Frequently Used") && !s.sees("Go to Label") && !s.sees("SetText") && !s.sees("Log Warning"), "{:?}", s.texts);
    // In groups that fold, as in TestComplete.
    let first = |s: &Screen| {
        let top = s.texts.iter().find(|t| t.0 == "Frequently Used").unwrap().1.bottom();
        let end = s.texts.iter().find(|t| t.0 == "Test Actions").unwrap().1.top();
        let mut all: Vec<_> = s.texts.iter().filter(|t| t.1.left() > 290.0 && t.1.left() < 420.0 && t.0.is_ascii() && t.1.top() > top && t.1.bottom() < end).collect();
        all.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
        all.iter().map(|t| t.0.clone()).collect::<Vec<_>>()
    };
    // Always ten: the last ones that were used go first.
    assert!(first(&s).len() == 10 && first(&s)[..2] == ["Group", "Comment"], "{:?}", first(&s));
    assert!(s.sees("Test Actions") && s.sees("Statements") && s.sees("Excel") && !s.sees("Excel - Read Value"), "{:?}", s.texts);
    assert!(!s.sees("Append Log Folder"));
    // In a suite without steps nothing is known to be used: the actions are open.
    let open = |s: &Screen, known: bool| {
        let folded = s.app.folded_operations(known);
        ["Frequently Used", "Test Actions", "Logging"].map(|g| !folded.iter().any(|f| f == g))
    };
    assert_eq!((open(&s, true), open(&s, false)), ([true, false, false], [false, true, false]));
    for group in ["Logging", "Miscellaneous", "Test Actions", "Test Actions"] {
        s.click(group);
        s.frame(vec![]);
    }
    assert!(s.sees("Append Log Folder") && s.sees("Delay") && !s.sees("Go to Label") && s.app.recent.folded_operations.as_ref().unwrap().join(",") == "Checkpoints,Statements,Performance,Data Access,Excel,Test Actions", "{:?}", s.app.recent.folded_operations);
    // It would not be seen below the others.
    s.click("Logging");
    s.frame(vec![]);
    s.click("Excel");
    s.frame(vec![]);
    assert!(s.sees("Excel - Read Value"));
    s.app.palette_search = "settext".into();
    s.frame(vec![]);
    assert!(s.sees("SetText") && !s.sees("Menu Action"));
    s.app.palette_search.clear();
    s.frame(vec![]);
    // The rows of the test are at the right of the bar.
    let row = |s: &Screen, n: &str| s.texts.iter().find(|t| t.0 == n && t.1.left() > 500.0 && t.1.left() < 700.0).unwrap_or_else(|| panic!("{n}: {:?}", s.texts)).1;
    let button = |s: &mut Screen, at: Pos2, pressed: bool| s.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    let drag = |s: &mut Screen, what: &str, to: Pos2| {
        let from = s.texts.iter().rev().find(|t| t.0 == what && t.1.left() < 520.0 && t.1.left() > 300.0).unwrap_or_else(|| panic!("{what}: {:?}", s.texts)).1.center();
        s.frame(vec![Event::PointerMoved(from)]);
        button(s, from, true);
        s.frame(vec![Event::PointerMoved(from + vec2(12.0, 0.0))]);
        s.frame(vec![Event::PointerMoved(to)]);
        s.frame(vec![]);
        // Its name goes with the mouse, in one line.
        let name = s.texts.iter().rev().find(|t| t.0 == what).unwrap().1;
        assert!(name.left() > to.x && name.height() < 20.0, "{what}: {name:?}");
        button(s, to, false);
        s.frame(vec![]);
        s.frame(vec![]);
    };
    // Between the first one and the second one.
    let first = row(&s, "1");
    drag(&mut s, "Delay", Pos2::new(900.0, first.center().y + 8.0));
    let now = kinds(&s);
    assert!(now.len() == before.len() + 1 && now[1] == Kind::Delay && now[2..] == before[1..], "{now:?} {:?}", s.app.message);
    assert_eq!(s.app.step, Some(vec![1]));
    // Below all of them, and out of the test, where nothing happens.
    drag(&mut s, "On-Screen Action", Pos2::new(900.0, 700.0));
    assert!(matches!(kinds(&s).last(), Some(Kind::Action { .. })) && kinds(&s).len() == before.len() + 2, "{:?}", kinds(&s));
    drag(&mut s, "On-Screen Action", Pos2::new(1400.0, 300.0));
    assert_eq!(kinds(&s).len(), before.len() + 2);
    // Nor over the bar itself, below the last step.
    drag(&mut s, "On-Screen Action", Pos2::new(400.0, 700.0));
    assert_eq!(kinds(&s).len(), before.len() + 2);
    // One that asks first goes to the same place.
    s.app.session.create_test(0, "Other", &s.dir.join("P/K"), None, None).unwrap();
    let first = row(&s, "1");
    drag(&mut s, "Run Keyword Test", Pos2::new(900.0, first.center().y - 8.0));
    assert!(s.sees("Hacer otro test"));
    let at = s.texts.iter().rev().find(|t| t.0 == "Other").unwrap().1.center();
    s.click_at(at);
    s.frame(vec![]);
    assert!(matches!(&kinds(&s)[0], Kind::Keyword(n) if n == "Other"), "{:?}", kinds(&s));
}

#[test]
fn an_object_is_chosen_in_its_tree() {
    let mut s = Screen::new("tree");
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    let file = s.app.test.clone().unwrap().0;
    let place = Place::Step(file.clone(), vec![1], 0);
    s.app.session.set(&place, "Aliases.APP.FormA.Accept").unwrap();
    let object = |s: &Screen| s.app.session.test(&file).unwrap().step(&[1]).unwrap().field("Object").unwrap().value.clone();
    let open = |s: &mut Screen| {
        s.app.picker = Some(Picker::new(Choice::Object(place.clone())));
        // Until it is in its place.
        (0..4).for_each(|_| s.frame(vec![]));
    };
    open(&mut s);
    // Unfolded down to the one that it has, and nothing else.
    assert!(s.sees("Elegir el objeto") && s.texts.iter().any(|t| t.0 == "Accept") && s.texts.iter().any(|t| t.0 == "FormB") && !s.texts.iter().any(|t| t.0 == "btn"), "{:?}", s.texts);
    s.click("FormB");
    s.frame(vec![]);
    assert_eq!(s.app.picker.as_ref().map(|p| p.text.as_str()), Some("Aliases.APP.FormB"));
    s.click("Aceptar");
    s.frame(vec![]);
    assert_eq!(object(&s), "Aliases.APP.FormB", "{:?}", s.app.message);
    // Written, and with Enter.
    open(&mut s);
    s.frame(vec![Event::Text("formb btn".into())]);
    s.frame(vec![]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert_eq!(object(&s), "Aliases.APP.FormB.btn");
    open(&mut s);
    s.click("Cancelar");
    s.frame(vec![]);
    assert!(s.app.picker.is_none() && object(&s) == "Aliases.APP.FormB.btn");
}

#[test]
fn several_programs_are_inspected_at_once() {
    let mut s = Screen::new("several");
    // The other one is in the map too, with a window that is called as one of the first.
    let map = s.dir.join("P/Map.tcNM");
    let text = FILES[4].1.replace("\r\n", "\n");
    let own = |tag: &str, value: &str| format!("<Properties><Property Name=\"{tag}\"><Value Value=\"{value}\" /></Property></Properties>");
    let real = format!("<Child Name=\"Tool\" Key=\"{{8}}\">{}<Children><Child Name=\"FormA\" Key=\"{{9}}\">{}</Child></Children></Child>\n", own("ProcessName", "Tool"), own("ObjectIdentifier", "FormA"));
    let text = text.replacen("\t\t\t\t\t<Child Name=\"APP\" Key", &format!("{real}\t\t\t\t\t<Child Name=\"APP\" Key"), 1)
        .replacen("\t\t<Child Name=\"APP\" Owner", "\t\t<Child Name=\"Tool\" Owner=\"{8}\"><Child Name=\"FormA\" Owner=\"{9}\" /></Child>\n\t\t<Child Name=\"APP\" Owner", 1);
    std::fs::write(&map, text).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.inspect_for_tests(fake_with_new_control);
    // It is busy at the beginning, and goes away when it is asked for the members of its button.
    s.app.second_for_tests("Tool", || inspector(true, |q, _| (q["do"] == "members" && q["object"] == 12).then_some(Told::Gone)));
    s.click("Inspector");
    s.frame(vec![]);
    wait_for(&mut s, "Conectado con APP, Tool");
    for _ in patience() {
        s.frame(vec![]);
        if s.texts.iter().filter(|t| t.0.starts_with("FormA   TFormA")).count() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let rows = |s: &Screen, t: &str| s.texts.iter().filter(|x| x.0.starts_with(t)).map(|x| x.1.center()).collect::<Vec<_>>();
    // A branch for each one, and each window with its name.
    let (forms, tool) = (rows(&s, "FormA   TFormA"), rows(&s, "Tool")[0]);
    assert!(forms.len() == 2 && forms[0].y < tool.y && tool.y < forms[1].y, "{:?}", s.texts);
    s.click_at(forms[1]);
    s.frame(vec![]);
    assert!(s.sees("Aliases.Tool.FormA") && !s.sees("Aliases.APP.FormA"), "{:?}", s.texts);
    s.click_at(forms[0]);
    s.frame(vec![]);
    assert!(s.sees("Aliases.APP.FormA") && !s.sees("Aliases.Tool.FormA"));
    // From the map, to the one of its program.
    s.app.light(&s.ctx.clone(), 0, "Aliases.Tool.FormA", inspect_ui::Seek::Choose);
    for _ in patience() {
        s.frame(vec![]);
        if s.sees("Aliases.Tool.FormA") && !s.app.aiming_for_tests() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(s.sees("Aliases.Tool.FormA") && !s.sees("Aliases.APP.FormA"), "{:?}", s.texts);
    // One goes away, and the other stays.
    assert!(s.app.choose_by_name_in_tests(1, "btnOk"));
    for _ in patience() {
        s.frame(vec![]);
        if !s.sees("Tool") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(s.sees("Conectado con APP") && !s.sees("Conectado con APP, Tool") && rows(&s, "FormA   TFormA").len() == 1, "{:?}", s.texts);
}

#[test]
fn a_control_enters_in_the_map_with_its_step() {
    let mut s = Screen::new("newcontrol");
    let before = everything(&s.dir);
    s.app.inspect_for_tests(fake_with_new_control);
    s.click("First");
    s.click("Esperar 2 s");
    s.click("Inspector");
    s.frame(vec![]);
    wait_for(&mut s, "FormA   TFormA");
    // Also when what was read does not have it yet.
    s.app.keep_for_tests(1, 1);
    wait_for(&mut s, "edNew   TEdit");
    assert!(s.sees("sin mapear"));
    // The panel is in the map without an alias of its own: it is left out.
    wait_for(&mut s, "Aliases.APP.FormA.edNew");
    assert!(s.sees("se añade solo al crear un paso"));
    s.click("Añadir paso con él");
    s.frame(vec![]);
    s.click("On-Screen Action");
    s.frame(vec![]);
    assert!(s.sees("y el control al mapa de nombres") && !s.sees("se añade solo al crear un paso"), "{:?}", s.app.inspector_message());
    s.click("en First");
    s.frame(vec![]);
    assert_eq!(told(&s).len(), 2);
    // Both of them in the disk, and both of them undone at once.
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(4).contains("<Value Value=\"edNew\" />") && s.file(3).contains("Aliases.APP.FormA.edNew"), "{:?}", s.app.message);
    s.key(Key::Z, Modifiers::CTRL);
    assert!(!s.app.session.can_undo());
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
}

#[test]
fn the_map_is_updated_with_the_open_program() {
    let mut s = Screen::new("updatemap");
    let before = everything(&s.dir);
    s.app.inspect_for_tests(fake_with_new_control);
    s.app.go_to("@P/Map", None);
    s.frame(vec![]);
    assert!(s.sees("5 objetos de P"));
    s.click("Actualizar con la aplicación abierta");
    wait_for(&mut s, "2 controles que el mapa no tiene");
    assert!(s.sees("edNew   TEdit") && s.sees("nuevo") && s.sees("FormA   TFormA"), "{:?}", s.texts);
    // The label, not marked at first, has no window: in the map it is in the form, and not in the panel.
    assert!(s.sees("Actualizar 1 control") && s.sees("lbNew   TLabel"));
    s.click("Todos");
    s.click("Actualizar 2 controles");
    s.frame(vec![]);
    assert!(s.sees("7 objetos de P") && s.sees("Mapa actualizado: 2 controles"), "{:?}", s.app.inspector_message());
    // Now it is up to date.
    s.click("Actualizar con la aplicación abierta");
    wait_for(&mut s, "El mapa está al día");
    s.key(Key::S, Modifiers::CTRL);
    let depth = |name: &str| s.file(4).lines().find(|l| l.contains(&format!("<Child Name=\"{name}\" Key="))).unwrap().matches('\t').count();
    assert_eq!((depth("edNew"), depth("lbNew")), (depth("Panel") + 2, depth("Panel")));
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
}

/// The same one, where the button is a grid: with these rows, as JSON.
fn grid(q: &Json, rows: &str) -> Option<Told> {
    Some(match q["do"].as_str().unwrap() {
        "members" if q["object"] == 12 => members_with("wRowCount"),
        "rows" => {
            assert_eq!(q["object"], 12);
            Told::Ok(format!(r#"{{"columns":["","Price"],"rows":{rows}}}"#))
        }
        _ => return None,
    })
}

#[test]
fn a_table_is_made_with_what_a_control_has() {
    let mut s = Screen::new("taketable");
    let before = everything(&s.dir);
    s.app.inspect_for_tests(|| inspector(true, |q, _| grid(q, r#"[["Uno","1"],["Dos <2>","2"],["Tres","3"]]"#)));
    s.click("First");
    s.click("Esperar 2 s");
    s.click("Inspector");
    s.frame(vec![]);
    wait_for(&mut s, "FormA   TFormA");
    s.app.point_for_tests(1, 1);
    wait_for(&mut s, "wRowCount");
    s.click("Crear tabla con lo que tiene");
    wait_for(&mut s, "2 columnas · proyecto P");
    assert!(s.sees("de 3") && s.sees("Tabla nueva") && s.sees("Añadir a First el paso que la compara"), "{:?}", s.texts);
    s.click("Crear");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(matches!(&s.app.message, Some((true, m)) if m == "Tabla creada, y su paso en First. Falta guardarlo"), "{:?}", s.app.message);
    // It is shown, and its step is in the test.
    assert!(s.sees("Accept") && s.sees("3 filas · 2 columnas") && s.sees("Dos <2>"), "{:?}", s.texts);
    assert!(s.app.session.test(&s.dir.join(FILES[3].0)).is_some_and(|t| t.steps.iter().any(|x| matches!(&x.kind, Kind::CheckTable(n) if n == "Accept"))));
    // Everything goes away at once.
    s.key(Key::S, Modifiers::CTRL);
    let table = std::fs::read_to_string(s.dir.join("P/Stores/Tables/Accept.tcTbl")).unwrap();
    assert!(table.contains("<Cell Type=\"String\">Dos &lt;2&gt;</Cell>") && table.contains("Object=\"Aliases.APP.FormA.Accept\"") && table.contains("<Column>Price</Column>") && !table.contains("Specifed"), "{table}");
    s.key(Key::Z, Modifiers::CTRL);
    assert!(!s.app.session.can_undo());
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
}

#[test]
fn a_table_is_updated_with_its_control() {
    let mut s = Screen::new("bringtable");
    let before = everything(&s.dir);
    s.app.inspect_for_tests(|| inspector(true, |q, _| grid(q, r#"[["Uno","11"],["","otra"],["Tres","3"]]"#)));
    s.app.go_to("Prices", None);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Actualizar desde la aplicación");
    assert!(s.app.taking.is_some());
    // The inspector is not opened for it, and the program is left alone at the end.
    wait_for(&mut s, "1 celda cambia. Falta guardarlo");
    assert!(!s.app.inspector_open() && s.app.taking.is_none() && s.sees("11"), "{:?}", s.texts);
    s.click("Traer todas las filas");
    wait_for(&mut s, "1 fila entra. Falta guardarlo");
    assert!(s.sees("3 filas · 2 columnas") && s.sees("Tres"));
    s.click("Actualizar desde la aplicación");
    wait_for(&mut s, "La tabla ya tiene lo mismo que el control");
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::Z, Modifiers::CTRL);
    assert!(!s.app.session.can_undo());
    // A control that is not in the map, and one that is not seen now.
    for (object, why) in [("Aliases.APP.FormA.Other", "El mapa de nombres del proyecto no tiene"), ("Aliases.APP.FormB.btn", "no se ve ahora en la aplicación")] {
        let file = s.app.table.as_ref().unwrap().file.clone();
        s.app.session.set(&Place::TableObject(file), object).unwrap();
        s.frame(vec![]);
        s.click("Actualizar desde la aplicación");
        wait_for(&mut s, why);
        assert!(s.app.taking.is_none() && matches!(s.app.message, Some((false, _))));
        s.key(Key::Z, Modifiers::CTRL);
    }
    assert_eq!(everything(&s.dir), before);
}

/// The one with a new control, that has another one hidden inside its window.
fn fake_with_hidden_control() -> Order {
    inspector(true, |q, _| {
        if q["do"] == "tree" && q["hidden"] == true && q["depth"].is_null() {
            assert_eq!(q["object"], 10);
            return Some(Told::Ok(r#"[{"object":11,"class":"TPanel","name":"Panel1","visible":true,"enabled":true,"children":[{"object":12,"class":"TButton","name":"btnOk","visible":true,"enabled":true,"children":[]}]},{"object":40,"class":"TPanel","name":"Tab2","visible":false,"enabled":true,"children":[{"object":41,"class":"TEdit","name":"edHidden","visible":false,"enabled":true,"children":[]}]}]"#.into()));
        }
        new_control(q)
    })
}

#[test]
fn what_is_hidden_enters_in_the_map_when_it_is_wanted() {
    let mut s = Screen::new("maphidden");
    let before = everything(&s.dir);
    s.app.inspect_for_tests(fake_with_hidden_control);
    s.app.go_to("@P/Map", None);
    s.frame(vec![]);
    // What no test, script nor table names.
    s.click("Solo los que no se usan");
    s.frame(vec![]);
    s.frame(vec![]);
    let unused = |s: &Screen| s.texts.iter().filter(|t| t.0.contains("   Aliases")).map(|t| t.0.clone()).collect::<Vec<_>>();
    assert_eq!(unused(&s), ["FormB   Aliases.APP", "btn   Aliases.APP.FormB"], "{:?}", s.texts);
    s.click("Solo los que no se usan");
    s.click("Actualizar con la aplicación abierta");
    wait_for(&mut s, "2 controles que el mapa no tiene");
    assert!(!s.sees("edHidden"));
    s.click("Buscar también lo oculto");
    wait_for(&mut s, "edHidden   TEdit");
    assert!(s.sees("nuevo, oculto") && s.sees("Actualizar 0 controles") && s.sees("Tab2   TPanel") && !s.sees("Buscar también lo oculto"), "{:?}", s.texts);
    // Only it, with what contains it.
    let row = s.texts.iter().find(|t| t.0.starts_with("Tab2.edHidden   TEdit") || t.0.starts_with("edHidden   TEdit")).unwrap().1.center();
    s.click_at(row);
    s.click("Actualizar 1 control");
    s.frame(vec![]);
    assert!(s.sees("7 objetos de P"), "{:?}", s.app.inspector_message());
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(4).contains("<Value Value=\"edHidden\" />"));
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
}

#[test]
fn the_problems_of_the_suite_are_listed() {
    let mut s = Screen::new("health");
    s.click("Problemas");
    wait_for(&mut s, "1 problema");
    assert!(s.sees("«lost» no está declarado en Broken") && s.sees("línea 8") && s.sees("1 problema") && s.sees("Tools   script · P"), "{:?}", s.texts);
    s.click("«lost» no está declarado en Broken");
    s.frame(vec![]);
    assert!(s.app.script.is_some());
    // One more, in a step inside of others: it appears by itself, and leads to its step.
    let file = s.dir.join(FILES[3].0);
    s.click("First");
    let check = |name: &str| format!(r#"<Operation Type="{{29FFF95E-2F7A-4F60-9DCD-35FFD1DD1716}}"><Data Checkpoint="{name}" /></Operation>"#);
    let n = s.app.session.test(&file).unwrap().steps.len();
    s.app.session.insert_steps(&file, &[], n, &check("Lost")).unwrap();
    wait_for(&mut s, "2 problemas");
    // After the last one, the first.
    s.key(Key::F4, Modifiers::NONE);
    s.frame(vec![]);
    assert_eq!(s.app.step, Some(vec![n]), "{:?}", s.app.message);
    // What nobody runs is apart: a disabled step has no problems, and an entry that is off takes its test with it.
    s.app.session.set(&Place::ItemEnabled(0, vec![0, 0]), "False").unwrap();
    wait_for(&mut s, "También lo que no se ejecuta (1)");
    s.frame(vec![]);
    assert!(s.sees("1 problema") && !s.texts.iter().any(|t| t.0.contains("test · P")));
    s.click("También lo que no se ejecuta (1)");
    s.frame(vec![]);
    assert!(s.sees("First   test · P · no se ejecuta"), "{:?}", s.texts);
    // It shares its place with the search.
    s.key(Key::F, Modifiers::CTRL | Modifiers::SHIFT);
    s.frame(vec![]);
    assert_eq!(s.app.low(), Some(low_ui::Low::Search));
    // Its tab brings it back, and a run in front does not change where F4 goes.
    s.click("Problemas (1)");
    s.frame(vec![]);
    assert!(s.app.low() == Some(low_ui::Low::Problems) && s.sees("First   test · P · no se ejecuta"), "{:?}", s.texts);
    s.click("Búsqueda");
    s.frame(vec![]);
    assert!(s.app.low() == Some(low_ui::Low::Search) && !s.sees("First   test · P · no se ejecuta"), "{:?}", s.texts);
    s.app.toggle_health();
    s.app.show_run();
    s.frame(vec![]);
    let before = s.app.chosen.clone();
    s.key(Key::F4, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.app.chosen != before && s.app.low() == Some(low_ui::Low::Run) && !s.sees("First   test · P · no se ejecuta"));
    // The button of the one in front closes the place.
    s.app.press_low(low_ui::Low::Run);
    s.frame(vec![]);
    assert!(s.app.low().is_none() && !s.sees("Búsqueda"), "{:?} {:?}", s.app.low(), s.texts);
    // While somebody types in the search, it is known; and another suite begins without it.
    s.key(Key::F, Modifiers::CTRL | Modifiers::SHIFT);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.lows.typing);
    let suite = s.app.session.suite.as_ref().unwrap().path.clone();
    s.app.open_suite(&suite);
    assert!(s.app.low().is_none() && s.app.lows.found.is_none());
}

/// A control that a run found in another way: the map learns it from the log, once.
#[test]
fn a_healed_control_goes_to_the_map() {
    let mut s = Screen::new("healed");
    let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
    let healed = |name: &str| openguitest_studio::healed::Healed { path: vec!["APP".into(), "FormB".into()], wanted: vec![pair("ObjectIdentifier", name)], has: vec![pair("ObjectIdentifier", "FormNew")] };
    let folder = s.dir.join("results/one");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("junit.xml"), format!("<testsuite name=\"S\" tests=\"1\"><testcase classname=\"S.P\" name=\"Group / First\" time=\"6\"><system-out>    0.10  Warning: Object 'FormB' was replaced with a similar object\n{}\n    0.20  Warning: other\n</system-out></testcase></testsuite>", healed("FormB").said().replace('>', "&gt;"))).unwrap();
    s.app.open_log(&folder);
    let v = s.app.log.as_mut().unwrap();
    (v.details, v.test, v.line) = (true, Some(0), Some(0));
    s.frame(vec![]);
    s.frame(vec![]);
    let before = everything(&s.dir);
    s.click("Llevarlo al mapa de nombres");
    s.frame(vec![]);
    assert!(s.sees("FormB se reconoce ahora como en esa ejecución. Falta guardarlo"), "{:?}", s.app.message);
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(4).contains("<Value Value=\"FormNew\" />") && !s.file(4).contains("<Value Value=\"FormB\" />"), "{}", s.file(4));
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
    // One that somebody has changed since then.
    assert!(s.app.session.accept_healed(0, &healed("FormOld")).is_err());
    // What says nothing of that has no button.
    s.app.log.as_mut().unwrap().line = Some(1);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(!s.sees("Llevarlo al mapa de nombres"));
}

#[test]
fn what_the_program_had_is_accepted() {
    let mut s = Screen::new("accept");
    let file = s.dir.join(FILES[3].0);
    s.click("First");
    let n = s.app.session.test(&file).unwrap().steps.len();
    let check = r#"<Operation Type="{2F0A05A2-4ECD-47CE-A12B-9843A308F2DC}"><Data><Parameters>
        <Parameter Name="Object" ParamType="{FC0DF733-E97F-46DD-8307-EA4DFF891298}" Expression="Aliases.APP.FormA.Accept" />
        <Parameter Name="Property" VarType="8" ValueType="6" ValueValue="Caption" /><Parameter Name="Condition" VarType="3" ValueType="1" ValueValue="0" /><Parameter Name="Value" VarType="3" ValueType="1" ValueValue="12" />
        </Parameters></Data></Operation>"#;
    let table = r#"<Operation Type="{29FFF95E-2F7A-4F60-9DCD-35FFD1DD1716}"><Data Checkpoint="Prices" /></Operation>"#;
    s.app.session.insert_steps(&file, &[], n, check).unwrap();
    s.app.session.insert_steps(&file, &[], n + 1, table).unwrap();
    s.key(Key::S, Modifiers::CTRL);
    let folder = s.dir.join("results/one");
    std::fs::create_dir_all(folder.join("tables")).unwrap();
    std::fs::write(folder.join("tables/1.json"), r#"{"columns":["","Price"],"rows":[["Dos","10"],["","z"],["Tres","3"]]}"#).unwrap();
    std::fs::write(folder.join("junit.xml"), format!(r#"<testsuite name="S" tests="1" failures="1"><testcase classname="S.P" name="Group / First" time="6">
<properties><property name="error.0.steps" value="First {n}"/><property name="error.1.steps" value="First {}"/><property name="error.1.table" value="tables/1.json"/></properties>
<system-out>    0.10  Error: Aliases.APP.FormA.Accept.Caption is '12 €' and should be equal to 12
    0.20  Error: table Prices: it is not the same: row 0, column 0 is 'Dos' and should be 'Uno'
    0.30  Error: Aliases.APP.FormA does not exist</system-out></testcase></testsuite>"#, n + 1)).unwrap();
    s.app.open_log(&folder);
    // From the log, at once.
    s.app.next_error(true);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Aceptar el valor nuevo");
    s.frame(vec![]);
    assert!(s.sees("Ahora espera «12 €», y antes «12»"), "{:?}", s.app.message);
    let value = |s: &Screen| s.app.session.test(&file).unwrap().steps[n].field("Value").map(|f| (f.source(), f.value.clone())).unwrap();
    assert_eq!(value(&s), (Some(Source::Text), "12 €".into()));
    // Undone, and from the step.
    s.key(Key::Z, Modifiers::CTRL);
    assert_eq!(value(&s), (Some(Source::Int), "12".into()));
    let result = openguitest_studio::trace::read(&folder.join("junit.xml")).unwrap().remove(0);
    s.app.go_to_line(&result, 0).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("En la ejecución era «12 €»"));
    s.click("Aceptar el valor nuevo");
    s.frame(vec![]);
    // Once it has another value, the error is an old one.
    s.app.go_to_line(&result, 0).unwrap();
    s.frame(vec![]);
    assert!(s.sees("El paso ya no espera lo mismo que en esa ejecución") && !s.sees("Aceptar el valor nuevo"));
    s.key(Key::Z, Modifiers::CTRL);
    // The table: first the rows that it looks at, and then all of them.
    s.app.go_to_line(&result, 1).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("En la ejecución, el control tenía 3 filas"), "{:?}", s.texts);
    s.click("Actualizar la tabla con eso");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("1 celda cambia. Falta guardarlo") && s.sees("Al fallar, el control tenía 3 filas"), "{:?}", s.app.message);
    s.click("Poner todas esas filas");
    s.frame(vec![]);
    assert!(s.sees("1 fila entra. Falta guardarlo"));
    // An error of another kind has nothing to accept.
    s.app.go_to_line(&result, 2).unwrap();
    assert!(s.app.offer.is_none());
    while !s.app.session.modified().is_empty() {
        assert!(s.app.session.undo().is_some());
    }
}

#[test]
fn hidden_controls_are_read_when_unfolded() {
    let mut s = Screen::new("hidden");
    s.app.inspect_for_tests(fake_inspector);
    s.click("Inspector");
    s.frame(vec![]);
    wait_for(&mut s, "FormA   TFormA");
    assert!(!s.sees("FormB"));
    s.click("Ocultos");
    wait_for(&mut s, "FormB   TFormB");
    // Nothing inside has been asked for yet; the panel that is seen was known.
    assert_eq!(s.app.inspected().0, 4);
    let unfold = |s: &mut Screen, t: &str| {
        let r = s.texts.iter().find(|(x, _)| x.starts_with(t)).unwrap_or_else(|| panic!("{t}")).1;
        s.click_at(egui::pos2(r.left() - 26.0, r.center().y));
    };
    unfold(&mut s, "FormB");
    wait_for(&mut s, "EditB   TEdit");
    unfold(&mut s, "FormA");
    wait_for(&mut s, "Panel2   TPanel");
    // The button inside the first panel has not been lost.
    s.app.point_for_tests(1, 1);
    wait_for(&mut s, "Caption");
    assert!(s.sees("btnOk   TButton"), "{:?}", s.texts);
    s.click("Ocultos");
    for _ in patience() {
        s.frame(vec![]);
        if !s.sees("FormB") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!s.sees("FormB") && s.app.inspected().0 == 3);
}

#[test]
fn what_is_missing_is_noticed() {
    let mut s = Screen::new("missing");
    s.click("First");
    s.click("Esperar 2 s");
    let file = s.dir.join(FILES[3].0);
    let add = |s: &mut Screen, xml: &str| {
        let n = s.app.session.test(&file).unwrap().steps.len();
        s.app.session.insert_steps(&file, &[], n, xml).unwrap();
        s.app.problem(&file, &[n]).map(|p| p.1)
    };
    assert_eq!(add(&mut s, r#"<Operation Type="{29FFF95E}"><Data Checkpoint="T1" /></Operation>"#).unwrap(), "El proyecto no tiene la tabla T1");
    assert_eq!(add(&mut s, r#"<Operation Type="{206B0810}"><Data TestName="R" Unit="U" /></Operation>"#).unwrap(), "El proyecto no tiene el script U, con la rutina R");
    let set = |kind: u8| format!(r#"<Operation Type="{{6F20B0D8}}"><Data VariableType="{kind}" VariableName="v"><Parameters><Parameter Name="NewValue" ValueType="1" ValueValue="1" /></Parameters></Data></Operation>"#);
    assert_eq!(add(&mut s, &set(4)).unwrap(), "El test no tiene la variable v");
    assert_eq!(add(&mut s, &set(2)).unwrap(), "El proyecto no tiene la variable v");
    assert_eq!(told(&s)[4], "Guardar en la variable del proyecto v: «1»");
}

/// Until what is found out in the background is the one of now.
fn known(s: &mut Screen) {
    for _ in patience() {
        s.frame(vec![]);
        let now = Some(s.app.session.version);
        if s.app.health.known.version == now && s.app.idle.version == now {
            s.frame(vec![]);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("it is never known");
}

/// With another test, in a folder, that nobody runs.
fn with_helper(name: &str) -> Screen {
    let mut s = Screen::new(name);
    std::fs::write(s.dir.join("P/K/Helper.tcKDTest"), FILES[3].1).unwrap();
    std::fs::write(s.dir.join("P/K/K.tcKDT"), FILES[2].1.replace("\t</children>", "\t\t<folder name=\"Shared\">\n\t\t\t<child name=\"Helper\" key=\"{h}\" path=\"Helper.tcKDTest\" />\n\t\t</folder>\n\t</children>")).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.open_nodes.extend([Node::Suite, Node::Project(0), Node::Tests(0), Node::Folder(0, vec!["Shared".into()])]);
    s.frame(vec![]);
    known(&mut s);
    s
}

#[test]
fn a_test_that_nobody_uses_is_marked() {
    let mut s = with_helper("idle");
    assert!(s.sees("sin usar") && !s.sees("auxiliar"), "{:?}", s.texts);
    s.click("Helper");
    assert!(s.sees("Nadie lo usa en P"), "{:?}", s.texts);
    // Only those, looking for it.
    s.app.filter = "Sin usar".into();
    s.frame(vec![]);
    assert!(s.sees("KeywordTests   1"), "{:?}", s.texts);
    s.app.filter.clear();
    s.frame(vec![]);
    // Another one calls it: it is not in the plan, but it is used.
    s.click("First");
    let file = s.dir.join(FILES[3].0);
    s.app.session.insert_steps(&file, &[], 0, r#"<Operation Type="{E8089E1C}"><Data TestName="Helper" /></Operation>"#).unwrap();
    known(&mut s);
    assert!(s.sees("auxiliar") && !s.sees("sin usar"), "{:?}", s.texts);
}

#[test]
fn the_keyboard_is_for_what_was_clicked_last() {
    // The name is also in its tab and over its steps.
    let in_tree = |s: &mut Screen, name: &str| {
        let at = s.texts.iter().find(|(t, r)| t == name && r.right() < 300.0 && r.top() > 100.0).unwrap().1.center();
        s.click_at(at);
    };
    let mut s = with_helper("last");
    in_tree(&mut s, "Helper");
    s.click("Esperar 2 s");
    let file = s.dir.join("P/K/Helper.tcKDTest");
    let steps = |s: &Screen| s.app.session.test(&file).unwrap().steps.len();
    let all = steps(&s);
    // The test again: its step is still the chosen one, but what is taken out is the test, after asking.
    in_tree(&mut s, "Helper");
    assert!(s.app.step.is_some());
    s.key(Key::Delete, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("Quitar Helper") && steps(&s) == all, "{:?}", s.texts);
    s.click("Cancelar");
    s.frame(vec![]);
    in_tree(&mut s, "Helper");
    s.key(Key::D, Modifiers::CTRL);
    s.frame(vec![Event::Cut]);
    assert_eq!(steps(&s), all);
    s.key(Key::Delete, Modifiers::NONE);
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.app.session.suite.as_ref().unwrap().projects[0].keywords.iter().all(|k| k.name != "Helper") && file.is_file());
    s.key(Key::Z, Modifiers::CTRL);
    assert!(s.app.session.suite.as_ref().unwrap().projects[0].keywords.iter().any(|k| k.name == "Helper"));
    // One of the plan is taken out of it too, and it is said before.
    in_tree(&mut s, "First");
    s.key(Key::Delete, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("también del plan de ejecución") && s.app.removing.is_some(), "{:?}", s.texts);
    s.click("Cancelar");
    in_tree(&mut s, "First");
    // And with a step clicked last, the step.
    let first = s.dir.join(FILES[3].0);
    let n = s.app.session.test(&first).unwrap().steps.len();
    s.click("Esperar 2 s");
    s.key(Key::Delete, Modifiers::NONE);
    assert_eq!(s.app.session.test(&first).unwrap().steps.len(), n - 1);
}

#[test]
fn a_step_that_cannot_work_stands_out() {
    let mut s = Screen::new("standsout");
    s.click("First");
    s.click("Esperar 2 s");
    known(&mut s);
    assert!(!s.sees("con errores"), "{:?}", s.texts);
    let file = s.dir.join(FILES[3].0);
    s.app.session.insert_steps(&file, &[], 0, r#"<Operation Type="{206B0810}"><Data TestName="R" Unit="U" /></Operation>"#).unwrap();
    known(&mut s);
    assert!(s.sees("El proyecto no tiene el script U") && s.sees("con errores"), "{:?}", s.texts);
    // Inside a condition it may never run: it is a warning, that says so, and the test is not marked as wrong.
    s.app.session.undo();
    let steps = openguitest_studio::steps::create("if", &openguitest_studio::steps::Near::default()).unwrap();
    s.app.session.insert_steps(&file, &[], 0, &steps).unwrap();
    s.app.session.insert_steps(&file, &[0], 0, r#"<Operation Type="{206B0810}"><Data TestName="R" Unit="U" /></Operation>"#).unwrap();
    known(&mut s);
    assert!(s.app.problem(&file, &[0, 0]).is_some_and(|p| p.0 == openguitest_studio::health::Level::Warning), "{:?}", s.app.problem(&file, &[0, 0]));
    assert!(s.sees("Solo falla si se cumple la condición en la que está") && !s.sees("con errores"), "{:?}", s.texts);
}

#[test]
fn scripts_and_tables_that_nobody_uses_are_marked() {
    let mut s = Screen::new("idleparts");
    s.click("First");
    let home = s.dir.join("P");
    s.app.session.create_script(0, "Lonely", &home.join("Script"), None).unwrap();
    s.app.session.create_table(0, "Bills", &home.join("Stores/Tables"), None, "Aliases.APP.FormA", (1, 1)).unwrap();
    s.app.open_nodes.extend([Node::Parts(0, ListKind::Scripts), Node::Stores(0), Node::Parts(0, ListKind::Tables)]);
    known(&mut s);
    let marked = |s: &Screen, name: &str, tag: &str| {
        let Some(row) = s.texts.iter().find(|(t, r)| t.trim_end_matches("  ●") == name && r.left() < 290.0) else { panic!("{name}: {:?}", s.texts) };
        s.texts.iter().any(|(t, r)| t == tag && r.left() < 290.0 && (r.center().y - row.1.center().y).abs() < 5.0)
    };
    assert!(marked(&s, "Lonely", "sin usar") && marked(&s, "Bills", "sin usar"), "{:?}", s.texts);
    // `Tools` has a name that is not declared, and that is more important.
    assert!(marked(&s, "Tools", "con errores"), "{:?}", s.texts);
    // A step that calls it, and one that names the table in a text.
    let file = s.dir.join(FILES[3].0);
    s.app.session.insert_steps(&file, &[], 0, r#"<Operation Type="{206B0810}"><Data TestName="Main" Unit="Lonely" /></Operation>"#).unwrap();
    s.app.session.open_script(&home.join("Script/Lonely.sd")).unwrap();
    s.app.session.set_script(&home.join("Script/Lonely.sd"), "procedure Main;\nbegin\n  Tables.Items('Bills').Check;\nend;\n").unwrap();
    known(&mut s);
    assert!(!marked(&s, "Lonely", "sin usar") && !marked(&s, "Bills", "sin usar"), "{:?}", s.texts);
}

/// The list of a project, with its groups.
fn listed(s: &Screen, p: usize) -> Vec<String> {
    fn walk(items: &[TestItem], depth: usize, out: &mut Vec<String>) {
        for i in items {
            out.push(format!("{}{}{}", "  ".repeat(depth), if i.is_enabled() { "" } else { "#" }, i.name));
            walk(&i.children, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(&s.app.session.suite.as_ref().unwrap().projects[p].items, 0, &mut out);
    out
}

#[test]
fn a_test_is_created_filled_and_saved() {
    let mut s = Screen::new("create");
    s.click("First");
    s.click("Añadir");
    s.click("Añadir…");
    s.frame(vec![]);
    s.frame(vec![Event::Text("dos palabras".into())]);
    s.click("Crear");
    assert!(s.sees("solo puede tener letras sin acentos"));
    // The window has grown with the message, and moves.
    s.frame(vec![]);
    s.write("dos palabras", "Second");
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(listed(&s, 0), ["Group", "  First", "  Second"]);
    assert!(s.sees("Este test no tiene pasos"));
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("delay"));
    s.frame(vec![]);
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.sees("Guardados 3 archivos"));
    let file = s.dir.join("P/K/Second.tcKDTest");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\t\t<Children>\r\n\t\t\t<Operation Type=\"{6A1B4CEE") && text.ends_with("</Root>\r\n"));
    assert!(s.file(2).contains("name=\"Second\"") && s.file(2).contains("path=\"Second.tcKDTest\""));
    // Read again from the disk, it is all there.
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.frame(vec![]);
    s.app.go_to("Second", None);
    s.frame(vec![]);
    assert_eq!(told(&s), ["Esperar 1 s"]);
}

#[test]
fn a_test_is_converted_to_a_script() {
    let mut s = Screen::new("to_script");
    s.click("First");
    let before = (s.file(1), s.file(2));
    s.app.change_list(&Node::Item(0, vec![0, 0]), lists_ui::Change::ToScript);
    s.frame(vec![]);
    let Some(lists_ui::Asking::Script { into, unit, .. }) = &mut s.app.asking else { panic!() };
    assert_eq!(unit, "Unit1");
    *into = None;
    s.frame(vec![]);
    s.click("Convertir");
    s.frame(vec![]);
    assert!(matches!(&s.app.message, Some((true, m)) if m.contains("First") && m.contains("Unit1")), "{:?}", s.app.message);
    let file = s.app.script.as_ref().unwrap().file.clone();
    assert_eq!(s.app.session.script(&file).unwrap().trim_start_matches('\u{feff}'), "procedure First(who : OleVariant);\nbegin\n  Delay(2000);\nend;\n");
    // Again in the same one: the name is taken.
    s.app.change_list(&Node::Item(0, vec![0, 0]), lists_ui::Change::ToScript);
    let Some(lists_ui::Asking::Script { into, .. }) = &mut s.app.asking else { panic!() };
    *into = Some(file.clone());
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Convertir");
    assert!(matches!(&s.app.asking, Some(lists_ui::Asking::Script { error: Some(_), .. })));
    s.click("Cancelar");
    // All of it is undone at once, and the test was never touched.
    s.key(Key::S, Modifiers::CTRL);
    assert!(file.is_file());
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::S, Modifiers::CTRL);
    assert!(!file.exists());
    assert_eq!((s.file(1), s.file(2)), before);
}

/// A routine has no variables with rows: they go to the project, with their file as it is seen from there.
#[test]
fn the_rows_of_a_converted_test_go_to_the_project() {
    let mut s = Screen::new("to_script_rows");
    s.click("First");
    let test = s.app.test.as_ref().unwrap().0.clone();
    let project = s.app.projects()[0].path.clone();
    std::fs::write(test.with_file_name("people.csv"), "Name\nAna\n").unwrap();
    let data = openguitest_studio::keyword::Data { file: "people.csv".into(), from: openguitest_studio::keyword::Origin::Csv(openguitest_studio::keyword::Csv { separators: ",".into(), united: false, quote: Some('"'), header: true }), more: vec![] };
    s.app.session.add_data(&project, &data).unwrap();
    s.app.session.add_data(&test, &data).unwrap();
    // One that nobody uses stays where it is.
    let done = s.app.session.convert(0, &test, Err("Unit1"), "One").unwrap();
    assert!(done.1.is_empty() && s.app.session.declared(&project, true).unwrap().iter().filter(|v| v.data.is_some()).count() == 1);
    let inside = r#"<Operation Type="{94838C49-976F-4128-8B05-4E7C3E9C579D}"><Data VariableType="4" VariableName="people"><Records FromBegin="True" ToEnd="True" StartRecord="1" StopIndex="1" /></Data></Operation>"#;
    s.app.session.insert_steps(&test, &[], 0, inside).unwrap();
    s.app.session.convert(0, &test, Ok(&done.0), "Two").unwrap();
    let new = s.app.session.declared(&project, true).unwrap().iter().find(|v| v.name.value == "people1").unwrap().data.clone().unwrap();
    assert_eq!(new.file.replace('/', "\\"), "K\\people.csv");
    let text = s.app.session.script(&done.0).unwrap();
    assert!(text.matches("Project.Variables.people1.Reset;").count() == 1 && text.contains("procedure One(who : OleVariant);"), "{text}");
}

#[test]
fn undoing_a_creation_leaves_nothing() {
    let mut s = Screen::new("uncreate");
    s.click("First");
    s.app.change_list(&Node::Item(0, vec![0, 0]), lists_ui::Change::CopyTest);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Crear");
    assert_eq!(listed(&s, 0), ["Group", "  First", "  First_copia"]);
    assert_eq!(told(&s), ["Esperar 2 s"]);
    let file = s.dir.join("P/K/First_copia.tcKDTest");
    s.key(Key::S, Modifiers::CTRL);
    assert!(file.is_file());
    s.key(Key::Z, Modifiers::CTRL);
    assert_eq!(listed(&s, 0), ["Group", "  First"]);
    assert!(s.app.test.is_none());
    s.key(Key::S, Modifiers::CTRL);
    assert!(!file.exists());
    assert_eq!((s.file(1), s.file(2)), (FILES[1].1.to_string(), FILES[2].1.to_string()));
}

#[test]
fn the_tree_is_arranged() {
    let mut s = Screen::new("arrange");
    s.app.choose(Chosen::Item(0, vec![0, 0]));
    let ctx = s.ctx.clone();
    s.app.change_list(&Node::Item(0, vec![0, 0]), lists_ui::Change::Repeat);
    s.app.change_list(&Node::Item(0, vec![0, 1]), lists_ui::Change::Toggle);
    assert_eq!(listed(&s, 0), ["Group", "  First", "  #First"]);
    s.app.change_list(&Node::Item(0, vec![0, 1]), lists_ui::Change::Up);
    assert_eq!(listed(&s, 0), ["Group", "  #First", "  First"]);
    // What was chosen goes on being so, in its new place.
    assert!(s.app.chosen == Some(Chosen::Item(0, vec![0, 0])));
    s.click("Añadir");
    s.click("Grupo nuevo…");
    s.frame(vec![]);
    s.frame(vec![Event::Text("Otro & más".into())]);
    s.click("Crear");
    assert_eq!(listed(&s, 0), ["Group", "  #First", "  Otro & más", "  First"]);
    // Dragged out of its group and into the new one.
    let place = |s: &Screen, t: &str, n: usize| s.texts.iter().filter(|(x, r)| x.starts_with(t) && r.left() > 400.0 && r.top() > 150.0 && r.left() < 1200.0).nth(n).unwrap().1.center();
    // Each row says its name and what it runs.
    let (from, to) = (place(&s, "First", 2), place(&s, "Otro", 0));
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    s.frame(vec![Event::PointerMoved(from)]);
    s.frame(vec![button(from, true)]);
    for i in 1..=4 {
        s.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 4.0))]);
    }
    s.frame(vec![button(to, false)]);
    s.frame(vec![]);
    assert_eq!(listed(&s, 0), ["Group", "  #First", "  Otro & más", "    First"]);
    // Renamed in its box.
    s.app.choose(Chosen::Item(0, vec![0, 1]));
    s.frame(vec![]);
    s.app.session.set(&Place::ItemName(0, vec![0, 1]), "Nuevo").unwrap();
    take(&mut s, &Node::Item(0, vec![0, 0]));
    assert_eq!(listed(&s, 0), ["Group", "  Nuevo", "    First"]);
    for _ in 0..8 {
        s.app.travel(true);
    }
    s.frame(vec![]);
    let _ = ctx;
    assert!(s.app.session.modified().is_empty(), "{:?}", listed(&s, 0));
}

#[test]
fn projects_enter_and_leave_the_suite() {
    let mut s = Screen::new("projects");
    // Another project next to the suite, with a test that the first one does not have.
    let other_keys = |t: &str| ["2", "4", "5", "6"].iter().fold(t.to_string(), |t, k| t.replace(&format!("key=\"{{{k}}}\""), &format!("key=\"{{Q{k}}}\"")));
    for (file, text) in [("Q/Q.mds", other_keys(&FILES[1].1.replace("P\\", "Q\\").replace("KDT\\{A}", "KDT\\{B}"))), ("Q/K/K.tcKDT", FILES[2].1.replace("First", "Alone").replace("{a}", "{b}")), ("Q/K/Alone.tcKDTest", FILES[3].1.into())] {
        let path = s.dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.frame(vec![]);
    s.click("Añadir");
    s.frame(vec![]);
    // In the suite there is only one thing to add, and there is one near: it is already there to be marked.
    assert!(s.app.creating.as_ref().is_some_and(|a| a.side == create_ui::Side::Old && a.kinds == [create_ui::New::Project]) && s.sees("1 de 1, que hay en"), "{:?}", s.texts);
    s.click("Q");
    s.click("Añadir (1)");
    let names = |s: &Screen| s.app.session.suite.as_ref().unwrap().projects.iter().map(|p| format!("{}{}", p.name, if p.enabled { "" } else { "#" })).collect::<Vec<_>>();
    assert_eq!(names(&s), ["P", "Q"]);
    s.app.change_list(&Node::Project(1), lists_ui::Change::Up);
    s.app.change_list(&Node::Project(1), lists_ui::Change::Toggle);
    assert_eq!(names(&s), ["Q", "P#"]);
    // The test of the other project, for the first one.
    s.app.change_list(&Node::Project(1), lists_ui::Change::Existing);
    s.frame(vec![]);
    s.frame(vec![]);
    // Its own is not there. Each one says where it is, that also serves to look for it.
    assert!(s.sees("Añadir a P") && s.sees(r"Q\K") && s.sees("Alone") && s.sees("1 de 1, que tienen") && s.sees("Elegir del disco…"), "{:?}", s.texts);
    s.frame(vec![Event::Text(r"q\k alone".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(listed(&s, 1), ["Group", "  First", "Alone"]);
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(2).contains("path=\"..\\..\\Q\\K\\Alone.tcKDTest\""), "{}", s.file(2));
    take(&mut s, &Node::Project(0));
    assert_eq!(names(&s), ["P#"]);
}

#[test]
fn files_of_the_disk_are_added() {
    let mut s = Screen::new("fromdisk");
    // In a folder that no project knows.
    let far = s.dir.join("far/away");
    std::fs::create_dir_all(&far).unwrap();
    for (name, text) in [("Loose.tcKDTest", FILES[3].1), ("Kit.sd", "procedure Main;\nbegin\nend;\n"), ("Rates.tcTbl", FILES[10].1), ("bad.tcTbl", "nothing"), ("x.txt", "")] {
        std::fs::write(far.join(name), text).unwrap();
    }
    let has = |s: &Screen, kind: ListKind| s.app.session.suite.as_ref().unwrap().projects[0].files(kind).iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    // Several at once, for the project: the test goes to its plan.
    s.app.add_existing(&Node::Project(0), &["Loose.tcKDTest", "Kit.sd", "Rates.tcTbl"].map(|f| far.join(f)), true).unwrap();
    s.frame(vec![]);
    assert!(s.app.message.as_ref().is_some_and(|m| m.0), "{:?}", s.app.message);
    assert_eq!((has(&s, ListKind::Keywords), listed(&s, 0)), (vec!["First".to_string(), "Loose".into()], vec!["Group".to_string(), "  First".into(), "Loose".into()]));
    assert!(has(&s, ListKind::Scripts).contains(&"Kit".to_string()) && has(&s, ListKind::Tables).contains(&"Rates".to_string()));
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(2).contains(r#"path="..\..\far\away\Loose.tcKDTest""#), "{}", s.file(2));
    // What is already there, what cannot be read and what does not belong there are said.
    for (node, file, why) in [(Node::Tests(0), "Loose.tcKDTest", "ya lo tiene"), (Node::Parts(0, ListKind::Scripts), "Kit.sd", "ya tiene Kit"), (Node::Stores(0), "bad.tcTbl", ""), (Node::Project(0), "x.txt", "aquí no se puede añadir"), (Node::Suite, "Kit.sd", "aquí no se puede añadir")] {
        let done = s.app.add_existing(&node, &[far.join(file)], false);
        assert!(done.as_ref().is_err_and(|e| e.1.contains(why)), "{file}: {done:?}");
    }
    assert!(s.app.session.modified().is_empty());
    // Without the plan, it is only in the project.
    std::fs::copy(far.join("Loose.tcKDTest"), far.join("Other.tcKDTest")).unwrap();
    s.app.add_existing(&Node::Tests(0), &[far.join("Other.tcKDTest")], false).unwrap();
    assert_eq!((has(&s, ListKind::Keywords).len(), listed(&s, 0).len()), (3, 3));
}

#[test]
fn a_script_is_edited_with_its_problems_and_its_uses() {
    let mut s = Screen::new("script");
    s.click("First");
    // From a step to the routine that it runs.
    let file = s.dir.join(FILES[3].0);
    s.app.session.insert_steps(&file, &[], 1, r#"<Operation Type="{206B0810}"><Data TestName="Wait" Unit="Tools" /></Operation>"#).unwrap();
    s.key(Key::S, Modifiers::CTRL);
    s.click("Ejecutar Tools.Wait");
    s.click("Abrir la rutina");
    s.frame(vec![]);
    assert!(s.sees("8: «lost» no está declarado en Broken") && s.sees("2 rutinas"), "{:?}", s.texts);
    // The line has a mark before its number, that says why.
    let marks: Vec<Rect> = s.texts.iter().filter(|(t, r)| t == icon::ERROR && r.left() > 290.0 && r.left() < 420.0).map(|t| t.1).collect();
    assert_eq!(marks.len(), 1, "{:?}", s.texts);
    let number = s.texts.iter().find(|(t, r)| t == "8" && (r.center().y - marks[0].center().y).abs() < 6.0).unwrap().1;
    assert!(marks[0].right() < number.left());
    let why = |s: &Screen| s.texts.iter().filter(|(t, _)| t == "«lost» no está declarado en Broken").count();
    assert_eq!(why(&s), 0);
    s.frame(vec![Event::PointerMoved(marks[0].center())]);
    for _ in 0..12 {
        s.frame(vec![]);
    }
    assert_eq!(why(&s), 1, "{:?}", s.texts);
    s.click("Quién usa Wait");
    assert!(s.sees("Wait: 2 usos en 2 sitios"));
    // Typing at the beginning of the routine, where the cursor is: a line with its indentation.
    let at = "procedure Wait(obj);\nbegin\n  obj.Refresh;".len();
    s.app.script.as_mut().unwrap().go_for_tests(at);
    s.frame(vec![]);
    s.frame(vec![]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![Event::Text("obj.Click;".into())]);
    s.frame(vec![]);
    assert!(s.sees("● sin guardar"));
    s.key(Key::S, Modifiers::CTRL);
    let changed = FILES[6].1.replace("  obj.Refresh;\n", "  obj.Refresh;\n  obj.Click;\n");
    assert_eq!(s.file(6), changed);
    // To the other script that uses it, and back undoing.
    let row = s.texts.iter().rev().find(|(t, _)| t.starts_with("More   línea 5")).unwrap().1.center();
    s.click_at(row);
    s.frame(vec![]);
    assert!(s.sees("More") && s.sees("1 rutina"));
    s.click("Deshacer");
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(s.file(6), FILES[6].1);
}

#[test]
fn a_table_is_edited_like_a_sheet() {
    let mut s = Screen::new("table");
    s.click("First");
    let file = s.dir.join(FILES[3].0);
    s.app.session.insert_steps(&file, &[], 1, r#"<Operation Type="{29FFF95E}"><Data Checkpoint="Prices" /></Operation>"#).unwrap();
    s.key(Key::S, Modifiers::CTRL);
    s.click("Comparar con la tabla Prices");
    s.click("Abrir la tabla");
    s.frame(vec![]);
    assert!(s.sees("2 filas · 2 columnas · el control puede tener más filas") && s.sees("x (cualquiera)"), "{:?}", s.texts);
    // A cell of a number takes a text, and is a number again when it has one.
    s.click("10");
    s.frame(vec![]);
    s.key(Key::A, Modifiers::COMMAND);
    s.frame(vec![Event::Text("doce".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert!(s.app.message.is_none(), "{:?}", s.app.message);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(s.file(10), FILES[10].1.replace("Type=\"Integer\">10<", "Type=\"String\">doce<"));
    s.click("doce");
    s.key(Key::A, Modifiers::COMMAND);
    s.frame(vec![Event::Text("12".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    // Down, to one that may have anything, which can have only its text again.
    s.click("Vale cualquier cosa");
    s.click("Duplicar fila");
    s.click("Quién la usa");
    assert!(s.sees("First   1 paso"));
    s.click("Es clave");
    s.key(Key::S, Modifiers::CTRL);
    let expected = FILES[10].1.replace(">10<", ">12<").replace("CompareStyle=\"NotToCompare\" ", "").replace("Count=\"2\"", "Count=\"3\"").replace("<Column>Price", "<Column IsKey=\"True\">Price");
    let row = "\t\t\t<Row>\n\t\t\t\t<Cell Type=\"String\"></Cell>\n\t\t\t\t<Cell Type=\"String\">x</Cell>\n\t\t\t</Row>\n";
    assert_eq!(s.file(10), expected.replace(row, &row.repeat(2)));
}

/// Every file of the suite, with what it has.
fn everything(dir: &Path) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(d) = pending.pop() {
        for f in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
            if f.is_dir() { pending.push(f) } else { drop(out.insert(f.strip_prefix(dir).unwrap().display().to_string(), std::fs::read_to_string(&f).unwrap())) }
        }
    }
    out
}

#[test]
fn the_bar_of_a_script() {
    let mut s = Screen::new("scriptbar");
    s.app.go_to("Tools.", None);
    s.frame(vec![]);
    s.frame(vec![]);
    let original = FILES[6].1;
    let now = |s: &Screen| s.app.script.as_ref().unwrap().text.clone();
    assert!(s.sees("Lín. 1, col. 1") && s.sees(" · LF"), "{:?}", s.texts);
    // To a line, and what is done to it.
    s.key(Key::G, Modifiers::CTRL);
    s.frame(vec![Event::Text("3".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Lín. 3, col. 1"), "{:?}", s.texts);
    s.click("Comentar o descomentar las líneas");
    s.frame(vec![]);
    s.frame(vec![]);
    let commented = original.replace("  obj.Refresh;", "  // obj.Refresh;");
    assert_eq!(now(&s), commented);
    s.click("Sangrar las líneas");
    s.frame(vec![]);
    s.frame(vec![]);
    assert_eq!(now(&s), original.replace("  obj.Refresh;", "    // obj.Refresh;"));
    // Each one is a step to undo, and the keys do the same as the buttons.
    s.key(Key::Tab, Modifiers::SHIFT);
    s.frame(vec![]);
    assert_eq!(now(&s), commented);
    s.key(Key::Slash, Modifiers::CTRL);
    s.frame(vec![]);
    assert_eq!(now(&s), original);
    s.click("Deshacer en el script");
    s.frame(vec![]);
    assert_eq!(now(&s), commented);
    for _ in 0..3 {
        s.click("Deshacer en el script");
        s.frame(vec![]);
    }
    assert!(now(&s) == original && s.app.session.modified().is_empty());
    s.click("Rehacer en el script");
    s.frame(vec![]);
    assert_eq!(now(&s), commented);
    s.click("Deshacer en el script");
    s.frame(vec![]);
    // A tab over several lines moves them, and does not take their place.
    s.app.script.as_mut().unwrap().go_for_tests(0);
    s.frame(vec![]);
    s.frame(vec![]);
    s.key(Key::A, Modifiers::COMMAND);
    s.key(Key::Tab, Modifiers::NONE);
    s.frame(vec![]);
    assert_eq!(now(&s), original.lines().map(|l| if l.is_empty() { l.into() } else { format!("  {l}") }).collect::<Vec<_>>().join("\n") + if original.ends_with('\n') { "\n" } else { "" });
    s.key(Key::Z, Modifiers::CTRL);
    s.frame(vec![]);
    assert_eq!(now(&s), original);
    // Looking for something goes from one to the next without leaving the box.
    s.key(Key::F, Modifiers::CTRL);
    s.frame(vec![Event::Text("END".into())]);
    s.frame(vec![]);
    assert!(s.sees("2 veces"), "{:?}", s.texts);
    for (shift, said) in [(false, "1 de 2"), (false, "2 de 2"), (false, "1 de 2"), (true, "2 de 2"), (true, "1 de 2")] {
        s.key(Key::Enter, if shift { Modifiers::SHIFT } else { Modifiers::NONE });
        s.frame(vec![]);
        assert!(s.sees(said), "{said}: {:?}", s.texts);
    }
    s.frame(vec![Event::Text(";".into())]);
    s.frame(vec![]);
    assert!(s.app.script.as_ref().unwrap().find == "END;" && now(&s) == original);
    // The marks are only painted.
    let marks = |s: &Screen| s.texts.iter().filter(|(t, r)| t == "¶" && r.left() > 380.0 && r.top() > 180.0).count();
    assert_eq!(marks(&s), 0);
    s.click("Ver espacios, tabuladores y saltos de línea");
    s.frame(vec![]);
    assert_eq!((marks(&s), now(&s) == original, s.app.recent.invisibles), (original.matches('\n').count(), true, true));
    s.click("Ver espacios, tabuladores y saltos de línea");
    s.frame(vec![]);
    assert_eq!(marks(&s), 0);
}

#[test]
fn the_routines_of_a_script_are_folded() {
    let mut s = Screen::new("folds");
    s.app.go_to("Tools.", None);
    s.frame(vec![]);
    s.frame(vec![]);
    let original = FILES[6].1;
    let v = |s: &Screen| s.app.script.as_ref().map(|v| (v.text.clone(), v.folded.clone(), v.cursor)).unwrap();
    // The numbers of the lines that are seen.
    let lines = |s: &Screen| {
        let left = s.texts.iter().find(|(t, r)| t == "1" && r.left() > 300.0 && r.left() < 900.0 && r.top() > 180.0).unwrap().1.right();
        s.texts.iter().filter(|(_, r)| (r.right() - left).abs() < 3.0 && r.top() > 180.0).filter_map(|(t, _)| t.parse::<usize>().ok()).collect::<Vec<_>>()
    };
    let all: Vec<usize> = (1..=original.matches('\n').count() + 1).collect();
    assert_eq!(lines(&s), all);
    let place = |s: &Screen, t: &str| s.texts.iter().rev().find(|x| x.0 == t).unwrap_or_else(|| panic!("{t}: {:?}", s.texts)).1;
    s.click("Plegar todas las rutinas");
    s.frame(vec![]);
    assert_eq!((lines(&s), v(&s).0 == original), (vec![1, 5, 6, 10], true), "{:?}", v(&s));
    assert!(s.sees("… 3 líneas") && s.app.session.modified().is_empty());
    // The arrows of the keyboard go over what is folded.
    s.app.script.as_mut().unwrap().go_for_tests(2);
    s.frame(vec![]);
    s.frame(vec![]);
    s.key(Key::ArrowDown, Modifiers::NONE);
    assert!(s.sees("Lín. 5, col. 1") && v(&s).1.len() == 2, "{:?}", v(&s));
    s.key(Key::ArrowUp, Modifiers::NONE);
    assert!(s.sees("Lín. 1, col. 1") && v(&s).1.len() == 2, "{:?} {:?}", v(&s), s.texts);
    // Writing above moves them, and in the line that is seen they stay.
    s.frame(vec![Event::Text("// ".into())]);
    s.frame(vec![]);
    s.key(Key::Home, Modifiers::NONE);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(v(&s).0.starts_with("\n// procedure") && v(&s).1 == [6], "{:?}", v(&s));
    // As Windows says it: the box undoes what has been typed in it.
    for _ in 0..6 {
        if v(&s).0 != original {
            s.key(Key::Z, Modifiers::CTRL | Modifiers::COMMAND);
            s.frame(vec![]);
        }
    }
    assert_eq!(v(&s).0, original);
    s.click("Desplegar todo");
    s.frame(vec![]);
    // One of them, with its arrow; what is looked for in it opens it.
    let row = place(&s, "6");
    let arrow = egui::pos2(row.right() + 13.0, row.center().y);
    s.click_at(arrow);
    s.frame(vec![]);
    assert_eq!((lines(&s).len(), v(&s).1), (all.len() - 3, vec![5]), "{:?}", v(&s).0);
    s.key(Key::F, Modifiers::CTRL);
    s.frame(vec![Event::Text("lost".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(v(&s).1.is_empty() && s.sees("1 de 1"), "{:?}", v(&s));
    // Folded again, it is said how much there is, and pressing there opens it.
    s.click_at(arrow);
    s.frame(vec![]);
    s.click("… 3 líneas");
    s.frame(vec![]);
    assert!(v(&s).1.is_empty());
    // Coming back to its tab, it is as it was.
    s.click_at(arrow);
    s.frame(vec![]);
    s.app.fix_tab();
    s.app.choose(Chosen::Suite);
    s.frame(vec![]);
    s.app.go_to("Tools.", None);
    s.frame(vec![]);
    s.frame(vec![]);
    assert_eq!(v(&s).1, [5]);
}

#[test]
fn a_test_a_script_and_a_table_have_another_name() {
    let mut s = Screen::new("rename");
    let before = everything(&s.dir);
    let rename = |s: &mut Screen, name: &str| {
        s.key(Key::F2, Modifiers::NONE);
        s.frame(vec![]);
        s.key(Key::A, Modifiers::COMMAND);
        s.frame(vec![Event::Text(name.into())]);
        s.frame(vec![]);
        s.click("Cambiar el nombre");
        s.frame(vec![]);
    };
    s.app.go_to("First", None);
    s.frame(vec![]);
    rename(&mut s, "2 bad");
    assert!(s.sees("solo puede tener letras sin acentos"));
    s.key(Key::Escape, Modifiers::NONE);
    s.frame(vec![]);
    rename(&mut s, "Second");
    assert!(s.sees("Se llama Second") && s.app.tabs_for_tests().iter().any(|t| t.contains("Second")) && !s.app.tabs_for_tests().iter().any(|t| t.contains("First")), "{:?} {:?}", s.app.message, s.app.tabs_for_tests());
    assert!(!s.dir.join("P/K/Second.tcKDTest").exists());
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.dir.join("P/K/Second.tcKDTest").exists() && !s.dir.join("P/K/First.tcKDTest").exists());
    assert!(s.file(2).contains(r#"name="Second""#) && s.file(2).contains("Second.tcKDTest") && s.file(1).contains(r#"<testItem name="Second" key="{F}""#));
    // Undone when it was already saved: the old file comes back.
    s.key(Key::Z, Modifiers::CTRL);
    assert!(s.app.test.as_ref().is_some_and(|t| name_of(&t.0) == "First"), "{:?}", s.app.message);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
    s.key(Key::Y, Modifiers::CTRL);
    assert!(s.app.test.as_ref().is_some_and(|t| name_of(&t.0) == "Second"));
    s.key(Key::Z, Modifiers::CTRL);

    // The other script says that it uses it.
    s.app.go_to("Tools.Wait", None);
    s.frame(vec![]);
    rename(&mut s, "Useful");
    assert!(s.app.script.is_some() && s.sees("Se llama Useful"), "{:?}", s.app.message);
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(7).starts_with("uses Useful;") && s.dir.join("P/Script/Useful.sd").exists() && !s.dir.join("P/Script/Tools.sd").exists());
    s.key(Key::Z, Modifiers::CTRL);
    s.app.go_to("Prices", None);
    s.frame(vec![]);
    rename(&mut s, "Costs");
    assert!(s.app.table.is_some() && s.sees("Costs"));
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
}

#[test]
fn a_new_script_says_its_language() {
    use openguitest_studio::languages::Language;
    let mut s = Screen::new("language");
    // With tests, it is that of the project.
    s.app.change_list(&Node::Parts(0, ListKind::Scripts), lists_ui::Change::NewPart(ListKind::Scripts));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("DelphiScript (.sd)") && s.sees("solo admite scripts de un lenguaje"), "{:?}", s.texts);
    s.click("Cancelar");
    // An empty project takes the one of its first script.
    s.app.session.create_project(None, "Bare", None).unwrap();
    let before = everything(&s.dir);
    s.app.change_list(&Node::Parts(1, ListKind::Scripts), lists_ui::Change::NewPart(ListKind::Scripts));
    s.frame(vec![]);
    s.frame(vec![Event::Text("Fresh".into())]);
    assert!(s.sees("Será el lenguaje de todo el proyecto"), "{:?}", s.texts);
    s.click("DelphiScript (.sd)");
    s.frame(vec![]);
    s.click("JavaScript (.js)");
    s.frame(vec![]);
    s.click("Crear");
    s.frame(vec![]);
    let project = |s: &Screen| s.app.session.suite.as_ref().unwrap().projects[1].clone();
    assert_eq!((project(&s).language, project(&s).scripts[0].path.extension().unwrap().to_str().unwrap().to_string()), (Some(Language::JavaScript), "js".into()), "{:?}", s.app.message);
    assert!(s.app.script.as_ref().unwrap().text.starts_with("function Main()"));
    // Both things are undone together.
    s.app.session.undo();
    assert!(project(&s).language.is_none() && project(&s).scripts.is_empty());
    s.app.session.redo();
    s.key(Key::S, Modifiers::CTRL);
    assert!(everything(&s.dir) != before && std::fs::read_to_string(project(&s).path).unwrap().contains(Language::id(Some(Language::JavaScript))));
    // And one that is created says its own.
    let file = s.app.session.create_project_in(None, "Snake", None, Some(Language::Python)).unwrap();
    assert!(std::fs::read_to_string(file).unwrap().contains(Language::id(Some(Language::Python))));
    assert!(s.app.session.create_script_in(0, "Other", &s.dir.join("P/Script"), Some(Language::Python)).unwrap_err().contains("Python"));
}

#[test]
fn new_scripts_and_tables() {
    let mut s = Screen::new("parts");
    let before = everything(&s.dir);
    s.app.change_list(&Node::Parts(0, ListKind::Scripts), lists_ui::Change::NewPart(ListKind::Scripts));
    s.frame(vec![]);
    s.frame(vec![Event::Text("tools".into())]);
    s.click("Crear");
    assert!(s.sees("el proyecto ya tiene un script que se llama tools"));
    s.frame(vec![]);
    s.key(Key::A, Modifiers::COMMAND);
    s.frame(vec![Event::Text("Fresh".into())]);
    s.click("Crear");
    s.frame(vec![]);
    assert_eq!(s.app.script.as_ref().unwrap().text, "procedure Main;\nbegin\n\nend;\n");
    // A step can call it before it is saved.
    s.app.go_to("First", None);
    let ctx = s.ctx.clone();
    s.app.run(&ctx, steps_ui::Action::AddRoutine);
    s.frame(vec![]);
    s.frame(vec![Event::Text("Fresh Main".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert!(s.app.picker.is_none() && s.sees("Fresh.Main"), "{:?}", s.app.message);
    s.app.travel(true);
    s.app.change_list(&Node::Stores(0), lists_ui::Change::NewPart(ListKind::Tables));
    s.frame(vec![]);
    s.frame(vec![Event::Text("Bills".into())]);
    s.click("Crear");
    s.frame(vec![]);
    let table = s.app.session.table(&s.app.table.as_ref().unwrap().file).unwrap();
    assert_eq!((table.columns.len(), table.rows.len()), (2, 1));
    // A copy has its own name inside.
    let i = s.app.session.suite.as_ref().unwrap().projects[0].tables.iter().position(|t| t.name == "Prices").unwrap();
    s.app.change_list(&Node::Part(0, ListKind::Tables, i), lists_ui::Change::CopyPart);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Crear");
    s.key(Key::S, Modifiers::CTRL);
    let read = |f: &str| std::fs::read_to_string(s.dir.join(f)).unwrap();
    assert!(read("P/Stores/Tables/Prices_copia.tcTbl").contains(r#"Name="Prices_copia""#));
    assert!(read("P/Script/Script.tcScript").contains(r#"name="Fresh""#) && read("P/Script/Fresh.sd").starts_with('\u{feff}'));
    // Out of the project: a script that another one uses, only after saying who.
    let at = |s: &Screen, kind: ListKind, name: &str| Node::Part(0, kind, s.app.session.suite.as_ref().unwrap().projects[0].files(kind).iter().position(|t| t.name == name).unwrap());
    let (tools, fresh) = (at(&s, ListKind::Scripts, "Tools"), at(&s, ListKind::Scripts, "Fresh"));
    s.app.change_list(&tools, lists_ui::Change::Remove);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.sees("Se usa en este sitio:") && s.sees("More") && s.sees("este proyecto") && s.sees("Quitar de todas formas"), "{:?}", s.texts);
    s.click("Cancelar");
    take(&mut s, &fresh);
    assert!(matches!(&s.app.message, Some((true, _))), "{:?}", s.app.message);
    for _ in 0..4 {
        s.key(Key::Z, Modifiers::CTRL);
    }
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
}

#[test]
fn a_new_project_and_a_new_suite() {
    let mut s = Screen::new("newproject");
    let before = everything(&s.dir);
    s.app.change_list(&Node::Project(0), lists_ui::Change::NewProject);
    s.frame(vec![]);
    s.frame(vec![Event::Text("P".into())]);
    s.click("Crear");
    assert!(s.sees("ya existe"));
    s.frame(vec![]);
    s.key(Key::A, Modifiers::COMMAND);
    s.frame(vec![Event::Text("Q nuevo".into())]);
    s.click("Crear");
    s.frame(vec![]);
    let q = |s: &Screen| s.app.session.suite.as_ref().unwrap().projects.iter().find(|p| p.name == "Q nuevo").map(|p| (p.keywords.len(), p.scripts.iter().map(|x| x.name.clone()).collect::<Vec<_>>(), p.tables.len(), p.maps.len(), p.items.len(), p.problems.len()));
    assert_eq!(q(&s), Some((0, vec!["Tools".to_string(), "More".into()], 0, 1, 0, 0)));
    assert!(s.app.chosen == Some(Chosen::Project(1)));
    // It takes tests as any other one.
    s.app.change_list(&Node::Project(1), lists_ui::Change::NewTest);
    s.frame(vec![]);
    s.frame(vec![Event::Text("Newest".into())]);
    s.frame(vec![]);
    s.click("Crear");
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.dir.join("Q nuevo/K/Newest.tcKDTest").exists() && s.file(0).contains(r#"path="..\Q nuevo\Q nuevo.mds""#), "{:?}", s.app.message);
    s.app.ask_for_new_suite();
    s.frame(vec![]);
    s.frame(vec![Event::Text("T".into())]);
    s.frame(vec![]);
    s.click("P");
    s.click("Crear");
    s.frame(vec![]);
    let suite = s.app.session.suite.as_ref().unwrap();
    assert_eq!((suite.name.as_str(), suite.projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>()), ("T", vec!["P"]));
    // What there was is as it was, but for the suite.
    let now = everything(&s.dir);
    assert!(before.iter().all(|(f, text)| f.ends_with("S.pjs") || now[f] == *text));
}

/// Opens the window for a place of the tree, and says what it offers and what is chosen in it.
fn adding(s: &mut Screen, node: Node, change: lists_ui::Change) -> (Vec<create_ui::New>, create_ui::New, create_ui::Side) {
    (s.app.creating, s.app.asking) = (None, None);
    s.app.change_list(&node, change);
    s.frame(vec![]);
    s.frame(vec![]);
    let a = s.app.creating.as_ref().unwrap();
    (a.kinds.clone(), a.now, a.side)
}

#[test]
fn the_window_that_adds_opens_on_what_is_wanted() {
    use create_ui::{New, Side};
    use lists_ui::Change;
    let mut s = Screen::new("kinds");
    // There are no other projects: a new one. With one near, it is offered.
    assert_eq!(adding(&mut s, Node::Suite, Change::New), (vec![New::Project], New::Project, Side::New));
    s.app.session.create_project(None, "Near", None).unwrap();
    s.app.session.undo();
    s.frame(vec![]);
    assert_eq!(adding(&mut s, Node::Suite, Change::New).2, Side::Old);
    assert_eq!(adding(&mut s, Node::Tests(0), Change::New), (vec![New::Test], New::Test, Side::New));
    assert_eq!(adding(&mut s, Node::Parts(0, ListKind::Scripts), Change::New), (vec![New::Script], New::Script, Side::New));
    assert_eq!(adding(&mut s, Node::Stores(0), Change::New), (vec![New::Table, New::Region, New::File, New::Xml, New::Db, New::Object], New::Table, Side::New));
    // A project has all of it, and it begins with what is being seen.
    let all = vec![New::Test, New::Script, New::Table, New::App, New::Region, New::File, New::Xml, New::Db, New::Object, New::Events, New::Images];
    assert_eq!(adding(&mut s, Node::Project(0), Change::New), (all.clone(), New::Test, Side::New));
    assert!(s.app.creating.as_ref().unwrap().plan);
    s.app.choose(Chosen::Part(0, ListKind::Scripts, 0));
    assert_eq!(adding(&mut s, Node::Project(0), Change::NewAny), (all.clone(), New::Script, Side::New));
    // What is asked for as a copy says of what.
    s.app.choose(Chosen::Suite);
    assert_eq!(adding(&mut s, Node::Part(0, ListKind::Scripts, 0), Change::CopyPart), (vec![New::Script], New::Script, Side::New));
    assert!(s.sees("Partir de") && s.sees("Tools_copia"), "{:?}", s.texts);
    // The name that is offered is one that is free, what is typed stays, and the marks too.
    adding(&mut s, Node::Project(0), Change::New);
    assert_eq!(s.app.asking.as_ref().unwrap().name(), "Test1");
    s.click("Script Unit");
    assert_eq!(s.app.asking.as_ref().unwrap().name(), "Unit1");
    s.frame(vec![Event::Text("Mine".into())]);
    s.click("Table");
    assert_eq!(s.app.asking.as_ref().unwrap().name(), "Mine");
    s.click("Ya existe");
    assert!(s.sees("Elegir del disco…") && s.app.creating.as_ref().unwrap().side == Side::Old);
    s.click("Nuevo");
    s.click("Script Unit");
    s.click("Crear");
    s.frame(vec![]);
    assert!(s.app.session.suite.as_ref().unwrap().projects[0].scripts.iter().any(|x| x.name == "Mine") && s.app.creating.is_none(), "{:?}", s.app.message);
}

#[test]
fn what_already_exists_is_marked_and_added() {
    use lists_ui::Change;
    let mut s = Screen::new("marks");
    // Another project, with a test and two scripts that the first one does not have.
    let made = s.app.session.create_project(None, "Near", None).unwrap();
    let home = made.parent().unwrap().to_path_buf();
    let p = s.app.session.suite.as_ref().unwrap().projects.len() - 1;
    s.app.session.create_test(p, "Sell", &home.join("KeywordTests"), None, None).unwrap();
    for name in ["Kit", "Rates"] {
        s.app.session.create_script(p, name, &home.join("Script"), None).unwrap();
    }
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let has = |s: &Screen, kind: ListKind| s.app.session.suite.as_ref().unwrap().projects[0].files(kind).iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    // Marked in two kinds, and added at once.
    adding(&mut s, Node::Project(0), Change::Existing);
    s.click("Sell");
    s.click("Script Unit");
    s.click("Kit");
    s.click("Rates");
    s.click("Rates");
    assert!(s.sees("Añadir (2)"), "{:?}", s.texts);
    s.click("Añadir (2)");
    s.frame(vec![]);
    assert!(s.app.creating.is_none() && has(&s, ListKind::Keywords).contains(&"Sell".into()) && has(&s, ListKind::Scripts).contains(&"Kit".into()) && !has(&s, ListKind::Scripts).contains(&"Rates".into()), "{:?}", s.app.message);
    assert!(listed(&s, 0).contains(&"Sell".to_string()));
    // Without marks, `Intro` takes the one with the cursor. What is already here is not offered.
    adding(&mut s, Node::Parts(0, ListKind::Scripts), Change::Existing);
    assert!(s.sees("1 de 1, que tienen otros proyectos"), "{:?}", s.texts);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(has(&s, ListKind::Scripts).contains(&"Rates".into()), "{:?}", s.app.message);
    // A path that is pasted is that file, and what is wrong with it is said in the window.
    let far = s.dir.join("far");
    std::fs::create_dir_all(&far).unwrap();
    std::fs::write(far.join("Kit.sd"), "procedure X;\nbegin\nend;\n").unwrap();
    adding(&mut s, Node::Parts(0, ListKind::Scripts), Change::Existing);
    s.frame(vec![Event::Text(format!("\"{}\"", far.join("Kit.sd").display()))]);
    s.click("Añadir");
    s.frame(vec![]);
    assert!(s.app.creating.is_some() && s.sees("ya tiene otro que se llama Kit"), "{:?}", s.texts);
    // Without the list it can be made; the first program that already exists brings it too, and undoing takes it away.
    std::fs::write(far.join("APP.exe"), "").unwrap();
    adding(&mut s, Node::Project(0), Change::New);
    s.click("Tested Application");
    assert!(s.sees("Nuevo") && s.sees("Ya existe") && s.app.creating.as_ref().unwrap().side == create_ui::Side::New, "{:?}", s.texts);
    s.click("Ya existe");
    s.frame(vec![Event::Text(far.join("APP.exe").display().to_string())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    let apps = |s: &Screen| s.app.session.suite.as_ref().unwrap().projects[0].extras.iter().filter(|x| x.kind == openguitest_studio::suite::ExtraKind::Apps).flat_map(|x| x.entries.iter().map(|e| e.name.clone())).collect::<Vec<_>>();
    assert_eq!(apps(&s), ["APP"], "{:?}", s.app.message);
    assert!(matches!(s.app.chosen, Some(Chosen::Extra(0, _))), "{:?}", s.app.message);
    s.click("Deshacer");
    assert!(apps(&s).is_empty() && s.app.session.suite.as_ref().unwrap().projects[0].extras.is_empty());
    s.click("Rehacer");
    assert_eq!(apps(&s), ["APP"]);
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(1).contains(r#"type="Tested Applications""#) && s.dir.join("P/TestedApps/TestedApps.tcTAs").exists());
    // The other project can take it from there.
    assert_eq!({
        let mut near = s.app.session.near(Some(1), openguitest_studio::session::near::Near::Programs, vec![], || {});
        near.wait();
        near.all().iter().map(|x| x.0.clone()).collect::<Vec<_>>()
    }, ["APP"]);
    // All the kinds are always there, but those that cannot be here do nothing.
    adding(&mut s, Node::Parts(0, ListKind::Scripts), Change::New);
    assert!(["Project Suite", "Project", "Keyword Test", "Script Unit", "Table", "Tested Application", "Name Mapping"].iter().all(|n| s.texts.iter().any(|(t, _)| t == n)), "{:?}", s.texts);
    s.click("Keyword Test");
    assert_eq!(s.app.creating.as_ref().unwrap().now, create_ui::New::Script);
    // And say why, and where they can be.
    let at = s.texts.iter().rev().find(|(t, _)| t == "Name Mapping").unwrap().1.center();
    s.frame(vec![Event::PointerMoved(at)]);
    for _ in 0..12 {
        s.frame(vec![]);
    }
    assert!(s.sees("Solo puede haber un mapa de nombres en cada proyecto, y P ya tiene el suyo"), "{:?}", s.texts);
    let why = |s: &Screen, kind| s.app.why_not(s.app.creating.as_ref().unwrap(), kind);
    assert_eq!(why(&s, create_ui::New::Table), "Aquí solo se puede añadir un script. Para añadir una tabla, usa el «+» de P");
    s.click("Cancelar");
    adding(&mut s, Node::Suite, Change::New);
    assert!(why(&s, create_ui::New::App).starts_with("Para añadir un programa, usa el «+» del proyecto") && why(&s, create_ui::New::Suite).contains("no va dentro de otra"));
    while !s.app.session.suite.as_ref().unwrap().projects.is_empty() {
        s.app.session.remove_project(0).unwrap();
    }
    assert_eq!(why(&s, create_ui::New::App), "Hay que añadir antes un proyecto: un programa va dentro de él");
    while s.app.session.modified().len() > 0 {
        s.app.session.undo();
    }
    s.click("Cancelar");
    // The `+` of a project opens it too, with all of it. The lists do not have one.
    let tool = |s: &Screen, name: &str| s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", name.to_string())))).is_some();
    assert!(tool(&s, "Añadir a la suite") && tool(&s, "Añadir a Near") && !tool(&s, "Añadir a KeywordTests"));
    s.click("Añadir a P");
    s.frame(vec![]);
    assert_eq!(s.app.creating.as_ref().unwrap().kinds.len(), 11);
    s.click("Cancelar");
    assert!(s.app.creating.is_none() && s.app.asking.is_none());
}

#[test]
fn a_project_without_a_map_can_have_one() {
    let mut s = Screen::new("bare");
    s.app.session.create_project(None, "Bare", None).unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let bare = s.dir.join("Bare/Bare.mds");
    let text: String = std::fs::read_to_string(&bare).unwrap().lines().filter(|l| !l.contains("Name Mapping")).map(|l| format!("{l}\r\n")).collect();
    std::fs::write(&bare, text).unwrap();
    std::fs::remove_file(s.dir.join("Bare/NameMapping.tcNM")).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.frame(vec![]);
    assert!(adding(&mut s, Node::Project(1), lists_ui::Change::New).0.contains(&create_ui::New::Map));
    s.click("Name Mapping");
    s.click("Crear");
    s.frame(vec![]);
    let map = s.app.chosen == Some(Chosen::Map(1));
    // Its first table, with nothing in its `Stores` yet.
    adding(&mut s, Node::Project(1), lists_ui::Change::NewPart(ListKind::Tables));
    assert!(s.sees("Añadir a Bare") && s.app.asking.as_ref().unwrap().name() == "Table1", "{:?}", s.app.message);
    s.click("Crear");
    s.frame(vec![]);
    assert_eq!(s.app.session.suite.as_ref().unwrap().projects[1].tables.len(), 1, "{:?}", s.app.message);
    assert!(map && s.app.session.suite.as_ref().unwrap().projects[1].maps.len() == 1);
}

#[test]
fn a_suite_is_opened_from_the_same_window() {
    let mut s = Screen::new("opensuite");
    let other = s.app.session.create_suite(None, "Other", &[]).unwrap();
    s.key(Key::O, Modifiers::CTRL);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Abrir o crear una suite") && s.sees("Abrir") && s.sees("Nueva") && !s.sees("Añadir (1)"), "{:?}", s.texts);
    s.frame(vec![Event::Text("other.pjs".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.app.creating.is_none() && s.app.session.suite.as_ref().is_some_and(|x| x.path == other), "{:?}", s.app.message);
}

#[test]
fn a_suite_begins_from_nothing() {
    let mut s = Screen::new("blank");
    let home = s.dir.join("Mine");
    std::fs::create_dir_all(&home).unwrap();
    s.app = Studio::new(&s.ctx, Settings::default(), None);
    s.frame(vec![]);
    s.click("Suite nueva…");
    s.frame(vec![]);
    s.frame(vec![Event::Text("Shop".into())]);
    if let Some(lists_ui::Asking::Suite { home: h, .. }) = &mut s.app.asking {
        *h = "Mine".into();
    }
    s.click("Crear");
    assert!(s.sees("escribe la carpeta entera"), "{:?}", s.texts);
    if let Some(lists_ui::Asking::Suite { home: h, .. }) = &mut s.app.asking {
        *h = home.display().to_string();
    }
    s.frame(vec![]);
    s.click("Crear");
    s.frame(vec![]);
    let suite = s.app.session.suite.as_ref().unwrap();
    let p = &suite.projects[0];
    assert_eq!((suite.name.as_str(), suite.projects.len(), p.name.as_str(), p.maps.len(), p.properties.len()), ("Shop", 1, "Shop", 1, 9));
    assert!(p.problems.is_empty() && home.join("Shop/Shop.pjs").exists() && home.join("Shop/Shop.mds").exists(), "{:?}", p.problems);
    // The program is the one that it opens.
    assert_eq!(s.app.session.program(0), None);
    let apps = p.extras.iter().find(|x| x.kind == openguitest_studio::suite::ExtraKind::Apps).unwrap().path.clone();
    s.app.session.add_program(&apps, &s.dir.join("bin/Shop Desk.exe")).unwrap();
    assert_eq!(s.app.session.program(0).as_deref(), Some("Shop Desk"));
    // A test, whose first control brings the program to the map.
    s.app.change_list(&Node::Project(0), lists_ui::Change::NewTest);
    s.frame(vec![]);
    s.frame(vec![Event::Text("Sell".into())]);
    s.frame(vec![]);
    s.click("Crear");
    let file = s.app.session.suite.as_ref().unwrap().projects[0].keywords[0].path.clone();
    let control = |class: &str, name: &str| openguitest_studio::mapping::Control { class: class.into(), name: name.into() };
    let (alias, some, left) = s.app.session.map_control(0, None, &[control("TMain", "Main"), control("TButton", "btnSell")], Some(&file)).unwrap();
    assert_eq!((alias.as_str(), some, left.len()), ("Aliases.Shop_Desk.Main.btnSell", true, 0));
    s.app.session.insert_steps(&file, &[], 0, &openguitest_studio::steps::given("button", &alias, &[]).unwrap()).unwrap();
    // And what else a project has.
    let home = home.join("Shop");
    s.app.session.create_script(0, "Helpers", &home.join("Script"), None).unwrap();
    s.app.session.create_table(0, "Prices", &home.join("Stores/Tables"), None, &alias, (2, 1)).unwrap();
    s.app.session.create_project(None, "Second", None).unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let mut again = Session::new(Settings::default());
    again.open_suite(&home.join("Shop.pjs")).unwrap();
    let suite = again.suite.as_ref().unwrap();
    let p = &suite.projects[0];
    assert_eq!((suite.projects.len(), p.keywords.len(), p.scripts.len(), p.tables.len(), p.items.len()), (2, 1, 1, 1, 1));
    assert!(suite.projects.iter().all(|p| p.problems.is_empty()));
    assert_eq!(again.program(0).as_deref(), Some("Shop Desk"));
    s.frame(vec![]);
    assert!(s.sees("test") && s.sees("Sell"), "{:?}", s.texts);
}

#[test]
fn a_suite_and_a_project_are_changed_as_in_testcomplete() {
    let mut s = Screen::new("suitetable");
    const SETTINGS: &str = r#"	<settings key="{S}">
		<setting name="Playback_ErrHandling_OnError" type="6" rowIndex="1" colIndex="1">
			<data>
				<row val0="Continue running" val1="0" />
				<row val0="Stop project" val1="1" />
			</data>
		</setting>
		<setting name="Playback_OverlappingWindow_IgnoreOverlappingWindow" type="1" value="True" />
		<setting name="Playback_Runtime_AutoWaitTimeout" type="2" value="5000" />
		<setting name="Playback_StopOnError" type="1" value="True" />
	</settings>
"#;
    let project = FILES[1].1.replace("</Root>", &format!("{SETTINGS}</Root>"));
    std::fs::write(s.dir.join("P/P.mds"), &project).unwrap();
    s.app = Studio::new(&s.ctx, Settings::default(), Some(s.dir.join("S/S.pjs")));
    s.app.choose(Chosen::Suite);
    s.frame(vec![]);
    s.frame(vec![]);
    let place = s.dir.join("P").join("P.mds").display().to_string();
    for t in ["Se ejecuta", "Parar si falla", "Nombre", "Ubicación", place.as_str()] {
        assert!(s.sees(t), "{t}: {:?}", s.texts);
    }
    // Each box, in its column, changes its own thing.
    let row = s.texts.iter().find(|(x, _)| *x == place).unwrap().1.center().y;
    for (column, before, after) in [("Parar si falla", "stopOnError=\"True\"", "stopOnError=\"False\""), ("Se ejecuta", "enabled=\"True\"", "enabled=\"False\"")] {
        let x = s.texts.iter().find(|(x, _)| x == column).unwrap().1.center().x;
        s.click_at(egui::pos2(x, row));
        s.key(Key::S, Modifiers::CTRL);
        assert_eq!(s.file(0), FILES[0].1.replace(before, after), "{column}: {:?}", s.app.message);
        s.key(Key::Z, Modifiers::CTRL);
        s.key(Key::S, Modifiers::CTRL);
        assert_eq!(s.file(0), FILES[0].1);
    }
    // The settings: a number, a box and a list, that keeps another one with it.
    s.app.choose(Chosen::Project(0));
    s.frame(vec![]);
    s.click("Propiedades");
    s.frame(vec![]);
    for t in ["Espera máxima", "Auto-wait timeout", "Al fallar un paso", "Stop project", "Ignore overlapping window"] {
        assert!(s.sees(t), "{t}: {:?}", s.texts);
    }
    assert!(!s.sees("Pausa entre acciones") && !s.sees("Ventanas inesperadas"));
    s.click("5000");
    s.key(Key::A, Modifiers::COMMAND);
    s.frame(vec![Event::Text("mucho".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    assert!(s.sees("tiene que ser un número entero"), "{:?}", s.texts);
    s.click("mucho");
    s.key(Key::A, Modifiers::COMMAND);
    s.frame(vec![Event::Text("8000".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.click("Stop project");
    s.frame(vec![]);
    s.click("Continue running");
    s.key(Key::S, Modifiers::CTRL);
    let now = project.replace("5000", "8000").replace("rowIndex=\"1\"", "rowIndex=\"0\"").replace("StopOnError\" type=\"1\" value=\"True\"", "StopOnError\" type=\"1\" value=\"False\"");
    assert_eq!(s.file(1), now, "{:?}", s.app.message);
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(s.file(1), project);
}

#[test]
fn the_first_table_of_a_project_makes_its_place() {
    const STORES: &str = "\t\t<child name=\"Stores\" key=\"{6}\" path=\"Stores\\Stores.tcStores\" />\n";
    // Without `Stores`, and with one that has nothing.
    for empty in [false, true] {
        let mut s = Screen::new(if empty { "emptystores" } else { "nostores" });
        std::fs::remove_dir_all(s.dir.join("P/Stores")).unwrap();
        if empty {
            std::fs::create_dir_all(s.dir.join("P/Stores")).unwrap();
            std::fs::write(s.dir.join("P/Stores/Stores.tcStores"), openguitest_studio::lists::new_stores()).unwrap();
        } else {
            assert!(FILES[1].1.contains(STORES));
            std::fs::write(s.dir.join("P/P.mds"), FILES[1].1.replace(STORES, "")).unwrap();
        }
        s.app = Studio::new(&s.ctx, Settings::default(), Some(s.dir.join("S/S.pjs")));
        let before = everything(&s.dir);
        let tables = |s: &Screen| s.app.session.suite.as_ref().unwrap().projects[0].tables.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        s.app.change_list(&Node::Project(0), lists_ui::Change::NewPart(ListKind::Tables));
        s.frame(vec![]);
        s.frame(vec![Event::Text("Primera".into())]);
        s.frame(vec![]);
        s.click("Crear");
        s.frame(vec![]);
        assert_eq!(tables(&s), ["Primera"], "{:?}", s.app.message);
        // Undone and done again, saved or not.
        s.key(Key::Z, Modifiers::CTRL);
        assert!(tables(&s).is_empty() && s.app.session.modified().is_empty(), "{:?}", s.app.session.modified());
        s.key(Key::Y, Modifiers::CTRL);
        assert_eq!(tables(&s), ["Primera"]);
        s.key(Key::S, Modifiers::CTRL);
        let read = |s: &Screen, f: &str| std::fs::read_to_string(s.dir.join(f)).unwrap();
        assert!(read(&s, "P/Stores/Tables/Primera.tcTbl").contains("<Table Name=\"Primera\">"));
        assert!(read(&s, "P/Stores/Tables/Tables.tcTbls").contains("path=\"Primera.tcTbl\""));
        assert!(read(&s, "P/Stores/Stores.tcStores").contains("pluginName=\"Stores\" path=\"Tables\\Tables.tcTbls\""));
        assert_eq!(read(&s, "P/P.mds").matches("Stores.tcStores").count(), 1);
        // The second one goes to the same place, and what is read from the disk is the same.
        let folder = s.dir.join("P/Stores/Tables");
        s.app.session.create_table(0, "Segunda", &folder, None, "", (1, 1)).unwrap();
        s.key(Key::S, Modifiers::CTRL);
        let again = Studio::new(&s.ctx, Settings::default(), Some(s.dir.join("S/S.pjs")));
        assert_eq!(again.session.suite.as_ref().unwrap().projects[0].tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Primera", "Segunda"]);
        s.key(Key::Z, Modifiers::CTRL);
        s.key(Key::Z, Modifiers::CTRL);
        s.key(Key::S, Modifiers::CTRL);
        assert_eq!(everything(&s.dir), before);
    }
}

#[test]
fn the_names_of_the_steps_go_with_them_to_another_project() {
    use openguitest_studio::mapping::Control;
    let mut s = Screen::new("bringnames");
    let control = |c: &str, n: &str| Control { class: c.into(), name: n.into() };
    s.app.session.map_control(0, None, &[control("TFormZ", "FormZ"), control("TEdit", "edOne")], None).unwrap();
    s.app.session.map_control(0, None, &[control("TFormZ", "FormZ"), control("TEdit", "edTwo")], None).unwrap();
    s.app.session.save_all().unwrap();
    s.app.session.create_project(None, "Made", Some(0)).unwrap();
    let has = |s: &Screen, p: usize, alias: &str| s.app.session.catalog(&s.app.session.suite.as_ref().unwrap().projects[p]).map.has(alias);
    // The new one begins with the same map. Without what it does not use, only the program is left.
    assert!(has(&s, 1, "Aliases.APP.FormZ.edOne"));
    s.app.session.remove_unused(1).unwrap();
    assert!(has(&s, 1, "Aliases.APP") && !has(&s, 1, "Aliases.APP.FormZ") && has(&s, 0, "Aliases.APP.FormZ.edOne"));
    let folder = s.app.session.test_folders(1).remove(0);
    s.app.session.create_test(1, "Other", &folder, None, Some((&[], 0))).unwrap();
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    let place = Place::Step(s.app.test.clone().unwrap().0, vec![1], 0);
    s.app.session.set(&place, "Aliases.APP.FormZ.edOne").unwrap();
    s.app.run(&s.ctx.clone(), steps_ui::Action::Copy);
    s.app.go_to("Other", None);
    s.frame(vec![]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Paste);
    assert_eq!(s.app.message, Some((true, "1 control añadido al mapa de nombres".into())));
    // Only what the steps use, and both things are undone at once.
    assert!(has(&s, 1, "Aliases.APP.FormZ.edOne") && !has(&s, 1, "Aliases.APP.FormZ.edTwo"));
    s.key(Key::Z, Modifiers::CTRL);
    assert!(!has(&s, 1, "Aliases.APP.FormZ") && s.app.session.test(&s.app.test.clone().unwrap().0).unwrap().steps.is_empty());
    // Again, now there is nothing to say of the second time.
    s.app.run(&s.ctx.clone(), steps_ui::Action::Paste);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Paste);
    assert!(s.app.message.is_none(), "{:?}", s.app.message);
    // A whole test takes its own too.
    s.app.session.remove_unused(0).unwrap();
    let test = s.app.test.clone().unwrap().0;
    assert!(has(&s, 0, "Aliases.APP.FormZ.edOne") && !has(&s, 0, "Aliases.APP.FormZ.edTwo"), "it is used by a test of the folder");
    s.app.list_test(0, &test, Some((vec![], 0))).unwrap();
    assert!(has(&s, 0, "Aliases.APP.FormZ.edOne"));
}

#[test]
fn an_object_out_of_the_map_is_said_and_added() {
    let mut s = Screen::new("unmapped");
    s.app.inspect_for_tests(fake_with_new_control);
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    let place = Place::Step(s.app.test.clone().unwrap().0, vec![1], 0);
    s.app.session.set(&place, "Aliases.APP.FormA.Accept").unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(!s.sees("No está en el mapa de nombres"));
    s.app.session.set(&place, "Aliases.APP.FormA.edNothing").unwrap();
    s.frame(vec![]);
    assert!(s.sees("No está en el mapa de nombres: se busca por su nombre"), "{:?}", s.texts);
    s.click("Añadirlo");
    wait_for(&mut s, "Aliases.APP.FormA.edNothing no se ve ahora en la aplicación");
    s.app.session.set(&place, "Aliases.APP.FormA.edNew").unwrap();
    s.frame(vec![]);
    s.click("Añadirlo");
    wait_for(&mut s, "Aliases.APP.FormA.edNew añadido al mapa de nombres");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(!s.sees("se busca por su nombre"), "{:?}", s.texts);
    // It is also pointed at without being in the map.
    s.app.session.undo();
    s.app.map_changed();
    s.app.run(&s.ctx.clone(), steps_ui::Action::Object(steps_ui::See::InProgram));
    wait_for(&mut s, "edNew   TEdit");
    wait_for(&mut s, "TEdit · 70×20");
}

#[test]
fn programs_out_of_place_are_kept_apart_and_what_is_not_used_is_taken_out() {
    let mut s = Screen::new("aside");
    let map = s.dir.join("P/Map.tcNM");
    let text = FILES[4].1.replace("\r\n", "\n");
    let real = |name: &str, key: &str| format!("\t\t\t\t\t<Child Name=\"{name}\" Key=\"{{{key}}}\">\n\t\t\t\t\t\t<Properties>\n\t\t\t\t\t\t\t<Property Name=\"ProcessName\">\n\t\t\t\t\t\t\t\t<Value Value=\"{name}\" />\n\t\t\t\t\t\t\t</Property>\n\t\t\t\t\t\t</Properties>\n\t\t\t\t\t</Child>\n");
    let text = text.replacen("\t\t\t\t\t<Child Name=\"APP\" Key", &format!("{}{}\t\t\t\t\t<Child Name=\"APP\" Key", real("explorer", "8"), real("Music", "9")), 1)
        .replacen("\t\t<Child Name=\"APP\" Owner", "\t\t<Child Name=\"explorer\" Owner=\"{8}\" />\n\t\t<Child Name=\"Music\" Owner=\"{9}\" />\n\t\t<Child Name=\"APP\" Owner", 1);
    std::fs::write(&map, &text).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.go_to("First", None);
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("click"));
    // No project opens it, but a test uses it.
    s.app.session.set(&Place::Step(s.app.test.clone().unwrap().0, vec![1], 0), "Aliases.explorer").unwrap();
    s.app.session.save_all().unwrap();
    s.app.choose(Chosen::Map(0));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("explorer   otro programa") && s.sees("el programa que se prueba") && !s.sees("Music"), "{:?}", s.texts);
    s.click("Otros programas (1)");
    s.frame(vec![]);
    assert!(s.sees("Music   otro programa"), "{:?}", s.texts);
    // What nothing uses, after asking.
    s.click("Solo los que no se usan");
    s.frame(vec![]);
    s.click("Quitarlos del mapa…");
    s.frame(vec![]);
    assert!(s.sees("ningún test, script, tabla ni plan"), "{:?}", s.texts);
    s.click("Cancelar");
    s.frame(vec![]);
    assert!(s.app.session.modified().is_empty());
    s.click("Quitarlos del mapa…");
    s.frame(vec![]);
    s.click("Quitarlos");
    s.frame(vec![]);
    assert!(s.app.message.as_ref().is_some_and(|m| m.0 && m.1.contains("del mapa de nombres. Falta guardarlo")), "{:?}", s.app.message);
    let left: Vec<String> = s.app.objects().iter().map(|o| o.alias.clone()).collect();
    assert!(left.contains(&"Aliases.explorer".to_string()) && left.contains(&"Aliases.APP".to_string()) && !left.contains(&"Aliases.Music".to_string()), "{left:?}");
    s.app.session.undo();
    assert_eq!(s.app.session.text_for_tests(&map).unwrap(), text);
}

#[test]
fn two_projects_of_a_suite_do_not_share_keys() {
    let mut s = Screen::new("samekeys");
    // Copied by hand, with the keys of the first one.
    for (file, text) in FILES.iter().filter(|f| f.0.starts_with("P/")) {
        let path = s.dir.join(file.replace("P/P.mds", "P/Copy.mds").replacen("P/", "Copy/", 1));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let copy = s.dir.join("Copy/Copy.mds");
    let why = s.app.session.add_project(&copy).unwrap_err();
    assert!(why.contains("Copy y P tienen elementos con la misma clave") && why.contains(" más"), "{why}");
    assert!(s.app.session.modified().is_empty());
    let told = |s: &Screen| s.app.session.troubles().iter().flat_map(|t| &t.troubles).filter(|t| t.text.contains("misma clave")).map(|t| t.text.clone()).collect::<Vec<_>>();
    // One made here has its own, also for what both use.
    let made = s.app.session.create_project(None, "Made", Some(0)).unwrap();
    let test = s.dir.join("P/K/First.tcKDTest");
    s.app.session.add_test(1, &test, Some((&[], 0))).unwrap();
    assert!(s.app.session.same_keys(&made, &[&s.dir.join("P/P.mds")]).is_empty() && told(&s).is_empty(), "{:?}", told(&s));
    // A suite that already had them says so.
    let mut suite = s.file(0);
    let end = suite.find("</children>").unwrap();
    suite.insert_str(end, "<child name=\"Copy\" key=\"{COPY}\" path=\"..\\Copy\\Copy.mds\" />");
    let end = suite.rfind("</children>").unwrap();
    suite.insert_str(end, "<testItem key=\"{COPY}\" enabled=\"True\" />");
    std::fs::write(s.dir.join("S/S.pjs"), suite).unwrap();
    s.app = Studio::new(&s.ctx, Settings::default(), Some(s.dir.join("S/S.pjs")));
    assert_eq!(told(&s).len(), 1, "{:?}", told(&s));
}

#[test]
fn the_variables_of_a_suite_have_their_tab() {
    let mut s = Screen::new("suitevars");
    // As a suite that had them and has them no more.
    let whole = s.file(0).replace("</Root>", "\t<variables key=\"{V}\">\n\t\t<data Version=\"4\" />\n\t</variables>\n</Root>");
    std::fs::write(s.dir.join("S/S.pjs"), whole).unwrap();
    s.app = Studio::new(&s.ctx, Settings::default(), Some(s.dir.join("S/S.pjs")));
    s.app.recent.no_palette = true;
    s.app.choose(Chosen::Suite);
    s.frame(vec![]);
    s.click("Variables (0)");
    assert!(s.sees("Esta suite no tiene variables"), "{:?}", s.texts);
    s.click("Añadir variable");
    s.frame(vec![]);
    s.frame(vec![Event::Text("Shared".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("Variables (1)") && s.sees("sin usar"), "{:?}", s.app.message);
    let suite = s.app.session.suite.as_ref().unwrap().path.clone();
    let tools = s.dir.join("P/Script/Tools.sd");
    s.app.session.open_script(&tools).unwrap();
    s.app.session.set_script(&tools, "procedure A;\nbegin\n  Log.Message(ProjectSuite.Variables.Shared);\nend;\n").unwrap();
    // With somebody that uses it, it neither goes nor changes its name.
    assert!(s.app.session.remove_variable(&suite, 0).unwrap_err().contains("Tools"));
    // The new name reaches it, in one step to undo.
    assert_eq!(s.app.session.rename_declared(&suite, true, 0, "Other").unwrap(), 1);
    assert!(s.app.session.script(&tools).unwrap().contains("ProjectSuite.Variables.Other"));
    s.app.session.undo();
    let told = |s: &Screen| s.app.session.troubles().iter().flat_map(|x| &x.troubles).filter(|t| t.text.contains("La suite no tiene la variable")).count();
    assert_eq!(told(&s), 0);
    // One that nobody makes is said, and one that some code adds is not.
    s.app.session.set_script(&tools, "procedure A;\nbegin\n  ProjectSuite.Variables.AddVariable('Made', 'String');\n  Log.Message(ProjectSuite.Variables.Lost + ProjectSuite.Variables.Made + ProjectSuite.Variables.Shared);\nend;\n").unwrap();
    assert_eq!(told(&s), 1);
    // The same with those of the project.
    s.app.session.set_script(&tools, "procedure A;\nbegin\n  Project.Variables.AddVariable('Made', 'String');\n  Log.Message(Project.Variables.Lost + Project.Variables.Made);\nend;\n").unwrap();
    let own: Vec<String> = s.app.session.troubles().iter().flat_map(|x| &x.troubles).map(|t| t.text.clone()).filter(|t| t.contains("El proyecto no tiene la variable")).collect();
    assert_eq!(own, ["El proyecto no tiene la variable Lost: fallará si no la da la línea de órdenes"]);
    s.app.session.undo();
    // With another suite that has the same project, its name stays.
    std::fs::create_dir_all(s.dir.join("S2")).unwrap();
    std::fs::write(s.dir.join("S2/S2.pjs"), FILES[0].1).unwrap();
    assert!(s.app.session.rename_declared(&suite, true, 0, "Other").unwrap_err().contains("S2"));
    s.app.session.save(&suite, false).unwrap();
    assert!(s.file(0).contains("<data Version=\"4\">\n\t\t\t<Items>") && s.file(0).contains("</data>\n\t</variables>") && s.file(0).contains("Name=\"Shared\""), "{}", s.file(0));
}

#[test]
fn what_is_renamed_reaches_the_scripts_of_every_language() {
    use openguitest_studio::languages::Language;
    for (language, code, after) in [
        (Language::JavaScript, "// Project.Variables.Rate\nfunction f(x) {\n  const t = { \"a\": ProjectSuite.Variables.Shared };\n  return `${Project.Variables.Rate} Rate` + KeywordTests.Begin.Run();\n}\n",
            "// Project.Variables.Rate\nfunction f(x) {\n  const t = { \"a\": ProjectSuite.Variables.Common };\n  return `${Project.Variables.Price} Rate` + KeywordTests.Start.Run();\n}\n"),
        (Language::VBScript, "' It's Project.Variables.Rate\nSub f\n  x = ProjectSuite.Variables.Shared & Project.Variables.Rate\n  KeywordTests.Begin.Run\nEnd Sub\n",
            "' It's Project.Variables.Rate\nSub f\n  x = ProjectSuite.Variables.Common & Project.Variables.Price\n  KeywordTests.Start.Run\nEnd Sub\n"),
        (Language::Python, "# It's Project.Variables.Rate\ndef f():\n  d = {\"a\": ProjectSuite.Variables.Shared, \"b\": Project.Variables.Rate}\n  KeywordTests.Begin.Run()\n",
            "# It's Project.Variables.Rate\ndef f():\n  d = {\"a\": ProjectSuite.Variables.Common, \"b\": Project.Variables.Price}\n  KeywordTests.Start.Run()\n"),
    ] {
        let mut s = Screen::new(&format!("rename-{}", language.name()));
        let whole = s.file(0).replace("</Root>", "\t<variables key=\"{V}\">\n\t\t<data Version=\"4\" />\n\t</variables>\n</Root>");
        std::fs::write(s.dir.join("S/S.pjs"), whole).unwrap();
        s.app = Studio::new(&s.ctx, Settings::default(), Some(s.dir.join("S/S.pjs")));
        let suite = s.app.session.suite.as_ref().unwrap().path.clone();
        let project = s.app.session.create_project_in(None, "Other", None, Some(language)).unwrap();
        let p = s.app.projects().iter().position(|x| file_id(&x.path) == file_id(&project)).unwrap();
        let folder = project.parent().unwrap().to_path_buf();
        let test = s.app.session.create_test(p, "Begin", &folder, None, None).unwrap();
        let unit = s.app.session.create_script(p, "Unit", &folder, None).unwrap();
        s.app.session.add_variable(&suite, "Shared", Type::Text).unwrap();
        s.app.session.add_variable(&project, "Rate", Type::Text).unwrap();
        s.app.session.set_script(&unit, code).unwrap();
        // They are used: they do not go, and nobody says that they are missing.
        assert!(s.app.session.remove_variable(&suite, 0).unwrap_err().contains("Unit") && s.app.session.remove_variable(&project, 0).unwrap_err().contains("Unit"), "{language:?}");
        assert_eq!(s.app.session.rename_declared(&suite, true, 0, "Common").unwrap(), 1, "{language:?}");
        assert_eq!(s.app.session.rename_declared(&project, true, 0, "Price").unwrap(), 1, "{language:?}");
        s.app.session.rename_file(ListKind::Keywords, &test, "Start").unwrap();
        assert_eq!(s.app.session.script(&unit).unwrap().replace("\r\n", "\n"), after, "{language:?}");
        // A script that another one asks for is used.
        let ask = match language { Language::VBScript => "'USEUNIT Unit\n", Language::Python => "import Unit\n", _ => "//USEUNIT Unit\n" };
        let other = s.app.session.create_script(p, "Second", &folder, None).unwrap();
        let idle = |s: &Screen| s.app.session.idle_files().iter().any(|f| f.1 == file_id(&unit));
        assert!(idle(&s), "{language:?}");
        s.app.session.set_script(&other, ask).unwrap();
        assert!(!idle(&s), "{language:?}");
        // And it follows its name, with the one that calls a routine of it.
        let call = if language == Language::Python { "def g():\n  Unit.f()\n" } else if language == Language::VBScript { "Sub g\n  Unit.f\nEnd Sub\n" } else { "function g() { Unit.f(); }\n" };
        s.app.session.set_script(&other, &format!("{ask}{call}")).unwrap();
        assert!(s.app.session.uses_of_routine("Unit", "f").iter().any(|u| u.name == "Second"), "{language:?}");
        s.app.session.rename_file(ListKind::Scripts, &unit, "Tools").unwrap();
        assert_eq!(s.app.session.script(&other).unwrap().replace("\r\n", "\n"), format!("{ask}{call}").replace("Unit", "Tools"), "{language:?}");
        s.app.session.undo();
        let lost = |s: &Screen| s.app.session.troubles().iter().flat_map(|x| &x.troubles).filter(|t| t.text.contains("no tiene la variable")).count();
        assert_eq!(lost(&s), 0, "{language:?}");
        s.app.session.set_script(&unit, code).unwrap();
        assert_eq!(lost(&s), 2, "{language:?}");
    }
}

#[test]
fn the_variables_of_a_project_have_their_tab() {
    let mut s = Screen::new("projectvars");
    let before = everything(&s.dir);
    s.app.choose(Chosen::Project(0));
    s.frame(vec![]);
    assert!(s.sees("Plan de ejecución"));
    s.click("Variables (0)");
    assert!(s.sees("Este proyecto no tiene variables"));
    s.click("Añadir variable");
    s.frame(vec![]);
    s.frame(vec![Event::Text("Shared".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.sees("Variables (1)") && s.sees("Shared") && s.sees("sin usar"), "{:?}", s.app.message);
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(1).contains(r#"<variables key="{V}">"#) && s.file(1).contains(r#"<Variable Name="Shared" Type="String" Local="False">"#));
    // A script that uses it does not let it go, and follows its name.
    s.app.go_to("More.Go", None);
    s.frame(vec![]);
    let more = s.dir.join(FILES[7].0);
    s.app.session.set_script(&more, "procedure Go;\nbegin\n  Log.Message(Project.Variables.shared);\nend;\n").unwrap();
    s.app.choose(Chosen::Project(0));
    s.frame(vec![]);
    s.click("Variables (1)");
    assert!(s.sees("1 archivo"));
    s.click("Quitar la variable");
    assert!(matches!(&s.app.message, Some((false, m)) if m.contains("se usa en More")), "{:?}", s.app.message);
    let mds = s.dir.join(FILES[1].0);
    s.app.set(&Place::DeclaredName(mds, true, 0), "Common").unwrap();
    assert!(s.app.session.script(&more).unwrap().contains("Project.Variables.Common"));
    while s.app.session.can_undo() {
        s.app.travel(true);
    }
    s.frame(vec![]);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
}

#[test]
fn a_text_is_replaced_in_the_whole_suite() {
    let mut s = Screen::new("replace");
    let before = everything(&s.dir);
    s.key(Key::H, Modifiers::CTRL | Modifiers::SHIFT);
    s.frame(vec![Event::Text("wait".into())]);
    s.frame(vec![]);
    s.click("Buscar");
    s.frame(vec![]);
    s.click("Reemplazar por (vacío, para quitarlo)");
    s.frame(vec![Event::Text("Pause".into())]);
    s.frame(vec![]);
    // The routine in one script, and its use in the other one.
    assert!(s.sees("Reemplazar en 2 sitios") && s.sees("procedure wait(obj);") | s.sees("procedure Wait(obj);") && s.sees("   →   "), "{:?}", s.texts);
    s.click("Ninguno");
    assert!(s.sees("Reemplazar en 0 sitios"));
    s.click("Todos");
    s.click("Reemplazar en 2 sitios");
    s.frame(vec![]);
    assert!(s.sees("Reemplazado en 2 sitios de 2 archivos") && s.sees("«wait» no está en la suite"), "{:?}", s.app.message);
    s.key(Key::S, Modifiers::CTRL);
    assert!(s.file(6).contains("procedure Pause(obj);") && s.file(7).contains("  Pause(Aliases.APP);"));
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(everything(&s.dir), before);
}

#[test]
fn a_routine_has_another_name_in_the_steps_too() {
    let mut s = Screen::new("replaceroutine");
    s.click("First");
    let test = s.dir.join(FILES[3].0);
    let step = |name: &str| format!(r#"<Operation Type="{{206B0810-0B42-45AB-90F5-9F8DF0D669D2}}"><Data TestName="{name}" Unit="Tools" /></Operation>"#);
    s.app.session.insert_steps(&test, &[], 1, &step("Broken")).unwrap();
    s.app.session.insert_steps(&test, &[], 1, &step("Gone")).unwrap();
    s.app.replace_with("Fixed");
    s.app.search_for("Broken");
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Reemplazar en 2 sitios");
    let said = |s: &Screen| s.app.session.test(&test).unwrap().steps.iter().map(|x| format!("{:?}", x.kind)).collect::<Vec<_>>().join(" ");
    assert!(said(&s).contains("\"Fixed\"") && !said(&s).contains("Broken") && s.app.session.script(&s.dir.join(FILES[6].0)).unwrap().contains("procedure Fixed;"), "{}", said(&s));
    // One that no script would have.
    s.app.replace_with("Nowhere");
    s.app.search_for("Gone");
    s.frame(vec![]);
    assert!(s.app.searching.results_for_tests()[0].2.as_ref().is_err_and(|e| e.contains("no tiene ni tendrá la rutina Nowhere")));
}

#[test]
fn replacing_does_not_leave_anything_broken() {
    let mut s = Screen::new("replacebad");
    let test = s.dir.join(FILES[3].0);
    s.app.session.open_test(&test).unwrap();
    s.app.session.add_variable(&test, "total", Type::Text).unwrap();
    s.app.session.assign(&Place::Step(test.clone(), vec![0], 0), Source::Variable, "total").unwrap();
    let mut fates = |text: &str, with: &str| {
        s.app.replace_with(with);
        s.app.search_for(text);
        s.frame(vec![]);
        let shown = s.app.searching.results_for_tests();
        shown.into_iter().map(|(name, spot, fate)| (name, format!("{spot:?}"), fate.map(|c| c[0].after.0.clone()))).collect::<Vec<_>>()
    };
    // The step names a variable: without that other one, it stays.
    let r = fates("total", "sum");
    assert!(r.iter().any(|(_, spot, f)| spot.starts_with("Step") && f.as_ref().is_err_and(|e| e.contains("no hay en el test ninguna variable que se llame sum"))), "{r:?}");
    // The name of a test is changed in another way.
    let r = fates("First", "Second");
    assert!(r.iter().any(|(n, spot, f)| n == "First" && spot == "Name" && f.as_ref().is_err_and(|e| e.contains("F2"))), "{r:?}");
    assert!(r.iter().any(|(_, spot, f)| spot.starts_with("Item") && f.as_ref().is_ok_and(|t| t == "Second")));
    // A number may be a text, as when it is written by hand.
    let r = fates("10", "diez");
    assert!(r.iter().any(|(n, spot, f)| n == "Prices" && spot.starts_with("Cell") && f.as_ref().is_ok_and(|t| t == "diez")), "{r:?}");
    // A script that could not be read any more stays whole.
    s.app.replace_with("beg in");
    s.app.search_for("begin");
    s.frame(vec![]);
    s.frame(vec![]);
    let button = s.texts.iter().find(|(t, _)| t.starts_with("Reemplazar en ") && t.contains("sitio")).unwrap().1.center();
    s.click_at(button);
    assert!(matches!(&s.app.message, Some((false, m)) if m.contains("dejaría de poder leerse")), "{:?}", s.app.message);
    assert!(s.app.session.script(&s.dir.join(FILES[6].0)).is_none_or(|t| t.contains("begin")));
}

#[test]
fn the_bar_runs_what_was_opened_last() {
    let mut s = Screen::new("bar");
    let gate = Gate::default();
    let own = gate.clone();
    fake_runner(&mut s, move |r| {
        own.wait(&r.talk);
        0
    });
    let in_bar = |s: &Screen, t: &str| s.texts.iter().any(|(x, r)| x == t && r.top() > 24.0 && r.top() < 60.0 && r.left() > 250.0);
    assert_eq!(s.app.target(), Some(Chosen::Suite));
    s.click("P");
    assert_eq!(s.app.target(), Some(Chosen::Project(0)));
    s.click("First");
    s.frame(vec![]);
    assert!(in_bar(&s, "First"), "{:?}", s.texts);
    // A script does not run: it still says the test.
    s.app.go_to("Tools.", None);
    s.frame(vec![]);
    assert!(s.app.script.is_some() && in_bar(&s, "First"));
    s.click("Ejecutar lo último abierto");
    assert!(s.app.low() == Some(low_ui::Low::Run), "{:?}", s.app.message);
    // Meanwhile it can be stopped, and how it goes is seen.
    s.app.last_status(openguitest_studio::runner::Status { suite: "S".into(), test: "First".into(), number: 2, total: 5, failed: 1, ..Default::default() });
    s.frame(vec![]);
    assert!(s.sees("Parar") && s.sees("2 de 5") && s.sees("1 fallo"), "{:?}", s.texts);
    gate.open();
    for _ in patience() {
        if s.app.running_end().is_some() {
            break;
        }
        s.frame(vec![]);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(s.app.running_end().is_some());
    // The arrow has the rest, as the menu does.
    s.click("Qué ejecutar y cómo");
    s.frame(vec![]);
    assert!(s.sees("Toda la suite") && s.sees("Si falla un test") && !s.sees("Abrir la aplicación"));
    s.key(Key::Escape, Modifiers::NONE);
    // Closing, from the list of the suites, asks when something would be lost.
    s.app.session.set(&Place::ItemEnabled(0, vec![0, 0]), "False").unwrap();
    s.frame(vec![]);
    s.click_first("S");
    s.frame(vec![]);
    s.click("Cerrar la suite");
    s.frame(vec![]);
    assert!(s.sees("Hay cambios sin guardar") && s.app.session.suite.is_some());
    s.click("Descartar los cambios");
    s.frame(vec![]);
    assert!(s.app.session.suite.is_none() && s.sees("Abrir una suite o un proyecto…"));
}

#[test]
fn a_project_is_opened_inside_its_suite() {
    let mut s = Screen::new("project");
    let project = s.dir.join("P/P.mds");
    // With its suite already open, it is only shown.
    s.app.open_file(project.clone());
    assert!(s.app.chosen == Some(Chosen::Project(0)));
    s.app.close_suite();
    s.app.open_file(project.clone());
    s.frame(vec![]);
    assert!(s.app.chosen == Some(Chosen::Project(0)) && s.app.target() == Some(Chosen::Project(0)));
    // In two suites, one is chosen.
    s.app.close_suite();
    std::fs::create_dir_all(s.dir.join("T")).unwrap();
    std::fs::copy(s.dir.join("S/S.pjs"), s.dir.join("T/Other.pjs")).unwrap();
    s.app.open_file(project);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Está en 2 suites. ¿Desde cuál lo abres?") && s.app.session.suite.is_none());
    s.click("Other");
    assert_eq!(s.app.session.suite.as_ref().unwrap().path.file_name().unwrap(), "Other.pjs");
    assert!(s.app.chosen == Some(Chosen::Project(0)));
    // One of nobody.
    std::fs::create_dir_all(s.dir.join("Alone")).unwrap();
    std::fs::copy(s.dir.join("P/P.mds"), s.dir.join("Alone/Alone.mds")).unwrap();
    s.app.open_file(s.dir.join("Alone/Alone.mds"));
    assert!(s.app.message.as_ref().unwrap().1.contains("Ninguna suite de su carpeta tiene el proyecto Alone"));
}

/// A suite of TestComplete 11 or earlier is not opened: a copy is converted, what has been done is said, and the copy is opened.
#[test]
fn an_old_suite_is_converted_and_opened() {
    let mut s = Screen::new("convert");
    let old = s.dir.join("Old");
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../formats/tests/fixture/old");
    for f in ["Shop.pjs", "Shop/Shop.mds", "Shop/Script/Script.tcScript", "Shop/Script/Bar.sd", "Shop/KeywordTests/KeywordTests.tcKDT", "Shop/KeywordTests/Buy.tcKDTest"] {
        std::fs::create_dir_all(old.join(f).parent().unwrap()).unwrap();
        std::fs::copy(from.join(f), old.join(f)).unwrap();
    }
    let before = std::fs::read(old.join("Shop.pjs")).unwrap();
    s.app.open_file(old.join("Shop.pjs"));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Convertir Shop") && s.sees("el original no cambia") && s.app.is_asking(), "{:?}", s.texts);
    // What was open is still there.
    s.click("Cancelar");
    assert!(s.app.converting.is_none() && s.app.session.suite.as_ref().unwrap().path.ends_with("S/S.pjs") && !s.dir.join("Old-converted").exists());
    // From its project, it is the same suite. A folder with something is not touched.
    s.app.open_file(old.join("Shop/Shop.mds"));
    s.frame(vec![]);
    s.frame(vec![]);
    let given = s.dir.join("Old-converted").display().to_string();
    let taken = s.dir.join("S").display().to_string();
    s.write(&given, &taken);
    s.click("Convertir una copia");
    wait_for(&mut s, "no está vacía");
    s.write(&taken, &given);
    s.click("Convertir una copia");
    wait_for(&mut s, "Shop se ha convertido en parte");
    // The window takes its new size.
    (0..6).for_each(|_| s.frame(vec![]));
    assert!(s.sees("La copia tiene 6 archivos, y 5 están en el formato nuevo") && s.sees("No están en el disco"), "{:?}", s.texts);
    s.click("Abrir la copia");
    assert!(s.app.converting.is_none() && s.app.session.suite.as_ref().unwrap().path == s.dir.join("Old-converted/Shop.pjs"), "{:?}", s.app.message);
    assert_eq!(s.app.projects().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Other", "Shop"]);
    assert_eq!(std::fs::read(old.join("Shop.pjs")).unwrap(), before);
}

/// A test or a script by itself opens its suite, and is shown there.
#[test]
fn a_loose_file_is_opened_inside_its_project() {
    let mut s = Screen::new("loose");
    let (test, script) = (s.dir.join(FILES[3].0), s.dir.join("P/Script/Tools.sd"));
    s.app.close_suite();
    s.app.open_file(test);
    s.frame(vec![]);
    assert!(s.app.chosen == Some(Chosen::Keyword(0, 0)) && s.app.session.suite.as_ref().unwrap().path.ends_with("S/S.pjs"), "{:?}", s.app.message);
    // With the suite open, only the file is shown.
    s.app.open_file(script);
    s.frame(vec![]);
    assert!(matches!(s.app.chosen, Some(Chosen::Part(0, ListKind::Scripts, _))) && s.app.script.is_some(), "{:?}", s.app.message);
    // One that nobody has opens nothing.
    let lost = s.dir.join(FILES[3].0).with_file_name("Lost.tcKDTest");
    std::fs::copy(s.dir.join(FILES[3].0), &lost).unwrap();
    s.app.open_file(lost);
    assert!(s.app.message.as_ref().is_some_and(|m| !m.0 && m.1.contains("Lost.tcKDTest")) && s.app.session.suite.is_some(), "{:?}", s.app.message);
}

#[test]
fn anything_is_found_by_its_name() {
    let mut s = Screen::new("finder");
    let go = |s: &mut Screen, text: &str, wait: &str| {
        s.key(Key::P, Modifiers::CTRL);
        s.frame(vec![Event::Text(text.into())]);
        // The routines and the objects are read apart.
        while s.app.insides.version.is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
            s.frame(vec![]);
        }
        s.frame(vec![]);
        assert!(s.sees(wait), "{text}: {:?}", s.texts);
        s.key(Key::Enter, Modifiers::NONE);
        s.frame(vec![]);
        assert!(s.app.finder.is_none(), "{text}: {:?}", s.texts);
    };
    go(&mut s, "firs", "test");
    assert!(s.app.chosen == Some(Chosen::Keyword(0, 0)));
    go(&mut s, "prices", "tabla");
    assert!(s.app.table.is_some());
    let routine = s.app.session.catalog(&s.app.session.suite.as_ref().unwrap().projects[0]).routines[0].clone();
    go(&mut s, &format!("{} {}", routine.name, routine.unit), "rutina");
    assert!(s.app.script.is_some());
    go(&mut s, "accept", "objeto");
    assert!(s.app.chosen == Some(Chosen::Map(0)));
    // The arrows move among what is found, and nothing found goes nowhere.
    s.key(Key::P, Modifiers::CTRL);
    s.key(Key::ArrowDown, Modifiers::NONE);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.app.chosen == Some(Chosen::Keyword(0, 0)));
    s.key(Key::P, Modifiers::CTRL);
    s.frame(vec![Event::Text("zzz".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert!(s.app.finder.is_some());
}

/// With the suites and the program of whoever develops it.
#[cfg(feature = "own")]
#[path = "../../private/tests/ui_tests_own.rs"]
mod own;

#[test]
fn pictures_of_a_project_are_seen_changed_and_missed() {
    let mut s = Screen::new("regions");
    let one = |n: usize| format!("\t\t<child name=\"Pic{n}\" key=\"{{R{n}}}\">\n\t\t\t<data signature=\"{{1}}\" version=\"15.0\" caption=\"Pic{n}\" ID=\"{{R{n}}}\" FileName=\"Regions\\Pic{n}.png\" Update=\"False\" />\n\t\t</child>\n");
    let list = s.dir.join("P/Stores/Regions.tcRegions");
    std::fs::write(&list, format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Root>\n\t<children>\n{}{}\t</children>\n</Root>\n", one(1), one(2))).unwrap();
    let stores = FILES.iter().find(|f| f.0.ends_with("Stores.tcStores")).unwrap().1;
    std::fs::write(s.dir.join("P/Stores/Stores.tcStores"), stores.replacen("</children>", "\t<child name=\"Regions\" key=\"{9}\" path=\"Regions.tcRegions\" />\n\t</children>", 1)).unwrap();
    let picture = |w: u32, h: u32| {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&vec![90; (w * h * 3) as usize]).unwrap();
        out
    };
    std::fs::create_dir_all(s.dir.join("P/Stores/Regions")).unwrap();
    std::fs::write(s.dir.join("P/Stores/Regions/Pic1.png"), picture(38, 66)).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.frame(vec![]);
    let e = s.app.session.suite.as_ref().unwrap().projects[0].extras.iter().position(|x| x.kind == openguitest_studio::suite::ExtraKind::Regions).unwrap();
    s.app.choose(Chosen::Extra(0, e));
    wait_for(&mut s, "38 × 66");
    assert!(s.sees("24 bits") && s.sees("falta el archivo") && s.sees("1 sin su archivo") && s.sees("Quién la usa"), "{:?}", s.texts);
    // The one without its file says so at the right too, and among the problems.
    s.click("Pic2");
    assert!(s.sees("Falta el archivo de esta imagen"), "{:?}", s.texts);
    let sick = s.app.session.troubles();
    let said: Vec<_> = sick.iter().filter(|x| x.file == list).flat_map(|x| &x.troubles).collect();
    assert!(said.len() == 1 && said[0].text.contains("Pic2") && said[0].level == openguitest_studio::health::Level::Warning, "{said:?}");
    // Its file comes, and it is no longer missed.
    let new = s.dir.join("new one.png");
    std::fs::write(&new, picture(12, 7)).unwrap();
    s.app.session.replace_region(&list, 1, &new).unwrap();
    wait_for(&mut s, "12 × 7");
    assert!(!s.sees("sin su archivo") && s.app.session.troubles().iter().all(|x| x.file != list));
    // Another one: its file is copied at once, and the list waits to be saved.
    let before = std::fs::read_to_string(&list).unwrap();
    assert_eq!(s.app.session.add_region(0, &new).unwrap().1, "new_one");
    assert_eq!(s.app.session.add_region(0, &new).unwrap().1, "new_one1");
    assert!(s.dir.join("P/Stores/Regions/new_one.png").is_file() && std::fs::read_to_string(&list).unwrap() == before);
    std::fs::write(&new, "not a picture").unwrap();
    assert!(s.app.session.add_region(0, &new).unwrap_err().contains("no es una imagen"));
    s.key(Key::Z, Modifiers::CTRL);
    // Its name, once in the list, and the box for the new picture.
    let name = Place::App(list.clone(), 2, 0);
    assert!(s.app.session.set(&name, "pic1").unwrap_err().contains("ya hay una imagen"));
    s.app.session.set(&name, "Better").unwrap();
    s.app.session.set(&Place::App(list.clone(), 2, 1), "True").unwrap();
    s.frame(vec![]);
    s.click("Better");
    s.click("Quitar la imagen…");
    s.frame(vec![]);
    assert!(s.sees("Quitar Better"), "{:?}", s.texts);
    s.click("Cancelar");
    s.key(Key::S, Modifiers::CTRL);
    let now = std::fs::read_to_string(&list).unwrap();
    assert!(now.contains("caption=\"Better\"") && now.contains("FileName=\"Regions\\new_one.png\" Update=\"True\""), "{now}");
    s.click("Quitar la imagen…");
    s.frame(vec![]);
    s.click("Quitar");
    s.key(Key::S, Modifiers::CTRL);
    assert_eq!(std::fs::read_to_string(&list).unwrap(), before);
    assert!(s.dir.join("P/Stores/Regions/new_one.png").is_file());
}

#[test]
fn files_to_compare_with_are_added_and_named() {
    let mut s = Screen::new("files");
    let source = s.dir.join("20-ticket.txt");
    std::fs::write(&source, "one").unwrap();
    adding(&mut s, Node::Project(0), lists_ui::Change::New);
    s.click("File");
    s.click("Ya existe");
    s.frame(vec![Event::Text(source.display().to_string())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    let list = s.dir.join("P/Stores/Files.tcFiles");
    assert!(s.dir.join("P/Stores/Files/File_20_ticket.txt").is_file() && !list.exists(), "{:?}", s.app.message);
    assert!(s.sees("File_20_ticket") && s.sees("Nadie en este proyecto"), "{:?}", s.texts);
    // It is what a new step compares with, and its name is changed in it too.
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("check-file"));
    s.frame(vec![]);
    assert!(s.sees("File Checkpoint") && s.app.message.is_none(), "{:?}", s.app.message);
    let test = s.app.test.clone().unwrap().0;
    let name = Place::App(list.clone(), 0, 0);
    assert!(s.app.session.set(&name, "2x").is_err());
    s.app.session.set(&name, "Ticket").unwrap();
    assert!(matches!(&s.app.session.test(&test).unwrap().steps[1].kind, Kind::CheckFile(n) if n == "Ticket"));
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let text = std::fs::read_to_string(&list).unwrap();
    assert!(text.contains("<Root signature=\"{AA2F3067-5C9B-4CCF-89D4-1F93CE1C510F}\"") && text.contains(r#"<data signature="{FC92F8D9-8A57-4D74-B8B4-479AA50BF647}" version="15.0" caption="Ticket""#) && text.contains(r#"FileName="Files\File_20_ticket.txt" Update="False""#), "{text}");
    let project = openguitest_studio::suite::Project::load(&s.dir.join("P/P.mds"), true);
    assert!(project.problems.is_empty() && project.extras.iter().any(|x| x.kind == suite::ExtraKind::Files && x.entries[0].file.as_ref().is_some_and(|f| f.is_file())), "{:?}", project.problems);
    // It is said who uses it, and one whose file goes is missed.
    let e = s.app.session.suite.as_ref().unwrap().projects[0].extras.iter().position(|x| x.kind == suite::ExtraKind::Files).unwrap();
    s.app.choose(Chosen::Extra(0, e));
    s.frame(vec![]);
    s.click("Quitarlo de la lista");
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.sees("Se usa en este sitio:") && s.sees("First"), "{:?}", s.texts);
    s.click("Cancelar");
    s.frame(vec![]);
    std::fs::remove_file(s.dir.join("P/Stores/Files/File_20_ticket.txt")).unwrap();
    assert!(s.app.session.troubles().iter().any(|x| x.file == list && x.troubles[0].text.contains("Ticket")));
}

/// An XML document to compare with: it is copied, and says how it is compared.
#[test]
fn xml_documents_are_added_and_compared_as_they_say() {
    let mut s = Screen::new("xmls");
    let source = s.dir.join("order.xml");
    std::fs::write(&source, "<a><b>1</b></a>").unwrap();
    std::fs::write(s.dir.join("bad.xml"), "<a>").unwrap();
    assert!(s.app.session.add_xml(0, &s.dir.join("bad.xml")).unwrap_err().contains("bad.xml"));
    adding(&mut s, Node::Project(0), lists_ui::Change::New);
    s.click("XML");
    s.click("Ya existe");
    s.frame(vec![Event::Text(source.display().to_string())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    let (list, one) = (s.dir.join("P/Stores/XML/XML.tcXmls"), s.dir.join("P/Stores/XML/order/order.tcXmlCheckpoint"));
    assert!(one.with_extension("xml").is_file() && !list.exists() && s.sees("En cualquier orden"), "{:?} {:?}", s.app.message, s.texts);
    s.click("En cualquier orden");
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("check-xml"));
    s.frame(vec![]);
    assert!(s.sees("XML Checkpoint") && s.app.message.is_none(), "{:?}", s.app.message);
    let test = s.app.test.clone().unwrap().0;
    assert!(matches!(&s.app.session.test(&test).unwrap().steps[1].kind, Kind::CheckXml(n) if n == "order"));
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let text = std::fs::read_to_string(&list).unwrap();
    assert!(text.contains("<Root signature=\"{CCCFA5F5-AB3B-408F-95C9-61DE90C5FAD5}\"") && text.contains(r#"path="order\order.tcXmlCheckpoint""#), "{text}");
    assert!(std::fs::read_to_string(&one).unwrap().contains("ignoreNodeOrder=\"True\""));
    let project = openguitest_studio::suite::Project::load(&s.dir.join("P/P.mds"), true);
    assert!(project.problems.is_empty() && project.extras.iter().any(|x| x.kind == suite::ExtraKind::Xml && x.entries[0].file.as_deref().is_some_and(|f| f.is_file())), "{:?}", project.problems);
    // Another name, also in the step, with its folder as it was.
    s.app.session.set(&Place::App(list.clone(), 0, 0), "invoice").unwrap();
    assert!(matches!(&s.app.session.test(&test).unwrap().steps[1].kind, Kind::CheckXml(n) if n == "invoice"));
    assert!(s.app.session.text_for_tests(&list).unwrap().contains(r#"name="invoice""#) && s.app.session.text_for_tests(&list).unwrap().contains(r#"path="order\order.tcXmlCheckpoint""#));
    assert!(s.app.session.set(&Place::App(list.clone(), 0, 0), "a b").is_err());
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    // Another document in its place, that has to be a right one: how it is compared stays.
    let other = s.dir.join("other.xml");
    std::fs::write(&other, "<c/>").unwrap();
    std::fs::write(s.dir.join("other.txt"), "x").unwrap();
    assert!(s.app.session.replace_stored(&list, 0, &s.dir.join("bad.xml")).is_err() && s.app.session.replace_stored(&list, 0, &s.dir.join("other.txt")).unwrap_err().contains(".xml"));
    assert_eq!(std::fs::read_to_string(one.with_extension("xml")).unwrap(), "<a><b>1</b></a>");
    s.app.session.replace_stored(&list, 0, &other).unwrap();
    assert!(std::fs::read_to_string(one.with_extension("xml")).unwrap() == "<c/>" && std::fs::read_to_string(&one).unwrap().contains("ignoreNodeOrder=\"True\""));
    // And that of a run where it was not the same, from its log or from its step.
    let folder = s.dir.join("results/one");
    std::fs::create_dir_all(folder.join("new")).unwrap();
    std::fs::write(folder.join("new/0-0.xml"), "<d/>").unwrap();
    std::fs::write(folder.join("junit.xml"), r#"<testsuite name="S" tests="1" failures="1"><testcase classname="S.P" name="Group / First" time="6">
<properties><property name="error.0.steps" value="First 1"/><property name="error.0.new" value="new/0-0.xml"/></properties>
<system-out>    0.10  Error: XML invoice: it is not the same: the name is d and should be c</system-out></testcase></testsuite>"#).unwrap();
    s.app.open_log(&folder);
    s.app.next_error(true);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Aceptar el valor nuevo");
    s.frame(vec![]);
    assert!(s.sees("invoice es ahora lo que había en la ejecución"), "{:?}", s.app.message);
    assert!(std::fs::read_to_string(one.with_extension("xml")).unwrap() == "<d/>" && std::fs::read_to_string(&one).unwrap().contains("ignoreNodeOrder=\"True\""));
    let result = openguitest_studio::trace::read(&folder.join("junit.xml")).unwrap().remove(0);
    s.app.go_to_line(&result, 0).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("En la ejecución, invoice no era así") && s.sees("Quedarse con lo de la ejecución"), "{:?}", s.texts);
    // One of a run that is no longer there has nothing to accept.
    std::fs::remove_file(folder.join("new/0-0.xml")).unwrap();
    s.app.go_to_line(&result, 0).unwrap();
    assert!(s.app.offer.is_none());
    std::fs::remove_file(one.with_extension("xml")).unwrap();
    assert!(s.app.session.troubles().iter().any(|x| x.file == list && x.troubles[0].text.contains("invoice")));
}

/// All the kinds of step can be made in a project that has what they need, and are known when they are read.
#[test]
fn files_requests_and_workbooks_are_made() {
    let mut s = Screen::new("plain");
    let book = s.dir.join("book.xlsx");
    std::fs::write(&book, "x").unwrap();
    s.app.session.add_file(0, &book).unwrap();
    s.click("First");
    s.app.step = Some(vec![0]);
    let test = s.app.test.clone().unwrap().0;
    let last = |s: &Screen| s.app.session.test(&test).unwrap().step(s.app.step.as_ref().unwrap()).unwrap().clone();
    for id in ["load-file", "save-file", "compare-files", "counter-start", "counter-check", "counter-value", "excel-read", "excel-write", "check-excel", "excel-row", "request"] {
        s.app.run(&s.ctx.clone(), steps_ui::Action::Add(id));
        s.frame(vec![]);
        assert!(s.app.message.is_none() && openguitest_studio::steps::kind_of(&last(&s).kind) == Some(id), "{id} {:?}", s.app.message);
        assert!(!s.sees("no conoce"), "{id}");
    }
    // Headers, by their name, and columns, one after another.
    assert!(s.sees("Send Request") && s.sees("GET"));
    s.click("Nombre de una cabecera");
    s.frame(vec![Event::Text("X-One".into())]);
    s.click("Añadir cabecera");
    assert!(s.sees("Cabecera X-One") && last(&s).fields.iter().any(|f| f.name == "Header:X-One"), "{:?} {:?}", s.app.message, s.texts);
    s.click("Quitar Cabecera X-One");
    assert!(!last(&s).fields.iter().any(|f| f.name.starts_with("Header")));
    let row = s.app.step.clone().map(|mut p| { *p.last_mut().unwrap() -= 1; p });
    s.app.step = row;
    s.frame(vec![]);
    s.click("Añadir columna");
    s.click("Añadir columna");
    assert_eq!(last(&s).fields.iter().filter(|f| f.name.starts_with("Column")).map(|f| f.name.as_str()).collect::<Vec<_>>(), ["ColumnA", "ColumnB", "ColumnC"]);
    // Steps go inside of the one that counts their time.
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("group-time"));
    assert!(openguitest_studio::edit::holds(&last(&s).kind));
    // The name of a file reaches its Excel step.
    let list = s.dir.join("P/Stores/Files.tcFiles");
    s.app.session.set(&Place::App(list, 0, 0), "Prices").unwrap();
    let mut found = false;
    s.app.session.test(&test).unwrap().visit(&mut |x| found |= x.kind == Kind::CheckExcel("Prices".into()));
    assert!(found);
}

/// A table with its rows in the variable is seen and not changed: nothing of it is lost, and saving something else leaves it as it was.
#[test]
fn the_rows_inside_a_variable_are_seen_and_not_changed() {
    let mut s = Screen::new("rows inside");
    let variable = "<Variable Name=\"People\" Type=\"{4AD4881B-176C-4C96-8288-FBBB7E3D1FE3}\" Local=\"False\">\n\t\t\t\t<DefValue RowCount=\"2\" ColumnCount=\"2\">\n\t\t\t\t\t<Columns ColumnName0=\"Name\" ColumnName1=\"Age\" />\n\t\t\t\t\t<Row No=\"0\" Cell0=\"41006E006E00\" Cell1Type=\"3\" Cell1=\"30\" />\n\t\t\t\t\t<Row No=\"1\" Cell0=\"42006F006200\" Cell1Type=\"3\" Cell1=\"7\" />\n\t\t\t\t</DefValue>\n\t\t\t</Variable>";
    let list = format!("<variables key=\"{{V}}\">\n\t\t<data Version=\"4\">\n\t\t<Items>\n\t\t\t{variable}\n\t\t</Items>\n\t\t</data>\n\t</variables>");
    let (file, before) = (s.dir.join("P/P.mds"), FILES[1].1.replace("<variables key=\"{V}\" />", &list));
    std::fs::write(&file, &before).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.chosen = Some(Chosen::Project(0));
    s.app.test = None;
    s.frame(vec![]);
    s.click("Variables (1)");
    s.frame(vec![]);
    assert!(s.sees("Table") && s.sees("2 filas, 2 columnas"), "{:?}", s.texts);
    s.app.seeing_rows = Some(data_ui::Rows::of(&file, 0));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(["Name", "Age", "Ann", "30", "Bob", "7"].iter().all(|t| s.sees(t)), "{:?}", s.texts);
    s.click("Cerrar");
    assert!(s.app.seeing_rows.is_none());
    let list = s.app.session.declared(&file, true).unwrap().to_vec();
    assert_eq!(s.app.known_columns(&list, Source::ProjectVariable), ["Project.People.Name", "Project.People.Age"]);
    // It is not made into something else, not even from the outside.
    assert!(s.app.session.retype_declared(&file, true, 0, openguitest_studio::edit::Type::Text).is_err() && s.app.session.set(&Place::Variable(file.clone(), 0), "x").is_err());
    assert!(s.app.session.modified().is_empty());
    s.app.session.rename_declared(&file, true, 0, "Staff").unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before.replace("People", "Staff"));
    // As TestComplete writes it now, its rows are changed here.
    let now = before.replace("{4AD4881B-176C-4C96-8288-FBBB7E3D1FE3}", "Table").replace("41006E006E00", "Ann").replace("42006F006200", "Bob");
    std::fs::write(&file, &now).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.seeing_rows = Some(data_ui::Rows::of(&file, 0));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Bob");
    s.key(Key::End, Modifiers::NONE);
    s.frame(vec![Event::Text("by".into())]);
    s.click("Fila");
    s.frame(vec![]);
    s.click("Aceptar");
    s.frame(vec![]);
    assert!(s.app.seeing_rows.is_none(), "{:?}", s.texts);
    s.app.save_all(None);
    let after = std::fs::read_to_string(&file).unwrap();
    assert_eq!(after, now.replace("RowCount=\"2\"", "RowCount=\"3\"").replace("\"Bob\"", "\"Bobby\""));
}

/// Rows of a file, labels and jumps: what each step needs is said, and offered when it is there.
#[test]
fn loops_on_data_and_jumps_are_made() {
    let mut s = Screen::new("rows");
    s.click("First");
    s.app.step = Some(vec![0]);
    let test = s.app.test.clone().unwrap().0;
    let add = |s: &mut Screen, id: &'static str| {
        s.app.message = None;
        s.app.run(&s.ctx.clone(), steps_ui::Action::Add(id));
        s.frame(vec![]);
        s.app.message.clone().map(|m| m.1)
    };
    assert!(add(&mut s, "data-loop").unwrap().contains("con «Datos…»") && add(&mut s, "go-to").unwrap().contains("no tiene etiquetas"));
    let csv = s.dir.join("people list.csv");
    std::fs::write(&csv, "Name;Age\nAna;3\n").unwrap();
    assert_eq!(s.app.session.add_csv(&test, &csv).unwrap(), "people_list");
    // It is out of the project: with its whole path. Those inside, from the file that has the variable.
    let written = |s: &Screen, f: &Path| s.app.session.data_path(&test, f);
    assert_eq!(written(&s, &csv), csv.display().to_string());
    assert_eq!(written(&s, &s.dir.join("P/Data/a.csv")), if test.parent() == Some(&s.dir.join("P")) { r"Data\a.csv" } else { r"..\Data\a.csv" });
    assert!(add(&mut s, "data-loop").is_none() && add(&mut s, "label").is_none() && add(&mut s, "go-to").is_none());
    // Those after the loop go inside of it, that is empty.
    let kinds = |s: &Screen| {
        let mut all = Vec::new();
        s.app.session.test(&test).unwrap().visit(&mut |x| all.push(x.kind.clone()));
        all
    };
    assert!(kinds(&s).contains(&Kind::DataLoop("people_list".into())) && kinds(&s).contains(&Kind::Label("Label1".into())) && kinds(&s).contains(&Kind::GoTo("Label1".into())), "{:?}", kinds(&s));
    assert!(s.sees("Data-Driven Loop") && s.sees("Go to Label"), "{:?}", s.texts);
    s.app.side = declared_ui::Side::Variables;
    s.frame(vec![]);
    assert!(s.sees("DB Table") && s.sees("people list.csv") && s.sees("Datos…"), "{:?}", s.texts);
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let text = std::fs::read_to_string(&test).unwrap();
    assert!(text.contains(r#"<DefValue Kind="{CE6E0605-AE4F-45D5-8174-7C99555F214B}">"#) && text.contains(r#"UseOLEDB="False" Delimiters=";" UniteDelimiters="False" HasColumnNames="True" TextQualifier="&quot;" />"#), "{text}");
    // A label with another name takes its jumps with it, all in a step.
    let place_of = |s: &Screen, wanted: fn(&Kind) -> bool| {
        let t = s.app.session.test(&test).unwrap();
        (0..t.steps.len()).flat_map(|i| std::iter::once(vec![i]).chain((0..t.steps[i].children.len()).map(move |j| vec![i, j]))).find(|p| wanted(&t.step(p).unwrap().kind)).unwrap()
    };
    let label = place_of(&s, |k| matches!(k, Kind::Label(_)));
    s.app.session.set(&Place::Step(test.clone(), label, 0), "Again").unwrap();
    assert!(kinds(&s).contains(&Kind::Label("Again".into())) && kinds(&s).contains(&Kind::GoTo("Again".into())), "{:?}", kinds(&s));
    s.app.session.undo();
    assert!(kinds(&s).contains(&Kind::GoTo("Label1".into())));
    // A jump to one that is not there is missed.
    let place = |s: &Screen, wanted: fn(&Kind) -> bool| {
        let t = s.app.session.test(&test).unwrap();
        (0..t.steps.len()).flat_map(|i| std::iter::once(vec![i]).chain((0..t.steps[i].children.len()).map(move |j| vec![i, j]))).find(|p| wanted(&t.step(p).unwrap().kind)).unwrap()
    };
    let jump = place(&s, |k| matches!(k, Kind::GoTo(_)));
    s.app.session.set(&Place::Step(test.clone(), jump.clone(), 0), "Label9").unwrap();
    let project = &s.app.session.suite.as_ref().unwrap().projects[0];
    let found = openguitest_studio::health::of_step(project, None, s.app.session.test(&test).unwrap(), &jump);
    assert!(found.iter().any(|f| f.1.contains("Label9")), "{found:?}");
}

/// What works here and not in TestComplete.
#[test]
fn code_that_testcomplete_does_not_take_is_said() {
    let mut s = Screen::new("only here");
    s.click("First");
    let file = s.dir.join(FILES[3].0);
    let mut told = |lang: &str, code: &str| {
        s.app.session.insert_steps(&file, &[], 0, &format!("<Operation Type=\"{{DCEB53DA-FEB9-4BC3-93B2-33BCD89569F5}}\"><Data LangId=\"{lang}\" CodeExpression=\"{code}\" /></Operation>")).unwrap();
        let project = &s.app.session.suite.as_ref().unwrap().projects[0];
        let found = openguitest_studio::health::of_step(project, None, s.app.session.test(&file).unwrap(), &[0]).iter().filter(|f| f.1.contains("TestComplete")).count();
        s.app.session.undo();
        found
    };
    const PYTHON: &str = "{7D0FC31C-B0A7-4F4F-B5AF-1F16370169CB}";
    assert_eq!((told(PYTHON, "x = 1"), told(PYTHON, "f(1)"), told("{897793E3-73F3-4895-A956-3D41D3A24A45}", "x = 1"), told("{9E432E59-33EF-4EAA-95C6-63FC35AF69EE}", "x := 1;")), (1, 0, 1, 0));
    // And one by tags, that without them runs everything.
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("run-tags"));
    s.frame(vec![]);
    let step = s.app.step.clone().unwrap();
    let place = Place::Step(file.clone(), step.clone(), s.app.session.test(&file).unwrap().step(&step).unwrap().fields.iter().position(|f| f.name == "Expression").unwrap());
    let mut told = |text: &str| {
        s.app.session.set(&place, text).unwrap();
        let project = &s.app.session.suite.as_ref().unwrap().projects[0];
        openguitest_studio::health::of_step(project, None, s.app.session.test(&file).unwrap(), &step).into_iter().map(|f| f.1).collect::<Vec<_>>()
    };
    assert!(told("@fast and not @web").is_empty() && told("@fast and").len() == 1 && told("").iter().any(|t| t.contains("todos los tests")));
}

/// The four places where the rows of a variable can come from, a column as a value, and the steps that look for something, take pictures and catch.
#[test]
fn data_are_asked_for_and_their_columns_are_chosen() {
    use openguitest_studio::keyword::{Data, Origin, Source};
    let mut s = Screen::new("dataplaces");
    s.click("First");
    let test = s.app.test.clone().unwrap().0;
    let csv = s.dir.join("people.csv");
    std::fs::write(&csv, "Name;Full age\nAna;3\n").unwrap();
    s.app.side = declared_ui::Side::Variables;
    s.frame(vec![]);
    s.click("Datos…");
    assert!(s.sees("Hoja de Excel") && s.sees("Tabla de una base de datos") && s.sees("La primera fila tiene los nombres de las columnas"), "{:?}", s.texts);
    s.click("Consulta a una base de datos");
    assert!(s.sees("Cadena de conexión") && !s.sees("La primera fila"), "{:?}", s.texts);
    s.click("Cancelar");
    assert!(!s.sees("Cadena de conexión"));
    // One of each, as TestComplete writes them.
    let connection = "Provider=X;Data Source=a \"b\".mdb".to_string();
    let add = |s: &mut Screen, file: &Path, from: Origin| s.app.session.add_data(&test, &Data { file: file.display().to_string(), from, more: vec![] }).unwrap();
    s.app.session.add_csv(&test, &csv).unwrap();
    assert_eq!(add(&mut s, Path::new(r"C:\d\Some book.xls"), Origin::Sheet { name: "People$".into(), header: true }), "Some_book");
    assert_eq!(add(&mut s, Path::new(""), Origin::Table { connection: connection.clone(), name: "People".into() }), "People1");
    assert_eq!(add(&mut s, Path::new(""), Origin::Query { connection, text: "SELECT Name\nFROM People WHERE Age > 35".into() }), "Query");
    let text = |s: &mut Screen| {
        s.app.session.save_all().map_err(|_| "not saved").unwrap();
        std::fs::read_to_string(&test).unwrap()
    };
    for part in [
        r#"<DefValue Kind="{94ACFE87-8AC5-4220-8268-52323FBEB9FB}">"#, r#"<ConnectionInfo FileName="C:\d\Some book.xls" Table="People$" HasColumnNames="True" />"#,
        r#"<DefValue Kind="{E41F84FB-BBB7-46FA-9587-43A7135BCA8D}">"#, r#"<ConnectionInfo ConnectionString="Provider=X;Data Source=a &quot;b&quot;.mdb" Table="People" />"#,
        r#"<DefValue Kind="{002E9C22-1E7F-4CEC-AFD0-5C1ACCB5BA1F}">"#, r#"Query="SELECT Name&#13;&#10;FROM People WHERE Age &gt; 35" />"#,
    ] {
        assert!(text(&mut s).contains(part), "{part}\n{}", text(&mut s));
    }
    // The rows of a file are seen.
    let rows = s.app.session.declared(&test, true).unwrap().iter().position(|d| d.data.as_ref().is_some_and(|d| d.file.ends_with("csv"))).unwrap();
    let data = s.app.session.declared(&test, true).unwrap()[rows].data.clone().unwrap();
    s.app.asking_data = Some(data_ui::AskingData::new(&test, Some(rows), Some(&data)));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Primeras filas") && s.sees("Full age") && s.sees("Ana"), "{:?}", s.texts);
    s.click("Cancelar");
    // One is changed for another place, and what was there is shown first.
    let query = s.app.session.declared(&test, true).unwrap().iter().position(|d| d.field.name == "Query").unwrap();
    let data = s.app.session.declared(&test, true).unwrap()[query].data.clone().unwrap();
    s.app.asking_data = Some(data_ui::AskingData::new(&test, Some(query), Some(&data)));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Tabla de una base de datos");
    assert!(s.sees("Tabla o vista"));
    s.click("Consulta a una base de datos");
    s.click("Aceptar");
    assert_eq!(s.app.session.declared(&test, true).unwrap()[query].data.as_ref(), Some(&data));
    // A column as the value of a step: it is one of those of the file.
    s.app.side = declared_ui::Side::Steps;
    s.app.step = Some(vec![0]);
    let add = |s: &mut Screen, id: &'static str| {
        s.app.run(&s.ctx.clone(), steps_ui::Action::Add(id));
        s.frame(vec![]);
        (s.app.message.clone(), s.app.step.clone().unwrap())
    };
    let (_, at) = add(&mut s, "message");
    let field = |s: &Screen, at: &[usize], name: &str| s.app.session.test(&test).unwrap().step(at).unwrap().fields.iter().position(|f| f.name == name).unwrap();
    let place = Place::Step(test.clone(), at.clone(), field(&s, &at, "MessageText"));
    s.frame(vec![]);
    s.click_first("abc");
    s.click("columna de unos datos");
    let now = s.app.session.field(&place).unwrap();
    assert_eq!((now.source(), now.value.as_str()), (Some(Source::Column), "people.Name"), "{:?}", s.app.message);
    assert!(text(&mut s).contains(r#"ParamType="{874735FC-322E-4380-A0DD-AB0206EE8AA0}" VariableType="4" VariableName="people" ColumnName="Name""#), "{}", text(&mut s));
    s.app.session.set(&place, "people.Full age").unwrap();
    assert!(text(&mut s).contains(r#"VariableName="people" ColumnName="Full age""#));
    assert!(s.app.session.set(&place, "people").is_err());
    // It follows the name of its variable, that cannot go while it is used.
    assert!(s.app.session.remove_variable(&test, 0).is_err());
    s.app.session.set(&Place::DeclaredName(test.clone(), true, 0), "crowd").unwrap();
    assert_eq!(s.app.session.field(&place).unwrap().value, "crowd.Full age");
    s.app.session.assign(&place, Source::File, r"C:\a & b.txt").unwrap();
    assert!(text(&mut s).contains(r#"ParamType="{A6C17AFB-EA54-4E23-8160-6C3EF6C97F0F}" FileName="C:\a &amp; b.txt""#));
    // What is looked for, and what is done with it.
    let (_, at) = add(&mut s, "find-object");
    s.app.session.add_argument(&test, &at, "Where:WndClass").unwrap();
    s.app.session.set_found_action(&test, &at, Some("wait-property")).unwrap();
    s.frame(vec![]);
    assert!(s.sees("Con WndClass") && s.sees("WaitProperty") && text(&mut s).contains(r#"<Item Name="WndClass" Value="" />"#), "{:?}", s.texts);
    s.app.session.remove_argument(&test, &at, "Where:Name").unwrap();
    assert!(!text(&mut s).contains(r#"<Item Name="Name""#));
    let (_, at) = add(&mut s, "try");
    let (_, at) = (at, add(&mut s, "catch").1);
    let place = Place::Step(test.clone(), at, 0);
    s.app.session.set(&place, "2").unwrap();
    s.frame(vec![]);
    assert!(s.sees("Full information") && text(&mut s).contains(r#"CatchLastResultType="2""#), "{:?}", s.texts);
    for id in ["screenshot", "log-attributes"] {
        assert!(add(&mut s, id).0.is_none(), "{id}");
    }
    assert!(s.sees("Color de la letra") && s.sees("Black"), "{:?}", s.texts);
}

/// In the plan and in the steps that call a test, a value that is the default of its parameter is told from another one, and can be the default again.
#[test]
fn values_by_default_are_told_apart() {
    let mut s = Screen::new("bydefault");
    let test = s.dir.join(FILES[3].0);
    s.app.session.open_test(&test).unwrap();
    s.app.session.add_parameter(&test, "Plate", Type::Text).unwrap();
    let n = s.app.session.declared(&test, false).unwrap().len() - 1;
    let default = |s: &mut Screen, v: &str| s.app.session.set(&Place::Parameter(test.clone(), n), v).unwrap();
    default(&mut s, "AAA");
    let path = {
        let p = &s.app.session.suite.as_ref().unwrap().projects[0];
        p.entries_of(p.keywords.iter().find(|k| k.name == "First").unwrap())[0].clone()
    };
    let place = Place::ItemParameter(0, path.clone(), n);
    s.app.session.set(&place, "AAA").unwrap();
    s.app.choose(Chosen::Item(0, path));
    // It is looked at apart.
    let look = |s: &mut Screen| for _ in 0..20 {
        s.frame(vec![]);
        s.app.defaults.wait_and_keep();
        // A change is looked at when no other one follows it.
        std::thread::sleep(std::time::Duration::from_millis(45));
    };
    look(&mut s);
    // As in the forms of the web: seen while nobody is in the box, and gone when somebody is. Escape leaves it as it was.
    let value = |s: &Screen| s.app.session.field(&place).unwrap().value.clone();
    let back = |s: &Screen| s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", "Volver al valor por defecto".to_string()))));
    let outside = egui::pos2(700.0, 700.0);
    // The other parameter has one of its own.
    let crosses = |s: &Screen| s.texts.iter().filter(|t| t.0 == icon::CLOSE && t.1.left() > 1300.0).count();
    assert!(s.sees("AAA") && s.sees("abc") && s.sees("Plate *") && crosses(&s) == 1, "{:?}", s.texts);
    let field = |s: &Screen| s.texts.iter().rev().find(|t| t.0 == "AAA" && t.1.left() > 1200.0).unwrap().1.center();
    let at = field(&s);
    s.click_at(at);
    assert!(!s.texts.iter().any(|t| t.0 == "AAA" && t.1.left() > 1200.0), "{:?}", s.texts);
    s.key(Key::Escape, Modifiers::NONE);
    s.frame(vec![]);
    assert!(value(&s) == "AAA" && field(&s) == at && !s.app.half_typed());
    // Something typed is another value, and the cross puts the default again.
    s.click_at(at);
    s.frame(vec![Event::Text("BBB".into())]);
    s.key(Key::Enter, Modifiers::NONE);
    look(&mut s);
    assert!(value(&s) == "BBB" && crosses(&s) == 2 && !s.sees("Plate *"));
    // Another default in the test is seen here too.
    default(&mut s, "CCC");
    look(&mut s);
    let cross = back(&s).unwrap().center();
    s.click_at(cross);
    assert_eq!(value(&s), "CCC");
    // Empty is a value too: it is what is left in the box, and has its cross.
    s.frame(vec![]);
    s.click_at(at);
    s.click_at(outside);
    look(&mut s);
    assert!(value(&s).is_empty() && crosses(&s) == 2);
    // A tab that nobody would see is not the same.
    default(&mut s, "CCC\t");
    s.app.session.set(&place, "CCC").unwrap();
    look(&mut s);
    let cross = back(&s).unwrap().center();
    s.click_at(cross);
    assert_eq!(value(&s), "CCC\t");
    look(&mut s);
    assert!(s.sees("CCC→"), "{:?}", s.texts);
}

#[test]
fn what_is_not_seen_of_a_value_is_marked() {
    for (t, seen) in [("a b", "a b"), ("a\t", "a→"), ("  a ", "··a·"), ("a\r\nb", "a¶b"), ("  ", "··"), ("", "")] {
        assert_eq!(with_marks(t), seen);
    }
}

/// Takes something out as whoever says yes to everything.
fn take(s: &mut Screen, node: &Node) {
    s.app.change_list(node, lists_ui::Change::Remove);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    if s.sees("Quitar de todas formas") {
        s.click("Quitar de todas formas");
    }
    s.frame(vec![]);
}

/// A test that runs is taken out of its project and of the plan at once, after asking; its file, only when it is asked for, and when it is saved.
#[test]
fn a_test_is_taken_out_with_its_entries() {
    let mut s = Screen::new("takeout");
    s.app.session.create_test(0, "Caller", &s.dir.join("P/K"), None, None).unwrap();
    let caller = s.app.session.suite.as_ref().unwrap().projects[0].keywords.iter().position(|k| k.name == "Caller").unwrap();
    let file = s.app.session.suite.as_ref().unwrap().projects[0].keywords[caller].path.clone();
    let call = openguitest_studio::steps::call_test("First", &[]);
    s.app.session.open_test(&file).unwrap();
    s.app.session.insert_steps(&file, &[], 0, &call).unwrap();
    let first = |s: &Screen| s.app.session.suite.as_ref().unwrap().projects[0].keywords.iter().position(|k| k.name == "First");
    let runs = |s: &Screen| {
        let p = &s.app.session.suite.as_ref().unwrap().projects[0];
        p.keywords.iter().find(|k| k.name == "First").map_or(0, |k| p.entries_of(k).len())
    };
    let (i, before) = (first(&s).unwrap(), runs(&s));
    assert!(before > 0);
    s.app.ask_to_remove(Node::Keyword(0, i));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("también del plan de ejecución") && s.sees("Eliminar también el archivo") && !s.sees("Ctrl+Z vuelve"), "{:?} {:?}", s.app.message, s.texts.iter().rev().take(12).collect::<Vec<_>>());
    s.click("Cancelar");
    assert_eq!((first(&s), runs(&s)), (Some(i), before));
    s.app.ask_to_remove(Node::Keyword(0, i));
    s.frame(vec![]);
    s.frame(vec![]);
    // Somebody calls it: the window says who, and asks again.
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.sees("Se usa en este sitio:") && s.sees("Caller") && s.sees("este proyecto") && first(&s) == Some(i), "{:?}", s.texts);
    s.click("Quitar de todas formas");
    s.frame(vec![]);
    assert!(first(&s).is_none(), "{:?}", s.app.message);
    // One change: it comes back with all its entries.
    s.app.travel(true);
    assert_eq!((first(&s), runs(&s)), (Some(i), before));
    // To the Recycle Bin, once it is saved; undone before, it stays.
    let own = s.dir.join(FILES[3].0);
    s.app.ask_to_remove(Node::Keyword(0, i));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Eliminar también el archivo");
    s.frame(vec![]);
    s.click("Eliminar de todas formas");
    s.frame(vec![]);
    assert!(own.is_file() && first(&s).is_none());
    s.app.travel(true);
    s.app.save_all(None);
    assert!(own.is_file() && runs(&s) == before);
    s.app.ask_to_remove(Node::Keyword(0, first(&s).unwrap()));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Eliminar también el archivo");
    s.frame(vec![]);
    s.click("Eliminar de todas formas");
    s.frame(vec![]);
    s.app.save_all(None);
    assert!(!own.exists() && !std::fs::read_to_string(s.dir.join("P/P.mds")).unwrap().contains("First"), "{:?}", s.app.message);
}

/// Its braces are not comments, nothing of it is taken for an error, and it is saved as it is.
#[test]
fn a_script_of_another_language_is_edited() {
    let mut s = Screen::new("jscript");
    let (list, file) = (s.dir.join("P/Script/Script.tcScript"), s.dir.join("P/Script/Js.sj"));
    let text = std::fs::read_to_string(&list).unwrap().replace("</children>", "<child name=\"Js\" key=\"{J}\" path=\"Js.sj\" /></children>");
    std::fs::write(&list, text).unwrap();
    std::fs::write(&file, "//USEUNIT More\nfunction Main() {\n  return More.Other();\n}\n").unwrap();
    let suite = s.dir.join("S/S.pjs");
    s.app.open_suite(&suite);
    s.app.show_script(0, &file);
    s.frame(vec![]);
    // Its language, beside its name.
    let at = |s: &Screen, text: &str| s.texts.iter().filter(|t| t.0 == text).map(|t| t.1).max_by(|a, b| a.height().total_cmp(&b.height()));
    let (name, language) = (at(&s, "Js").unwrap(), at(&s, "JScript").unwrap_or_else(|| panic!("{:?}", s.texts)));
    assert!(language.left() > name.right() && language.left() < name.right() + 20.0 && language.height() < name.height());
    let v = s.app.script.as_ref().expect("it opens");
    assert!(v.problems.is_empty() && v.routines.iter().map(|r| r.name.as_str()).eq(["Main"]), "{:?}", v.problems);
    assert!(s.app.session.troubles().iter().all(|t| t.name != "Js"));
    s.app.session.set_script(&file, "function Main() {}\n").unwrap();
    s.app.session.save_all().unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "function Main() {}\n");
}

/// All that has not been saved is lost, after asking, and what was being seen is still there.
#[test]
fn all_the_changes_are_discarded() {
    let mut s = Screen::new("discard");
    s.click("First");
    let test = s.app.test.clone().unwrap().0;
    let steps = s.app.session.test(&test).unwrap().count();
    s.app.ask_to_discard();
    assert!(s.app.ask.is_none() && s.app.message.as_ref().unwrap().1.contains("No hay cambios"));
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("comment"));
    s.app.session.create_test(0, "NewOne", &s.dir.join("P/K"), None, None).unwrap();
    s.app.step = Some(vec![0]);
    s.app.ask_to_discard();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("¿Descartar todos los cambios?") && s.sees("First.tcKDTest"), "{:?}", s.texts);
    s.click("Cancelar");
    assert_eq!(s.app.session.test(&test).unwrap().count(), steps + 1);
    s.app.ask_to_discard();
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Descartar los cambios");
    s.frame(vec![]);
    assert!(s.app.session.modified().is_empty() && s.app.session.test(&test).unwrap().count() == steps && !s.app.session.can_undo());
    assert!(s.app.test.as_ref().unwrap().0 == test && s.app.step == Some(vec![0]) && !s.sees("NewOne"), "{:?} {:?}", s.app.test, s.app.step);
}

/// The guides are read inside, also where there is only the program.
#[test]
fn the_guides_are_read_in_a_window() {
    let mut s = Screen::new("guide");
    s.app.open_guide(0);
    for _ in 0..3 {
        s.frame(vec![]);
    }
    assert!(s.sees("Guía de uso") && s.sees("Solo está en inglés"), "{:?}", s.texts);
    s.click("Comparación con TestComplete");
    s.frame(vec![]);
    assert!(s.sees("Technologies") && s.sees("Steps: running them"), "{:?}", s.texts);
    // From the index, a title far below.
    assert!(!s.sees("aqConvert"));
    s.click("Scripts");
    // It moves there little by little.
    for _ in 0..30 {
        s.frame(vec![]);
    }
    assert!(s.sees("aqConvert"), "{:?}", s.texts);
    s.key(Key::Escape, Modifiers::NONE);
    assert!(s.app.reading.is_none());
}

/// A code that is not finished goes on in its step, and only stops what needs it to be right.
#[test]
fn what_is_half_typed_does_not_stop_the_rest() {
    let mut s = Screen::new("half");
    s.click("First");
    let test = s.app.test.clone().unwrap().0;
    let add = |s: &mut Screen, id: &'static str| {
        s.app.run(&s.ctx.clone(), steps_ui::Action::Add(id));
        s.frame(vec![]);
        s.app.step.clone().unwrap()
    };
    let at = add(&mut s, "code");
    s.app.session.set(&Place::Step(test.clone(), at.clone(), 0), "Log.Message('a')").unwrap();
    s.frame(vec![]);
    // In its form: the table of the steps has the same text.
    let write = |s: &mut Screen, old: &str, new: &str| {
        let at = s.texts.iter().find(|t| t.0 == old && t.1.left() > 1180.0).unwrap_or_else(|| panic!("{old}: {:?}", s.texts)).1.center();
        s.click_at(at);
        s.key(Key::A, Modifiers::COMMAND);
        s.frame(vec![Event::Text(new.into())]);
        s.frame(vec![]);
    };
    write(&mut s, "Log.Message('a')", "Sys.WaitProcess(");
    // Another step, added above while it is half typed.
    s.app.step = Some(vec![0]);
    s.app.anchor = None;
    assert!(s.app.ready_to(&steps_ui::Action::Add("comment")));
    assert_eq!(s.app.drafts.iter().map(|d| d.text.as_str()).collect::<Vec<_>>(), ["Sys.WaitProcess("], "{:?} {:?}", s.app.typing.as_ref().map(|t| &t.text), s.app.session.field(&Place::Step(test.clone(), at.clone(), 0)));
    add(&mut s, "comment");
    let moved = vec![at[0] + 1];
    assert!(matches!(&s.app.drafts[0].place, Place::Step(_, p, _) if *p == moved), "{:?}", s.app.drafts[0].place);
    assert!(s.app.problem(&test, &moved).unwrap().1.contains("falta cerrar"));
    // The window that adds things to a project is opened.
    assert!(s.app.ready_for(&lists_ui::Change::New) && s.app.message.is_none());
    // Something else is seen, and saving leads to it.
    s.app.choose(Chosen::Suite);
    s.frame(vec![]);
    assert!(s.app.test.is_none());
    s.app.save_all(None);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.step == Some(moved.clone()) && s.sees("Sys.WaitProcess(") && s.sees("falta cerrar"), "{:?} {:?}", s.app.step, s.texts);
    assert!(s.app.message.as_ref().is_some_and(|m| !m.0) && !std::fs::read_to_string(&test).unwrap().contains("WaitProcess"));
    // Moving steps waits for it, and once it is right all is saved.
    assert!(!s.app.ready_to(&steps_ui::Action::Up));
    write(&mut s, "Sys.WaitProcess(", "Sys.WaitProcess('App', 5)");
    s.app.save_all(None);
    let text = std::fs::read_to_string(&test).unwrap();
    assert!(text.contains("Sys.WaitProcess(&apos;App&apos;, 5)") && !s.app.half_typed(), "{:?}", s.app.message);
    // Esc leaves what there was.
    s.frame(vec![]);
    write(&mut s, "Sys.WaitProcess('App', 5)", "Sys.(");
    assert!(s.app.set_aside());
    s.frame(vec![]);
    s.click("Sys.(");
    s.key(Key::Escape, Modifiers::NONE);
    s.frame(vec![]);
    assert!(!s.app.half_typed() && s.sees("Sys.WaitProcess('App', 5)"), "{:?}", s.texts);
}

/// A program is asked something else, and goes on being the same one.
#[test]
fn a_step_on_a_process_asks_another_thing() {
    let mut s = Screen::new("ofprocess");
    s.click("First");
    let test = s.app.test.clone().unwrap().0;
    let text = openguitest_studio::steps::of_process("App", "Close").unwrap().replace("Index=\"1\"", "Index=\"3\"");
    s.app.session.insert_steps(&test, &[], 0, &text).unwrap();
    s.app.step = Some(vec![0]);
    s.frame(vec![]);
    s.app.session.set_process_action(&test, &[0], "Path").unwrap();
    let written = |s: &mut Screen| {
        s.app.session.save_all().map_err(|_| "not saved").unwrap();
        std::fs::read_to_string(&test).unwrap()
    };
    assert!(written(&mut s).contains(r#"<Data Description="The path to the executable that started the process." Action="Path" InvokeKind="1" Process="App" Index="3" />"#), "{}", written(&mut s));
    s.app.session.set_process_action(&test, &[0], "Terminate").unwrap();
    assert!(written(&mut s).contains(r#"Action="Terminate" Process="App" Index="3" />"#));
    s.app.session.set_process_action(&test, &[0], "Close").unwrap();
    assert!(written(&mut s).contains(r#"Name="WaitTimeout""#));
}

/// In a project of another language, a step that reads a text is written as TestComplete does, and so is what it is changed for.
#[test]
fn a_step_that_reads_a_text_is_created_and_changed() {
    use openguitest_studio::languages::Language;
    let mut s = Screen::new("ocr");
    s.app.session.create_project_in(None, "Java", None, Some(Language::JavaScript)).unwrap();
    let home = s.app.session.suite.as_ref().unwrap().projects[1].path.parent().unwrap().join("KeywordTests");
    let test = s.app.session.create_test(1, "Reads", &home, None, None).unwrap();
    s.app.go_to("Reads", None);
    s.frame(vec![]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("ocr"));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("OCR Action") && s.sees("Cuál, si hay varios"), "{:?} {:?}", s.app.message, s.texts);
    let set = |s: &mut Screen, path: usize, name: &str, value: &str| {
        let i = s.app.session.test(&test).unwrap().steps[path].fields.iter().position(|f| f.name == name).unwrap();
        s.app.session.set(&Place::Step(test.clone(), vec![path], i), value).unwrap();
    };
    // Chosen in the list of what it does.
    s.click_first("Click");
    s.frame(vec![]);
    s.click("ClickNextTo   ·   Pulsar al lado del texto");
    s.frame(vec![]);
    for (name, value) in [("Object", "Aliases.Shop.MainForm"), ("Selected Text", "CoffeeEspresso")] {
        set(&mut s, 0, name, value);
    }
    s.frame(vec![]);
    assert!(s.sees("A qué lado del texto") && s.sees("toBottom"), "{:?}", s.texts);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("check-ocr"));
    for (name, value) in [("SearchArea", "Aliases.Shop.MainForm"), ("Text", "*Coffee*")] {
        set(&mut s, 1, name, value);
    }
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let text = std::fs::read_to_string(&test).unwrap();
    let saved: String = include_str!("../../formats/tests/fixture/Ocr.xml").split_inclusive("</Operation>\r\n").take(2).flat_map(str::lines).map(|l| format!("\t\t\t{l}\r\n")).collect();
    assert!(text.contains(&saved), "{text}");
    s.app.session.set_ocr_action(&test, &[0], "Click").unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let text = std::fs::read_to_string(&test).unwrap();
    assert!(text.contains("Action=\"Click\" TBlockIntType=\"1\">") && text.contains("Name=\"Shift\"") && text.contains("Aliases.Shop.MainForm;") && !text.contains("Direction") && !text.contains(Language::id(None)), "{text}");
}

/// A value comes from a variable of the project or of the suite, chosen among those that there are, and so does what a step stores.
#[test]
fn variables_of_the_project_and_the_suite_are_chosen() {
    use openguitest_studio::keyword::Source;
    let mut s = Screen::new("othervars");
    s.click("First");
    let test = s.app.test.clone().unwrap().0;
    let (project, suite) = (s.dir.join("P/P.mds"), s.dir.join("S/S.pjs"));
    // Without any, there is nothing to choose, and nothing changes.
    s.click("Esperar 2 s");
    s.click("123");
    s.click("variable del proyecto");
    assert!(s.sees("sin variables") && s.app.message.is_none(), "{:?}", s.app.message);
    s.click("Dejarlo como estaba");
    for name in ["One", "Two"] {
        s.app.session.add_variable(&project, name, Type::Int).unwrap();
    }
    s.app.session.add_variable(&suite, "Shared", Type::Int).unwrap();
    s.frame(vec![]);
    s.click("123");
    s.click("variable del proyecto");
    s.click("elige una variable");
    s.click("One");
    s.click("One");
    s.click("Two");
    let first = |s: &Screen| s.app.session.test(&test).unwrap().steps[0].fields[0].clone();
    assert_eq!((first(&s).value.as_str(), first(&s).of_project), ("Two", true), "{:?}", s.app.message);
    s.click("v. proy.");
    s.click("variable de la suite");
    s.click("elige una variable");
    s.click("Shared");
    assert_eq!((first(&s).value.as_str(), first(&s).of_suite), ("Shared", true));
    // Where a step leaves something is only a variable, of one place or another.
    s.app.session.add_variable(&test, "own", Type::Text).unwrap();
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("set-variable"));
    s.frame(vec![]);
    let place = Place::Step(test.clone(), vec![1], 0);
    let field = s.app.session.field(&place).unwrap().clone();
    assert_eq!(field.sources(), [Source::Variable, Source::ProjectVariable, Source::SuiteVariable]);
    assert!(s.app.session.assign(&place, Source::Text, "x").is_err());
    s.app.session.assign(&place, Source::ProjectVariable, "One").unwrap();
    // And the tags, typed in any way.
    assert!(s.app.session.set(&Place::Tags(test.clone()), "a (b)").is_err());
    s.app.session.set(&Place::Tags(test.clone()), "fast, @web fast").unwrap();
    s.frame(vec![]);
    assert!(s.sees("@fast @web") && s.app.session.test(&test).unwrap().tags == ["fast", "web"]);
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let text = std::fs::read_to_string(&test).unwrap();
    assert!(text.contains(r#"VariableType="1" VariableName="Shared""#) && text.contains(r#"<Data VariableType="2" VariableName="One">"#) && text.contains(r#" Tags="@fast @web""#), "{text}");
    s.app.session.set(&Place::Tags(test.clone()), "").unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    assert!(!std::fs::read_to_string(&test).unwrap().contains("Tags="));
}

/// A project without `Events` gets it, and each event is answered with a test, a routine or a new one.
#[test]
fn events_are_answered_from_the_window() {
    let mut s = Screen::new("events");
    s.app.choose(Chosen::Project(0));
    s.frame(vec![]);
    s.click("Responder a sus eventos…");
    s.frame(vec![]);
    let list = s.dir.join("P/Events/Events.tcAX");
    let answered = |s: &Screen| s.app.session.events_of(&s.app.session.suite.as_ref().unwrap().projects[0]).into_iter().flat_map(|c| c.handlers).map(|h| (h.event, h.name)).collect::<Vec<_>>();
    assert!(s.sees("Todavía no hay eventos") && !s.sees("OnLogError") && !list.exists(), "{:?} {:?}", s.app.message, s.texts);
    // Those that there are come in a window, with what each one is, and they enter without an answer.
    s.click("Añadir eventos…");
    s.frame(vec![Event::Text("empieza un".into())]);
    s.frame(vec![]);
    assert!(s.sees("Empieza un test del plan") && s.sees("OnStartTestCase") && !s.sees("OnLogError"), "{:?}", s.texts);
    s.click("OnStartTestCase");
    s.click("OnStartTest");
    s.click("Añadir 2");
    s.frame(vec![]);
    assert!(s.sees("2 eventos") && s.sees("Qué responde") && !s.sees("Añadir eventos a") && answered(&s).is_empty(), "{:?} {:?}", s.app.message, s.texts);
    // Those that it has are not offered again.
    s.click("Añadir eventos…");
    s.frame(vec![]);
    assert_eq!(s.texts.iter().filter(|t| t.0 == "OnStartTest").count(), 1);
    s.key(Key::Escape, Modifiers::NONE);
    s.frame(vec![]);
    s.click("Quitar OnStartTestCase");
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("1 evento"), "{:?}", s.texts);
    s.click_first("Responder con…");
    s.click("Un test");
    s.click("First");
    assert_eq!(answered(&s), [("OnStartTest".to_string(), "First".to_string())], "{:?}", s.app.message);
    // With a new routine, that is shown.
    s.app.session.answer_with_new(0, "OnLogError", 0).unwrap();
    let name = s.app.session.answer_with_new(0, "OnLogWarning", 0).unwrap();
    assert_eq!(name, "GeneralEvents_OnLogWarning");
    let script = s.app.session.suite.as_ref().unwrap().projects[0].scripts[0].clone();
    assert!(s.app.session.script(&script.path).unwrap().contains("procedure GeneralEvents_OnLogError(Sender; LogParams);"));
    s.app.open_routine(0, &script.name, &name);
    s.frame(vec![]);
    assert!(matches!(s.app.chosen, Some(Chosen::Part(0, ListKind::Scripts, 0))) && s.app.message.is_none(), "{:?}", s.app.message);
    let uses = s.app.session.uses_of_routine(&script.name, &name);
    assert!(uses.len() == 1 && uses[0].name.ends_with("OnLogWarning"), "{uses:?}");
    s.app.go_to_use(&uses[0]);
    s.frame(vec![]);
    assert!(s.sees("3 eventos") && s.sees(&format!("{}.{name}", script.name)), "{:?}", s.texts);
    // It is said that it answers, and with another name it is still the answer.
    assert!(s.app.session.users_of(0, &openguitest_studio::session::remove::Goes::Part(ListKind::Scripts, 0)).contains(&"el evento OnLogError".to_string()));
    let test = s.dir.join("P/K/First.tcKDTest");
    let (test, _) = s.app.session.rename_file(ListKind::Keywords, &test, "Begin").unwrap();
    assert_eq!(answered(&s)[0].1, "Begin");
    assert!(!s.app.session.troubles().iter().any(|t| t.file == list));
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    assert!(test.is_file() && std::fs::read_to_string(s.dir.join("P/P.mds")).unwrap().contains(r#"<child name="Events" key="{"#));
    let project = openguitest_studio::suite::Project::load(&s.dir.join("P/P.mds"), true);
    let there = project.extras.iter().find(|x| x.kind == suite::ExtraKind::Events).unwrap();
    assert!(project.problems.is_empty() && there.entries.iter().map(|e| e.name.as_str()).eq(["OnStartTest", "OnLogError", "OnLogWarning"]), "{:?}", project.problems);
    // A routine that goes is missed.
    s.app.session.set_script(&script.path, "procedure Other; begin end;").unwrap();
    let all = s.app.session.troubles();
    let found = all.iter().find(|t| t.file == list).unwrap();
    assert_eq!(found.troubles.len(), 2, "{:?}", found.troubles);
    s.frame(vec![]);
    assert!(s.sees("ya no está en el proyecto"));
    // Taken out with its answer; the routine stays.
    s.click("Quitar OnStartTest");
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(!answered(&s).iter().any(|a| a.0 == "OnStartTest") && s.app.session.script(&script.path).is_some());
    // Undone until there was nothing, the project is as it was.
    while s.app.session.can_undo() {
        s.app.session.undo();
    }
    s.frame(vec![]);
    assert!(!s.app.session.suite.as_ref().unwrap().projects[0].extras.iter().any(|x| x.kind == suite::ExtraKind::Events));
}

/// With `Stores` and without it: its first picture brings what is missing, and undoing takes it away.
#[test]
fn the_first_picture_of_a_project_brings_its_list() {
    let mut s = Screen::new("first-region");
    s.app.session.create_project(None, "Bare", None).unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let mut png = Vec::new();
    let mut e = png::Encoder::new(&mut png, 5, 3);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&[90; 45]).unwrap();
    let picture = s.dir.join("Logo.png");
    std::fs::write(&picture, png).unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.frame(vec![]);
    for (p, folder) in [(0, "P"), (1, "Bare")] {
        let regions = |s: &Screen| s.app.session.suite.as_ref().unwrap().projects[p].extras.iter().filter(|x| x.kind == openguitest_studio::suite::ExtraKind::Regions).flat_map(|x| x.entries.iter().map(|e| e.name.clone())).collect::<Vec<_>>();
        adding(&mut s, Node::Project(p), lists_ui::Change::New);
        s.click("Region");
        assert!(s.sees("Nuevo") && s.sees("Ya existe"), "{:?}", s.texts);
        s.click("Ya existe");
        s.frame(vec![Event::Text(picture.display().to_string())]);
        s.key(Key::Enter, Modifiers::NONE);
        assert_eq!(regions(&s), ["Logo"], "{:?}", s.app.message);
        assert!(matches!(s.app.chosen, Some(Chosen::Extra(q, _)) if q == p));
        wait_for(&mut s, "5 × 3");
        s.click("Deshacer");
        assert!(regions(&s).is_empty());
        s.click("Rehacer");
        assert_eq!(regions(&s), ["Logo"]);
        s.key(Key::S, Modifiers::CTRL);
        let read = |f: &str| std::fs::read_to_string(s.dir.join(folder).join("Stores").join(f)).unwrap();
        assert!(read("Stores.tcStores").contains(r#"type="Regions" typeId="{DA6D7EF7-5B05-4735-AAF0-A85E47D47989}" pluginName="Stores" path="Regions.tcRegions""#));
        assert!(read("Regions.tcRegions").contains(r#"FileName="Regions\Logo.png""#));
        // As it is read from the disk.
        let project = openguitest_studio::suite::Project::load(&s.dir.join(folder).join(format!("{folder}.mds")), true);
        assert!(project.problems.is_empty() && project.extras.iter().any(|x| x.entries.iter().any(|e| e.name == "Logo" && e.file.as_ref().is_some_and(|f| f.is_file()))), "{:?}", project.problems);
    }
}

/// What another program writes is read again, and nothing that is not saved here is lost.
#[test]
fn changes_from_outside_are_read() {
    let mut s = Screen::new("outside");
    (s.app.disk.on, s.app.disk.pause) = (true, std::time::Duration::ZERO);
    // The first look may have begun before the change, and a file seen half written is seen again: some more, however long they take.
    let look = |s: &mut Screen| {
        let (last, limit) = (s.app.disk.looks + 4, std::time::Instant::now() + std::time::Duration::from_secs(120));
        while s.app.disk.looks < last && std::time::Instant::now() < limit {
            s.frame(vec![]);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        s.frame(vec![]);
        s.frame(vec![]);
    };
    let (tools, test, project) = (s.dir.join("P/Script/Tools.sd"), s.dir.join("P/K/First.tcKDTest"), s.dir.join("P/P.mds"));
    let edit = |f: &Path, a: &str, b: &str| {
        let old = std::fs::read_to_string(f).unwrap();
        assert!(old.contains(a), "{a} in {old}");
        std::fs::write(f, old.replacen(a, b, 1)).unwrap();
    };
    s.app.go_to("First", None);
    look(&mut s);
    let ms = |s: &Screen| s.app.session.test(&s.dir.join("P/K/First.tcKDTest")).unwrap().steps[0].fields[0].value.clone();
    assert_eq!(ms(&s), "2000");
    // The test that is seen, and a script that is not open.
    edit(&test, "ValueValue=\"2000\"", "ValueValue=\"3456\"");
    look(&mut s);
    assert!(ms(&s) == "3456" && s.sees("First.tcKDTest ha cambiado en el disco: leído otra vez"), "{:?}", s.app.message);
    let version = s.app.session.version;
    std::fs::write(&tools, "procedure Fresh;\nbegin\nend;\n").unwrap();
    look(&mut s);
    assert!(s.app.session.version > version && s.app.session.script_text(&tools).unwrap().contains("Fresh"));
    assert!(matches!(s.app.chosen, Some(Chosen::Keyword(0, _))));
    // The plan of the project, that nobody had opened.
    let name = s.app.session.suite.as_ref().unwrap().projects[0].items[0].name.clone();
    edit(&project, &format!("<testItem name=\"{name}\""), "<testItem name=\"Outside\"");
    look(&mut s);
    assert_eq!(s.app.session.suite.as_ref().unwrap().projects[0].items[0].name, "Outside");
    // What is saved from here says nothing.
    let place = Place::Step(test.clone(), vec![0], 0);
    s.app.message = None;
    s.app.session.set(&place, "10").unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    look(&mut s);
    assert!(s.app.message.is_none() && s.app.ask.is_none(), "{:?}", s.app.message);
    // With changes here it is asked, and they stay until somebody says so.
    s.app.session.set(&place, "20").unwrap();
    edit(&test, "ValueValue=\"10\"", "ValueValue=\"77\"");
    look(&mut s);
    assert!(s.sees("El archivo ha cambiado en el disco") && ms(&s) == "20", "{:?}", s.texts);
    s.click("Seguir con el mío");
    look(&mut s);
    assert!(s.app.ask.is_none() && ms(&s) == "20");
    edit(&test, "ValueValue=\"77\"", "ValueValue=\"888\"");
    look(&mut s);
    s.click("Leerlo otra vez");
    look(&mut s);
    assert!(ms(&s) == "888" && s.app.session.modified().is_empty());
    // One that is half written is read when it is whole.
    let whole = std::fs::read_to_string(&test).unwrap();
    std::fs::write(&test, &whole[..whole.len() / 2]).unwrap();
    look(&mut s);
    assert_eq!(ms(&s), "888");
    std::fs::write(&test, whole.replacen("888", "999", 1)).unwrap();
    look(&mut s);
    assert_eq!(ms(&s), "999");
    std::fs::remove_file(&tools).unwrap();
    look(&mut s);
    assert!(s.sees("Tools.sd ya no está en el disco"), "{:?}", s.app.message);
}

#[test]
fn all_the_settings_are_in_a_window() {
    let mut s = Screen::new("options");
    let (own, runner) = (s.dir.join("conf/OpenGUITestStudio.ini"), s.dir.join("conf/runner.ini"));
    std::fs::create_dir_all(s.dir.join("conf")).unwrap();
    std::fs::write(&own, "; mine\r\n[Editor]\r\nsteps=sentences\r\n").unwrap();
    std::fs::write(&runner, "[Run]\r\n; also mine\r\nmax_test=5\r\n").unwrap();
    s.app.recent = openguitest_studio::settings::Recent::load(own.clone(), vec![], true);
    let read = |f: &PathBuf| std::fs::read_to_string(f).unwrap();
    s.key(Key::Comma, Modifiers::CTRL);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Colores") && s.sees("En frases") && !s.sees("Paciencia"), "{:?} {:?}", s.app.message, s.texts);
    // Each change is written and used at once, and what was there stays.
    s.click("Los de Windows");
    s.frame(vec![]);
    s.click("Claros");
    s.frame(vec![]);
    assert!(s.app.is_light() && s.app.recent.phrases);
    // Besides the day when the later versions were asked for.
    assert_eq!(read(&own), format!("; mine\r\n[Editor]\r\nsteps=sentences\r\ntheme=light\r\n\r\n[State]\r\nchecked={}\r\n", openguitest_studio::updates::today()));
    s.click("Valores siempre a la vista");
    s.frame(vec![]);
    assert!(s.app.recent.no_values && read(&own).contains("values=no"));
    // And leaves no trace when it is as usual again.
    s.click("Valores siempre a la vista");
    s.frame(vec![]);
    assert!(!s.app.recent.no_values && !read(&own).contains("values="));
    // Those of the runner go to its file. A number is written when it is left, and a wrong one is said.
    s.click("Esperas");
    s.frame(vec![]);
    let type_in = |s: &mut Screen, key: &'static str, text: &str| {
        s.ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("option", key))));
        s.frame(vec![]);
        s.key(Key::A, Modifiers::COMMAND);
        s.frame(vec![Event::Text(text.into())]);
        s.key(Key::Enter, Modifiers::NONE);
        s.frame(vec![]);
    };
    type_in(&mut s, "max_test", "7");
    assert_eq!(read(&runner), "[Run]\r\n; also mine\r\nmax_test=7\r\n");
    type_in(&mut s, "patience", "50");
    assert!(s.sees("Tiene que ser un número entre 1 y 20") && !read(&runner).contains("patience"), "{:?}", s.texts);
    // They are found by what they say, in any section.
    s.click("Buscar un ajuste");
    s.frame(vec![Event::Text("jenkins".into())]);
    s.frame(vec![]);
    assert!(s.sees("Paciencia") && s.sees("JUnit, para Jenkins y otros") && !s.sees("Tiempo máximo de cada test"));
    s.click("JUnit, para Jenkins y otros");
    s.frame(vec![]);
    assert!(read(&runner).ends_with("[Report]\r\nformats=tclog,html\r\n"), "{}", read(&runner));
    // Everything as usual, after asking.
    s.click("Restablecer todo…");
    s.frame(vec![]);
    assert!(s.sees("¿Dejar como de serie 4 ajustes?"), "{:?}", s.texts);
    s.click("Restablecer");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(!read(&runner).contains("max_test") && !read(&runner).contains("formats") && !read(&own).contains("theme") && s.app.recent.light.is_none());
    s.click("Cerrar");
    s.frame(vec![]);
    assert!(!s.sees("Buscar un ajuste"));
    // What was said when it was opened cannot be changed there.
    let given = vec![("pictures".to_string(), "log".to_string())];
    s.app.session.settings = Settings::parse("", given);
    s.app.session.settings.runner = Some(s.dir.clone());
    s.app.show_window("run options");
    s.frame(vec![]);
    s.click("Resultados");
    s.frame(vec![]);
    assert!(s.sees("Fijado al abrir Studio, con --pictures=log"));
}

#[test]
fn the_size_of_everything_is_remembered() {
    let mut s = Screen::new("zoom");
    let own = s.dir.join("OpenGUITestStudio.ini");
    s.app.recent = openguitest_studio::settings::Recent::load(own.clone(), vec![], true);
    s.ctx.set_zoom_factor(1.2);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(std::fs::read_to_string(&own).unwrap().contains("zoom=120"));
    s.app.recent.zoom = None;
    (0..3).for_each(|_| s.frame(vec![]));
    assert_eq!((s.ctx.zoom_factor(), s.app.recent.zoom), (1.0, None));
}

/// Once a day, unless it is chosen not to; by hand, always.
#[test]
fn a_later_version_is_said() {
    use openguitest_studio::updates::Answer;
    let mut s = Screen::new("updates");
    let wait = |s: &mut Screen, text: &str| {
        for _ in patience() {
            s.frame(vec![]);
            if s.sees(text) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("«{text}» is not seen: {:?}", s.texts);
    };
    s.app.updates.own = "0.1.0";
    s.app.updates.ask = |_| panic!("nobody has asked for it");
    s.frame(vec![]);
    assert!(s.app.recent.checked.is_none());
    s.app.updates.ask = |_| Answer::Nothing;
    s.app.menus.help = Some(menu_ui::Help::About);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Buscar actualizaciones");
    wait(&mut s, "Todavía no hay ninguna versión publicada");
    s.app.updates.ask = |_| Answer::Version("0.1.0".into(), String::new());
    s.click("Comprobar otra vez");
    wait(&mut s, "Es la última versión");
    s.click("Cerrar");
    s.frame(vec![]);
    // When it is opened, without looking for it.
    s.app.updates.ask = |_| Answer::Version("99.0.0".into(), String::new());
    s.app.recent.updates = true;
    wait(&mut s, "Hay una versión nueva: 99.0.0");
    // At the bottom, on the right.
    let at = s.texts.iter().find(|t| t.0.contains("99.0.0")).unwrap().1;
    assert!(at.right() > s.size.x - 40.0 && at.bottom() > s.size.y - 30.0, "{at:?}");
    // The same day it is not asked again.
    s.app.updates.ask = |_| panic!("it was asked today");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.recent.checked.is_some() && s.sees("Hay una versión nueva: 99.0.0"));
    s.app.recent.updates = false;
    s.frame(vec![]);
    assert!(!s.sees("Hay una versión nueva: 99.0.0"));
    // One of develop asks for those of develop; what it finds is not said to a release.
    s.app.updates.own = "0.1.3-dev.1a2b3c4";
    s.app.updates.ask = |develop| Answer::Version(if develop { "0.1.9-dev.5d6e7f8" } else { "0.1.0" }.into(), String::new());
    (s.app.recent.updates, s.app.recent.checked) = (true, None);
    wait(&mut s, "Hay una versión nueva: 0.1.9-dev.5d6e7f8");
    s.app.updates.own = "0.1.0";
    s.frame(vec![]);
    assert!(!s.sees("Hay una versión nueva"));
    // Nor a release to one of develop.
    (s.app.updates.own, s.app.recent.newest) = ("0.1.3-dev.1a2b3c4", Some("0.9.0".into()));
    s.frame(vec![]);
    assert!(!s.sees("Hay una versión nueva"));
}

/// A later version is taken, left ready and, when it is asked for, put in its place and opened with the same suite.
#[test]
fn a_later_version_takes_the_place_of_this_one() {
    use openguitest_studio::{install, updates::Answer};
    static OPENED: std::sync::Mutex<Option<(std::path::PathBuf, Option<std::path::PathBuf>)>> = std::sync::Mutex::new(None);
    let mut s = Screen::new("change-version");
    let home = s.dir.join("program");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(install::PROGRAM), "old").unwrap();
    s.app.updates.folder = Some(home.clone());
    (s.app.updates.own, s.app.updates.ask) = ("0.1.0", |_| Answer::Version("0.2.0".into(), String::new()));
    s.app.updates.prepare = |_, _, _| Err("no hay red".into());
    s.app.updates.open = |program, suite| {
        *OPENED.lock().unwrap() = Some((program.into(), suite.map(Into::into)));
        Ok(())
    };
    s.app.look_for_updates(&s.ctx.clone());
    // A window takes its size in its first frames.
    let still = |s: &mut Screen| (0..4).for_each(|_| s.frame(vec![]));
    wait_for(&mut s, "Actualizar");
    still(&mut s);
    s.click("Actualizar");
    wait_for(&mut s, "No se ha actualizado: no hay red");
    s.app.updates.prepare = |folder, version, progress| {
        assert_eq!(version, "0.2.0");
        progress.all.store(1, std::sync::atomic::Ordering::Relaxed);
        std::fs::create_dir(folder.join(".update")).unwrap();
        std::fs::write(folder.join(".update").join(install::PROGRAM), "new").unwrap();
        Ok(())
    };
    still(&mut s);
    s.click("Actualizar");
    wait_for(&mut s, "Volver a abrir ahora");
    still(&mut s);
    // Nothing has changed yet, and what is not saved is asked for.
    assert_eq!(std::fs::read_to_string(home.join(install::PROGRAM)).unwrap(), "old");
    s.app.session.add_program_to(0, std::path::Path::new(r"C:\Bin\My.exe")).unwrap();
    s.click("Volver a abrir ahora");
    still(&mut s);
    assert!(s.sees("Hay cambios sin guardar") && OPENED.lock().unwrap().is_none(), "{:?}", s.texts);
    s.click("Descartar los cambios");
    still(&mut s);
    assert_eq!(std::fs::read_to_string(home.join(install::PROGRAM)).unwrap(), "new");
    assert_eq!(*OPENED.lock().unwrap(), Some((home.join(install::PROGRAM), Some(s.dir.join("S/S.pjs")))));
    assert!(s.app.leaving && s.orders.contains(&egui::ViewportCommand::Close));
}

/// By hand it is asked although it has been today, and what there is new is seen in a window.
#[test]
fn updates_are_looked_for_in_the_menu() {
    use openguitest_studio::updates::Answer;
    let mut s = Screen::new("look-for-updates");
    let wait = |s: &mut Screen, text: &str| {
        for _ in patience() {
            s.frame(vec![]);
            if s.sees(text) {
                // A window takes its size in its first frames.
                (0..4).for_each(|_| s.frame(vec![]));
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("«{text}» is not seen: {:?}", s.texts);
    };
    let from_menu = |s: &mut Screen| {
        s.click("Ayuda");
        s.frame(vec![]);
        s.click("Buscar actualizaciones");
    };
    s.app.updates.own = "0.1.0";
    s.app.recent.checked = Some(openguitest_studio::updates::today());
    s.app.updates.ask = |_| Answer::Version("0.1.0".into(), "- Old".into());
    from_menu(&mut s);
    wait(&mut s, "Es la última versión");
    assert!(s.sees("0.1.0") && !s.sees("Old") && !s.sees("Ir a la descarga"), "{:?}", s.texts);
    s.click("Cerrar");
    s.frame(vec![]);
    s.app.updates.ask = |_| Answer::Failed("no hay red".into());
    from_menu(&mut s);
    wait(&mut s, "no hay red");
    s.click("Cerrar");
    s.frame(vec![]);
    s.app.updates.ask = |_| Answer::Version("0.2.0".into(), "- **Something** new\n\n<details>\n<summary>All of it</summary>\n\n- More\n\n</details>".into());
    from_menu(&mut s);
    wait(&mut s, "Hay una versión nueva");
    for text in ["Esta versión", "0.1.0", "0.2.0", "releases/tag/v0.2.0", "Something", "All of it", "More", "Ir a la descarga"] {
        assert!(s.sees(text), "{text}: {:?}", s.texts);
    }
    assert!(!s.texts.iter().any(|t| t.0.contains("<details>") || t.0.contains("<summary>")));
    s.click("Cerrar");
    s.frame(vec![]);
    // From the window of the program, the same one.
    s.app.menus.help = Some(menu_ui::Help::About);
    s.frame(vec![]);
    s.frame(vec![]);
    let row = s.texts.iter().filter(|t| t.0 == "Hay una versión nueva: 0.2.0").map(|t| t.1).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap();
    s.click_at(row.center());
    wait(&mut s, "Ir a la descarga");
    // And when it is found from there.
    s.click("Cerrar");
    (s.app.updates, s.app.recent.newest) = (Default::default(), None);
    (s.app.updates.own, s.app.updates.ask) = ("0.1.0", |_| Answer::Version("0.2.0".into(), String::new()));
    s.app.menus.help = Some(menu_ui::Help::About);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Buscar actualizaciones");
    wait(&mut s, "Su página no dice nada");
    s.click("Cerrar");
    // When the program is opened, its window comes by itself, until it is said that it does not have to.
    let open = |s: &mut Screen| {
        (s.app.updates, s.app.recent.checked, s.app.recent.newest, s.app.recent.updates) = (Default::default(), None, None, true);
        (s.app.updates.own, s.app.updates.ask) = ("0.1.0", |_| Answer::Version("0.2.0".into(), "- News".into()));
        wait(s, "Hay una versión nueva: 0.2.0");
        s.frame(vec![]);
    };
    open(&mut s);
    assert!(s.sees("Ir a la descarga") && s.sees("News"), "{:?}", s.texts);
    let (box_, close) = (s.texts.iter().find(|t| t.0 == "No volver a mostrar").unwrap().1, s.texts.iter().find(|t| t.0 == "Cerrar").unwrap().1);
    assert!(box_.right() < close.left() && (box_.center().y - close.center().y).abs() < 8.0);
    s.click("No volver a mostrar");
    s.frame(vec![]);
    assert!(s.app.recent.no_update_window);
    s.click("Cerrar");
    open(&mut s);
    assert!(!s.sees("Ir a la descarga"), "{:?}", s.texts);
    // Another day, with the program open: only at the bottom.
    (s.app.recent.no_update_window, s.app.recent.checked) = (false, None);
    (0..5).for_each(|_| s.frame(vec![]));
    assert!(s.app.recent.checked.is_some() && s.sees("Hay una versión nueva: 0.2.0") && !s.sees("Ir a la descarga"));
    // And from there, the window, that updates it, and not its page in the browser.
    s.app.updates.folder = Some(std::env::temp_dir());
    s.click("Hay una versión nueva: 0.2.0");
    wait(&mut s, "Ir a la descarga");
    assert!(s.sees("News") && s.sees("Actualizar"), "{:?}", s.texts);
}

#[test]
fn the_columns_of_the_left_are_put_away_and_unfold() {
    let mut s = Screen::new("drawers");
    s.app.recent.no_palette = false;
    s.click("First");
    s.frame(vec![]);
    let steps = |s: &Screen| s.texts.iter().find(|t| t.0 == "Objeto").unwrap().1.left();
    let wide = steps(&s);
    s.click("Ocultar los proyectos");
    s.click("Ocultar las operaciones");
    s.frame(vec![]);
    assert!(s.app.recent.no_projects && s.app.recent.no_palette && steps(&s) < wide - 400.0, "{wide} {}", steps(&s));
    assert!(!s.sees("KeywordTests") && !s.sees("Test Actions") && s.sees("Proyectos") && s.sees("Operaciones"));
    // Over the rest, that does not move; choosing something in it does not close it, and going to the rest does.
    let narrow = steps(&s);
    s.click("Proyectos");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("KeywordTests") && steps(&s) == narrow, "{:?}", s.texts);
    s.click("KeywordTests   1");
    assert!(s.app.drawers.open.is_some());
    s.click_at(egui::pos2(900.0, 500.0));
    s.frame(vec![]);
    assert!(s.app.drawers.open.is_none() && !s.sees("KeywordTests"));
    // An operation is dragged from there to its place.
    let file = s.app.test.clone().unwrap().0;
    let before = s.app.session.test(&file).unwrap().steps.len();
    s.click("Operaciones");
    s.frame(vec![]);
    s.frame(vec![]);
    let from = s.texts.iter().find(|t| t.0 == "Run Code Snippet").unwrap().1.center();
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    s.frame(vec![Event::PointerMoved(from)]);
    s.frame(vec![button(from, true)]);
    let to = egui::pos2(steps(&s) + 60.0, 600.0);
    s.frame(vec![Event::PointerMoved(from + vec2(20.0, 0.0))]);
    s.frame(vec![Event::PointerMoved(to)]);
    assert!(s.app.drawers.open.is_none());
    s.frame(vec![Event::PointerMoved(to)]);
    s.frame(vec![button(to, false)]);
    s.frame(vec![]);
    assert_eq!(s.app.session.test(&file).unwrap().steps.len(), before + 1);
    // Fixed again, with its pin and with the keyboard.
    s.click("Operaciones");
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Dejarlo fijo");
    s.frame(vec![Event::Key { key: egui::Key::B, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::CTRL }]);
    s.frame(vec![]);
    assert!(!s.app.recent.no_projects && !s.app.recent.no_palette && steps(&s) == wide);
}

#[test]
fn the_description_is_hidden_and_a_new_step_stands_out() {
    let mut s = Screen::new("described");
    s.click("First");
    s.frame(vec![]);
    assert!(s.sees("Descripción") && s.fresh == 0);
    s.click("Ocultar la descripción");
    s.frame(vec![]);
    assert!(s.app.recent.no_description && !s.sees("Descripción") && s.sees("Operación"));
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("comment"));
    s.frame(vec![]);
    assert_eq!(s.fresh, 1);
    for _ in 0..35 {
        s.frame(vec![]);
    }
    assert_eq!(s.fresh, 0);
}

#[test]
fn the_values_are_put_away_and_unfold() {
    let mut s = Screen::new("valuesaway");
    s.click("First");
    s.click("Delay");
    s.frame(vec![]);
    s.click("Ocultar los valores");
    s.frame(vec![]);
    assert!(s.app.recent.no_values && !s.sees("Tipo de acción") && s.sees("Valores"));
    // From its strip, and with a double click on the step.
    s.click("Valores");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Tipo de acción"), "{:?}", s.texts);
    s.click_at(egui::pos2(900.0, 600.0));
    s.frame(vec![]);
    assert!(!s.sees("Tipo de acción"));
    for _ in 0..10 {
        s.frame(vec![]);
    }
    let at = s.texts.iter().rev().find(|t| t.0 == "Delay").unwrap().1.center();
    s.frame(vec![Event::PointerMoved(at)]);
    for pressed in [true, false, true, false] {
        s.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
    s.time += 1.0;
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.drawers.open == Some(Drawer::Values) && s.sees("Tipo de acción"));
    // What was being typed is kept when it folds.
    let (file, _) = s.app.test.clone().unwrap();
    let step = s.app.step.clone().unwrap();
    let place = Place::Step(file, step, 0);
    let text = s.app.session.field(&place).unwrap().value.clone();
    s.app.typing = Some(Typing { place: place.clone(), text: "4321".into(), error: None });
    s.click_at(egui::pos2(900.0, 600.0));
    s.frame(vec![]);
    assert!(s.app.drawers.open.is_none() && s.app.typing.is_none() && text != "4321");
    assert_eq!(s.app.session.field(&place).unwrap().value, "4321");
}

#[test]
fn nothing_is_over_anything_in_a_narrow_window() {
    let mut s = Screen::new("narrow");
    s.app.choose(Chosen::Project(0));
    let long = "Project_WithAVeryLongNameIndeed";
    {
        let suite = s.app.session.suite.as_mut().unwrap();
        suite.name = "Suite_WithALongName".into();
        suite.projects[0].name = long.into();
    }
    let mut seen = [false; 3];
    for (width, height) in (820..=1700).step_by(20).flat_map(|w| [(w, 600.0), (w, 900.0)]) {
        s.size = vec2(width as f32, height);
        s.frame(vec![]);
        s.frame(vec![]);
        let mut bar: Vec<_> = s.texts.iter().filter(|t| t.1.top() > 36.0 && t.1.bottom() < 70.0).cloned().collect();
        bar.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        for two in bar.windows(2) {
            assert!(two[0].1.right() <= two[1].1.left(), "{width}: {two:?}");
        }
        seen[0] |= !bar.iter().any(|t| t.0 == "Abrir");
        seen[1] |= bar.iter().any(|t| t.0 == long);
        let middle = s.place("the middle").unwrap();
        // The name in the middle, and how many run.
        let name = s.texts.iter().find(|t| t.1.top() > 100.0 && t.1.top() < 131.0 && middle.x_range().contains(t.1.left()) && !t.0.ends_with("ejecuta") && t.0.starts_with(|c| c < '\u{E000}')).unwrap_or_else(|| panic!("{width}: {:?}", s.texts)).1;
        let about = s.texts.iter().find(|t| t.0.ends_with("se ejecuta")).map(|t| t.1);
        assert!(about.is_none_or(|a| name.right() < a.left()), "{width}: {name:?} {about:?}");
        seen[2] |= about.is_some();
        // The names of the columns, that are on the same line.
        let line = s.texts.iter().find(|t| t.0 == "Se ejecuta").unwrap().1.center().y;
        let mut names: Vec<_> = s.texts.iter().filter(|t| (t.1.center().y - line).abs() < 4.0 && middle.x_range().contains(t.1.left())).cloned().collect();
        names.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        for two in names.windows(2) {
            assert!(two[0].1.right() <= two[1].1.left(), "{width}: {two:?}");
        }
    }
    // Both ways have been seen.
    assert_eq!(seen, [true; 3]);
}

/// In small windows, and with a screen that makes everything bigger, everything is where it can be seen and pressed, with names of sixty letters.
#[test]
fn everything_fits_in_a_small_window() {
    use openguitest_studio::runner::Status;
    let mut s = Screen::new("small");
    let long = "A_Name_Of_Sixty_Letters_That_Somebody_Wrote_For_His_Own_Test";
    assert_eq!(long.len(), 60);
    {
        let suite = s.app.session.suite.as_mut().unwrap();
        suite.name = long.into();
        suite.projects[0].name = long.into();
        suite.projects[0].items[0].children[0].name = long.into();
        suite.projects[0].keywords[0].name = long.into();
    }
    s.app.open_nodes.extend([Node::Parts(0, ListKind::Scripts), Node::Stores(0)]);
    // The name of the suite that is in use is longer than any place for it.
    let used = Status { suite: long.into(), test: long.into(), number: 3, total: 12, failed: 2, passed: 1, ..Default::default() };
    // The size of the window in points: at 100 %, at 125 % and at 150 %.
    for (width, height) in [(800.0, 480.0), (820.0, 480.0), (960.0, 576.0), (1000.0, 600.0), (1092.0, 614.0), (1366.0, 768.0), (1600.0, 900.0)] {
        for view in ["suite", "plan", "item", "test", "variables", "script", "table"] {
            for running in [false, true] {
                let what = format!("{width}x{height} {view} {running}");
                s.app.side = declared_ui::Side::Steps;
                s.app.choose(match view { "suite" => Chosen::Suite, "plan" => Chosen::Project(0), "item" => Chosen::Item(0, vec![0, 0]), "script" => Chosen::Part(0, ListKind::Scripts, 0), "table" => Chosen::Part(0, ListKind::Tables, 0), _ => Chosen::Keyword(0, 0) });
                if view == "variables" {
                    s.app.side = declared_ui::Side::Variables;
                }
                s.size = vec2(width, height);
                s.app.running.status = running.then(|| used.clone());
                s.frame(vec![]);
                s.app.running.status = running.then(|| used.clone());
                s.forget();
                s.frame(vec![]);
                let window = Rect::from_min_size(Pos2::ZERO, s.size);
                // The columns and the middle, one beside the other.
                let middle = s.place("the middle").unwrap();
                let left = s.place("drawer Proyectos").unwrap();
                assert!(left.right() <= middle.left() + 1.0 && middle.width() >= 459.0, "{what}: {left} {middle}");
                if let Some(right) = s.place("drawer Valores") {
                    assert!(middle.right() <= right.left() + 1.0 && right.right() <= width + 0.5, "{what}: {middle} {right}");
                    // Without a step chosen, the steps have its place.
                    let idle = s.app.test.is_some() && s.app.step.is_none();
                    assert_eq!(right.width() < 30.0, width < if idle { 1150.0 } else { 1000.0 }, "{what}");
                } else {
                    assert!((middle.right() - width).abs() < 1.5, "{what}: {middle}");
                }
                // The bar: one after another, and the last one is reached.
                let mut bar: Vec<(&str, Rect)> = ["Nuevo", "Guardar", "Deshacer", "Rehacer", "Ejecutar lo último abierto", "Qué ejecutar y cómo", "Grabar", "Inspector aparte", "Ir a", "progress", "Problemas", "Ejecución", "Ajustes"].into_iter().filter_map(|n| Some((n, s.place(n)?))).collect();
                bar.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
                assert!(bar.windows(2).all(|w| w[0].1.right() <= w[1].1.left() + 1.5), "{what}: {bar:?}");
                assert!(bar.len() == 12 && bar.last().unwrap().0 == "Ajustes" && bar.iter().all(|b| window.contains_rect(b.1)), "{what}: {bar:?}");
                // The name of the project, and the two buttons after it.
                let (play, add) = (s.place(&format!("Ejecutar {long}")).unwrap(), s.place(&format!("Añadir a {long}")).unwrap());
                let name = s.texts.iter().find(|t| t.0 == long && left.contains_rect(t.1) && (t.1.center().y - play.center().y).abs() < 4.0).unwrap_or_else(|| panic!("{what}: {:?}", s.texts)).1;
                assert!(name.right() <= play.left() && play.right() <= add.left() + 2.5 && add.right() <= left.right(), "{what}: {name} {play} {add}");
                // No text goes out of its place, but for the names of the tabs, that are moved.
                let tabs = middle.top();
                let halved: Vec<_> = s.halved.iter().filter(|t| !(t.1.bottom() <= tabs && t.1.top() > left.top() - 2.0)).collect();
                assert!(halved.is_empty(), "{what}: {halved:?}");
                // What is below is of the middle.
                for t in s.texts.iter().filter(|t| t.0.starts_with("Variables (") || t.0.starts_with("Parámetros (") || t.0 == "Propiedades") {
                    assert!(t.1.left() >= middle.left() && t.1.right() <= middle.right(), "{what}: {t:?} {middle}");
                }
                if view == "plan" {
                    let of = |t: &str| s.texts.iter().find(|x| x.0 == t && middle.contains(x.1.center())).unwrap_or_else(|| panic!("{what}: {t} {:?}", s.texts)).1.left();
                    let (name, runs, values) = (of("Nombre"), of("Qué ejecuta"), of("Parámetros"));
                    assert!(runs - name >= 150.0 && values - runs >= 90.0, "{what}: {name} {runs} {values}");
                }
            }
        }
    }
}

/// The values fold by themselves when the window is small, and come back as they were: nobody has put them away.
#[test]
fn the_columns_give_way_and_come_back() {
    let mut s = Screen::new("giveway");
    s.click("First");
    s.click("Delay");
    let width = |s: &Screen, which: &str| s.place(&format!("drawer {which}")).unwrap().width();
    let at = |s: &mut Screen, w: f32| {
        s.size = vec2(w, 600.0);
        s.frame(vec![]);
        s.frame(vec![]);
        (width(s, "Proyectos").round(), width(s, "Valores").round())
    };
    let usual = at(&mut s, 1600.0);
    assert!(usual.0 >= 280.0 && usual.1 >= 360.0, "{usual:?}");
    assert!(at(&mut s, 1000.0).1 < usual.1 && s.sees("Tipo de acción"));
    let small = at(&mut s, 800.0);
    assert!(small.0 == usual.0 && small.1 < 30.0, "{small:?}");
    assert!(!s.sees("Tipo de acción") && !s.app.recent.no_values);
    // From its strip, over the steps and inside of the window.
    s.click("Valores");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Tipo de acción") && s.halved.iter().all(|t| t.1.right() < 800.0), "{:?}", s.halved);
    s.key(Key::Escape, Modifiers::NONE);
    // With the keyboard, it is not put away for later.
    let least = at(&mut s, 600.0);
    assert!(least.0 < 30.0 && least.1 < 30.0, "{least:?}");
    s.key(Key::B, Modifiers::CTRL);
    assert!(s.app.drawers.open == Some(Drawer::Projects) && !s.app.recent.no_projects);
    s.key(Key::B, Modifiers::CTRL);
    assert!(s.app.drawers.open.is_none());
    assert_eq!(at(&mut s, 1600.0), usual);
}

/// The columns of the plan are as wide as what they have, until somebody moves them.
#[test]
fn the_plan_gives_room_to_what_it_has() {
    let mut s = Screen::new("planroom");
    s.app.choose(Chosen::Project(0));
    s.size = vec2(1500.0, 700.0);
    let starts = |s: &mut Screen| {
        s.frame(vec![]);
        s.frame(vec![]);
        let middle = s.place("the middle").unwrap();
        ["Nombre", "Qué ejecuta", "Parámetros"].map(|t| s.texts.iter().find(|x| x.0 == t && middle.contains(x.1.center())).unwrap().1.left())
    };
    let before = starts(&mut s);
    s.app.session.suite.as_mut().unwrap().projects[0].items[0].children[0].name = "A_Name_Of_Sixty_Letters_That_Somebody_Wrote_For_His_Own_Test".into();
    let after = starts(&mut s);
    assert!(after[1] - after[0] > before[1] - before[0] + 20.0, "{before:?} {after:?}");
    s.app.recent.plan_columns = vec![0.2, 0.5];
    let moved = starts(&mut s);
    s.app.session.suite.as_mut().unwrap().projects[0].items[0].children[0].name = "x".into();
    assert_eq!(starts(&mut s), moved);
}

/// What is written is what TestComplete 15.86 writes.
#[test]
fn a_parameter_of_the_plan_takes_a_variable() {
    let mut s = Screen::new("planned");
    let (test, project, suite) = (s.dir.join(FILES[3].0), s.dir.join(FILES[1].0), s.dir.join(FILES[0].0));
    s.app.session.open_test(&test).unwrap();
    s.app.session.add_parameter(&test, "Ratio", Type::Float).unwrap();
    s.app.session.add_variable(&project, "Total", Type::Text).unwrap();
    s.app.session.add_variable(&project, "Other", Type::Int).unwrap();
    s.app.session.add_variable(&suite, "Shared", Type::Text).unwrap();
    let place = |i| Place::ItemParameter(0, vec![0, 0], i);
    s.app.choose(Chosen::Item(0, vec![0, 0]));
    for _ in 0..20 {
        s.frame(vec![]);
        s.app.defaults.wait_and_keep();
        std::thread::sleep(std::time::Duration::from_millis(45));
    }
    // Its kind is the button of its origin.
    s.click("abc");
    s.frame(vec![]);
    s.click("variable del proyecto");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.session.field(&place(0)).unwrap().source() == Some(Source::Text));
    s.click("elige una variable");
    s.frame(vec![]);
    s.click("Total");
    s.frame(vec![]);
    s.frame(vec![]);
    let field = |s: &Screen, i| s.app.session.field(&place(i)).map(|f| (f.source(), f.value.clone())).unwrap();
    assert_eq!(field(&s, 0), (Some(Source::ProjectVariable), "Total".to_string()), "{:?}", s.app.message);
    assert!(s.sees("v. proy.") && s.sees("who") && !s.sees("who *"), "{:?}", s.texts);
    s.app.session.assign(&place(1), Source::SuiteVariable, "Shared").unwrap();
    s.app.session.save_all().unwrap();
    assert!(s.file(1).contains(r#"<param0 name="who" type="1" localVarName="Total" localVarLevel="1" value="" />"#), "{}", s.file(1));
    assert!(s.file(1).contains(r#"<param1 name="Ratio" type="3" localVarName="Shared" localVarLevel="0" value="" />"#), "{}", s.file(1));
    // A variable that the plan uses does not go, and takes its new name there.
    for file in [&project, &suite] {
        assert!(s.app.session.remove_variable(file, 0).unwrap_err().contains("el plan de P"));
    }
    s.app.session.rename_declared(&project, true, 0, "Sum").unwrap();
    s.app.session.rename_declared(&suite, true, 0, "Common").unwrap();
    assert_eq!((field(&s, 0).1, field(&s, 1).1), ("Sum".to_string(), "Common".to_string()));
    // Another kind of parameter goes on with it, and it is not lost.
    let ratio = s.app.session.declared(&test, false).unwrap().len() - 1;
    s.app.session.retype_declared(&test, false, ratio, Type::Int).unwrap();
    assert_eq!(field(&s, 1), (Some(Source::SuiteVariable), "Common".to_string()));
    // One that is not there is said.
    s.app.session.set(&place(0), "Lost").unwrap();
    assert!(s.app.session.troubles().iter().flat_map(|t| &t.troubles).any(|t| t.text.contains("no tiene la variable Lost")));
    // And the cross puts the default of the parameter, as a value.
    s.app.session.assign(&place(1), Source::Int, "7").unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.session.assign(&place(0), Source::Code, "1").is_err());
    s.app.session.assign(&place(0), Source::Text, "a & b").unwrap();
    s.app.session.save_all().unwrap();
    assert!(s.file(1).contains(r#"<param0 name="who" type="1" localVarName="" value="a &amp; b" />"#) && s.file(1).contains(r#"type="0" localVarName="" value="7" />"#), "{}", s.file(1));
    s.app.session.assign(&place(0), Source::ProjectVariable, "Sum").unwrap();
    s.frame(vec![]);
    let f = s.app.session.field(&place(0)).unwrap().clone();
    s.app.back_to_default(&f, &place(0), "me");
    assert_eq!(field(&s, 0), (Some(Source::Text), "me".to_string()));
}

#[test]
fn without_variables_the_box_goes_to_add_one() {
    for (what, tab) in [("variable del proyecto", "Este proyecto no tiene variables"), ("variable de la suite", "Esta suite no tiene variables")] {
        let mut s = Screen::new("novariables");
        s.app.choose(Chosen::Item(0, vec![0, 0]));
        s.frame(vec![]);
        s.frame(vec![]);
        // In its box, and not in the plan.
        let old = |s: &Screen| s.texts.iter().any(|t| t.0 == "A & B" && t.1.left() > 1200.0);
        // Nothing is wrong: there is nothing to choose, and the value goes on.
        for leave in [true, false] {
            s.click("abc");
            s.frame(vec![]);
            s.click(what);
            s.frame(vec![]);
            s.frame(vec![]);
            assert!(s.sees("sin variables") && s.app.message.is_none() && !old(&s), "{:?}", s.texts);
            if leave {
                s.click("Dejarlo como estaba");
                s.frame(vec![]);
                assert!(old(&s) && !s.sees("sin variables"));
            }
        }
        s.click("sin variables");
        s.frame(vec![]);
        s.click("Añadir…");
        s.frame(vec![]);
        s.frame(vec![]);
        assert!(s.sees(tab) && s.sees("Añadir variable"), "{:?}", s.texts);
        assert_eq!(s.app.session.modified().len(), 0);
    }
}

/// Big and with all of its buttons where there is room, and small where there is not.
#[test]
fn the_bar_makes_and_records_and_shows_the_last_run() {
    let mut s = Screen::new("newbar");
    let tool = |s: &Screen, name: &str| s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", name.to_string())))).map(|r| r.height());
    for name in ["Nuevo", "Guardar", "Deshacer", "Ejecutar paso a paso", "Último informe", "Ajustes"] {
        assert_eq!(tool(&s, name), Some(34.0), "{name}");
    }
    // Without a test there is nowhere to record.
    s.click("Grabar");
    assert!(s.app.message.is_none() && !s.app.recording());
    s.click("Nuevo");
    s.frame(vec![]);
    assert!(s.sees("Suite nueva…") && s.sees("Proyecto nuevo…"), "{:?}", s.texts);
    s.click("Proyecto nuevo…");
    s.frame(vec![]);
    assert!(s.app.creating.is_some());
    s.key(Key::Escape, Modifiers::NONE);
    s.click("First");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(tool(&s, "Grabar").is_some());
    s.click("Ajustes");
    s.frame(vec![]);
    assert!(s.app.options.is_some());
    s.key(Key::Escape, Modifiers::NONE);
    s.size = vec2(900.0, 520.0);
    s.frame(vec![]);
    s.frame(vec![]);
    assert_eq!((tool(&s, "Guardar"), tool(&s, "Nuevo")), (Some(28.0), Some(28.0)));
}

/// The logs go to the Recycle Bin, one or many, and out of the list of TestComplete. Those of others stay.
#[test]
fn logs_are_deleted() {
    let mut s = Screen::new("erase");
    let results = s.dir.join("S/Log");
    let entry = |i: usize, f: &str| format!("<Node name=\"log idx={i:04}\"><Prp name=\"relpath\" type=\"S\" value=\"{f}\\Description.tcLog\"/></Node>");
    let names = ["a1", "a2", "a3", "a4", "a5", "a6", "a7"];
    for f in names.iter().chain(&["other"]) {
        std::fs::create_dir_all(results.join(f)).unwrap();
        let suite = if *f == "other" { "Another" } else { "S" };
        std::fs::write(results.join(f).join("junit.xml"), format!(r#"<testsuite name="{suite}" tests="1"><testcase classname="{suite}.P" name="Good" time="3"/></testsuite>"#)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    std::fs::create_dir_all(results.join("mine")).unwrap();
    std::fs::write(results.join("mine/notes.txt"), "x").unwrap();
    let list = results.join("S.pjs.tcLogs");
    std::fs::write(&list, names.iter().enumerate().map(|(i, f)| entry(i, f)).collect::<String>()).unwrap();
    s.app.running.test_setup = Some((1, 0, results.clone()));
    s.app.note_runs();
    s.frame(vec![]);
    let there = || names.iter().filter(|f| results.join(f).is_dir()).copied().collect::<Vec<_>>();
    // One, that is being seen: its tab goes too.
    s.app.open_log(&results.join("a7"));
    s.frame(vec![]);
    s.app.ask_to_remove(Node::Log(results.join("a7")));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Cancelar");
    assert!(there().len() == 7 && s.app.erasing.is_none());
    s.app.ask_to_remove(Node::Log(results.join("a7")));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Eliminar 1 registro");
    s.frame(vec![]);
    assert!(there() == names[..6] && s.app.past.iter().all(|p| p.folder != results.join("a7")), "{:?}", s.app.message);
    assert!(!matches!(s.app.chosen, Some(Chosen::Log(_))) && std::fs::read_to_string(&list).unwrap() == names[..6].iter().enumerate().map(|(i, f)| entry(i, f)).collect::<String>());
    // Those of a project: usually the last ones stay.
    s.app.change_list(&Node::LogsOf("P".into()), lists_ui::Change::Erase);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Todos menos los 5 últimos") && s.sees("Eliminar 1 registro") && !s.sees("Todos, 6"), "{:?}", s.texts);
    s.click("Todos menos los 5 últimos");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Todos, 6") && !s.sees("Todos menos los 10 últimos"), "{:?}", s.texts);
    s.click("Todos menos el último");
    s.frame(vec![]);
    s.click("Eliminar 5 registros");
    s.frame(vec![]);
    assert_eq!(there(), ["a6"]);
    assert_eq!(std::fs::read_to_string(&list).unwrap(), entry(0, "a6"));
    // What is not a log, or is of another suite, is not touched.
    assert_eq!(openguitest_studio::log::delete(&[results.join("mine"), results.clone()]), Ok(0));
    assert!(results.join("mine/notes.txt").is_file() && results.join("other").is_dir());
    assert_eq!(s.app.session.modified().len(), 0);
}

/// The formats that a log can be taken to, and what they are called. The one of TestComplete, only when the run left it.
#[test]
fn a_log_is_exported() {
    use openguitest_studio::export;
    let mut s = Screen::new("export");
    let results = s.dir.join("S/Log");
    for f in ["a1", "a2"] {
        std::fs::create_dir_all(results.join(f)).unwrap();
        std::fs::write(results.join(f).join("junit.xml"), r#"<testsuite name="S" tests="1" timestamp="2026-12-24T10:05:06"><testcase classname="S.P" name="Good" time="3" timestamp="2026-12-24T10:05:06"><system-out>    0.50  Message: said here</system-out></testcase></testsuite>"#).unwrap();
    }
    s.app.running.test_setup = Some((1, 0, results.clone()));
    s.app.note_runs();
    s.frame(vec![]);
    let past = s.app.past.iter().find(|p| p.folder == results.join("a1")).unwrap().clone();
    assert_eq!(export::name(&past, "html"), "P 2026-12-24 10.05.06.html");
    assert!(export::can(&past.folder, "html") && !export::can(&past.folder, "tclogx"));
    std::fs::write(results.join("a1/Description.tcLog"), "x").unwrap();
    assert!(export::can(&past.folder, "tclogx"));
    std::fs::remove_file(results.join("a1/Description.tcLog")).unwrap();
    // Where there is no runner, that is said.
    s.app.session.settings.runner = Some(s.dir.join("nowhere"));
    let wait = |s: &mut Screen| for _ in patience() {
        s.frame(vec![]);
        if s.app.exporting.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let file = s.dir.join("out.html");
    s.app.export(past.clone(), file.clone());
    wait(&mut s);
    assert!(s.app.message.as_ref().is_some_and(|m| !m.0 && m.1.contains("nowhere")), "{:?}", s.app.message);
    // It is given the messages, the folder and the file.
    let runner = s.dir.join("runner");
    openguitest_studio::opened::play(&runner, |mut t| {
        let mut messages = String::new();
        t.input.read_to_string(&mut messages).unwrap();
        if t.args[0] != "export" || t.args[3] != "--messages" || !t.args[1].ends_with("a1") {
            writeln!(t.errors, "{:?}", t.args).unwrap();
            return 2;
        }
        std::fs::write(&t.args[2], messages).unwrap();
        0
    });
    s.app.session.settings.runner = Some(runner);
    for kind in ["html", "xml"] {
        let file = file.with_extension(kind);
        s.app.export(past.clone(), file.clone());
        wait(&mut s);
        assert!(s.app.message.as_ref().is_some_and(|m| m.0), "{kind}: {:?}", s.app.message);
        let given: Json = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(given["title"] == "S" && given["tests"][0]["name"] == "Good" && given["tests"][0]["entries"][0]["text"] == "said here", "{given}");
    }
}

/// The map of names and the programs go out of a project, after saying who uses them, and come back.
#[test]
fn the_map_and_the_programs_go_out_of_a_project() {
    let mut s = Screen::new("whole");
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    s.app.session.add_program_to(0, std::path::Path::new(r"C:\Bin\My.exe")).unwrap();
    s.key(Key::S, Modifiers::CTRL);
    s.frame(vec![]);
    let apps = |s: &Screen| s.app.projects()[0].extras.iter().position(|x| x.kind == suite::ExtraKind::Apps);
    let list = s.dir.join("P/TestedApps/TestedApps.tcTAs");
    let map = s.app.projects()[0].maps[0].clone();
    // A script that names both.
    let script = s.app.projects()[0].scripts[0].path.clone();
    let before = std::fs::read_to_string(&script).unwrap();
    std::fs::write(&script, format!("{before}\nprocedure Both; begin TestedApps.My.Run; Aliases.My.Click; end;\n")).unwrap();
    s.app.session.look_again();
    let name = s.app.projects()[0].scripts[0].name.clone();

    // Those that are being seen: they stop being so.
    let e = apps(&s).unwrap();
    s.app.choose(Chosen::Extra(0, e));
    s.app.change_list(&Node::Extra(0, e), lists_ui::Change::AskRemove);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Quitar TestedApps"), "{:?}", s.texts);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.sees("Se usa en este sitio:") && s.sees(&name), "{:?}", s.texts);
    s.click("Cancelar");
    assert!(apps(&s).is_some());
    s.app.ask_to_remove(Node::Extra(0, e));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    s.click("Quitar de todas formas");
    s.frame(vec![]);
    assert!(apps(&s).is_none() && list.is_file() && s.app.chosen == Some(Chosen::Project(0)), "{:?} {:?}", s.app.message, s.app.chosen);
    s.app.ask_to_remove(Node::Map(0));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.sees("Se usa en este sitio:") && s.sees(&name), "{:?}", s.texts);
    s.click("Quitar de todas formas");
    s.frame(vec![]);
    assert!(s.app.projects()[0].maps.is_empty() && map.is_file());
    s.key(Key::S, Modifiers::CTRL);
    let saved = std::fs::read_to_string(s.dir.join("P/P.mds")).unwrap();
    assert!(!saved.contains("tcNM") && !saved.contains("tcTAs"), "{saved}");
    // Both come back, each one with its step.
    s.key(Key::Z, Modifiers::CTRL);
    assert!(s.app.projects()[0].maps == [map] && apps(&s).is_none());
    s.key(Key::Z, Modifiers::CTRL);
    assert!(apps(&s).is_some());
    s.key(Key::Y, Modifiers::CTRL);
    // Another program does not find the old list in its way.
    let other = s.app.session.add_program_to(0, std::path::Path::new(r"C:\Bin\Other.exe")).unwrap();
    assert_eq!(other, s.dir.join("P/TestedApps_2/TestedApps.tcTAs"));
    assert_eq!(s.app.projects()[0].extras[apps(&s).unwrap()].entries.len(), 1);
}

/// The file of a map goes to the Recycle Bin when nobody else has it, and another one can be made in its place or somewhere else.
#[test]
fn the_file_of_a_map_goes_too() {
    let mut s = Screen::new("mapfile");
    let map = s.dir.join("P/Map.tcNM");
    let before = std::fs::read_to_string(&map).unwrap();
    // Another project, that is not in the suite, has the same map.
    let other = s.dir.join("Q/Q.mds");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, "<Root><children><child name=\"Map\" key=\"{9}\" path=\"..\\P\\Map.tcNM\" /></children></Root>").unwrap();
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    let ask = |s: &mut Screen| {
        s.app.ask_to_remove(Node::Map(0));
        s.frame(vec![]);
        s.frame(vec![]);
    };
    ask(&mut s);
    s.click("Eliminar también el archivo");
    s.frame(vec![]);
    assert!(s.sees("Q") && s.sees("cercano, en Q") && s.sees("Lo tiene en su lista") && s.app.projects()[0].maps.len() == 1, "{:?}", s.texts);
    s.frame(vec![]);
    s.click("Cancelar");
    // The tests of the project name what it has.
    let sure = |s: &mut Screen, text: &str| {
        s.frame(vec![]);
        s.frame(vec![]);
        assert!(s.sees("Se usa en este sitio:") && s.sees("este proyecto"), "{:?}", s.texts);
        s.click(text);
        s.frame(vec![]);
    };
    // Without it, the file goes when saving.
    std::fs::remove_file(&other).unwrap();
    ask(&mut s);
    s.click("Eliminar también el archivo");
    sure(&mut s, "Eliminar de todas formas");
    assert!(s.app.projects()[0].maps.is_empty() && map.is_file(), "{:?}", s.app.message);
    s.app.save_all(None);
    assert!(!map.exists() && !std::fs::read_to_string(s.dir.join("P/P.mds")).unwrap().contains("tcNM"), "{:?}", s.app.message);
    // Undone after saving, it is as it was.
    s.app.travel(true);
    s.app.save_all(None);
    assert!(std::fs::read_to_string(&map).unwrap() == before && s.app.projects()[0].maps.len() == 1);
    // Before saving, its name and its place are free.
    ask(&mut s);
    s.click("Eliminar también el archivo");
    sure(&mut s, "Eliminar de todas formas");
    s.app.session.create_map(0, "Map", &s.dir.join("P")).unwrap();
    s.app.save_all(None);
    assert!(std::fs::read_to_string(&map).unwrap() != before && s.app.projects()[0].maps == [map.clone()]);
    // One that stays does not let another one be made there, but it does in another folder.
    ask(&mut s);
    s.click("Quitar");
    sure(&mut s, "Quitar de todas formas");
    s.app.save_all(None);
    assert!(s.app.session.create_map(0, "Map", &s.dir.join("P")).is_err() && map.is_file());
    assert!(s.app.session.folders_of_maps(0, &[]).iter().map(|f| file_id(f)).eq([s.dir.join("P"), s.dir.join("S")].iter().map(|f| file_id(f))));
    let Ok(mut asking) = s.app.lists_asking(&Node::Project(0), create_ui::New::Map, "Map".into()) else { panic!() };
    if let lists_ui::Asking::Map { folder, .. } = &mut asking {
        *folder = 1;
    }
    s.app.create_asked(&asking).unwrap();
    s.app.save_all(None);
    assert!(s.dir.join("S/Map.tcNM").is_file() && std::fs::read_to_string(s.dir.join("P/P.mds")).unwrap().contains(r"..\S\Map.tcNM"));
}

/// The step comes with the text of the PDF, that goes to the project, and what is not compared is chosen there.
#[test]
fn the_text_of_a_pdf_is_compared() {
    let mut s = Screen::new("pdf");
    let pdf = |total: &str| {
        let content = format!("BT /F 10 Tf 50 700 Td (Order 7) Tj 0 -20 Td (Total) Tj 200 0 Td ({total}) Tj ET");
        format!("%PDF-1.4\n1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj\n2 0 obj <</Type /Pages /Kids [3 0 R] /Resources <</Font <</F 5 0 R>>>>>> endobj\n3 0 obj <</Type /Page /Contents 4 0 R>> endobj\n4 0 obj <</Length {}>> stream\n{content}\nendstream endobj\n5 0 obj <</Type /Font /Subtype /TrueType /FirstChar 32 /Widths [{}]>> endobj\n", content.len(), "600 ".repeat(200))
    };
    let file = s.dir.join("Order 7.pdf");
    std::fs::write(&file, pdf("12")).unwrap();
    s.click("First");
    let test = s.app.test.clone().unwrap().0;
    s.app.add_pdf_step(&test, &file).unwrap();
    s.frame(vec![]);
    let path = s.app.step.clone().unwrap();
    let step = s.app.session.test(&test).unwrap().step(&path).unwrap().clone();
    assert!(step.kind == Kind::CheckPdf("Order_7".into()) && step.field("FileName").unwrap().value == file.display().to_string(), "{:?}", step.kind);
    assert!(s.app.problem(&test, &path).is_none() && s.app.pdf_names() == ["Order_7"]);
    // Its text can be seen, and a part of it left out.
    let e = s.app.projects()[0].extras.iter().position(|x| x.kind == suite::ExtraKind::Files).unwrap();
    let kept = s.app.projects()[0].extras[e].entries[0].file.clone().unwrap();
    s.app.choose(Chosen::Extra(0, e));
    s.frame(vec![]);
    s.click("Texto de un PDF: 3 trozos, 0 sin comparar");
    for _ in 0..40 {
        s.frame(vec![]);
    }
    s.click("12");
    s.frame(vec![]);
    assert!(s.sees("Texto de un PDF: 3 trozos, 1 sin comparar"), "{:?} {:?}", s.app.message, s.texts);
    assert_eq!(s.app.session.pdf_text(&kept).unwrap().entries.iter().map(|e| e.ignored).collect::<Vec<_>>(), [false, false, true]);
    s.key(Key::Z, Modifiers::CTRL);
    assert!(s.sees("Texto de un PDF: 3 trozos, 0 sin comparar"));
    s.key(Key::Y, Modifiers::CTRL);
    s.app.save_all(None);
    assert!(std::fs::read_to_string(&kept).unwrap().contains("\"text\":\"12\",\"x\":250,\"y\":112,\"ignored\":true"));
    // A picture has nothing to compare.
    std::fs::write(&file, pdf("").replace("Tj", "Xx")).unwrap();
    assert!(s.app.session.add_pdf(0, &file).unwrap_err().contains("puede ser una imagen"));
}

/// What is in `Stores` is seen one by one in the tree, and each one leads to its own.
#[test]
fn the_files_are_in_the_tree() {
    let mut s = Screen::new("stored");
    for n in ["one.txt", "two.txt"] {
        std::fs::write(s.dir.join(n), n).unwrap();
        s.app.session.add_file(0, &s.dir.join(n)).unwrap();
    }
    std::fs::write(s.dir.join("doc.xml"), "<a/>").unwrap();
    s.app.session.add_xml(0, &s.dir.join("doc.xml")).unwrap();
    let at = |s: &Screen, kind: suite::ExtraKind| s.app.projects()[0].extras.iter().position(|x| x.kind == kind).unwrap();
    let (files, xml) = (at(&s, suite::ExtraKind::Files), at(&s, suite::ExtraKind::Xml));
    // Getting there from somewhere else opens `Stores`.
    s.app.open_nodes.remove(&Node::Stores(0));
    s.app.choose(Chosen::Extra(0, files));
    s.frame(vec![]);
    s.frame(vec![]);
    let left = |s: &Screen, t: &str| s.texts.iter().filter(|(x, r)| x.trim_end_matches([' ', '●']) == t && r.left() < 300.0).count();
    assert!(s.texts.iter().any(|(t, r)| t.starts_with("Files") && r.left() < 300.0) && left(&s, "two") == 0, "{:?}", s.texts);
    s.app.open_nodes.extend([Node::Extra(0, files), Node::Extra(0, xml)]);
    s.frame(vec![]);
    s.frame(vec![]);
    assert_eq!((left(&s, "one"), left(&s, "two"), left(&s, "doc")), (1, 1, 1));
    let row = s.texts.iter().find(|(x, r)| x.trim() == "two" && r.left() < 300.0).unwrap().1;
    s.click_at(row.center());
    s.frame(vec![]);
    assert!(s.app.chosen == Some(Chosen::Extra(0, files)) && s.app.stored_at == Some((0, files, 1)) && s.app.is_chosen(&Node::Stored(0, files, 1)) && !s.app.is_chosen(&Node::Extra(0, files)));
    let row = s.texts.iter().find(|(x, r)| x.trim_end_matches([' ', '●']) == "doc" && r.left() < 300.0).unwrap().1;
    s.click_at(row.center());
    assert!(s.app.chosen == Some(Chosen::Extra(0, xml)) && s.app.stored_at == Some((0, xml, 0)));
}

#[test]
fn what_a_document_has_is_seen_and_changed() {
    let mut s = Screen::new("document");
    std::fs::write(s.dir.join("doc.xml"), "<?xml version=\"1.0\"?>\n<catalog>\n  <item code=\"P1\"><name>Pencil</name></item>\n</catalog>").unwrap();
    std::fs::write(s.dir.join("people.csv"), "Name,Age\nAna,31\nLeo,8\n").unwrap();
    std::fs::write(s.dir.join("note.txt"), "two\nlines").unwrap();
    s.app.session.add_xml(0, &s.dir.join("doc.xml")).unwrap();
    for n in ["people.csv", "note.txt"] {
        s.app.session.add_file(0, &s.dir.join(n)).unwrap();
    }
    let at = |s: &Screen, kind: suite::ExtraKind| s.app.projects()[0].extras.iter().position(|x| x.kind == kind).unwrap();
    let (files, xml) = (at(&s, suite::ExtraKind::Files), at(&s, suite::ExtraKind::Xml));
    let see = |s: &mut Screen, e: usize, i: usize| {
        s.app.choose(Chosen::Extra(0, e));
        s.app.see_stored(0, e, i);
        s.frame(vec![]);
        s.frame(vec![]);
    };
    see(&mut s, xml, 0);
    assert!(s.sees("catalog") && s.sees("code = P1") && s.sees("name   Pencil") && s.sees("En cualquier orden"), "{:?}", s.texts);
    let file = openguitest_studio::xmls::document(s.app.projects()[0].extras[xml].entries[0].file.as_ref().unwrap());
    let now = |s: &Screen| s.app.session.script_text(&file).unwrap();
    // A value, a new node that is chosen at once, and out with it.
    s.click("name   Pencil");
    s.write("Pencil", "Pen & ink");
    s.key(Key::Tab, Modifiers::NONE);
    s.frame(vec![]);
    assert!(now(&s).contains("<name>Pen &amp; ink</name>") && s.app.session.is_modified(&file), "{:?}", s.app.message);
    s.click("Añadir después");
    s.frame(vec![]);
    s.click("Elemento");
    s.frame(vec![]);
    assert!(now(&s).contains("</name><element></element></item>"), "{}", now(&s));
    s.write("element", "price");
    s.key(Key::Tab, Modifiers::NONE);
    s.frame(vec![]);
    assert!(now(&s).contains("<price></price>") && s.sees("price"));
    s.click("Eliminar");
    assert!(!now(&s).contains("price"));
    s.app.session.undo();
    assert!(now(&s).contains("price"));
    s.frame(vec![]);
    s.click("Texto");
    s.frame(vec![]);
    assert!(s.sees("<price></price>") && s.app.session.save(&file, false).is_ok());

    see(&mut s, files, 0);
    assert!(s.sees("Ana") && s.sees("31") && s.sees("Age") && s.sees("Tabla"), "{:?}", s.texts);
    see(&mut s, files, 1);
    assert!(s.sees("two\nlines") && !s.sees("Ana"));
    s.click("Todos");
    s.frame(vec![]);
    assert!(s.sees("Añadir un archivo…") && !s.sees("two\nlines"), "{:?}", s.texts);
}

/// An entry that runs several times, or that stops the others, says it: the runner does it.
#[test]
fn what_an_entry_does_is_seen_and_changed() {
    let mut s = Screen::new("times");
    let (plan, suite) = (s.dir.join("P/P.mds"), s.dir.join("S/S.pjs"));
    let text = std::fs::read_to_string(&plan).unwrap();
    std::fs::write(&plan, text.replace("<testItem ", "<testItem count=\"1\" stopOnError=\"3\" description=\"\" ")).unwrap();
    s.app.open_suite(&suite);
    s.app.choose(Chosen::Project(0));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(!s.texts.iter().any(|t| t.0.contains('×') || t.0.contains("Stop project")), "{:?}", s.texts);
    let (times, failing, note) = (Place::ItemTimes(0, vec![0, 0]), Place::ItemFailing(0, vec![0, 0]), Place::ItemNote(0, vec![0, 0]));
    assert!(["0", "x", "-1", ""].iter().all(|v| s.app.session.set(&times, v).is_err()) && s.app.session.set(&failing, "4").unwrap_err().contains("Lo que diga el proyecto"));
    for (place, value) in [(&times, "5"), (&failing, "1"), (&note, "Slow & sure")] {
        s.app.session.set(place, value).unwrap();
    }
    s.app.choose(Chosen::Item(0, vec![0, 0]));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Veces que se ejecuta") && s.sees("Si falla") && s.texts.iter().any(|t| t.0.contains("×5") && t.0.contains("Stop project")), "{:?}", s.texts);
    s.app.save_all(None);
    let now = std::fs::read_to_string(&plan).unwrap();
    assert!(now.contains("count=\"5\" stopOnError=\"1\" description=\"Slow &amp; sure\"") && now.matches("count=\"1\"").count() + 1 == text.matches("<testItem ").count(), "{now}");
}

/// One that TestComplete keeps in the computer was seen as any other.
#[test]
fn a_persistent_variable_is_told_apart() {
    let mut s = Screen::new("persistent");
    let (project, test) = (s.dir.join("P/P.mds"), s.dir.join(FILES[3].0));
    s.app.session.add_variable(&project, "Kept", Type::Text).unwrap();
    s.app.choose(Chosen::Project(0));
    s.app.side = declared_ui::Side::Variables;
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Persistente"), "{:?}", s.texts);
    let i = s.app.session.declared(&project, true).unwrap().len() - 1;
    let place = Place::Kept(project.clone(), i);
    assert_eq!(s.app.session.field(&place).unwrap().value, "False");
    s.app.session.set(&place, "True").unwrap();
    s.app.session.save(&project, false).unwrap();
    assert!(std::fs::read_to_string(&project).unwrap().contains("Name=\"Kept\" Type=\"String\" Local=\"True\""));
    // In a test it means nothing.
    s.app.session.open_test(&test).unwrap();
    s.app.session.add_variable(&test, "Own", Type::Text).unwrap();
    let k = s.app.projects()[0].keywords.iter().position(|k| file_id(&k.path) == file_id(&test)).unwrap();
    s.app.choose(Chosen::Keyword(0, k));
    s.app.side = declared_ui::Side::Variables;
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Valor inicial") && !s.sees("Persistente"), "{:?}", s.texts);
}

#[test]
fn a_routine_goes_to_the_plan_and_to_where_it_is_declared() {
    let mut s = Screen::new("routine-menu");
    let tools = s.dir.join("P/Script/Tools.sd");
    let other = s.app.session.create_script(0, "Second", &s.dir.join("P/Script"), None).unwrap();
    s.app.session.open_script(&tools).unwrap();
    s.app.session.set_script(&tools, "procedure Alone;\nbegin\nend;\n\nprocedure Needs(What);\nbegin\n  Alone;\nend;\n").unwrap();
    s.app.session.set_script(&other, "uses Tools;\nprocedure Mine;\nbegin\n  Tools.Needs(1); Alone; nothing;\nend;\n").unwrap();
    let units = s.app.session.units(0);
    let text = s.app.session.script(&other).unwrap();
    let of = |name: &str| script_ui::declaration(&text, text.find(name).unwrap() + 2, "Second", &units);
    let said = |u: &str, r: &str| Some((u.to_string(), r.to_string()));
    assert_eq!((of("Needs"), of("Alone"), of("Mine"), of("nothing"), of("(1")), (said("Tools", "Needs"), said("Tools", "Alone"), said("Second", "Mine"), None, None));
    let before = s.app.projects()[0].items.len();
    s.app.session.plan_routine(0, "tools", "Alone").unwrap();
    let project = s.app.projects()[0].clone();
    assert!(matches!(project.target(&project.items[before]), Some(suite::Target::Routine(u, "Alone")) if u.name == "Tools"));
    assert!(s.app.session.plan_routine(0, "Lost", "x").is_err());
    // The menu says it with its name, and why one does not run by itself.
    let i = project.scripts.iter().position(|x| x.name == "Tools").unwrap();
    s.app.choose(Chosen::Part(0, ListKind::Scripts, i));
    s.frame(vec![]);
    s.frame(vec![]);
    let at = s.texts.iter().find(|t| t.0.contains("procedure Alone")).unwrap().1.left_top() + vec2(20.0, 8.0);
    s.frame(vec![Event::PointerMoved(at), Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE }]);
    s.frame(vec![Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE }]);
    s.frame(vec![]);
    assert!(s.sees("Ir a donde se declara") && s.sees("Ejecutar Alone"), "{:?}", s.texts);
    // On another routine, the menu is of that one, though the cursor was not there.
    s.key(Key::Escape, Modifiers::NONE);
    s.frame(vec![]);
    let text = s.texts.iter().find(|t| t.0.contains("procedure Alone")).unwrap().1;
    let at = text.left_top() + vec2(20.0, text.height() * 6.5 / 8.0);
    s.frame(vec![Event::PointerMoved(at), Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE }]);
    s.frame(vec![Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE }]);
    s.frame(vec![]);
    assert!(s.sees("Ejecutar Needs") && !s.sees("Ejecutar Alone"), "{:?}", s.texts);
}

/// The name of an object of the map, how it is recognised, and taking it out: what uses it follows it, and what cannot be followed is said.
#[test]
fn an_object_of_the_map_is_changed() {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for f in std::fs::read_dir(from).unwrap().flatten().filter(|f| !["Log", "App"].iter().any(|n| f.file_name() == *n)) {
            if f.path().is_dir() { copy(&f.path(), &to.join(f.file_name())) } else { drop(std::fs::copy(f.path(), to.join(f.file_name())).unwrap()) }
        }
    }
    let mut s = Screen::new("object");
    let shop = s.dir.join("Shop");
    copy(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/CoffeeShop")), &shop);
    s.app.open_suite(&shop.join("CoffeeShop.pjs"));
    let p = s.app.projects().iter().position(|p| p.name == "Till").unwrap();
    let (map, prices) = (shop.join("Till/NameMapping.tcNM"), shop.join("Till/Script/Prices.js"));
    let before = s.app.session.now_for_tests(&map).unwrap();
    let has = |s: &Screen, alias: &str| s.app.session.catalog(&s.app.projects()[p]).map.objects.iter().find(|o| o.alias == alias).map(|o| o.criteria.clone());
    let alias = "Aliases.CoffeeShop.MainForm";

    // Wrong names, and one that is beside it.
    assert!(["", "1a", "a b", "é"].iter().all(|n| s.app.session.rename_object(p, &format!("{alias}.customer"), n).is_err()));
    assert!(s.app.session.rename_object(p, &format!("{alias}.customer"), "Drink").unwrap_err().contains("Drink") && s.app.session.modified().is_empty());

    // The tests that name it change. The script has it in a variable, and it is said where.
    let (files, look) = s.app.session.rename_object(p, &format!("{alias}.drink"), "beverage").unwrap();
    assert!(files > 1 && look.iter().any(|l| l.starts_with("Prices:")), "{files} {look:?}");
    assert!(has(&s, &format!("{alias}.drink")).is_none() && has(&s, &format!("{alias}.beverage")).is_some());
    let ana = shop.join("Till/KeywordTests/OrderForAna.tcKDTest");
    let text = s.app.session.now_for_tests(&ana).unwrap();
    assert!(text.contains("MainForm.beverage") && !text.contains("MainForm.drink"));
    assert!(s.app.session.troubles().iter().flat_map(|x| &x.troubles).all(|t| !t.text.contains("drink")));
    s.app.session.undo();
    assert!(s.app.session.modified().is_empty());

    // One that contains others: what is inside of it goes on being named, also in the scripts.
    s.app.session.rename_object(p, alias, "Main").unwrap();
    assert!(s.app.session.script(&prices).unwrap().contains("const shop = Aliases.CoffeeShop.Main;") && has(&s, "Aliases.CoffeeShop.Main.customer").is_some());
    s.app.session.undo();

    // How it is recognised: one changes, one comes and, without them, it is as it was.
    let (customer, pair) = (format!("{alias}.customer"), |a: &str, b: &str| (a.to_string(), b.to_string()));
    let was = has(&s, &customer).unwrap();
    assert!(s.app.session.set_object(p, &customer, &[]).is_err() && s.app.session.set_object(p, &customer, &[pair("A", "1"), pair("A", "2")]).is_err() && s.app.session.set_object(p, &customer, &[pair("", "1")]).is_err());
    let now = [pair("WinFormsControlName", "cust*"), pair("WndCaption", "a <b> & \"c\"")];
    s.app.session.set_object(p, &customer, &now).unwrap();
    assert_eq!(has(&s, &customer).unwrap(), now);
    s.app.session.set_object(p, &customer, &now[1..]).unwrap();
    assert_eq!(has(&s, &customer).unwrap(), now[1..]);
    s.app.session.set_object(p, &customer, &now[..1]).unwrap();
    s.app.session.set_object(p, &customer, &was).unwrap();
    assert_eq!(s.app.session.now_for_tests(&map).unwrap(), before);
    (0..4).for_each(|_| drop(s.app.session.undo()));

    // Only one that nobody names goes.
    assert!(s.app.session.remove_object(p, &customer).unwrap_err().contains("OrderForAna"));
    s.app.session.set_object(p, &customer, &was).unwrap();
    let free = s.app.session.unused(&s.app.session.catalog(&s.app.projects()[p]).map).into_iter().find(|a| a.split('.').count() > 3);
    if let Some(free) = free {
        let all = s.app.session.catalog(&s.app.projects()[p]).map.objects.len();
        s.app.session.remove_object(p, &free).unwrap();
        assert!(s.app.session.catalog(&s.app.projects()[p]).map.objects.len() < all);
        s.app.session.undo();
    }

    // A name that only is in a text, or in the way of C#Script, is a use too.
    let steps = shop.join("Till/Script/Steps.js");
    s.app.session.open_script(&steps).unwrap();
    for code in ["if (Aliases.CoffeeShop.WaitAliasChild(\"About\", 0).Exists) {}", "Aliases[\"CoffeeShop\"][\"About\"][\"Close\"]();"] {
        s.app.session.set_script(&steps, code).unwrap();
        for l in ["Till/KeywordTests", "WholeDay/KeywordTests"] {
            for f in std::fs::read_dir(shop.join(l)).unwrap().flatten().filter(|f| std::fs::read_to_string(f.path()).is_ok_and(|t| t.contains("About"))) {
                std::fs::remove_file(f.path()).unwrap();
            }
        }
        assert!(s.app.session.remove_object(p, "Aliases.CoffeeShop.About").unwrap_err().contains("Steps"), "{code}");
        s.app.session.rename_object(p, "Aliases.CoffeeShop.About", "AboutBox").unwrap();
        assert_eq!(s.app.session.script(&steps).unwrap(), code.replace("About", "AboutBox"));
        s.app.session.undo();
    }
    assert!(s.app.session.remove_object(p, "Aliases.CoffeeShop").unwrap_err().contains("es el programa que se prueba"));

    // What is being changed is not lost when saving, nor goes to another object.
    s.app.choose(Chosen::Map(p));
    s.frame(vec![]);
    let places = |s: &Screen, a: &str| s.app.objects_for_tests().iter().position(|x| x == a).unwrap_or_else(|| panic!("{a}: {:?}", s.app.objects_for_tests()));
    let (one, two) = (places(&s, &customer), places(&s, &format!("{alias}.notes")));
    s.app.choose_object_for_tests(one);
    s.frame(vec![]);
    s.frame(vec![]);
    s.app.edit_object_for_tests("client", "cust*");
    s.frame(vec![]);
    assert!(s.app.commit_all());
    assert!(has(&s, &format!("{alias}.client")).is_some_and(|c| c[0].1 == "cust*") && has(&s, &customer).is_none());
    s.app.choose_object_for_tests(two);
    s.frame(vec![]);
    s.app.edit_object_for_tests("total", "x");
    assert!(!s.app.commit_all() && has(&s, &format!("{alias}.notes")).is_some());
    s.app.forget_object_for_tests();
    s.app.travel(true);

    // In the window.
    s.app.choose(Chosen::Map(p));
    s.frame(vec![]);
    let i = s.app.objects_for_tests().iter().position(|a| *a == customer).unwrap();
    s.app.choose_object_for_tests(i);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Añadir una propiedad") && s.sees("WinFormsControlName") && s.sees("Quitar del mapa"), "{:?}", s.texts);
    s.click("Quitar del mapa");
    s.frame(vec![]);
    assert!(s.app.message.as_ref().is_some_and(|m| !m.0 && m.1.contains("OrderForAna")), "{:?}", s.app.message);
}

/// The keys of TestComplete: the project, and the whole suite.
#[test]
fn the_project_and_the_suite_run_with_their_keys() {
    let mut s = Screen::new("run-keys");
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Vec<String>>::new()));
    let keep = asked.clone();
    fake_runner(&mut s, move |r| {
        keep.lock().unwrap().push(r.rest.to_vec());
        r.junit(r#"<testsuite name="S" tests="1"><testcase classname="S.P" name="Good" time="1"/></testsuite>"#);
        0
    });
    s.click("First");
    s.frame(vec![]);
    // The second time, from the log of the first one; the third, from a script; and then the suite.
    for (n, keys) in [Modifiers::CTRL, Modifiers::CTRL, Modifiers::CTRL, Modifiers::CTRL | Modifiers::ALT].into_iter().enumerate() {
        if n == 2 {
            s.app.choose(Chosen::Part(0, ListKind::Scripts, 0));
            s.frame(vec![]);
        }
        s.key(Key::F5, keys);
        for _ in patience() {
            s.frame(vec![]);
            if asked.lock().unwrap().len() > n && !s.app.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // Another one in the same second would have its folder.
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }
    // That is the menu of Windows.
    s.app.go_to("First", None);
    s.key(Key::F10, Modifiers::SHIFT);
    assert!(!s.app.busy());
    let all = asked.lock().unwrap().clone();
    let with = |a: &[String], o: &str| a.iter().any(|x| x == o);
    assert!(all.len() == 4 && all[..3].iter().all(|a| with(a, "--project") && !with(a, "--exact")) && !with(&all[3], "--project"), "{all:?}");
}

/// What a suite says of a project, and its longest time, in its table.
#[test]
fn the_table_of_the_suite_says_what_is_not_usual() {
    let mut s = Screen::new("suite-table");
    let suite = s.dir.join("S/S.pjs");
    let text = std::fs::read_to_string(&suite).unwrap();
    std::fs::write(&suite, text.replace("<testItem ", if text.contains("description=") { "<testItem " } else if text.contains("timeout=") { "<testItem description=\"\" " } else { "<testItem timeout=\"0\" description=\"\" " })).unwrap();
    s.app.open_suite(&suite);
    s.app.choose(Chosen::Suite);
    s.frame(vec![]);
    assert!(!s.texts.iter().any(|t| t.0.contains("como mucho")));
    s.app.session.set(&Place::ProjectLimit(0), "30").unwrap();
    s.app.session.set(&Place::ProjectNote(0), "By night").unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.texts.iter().any(|t| t.0.contains("30 min como mucho")), "{:?}", s.texts);
    s.app.choose(Chosen::Project(0));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Descripción") && s.sees("By night"), "{:?}", s.texts);
    s.app.save_all(None);
    assert!(std::fs::read_to_string(&suite).unwrap().contains("timeout=\"30\"") && std::fs::read_to_string(&suite).unwrap().contains("description=\"By night\""));
}

#[test]
fn steps_are_put_inside_of_a_new_one() {
    let mut s = Screen::new("wrap");
    let test = s.dir.join(FILES[3].0);
    s.app.session.open_test(&test).unwrap();
    let before = s.app.session.test(&test).unwrap().steps.len();
    let whole = s.app.session.text_for_tests(&test).unwrap();
    for (id, kind) in [("if", Kind::If), ("while", Kind::While), ("try", Kind::Try)] {
        let text = openguitest_studio::steps::create(id, &Default::default()).unwrap();
        let at = s.app.session.wrap_steps(&test, &Steps { parent: vec![], range: 0..1 }, &text).unwrap();
        let now = s.app.session.test(&test).unwrap();
        assert!(at == [0] && now.steps.len() == before && now.steps[0].kind == kind && now.steps[0].children.len() == 1, "{id}");
        s.app.session.undo();
        assert_eq!(s.app.session.text_for_tests(&test).unwrap(), whole);
    }
    // All those of the menu can have others inside, and one that cannot says it.
    for id in steps_ui::WRAPPERS {
        let near = openguitest_studio::steps::Near { object: Some("Aliases.App".into()), variable: Some("x".into()), rows: Some("x".into()), ..Default::default() };
        let text = openguitest_studio::steps::create(id, &near).unwrap();
        s.app.session.wrap_steps(&test, &Steps { parent: vec![], range: 0..1 }, &text).unwrap_or_else(|e| panic!("{id}: {e}"));
        let first = &s.app.session.test(&test).unwrap().steps[0];
        assert!(steps_ui::contains(&first.kind) && first.children.len() == 1, "{id}");
        s.app.session.undo();
    }
}

#[test]
fn the_tree_is_folded_and_says_where_its_files_are() {
    let mut s = Screen::new("foldall");
    s.app.change_list(&Node::Suite, lists_ui::Change::Fold);
    s.frame(vec![]);
    let few = s.texts.len();
    s.app.change_list(&Node::Suite, lists_ui::Change::Unfold);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.texts.len() > few && s.sees("Tools") && s.sees("KeywordTests"), "{:?}", s.texts);
    s.app.change_list(&Node::Project(0), lists_ui::Change::Fold);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(!s.sees("KeywordTests") && s.sees("P"), "{:?}", s.texts);
    let (test, suite) = (s.dir.join(FILES[3].0), s.dir.join("S/S.pjs"));
    let is = |s: &Screen, n: &Node, f: &Path| s.app.where_is(n).is_some_and(|x| file_id(&x) == file_id(f));
    assert!(is(&s, &Node::Suite, &suite) && is(&s, &Node::Project(0), &s.dir.join("P/P.mds")) && is(&s, &Node::Part(0, ListKind::Scripts, 0), &s.dir.join("P/Script/Tools.sd")));
    assert!((0..s.app.projects()[0].keywords.len()).any(|i| is(&s, &Node::Keyword(0, i), &test)) && s.app.where_is(&Node::Logs).is_none());
}

/// Those of an entry, of a group and of a project in its suite. They are numbers.
#[test]
fn the_longest_times_are_changed() {
    let mut s = Screen::new("limits");
    let (plan, suite) = (s.dir.join("P/P.mds"), s.dir.join("S/S.pjs"));
    let with = |t: String| t.replace("<testItem ", "<testItem timeout=\"0\" ");
    for f in [&plan, &suite] {
        let text = std::fs::read_to_string(f).unwrap();
        if !text.contains("timeout=") {
            std::fs::write(f, with(text)).unwrap();
        }
    }
    s.app.open_suite(&suite);
    s.app.choose(Chosen::Item(0, vec![0]));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Tiempo máximo (minutos)") && s.sees("desde su primer test"), "{:?}", s.texts);
    for (place, n) in [(Place::ItemLimit(0, vec![0]), "5"), (Place::ItemLimit(0, vec![0, 0]), "3"), (Place::ProjectLimit(0), "20")] {
        assert!(s.app.session.set(&place, "soon").is_err() && s.app.session.set(&place, "-1").is_err());
        s.app.session.set(&place, n).unwrap();
        assert_eq!(s.app.session.field(&place).unwrap().value, n);
    }
    s.app.save_all(None);
    let read = |f: &PathBuf| std::fs::read_to_string(f).unwrap();
    assert!(read(&plan).contains("timeout=\"5\"") && read(&plan).contains("timeout=\"3\"") && read(&suite).contains("timeout=\"20\""));
}

/// The code of a value is of the language of its project, also when it was a text before.
#[test]
fn the_code_of_a_value_is_of_its_language() {
    let mut s = Screen::new("codeof");
    let home = s.dir.join("Other");
    std::fs::create_dir_all(&home).unwrap();
    use openguitest_studio::languages::Language;
    for (name, language, text, code) in [("Basic", Language::VBScript, "\"a \"\"b\"\" c:\\d\"", "Project.Path & \"x\""), ("Snake", Language::Python, "\"a \\\"b\\\" c:\\\\d\"", "[1, 2][0] if True else None")] {
        s.app.session.create_project_in(Some(&home), name, None, Some(language)).unwrap();
        let p = s.app.projects().len() - 1;
        let folder = s.app.session.test_folders(p)[0].clone();
        let test = s.app.session.create_test(p, "One", &folder, None, None).unwrap();
        s.app.go_to("One", None);
        s.app.test = Some((test.clone(), p));
        s.app.session.open_test(&test).unwrap();
        s.app.session.insert_steps(&test, &[], 0, &openguitest_studio::steps::create("message", &Default::default()).unwrap()).unwrap();
        let place = Place::Step(test.clone(), vec![0], 0);
        s.app.session.set(&place, "a \"b\" c:\\d").unwrap();
        let f = s.app.session.field(&place).unwrap().clone();
        let first = s.app.first_value(&place, &f, Source::Code).unwrap();
        assert_eq!(first, text, "{name}");
        s.app.session.assign(&place, Source::Code, &first).unwrap();
        s.app.session.set(&place, code).unwrap();
        s.app.session.assign(&place, Source::Text, "x").unwrap();
        s.app.session.assign(&place, Source::Code, code).unwrap();
        assert_eq!(s.app.session.field(&place).unwrap().value, code);
    }
}

/// An entry of the plan that chooses its tests by their tags: it is made, says which ones they are, is changed, and they are no longer said to be unused.
#[test]
fn the_plan_chooses_by_tags() {
    let mut s = Screen::new("tagged");
    let test = s.dir.join(FILES[3].0);
    s.click("First");
    s.app.session.set(&Place::Tags(test.clone()), "@fast").unwrap();
    s.app.choose(Chosen::Item(0, vec![0, 0]));
    s.click("Añadir");
    s.click("Tests con unas etiquetas…");
    s.frame(vec![]);
    s.frame(vec![Event::Text("@fast".into())]);
    s.frame(vec![]);
    assert!(s.sees("Ejecuta 1 test: First"), "{:?}", s.texts);
    s.click("Crear");
    assert_eq!(listed(&s, 0), ["Group", "  First", "  @fast"]);
    s.frame(vec![]);
    assert!(s.app.session.troubles().iter().all(|t| !t.troubles.iter().any(|x| x.text.contains("@fast"))));
    // The plan no longer names the test, and it is still used.
    take(&mut s, &Node::Item(0, vec![0, 0]));
    assert!(!s.app.session.idle_files().contains(&(0, file_id(&test))));
    s.app.open_item(0, &[0, 0]);
    s.frame(vec![]);
    s.frame(vec![Event::Text("@fast and not @web".into())]);
    s.click("Cambiar");
    assert_eq!(listed(&s, 0), ["Group", "  @fast and not @web"]);
    let item = s.app.session.suite.as_ref().unwrap().projects[0].item(&[0, 0]).unwrap().clone();
    assert!(item.moniker == "*|*" && item.parameters.len() == 1 && item.parameters[0].value == "@fast and not @web");
    // One that nobody has is said.
    s.app.session.put_tagged(0, (&[], 0), Some(&[0, 0]), "@none").unwrap();
    assert!(s.app.session.troubles().iter().any(|t| t.troubles.iter().any(|x| x.text.contains("ningún test del proyecto tiene las etiquetas @none"))));
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::S, Modifiers::CTRL);
    let kept = std::fs::read_to_string(s.dir.join("P/P.mds")).unwrap();
    assert!(kept.contains(r#"testMoniker="*|*""#) && kept.contains(r#"value="@fast and not @web""#), "{kept}");
}

/// What some tags choose is the same as reading everything for each entry, that is what was done; and each file is read only once, however many entries there are.
#[test]
fn the_tags_are_read_once() {
    use openguitest_studio::tagged::{Tagged, files_read};
    use openguitest_studio::languages::Language;
    use openguitest_studio::{gherkin, script, steps};
    use openguitest_formats::tags;
    let mut s = Screen::new("tags-once");
    let (test, tools) = (s.dir.join(FILES[3].0), s.dir.join("P/Script/Tools.sd"));
    s.app.session.open_test(&test).unwrap();
    s.app.session.set(&Place::Tags(test.clone()), "@fast @Web").unwrap();
    s.app.session.open_script(&tools).unwrap();
    s.app.session.set_script(&tools, "// @fast\nprocedure One;\nbegin\nend;\n\n// @slow @web\nprocedure Two;\nbegin\nend;\n\nprocedure Three;\nbegin\nend;\n").unwrap();
    let js = s.app.session.create_project_in(None, "Js", None, Some(Language::JavaScript)).unwrap();
    let p = s.app.projects().iter().position(|x| file_id(&x.path) == file_id(&js)).unwrap();
    s.app.session.create_scenarios(p).unwrap();
    let file = s.app.session.add_feature(p, "Login", None).unwrap();
    s.app.session.open_script(&file).unwrap();
    s.app.session.set_script(&file, "@web\nFeature: Login\n\n  @fast\n  Scenario: Right\n    Given it is open\n\n  Scenario Outline: Many\n    Given it is <n>\n\n    @slow\n    Examples:\n      | n |\n      | 1 |\n").unwrap();

    let before = |session: &Session, project: &suite::Project, text: &str| -> Result<Vec<String>, String> {
        let wanted = tags::Wanted::read(text)?;
        let mut out: Vec<String> = project.keywords.iter().filter(|k| session.test_now(&k.path).is_some_and(|t| wanted.fits(&t.tags))).map(|k| k.name.clone()).collect();
        for s in &project.scripts {
            let text = session.script_text(&s.path).or_else(|| steps::read_script(&s.path).ok()).unwrap_or_default();
            let all = tags::of_script(&text);
            out.extend(script::routines(&text).iter().filter(|r| wanted.fits(&all.iter().find(|t| t.0.eq_ignore_ascii_case(&r.name)).map(|t| t.1.clone()).unwrap_or_default())).map(|r| format!("{}.{}", s.name, r.name)));
        }
        for e in project.extras.iter().filter(|x| x.kind == suite::ExtraKind::Scenarios).flat_map(|x| &x.entries) {
            let read: gherkin::Feature = e.file.as_ref().and_then(|f| session.feature(f).ok()).unwrap_or_default();
            out.extend(read.scenarios.iter().filter(|s| read.fits(s, &wanted)).map(|s| format!("{}: {}", e.name, s.name)));
        }
        Ok(out)
    };
    let mut found = 0;
    for project in s.app.projects() {
        let once = Tagged::new(&s.app.session, project);
        for text in ["@fast", "@web", "@Web", "@slow", "@none", "", "not @fast", "@fast or @slow", "@web and not @slow", "(@fast", "fast", "@fast and"] {
            let told = before(&s.app.session, project, text);
            found += told.as_ref().map_or(0, Vec::len);
            assert_eq!(once.with(text).map(|all| all.to_vec()), told, "{} {text}", project.name);
            assert_eq!(s.app.session.with_tags(project, text), told, "{} {text}", project.name);
        }
    }
    assert!(found > 20 && s.app.session.with_tags(&s.app.projects()[p], "@web").unwrap() == ["Login: Right", "Login: Many"], "{found}");

    // Many entries, and each file is read once by each one that looks at the project.
    for n in 0..30 {
        s.app.session.put_tagged(0, (&[], 0), None, if n % 3 == 0 { "@fast" } else { "@slow" }).unwrap();
    }
    let files = s.app.projects()[0].keywords.len() + s.app.projects()[0].scripts.len();
    let read = |what: &dyn Fn()| { let from = files_read(); what(); files_read() - from };
    assert_eq!(read(&|| drop(s.app.session.troubles())), files);
    assert_eq!(read(&|| drop(s.app.session.idle_files())), files);

    // In the plan, when it is seen and not in each frame; and what is changed and not saved is seen.
    s.app.choose(Chosen::Project(0));
    s.frame(vec![]);
    s.frame(vec![]);
    let from = files_read();
    for _ in 0..5 {
        s.frame(vec![]);
    }
    assert_eq!(files_read(), from);
    let chosen = |s: &Screen| s.app.tagged(&s.app.projects()[0]).with("@fast").unwrap().to_vec();
    assert_eq!(chosen(&s), ["First", "Tools.One"]);
    s.app.session.set(&Place::Tags(test.clone()), "@other").unwrap();
    assert_eq!(chosen(&s), ["Tools.One"]);
    s.app.session.undo();
    assert_eq!(chosen(&s), ["First", "Tools.One"]);
}

/// A table that was made and never filled is seen with nothing, is not a problem, and its file stays as it was.
#[test]
fn a_table_with_nothing_is_seen() {
    let mut s = Screen::new("empty-table");
    let file = s.dir.join("P/Stores/Tables/Prices.tcTbl");
    let empty = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{F1D3EE30-C2A8-4AFF-801C-1D39E2C902F0}\" version=\"14.0\" />\r\n";
    std::fs::write(&file, empty).unwrap();
    assert!(!s.app.session.troubles().iter().any(|t| file_id(&t.file) == file_id(&file)));
    s.app.choose(Chosen::Part(0, ListKind::Tables, 0));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("No tiene nada: ni columnas ni filas") && !s.sees("Añadir fila"), "{:?} {:?}", s.app.message, s.texts);
    s.app.session.save(&file, false).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), empty);
}

/// The rows of a database: they are created with where they come from, the runner reads them, and what is looked at in them is chosen.
#[test]
fn rows_of_a_database_are_kept() {
    use openguitest_studio::dbtable::DbTable;
    let mut s = Screen::new("databases");
    // Instead of the runner: it gives back what it was asked for, with a row; and it is said when it cannot.
    let said = std::sync::Arc::new(std::sync::Mutex::new(Ok::<String, String>(String::new())));
    let now = said.clone();
    openguitest_studio::opened::play(&s.dir, move |mut t| {
        let mut text = String::new();
        t.input.read_to_string(&mut text).unwrap();
        if t.args[0] != "rows" {
            return 1;
        }
        match &*now.lock().unwrap() {
            Ok(rows) => {
                let (from, to) = (text.find("<Columns>").unwrap(), text.find("</Rows>").unwrap() + "</Rows>".len());
                text.replace_range(from..to, rows);
                t.output.write_all(text.as_bytes()).unwrap();
                0
            }
            Err(e) => {
                writeln!(t.errors, "{e}").unwrap();
                1
            }
        }
    });
    let answers = |_: &Screen, rows: Result<String, String>| *said.lock().unwrap() = rows;
    let rows = |price: &str| Ok(format!("<Columns><Column IsKey=\"True\">Id</Column><Column>Price</Column><Column>Seen</Column></Columns><Rows><Row><Cell Type=\"Integer\">1</Cell><Cell Type=\"Double\">{price}</Cell><Cell Type=\"1\"></Cell></Row></Rows>"));
    let came = |s: &mut Screen| {
        s.app.message = None;
        for _ in patience() {
            s.frame(vec![]);
            if s.app.message.is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("nothing came: {:?}", s.texts);
    };
    answers(&s, rows("10.5"));
    adding(&mut s, Node::Project(0), lists_ui::Change::New);
    s.click("DB Table");
    s.frame(vec![]);
    assert!(s.sees("Cadena de conexión") && s.sees("Sus datos se leen al crearla"), "{:?}", s.texts);
    let Some(lists_ui::Asking::Rows { source, name, .. }) = &mut s.app.asking else { panic!() };
    assert_eq!(name, "DBTable1");
    *source = "Cars".into();
    s.click("Crear");
    assert!(s.sees("faltan la conexión y la tabla o la consulta"), "{:?}", s.texts);
    let Some(lists_ui::Asking::Rows { connection: c, .. }) = &mut s.app.asking else { panic!() };
    *c = "Provider=X;Data Source=C:\\cars.mdb".into();
    s.click("Crear");
    came(&mut s);
    s.frame(vec![]);
    let (list, one) = (s.dir.join("P/Stores/DBTables/DBTables.tcDB"), s.dir.join("P/Stores/DBTables/DBTable1.tcBTable"));
    assert!(s.app.message.as_ref().unwrap().0 && s.sees("Price") && s.sees("10,5") && s.sees("Null") && !list.exists(), "{:?} {:?}", s.app.message, s.texts);
    // One of the columns is no longer looked at, and it is undone.
    let now = |s: &Screen| s.app.session.database(&one).unwrap();
    let mut less = now(&s);
    less.columns.pop();
    less.rows[0].pop();
    s.app.session.set_database(&one, &less).unwrap();
    s.frame(vec![]);
    assert!(!s.sees("Seen"));
    s.key(Key::Z, Modifiers::CTRL);
    assert_eq!(now(&s).columns.len(), 3);
    s.key(Key::Y, Modifiers::CTRL);
    // A step with it, that is found from its name.
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("check-db"));
    s.frame(vec![]);
    let test = s.app.test.clone().unwrap().0;
    let named = |s: &Screen| match &s.app.session.test(&test).unwrap().steps[1].kind { Kind::CheckDb(n) => n.clone(), k => panic!("{k:?}") };
    assert!(s.sees("Database Table Checkpoint") && named(&s) == "DBTable1", "{:?}", s.app.message);
    s.app.session.set(&Place::App(list.clone(), 0, 0), "Cars").unwrap();
    assert_eq!((named(&s), now(&s).name), ("Cars".into(), "Cars".into()));
    assert!(s.app.session.add_database(0, &DbTable { name: "cars".into(), ..now(&s) }).is_err());
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let text = std::fs::read_to_string(&list).unwrap();
    assert!(text.contains("{C3BE8E0F-FB1F-487B-9AE3-BCFEB91CBEFF}") && text.contains(r#"path="DBTable1.tcBTable""#), "{text}");
    let project = openguitest_studio::suite::Project::load(&s.dir.join("P/P.mds"), true);
    assert!(project.problems.is_empty() && project.extras.iter().any(|x| x.kind == suite::ExtraKind::Db && DbTable::open(x.entries[0].file.as_ref().unwrap()).unwrap().rows.len() == 1), "{:?}", project.problems);
    // The step takes there. Its data are read again, with the same columns; and what the runner says when it cannot.
    s.app.message = None;
    s.click("Ver sus filas");
    s.frame(vec![]);
    answers(&s, Err("no such provider".into()));
    s.click("Leer sus datos ahora");
    came(&mut s);
    assert!(s.app.message.as_ref().is_some_and(|m| !m.0 && m.1.contains("no such provider")), "{:?}", s.app.message);
    // It is said who uses it.
    s.click("Quitarlo de la lista");
    s.frame(vec![]);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.sees("Se usa en este sitio:") && s.sees("First"), "{:?}", s.texts);
    s.click("Cancelar");
    s.frame(vec![]);
    // What there was in a run takes its place.
    let folder = s.dir.join("results/one");
    std::fs::create_dir_all(folder.join("new")).unwrap();
    let mut then = now(&s);
    then.rows[0][1].text = "11".into();
    std::fs::write(folder.join("new/0-0.dbt"), then.written()).unwrap();
    std::fs::write(folder.join("junit.xml"), r#"<testsuite name="S" tests="1" failures="1"><testcase classname="S.P" name="Group / First" time="6">
<properties><property name="error.0.steps" value="First 1"/><property name="error.0.new" value="new/0-0.dbt"/></properties>
<system-out>    0.10  Error: database Cars: it is not the same: The "Price" field of row 0 contains a value (11) that differs from the stored one (10,5).</system-out></testcase></testsuite>"#).unwrap();
    let result = openguitest_studio::trace::read(&folder.join("junit.xml")).unwrap().remove(0);
    s.app.go_to_line(&result, 0).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("En la ejecución, la base de datos tenía 1 fila"), "{:?}", s.texts);
    s.click("Quedarse con esas filas");
    assert_eq!((now(&s).rows[0][1].text.as_str(), now(&s).columns.len()), ("11", 2));
    // One whose data have not been read is said.
    s.app.session.set_database(&one, &DbTable { columns: vec![], rows: vec![], ..now(&s) }).unwrap();
    assert!(s.app.session.troubles().iter().any(|x| x.file == list && x.troubles[0].text.contains("Todavía no se han leído los datos de Cars")));
}

/// Any part of a project is taken out of it: only from its list, or with its files. What is made later gets its list again.
#[test]
fn whole_parts_are_taken_out_of_a_project() {
    let mut s = Screen::new("parts");
    let picture = s.dir.join("ticket.txt");
    std::fs::write(&picture, "x").unwrap();
    let stores = |s: &Screen| s.app.session.stores_of(0);
    s.app.session.add_file(0, &picture).unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let project = s.dir.join("P/P.mds");
    let (first, tests, list) = (s.dir.join(FILES[3].0), s.app.projects()[0].list(ListKind::Keywords).unwrap().clone(), stores(&s).unwrap());
    let e = s.app.projects()[0].extras.iter().position(|x| x.kind == suite::ExtraKind::Files).unwrap();
    let (files, one) = (s.app.projects()[0].extras[e].path.clone(), s.app.projects()[0].extras[e].entries[0].file.clone().unwrap());
    // `Files`, that is in `Stores`: it says how many files go with it, and one step back brings it.
    s.app.change_list(&Node::Extra(0, e), lists_ui::Change::AskRemove);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Quitar Files") && s.sees("Eliminar también sus archivos"), "{:?}", s.texts);
    s.key(Key::Escape, Modifiers::NONE);
    take(&mut s, &Node::Extra(0, e));
    assert!(s.app.projects()[0].extras.iter().all(|x| x.kind != suite::ExtraKind::Files) && stores(&s).is_some(), "{:?}", s.app.message);
    // Another one is made next to the one that stays on the disk.
    let (new, _) = s.app.session.add_file(0, &picture).unwrap();
    assert!(new != files && new.ends_with("Files_2/Files.tcFiles"), "{new:?}");
    s.key(Key::Z, Modifiers::CTRL);
    s.key(Key::Z, Modifiers::CTRL);
    assert!(s.app.projects()[0].extras.iter().any(|x| x.path == files && x.entries.len() == 1));
    // The whole `Stores`, with its files: they go when it is saved, and not what is out of its folder.
    assert_eq!(s.app.session.files_inside(&list).iter().filter(|f| file_id(f) == file_id(&one) || file_id(f) == file_id(&files)).count(), 2);
    s.app.session.remove_whole(0, &list, true).unwrap();
    assert!(one.is_file() && files.is_file() && s.app.projects()[0].tables.is_empty() && s.app.projects()[0].extras.iter().all(|x| x.path != files));
    s.app.session.undo();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    assert!(one.is_file() && files.is_file() && list.is_file());
    s.app.session.remove_whole(0, &list, true).unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    assert!(!one.exists() && !files.exists() && !list.exists() && picture.is_file() && first.is_file());
    // The keyword tests: who calls them is said, and their files stay.
    s.app.change_list(&Node::Tests(0), lists_ui::Change::AskRemove);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Quitar KeywordTests"), "{:?}", s.texts);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.sees("Se usa en este sitio:") && s.sees("First"), "{:?}", s.texts);
    s.click("Quitar de todas formas");
    s.frame(vec![]);
    assert!(s.app.projects()[0].keywords.is_empty() && s.app.projects()[0].list(ListKind::Keywords).is_none() && first.is_file(), "{:?}", s.app.message);
    s.frame(vec![]);
    s.app.message = None;
    s.frame(vec![]);
    assert!(!s.sees("KeywordTests"));
    // A new test gives the project its list again, and both things are undone together.
    let folder = s.app.session.test_folders(0).remove(0);
    let test = s.app.session.create_test(0, "Again", &folder, None, None).unwrap();
    let again = s.app.projects()[0].list(ListKind::Keywords).unwrap().clone();
    assert!(again != tests && again.file_name() == Some(std::ffi::OsStr::new("KeywordTests.tcKDT")) && s.app.projects()[0].keywords.len() == 1 && s.app.session.test(&test).is_some());
    s.app.session.undo();
    assert!(s.app.projects()[0].list(ListKind::Keywords).is_none() && s.app.projects()[0].keywords.is_empty());
    s.app.session.redo();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let loaded = openguitest_studio::suite::Project::load(&project, true);
    assert!(loaded.problems.is_empty() && loaded.keywords.len() == 1 && loaded.keywords[0].path.is_file(), "{:?}", loaded.problems);
    s.app.session.undo();
    s.app.session.undo();
    assert_eq!(s.app.projects()[0].keywords.iter().filter(|k| k.name == "First").count(), 1);
    // `Events`, that TestComplete only opens with its own name.
    s.app.session.create_events(0).unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let events = |s: &Screen| s.app.projects()[0].extras.iter().find(|x| x.kind == suite::ExtraKind::Events).map(|x| x.path.clone());
    let was = events(&s).unwrap();
    s.app.session.remove_whole(0, &was, false).unwrap();
    assert!(events(&s).is_none() && was.is_file());
    s.app.session.create_events(0).unwrap();
    assert!(events(&s).unwrap().ends_with("Events_2/Events.tcAX"), "{:?}", events(&s));
}

/// Scenarios of Gherkin, from nothing: the list, a file, the functions of its steps and its entry in the plan.
#[test]
fn scenarios_are_written_with_their_functions() {
    use openguitest_studio::languages::Language;
    let mut s = Screen::new("scenarios");
    let project = s.app.session.create_project_in(None, "Js", None, Some(Language::JavaScript)).unwrap();
    let p = s.app.projects().iter().position(|x| file_id(&x.path) == file_id(&project)).unwrap();
    // One of DelphiScript is not offered them.
    s.app.choose(Chosen::Project(0));
    s.frame(vec![]);
    assert!(!s.sees("Escribir escenarios…"));
    s.app.choose(Chosen::Project(p));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Escribir escenarios…");
    let e = s.app.scenarios_at(p).unwrap();
    assert!(s.app.chosen == Some(Chosen::Extra(p, e)) && s.sees("Aún no hay escenarios"), "{:?}", s.texts);
    s.app.scenarios.typed = "Login".into();
    s.frame(vec![]);
    s.click("Crear");
    assert_eq!(s.app.stored_at, Some((p, e, 0)), "{:?}", s.app.message);
    let file = s.app.projects()[p].extras[e].entries[0].file.clone().unwrap();
    s.app.session.open_script(&file).unwrap();
    s.app.session.set_script(&file, "Feature: Login\n\n  @fast\n  Scenario: Right\n    Given the user \"ann\" is there\n    When it signs in\n      | a |\n    Then it says 3.5\n\n  Scenario: Again\n    Given the user \"bob\" is there\n").unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("4 pasos sin función") && s.sees("Then it says 3.5") && s.sees("Right"), "{:?}", s.texts);
    // It can be written before it is saved.
    assert!(!file.exists() && s.sees("Scenario: Again"), "{:?}", s.texts);
    // Its functions, once each one. With no script yet, it is made first.
    if s.sees("Crear un script para ellas") {
        s.click("Crear un script para ellas");
        s.app.choose(Chosen::Extra(p, e));
        s.app.see_stored(p, e, 0);
        s.frame(vec![]);
    }
    let unit = s.app.projects()[p].scripts[0].clone();
    s.click(&format!("Escribir sus funciones en {}", unit.name));
    let text = s.app.session.script_text(&unit.path).unwrap();
    assert!(text.contains("Given(\"the user {arg} is there\", function (param1){") && text.contains("When(\"it signs in\", function (param1){") && text.matches("Not implemented").count() == 3, "{text} {:?}", s.app.message);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees(&format!("Todos sus pasos tienen función: ver {}", unit.name)), "{:?}", s.texts);
    // Into the plan: one of them, and all.
    s.app.session.plan_scenario(p, "Login", Some("Right")).unwrap();
    s.app.session.plan_scenario(p, "Login", None).unwrap();
    s.app.choose(Chosen::Project(p));
    s.frame(vec![]);
    assert!(s.sees("Login - Right") || s.texts.iter().any(|t| t.0.contains("Login - Right")), "{:?}", s.texts);
    let sick = |s: &Screen| s.app.session.troubles().iter().filter(|t| t.project == p).flat_map(|t| t.troubles.iter().map(|x| x.text.clone())).collect::<Vec<_>>();
    assert!(!sick(&s).iter().any(|t| t.contains("Login") || t.contains("Right")), "{:?}", sick(&s));
    assert_eq!(s.app.session.with_tags(&s.app.projects()[p], "@fast").unwrap(), ["Login: Right"]);
    assert!(!s.app.session.idle_files().contains(&(p, file_id(&unit.path))));
    let n = s.app.projects()[p].items.len();
    s.app.open_item(p, &[n - 2]);
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.app.stored_at == Some((p, e, 0)) && s.app.stored.go.is_none(), "it goes to its line: {:?} {:?}", s.app.stored_at, s.app.stored.go);
    // The cursor went to its scenario: from there it is run, or its functions are seen.
    s.frame(vec![]);
    assert!(s.sees("Ejecutar este escenario"), "{:?}", s.texts);
    s.app.stored.go = Some((file.clone(), 5));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Ir a su función");
    let line = text.lines().position(|l| l.contains("the user {arg} is there")).unwrap() + 1;
    assert!(matches!(s.app.chosen, Some(Chosen::Part(q, ListKind::Scripts, 0)) if q == p), "{:?} {:?}", s.app.message, s.app.chosen);
    let seen = s.app.session.functions(&s.app.projects()[p]);
    let feature = s.app.session.feature(&file).unwrap();
    let step = openguitest_studio::session::Session::step_at(&feature, 5).unwrap();
    assert_eq!(s.app.session.function_of(&seen, &step), Some((unit.name.clone(), line)));
    s.app.choose(Chosen::Project(p));
    s.app.side = declared_ui::Side::Properties;
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Cada ejemplo es un test") && s.sees("Un ejemplo que falla para a los demás"), "{:?}", s.texts);
    s.app.side = declared_ui::Side::Steps;
    // What is wrong is said: a step without a function, a scenario that is not there and a file that is not understood.
    s.app.session.set_script(&file, "Feature: Login\n  Scenario: Other\n    Given nobody knows\n").unwrap();
    let said = sick(&s);
    assert!(said.iter().any(|t| t.contains("ninguna función hace «Given nobody knows»")) && said.iter().any(|t| t.contains("un escenario con ese nombre")), "{said:?}");
    s.app.session.set_script(&file, "Feature: Login\n  Scenario: Other\n    Given a\n    what is this\n").unwrap();
    assert!(sick(&s).iter().any(|t| t.contains("línea 4")), "{:?}", sick(&s));
    (0..2).for_each(|_| drop(s.app.session.undo()));
    s.key(Key::S, Modifiers::CTRL);
    let list = file.with_file_name("Scenarios.tcTestCases");
    let kept = [&project, &list, &file].map(|f| std::fs::read_to_string(f).unwrap());
    assert!(kept[0].contains("pluginName=\"Gherkin / BDD\" path=\"Scenarios\\Scenarios.tcTestCases\"") && kept[0].contains("testMoniker=\"Login|Right\"") && kept[0].contains("testMoniker=\"Login|*\""), "{}", kept[0]);
    assert!(kept[1].contains("<Feature Path=\"Login.feature\" />") && kept[2].contains("Scenario: Right"), "{} {}", kept[1], kept[2]);
    // Out of the project, and its file stays; and in again, from the disk.
    s.app.session.remove_feature(p, 0).unwrap();
    assert!(s.app.projects()[p].extras[e].entries.is_empty() && file.is_file());
    s.app.session.add_feature(p, "Login", Some(&file)).unwrap();
    assert!(s.app.projects()[p].extras[e].entries.len() == 1 && s.app.session.add_feature(p, "login", None).is_err());
}

/// Rows that are made up, for a loop.
#[test]
fn data_are_made_up_for_a_loop() {
    let mut s = Screen::new("invent");
    s.click("First");
    let test = s.dir.join(FILES[3].0);
    s.app.asking_data = Some(data_ui::AskingData::new(&test, None, None));
    s.frame(vec![]);
    s.frame(vec![]);
    // Only of a file that it can write.
    assert!(!s.sees("Inventarlos…"), "{:?}", s.texts);
    s.click("Archivo CSV");
    s.frame(vec![]);
    s.click("Inventarlos…");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Datos inventados") && s.sees("@example.com"), "{:?}", s.texts);
    s.click("Otra columna");
    s.frame(vec![]);
    let making = |s: &mut Screen, change: &dyn Fn(&mut invent_ui::Making)| {
        change(s.app.asking_data.as_mut().unwrap().making.as_mut().unwrap());
        // The window grows with what it has, and goes to the middle again.
        (0..4).for_each(|_| s.frame(vec![]));
    };
    making(&mut s, &|m| (m.name, m.count, m.columns[3].from) = ("People".into(), "12".into(), "500".into()));
    assert!(s.sees("termina antes de empezar"), "{:?}", s.texts);
    making(&mut s, &|m| m.columns[3].to = "600".into());
    s.click("Crear");
    s.frame(vec![]);
    s.frame(vec![]);
    let file = test.with_file_name("People.csv");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e} {:?}", s.texts));
    assert!(text.lines().count() == 13 && text.starts_with("Id,Name,Email,Columna4\r\n1,"), "{text}");
    s.click("Añadir");
    let data = s.app.session.declared(&test, true).unwrap().last().unwrap().clone();
    assert!(data.field.name == "People" && data.data.as_ref().unwrap().file == "People.csv", "{data:?}");
    // One that is there is not written over.
    let mut again = data_ui::AskingData::new(&test, None, Some(data.data.as_ref().unwrap()));
    again.making = Some(invent_ui::Making::new("People".into()));
    s.app.asking_data = Some(again);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Crear");
    s.frame(vec![]);
    assert!(s.sees("ya existe") && std::fs::read_to_string(&file).unwrap() == text, "{:?}", s.texts);
}

/// The picture of a button, 40 by 20, where the program is asked how it is seen.
fn fake_to_capture() -> Order {
    inspector(false, |q, _| {
        if q["do"] != "picture" {
            return aimed(q);
        }
        let png: String = plain_png(40, 20).iter().map(|b| format!("{b:02x}")).collect();
        Some(if q["object"] == 12 { Told::Ok(format!(r#"{{"png":"{png}"}}"#)) } else { Told::Ok("null".into()) })
    })
}

fn plain_png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&vec![120; (w * h * 3) as usize]).unwrap();
    out
}

/// The image repository, from nothing: a control of the open program, a file, the part that is looked for, its name, its tolerance and out.
#[test]
fn pictures_of_controls_are_taken_and_changed() {
    use create_ui::New;
    let mut s = Screen::new("images");
    s.app.inspect_for_tests(fake_to_capture);
    let project = s.app.projects()[0].path.clone();
    s.app.add(Node::Project(0), vec![New::Images], New::Images, None);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Crear");
    s.frame(vec![]);
    s.frame(vec![]);
    let e = s.app.projects()[0].extras.iter().position(|x| x.kind == suite::ExtraKind::Images).unwrap();
    assert!(s.app.chosen == Some(Chosen::Extra(0, e)) && s.sees("Capturar un control"), "{:?} {:?}", s.app.message, s.texts);
    let press = |s: &mut Screen, at: Pos2, pressed: bool| s.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    let point = |s: &mut Screen, to: Pos2, until: &str| {
        let at = s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", "Elegir arrastrando".to_string())))).unwrap().center();
        s.frame(vec![Event::PointerMoved(at)]);
        press(s, at, true);
        s.frame(vec![]);
        s.frame(vec![Event::PointerMoved(to)]);
        s.frame(vec![]);
        press(s, to, false);
        wait_for(s, until);
    };
    // One that cannot be seen says so, and nothing is asked.
    point(&mut s, Pos2::new(900.0, 300.0), "No se ha podido ver");
    point(&mut s, Pos2::new(700.0, 300.0), "Una imagen nueva");
    s.frame(vec![]);
    assert!(s.sees("40 × 20 píxeles, desde 0, 0"), "{:?}", s.texts);
    // Only its middle.
    let shown = s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique("part of a picture"))).unwrap();
    let scale = (shown.width() / 40.0).min(shown.height() / 20.0).min(6.0) * 0.96;
    let pixel = |x: f32, y: f32| shown.center() + egui::vec2(x - 20.0, y - 10.0) * scale;
    let drag = |s: &mut Screen, from: Pos2, to: Pos2| {
        s.frame(vec![Event::PointerMoved(from)]);
        press(s, from, true);
        s.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)]);
        s.frame(vec![Event::PointerMoved(to)]);
        press(s, to, false);
        s.frame(vec![]);
    };
    drag(&mut s, pixel(30.5, 15.5), pixel(10.5, 5.5));
    assert!(s.sees("21 × 11 píxeles, desde 10, 5"), "{:?}", s.texts);
    s.click("Añadir");
    s.frame(vec![]);
    s.frame(vec![]);
    let items = |s: &Screen| s.app.session.image_sets(&s.app.projects()[0]);
    let all = items(&s);
    assert!(all.len() == 1 && all[0].0 == "ImageSet1" && all[0].1[0].name == "btnOk" && all[0].1[0].looks[0].area == [10, 5, 21, 11], "{all:?} {:?}", s.app.message);
    assert_eq!(std::fs::read(&all[0].1[0].looks[0].file).unwrap(), plain_png(40, 20));
    assert!(s.sees("btnOk añadida") && s.sees("21 × 11") && s.sees("ImageSet1"), "{:?}", s.texts);
    // Before saving it, a step can use it, and one that uses another one is wrong.
    let test = s.dir.join(FILES[3].0);
    s.app.session.open_test(&test).unwrap();
    let step = |name: &str| format!("<Operation Type=\"{{19D49D7D-E1B4-4986-9252-E04D3D66ABDE}}\">\n\t<Data Action=\"Click\" ImageSet=\"ImageSet1\" Image=\"{name}\" />\n</Operation>\n");
    s.app.session.insert_steps(&test, &[], 0, &step("btnOk")).unwrap();
    s.app.session.insert_steps(&test, &[], 0, &step("Lost")).unwrap();
    let sick: Vec<String> = s.app.session.troubles().iter().flat_map(|t| t.troubles.iter().map(|x| x.text.clone())).filter(|t| t.contains("ImageSet1")).collect();
    assert!(sick.len() == 1 && sick[0].contains("ImageSet1.Lost"), "{sick:?}");
    s.app.session.undo();
    // Its name changes in the step too, and all of it is undone at once.
    s.frame(vec![]);
    let write = |s: &mut Screen, id: &str, text: &str| {
        let id = egui::Id::unique(("image value", id.to_string().leak() as &str));
        s.ctx.memory_mut(|m| m.request_focus(id));
        s.frame(vec![]);
        s.key(Key::A, Modifiers::COMMAND);
        s.frame(vec![Event::Text(text.into())]);
        s.key(Key::Enter, Modifiers::NONE);
        s.frame(vec![]);
        s.frame(vec![]);
    };
    write(&mut s, "name", "Accept");
    let used = |s: &Screen| s.app.session.test(&test).unwrap().steps.iter().map(|x| format!("{:?}", x.kind)).collect::<String>();
    assert!(items(&s)[0].1[0].name == "Accept" && used(&s).contains("\"Accept\"") && !used(&s).contains("btnOk"), "{:?} {}", s.app.message, used(&s));
    s.app.session.undo();
    assert!(items(&s)[0].1[0].name == "btnOk" && used(&s).contains("btnOk"));
    s.app.session.redo();
    s.frame(vec![]);
    write(&mut s, "name", "with spaces");
    assert!(matches!(&s.app.message, Some((false, _))) && items(&s)[0].1[0].name == "Accept");
    write(&mut s, "pixels", "300");
    write(&mut s, "colour", "8");
    write(&mut s, "colour", "999");
    assert_eq!((items(&s)[0].1[0].looks[0].pixels, items(&s)[0].1[0].looks[0].colour), (300, 8));
    // Another one from a file, whose name is taken, and then with another name.
    let ctx = s.ctx.clone();
    s.app.ask_which_part(&ctx, 0, "ImageSet1", "Accept", plain_png(30, 30)).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Añadir");
    s.frame(vec![]);
    assert!(s.sees("ya hay una imagen que se llama Accept") && items(&s)[0].1.len() == 1, "{:?}", s.texts);
    s.click("Cancelar");
    s.app.ask_which_part(&ctx, 0, "Other", "Pay", plain_png(30, 30)).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Añadir");
    s.frame(vec![]);
    assert!(items(&s).len() == 2 && items(&s)[1].1[0].looks[0].area == [0, 0, 30, 30] && s.sees("Other"));
    assert!(s.app.ask_which_part(&ctx, 0, "Other", "x", b"no".to_vec()).is_err());
    // What is being written in a box goes too: when another control is chosen, and when it is saved.
    let type_in = |s: &mut Screen, id: &str, text: &str| {
        s.ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("image value", id.to_string().leak() as &str))));
        s.frame(vec![]);
        s.key(Key::A, Modifiers::COMMAND);
        s.frame(vec![Event::Text(text.into())]);
    };
    s.app.images.go((0, 0));
    s.frame(vec![]);
    type_in(&mut s, "pixels", "301");
    s.click("Pay");
    s.frame(vec![]);
    assert_eq!((items(&s)[0].1[0].looks[0].pixels, items(&s)[1].1[0].looks[0].pixels), (301, 0));
    type_in(&mut s, "pixels", "7");
    // Saved, it is read as the runner does.
    s.key(Key::S, Modifiers::CTRL);
    assert!(items(&s)[1].1[0].looks[0].pixels == 7 && !s.app.session.is_modified(&project));
    let read = suite::Project::load(&project, true);
    let found: Vec<_> = read.extras.iter().filter(|x| x.kind == suite::ExtraKind::Images).flat_map(|x| &x.entries).map(|e| (e.name.as_str(), e.inside.join(" "))).collect();
    assert!(read.problems.is_empty() && found == [("ImageSet1", "Accept".to_string()), ("Other", "Pay".into())], "{found:?} {:?}", read.problems);
    // Another picture of the one that is chosen, and out again.
    s.app.images.go((0, 0));
    s.frame(vec![]);
    s.app.ask_which_part(&ctx, 0, "ImageSet1", "other", plain_png(30, 30)).unwrap();
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Otra imagen de Accept");
    s.frame(vec![]);
    s.click("Añadir");
    s.frame(vec![]);
    s.frame(vec![]);
    let looks = |s: &Screen| items(s)[0].1.iter().map(|i| i.looks.len()).collect::<Vec<_>>();
    assert!(looks(&s) == [2] && s.sees("Imagen 2") && s.sees("30 × 30"), "{:?} {:?}", s.app.message, s.texts);
    assert_eq!(std::fs::read(&items(&s)[0].1[0].looks[1].file).unwrap(), plain_png(30, 30));
    s.click("Quitar esta");
    s.frame(vec![]);
    assert!(looks(&s) == [1] && !s.sees("Imagen 2") && items(&s)[0].1[0].looks[0].area == [10, 5, 21, 11], "{:?}", s.app.message);
    // Out: it says who uses it. The set goes as anything else of the project.
    s.app.images.go((0, 0));
    s.frame(vec![]);
    let at = s.ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique(("tool", "Quitar la imagen…".to_string())))).unwrap().center();
    s.click_at(at);
    s.frame(vec![]);
    assert!(s.sees("La usa First"), "{:?}", s.texts);
    s.click("Quitar de todas formas");
    s.frame(vec![]);
    assert!(items(&s)[0].1.is_empty() && s.sees("Accept quitado"), "{:?}", s.app.message);
    s.app.session.take_out(0, &openguitest_studio::session::remove::Goes::Entry(e, 1), false).unwrap();
    assert_eq!(items(&s).len(), 1);
    s.app.session.undo();
    s.app.session.undo();
    assert_eq!(items(&s).iter().map(|x| x.1.len()).collect::<Vec<_>>(), [1, 1]);
}

/// What is written in a scenario is found and replaced as the rest, and leads to its line.
#[test]
fn scenarios_are_searched_and_replaced() {
    use openguitest_studio::languages::Language;
    let mut s = Screen::new("search scenarios");
    let project = s.app.session.create_project_in(None, "Js", None, Some(Language::JavaScript)).unwrap();
    let p = s.app.projects().iter().position(|x| file_id(&x.path) == file_id(&project)).unwrap();
    s.app.session.create_scenarios(p).unwrap();
    let file = s.app.session.add_feature(p, "Login", None).unwrap();
    let text = "Feature: Login\n\n  Scenario: Right zebra\n    Given the zebra is there\n    Then it says Zébra\n\n  Scenario: Another\n    Given a zebra\n";
    s.app.session.open_script(&file).unwrap();
    s.app.session.set_script(&file, text).unwrap();
    s.app.session.plan_scenario(p, "Login", Some("Right zebra")).unwrap();
    s.app.choose(Chosen::Project(0));
    s.app.search_for("zebra is");
    s.frame(vec![]);
    assert!(s.sees("Login   escenarios · Js"), "{:?}", s.texts);
    s.app.next_hit(1);
    let e = s.app.scenarios_at(p).unwrap();
    assert!(s.app.chosen == Some(Chosen::Extra(p, e)) && s.app.stored_at == Some((p, e, 0)), "{:?}", s.app.message);
    s.frame(vec![]);
    s.frame(vec![]);
    assert_eq!(document_ui::cursor_line(&s.ctx, &file, text), 4);
    // The scenario that the plan runs keeps its name.
    s.app.replace_with("lion");
    s.app.search_for("zebra");
    s.frame(vec![]);
    s.frame(vec![]);
    let own: Vec<_> = s.app.searching.results_for_tests().into_iter().filter(|r| r.0 == "Login").collect();
    assert!(own.len() == 4 && own[0].2.as_ref().is_err_and(|e| e.contains("el plan de ejecución ejecuta este escenario por su nombre")) && own[1..].iter().all(|r| r.2.is_ok()), "{own:?}");
    let button = s.texts.iter().find(|(t, _)| t.starts_with("Reemplazar en ") && t.contains("sitio")).unwrap().1.center();
    s.click_at(button);
    let now = |s: &Screen| s.app.session.script(&file).unwrap();
    assert_eq!(now(&s), "Feature: Login\n\n  Scenario: Right zebra\n    Given the lion is there\n    Then it says lion\n\n  Scenario: Another\n    Given a lion\n", "{:?}", s.app.message);
    s.frame(vec![]);
    s.app.session.undo();
    assert_eq!(now(&s), text);
    // What Gherkin would not understand is not written.
    s.app.replace_with("Nothing");
    s.app.search_for("Then");
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Reemplazar en 1 sitio");
    assert!(matches!(&s.app.message, Some((false, m)) if m.contains("dejarían de poder leerse")) && now(&s) == text, "{:?}", s.app.message);
}

/// A text of `Files` is not a document of TestComplete: it can be changed, whatever it has.
#[test]
fn a_plain_text_is_changed() {
    let mut s = Screen::new("plain");
    let file = s.dir.join("one.txt");
    std::fs::write(&file, "just a < text").unwrap();
    s.app.session.add_file(0, &file).unwrap();
    let kept = s.app.projects()[0].extras.iter().find(|x| x.kind == suite::ExtraKind::Files).unwrap().entries[0].file.clone().unwrap();
    s.app.save_all(None);
    s.app.session.open_script(&kept).unwrap();
    s.app.session.set_script(&kept, "another & one").unwrap();
    s.app.save_all(None);
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "another & one");
}

/// The window does not wait for what there is around: it is seen at once, and the rest comes later.
#[test]
fn what_is_around_comes_later() {
    use create_ui::{New, SLOW, Side};
    use lists_ui::Change;
    use openguitest_studio::session::near::{Near, Search};
    let mut s = Screen::new("around");
    let map = std::fs::read_to_string(s.dir.join("P/P.mds")).unwrap();
    for i in 0..40 {
        // Each one with its test, its map and the same map of the first one.
        let home = s.dir.join(format!("Q{i}"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join(format!("Q{i}.mds")), "<Root><children><child name=\"K\" key=\"{K}\" path=\"K.tcKDT\" /><child name=\"M\" key=\"{M}\" path=\"M.tcNM\" /><child name=\"N\" key=\"{N}\" path=\"..\\Q0\\M.tcNM\" /></children></Root>").unwrap();
        std::fs::write(home.join("K.tcKDT"), format!("<Root><children><child name=\"T{:02}\" key=\"{{T}}\" path=\"T.tcKDTest\" /><child name=\"Lost\" key=\"{{L}}\" path=\"L.tcKDTest\" /></children></Root>", 39 - i)).unwrap();
        std::fs::write(home.join("T.tcKDTest"), "").unwrap();
        std::fs::write(home.join("M.tcNM"), "").unwrap();
    }
    assert!(!map.is_empty());
    let look = |s: &Screen, what: Near| -> Search {
        let mut found = s.app.session.near(Some(0), what, vec![], || {});
        found.wait();
        found
    };
    // Each file once, in the same order whoever comes first, and only what is on the disk.
    let tests = look(&s, Near::Parts(ListKind::Keywords));
    assert_eq!(tests.all().iter().map(|x| x.0.clone()).collect::<Vec<_>>(), (0..40).map(|i| format!("T{i:02}")).collect::<Vec<_>>());
    let maps = look(&s, Near::Maps);
    assert_eq!(maps.all().len(), 40);
    assert!(maps.is_over() && look(&s, Near::Maps).all() == maps.all() && look(&s, Near::Programs).all().is_empty());
    // The first time that the window is painted nothing has come, and it says so.
    SLOW.set(true);
    s.app.change_list(&Node::Tests(0), Change::New);
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Ya existe");
    assert!(s.sees("Buscando") || s.sees("40 de 40"), "{:?}", s.texts);
    let finish = |s: &mut Screen, text: &str| {
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while !s.sees(text) {
            assert!(std::time::Instant::now() < limit, "«{text}» does not come: {:?}", s.texts);
            std::thread::sleep(std::time::Duration::from_millis(5));
            s.frame(vec![]);
        }
    };
    finish(&mut s, "40 de 40");
    assert!(s.sees("T00") && s.app.creating.as_ref().unwrap().side == Side::Old);
    // A new map is offered the folders of the others, that come while it is being made.
    (s.app.creating, s.app.asking) = (None, None);
    s.app.add(Node::Project(0), vec![New::Map], New::Map, Some(Side::New));
    let folders = |s: &Screen| if let Some(lists_ui::Asking::Map { folders, folder, .. }) = &s.app.asking { (folders.len(), folders[*folder].clone()) } else { panic!() };
    assert_eq!(folders(&s).0, 2, "those that are known");
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while folders(&s).0 < 42 {
        assert!(std::time::Instant::now() < limit, "{:?}", folders(&s));
        std::thread::sleep(std::time::Duration::from_millis(5));
        s.frame(vec![]);
    }
    assert_eq!(file_id(&folders(&s).1), file_id(&s.dir.join("P")));
    // To add a project it opens on those that there are and, when there is none, on a new one.
    (s.app.creating, s.app.asking) = (None, None);
    s.app.add(Node::Suite, vec![New::Project], New::Project, None);
    finish(&mut s, "40 de 40");
    (0..40).for_each(|i| std::fs::remove_dir_all(s.dir.join(format!("Q{i}"))).unwrap());
    (s.app.creating, s.app.asking) = (None, None);
    s.app.add(Node::Suite, vec![New::Project], New::Project, None);
    finish(&mut s, "Crear");
    assert!(s.app.creating.as_ref().unwrap().side == Side::New);
    SLOW.set(false);
}

/// With its file it is looked for in the rest of the suite and around too; without it, only in its project, that is the only one that loses it.
#[test]
fn who_uses_something_is_said_before_deleting_it() {
    use openguitest_studio::session::remove::Goes;
    let mut s = Screen::new("whouses");
    // `Near` is of another suite, and has a script of this project and a test that calls it. `Far` has nothing of it.
    let write = |s: &Screen, f: &str, text: &str| {
        let path = s.dir.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let list = |name: &str, key: &str, path: &str| format!("<Root><children><child name=\"{name}\" key=\"{key}\" path=\"{path}\" /></children></Root>");
    write(&s, "Near/Near.mds", "<Root><children><child name=\"Script\" key=\"{S}\" path=\"Script.tcScript\" /><child name=\"K\" key=\"{K}\" path=\"K.tcKDT\" /></children></Root>");
    write(&s, "Near/Script.tcScript", "<Root><children><child name=\"Tools\" key=\"{T}\" path=\"..\\P\\Script\\Tools.sd\" /><child name=\"Own\" key=\"{O}\" path=\"Own.sd\" /></children></Root>");
    write(&s, "Near/Own.sd", "uses Tools;\nprocedure A;\nbegin\n  Tools.Do;\nend;\n");
    write(&s, "Near/K.tcKDT", "<Root><children /></Root>");
    write(&s, "Far/Far.mds", &list("Script", "{S}", "None.tcScript"));
    write(&s, "S2/S2.pjs", &list("Near", "{N}", "..\\Near\\Near.mds"));
    write(&s, "S3/S3.pjs", &list("P", "{P}", "..\\P\\P.mds"));
    s.app.open_suite(&s.dir.join("S/S.pjs"));
    let i = s.app.projects()[0].scripts.iter().position(|x| x.name == "Tools").unwrap();
    let file = s.app.projects()[0].scripts[i].path.clone();
    let goes = Goes::Part(ListKind::Scripts, i);
    // Only its project; and with the file, the other one with its suite.
    let own = s.app.session.places_of(0, &goes, false);
    assert!(own.len() == 1 && own[0].own && own[0].uses.contains(&"More".to_string()), "{own:?}");
    let all = s.app.session.places_of(0, &goes, true);
    assert_eq!(all.iter().map(|x| (x.project.as_str(), x.own, x.here, x.suites.join(","))).collect::<Vec<_>>(), [("P", true, true, "S3".into()), ("Near", false, false, "S2".into())], "{all:?}");
    assert_eq!(all[1].uses, ["Own"]);
    // A test that another project runs: its plan is left with it.
    let first = s.app.projects()[0].keywords.iter().position(|k| k.name == "First").unwrap();
    let test = s.app.projects()[0].keywords[first].path.clone();
    let test = test.strip_prefix(&s.dir).unwrap().display().to_string();
    write(&s, "Runs/Runs.mds", "<Root><children><child name=\"K\" key=\"{K}\" path=\"K.tcKDT\" /></children><testItems><children><testItem name=\"One\" key=\"{I}\" enabled=\"True\" testMoniker=\"KDT\\{F}\" /></children></testItems></Root>");
    write(&s, "Runs/K.tcKDT", &list("First", "{F}", &format!("..\\{test}")));
    let all = s.app.session.places_of(0, &Goes::Test(first), true);
    assert!(all.iter().any(|x| x.project == "Runs" && x.uses == ["el plan de ejecución"]), "{all:?}");
    // The window grows with them, and nothing is done until it is said again.
    s.app.ask_to_remove(Node::Part(0, ListKind::Scripts, i));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Quitar Tools") && !s.sees("Se usa en"), "{:?}", s.texts);
    s.click("Eliminar también el archivo");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("su archivo va a la papelera") && !s.sees("sigue en el disco") && s.sees("Se usa en 2 sitios:") && s.sees("cercano, en Near") && s.sees("También en las suites: S2") && s.sees("Own") && s.app.projects()[0].scripts.len() > i, "{:?}", s.texts);
    s.click("Cancelar");
    s.frame(vec![]);
    assert_eq!((s.app.removing.is_none(), s.app.projects()[0].scripts[i].name.as_str(), s.app.session.can_undo()), (true, "Tools", false), "{:?}", s.app.message);
    // Said twice, it goes, although another one has it; undone before saving, it stays.
    for undone in [true, false] {
        s.app.ask_to_remove(Node::Part(0, ListKind::Scripts, i));
        s.frame(vec![]);
        s.frame(vec![]);
        s.click("Eliminar también el archivo");
        s.frame(vec![]);
        s.frame(vec![]);
        s.click("Eliminar de todas formas");
        s.frame(vec![]);
        assert!(!s.app.projects()[0].scripts.iter().any(|x| x.name == "Tools") && file.is_file(), "{:?}", s.app.message);
        if undone {
            s.app.travel(true);
        }
        s.app.save_all(None);
        assert_eq!(file.is_file(), undone, "{:?}", s.app.message);
    }
    // Nobody uses this one: once is enough, and a file of `Files` goes too.
    write(&s, "note.txt", "x");
    s.app.session.add_file(0, &s.dir.join("note.txt")).unwrap();
    s.app.save_all(None);
    let e = s.app.projects()[0].extras.iter().position(|x| x.kind == suite::ExtraKind::Files).unwrap();
    let kept = s.app.projects()[0].extras[e].entries[0].file.clone().unwrap();
    s.app.ask_to_remove(Node::Stored(0, e, 0));
    s.frame(vec![]);
    s.frame(vec![]);
    s.click("Eliminar también el archivo");
    s.frame(vec![]);
    s.frame(vec![]);
    s.app.save_all(None);
    assert!(!kept.exists() && s.dir.join("note.txt").is_file() && s.app.projects()[0].extras[e].entries.is_empty(), "{:?}", s.app.message);
    // The project itself: another suite has it. Its files are those of its folder.
    let files = s.app.session.files_of_goes(0, &Goes::Project);
    assert!(file_id(&files[0]) == file_id(&s.dir.join("P/P.mds")) && files.iter().all(|f| file_id(f).starts_with(file_id(&s.dir.join("P")))), "{files:?}");
    s.app.ask_to_remove(Node::Project(0));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Se quita de la suite") && s.sees("Eliminar también sus archivos"), "{:?}", s.texts);
    s.click("Eliminar también sus archivos");
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("También en las suites: S3"), "{:?}", s.texts);
    s.click("Cancelar");
    s.frame(vec![]);
    // An entry of the plan has no file of its own, and nobody to ask for it: once is enough.
    let entries = s.app.projects()[0].items.len();
    s.app.ask_to_remove(Node::Item(0, vec![0]));
    s.frame(vec![]);
    s.frame(vec![]);
    assert!(s.sees("Lo que ejecuta sigue en el proyecto") && !s.sees("Eliminar también"), "{:?}", s.texts);
    s.click("Quitar");
    s.frame(vec![]);
    assert!(s.app.removing.is_none() && s.app.projects()[0].items.len() == entries - 1, "{:?}", s.app.message);
}

/// What goes in a list of the project is not made here, but the list is: empty, in the folder that is chosen.
#[test]
fn the_lists_of_a_project_are_made_empty() {
    use create_ui::{New, Side};
    let mut s = Screen::new("lists");
    let project = s.app.session.create_project_in(None, "Js", None, Some(openguitest_studio::languages::Language::JavaScript)).unwrap();
    let p = s.app.projects().iter().position(|x| file_id(&x.path) == file_id(&project)).unwrap();
    s.app.save_all(None);
    // Without its programs, to make them.
    if let Some(e) = s.app.projects()[p].extras.iter().position(|x| x.kind == suite::ExtraKind::Apps) {
        let list = s.app.projects()[p].extras[e].path.clone();
        s.app.session.remove_whole(p, &list, true).unwrap();
        s.app.save_all(None);
    }
    let open = |s: &mut Screen, kind: New, side: Option<Side>| {
        let kinds = s.app.new_in(&Node::Project(p));
        s.app.add(Node::Project(p), kinds, kind, side);
        s.frame(vec![]);
        s.frame(vec![]);
    };
    let entries = |s: &Screen, kind: suite::ExtraKind| s.app.projects()[p].extras.iter().find(|x| x.kind == kind).map(|x| x.entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>());
    // Each one empty, with one step back, and it is there after reading it again.
    for kind in [New::App, New::Region, New::File, New::Xml, New::Db, New::Object, New::Events, New::Scenarios, New::Images] {
        let (name, extra) = kind.list().unwrap();
        open(&mut s, kind, None);
        assert!(s.app.creating.as_ref().unwrap().side == Side::New && entries(&s, extra).is_none(), "{name}");
        assert!(s.sees("Carpeta del archivo") || kind == New::Db, "{name}");
        assert_eq!(s.sees("Ya existe"), !matches!(kind, New::Db | New::Events | New::Scenarios | New::Images), "{name}");
        s.click("Crear");
        s.frame(vec![]);
        s.frame(vec![]);
        assert_eq!(entries(&s, extra), Some(vec![]), "{name}: {:?} {:?}", s.app.message, s.app.asking.is_some());
        // It is seen at once, to fill it.
        assert!(matches!(s.app.chosen, Some(Chosen::Extra(q, e)) if q == p && s.app.projects()[p].extras[e].kind == extra) && s.app.creating.is_none(), "{name}");
        s.app.travel(true);
        assert_eq!(entries(&s, extra), None, "{name}");
        s.app.travel(false);
        s.app.save_all(None);
        let read = openguitest_studio::suite::Project::load(&project, true);
        assert!(read.problems.is_empty() && read.extras.iter().any(|x| x.kind == extra && x.entries.is_empty() && x.path.is_file()), "{name}: {:?}", read.problems);
    }
    // There is only one of these; and the others open on what there is around.
    let kinds = s.app.new_in(&Node::Project(p));
    assert!(!kinds.contains(&New::Events) && !kinds.contains(&New::Images));
    // Of the scenarios, a file in the list that is already there, also from its own "+".
    let e = s.app.projects()[p].extras.iter().position(|x| x.kind == suite::ExtraKind::Scenarios).unwrap();
    assert!(s.app.new_in(&Node::Extra(p, e)) == [New::Scenarios]);
    for (n, name) in ["Feature1", "Feature2"].into_iter().enumerate() {
        open(&mut s, New::Scenarios, None);
        assert!(!s.sees("Carpeta del archivo") && s.app.asking.as_ref().unwrap().name() == name, "{:?}", s.texts);
        s.click("Crear");
        s.frame(vec![]);
        assert_eq!(entries(&s, suite::ExtraKind::Scenarios).unwrap().get(n).map(String::as_str), Some(name), "{:?}", s.app.message);
        assert!(s.app.chosen == Some(Chosen::Extra(p, e)) && s.app.stored_at == Some((p, e, n)));
    }
    s.app.travel(true);
    assert_eq!(entries(&s, suite::ExtraKind::Scenarios).unwrap(), ["Feature1"]);
    // One that is on the disk is not offered, and what was typed for another kind goes on.
    std::fs::write(s.app.projects()[p].extras[e].path.with_file_name("Feature2.feature"), "").unwrap();
    open(&mut s, New::Scenarios, None);
    assert_eq!(s.app.asking.as_ref().unwrap().name(), "Feature3");
    open(&mut s, New::Test, None);
    s.frame(vec![Event::Text("Login".into())]);
    s.click("Scenarios");
    s.frame(vec![]);
    assert!(matches!(&s.app.asking, Some(lists_ui::Asking::Feature { name, .. }) if name == "Login"), "{:?}", s.texts);
    (s.app.creating, s.app.asking) = (None, None);
    // With its list there is nothing new to make: the calculator is added from the disk, and it is called as its file.
    open(&mut s, New::App, None);
    assert!(s.app.creating.as_ref().unwrap().side == Side::Old && !s.sees("Nuevo") && s.sees("Elegir del disco…"), "{:?}", s.texts);
    let calc = s.dir.join("7 calc.exe");
    std::fs::write(&calc, "").unwrap();
    s.frame(vec![Event::Text(calc.display().to_string())]);
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert_eq!(entries(&s, suite::ExtraKind::Apps), Some(vec!["App_7_calc".to_string()]), "{:?}", s.app.message);
    // The folder can be another one, that has to be whole and without another list.
    let kind = suite::ExtraKind::Apps;
    let list = s.app.projects()[p].extras.iter().find(|x| x.kind == kind).unwrap().path.clone();
    s.app.session.remove_whole(p, &list, false).unwrap();
    for wrong in ["loose".to_string(), r"C:\AC:\B".into(), calc.display().to_string()] {
        assert!(s.app.session.create_extra(p, kind, Some(std::path::Path::new(&wrong))).unwrap_err().contains("ruta completa"), "{wrong}");
    }
    assert!(s.app.session.create_extra(p, kind, list.parent()).unwrap_err().contains("ya existe"));
    open(&mut s, New::App, None);
    let far = s.dir.join("Shared programs");
    let Some(lists_ui::Asking::Kept { folder, .. }) = &mut s.app.asking else { panic!() };
    assert!(folder.ends_with("TestedApps_2"), "{folder}");
    *folder = far.display().to_string();
    s.click("Crear");
    s.frame(vec![]);
    s.app.save_all(None);
    assert!(far.join("TestedApps.tcTAs").is_file() && entries(&s, kind) == Some(vec![]) && std::fs::read_to_string(&project).unwrap().contains("Shared programs"), "{:?}", s.app.message);
    // From what already exists to something that is only made: it is seen as that.
    open(&mut s, New::File, Some(Side::Old));
    s.click("DB Table");
    s.frame(vec![]);
    assert!(s.app.creating.as_ref().unwrap().side == Side::New && !s.sees("Elegir del disco…"), "{:?}", s.texts);
}

/// `Call Object Method`: the object, what it has and its parameters, as TestComplete says them; and the memory of a process in a file.
#[test]
fn a_method_of_an_object_is_called() {
    let mut s = Screen::new("calls");
    s.click("First");
    s.app.step = Some(vec![0]);
    s.app.run(&s.ctx.clone(), steps_ui::Action::Add("call"));
    s.frame(vec![]);
    s.frame(vec![]);
    let (file, path) = (s.app.test.clone().unwrap().0, s.app.step.clone().unwrap());
    let step = |s: &Screen| s.app.session.test(&file).unwrap().step(&path).unwrap().clone();
    let of = |s: &Screen| {
        let now = step(s);
        let Kind::Action { method, property, call: true } = now.kind else { panic!("{:?}", now.kind) };
        (now.fields.iter().find(|f| f.name == "Object").unwrap().value.clone(), method, property, now.fields[now.arguments].iter().map(|f| f.name.clone()).collect::<Vec<_>>())
    };
    assert_eq!(of(&s), ("aqDateTime".into(), "Today".into(), false, vec![]));
    assert!(s.sees("Call Object Method") && s.sees("aqDateTime"), "{:?}", s.texts);
    // Another method of it, with its parameters; what both take stays.
    choose_in(&mut s, "Today", "AddDays (InputDate, Days)");
    assert_eq!(of(&s), ("aqDateTime".into(), "AddDays".into(), false, vec!["InputDate".into(), "Days".into()]));
    let days = step(&s).fields.iter().position(|f| f.name == "InputDate").unwrap();
    s.app.session.assign(&Place::Step(file.clone(), path.clone(), days), openguitest_studio::keyword::Source::Code, "aqDateTime.Today()").unwrap();
    let kept = step(&s).fields[days].value.clone();
    choose_in(&mut s, "AddDays", "AddHours (InputDate, Hours)");
    assert!(of(&s).3 == ["InputDate", "Hours"] && step(&s).fields[days].value == kept, "{:?}", step(&s));
    // Another object: the same method when it has it, and otherwise its first one. It is one step back.
    s.app.session.set_call(&file, &path, Some("aqConvert"), None).unwrap();
    assert_eq!((of(&s).0, of(&s).1), ("aqConvert".into(), "CurrencyToFormatStr".into()));
    s.app.travel(true);
    assert_eq!((of(&s).0, of(&s).1), ("aqDateTime".into(), "AddHours".into()));
    // A property is only asked for. What it does not have, no.
    s.app.session.set_call(&file, &path, Some("Log"), Some("ErrCount")).unwrap();
    assert_eq!(of(&s), ("Log".into(), "ErrCount".into(), false, vec![]));
    assert!(s.app.session.set_call(&file, &path, None, Some("Today")).unwrap_err().contains("Log"));
    // Of what is not known, what every control has; and a process has its own.
    s.app.session.set_call(&file, &path, Some("Aliases.My"), None).unwrap();
    s.frame(vec![]);
    s.app.session.set_call(&file, &path, None, Some("WaitProperty")).unwrap();
    s.frame(vec![]);
    // The list of those of the scripts does not say again an object that it does not have.
    assert!(s.sees("Uno de los de scripts: aqDateTime, Log…"), "{:?}", s.texts);
    assert_eq!(of(&s), ("Aliases.My".into(), "WaitProperty".into(), false, vec!["PropertyName".into(), "PropertyValue".into(), "WaitTime".into()]));
    s.app.session.set_call(&file, &path, Some("Sys.Process(\"My\")"), Some("SaveDumpToFile")).unwrap();
    assert_eq!(of(&s).3, ["FileName", "FullMemory"]);
    // The same, from the step of a process.
    s.app.session.insert_steps(&file, &[], 0, &openguitest_studio::steps::of_process("My", "Close").unwrap()).unwrap();
    let path = vec![0];
    s.app.session.set_process_action(&file, &path, "SaveDumpToFile").unwrap();
    let now = s.app.session.test(&file).unwrap().step(&path).unwrap().clone();
    assert!(matches!(&now.kind, Kind::Process { action, .. } if action == "SaveDumpToFile") && now.fields[now.arguments.clone()].iter().map(|f| (f.name.as_str(), f.value.as_str())).eq([("FileName", ""), ("FullMemory", "False")]), "{now:?}");
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("{CAAA7522-FB54-4521-BF2F-29D327FC9341}") && text.contains(r#"Action="SaveDumpToFile" Process="#), "{text}");
}

/// An agent of AI, in its thread, while the window goes on: what it asks for is done in it.
#[test]
fn an_agent_works_in_the_window() {
    use openguitest_studio::agents;
    use serde_json::json;
    let mut s = Screen::new("agents");
    let given = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let heard = given.clone();
    let _status = fake_runner(&mut s, move |mut r| {
        *heard.lock().unwrap() = r.rest.clone();
        writeln!(r.talk.output, "── (1/1) P · First").unwrap();
        std::fs::write(r.results.join("junit.xml"), "<t><testcase classname=\"S.P\" name=\"Group / First\" time=\"1\"/></t>").unwrap();
        0
    });
    let wire = s.app.wire(&s.ctx.clone());
    let ask = |s: &mut Screen, tool: &str, given: serde_json::Value| {
        let (wire, line) = (wire.clone(), json!({"tool": tool, "arguments": given}).to_string());
        let asked = std::thread::spawn(move || agents::answer(&wire, &line));
        for _ in patience() {
            // Also when it is hidden.
            s.app.follow_agents(&s.ctx.clone());
            s.frame(vec![]);
            if asked.is_finished() {
                break;
            }
        }
        let said = asked.join().unwrap();
        (said["isError"] == true, said["content"][0]["text"].as_str().unwrap().to_string())
    };
    // By itself it only reads.
    let (wrong, said) = ask(&mut s, "run", json!({}));
    assert!(wrong && said.contains("not allowed"), "{said}");
    s.app.session.settings.agents.run = true;
    // It goes to a test, and says what is in front.
    assert_eq!(ask(&mut s, "show", json!({"name": "First", "step": "0"})), (false, "First is in front, with the step 0 chosen.".into()));
    assert_eq!(s.app.step, Some(vec![0]));
    assert!(s.sees("Agente: Enseñar algo en Studio"), "{:?}", s.texts);
    assert!(ask(&mut s, "show", json!({"name": "First", "step": "9"})).0 && ask(&mut s, "show", json!({"name": "Nobody"})).0);
    // It sees what is not saved, and does not run without it.
    let place = Place::Step(s.app.test.clone().unwrap().0, vec![0], 0);
    s.app.session.set(&place, "3000").unwrap();
    let (_, said) = ask(&mut s, "read_test", json!({"test": "First"}));
    assert!(said.contains("3 s"), "{said}");
    ask(&mut s, "show", json!({"name": "First", "step": "0"}));
    let (_, said) = ask(&mut s, "studio", json!({}));
    assert!(said.contains("In front: the test First, with the step 0 chosen") && said.contains("Not saved: "), "{said}");
    let (wrong, said) = ask(&mut s, "run", json!({}));
    assert!(wrong && said.contains("unsaved changes"), "{said}");
    s.app.session.save_all().unwrap();
    // It runs here, with its options, without what was marked to stop.
    let (wrong, said) = ask(&mut s, "run", json!({"tests": ["First"], "wait": 50}));
    assert!(!wrong && said.contains("has ended, without errors") && said.contains("P · Group / First: right"), "{said}");
    assert!(given.lock().unwrap().join(" ").ends_with("--project P --exact Group / First --keep-map --no-retry"), "{given:?}");
    assert!(s.app.low() == Some(low_ui::Low::Run) && ask(&mut s, "run_stop", json!({})).0);
    // What it changes is seen at once, with its step, and only its own is undone and saved.
    s.app.session.settings.agents.edit = true;
    let (wrong, said) = ask(&mut s, "add_steps", json!({"test": "First", "steps": [{"kind": "comment", "description": "From an agent"}, {"kind": "delay"}]}));
    assert!(!wrong && said.contains("the person does it"), "{said}");
    assert!(s.sees("From an agent") && s.app.step == Some(vec![1]), "{:?}", s.texts);
    assert!(!ask(&mut s, "undo", json!({})).0 && !s.sees("From an agent"));
    ask(&mut s, "add_steps", json!({"test": "First", "steps": [{"kind": "delay"}]}));
    s.app.session.set(&place, "4000").unwrap();
    assert!(ask(&mut s, "undo", json!({})).1.contains("not of an agent"));
    s.app.session.settings.agents.save = true;
    let script = s.app.session.suite.as_ref().unwrap().projects[0].scripts[0].path.clone();
    s.app.session.open_script(&script).unwrap();
    let text = s.app.session.script(&script).unwrap();
    s.app.session.set_script(&script, &format!("{text}\n// mine\n")).unwrap();
    let (wrong, said) = ask(&mut s, "save", json!({}));
    assert!(wrong && said.contains("the person has something that is not saved"), "{said}");
    s.app.session.undo();
    assert!(ask(&mut s, "save", json!({})).1.contains("First.tcKDTest") && s.app.session.modified().is_empty());
    // Where it can only read, nothing changes.
    s.app.session.settings.agents.read_folders = vec![s.dir.join("P")];
    let (wrong, said) = ask(&mut s, "add_steps", json!({"test": "First", "steps": [{"kind": "delay"}]}));
    assert!(wrong && said.contains("only read") && s.app.session.modified().is_empty(), "{said}");
}

/// Studio is opened again: this window takes what was going to be opened in the other one.
#[test]
fn another_window_gives_way_to_this_one() {
    let mut s = Screen::new("only-window");
    let ctx = s.ctx.clone();
    let suite = s.dir.join("S/S.pjs");
    let other = s.dir.join("S/Other.pjs");
    std::fs::copy(&suite, &other).unwrap();
    let wanted = |file: Option<&PathBuf>, test: Option<&str>| Wanted { file: file.cloned(), test: test.map(Into::into), step: test.map(|_| 1) };
    // The same suite goes on as it was, with what is not saved, and its step is chosen.
    s.app.go_to("First", None);
    let place = Place::Step(s.app.test.clone().unwrap().0, vec![0], 0);
    s.app.session.set(&place, "3000").unwrap();
    s.app.step = None;
    assert!(s.app.take_from_another(&ctx, wanted(Some(&suite), Some("First"))));
    s.frame(vec![]);
    assert!(s.orders.contains(&egui::ViewportCommand::Focus) && s.app.step == Some(vec![0]) && !s.app.session.modified().is_empty());
    // Another one does not lose it: it is asked.
    assert!(s.app.take_from_another(&ctx, wanted(Some(&other), None)));
    wait_for(&mut s, "Hay cambios sin guardar");
    assert_eq!(s.app.session.suite.as_ref().unwrap().path, suite);
    // A window takes its size in its first frames.
    (0..4).for_each(|_| s.frame(vec![]));
    s.click("Descartar los cambios");
    s.frame(vec![]);
    assert_eq!(s.app.session.suite.as_ref().unwrap().path, other);
    // One that is closing, as when a later version takes its place, does not take anything.
    s.app.leaving = true;
    assert!(!s.app.take_from_another(&ctx, wanted(None, None)));
}

/// The file of `Objects` that a control would have, as the runner gives it, with other values.
const STORED: &str = include_str!("../../formats/tests/fixture/Box.tcObject");

fn answered(q: &Json, text: &str) -> Option<Told> {
    use openguitest_studio::objects::{STORED as MODE, from_text, written};
    (q["do"] == "store").then(|| {
        assert_eq!(q["object"], 12);
        let mut k = from_text(&STORED.replace("kind=\"3\" selected=\"True\" basic=\"False\" value=\"1\"", &format!("kind=\"3\" selected=\"True\" basic=\"False\" value=\"{text}\""))).unwrap();
        if q["inside"] != true {
            k.children.clear();
        }
        Told::Ok(serde_json::json!({ "file": written(&k, MODE) }).to_string())
    })
}

/// A control of the open application is kept from the inspector, with what is chosen of it, in a project that had no objects; it is seen, changed, named in another way, brought
/// up to date and taken out, and all of it is undone.
#[test]
fn an_object_of_the_application_is_stored() {
    let mut s = Screen::new("storeobject");
    let before = everything(&s.dir);
    s.app.inspect_for_tests(|| inspector(true, |q, _| answered(q, "1")));
    s.click("First");
    s.click("Inspector");
    s.frame(vec![]);
    wait_for(&mut s, "FormA   TFormA");
    s.app.point_for_tests(1, 1);
    wait_for(&mut s, "Store Object…");
    s.click("Store Object…");
    wait_for(&mut s, "Con lo que tiene dentro");
    (0..3).for_each(|_| s.frame(vec![]));
    assert!(s.sees("1 control, 3 propiedades comparadas") && s.app.storing_for_tests().unwrap().0 == "amount", "{:?}", s.texts);
    // One of its properties is left out; it stays so when what is inside comes too.
    s.click("Visible");
    s.frame(vec![]);
    s.click("Con lo que tiene dentro");
    wait_for(&mut s, "3 controles, 10 propiedades comparadas");
    // A name that is something else for the scripts.
    s.write("amount", "Save");
    s.click("Guardar");
    s.frame(vec![]);
    assert!(s.sees("Save es algo que hace Objects en los scripts"), "{:?}", s.texts);
    s.write("Save", "box");
    s.click("Guardar");
    s.frame(vec![]);
    assert!(s.app.storing_for_tests().is_none() && s.app.inspector_message().is_some_and(|m| m.contains("box está en Stores > Objects de P")), "{:?} {:?} {:?}", s.app.inspector_message(), s.app.storing_for_tests().map(|k| k.0.clone()), s.texts);
    let (list, one) = (s.dir.join("P/Stores/Objects.tcObjects"), s.dir.join("P/Stores/Objects/box.tcObject"));
    assert!(!one.exists());
    s.key(Key::S, Modifiers::CTRL);
    let kept = std::fs::read_to_string(&one).unwrap();
    // As TestComplete, but for what was left out, that is not in the file.
    let gone = "\t\t\t\t<property name=\"Visible\" type=\"3\" kind=\"0\" selected=\"True\" basic=\"False\" value=\"True\" />\r\n";
    assert_eq!(kept, STORED.replacen(gone, "", 1));
    let text = std::fs::read_to_string(&list).unwrap();
    assert!(text.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{30501691-969F-4007-923F-BA4459E51E6A}\" version=\"15.0\">\r\n\t<children>\r\n\t\t<child name=\"box\" key=\"{") && text.contains("<data signature=\"{5EFCFFBB-0DF6-45A2-ADB2-4FD0BF2A280B}\" version=\"15.0\" caption=\"box\" ID=\"{") && text.contains("FileName=\"Objects\\box.tcObject\" Update=\"False\" />"), "{text}");
    let project = openguitest_studio::suite::Project::load(&s.dir.join("P/P.mds"), true);
    assert!(project.problems.is_empty() && project.extras.iter().any(|x| x.kind == suite::ExtraKind::Objects && x.entries[0].file.as_deref() == Some(&one)), "{:?}", project.problems);
    // In its place in the project, with what it has.
    let e = s.app.projects()[0].extras.iter().position(|x| x.kind == suite::ExtraKind::Objects).unwrap();
    s.app.choose(Chosen::Extra(0, e));
    s.app.see_stored(0, e, 0);
    (0..3).for_each(|_| s.frame(vec![]));
    assert!(s.sees("WinFormsObject(\"UpDownEdit\", \"\")") && s.sees("WndCaption") && !s.sees("wText"), "{:?}", s.texts);
    let now = |s: &Screen| s.app.session.object(&one).unwrap();
    s.click("Enabled");
    s.frame(vec![]);
    assert!(!now(&s).properties[0].selected && s.app.session.is_modified(&one), "{:?}", s.app.message);
    // What is looked for is seen although its control is folded, and its value is changed by hand.
    s.click("Buscar una propiedad o un valor");
    s.frame(vec![Event::Text("wtext".into())]);
    s.frame(vec![]);
    assert!(s.sees("wText") && !s.sees("wSelection"), "{:?}", s.texts);
    s.write("1", "2");
    s.key(Key::Enter, Modifiers::NONE);
    s.frame(vec![]);
    assert_eq!(now(&s).children[1].properties[4].value, "2");
    // Another name, that its file does not follow; and never one that is something else, or that is taken.
    s.app.session.set(&Place::App(list.clone(), 0, 0), "amount").unwrap();
    assert!(s.app.session.set(&Place::App(list.clone(), 0, 0), "check it").is_err() && s.app.session.set(&Place::App(list.clone(), 0, 0), "Update").is_err());
    assert!(s.app.session.text_for_tests(&list).unwrap().contains("name=\"amount\"") && s.app.session.text_for_tests(&list).unwrap().contains(r"Objects\box.tcObject"));
    // Its control, chosen in the inspector, has its values now: what is compared stays as it was.
    s.app.objects.again = Some((one.clone(), "amount".into()));
    s.app.choose(Chosen::Live);
    s.frame(vec![]);
    wait_for(&mut s, "FormA   TFormA");
    s.app.point_for_tests(1, 1);
    wait_for(&mut s, "Actualizar amount");
    s.click("Actualizar amount");
    wait_for(&mut s, "amount actualizado: 1 valor cambia");
    assert!(now(&s).children[1].properties[4].value == "1" && !now(&s).properties[0].selected && s.app.objects.again.is_none());
    // Out of the project with its file, and back.
    s.app.session.take_out(0, &openguitest_studio::session::remove::Goes::Entry(e, 0), true).unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    assert!(!std::fs::read_to_string(&list).unwrap().contains("amount"));
    while s.app.session.can_undo() {
        s.key(Key::Z, Modifiers::CTRL);
    }
    s.key(Key::S, Modifiers::CTRL);
    assert!(!list.exists() && !s.app.projects()[0].extras.iter().any(|x| x.kind == suite::ExtraKind::Objects));
    let _ = std::fs::remove_file(&one);
    let left = everything(&s.dir);
    assert_eq!(left, before);
}

/// Who names each one, what is missing, and a file that comes from another project.
#[test]
fn the_objects_that_are_missing_are_said() {
    let mut s = Screen::new("lostobjects");
    let file = s.dir.join("other.tcObject");
    std::fs::write(&file, STORED).unwrap();
    std::fs::write(s.dir.join("bad.tcObject"), STORED.replace("version=\"2\"", "version=\"7\"")).unwrap();
    assert!(s.app.session.add_object_file(0, &s.dir.join("bad.tcObject")).unwrap_err().contains("bad.tcObject"));
    let (list, name) = s.app.session.add_object_file(0, &file).unwrap();
    assert_eq!(name, "other");
    let script = s.app.projects()[0].scripts[0].path.clone();
    s.app.session.open_script(&script).unwrap();
    let text = s.app.session.script(&script).unwrap().to_string();
    let new = format!("{text}\nprocedure Compared;\nbegin\n  Objects.other.Check(Sys); Objects.nobody.Check(Sys);\nend;\n");
    let line = new.lines().position(|l| l.contains("Objects.nobody")).unwrap() + 1;
    s.app.session.set_script(&script, &new).unwrap();
    s.app.session.save_all().map_err(|_| "not saved").unwrap();
    assert_eq!(s.app.session.uses_of_objects(0, &["other", "nobody", "none"]).iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 0]);
    let said = |s: &Screen| s.app.session.troubles().into_iter().flat_map(|x| x.troubles.into_iter().map(move |t| (x.name.clone(), t.spot, t.text))).collect::<Vec<_>>();
    let all = said(&s);
    assert!(all.iter().any(|t| t.1 == openguitest_studio::search::Spot::Line(line) && t.2.contains("nobody")) && !all.iter().any(|t| t.2.contains("other")), "{line} {all:?}");
    // Its name is not changed while a script says it.
    assert!(s.app.session.set(&Place::App(list.clone(), 0, 0), "another").unwrap_err().contains("other"));
    std::fs::write(s.dir.join("P/Stores/Objects/other.tcObject"), "<Root />").unwrap();
    let all = said(&s);
    assert!(all.iter().any(|t| t.0 == "Objects" && t.2.contains("other")), "{all:?}");
    std::fs::remove_file(s.dir.join("P/Stores/Objects/other.tcObject")).unwrap();
    assert!(said(&s).iter().any(|t| t.0 == "Objects" && t.2.contains("other")));
}

/// The program closes while a control is read: it can be stored later, and nobody waits for ever. With another program open, the same.
#[test]
fn a_program_that_closes_does_not_leave_storing_half_way() {
    fn closes(q: &Json, _: &mut Memory) -> Option<Told> {
        (q["do"] == "store").then_some(Told::Gone)
    }
    for second in [false, true] {
        let mut s = Screen::new("storeclosed");
        s.app.inspect_for_tests(|| inspector(true, closes));
        if second {
            s.app.second_for_tests("Tool", || inspector(true, |_, _| None));
        }
        s.click("First");
        s.click("Inspector");
        s.frame(vec![]);
        wait_for(&mut s, "FormA   TFormA");
        s.app.point_for_tests(1, 1);
        wait_for(&mut s, "Store Object…");
        s.click("Store Object…");
        for _ in patience() {
            s.frame(vec![]);
            if !s.app.objects.is_reading() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!s.app.objects.is_reading() && s.app.storing_for_tests().is_none(), "{second}");
    }
}

/// What is chosen and typed stays when what a control has inside is brought, left out and brought again.
#[test]
fn what_is_inside_does_not_lose_what_was_chosen() {
    use openguitest_studio::objects::{Kept, from_text};
    let whole = from_text(STORED).unwrap();
    let alone = Kept { children: vec![], ..whole.clone() };
    let mut s = Screen::new("storecarry");
    let text = |k: &Kept| openguitest_studio::objects::written(k, openguitest_studio::objects::STORED);
    s.app.storing_starts_for_tests(12, &text(&alone));
    let k = s.app.storing_kept_for_tests();
    (k.properties[1].selected, k.properties[2].value) = (false, "typed".into());
    let turn = |s: &mut Screen, inside: bool, k: &Kept| {
        s.app.storing_again_for_tests(inside);
        s.app.object_read(12, &text(k));
    };
    turn(&mut s, true, &whole);
    let k = s.app.storing_kept_for_tests();
    assert!(!k.properties[1].selected && k.properties[2].value == "typed" && k.children.len() == 2);
    (k.children[1].properties[4].value, k.children[0].selected) = ("mine".into(), false);
    turn(&mut s, false, &alone);
    assert!(s.app.storing_kept_for_tests().children.is_empty());
    // What has not been touched is that of now.
    let mut now = whole.clone();
    now.children[1].properties[2].value = "9".into();
    turn(&mut s, true, &now);
    let k = s.app.storing_kept_for_tests();
    assert_eq!((k.properties[2].value.as_str(), k.children[0].selected, k.children[1].properties[4].value.as_str(), k.children[1].properties[2].value.as_str()), ("typed", false, "mine", "9"));
}

/// A file called as something that `Objects` does has another name in the project.
#[test]
fn an_object_of_a_file_has_a_name_that_can_be_used() {
    let mut s = Screen::new("objectname");
    let file = s.dir.join("Save.tcObject");
    std::fs::write(&file, STORED).unwrap();
    assert_eq!(s.app.session.add_object_file(0, &file).unwrap().1, "Object_Save");
}
