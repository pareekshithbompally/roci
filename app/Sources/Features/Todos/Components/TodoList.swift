import Client
import SwiftUI
import UI

/// To-dos in Rust's sections: the rows of the To-dos screen and of a meeting page's To-dos tab.
struct TodoList: View {
    @Bindable var model: TodosViewModel

    /// The columns: due, then the meeting (the To-dos screen) or the owner (a meeting's own list), then the reminder.
    static func columns(showsOwner: Bool) -> ListColumns {
        ListColumns(
            name: TodosCopy.todoColumn, hasGlyph: true,
            columns: [
                .init(TodosCopy.dueColumn, width: Layout.listColumnWide),
                .init(showsOwner ? TodosCopy.ownerColumn : TodosCopy.meetingColumn, width: Layout.listColumnBadge),
                .init(TodosCopy.reminderColumn, width: Layout.listColumnWide, alignment: .trailing),
            ])
    }

    /// What an empty list says: on a meeting page, where its to-dos come from; on To-dos, all of them.
    static func empty(meeting: Bool) -> ListNote {
        meeting
            ? ListNote(TodosCopy.noMeetingTodos, systemImage: "checklist", message: TodosCopy.meetingTodosEmpty)
            : ListNote(TodosCopy.noTodos, systemImage: "checklist", message: TodosCopy.empty)
    }

    static let noMatch = ListNote(TodosCopy.noMatch, systemImage: "magnifyingglass")

    var body: some View {
        ForEach(model.groups) { group in
            PageGroup(TodosCopy.section(group.section)) {
                ForEach(group.items) { row($0) }
            }
        }
    }

    private func row(_ item: TodoItem) -> some View {
        TodoItemRow(
            item: item, model: model, columns: Self.columns(showsOwner: model.meetingId != nil),
            isSelected: model.selection.selectedId == item.id
        )
        .onTapGesture(count: 2) { model.toggleDetails(item.id) }
        .onTapGesture { model.select(item.id) }
        .accessibilityAddTraits(.isButton)
    }
}
