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
