# Plan: Dictate anywhere — glass orb, global shortcut, paste into the active app, Dictations

Status: draft 2026-12-08, awaiting approval. Builds on `docs/plans/dictation.md` (session, Horizon, voice pill: done).
Parity: P430–P436 (Dictations), P628–P629 (Accessibility row). Out of scope: hold-to-talk, Paste last dictation, iOS.

## What the user gets
Press the shortcut in any app. A round glass orb appears under the menu bar with the Horizon line moving to your voice.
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
- **No literals.** Timings live once in the inserter's constants (Hex's values as the starting point), the orb's size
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
| Session as now; the "Couldn't paste" notice and its kind | `DictationOrb` | `AnywhereDictation`, `Dictations` screen, permission rows | Panel, shortcut, `TextInserter`, permission checks |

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
4. **Orb** (`UI/Components/DictationOrb.swift`): Horizon in circular glass; stages starting, recording, transcribing,
   failed; appear and leave on `Motion.Voice`; Reduce Motion fades only. `Layout.dictationOrb` in `UI/Theme`.
   Previews per stage, light and dark, over text so the glass shows.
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

## Phase 2 — Dictations (P430–P436)
- Sidebar destination Dictations (the one P010 item it needs) and `Features/Dictations/`:
  - **List** (P430): newest first, under Today, Yesterday, then dates; each row the text and time of day. Up to 500
    (`list_dictations`).
  - **Search** (P431): filters the loaded text; "Search dictations", "No dictations match".
  - **Layout** (P432): the list beside the selected dictation, newest selected by default.
  - **Detail** (P433): time as the title, day and length, model badge and cost badge, the full text, selectable.
  - **Copy** (P434): rich text, with a "Copied" toast.
  - **Delete** (P435): confirm; on failure it rolls back with "Couldn't delete the dictation".
  - **Empty** (P436): "Dictations you make appear here."
- The `dictation:<id>` link (the notice's click) opens Dictations with that one selected.
- Existing components only (`Row`, list, toast, confirm); the look matches the other destinations.
- **Tests:** grouping by day as one table, delete rollback, the link selecting its dictation. Tick P430–P436 and
  P628–P629 in `docs/parity.md`.
- **Done:** builds and tests pass. A failed paste's notice opens its dictation.

## Open
- Chromium 155–156 drop ⌘V on a race (Hex `paste/macos/chromium.rs`). Add the typed fallback only if we see it.
