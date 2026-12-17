#!/usr/bin/env bash
# Builds and opens the component gallery.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
DERIVED="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/xcode"

scripts/build-macos.sh --project-only
xcodebuild -project macos/Mac.xcodeproj -scheme Gallery -configuration Debug -destination "platform=macOS,arch=arm64" \
  -derivedDataPath "$DERIVED" -quiet build
open "$DERIVED/Build/Products/Debug/Component Gallery.app"
