#!/usr/bin/env bash
# Builds crates/ffi for Apple silicon Macs and packages it for the Swift package (docs/adr/0017): the static library,
# its C header and module map as app/Sources/FFI/BackendFFI.xcframework, and the UniFFI-generated Swift as
# app/Sources/Bindings/Bindings.swift. The Swift is generated from the built library (UniFFI's library mode), by the
# generator crates/ffi builds from the same UniFFI version.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT_DIR/target}"
TRIPLE="aarch64-apple-darwin"
MODULE="BackendFFI"
LIBRARY="$TARGET_DIR/$TRIPLE/release/libroci_ffi.a"
STAGE="$TARGET_DIR/xcframework"
BINDINGS_DIR="$ROOT_DIR/app/Sources/Bindings"
XCFRAMEWORK="$ROOT_DIR/app/Sources/FFI/$MODULE.xcframework"

cd "$ROOT_DIR"

echo "ffi: building the library ($TRIPLE, release)"
cargo build -p roci-ffi --release --target "$TRIPLE"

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
