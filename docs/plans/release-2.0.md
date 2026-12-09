# Plan: release 2.0.0

One user, public repo. The release is a signed, notarized DMG on the GitHub release page, built by the release
workflow on a `v*` tag; no updater, no Tauri bridge, no draft stage. How to cut one: `docs/release.md`.

| # | Step | State |
|---|---|---|
| 1 | Pipeline down to the DMG: Sparkle, Tauri bridge and update archive out; `macos/ExportOptions.plist`; SwiftLint installed on the runner | Done |
| 2 | `Cargo.toml` at `2.0.0` | Done |
| 3 | `rebuild/phase-2-macos` merged into `main` and pushed; the branch deleted | Done with this plan |
| 4 | Tag `v2.0.0` on `main` and push it (on the owner's word) | Waiting |
| 5 | The run passes; the DMG is on the release page | Waiting |
| 6 | Delete the unused `TAURI_*` secrets (`gh secret delete`) | Optional |
