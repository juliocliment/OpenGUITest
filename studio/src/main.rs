#![windows_subsystem = "windows"]
// The program is called as the product.
#![allow(non_snake_case)]

#[macro_use]
extern crate openguitest_formats;

mod files;
mod graphics;
mod theme;
mod plain;
mod ui;

use eframe::egui::ViewportBuilder;
use openguitest_studio::lang;
use openguitest_studio::settings::{Recent, Settings, order};

fn main() {
    // OpenGUITestStudio.exe [--key=value]... [suite.pjs [test [step]]], with the keys of its file.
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
    let open = first.filter(|_| !empty).map(Into::into).or_else(|| settings.open.clone());
    let test = args.next();
    let step = args.next().and_then(|n| n.parse().ok());
    // For the captures of `tools\window.ps1`: it does not take the focus from anyone.
    let background = std::env::var_os("OPENGUITEST_STUDIO_BACKGROUND").is_some();
    let mut recent = Recent::load(Settings::file().unwrap_or_default(), order, !background);
    if background {
        // Nor asks anything outside.
        recent.checked = Some(openguitest_studio::updates::today());
    }
    recent.speak();
    let graphics = settings.graphics.clone();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(ui::TITLE)
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../icon.png")).unwrap_or_default())
            .with_inner_size(recent.size.unwrap_or([1400.0, 820.0]))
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
        studio
    };
    if let Err(e) = graphics::run(&graphics, options, start) {
        graphics::say(&tf!("The window of the editor cannot be opened.\n\n{e}"; e = e));
        std::process::exit(1);
    }
}
