# 0036. One side pane: one width to open at, dragged and remembered

Status: accepted, 2026-12-22; reworked 2026-12-23.

## Context
The side pane opened at a different width from page to page. The first fix gave every pane one dragged width and a fixed limit, so a large artifact could not be read.

## Decision
- `PaneWidth` is the one rule, passed to SwiftUI's `inspectorColumnWidth`. No screen sets a width.
- Every pane opens at a third of the window (`Layout.paneShare`), held between 320 and 480 (`paneWidths`), and drags from 320.
- The page beside it keeps its room: a quarter of the window for an artifact's chat (`artifactChatShare`), 568 for any other page, so its dock stays whole (`pageMinWidth`, measured). The sidebar comes out of the pane's share.
- `SidePane` keeps the dragged width in `UserDefaults`: how the app looks on this Mac, not a setting Rust owns (ADR 0027). Ask and forms share one; an artifact, a page to read, has its own. A smaller window only holds it narrower. macOS 27.3 doesn't keep it itself (measured).
- A form in the pane is a `PaneForm`: its fields fade under the pane's title as every page's do.
- The limit must be real. With none, macOS stops the app; with one too large, a drag can make the window thousands of points wide (both measured).
- macOS lets a shut inspector be dragged open from the window's edge, on any page. The page's pane then opens; a page with none refuses, and the redraw shuts it before it is seen (measured).

## Consequences
- Hiding the sidebar gives the pane its room. In the smallest window (900) Ask and forms can't be dragged: there is none to give.
