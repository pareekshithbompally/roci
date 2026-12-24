# 0039. Text with an action is drawn on the system text view

Status: accepted, 2026-12-24.

## Context
Correct Name starts at the wrong word: right-click it in the transcript or summary. SwiftUI's selectable text can't do
that (macOS 27.3, measured): a right-click doesn't select the word, `contextMenu` on it is ignored, and nothing public
adds to its menu or says what is selected. `NSTextView` selects the word before its delegate is asked for the menu, and
keeps two words already selected.

## Decision
- `textAction` puts one action in the environment. Where there is one, `MarkdownView` and `HighlightedText` draw their
  settled text in `ProseText`, a read-only `NSTextView` (TextKit 2). Everywhere else, chat included, they stay SwiftUI's.
- The kit owns the view, the menu and the popover; a screen gives a title and what opens. The Mac's own items stay.
- A line with a formula, a table and a code block stay SwiftUI's, without the action.

## Consequences
- Lines wrap and space the same (measured). Scrolling 600 turns costs about 8 ms a step rather than 4, so only a page
  that needs the action pays it.
- One text is one selection, as before: a selection doesn't run across turns.
