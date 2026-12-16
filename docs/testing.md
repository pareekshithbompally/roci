# Testing: layers and priorities

The only testing rule for this repo (owner, 2026-12-05): **a focused, numbered, minimal suite on quality.** Fifty tests
done right beat a thousand weak ones. While working on a feature, module or group of code, delete the useless tests in
it as you go, a little at a time. Never chase coverage.

A test earns its place only if it would catch a bug a user would notice, and nothing above or below it already catches
that bug.

## What to test, in priority order

1. **Data is never lost or corrupted.** Patches keep the rest of a record and fields the app doesn't know. A stored
   value that can't be read is never overwritten. Old-app data loads. Two edits at once both land.
2. **A setting reaches what it controls.** One test for each consumer named in the key list
   (`docs/plans/settings-rebuild.md`).
3. **Each error the user sees comes back typed.** Its code, its recovery and its typed reason (for example a wrong key
   → `Unauthorized`).
4. **Rules with real branches.** Status order, address checks, option limits. Use one table-driven test per rule, not
   one test per case.
5. **The app works over the real backend.** A user flow on `--backend-temp` (UI tests).

Don't test: getters, plain mappings (`From` impls, `+Bindings.swift`), anything the compiler already checks, the mock,
copies of old-app tests, or the same rule again at a second layer.

## Layers

| # | Layer | Where | Tests | Network |
|---|---|---|---|---|
| R1 | Rust unit | `#[cfg(test)]` in the same file | rules and patches (priorities 1, 3, 4) | none |
| R2 | Rust store | core tests on `open_test_store()` (in memory, fixed key) | ops end to end inside one crate (1, 2) | none |
| R3 | Rust api | `crates/api/tests/` on a temp folder | a call reaching its consumer (2) | local stub server only (`test_server`) |
| S1 | Swift view model | `app/Tests/FeaturesTests` on `MockClient` | what the view model sends and shows | none |
| S2 | Bindings smoke | `app/Tests/BindingsSmoke`, `scripts/check-bindings.sh` | the ffi starts and answers | none |
| S3 | UI | `macos/UITests` on `--backend-temp` | a few key flows, plus the accessibility audit | local stub only |
| S4 | Component logic | `app/Tests/UIComponentTests` | what shared components compute (Markdown, outline, live words) | none |

Push each test down to the lowest layer that can catch its bug. Rules live in Rust (R1/R2), never in a Swift test.

## How to write one

- Number each test in its file's suite (`// T1 …`) and name it after the bug it catches
  (`provider_edits_keep_the_rest_of_the_row`).
- One scenario per test, with several asserts where they belong to the same story.
- Never use API keys or a real provider. A hung test gets killed, marked ignored with a reason, and skipped.
