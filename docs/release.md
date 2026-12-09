# Releasing the Mac app

A release is a `v*` tag pushed by the repo owner. `.github/workflows/release.yml` builds the app, signs it with the
Developer ID, notarizes it and publishes one file on the release page: `<name>-<version>.dmg`, notarized and stapled.
There is no in-app updater: install a new version from its DMG over the old app (same path and bundle ID, so the data
stays).

## Cut a release

1. The version is `Cargo.toml` `[workspace.package] version`, the only place it is written.
2. Commit it, then tag that commit with `v` + the version and push the tag:
   ```sh
   git tag v2.0.0
   git push origin v2.0.0
   ```
   A tag that doesn't match the version stops the run before it builds.
3. `gh run watch`. If it fails, fix the cause and re-run the job from Actions.
4. Download the DMG from the release page, open it, drag the app to Applications.

## What the workflow runs

| Step | What |
|---|---|
| Guard | Only `v*` tags, only the owner's repo (never a fork), only started by the owner; `environment: release`. |
| Runner | GitHub-hosted `xcode-27` (Apple silicon); the newest release Xcode on it, 26 or later. |
| Build | Rust from `rust-toolchain.toml`, pinned XcodeGen, `scripts/build-llama-server.sh`, `scripts/build-xcframework.sh --release`. |
| Signing | The Developer ID certificate in a temporary keychain, deleted at the end. |
| `scripts/release-macos.sh` | Archive and Developer ID export (`macos/ExportOptions.plist`); checks bundle ID, name, version, minimum macOS, icon, App Intents and the signature; the DMG; notarization; staple. |
| Release | `gh release create` with the DMG and generated notes. |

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

The Tauri updater secrets (`TAURI_SIGNING_PRIVATE_KEY`, `…_PASSWORD`) are no longer read; delete them with
`gh secret delete`.
