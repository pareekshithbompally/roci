# Page dock and Ask pane

Status: building, 2026-12-14. Prototype: `docs/plans/page-dock-prototype.html` (approved).

## What

Every document-like page (a Knowledge file, a meeting) ends in **one dock**: a Liquid Glass capsule at the bottom,
centred on the page. Ask opens a **pane split from the window's right edge**. The round floating button and its corner
panels leave these pages.

| Page | Reading | Writing (caret in editable text) |
|---|---|---|
| Knowledge Markdown | Ask | Format tools · Done · Ask |
| Knowledge PDF, other | Ask | — |
| Meeting, any tab | Audio · Ask | Audio (compact) · Format tools · Done · Ask (Notes) |

- **One dock, never two bars.** The dock morphs between reading and writing; the audio piece shrinks while writing.
- **Writing** is a fact of focus, read from the focused editor (`notesDocument`); no page passes it.
- **Format tools** come from `MarkdownCommand`: Table, Aa ▾ (headings), Lists ▾, Colour ▾, ⋯ (inline styles). Short of
  room they fold into the one Aa ▾ menu (`MarkdownFormatMenu`). The menu bar's Format menu and its keys stay; the Notes
  toolbar's Aa goes (the dock is its one home).
- **Side pane**: one trailing inspector, attached by the shell outside the navigation stack (full height, its own part
  of the toolbar). The standard `sidebar.right` toggle ends the toolbar; Ask in the dock toggles it too; New Chat sits
  over it; Esc closes.
- **The pane hosts the page's panels**: Ask, or (meetings) the to-do form. New To-do moves to the meeting's ⋯ menu; a
  row's Edit opens the form in the pane too.
- **The chat is `ShellView.chat(_:)`**: the one `ChatView`, unchanged.
- **Knowledge Markdown is editable**: `DestinationPage { NotesEditor }`, as meeting Notes. Saved through Rust
  (`save_knowledge_text`), which writes the file, refreshes its content hash and re-indexes it (`FileAdded`).

## Code

| Layer | Change |
|---|---|
| core `library.rs`, `library/assets.rs` | `save_file_text(path, text)`; `set_file_hash` marks it pending, like `set_file_pictures` |
| api `library.rs`, ffi `backend.rs` | `save_knowledge_text(path, text)` |
| Client | `saveKnowledgeText(path:text:)` on `BackendClient`, `LocalClient`, `MockClient` |
| Features/Shared | `PendingText`: an edit, the pause, the save chain, the failure (notes and Knowledge share it) |
| Meetings | notes on `PendingText`; dock + pane; New To-do in ⋯ |
| Knowledge | `KnowledgeViewModel` keeps a `PendingText` per open file; `DocumentPage` on the dock + pane |
| Shell | owns the side pane (`sidePane`, its content per page, `isPaneOpen`); `finishWrites` flushes Knowledge text |
| UI kit | `PageDock` (the capsule, its `FormatTools`), `.pageDock(audio:isAsking:)`, `.sidePane(…)` with `PanelBarAction`; `MeetingDock` loses its own glass and gains a compact size; `MarkdownCommand` names its dock groups; `DocumentView` shares `isMarkdown` and `text(of:)`; floating bar mode (`floatingPanels`) removed |
| Tokens | `Layout.paneMinWidth`, `paneWidth`, `paneMaxWidth`; the morph reuses `Motion.standard` |

## Not in this phase

The Knowledge list's Add and the To-dos screen keep their floating button; they move to this system next.

## Phase 2: make it right (2026-12-14)

Phase 1 shipped unverified and broke things. Every item below is closed only after it is checked in the running app
(the build on disk, relaunched), never from tests or reading alone.

### How each check is made

- **State and layout:** the accessibility tree of the running app (what is on screen, where, what a point hits).
- **Behaviour:** a synthetic click or key at the control's own position (CGEvent), then the tree and a window capture.
- **Motion:** a 3 s recording of the window (`screencapture -v -V3`), cut into frames (`ffmpeg`), read frame by frame:
  nothing may move, grow or fade unless the person caused it.

### Issues

| # | Issue | Cause | Status |
|---|---|---|---|
| 1 | Ask in Knowledge doesn't respond | Not proven. A: while writing, a click on Ask ends the writing, the dock shrinks, and Ask moves from under the pointer before the click lands. B: the text view (AppKit) under the dock's glass takes the click | to prove, then fix |
| 2 | No outline rail in chat | unknown; width rules out (1020 pt shown, 760 needed) | to find |
| 3 | Pages jitter on open: the dock grows from Ask to full; meeting to chat, meeting to meeting | the dock showed before the page knew its contents; navigation animated the dock and pane | fix built, unchecked |
| 4 | Tall gap at the top of chat | the edge fade hid a toolbar-high band | fix built, unchecked |
| 5 | Side pane: Find over the chat, no collapse | inspector inside the navigation stack | shell-owned pane + `sidebar.right` toggle built, unchecked |
| 6 | Rail hover: crossfade | | scale out of the ticks built, unchecked |
| 7 | Table shows source on insert | caret left inside the table | caret below built, unchecked |
| 8 | Dock icons copper | borderless buttons take the accent | text colour built, unchecked |

### Order

1. Prove and fix 1 and 2 (causes first, shown to the user before any fix).
2. Check 3–8 one by one with the method above; anything that fails goes back to its cause.
3. Review the whole diff against the rules (kit only, one owner, no literals, one-line comments), then report each
   item with its evidence (frames, captures, tree output).

### Phase 2 findings (measured in a hidden harness: the real shell on mock data, SwiftUI's fault log)

| Fault | Cause | Fix | After |
|---|---|---|---|
| `NavigationAuthority bound path … multiple times per frame` on opening a file; the page then froze (Ask dead, sidebar ignored) | the inspector attached to the navigation stack | `sidePane` on the split view | 0 faults; every page appears |
| `Bound preference OutlineAnchors … multiple times per frame` in chat | a position reader on every heading in a lazy stack | headings report crossing into/out of view (`onScrollVisibilityChange`) | 0 faults; rail drawn in chat |
| pane getters created meeting models while drawing | `meetingModel(id:)` in getters | read-only `shownMeeting` | — |

Toolbar search stays at the window's trailing edge with the pane open (macOS 26 places it there, as Finder does); with
the pane on the split view it folds to a search button.
