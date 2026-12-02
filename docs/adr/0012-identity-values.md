# 0012. Identity values come from outside the code

Status: accepted, 2026-12-02

## Context
Existing user data depends on three values that contain the app's name: the app-data folder (`~/Library/Application Support/ai.roci.roci`), the database file (`roci.db`) and the Keychain item that encrypts API keys ("Roci Safe Storage", account "Roci"). Changing any of them would lose the user's data or keys. The conventions allow the app's name only in identity fields.

## Decision
- Core never names them. `Paths` (folders and the database file) and `KeychainItem` (service and account) are given to it at startup.
- The values live in the root `Cargo.toml` under `[workspace.metadata.identity]` (`bundle_id`, `display_name`). The cli's build script reads them; in Phase 2 the Mac app takes the same values from `macos/project.yml`.
- From them: app data is `Application Support/<bundle_id>`, the database `<app data>/<display_name lowercased>.db`, the Keychain item `<display_name> Safe Storage` with account `<display_name>`.

## Consequences
Tests use their own paths and Keychain item, so they never touch the user's data or keys.
