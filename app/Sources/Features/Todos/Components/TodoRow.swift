import Client
import SwiftUI
import UI

/// One to-do on a list: the tick, the to-do, due, meeting (or owner), reminder, and its ⓘ; right-click for its actions.
struct TodoRow: View {
    let item: TodoItem
    let columns: ListColumns
    /// A meeting's own list shows the owner in the meeting's place.
    let showsOwner: Bool
    let isSelected: Bool
    let onDone: (Bool) -> Void
    let details: RowDetails
    let actions: TodoActions

    var body: some View {
        ColumnRow(item.text, columns: columns, isSelected: isSelected, details: details) {
            CheckCircle(isOn: item.completed, label: TodosCopy.done) { onDone(!item.completed) }
        } cells: {
            Text(TodosCopy.due(item))
                .foregroundStyle(item.section == .overdue ? Palette.failure : Palette.secondaryText)
            Text((showsOwner ? item.owner : item.meetingTitle) ?? "")
            if item.reminder != nil && !item.completed {
                Label(TodosCopy.reminder(item), systemImage: "bell.fill").labelStyle(.titleAndIcon)
            } else {
                Text(verbatim: "")
            }
        }
        .opacity(item.completed ? Palette.hoverDim : 1)
        .contextMenu { actions }
    }
}

/// A to-do's actions, the same in its context menu and its details popover: Mark as Done, Edit, Remind Me, then Delete
/// (it asks first).
struct TodoActions: View {
    let item: TodoItem
    let reminderChoices: [(title: String, at: Date)]
    let onDone: (Bool) -> Void
    let onEdit: () -> Void
    let onRemind: (Date?) -> Void
    let onDelete: () -> Void

    var body: some View {
        Button(item.completed ? TodosCopy.markNotDone : TodosCopy.markDone) { onDone(!item.completed) }
        if !item.completed {
            Button(TodosCopy.editEllipsis, action: onEdit)
            Menu {
                TodoRemindItems(item: item, choices: reminderChoices, onRemind: onRemind)
            } label: {
                Label(TodosCopy.remindMe, systemImage: item.reminder == nil ? "bell" : "bell.fill")
            }
            .fixedSize()
        }
        Button(SharedCopy.deleteEllipsis, role: .destructive, action: onDelete)
    }
}

/// Remind Me's items, the same in the right-click menu and the details popover: the offered times, and Remove.
struct TodoRemindItems: View {
    let item: TodoItem
    let choices: [(title: String, at: Date)]
    let onRemind: (Date?) -> Void

    var body: some View {
        ForEach(choices, id: \.title) { choice in
            Button(choice.title) { onRemind(choice.at) }
        }
        if item.reminder != nil {
            Divider()
            Button(TodosCopy.removeReminder, role: .destructive) { onRemind(nil) }
        }
    }
}
