# 0027. Settings: Rust owns data and operations; field-level patch writes; a mock without rules

Status: accepted, 2026-12-05

## Context
The audit of 2026-12-05 (`docs/investigations/settings-logic-boundary.md`) found Swift holding settings shapes,
defaults, catalogs and status rules; whole-record writes that lose data (saving a provider key wiped the row; a
setting decoded into a Swift struct lost the fields Swift didn't know); settings no backend code reads; and a
`MockClient` whose own rules made tests pass while the real backend failed. Plan `docs/plans/settings-rebuild.md`
(pillars P1, P2, P4, P5, P6) sets the rules below.

## Decision

**Ownership (P1).**
- Rust owns settings data (shapes, defaults, limits, validation), catalogs (providers, server apps, option lists,
  retention classes, notification kinds), rules (status, availability, what a choice means) and operations. Each is
  defined once, in core (ai when AI-specific).
- Rust returns facts; Swift writes the words and formats them (ADR 0007, amended).
- Swift owns layout, presentation, navigation, the design system and platform adapters. It never parses a setting's
  JSON, holds a default or decides a rule. Exception: the theme, a per-Mac display preference in `UserDefaults`.

**Field-level patch writes (P2).**
- The UI never writes a whole record. Each change patches one JSON path of the stored value (set or remove) inside one
  `BEGIN IMMEDIATE` transaction: read, patch, check the result still parses as the key's type, save, commit.
- Fields Rust doesn't know survive untouched. A stored value Rust can't read is never overwritten: the operation fails
  and writes nothing.
- A change may write several keys in the same transaction (applying a provider's default set writes chat, summaries,
  speech, read aloud and images together; choosing Apple Speech also enables `appleIntelligenceIntegration`).
- The same rules hold for provider rows (the `data` JSON and the columns) and `mcp_config.json`.

**Events (P2, P5).**
- After commit, Rust emits a typed `SettingChanged { key: SettingKey }` for each key written; provider row changes
  emit `ProvidersChanged`; `mcp_config.json` changes emit `McpConfigChanged`.
- Every key names its consumers (the key list in the plan). A consumer follows the typed event and reapplies on
  `Lagged`, or the UI states when the change applies (engine restart).

**Typed contract (P4).**
- Settings and provider data cross the FFI as typed records (ADR 0017, amended; ADR 0015, amended).
- One typed change enum and one call per area (`update_providers(ProviderChange)`, `update_default_models(DefaultModelsChange)`,
  `update_general(GeneralChange)`, `update_notifications`, `update_integration(kind, change)`, `update_mcp(McpChange)`).
  Separate named calls only for actions that do more than change a field (`test_provider`, `add_local_server`,
  `delete_all`, `clear_cache`, `restart_engine`).
- Errors carry a stable `code` and a structured recovery meaning: `AddApiKey { provider }`, `ChooseModel { job }`,
  `EnableIntegration { kind }`, `Retry`, `DownloadAgain`, `AllowKeychain`. Swift maps a meaning to a pane and words;
  it never reads `message` to decide anything.

**A mock without rules (P6).**
- `MockClient` stores typed records and keeps the rest of a record on every operation. It holds no rule, validation
  or maths, and returns canned outcomes (canned errors included) for previews and view-model tests.
- Effects Rust derives (a provider turned on by its first key, a cleared connection check, statuses) are not mimicked.
  View-model tests assert only what the view model sends and renders.
- Rules are tested in Rust. Behaviour across the boundary is tested on `LocalClient` over a temporary data folder:
  unit tests in the BindingsSmoke style, and UI tests in the `--backend-temp <folder>` launch mode.
- `--backend-temp <folder>` runs `LocalClient` on the given folder (created if missing, reused on relaunch) with its
  own Keychain service and account, never the user's item (ADR 0012), and no platform services. Provider tests point
  the base URL at a local stub HTTP server the test starts, never a real provider.

## Consequences
- A setting has one shape, one default and one reader, in Rust; Swift and the mock can't drift from it.
- Two writers can't lose each other's change, and data written by the old app or a newer build survives an edit.
- Every change enum case gets a Rust patch test (fixture with every known field plus an unknown one differs after the
  operation only at its path) and a concurrency test; old-app data is read through every typed reader.
- Swift's `SettingKey`, `StoredSetting`, `ProviderData`, `ProviderCatalog` and their read/write helpers go away
  (Phase 1a).
