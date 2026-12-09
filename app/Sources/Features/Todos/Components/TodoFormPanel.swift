import Client
import SwiftUI
import UI

/// The ＋ button opening New / Edit To-do as its corner panel, and Delete's confirmation, for a to-do list page.
struct TodoFormPanel: ViewModifier {
    @Bindable var model: TodosViewModel

    func body(content: Content) -> some View {
        content
            .floatingPanel(
                TodosCopy.newTodo, glyph: .symbol("plus"), isPresented: $model.isFormOpen,
                barTitle: model.draft.isNew ? TodosCopy.newTodo : TodosCopy.editTodo,
                closeLabel: TodosCopy.close
            ) {
                TodoFormContent(model: model)
            }
            .modifier(TodoDeleteConfirmation(model: model))
    }
}
