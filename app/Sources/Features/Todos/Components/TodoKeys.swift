import Client
import SwiftUI
import UI

/// A to-do list's keys: ↑↓ move, Space ticks, Return shows its details, Delete asks first.
struct TodoKeys: ViewModifier {
    let model: TodosViewModel

    func body(content: Content) -> some View {
        content.listKeys(
            model.selected, move: model.move, open: { _ in model.toggleSelectedDetails() },
            space: { todo in Task { await model.setDone(todo, !todo.completed) } }, delete: { model.deleting = $0 }
        )
    }
}
