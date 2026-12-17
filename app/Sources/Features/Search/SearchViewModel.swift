import Client
import Foundation
import Observation
import UI

/// The ⌘K palette (the old app's command palette): before anything is typed, recent meetings and chats, actions and
/// destinations; once typed, the commands and the people and projects whose names match, then the meetings,
/// chats and dictations that do, newest
/// first and paged as the list scrolls.
@Observable @MainActor
public final class SearchViewModel {
    public typealias Group = ResultGroup<PaletteItem>

    public var query = "" {
        didSet { scheduleSearch() }
    }
    /// The typed query's hits, a page at a time.
    private let found: PagedList<TextHit, String, Void>
    /// The people, organizations and projects whose names match.
    private var people: [PaletteItem] = []
    /// What is typed waits out the debounce; the rows shown are the last query's.
    private var isWaiting = false
    /// The highlighted row, moved with ↑ and ↓.
    public var selection: PaletteItem.ID?

    private let client: any BackendClient
    private let recents: [SessionItem]
    private let commands: [PaletteItem]
    private var pending: Task<Void, Never>?

    static let recentCount = 5
    static let peopleCount = 5
    /// What the palette searches: everything with a place to open it.
    static let kinds: [SearchKind] = [.meeting, .chat, .dictation]

    public init(client: any BackendClient, recents: [SessionItem], commands: [PaletteItem]) {
        self.client = client
        self.recents = recents
        self.commands = commands
        found = PagedList(failure: String(localized: "Search couldn't run"))
        selection = groups.first?.items.first?.id
    }

    /// The rows, in their groups, for what is typed.
    public var groups: [Group] {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !text.isEmpty else {
            let recent = recents.prefix(Self.recentCount).map(Self.item)
            return [
                Group(title: String(localized: "Recent"), items: Array(recent)),
                Group(title: String(localized: "Actions"), items: commands.filter { !Self.isNavigation($0) }),
                Group(title: String(localized: "Go To"), items: commands.filter(Self.isNavigation)),
            ].filter { !$0.items.isEmpty }
        }
        let matching = commands.filter { $0.title.lowercased().contains(text) }
        return [
            Group(title: String(localized: "Commands"), items: matching),
            Group(title: PeopleCopy.title, items: people),
            Group(title: String(localized: "Results"), items: found.items.map(Self.item)),
        ].filter { !$0.items.isEmpty }
    }

    public var items: [PaletteItem] { groups.flatMap(\.items) }

    private var typed: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// Where the rows stand, for the palette's `PhasedList`: commands that match count as rows while hits load.
    public var phase: ListPhase {
        guard !typed.isEmpty else { return items.isEmpty ? .empty : .loaded }
        if isWaiting { return .refreshing }
        let hits = found.phase(matching: true)
        return hits == .noMatch && !items.isEmpty ? .loaded : hits
    }

    /// Hits are being read for what is typed (the field's spinner).
    public var isSearching: Bool { phase == .refreshing }

    /// Hits page in as the palette scrolls.
    public var paging: Paging { found.paging(matching: true) }

    public var selected: PaletteItem? { Group.item(selection, in: groups) }

    /// Moves the highlight by `step` rows, staying within the list.
    public func move(_ step: Int) {
        selection = Group.move(selection, by: step, in: groups)
    }

    private func scheduleSearch() {
        pending?.cancel()
        let text = typed
        guard !text.isEmpty else {
            isWaiting = false
            people = []
            selection = items.first?.id
            return
        }
        isWaiting = true
        pending = Task { [weak self] in
            try? await Task.sleep(for: Motion.searchDebounce)
            guard !Task.isCancelled else { return }
            await self?.search(text)
        }
    }

    func search(_ text: String) async {
        async let named = client.findEntities(query: text, kind: nil, limit: Self.peopleCount)
        isWaiting = false
        await found.load { [client] after, limit in
            let page = try await client.search(query: text, kinds: Self.kinds, cursor: after, limit: limit)
            return .init(items: page.hits, next: page.next)
        }
        let matching = (try? await named) ?? []
        guard text == typed else { return }
        people = matching.map { Self.item($0.entity, matching: text) }
        selection = items.first?.id
    }

    private static func item(_ session: SessionItem) -> PaletteItem {
        let destination: Destination =
            switch session {
            case .meeting(let meeting): .meeting(id: meeting.id)
            case .chat(let chat): .chat(id: chat.id)
            }
        return PaletteItem(
            id: session.id, title: session.title, systemImage: SessionSymbol.of(session), action: .open(destination))
    }

    /// A person, organization or project's row: its name over what it is.
    private static func item(_ entity: Entity, matching text: String) -> PaletteItem {
        let name = entity.name
        let match = name.range(of: text, options: .caseInsensitive).map { match in
            let start = name.utf8.distance(from: name.startIndex, to: match.lowerBound)
            return start..<(start + name[match].utf8.count)
        }
        return PaletteItem(
            id: "entity:" + entity.id, title: name, titleRanges: [match].compactMap(\.self),
            detail: PeopleCopy.facts(entity), systemImage: SessionSymbol.of(entity),
            action: .open(.entity(id: entity.id)))
    }

    /// A hit's row: its title over its excerpt, or a dictation's excerpt alone (it has no title).
    private static func item(_ hit: TextHit) -> PaletteItem {
        let action: PaletteItem.Action =
            switch hit.kind {
            case .meeting: .open(.meeting(id: hit.id))
            case .chat: .open(.chat(id: hit.id))
            case .dictation: .openDictation(id: hit.id)
            case .file: .open(.knowledge)
            }
        let excerpt = (hit.excerpt, hit.ranges.map(\.bytes))
        let title = hit.title.isEmpty ? excerpt : (hit.title, hit.titleRanges.map(\.bytes))
        let detail = hit.title.isEmpty || hit.excerpt.isEmpty ? nil : excerpt
        return PaletteItem(
            id: hit.kind.rawValue + ":" + hit.id, title: title.0, titleRanges: title.1, detail: detail?.0,
            detailRanges: detail?.1 ?? [], systemImage: hit.kind.symbol, action: action)
    }

    private static func isNavigation(_ item: PaletteItem) -> Bool {
        if case .open = item.action { true } else { false }
    }
}
