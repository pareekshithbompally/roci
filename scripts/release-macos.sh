#!/usr/bin/env bash
# Builds, signs, notarizes and packages the Mac app for a release (docs/release.md). The release workflow runs it after
# scripts/build-llama-server.sh and scripts/build-xcframework.sh --release; it runs the same way on a Mac.
#
# Usage: scripts/release-macos.sh [--dry-run]
#   (default)  Developer ID signing and notarization. Needs the variables below.
#   --dry-run  signs to run locally and skips notarization; every other check and the DMG run as in a release.
#
# Environment (release mode):
#   APPLE_SIGNING_IDENTITY, APPLE_TEAM_ID       Developer ID Application identity, in an unlocked keychain
#   APPLE_API_KEY, APPLE_API_ISSUER             App Store Connect API key id and issuer, for notarytool
#   APPLE_API_KEY_PATH                          path of that key's .p8 file
#   RELEASE_TAG                                 the pushed tag; must be v<workspace version>
#   GITHUB_OUTPUT                               when set, the produced paths are written there for later steps
#
# Output: target/release-macos/dist/<name>-<version>.dmg, notarized and stapled.
set -euo pipefail

DRY_RUN=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    *) echo "usage: $0 [--dry-run]" >&2; exit 2 ;;
  esac
done

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=scripts/read-config.sh
source "$ROOT_DIR/scripts/read-config.sh"

OUT="$ROOT_DIR/target/release-macos"
DIST="$OUT/dist"

# The bundle ID existing installs carry. Updates, the Keychain item, permissions and the data folder all depend on it,
# so it must never change (docs/adr/0012). The one place it is repeated outside Cargo.toml, as a guard.
INSTALLED_BUNDLE_ID="ai.roci.roci"

fail() { echo "release: $*" >&2; exit 1; }
step() { echo; echo "==> $*"; }
plist() { /usr/libexec/PlistBuddy -c "Print :$1" "$2" 2>/dev/null || true; }

# --- Identity, version and inputs ---------------------------------------------------------------------------------
BUNDLE_ID="$(identity bundle_id)"
DISPLAY_NAME="$(identity display_name)"
VERSION="$(workspace_version)"
MIN_MACOS="$(cargo_env MACOSX_DEPLOYMENT_TARGET)"
[[ -n "$BUNDLE_ID" && -n "$DISPLAY_NAME" && -n "$VERSION" && -n "$MIN_MACOS" ]] \
  || fail "could not read the identity, version or minimum macOS from Cargo.toml and .cargo/config.toml"
[[ "$BUNDLE_ID" == "$INSTALLED_BUNDLE_ID" ]] \
  || fail "[workspace.metadata.identity] bundle_id is '$BUNDLE_ID'; installed apps are '$INSTALLED_BUNDLE_ID'. It must not change."
TAG="${RELEASE_TAG:-v$VERSION}"
[[ "$TAG" == "v$VERSION" ]] || fail "tag $TAG does not match the workspace version $VERSION (Cargo.toml)"
STEM="${DISPLAY_NAME// /-}-$VERSION"

if [[ "$DRY_RUN" == 0 ]]; then
  for var in APPLE_SIGNING_IDENTITY APPLE_TEAM_ID APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH; do
    [[ -n "${!var:-}" ]] || fail "$var is not set (or pass --dry-run)"
  done
fi
echo "release: $DISPLAY_NAME $VERSION ($BUNDLE_ID), macOS $MIN_MACOS+, $TAG$([[ $DRY_RUN == 1 ]] && echo ', dry run')"

rm -rf "$OUT/DerivedData" "$OUT/archive.xcarchive" "$OUT/export" "$OUT/dmg" "$DIST"
mkdir -p "$DIST"

# --- Project, archive, export ---------------------------------------------------------------------------------------
step "Project"
# --release: the release backend (XCFramework) and llama-server; without it the debug XCFramework would replace them.
"$ROOT_DIR/scripts/build-macos.sh" --release --project-only
# The app's project and scheme, as scripts/build-macos.sh builds them (macos/project.yml); the Swift packages add
# schemes of their own, so the scheme is named, never guessed.
PROJECT="$ROOT_DIR/macos/Mac.xcodeproj"
SCHEME="Mac"
[[ -d "$PROJECT" ]] || fail "missing $PROJECT"
xcodebuild -list -json -project "$PROJECT" | jq -e --arg s "$SCHEME" '.project.schemes | index($s)' >/dev/null \
  || fail "no scheme $SCHEME in $PROJECT"

step "Archive"
if [[ "$DRY_RUN" == 1 ]]; then
  SIGNING=(CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY=- DEVELOPMENT_TEAM=)
else
  SIGNING=(CODE_SIGN_STYLE=Manual "CODE_SIGN_IDENTITY=$APPLE_SIGNING_IDENTITY" "DEVELOPMENT_TEAM=$APPLE_TEAM_ID"
    "OTHER_CODE_SIGN_FLAGS=--timestamp")
fi
xcodebuild archive -quiet \
  -project "$PROJECT" -scheme "$SCHEME" -configuration Release -destination "generic/platform=macOS" \
  -derivedDataPath "$OUT/DerivedData" -archivePath "$OUT/archive.xcarchive" "${SIGNING[@]}"

step "Export"
if [[ "$DRY_RUN" == 1 ]]; then
  mkdir -p "$OUT/export"
  ditto "$OUT/archive.xcarchive/Products/Applications" "$OUT/export"
else
  EXPORT_OPTIONS="$ROOT_DIR/macos/ExportOptions.plist"
  [[ -f "$EXPORT_OPTIONS" ]] || fail "missing $EXPORT_OPTIONS"
  cp "$EXPORT_OPTIONS" "$OUT/ExportOptions.plist"
  /usr/libexec/PlistBuddy -c "Delete :teamID" "$OUT/ExportOptions.plist" 2>/dev/null || true
  /usr/libexec/PlistBuddy -c "Add :teamID string $APPLE_TEAM_ID" "$OUT/ExportOptions.plist"
  xcodebuild -exportArchive -quiet -archivePath "$OUT/archive.xcarchive" \
    -exportPath "$OUT/export" -exportOptionsPlist "$OUT/ExportOptions.plist"
fi
APPS=("$OUT"/export/*.app)
[[ ${#APPS[@]} == 1 && -d "${APPS[0]}" ]] || fail "expected one .app in the export, found: ${APPS[*]}"
APP="${APPS[0]}"
APP_NAME="$(basename "$APP")"
INFO="$APP/Contents/Info.plist"

# --- Checks on the built app ----------------------------------------------------------------------------------------
step "Identity"
EXECUTABLE="$(plist CFBundleExecutable "$INFO")"
[[ -n "$EXECUTABLE" && -x "$APP/Contents/MacOS/$EXECUTABLE" ]] || fail "no executable '$EXECUTABLE' in $APP_NAME"
check_key() { # key expected
  local actual; actual="$(plist "$1" "$INFO")"
  [[ "$actual" == "$2" ]] || fail "$1 is '$actual', expected '$2'"
}
check_key CFBundleIdentifier "$BUNDLE_ID"
check_key CFBundleDisplayName "$DISPLAY_NAME"
check_key CFBundleShortVersionString "$VERSION"
check_key CFBundleVersion "$VERSION"
check_key LSMinimumSystemVersion "$MIN_MACOS"
# Updates: an app without its key or feed would refuse, or never find, every update.
check_key SUPublicEDKey "$(identity sparkle_public_key)"
check_key SUFeedURL "$(workspace_package repository)/releases/latest/download/appcast.xml"
# Installed apps sit at /Applications/<display name>.app; the DMG keeps that path.
[[ "$APP_NAME" == "$DISPLAY_NAME.app" ]] || fail "the bundle is $APP_NAME, expected $DISPLAY_NAME.app"
echo "$APP_NAME: $BUNDLE_ID $VERSION, executable $EXECUTABLE"

step "Icon"
ICON_NAME="$(plist CFBundleIconName "$INFO")"
[[ -n "$ICON_NAME" ]] || fail "CFBundleIconName is not set"
CAR="$APP/Contents/Resources/Assets.car"
[[ -f "$CAR" ]] || fail "Assets.car is missing: the app icon was not compiled"
[[ "$(xcrun assetutil --info "$CAR" | jq --arg n "$ICON_NAME" '[.[] | select(.Name == $n)] | length')" -gt 0 ]] \
  || fail "Assets.car has no image named '$ICON_NAME' (CFBundleIconName)"
echo "icon $ICON_NAME"

step "Code signature"
codesign --verify --deep --strict --verbose=2 "$APP"
# Notarization wants every executable in the bundle on the hardened runtime, with a secure timestamp in a release.
while IFS= read -r -d '' binary; do
  [[ "$(file -b "$binary")" == *Mach-O* ]] || continue
  info="$(codesign -dv --verbose=2 "$binary" 2>&1)"
  grep -q "flags=.*runtime" <<<"$info" || fail "${binary#"$APP"/} is not signed with the hardened runtime"
  [[ "$DRY_RUN" == 1 ]] || grep -q "^Timestamp=" <<<"$info" || fail "${binary#"$APP"/} has no secure timestamp"
done < <(find "$APP/Contents/MacOS" "$APP/Contents/Frameworks" -type f -perm -u+x -print0 2>/dev/null)
if [[ "$DRY_RUN" == 0 ]]; then
  SIGN_INFO="$(codesign -dv --verbose=2 "$APP" 2>&1)"
  grep -q "^TeamIdentifier=$APPLE_TEAM_ID$" <<<"$SIGN_INFO" || fail "the app is not signed by team $APPLE_TEAM_ID"
  grep -q "flags=.*runtime" <<<"$SIGN_INFO" || fail "the app is not signed with the hardened runtime"
fi

# --- DMG, notarization ----------------------------------------------------------------------------------------------
step "DMG"
DMG="$DIST/$STEM.dmg"
mkdir -p "$OUT/dmg"
ditto "$APP" "$OUT/dmg/$APP_NAME"
ln -s /Applications "$OUT/dmg/Applications"
hdiutil create -quiet -volname "$DISPLAY_NAME" -srcfolder "$OUT/dmg" -fs HFS+ -format UDZO -ov "$DMG"
if [[ "$DRY_RUN" == 0 ]]; then
  codesign --sign "$APPLE_SIGNING_IDENTITY" --timestamp "$DMG"

  step "Notarize"
  xcrun notarytool submit "$DMG" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER" \
    --wait --output-format json | tee "$OUT/notary.json"
  STATUS="$(jq -r .status "$OUT/notary.json")"
  if [[ "$STATUS" != "Accepted" ]]; then
    xcrun notarytool log "$(jq -r .id "$OUT/notary.json")" \
      --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER" || true
    fail "notarization: $STATUS"
  fi
  xcrun stapler staple "$DMG" && xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"

  step "Update feed"
  # Sparkle's own tool, from the package the archive resolved; the EdDSA key comes in on stdin, never on disk.
  [[ -n "${SPARKLE_PRIVATE_KEY:-}" ]] || fail "SPARKLE_PRIVATE_KEY is not set"
  REPOSITORY_URL="$(workspace_package repository)"
  APPCAST_TOOL="$OUT/DerivedData/SourcePackages/artifacts/sparkle/Sparkle/bin/generate_appcast"
  [[ -x "$APPCAST_TOOL" ]] || fail "missing $APPCAST_TOOL"
  echo "$SPARKLE_PRIVATE_KEY" | "$APPCAST_TOOL" --ed-key-file - --link "$REPOSITORY_URL" \
    --download-url-prefix "$REPOSITORY_URL/releases/download/$TAG/" -o "$DIST/appcast.xml" "$DIST"
  grep -q "sparkle:edSignature" "$DIST/appcast.xml" || fail "the appcast has no signature"
else
  echo "dry run: not signed or notarized"
fi

# --- Outputs --------------------------------------------------------------------------------------------------------
step "Done"
ls -lh "$DIST"
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  {
    echo "display_name=$DISPLAY_NAME"
    echo "version=$VERSION"
    echo "dist=$DIST"
  } >>"$GITHUB_OUTPUT"
fi
