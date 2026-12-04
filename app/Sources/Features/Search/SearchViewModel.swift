import Client
import Foundation
import Observation

/// The ⌘K palette (the old app's command palette): before anything is typed, recent meetings and chats, actions and
/// destinations; once typed, the meetings and chats that match (5 of each) and the commands whose names do.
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
    public private(set) var hits: [SessionHit] = []
    public private(set) var isSearching = false
    public private(set) var failure: ClientError?
    /// The highlighted row, moved with ↑ and ↓.
    public var selection: PaletteItem.ID?

    private let client: any BackendClient
    private let recents: [SessionItem]
    private let commands: [PaletteItem]
    private var pending: Task<Void, Never>?

    static let debounce: Duration = .milliseconds(150)
    static let recentCount = 5
    static let resultsPerKind = 5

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
        let meetings = hits.filter { $0.sourceType == "meeting" }.prefix(Self.resultsPerKind).map(Self.item)
        let chats = hits.filter { $0.sourceType != "meeting" }.prefix(Self.resultsPerKind).map(Self.item)
        let matching = commands.filter { $0.title.lowercased().contains(text) }
        return [
            Group(title: String(localized: "Meetings"), items: Array(meetings)),
            Group(title: String(localized: "Chats"), items: Array(chats)),
            Group(title: String(localized: "Commands"), items: matching),
        ].filter { !$0.items.isEmpty }
    }

    public var items: [PaletteItem] { groups.flatMap(\.items) }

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
        guard !text.isEmpty else {
            hits = []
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
            hits = try await client.searchSessions(query: text, limit: Self.resultsPerKind * 2)
            failure = nil
        } catch let error as ClientError {
            failure = error
        } catch {}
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

    private static func item(_ hit: SessionHit) -> PaletteItem {
        let destination: Destination =
            hit.sourceType == "meeting" ? .meeting(id: hit.sourceId) : .chat(id: hit.sourceId)
        return PaletteItem(
            id: hit.sourceType + ":" + hit.sourceId, title: hit.title, detail: hit.excerpt,
            systemImage: SessionSymbol.of(sourceType: hit.sourceType), action: .open(destination))
    }

    private static func isNavigation(_ item: PaletteItem) -> Bool {
        if case .open = item.action { true } else { false }
    }
}
