# Sourced by the build scripts: reads the values written once in the repo (docs/adr/0019, docs/adr/0022).
#   identity <key>        [workspace.metadata.identity] in Cargo.toml (bundle_id, display_name, copyright, sparkle_public_key)
#   workspace_package <key>  [workspace.package] in Cargo.toml (repository)
#   cargo_env <key>       [env] in .cargo/config.toml (MACOSX_DEPLOYMENT_TARGET, CMAKE_ARGS)
#   workspace_version     [workspace.package] version in Cargo.toml
# The quoted value of `key` in a Cargo.toml section, spaces and all.
toml_value() { awk -v section="[$1]" -v key="$2" '$0==section{f=1;next} /^\[/{f=0} f && $1==key && match($0, /"[^"]*"/) {print substr($0, RSTART+1, RLENGTH-2)}' "$ROOT_DIR/Cargo.toml"; }
identity() { toml_value workspace.metadata.identity "$1"; }
workspace_package() { toml_value workspace.package "$1"; }
cargo_env() { awk -v key="$1" '/^\[env\]/{f=1;next} /^\[/{f=0} f && $1==key {sub(/^[^=]*= */,""); gsub(/"/,""); print}' "$ROOT_DIR/.cargo/config.toml"; }
workspace_version() { awk '/^\[workspace.package\]/{f=1;next} /^\[/{f=0} f && $1=="version" {gsub(/"/,"",$3); print $3}' "$ROOT_DIR/Cargo.toml"; }
