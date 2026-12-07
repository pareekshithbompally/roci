# Review: Settings rebuild, Phases 0 and 1

**Status: PENDING.** Phase 1 is built but not yet signed off. The reviewer agent has not run; the `--backend-temp` UI
tests, the accessibility audit and the light/dark screenshots are still to come. No plan box is ticked: boxes are
ticked only from the reviewer's report (P9).

Written 2026-12-05. Plan: `docs/plans/settings-rebuild.md`. Specs: `docs/plans/settings-specs/`. Test rule:
`docs/testing.md`.

## What was built

| Phase | Scope | Commits |
|---|---|---|
| 0 | ADRs 0007/0015/0017/0023 amended, ADR 0027, Default Models and General spec, logic-boundary audit | `94f1b73c` `0acb1ac5` `060517d2` |
| 1a Rust | Typed settings core: key registry, lenient readers, patch engine, a change enum per area, import queue, Transcribe, capture source, model directory, read-aloud reader, `Recovery` in errors | `6b89e632` |
| 1a Rust | Provider catalog in one place; `update_providers(ProviderChange)`; `test_provider` with a typed failure; `list_provider_settings`; `add_local_server` outcome; engine settings; Apple Intelligence status | `8dee160f` |
| 1a Swift | Typed client and mapping; Mock with typed records and no rules; every caller moved; superseded types deleted; `ClientError` takes Rust's recovery | `bb3887a0` |
| UI foundation | One loading flow (placeholders in place, one fade, no blinks); `loading(_:)`, `SettingsPage(isLoading:)`, `SettingsPlaceholderRows` | `467d40e2` `6e6c583f` `ceb9a05e` |
| 1a + 1b | `FormSheet`, `SegmentedChoice`, `--backend-temp`; Providers (landing, cloud, server, On this device, Add Server / Add Model / Rename sheets, the model ⋯ menu); Default Models (provider sets with their pages, read aloud and Play sample, Search); General in the spec's order | `c92ee51e` `66910344` |
| Owner changes | Ollama (Remote) is Ollama's hosted API; On this device gets icon actions and model cards | `b819a04c` |
| Roundup | Fixed cloud endpoints; scan probes servers only; neutral server glyph; `LogoTint` and a two-layer model card | `92c17831` |

## Decisions made during Phase 1 (owner)

- **D1 revised:** `ollama` "Ollama (Remote)" is Ollama's hosted API, a cloud provider with key
  `https://ollama.com/v1` (checked against docs.ollama.com). Ollama on a server reads "Ollama (Local)".
- **D10 Fixed endpoints:** no cloud provider has a Base URL field, OpenRouter included; Rust refuses the change. Other
  endpoints are servers (Add Server).
- **Tests:** one rule for the repo (`docs/testing.md`): a focused, numbered, minimal suite on quality, layers R1–S4,
  useless tests pruned as you go.
- **Loading flow** (`docs/design-system.md` §6): not loaded → first load → reload → user change → switch, each with
  defined motion.
- **Model tint:** the old app's dictation-badge tint (`useLogoTint`) is the shared rule (`LogoTint`, `tintWash`).
- **Server glyph:** neutral for unnamed servers; the old "server" tile was llama.cpp's mascot.

## Checklist status (to be verified by the reviewer)

Status words: **Built** (code in, gates green, not yet independently verified), **Partial**, **Not done**.

### Phase 1a

| Box | Status | Evidence / gap |
|---|---|---|
| P1 rg for old Swift setting types finds only the allowed files | Built | Old types deleted in `bb3887a0`; the reviewer runs the rg |
| P1 No Swift file holds a setting default or provider rule | Partial | Rules moved to Rust. Still in Swift: model-kind strings (`"chat"`, `"speech"`…) in `OnDeviceView` and the server status tone. Reviewer to judge |
| P2 Patch tests per change case; concurrency; unreadable value never overwritten | Partial | Core has the unreadable-value and old-data tests. Provider: one scenario test (key, toggle, add/remove model, unknown field, check cleared, https rule, fixed endpoint). Per-case tests deliberately trimmed under the test rule |
| P2 Old-data fixture loads through every typed read | Built | `old_data_loads_through_every_typed_reader_with_nothing_lost` (`6b89e632`) |
| P3 One definition each for `11434`, `openrouter.ai/api/v1`, `"notifications"`, `"chatModel"`, `"local:ollama"` | Built | Catalog consolidated into `sources.rs`; the reviewer runs the rg |
| P4 No ffi method takes or returns settings/provider JSON text; no `detail` matching | Built | JSON-text provider calls removed; `ClientError.recovery` reads Rust's `Recovery`. `set_setting` kept for the CLI only (D7) |
| P5 Each key names its consumer; a test per 1a key | Partial | Consumers listed in the plan; tests exist for Transcribe, import queue, model directory (`6b89e632`); not every key has one |
| P6 MockClient has no rules; view-model tests pass | Built | Mock stores typed records; 56 Swift tests pass |
| P9 Gates green | Built | cargo test / clippy / fmt, check-bindings, swift test, audit lint, build-macos all green at `92c17831` |
| P9 UI test on `--backend-temp`: key, toggle, add/remove model survive | Not done | Launch mode built; the UI test isn't written |
| Form sheet and segmented choice have previews and approved snapshots | Partial | Previews in; snapshots recorded, awaiting owner approval |
| Existing tests updated; superseded files deleted | Built | Settings tests cut to what view models send; deleted files listed in `bb3887a0` |
| ADRs amended; architecture module map; parity rows | Partial | ADRs done in Phase 0. `docs/architecture.md` and `docs/parity.md` not yet updated for Phase 1 |
| Reviewer sign-off | Not done | — |

### Phase 1b

| Box | Status | Evidence / gap |
|---|---|---|
| P7 Accessibility audit passes on every screen and sheet; identifiers; Tab reaches every control | Not done | Some identifiers added (key, enable, add-server, rename); audit and Tab test not run |
| P8 Spec line → file:line table; quoted strings in source | Partial | Screens follow the specs. No mapping table yet; `scripts/check-spec-copy.sh` doesn't exist. Known deviations below |
| P1 Views and view models hold no rule | Partial | As in 1a; status words and tones only in `ProviderWords` |
| P9 UI tests: wrong key fails Test; Add Server rejects bad/http addresses; rename and override survive relaunch | Not done | — |

## Known gaps and deviations

- **Unchecked in the app:** screens were checked as rendered images on mock data, not driven in the running app.
  Light appearance was checked only for the model card.
- **Apple Intelligence link:** the System Settings URL (`com.apple.Siri-Settings.extension`) is unverified.
- **General › Transcription footer:** the old app's sentence on how the speech model streams is not shown yet.
- **Default Models › Transcription picker:** a plain picker. The old app's per-row facts (Live, Download size, needs
  setup) are not shown.
- **Read-aloud voices:** cloud engines' fixed voice lists depend on Rust's `list_voices`; only the system voices were
  checked.
- **Provider model rows:** the model's logo is the provider's, not the model maker's.
- **Snapshots:** about 20 preview snapshots are recorded and await owner approval (Loading, Form sheet ×2, Segmented
  choice, Icon buttons, Model card, and the earlier batch).
- **Unrelated working-tree changes:** `app/Package.resolved` is rewritten by the Swift tooling and left uncommitted;
  the release session's files are untracked and untouched.

## To close Phase 1

1. A reviewer agent with fresh context checks every box above against code, specs and pillars, with evidence. Fixes,
   then re-review.
2. UI tests on `--backend-temp`:
   - a key, toggle and model add/remove survive each step;
   - a wrong key fails Test with the authentication sentence;
   - Add Server rejects a bad address and a plain-http remote one;
   - a rename and an override survive a relaunch;
   - `performAccessibilityAudit()` and a Tab walk on each screen.
3. Update `docs/architecture.md` and `docs/parity.md`; write the spec-copy check or a spec mapping table.
4. Proof to the owner: light and dark screenshots in `target/screenshots/settings/1b/`, and the gate summary lines.
   Then the owner approves snapshots and ticks Phase 1.

## Phase 2: Personalization, MCP Servers, Notifications, Storage

Four panes, with their rules moved into Rust the same way as Phase 1.

- **Personalization:** profile, responses, custom instructions, prompt templates, saved prompts, memory (list and
  graph), vocabulary (with sounds-like and recognition boost, reaching speech recognition), spoken languages, and model
  tuning presets reaching the on-device engine.
- **MCP Servers:** the `mcp_config.json` servers as typed rows (unknown fields kept), add/edit/delete sheets, JSON
  editing, trust and permissions, limits (`maxToolCalls`), and reconfigure: affected servers restart and failures are
  reported.
- **Notifications:** every kind actually posts at its event (recording ready, Hex imports, model downloads, chat
  replies, to-do reminders), each honouring its switch.
- **Storage:** retention per kind with a purge on schedule, Delete All, Clear Cache, model catalog refresh, the data
  folder, and the search index status.
- **Shared UI:** an editable list (native table with + / − and search).
- **Done when:** the same pillars hold (Rust owns rules, typed contract, patch tests, consumer tests), the screens match
  their specs, there are UI tests on `--backend-temp` (vocabulary errors, MCP add/edit/delete, retention confirm),
  screenshots exist, and a reviewer signs off.

## Phase 3: Analytics, Integrations, Shortcuts, About

- **Analytics:** a usage report from Rust: periods with stepping, buckets, averages, top five plus Other, change against
  the previous window, the lead measure. Charts (Swift Charts), Most Used, Requests, Tokens, per-part pages, a Tools
  table, and a Prices table with a price form. A set price re-costs earlier calls.
- **Integrations:**
  - Reminders sync rules and state move into Rust; the state leaves UserDefaults.
  - Notes export rendering in Rust.
  - Hex follower, watch state and catch-up import.
  - Calendar meta built in Rust.
  - Coding agents and MCP host status.
  - URL actions (`record`, `stop`, `ask`, `meeting`, `show`, `settings`) parsed in Rust.
- **Shortcuts and About:** re-checked against the pillars.
- **Done when:** each integration switch drives its consumer, prices re-cost history, every URL action runs from the
  command line, the screens match their specs, there are UI tests and screenshots, and a reviewer signs off.

After Phase 3, every Settings screen is rebuilt on the one Rust engine, and the plan is complete.
