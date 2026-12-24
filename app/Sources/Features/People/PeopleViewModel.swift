import Client
import Foundation
import Observation
import UI

/// Which kinds People & Projects shows, by their names in Rust.
public enum PeopleShow: String, CaseIterable, Sendable {
    case all, person, organization, project

    func includes(_ kind: String) -> Bool { self == .all || rawValue == kind }
}

/// People & Projects: everyone and everything the meetings and memories mention, as cards and rows, and as a graph.
@Observable @MainActor
public final class PeopleViewModel {
    /// How it is drawn, from the Show menu's View section.
    public enum Display: CaseIterable, Sendable {
        case list, graph
    }

    typealias Entities = PagedList<EntityCard, Int, Void>

    /// As many as Rust lists, and as many as it draws.
    static let listLimit = 500
    static let graphLimit = 300

    /// Where its list was left.
    let place = PagePlace()
    private let client: any BackendClient
    /// Everyone the search finds, the most discussed first, in one page.
    private let found = Entities(failure: PeopleCopy.loadFailed)
    public var query = "" {
        didSet { if query != oldValue { scheduleSearch() } }
    }
    public var show = PeopleShow.all {
        didSet { if show != oldValue { Task { await readList() } } }
    }
    public var display = Display.list {
        didSet { if display == .graph, graph == nil { Task { await readGraph() } } }
    }
    /// Whom the graph is drawn around; nil: the most central of all.
    public private(set) var focus: String?
    /// The graph as Rust ranks it; nil until it is drawn.
    public private(set) var graph: KnowledgeGraph?
    public private(set) var graphFailed = false
    /// The graph's lit point.
    public var lit: String?
    /// The row the keys act on.
    public private(set) var selection = ListSelection()
    /// The cards' to-dos: a tick, and what it says when that fails.
    let todos: TodosViewModel
    /// How many cards stand side by side, as the page lays them out.
    @ObservationIgnored var columns = 1
    private let typing = TypingPause()

    public init(client: any BackendClient) {
        self.client = client
        todos = TodosViewModel(client: client)
    }

    // MARK: The list

    private var shown: [EntityCard] { found.items }
    /// The user, then the ones Rust calls prominent, a group for each kind there is; then everyone else.
    var main: [(title: String, count: Int?, cards: [EntityCard])] {
        let byKind = Dictionary(grouping: shown.filter { $0.prominent && !$0.isSelf }, by: \.entity.entityType)
        let you = shown.filter(\.isSelf)
        return (you.isEmpty ? [] : [(PeopleCopy.you, nil, you)])
            + PeopleShow.allCases.compactMap { kind in
                byKind[kind.rawValue].map { (PeopleCopy.show(kind), $0.count, $0) }
            }
    }
    var others: [EntityCard] { shown.filter { !$0.prominent && !$0.isSelf } }
    /// "14 main · 30 in all", or that only the most discussed are listed.
    var count: String {
        shown.count < Self.listLimit
            ? PeopleCopy.count(main: shown.count(where: \.prominent), all: shown.count)
            : PeopleCopy.mostDiscussed(Self.listLimit)
    }

    public var phase: ListPhase { found.phase(matching: show != .all || !query.isEmpty) }

    /// Keeps the page current while it shows: read as it appears, then once for each burst of changes.
    public func follow() async {
        let changes = client.changes(\.changesEntities)
        await reload()
        for await _ in changes {
            await reload()
            try? await Task.sleep(for: Motion.saveDebounce)
        }
    }

    /// Reads what it shows, the list always; a graph off screen is let go.
    func reload() async {
        await readList()
        if display == .graph { await readGraph() } else { graph = nil }
    }

    private func readList() async {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        let kind = show == .all ? nil : show.rawValue
        await found.load { [client] _, _ in
            let entities = try await client.listEntityCards(query: text, kind: kind, limit: Self.listLimit)
            return .init(items: entities, next: nil)
        }
    }

    private func scheduleSearch() {
        typing.restart { [weak self] in await self?.readList() }
    }

    public func select(_ id: String) { selection.select(id) }
    public func move(_ step: Int) { selection.move(step, in: (main.flatMap(\.cards) + others).map(\.id)) }

    /// ↑↓: the card above or below, in the same place across; the rows after the cards stand one by one.
    func moveRow(_ step: Int) {
        let cards = main.flatMap { group in
            stride(from: 0, to: group.cards.count, by: columns).map { start in
                group.cards.dropFirst(start).prefix(columns).map(\.id)
            }
        }
        let rows = cards + others.map { [$0.id] }
        guard let selected = selection.selectedId, let row = rows.firstIndex(where: { $0.contains(selected) }),
            let place = rows[row].firstIndex(of: selected)
        else { return move(step) }
        let next = rows[min(max(row + step, 0), rows.count - 1)]
        selection.select(next[min(place, next.count - 1)])
    }

    /// Ticks the to-do a card shows at once; the read that follows says the next thing, or puts it back.
    func finish(_ todo: TodoItem, of card: EntityCard) async {
        var done = todo
        done.completed = true
        found.update(card.id) { [done] in $0.line = .todo(done) }
        await todos.setDone(todo, true)
        if todos.failure != nil { await readList() }
    }

    // MARK: The graph

    private func readGraph() async {
        let wanted = focus
        let read = try? await client.getKnowledgeGraph(focus: wanted, limit: Self.graphLimit)
        guard wanted == focus else { return }
        graphFailed = read == nil
        if let read { graph = read }
    }

    /// The points drawn: the chosen kind, with the meetings and memories linked to it.
    var nodes: [GraphNode] {
        guard let graph else { return [] }
        let kinds = Dictionary(uniqueKeysWithValues: graph.nodes.map { ($0.id, $0.kind) })
        guard show != .all else { return graph.nodes }
        let chosen = { (id: String) in kinds[id].map(self.show.includes) ?? false }
        let linked = Set(
            graph.edges.flatMap { edge in
                (chosen(edge.source) ? [edge.target] : []) + (chosen(edge.target) ? [edge.source] : [])
            })
        return graph.nodes.filter { chosen($0.id) || ($0.entity == nil && linked.contains($0.id)) }
    }

    var links: [GraphLink] {
        let drawn = Set(nodes.map(\.id))
        let links = (graph?.edges ?? []).filter { drawn.contains($0.source) && drawn.contains($0.target) }
        return links.map { GraphLink(source: $0.source, target: $0.target) }
    }

    /// The points whose names hold what is searched; nil while nothing is.
    var matches: Set<String>? {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return nil }
        return Set((graph?.nodes ?? []).filter { $0.label.localizedCaseInsensitiveContains(text) }.map(\.id))
    }

    var litNode: GraphNode? { graph?.nodes.first { $0.id == lit } }

    /// The entity `id` with its meetings counted, once the list has it.
    func entity(_ id: String) -> Entity? { found.items.first { $0.id == id }?.entity }

    /// The graph of the most central again, after one person's.
    func showEveryone() {
        focus = nil
        Task { await readGraph() }
    }

    /// Shows the graph around `id`, lit, whatever was searched or filtered.
    func reveal(_ id: String) {
        query = ""
        show = .all
        lit = id
        focus = id
        graph = nil
        display = .graph
    }
}

extension GraphNode {
    /// Its kind when it is a person, organization or project; nil for a meeting or a memory.
    var entity: PeopleShow? { PeopleShow(rawValue: kind) }

    /// The page it opens; a memory has none.
    var destination: Destination? {
        if entity != nil { return .entity(id: id) }
        return kind == "meeting" ? .meeting(id: id) : nil
    }
}

extension AppEvent {
    /// People, organizations and projects, or what is said about them, may have changed.
    nonisolated var changesEntities: Bool {
        switch self {
        case .entitiesChanged, .meetingUpdated, .meetingDeleted, .todosChanged, .settingChanged(.personalization),
            .lagged:
            true
        default: false
        }
    }
}
