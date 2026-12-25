import Client
import SwiftUI
import UI

/// A person, organization or project on the detail's stack: its card, then what is owed, the meetings and what it is linked to.
struct EntityPage: View {
    @Bindable var model: EntityViewModel
    let client: any BackendClient
    /// Starts the chat about it as Ask opens.
    let onAsk: () -> Void
    let onShowInGraph: (String) -> Void
    /// Leaves the page once its entity is gone from People.
    let onRemoved: () -> Void
    @State private var showsAllMeetings = false
    @State private var isChoosing = false
    /// The one picked as the same, and the question about it while it shows.
    @State private var picked: Entity?
    @State private var combining: Entity?
    @State private var removing: EntityDetail?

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
            .deleteConfirmation(
                $removing, title: { PeopleCopy.removeQuestion($0.entity) },
                message: { PeopleCopy.removeMessage($0.entity.name, memories: $0.memoryCount) },
                action: PeopleCopy.remove
            ) { _ in
                Task { if await model.remove() { onRemoved() } }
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

    /// The page's chrome: who it is, Edit and its ⋯ menu, Ask in the dock, its chat or a to-do's form in the pane.
    private var surface: PageSurface {
        guard let detail = model.detail else {
            return PageSurface(dock: SurfaceDock(hasAsk: true, isReady: false), pane: [.ask])
        }
        let entity = detail.entity
        return PageSurface(
            banner: PageBanner(
                title: entity.name, line: PeopleCopy.line(detail, isSelf: model.isSelf), badge: .of(entity)),
            actions: model.editor.actions(), more: model.editor.isEditing ? nil : more(entity),
            dock: SurfaceDock(hasAsk: true),
            pane: detail.openTodos.isEmpty && detail.yourTodos.isEmpty ? [.ask] : [.ask, .form])
    }

    private func more(_ entity: Entity) -> SurfaceAction {
        var who = [SurfaceAction(Action.same.rawValue, title: PeopleCopy.same(entity))]
        if entity.entityType == PeopleShow.person.rawValue {
            who.insert(
                SurfaceAction(Action.isMe.rawValue, title: PeopleCopy.thisIsMe, kind: .toggle(isOn: model.isSelf)),
                at: .zero)
        }
        return SurfaceAction(
            Action.more.rawValue, title: PeopleCopy.more, systemImage: "ellipsis",
            kind: .menu(
                [
                    SurfaceSection(items: [SurfaceAction(Action.graph.rawValue, title: PeopleCopy.showInGraph)]),
                    SurfaceSection(items: who),
                ] + (model.isSelf ? [] : [removal])))
    }

    /// Not on the user's own card: Roci needs to know who they are.
    private var removal: SurfaceSection {
        SurfaceSection(items: [
            SurfaceAction(Action.remove.rawValue, title: PeopleCopy.removeEllipsis, role: .destructive)
        ])
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case more, graph, isMe, same, remove
    }

    private func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event, let entity = model.detail?.entity,
            !model.editor.perform(id, on: model.detail, isSelf: model.isSelf)
        else { return }
        switch Action(rawValue: id) {
        case .graph: onShowInGraph(entity.id)
        case .isMe: if !model.isSelf { Task { await model.setSelf() } }
        case .same:
            picked = nil
            isChoosing = true
        case .remove: removing = model.detail
        case .more, nil: break
        }
    }

    @ViewBuilder private var content: some View {
        if model.detail == nil, !model.isOpening, model.failure == nil {
            EmptyState(PeopleCopy.title, systemImage: PeopleCopy.symbol, message: PeopleCopy.gone)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            DestinationPage(
                failure: model.failure ?? model.todos.failure, isLoading: model.isOpening
            ) {
                if let detail = model.detail {
                    VStack(alignment: .leading, spacing: Layout.sectionGap) {
                        ProfileCard(detail: detail, isSelf: model.isSelf, editor: model.editor)
                        activity(detail)
                        known(detail)
                    }
                }
            }
            .measuresWidthClass()
        }
    }

    /// What is open both ways, then the meetings.
    @ViewBuilder private func activity(_ detail: EntityDetail) -> some View {
        if detail.openTodoCount + detail.yourTodoCount + detail.meetings.count == 0 {
            Text(PeopleCopy.nothingOpenMessage(detail.entity, isSelf: model.isSelf))
                .font(Typography.body).foregroundStyle(Palette.secondaryText)
        }
        let isSomeoneElse = detail.entity.entityType == PeopleShow.person.rawValue && !model.isSelf
        section(
            isSomeoneElse
                ? PeopleCopy.owesYou(detail.entity) : model.isSelf ? PeopleCopy.yourTodos : PeopleCopy.openTodos,
            detail.openTodoCount,
            shown: detail.openTodos.count
        ) { todoRows(detail.openTodos) }
        section(PeopleCopy.youOwe(detail.entity), detail.yourTodoCount, shown: detail.yourTodos.count) {
            todoRows(detail.yourTodos)
        }
        section(PeopleCopy.meetings, detail.meetings.count, shown: detail.meetings.count) {
            let shown = showsAllMeetings ? detail.meetings.count : EntityViewModel.meetingPreview
            ForEach(detail.meetings.prefix(shown)) { meeting in
                DestinationLink(
                    meeting.title, systemImage: SessionSymbol.meeting, when: SharedCopy.day(meeting.createdAt),
                    to: .meeting(id: meeting.id))
            }
            if detail.meetings.count > shown {
                ShowAllLink(detail.meetings.count) { showsAllMeetings = true }
            }
        }
    }

    private func todoRows(_ todos: [TodoItem]) -> some View {
        ForEach(todos) { TodoItemRow(item: $0, model: model.todos, offersOwner: false) }
    }

    /// Who and what it is connected to, and what is remembered.
    @ViewBuilder private func known(_ detail: EntityDetail) -> some View {
        section(PeopleCopy.connections, detail.relationCount, shown: detail.relations.count) {
            ForEach(detail.relations, id: \.self) { relation in
                DestinationLink(relation.other, when: relation.relation, to: .entity(id: relation.otherId)) {
                    NameBadge(.of(name: relation.other, entityType: relation.otherType), size: .row)
                }
                .help(PeopleCopy.connection(relation, of: detail.entity))
            }
        }
        section(PeopleCopy.remembered, detail.factCount, shown: detail.facts.count) {
            VStack(alignment: .leading, spacing: Spacing.small) {
                ForEach(detail.facts, id: \.self) { fact in
                    Text(fact).font(Typography.body).textSelection(.enabled)
                }
            }
        }
    }

    /// One section, saying so when only the newest of its `count` are `shown`; nothing when it has none.
    @ViewBuilder private func section(
        _ title: String, _ count: Int, shown: Int, @ViewBuilder rows: () -> some View
    ) -> some View {
        if count > 0 {
            PageSection(title, count: count, rows: rows) {
                if shown < count {
                    Text(PeopleCopy.newest(shown))
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                }
            }
        }
    }
}

#Preview("Person", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let client = MockClient.demo()
    Page(title: "Sam Rivera") {
        EntityPage(
            model: EntityViewModel(client: client, id: "entity-sam"), client: client, onAsk: {},
            onShowInGraph: { _ in }, onRemoved: {})
    }
}
