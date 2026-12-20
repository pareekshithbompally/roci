import Client
import SwiftUI
import UI

/// People & Projects on the list page: the main ones, then the others; or the same as a graph (Show › View).
public struct PeopleView: View {
    @Bindable var model: PeopleViewModel
    @Environment(\.openDestination) private var openDestination

    public init(model: PeopleViewModel) {
        self.model = model
    }

    public var body: some View {
        content
            .pageSurface(surface, query: $model.query, perform: perform)
            .task { await model.follow() }
    }

    /// The page's chrome: the counts, Show (View, then kinds) and search.
    private var surface: PageSurface {
        PageSurface(
            subtitle: model.count, actions: [.filters([display, show])], search: .field(prompt: PeopleCopy.search))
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
            selected: model.show.surfaceID)
    }

    private func perform(_ event: SurfaceEvent) {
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
            columns: Self.columns, phase: model.phase, empty: Self.emptyNote,
            noMatch: ListNote(PeopleCopy.noMatch, systemImage: "magnifyingglass"), place: model.place
        ) {
            group(PeopleCopy.main, model.main)
            group(PeopleCopy.others, model.others)
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.upArrow) {
            model.move(-1); return .handled
        }
        .onKeyPress(.downArrow) {
            model.move(1); return .handled
        }
        .onKeyPress(.return) {
            guard let id = model.selection.selectedId else { return .ignored }
            openDestination(.entity(id: id))
            return .handled
        }
    }

    private static let columns = ListColumns(
        name: PeopleCopy.nameColumn, hasGlyph: true,
        columns: [
            .init(PeopleCopy.kindColumn, width: Layout.listColumnWide),
            .init(PeopleCopy.meetingsColumn, width: Layout.listColumnRegular, alignment: .trailing),
        ])

    @ViewBuilder private func group(_ title: String, _ entities: [FoundEntity]) -> some View {
        if !entities.isEmpty {
            PageGroup(title) {
                ForEach(entities) { row($0.entity) }
            }
        }
    }

    private func row(_ entity: Entity) -> some View {
        ColumnRow(entity.name, columns: Self.columns, isSelected: model.selection.selectedId == entity.id) {
            Image(systemName: SessionSymbol.of(entity)).foregroundStyle(Palette.secondaryText)
        } cells: {
            Text(PeopleCopy.kind(entity.entityType))
            Text(entity.meetings, format: .number)
        }
        .onTapGesture {
            model.select(entity.id)
            openDestination(.entity(id: entity.id))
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
