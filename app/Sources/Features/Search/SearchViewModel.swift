import Client
import Foundation
import Observation
import UI

/// The ⌘K palette (the old app's command palette): before anything is typed, recent meetings and chats, actions and
/// destinations; once typed, the commands whose names match, then the meetings, chats and dictations that do, newest
/// first and paged as the list scrolls.
@Observable @MainActor
public final class SearchViewModel {
    public struct Group: Identifiable, Sendable {
        public var id: String { title }
        public let title: String
        public let items: [PaletteItem]
    }

    public var query = "" {
        didSet { scheduleSearch() }
    }
    public private(set) var hits: [TextHit] = []
    public private(set) var isSearching = false
    /// The next page of hits is loading.
    public private(set) var isLoadingMore = false
    private var next: String?
    public private(set) var failure: ClientError?
    /// The highlighted row, moved with ↑ and ↓.
    public var selection: PaletteItem.ID?

    private let client: any BackendClient
    private let recents: [SessionItem]
    private let commands: [PaletteItem]
    private var pending: Task<Void, Never>?

    static let debounce: Duration = .milliseconds(150)
    static let recentCount = 5
    /// How many hits one page asks for.
    static let pageSize = 20
    /// What the palette searches: everything with a place to open it.
    static let kinds: [SearchKind] = [.meeting, .chat, .dictation]

    public init(client: any BackendClient, recents: [SessionItem], commands: [PaletteItem]) {
        self.client = client
        self.recents = recents
        self.commands = commands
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
            Group(title: String(localized: "Results"), items: hits.map(Self.item)),
        ].filter { !$0.items.isEmpty }
    }

    public var items: [PaletteItem] { groups.flatMap(\.items) }

    /// Where the rows stand, for the palette's `PhasedList`.
    public var phase: ListPhase {
        if let failure { return .failed(failure.text) }
        if isSearching && items.isEmpty { return .firstLoad }
        if isLoadingMore { return .loadingMore }
        if items.isEmpty { return query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? .empty : .noMatch }
        return .loaded
    }

    public var hasMore: Bool { next != nil }

    public var selected: PaletteItem? { items.first { $0.id == selection } ?? items.first }

    /// Moves the highlight by `step` rows, staying within the list.
    public func move(_ step: Int) {
        let all = items
        guard !all.isEmpty else { return }
        let index = all.firstIndex { $0.id == selection } ?? 0
        selection = all[min(max(index + step, 0), all.count - 1)].id
    }

    private func scheduleSearch() {
        pending?.cancel()
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        next = nil
        guard !text.isEmpty else {
            hits = []
            failure = nil
            isSearching = false
            selection = items.first?.id
            return
        }
        isSearching = true
        pending = Task { [weak self] in
            try? await Task.sleep(for: Self.debounce)
            guard !Task.isCancelled else { return }
            await self?.search(text)
        }
    }

    func search(_ text: String) async {
        defer { isSearching = false }
        do {
            let page = try await client.search(query: text, kinds: Self.kinds, cursor: nil, limit: Self.pageSize)
            guard text == query.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
            hits = page.hits
            next = page.next
            failure = nil
        } catch let error as ClientError {
            failure = error
        } catch {}
        selection = items.first?.id
    }

    /// The next page of hits, while there is one and none is loading.
    public func loadMore() async {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let cursor = next, !isSearching, !isLoadingMore else { return }
        isLoadingMore = true
        defer { isLoadingMore = false }
        do {
            let page = try await client.search(query: text, kinds: Self.kinds, cursor: cursor, limit: Self.pageSize)
            guard text == query.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
            hits += page.hits
            next = page.next
        } catch let error as ClientError {
            failure = error
        } catch {}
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

    /// A hit's row: its title over its excerpt, or a dictation's excerpt alone (it has no title).
    private static func item(_ hit: TextHit) -> PaletteItem {
        let action: PaletteItem.Action =
            switch hit.kind {
            case .meeting: .open(.meeting(id: hit.id))
            case .chat: .open(.chat(id: hit.id))
            case .dictation: .openDictation(id: hit.id)
            }
        let excerpt = (hit.excerpt, hit.ranges.map { $0.start..<$0.end })
        let title = hit.title.isEmpty ? excerpt : (hit.title, hit.titleRanges.map { $0.start..<$0.end })
        let detail = hit.title.isEmpty || hit.excerpt.isEmpty ? nil : excerpt
        return PaletteItem(
            id: hit.kind.rawValue + ":" + hit.id, title: title.0, titleRanges: title.1, detail: detail?.0,
            detailRanges: detail?.1 ?? [], systemImage: hit.kind.symbol, action: action)
    }

    private static func isNavigation(_ item: PaletteItem) -> Bool {
        if case .open = item.action { true } else { false }
    }
}
