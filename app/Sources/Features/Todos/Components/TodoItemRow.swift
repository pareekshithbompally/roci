import Client
import SwiftUI
import UI

/// One to-do wired to its list: `TodoRow` with the list's actions (tick, remind, edit, delete), for any list of them.
struct TodoItemRow: View {
    let item: TodoItem
    let model: TodosViewModel
    let columns: ListColumns
    var isSelected = false
    var isOpen = false

    var body: some View {
        TodoRow(
            item: item, columns: columns, showsOwner: model.meetingId != nil, isSelected: isSelected, isOpen: isOpen,
            reminderChoices: model.reminderChoices(for: item),
            onDone: { done in Task { await model.setDone(item, done) } },
            onRemind: { at in Task { await model.remind(item, at: at) } },
            onEdit: { model.startEdit(item) },
            onDelete: { model.deleting = item }
        )
    }
}
