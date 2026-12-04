# 0023. Feature folders beyond the conventions' list

Status: accepted, 2026-12-03. Corrected 2026-12-05 (where Settings lives, below).

## Context
`docs/conventions.md` lists the features Chat, Meetings, Knowledge, Library, Memories, Models, Settings and
Onboarding. The old app also has a window shell (sidebar, history, activity), a search palette, a to-do list, a
calendar view and dictations (`docs/parity.md`), and each is a screen of its own with its own view model.

## Decision
- `Features/` also holds `Shell/` (the main window, sidebar, history and routing), `Search/` (the ⌘K palette),
  `Todos/`, `Calendar/` and `Dictations/`, each laid out like the others (`<Feature>View`, `<Feature>ViewModel`,
  `Components/`).
- Settings lives in the main window (corrected 2026-12-05): ⌘, opens it there, the sidebar swaps to Back to App and the
  panes in their groups, and the pane fills the detail (`docs/design-system.md` §7). Memories and Models are screens of
  their own that Settings panes show.

## Consequences
The conventions name these folders. A new screen of the same weight gets a folder the same way, by ADR.

## Corrected 2026-12-05
This ADR first said Settings was the app's Settings scene, a window of its own. The app was built with Settings in the
main window, as the old app had it and as `docs/design-system.md` §7 describes; the Decision now says so. No folder
changes.
