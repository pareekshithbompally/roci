# Plan: Dictation — voice pill, Horizon, wiring

Status: approved 2026-12-07. Parity: P163 (voice pill in the chat composer).
Out of scope: Dictations list (P430–P436), a global dictation hotkey, haptics (iOS only).

## Decisions
- **One mic owner.** Dictation and meeting recording never run together. If you start one while the other runs, Rust
  refuses with a typed `MicBusy { holder }`. Swift asks "Stop the recording and dictate?" (or the reverse): **Switch**
  stops the current one, then starts the new one; **Cancel** does nothing.
- **Native libraries first, no hand-rolled versions:** cpal (mic), rubato via `To16k` (resampling), realfft (bands,
  already in Cargo.lock via rubato), SwiftUI `Spring` (physics; it takes the same duration and bounce as the old
  `spring.ts`), `TimelineView(.animation)` + `Canvas` (drawing). No new libraries.
- **Physics.** The old 240 Hz field is ported once, into the shared UI kit, on SwiftUI's `Spring`. Rust sends facts
  (band dBFS). Running physics in Rust would push pose data across the bridge every frame, so the motion stays native
  to the screen.
- **One bridge.** UniFFI (`crates/ffi` → `app/Sources/Bindings/Bindings.swift`, generated). No logic in it, no hand
  edits.
- **No literals.** Every tuning number lives once: Rust consts in the module that owns them, and Swift values in
  `UI/Theme` (`Horizon`, `Motion.voice`, `Palette`). Words live in one Swift copy table.

## How the old app did it (reference only)
| Job | Old file (`legacy/web/src/…`) | Now |
|---|---|---|
| Mic, 16 kHz slices, clip | `features/chat/hooks/useSpeechInput.ts`, `services/ai/transcription/{capture,pcmTap,pcmTap.worklet}.ts` | Rust core |
| 3 voice bands (FFT) | `features/chat/components/horizon/Horizon.tsx` `useStreamBands` | Rust core |
| Live text + clip fallback | `services/ai/transcription/capture.ts` | Rust core (exists: `transcription::capture`) |
| States, endings, stale-attempt guard | `useSpeechInput.ts`, `useVoiceCapture.ts` | Rust core |
| Field physics, spring | `horizon/field.ts`, `horizon/spring.ts`, `config/horizon.config.ts` | Swift UI kit |
| Pill, choreography, holds | `voice/{VoicePill.tsx,voiceTransition.ts,useVoicePill.ts}`, `config/animations.config.ts` `voice`, `config/motion.config.ts` | Swift UI kit + Features |
| Colours | `styles/tokens.css` `--horizon-*` | Swift `Palette` |

## Ownership
| Rust (core → api → ffi): facts and work | Swift UI kit (`app/Sources/UI`): look and motion | Swift Features: glue only |
|---|---|---|
| Mic open/close, 16 kHz, band dBFS | `Spring` use, `HorizonField`, `HorizonView`, `VoicePill` component | `VoiceViewModel`: events → state, calls start/stop/cancel |
| Capture, live text, fallback, save row | Tuning, colours, motion beats, pill poses | Putting text in the box or sending it (ChatViewModel) |
| State + ending enums, `MicBusy`, attempt guard | Draws stage + bands; Reduce Motion, `motionHeld` | Switch/Cancel confirmation; Esc to cancel; copy table |

## Contract
**Methods (api, ffi, `BackendClient`, MockClient)**
- `start_dictation() -> DictationId`, which errors with `MicBusy { holder: Meeting | Dictation }`, `MicDenied` or
  `NoSpeechModel`.
- `stop_dictation(intent: Box | Send)`, `cancel_dictation()`.
- `start_recording` gains the same `MicBusy { holder: Dictation }` check.

**Events (the existing `subscribe_events` stream, past tense)**
- `DictationStateChanged { id, state: Starting | Recording | Transcribing, started_at_ms }`
- `DictationBandsMeasured { id, bands: [f32; 3] }` (dBFS, ~60 Hz; band edges 80–350 / 350–2200 / 2200–7500 Hz)
- `DictationTextChanged { id, committed, tentative }`
- `DictationLiveLost { id }`
- `DictationEnded { id, ending: Box | Send | Empty | Failed | Cancelled, text }`

## Step 1 — Rust session, contract, client (agent A)
- `crates/core/src/transcription/bands.rs`: band meter on realfft. A pure fn from a slice to `[f32; 3]` dBFS. The band
  edges and the noise floor (−60) are consts here.
- `crates/core/src/transcription/dictation_session.rs`: owns the mic (reuses `recording::microphone`, `To16k`). It
  feeds `capture::DictationCapture` and the meter, keeps the attempt guard, emits the events and saves through
  `dictations::create_dictation`. Expose the reused recording pieces as `pub(crate)` only.
- Mic holder: one place in core decides `MicBusy`, and it is checked by both dictation and recording start.
- `crates/core/src/events.rs`: the events above. `crates/api`: the methods. Delete the one-shot
  `transcribe_dictation(samples)` path in api, ffi and Swift if nothing else calls it.
- `crates/ffi`: exports. `scripts/build-xcframework.sh` regenerates the bindings. Swift `Client`: models,
  `AppEvent` cases, `+Bindings` maps, `BackendClient` methods, `LocalClient`, and a MockClient scripted session.
- `crates/cli`: `roci dictate --seconds N` prints the events and the text.
- Tests (`docs/testing.md`, numbered, minimal): bands on sine inputs; cancel during transcribing returns no text and
  saves nothing; live failure falls back to the clip; `MicBusy` both ways.
- **Done:** `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass, the
  xcframework is rebuilt, and `swift build` in `app/` passes.

## Step 2 — Horizon in the UI kit (agent B, in parallel with A)
- `UI/Theme/Horizon.swift`: tuning, ribbons, fail/gather/reduced specs, light/dark look. Values copied from
  `horizon.config.ts`.
- `UI/Theme/Palette.swift`: horizon roles (low, mid, high, line, work, workCore, fail, failCore) mapped to the existing
  copper/teal/danger scales, as in `tokens.css`.
- `UI/Theme/Motion.swift`: `Motion.voice` (soft 0.34 / 0.26, fade 0.15 / 0.12, reduced 0.16, beats 0.1 / 0.6, pill
  poses settled/collapsed/lifted/faded, beat poses, holds `box 0.2 · send 0 · empty 1 · failed 1.1 · cancelled 0`,
  live text 6 lines).
- `UI/Components/Horizon/HorizonField.swift`: port of `field.ts` on SwiftUI `Spring`. A final class stepped at a fixed
  240 Hz, with no per-frame SwiftUI state.
- `UI/Components/Horizon/HorizonView.swift`: `TimelineView(.animation)` + `Canvas`. Inputs are `stage` and `bands`.
  Blend: plus-lighter in dark, multiply in light.
- `UI/Components/VoicePill.swift`: a presentational pill (live words, `HorizonView`, clock, ✕, Stop, Send). It takes
  values and closures only and imports nothing from Client or Features.
- `#Preview` states (recording with fake bands, processing, failed; light/dark) so the snapshots pick them up.
- **Done:** `swift build --target UI` and the snapshot tests pass. Motion is still under `motionHeld`.

## Step 3 — Wire it (agent C, after A and B)
- `Features/Chat/Voice/VoiceViewModel.swift`: event → stage, bands, text, ending and hold; start/stop/cancel;
  `MicBusy` → confirmation state; the copy table.
- `ChatComposer.swift`: the mic button, and the pill/composer crossover from `Motion.voice`. Esc cancels. Stop puts the
  words in the box, Send sends.
- The meeting record toggle shows the same confirmation on `MicBusy { holder: Dictation }`.
- Tests: VoiceViewModel on MockClient (each ending, cancel while starting, cancel while transcribing, `MicBusy`
  switch). Tick P163 in `docs/parity.md`.
- **Done:** `swift build`, `swift test` (FeaturesTests, UIComponentTests) pass, and the app dictates end to end.

## Agent rules (every step)
- No git commands at all: no branch, worktree, stash, checkout, reset, add or commit. The owner handles git.
- Touch only the files the step names, plus the strictly needed wiring. Others are working in the same tree (chat and
  settings), so leave unrelated changes alone.
- Swift builds use a private scratch path, so they don't contend with others for `.build`.
- Audit your own diff once (duplication, literals, layer leaks, dead code), then return the payload below. No summary
  prose.

```
status: done | blocked
files: [path — one line on what changed]
contract: [methods/events/types added or removed]
tests: [command — result]
audit: [finding — fixed | left (why)]
deviations: [from plan, with reason]
open: [anything the next step needs]
```

## Tranche 1 — audit fixes (2026-12-08)

Fixes the audit's bugs and top risks (rows 1–10). The contract is settled here once, so later tranches add to it and
don't rework it.

### Invariants (what "fixed" means)
- **I1 — one mic owner.** Claiming the mic is one atomic step under one lock, for both recording and dictation. A
  status read never claims.
- **I2 — `DictationEnded` means the mic is free.** Ended is sent only after the mic is closed and the hold is
  released. Cancel drops queued audio; it doesn't feed it through.
- **I3 — the mic is freed when audio stops**, not when transcription ends. A recording can start while a dictation is
  still transcribing.
- **I4 — the id comes first.** `start_dictation` registers the dictation, sends `Starting` and returns its id before
  loading the model. Model loading runs in the session and can be cancelled. Errors known before the id is returned
  still throw (MicBusy, setup_required). Later failures end the dictation as `Failed`.
- **I5 — stop and cancel name their dictation.** `stop_dictation(id, intent)` and `cancel_dictation(id)`. A stale id
  does nothing.
- **I6 — nothing stays stuck.** A panic in the driver or the audio thread ends the dictation as `Failed` and frees the
  mic. Dropping a live stream frees the on-device stream.
- **I7 — levels are not events.** Bands leave the event bus. They go through a newest-only channel
  (`subscribe_dictation_levels` → `DictationLevels { id, low, middle, high }`). `get_dictation_state() -> Option<DictationSnapshot { id, state, changed_at }>`
  repairs a lagged event stream.
- **I8 — the screen ignores levels.** Level frames never touch observed state. The Horizon reads the newest frame per
  drawn frame and builds its field once.
- **I9 — one chat owns the pill.** Only the chat that started the dictation shows it. Leaving that chat cancels it. A
  dictation into another app is not tied to any page.
- **I10 — a hidden box takes no keys.** While the pill is up the box has no focus, and Return doesn't send.

### Success metrics, as numbered tests
| Test | Layer | Proves |
|---|---|---|
| B1 | Rust core | Two threads claiming 1,000 times: exactly one wins each round; a status read during a claim never refuses (I1) |
| B2 | Rust core | Cancel during a held model load: the source is never opened, Ended(Cancelled), the mic can be claimed right after (I4, I2) |
| B3 | Rust core | Cancel during recording: no slice is fed after the cancel, and at Ended the mic can be claimed (I2) |
| B4 | Rust core | While transcribing (held), a recording's mic claim succeeds (I3) |
| B5 | Rust core | A source that panics: Ended(Failed) and the mic can be claimed; a dropped live stream can be opened again (I6) |
| B6 | Rust core | 100 level frames unread: the reader gets only the newest; no `Event` variant carries bands (I7) |
| B7 | Rust core | Stop and cancel with a stale id change nothing (I5) |
| F1 | Swift VM | Leaving the owning chat cancels; leaving another chat doesn't (I9) |
| F2 | Swift VM | The pill shows only in the owning chat (I9) |
| F3 | Swift VM | Cancel while start is held: it ends Cancelled and calls cancel with that id; a foreign id's events are ignored (I4, I5) |
| F4 | Swift VM | 60 level frames cause no observation change on the view model (`withObservationTracking`) (I8) |
| F5 | Swift VM | A lagged stream with no dictation running ends the pill; with the same id running, it continues (I7) |
| F6 | Swift VM | Switch: the second start is called only after the first's Ended (I2) |
| M1 | Manual | Return and typing do nothing while the pill is up; the caret returns after (I10) |

Tests that the new contract makes pointless are deleted, not kept (docs/testing.md).

### Who does what
- **Agent R:** Rust, ffi, bindings, the Swift `Client` layer (protocol, LocalClient, models, MockClient: levels
  stream, held start, ids, snapshot), and B1–B7.
- **Agent S, phase A** (alongside R): I9, I10, the field built once, and F1, F2.
- **Agent S, phase B** (after R): I4/I5/I7/I8 in Swift: the id guard, the levels source into the Horizon, lagged
  repair, Switch waiting for Ended, and F3–F6.

### Stop rules for agents
- Work only on the listed items. Each item is: build it → run its test → at most **2** fix attempts. If it still
  fails, mark it `blocked` with the output and move on.
- When every item is done or blocked, **stop** and report. No extra polishing, no unlisted refactors.
- A build or test failure caused by someone else's in-flight work: report it, don't fix it, don't retry it.
- No git commands, except read-only `git status` and `git diff`.
