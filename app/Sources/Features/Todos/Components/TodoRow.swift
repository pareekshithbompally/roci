import Client
import SwiftUI
import UI

/// One to-do on a list: the tick, the to-do, due, meeting (or owner), reminder; open, its Remind me, Edit and Delete.
struct TodoRow: View {
    let item: TodoItem
    let columns: ListColumns
    /// A meeting's own list shows the owner in the meeting's place.
    let showsOwner: Bool
    let isSelected: Bool
    let isOpen: Bool
    let reminderChoices: [(title: String, at: Date)]
    let onDone: (Bool) -> Void
    let onRemind: (Date?) -> Void
    let onEdit: () -> Void
    let onDelete: () -> Void

    var body: some View {
        ColumnRow(item.text, columns: columns, isSelected: isSelected, isExpanded: isOpen) {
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
        } expanded: {
            HStack(spacing: Spacing.medium) {
                if !item.completed { remindMenu }
                if !item.completed { IconButton("pencil", help: TodosCopy.edit, action: onEdit) }
                IconButton("trash", help: TodosCopy.delete, tone: .destructive, action: onDelete)
            }
        }
        .opacity(item.completed ? Palette.hoverDim : 1)
        .contextMenu {
            Button(item.completed ? TodosCopy.show(.open) : TodosCopy.done) { onDone(!item.completed) }
            if !item.completed {
                Button(TodosCopy.edit, action: onEdit)
                Menu(TodosCopy.remindMe) { reminderItems }
            }
            Divider()
            Button(TodosCopy.delete, role: .destructive, action: onDelete)
        }
    }

    /// Remind me, as a native menu of times.
    private var remindMenu: some View {
        Menu {
            reminderItems
        } label: {
            Label(TodosCopy.remindMe, systemImage: item.reminder == nil ? "bell" : "bell.fill")
        }
        .menuStyle(.button)
        .buttonStyle(.bordered)
        .controlSize(.small)
        .fixedSize()
    }

    @ViewBuilder private var reminderItems: some View {
        ForEach(reminderChoices, id: \.title) { choice in
            Button(choice.title) { onRemind(choice.at) }
        }
        if item.reminder != nil {
            Divider()
            Button(TodosCopy.removeReminder, role: .destructive) { onRemind(nil) }
        }
        Divider()
        Button(TodosCopy.edit + "…", action: onEdit)
    }
}
