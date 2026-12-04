#!/usr/bin/env bash
# Builds and opens the component gallery (docs/adr/0025): every #Preview of the app's components and screens, in every
# state each declares. Development only; the gallery is never part of the shipping app.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
DERIVED="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/xcode"

scripts/build-macos.sh --project-only
xcodebuild -project macos/Mac.xcodeproj -scheme Gallery -configuration Debug -destination "platform=macOS,arch=arm64" \
  -derivedDataPath "$DERIVED" -quiet build
open "$DERIVED/Build/Products/Debug/Component Gallery.app"
