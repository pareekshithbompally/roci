# Spec: meeting UX, permissions and the app's standards (folded into v2.0.2)

Status: coded, 2026-12-11, not yet built; audited (one background pass). Owner's ten items, the standards first.

## Standards first (one owner each; every screen takes them, nothing per screen)

| # | Standard | Rule | Owner |
|---|---|---|---|
| S1 | **Action prominence** | One prominent action per surface (`borderedProminent`, the role's tint); others bordered; destructive red. Actions are regular size: `small` is for dense lists only, never for a page's or a bar's main action. A button on a tinted callout is prominent, so its ground never vanishes. | `Theme/Control.swift`: `ActionRole` (`.primary`, `.secondary`, `.destructive`) + `.action(_:)` modifier; `Notice`, `RecorderBar`, `FormSheet`, `EmptyState` use it |
| S2 | **Motion** | One animation per change, scoped to the view that changes, through the kit's `.motion(_:value:)` (instant under Reduce Motion). Content swaps (loading → content, recorder → player, a phase's body) crossfade on `Motion.standard`, never a spring or slide; a send moving into place uses `Motion.messageSend`; small state (hover, toggles) `Motion.quick`. No page-wide animation keyed on a state. | `Theme/Motion.swift` |
| S3 | **Loading** | docs/UI.md §6: nothing for 300 ms, then the screen's own layout as placeholders with an inline shimmer (at least 400 ms), first load only, never chat; one crossfade, owned by `LoadingGate`. | `Loading.swift` (`LoadingGate`, `loading`), the kit's page containers |
| S4 | **Permissions** | Not yet asked → **Allow**, which shows macOS's own prompt (macOS lists an app in Privacy only after it asks). Denied → **Open System Settings** at the pane. Re-read on return to the app. Never Settings for an undecided permission. | `SystemServices` + `PermissionAction` (rows), one `PermissionGate` view for blocked screens |

## The ten items

| # | Item | Spec | Owner |
|---|---|---|---|
| 1 | System audio | Undecided → recording starts and creates its Core Audio process tap: macOS prompts and lists the app (Apple's documented path; no request API). Denied → S4's Settings alert. | `core::recording::permissions` |
| 2 | Motion after Stop | The recorder → player bar swap, the tab content change and the "Transcribing" notice move in on S2's curve. | `MeetingView` |
| 3 | Transcript | Hex's way: a small header line "Speaker · 0:04" (time plays from there, `link` style), the words below in prose, `turnGap` between turns. No card, no dividers. | `TranscriptTab` |
| 4 | Summary | Overview paragraph, then each list as a `SectionHeading` and plain bullets (Markdown). The to-do preview keeps its rows, no card. | `SummaryTab` |
| 5 | Recorder bar | Pause/Resume as `.action(.secondary)` (⏸/▶︎) and Stop as `.action(.destructive)` (■), regular size (S1); Save for Later in Stop's context menu and a ⋯ beside it; dot, clock and levels at body size. | `RecorderBar` (kit) |
| 6 | Tabs | Recording: **Transcript** (live), **Notes**. Done: **Meeting** (item 10), **Notes**, **To-dos (n)**. | `MeetingViewModel.Tab` |
| 7 | Player after processing | The player gets no file while the meeting records; after Stop the file is new to it and loads whole. | `MeetingViewModel.reload` |
| 8 | Loading flash | S3 everywhere. | kit |
| 9 | Permissions | S4 at every entry: Upcoming (`Blocked.needsAccess` with Allow), recording, dictation, onboarding, Integrations; re-read on `noteAppActive`. | Features + `SystemServices` |
| 10 | One Meeting tab + chapters + find | One scroll in the page column: **Summary** (overview, lists) → **Chapters** (start, title, one line; a click plays from there) → **Transcript** (item 3). ⌘F finds in it: matches highlighted with the kit's `HighlightedText`, "n of m", ⏎ / ⌘G / ⇧⌘G step, the step scrolls to the match. | below |

### Item 10 in detail

- **Chapters come from the summary call already made**: the analysis schema gains `chapters: [{ title, summary, start }]`
  (`start` as the transcript's own `[mm:ss]`); Rust parses `start` to milliseconds and keeps them with the summary
  (`SummarySections`). A Hex import carries Hex's own chapters (its manifest has them). No second model pass.
- **Find runs on Rust's word rules** (`search::read_query_terms` and `find_term_ranges`, as ⌘K's highlights): a new
  `find_in_meeting(id, query) → [MeetingMatch { part: overview|section|chapter|turn, index, ranges }]`; Swift draws
  them with `HighlightedText` and steps through them. Same matcher, same highlight, no Swift copy of the rules.
- Copy: the ⋯ menu's Copy Summary / Copy Transcript stay (Rust's `export_meeting`); Export includes chapters.
- As built: find marks the chapters and transcript; the summary's bullets are Markdown (`MarkdownView`), so they are
  not marked. While recording the first tab is titled Transcript (the live turns); after, Meeting.
- As built after audit: find waits out `Motion.searchDebounce`, finds again when the meeting reloads, and is off
  while recording (the live draft isn't stored). Stepping is ⏎ / ⌘G forward and ⇧⌘G back (the Mac's Find Next and
  Find Previous, in the ⋯ menu): a search field's Return can't tell Shift. A chapter's `[mm:ss]` start reads with or
  without its brackets. The transcript is a plain stack so ⌘F can scroll to any turn.
- Item 1 exception: with Screen Recording already allowed and System Audio undecided, capture uses ScreenCaptureKit
  and macOS never asks for System Audio; recording works, the app just isn't listed there.

## Done when

Every item checked in the app in light and dark; `docs/design-system.md` §5–§7 rewritten to S1–S4 and the new meeting
page; the parity rows they close ticked; fmt, clippy, tests, Swift build and design lint green in one build.
