mod resources {
    include!("../tools/resources.rs");

    pub fn put() {
        main();
    }
}

/// The library that is loaded in the program. It is compiled apart, before: without it the runner works for everything else.
const AGENT: &str = "../agent/target/i686-pc-windows-msvc/release/openguitest_agent.dll";

fn main() {
    resources::put();
    println!("cargo:rerun-if-changed={AGENT}");
    // Next to the program that is being compiled: OUT_DIR is inside its `build` folder.
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let place = out.ancestors().find(|a| a.ends_with("build")).and_then(|b| b.parent()).unwrap().join("agent.dll");
    let Ok(library) = std::fs::read(AGENT) else {
        println!("cargo:warning=without the agent: compile it before, or use build.ps1");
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
