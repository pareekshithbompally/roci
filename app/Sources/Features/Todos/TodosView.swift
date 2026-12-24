import Client
import SwiftUI
import UI

/// Agenda › To-dos: sections of rows. Agenda owns the toolbar's ＋ and the form's pane; this tab adds Show and search.
public struct TodosView: View {
    @Bindable var model: TodosViewModel

    public init(model: TodosViewModel) {
        self.model = model
    }

    public var body: some View {
        ListPage(
            phase: model.phase, empty: TodoList.empty(meeting: false), noMatch: TodoList.noMatch,
            failure: model.failure, paging: model.paging, place: model.place
        ) {
            TodoList(model: model)
        }
        .modifier(TodoKeys(model: model))
        .modifier(TodoDeleteConfirmation(model: model))
    }

    /// The tab's chrome: the count, Show and search.
    var surface: PageSurface {
        PageSurface(
            subtitle: model.show == .all
                ? TodosCopy.count(open: model.openCount, done: model.doneCount) : TodosCopy.count(model.total),
            filters: [show],
            search: .field(prompt: TodosCopy.search))
    }

    private var show: SurfaceFilter {
        SurfaceFilter(
            "show", title: TodosCopy.show,
            options: TodoShow.allCases.map { .init($0.surfaceID, title: TodosCopy.show($0)) },
            selected: model.show.surfaceID, standard: TodoShow.all.surfaceID)
    }

    func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event else { return }
        if let picked = show.option(picked: id).flatMap(TodoShow.init(surfaceID:)) { model.show = picked }
    }
}

#Preview("To-dos", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "To-dos") {
        TodosView(model: TodosViewModel(client: MockClient()))
    }
}
