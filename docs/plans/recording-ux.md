# Recording: clear states, focused page, reliable feedback (increment 2)

Status: **mock approved by the owner on 2026-12-11; the owner's go given; implemented 2026-12-11 (no app build yet)**
(mock: `recording-ux-mock.html`). It runs after `detail-paging.md` lands (it touches the same
`MeetingView` and `TranscriptTab`). Rules: `docs/UI.md` (§5 state colours, §6 states, §7 motion) and
`docs/conventions.md`.

**Scope:** the recording flow only, from Record to Stop. That covers the meeting page while it records, its sidebar mark,
the one recording check, and the live path's backend fixes (§5). Nothing else changes.

## 1. Principle

While recording, the page is about one thing: the words being captured, and the chat if you're chatting.
- Minimal, calm and distraction-free.
- It is always clear that recording is happening and whether the words are being written live.
- When something goes wrong (a source drops, or nothing is heard for the chosen time), the app says so, quietly and
  once.

## 2. What the page shows while recording

| Situation | Body | Bottom | Motion into it |
|---|---|---|---|
| Live, before the first words | "Listening…": the waveform symbol with SF Symbols' own effect (`symbolEffect(.variableColor.iterative)`; held still under Reduce Motion), and one quiet line | Pill | First frame |
| Live, words arriving | The transcript, following the newest line unless you've scrolled up (then the ↓ button: the chat's at-end pattern, one shared owner) | Pill + live mic mark | The first words crossfade in once (a `listening` stage in the body's one crossfade) |
| Live, words settling | Settling words fade in through the kit's `RevealFade` (as a chat reply's do), never jumping from faint to full | Pill + live mic mark | The reveal only |
| **Not live** (Transcribe After or Manual) | A quiet centred state: the recording symbol, "Recording", "The transcript is written when you stop" (Manual: "…when you choose Transcribe") | Pill | First frame |
| Live transcript stopped (a model error) | The transcript so far, under a quiet notice: "Live transcript unavailable — audio is still recording safely" | Pill | The notice crossfades in once |
| A source drops (system audio or mic) | A quiet notice: "System audio stopped — recording the microphone; trying again", gone once it's back | Pill | Crossfade in and out |
| Paused | What was there, unchanged | Pill: the dot becomes the pause mark, the clock holds, Pause becomes Resume | None |

### The bottom: one Liquid Glass capsule

- **While recording:** a small floating pill, centred above the bottom edge, never edge to edge. It holds the red dot,
  the clock, Pause, Stop and ⋯. There is **no level meter**: before the first words, the centre's waveform is the only
  thing that moves.
- **Once words land:** the pill adds a tiny live mic mark (three small red bars that move with the voice), so you can
  see it's still listening. It's absent when not live, and absent while silent.
- **After Stop:** the same glass shape **morphs** wider into the player (SwiftUI's Liquid Glass: `glassEffect` in a
  `GlassEffectContainer`, both sharing one `glassEffectID`, on `Motion.standard`). It's centred and capped at the page
  column, never edge to edge. This replaces the bar crossfade.
- **One kit owner:** `RecorderBar` and `AudioPlayerBar` (used only here) become the two states of one kit capsule,
  `MeetingDock`, and both are deleted. The morph is one container, never two views fading.
- **Notices sit in the page, never on the pill:** the pill only ever carries recording controls and the mic mark.

Nothing else shows: no placeholders, no extra panels. The ＋ (Ask, New To-do) stays, and Ask opens the same
`ChatView`.

## 3. State marks: one look everywhere

Sidebar rows and the meeting page use the same mark per phase, from `MeetingPhase+Presentation`, the one owner.
Colours come from `StatusBadge`'s tones (active = accent, failure = red); recording red is `Palette.recording`.

| Phase | Symbol | Colour | Activity | Words (tooltip and notice) |
|---|---|---|---|---|
| Recording | `record.circle.fill` | `Palette.recording` (red, as the recorder's dot) | SF Symbols `pulse` effect | Recording |
| Transcribing | `text.bubble` | accent | `variableColor` effect | Transcribing |
| Summarizing | `sparkles` | accent | `variableColor` effect | Summarizing |
| Not transcribed (`captured`) | `waveform` | secondary | none | Not transcribed (a normal state: no ⚠) |
| Not summarized (`transcribed`) | `doc.text` | secondary | none | Not summarized |
| Ready | the kind's own symbol | secondary | none | — |
| Failed | `exclamationmark.triangle` | `Palette.failure` | none | Couldn't record / transcribe / summarize |

- Red only for recording and failure.
- Activity only while work runs.
- Under Reduce Motion, symbol effects hold still.
- **Paused is not a phase** (Rust's phase stays `recording`): it shows only on the page's pill (§2), and the sidebar keeps
  Recording.

## 4. The one recording check

There is **one** check, which the user controls; the hourly check is removed.

| Part | Behaviour |
|---|---|
| Setting | Settings › General › Recording: "Ask when nothing is heard for: Off · 1 · 2 · 5 · 10 minutes" (default 5); a Rust setting (`silence_check_minutes`) through the existing General settings path |
| When it asks | Both sources below the speech level, not paused, for the chosen time; once per silent stretch |
| How it asks | A system notification, "Still recording? Nothing heard for N minutes", with Keep and Stop |
| Sound comes back first | The question withdraws itself; recording continues |
| Keep | Recording continues; the next silent stretch can ask again |
| Stop | The same as the pill's Stop (transcribed as Settings › General's Transcribe says) |
| No answer within `ANSWER_WITHIN` (2 min, a named constant) | Stop and **Save for Later**; the meeting page says "Stopped after N minutes with nothing heard", with Transcribe |
| Notifications not allowed | The question shows on the meeting page instead, and nothing is stopped (a question nobody can see never stops a recording) |
| Off | No check at all |

**Owner:** `recording_check.rs`, rewritten as this one check. It reads silence from the level frames Rust already
measures (`recording/level.rs`), with no second meter. The hourly timer and its constants are deleted, and Rust decides
while the app only shows. A dropped source is not a check: it's the page notice in §2, from a new Rust event.

## 5. Backend fixes in the live path

| # | Today | After |
|---|---|---|
| B1 | A local speech model loads on the first live chunk (a few seconds of lag) | For a local model, Record starts loading it in the background, never delaying Record itself, so the first chunk finds it warm; cloud models need nothing |
| B2 | Each chat message during a recording formats the whole live transcript to check whether it's live | A cheap `is_recording(meeting_id)` check; the transcript is formatted only when it's used |
| B3 | Each chunk's audio is copied before transcription | It's moved |
| B4 | — | The source-dropped event and the silence nudge (§4) |

## 6. Code radius

| Layer | Files |
|---|---|
| Rust | `transcription/meeting_live.rs` (B2, B3), `crates/api/src/recording.rs` (B1, source events), `recording/capture.rs` (the event), `recording_check.rs` (rewritten as the one silence check; the hourly check deleted), `chat.rs` (B2), `settings/general.rs` (`silence_check_minutes`), `meetings/records.rs` (`stop_reason`), the events (`RecordingSourceChanged`, `RecordingCheck`; `RecordingStopRequested` deleted) |
| FFI and client | The two new events in `AppEvent`, `stop_reason` in `MeetingDetail`, `silence_check_minutes` in `GeneralSettings`, across ffi, `+Bindings`, `MockClient`; `RecordingStopRequested` deleted at every layer, the shell's handler included |
| Swift | `ChatView` (its at-end code moved to the kit's `FollowsEnd`), Settings › General › Recording (the silence choice, existing `GeneralSettings` path), `MeetingView` (the §2 states, the listening stage, notices, the automatic-stop notice), `TranscriptTab` (following the newest line, settling reveal), `MeetingPhase+Presentation` (§3, the one owner), UI kit `MeetingDock` (the glass pill and player, replacing `RecorderBar` and `AudioPlayerBar` on this page), `HistoryRow` (uses it), `MeetingCopy` (the words) |
| Docs | `docs/design-system.md` (the state-mark table, the recording page, `MeetingDock` replacing the two bars), `docs/UI.md` §7: the row "A screen's state swap (recorder → player…)" becomes "the meeting's dock morphs (Liquid Glass) from pill to player", and add "the live mic mark: moves with the voice; still under Reduce Motion" |

## 7. Per screen, per state: today → after → how

### 7.1 Meeting page, while recording

| State | Today | After | How |
|---|---|---|---|
| Live, before the first words | "Listening for Speech" empty state with a static waveform; a full-width bar with a level meter below | Centre: the waveform animated (`symbolEffect(.variableColor.iterative)`) over "Listening…"; bottom: the glass pill, no meter | `MeetingView`: the `listening` body stage renders `EmptyState` with the animated symbol; the bottom is `MeetingDock(.recording(…, isLive: true, hasWords: false))` |
| Live, words arriving | The empty state swapped for the transcript in one frame; the view doesn't follow | The transcript crossfades in once, then follows the newest line; ↓ appears if you scroll up | The body's one `.motion(value: bodyStage)` gains `listening → live`; following uses the shared at-end owner extracted from `ChatView` (§9), not a copy |
| Live, words settling | Faint grey text jumps to full | Settling words fade in | `TranscriptTab` draws the newest turn through `RevealFade`, the same component chat replies use |
| Not live (After or Manual) | The false "Listening for Speech… appears as it's heard" | Centre: the red recording symbol, "Recording", "The transcript is written when you stop" (Manual: "…when you choose Transcribe"); pill without the mic mark | The body stage `notLive`, chosen from `LiveDraft.live` (Rust's), not a client flag |
| Live transcript stopped | A notice appears in one frame | The same notice, crossfading in once | Notices live in one `MeetingNotices` list in the view model, drawn under one `.motion(value: notices)` |
| A source drops or returns | Nothing (Rust only logs it) | Notice "System audio stopped — recording the microphone; trying again", gone when it returns | New Rust event → `MeetingNotices` (§10) |
| Paused | Bar dot turns grey, the meter empties | Pill: the dot becomes the pause mark, the clock holds, Pause becomes Resume; body unchanged | `MeetingDock(.recording(…, isPaused: true))` |
| Silence check, notifications off | — | Notice "Still recording? Nothing heard for N minutes", with Keep and Stop; it withdraws itself when sound returns | Rust's check event → `MeetingNotices` |
| Stopped by the check | — | After the stop: notice "Stopped after N minutes with nothing heard", with Transcribe | Read from the meeting's saved stop reason (§10), so it survives a relaunch |
| Stop pressed | Spring and crossfade (fixed in `fc9cf6dc`) | The pill morphs into the player (Liquid Glass); the body crossfades once to the phase's view | `MeetingDock` in a `GlassEffectContainer`, one `glassEffectID`, on `Motion.standard` |

### 7.2 Sidebar row

| State | Today | After | How |
|---|---|---|---|
| Recording | Grey record symbol | Red `record.circle.fill`, pulsing | `HistoryRow` takes symbol, tint and effect from `MeetingPhase+Presentation` (§3) |
| Transcribing, Summarizing | Static grey symbol | Accent symbol with the variable-colour effect | Same owner |
| Not transcribed | ⚠-badged waveform | Plain `waveform`, secondary | Same owner |
| Failed | Red exclamation | Unchanged | Same owner |

### 7.3 Settings › General › Recording

| State | Today | After | How |
|---|---|---|---|
| The check | No setting (an hourly check, always on) | "Ask when nothing is heard for: Off · 1 · 2 · 5 · 10 minutes" (default 5), with the footer "With no answer in 2 minutes, the recording stops and is saved for later." | `GeneralSettings.silenceCheckMinutes` through the existing General settings path; a `SettingsRow` with a menu, as Transcribe is |

### 7.4 macOS notification

| State | Today | After | How |
|---|---|---|---|
| The question | Every hour: "Still recording?" | After the chosen silence: "Still recording? Nothing heard for N minutes in <meeting>", with Keep and Stop | `recording_check.rs`, through the existing notification path and category |
| Withdrawn | — | Removed when sound returns, or once answered | The same path's `remove_notices` |

### 7.5 Unchanged

The menu bar item (the record mark while recording), the Notes tab, Ask (the same `ChatView`), and the permission
prompt.

## 8. Dead code removed

| Removed | Why |
|---|---|
| `RecorderBar.swift`, `AudioPlayerBar.swift` | Replaced by the one `MeetingDock` (used only by the meeting page) |
| The hourly timer in `recording_check.rs`, `CHECK_EVERY`, its "hours" wording | The one silence check replaces it |
| `RecordingStopRequested` (Rust `ApiEvent`, ffi, Swift `AppEvent`, the shell's handler) | Rust stops the recording itself (Save for Later), so it never asks the app to |
| `waveform.badge.exclamationmark` for `captured` | §3 |
| The bottom bar's own `.motion(value: recording == nil)` in `MeetingView` | The dock's morph replaces it |
| `ChatView`'s private at-end tracking (`isAtEnd`, the ↓ button's code) | Moved to one shared kit owner that chat and the live transcript both use |
| Any copy, token or helper left unused by the above | Removed, not left behind; a search finds none |

`LevelMeter` stays: it's the pill's live mic mark (three bars), so there's no second drawing of levels.

## 9. Shared owners

| Owner | Does | Used by |
|---|---|---|
| `MeetingDock` (UI kit) | The glass capsule: `.recording(clock, isPaused, isLive, hasWords, levels)` → pill; `.playing(AudioPlayback)` → player; `.audioRemoved` → a quiet line; the morph between them | Meeting page |
| `FollowsEnd` (UI kit modifier, from `ChatView`'s at-end code) | Sticks to the newest content unless scrolled up; the ↓ button | Chat, the live transcript |
| `RevealFade` (UI kit, existing) | New words fading in | Chat replies, the live transcript |
| `MeetingPhase+Presentation` | Every phase's symbol, tint, effect and words | Sidebar row, meeting page |

## 10. Contracts: Rust → app

One layer, so the screen only draws what Rust says.

| Contract | Carries | Status |
|---|---|---|
| `RecorderState` | Recording: meeting, recorded time, paused | Exists |
| `LiveDraft` | Turns, words still settling, whether it's live, why it stopped | Exists (`live` now drives `notLive`) |
| `LevelFrameMeasured` | Levels | Exists (the mic mark) |
| `RecordingSourceChanged { meeting_id, source, state: dropped / restored }` | A capture source dropping or returning | **New** |
| `RecordingCheck { meeting_id, asking: Option<minutes> }` | The silence question shown (minutes) or withdrawn (`None`) | **New** (the in-app notice when notifications are off) |
| `MeetingDetail.stop_reason: Option<StopReason>` (`Silence { minutes }`) | Why a recording stopped by itself | **New**, saved with the meeting |
| `GeneralSettings.silence_check_minutes: Option<u8>` | The setting (`None` = Off) | **New** |

The Swift side maps these once (`MeetingViewModel` → `bodyStage`, `MeetingNotices`, `DockState`). Views read only
those values, never raw events.

## 11. Done when

- Every row of §2–§5 holds, checked by reading each flow end to end:
  - Live.
  - Not live (After and Manual).
  - Live transcript stopped.
  - A source dropping and coming back.
  - Silence at each setting (including Off).
  - Sound returning before the answer.
  - Keep; Stop (the normal Stop); no answer → Save for Later.
  - Pause and Resume (the pill only; the sidebar stays Recording).
  - Notifications not allowed.
  - No other check left (the hourly one is deleted).
  - Chatting while recording.
- One owner each (§9), the contracts in §10 only, and every item in §8 deleted, so a search finds none of it.
- `docs/UI.md`'s rules hold:
  - One animation per change.
  - Red only for recording and failure.
  - Reduce Motion respected.
  - Kit only, tokens only, one-line comments.
  - No duplication.
- fmt, clippy, the affected crates' tests (one test per new behaviour), and the Swift lints pass. **No app build**
  without the owner's go.
