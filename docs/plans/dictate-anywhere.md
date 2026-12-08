# Plan: Dictate anywhere — glass HUD, global shortcut, paste into the active app, Dictations

Status: draft 2026-12-08, awaiting approval. Builds on `docs/plans/dictation.md` (session, Horizon, voice pill: done).
Parity: P430–P436 (Dictations), P628–P629 (Accessibility row). Out of scope: hold-to-talk, Paste last dictation, iOS.

## What the user gets
Press the shortcut in any app. A glass pill (the HUD) appears under the menu bar with the Horizon line moving to your voice.
Press it again and the words are pasted where your cursor was. Esc cancels. If the words can't land, nothing is lost:
they stay on the clipboard and in Dictations, and a notification opens that dictation.

## Decisions
- **The backend is done.** The dictation session (mic, bands, live text, clip fallback, saved row, `MicBusy`) already
  works the way Hex's does, and api already has `list_dictations` and `delete_dictation`. This work is UI, AppKit glue
  and insertion. Rust gains one notice and one notification kind.
- **Our look, not Hex's.** `HorizonView` inside system Liquid Glass, `.glassEffect(.clear, in: .circle)` (macOS 26,
  ADR 0022): round, not a capsule. No custom shader. Colours from `Palette`; light and dark.
- **Toggle first.** Press to start, press again to stop and paste, Esc to cancel. Hold-to-talk later.
- **Insertion is the clipboard and ⌘V, the way Hex does it.** Accessibility's "set selected text" reports success in
  apps that ignore it (web views, Electron), so it can't be the main path. Accessibility is used to read the focused
  field: whether there is one, whether it's editable, whether secure input is on.
- **A paste counts only once the target reads it.** The clipboard offers the text lazily
  (`NSPasteboardItemDataProvider`, Hex `paste/macos/promise.rs`); the target's read releases the restore. No read
  within the deadline means the paste failed, and the fallback runs.
- **The user's clipboard is protected.** Snapshotted before the paste, restored after the read. A newer clipboard
  change (`changeCount`) cancels the restore. The text carries the nspasteboard.org transient markers so clipboard
  managers don't record it.
- **Words go to the app the dictation started in.** That app and its focused field are captured at start. If another
  app came forward while you spoke, it's brought back first; if that can't be confirmed in time, nothing is pasted and
  the fallback runs.
- **One fallback, whatever went wrong:** no focused editable field, secure input, a missing permission, the start app
  gone, no read. The text stays on the clipboard as an ordinary entry, the row is already in Dictations, and Rust posts
  "Couldn't paste your dictation" (muteable like every other notice), which opens it in Dictations.
- **Permissions the way Hex does them, in our existing system.** They join `SystemServices` / `MacSystemServices`
  with the same `PermissionAction` states (allowed, askable, denied in Settings) and `SystemSettingsPane` links:
  - **Accessibility** (`AXIsProcessTrustedWithOptions`): reading the focused field, and posting keys below 27.3.
  - **Post events** (`CGPreflightPostEventAccess` / `CGRequestPostEventAccess`): on macOS 27.3 and later only,
    where Accessibility was split and posting moved to System & App Protection Override. Below 27.3 the row
    isn't shown. A fresh grant may read as refused until Roci restarts (Hex's finding), so the row says so.
  - Every paste checks both before touching the clipboard; a missing one goes straight to the fallback.
- **No literals.** Timings live once in the inserter's constants (Hex's values as the starting point), the HUD's size
  and motion in `UI/Theme`, the words in one copy table.

## How Hex does it (reference: `anomalyco/hex`, MIT)
| Job | Hex file | Roci |
|---|---|---|
| Panel that never takes focus, on every Space, under the menu bar or notch | `src/rune_hud/macos.rs`, `hud_placement.rs` | `macos/App` |
| ⌘V with clipboard snapshot; restore after 500 ms | `src/paste/macos.rs`, `paste/clipboard_restore.rs` | `macos/Platform/Insertion` |
| Lazy clipboard text; the read releases the restore; 2 s deadline | `src/paste/macos/promise.rs` | same |
| 100 ms settle between pastes, so a slow reader never gets the next write | `src/paste/settle.rs` | same |
| Key pacing: 3 ms locally, 15 ms for remote-desktop clients | `src/paste/pacing.rs` | same |
| Typed text for remote desktops that read ⌘V as "v" | `src/paste/macos.rs` `PasteMode` | same |
| Return to the start app: 500 ms timeout, 10 ms poll, 50 ms settle | `src/paste/return_to_app.rs` | same |
| Accessibility split and posting grant on 27.3 | `src/desktop/permission_guide.rs`, `src/paste.rs` | `MacSystemServices` |

## Ownership
| Rust (core → api → ffi) | Swift UI kit | Swift Features | macOS (`macos/`) |
|---|---|---|---|
| Session as now; the "Couldn't paste" notice and its kind | `DictationHUD` | `AnywhereDictation`, `Dictations` screen, permission rows | Panel, shortcut, `TextInserter`, permission checks |

## Contract
- api `note_dictation_unpasted(id: String)`: the notice, its title, the words' excerpt (`make_excerpt`) as its body,
  link `dictation:<id>`. `NotificationKind::Dictations`, with its switch in Settings › Notifications.
- `SystemServices`: `accessibility` and `postEvents` permissions, `SystemSettingsPane.accessibility` and
  `.postEvents` links.
- `AppShortcut.Command.dictateAnywhere`, scope `.anywhere`, renamable in Settings › Shortcuts like the others.
- `Client/Platform/TextInserter` protocol: `captureTarget() -> InsertTarget`, `insert(_:into:) async -> InsertOutcome`
  (`.pasted` or `.unpasted(reason)`). Mac implementation in `macos/Platform/Insertion`, a mock for tests and previews.

## Phase 1 — Dictate anywhere
1. **Insertion** (`macos/Platform/Insertion/`):
   - `MacTextInserter.swift`: target capture (frontmost app, AX focused element, editable, secure input), return to
     the start app, ⌘V or typing, the outcome.
   - `Pasteboard.swift`: snapshot and restore, transient markers, lazy offer and read deadline, settle.
   - `KeyPoster.swift`: CGEvent ⌘V with pacing by bundle id; typed text for remote-desktop clients.
2. **Permissions**: Accessibility and post-events in `MacSystemServices`, the same rows (P629: Allowed, Allow, Open
   Settings) wherever permissions show today. The first press of the shortcut without them opens that row instead
   of starting.
3. **Notice** (Rust): `note_dictation_unpasted`, the kind and its Settings switch.
4. **HUD** (`UI/Components/DictationHUD.swift`), settled 2026-12-08 after two failed rounds (a round orb, then a
   re-tuned "pill" Horizon: both squeezed a 600 pt line into a small shape, and dark glass made its bright colours
   clash), from mocks on real glass the owner approved:
   - Pill: a capsule 168 × 32 while listening, narrowing to 120 while the words are worked on, under the menu bar.
   - Glass: the system's `.regular` Liquid Glass, nothing on it, no tint, no forced appearance. Glass and line follow
     the app's appearance together, so the line is always on the ground its colours were made for (ink copper on
     light glass, glowing gold on dark).
   - Line: the composer's own `HorizonView`, untouched, drawn at its own size and scaled 0.28 across and 0.6 up
     (`Layout.dictationHUDLineScale`) so the waves keep their height. No second tuning.
   - Motion: one spring, `Motion.Voice.morph` (0.3 s, bounce 0.15, also Horizon's): the host animates `isUp` with it
     and orders the panel out from the animation's completion; the width follows the phase on it. Reduce Motion
     fades only.
   - Verified in the lab before hand-off: `Roci --dictation-lab [--dark]` (debug builds) plays speak, fail and cancel
     takes on real glass with timed voice levels and prints the HUD's rectangle for `screencapture -R`.
   - Option kept for later: on Macs with a notch, a black island extending the notch with the same line.
5. **Panel and flow**:
   - `macos/App/DictationPanel.swift`: an `NSPanel` (`.nonactivatingPanel`, all Spaces, full-screen auxiliary,
     ignores the mouse) on the screen with the pointer, under the menu bar and clear of the notch.
   - `Features/Voice/AnywhereDictation.swift`: shortcut → capture the target → `start_dictation`; again →
     `stop_dictation(.box)`; Esc → cancel. `DictationEnded(text)` → `insert`; `.unpasted` →
     `note_dictation_unpasted`. `MicBusy` gets the same Switch/Cancel question as the composer.
   - The dictation event handling in `VoiceViewModel` moves to one shared type both use, not a copy.
- **Tests** (`docs/testing.md`): the restore rule as one table (posted? read? clipboard changed since?), pacing by
  bundle id, the notice's kind and link, `AnywhereDictation` on the mock (pasted, each unpasted reason, cancel,
  `MicBusy`).
- **Done:** builds and tests pass. Dictating into TextEdit, Safari, Chrome, Slack, Terminal and a password field
  gives a paste or the right fallback, and the old clipboard comes back every time.

## Phase 2 — the destination frame, then Dictations (P430–P436)
Decided 2026-12-08: every sidebar screen shares one frame (`docs/design-system.md` §7, Destinations), and Dictations is
the first built in it. The old screen's list pane beside a detail pane (P432) is dropped: with the sidebar it made three
columns, and a 1100 pt window left the text about 500 pt. A dictation opens in place instead.

1. **Frame** (`app/Sources/UI`): `DestinationPage` (the column, gutters, groups, scroll fade, loading and failure),
   `PageSectionLabel`, `PageRow`; `Layout.pageColumn` (768, the chat's), `Layout.pageWideColumn` (1040),
   `Layout.pageGroupGap` (32). Previews for each, light and dark.
2. **Dictations** (`Features/Dictations/`):
   - **List** (P430): newest first, under Today, Yesterday, then dates; each row two lines of text and the time of
     day. Up to 500 (`list_dictations`); new dictations appear as they're made.
   - **Search** (P431): the toolbar's field filters the loaded text; "Search dictations", "No dictations match".
   - **Open in place** (P432, P433): a row expands to the full text (selectable), then day · length · model, Copy
     and Delete. ↑↓ move, Return opens or closes, ⌘C copies, Delete asks first; the same in the context menu.
     The cost badge waits for the cost to reach `Dictation` (it isn't stored on the row).
   - **Copy** (P434): `CopyButton`, its check standing for the "Copied" toast.
   - **Delete** (P435): confirm; on failure it comes back with "Couldn’t delete the dictation".
   - **Empty** (P436): "Dictations you make appear here."
3. **Link:** the notice's `dictation:<id>` opens Dictations with that dictation open.
- **Tests:** grouping by day as one table; delete rolls back on failure; the link opens its dictation. Tick P430–P436
  and P628–P629 in `docs/parity.md`.
- **Done:** builds and tests pass. A failed paste's notice opens its dictation.

## Baseline (2026-12-08): done, then frozen
Dictate anywhere stops here; anything past it is new work, not a fix.
1. ⌥⇧D starts, ⌥⇧D stops and pastes, Esc cancels, from any app.
2. Words land at the cursor, or stay on the clipboard and in Dictations with a notice; nothing is lost.
3. The user's clipboard comes back, back-to-back pastes included (Hex's generation guard).
4. No clipped words: Stop keeps a 200–600 ms tail; listening starts at real first audio (above −70 dBFS or 2.5 s).
5. Secure input and missing permissions never paste blindly.
6. The HUD: native glass, the composer's line in miniature, one spring, clean in light and dark.
7. The HUD says when to speak: the line rests dim until the microphone is live.
8. The HUD says what happened: a check once pasted; "Copied · in Dictations" when kept.
9. Tones: macOS's own Tink once the microphone is live, Pop once it has closed after Stop's tail (`NSSound(named:)`,
   played from the system, never copied into the app), so neither is recorded.
10. Live words: with a streaming model, the newest words show in a glass capsule under the pill, settling words dimmer.

Parked, not planned: the notch island, re-homing the HUD across Spaces, pre-roll (needs the microphone always open),
hover controls, Chromium's dropped ⌘V.

Owner's one-time check: TextEdit, Chrome, Slack, Terminal, a password field, two dictations back to back, AirPods,
light and dark, and a Space switch mid-dictation (the HUD should follow).

## Open
- Chromium 155–156 drop ⌘V on a race (Hex `paste/macos/chromium.rs`). Add the typed fallback only if we see it.
