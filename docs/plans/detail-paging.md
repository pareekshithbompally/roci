# Detail screens: paging, opening position, retention (increment 1)

Status: **built 2026-12-11, not yet app-built or reviewed.** Rust `get_chat_messages` (by `(chat_id, seq)`) and `get_meeting_turns` through core, api, ffi, `BackendClient`, `LocalClient`, `MockClient`, one test each; `getChat` is the header only and `MeetingDetail` carries the first 100 turns and `turn_count`. Chat opens at its latest 30 and pages up (`loadsMore(edge: .top)`); the transcript is lazy and pages down, ⌘F reads up to its match; `loadsMore` asks one screen ahead; `PlaceholderRows(.turn)`; `ShellViewModel` keeps 10 details and `releaseMemory()` runs on memory pressure. Deviations: a transcript is one row of segments, so `get_meeting_turns` reads that row by its key and slices its turns (no `LIMIT`); chat and transcript keep their cursors in their view models (`PagedList` appends and re-reads its first page, which fits neither prepending nor indexed turns); memory pressure trims only lists off screen.
Rules: `docs/UI.md` (§6 states and loading, §7 motion) and `docs/conventions.md`. Scope: the front screens' chat and
meeting transcript, how they page and where they open, and which detail screens stay in memory. Nothing else changes
(no settings, no new features, no other screens). Where this spec is silent, follow the existing pattern; never
invent a new one.

## 1. What changes, in one table

| # | Today | After |
|---|---|---|
| 1 | A chat opens at its **first** message | A chat opens at its **latest** message, as Messages and Slack do |
| 2 | A chat loads **every** message at once | The latest **30** messages (`Paging.pageSize`); older ones 30 at a time as you scroll **up** |
| 3 | A meeting loads and **draws** every transcript turn at once (a plain `VStack`) | The first **100** turns (`Paging.transcriptPageSize`), drawn lazily; the next 100 as you scroll **down** |
| 4 | ⌘F in a meeting scrolls only to turns that are drawn | ⌘F loads the pages up to the match's turn, then scrolls to it |
| 5 | Lists ask for the next page 200 pt before the end (`Layout.loadMoreDistance`) | Every pager asks when the edge is within **one screen's height** |
| 6 | Chats are kept in memory forever; only the open meeting is kept | **One rule for chats and meetings:** the open one plus the last **10** opened (`ShellViewModel.detailLimit`); the oldest is released |
| 7 | — | On macOS memory pressure: release every detail except the open and live ones; trim the lists to their first page |
| 8 | Paging placeholders: rows, column rows, tiles; none for chat or transcript | Plus one **turn** shape (a short name bar over two text lines), shared by chat and transcript |

## 2. Paging

One rule: a page fills several screens, and the next page is asked for one screen before the edge, so the edge is
never reached while waiting.

| Content | Opens at | Page | Pages toward | Placeholder while a page loads | Cursor |
|---|---|---|---|---|---|
| Lists (sidebar, ⌘K, To-dos, Dictations, Knowledge, Gallery) | Top | 30 (`Paging.pageSize`) | Down | As today, at the bottom | As today |
| Chat | Latest message (bottom) | 30 messages | **Up** (older) | `PlaceholderRows(.turn)`, 2 turns, at the **top** | The oldest loaded message's `seq` |
| Meeting transcript | Top (summary, chapters, then transcript) | 100 turns | Down | `PlaceholderRows(.turn)`, 3 turns, at the **bottom** | The index of the next turn |

- **Placeholders follow docs/UI.md §6:** `LoadingGate`, nothing for 300 ms. These are local reads, so the placeholder
  usually never shows; that's intended.
- **Keep the place when prepending older messages:** the first visible message stays where it is on screen (anchor it
  through the scroll view's `scrollPosition(id:)` and `scrollTargetLayout`). Nothing jumps.
- **A chat that is replying:** a new question, its streaming reply and live updates keep working as today; paging only
  adds older messages above.
- **Sending a message** keeps today's behaviour (the question rises to the top of the view). Opening at the latest
  message must not break it.

### Backend calls (the minimum these two screens need)

| Call | Returns | Replaces on the screen |
|---|---|---|
| `get_chat_messages(id, before_seq: Option<i64>, limit)` | Up to `limit` messages older than `before_seq` (the latest when `None`), oldest first, and whether older ones exist | The messages part of `getChat` when a chat opens. `getChat` stays for the header (title, model, approvals), without loading what isn't shown |
| `get_meeting_turns(id, from: Int, limit)` | Turns `from..<from+limit` (as `MeetingDetail.turns` builds them) and the total count | `MeetingDetail.turns` on the page: the detail still carries the summary, notes and the turns' total, plus the first page of turns |

Each goes through every layer: Rust core query (`LIMIT` with an indexed column; no full read) → `crates/api` →
`crates/ffi` → `BackendClient` → `LocalClient` → `MockClient`. `find_in_meeting` keeps returning matches by absolute
turn index. Tests: one per call (order, limit, the end), in the existing test style, no others.

## 3. Retention

- **One owner:** the `ShellViewModel` store of detail models (chat view models in `chats`, `meetingChats`,
  `documentChats`; meeting view models in `meeting`). It becomes one ordered store with `detailLimit = 10`: opening a
  detail moves it to the front; opening the 11th releases the oldest.
- **Never released:** the open detail, a chat streaming a reply, a meeting recording, and a meeting whose notes aren't
  saved yet (`MeetingViewModel` saves first: `saveNotes`).
- **Memory pressure:** the Mac app (`AppSession`) listens for the system's memory-pressure warning
  (`DispatchSource.makeMemoryPressureSource`, `.warning` and `.critical`) and calls one `ShellViewModel` method that
  releases every detail except the never-released ones and trims each list's `PagedList` to its first page.
- **A released detail reopened** loads its latest page again from the database.

## 4. Placeholder shape

`PlaceholderRows` takes its shape as one value: `.row` (sidebar, ⌘K), `.columns(ListColumns)` (list screens) and the
new `.turn` (chat and transcript). It stays one inert element, shimmering inline. There are no other shapes.

## 5. Motion

Add this table to `docs/UI.md` §7, and check every changed screen against it:

| Kind of change | Motion |
|---|---|
| Opening a screen from the sidebar | None: it appears at once |
| First load, placeholders → content | Crossfade, `Motion.standard` |
| List ↔ empty or no-match note | Crossfade, `Motion.standard` |
| A screen's state swap (recorder → player, a meeting's phase) | Crossfade, `Motion.standard` |
| A sent message moving into place | `Motion.messageSend` |
| Reply text streaming | Words fading in at the end |
| A page arriving (older messages, more turns or rows) | None: rows insert in place; the view doesn't move |
| Hover and selection | `Motion.quick` |
| A corner panel opening or closing | Scale and fade from its corner, `Motion.standard` |
| Popovers, menus, sheets, alerts | macOS's own |
| Refresh, or values changing in place | None |
| Reduce Motion | Crossfades instant; nothing moves |

## 6. Done when

- Each row of §1 holds, checked by reading the code end to end:
  - A long chat opens at its latest message and pages up without jumping.
  - A long meeting draws lazily, pages down, and ⌘F reaches any turn.
  - The 11th detail releases the oldest, and memory pressure releases all but the open and live ones.
- One owner each: paging (`PagedList` / `loadsMore`), retention (the shell's store), placeholder shapes
  (`PlaceholderRows`), loading (`LoadingGate`), and motion only from `Motion` through `.motion(_:value:)`.
- The rules are met:
  - No inline literals (page sizes and limits are named constants).
  - One-line comments.
  - No duplicated code.
  - The kit only.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test` (the affected crates),
  swift-format lint and SwiftLint all pass. **No app build** (the owner runs it).
- Docs: `docs/UI.md` §7 has the table; `docs/design-system.md` names the `.turn` shape; this spec's status says what
  was built.
