// Puts in the program its `icon.ico`, if it has one, and what Windows shows in its properties: name, version, author... With
// windres, the tool for it that comes with MinGW. For the `build.rs` of each one.

const PRODUCT: &str = "OpenGUITest";
const AUTHOR: &str = "Julio Climent";
const PAGE: &str = "https://github.com/juliocliment/OpenGUITest";

/// The one of `tools/version.ps1` or, compiling by hand, that of the Cargo.toml of the whole: the agent is compiled apart.
fn version() -> String {
    let whole = std::fs::read_to_string("../Cargo.toml").unwrap();
    let own = whole.split("[workspace.package]").nth(1).expect("[workspace.package]");
    let number = own.lines().find_map(|l| l.strip_prefix("version = ")).expect("the version").trim().trim_matches('"');
    // `build.ps1` says which one is made. Without it, it is not a published one.
    println!("cargo:rerun-if-env-changed=OPENGUITEST_BUILD");
    std::env::var("OPENGUITEST_BUILD").ok().filter(|v| !v.is_empty()).unwrap_or(format!("{number}-dev"))
}

fn main() {
    for f in ["build.rs", "../tools/resources.rs", "../Cargo.toml"] {
        println!("cargo:rerun-if-changed={f}");
    }
    let var = |name: &str| std::env::var(name).unwrap();
    let package = var("CARGO_PKG_NAME");
    let short = package.rsplit('-').next().unwrap();
    // Those of 32 bits.
    let library = ["agent", "library"].contains(&short);
    let (file, kind) = match short {
        "agent" => ("agent.dll", "0x2L"),
        "library" => ("library32.exe", "0x1L"),
        "studio" => ("OpenGUITestStudio.exe", "0x1L"),
        "mcp" => ("OpenGUITestMcp.exe", "0x1L"),
        _ => ("OpenGUITestRunner.exe", "0x1L"),
    };
    let title = format!("{PRODUCT} {}{}", short[..1].to_uppercase(), &short[1..]);
    let version = version();
    println!("cargo:rustc-env=OPENGUITEST_VERSION={version}");
    // Windows wants four numbers.
    let mut numbers: Vec<&str> = version.split(['-', '+']).next().unwrap().split('.').collect();
    numbers.resize(4, "0");
    let numbers = numbers.join(",");

    let mut text = String::new();
    if std::path::Path::new("icon.ico").is_file() {
        println!("cargo:rerun-if-changed=icon.ico");
        let icon = std::path::absolute("icon.ico").unwrap();
        text += &format!("1 ICON \"{}\"\n", icon.display().to_string().replace('\\', "/"));
    }
    text += &format!("1 VERSIONINFO\nFILEVERSION {numbers}\nPRODUCTVERSION {numbers}\nFILEFLAGSMASK 0x3fL\nFILEFLAGS 0x0L\nFILEOS 0x40004L\nFILETYPE {kind}\nBEGIN\n");
    text += "BLOCK \"StringFileInfo\"\nBEGIN\nBLOCK \"040904b0\"\nBEGIN\n";
    let copyright = format!("Copyright (C) 2026 {AUTHOR}. GNU General Public License, version 3");
    for (key, value) in [
        ("CompanyName", AUTHOR), ("FileDescription", &title), ("FileVersion", &version), ("InternalName", short), ("LegalCopyright", &copyright),
        ("OriginalFilename", file), ("ProductName", PRODUCT), ("ProductVersion", &version), ("Comments", PAGE),
    ] {
        text += &format!("VALUE \"{key}\", \"{value}\\0\"\n");
    }
    text += "END\nEND\nBLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x409, 1200\nEND\nEND\n";

    let folder = std::path::PathBuf::from(var("OUT_DIR"));
    // Each linker with its own: the one of the agent is not that of MinGW.
    let (source, made) = (folder.join("icon.rc"), folder.join(if library { "icon.res" } else { "icon.o" }));
    std::fs::write(&source, text).unwrap();
    let done = std::process::Command::new("windres").arg(&source).args(["-O", if library { "res" } else { "coff" }, "-o"]).arg(&made).status();
    assert!(done.is_ok_and(|s| s.success()), "windres, that comes with MinGW, has not made the icon and the properties");
    println!("cargo:rustc-link-arg-{}={}", if short == "agent" { "cdylib" } else { "bins" }, made.display());
}
