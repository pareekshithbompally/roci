# Plan: release 2.0.0, the first native Mac app

Read 2026-12-10: `docs/release.md`, `docs/handoff/release-ci.md`, `.github/workflows/release.yml`,
`scripts/release-macos.sh`, `macos/project.yml`, `macos/Resources/{Info.plist,Mac.entitlements}`,
`docs/plans/phase-2-macos.md` (Step 7), `docs/parity.md`, `gh secret list`.

## Where it stands

The pipeline is built: a `v*` tag runs `release.yml`, which builds, signs, notarizes, makes the DMG, the update archive,
a signed Sparkle `appcast.xml` and the Tauri bridge `latest.json`, and publishes the release. What is missing:

| Needed | State |
|---|---|
| Workflow, release script, docs | Done (`release.yml`, `scripts/release-macos.sh`, `docs/release.md`) |
| Hardened runtime, entitlements, llama-server signed on copy | Done in `project.yml` |
| Version from `Cargo.toml` into the bundle | Done (`MARKETING_VERSION` = `CURRENT_PROJECT_VERSION` = `APP_VERSION`) |
| Apple secrets (certificate, team, notary key) and Tauri key | Set in the repo |
| `macos/ExportOptions.plist` | **Missing**: the real release fails at Export |
| Sparkle in the app (package, updater, Check for Updates…) | **Missing**: no `Sparkle` package, no `macos/Platform/Updates/` |
| `SUFeedURL`, `SUPublicEDKey` in Info.plist | **Missing**: the script fails a real release without them |
| `SPARKLE_PRIVATE_KEY` secret | **Missing**: needs the one-time key (`docs/release.md`) |
| Version `2.0.0` | `Cargo.toml` is still `1.13.5` |
| The code on `main` | The work is on `rebuild/phase-2-macos`, 200 commits ahead |
| Ship bar | `docs/parity.md` has 519 rows `todo`, 97 `done`; Phase 2's "Done when" is unticked |
| Tauri → native test on a Mac with 1.13.5 | Not done |

## Decisions for you

1. **Ship bar.** Release when every parity row is done or deferred (the plan's rule), or set a 2.0 cut: the rows that
   must ship, the rest deferred by ADR. The checklist was never ticked as screens landed, so many `todo` rows are
   likely done; a pass to tick them comes first either way.
2. **Branching.** The release is tagged on `main`; how `rebuild/phase-2-macos` gets there (merge, squash, PR) is yours.
3. **First release as a draft.** The workflow publishes at once, and every Tauri install updates from `latest.json`
   within hours. I suggest the first run creates a **draft** (one flag), you test it, then you publish.

## Steps

### 1. Sparkle in the app (code, one session)
- `macos/project.yml`: package `https://github.com/sparkle-project/Sparkle`, `exactVersion: 2.10.1` (the release tools'
  version), linked to the `Mac` target.
- `macos/Platform/Updates/Updater.swift`: `SPUStandardUpdaterController` started at launch; App menu
  **Check for Updates…** (`CommandGroup(after: .appInfo)`); Settings › General **Check for updates automatically**
  bound to `automaticallyChecksForUpdates`.
- Info.plist: `SUFeedURL` = `$(SPARKLE_FEED_URL)`, built by `build-macos.sh` from `Cargo.toml` `repository`
  (`…/releases/latest/download/appcast.xml`, the exact value the release script checks); `SUPublicEDKey` =
  `$(SPARKLE_PUBLIC_KEY)` from a new `Cargo.toml` `[workspace.metadata.identity] sparkle_public_key`, so it is written
  once like the other identity values (ADR 0019).
- About › Acknowledgements: Sparkle (MIT).
- Not sandboxed (checked: no sandbox entitlement), so Sparkle needs no XPC services.

### 2. Export options (code)
- `macos/ExportOptions.plist`: `method` `developer-id`, `signingStyle` `manual`, `signingCertificate`
  `Developer ID Application`, no `teamID` (the script adds it from the secret).

### 3. Sparkle key (you, once, ~5 min)
- Run the block in `docs/release.md` › Create the Sparkle key: it makes the key in your login Keychain, prints the
  public key, and sets `SPARKLE_PRIVATE_KEY`. Back the private key up in your password manager first.
- Put the printed public key in `Cargo.toml` `sparkle_public_key` (step 1 reads it).

### 4. Dry run on this Mac
```sh
scripts/build-llama-server.sh
scripts/build-xcframework.sh --release
scripts/release-macos.sh --dry-run
```
Every check runs except Developer ID signing and notarization: identity, version, minimum macOS, icon, App Intents,
DMG and the update archive. Output in `target/release-macos/dist/`. Open the DMG, install, launch, and confirm the app
runs from `/Applications` (the release backend and llama-server, not the debug ones).

### 5. Draft the first release (CI)
- One-line change for this run: `gh release create … --draft` in `release.yml`.
- Bump `Cargo.toml` `[workspace.package] version` to `2.0.0` on `main`, then:
  ```sh
  git tag v2.0.0 && git push origin v2.0.0
  gh run watch
  ```
- The draft holds the notarized DMG, the archive, `appcast.xml`, `latest.json`; nothing is public yet.

### 6. Test before publishing (a Mac with 1.13.5 and real data; back up `~/Library/Application Support/<app>` first)
- Install the draft's DMG over 1.13.5, as a user without the updater would.
- Data opens; the database migrates to the current schema (v22); meetings, notes, chats and settings are there.
- The Keychain item reads without a prompt; microphone, screen recording, calendar and reminders permissions hold (same
  Developer ID team as the Tauri app).
- Sparkle: Check for Updates… reaches the feed (after publishing, it reports up to date).
- The Tauri updater path itself was checked against its source (`docs/release.md`); it is exercised for real once
  published, on a second test Mac left on 1.13.5.

### 7. Publish
- Publish the draft (`gh release edit v2.0.0 --draft=false`), revert the `--draft` flag.
- `curl -sL …/releases/latest/download/appcast.xml | head` and `…/latest.json`: both resolve.
- On the second test Mac: 1.13.5 offers the update, relaunches as 2.0.0, data and permissions hold.

### 8. After
- Keep `TAURI_BRIDGE: "1"` for a few releases, then `"0"` and delete the two `TAURI_*` secrets.
- Step 7 of Phase 2: delete `legacy/`; address Dependabot alerts outside it.
- `.github/actionlint.yaml` with `self-hosted-runner: { labels: [xcode-27] }`, so actionlint knows the runner.

## Risks
- **Every Tauri user updates on publish.** A bug in 2.0.0 reaches all of them within hours; the draft and the test in
  step 6 are the guard. A bad release is pulled by publishing 2.0.1, never by deleting (installed apps follow `latest`).
- **The v22 migration** drops old notes' bold and colours (text and lists stay); say so in the release notes.
- **Debug-only switches** (`--mock`, `MD_PERF`) don't reach Release builds; confirm in the dry run's app.
