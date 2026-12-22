# 0036. One side pane width, kept on this Mac

Status: accepted, 2026-12-22.

## Context
The side pane had two sets of widths, one for Ask and forms and one for artifacts, so it opened at a different width from page to page. A width the person dragged was lost as soon as the pane closed: SwiftUI's inspector opens at its ideal width each time.

## Decision
- The pane has one set of widths (`Layout.paneMinWidth`, `paneWidth`, `paneMaxWidth`), whatever it shows.
- `SidePane` owns the width. A drag of the divider saves it; every opening reads it back as the inspector's ideal width.
- Only a drag saves. AppKit names the divider in `NSSplitView.didResizeSubviewsNotification` when a person moves it (`PaneDragReader`), so a window resize or the pane's own slide never changes what the person chose.
- The pane never opens wider than the screen leaves beside the sidebar and a page (`Layout.pageMinWidth`). The saved width is kept, for a wider screen.
- Where the window has no room, it grows as the pane opens, as macOS does it.
- The width lives in `UserDefaults`, beside the theme and the dictation overlay's place: how the app looks on this Mac, not a setting Rust owns (ADR 0027).

## Consequences
- An artifact first opens at 400 rather than 560; dragging it wider widens Ask too.
