# Menu bar, progress and activity

Status: approved 2026-12-14 (D1–D4 as recommended). Mock: `docs/plans/menu-bar-activity-mock.html`.
Parity rows covered: P004, P014, P444, P445, P583, P032–P035, P038, P428, P601, P603, P604.

## 1. What the user gets

| Where | Today | After |
|---|---|---|
| Sidebar foot | Settings only | Settings, plus an **activity button** at the trailing end while anything is live |
| Activity button | — | Spinner while work runs; ✓ when all is done; ! when one failed; a waveform when only audio plays |
| Click it | — | A **glass popover** with the old tray's rows: one row per live task, and Clear Finished |
| Menu bar item | Record, Pause, Open, Settings, Updates, Quit | The old tray menu in full (section 4), plus **Start Dictation** |
| Window closed | Backend runs only if the window opened once | Backend, hot keys, dictation and the menu bar run from launch, window or not |

## 2. Owners

| Rule | Owner | Why |
|---|---|---|
| Which tasks are live, their order, state, step, percent, failure | Rust `crates/api/src/activity.rs` | It already sees every event; one list for the app, the menu bar and iPhone later |
| Menu bar sections and rows, elapsed text, title truncation | Rust `crates/api/src/menu_bar.rs`, ported from the old `src-tauri/src/menubar/menu.rs` | Same code as the old tray |
| Words | Swift `String(localized:)` | Matches every other screen today; Rust sends typed rows, not strings (decision D1) |
| Row, list, popover, button | UI kit `app/Sources/UI/Components/Activity*.swift` | One row type for every task |
| Menu rendering | `macos/App/MenuBarMenu.swift`, `MenuBarExtra` `.menu` style | Apple's native menu: `Button`, `Menu` submenus, `Toggle` checkmarks, `Divider`, `keyboardShortcut` |

## 3. Activity

### 3.1 Rust model (ported from `activityModel.ts`)

```rust
pub struct ActivityItem {
    pub id: String,                 // "download:<model>", "meeting:<id>", "import:<file>", "index"
    pub kind: ActivityKind,         // Recording, Processing, Import, Download, Indexing (the old TYPE_ORDER)
    pub status: ActivityStatus,     // Active, Waiting, Failed, Complete, Cancelled (the old STATUS_ORDER)
    pub title: String,              // data only: a meeting title, a model name, a file name
    pub step: Option<Step>,         // 2/4
    pub percent: Option<u8>,
    pub failure: Option<String>,    // the user-facing reason (ClientError's words)
    pub actions: Vec<ActivityAction>, // Pause, Resume, Stop, Cancel, Retry, Open
}
pub struct ActivitySummary { pub count: u32, pub running: bool, pub failed: bool, pub only: Option<ActivityItem> }
```

- Sources, all existing events:
  - `RecordingStarted/Stopped/PauseChanged` → Recording.
  - `TranscriptionProgressed` → Processing, step `current/total`.
  - `SourceProgressed`/`SourceIndexed` (file owner) → Import.
  - `ModelDownloadProgressed/Finished` → Download.
  - `IndexProgressed`/`IndexRebuilt` → Indexing.
- Summarizing: on `MeetingUpdated` the aggregator reads the meeting's `MeetingPhase` (`Transcribing`, `Summarizing`, …); no new event.
- API: `list_activity() -> Vec<ActivityItem>` (sorted), `activity_summary()`, `clear_finished_activity()`. Actions run through the calls that exist (`cancel_model_download`, `start_model_download`, pause/resume/stop recording); Open is navigation in Swift.
- Event: `ActivityChanged`, coalesced to at most 4 a second (downloads send many progress events).
- Bounds: settled rows are kept until Clear Finished or 50 rows, oldest dropped first. No timers, no threads.

### 3.2 Swift

- `Features/Activity/ActivityModel.swift`, `@Observable`, owned by `ShellViewModel`:
  - reads `list_activity` on `ActivityChanged` and holds the list.
- No playback row: meeting audio pauses when its page is left (`MeetingView.onDisappear`), so nothing plays away from its player. Changing that is a separate decision.
- UI kit:
  - `ActivityRow`: the old row. State mark, title, detail line ("2/4 · reason · 40%"), a thin progress bar while active, icon actions on the right with Stop last.
  - `ActivityList`: rows that hug their height and grow up to the old six-row cap, then scroll (the `CappedScroll` component).
  - `ActivityPopover`: the old tray's header ("3 tasks", and Clear Finished while anything is settled) and the list, on `GlassCard`.
  - `ActivityButton`: the old mark, as an `IconButton` in the sidebar footer row beside Settings. It shows only while the list isn't empty and opens `.popover(arrowEdge: .top)`. Its accessibility label is the summary ("Downloading Whisper · 40%", "3 tasks").
- The popover's content is built only while it's open. With nothing live, the button isn't in the tree.

## 4. Menu bar

### 4.1 Rows (old order kept; ★ new)

| Section | Rows |
|---|---|
| Recording | Record Meeting, or Pause/Resume and Stop Recording · 12:04 (paused) |
| ★ Dictation | Start Dictation, or Stop Dictation, with the dictation hot key shown |
| Next meeting | "Standup in 5 min" › Join & Record, Record (only within the reminder window) |
| Activity | One row per live task: "Whisper Large · 40%" (from `ActivitySummary`, read-only) |
| AI | MCP Server (status dot) › Manage Agents…; agents listed with their icons |
| Speech Model | Submenu: downloaded speech models with a checkmark on the selected one, or "No downloaded models"; Manage Models… |
| Navigate | New Chat ⌘N, Search ⌘K, Recent Meetings › last 5 |
| App | Open Roci, Settings… ⌘,, Check for Updates… (or "Update to 2.2"), Quit Roci ⌘Q |

### 4.2 Contract

- Rust `menu_bar.rs` keeps the old `MenuSnapshot` shape. It builds `MenuModel { sections: [MenuSection] }`. A `MenuRow` is typed: `kind` (an enum the Swift side turns into words), `value` (title or elapsed data), `shortcut`, `dot`, `checked`, `children`, `action`.
- The old helpers come across: `truncated(40)`, the next meeting's minutes, and the section-omission rules. The recording clock is not ported: Swift already draws it from the shell's `Clock` with `ClockText` (the dock's clock), so it stays there.
- The update row stays Swift's `CheckForUpdatesButton` (Sparkle lives in Swift); Rust only places it.
- Its tests come across too.
- `menu_model()` is read when the menu opens. Swift's `MenuBarExtra` content reads it in `.onAppear`, and again only while the menu is open on the events that change it (`ActivityChanged`, recording, `SettingChanged`, `McpHostChanged`). No new menu event.
- The status item's icon is Roci's mark, as the old app had it: `AppMark` drawn as a template image (kit `Glyph.mark.menuImage`, 18 pt tall) so macOS tints it. While recording it gains the old red dot. It's the only live part while the menu is closed.
- Actions route through what exists:
  - `AppShortcut.Command`: `toggleRecording`, `dictateAnywhere`, `newChat`, `search`, `openSettings`;
  - `UrlAction`: open meeting, join;
  - the default-models change `SetTranscriptionModel` for the speech model.
- Every action that needs the window calls `session.showWindow()`, which opens it again if it's closed.

## 5. Lifecycle and memory

- `AppSession.start()` moves from RootView's `.task` to `AppDelegate.applicationDidFinishLaunching`. It runs once and brings up the backend, hot keys, the dictation panel and the menu bar.
- RootView only shows `session.state`.
- The window closing calls `shell.releaseMemory()` plus `releaseDetails(beyond: .zero)`. The app keeps running; reopening reads pages again.
- Kept while no window is open: the backend, voice and dictation, hot keys, the activity list (≤ 50 small structs) and the menu model (built on open, then dropped).
- Nothing new polls. The clock ticks only while recording and only in the open menu (`TimelineView`, as the dock does); P3 checks in the harness that a menu redraws it.
- Out of scope: P584 ("model is ready" notice) and P585 (downloads resume at launch).

## 6. Decisions to approve

| # | Decision | Recommendation |
|---|---|---|
| D1 | Menu words in Rust (old way) or Swift | Swift: every other screen does it this way, and localization works |
| D2 | Recording row in the activity popover | Yes, as the old Mac tray had it, with Pause and Stop |
| D3 | Activity button place | Trailing end of the Settings footer row (the old iPhone place) |
| D4 | Dock icon when the window closes | Unchanged (stays); not part of this batch |

## 7. Phases

| Phase | Work | Proof |
|---|---|---|
| P1 Rust | `activity.rs`, `menu_bar.rs` (ported), FFI types and events, unit tests (old ordering, detail and summary cases, old menu tests) | `cargo fmt`, `clippy -D warnings`, `cargo test -p roci-core -p roci-api` |
| P2 Activity UI | Kit `ActivityRow`/`List`/`Popover`/`Button`, `ActivityModel`, sidebar footer | Harness images: zero rows (no button), 1 row, 7 rows (capped and scrolling), failed; no SwiftUI faults in the log |
| P3 Menu bar | `MenuBarMenu` from `menu_model()`, Start Dictation, Speech Model submenu, routing | AX dump of the menu tree; each action driven once in the harness |
| P4 Lifecycle | Start at launch, release on close | With the window closed: dictation hot key and Record work. `footprint` before and after closing the window (expect lower), and idle CPU at 0% with the menu closed |

Each phase runs the impl-phase checklist first. No build runs without your go.

## 8. As built (2026-12-14)

- 2026-12-17: the button shows the leading task's mark on tinted Liquid Glass, pulsing, in place of the spinner; row and
  button share `ActivityMark`; a row's mark, words and buttons centre on one line (design-system §5).

- P1: `get_activity()` returns rows and summary from one moment (replaced two calls). `get_menu_model`, `record_next_meeting`, `clear_finished_activity`. Core 7 + api 4 tests.
- P2: kit `ActivityRow`, `ActivityPopover`, `ActivityButton` (through `anchoredPopover`), shared `RecordingClockText`; `ActivityModel`, `ActivityTray`; popover heading is the count ("1 task"), the button's label the summary. Harness: none, one, seven (capped, scrolling), failed.
- P3: Swift `MenuBarModel`/`MenuBarEntry` (named apart from the existing `MenuBarItem` setting key); words, keys and dots in `MenuBarEntry+Presentation`; `MenuBarMenuModel` reads Rust only when the menu opens (`NSMenu.didBeginTracking`, top-level menus other than the main menu) and on changes while open; Stop's clock ticks only while open. Icon: kit `StatusItemIcon`, the old app's template mark and red dot.
- P4: `AppDelegate.applicationDidFinishLaunching` starts the session; `AppSession.become` starts the shell's event loop, the menu watch and the window-close watch (`releaseMemory`). RootView no longer starts anything.
