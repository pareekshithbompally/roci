#!/usr/bin/env bash
# Archives the iPhone app and sends it to TestFlight (docs/release.md): release-ios.sh [--no-upload].
set -euo pipefail

UPLOAD=1
for arg in "$@"; do
  case "$arg" in
    --no-upload) UPLOAD=0 ;;
    *) echo "usage: $0 [--no-upload]" >&2; exit 2 ;;
  esac
done

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=scripts/read-config.sh
source "$ROOT_DIR/scripts/read-config.sh"
cd "$ROOT_DIR"

OUT="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/release-ios"
fail() { echo "release: $*" >&2; exit 1; }
step() { echo; echo "==> $*"; }

DISPLAY_NAME="$(identity display_name)"
if [[ "$UPLOAD" == 1 ]]; then
  for var in APPLE_API_KEY APPLE_API_ISSUER; do [[ -n "${!var:-}" ]] || fail "$var is not set (or pass --no-upload)"; done
fi
# The Developer ID certificate's name ends in the team: "Developer ID Application: Name (TEAM)".
TEAM="${APPLE_TEAM_ID:-$(security find-identity -v -p codesigning | sed -n 's/.*"Developer ID Application: .*(\([A-Z0-9]*\))"$/\1/p' | head -1)}"
[[ -n "$TEAM" ]] || fail "no signing team: set APPLE_TEAM_ID"
# Apple takes each build number once and only upwards: the time, to the minute.
BUILD_NUMBER="$(date -u +%Y%m%d%H%M)"
export BUILD_NUMBER
echo "release: $DISPLAY_NAME $(workspace_version) ($BUILD_NUMBER) for iPhone"

rm -rf "${OUT:?}"
mkdir -p "$OUT"

step "Project"
scripts/build-ios.sh --release --project-only

step "Archive"
xcodebuild archive -quiet -project ios/Phone.xcodeproj -scheme Phone -configuration Release \
  -destination "generic/platform=iOS" -derivedDataPath "$OUT/DerivedData" -archivePath "$OUT/archive.xcarchive" \
  -allowProvisioningUpdates CODE_SIGN_STYLE=Automatic "DEVELOPMENT_TEAM=$TEAM"

step "Export"
OPTIONS="$OUT/ExportOptions.plist"
cp ios/ExportOptions.plist "$OPTIONS"
/usr/libexec/PlistBuddy -c "Add :teamID string $TEAM" "$OPTIONS"
xcodebuild -exportArchive -quiet -archivePath "$OUT/archive.xcarchive" -exportPath "$OUT/export" \
  -exportOptionsPlist "$OPTIONS" -allowProvisioningUpdates
IPA="$OUT/export/$DISPLAY_NAME.ipa"
[[ -f "$IPA" ]] || fail "missing $IPA"
[[ "$UPLOAD" == 1 ]] || { echo "release: ready, not sent: $IPA"; exit 0; }

step "Check and upload"
xcrun altool --validate-app --type ios --file "$IPA" --apiKey "$APPLE_API_KEY" --apiIssuer "$APPLE_API_ISSUER"
xcrun altool --upload-app --type ios --file "$IPA" --apiKey "$APPLE_API_KEY" --apiIssuer "$APPLE_API_ISSUER"
echo "release: sent $DISPLAY_NAME $(workspace_version) ($BUILD_NUMBER)"
