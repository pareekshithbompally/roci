# 0007. The ai crate's Error, and where error sentences live

Status: accepted, 2026-12-02

## Context
The conventions want one thiserror Error per crate, but the ai module list has no `error`. The TS layer turned errors into user sentences that name Settings screens.

## Decision
- ai's `Error` is defined in `crates/ai/src/lib.rs`, the crate root. core keeps `core::error` as listed.
- api maps both to `ApiError { code, message }`. `message` is for logs.
- The sentences the user reads are written in Swift in Phase 2, keyed by `code`.

- core has `setup_required` for problems the user fixes in Settings (choose a model, add an API key), separate from `unavailable` (the feature can't run here).

## Consequences
Codes are stable and tested; changing one is a breaking change to the app.
