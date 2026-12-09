import Client
import SwiftUI
import UI

/// To-dos on the list page (docs/design-system.md §7): sections of rows, ＋ opens the form as its corner panel.
public struct TodosView: View {
    @Bindable var model: TodosViewModel

    public init(model: TodosViewModel) {
        self.model = model
    }

    public var body: some View {
        ListPage(
            count: TodosCopy.count(open: model.openCount, done: model.doneCount),
            filters: [
                ListFilter(
                    TodosCopy.show, selection: $model.show,
                    options: TodoShow.allCases.map { ($0, TodosCopy.show($0)) })
            ],
            columns: TodoList.columns(showsOwner: false), phase: model.phase, empty: TodoList.empty(meeting: false),
            noMatch: TodoList.noMatch, failure: model.failure,
            paging: model.phase.paging(hasMore: model.hasMore) { Task { await model.loadMore() } }
        ) {
            TodoList(model: model)
        }
        .modifier(TodoKeys(model: model))
        .searchable(text: $model.query, placement: .toolbar, prompt: TodosCopy.search)
        .modifier(TodoFormPanel(model: model))
        .task { await model.load() }
    }
}

#Preview("To-dos", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "To-dos") {
        TodosView(model: TodosViewModel(client: MockClient()))
    }
}
