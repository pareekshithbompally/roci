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
- [ ] Create the branch `rebuild/phase-1-rust`.
- [ ] Add the `docs/conventions.md` commit, if docs are tracked (open question 1).
- [ ] Create `docs/adr/` and write an ADR for every decision made where the conventions are silent, numbered `0001-<topic>.md`.

## Step 1 — Inventory: `docs/migration.md`
- [ ] Write one row per file in `src-tauri/src/**`, `src-tauri/plugins/**`, `src/services/ai/**` and `src/extensions/**`, with columns: old path | new home | Swift in Phase 2 | deleted.
- [ ] Check each file in the starting map against the code itself.
- [ ] Classify the files the map doesn't name. Found so far:
  - TypeScript: `extensions/usage`, `extensions/rag`, `extensions/context-pipeline`.
  - Rust: `plugins/tauri-plugin-store/src/usage.rs`, `src-tauri/src/network.rs`, `engine_readings.rs`, `desktop.rs`, `mobile.rs` and `ipc.rs`.
  - The `engines/` folder (llama-sys, llama.cpp, transcribe.cpp, patches) and the `native/` folder (`.m` and `.swift` files).
  - `services/ai/{image,speech,transcription,onDevice,apple}`.
- [ ] Read `plugins/tauri-plugin-store/src/commands.rs` (3,711 lines). It is Tauri wiring, but any logic in it moves into `core`, and the inventory records where each piece goes.
- [ ] Find out what `mcp_server` does (agents, host, relay). Write an ADR on whether it stays and, if it does, where.
- [ ] The step is done when no row is left unassigned.

## Step 2 — Workspace and `crates/core`
- [ ] Set up the root `Cargo.toml` as a workspace with five members: core, ai, api, ffi and cli. It sets edition 2024, rust-version 1.91, the shared `[lints]` and `[workspace.dependencies]`. Package names are `roci-*`.
- [ ] Move `engines/llama-sys` and `transcribe.cpp` to wherever `core::models` and `core::transcription` build them from. The ADR records where they go and keeps the `[patch.crates-io]` entry.
- [ ] Create these modules and nothing else: store, search, knowledge, memories, sessions, meetings, recording, transcription, speech, models, library, secrets, settings, integrations, events, error.
- [ ] Move the logic with its behavior unchanged, renaming to the conventions as I go. That means `verb_noun` function names, newtype IDs, `*_at` fields in i64 Unix ms, and one `thiserror` Error.
- [ ] Replace each Tauri dependency:
  - `AppHandle` and `emit` become `core::events`, a tokio broadcast of `Event` whose variants are in the past tense.
  - `tauri::async_runtime` becomes tokio.
  - Tauri paths become a `Paths` struct passed in at startup.
- [ ] Open an existing database: a test builds a database with the 1.13.5 schema, and `core` opens it unchanged. Any schema change gets a migration in `core::store`.
- [ ] Test hybrid search ranking and graph queries.
- [ ] Run fmt, clippy `-D warnings` and the tests for this crate before moving on.

## Step 3 — `crates/ai` (Rig, pinned `=0.47.1`)
- [ ] Write the providers, one file each: openai, anthropic, gemini, mistral, groq, openai_compatible, llama_server, llama_local and apple_on_device.
- [ ] Make `llama_local` a custom `CompletionModel` over `core::models`.
- [ ] Make `apple_on_device` a custom `CompletionModel` driven by an `AppleOnDeviceModel` trait, which the Mac app implements.
- [ ] Port the agent from `tool-orchestrator`: the loop (streaming, tool calls, max_turns, on_tool_call), step_guard, context_fit, citations and extras (title and follow-ups).
- [ ] Port the tools, one file each, calling `core` directly.
- [ ] Add MCP through rig-rmcp, including list_changed, and port structured output, image generation and prompts.
- [ ] Test the agent loop against a mock model, and test every tool.

## Step 4 — `crates/api`
- [ ] Write `Backend` with async `verb_noun` methods grouped by domain: sessions, chat, meetings, recording, transcription, search, knowledge, memories, library, models, providers, mcp, settings and secrets.
- [ ] Add `capabilities()` and `subscribe_events()`.
- [ ] Make `stream_chat` yield `ChatEvent`, with variants TextDelta, ReasoningDelta, ToolCallStarted, ToolCallFinished, SourcesFound, Finished and Failed.
- [ ] Return `ApiError { code, message }` for every error, with stable snake_case codes, and test the code mapping.

## Step 5 — `crates/ffi`, `crates/cli`, scripts
- [ ] Make `ffi` the UniFFI exports of Backend, its types, its streams and the `AppleOnDeviceModel` callback interface, with no logic. It is the only crate that depends on uniffi.
- [ ] Write `scripts/build-xcframework.sh`. It builds for aarch64-apple-darwin, writes the XCFramework to `app/Sources/FFI/`, and writes the generated Swift to `app/Sources/Bindings/`.
- [ ] Give `cli` three commands: `chat "<prompt>"`, `search "<q>"` and `meetings list`.

## Step 6 — Repo cleanup
- [ ] Move `src/`, `index.*`, `package.json`, `package-lock.json` and the vite, tailwind, postcss and ts configs into `legacy/web/`.
- [ ] Move the plugins' Swift sources into `legacy/swift/`.
- [ ] Delete `src-tauri/`.
- [ ] Write `ios/README.md` containing "Placeholder. iOS comes after macOS."
- [ ] Update `.gitignore` (drop the `src-tauri` entries, add `target/` and `app/Sources/FFI/*.xcframework`) and `README.md`.
- [ ] Do not create `crates/server` or anything else for iOS.

## Done when
- [ ] `cargo fmt --check`, `cargo clippy --workspace -- -D warnings` and `cargo test --workspace` all pass.
- [ ] Tests cover the agent loop, every tool, hybrid search ranking, graph queries, opening an existing database, and ApiError codes.
- [ ] `cargo run -p roci-cli -- chat "..."` streams an answer with tool calls, once on a cloud provider and once on llama_local.
- [ ] `scripts/build-xcframework.sh` produces the XCFramework and the Bindings.
- [ ] `docs/architecture.md` and `docs/migration.md` are complete, with no "TBD".

## Open questions (blockers only)
1. The brief says the first commit is `docs/conventions.md`, but `docs/` is gitignored and stays local. Should docs be force-added, or should that commit be skipped?
2. The cloud run of the CLI needs an API key. Which provider's key should I use, and where is it: the app's keychain or an environment variable?
3. The llama_local run needs a model on disk. Which model should I use, and is one already downloaded by the app?
