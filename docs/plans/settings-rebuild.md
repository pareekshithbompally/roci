# Plan: Settings, rebuilt on one engine

Status: approved 2026-12-05. **In progress — see "Progress" at the end and `docs/handoff/settings-phase1-resume.md`.** Supersedes `docs/plans/settings-panes.md`.
Audit: `docs/investigations/settings-logic-boundary.md`. Old-app specs: `docs/plans/settings-specs/*.md`.

**Scope.** Every Settings screen, faithful to the old app's content and behaviour, laid out per Apple's macOS Human
Interface Guidelines in SwiftUI; all settings data, rules and operations in Rust; and the core code each setting drives
(recording, transcription, imports, chat, engine, notifications, integrations) honouring it.

**Out of scope (owners named).** Deepgram and ElevenLabs (D3); Run Setup Again (onboarding step); Check for Updates
(release step 7, Sparkle); Settings search (palette work); haptics (iOS only).

## Pillars

**P1 — One owner.** Rust owns settings data (shapes, defaults, limits, validation), catalogs (providers, server apps,
option lists, retention classes, notification kinds), rules (status, availability, what a choice means) and
operations. Rust returns **facts**: enums for closed sets (statuses, presets, validation failures, with their
parameters), numbers, byte counts, timestamps. Swift writes every word of a closed set and formats every number, size,
date, duration and relative time with Foundation. Rust text reaches the screen only when it is open-ended (provider,
server and MCP messages, user data, model names). Swift owns layout, presentation, navigation, the design system and
platform adapters (EventKit I/O, UserNotifications, NSWorkspace, KeyboardShortcuts, Spotlight calls). Swift never parses
a setting's JSON, holds a default or decides a rule. Exception: the theme (D4), a per-Mac display preference.

**P2 — Field-level operations.** The UI never writes a whole record. A change patches one path of the stored JSON (set
or remove) in one `BEGIN IMMEDIATE` transaction, checks the result still parses, saves, and emits a typed
`SettingChanged` per key changed (a change may write several keys in the same transaction, e.g. `apply_default_set`);
provider rows emit `ProvidersChanged`, `mcp_config.json` `McpConfigChanged`. Unknown fields survive untouched. A stored value Rust can't read is never overwritten: the op fails.
The same applies to provider rows (`data` JSON, columns) and `mcp_config.json`.

**P3 — One table, one place.** Every catalog, constant, key string and default is defined once in Rust (core, or ai when
AI-specific). No copies across crates, none in Swift.

**P4 — Typed contract.** Settings and provider data cross the FFI as typed records; JSON text crosses only where the
user writes JSON (MCP JSON sheets), tool schemas and message data. One typed change enum and one call per area
(`update_providers(ProviderChange)`, `update_general(GeneralChange)` …); separate named calls only for actions that do
more than change a field (`test_provider`, `add_local_server`, `delete_all`, `clear_cache`, `restart_engine`). Errors
carry a stable code plus a structured **recovery meaning** (`AddApiKey{provider}`, `ChooseModel{job}`,
`EnableIntegration{kind}`, `Retry`, `DownloadAgain`, `AllowKeychain`); Swift maps meanings to panes and words.

**P5 — Settings take effect.** Every key has its consumers named in the key list (below): a Rust module, or a
Swift view or platform adapter reading Rust's typed value. A change applies at once (a follower on the typed
`SettingChanged`, reapplying on `Lagged`) or at a point the UI states (engine restart).

**P6 — A mock without rules.** `MockClient` stores typed records and keeps the rest of a record on every op; it holds no
rule, validation or maths and returns canned outcomes (including canned errors) for previews and view-model tests.
Effects that Rust derives (auto-on, cleared checks, statuses) are not mimicked; view-model tests assert only what the
view model sends and renders.
Rules are tested in Rust. Behaviour across the boundary is tested on `LocalClient` over a temporary data folder: unit
tests in the BindingsSmoke style and UI tests in a new `--backend-temp` launch mode.

**P7 — Apple HIG, macOS.** Settings as grouped forms from the shared components (System Settings' pattern): switches
for on/off, menu pickers for choices, segmented for 2–4 short exclusive options, secure fields for keys, sheets for
add/edit forms, `confirmationDialog` for destructive actions, drill-in pages on the detail's one `NavigationStack`.
Design-system tokens only (lint). Every control has an accessibility identifier and is reachable by keyboard.

**P8 — Old-app fidelity.** Content, order, copy and behaviour per the specs. Copy interpolates
`AppIdentity.displayName`; the URL scheme comes from the identity source. Deviations are listed per phase and approved.

**P9 — Verified, not claimed.** Each phase ends with the gates below green and screenshots taken; a reviewer agent
validates every checklist box with evidence before it is ticked.

## Deviations from the old app (approved)

- Ollama (Remote) is Ollama's hosted API in Cloud (D1 revised).
- No Base URL on cloud providers, OpenRouter's included (D10).
- Deepgram and ElevenLabs hidden (D3).
- Haptics hidden on the Mac (D8).
- Theme per Mac, not in the database (D4).

## Settings keys (the key list: shape, consumer)

| Key | Rust shape | Consumer | Phase |
|---|---|---|---|
| chatModel | `String` key | ai `resolve_chat_model` | 1a |
| analyzeModel | `String` ("" = chat) | core `read_summary_key` | 1a |
| transcriptionProvider + transcriptionModel | pair, set atomically via `make_speech_settings` (Apple Speech also enables `appleIntelligenceIntegration`) | core `read_speech_selection` | 1a |
| imageProvider + imageModel | pair | core `registry/images.rs` | 1a |
| readAloudEngine + readAloudVoice | engine enum + voice (`null` kept) | core `speech.rs` (new reader; `speak_reply` stops taking the engine) | 1a |
| chatTitles, followUps | bool, default true | api `chat.rs` | 1a |
| chatTools | tool choices | api `read_tool_choices` | 1a |
| hideToolCalls | bool | Swift chat view | 1a |
| showModelAvatars | bool | Swift model icons | 1a |
| defaultAudioSource | enum | api `start_recording` (default applied there) | 1a |
| liveTranscription + autoTranscribe | one `Transcribe` enum (live/after/manual) writing both | api `recording.rs` (reads both) | 1a |
| jobProcessing | `{mode, maxConcurrent}` ≤ 5 | core `meetings` import queue (new, D2; ADR 0006) | 1a |
| modelIdleMinutes | number (stored as text by the old app: read both) | api `engine.rs` follower | 1a |
| onDeviceEngine | `EngineSettings` | api `engine.rs` follower | 1a |
| modelDirectory | path or none, persisted by `set_model_directory` | core `models.rs` | 1a |
| appleIntelligenceIntegration | `IntegrationSetting` | core `sources.rs` | 1a |
| calendarIntegration | `IntegrationSetting` | api `meeting_reminders.rs` | 1a |
| remindersIntegration | `IntegrationSetting{enabled, listId}` | core reminders sync (Phase 3; Swift adapter reads typed value until then) | 1a type, 3 rule |
| appleNotesIntegration | `IntegrationSetting{enabled, since}` | core notes export (Phase 3; adapter until then) | 1a type, 3 rule |
| spotlightIntegration | `IntegrationSetting` | Swift Spotlight adapter | 1a |
| hexIntegration | `IntegrationSetting` | api Hex follower → `set_hex_watch` | 1a type, 3 follower |
| notifications | `NotificationPrefs` (all kinds, lead minutes) | core notifications (mutes), api reminders | 1a |
| personalization | `Personalization` (profile, responses, instructions, templates, savedPrompts, memory, vocabulary, recognitionBoost, spokenLanguage, modelTuning) | api chat, core transcription, engine | 1a type, 2 rules |
| storageRetention | `StorageRetention{class: days}` | api retention follower + timer | 1a type, 2 rule |
| onboarding | as stored | onboarding step (out of scope) | 1a type |
| haptics | as stored | iOS only; hidden on Mac | 1a type |
| (mcp_config.json) | `McpConfig` (servers keep unknown fields) | ai MCP client | 2 |
| (provider rows) | `ModelProvider` + `connection_check` | ai providers | 1a |

`set_setting` (raw JSON) stays only for the CLI (D7).

## Phase 0 — Decisions recorded (docs only)

- ADR 0007 amended: Rust returns facts; Swift writes the words of closed sets and formats numbers and dates; Rust text
  only for open-ended messages (P1).
- ADR 0017 amended: settings and provider data cross as typed records; JSON text only for user-written JSON, tool
  schemas and message data (P4).
- ADR 0015 amended: a stored type may cross unchanged when the API doesn't serialize it; the snake_case api type only
  where the CLI prints JSON.
- ADR 0023 corrected: Settings lives in the main window.
- New ADR: settings ownership and patch operations (P1, P2, P6).
- `settings-specs/default-models-general.md` written from the legacy source (Default Models rows incl. provider
  default sets, read aloud with Play sample, meeting-search embedding model; General rows).
- Precondition: the uncommitted provider edits made by this work stream (Swift `ProviderData`/`ProviderCatalog`, Mock
  provider calls, Rust `SEEDED_MODELS`) are superseded and edited away in Phase 1a; nothing is stashed or reset, and no
  one else's changes are touched.

## Phase 1a — Foundation (no new screens)

### Rust
1. **Settings core** (`crates/core/src/settings/`): the key list above as one registry (typed key enum, no string
   literals elsewhere); one lenient typed reader per key (`#[serde(default)]`, wrong-typed fields fall back, scalar-as-text
   read); the **patch engine** (P2) with one typed change enum per area; typed `SettingChanged{key: SettingKey}` on the
   event stream.
2. **Provider catalog** in `registry/sources.rs` (where titles, servers and apps live): cloud entries with title, logo
   key, default base URL (incl. OpenRouter), browse URL, testable flag; the remote **Ollama** entry (D1a); server apps;
   known local servers incl. Ollama (D1b). Delete the duplicates in ai `providers.rs` and `openai_compatible.rs`.
3. **Provider operations** (`update_providers(ProviderChange)`): `SetActive`, `SetApiKey` (clears the connection check;
   turns the provider on when first set), `SetBaseUrl` (writes the place `read_provider_credentials` reads, clears the
   check), `SetServerApp`, `AddModel`, `RemoveModel`, `RenameModel`, `SetModelOverride`; plus `test_provider`
   (lists, saves `connection_check{ok, at, models, failure}` with `failure` a typed reason, merges reports),
   `add_local_server` (exists), `delete_provider`, `list_provider_settings()` (rows for the screen: kind, catalog entry,
   status enum, host:port, check, saved models with profile features and overrides). Every op is one transaction.
   `save_provider` leaves the FFI.
4. **Defaults and General operations**: `update_default_models(DefaultModelsChange)` incl. `apply_default_set` (one
   atomic multi-key write, `make_default_settings`), speech pair via `make_speech_settings`, read aloud engine+voice;
   `update_general(GeneralChange)`: transcribe enum, capture source, import concurrency, tool activity, model icons.
5. **Behaviour**: `start_recording` applies `defaultAudioSource` and the Transcribe choice (live only when chosen;
   auto-transcribe on stop per the choice); the **import queue** runs at most `maxConcurrent` imports (D2);
   `set_model_directory` persists the setting, `get_model_directory`; engine settings typed (follower exists);
   Apple Intelligence status call; `readAloudEngine` reader used by `speak_reply`.
6. **Notifications** typed with a kinds catalog carrying availability from capabilities; `update_notifications`.
   Integrations' `IntegrationSetting` typed with `update_integration(kind, change)`.
7. **Error contract**: `ApiError` gains the recovery meaning (P4); ffi and Swift map it; detail matching removed.

### Swift
8. Client: typed records, change enums and calls; Local mapping. Delete `SettingKey`, `StoredSetting`,
   `NotificationPrefs`, `IntegrationSetting`, `ProviderData`, `ProviderCatalog`, `BackendClient+Settings` read/write
   helpers. `CalendarMeta` stays until Phase 3, which builds the meta in Rust and deletes it.
9. MockClient (P6): typed stores, keeps rows, no rules; canned outcomes.
10. Move every existing caller onto the typed ops: General, Default Models, Notifications, Providers (current screen,
    so the data-loss bug is gone now), Chat (`chatModel`), Shell (`hideToolCalls`, `defaultAudioSource`), macos
    Integrations/RemindersSync/NotesExporter/Spotlight (typed reads, typed `SettingChanged`).
11. Shared UI: form sheet with discard confirm; segmented choice component.
12. `--backend-temp <folder>` launch mode: LocalClient on the given folder (created if missing, reused on relaunch), its
    own Keychain service and account (ADR 0012), no platform services; provider tests point the base URL at a local
    stub HTTP server started by the test, never a real provider.

### Phase 1a checklist
- [ ] P1 `rg 'StoredSetting|IntegrationSetting|NotificationPrefs|ProviderData|ProviderCatalog|readSetting|writeSetting|JSONSerialization|enum SettingKey' app/Sources/Client app/Sources/Features macos` finds only `Client/Local/*+Bindings.swift`, `ChatPart.swift`, `ToolResultMeta.swift` (message data) and `OutputSchema.swift` (output schema); `ChatViewModel.swift`'s meta parse moves into `ToolResultMeta`
- [ ] P1 No Swift file holds a setting default or a provider/notification rule (reviewer reads each settings/view-model file)
- [ ] P2 For each change enum case, a Rust test: fixture with every known field + `{"zzUnknown":1}` differs after the op only at the op's path; a concurrency test runs two ops at once and loses neither; an unreadable stored value makes the op fail without writing
- [ ] P2 Old-data fixture: values written by the old app (scalar-as-text, `null` vs absent, `soundsLike`, provider `settings[]` credentials) load through every typed read with nothing lost
- [ ] P3 `rg` for `11434`, `openrouter.ai/api/v1`, `"notifications"`, `"chatModel"`, `"local:ollama"` finds exactly one definition each in `crates/` (outside `#[cfg(test)]` modules and `tests/`) and none in `app/` or `macos/`
- [ ] P4 No ffi method takes or returns settings/provider JSON text; `ClientError` has no `detail` matching
- [ ] P5 Every key in the key list names its consumer at file:line; a test per 1a key shows a change reaches it (incl. Transcribe → recording, import concurrency → queue, model directory persisted)
- [ ] P6 MockClient contains no validation, status or maths (reviewer reads it); view-model tests pass on it
- [ ] P9 `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, `swift test` (app), `scripts/audit-design.sh`, `scripts/check-bindings.sh`, `scripts/build-macos.sh` green
- [ ] P9 UI test on `--backend-temp`: set a key, toggle the provider, add and remove a model — key, base URL and models survive each step
- [ ] Form sheet and segmented choice have `#Preview`s per state and approved snapshots (ADR 0025)
- [ ] Existing tests updated (`SettingsViewModelTests`, `NotificationsSettingsTests`, `MockClientTests`, `MappingTests`, `api/engine.rs` tests); superseded files deleted (listed in the commit)
- [ ] ADRs 0007, 0015, 0017, 0023 amended; new settings ADR; `docs/architecture.md` module map updated; parity rows touched set
- [ ] Reviewer agent sign-off with evidence per box

## Phase 1b — Providers screens

Spec `settings-specs/providers.md`. All data from `list_provider_settings()`; all changes through `update_providers`.

1. Landing: On this device; Cloud (catalog order + remote Ollama entry); OpenAI-Compatible (detected/saved servers incl.
   local Ollama, Add Server, Rescan); statuses worded in Swift from the status enum.
2. Cloud page: header card with Enable; Connection (key secure field, OpenRouter/Ollama base URL, Status row from the
   check, Test Connection, help footers with links, failure sentence from the typed reason); Models (logo, name, chips
   from features, ⋯ menu: Rename…, capability checks, Remove Model… with confirm); Add Model sheet (search, runs Test
   when untested, "Not in the provider’s list" / Add “name”); Browse Models.
3. Local server page: header (Enable, host:port), Server app picker (non-known ports), Connection (key, base URL),
   synced Models with ⋯ menu.
4. Add Server sheet (Address, errors from the typed failure, opens the saved server).
5. On this device: Built in (Apple Intelligence switch + availability note, macOS voices); Chat / Transcription /
   Speech / Search downloads (size, Download / ■ n% cancel / Delete with confirm, in-place failure); Model directory
   (Choose… panel, Use the app's folder); Memory (idle, keep free, prompt cache, models at once) + engine Restart row.
6. Default Models and General screens re-checked against `default-models-general.md`; Default Models gains provider
   default sets, read aloud with Play sample (`speak_sample(engine, voice)`), and the meeting-search embedding row.

### Phase 1b checklist
- [ ] P7 `performAccessibilityAudit()` passes on every Phase 1b screen and sheet; every control has an identifier; a UI test with full keyboard navigation enabled reaches each control with Tab
- [ ] P8 Per-screen table maps each spec line (providers.md, default-models-general.md) to file:line or an approved deviation; every quoted spec string appears in source (`scripts/check-spec-copy.sh`: `{…}` placeholders and the app name match any interpolation; deviations listed)
- [ ] P1 Views and view models contain no rule: statuses, availability and validation come from Rust enums (reviewer reads each file)
- [ ] P9 UI tests on `--backend-temp`: wrong key fails Test with the authentication sentence; Add Server rejects a bad address and an http remote; rename and override persist across relaunch
- [ ] P9 Screenshots of every Phase 1b screen and sheet, light and dark, in `target/screenshots/settings/<phase>/<screen>-<mode>.png` (build output, not committed); new snapshot baselines recorded only after gallery approval (ADR 0025)
- [ ] P9 Gates green (as 1a); reviewer agent sign-off

## Phase 2 — Personalization, MCP Servers, Notifications, Storage

### Rust
1. Personalization rules: limits; saved prompts; template default text and "equal to default removes it"; system
   prompt preview; vocabulary validation (spec rules, typed failures) with the `soundsLike` shape; vocabulary + boost
   follower → `set_vocabulary`; spoken languages (Apple Speech through its trait, on-device model languages); model
   tuning presets, maker defaults, Roci defaults, resolve order → `configure_server` and in-process runtimes.
2. MCP: `McpConfig` typed with unknown fields kept; one set of `mcpSettings` defaults (`maxToolCalls` 10 —
   `STARTER_SETTINGS` merged into `Default`); `list_mcp_server_rows` (status enum, transport summary facts, trust,
   screen code); `update_mcp(McpChange)` (save server, delete, active, trust/untrust, screen code, settings);
   **reconfigure** (stop affected, start active, save `active:false` on failure, joined failures); JSON parse with
   typed errors; URL masking.
3. Notifications: post a notice at each kind's event — recording ready, Hex meetings imported, model downloads, chat
   replies, to-do reminders — each honouring its mute (D6).
4. Storage: retention ops (`set_retention`, `delete_all`) purging; retention timer follower on `next_due_at`;
   `clear_cache`; `refresh_model_catalog`; data folder path; index status enum (Synced/Stale).

### Swift
5. Client and Mock for Phase 2 calls (no rules in Mock).
6. Screens: Personalization (landing, Prompts, Saved Prompts, Memory list/graph, Vocabulary, Model Tuning + Advanced);
   MCP Servers (Permissions, Limits, actions, Servers, add/edit sheet with entry lists, JSON sheets, delete confirm);
   Notifications re-checked; Storage (Location, How Long to Keep with confirms, Space, Search Index, Model Catalog).
7. Shared UI: `EditableList` (native `Table`, + / −, search).

### Phase 2 checklist
- [ ] P1/P3/P4 as 1a for the four areas (rg checks extended with their key strings and catalogs)
- [ ] P2 Patch tests per change case; MCP config edits keep unknown server fields; old-data fixture includes an old `mcp_config.json` and old `personalization`
- [ ] P5 Tests: vocabulary reaches speech recognition; tuning reaches `configure_server`; memory switch read by chat; retention purges on schedule; MCP limits read by chat; each notification kind posts and its mute suppresses it
- [ ] P7/P8 As 1b for every Phase 2 screen and sheet (audit, identifiers, Tab, spec table, string check)
- [ ] P9 UI tests on `--backend-temp`: vocabulary validation errors; MCP add/edit/delete; retention shorter-period confirm; screenshots; gates green; reviewer sign-off
- [ ] Existing tests updated; superseded files deleted (listed); ADRs/docs/parity rows updated

## Phase 3 — Analytics, Integrations, Shortcuts, About, and the core they touch

### Rust
1. Analytics: `get_usage_report(period, offset, split, first_weekday, time_zone)` returning bucket timestamps, values,
   averages over started buckets, top-5 + Other, previous-window delta, lead measure; prices table (catalog price,
   runs-locally, source order); `update_providers(ProviderChange::SetModelPrice{provider, model, price?})` (also
   prices earlier calls).
2. Integrations: Reminders sync rule and state in core (EventKit I/O stays a Swift adapter; `UserDefaults` state moves
   to the database; existing `UserDefaults` reminders state is read once by Swift, handed to Rust, then removed); Notes export rule and renderer in core; Hex follower, watch-state getter, catch-up import;
   `get_mcp_host_status` with command and args; calendar meta built in Rust from the event; URL actions parsed in Rust
   from the identity's scheme (`record`, `stop`, `ask`, `meeting`, `show`, `settings`).
3. Export `get_provider_title` for chat's reply label.

### Swift
4. Client and Mock for Phase 3 calls.
5. Screens: Analytics (period, stepper, lead card with Swift Charts, Most Used, Requests, Tokens, part page, Tools
   table, Prices table, price form); Integrations (Calendar, Reminders + list picker, Notes, Spotlight, Hex, coding
   agents, URL actions with copy); Shortcuts and About re-checked against the pillars.
6. `onOpenURL` runs Rust-parsed URL actions.

### Phase 3a build order (survey 2026-12-07)
Each step goes Rust → ffi → Client/Mock → Swift, committed on its own:
1. **URL actions:** the scheme in `BackendConfig`; `parse_url_action(url) -> UrlAction` (`record`, `stop`, `ask{q}`,
   `meeting{id}`, `show`, `settings`); Swift `onOpenURL` runs it; the old app's "That meeting isn’t in Roci." words.
   **Done** (Rust parser with a table test; `.onOpenURL` + `handlesExternalEvents` in the one window; a link that
   arrives while the backend starts waits for it; UI test T4). Parsing is a free function, not a `BackendClient` call,
   because a link can arrive before the backend exists. **Gap:** the shell's `notice` (where "That meeting isn’t in
   Roci." goes) has no on-screen toast yet: parity P020, Shell work.
2. **MCP host status:** `command` and `args` (from `mcp_command`) for the "Other agents" row.
3. **Calendar meta:** Rust builds it from the `CalendarEvent` (recording takes the event); typed participant labels for
   Spotlight; Swift `CalendarMeta` deleted.
4. **Hex:** follower (setting → `set_hex_watch`); typed watch-state getter; import of a finished meeting and a catch-up
   import (ids `hex-<id>`, Hex's notes kept as the summary, else the pipeline); notice "N meetings imported from Hex";
   sync status (syncing, last synced, error) for the row.
   **Steps 2–4 done** (`66645466`, `c900fd62`): MCP launch command from `get_manual_command`; calendar details built
   in Rust (`meetings::calendar_meta`, one reader shared with action-item owners), Swift `CalendarMeta` deleted; Hex
   follower, import, catch-up, notice and typed sync state in Rust (`integrations::hex::import`, `api::hex`), the
   TypeScript-era Hex list/get/set-watch calls removed. Shared helpers added on the way: `make_stored_transcript`,
   `SummarySections`.
   **Notes for the owner:** (a) meeting statuses are untyped strings across the pipeline (`"transcribed"` …): a typed
   status is a separate cleanup; (b) the Debug build shares `ai.roci.roci` and `roci://` with the installed app and the
   mounted DMG, so macOS may send a link to any copy (the link UI test was replaced by a view-model test).
5. **Notes:** export rule (on, `since`) and HTML renderer in core; ffi returns the note (folder, tag, title, html);
   Swift's NotesAutomation only writes it.
6. **Reminders:** sync rule (create/update/delete, completion pull) and sent state in the database; one-time import
   of `UserDefaults` `remindersSentTodoIds`; Swift's EventKit adapter only reads and writes reminders.
7. **Integrations screen:** System (Calendar, Reminders + list, Notes, Spotlight), Apps (Hex), Coding agents, URL
   actions with copy; the old app's copy (`legacy/web/src/config/integrations.config.ts`).

**Phase 3a done** (2026-12-07): `119b3200` links, `66645466` MCP launch, `c900fd62` calendar details + Hex,
`f41b8fc8` Notes, `3d3a291b` Reminders, `75fe6e30` Integrations screen. Left: Calendar's "View week" (needs the
Calendar screen), the not-found toast (P020). `f41b8fc8` also carries part of the dictation session's uncommitted
client changes (owner: leave as is).

### Phase 3b build order (survey 2026-12-07)
Raw usage exists in Rust (`models/usage.rs`: totals, per model / use case, day or month trend strings, tools,
`price_unpriced_usage`); nothing shapes it and nothing writes a price. Each step Rust → ffi → Client/Mock → Swift:
1. **Usage report:** `get_usage_report(period, offset, split, first_weekday)`: window (local time, the process's
   zone), every bucket with its start time (empty and future ones too), averages over started buckets, lead measure
   (cost, else requests), top 5 + Other per bucket and overall, previous-window change, busiest bucket, tokens with the
   cached share, unpriced calls, the Tools and Prices page counts.
2. **Prices:** prices table (used models first, then active providers' models; source free / yours / models.dev /
   none; catalog price shown beside yours), `ProviderChange::SetModelPrice` (a set price also prices earlier calls),
   price parsing and validation in Rust.
3. **Part page and Tools:** one model's use cases or one use case's models with its info; the tools list.
4. **Screen:** period tabs and stepper, lead card with Swift Charts (pick a bar), Most Used, Requests and Tokens cards,
   part page, Tools table, Prices table with scopes and search, price form; empty, loading and error states.

**Phase 3b done** (2026-12-08): `139ccd88`. Report, prices, part page and tools in Rust (`crates/api/src/usage.rs`,
`SetModelPrice`); the Analytics screen. Left: Phase 3c (Shortcuts, About), review, UI tests.

**Phase 3c done** (2026-12-08): Shortcuts name the app (`f09d10e7`); acknowledgements (`fbd62afc`); review and its 16
fixes with the balanced test set (`55cea464`); `docs/reviews/settings-phase-3.md`. **Settings rebuild complete**
except the items listed under Open in that review.

### Phase 3 checklist
- [ ] P1/P3/P4 as 1a for Analytics and Integrations; Reminders sync state no longer in `UserDefaults`
- [ ] P2 Patch tests for price and integration changes; old-data fixture includes saved prices and reminders state
- [ ] P5 Tests: each integration switch drives its consumer; a set price re-costs earlier calls; each URL action runs
- [ ] P7/P8 As 1b for every Phase 3 screen and sheet
- [ ] P9 UI tests: period stepping, price edit, URL action from the command line; screenshots; gates green; reviewer sign-off
- [ ] Existing tests updated; superseded files deleted (listed); ADRs/docs/parity rows updated

## Process per phase

1. Rust operations with tests first → FFI → Client + Mock → view models with tests → screens.
2. Small commits with explicit paths, one step each.
3. Every gate run; screenshots taken.
4. A background reviewer agent (fresh context) checks the phase's boxes against the code, specs and pillars and reports
   pass/fail with evidence. Boxes are ticked only from its report; failures are fixed and re-reviewed.
5. The owner reviews the screenshots before the next phase starts.

## Decisions (owner and recorded, 2026-12-05)

- **D1 Ollama — revised by the owner 2026-12-05:** (a) `ollama` "Ollama (Remote)" is Ollama's hosted API, a regular
  cloud provider: key required, fixed endpoint `https://ollama.com/v1` (OpenAI-compatible), Test lists
  `https://ollama.com/api/tags`, keys at `https://ollama.com/settings/keys`; listed in Cloud. (b) Ollama on a server
  shows as "Ollama (Local)" under OpenAI-Compatible. The text below is the original D1.
- **D10 Fixed endpoints (owner, 2026-12-05):** every cloud provider's endpoint is fixed: no Base URL field, and Rust
  refuses a base-URL change for them. Any other endpoint (a proxy, another computer) is added as a server (Add Server).
  The server scan probes servers only.
- **D1 Ollama — both (superseded above).** (a) Provider id `ollama`, title "Ollama (Remote)", in a section of its own after Cloud with
  footer "An Ollama server on another computer, reached by its address."; Base URL required (no default; https unless
  loopback, the same rule as Add Server), optional key, Status + Test Connection, models. (b) Local Ollama stays
  `local:ollama`, detected under OpenAI-Compatible.
- **D2 Import concurrency — build it in Rust** (General › Imports), Phase 1a.
- **D3 Deepgram and ElevenLabs — on hold.** ADR 0016 (transcription is local only; both removed) stands. They are not
  in the catalog and not shown; saved rows stay in the database untouched and are excluded from "other saved non-local
  rows". The uncommitted `SEEDED_MODELS` is removed.
- **D4 Theme — unchanged:** per-Mac display preference (UserDefaults), not settings data.
- **D5 Copy ownership:** Rust returns facts; Swift writes words and formats (P1, ADR 0007 amended).
- **D6 Notification kinds:** posting is built for every kind (Phase 2), so every switch has an effect.
- **D7 `set_setting`:** CLI only after Phase 1a.
- **D8 Haptics:** hidden on the Mac; key kept for iOS.
- **D9 Phase 1 split:** 1a foundation (no new screens), 1b Providers screens.

## Progress (updated 2026-12-05, end of day)

| Step | State | Evidence |
|---|---|---|
| Phase 0 — ADRs 0007/0015/0017/0023 amended, ADR 0027, `default-models-general.md`, `settings-panes.md` superseded | **Done** | `94f1b73c`, `0acb1ac5`, `060517d2` |
| Phase 1a — Rust settings core (key registry, typed readers, patch engine, change enums for General / Default Models / Notifications / Integrations, import queue, Transcribe + capture source in recording, model directory persisted, read-aloud reader, Recovery in errors, ffi; `set_setting` removed from ffi) | **Done, green** | `6b89e632`; 599 Rust tests pass, clippy clean |
| Phase 1a — Rust provider catalog + provider operations | **Done, green** | `8dee160f`; tests, clippy, fmt, check-bindings green; key tests: provider edits keep the row, typed Test failure |
| Phase 1a — Swift client, mock, callers; minimal Providers screen on typed rows | **Done, green** | `bb3887a0`; swift test (55), audit lint, build-macos green; tests cut per `docs/testing.md` |
| Phase 1a — shared form sheet + segmented choice, `--backend-temp` | **Done** | `56c4058f` … `ceb9a05e` |
| Phase 1b — Providers screens | **Done** | `c92ee51e`, `66910344`, `b819a04c`, `92c17831` |
| Phase 2 — Notifications, Storage, MCP Servers, Personalization | **Done** | `612db93d`, `27831761`, `8f5934be`, `e15bb01b`, `2a70358d` |
| Review fixes (Phases 1–2) | **Done** | `0a37e24e`; docs/reviews/settings-phase-1-2.md |
| Model menu with typed setup steps, Model Icons; native table lists; Hex notice off Hex's event | **Done** | `3d9ef925`, `592f638c`, `ada76146` |
| Proof: UI tests on `--backend-temp`, audit per pane, screenshots, consumer tests | **Done, UI run pending** | `0c7c6422`; the UI tests need automation mode allowed on this Mac |
| Memory › Graph | **On hold** (owner, 2026-12-05) | Designed after a clean Settings baseline |
| Hex "imported" notice with a count | **Phase 3** | Posts from the Hex catch-up import, which Phase 3 builds |

Phase 1a checklist: no box ticked yet (ticks come only from the reviewer agent's report).
