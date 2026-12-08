# Releasing the Mac app

A release is a `v*` tag pushed by the repo owner. `.github/workflows/release.yml` builds, signs, notarizes and publishes
it. The workflow calls `scripts/release-macos.sh`, which you can also run on a Mac.

## Cut a release

1. Set the version in `Cargo.toml` `[workspace.package] version`. It is the only place the version is written. The
   first native release is `2.0.0`.
2. Commit it on `main`, then tag and push the tag:
   ```sh
   git tag v2.0.0
   git push origin v2.0.0
   ```
   The tag must be `v` + that version, or the run stops before building.
3. Watch the run: `gh run watch`. If it fails, fix the cause, then re-run it from Actions (or delete and re-push the
   tag).
4. Check the release page. It should have:
   - `<name>-<version>.dmg`: notarized and stapled.
   - `<name>-<version>.app.tar.gz`: the update archive.
   - `appcast.xml`: the Sparkle feed.
   - `latest.json`: only while `TAURI_BRIDGE` is `"1"`.
5. Check that updates find the release:
   ```sh
   curl -sL https://github.com/<owner>/<repo>/releases/latest/download/appcast.xml | head
   curl -sL https://github.com/<owner>/<repo>/releases/latest/download/latest.json
   ```

The app's name, bundle ID and version all come from `Cargo.toml`. The bundle ID must stay the one installed apps carry;
the script stops if `[workspace.metadata.identity] bundle_id` changes.

## What the workflow runs

| Step | What |
|---|---|
| Guard | Runs only for `v*` tags, only in the owner's repo (not a fork), only when the owner started it. `environment: release`. |
| Runner | GitHub-hosted `xcode-27` (Apple silicon, macOS 27). Uses the newest release Xcode on it and fails below Xcode 26. |
| Rust | `rustup toolchain install` reads `rust-toolchain.toml`. Rust cache on the workspace root. No Node. |
| XcodeGen | Pinned release zip, checked against its SHA-256. |
| Build | `scripts/build-llama-server.sh`, then `scripts/build-xcframework.sh --release`. |
| Signing | Imports the Developer ID certificate into a temporary keychain, which is deleted at the end. |
| `scripts/release-macos.sh` | Archive and export (Developer ID). Checks bundle ID, name, version, minimum macOS, icon, App Intents and the code signature. Then the DMG, notarization (`notarytool --wait`), staple and validate, the update archive, a signed `appcast.xml` and, during the transition, a signed `latest.json`. |
| Release | `gh release create` with those files. The title is the display name and the tag. |

Run it on a Mac without signing:

```sh
scripts/build-llama-server.sh
scripts/build-xcframework.sh --release
scripts/release-macos.sh --dry-run
```

Output goes to `target/release-macos/dist/`. A dry run signs to run locally and skips notarization. It makes the
Sparkle and Tauri signatures only if `SPARKLE_PRIVATE_KEY` or `TAURI_SIGNING_PRIVATE_KEY` is set in your shell.

## Secrets

All secrets are **repository** secrets. The job runs in the `release` environment, which has no secrets of its own.

| Secret | Used for | Status |
|---|---|---|
| `APPLE_CERTIFICATE` | Developer ID Application certificate, `.p12`, base64 | Kept |
| `APPLE_CERTIFICATE_PASSWORD` | Its password | Kept |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: <Name> (<TEAMID>)` | Kept |
| `APPLE_TEAM_ID` | Team ID, for signing and the export | Kept |
| `APPLE_API_KEY` | App Store Connect API key ID (notarytool `--key-id`) | Kept |
| `APPLE_API_ISSUER` | Its issuer ID (`--issuer`) | Kept |
| `APPLE_API_KEY_P8_BASE64` | The key's `.p8`, base64 (`--key`) | Kept |
| `TAURI_SIGNING_PRIVATE_KEY` | The old updater key. Signs the update archive for `latest.json`. | Kept for the transition, then retire |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password | Kept for the transition, then retire |
| `SPARKLE_PRIVATE_KEY` | Sparkle EdDSA private key. Signs the update in `appcast.xml`. | **New** |

## Create the Sparkle key (once)

Run this on your Mac, from the repo folder. The key goes into your login Keychain, then into the repo secret. Its
public half goes into the app's Info.plist as `SUPublicEDKey`.

```sh
# 1. Get the pinned Sparkle tools (the version scripts/release-macos.sh uses) and check the download.
SPARKLE_DIR="$(mktemp -d)"
curl -fsSL -o "$SPARKLE_DIR/Sparkle.tar.xz" \
  https://github.com/sparkle-project/Sparkle/releases/download/2.10.1/Sparkle-2.10.1.tar.xz
echo "1a856d2a9edb8e628de88121d7be04cf0e2167f8641650b78fca00b14244cf27  $SPARKLE_DIR/Sparkle.tar.xz" | shasum -a 256 -c -
tar -xf "$SPARKLE_DIR/Sparkle.tar.xz" -C "$SPARKLE_DIR"

# 2. Generate the key pair in your login Keychain (allow the Keychain prompt). It prints the SUPublicEDKey value.
#    If a key already exists, it reuses that key and does not replace it.
"$SPARKLE_DIR/bin/generate_keys"
"$SPARKLE_DIR/bin/generate_keys" -p        # prints the public key again, any time

# 3. Export the private key to a private folder (mktemp -d is readable only by you).
KEY_DIR="$(mktemp -d)"
"$SPARKLE_DIR/bin/generate_keys" -x "$KEY_DIR/sparkle-private-key"

# 4. Back up the private key in a password manager now: paste the file's contents into a new secure note.
#    Without it, you can't sign updates that installed apps will accept.
cat "$KEY_DIR/sparkle-private-key"

# 5. Store it as the repo secret, then delete the exported file.
gh secret set SPARKLE_PRIVATE_KEY < "$KEY_DIR/sparkle-private-key"
rm -rf "$KEY_DIR" "$SPARKLE_DIR"
gh secret list
```

The key stays in your login Keychain ("Private key for signing Sparkle updates"). Never commit the key, and never
generate a new one: apps already installed accept only updates signed with this key.

## Moving users off the Tauri app

The installed Tauri app checks
`https://github.com/<owner>/<repo>/releases/latest/download/latest.json`. While the workflow has
`TAURI_BRIDGE: "1"`, each release also publishes a `latest.json`. It points at the native app's update archive and is
signed with `TAURI_SIGNING_PRIVATE_KEY`, using the same Tauri CLI version (2.12.5) that signed the old updates. A Tauri
install then offers the new version, verifies the signature and replaces itself with the native app. The data folder and
database open unchanged because the bundle ID and display name are the same (docs/adr/0012). The Keychain item and the
privacy permissions (microphone, screen recording) are tied to the code signature: they carry over only if the native
app is signed by the same Developer ID team. Test this on a Mac with 1.13.5 installed before the first release
(docs/handoff/release-ci.md). From then on Sparkle reads `appcast.xml`.

This was checked against the code that shipped in 1.13.5 (tauri-plugin-updater 2.14.1, tauri 2.12.6):
- **No identity check.** On macOS the updater unpacks the `.tar.gz` (dropping each entry's first path component) and
  swaps the result in at the installed `.app` path. It does not compare the bundle ID or the name
  (`updater.rs`, `install_inner` for macOS).
- **Version.** It installs any version greater than the running one; `2.0.0` > `1.13.5`. The version inside the
  signature must equal the manifest's version, and the script signs with `--app-version`.
- **Relaunch.** The restart reads `CFBundleExecutable` from the new bundle's Info.plist (`process.rs`,
  `restart_macos_app`), so it works whatever the native binary is called.
- **The archive.** It must contain only `<name>.app/` at the top and no `._` entries. The script checks both.

Keep `TAURI_BRIDGE: "1"` until you're confident the remaining Tauri installs have updated. Each release while it is on
also gives them a working `latest.json`. Then set it to `"0"` and delete the two `TAURI_*` secrets.

If an install can't update this way, the user downloads the DMG and drags the app over the old one. The bundle ID and
the path are the same, so their data stays.
