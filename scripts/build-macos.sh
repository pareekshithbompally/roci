#!/usr/bin/env bash
# Builds the Mac app from a clean checkout: the backend's XCFramework and bindings, llama-server, the Xcode project
# (XcodeGen, given the identity values and the minimum macOS from the one place each is written: docs/adr/0019,
# docs/adr/0022), then the app, signed with this Mac's Developer ID when it has one, so it shares the installed app's
# macOS permissions and keeps them from build to build; else signed to run locally.
#
# Usage: scripts/build-macos.sh [--release] [--project-only]
#   (default)       Debug app on the backend's debug build (fast to rebuild).
#   --release       Release app on the backend's release build.
#   --project-only  Builds the backend and generates macos/Mac.xcodeproj, without building the app (release CI
#                   archives it itself).
# The app lands in target/xcode/Build/Products/<Debug|Release>/.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=read-config.sh
source "$ROOT_DIR/scripts/read-config.sh"
cd "$ROOT_DIR"

CONFIGURATION="Debug"
FFI_FLAGS=()
PROJECT_ONLY=0
for arg in "$@"; do
  case "$arg" in
    --release) CONFIGURATION="Release"; FFI_FLAGS=(--release) ;;
    --project-only) PROJECT_ONLY=1 ;;
    *) echo "usage: $0 [--release] [--project-only]" >&2; exit 2 ;;
  esac
done

for tool in cargo xcodegen xcodebuild; do
  command -v "$tool" >/dev/null || { echo "macos: $tool is missing (brew install xcodegen; Xcode 26 or later)" >&2; exit 1; }
done

BUNDLE_ID="$(identity bundle_id)"
DISPLAY_NAME="$(identity display_name)"
DEPLOYMENT_TARGET="$(cargo_env MACOSX_DEPLOYMENT_TARGET)"
APP_VERSION="$(workspace_version)"
URL_SCHEME="$(printf '%s' "$DISPLAY_NAME" | tr '[:upper:]' '[:lower:]')"
COPYRIGHT="$(identity copyright)"
REPOSITORY_URL="$(workspace_package repository)"
SPARKLE_PUBLIC_KEY="$(identity sparkle_public_key)"
[[ -n "$BUNDLE_ID" && -n "$DISPLAY_NAME" && -n "$DEPLOYMENT_TARGET" && -n "$SPARKLE_PUBLIC_KEY" ]] || { echo "macos: identity or target unset" >&2; exit 1; }

# The minimum macOS is written once (.cargo/config.toml); the two places that can't read it must agree with it.
MAJOR="${DEPLOYMENT_TARGET%%.*}"
grep -q "\.macOS(\.v$MAJOR)" app/Package.swift \
  || { echo "macos: app/Package.swift must say .macOS(.v$MAJOR) (.cargo/config.toml has $DEPLOYMENT_TARGET)" >&2; exit 1; }
[[ "$(cargo_env CMAKE_ARGS)" == *"CMAKE_OSX_DEPLOYMENT_TARGET=$DEPLOYMENT_TARGET"* ]] \
  || { echo "macos: CMAKE_ARGS in .cargo/config.toml must target $DEPLOYMENT_TARGET" >&2; exit 1; }

# The design rules first: a design break fails the build before anything compiles (docs/adr/0025).
command -v swiftlint >/dev/null || { echo "macos: swiftlint is missing (brew install swiftlint)" >&2; exit 1; }
scripts/audit-design.sh lint
scripts/write-notices.sh --check

scripts/build-xcframework.sh ${FFI_FLAGS[@]+"${FFI_FLAGS[@]}"}
scripts/build-llama-server.sh
LLAMA_SERVER="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/llama-server-bin/llama-server-aarch64-apple-darwin"

echo "macos: generating the Xcode project"
export BUNDLE_ID DISPLAY_NAME DEPLOYMENT_TARGET APP_VERSION URL_SCHEME COPYRIGHT REPOSITORY_URL SPARKLE_PUBLIC_KEY LLAMA_SERVER
xcodegen generate --quiet --spec macos/project.yml
if [[ "$PROJECT_ONLY" == 1 ]]; then
  echo "macos: ready: macos/Mac.xcodeproj"
  exit 0
fi

# The certificate's name ends in its team: "Developer ID Application: Name (TEAM)".
SIGNING=()
CERTIFICATE="$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"$/\1/p' | head -1)"
if [[ "$CERTIFICATE" =~ \(([A-Z0-9]+)\)$ ]]; then
  SIGNING=(CODE_SIGN_STYLE=Manual "CODE_SIGN_IDENTITY=$CERTIFICATE" "DEVELOPMENT_TEAM=${BASH_REMATCH[1]}" "OTHER_CODE_SIGN_FLAGS=--timestamp=none")
else
  echo "macos: no Developer ID certificate: macOS will ask for the app's permissions again after each build"
fi

echo "macos: building ($CONFIGURATION)"
xcodebuild -project macos/Mac.xcodeproj -scheme Mac -configuration "$CONFIGURATION" -destination "platform=macOS,arch=arm64" \
  -derivedDataPath "${CARGO_TARGET_DIR:-$ROOT_DIR/target}/xcode" -quiet ${SIGNING[@]+"${SIGNING[@]}"} build

echo "macos: ready: ${CARGO_TARGET_DIR:-target}/xcode/Build/Products/$CONFIGURATION/$DISPLAY_NAME.app"
