//! Reads the app's identity values from the root Cargo.toml (`[workspace.metadata.identity]`, docs/adr/0012) into
//! `IDENTITY_BUNDLE_ID` and `IDENTITY_DISPLAY_NAME`, so the code never names the app.

fn read_identity_value(manifest: &str, key: &str) -> Result<String, String> {
    let identity = manifest
        .split("[workspace.metadata.identity]")
        .nth(1)
        .ok_or("the root Cargo.toml has no [workspace.metadata.identity]")?;
    identity
        .lines()
        .take_while(|line| !line.trim_start().starts_with('['))
        .find_map(|line| {
            line.trim()
                .strip_prefix(&format!("{key} = "))
                .map(|v| v.trim_matches('"').to_string())
        })
        .ok_or_else(|| format!("[workspace.metadata.identity] has no {key}"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let manifest = std::fs::read_to_string(&manifest_path)?;
    println!(
        "cargo:rustc-env=IDENTITY_BUNDLE_ID={}",
        read_identity_value(&manifest, "bundle_id")?
    );
    println!(
        "cargo:rustc-env=IDENTITY_DISPLAY_NAME={}",
        read_identity_value(&manifest, "display_name")?
    );
    println!("cargo:rerun-if-changed={}", manifest_path.display());
    Ok(())
}
