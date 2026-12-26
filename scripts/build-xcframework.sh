#!/usr/bin/env bash
# Builds BackendFFI.xcframework and its Swift bindings (docs/adr/0017, 0044): build-xcframework.sh [--release] [--ios].
# Mac: crates/ffi, the backend. --ios: crates/remote, a paired device's side, for the iPhone and its simulator.
set -euo pipefail

PROFILE="debug"
PLATFORM="macos"
for arg in "$@"; do
  case "$arg" in
    --release) PROFILE="release" ;;
    --ios) PLATFORM="ios" ;;
    *) echo "usage: $0 [--release] [--ios]" >&2; exit 2 ;;
  esac
done

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT_DIR/target}"
HOST="aarch64-apple-darwin"
if [[ "$(rustc -vV | awk '/^host:/ {print $2}')" != "$HOST" ]]; then
  echo "ffi: this script builds on an Apple silicon Mac ($HOST)" >&2
  exit 1
fi
FLAGS=()
[[ "$PROFILE" == "release" ]] && FLAGS=(--release)
# Each platform's libraries and headers wait here, so building one keeps the other's.
STAGE="$TARGET_DIR/xcframework"
BINDINGS_DIR="$ROOT_DIR/app/Sources/Bindings"
XCFRAMEWORK="$ROOT_DIR/app/Sources/FFI/BackendFFI.xcframework"
cd "$ROOT_DIR"

# Builds `crate` for a triple and stages its library: build_slice <crate> <triple> <slice>.
build_slice() {
  echo "ffi: building $1 ($2, $PROFILE)"
  local built="$TARGET_DIR/$2/$PROFILE"
  if [[ "$2" == "$HOST" && "$PROFILE" == "debug" ]]; then
    # The host is the triple, so the dev build lands in target/debug beside `cargo build --workspace`'s.
    cargo build -p "$1"
    built="$TARGET_DIR/debug"
  else
    cargo build -p "$1" ${FLAGS[@]+"${FLAGS[@]}"} --target "$2"
  fi
  mkdir -p "$STAGE/$PLATFORM/$3"
  # Renamed so no file carries the app's name.
  cp "$built/lib${1//-/_}.a" "$STAGE/$PLATFORM/$3/libBackendFFI.a"
}

rm -rf "${STAGE:?}/$PLATFORM"
if [[ "$PLATFORM" == "macos" ]]; then
  MODULE="BackendFFI" SWIFT="Bindings"
  build_slice roci-ffi "$HOST" macos
  LIBRARY="$STAGE/macos/macos/libBackendFFI.a"
else
  MODULE="RemoteFFI" SWIFT="RemoteBindings"
  # Every iPhone on iOS 26 has these instructions, which clang leaves out for iOS; background dictation runs on the CPU.
  ARM_ARGS="-DGGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16"
  TRANSCRIBE_CMAKE_ARGS="$ARM_ARGS" build_slice roci-remote aarch64-apple-ios device
  TRANSCRIBE_CMAKE_ARGS="$ARM_ARGS" build_slice roci-remote aarch64-apple-ios-sim simulator
  LIBRARY="$STAGE/ios/device/libBackendFFI.a"
fi

echo "ffi: generating the Swift bindings"
GENERATED="$STAGE/$PLATFORM/generated"
HEADERS="$STAGE/$PLATFORM/headers"
mkdir -p "$GENERATED" "$HEADERS" "$BINDINGS_DIR"
cargo run --quiet -p roci-ffi --features bindgen --bin uniffi-bindgen-swift -- \
  --swift-sources --headers "$LIBRARY" "$GENERATED"
cp "$GENERATED/$MODULE.h" "$GENERATED/WireFFI.h" "$HEADERS/"
for module in "$MODULE" WireFFI; do
  printf 'module %s {\n    header "%s.h"\n    export *\n}\n' "$module" "$module"
done > "$HEADERS/module.modulemap"

# The wire's types are the same on every platform; the calls are the platform's own.
cp "$GENERATED/WireBindings.swift" "$BINDINGS_DIR/WireBindings.swift"
[[ "$PLATFORM" == "macos" ]] && CONDITION="os(macOS)" || CONDITION="os(iOS)"
{ echo "#if $CONDITION"; cat "$GENERATED/$SWIFT.swift"; printf '\n#endif\n'; } > "$BINDINGS_DIR/$SWIFT.swift"

# The other platform's build goes along only while it was made from the same types.
LIBRARIES=()
for platform in macos ios; do
  if ! cmp -s "$STAGE/$platform/generated/WireBindings.swift" "$BINDINGS_DIR/WireBindings.swift"; then
    echo "ffi: $platform is left out until it is built again"
    continue
  fi
  for library in "$STAGE/$platform"/*/libBackendFFI.a; do
    LIBRARIES+=(-library "$library" -headers "$STAGE/$platform/headers")
  done
done
echo "ffi: packaging BackendFFI.xcframework"
mkdir -p "$(dirname "$XCFRAMEWORK")"
rm -rf "$XCFRAMEWORK"
xcodebuild -create-xcframework "${LIBRARIES[@]}" -output "$XCFRAMEWORK"

echo "ffi: ready: $XCFRAMEWORK and $BINDINGS_DIR"
