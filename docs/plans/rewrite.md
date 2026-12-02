# Rewrite — Phase 1: the Rust backend

The rules are in `docs/conventions.md`; that file wins any disagreement with this plan.
Branch: `rebuild/phase-1-rust`, cut from `main` at `7466a908` (release 1.13.5).
Commits use Conventional Commits, one commit per step below, or more where a step is large.

## What gets moved (measured 2026-12-02)

| Source | Files | Lines |
|---|---|---|
| src-tauri/src | 95 | 19,202 |
| src-tauri/plugins | 55 | 13,399 |
| src/services/ai | 52 | 3,401 |
| src/extensions | 33 | 2,476 |

Versions confirmed on crates.io: rig-core 0.47.1 and rig-rmcp 0.47.1 (rig-rmcp needs rmcp ^3.9; the app uses rmcp 3.10), and uniffi 0.33.0.

## Step 0 — Start
- [x] Create the branch `rebuild/phase-1-rust`.
- [x] Add the `docs/conventions.md` commit (`817568ce`).
- [x] Create `docs/adr/` and write an ADR for every decision made where the conventions are silent, numbered `0001-<topic>.md`.

## Step 1 — Inventory: `docs/migration.md`
- [x] Write one row per file in `src-tauri/src/**`, `src-tauri/plugins/**`, `src/services/ai/**` and `src/extensions/**`, with columns: old path | new home | Swift in Phase 2 | deleted.
- [x] Check each file in the starting map against the code itself.
- [x] Classify the files the map doesn't name. Found so far:
  - TypeScript: `extensions/usage`, `extensions/rag`, `extensions/context-pipeline`.
  - Rust: `plugins/tauri-plugin-store/src/usage.rs`, `src-tauri/src/network.rs`, `engine_readings.rs`, `desktop.rs`, `mobile.rs` and `ipc.rs`.
  - The `engines/` folder (llama-sys, llama.cpp, transcribe.cpp, patches) and the `native/` folder (`.m` and `.swift` files).
  - `services/ai/{image,speech,transcription,onDevice,apple}`.
- [x] Read `plugins/tauri-plugin-store/src/commands.rs` (3,711 lines). It is Tauri wiring, but any logic in it moves into `core`, and the inventory records where each piece goes.
- [x] Find out what `mcp_server` does (agents, host, relay). Write an ADR on whether it stays and, if it does, where.
- [x] The step is done when no row is left unassigned: 486 files in 258 rows, plus the files outside the four folders. ADRs 0001–0011 record the decisions.

## Step 2 — Workspace and `crates/core`
- [x] Set up the root `Cargo.toml` as a workspace with five members: core, ai, api, ffi and cli. It sets edition 2024, rust-version 1.91, the shared `[lints]` and `[workspace.dependencies]`. Package names are `roci-*`.
- [x] Move `engines/llama-sys` and `transcribe.cpp` to wherever `core::models` and `core::transcription` build them from. The ADR records where they go and keeps the `[patch.crates-io]` entry.
- [x] Create these modules and nothing else: store, search, knowledge, memories, sessions, meetings, recording, transcription, speech, models, library, secrets, settings, integrations, events, error.
- [x] Move the logic with its behavior unchanged, renaming to the conventions as I go. That means `verb_noun` function names, newtype IDs, `*_at` fields in i64 Unix ms, and one `thiserror` Error.
- [x] Replace each Tauri dependency:
  - `AppHandle` and `emit` become `core::events`, a tokio broadcast of `Event` whose variants are in the past tense.
  - `tauri::async_runtime` becomes tokio.
  - Tauri paths become a `Paths` struct passed in at startup.
- [x] Open an existing database: a test builds a database with the 1.13.5 schema, and `core` opens it unchanged. Any schema change gets a migration in `core::store`.
- [x] Test hybrid search ranking (search: RRF order, owner, kind and library filters).
- [x] Test graph queries (knowledge and memories tests, ported).
- [x] Test model downloads: resume with HTTP Range from the partial file, a 200 restarting it, and the SHA-256 check before use (ADR 0008).
- [x] Run fmt, clippy `-D warnings` and the tests for this crate before moving on.

### Loose ends from the core ports (close before step 2 is ticked)
- [x] Indexer start order: api subscribes the indexer's events receiver before `Store::open_store`, or launch indexing never runs.
- [x] models implements `search::Embedder` (with `is_installed`) and calls `Indexer::notify_embedder_ready` after a download and at launch; the old interactive and background GPU turns move into that implementation.
- [x] search's private `DOCUMENT` and `FILE_NAME` copies, and its `SourceKind`, are replaced by library's constants and sessions' `ItemKind`.
- [x] The calendar change hook (`on_events_changed`) and the reminders list plumbing: wire to `CalendarSource` when api is built. (api: `list_calendar_events` reads `CalendarSource` and fills call links; the Mac app calls `report_calendar_changed` on EventKit's change notification, which sends `ApiEvent::CalendarChanged`; reminder rows via `save_reminder` / `set_reminder_status` / `list_due_reminders`.)
- [x] llama_local finds the model by catalog revision (now also by file: `ModelFile`); the Gemma 4 file in the HF cache is another revision (`27cd68…` vs the catalog's `8903cb…`). Step 5's CLI run needs a way to name a model file directly.
- [x] Deleting a model must also tell transcription and speech to forget it (the old `local_model_remove` did); memory pressure must release speech-to-text through the `also` callback.
- [x] models.dev loading (`src/services/modalities.ts`) and the TS model registry (`src/services/ai/models/*`, `jobModel.ts`, `image/catalog.ts`, `transcription/cred.ts`) still to port into core::models.
- [x] api builds `Transcription`, `Speech` and `Notifications`; passes `transcription.release_idle_model()` to `Models::watch_memory_pressure`; reloads muted kinds at start and on `SettingChanged { key: "notifications" }`; forwards notification answers to `receive_response`.
- [x] api's delete-model calls `transcription.forget_model` (on a blocking thread) or `speech.forget_model` before `Models::delete_model`.
- [x] Hex's data folder is passed as a parameter; decide whether it joins `Paths`. (Decided: it stays outside `Paths`, as `BackendConfig.hex_data_dir`: it is another app's folder, not ours.)
- [x] ffi and cli need the Swift runtime rpath (`/usr/lib/swift`): set for every binary in `.cargo/config.toml`.
- [x] api passes a live-audio channel to `start_recording` and feeds transcription from it; the Mac app shows the System Audio Recording prompt itself and calls `set_call_detection_muted`.
- [x] api creates `ModelsDev` and calls `ensure_loaded`; the order is: subscribe events, `Store::open_store`, `search::start_search`.
- [x] The rest of `modelResolver.ts` (`keyedSelection`, `resolveChatModel`, `getProviderType`, `isManagedSDK`, `canListModels`) goes with ai::providers.
- [x] The agent loop must apply `ProviderModel.settings` and `make_chat_settings` to each request (Anthropic cache marker, thinking options, llama-server fields, web-search tools): Rig has no model-level hook for them.
- [x] `RunningTranscript` (live transcript tail for @-mentioned live meetings) is a closure the api supplies.
- [x] api: build `SpeechEngines`; call `replace_cloud_speech_choice` at startup; keep a `CancelToken` per meeting; read `autoTranscribe`; after `transcribe_meeting` returns `Done`, run `ai::structured::analyze_meeting` and save with `meetings::save_summary` (Step::Summarize).
- [x] Imported audio other than WAV: the Mac app converts it first (docs/architecture.md).
- [x] A lagged event receiver no longer drops saves: the indexer reconciles at once (stale sources queued), with a test that forces a lag; noted in docs/architecture.md.

## Step 3 — `crates/ai` (Rig, pinned `=0.47.1`)
- [x] Write the providers, one file each: openai, anthropic, gemini, mistral, groq, openai_compatible, llama_server, llama_local and apple_on_device.
- [x] Make `llama_local` a custom `CompletionModel` over `core::models`.
- [x] Make `apple_on_device` a custom `CompletionModel` driven by an `AppleOnDeviceModel` trait, which the Mac app implements.
- [x] Port the agent from `tool-orchestrator`: the loop (streaming, tool calls, max_turns, on_tool_call), step_guard, context_fit, citations and extras (title and follow-ups).
- [x] Port the tools, one file each, calling `core` directly.
- [x] Add MCP through rig-rmcp, including list_changed, and port structured output, image generation and prompts.
- [x] Check Rig 0.47.1's agent API before porting, and write ADRs for the step loop (0013, on rig-agent's hook) and for deferred tools (0014).
- [x] Test the agent loop against a mock model, and test every tool.

### Rule for the ai merge
- [x] All prompt text lives in `ai::prompts`, one file per prompt, byte-identical to the old app's; `agent/`, `tools/`, `providers/` and `structured/` keep only logic and call the builders. Check every file at merge.
- [x] Model-facing text that names the app ("In Roci's chat…", "no text Roci can read") takes the display name from the identity values (ADR 0012) instead of the literal name.

## Step 4 — `crates/api`
- [x] Write `Backend` with async `verb_noun` methods grouped by domain: sessions, chat, meetings, recording, transcription, search, knowledge, memories, library, models, providers, mcp, settings and secrets.
- [x] Add `capabilities()` and `subscribe_events()`.
- [x] Make `stream_chat` yield `ChatEvent`, with variants TextDelta, ReasoningDelta, ToolCallStarted, ToolCallFinished, SourcesFound, Finished and Failed.
- [x] Return `ApiError { code, message }` for every error, with stable snake_case codes, and test the code mapping.

## Step 5 — `crates/ffi`, `crates/cli`, scripts
- [ ] Make `ffi` the UniFFI exports of Backend, its types, its streams and the `AppleOnDeviceModel` callback interface, with no logic. It is the only crate that depends on uniffi.
- [ ] Write `scripts/build-xcframework.sh`. It builds for aarch64-apple-darwin, writes the XCFramework to `app/Sources/FFI/`, and writes the generated Swift to `app/Sources/Bindings/`.
- [x] Give `cli` three commands: `chat "<prompt>"`, `search "<q>"` and `meetings list`.

## Step 6 — Repo cleanup
- [x] Move `src/`, `index.*`, `package.json`, `package-lock.json` and the vite, tailwind, postcss and ts configs into `legacy/web/`.
- [x] Move the plugins' Swift sources into `legacy/swift/`.
- [x] Delete `src-tauri/`.
- [x] Write `ios/README.md` containing "Placeholder. iOS comes after macOS."
- [x] Update `.gitignore` (drop the `src-tauri` entries, add `target/` and `app/Sources/FFI/*.xcframework`) and `README.md`.
- [x] Do not create `crates/server` or anything else for iOS.

## Done when
- [ ] `cargo fmt --check`, `cargo clippy --workspace -- -D warnings` and `cargo test --workspace` all pass.
- [x] Tests cover the agent loop, every tool, hybrid search ranking, graph queries, opening an existing database, and ApiError codes.
- [x] `cargo run -p roci-cli -- chat "..."` streams an answer with tool calls, once on a cloud provider and once on llama_local (OpenAI gpt-4.1-mini and Gemma 4 E4B in-process, both calling `find`).
- [ ] `scripts/build-xcframework.sh` produces the XCFramework and the Bindings.
- [x] `docs/architecture.md` and `docs/migration.md` are complete, with no "TBD".

## Test setup (checked 2026-12-02)
- docs/ is tracked in this repo, unignored in the first commit.
- Cloud: OpenAI, key given in `OPENAI_API_KEY` at run time, never in the repo. Checked live (models 200, chat ok).
- llama_server: the local server at `127.0.0.1:9931` serves `ggml-org/gemma-4-E4B-it-GGUF:Q4_0`. Checked live (chat ok).
- llama_local: `~/.cache/huggingface/hub/models--ggml-org--gemma-4-E4B-it-GGUF/snapshots/27cd6836…/gemma-4-E4B-it-Q4_0.gguf` (4.3 GB). The vendored llama.cpp in `engines/` knows the gemma4 architecture.
