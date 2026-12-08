#!/usr/bin/env bash
# Builds, signs, notarizes and packages the Mac app for a release (docs/release.md). The release workflow runs it after
# scripts/build-llama-server.sh and scripts/build-xcframework.sh --release; it runs the same way on a Mac.
#
# Usage: scripts/release-macos.sh [--dry-run]
#   (default)  Developer ID signing, notarization, Sparkle and Tauri signatures. Needs the variables below.
#   --dry-run  signs to run locally and skips notarization. The Sparkle and Tauri signatures are made only when their
#              keys are in the environment. Everything else (identity, icon, App Intents, DMG, archive) is checked.
#
# Environment (release mode):
#   APPLE_SIGNING_IDENTITY, APPLE_TEAM_ID       Developer ID Application identity, in an unlocked keychain
#   APPLE_API_KEY, APPLE_API_ISSUER             App Store Connect API key id and issuer, for notarytool
#   APPLE_API_KEY_PATH                          path of that key's .p8 file
#   SPARKLE_PRIVATE_KEY                         EdDSA private key (generate_keys -x), signs the appcast entry
#   TAURI_BRIDGE=1                              also write latest.json for installed Tauri apps (transition release)
#   TAURI_SIGNING_PRIVATE_KEY[_PASSWORD]        the old updater key, signs the archive for latest.json
#   RELEASE_TAG                                 the pushed tag; must be v<workspace version>
#   GITHUB_REPOSITORY                           owner/name for download URLs (default: Cargo.toml repository)
#   GITHUB_OUTPUT                               when set, the produced paths are written there for later steps
#
# Output: target/release-macos/dist/ — the DMG, the update archive (<name>-<version>.app.tar.gz, used by Sparkle and the
# Tauri updater alike), appcast.xml and, for the transition, latest.json.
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
TOOLS="$OUT/tools"

# Pinned tools: version, URL and SHA-256 (from the GitHub release's published digest).
SPARKLE_VERSION="2.10.1"
SPARKLE_URL="https://github.com/sparkle-project/Sparkle/releases/download/$SPARKLE_VERSION/Sparkle-$SPARKLE_VERSION.tar.xz"
SPARKLE_SHA256="1a856d2a9edb8e628de88121d7be04cf0e2167f8641650b78fca00b14244cf27"
# The Tauri CLI that signed the old app's updates (legacy package-lock.json): same signature format, no Node.
TAURI_CLI_VERSION="2.12.5"
TAURI_CLI_URL="https://github.com/tauri-apps/tauri/releases/download/tauri-cli-v$TAURI_CLI_VERSION/cargo-tauri-aarch64-apple-darwin.zip"
TAURI_CLI_SHA256="bae2db07d3962d096acdb758b0e35f93e3e6b6db5443cea370b2718a907a5216"

# The bundle ID existing installs carry. Updates, the Keychain item, permissions and the data folder all depend on it,
# so it must never change (docs/adr/0012). The one place it is repeated outside Cargo.toml, as a guard.
INSTALLED_BUNDLE_ID="ai.roci.roci"

fail() { echo "release: $*" >&2; exit 1; }
step() { echo; echo "==> $*"; }
plist() { /usr/libexec/PlistBuddy -c "Print :$1" "$2" 2>/dev/null || true; }

fetch_tool() { # name url sha256 -> unpacked into $TOOLS/name
  local name="$1" url="$2" sha="$3" file="$TOOLS/${2##*/}"
  [[ -d "$TOOLS/$name" ]] && return 0
  mkdir -p "$TOOLS/$name"
  curl -fsSL --retry 3 -o "$file" "$url"
  echo "$sha  $file" | shasum -a 256 -c - >/dev/null || fail "$name: checksum mismatch for $url"
  case "$file" in
    *.zip) unzip -q "$file" -d "$TOOLS/$name" ;;
    *) tar -xf "$file" -C "$TOOLS/$name" ;;
  esac
}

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
REPO="${GITHUB_REPOSITORY:-$(awk -F'"' '/^repository *=/ {print $2}' "$ROOT_DIR/Cargo.toml" | sed 's#^https://github.com/##')}"
[[ "$REPO" == */* ]] || fail "could not tell the GitHub repository (set GITHUB_REPOSITORY)"
STEM="${DISPLAY_NAME// /-}-$VERSION"
DOWNLOAD_PREFIX="https://github.com/$REPO/releases/download/$TAG/"
FEED_URL="https://github.com/$REPO/releases/latest/download/appcast.xml"

if [[ "$DRY_RUN" == 0 ]]; then
  for var in APPLE_SIGNING_IDENTITY APPLE_TEAM_ID APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH SPARKLE_PRIVATE_KEY; do
    [[ -n "${!var:-}" ]] || fail "$var is not set (or pass --dry-run)"
  done
  [[ "${TAURI_BRIDGE:-0}" != 1 || -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]] || fail "TAURI_BRIDGE=1 needs TAURI_SIGNING_PRIVATE_KEY"
fi
echo "release: $DISPLAY_NAME $VERSION ($BUNDLE_ID), macOS $MIN_MACOS+, $REPO $TAG$([[ $DRY_RUN == 1 ]] && echo ', dry run')"

rm -rf "$OUT/DerivedData" "$OUT/archive.xcarchive" "$OUT/export" "$OUT/dmg" "$OUT/updates" "$DIST"
mkdir -p "$DIST"

# --- Project, archive, export ---------------------------------------------------------------------------------------
step "Project"
# --release: the release backend (XCFramework) and llama-server; without it the debug XCFramework would replace them.
"$ROOT_DIR/scripts/build-macos.sh" --release --project-only
PROJECTS=("$ROOT_DIR"/macos/*.xcodeproj)
[[ ${#PROJECTS[@]} == 1 && -d "${PROJECTS[0]}" ]] || fail "expected one macos/*.xcodeproj, found: ${PROJECTS[*]}"
PROJECT="${PROJECTS[0]}"
# The app scheme is the project's only scheme that is not a test scheme.
SCHEMES=()
while IFS= read -r scheme; do SCHEMES+=("$scheme"); done < <(
  xcodebuild -list -json -project "$PROJECT" | jq -r '.project.schemes[] | select(test("Tests$") | not)'
)
[[ ${#SCHEMES[@]} == 1 ]] || fail "expected one app scheme in $PROJECT, found: ${SCHEMES[*]:-none}"
SCHEME="${SCHEMES[0]}"
echo "project ${PROJECT#"$ROOT_DIR"/}, scheme $SCHEME"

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
  [[ -f "$EXPORT_OPTIONS" ]] || fail "missing $EXPORT_OPTIONS (docs/handoff/release-ci.md)"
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
# Installed apps sit at /Applications/<display name>.app; the DMG and both updaters keep that path.
[[ "$APP_NAME" == "$DISPLAY_NAME.app" ]] || fail "the bundle is $APP_NAME, expected $DISPLAY_NAME.app"
echo "$APP_NAME: $BUNDLE_ID $VERSION, executable $EXECUTABLE"

if [[ "$(plist SUFeedURL "$INFO")" != "$FEED_URL" || -z "$(plist SUPublicEDKey "$INFO")" ]]; then
  msg="Info.plist needs SUFeedURL = $FEED_URL and SUPublicEDKey (docs/handoff/release-ci.md)"
  if [[ "$DRY_RUN" == 1 ]]; then echo "warning: $msg"; else fail "$msg"; fi
fi

step "Icon"
ICON_NAME="$(plist CFBundleIconName "$INFO")"
[[ -n "$ICON_NAME" ]] || fail "CFBundleIconName is not set"
CAR="$APP/Contents/Resources/Assets.car"
[[ -f "$CAR" ]] || fail "Assets.car is missing: the app icon was not compiled"
[[ "$(xcrun assetutil --info "$CAR" | jq --arg n "$ICON_NAME" '[.[] | select(.Name == $n)] | length')" -gt 0 ]] \
  || fail "Assets.car has no image named '$ICON_NAME' (CFBundleIconName)"
echo "icon $ICON_NAME"

step "App Intents"
ACTIONS="$APP/Contents/Resources/Metadata.appintents/extract.actionsdata"
[[ -f "$ACTIONS" ]] || fail "Metadata.appintents is missing: the App Intents were not extracted"
INTENTS="$(jq '.actions | length' "$ACTIONS")"
[[ "$INTENTS" -gt 0 ]] || fail "Metadata.appintents lists no actions"
echo "$INTENTS actions"

step "Code signature"
codesign --verify --deep --strict --verbose=2 "$APP"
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
  # The DMG's ticket also covers the app inside it, so the app staples too: updates then open offline.
  xcrun stapler staple "$DMG" && xcrun stapler validate "$DMG"
  xcrun stapler staple "$APP" && xcrun stapler validate "$APP"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
  spctl --assess --type execute --verbose=2 "$APP"
else
  echo "dry run: not signed or notarized"
fi

# --- Update archive (Sparkle and the Tauri updater) -----------------------------------------------------------------
step "Update archive"
ARCHIVE="$DIST/$STEM.app.tar.gz"
# The Tauri updater drops the first path component of every entry, so the archive holds exactly <name>.app/ at the top,
# and no AppleDouble (._) entries, which would land outside it.
COPYFILE_DISABLE=1 tar --no-mac-metadata --no-xattrs -czf "$ARCHIVE" -C "$OUT/export" "$APP_NAME"
ENTRIES="$(tar -tzf "$ARCHIVE")"
TOPS="$(cut -d/ -f1 <<<"$ENTRIES" | sort -u)"
[[ "$TOPS" == "$APP_NAME" ]] || fail "the update archive's top level is '$TOPS', expected only $APP_NAME"
if grep -q '\(^\|/\)\._' <<<"$ENTRIES"; then fail "the update archive holds AppleDouble (._) files"; fi

step "Sparkle appcast"
if [[ -n "${SPARKLE_PRIVATE_KEY:-}" ]]; then
  fetch_tool sparkle "$SPARKLE_URL" "$SPARKLE_SHA256"
  mkdir -p "$OUT/updates"
  cp "$ARCHIVE" "$OUT/updates/"
  printf '%s' "$SPARKLE_PRIVATE_KEY" | "$TOOLS/sparkle/bin/generate_appcast" --ed-key-file - \
    --download-url-prefix "$DOWNLOAD_PREFIX" --maximum-deltas 0 -o "$DIST/appcast.xml" "$OUT/updates"
  [[ "$(xmllint --xpath 'count(//enclosure[@*[local-name()="edSignature"]])' "$DIST/appcast.xml")" == 1 ]] \
    || fail "appcast.xml has no signed enclosure"
  grep -q "url=\"$DOWNLOAD_PREFIX${ARCHIVE##*/}\"" "$DIST/appcast.xml" || fail "appcast.xml points elsewhere"
else
  echo "dry run: SPARKLE_PRIVATE_KEY not set, no appcast"
fi

step "Tauri updater manifest (transition)"
if [[ "${TAURI_BRIDGE:-0}" == 1 ]]; then
  if [[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]]; then
    fetch_tool tauri "$TAURI_CLI_URL" "$TAURI_CLI_SHA256"
    # Reads TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD; writes <archive>.sig.
    "$TOOLS/tauri/cargo-tauri" signer sign --app-version "$VERSION" "$ARCHIVE" >/dev/null
    SIGNATURE="$(cat "$ARCHIVE.sig")"
    rm "$ARCHIVE.sig"
  else
    SIGNATURE="unsigned-dry-run"
    echo "dry run: TAURI_SIGNING_PRIVATE_KEY not set, latest.json is unsigned"
  fi
  # Same shape as the old workflow's: installed Tauri apps read releases/latest/download/latest.json.
  jq -n --arg version "$VERSION" --arg notes "$DISPLAY_NAME $VERSION" \
    --arg pub_date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --arg signature "$SIGNATURE" \
    --arg url "$DOWNLOAD_PREFIX${ARCHIVE##*/}" \
    '{version: $version, notes: $notes, pub_date: $pub_date,
      platforms: {"darwin-aarch64": {signature: $signature, url: $url}}}' >"$DIST/latest.json"
else
  echo "TAURI_BRIDGE not set: no latest.json"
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
