# Detail paging: audit checklist

The audit of `docs/plans/detail-paging.md` (increment 1). The audit is read-only: no edits, no builds, no git
commands that change state. It covers only the files that increment changed (`git diff` and the untracked files) and
judges them against the spec, `docs/UI.md` (§6, §7) and `docs/conventions.md`. Report only real defects; no nits, no
style preferences.

## How to audit

Follow each user flow through the code, end to end: Rust core → `crates/api` → `crates/ffi` → `BackendClient` /
`LocalClient` / `MockClient` → view model → view. At every step ask:
- What does the user see?
- What state is kept, and when is it released?
- What moves on screen?

## 1. Flows

| # | Flow | Must hold |
|---|---|---|
| F1 | Open a short chat (< 30 messages) | Opens at the latest message; no paging and no placeholder; the question-rises-on-send behaviour works |
| F2 | Open a long chat | The latest 30 load; scrolling up within one screen of the top asks for the older 30; the first visible message stays put when they arrive; stops at the first message |
| F3 | Send in a long chat, then scroll up | The new question and its streaming reply sit after the loaded messages; paging up still works; no duplicate or missing message where the pages meet |
| F4 | A reply finishing while older pages load | Turns keep their identity (`messageId`); nothing reorders or flickers |
| F5 | Open a long meeting | Summary and chapters, then the first 100 turns drawn lazily; scrolling down within one screen of the end asks for the next 100; the playing-turn highlight and time links work across pages |
| F6 | ⌘F in a long meeting | A match in an unloaded turn loads the pages up to it, then scrolls to it; ⌘G and ⇧⌘G step across pages; the match count is the whole meeting's |
| F7 | A meeting recording, then Stop | The live transcript is unaffected by paging; after Stop the stored turns load from page one |
| F8 | Open 11 chats or meetings | The oldest is released; reopening it loads again; the open, streaming, recording and unsaved-notes ones are never released |
| F9 | Memory pressure warning | Releases every detail except the never-released ones; lists trimmed to their first page; nothing on screen changes |
| F10 | Lists (sidebar, To-dos, Dictations, Knowledge, Gallery, ⌘K) | Prefetch is now one screen's height; otherwise unchanged |

## 2. States: zero state and after it

For each screen touched (chat, meeting, and the lists through `loadsMore`):
- **Zero state:**
  - Nothing for 300 ms (`LoadingGate`).
  - Then placeholders in the screen's own shape: `.turn` for chat and transcript, centred in the page column and aligned with what replaces them.
  - Empty and no-match notes centred on the page.
  - Nothing at the window's edges.
- **After zero state:**
  - Content crossfades in once.
  - Pages insert with no animation and nothing jumps.
  - Refreshes change values in place.
  - A failure shows `FailureNote` and leaves no placeholder behind.
- **Paging placeholders:**
  - Chat: at the top, 2 turns.
  - Transcript: at the bottom, 3 turns.
  - Each is one inert element.

## 3. Motion

Against the table in `docs/UI.md` §7:
- One animation per change, scoped (`.motion(_:value:)` keyed on the one value that changes), and only `Motion`
  tokens.
- No page-wide animation; no spring or slide for a swap; a page arriving has none at all.
- Prepending keeps the first visible message in place (`scrollPosition(id:)` and `scrollTargetLayout`).
- Reduce Motion: crossfades instant, nothing moves.

## 4. Memory and retention

- **One owner:** the `ShellViewModel` store with `detailLimit = 10`. Opening a detail moves it to the front, and the
  11th releases the oldest.
- **Release is complete:** a released view model's event listeners (`listening` tasks), playback (`AudioPlayback`),
  timers and pending saves are stopped or finished. No task outlives its model (check `[weak self]` and cancellation).
  No dictionary keeps a released model alive (`chats`, `meetingChats`, `documentChats`, `meeting`, `onCreated`
  closures).
- **Never released:** the open detail, a chat streaming, a meeting recording, and a meeting with unsaved notes (it
  saves first).
- **Memory pressure:** one `DispatchSource.makeMemoryPressureSource` in `AppSession`, kept alive, on the main queue,
  cancelled on shutdown, calling one `ShellViewModel` method.
- **Nothing builds up:** loaded pages are bounded by what was opened and scrolled, and released with their model.

## 5. Backend calls

- `get_chat_messages(id, before_seq, limit)` and `get_meeting_turns(id, from, limit)`:
  - A `LIMIT` query on an indexed column (check the schema's indexes); no full read then a slice.
  - The documented order; correct at the ends (none older, past the last turn).
  - Errors map the existing way (`ApiError`).
- Every layer has the call: core, api, ffi, `BackendClient`, `LocalClient`, `MockClient`. Names follow the crate's
  existing style.
- `find_in_meeting` still returns absolute turn indices, and the view model maps them onto loaded pages.
- **Tests:** exactly one per new call, covering order, limit and the end; nothing else added.

## 6. Code

- The spec's scope only: nothing outside the listed screens and calls.
- The kit only; tokens only; named constants for every size, limit and count; one-line comments; no duplicated code.
- Extend the existing owners: `PagedList` / `loadsMore` for paging, `PlaceholderRows` for shapes, `LoadingGate` for
  loading. No parallel mechanism.
- Docs match the code: `docs/UI.md` §7 table, the `.turn` shape in `docs/design-system.md`, the spec's Status line.
- Compile correctness by reading: Swift 6 concurrency (MainActor, Sendable), uniffi record and type mappings,
  generics, no clashes with SwiftUI type names (`Client.TextRange`).

## 7. Report

1. Numbered defects, most severe first. Each gives file:line, the defect, what the user sees, and the concrete fix.
2. One line per flow F1–F10: holds, or the defect numbers that break it.
3. `Sign-off: yes/no` and one line: `Checked and fine: …`.
