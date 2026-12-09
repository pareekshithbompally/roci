# Design v2: lists on the native containers (`Table`, Reminders' `List`), one thin shared `PageTable`

Status: superseded 2026-12-10 by `docs/plans/details-popover-mock.html`: the screens keep their rows; only inline expansion goes. Mock: `docs/plans/list-row-mock.html`. v1 (a custom `ListRow`) was
rejected: it rebuilt what SwiftUI's `Table` and `List` already give natively.

## The flaw this fixes
- The app draws its own rows (`ColumnRow`, `PageRow`, `AudioRow`).
- Every screen handles its own selection and keys (To-dos, Dictations, Gallery, Knowledge, Search).
- Rows open in place with loose action icons under a cut-off title.

All of this rebuilds `Table` and `List`, worse than they already work.

## What the system gives, used as is
Through SwiftUI's `Table`:
- sortable columns (`sortOrder`), resizable;
- columns the user hides from the header's right-click (`TableColumnCustomization`, remembered);
- day `Section`s;
- multi-select with ⌘ and ⇧;
- type-to-select;
- one menu for the selection, with double-click and Return as its primary action
  (`contextMenu(forSelectionType:menu:primaryAction:)`);
- Delete and copy through the Edit menu and the keys (`onDeleteCommand`, `onCopyCommand`);
- VoiceOver;
- on iPhone, the first column only (the system collapses it).

## Patterns
| Screen | Container | Opening an item |
|---|---|---|
| Knowledge | `PageTable`: Name (icon), Kind, Pages, Added, State | double-click or Return opens the document page |
| Dictations | `PageTable`: Words, Length, Model, Time, with a detail pane | the selection's full words, facts and Copy in the pane under the table (Mail's classic layout) |
| Gallery Audio | `PageTable`: Words (status glyph), Length, Time, with a detail pane | the pane: full words, source and voice, the kit's player; Space plays |
| Search results | `PageTable`: Title, Kind, Date | double-click or Return opens it |
| To-dos | Reminders' own pattern: a `List` of rows with the circle and the title edited in place, wrapping | ⓘ on the selected row opens its details (due, remind me, owner, meeting) in a popover |

No screen draws buttons under a row. Per-item actions are in the selection's menu and on the keys. Delete asks
first, names how many ("Delete 2 Files…"), and is never a standing red icon.

## The shared piece: `PageTable`
A thin wrapper over `Table`. It adds only the app's page:
- the subtitle count;
- loading, empty, no match and failure as `EmptyState`;
- paging near the end;
- day groups as `Section`s;
- an optional `.detail { }` pane under the table.

Rows, keys, selection, sorting and menus stay `Table`'s.

```swift
PageTable(model.days, selection: $model.selection, sortOrder: $model.sort, columns: $model.columns,
          phase: model.phase, empty: empty) {
    TableColumn("Name", value: \.name) { file in Label { Text(file.name) } icon: { FileTypeIcon(file) } }
    TableColumn("Kind", value: \.kind)
    TableColumn("Pages") { Text($0.pages, format: .number) }.alignment(.trailing)
    TableColumn("Added", value: \.addedAt) { Text($0.addedAt, format: .dateTime.hour().minute()) }
}
.contextMenu(forSelectionType: KnowledgeFile.ID.self) { ids in FileMenu(ids) } primaryAction: { open($0) }
.onDeleteCommand { model.askDelete() }
.onCopyCommand { model.copySelection() }
.detail { DictationDetail(model.selected) }   // off when absent
```

"Toggled off" is native at both levels. The user hides a column from the header menu, and that's remembered. The
screen simply omits a column or the `.detail` pane.

## Replaces
- `ColumnList`, `ListColumns`, `ColumnRow`, `PageRow` and `AudioRow` become `PageTable` and `Table`.
- The per-screen selection and key handling goes.
- The design system's §5 and §7 row rules are rewritten to this.

## Order
1. Kit: `PageTable`, its states and detail pane, with previews and snapshots.
2. Knowledge, then Dictations, Gallery Audio, Search, and To-dos (Reminders' list): one screen at a time, each
   deleting its own selection, keys and row code.
3. Design-system text; remove the old row components.
