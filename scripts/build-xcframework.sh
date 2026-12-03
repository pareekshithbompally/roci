#!/usr/bin/env bash
# Builds crates/ffi for Apple silicon Macs and packages it for the Swift package (docs/adr/0017): the static library,
# its C header and module map as app/Sources/FFI/BackendFFI.xcframework, and the UniFFI-generated Swift as
# app/Sources/Bindings/Bindings.swift. The Swift is generated from the built library (UniFFI's library mode), by the
# generator crates/ffi builds from the same UniFFI version.
#
# Usage: scripts/build-xcframework.sh [--release]
#   (default)  debug: the dev profile, sharing target/debug with `cargo build`, so a rebuild is incremental.
#   --release  the release profile (LTO, one codegen unit) for shipping builds; slow.
set -euo pipefail

PROFILE="debug"
for arg in "$@"; do
  case "$arg" in
    --release) PROFILE="release" ;;
    *) echo "usage: $0 [--release]" >&2; exit 2 ;;
  esac
done

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT_DIR/target}"
TRIPLE="aarch64-apple-darwin"
MODULE="BackendFFI"
if [[ "$(rustc -vV | awk '/^host:/ {print $2}')" != "$TRIPLE" ]]; then
  echo "ffi: this script builds on an Apple silicon Mac ($TRIPLE)" >&2
  exit 1
fi
if [[ "$PROFILE" == "release" ]]; then
  CARGO_FLAGS=(--release --target "$TRIPLE")
  LIBRARY="$TARGET_DIR/$TRIPLE/release/libroci_ffi.a"
else
  # The host is the triple, so the dev build lands in target/debug beside `cargo build --workspace`'s.
  CARGO_FLAGS=()
  LIBRARY="$TARGET_DIR/debug/libroci_ffi.a"
fi
STAGE="$TARGET_DIR/xcframework"
BINDINGS_DIR="$ROOT_DIR/app/Sources/Bindings"
XCFRAMEWORK="$ROOT_DIR/app/Sources/FFI/$MODULE.xcframework"

cd "$ROOT_DIR"

echo "ffi: building the library ($TRIPLE, $PROFILE)"
cargo build -p roci-ffi ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"}

echo "ffi: generating the Swift bindings"
rm -rf "$STAGE"
mkdir -p "$STAGE/generated" "$STAGE/headers" "$STAGE/lib"
cargo run --quiet -p roci-ffi --features bindgen --bin uniffi-bindgen-swift -- \
  --swift-sources --headers --modulemap \
  --module-name "$MODULE" --modulemap-filename module.modulemap \
  "$LIBRARY" "$STAGE/generated"

# The header and module map go in the XCFramework; the library is renamed so no file carries the app's name.
cp "$STAGE/generated/$MODULE.h" "$STAGE/generated/module.modulemap" "$STAGE/headers/"
cp "$LIBRARY" "$STAGE/lib/lib$MODULE.a"

echo "ffi: packaging $MODULE.xcframework"
mkdir -p "$(dirname "$XCFRAMEWORK")" "$BINDINGS_DIR"
rm -rf "$XCFRAMEWORK"
xcodebuild -create-xcframework \
  -library "$STAGE/lib/lib$MODULE.a" \
  -headers "$STAGE/headers" \
  -output "$XCFRAMEWORK"

cp "$STAGE/generated/Bindings.swift" "$BINDINGS_DIR/Bindings.swift"

echo "ffi: ready: $XCFRAMEWORK and $BINDINGS_DIR/Bindings.swift"
