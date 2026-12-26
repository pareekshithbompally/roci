import Client
import Foundation
import Observation
import UI

/// Dictations: every dictation kept, newest first under its date and paged as it scrolls.
@Observable @MainActor
public final class DictationsViewModel {
    /// Where its list was left.
    let place = PagePlace()
    /// A row: a listed dictation, or a search hit's excerpt with its matched words.
    public struct Entry: Identifiable, Sendable, Hashable {
        public let id: String
        public let text: String
        /// The matched words in `text`, as UTF-8 byte ranges.
        public let ranges: [Range<Int>]
        public let at: Date
        /// The whole dictation, when it has been listed.
        public let dictation: Dictation?
    }

    /// A date's rows, newest first.
    public typealias Day = DayGroup<Entry>
    typealias Rows = PagedList<Entry, String, Void>

    private let client: any BackendClient
    /// Every dictation, newest first, a page at a time; kept while searching so clearing the search shows it at once.
    let listed: Rows
    /// The shown query's hits, a page at a time.
    let found: Rows
    public var query = "" {
        didSet { if query != oldValue { scheduleSearch() } }
    }
    /// The row the keys act on, and the one whose details show.
    public private(set) var selection = ListSelection()
    /// The query whose hits `found` holds; empty: the dictations show.
    private var searched = ""
    /// The last failed action, over the list.
    public var failure: String?
    /// Asked before it's deleted.
    public var deleting: Entry?
    /// The search waiting out the debounce.
    let typing = TypingPause()
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient) {
        self.client = client
        listed = Rows(failure: DictationsCopy.loadFailed) { after, limit in
            let page = try await client.listDictations(cursor: after, limit: limit)
            return .init(items: page.items.map(Entry.init(listed:)), next: page.next)
        }
        found = Rows(failure: DictationsCopy.loadFailed)
    }

    private var searchText: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isSearching: Bool { !searched.isEmpty }
    private var shown: Rows { isSearching ? found : listed }

    /// The rows shown: the shown query's hits, else the dictations.
    public var entries: [Entry] { shown.items }
    public var days: [Day] { Day.group(entries, by: \.at) }
    public var phase: ListPhase { shown.phase(matching: isSearching) }
    public var paging: Paging { shown.paging(matching: isSearching) }
    public var hasMore: Bool { shown.hasMore }

    /// Memory pressure: each list cut back to its first page.
    func trimToFirstPage() async {
        await listed.trimToFirstPage()
        await found.trimToFirstPage()
    }

    /// Loads the first page, then follows the dictations kept and deleted after.
    public func load() async {
        await reload()
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .dictationSaved, .lagged: await self?.reloadAll()
                case .dictationDeleted(let id): self?.drop(id)
                default: break
                }
            }
        }
    }

    /// The pages shown again.
    func reload() async {
        await shown.refresh()
    }

    /// Something was kept: the list under a search too, for when the search is cleared.
    private func reloadAll() async {
        await listed.refresh()
        if isSearching { await found.refresh() }
    }

    /// The next page, while there is one and none is loading.
    public func loadMore() async {
        await shown.loadMore()
    }

    /// All of `entry`'s words; nil, with a note, when they can't be read. A search's hit not listed yet has only an
    /// excerpt, so the list is read down to it.
    func readWhole(_ entry: Entry) async -> String? {
        if let whole = entry.dictation { return whole.text }
        failure = nil
        var read = -1
        while listed.items.count > read {
            if let found = listed.items.first(where: { $0.id == entry.id }) { return found.text }
            read = listed.items.count
            guard let last = listed.items.last, last.at >= entry.at else { break }
            await listed.loadMore()
        }
        failure = DictationsCopy.loadFailed
        return nil
    }

    /// A search's hits, each with its dictation when that has been listed.
    private func hits(for text: String) -> Rows.Fetch {
        { [client, listed] after, limit in
            let page = try await client.search(query: text, kinds: [.dictation], cursor: after, limit: limit)
            let known = Dictionary(
                listed.items.compactMap { entry in entry.dictation.map { (entry.id, $0) } },
                uniquingKeysWith: { a, _ in a })
            return .init(items: page.hits.map { Entry(hit: $0, dictation: known[$0.id]) }, next: page.next)
        }
    }

    private func scheduleSearch() {
        typing.cancel()
        let text = searchText
        guard !text.isEmpty else {
            searched = ""
            return
        }
        typing.restart { [weak self] in
            guard let self else { return }
            searched = text
            await found.load(hits(for: text))
        }
    }

    public func toggleDetails(_ id: String) { selection.toggleDetails(id) }
    public func toggleSelectedDetails() { selection.toggleSelectedDetails() }
    public func closeDetails(_ id: String) { selection.closeDetails(id) }

    /// Shows `id`'s details, from outside the screen (a notice's link, ⌘K), clearing a search that would hide it.
    public func reveal(_ id: String) {
        query = ""
        selection.reveal(id)
    }

    /// ↑↓ over the rows shown.
    public func move(_ step: Int) {
        selection.move(step, in: days.flatMap(\.items).map(\.id))
    }

    public var selected: Entry? { entries.first { $0.id == selection.selectedId } }

    /// Deletes `entry`; when that fails the list comes back from the backend, with a note (P435).
    public func delete(_ entry: Entry) async {
        deleting = nil
        drop(entry.id)
        do {
            try await client.deleteDictation(id: entry.id)
        } catch {
            failure = DictationsCopy.deleteFailed
            await reload()
        }
    }

    /// A dictation gone: out of both lists and the selection, without a read.
    private func drop(_ id: String) {
        listed.remove { $0.id == id }
        found.remove { $0.id == id }
        selection.forget(id)
    }
}

extension DictationsViewModel.Entry {
    init(listed dictation: Dictation) {
        self.init(id: dictation.id, text: dictation.text, ranges: [], at: dictation.createdAt, dictation: dictation)
    }

    init(hit: TextHit, dictation: Dictation?) {
        self.init(
            id: hit.id, text: hit.excerpt, ranges: hit.ranges.map(\.bytes), at: hit.at,
            dictation: dictation)
    }
}
