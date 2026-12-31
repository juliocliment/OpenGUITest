mod resources {
    include!("../tools/resources.rs");

    pub fn put() {
        main();
    }

    /// The same properties, for what is compiled with C#.
    pub fn of_net(title: &str) -> String {
        let version = version();
        let mut numbers: Vec<&str> = version.split(['-', '+']).next().unwrap().split('.').collect();
        numbers.resize(4, "0");
        let all = [
            ("Title", format!("{PRODUCT} {title}")), ("Product", PRODUCT.into()), ("Company", AUTHOR.into()), ("Description", PAGE.into()), ("FileVersion", numbers.join(".")),
            ("InformationalVersion", version.clone()), ("Copyright", format!("Copyright (C) 2026 {AUTHOR}. GNU General Public License, version 3")),
        ];
        all.iter().map(|(name, value)| format!("[assembly: System.Reflection.Assembly{name}(\"{value}\")]\n")).collect()
    }
}

/// What is loaded in the programs, those of Delphi and those with JavaFX, and what loads the libraries of 32 bits of the scripts. It is compiled apart, before: without it the runner works for everything else.
const AGENTS: [(&str, &str); 3] = [("../library/target/i686-pc-windows-msvc/release/library32.exe", "library32.exe"), ("../agent/target/i686-pc-windows-msvc/release/openguitest_agent.dll", "agent.dll"), ("../agent/target/agent.jar", "agent.jar")];

fn main() {
    resources::put();
    net();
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

/// What reaches .NET from the scripts, with the compiler of the .NET Framework that comes with Windows.
fn net() {
    println!("cargo:rerun-if-changed=../agent/net");
    let made = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("net.dll");
    let compiler = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_default()).join(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe");
    let sources = ["Bridge.cs", "Door.cs"].map(|f| std::path::absolute(format!("../agent/net/{f}")).unwrap());
    // The windows of the programs, that are of two kinds.
    let wpf = compiler.with_file_name("WPF");
    let properties = made.with_file_name("Properties.cs");
    std::fs::write(&properties, resources::of_net("Net")).unwrap();
    match std::process::Command::new(compiler).args(["-nologo", "-target:library", "-optimize+"]).arg(format!("-out:{}", made.display())).arg(format!("-lib:{}", wpf.display()))
        .args(["System.Windows.Forms", "PresentationFramework", "PresentationCore", "WindowsBase", "System.Xaml"].map(|l| format!("-r:{l}.dll"))).args(sources).arg(properties).output() {
        Ok(o) if o.status.success() => beside(&made.to_string_lossy(), "net.dll"),
        Ok(o) => panic!("agent/net: {}", String::from_utf8_lossy(&o.stdout)),
        Err(e) => println!("cargo:warning=without net.dll, for dotNET in the scripts: {e}"),
    }
}
