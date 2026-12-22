# 0036. One side pane width, kept on this Mac

Status: accepted, 2026-12-22.

## Context
The side pane had two sets of widths, one for Ask and forms and one for artifacts, so it opened at a different width from page to page. A width the person dragged was lost as soon as the pane closed: SwiftUI's inspector opens at its ideal width each time.

## Decision
- The pane has one set of widths (`Layout.paneMinWidth`, `paneWidth`, `paneMaxWidth`), whatever it shows.
- `SidePane` owns the width. A drag of the divider saves it; every opening reads it back as the inspector's ideal width.
- SwiftUI reports the width (`onGeometryChange` on the pane's content), and it is saved while the pane shows. A window resize and the slide don't change it (measured), so only a drag does.
- Apple says macOS keeps a dragged inspector's width across launches (WWDC23, session 10161). On macOS 27.3 it doesn't, on the split view, its detail or a stack in it (measured), so Roci keeps it. Should macOS come to do so, this goes.
- macOS lets a shut inspector be dragged open from the window's edge, on any page. The page's pane then opens; a page with none refuses, and the redraw shuts it before it is seen (measured).
- The pane never opens wider than the screen leaves beside the sidebar at its widest and a page (`Layout.pageMinWidth`). The saved width is kept, for a wider screen.
- Where the window has no room, it grows as the pane opens, as macOS does it.
- The width lives in `UserDefaults`, beside the theme and the dictation overlay's place: how the app looks on this Mac, not a setting Rust owns (ADR 0027).

## Consequences
- An artifact first opens at 400 rather than 560; dragging it wider widens Ask too.
