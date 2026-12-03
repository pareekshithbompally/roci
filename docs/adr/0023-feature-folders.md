# 0023. Feature folders beyond the conventions' list

Status: accepted, 2026-12-03

## Context
`docs/conventions.md` lists the features Chat, Meetings, Knowledge, Library, Memories, Models, Settings and
Onboarding. The old app also has a window shell (sidebar, history, activity), a search palette, a to-do list, a
calendar view and dictations (`docs/parity.md`), and each is a screen of its own with its own view model.

## Decision
- `Features/` also holds `Shell/` (the main window, sidebar, history and routing), `Search/` (the ⌘K palette),
  `Todos/`, `Calendar/` and `Dictations/`, each laid out like the others (`<Feature>View`, `<Feature>ViewModel`,
  `Components/`).
- Settings is the app's Settings scene (⌘,), a window of its own with a sidebar of panes, as on macOS. Memories and
  Models are screens of their own that Settings panes show.

## Consequences
The conventions name these folders. A new screen of the same weight gets a folder the same way, by ADR.
