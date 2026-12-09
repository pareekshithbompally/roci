import Client
import SwiftUI
import UI

/// Delete's confirmation for a to-do list (its rows' Delete and the Delete key).
struct TodoDeleteConfirmation: ViewModifier {
    @Bindable var model: TodosViewModel

    func body(content: Content) -> some View {
        content.confirmationDialog(
            TodosCopy.deleteQuestion,
            isPresented: Binding(get: { model.deleting != nil }, set: { if !$0 { model.deleting = nil } }),
            presenting: model.deleting
        ) { _ in
            Button(TodosCopy.delete, role: .destructive) { Task { await model.confirmDelete() } }
        } message: { _ in
            Text(TodosCopy.deleteMessage)
        }
    }
}
