import Client
import SwiftUI
import UI

/// The New / Edit To-do form on a to-do list's draft, for whichever panel holds it.
struct TodoFormContent: View {
    @Bindable var model: TodosViewModel

    var body: some View {
        TodoForm(draft: $model.draft, meetings: model.meetings, isSaving: model.isSaving) {
            Task { await model.saveDraft() }
        }
    }
}
