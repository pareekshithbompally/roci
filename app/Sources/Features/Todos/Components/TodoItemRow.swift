import Client
import SwiftUI
import UI

/// One to-do wired to its list: `TodoRow` with the list's actions (tick, remind, edit, delete) and its details popover.
struct TodoItemRow: View {
    let item: TodoItem
    let model: TodosViewModel
    let columns: ListColumns
    var isSelected = false

    var body: some View {
        TodoRow(
            item: item, columns: columns, showsOwner: model.meetingId != nil, isSelected: isSelected,
            reminderChoices: model.reminderChoices(for: item),
            onDone: { done in Task { await model.setDone(item, done) } },
            onRemind: remind,
            onInfo: { model.toggleDetails(item.id) },
            onEdit: { model.startEdit(item) },
            onDelete: { model.deleting = item }
        )
        .detailsPopover(isPresented: model.selection.details(of: item.id, close: model.closeDetails)) {
            DetailsPopover(title: item.text, facts: TodosCopy.facts(item, showsOwner: model.meetingId != nil)) {
                if !item.completed {
                    Menu {
                        TodoRemindItems(item: item, choices: model.reminderChoices(for: item), onRemind: remind)
                    } label: {
                        Label(TodosCopy.remindMe, systemImage: item.reminder == nil ? "bell" : "bell.fill")
                    }
                    .fixedSize()
                    Button(TodosCopy.editEllipsis) { model.startEdit(item) }
                }
            }
        }
    }

    private func remind(_ at: Date?) {
        Task { await model.remind(item, at: at) }
    }
}
