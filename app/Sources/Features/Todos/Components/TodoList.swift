import Client
import SwiftUI
import UI

/// To-dos in Rust's sections: the rows of the To-dos screen and of a meeting page's To-dos tab.
struct TodoList: View {
    @Bindable var model: TodosViewModel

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
                ForEach(group.items) { TodoItemRow(item: $0, model: model, hasKeys: true) }
            }
        }
    }
}
