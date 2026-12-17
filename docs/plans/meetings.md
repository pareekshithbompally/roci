# Plan: the meeting page and the recording flow, native, fed end to end

Status: v4 2026-12-09, spec codified in `docs/design-system.md` §5 and §7 (Meeting page), waiting for approval.
Mock: `docs/plans/meetings-mock.html` (v4). Every element of the page is specified there; build exactly that.

## What exists
- Rust: recording (start, pause, resume, stop, save for later, live draft, levels), the pipeline (transcribe, then
  summarize, with retries and recovery), the LLM extraction (`analyze_meeting`: title, overview, key points,
  decisions, action items with owner and due, next steps, notes filled in, categories, knowledge), and action
  items saved as to-dos (`source = ai`) in the same transaction, announced with `TodosChanged`.
- Swift client: every call and event above, and permission prompts (`ShellViewModel.startRecording` →
  `voice.askForPermission`). No meeting page and no recording UI (`.meeting` is a placeholder in `ShellView`).
- UI kit and To-dos: `Page`, `DestinationPage`, `floatingPanel`, `LevelMeter`, `ShimmerText`, `CappedScroll`,
  `TodoRow`, `TodosViewModel`, `TodoForm`.

## What is not clean yet (fixed in Rust)
1. Summary `data` and transcript `segments` cross the FFI as JSON strings; Swift parses them by hand.
2. Status is a string; Swift guesses the phase (`Shell/MeetingPhase.swift`, used by the sidebar row).
3. A failure that needs AI set up is only a sentence (`describe_failure`), so Swift can't offer "Set up AI".
4. Transcript turns (lines under 3 s apart merged, pauses of 30 s or more) and live lines have no shared rule;
   `LiveTextUpdated` sends pre-formatted text.
5. `MeetingDetail.todos` holds raw rows, not the to-dos the list shows.
6. Dead events `LevelMeasured` and `InputDeviceChanged`; leftover calls `save_reminder` and `set_reminder_status`.

## Decisions (approved)
- **A meeting is a top-level page**, opened from the sidebar like a chat; no Back. It is the same page before,
  during and after recording.
- **Toolbar**: the title, with the subtitle "Wed 9 Dec · 32 min"; a segmented control (Summary, Transcript, Notes,
  To-dos with its count); a ⋯ menu (Rename…, Re-transcribe, Delete).
- **Bottom bar, one slot**: while recording it is the recording bar (red dot, clock, level meter, Pause or Resume,
  Stop, with Save for Later in Stop's menu). After that it is the player (play or pause, scrub, "4:31 / 12:04"),
  on every tab. With the audio removed it is a quiet note. The ＋ button floats just above it.
- **Phase notice**: one native callout at the top, from Rust's phase, with one action. The phases are Not
  transcribed (Transcribe), Transcribing 2/5 (Cancel), Not summarized (Summarize), Summarizing (Cancel),
  Couldn't transcribe or summarize (Retry, or Set up AI when Rust says so), and Couldn't record (no action). It
  also says why the live transcript stopped.
- **Summary tab**: only what the AI wrote. The Overview, then Key points, Decisions and Next steps as plain lists,
  then "Your notes, filled in" (each line of your notes with the summary's filled-in text).
- **To-dos tab** (count in the tab): the meeting's to-dos, the AI's action items and yours, as the To-dos screen's
  `TodoRow`s (tick, remind, edit, the same everywhere and in Reminders). Columns: Due and Owner (the AI's
  owner), in the page column; the reminder is in the row's ⓘ.
- **Transcript tab**: Rust's speaker turns with times and pause marks. Clicking a time plays from there, and the
  playing turn is marked. While recording it is the live transcript, with draft words faint.
- **Notes tab**: one free-form rich page, like Apple Notes, on the system text view: Markdown-style lists and headings
  as you type, text colour and highlight, the toolbar's **Aa** menu, the Format menu, ⌘B ⌘I ⌘U (§5 `NotesEditor`).
- **＋ button**: a menu with Ask and New To-do. New To-do opens the to-do corner panel filed under this meeting;
  Ask opens the meeting's chat in the corner panel.
- **Starting a recording**: the existing ⌘K command and ⌥⇧R, a record button in the sidebar header beside New
  Chat, and calendar Record. The meeting page opens at once.
- **Player**: back 15 s, play or pause, forward 15 s, scrubber between elapsed and remaining, speed menu.
- **Summary** shows the meeting's first 3 to-dos and "All n to-dos"; sections have a symbol heading and a quiet card.
- **Everything centred in the page column** (768) on every tab and in both bars.
- **＋ menu (Ask, New To-do) is built with the page (Phase 2), not later.**
- **Deferred**: Details sheet, Export and Copy, the calendar row, menu-bar recording.

## Components (shared UI kit; the same on Mac and iPhone)
| Piece | Built from | Use |
|---|---|---|
| Reused: `Page`, segmented `Picker`, `TodoRow`, `ColumnRow`, `CheckCircle`, `ListColumns`, `FloatingAction` / `floatingPanel`, `LevelMeter`, `ShimmerText`, `StatusBadge`, `CappedScroll`, `HighlightedText` | kit | title, tabs, to-dos, ＋, levels, working states, live transcript |
| New `NotesEditor` | `NSTextView` (lists, colours, highlight, RTF) + Markdown-style line starts + the Aa menu | Notes tab |
| New `AudioPlayerBar` | `AVPlayer` + native `Button`, `Slider`, `Text` | bottom slot after recording |
| New `RecorderBar` | `LevelMeter`, clock, native Pause / Stop (Save for Later in Stop's menu) | bottom slot while recording |
| New `Notice` | a callout with tone, message and one action | phase notice |

## Rust (typed API)
- `MeetingPhase` enum, stored by Rust and on both the meeting and the sidebar item: `Recording`, `Captured`,
  `Transcribing`, `Transcribed`, `Summarizing`, `Ready`, `Failed { step, error, needs_setup }`. Paused comes from
  the recorder, and n/total from `TranscriptionProgressed`.
- `Summary` typed: `overview`, `key_points`, `decisions`, `next_steps`, plus each note's filled-in text on its
  note.
- `list_transcript_turns(meeting_id)` → `Turn { speaker, start_ms, text, pause_before_ms }`. The live draft gives
  the same `Turn`s through the same rule.
- `MeetingDetail` loses `todos`; the page uses `list_meeting_todos` (the `TodoItem`s with sections and reminders).
- Notes become one document per meeting: `get_meeting_notes` / `save_meeting_notes(text, formatting)`; a migration
  joins a meeting's old note rows into one; the summary reads the document's lines and fills in each.
- Remove the dead events and the leftover reminder calls.

## Phases (each builds, runs and is tested on its own)
1. **Typed meeting API, Rust and Swift together**:
   - Phase, typed summary and turns, `needs_setup`, and `todos` dropped from the detail.
   - Bindings, client models, the mock, and the sidebar row on Rust's phase (`Shell/MeetingPhase.swift` deleted).
   - The clean-up.
2. **Meeting page**, tested on imported meetings:
   - Toolbar, tabs and ⋯ menu.
   - Phase notice with Transcribe, Summarize, Retry and Cancel (handling `refused`).
   - Summary with live to-dos, Transcript and Notes.
   - Player bar.
   - Launch recovery (`recoverMeetings` in `ShellViewModel.start`).
   - Reload on `MeetingUpdated` and `TodosChanged`.
3. **Recording, and Ask** (built 2026-12-10: RecorderBar, live turns by Rust's rule, toolbar Record, Ask in ＋):
   - Start points.
   - Recording bar (levels drawn from the level events in the bar only).
   - Live turns.
   - Handover to the pipeline.
   - The ＋ menu: New To-do under this meeting, and Ask in the corner panel (`ChatViewModel(meetingId:)`).

## Done when
- Record → stop → transcribe → summarize runs on one page; the action items show as to-dos at once on this page,
  on To-dos and in Reminders, without a reload.
- No JSON parsing and no status strings in Swift.
- Rust tests for phase, turns, typed summary and `needs_setup`; VM tests per `docs/testing.md`; one build per
  phase; commit by path.

## Stop rules
- At most 2 fix attempts per item, then mark it blocked. No unlisted refactors. No git beyond status, diff and
  commit by path.
