import Client
import Foundation
import Observation
import UI

/// Dictations (P430–P436): every dictation kept, newest first under its day and paged as it scrolls; the toolbar's
/// search asks the backend and shows its hits, matched words strong; one row open in place at a time. A notice about a
/// dictation that couldn't be pasted opens it here (`reveal`).
@Observable @MainActor
public final class DictationsViewModel {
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

    /// A day's rows, newest first.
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
    private(set) var pending: Task<Void, Never>?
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
    func trimToFirstPage() {
        listed.trimToFirstPage()
        found.trimToFirstPage()
    }

    /// Loads the first page, then follows the dictations kept and deleted after.
    public func load() async {
        await reload()
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .dictationSaved: await self?.reload()
                case .dictationDeleted(let id): self?.drop(id)
                default: break
                }
            }
        }
    }

    /// The first page again for what is shown, the rows after it kept.
    func reload() async {
        await shown.refresh()
    }

    /// The next page, while there is one and none is loading.
    public func loadMore() async {
        await shown.loadMore()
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
        pending?.cancel()
        let text = searchText
        guard !text.isEmpty else {
            searched = ""
            return
        }
        pending = Task { [weak self] in
            try? await Task.sleep(for: Motion.searchDebounce)
            guard !Task.isCancelled, let self else { return }
            searched = text
            await found.load(hits(for: text))
        }
    }

    public func select(_ id: String) { selection.select(id) }
    public func toggleDetails(_ id: String) { selection.toggleDetails(id) }
    public func toggleSelectedDetails() { selection.toggleSelectedDetails() }
    public func closeDetails() { selection.closeDetails() }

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

    /// Deletes the dictation asked about; when that fails the list comes back from the backend, with a note (P435).
    public func confirmDelete() async {
        guard let entry = deleting else { return }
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
