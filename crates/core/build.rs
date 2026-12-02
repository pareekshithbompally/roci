//! Compiles GraphQLite (vendor/graphqlite, docs/adr/0001) with `SQLITE_CORE` against the bundled SQLite's own header,
//! so its calls bind to the SQLite rusqlite links and it registers like sqlite-vec: no loadable library, which macOS apps
//! can't load.

use std::path::{Path, PathBuf};

fn collect_c_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_c_files(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "c") {
            out.push(path);
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new("vendor/graphqlite");
    let mut files = Vec::new();
    collect_c_files(&root.join("src"), &mut files)?;
    collect_c_files(&root.join("parser"), &mut files)?;
    let sqlite_include = std::env::var("DEP_SQLITE3_INCLUDE")?;
    cc::Build::new()
        .files(&files)
        .include(root.join("src/include"))
        .include(root.join("parser"))
        .include(sqlite_include)
        .define("SQLITE_CORE", None)
        .opt_level(2)
        .warnings(false)
        .compile("graphqlite");
    println!("cargo:rerun-if-changed=vendor/graphqlite");
    link_swift_libraries();
    Ok(())
}

/// ScreenCaptureKit's Swift bridge (recording's system audio) needs the Swift runtime. Linking: the compatibility
/// libraries beside the selected toolchain's `swiftc`, found through xcrun (full Xcode or only the Command Line Tools).
/// Running: the OS's copy in /usr/lib/swift, through the rpath `.cargo/config.toml` gives every binary of the workspace.
fn link_swift_libraries() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let Ok(output) = std::process::Command::new("xcrun").args(["--find", "swiftc"]).output() else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let swiftc = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    // `<toolchain>/usr/bin/swiftc`
    if let Some(toolchain) = swiftc.ancestors().nth(3) {
        println!(
            "cargo:rustc-link-search=native={}",
            toolchain.join("usr/lib/swift/macosx").display()
        );
    }
}
