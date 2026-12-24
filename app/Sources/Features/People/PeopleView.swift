import Client
import SwiftUI
import UI

/// Agenda › People: the main ones as cards by kind, then the others as rows; or the same as a graph (Show › View). Its chrome joins Agenda's tabs.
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
            noMatch: ListNote(PeopleCopy.noMatch, systemImage: "magnifyingglass"), failure: model.todos.failure,
            place: model.place
        ) {
            SelfQuestionNotice()
            ForEach(model.main, id: \.kind) { group in
                PageGroup(PeopleCopy.show(group.kind), count: group.cards.count) {
                    CardGrid { ForEach(group.cards) { card($0) } }
                        .onGeometryChange(for: Int.self) {
                            CardGrid<EmptyView>.columns(in: $0.size.width)
                        } action: {
                            model.columns = $0
                        }
                }
            }
            if !model.others.isEmpty {
                PageGroup(PeopleCopy.others, count: model.others.count) {
                    ForEach(model.others) { row($0.entity) }
                }
            }
        }
        .listKeys(
            model.selection.selectedId, move: model.moveRow, across: model.move,
            open: { openDestination(.entity(id: $0)) })
    }

    private func card(_ card: EntityCard) -> some View {
        EntityCardView(card: card, isSelected: model.selection.selectedId == card.id) { todo in
            Task { await model.finish(todo, of: card) }
        }
        .modifier(opens(card.entity))
    }

    private func row(_ entity: Entity) -> some View {
        ItemRow(
            entity.name, systemImage: SessionSymbol.of(entity), context: PeopleCopy.kind(entity.entityType),
            when: PeopleCopy.meetingCount(entity.meetings), isSelected: model.selection.selectedId == entity.id
        )
        .modifier(opens(entity))
    }

    private func opens(_ entity: Entity) -> OpensOnClick {
        OpensOnClick {
            model.select(entity.id)
            openDestination(.entity(id: entity.id))
        }
    }
}

/// A click, or Open in its menu, opens it.
private struct OpensOnClick: ViewModifier {
    let open: () -> Void

    func body(content: Content) -> some View {
        content
            .onTapGesture(perform: open)
            .contextMenu { ItemAction(SharedCopy.open, systemImage: "arrow.up.forward", action: open) }
            .accessibilityAddTraits(.isButton)
            .accessibilityAction(.default, open)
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
