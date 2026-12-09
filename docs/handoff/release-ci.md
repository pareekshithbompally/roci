# Handoff: release CI for the native Mac app

> Superseded 2026-12-10 by `docs/release.md`: one user, so Sparkle, the Tauri bridge and the update archive were dropped;
> a release is the notarized DMG alone. Kept for history.

The release-workflow session wrote this file for the Phase 2 session. It owns only these files:
`.github/workflows/release.yml`, `scripts/release-macos.sh`, `docs/release.md` and this file. Nothing else was edited.
How to cut a release and the secrets: `docs/release.md`.

## What changed

| File | Change |
|---|---|
| `.github/workflows/release.yml` | New. Replaces `legacy/ci/release.yml` (Tauri). Same guard (v* tags, owner only, no forks), `environment: release`, `permissions: {}` with only `contents: write` on the job, actions pinned by SHA, `persist-credentials: false`. Node removed. Rust from `rust-toolchain.toml`. XcodeGen is a pinned, checksum-verified zip. The release is made with `gh release create`, so the third-party release action is gone. |
| `scripts/release-macos.sh` | New. Archive, Developer ID export, checks (identity, version, minimum macOS, icon, App Intents, signature), DMG, notarization, staple, update archive, Sparkle `appcast.xml`, and the transition `latest.json`. `--dry-run` signs to run locally and skips notarization. Sources `scripts/read-config.sh`. |
| `docs/release.md` | New. How to release, all secrets, creating the Sparkle key, moving Tauri users over. |

The guard is now `github.repository_owner == '<owner>' && github.actor == '<owner>' && !github.event.repository.fork`
instead of comparing the full `owner/repo` slug. It is the same in practice, and it keeps the app name out of the file.

The script writes only under `target/release-macos/`, which is already gitignored.

## Runner and Xcode minimums

- **Runner:** `xcode-27`. It is GitHub-hosted, arm64, on macOS 27 with Xcode 27.0, 27.1 and 27.2 (27.2 is picked),
  as listed in the `actions/runner-images` README and `images/macos/xcode-27-arm64-Readme.md` (image 20261123).
  If that label ever stops working, use `macos-26`: arm64, macOS 26, newest Xcode 26.6.
- **Xcode:** 26 or later. The app uses the macOS 26 SDK (FoundationModels, SpeechAnalyzer, Liquid Glass) and targets
  macOS 26.0 (ADR 0022, `.cargo/config.toml`). The workflow's `MIN_XCODE: "26"` fails the run on anything older.
  Developed locally on Xcode 27.2.
- **actionlint:** 1.7.12 doesn't know the `xcode-27` label yet. Lint with
  `actionlint -ignore 'label "xcode-27" is unknown'`, or add a `.github/actionlint.yaml` (not mine to add) with
  `self-hosted-runner: { labels: [xcode-27] }`.

## What the Phase 2 session must provide

1. **`scripts/build-macos.sh --release --project-only`** (done in e6633c2d): builds the release backend and
   llama-server, generates `macos/Mac.xcodeproj` and exits. The release script passes `--release`; without it the debug
   XCFramework would replace the release one. CI's earlier build steps make this call mostly incremental. The release
   script finds the project and the one non-test scheme (`Mac`) itself.
2. **Version:** `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION` are both `${APP_VERSION}` (done in 453cfbf3).
   Sparkle compares `CFBundleVersion`, and the script fails a release unless both keys equal the version.
   **Open: bump `Cargo.toml` to `2.0.0`** for the first native release (step 7); I don't own `Cargo.toml`.
3. **Bundle:** `PRODUCT_NAME` = the display name, so the bundle is `<display name>.app`, the same path as the installed
   Tauri app. `CFBundleIdentifier` = `bundle_id`, `CFBundleDisplayName` = `display_name`, and `LSMinimumSystemVersion`
   = `MACOSX_DEPLOYMENT_TARGET` exactly (`26.0`). The script checks all of them.
4. **Release signing settings in `project.yml`:** `ENABLE_HARDENED_RUNTIME: YES`, and the entitlements file (port
   `entitlements.plist` from the old app). The script passes `CODE_SIGN_STYLE=Manual`, `CODE_SIGN_IDENTITY`,
   `DEVELOPMENT_TEAM` and `OTHER_CODE_SIGN_FLAGS=--timestamp` on the command line, so don't hard-code a team.
   The bundled `llama-server` must be signed on copy, with the hardened runtime and a timestamp, or notarization fails.
5. **`macos/ExportOptions.plist`:** `method` = `developer-id`, `signingStyle` = `manual`, `signingCertificate` =
   `Developer ID Application`. Leave out `teamID`; the script adds it from the `APPLE_TEAM_ID` secret.
6. **Sparkle in `project.yml`:** Swift package `https://github.com/sparkle-project/Sparkle`, `exactVersion: 2.10.1`
   (the same version as the release tools), linked to the app target (`macos/Platform/Updates/`).
7. **Info.plist keys:**
   - `SUFeedURL` = `https://github.com/<owner>/<repo>/releases/latest/download/appcast.xml`. The script expects this
     exact value, built from `Cargo.toml` `repository`; deriving it the same way in `build-macos.sh` keeps one source.
   - `SUPublicEDKey` = **pending**. The user generates the key (`docs/release.md`) and adds the public key here.
   The script fails a real release if either key is missing. A dry run only warns.
8. **Icon and App Intents:** `CFBundleIconName` set and compiled into `Assets.car` (from `macos/Resources/AppIcon.icon`),
   and the App Intents extracted to `Contents/Resources/Metadata.appintents` with at least one action. Both are checked.
9. **Same Developer ID team as the Tauri app.** The Keychain item (`<display name> Safe Storage`) and the privacy
   permissions are tied to the code signature, so a different team would prompt or reset them.

## The Tauri migration (checked)

Checked in the source of the versions 1.13.5 shipped (tauri-plugin-updater 2.14.1, tauri 2.12.6, tauri-cli 2.12.5).
Details are in `docs/release.md`. The updater takes any `.app` in the `.tar.gz`: it swaps it in at the installed path
without checking the bundle ID or name, and relaunches through the new Info.plist's `CFBundleExecutable`. So the bridge
works, and no fallback is needed for the mechanism itself. The parts not yet tested on a real machine are in the next
section.

## Open questions

- **Test before tagging 2.0.0.** Install the 1.13.5 DMG on a test Mac, then publish 2.0.0. Confirm that:
  - the Tauri app offers the update and relaunches as the native app;
  - the data opens;
  - the Keychain item is read without a prompt;
  - microphone and screen permissions are kept.
  If the native app is unsigned or differently signed at that point, expect prompts. If the update fails on a test Mac,
  the fallback is to tell users to install the DMG over the old app (same path, same bundle ID).
- **Installs older than 1.13.5:** only the 2.14.1 updater was read. Earlier 2.x plugins use the same `darwin-aarch64`
  key and `.tar.gz` install, but that wasn't checked.
- **How long to keep `TAURI_BRIDGE: "1"`:** once a release ships without `latest.json`, any Tauri app that hasn't
  updated yet gets a 404 and stays on 1.13.5. I suggest keeping the bridge on for a few releases. It costs one extra
  file per release.
- **DMG layout:** a plain `hdiutil` image with the app and an Applications link. The Tauri DMG's window size and icon
  positions are gone. Say if you want a layout.
- **Sparkle:** the feed holds only the newest release, with no delta updates and no release notes. Notes would be a
  `<name>-<version>.md` beside the archive.
- **Sandbox:** this assumes the app isn't sandboxed. Sparkle in a sandboxed app needs its XPC services set up.
- **Not run yet:** the dry run waits until `scripts/build-macos.sh --project-only` exists and the app builds. So far
  actionlint and shellcheck pass.
