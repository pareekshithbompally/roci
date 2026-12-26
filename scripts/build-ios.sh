#!/usr/bin/env bash
# Builds the iPhone app for the simulator into target/ios/Build/Products: scripts/build-ios.sh [--project-only].
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=read-config.sh
source "$ROOT_DIR/scripts/read-config.sh"
cd "$ROOT_DIR"

PROJECT_ONLY=0
for arg in "$@"; do
  case "$arg" in
    --project-only) PROJECT_ONLY=1 ;;
    *) echo "usage: $0 [--project-only]" >&2; exit 2 ;;
  esac
done

BUNDLE_ID="$(identity bundle_id)"
DISPLAY_NAME="$(identity display_name)"
DEPLOYMENT_TARGET="$(cargo_env IPHONEOS_DEPLOYMENT_TARGET)"
APP_VERSION="$(workspace_version)"
URL_SCHEME="$(printf '%s' "$DISPLAY_NAME" | tr '[:upper:]' '[:lower:]')"
[[ -n "$BUNDLE_ID" && -n "$DISPLAY_NAME" && -n "$DEPLOYMENT_TARGET" ]] || { echo "ios: identity or target unset" >&2; exit 1; }

scripts/build-xcframework.sh --ios
echo "ios: generating the Xcode project"
export BUNDLE_ID DISPLAY_NAME DEPLOYMENT_TARGET APP_VERSION URL_SCHEME
xcodegen generate --quiet --spec ios/project.yml
[[ "$PROJECT_ONLY" == 1 ]] && { echo "ios: ready: ios/Phone.xcodeproj"; exit 0; }

echo "ios: building for the simulator"
xcodebuild -project ios/Phone.xcodeproj -scheme Phone -configuration Debug \
  -destination "generic/platform=iOS Simulator" -derivedDataPath "${CARGO_TARGET_DIR:-$ROOT_DIR/target}/ios" \
  -quiet CODE_SIGN_IDENTITY=- build
echo "ios: ready: ${CARGO_TARGET_DIR:-target}/ios/Build/Products/Debug-iphonesimulator/$DISPLAY_NAME.app"
