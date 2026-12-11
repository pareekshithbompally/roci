import Client
import SwiftUI
import UI

/// Delete's confirmation for a to-do list (its rows' Delete and the Delete key).
struct TodoDeleteConfirmation: ViewModifier {
    @Bindable var model: TodosViewModel

    func body(content: Content) -> some View {
        content.deleteConfirmation(
            $model.deleting, title: { _ in TodosCopy.deleteQuestion }, message: { _ in TodosCopy.deleteMessage }
        ) { item in Task { await model.delete(item) } }
    }
}
