# Design: `ListRow`, one row for every list

Status: design for approval, 2026-12-10. Mock: `docs/plans/list-row-mock.html`.

## Why
- Four screens build rows from three kit pieces (`ColumnRow`, `PageRow`, `AudioRow`).
- Five screens repeat their own ↑↓, Return, Delete and ⌘C handling.
- The design system tells rows to put their actions in the row as icons, "the destructive one always red". So
  every list that opens a row in place shows loose controls under a cut-off title: To-dos, Dictations, and Gallery
  Audio until today.

## The rule (replaces design-system §5's row actions and §7's "per-item actions open in the row")
A row is content. Its main control is at the leading edge, its facts on the right, and its actions are in one ⋯
menu (on hover and selection), the same menu on right-click, and the keys. Opening a row shows more of the item,
never a toolbar. Delete is only in the menu and on the Delete key, and it always asks first. This is how Mail,
Reminders and Finder do it.

## Anatomy
```
┌─────────────────────────────────────────────────────────────────────────────────────────┐
│ [leading]  Title, up to `lines` lines, matched words strong     fact   fact   fact   ⋯  │
│            detail line (secondary, one line)                                            │
│            ───────── progress (when given) ─────────                                    │
│            open content (when open): the whole title, then facts as labelled rows, then │
│            the item's own content (a player, a notes excerpt)                           │
└─────────────────────────────────────────────────────────────────────────────────────────┘
```
States: rest, hover (`Palette.fill`), selected (`Palette.pressed`), open (selected and expanded), dimmed (done).
Every size, colour and line count comes from tokens.

## API
Each part is off until it's given: a modifier on the row turns it on. Generic slots, no type erasure. It reads
like SwiftUI's own `Label`, `Toggle` and `List`.

```swift
ListRow(todo.text)                                   // the one required part: its title
    .leading { CheckCircle(isOn: todo.completed, action: toggle) }
    .detail(todo.meetingTitle)                       // nil: no detail line
    .lines(2)                                        // closed title lines (default 1); open shows all
    .highlighting(hit.ranges)                        // a search's matched words in the title
    .facts { Text(due); Text(owner) }                // the list's columns, in `ListColumns` order
    .progress(playback.fraction)                     // nil: no line (a recording while it plays)
    .dimmed(todo.completed)                          // done or past: secondary text, struck through by role
    .actions {                                       // ⋯ and right-click: one menu, native Menu items
        RemindMenu(todo)
        Button("Edit…", action: edit).keyboardShortcut("e")
        Divider()
        Button("Delete…", role: .destructive, action: delete)
    }
    .open(isOpen) {                                  // what opening adds under the title
        ListRowFacts {                               // labelled rows: label left, value right
            ListRowFact("Meeting", todo.meetingTitle)
            ListRowFact("Due", due)
        }
    }
```

- `ListRow` is `ListRow<Leading, Facts, Actions, Open>`. Each modifier returns the row with that slot filled
  (`EmptyView` until then), so an unused part costs nothing and can't be half-configured.
- `ListRowFacts` and `ListRowFact` are the open row's labelled facts. They use the same right-edge layout as the
  facts popover.
- Rows never handle keys or selection themselves. The list does that.

## The list owns selection and keys: `ListPage`
```swift
ListPage(count: …, columns: columns, phase: …, empty: …, noMatch: …,
         selection: $model.selectedId, open: $model.openId) {
    ForEach(model.days) { day in PageGroup(day.title) { ForEach(day.items) { row($0) } } }
}
.onDeleteCommand { model.askDelete() }       // native: the Delete key and Edit › Delete
.onCopyCommand { … }                         // native: ⌘C
.onPlayCommand { model.playSelected() }      // Space, where a list plays
```
- ↑↓ move the selection. Return opens and closes. Click selects, and a second click opens. All of this lives once,
  in `ListPage`, and the five screens drop their own handling.
- Delete and copy use SwiftUI's native command modifiers (`onDeleteCommand`, `onCopyCommand`), so the Edit menu
  and the keys agree.

## What each screen becomes
| Screen | Leading | Detail | Facts | Open | Actions |
|---|---|---|---|---|---|
| To-dos | tick | meeting | due, owner, reminder bell | full text; Meeting, Due, Reminder, Owner | Remind Me ▸, Edit… ⌘E, Open Meeting, Delete… |
| Dictations | none | none | length, model, time | full words | Copy, Delete… |
| Gallery Audio | play | none | length, time (progress while playing) | 4 lines, player, source | Copy Text, Open Chat, file actions, Delete… |
| Knowledge | file icon | none | kind, pages, added, state | (opens the document page) | Open, Show in Finder, Delete… |
| Search results | kind icon | excerpt | date | none | Open |

## Replaces
- `ColumnRow`, `PageRow` and `AudioRow` become `ListRow`. `ColumnList` keeps the column titles and states.
- The per-screen `onKeyPress` blocks in To-dos, Dictations, Gallery, Knowledge and Search go.
- Design-system lines changed: §5's `IconButton` tones ("a row's actions are icons; the destructive one is always
  red"); §7's "per-item actions open in the row in place"; and what an open row shows.

## Order
1. Kit: `ListRow`, `ListRowFacts`, `ListPage` selection and keys; previews of every part on and off; snapshots.
2. Move To-dos, Dictations, Gallery Audio, Knowledge and Search onto it, one at a time. Each screen loses code.
3. Design-system text; remove the three old row components.
