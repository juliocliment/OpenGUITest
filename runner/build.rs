mod resources {
    include!("../tools/resources.rs");

    pub fn put() {
        main();
    }
}

/// What is loaded in the programs, those of Delphi and those with JavaFX, and what loads the libraries of 32 bits of the scripts. It is compiled apart, before: without it the runner works for everything else.
const AGENTS: [(&str, &str); 3] = [("../library/target/i686-pc-windows-msvc/release/library32.exe", "library32.exe"), ("../agent/target/i686-pc-windows-msvc/release/openguitest_agent.dll", "agent.dll"), ("../agent/target/agent.jar", "agent.jar")];

fn main() {
    resources::put();
    for (from, name) in AGENTS {
        println!("cargo:rerun-if-changed={from}");
        beside(from, name);
    }
}

/// Next to the program that is being compiled: OUT_DIR is inside its `build` folder.
fn beside(from: &str, name: &str) {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let place = out.ancestors().find(|a| a.ends_with("build")).and_then(|b| b.parent()).unwrap().join(name);
    let Ok(library) = std::fs::read(from) else {
        println!("cargo:warning=without {name}: compile it before, or use build.ps1");
        return;
    };
    if std::fs::read(&place).is_ok_and(|b| b == library) {
        return;
    }
    // One that is loaded in an open program cannot be written, but it can be moved.
    if std::fs::write(&place, &library).is_err() {
        let _ = std::fs::rename(&place, place.with_extension(format!("{}.old", std::process::id())));
        std::fs::write(&place, &library).expect("the agent, next to the runner");
    }
}
