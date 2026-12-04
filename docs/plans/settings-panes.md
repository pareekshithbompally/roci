# Settings: the remaining eight panes

Status: superseded by `docs/plans/settings-rebuild.md` (2026-12-05).

Goal: every Settings pane rebuilt with the old app's content and behaviour, on shared components and typed settings,
wired to the real backend. No pane-specific styling, no literals, no per-pane copies of save/error logic.

Specs (from the legacy source): Personalization and MCP, Storage and Analytics, Notifications, Integrations, Shortcuts
and About — summarised in this conversation's research; the legacy files are the reference.

## Batch A — foundation (before any pane)

**Typed settings (Client).** Codable models with the old defaults for every JSON setting the panes write:
`Personalization` (profile, responses, customInstructions, templates, savedPrompts, memory, vocabulary,
recognitionBoost, spokenLanguage, modelTuning), `NotificationPrefs`, `StorageRetention`, `McpConfig` (servers +
settings, unknown fields kept). One read-merge-write helper (`client.update(.personalization) { $0.profile.name = … }`)
so no pane re-implements it.

**One pane model pattern.** A small `SettingsSaving` helper (save, failure) replaces the copy in each view model.

**Shared UI (UI module, each with previews and snapshots):**
- `SettingsChoice` — the segmented control (Brief / Balanced / Detailed), native `Picker(.segmented)` in Roci's look.
- `PermissionAction` — Allowed / Allow / Open Settings.
- `SettingsDrillRow` + pane sub-pages through a native `NavigationStack` in the detail (back in the toolbar).
- `EditableList` — native `Table` with + / − and search (saved prompts, memories, vocabulary, MCP entries).
- Form sheets — native `.sheet` + `Form`, Save / Cancel, discard confirmation.
- Confirmations — native `confirmationDialog` with the old copy.
- `CopyButton`, `RevealInFinderButton`, `SettingsSlider`.
- Charts — Apple's Swift Charts, in the palette's chart colours (added as tokens).

**Platform seams (Client/Platform protocols, macOS implementations):** open a System Settings pane, reveal in Finder,
open an app by bundle id, EventKit access (calendars, reminders) and reminder lists, Notes automation access.

**Backend exports that don't exist yet (Rust exists, not exported):** prompt template default, chat system prompt
preview, set speech vocabulary, local server configure / restart / restart-pending, models.dev catalog refresh,
catalog price and runs-locally for a model, clear cache, MCP host `ready` / `command` / `args`.

## Batch B — Notifications, Shortcuts, About
## Batch C — Storage, Integrations
## Batch D — MCP Servers
## Batch E — Personalization (Prompts, Saved Prompts, Memory, Vocabulary, Model Tuning)
## Batch F — Analytics (overview, part page, tools, prices)

Each batch: view models on MockClient with tests, previews and snapshots, lint and audit green, screenshots for review.

## Decisions (2026-12-05)
1. Rows whose feature doesn't exist yet: **build the features too** — global shortcuts, roci:// links, Hex catch-up,
   meeting-reminder timing, ⌘L. Updates (Sparkle, release step) and Run Setup Again (onboarding) add their rows with
   their own steps.
2. Feedback: **native, in place** — success in the control (Copy → check, button → done state briefly), failure as an
   inline line under the row. No toasts.
