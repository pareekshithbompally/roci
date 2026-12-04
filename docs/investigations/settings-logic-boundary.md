# Investigation: where Settings logic lives (Swift vs Rust)

Date: 2026-12-05. Read-only audit of `app/Sources` (Client, Features, macos) and `crates/` (core, ai, api, ffi) against
the old app's Settings specs (`docs/plans/settings-specs/`). Two independent audits; findings merged here.

## Verdict

The language boundary (Rust backend, SwiftUI front end, UniFFI between) is required. A **logic** split is not, yet one
grew: Swift holds settings shapes, defaults, catalogs, status rules and record edits that Rust should own, some
duplicating Rust, some contradicting it. Rust itself has duplicated tables and owns almost no settings data.

## Critical defects

1. **Provider rows are wiped (data loss, real app only).** `ProvidersViewModel.setEnabled/saveConnection/addModel/
   removeModel` send partial `ProviderInput`s; `core/settings/providers.rs:76` `save_provider` replaces every column
   (`active` defaults false, key/base URL/data become NULL). Saving a key erases it; turning a provider on wipes it.
2. **The mock hides it.** `MockClient.saveProvider` merges fields and keeps keys in a separate map, so
   `SettingsViewModelTests` pass while the real backend fails. Its model keys use `:` where Rust uses `::`.
3. **Settings writes drop fields.** Swift decodes a setting into a fixed struct (`StoredSetting`, `NotificationPrefs`,
   `jobProcessing`) and writes the whole JSON back: keys it doesn't know are lost. Rust has only whole-value
   `set_setting` with no validation.
4. **Settings the backend ignores.** `liveTranscription` and `jobProcessing` have no Rust reader; "Transcribe: While /
   After / Only When I Ask" doesn't control recording (`api/recording.rs:42-110`). `storageRetention`,
   `remindersIntegration`, `appleNotesIntegration`, `spotlightIntegration`, `hexIntegration` (no follower),
   `readAloudEngine`, `showModelAvatars`, `hideToolCalls`, `defaultAudioSource`, `onboarding`, `haptics` have no Rust
   shape; most have no Rust consumer.
5. **Vocabulary never reaches speech recognition** (`core/transcription.rs:193 set_vocabulary` is never called; stored
   `soundsLike` vs Rust `sounds_like`). **Model tuning never reaches the engine** (`configure_server` gets an empty map).

## Swift holding domain logic (MISPLACED or DUPLICATE)

| Area | Swift | Rust today |
|---|---|---|
| Provider catalog (titles, URLs, help, testable, OpenRouter base URL, server apps, known ports) | `Features/Settings/ProviderCatalog.swift` | titles `core/registry/sources.rs:84`; server apps/ports in core **and** ai; base URLs in two partial tables |
| Provider data JSON edits (models, rename, overrides, `connection_check`, `server_app`, settings fields) | `Client/Models/ProviderData.swift` | shape `core/models/registry.rs:73-195`; no `connection_check` |
| Provider status rule; "a key turns the provider on" | `ProvidersViewModel.swift:44,66` | none |
| Setting shapes + defaults (`NotificationPrefs`, `IntegrationSetting`, `GeneralSettings`, `jobProcessing`) | `Client/Settings/*`, view models | partial ad-hoc `Value` reads |
| Notification kinds offered per device; lead-time options | `NotificationsSettingsViewModel.swift:18,51` | none |
| Calendar meta JSON | `Client/Models/CalendarMeta.swift`, `ShellViewModel` | read at `api/meetings.rs:415` |
| Reminders sync rules + state (UserDefaults) | `macos/Platform/Calendar/RemindersSync.swift` | none |
| Notes export (rule + HTML) | `macos/Platform/Notes/NotesExporter.swift` | none |
| Error recovery guessed from detail text | `Client/Models/ClientError.swift:53` | no structured recovery |

Legitimately Swift: layout and presentation, navigation, design system, localized UI labels, platform adapters
(EventKit I/O, UserNotifications, NSWorkspace, KeyboardShortcuts, Spotlight indexing calls), shortcut catalog,
acknowledgements data, permission UI mapping.

## Rust-internal duplication

Server apps (core `sources.rs:48`, ai `openai_compatible.rs:82`); known local servers (core `sources.rs:37`, ai
`openai_compatible.rs:148`); default base URLs (core `sources.rs:31`, ai `providers.rs:951`, both partial); seeded
models (ai `providers.rs:1442` vs core `facts.rs:112` empty — contradictory); `"notifications"` constant ×3; engine
defaults (core `llama_server.rs:55`, api `engine.rs:21`); MCP defaults (ai `mcp/config.rs:26` vs `:66`); three
`{enabled}` integration parsers.

## Missing in Rust per screen (summary)

- **Providers:** catalog; status; `set_provider_active`, `set_provider_base_url`, `set_server_app`; `test_provider`
  (saves `connection_check`, merges reports, error sentences); `add/remove/rename_provider_model`,
  `set_model_override`; saved-model view with profile/features; Apple Intelligence status; model directory get/persist.
- **Default Models / General:** typed settings; honour or drop `liveTranscription`; `defaultAudioSource` default in
  `start_recording`; `jobProcessing` consumer or removal.
- **Personalization:** typed setting with limits; saved prompts; template default + preview; vocabulary validation +
  apply follower; spoken languages; model tuning presets/resolve/apply.
- **MCP:** typed servers; per-server rows/status; save/delete/active/trust(untrust)/screen-code ops; JSON parse errors;
  URL masking; `STARTER_SETTINGS` vs `Default`.
- **Storage:** retention setting + purge timer follower; clear cache; refresh catalog; data folder path.
- **Analytics:** usage report (windows, buckets, averages, top parts, deltas); catalog price, runs-locally, price set.
- **Notifications:** typed prefs with kinds catalog and availability; posting for non-reminder kinds is feature work.
- **Integrations:** Reminders/Notes rules into core; Hex follower + state + catch-up; host command/args; calendar meta.

Sources: audit transcripts of 2026-12-05 (Swift-side and Rust-side), `docs/plans/settings-specs/*.md`.
