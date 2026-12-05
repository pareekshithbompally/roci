# Resume brief: Settings rebuild, Phase 1

Written 2026-12-05 when the owner stopped the session. Read this first, then follow it in order. Do not re-plan.

## Goal (the success criterion)

Every Settings screen, starting with Phase 1's Providers, works in the real app on the user's data exactly as the old
app did — each setting owned and applied by Rust, nothing lost or duplicated, laid out per Apple's macOS conventions —
and a reviewer agent has validated every claim with tests and screenshots before the owner sees it.

**Phase 1 is done when** the Phase 1a and 1b checklists in `docs/plans/settings-rebuild.md` are all ticked from a
reviewer agent's report, and the owner has been shown: screenshots of every Providers / Default Models / General screen
(light and dark) from the app running on `--backend-temp`, and the test summary lines.

## Read before touching code

1. `docs/plans/settings-rebuild.md` — the approved plan: pillars P1–P9, the settings key list, Phase 1a/1b items and
   checklists, decisions D1–D9, and the "Progress" table at the end.
2. `docs/adr/0027-settings-ownership.md` and the amended ADRs 0007, 0015, 0017.
3. `docs/plans/settings-specs/providers.md` and `default-models-general.md` — what each screen must show and do.
4. Commit `6b89e632` — the Rust settings core. Copy its patterns (change enum + one call per area, patch engine,
   `Recovery`, typed `SettingChanged`) for everything new.

## Current state (verified 2026-12-05)

- **Committed, green:** Phase 0 docs (`94f1b73c`, `0acb1ac5`, `060517d2`); Rust settings core (`6b89e632`: 599 Rust
  tests pass, clippy clean).
- **Uncommitted, broken:** a stopped agent's partial provider work in ~16 files under `crates/` (catalog
  consolidation in `core/models/registry/sources.rs`, provider ops in `core/settings/providers.rs`, `core/secrets.rs`,
  `ai/providers.rs`, `ai/providers/openai_compatible.rs`, etc.). `cargo build --workspace` fails: items made private or
  missing in `openai_compatible.rs` (`needs_https`, `normalize_local_url`, `LOCAL_SERVERS`, `get_server_host`).
- **Also uncommitted (earlier work, superseded by the plan):** Swift `Client/Models/ProviderData.swift`,
  `Features/Settings/ProviderCatalog.swift`, provider calls in `Client/BackendClient.swift`, `Local/LocalClient.swift`,
  `Mock/MockClient.swift`, `Mock/MockState.swift`; `app/Package.resolved`; Rust `SEEDED_MODELS` in
  `crates/ai/src/providers.rs` (D3 says remove it). New snapshot PNGs under
  `app/Tests/UIComponentTests/__Snapshots__/` await approval — do not commit them until the gallery is approved.
- **Swift does not build:** it still calls `getSetting` / `setSetting` / `listSettings`, removed from the ffi in
  `6b89e632`. Expected until the Swift step.
- **Not ours:** `.github/workflows/release.yml`, `scripts/release-macos.sh`, `docs/release.md`,
  `docs/handoff/release-ci.md` belong to the release session. Never edit them.

## Steps, in order

1. **Provider work: finish, don't restart.** Read the uncommitted `crates/` diff (`git diff -- crates`). Finish it to
   plan Phase 1a items 2–3 and 5 (catalog once in `sources.rs` incl. remote Ollama `ollama` "Ollama (Remote)" and
   `local:ollama`; `update_providers(ProviderChange)` with SetActive / SetApiKey / SetBaseUrl / SetServerApp /
   AddModel / RemoveModel / RenameModel / SetModelOverride, each one transaction keeping the rest of the row;
   `test_provider` saving `connection_check` with a typed failure; `list_provider_settings`; `add_local_server`;
   `delete_provider`; `update_engine(EngineChange)`; Apple Intelligence status; `Unauthorized` naming its provider;
   remove `SEEDED_MODELS`). Tests as in the plan, including the data-loss scenario (set key → toggle → add model →
   remove model: key, base URL, models survive) with a local stub HTTP server (no network). Gates: `cargo test
   --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
   `scripts/check-bindings.sh`. Commit with explicit paths.
2. **Swift Phase 1a** (plan items 8–12): typed client calls and `Recovery`; delete `SettingKey` (Swift copy),
   `StoredSetting`, `NotificationPrefs`, `IntegrationSetting`, `ProviderData`, `ProviderCatalog`,
   `BackendClient+Settings` helpers, `Features/Settings/Shared/StoredValue.swift`; MockClient with typed stores and no
   rules; move every caller (General, Default Models, Notifications, current Providers screen, Chat `chatModel`, Shell,
   `macos/App/Integrations.swift`, `RemindersSync`, `NotesExporter`, Spotlight) to typed calls; shared form sheet +
   segmented choice with previews; `--backend-temp <folder>` with its own Keychain item. Gates: `swift test`,
   `scripts/audit-design.sh lint previews`, `scripts/build-macos.sh`. Commit.
3. **Reviewer on Phase 1a:** a fresh agent checks every Phase 1a box against code, specs and pillars, with evidence.
   Fix and re-review until all pass; tick boxes from its report only.
4. **Phase 1b screens** (plan Phase 1b items 1–6) on the provider calls; UI tests on `--backend-temp` (wrong key fails
   Test; data survives enable/disable and model edits; Add Server errors; rename/override persist across relaunch);
   accessibility audit; spec-copy check.
5. **Reviewer on Phase 1b**, as in step 3.
6. **Proof to the owner:** screenshots in `target/screenshots/settings/1b/<screen>-<mode>.png`, the gate summary lines,
   and the reviewer's report. Nothing else first.

## Working rules (the owner's, non-negotiable)

- Work in this order without re-planning; report progress only at step boundaries, in a few lines.
- Delegate long steps to background agents with briefs that cite the plan; review their diffs and rerun their gates
  yourself before moving on. Keep it lean: thin operations over existing Rust; no new frameworks; no duplicated
  tables, defaults or rules (P1, P3).
- Never `git stash`, `reset` or `checkout`; commit only your own files by explicit path; never `git add -A`.
- No API keys or network in tests. The OpenAI key the owner once pasted must never be written anywhere.
- Ask the owner only for decisions the plan doesn't settle; state the recommendation.
