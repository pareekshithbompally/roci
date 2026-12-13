# Plan: the dictation overlay — position, drag, edge-aware words, gliding text; one Recording & Dictation pane

Status: implemented (2026-12-13), awaiting the app build for the panel. Deviations from the first draft are in §8. Owner rules: Rust owns stored data; window geometry and Mac-only UI preferences live in
the Mac app (as Theme and Menu Bar already do, `@AppStorage`); UI only from the kit; one owner per rule; no new
abstraction without a second user.

## 1. What the user gets

| # | Behaviour |
|---|---|
| U1 | Settings › **Recording & Dictation** › Dictation › **Overlay Position**: *Top of Screen* (default) · *Bottom of Screen* · *Remember Last Position*. |
| U2 | The overlay pill can be dragged anywhere. Dropping it switches Overlay Position to *Remember Last Position* and keeps that spot (per display). Dragging never takes focus from the app being typed into. |
| U3 | The live words capsule (streaming models only) moves with the pill as one unit. Centred under it mid-screen; right ends aligned near the right edge; left ends aligned near the left edge; above the pill when the pill sits in the bottom part of the screen. The unit never leaves the screen's usable area (below the menu bar and notch, above the Dock): hard stops. |
| U4 | The live words glide in: settled words hold still; new words are released on an even beat and fade in (the chat's glide); the line slides smoothly to keep the newest word at its end; words the model revises re-reveal in place, never jump. |
| U5 | The overlay shows no model name (unchanged). |
| U6 | The dictation hotkey works whenever the app runs, the menu bar item included (unchanged: Carbon hotkeys live for the process; quitting stops them). |

## 2. Settings reorganisation

| Pane | Section | Rows (owner) |
|---|---|---|
| General | Appearance | Theme, Menu Bar (`@AppStorage`), Model Icons, Tool Activity (`GeneralSettingsViewModel` → Rust) |
| General | Search | Refine results |
| Recording & Dictation (new `SettingsPane.recording`) | Recording | Input Source, Ask when nothing is heard for (moved as is) |
| | Transcription | Transcribe (moved as is) |
| | Dictation | Overlay Position (new, `@AppStorage`); Paste into other apps, Accessibility (moved from Shortcuts) |
| | Imports | Audio Processing (moved as is) |
| Shortcuts | In Roci / Anywhere on Your Mac | shortcuts only |

- Rows move with their controls, footers and owner. `GeneralSettingsViewModel` stays the one owner of Rust's
  `GeneralSettings`; both panes take the same instance (`SettingsViewModel.general`).
- The permission rows' state and refresh (`access`, `refresh()`, `request(_:)`, scene-phase refresh) move out of
  `ShortcutsSettingsView` into the new pane unchanged; Shortcuts loses them.
- Pane order: … General, **Recording & Dictation**, Notifications …; title "Recording & Dictation", subtitle "How
  \(appName) records, transcribes and dictates."; General's subtitle becomes "How \(appName) looks and searches."

## 3. Shared pieces (build once, reuse)

| Piece | Where | What | Users |
|---|---|---|---|
| `OverlayPosition` | `app/Sources/Client/Models/OverlayPosition.swift` (beside `Appearance`, `MenuBarItem`) | `enum { top, bottom, remembered }`, `storageKey`, `title` ("Top of Screen", "Bottom of Screen", "Remember Last Position") | Settings row, `DictationPanel` |
| `TextReveal` | `app/Sources/UI/Components/TextReveal.swift` (UI kit) | The glide's pacing, lifted out of `LiveReply`: holds a target string; on each beat releases up to `Motion.Reveal.chunkMax` characters to the last whole word; keeps each released range's time; gives `shown` and `ages(at:)` for `RevealFade`; `isMoving`. A target that changes keeps the common prefix and re-reveals the rest. | `LiveReply` (its per-run pacing), the overlay's words |
| `RevealFade` | exists | per-character fade by age | both, unchanged |
| `EdgeAlignment` rule | `DictationPanel` (one function) | anchor x in the screen's left/middle/right third → `.leading/.center/.trailing`; anchor in the lower half → words above | the overlay only (one user: no kit type) |

`LiveReply` keeps its part/document/tool logic and delegates only "what of this run has shown and when" to
`TextReveal`, so there is one pacing engine. Its tests (`LiveChatTests`) stay green unchanged; that is the check that the
lift moved code, not behaviour.

## 4. Code touched

| File | Change |
|---|---|
| `app/Sources/Client/Models/SettingsPane.swift` | add `case recording` after `general` |
| `app/Sources/Features/Settings/SettingsViewModel.swift` | title, subtitle, symbol for `.recording`; General's subtitle |
| `app/Sources/Features/Settings/SettingsPaneView.swift` | route `.recording` → `RecordingSettingsView(model: model.general, system: model.system, appName:, header:)` |
| `app/Sources/Features/Settings/RecordingSettingsView.swift` (new) | the four sections of §2, rows moved verbatim from General and Shortcuts, plus Overlay Position (`@AppStorage(OverlayPosition.storageKey)`, `.settingsMenu()` picker) |
| `app/Sources/Features/Settings/GeneralSettingsView.swift` | keep Appearance and Search only |
| `app/Sources/Features/Settings/ShortcutsSettingsView.swift` | shortcut sections only; permission code removed (moved) |
| `app/Sources/UI/Components/TextReveal.swift` (new) | §3 |
| `app/Sources/Features/Chat/LiveReply.swift` | per-run pacing through `TextReveal` |
| `app/Sources/UI/Components/DictationHUD.swift` | words: `TextReveal` + `RevealFade` inside `TimelineView(.animation(paused: !isMoving))`; one line, trailing-anchored in a clipped frame of `Layout.dictationHUDTextWidth` with a leading fade mask, its width change animated on `Motion.Reveal` so the line slides; new inputs `wordsAlignment: HorizontalAlignment`, `wordsAbove: Bool`; drag gesture on the pill only |
| `macos/App/DictationPanel.swift` | `place()` by `OverlayPosition` (top: as today; bottom: `visibleFrame.minY + Layout.dictationHUDTop`; remembered: saved origin for this display, clamped); edge rule (§3); clamp the unit to `visibleFrame`; panel takes mouse only on the pill (§5); on drag end save origin per display (`UserDefaults`, key by `NSScreen` display id) and set `OverlayPosition.remembered` |
| `app/Sources/UI/Theme/Layout.swift` | none new beyond `dictationHUD*`; the thirds use the screen width, no literal |
| `docs/UI.md` | the overlay row in §7's motion table; the settings layout note |

No Rust change: Overlay Position is a Mac window preference, like Theme and Menu Bar.

## 5. Mouse and focus (the risky part)

- The panel stays `.nonactivatingPanel`, `canBecomeKey == false`: a click or drag never moves focus from the app being
  dictated into.
- Only the pill takes the pointer. The panel's frame is the unit's bounding box (pill + words, the margins trimmed to the
  glass's edge), recomputed when the words show or hide, so almost nothing transparent sits over other apps;
  `ignoresMouseEvents` stays true while the words capsule is the only thing under the pointer (a pointer-in-pill check
  from the hosting view's tracking area).
- Drag: SwiftUI's `WindowDragGesture` on the pill (macOS 15+, the system's window drag). Verified in step 1 on a
  nonactivating panel; if it doesn't move an `NSPanel`, `NSWindow.performDrag(with:)` from the pill's `mouseDown`
  instead. Either way the system moves the window; no hand-rolled offsets.
- During drag the words follow because they are in the same window; the edge rule re-runs on `windowDidMove`.

## 6. Steps (each ends with fmt/clippy n/a, `swift build`, Features tests compile, `scripts/audit-design.sh lint`)

1. Spike, no commit: confirm `WindowDragGesture` (or `performDrag`) moves the nonactivating panel without taking focus.
2. Settings: `SettingsPane.recording`, `RecordingSettingsView`, rows moved, Overlay Position row (stored, not yet used).
3. `TextReveal` lifted from `LiveReply`; `LiveReply` on it; `LiveChatTests` unchanged and passing.
4. Overlay words on `TextReveal` + `RevealFade`, sliding line, revision re-reveal.
5. Panel: placement by Overlay Position, drag, remember per display, edge rule, clamp, mouse only on the pill.
6. Docs (`docs/UI.md`), audit, commit by path; build only when asked.

## 7. Audit of this plan

| Check | Result |
|---|---|
| One owner per rule | Stored settings: Rust (`GeneralSettings`, unchanged). Window geometry and Overlay Position: Mac app, beside Theme and Menu Bar. Pacing: `TextReveal` only. Edge rule: `DictationPanel` only. |
| Reuse over new | Rows, footers, view model, permission code move; `RevealFade`, `Motion.Reveal`, kit pickers reused; system window drag. New: `OverlayPosition` (an enum like `Appearance`), `TextReveal` (lifted, with two users), one Settings view (rows moved into it). |
| Native | `@AppStorage`, `WindowDragGesture`/`performDrag`, `TimelineView`, `TextRenderer`, `NSScreen.visibleFrame`. |
| Reliability | Focus never moves (nonactivating, not key). The unit is clamped every placement, so a disconnected display or a resolution change can't strand it off-screen: a saved spot outside every screen falls back to Top of Screen. Pacing has a fixed beat and no unbounded queue (a burst waits for next beats, as in chat). |
| Reduce Motion | Words show at once (no fade, no slide), as the chat's glide already does. |
| Risk | §5 drag on a nonactivating panel: proven in step 1 before anything depends on it. |
| Out of scope | Model switching; the overlay's look; changing shortcuts. |

## 8. As built: deviations from the draft

| Draft | Built | Why |
|---|---|---|
| `LiveReply` delegates its per-run pacing to `TextReveal` | `TextReveal` holds the two pure rules (`wholeWords`, the released-stretch ages); `LiveReply` keeps its event queue and calls them | Its pacing is interleaved with tool calls and sources in one queue; the pure rules are the clean seam (approved) |
| Edge rule re-runs on every `windowDidMove` | It runs when the pill is placed and when a drag ends; during a drag the words travel with the pill as one window | A rule flipping mid-drag would move the words under the pointer |
| Pointer check from a tracking area | Global and local mouse-moved monitors, installed only while the overlay shows, set `ignoresMouseEvents` from whether the pointer is over the pill | The panel itself ignores the mouse until then, so a tracking area in it would never fire |
| Overlay Position beside `Appearance` | `Features/Shell/OverlayPosition.swift`, beside `MenuBarItem` | Both are Mac window preferences read by the Mac app |
| Pane art | The new pane reuses `welcome-talk` (user's choice) | No illustration exists for it |

## 9. Fixes after the first test (2026-12-13)

| Seen | Cause | Fix |
|---|---|---|
| The words passed through the pill after a drag | One overlay whose vertical alignment flipped on `wordsAbove`, animated on the HUD's spring | One overlay per side; changing sides fades out of one and into the other |
| Words kept to the old side while dragging | The side was decided on place and drag end only | `NSWindow.didMoveNotification` re-arranges while the panel shows; only changed values are set |
| Doubled, ghosted text | `.motion(value: shown)` crossfaded the whole line on every change, with `RevealFade` on top | Hex's plate (`src/rune_ui/live_text.rs`): one view per word, keyed by position and text, slid on `Motion.Voice.push`; no reveal beat or fade in the HUD (chat keeps `TextReveal`) |
