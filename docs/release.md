# Releasing the Mac app

A release is a `v*` tag pushed by the repo owner. `.github/workflows/release.yml` builds the app, signs it with the
Developer ID and notarizes it into one file, `<name>-<version>.dmg`, notarized and stapled, which it keeps as the run's
download for 7 days, with its update feed (`appcast.xml`, signed by Sparkle's EdDSA key). The owner then publishes
both from their Mac, so the release is theirs, not a bot's. The app updates itself with Sparkle from the latest
release's `appcast.xml` (Check for Updates… in the app menu and the menu bar item); 2.0.1 and earlier have no updater
and install 2.0.2 from its DMG once.

## Cut a release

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
   cp /tmp/roci-release/Roci-*.dmg /tmp/roci-release/Roci.dmg
   gh release create v2.0.0 /tmp/roci-release/*.dmg /tmp/roci-release/appcast.xml --verify-tag --title "Roci v2.0.0" --generate-notes
   ```
   `Roci.dmg` is the same file under a name that never changes, for getroci.app/download. Published releases are
   immutable, so it can't be added later; without it the site's Download button breaks.
5. Open the DMG, drag the app to Applications.

## The website

`site/` is getroci.app: static files, served by Cloudflare Workers (`site/wrangler.jsonc`). Cloudflare deploys it when a
push to `main` changes `site/`.

`/download` (`site/public/_redirects`) points at v2.2.5's own DMG, because that release has no `Roci.dmg`. Once the next
release is out with one, point it at `releases/latest/download/Roci.dmg`; after that a release needs no change there.

## What the workflow runs

| Step | What |
|---|---|
| Guard | Only `v*` tags, only the owner's repo (never a fork), only started by the owner; `environment: release`. |
| Runner | GitHub-hosted `xcode-27` (Apple silicon); the newest release Xcode on it, 26 or later. |
| Build | Rust from `rust-toolchain.toml`, pinned XcodeGen, `scripts/build-llama-server.sh`, `scripts/build-xcframework.sh --release`. |
| Signing | The Developer ID certificate in a temporary keychain, deleted at the end. |
| `scripts/release-macos.sh` | Archive and Developer ID export (`macos/ExportOptions.plist`); checks bundle ID, name, version, minimum macOS, icon and the signature (every executable on the hardened runtime); the DMG; notarization; staple. |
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
