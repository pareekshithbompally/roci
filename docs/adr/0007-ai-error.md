# 0007. The ai crate's Error, and where error sentences live

Status: accepted, 2026-12-02. Amended 2026-12-05 (copy ownership, below).

## Context
The conventions want one thiserror Error per crate, but the ai module list has no `error`. The TS layer turned errors into user sentences that name Settings screens.

## Decision
- ai's `Error` is defined in `crates/ai/src/lib.rs`, the crate root. core keeps `core::error` as listed.
- api maps both to `ApiError { code, message }`. `message` is for logs.
- The sentences the user reads are written in Swift in Phase 2, keyed by `code`.

- core has `setup_required` for problems the user fixes in Settings (choose a model, add an API key), separate from `unavailable` (the feature can't run here).

## Consequences
Codes are stable and tested; changing one is a breaking change to the app.

## Amended 2026-12-05
Settings showed Rust and Swift both writing words for the same facts (statuses, failures, sizes, dates), and Swift
guessing recovery from `message` text. Plan `docs/plans/settings-rebuild.md` (P1, decision D5) settles who writes what:

- Rust returns **facts**: an enum for every closed set (statuses, presets, validation failures, recovery meanings),
  with the parameters each needs (a provider id, a limit, a count); numbers; byte counts; timestamps (Unix ms).
- Swift writes every word of a closed set, and formats every number, size, date, duration and relative time with
  Foundation (`formatted(...)`, `ByteCountFormatStyle`, `RelativeDateTimeFormatter`, and the like).
- Rust text reaches the screen only when it is open-ended: messages from a provider, server or MCP server; user data;
  model names. `ApiError.message` stays for logs and is never parsed.
- `ApiError` carries a structured recovery meaning beside its `code` (ADR 0027); Swift maps it to a pane and words.

Why: one owner per word, so copy is consistent and testable in one place; formatting follows the user's locale; Rust
tests check facts, not sentences.
