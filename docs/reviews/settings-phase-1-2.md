# Review: Settings rebuild, Phases 1 and 2

**Status: built, tested and reviewed; waiting for your look in the app.** Written 2026-12-05.

Two independent reviewer agents read the code against the plan, the old app's specs, and these grounds:
- feel of the old app;
- the shared kit and design tokens;
- Rust as the single owner, with a typed contract;
- native SwiftUI per Apple's HIG;
- robustness.

They ran nothing. Every defect they found has been fixed (commit `0a37e24e`). What's left is the proof the checklists ask for (UI tests, accessibility, screenshots, docs) and a few spec gaps. All of it is listed below.

Supersedes `settings-phase-0-1.md`.

## What exists now

| Pane | Rust (owns the rules) | Screen |
|---|---|---|
| Providers | Catalog; typed provider changes; Test with a typed failure; fixed cloud endpoints; server scan | Landing, cloud page, server page, On this device, Add Server / Add Model / Rename, model ⋯ menu, model card |
| Default Models | Default sets, apply, read aloud and sample | Provider defaults and each set's page; Pick your own |
| General | Typed settings; capture source and Transcribe in recording; import queue | All sections in spec order |
| Notifications | Every kind posts at its event under its switch; news is quiet while the app is in front | Switches and lead time |
| Storage | One typed record; retention purges at launch, on change, and on a timer | Location, How Long to Keep, Space, Search Index, Model Catalog |
| MCP Servers | Typed rows and masked URLs; changes keep unknown fields; JSON problems typed; reconfigure with failures | Permissions, Limits, Servers; server sheet; JSON sheets |
| Personalization | Validated changes; templates; vocabulary pushed to speech; Model Tuning resolved into the engine; system prompt preview | Prompts, Saved Prompts, Memory, Vocabulary, Model Tuning, and their sheets |

Shared kit added along the way:
- `SettingsPage(isLoading:)` and `loading(_:)` (the Loading flow), `SettingsPlaceholderRows`;
- `FormSheet`, `SegmentedChoice`, `EditableList`, `CommitField`;
- `IconButton` tones, `ModelCard`, `LogoTint`.

## Fixed after review

| From | Defect | Fix |
|---|---|---|
| P1 | Every provider edit re-probed all servers (up to 10 s) | Changes refresh without probing; servers keep their last status |
| P1 | A typed key or URL was lost without Return | `CommitField` saves on Return, focus loss and page close; Test waits for it |
| P1 | A cancelled download showed as a failure | Typed `cancelled` outcome; no failure line, no notice |
| P1 | A failed save left a wrong value showing | The pane puts the saved values back |
| P1 | Pickers dropped a saved model that wasn't ready | The saved model stays in the menu |
| P1 | Model kind crossed as a string | `LocalModelKind` enum |
| P1 | A second `local:ollama`; Ollama (Remote) got no catalog facts | One constant; both map to models.dev's `ollama-cloud` |
| P1 | Play sample wasn't a kit control | `IconButton` |
| P2 | Two quick Personalization edits could lose one | Patches built inside the settings write |
| P2 | Advanced sliders saved on every drag tick | Save once on release |
| P2 | Notices showed while the app was in front | `quiet_in_front` on the app's own news |
| P2 | MCP sheet hid save and start errors | Errors shown in the sheet; it stays open |
| P2 | A renamed MCP server lost its Always Allow | Trust moves with the name |
| P2 | Storage figures were stale after a shorter period | The purge runs before returning |

## Final pass (2026-12-05, night)

Approved items built:
- **One model menu** (`ModelMenu`) for the composer and every Default Models picker. It has provider groups, a facts line and Needs Setup, and words a typed `SetupStep` from Rust. Choosing a speech model that needs a download or access runs that step, then selects the model once it is ready.
- **Model Icons:** Rust sends the maker of local models while the switch is on. Unknown makers show the provider's logo; nothing is fetched from the network.
- **Native tables** for Saved Prompts, Memory, Vocabulary and the MCP lists.
- **Hex notice:** no longer posted on Hex's own finished event, because nothing imports there yet. The notice, with its count, comes with Phase 3's import.

Tests added (per docs/testing.md):
- UI tests on `--backend-temp`:
  - a term survives a relaunch;
  - a plain-http server is refused;
  - an accessibility audit per pane.
- Consumer tests: vocabulary → speech, tuning → engine, retention → purge, MCP limits → chat.
- Patch tables for Personalization and Storage.
- One weak test removed.

A second independent review found 20 issues. All were fixed (`699ad249`, `2dc63824`) except where noted:

| # | Issue | Fix |
|---|---|---|
| 1 | Models on your own servers asked for an API key | One rule in core, `needs_api_key` |
| 2 | A failed download start stuck at "Preparing…" | Progress cleared; the failure is shown on the page that started it |
| 3 | Two servers with the same name broke the menu | Groups keyed by provider |
| 4 | A saved model still downloading showed as a raw key | Listed under Needs Setup with its download |
| 5 | Running a step didn't select the model | Selected once it is ready |
| 6 | Access granted in System Settings wasn't seen | Speech models reload on return |
| 7 | Memory figures went stale | Keyed by model, memory saver and size |
| 8 | − or Delete could remove a row the search hid | Only rows on screen can be selected |
| 9 | Sheets lost edits; a failed save closed the memory sheet | Every field counts as an edit; the sheet stays open on failure |
| 10 | Limits were hard-coded in the problem sentences | Rust sends them in each problem |
| 11 | Logo choice was made in Swift | Rust sends `logo`; one rule for provider rows and menus |
| 12 | Speech grouping was done in Swift | Rust sends the group title and logo. Swift still groups the ordered list by provider, which is layout only |
| 13 | Server status was cached in Swift | Rust keeps each server's last probe |
| 14 | Swift decided whether a shorter period deletes items | Rust sends `shorter_days` |
| 15 | The cache type crossed as a string | Typed `KvType` |
| 16 | The download progress control was written three times | One `DownloadProgress` |
| 17 | Option lists were built in Swift | Memory kinds come from Rust; Audio Processing runs 1 to Rust's maximum |
| 18 | Raw sizes in Swift | Layout tokens |
| 19 | NSWorkspace was called directly; the Model Icons note was wrong | `openURL`; the note now matches what happens |
| 20 | Menus weren't named for VoiceOver | Each `SelectionMenu` and `ModelMenu` takes a title and a value |

## Still open

- **Running the UI tests:** this Mac must allow automation mode once. Run `sudo automationmodetool enable-automationmode-without-authentication`, then `xcodebuild -project macos/Mac.xcodeproj -scheme Mac -destination "platform=macOS,arch=arm64" -derivedDataPath target/xcode -only-testing:MacUITests test`.
- **"Wrong key fails Test":** needs a test-only endpoint override, because cloud endpoints are fixed (D10).
- **On hold:** Memory › Graph (your call). The To-do reminders switch waits for a To-dos screen. The Hex notice comes with Phase 3.
- **Smaller copy gaps:**
  - MCP server icons and the "Stopping…" status;
  - the whole-config JSON wording;
  - the template 3000-character sentence;
  - Model Tuning's load-error state and ⓘ help;
  - Storage's "Couldn't show in Finder";
  - Add Model rows without feature chips;
  - the facts line's Video and Loaded marks (P587).
- **Snapshots:** the new component snapshot PNGs are uncommitted until you approve them.
