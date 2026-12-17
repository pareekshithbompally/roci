import Client
import SwiftUI
import UI

/// One to-do on a list: the tick, the to-do, `TodoList.columns`' facts, and its ⓘ; right-click for its actions.
struct TodoRow: View {
    let item: TodoItem
    let columns: ListColumns
    /// A meeting's own list shows the owner in place of the meeting and the reminder.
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
            if showsOwner {
                Text(item.owner ?? "")
            } else {
                Text(item.meetingTitle ?? "")
                if item.reminder != nil && !item.completed {
                    Label(TodosCopy.reminder(item), systemImage: "bell.fill").labelStyle(.titleAndIcon)
                } else {
                    Text(verbatim: "")
                }
            }
        }
        .opacity(item.completed ? Palette.hoverDim : 1)
        .contextMenu { actions }
    }
}

/// A to-do's actions, the same in its context menu and its details popover; Delete last (it asks first).
struct TodoActions: View {
    let item: TodoItem
    let reminderChoices: [(title: String, at: Date)]
    let onDone: (Bool) -> Void
    let onEdit: () -> Void
    let onRemind: (Date?) -> Void
    /// Opens the meeting it came from; nil when there is none to open.
    let onOpenMeeting: (() -> Void)?
    /// Whose it is, when Roci knows them.
    let owner: Entity?
    let onOpenOwner: (String) -> Void
    let onDelete: () -> Void

    var body: some View {
        ItemAction(
            item.completed ? TodosCopy.markNotDone : TodosCopy.markDone,
            systemImage: item.completed ? "arrow.uturn.backward.circle" : "checkmark.circle"
        ) { onDone(!item.completed) }
        if !item.completed {
            ItemAction(TodosCopy.editEllipsis, systemImage: "pencil", action: onEdit)
            Menu {
                TodoRemindItems(item: item, choices: reminderChoices, onRemind: onRemind)
            } label: {
                Label(TodosCopy.remindMe, systemImage: item.reminder == nil ? "bell" : "bell.fill")
            }
            .tint(Palette.primaryText)
            .fixedSize()
            .help(TodosCopy.remindMe)
        }
        if let onOpenMeeting {
            ItemAction(SharedCopy.openMeeting, systemImage: "arrow.up.forward", action: onOpenMeeting)
        }
        if let owner {
            ItemAction(PeopleCopy.openEntity(owner), systemImage: SessionSymbol.of(owner)) { onOpenOwner(owner.id) }
        }
        DeleteAction(action: onDelete)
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
