#![windows_subsystem = "windows"]
// The program is called as the product.
#![allow(non_snake_case)]

#[macro_use]
extern crate openguitest_formats;

mod files;
mod graphics;
mod splash;
mod theme;
mod plain;
mod ui;

use eframe::egui::ViewportBuilder;
use openguitest_studio::lang;
use openguitest_studio::settings::{Recent, Settings, order};

/// A size that fits in the screen: one that was left nearly as big as it would have a part of the window out of it.
fn fitting(size: [f32; 2]) -> [f32; 2] {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
    let mut area = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // Without knowing it, as it was.
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0) } == 0 {
        return size;
    }
    let scale = unsafe { GetDpiForSystem() }.max(96) as f32 / 96.0;
    // Windows puts a new one some way from the corner.
    let most = [(area.right - area.left) as f32 / scale - 110.0, (area.bottom - area.top) as f32 / scale - 130.0];
    [size[0].min(most[0]).max(820.0), size[1].min(most[1]).max(480.0)]
}

fn main() {
    // OpenGUITestStudio.exe [--key=value]... [suite.pjs [test [step]]], with the keys of its file.
    // With --version nothing is opened: build.ps1 calls it so that the antivirus of Windows looks at the new program before anybody waits for it.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        return;
    }
    // What an agent has to know before Studio is opened: OpenGUITestMcp.exe asks for it when the agent begins, that may never need it.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--agents") {
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), "{}", openguitest_studio::agents::about());
        return;
    }
    let args = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned());
    if let Some(folder) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("lang"))) {
        lang::load(&folder);
    }
    // What the version of before left. The first times it may be still open.
    if let Some(folder) = std::env::current_exe().ok().and_then(|e| e.parent().map(Into::<std::path::PathBuf>::into)) {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(5));
            openguitest_studio::install::clean(&folder);
        });
    }
    // That of Windows, for what goes wrong before knowing which one is chosen.
    Recent::default().speak();
    let (order, args, wrong) = match order(args) {
        Ok((order, rest)) => (order, rest, None),
        Err(e) => (vec![], vec![], Some(e)),
    };
    let settings = Settings::load(order.clone());
    let mut args = args.into_iter();
    let first = args.next();
    let empty = first.as_ref().is_some_and(|f| f == "-");
    let given = first.is_some() && !empty;
    let open = first.filter(|_| !empty).map(Into::into).or_else(|| settings.open.clone());
    let test = args.next();
    let step = args.next().and_then(|n| n.parse().ok());
    // For the captures of `tools\window.ps1`: it does not take the focus from anyone.
    let background = std::env::var_os("OPENGUITEST_STUDIO_BACKGROUND").is_some();
    // There is only one window: the one that is open takes what this one was going to open.
    let wanted = ui::Wanted { file: open.clone().filter(|_| given).map(|f| std::path::absolute(&f).unwrap_or(f)), test: test.clone(), step };
    let window = if background { None } else {
        match ui::only_window(&wanted) {
            Some(w) => w,
            None => return,
        }
    };
    let mut recent = Recent::load(Settings::file().unwrap_or_default(), order, !background);
    if background {
        // Nor asks anything outside.
        recent.checked = Some(openguitest_studio::updates::today());
    }
    recent.speak();
    if let Some(suite) = open.as_ref().or_else(|| recent.suites.first().filter(|_| !empty)).filter(|f| openguitest_studio::suite::has_extension(f, "pjs")) {
        openguitest_studio::session::read_before(suite);
    }
    // The window that says that it is opening is only seen when it is asked for: Studio opens in less than half a second.
    if std::env::var_os("OPENGUITEST_STUDIO_SPLASH").is_some() {
        let first = open.as_ref().or_else(|| recent.suites.first().filter(|_| !empty)).and_then(|f| f.file_stem()).map(|n| n.to_string_lossy().into_owned());
        let about = first.map_or_else(|| t!("Opening…").to_string(), |n| tf!("Opening {}…", n));
        splash::show("OpenGUITest Studio", &about, recent.light.unwrap_or_else(openguitest_studio::settings::windows_is_light), include_bytes!("../icon.png"));
    }
    let graphics = settings.graphics.clone();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(ui::TITLE)
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../icon.png")).unwrap_or_default())
            .with_inner_size(fitting(recent.size.unwrap_or([1400.0, 820.0])))
            .with_maximized(recent.maximized && !background)
            .with_min_inner_size([820.0, 480.0])
            .with_active(!background),
        ..Default::default()
    };
    let start = move |cc: &eframe::CreationContext| {
        let mut studio = ui::Studio::new(&cc.egui_ctx, settings, open);
        // `-` begins without a suite, for the captures.
        if !empty {
            studio.remember_from(recent);
        }
        if let Some(test) = test {
            studio.go_to(&test, step);
        }
        if let Some(wrong) = wrong {
            studio.complain(wrong);
        }
        if std::env::var_os("OPENGUITEST_STUDIO_RUN").is_some() {
            studio.show_run();
        }
        if std::env::var_os("OPENGUITEST_STUDIO_STEP").is_some() {
            studio.run_step_by_step();
        }
        if let Ok(comments) = std::env::var("OPENGUITEST_STUDIO_RECORD") {
            studio.record_now(&cc.egui_ctx, &comments);
        }
        if std::env::var_os("OPENGUITEST_STUDIO_ADD").is_some() {
            studio.pick_step(&cc.egui_ctx);
        }
        if let Ok(text) = std::env::var("OPENGUITEST_STUDIO_SEARCH") {
            studio.search_for(&text);
            studio.next_hit(1);
            if let Ok(with) = std::env::var("OPENGUITEST_STUDIO_REPLACE") {
                studio.replace_with(&with);
            }
        }
        if std::env::var_os("OPENGUITEST_STUDIO_PROBLEMS").is_some() {
            studio.toggle_health();
        }
        if let Ok(name) = std::env::var("OPENGUITEST_STUDIO_WINDOW") {
            studio.show_window(&name);
        }
        if let Ok(side) = std::env::var("OPENGUITEST_STUDIO_SIDE") {
            studio.show_side(&side);
        }
        if let Some(folder) = std::env::var_os("OPENGUITEST_STUDIO_LOG") {
            studio.open_log(folder.as_ref());
            if let Ok(what) = std::env::var("OPENGUITEST_STUDIO_LOG_ERROR") {
                studio.next_error(true);
                if what == "step" {
                    studio.go_to_offer();
                }
                if what == "picture" {
                    studio.enlarge_picture();
                }
            }
        }
        // Also for the captures: the inspector on an object.
        if let Ok(alias) = std::env::var("OPENGUITEST_STUDIO_INSPECT") {
            match alias.strip_prefix('@') {
                // A control of the open program, by its name.
                Some(name) => studio.inspect_control(name),
                None => studio.inspect_alias(&alias),
            }
            if std::env::var_os("OPENGUITEST_STUDIO_SPY").is_some() {
                studio.open_spy();
            }
        }
        // The same, with all the programs: `javaw/save` looks into one of them.
        if let Ok(what) = std::env::var("OPENGUITEST_STUDIO_BROWSE") {
            studio.browse(&what);
        }
        // One that is only for a picture is not for them.
        if !background {
            studio.attend(&cc.egui_ctx, window);
        }
        studio
    };
    if let Err(e) = graphics::run(&graphics, options, start) {
        splash::close();
        graphics::say(&tf!("The window of the editor cannot be opened.\n\n{e}"; e = e));
        std::process::exit(1);
    }
}
