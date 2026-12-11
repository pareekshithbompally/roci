# Recording UX: audit checklist

The audit of `docs/plans/recording-ux.md` (increment 2), with its mock `recording-ux-mock.html`. The audit is
read-only: no edits, no builds, no git commands that change state. It covers only the uncommitted diff, against the
spec, `docs/UI.md` and `docs/conventions.md`. Report only real defects; no nits, no style preferences.

## How to audit

Follow each flow through the code, end to end: Rust (capture → live → check → events) → `crates/api` → `crates/ffi`
→ `BackendClient` / `LocalClient` / `MockClient` → `MeetingViewModel` (`bodyStage`, `MeetingNotices`, `DockState`)
→ views. At every step ask:
- What does the user see?
- What state is kept, and how does it end?
- What moves on screen?

## 1. Flows

| # | Flow | Must hold (spec section) |
|---|---|---|
| R1 | Record, live, before the first words | The centre waveform animates (still under Reduce Motion); the bottom is the glass pill (dot, clock, Pause, Stop, ⋯) with no meter (§2, §7.1) |
| R2 | The first words land | The transcript crossfades in once, then follows the newest line; ↓ appears if scrolled up (the shared `FollowsEnd`); the pill shows the mic mark (`LevelMeter`, 3 bars) |
| R3 | Words settling | They fade in through `RevealFade`, never jumping from faint to full |
| R4 | Record, not live (After and Manual) | The quiet "Recording" state with its own words per mode; no mic mark; `notLive` comes from `LiveDraft.live`, not a client flag |
| R5 | The live transcript stops (a model error) | Its notice crossfades in once and the recording continues |
| R6 | A source drops, then returns | The notice appears, then goes, from `RecordingSourceChanged`; the recording continues |
| R7 | Pause, then Resume | The pill only: the pause mark, the clock holding, Resume; the sidebar stays Recording; the body is unchanged |
| R8 | Silence at each setting (Off, 1, 2, 5, 10) | It asks after exactly the chosen minutes, not while paused, once per silent stretch; Off never asks |
| R9 | Sound returns before an answer | The notification (and the in-app notice) withdraw; recording continues; a later silence can ask again |
| R10 | Keep / Stop / no answer within 2 min | Keep continues; Stop is the normal Stop; no answer: Rust stops it itself with Save for Later and saves `stop_reason`; the page shows "Stopped after N minutes with nothing heard" with Transcribe, after a relaunch too |
| R11 | Notifications not allowed | The in-app notice asks; nothing is ever stopped |
| R12 | Stop | The pill morphs into the player (one `GlassEffectContainer`, one `glassEffectID`, `Motion.standard`), centred and capped; the body crossfades once |
| R13 | Chat while recording | Answers use the live transcript; B2's cheap check runs before any formatting |
| R14 | First live chunk with a local model | The model is already warm (B1); Record isn't delayed; cloud does nothing extra |
| R15 | Sidebar marks in every phase | Each comes from `MeetingPhase+Presentation`, as §3's table: red only for recording and failure, effects only while work runs, no ⚠ for `captured` |

## 2. States, motion and layout

- Every state is centred and aligned to the page column, and nothing sits at the window's edges.
- The pill and player are never edge to edge.
- Notices sit in the page, never on the pill.
- One animation per change, scoped, with `Motion` tokens only. No page-wide animation and no spring for a swap.
- The morph replaces the old bar crossfade; nothing else animates on Stop.
- The `docs/UI.md` §7 table has the dock-morph and mic-mark rows, and the code matches them.
- Reduce Motion: symbol effects and the mic mark hold still; the morph and crossfades are instant.

## 3. The one check (Rust)

- `recording_check.rs` is the only check. The hourly timer, `CHECK_EVERY` and its wording are gone.
- Silence comes from the existing level frames, with no second meter.
- Named constants: the minute options, the default (5) and `ANSWER_WITHIN` (2 min).
- **The lifecycle is clean:** one check task per recording, ended by its stop. No task survives a stop or a new
  recording. A withdrawn question and an answered one both remove the notification.
- **Rust stops it itself:** with Save for Later, and it saves `stop_reason`. `RecordingStopRequested` is deleted at
  every layer, the Swift shell handler included.

## 4. Contracts (spec §10)

- `RecordingSourceChanged`, `RecordingCheck`, `MeetingDetail.stop_reason` and `GeneralSettings.silence_check_minutes`
  are each present at every layer: core, api, ffi, `+Bindings`, `BackendClient`, `LocalClient` and `MockClient`.
  Names follow the crate's existing style.
- **Saved data:** `stop_reason` uses the existing migration pattern if it needs a schema change, and old meetings
  read as `None`.
- **One mapping:** `MeetingViewModel` maps the contracts once; views never read raw events.

## 5. Dead code (spec §8)

None of these is left, and a search finds none:
- `RecorderBar.swift`, `AudioPlayerBar.swift`.
- The hourly check.
- `RecordingStopRequested`.
- The `captured` ⚠ symbol.
- The old bottom-bar `.motion`.
- `ChatView`'s private at-end code (moved into `FollowsEnd`, not copied).
- Copy, tokens or helpers left unused.

`LevelMeter` stays (the mic mark).

## 6. Code

- The spec's scope only.
- Kit only, tokens only, named constants, one-line comments, no duplicated code; the owners of §9 extended, with no
  parallel mechanism.
- Compile correctness by reading:
  - Swift 6 concurrency.
  - Liquid Glass and `symbolEffect` APIs as Apple documents them.
  - uniffi names and mappings.
  - `MockClient`'s conformance.
  - Every call site of a changed initializer.
- Tests: one per new Rust behaviour (the check's paths, the stop reason, the setting, the source event), nothing more.
- Docs match the code: `design-system.md` (state marks, the recording page, `MeetingDock`), `UI.md` §7, and the spec's
  Status line.

## 7. Report

1. Numbered defects, most severe first. Each gives file:line, the defect, what the user sees, and the concrete fix.
2. One line per flow R1–R15: holds, or the defect numbers that break it.
3. `Sign-off: yes/no` and one line: `Checked and fine: …`.
