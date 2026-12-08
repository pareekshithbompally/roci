# Plan: one list page layout everywhere; Ask in its own window

Status: approved 2026-12-09 (mock v3). All of this is Swift; nothing changes in Rust.

## The decisions
- **One list page layout** for every list screen, Knowledge and Dictations now and any later list:
  - Full width, with the same page margins. No narrow centred column, and no list-detail split.
  - A header line: the count on the left, then the main action (if any), then a ⋯ menu.
  - Rows show the name on the left and the facts in aligned columns that fill the width.
  - Day groups.
- **Knowledge:**
  - Columns: Name (with `FileTypeIcon`), Kind, Pages, Added, State.
  - "+ Add files" is the main action. The ⋯ menu is Show: All / Documents / Notes, driven by the existing Scope enum.
  - Only search stays in the toolbar.
  - A click opens the drill-down document page, as it does now.
- **Dictations:**
  - Columns: Words, Length, Model (`ModelBadge`), Time.
  - A click expands the row in place (full words, Copy, Delete).
  - Search, paging and the model badge are kept.
- **Drill-down:**
  - The document is full width.
  - Ask is a floating "Ask" button with the Roci glyph at the bottom right. It never turns into ✕.
  - Toolbar: Back, Open with app, Show in Finder, Delete.
- **Ask:**
  - Opens in its own macOS window (one per document) holding the existing chat view, with the chat page's background.
  - Pressing Ask again brings that document's window to the front. The window's title is "Ask · <file name>".
  - No inspector, no sidebar, no overlay.
  - The chat starts through `ShellViewModel.startAsk(about:)`.

## Shared pieces (UI kit, built once)
| Piece | What |
|---|---|
| `FileTypeIcon(name:size:)` | Port of `legacy/web/src/shared/ui/file-type-icon.tsx`. The `--file-*` colours become Palette roles; the extension → label/tone table lives in Theme |
| `ListPage` header | Count, main action, ⋯ menu (native `Menu`); words passed in |
| `ListColumns` row | A leading glyph, the name, and trailing fact columns. Column widths are Layout values and are aligned through every row and the column header line |
| `FloatingAction` | The floating labelled button at the page's bottom right, with its Theme values |

`PhasedList`, `ListPhase`, paging, `HighlightedText` and `ModelBadge` are reused as they are.

## Done when
- Knowledge and Dictations use the same page header and column row. Every file row has a `FileTypeIcon`.
- Ask opens a separate window. There is no inspector code left in `DocumentPage`.
- The existing Knowledge and Dictations VM tests pass; new previews are recorded; existing snapshots are unchanged except Knowledge and Dictations.
- The lint passes. One `scripts/build-macos.sh`, only when no other build is running. A commit by path.

## Stop rules
- At most 2 fix attempts per item, then mark it blocked and move on.
- Stop when everything is done or blocked.
- No Rust changes and no unlisted refactors. No git, except read-only status and diff. Agents don't run `build-macos.sh`.
