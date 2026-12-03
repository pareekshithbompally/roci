# Sourced by the build scripts: reads the values written once in the repo (docs/adr/0019, docs/adr/0022).
#   identity <key>        [workspace.metadata.identity] in Cargo.toml (bundle_id, display_name)
#   cargo_env <key>       [env] in .cargo/config.toml (MACOSX_DEPLOYMENT_TARGET, CMAKE_ARGS)
#   workspace_version     [workspace.package] version in Cargo.toml
identity() { awk -v key="$1" '/^\[workspace.metadata.identity\]/{f=1;next} /^\[/{f=0} f && $1==key {gsub(/"/,"",$3); print $3}' "$ROOT_DIR/Cargo.toml"; }
cargo_env() { awk -v key="$1" '/^\[env\]/{f=1;next} /^\[/{f=0} f && $1==key {sub(/^[^=]*= */,""); gsub(/"/,""); print}' "$ROOT_DIR/.cargo/config.toml"; }
workspace_version() { awk '/^\[workspace.package\]/{f=1;next} /^\[/{f=0} f && $1=="version" {gsub(/"/,"",$3); print $3}' "$ROOT_DIR/Cargo.toml"; }
