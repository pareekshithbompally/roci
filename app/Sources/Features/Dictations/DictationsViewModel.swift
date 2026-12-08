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

    /// How many dictations or hits one page asks for.
    static let pageSize = 50

    private let client: any BackendClient
    public private(set) var dictations: [Dictation] = []
    public private(set) var hits: [TextHit] = []
    public var query = "" {
        didSet { if query != oldValue { scheduleSearch() } }
    }
    /// The row the keys act on, and the one open in place (at most one).
    public private(set) var selectedId: String?
    public private(set) var openId: String?
    /// A page is loading (the first one until `load` ends).
    public private(set) var isLoading = true
    /// The first page has answered once; until then the list shows placeholders.
    private var hasLoaded = false
    /// The next page is loading (placeholder rows under the rows).
    private var isLoadingMore = false
    /// The query whose rows are shown: kept until a new query's first page replaces them.
    private var shownText = ""
    /// Why the last page couldn't load.
    public private(set) var loadFailure: String?
    /// The last failed action, over the list.
    public var failure: String?
    /// Asked before it's deleted.
    public var deleting: Entry?
    private var listNext: String?
    private var searchNext: String?
    /// Bumped by every reload, so a page that answers late for an older one is dropped.
    private var generation = 0
    /// The search waiting out the debounce.
    private(set) var pending: Task<Void, Never>?
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient) {
        self.client = client
    }

    private var searchText: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isSearching: Bool { !shownText.isEmpty }

    /// The rows shown: the shown query's hits, else the dictations.
    public var entries: [Entry] {
        guard isSearching else {
            return dictations.map { Entry(id: $0.id, text: $0.text, ranges: [], at: $0.createdAt, dictation: $0) }
        }
        return hits.map { hit in
            Entry(
                id: hit.id, text: hit.excerpt, ranges: hit.ranges.map { $0.start..<$0.end }, at: hit.at,
                dictation: dictations.first { $0.id == hit.id })
        }
    }

    public var days: [Day] { Day.group(entries, by: \.at) }

    public var phase: ListPhase {
        if let loadFailure { return .failed(loadFailure) }
        if !hasLoaded { return .firstLoad }
        if isLoadingMore { return .loadingMore }
        if entries.isEmpty { return isSearching ? .noMatch : .empty }
        return isLoading ? .refreshing : .loaded
    }

    public var hasMore: Bool { (isSearching ? searchNext : listNext) != nil }

    /// Loads the first page, then follows the dictations kept and deleted after.
    public func load() async {
        await reload()
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .dictationSaved, .dictationDeleted: await self?.reload()
                default: break
                }
            }
        }
    }

    /// The first pages again, as many rows as are shown, for the query as it is now.
    func reload() async {
        await fetch(after: nil)
    }

    /// The next page, while there is one and none is loading.
    public func loadMore() async {
        guard hasMore, !isLoading else { return }
        await fetch(after: isSearching ? searchNext : listNext)
    }

    private func fetch(after cursor: String?) async {
        generation += 1
        let current = generation
        let text = searchText
        let shown = text == shownText ? (text.isEmpty ? dictations.count : hits.count) : 0
        let limit = cursor == nil ? max(Self.pageSize, shown) : Self.pageSize
        isLoading = true
        isLoadingMore = cursor != nil
        do {
            if text.isEmpty {
                let page = try await client.listDictations(cursor: cursor, limit: limit)
                guard current == generation else { return }
                dictations = cursor == nil ? page.items : dictations + page.items
                listNext = page.next
            } else {
                let page = try await client.search(query: text, kinds: [.dictation], cursor: cursor, limit: limit)
                guard current == generation else { return }
                hits = cursor == nil ? page.hits : hits + page.hits
                searchNext = page.next
            }
            if cursor == nil { shownText = text }
            loadFailure = nil
        } catch {
            guard current == generation else { return }
            loadFailure = DictationsCopy.loadFailed
        }
        hasLoaded = true
        isLoading = false
        isLoadingMore = false
    }

    private func scheduleSearch() {
        pending?.cancel()
        guard !searchText.isEmpty else {
            shownText = ""
            hits = []
            searchNext = nil
            // The dictations are kept while searching, so clearing the search shows them at once.
            generation += 1
            isLoading = false
            loadFailure = nil
            return
        }
        isLoading = true
        pending = Task { [weak self] in
            try? await Task.sleep(for: Motion.searchDebounce)
            guard !Task.isCancelled else { return }
            await self?.reload()
        }
    }

    /// A click: selects `id` and opens it, or closes it when it's open.
    public func toggle(_ id: String) {
        selectedId = id
        openId = openId == id ? nil : id
    }

    /// Return: opens the selected row, or closes it.
    public func toggleSelected() {
        if let selectedId { toggle(selectedId) }
    }

    /// Opens `id`, from outside the screen (a notice's link, ⌘K), clearing a search that would hide it.
    public func reveal(_ id: String) {
        query = ""
        selectedId = id
        openId = id
    }

    /// Selects the next (`step` 1) or previous (-1) row shown, or the first when none is; an open row moves with it.
    public func move(_ step: Int) {
        let ids = days.flatMap(\.items).map(\.id)
        guard !ids.isEmpty else { return }
        let next = selectedId.flatMap { ids.firstIndex(of: $0) }.map { ids[min(max($0 + step, 0), ids.count - 1)] }
        let wasOpen = openId != nil
        selectedId = next ?? ids.first
        if wasOpen { openId = selectedId }
    }

    public var selected: Entry? { entries.first { $0.id == selectedId } }

    /// Deletes the dictation asked about; when that fails the list comes back from the backend, with a note (P435).
    public func confirmDelete() async {
        guard let entry = deleting else { return }
        deleting = nil
        dictations.removeAll { $0.id == entry.id }
        hits.removeAll { $0.id == entry.id }
        if openId == entry.id { openId = nil }
        if selectedId == entry.id { selectedId = nil }
        do {
            try await client.deleteDictation(id: entry.id)
        } catch {
            failure = DictationsCopy.deleteFailed
            await reload()
        }
    }
}
