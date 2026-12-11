# Loading skeleton and state transitions: spec and plan

Status: **superseded on 2026-12-11 by `docs/UI.md` §6–7.** The generic full-page `Skeleton` was reverted: it flashed on fast local loads and didn't match each screen's layout. The meeting lifecycle (§4) and the one-animation-per-change rule still hold; the placeholders are now the screen's own layout, gated by `LoadingGate`.

## 1. The rule

A screen whose data hasn't arrived shows a **skeleton**: grey bars in the page's place, **each bar shimmering** (the
kit's `shimmering()`, masked to the bars, all bars on one beat), filling the visible height. One component, two
layouts, nothing per screen.

## 2. The component

`Skeleton` (`app/Sources/UI/Components/Skeleton.swift`) replaces `PlaceholderRows`, `PlaceholderTiles`,
`PlaceholderText` and `SettingsPlaceholderRows` (deleted).

| Layout | Draws | Used for |
|---|---|---|
| `.lines` (default) | Rows of bars at `Layout.skeletonPitch` pitch, widths varied from one fixed pattern, as many as fill the visible height | Lists, meeting, chat history, settings |
| `.tiles` | Square tiles filling the grid | Gallery |

There's no layout per screen; the bars sit in the screen's own column (page column, list width or settings column),
so they line up with what replaces them.

## 3. Lifecycle of a loading surface

Every container that loads goes through the same states, owned by the kit container and never by a screen:

| State | Shows | Enter from | Transition in |
|---|---|---|---|
| `loading` (first load) | `Skeleton` | Screen opens | None: the skeleton is the first frame |
| `content` | The real content | `loading` | Crossfade, `Motion.standard` (0.28 s smooth), once |
| `empty` | The screen's `EmptyState` / `ListNote` | `loading` | Same crossfade |
| `failed` | `FailureNote` + what was loaded | `loading` or `content` | Same crossfade |
| `refreshing` | `content` stays; values change in place | `content` | None (no skeleton, no animation) |
| `loadingMore` | `content` + 3 skeleton lines below it | `content` | None: they appear below the last row (out of view as paging starts); nothing above moves |

The rules:
- **One animation per change.** The container wraps its state views in one `ZStack` with `.transition(.opacity)` and
  `.animation(Motion.standard, value: state)` **scoped to that ZStack**. No screen adds `withAnimation`, `.motion` or
  `.transition` on the same state.
- **No springs or slides for content swaps.** A crossfade only, as Apple's apps swap content; springs stay for direct
  manipulation.
- **Reduce Motion:** the swap is instant and the shimmer holds still (bars shown, no light).
- **No stuck skeletons:** the state comes from data or Rust (a list phase, a meeting phase), never from a client timer.

## 4. The meeting page

Its states are Rust's phase:

| Phase | Top | Body | Bottom bar | Transition into it |
|---|---|---|---|---|
| Page opening | — | `Skeleton` | — | First frame |
| `recording` | — | Live transcript | Recorder | Crossfade |
| `captured` | "Not transcribed yet", Transcribe | What exists, or the empty note: no skeleton (this is also its resting state when transcription waits to be asked) | Player | Crossfade |
| `transcribing` (Stop, transcribing after) | "Transcribing… n of m" (spinner, Cancel) | `Skeleton` | Player | Body crossfades; bar crossfades; nothing slides |
| `summarizing` | "Writing the summary…" (spinner, Cancel) | The summary heading over `Layout.skeletonSectionLines` skeleton lines, then the real transcript | Player | The body crossfades once, from the skeleton to the transcript |
| `ready` | — | Summary, chapters, transcript | Player | Crossfade, once |
| `failed` | The reason, Retry or Set Up AI | What exists, no skeleton | Player | Crossfade |
| Cancelled | "Stopped", Run again | What exists, no skeleton | Player | Crossfade |

The page's two page-wide `.motion` modifiers (`MeetingView.swift:53-54`) are removed. They were animating the
recorder bar and springing the whole page on Stop.

## 5. Code radius

| # | Screen | File | Change |
|---|---|---|---|
| 1 | Kit: skeleton | `UI/Components/Skeleton.swift` (new) | The one component, two layouts |
| 2 | Kit: delete | `PlaceholderRows`, `PlaceholderTiles`, `PlaceholderText`, `SettingsPlaceholderRows` (in `Loading.swift`) | Removed; every caller moved to `Skeleton` |
| 3 | Kit: containers | `PhasedList`, `ColumnList`, `GridPage`, `DestinationPage`, `SettingsPage`, `Loading.swift` (`.loading`) | The state machine and the one scoped crossfade of §3 |
| 4 | Dictations, To-dos, Search, Knowledge, Recents | Through `PhasedList`/`ColumnList` | No screen code; they inherit it |
| 5 | Gallery | Through `GridPage` | No screen code |
| 6 | Settings (all pages, Providers, Default Models › a provider) | Through `SettingsPage`; `ProvidersSettingsView`, `DefaultModelsSettingsView` swap their placeholder rows for `Skeleton` | Two call sites |
| 7 | Chat (history loading) | `ChatView` (`.loading`) | Inherits `.loading` |
| 8 | Meeting | `MeetingView` | Remove the two `.motion`s; the body by phase per §4; the bar crossfades alone |
| 9 | Docs | `design-system.md` §6 (Loading) and §7 (Meeting page); `meeting-ux.md` S2, S3 | Replaced by this spec |

## 6. Done when

- The four old placeholder components are gone; `Skeleton` is the only placeholder.
- Each container owns its one crossfade, and a search finds no second animation on the same state.
- The meeting follows §4.
- Every screen in §5 is checked in light and dark: the skeleton's first frame, its swap to content, empty, failed,
  refresh and load-more.
- Lint is clean. The build runs only on the owner's go.
