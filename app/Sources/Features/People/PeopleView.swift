import Client
import SwiftUI
import UI

/// Agenda › People: the main ones, then the others; or the same as a graph (Show › View). Its chrome joins Agenda's tabs.
public struct PeopleView: View {
    @Bindable var model: PeopleViewModel
    @Environment(\.openDestination) private var openDestination

    public init(model: PeopleViewModel) {
        self.model = model
    }

    public var body: some View {
        content
    }

    /// The tab's chrome: the counts, Show (View, then kinds) and search.
    var surface: PageSurface {
        PageSurface(
            subtitle: model.count, filters: [display, show], search: .field(prompt: PeopleCopy.search))
    }

    private var display: SurfaceFilter {
        SurfaceFilter(
            "display", title: PeopleCopy.display,
            options: PeopleViewModel.Display.allCases.map { .init($0.surfaceID, title: PeopleCopy.display($0)) },
            selected: model.display.surfaceID)
    }

    private var show: SurfaceFilter {
        SurfaceFilter(
            "show", title: PeopleCopy.show,
            options: PeopleShow.allCases.map { .init($0.surfaceID, title: PeopleCopy.show($0)) },
            selected: model.show.surfaceID, standard: PeopleShow.all.surfaceID)
    }

    func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event else { return }
        if let picked = display.option(picked: id).flatMap(PeopleViewModel.Display.init(surfaceID:)) {
            model.display = picked
        } else if let picked = show.option(picked: id).flatMap(PeopleShow.init(surfaceID:)) {
            model.show = picked
        }
    }

    @ViewBuilder private var content: some View {
        switch model.display {
        case .list: list
        case .graph: PeopleGraph(model: model)
        }
    }

    static let emptyNote = ListNote(PeopleCopy.title, systemImage: PeopleCopy.symbol, message: PeopleCopy.empty)

    private var list: some View {
        ListPage(
            phase: model.phase, empty: Self.emptyNote,
            noMatch: ListNote(PeopleCopy.noMatch, systemImage: "magnifyingglass"), place: model.place
        ) {
            group(PeopleCopy.main, model.main)
            group(PeopleCopy.others, model.others)
        }
        .listKeys(model.selection.selectedId, move: model.move, open: { openDestination(.entity(id: $0)) })
    }

    @ViewBuilder private func group(_ title: String, _ entities: [FoundEntity]) -> some View {
        if !entities.isEmpty {
            PageGroup(title, count: entities.count) {
                ForEach(entities) { row($0.entity) }
            }
        }
    }

    private func row(_ entity: Entity) -> some View {
        ItemRow(
            entity.name, systemImage: SessionSymbol.of(entity), context: PeopleCopy.kind(entity.entityType),
            when: PeopleCopy.meetingCount(entity.meetings), isSelected: model.selection.selectedId == entity.id
        )
        .onTapGesture {
            model.select(entity.id)
            openDestination(.entity(id: entity.id))
        }
        .contextMenu {
            ItemAction(SharedCopy.open, systemImage: "arrow.up.forward") { openDestination(.entity(id: entity.id)) }
        }
        .accessibilityAddTraits(.isButton)
    }
}

#Preview("People", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "People & Projects") {
        PeopleView(model: PeopleViewModel(client: MockClient.demo()))
    }
}

#Preview("People graph", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let model = PeopleViewModel(client: MockClient.demo())
    model.reveal("entity-sam")
    return Page(title: "People & Projects") { PeopleView(model: model) }
}
