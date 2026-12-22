# 0036. One side pane width, and an artifact's to drag

Status: accepted, 2026-12-22; reworked 2026-12-23.

## Context
The side pane opened at a different width from page to page. The first fix gave every pane one dragged width and a fixed limit, so a large artifact could not be read.

## Decision
- `PaneWidth` is the one rule, passed to SwiftUI's `inspectorColumnWidth`. No screen sets a width.
- Ask and forms have one width: a third of the window (`Layout.paneShare`), held between 320 and 480 (`paneWidths`). It follows the window and is not dragged.
- A chat's artifact opens at that same width and drags up to three quarters of the window (`artifactPaneMaxShare`), less the sidebar while it shows, so the chat always keeps the last quarter.
- `SidePane` keeps the artifact's dragged width in `UserDefaults`: how the app looks on this Mac, not a setting Rust owns (ADR 0027). A smaller window only holds it narrower. macOS 27.3 doesn't keep it itself (measured).
- The limit must be real. With none, macOS stops the app; with one too large, a drag can make the window thousands of points wide (both measured).
- macOS lets a shut inspector be dragged open from the window's edge, on any page. The page's pane then opens; a page with none refuses, and the redraw shuts it before it is seen (measured).

## Consequences
- With the sidebar showing, an artifact's widest is less than three quarters; hiding the sidebar gives it the rest.
