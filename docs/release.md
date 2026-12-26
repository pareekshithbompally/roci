# Releasing the Mac app

A release is a `v*` tag pushed by the repo owner. `.github/workflows/release.yml` builds the app, signs it with the
Developer ID and notarizes it into one file, `<name>-<version>.dmg`, notarized and stapled, which it keeps as the run's
download for 7 days, with its update feed (`appcast.xml`, signed by Sparkle's EdDSA key). The owner then publishes
both from their Mac, so the release is theirs, not a bot's. The app updates itself with Sparkle from the latest
release's `appcast.xml` (Check for Updates… in the app menu and the menu bar item); 2.0.1 and earlier have no updater
and install 2.0.2 from its DMG once.

## Cut a release

Before it, compare Roci's OpenAI voices with OpenAI's published ones:

```bash
curl -sf https://raw.githubusercontent.com/openai/openai-openapi/master/openapi.yaml | scripts/check-voices.py
```

Groq publishes no list
to read, so look at its page (console.groq.com/docs/text-to-speech/orpheus) and compare it with
`crates/ai/src/providers/groq.rs`.

1. The version is `Cargo.toml` `[workspace.package] version`, the only place it is written. Each number runs
   to 10, then the one before it goes up and it starts again at 0: 2.2.9, 2.2.10, 2.3.0; 2.10.10, 3.0.0.
2. Commit it, then tag that commit with `v` + the version and push the tag:
   ```sh
   git tag v2.0.0
   git push origin v2.0.0
   ```
   A tag that doesn't match the version stops the run before it builds.
3. `gh run watch`. If it fails, fix the cause and re-run the job from Actions.
4. Publish it, as yourself, from the repo folder:
   ```sh
   RUN=$(gh run list --workflow release.yml --branch v2.0.0 --limit 1 --json databaseId --jq '.[0].databaseId')
   gh run download "$RUN" --name dmg --dir /tmp/roci-release
   gh release create v2.0.0 /tmp/roci-release/*.dmg /tmp/roci-release/appcast.xml --verify-tag --title "Roci v2.0.0" --generate-notes
   ```
5. Open the DMG, drag the app to Applications.

## The iPhone app, to TestFlight

```sh
APPLE_API_KEY=<key id> APPLE_API_ISSUER=<issuer id> scripts/release-ios.sh   # --no-upload stops at the .ipa
```

It archives the Release build (the app, its keyboard and its widgets), signs it with Xcode's own account and sends it to App Store Connect; the key's `.p8` is in
`~/.appstoreconnect/private_keys`. The version is the Mac's; the build number is the time, so each upload is new. The app
works only with a Mac app that has pairing: release or build that first, from the same commit.

## The website

getroci.app lives in its own repo, `roci-site`, so the host's GitHub app has no access to this one. It asks GitHub for the
latest release, shows its version and downloads its `Roci-<version>.dmg`, within 5 minutes of publishing. A release needs
no change there, as long as the DMG keeps that name.

## What the workflow runs

| Step | What |
|---|---|
| Guard | Only `v*` tags, only the owner's repo (never a fork), only started by the owner; `environment: release`. |
| Runner | GitHub-hosted `xcode-27` (Apple silicon); the newest release Xcode on it, 26 or later. |
| Build | Rust from `rust-toolchain.toml`, pinned XcodeGen, `scripts/build-llama-server.sh`, `scripts/build-xcframework.sh --release`. |
| Signing | The Developer ID certificate in a temporary keychain, deleted at the end. |
| `scripts/release-macos.sh` | Archive and Developer ID export (`macos/ExportOptions.plist`); checks bundle ID, name, version, minimum macOS, icon, App Intents (at least one action) and the signature (every executable on the hardened runtime); the DMG; notarization; staple. |
| Hand-over | The DMG as the run's download (`actions/upload-artifact`, kept 7 days). The job can only read the repo; it creates no release. |

Try it on a Mac without signing:

```sh
scripts/build-llama-server.sh
scripts/build-xcframework.sh --release
scripts/release-macos.sh --dry-run
```

The DMG lands in `target/release-macos/dist/`, signed to run locally and not notarized.

## Secrets (repository secrets)

| Secret | Used for |
|---|---|
| `APPLE_CERTIFICATE` | Developer ID Application certificate, `.p12`, base64 |
| `APPLE_CERTIFICATE_PASSWORD` | Its password |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: <Name> (<TEAMID>)` |
| `APPLE_TEAM_ID` | Team ID, for signing and the export |
| `APPLE_API_KEY` | App Store Connect API key ID (notarytool `--key-id`) |
| `APPLE_API_ISSUER` | Its issuer ID (`--issuer`) |
| `APPLE_API_KEY_P8_BASE64` | The key's `.p8`, base64 (`--key`) |
| `SPARKLE_PRIVATE_KEY` | Sparkle's EdDSA private key (`generate_keys -x`), signs the DMG in `appcast.xml`; its public key is `sparkle_public_key` in `Cargo.toml` |

The Tauri updater secrets (`TAURI_SIGNING_PRIVATE_KEY`, `…_PASSWORD`) are no longer read; delete them with
`gh secret delete`.
