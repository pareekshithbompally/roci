#!/usr/bin/env bash
# Builds app/Tests/BindingsSmoke against the XCFramework and the generated Swift (run scripts/build-xcframework.sh
# first), then runs it on the CLI's own data folder: the backend starts through the bindings and lists meetings.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
identity() { awk -v key="$1" '/^\[workspace.metadata.identity\]/{f=1;next} /^\[/{f=0} f && $1==key {gsub(/"/,"",$3); print $3}' Cargo.toml; }
BUNDLE_ID="$(identity bundle_id)"
DISPLAY_NAME="$(identity display_name)"
XCF="app/Sources/FFI/BackendFFI.xcframework/macos-arm64"
OUT="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/bindings-smoke"
mkdir -p "$OUT"

xcrun swiftc -emit-module -module-name Bindings -swift-version 6 -parse-as-library \
  -I "$XCF/Headers" -emit-module-path "$OUT/Bindings.swiftmodule" -emit-object -o "$OUT/Bindings.o" \
  app/Sources/Bindings/Bindings.swift
xcrun swiftc -swift-version 5 -I "$OUT" -I "$XCF/Headers" app/Tests/BindingsSmoke/main.swift "$OUT/Bindings.o" \
  "$XCF/libBackendFFI.a" -lc++ \
  -framework Accelerate -framework AVFoundation -framework AppKit -framework CoreAudio -framework CoreMedia \
  -framework Foundation -framework IOKit -framework Metal -framework MetalKit -framework ScreenCaptureKit \
  -framework Security -framework SystemConfiguration \
  -o "$OUT/BindingsSmoke"

"$OUT/BindingsSmoke" "$HOME/Library/Application Support/$BUNDLE_ID.cli" "$DISPLAY_NAME" "$DISPLAY_NAME CLI Safe Storage"
