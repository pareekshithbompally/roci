import Client
import SwiftUI
import UI

/// A person, organization or project on the detail's stack: open to-dos, what is remembered, meetings and connections.
struct EntityPage: View {
    @Bindable var model: EntityViewModel
    let client: any BackendClient
    /// Starts the chat about it as Ask opens.
    let onAsk: () -> Void
    let onShowInGraph: (String) -> Void
    @Environment(\.openDestination) private var openDestination
    @State private var showsAllMeetings = false
    @State private var isChoosing = false
    /// The one picked as the same, and the question about it while it shows.
    @State private var picked: Entity?
    @State private var combining: Entity?

    var body: some View {
        content
            .pageSurface(surface, perform: perform)
            .askPane(about: model.detail?.entity.id, start: onAsk)
            .formPane(isOpen: Bindable(model.todos).isFormOpen)
            .modifier(TodoDeleteConfirmation(model: model.todos))
            .task(id: model.id) { await model.follow() }
            // Asked once the sheet is away: two can't show at once.
            .sheet(isPresented: $isChoosing, onDismiss: { combining = picked }) { chooser }
            .confirmationDialog(
                title(of: combining),
                isPresented: Binding(get: { combining != nil }, set: { if !$0 { combining = nil } }),
                titleVisibility: .visible, presenting: combining
            ) { other in
                Button(PeopleCopy.combine, role: .destructive) { Task { await model.combine(other) } }
            } message: { other in
                if let kept = model.detail?.entity { Text(PeopleCopy.combineMessage(other, into: kept)) }
            }
    }

    private func title(of other: Entity?) -> String {
        guard let other, let kept = model.detail?.entity else { return "" }
        return PeopleCopy.combineQuestion(other, into: kept)
    }

    @ViewBuilder private var chooser: some View {
        if let kept = model.detail?.entity {
            EntityPicker(
                title: PeopleCopy.same(kept), kind: kept.entityType, excluding: kept.id, client: client
            ) { entity in
                picked = entity
                isChoosing = false
            }
        }
    }

    /// The page's chrome: its kind and counts, its ⋯ menu, Ask in the dock, its chat or a to-do's form in the pane.
    private var surface: PageSurface {
        guard let detail = model.detail else {
            return PageSurface(dock: SurfaceDock(hasAsk: true, isReady: false), pane: [.ask])
        }
        let entity = detail.entity
        var who = [SurfaceAction(Action.same.rawValue, title: PeopleCopy.same(entity))]
        if entity.entityType == PeopleShow.person.rawValue {
            who.insert(
                SurfaceAction(Action.isMe.rawValue, title: PeopleCopy.thisIsMe, kind: .toggle(isOn: model.isSelf)),
                at: .zero)
        }
        return PageSurface(
            subtitle: PeopleCopy.subtitle(detail),
            actions: [
                SurfaceAction(
                    Action.more.rawValue, title: PeopleCopy.more, systemImage: "ellipsis",
                    kind: .menu([
                        SurfaceSection(items: [
                            SurfaceAction(Action.graph.rawValue, title: PeopleCopy.showInGraph)
                        ]),
                        SurfaceSection(items: who),
                    ]))
            ],
            dock: SurfaceDock(hasAsk: true), pane: detail.openTodos.isEmpty ? [.ask] : [.ask, .form])
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case more, graph, isMe, same
    }

    private func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event, let entity = model.detail?.entity else { return }
        switch Action(rawValue: id) {
        case .graph: onShowInGraph(entity.id)
        case .isMe: if !model.isSelf { Task { await model.setSelf() } }
        case .same:
            picked = nil
            isChoosing = true
        case .more, nil: break
        }
    }

    @ViewBuilder private var content: some View {
        if model.detail == nil, !model.isOpening, model.failure == nil {
            EmptyState(PeopleCopy.title, systemImage: PeopleCopy.symbol, message: PeopleCopy.gone)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            DestinationPage(failure: model.failure ?? model.todos.failure, isLoading: model.isOpening) {
                if let detail = model.detail {
                    VStack(alignment: .leading, spacing: Layout.sectionGap) { sections(detail) }
                }
            }
        }
    }

    @ViewBuilder private func sections(_ detail: EntityDetail) -> some View {
        section(PeopleCopy.openTodos, "checklist", detail.openTodoCount, shown: detail.openTodos.count) {
            ForEach(detail.openTodos) { todo in
                TodoItemRow(item: todo, model: model.todos, columns: Self.todoColumns, offersOwner: false)
            }
        }
        section(PeopleCopy.remembered, SessionSymbol.memory, detail.factCount, shown: detail.facts.count) {
            ForEach(detail.facts, id: \.self) { fact in
                Text(fact).font(Typography.body).textSelection(.enabled).padding(.horizontal, Spacing.snug)
            }
        }
        section(PeopleCopy.meetings, SessionSymbol.meeting, detail.meetings.count, shown: detail.meetings.count) {
            let shown = showsAllMeetings ? detail.meetings.count : EntityViewModel.meetingPreview
            ForEach(detail.meetings.prefix(shown)) { meeting in
                link(meeting.title, to: .meeting(id: meeting.id)) { Text(PeopleCopy.day(meeting.createdAt)) }
            }
            if detail.meetings.count > shown {
                Button(PeopleCopy.showAll) { showsAllMeetings = true }
                    .buttonStyle(.link)
                    .frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
        section(
            PeopleCopy.connections, "point.3.connected.trianglepath.dotted", detail.relationCount,
            shown: detail.relations.count
        ) {
            ForEach(detail.relations, id: \.self) { relation in
                link(PeopleCopy.connection(relation, of: detail.entity), to: .entity(id: relation.otherId)) {
                    Text(relation.meeting.title).lineLimit(1)
                }
            }
        }
    }

    /// The to-dos' columns: when each is due and the meeting it came from.
    private static let todoColumns = ListColumns(
        name: TodosCopy.todoColumn, hasGlyph: true,
        columns: [
            .init(TodosCopy.dueColumn, width: Layout.listColumnWide),
            .init(TodosCopy.meetingColumn, width: Layout.listColumnBadge),
        ])

    /// One section, saying so when only the newest of its `count` are `shown`; nothing when it has none.
    @ViewBuilder private func section(
        _ title: String, _ systemImage: String, _ count: Int, shown: Int, @ViewBuilder rows: () -> some View
    ) -> some View {
        if count > 0 {
            VStack(alignment: .leading, spacing: Spacing.small) {
                SectionHeading(title, systemImage: systemImage, count: count)
                VStack(alignment: .leading, spacing: .zero) { rows() }
                if shown < count {
                    Text(PeopleCopy.newest(shown))
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .padding(.horizontal, Spacing.snug)
                }
            }
        }
    }

    /// A row that opens `destination`, its fact at the end.
    private func link(_ title: String, to destination: Destination, @ViewBuilder fact: () -> some View) -> some View {
        let fact = fact()
        return Button {
            openDestination(destination)
        } label: {
            Row(title) { fact.font(Typography.figure).foregroundStyle(Palette.secondaryText) }
        }
        .buttonStyle(.plain)
    }
}

#Preview("Person", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let client = MockClient.demo()
    Page(title: "Sam Rivera") {
        EntityPage(
            model: EntityViewModel(client: client, id: "entity-sam"), client: client, onAsk: {},
            onShowInGraph: { _ in })
    }
}
