import Client
import SwiftUI
import UI

/// To-dos on the list page (docs/design-system.md §7): sections of rows; ＋ in the dock opens the form in the side pane.
public struct TodosView: View {
    @Bindable var model: TodosViewModel

    public init(model: TodosViewModel) {
        self.model = model
    }

    public var body: some View {
        ListPage(
            columns: TodoList.columns(showsOwner: false), phase: model.phase, empty: TodoList.empty(meeting: false),
            noMatch: TodoList.noMatch, failure: model.failure,
            paging: model.paging, place: model.place
        ) {
            TodoList(model: model)
        }
        .modifier(TodoKeys(model: model))
        .pageSurface(surface, query: $model.query, perform: perform)
        .formPane(isOpen: $model.isFormOpen)
        .modifier(TodoDeleteConfirmation(model: model))
        .task { await model.load() }
    }

    /// The page's chrome (docs/plans/page-surface.md): the count, Show, search, ＋ in the dock, the form in the pane.
    private var surface: PageSurface {
        PageSurface(
            subtitle: TodosCopy.count(open: model.openCount, done: model.doneCount), actions: [.filters([show])],
            search: .field(prompt: TodosCopy.search),
            dock: SurfaceDock(actions: [
                SurfaceAction(Action.newTodo.rawValue, title: TodosCopy.newTodo, systemImage: "plus")
            ]),
            pane: [.form])
    }

    private var show: SurfaceFilter {
        SurfaceFilter(
            "show", title: TodosCopy.show,
            options: TodoShow.allCases.map { .init($0.surfaceID, title: TodosCopy.show($0)) },
            selected: model.show.surfaceID)
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case newTodo
    }

    private func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event else { return }
        if Action(rawValue: id) == .newTodo {
            model.isFormOpen = true
        } else if let picked = show.option(picked: id).flatMap(TodoShow.init(surfaceID:)) {
            model.show = picked
        }
    }
}

#Preview("To-dos", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "To-dos") {
        TodosView(model: TodosViewModel(client: MockClient()))
    }
}
