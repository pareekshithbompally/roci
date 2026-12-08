# Plan: one search, one paging, one list loader

Status: approved 2026-12-09.

## Why
| Today | Problem |
|---|---|
| The sidebar pages from the database by cursor, using the shared `Paging` / `loadsMore` / `PlaceholderRows` | Fine: this is the pattern to keep |
| Dictations fetch up to 500 rows once and filter them in Swift (`localizedStandardContains`) | A rule decided in Swift, no paging, no highlighting |
| ⌘K uses Rust FTS (`session_search`) and returns excerpts with `<<MARK>>` text markers; Swift ignores them | No highlighting; a fixed result cap; markers are presentation in Rust |

That is three implementations of one job. This plan leaves one of each.

## Ownership
| Piece | Owner | Shape |
|---|---|---|
| Search | Rust core | One engine over meetings, chats and dictations. Each hit carries the matched words' byte ranges in its excerpt or title (UTF-8 offsets), not markers |
| Paging | Rust api | Every list and every search returns `{ items, next }`. `next` is an opaque cursor; none means the end |
| Highlighting | UI kit | `HighlightedText(text, ranges)`: the ranges in the badge-strength emphasis from the Theme |
| List loader | UI kit | One `ListPhase`: first load (placeholders), loaded, loading more (placeholder rows at the end), empty, no match, failed. It reuses `Paging`, `loadsMore` and `PlaceholderRows` |
| Screens | Features | Connect only. No filtering, no matching, no paging logic |

## Milestones
**M1. Rust contract (agent R).**
- Dictations join the search index the way meetings and chats are indexed (the indexer's sources), so search covers them.
- `search(query, kinds, cursor, limit) -> SearchPage { hits, next }`. Each hit has kind, id, title, excerpt, timestamp and match ranges.
- `list_dictations(cursor, limit) -> DictationPage { items, next }`, cursor-paged like `list_items`.
- Remove the `<<MARK>>` markers and the fixed cap.
- Through the bridge and the Swift Client layer, mock included.
- Tests (numbered, minimal):
  - S1: ranges land on the matched words, including in non-ASCII text.
  - S2: pages join with no gaps or repeats.
  - S3: a dictation is found by its words.
  - S4: an empty query returns nothing.

**M2. Shared UI (agent S, alongside M1).**
- `HighlightedText`.
- `ListPhase`, plus one list container that draws each phase with the sidebar's pieces.
- Theme values only.
- Previews and snapshots for every phase.

**M3. Screens (agent S, after M1).**
- The sidebar moves onto `ListPhase`; its look doesn't change.
- Dictations:
  - search through Rust, paged on scroll, matches highlighted;
  - the Swift filter is deleted.
- ⌘K: paged results, highlighted excerpts, no marker handling.
- View-model tests on MockClient:
  - V1: Dictations asks Rust and shows hits in order.
  - V2: scrolling loads the next page once.
  - V3: each phase is reached (first load, empty, no match, failed).

**M4. Exit (me).** It is done when all of these hold:
- `grep` finds no list filtering in Features (`localizedStandardContains` / `.filter` on fetched rows) and no `MARK` in Swift.
- One loader is used by the sidebar, Dictations and ⌘K.
- `cargo test` passes, `swift test` (FeaturesTests, UIComponentTests) passes, and `scripts/build-macos.sh` passes. The build runs once, when no other build is running.
- A commit by path, including the pending model badge work.

## Stop rules
- Each item gets at most 2 fix attempts, then it's marked blocked and the agent moves on.
- Each agent stops when its milestone's items are all done or blocked.
- No unlisted refactors. No git, except read-only `git status` and `git diff`.
- Agents don't run `build-macos.sh`; M4 does, once.
