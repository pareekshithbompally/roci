# Plan: close out this session's work for 2.0.0

Status: in progress, 2026-12-10. Scope is exactly the owner's list; nothing beyond it.

| # | Chunk | What "done" means |
|---|---|---|
| A | Details popover (in the tree) | Swift client and feature tests green; committed by path |
| B | Shared paged list | One `PagedList` in Swift drives Dictations, To-dos, Gallery, the sidebar's Recents and ⌘K Search: one page size (`Paging.pageSize`, 30); a guard against late answers; a change re-reads the first page and keeps the rest (no refetch of everything shown); a delete removes its row in place; while a page loads, the kit's placeholder rows (and tiles on grids) shimmer. Knowledge pages by cursor in Rust, as the others do, in place of its 500 cap |
| C | Audit on the pillars | One pass over this session's code against `CLAUDE.md` and `docs/conventions.md`: Rust owns rules, typed contracts, one owner per rule, shared kit, theme tokens only, one-line comments, no dead code; findings fixed |
| D | Repository hygiene | Stray generated test output out of the tree (the untracked snapshot PNGs); no test payloads or scratch files tracked; the approved snapshot references and README images left as they are |
| E | README | Rewritten to the app as it stands: what it is, what it does, how it's built, how to build it |
| F | Version 2.0.0 | `Cargo.toml` workspace version, and every place that mirrors it (the Mac app's version, `Cargo.lock`) |
| G | Checks | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`, `swift test`, the design audit's lint and previews steps, the secrets scan, a greps pass (TODO/FIXME, `print(`, `unwrap(` outside tests); all green |
| H | Commit and hold | Committed by path, in chunk order; no push, no tag (the owner runs the release) |
