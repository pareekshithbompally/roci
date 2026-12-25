import Foundation
import Observation
import UI

/// A list read a page at a time from Rust, as every list screen reads one: a change re-reads the pages shown.
@Observable @MainActor
public final class PagedList<Item: Identifiable & Sendable, Cursor: Sendable, Summary: Sendable>
where Item.ID: Sendable {
    /// One page: its rows, where the next resumes (a cursor, a token, an offset; nil at the end), the list's counts.
    public struct Page: Sendable {
        public let items: [Item]
        public let next: Cursor?
        public let summary: Summary?

        public init(items: [Item], next: Cursor?, summary: Summary? = nil) {
            self.items = items
            self.next = next
            self.summary = summary
        }
    }

    /// Reads one page: `after` the cursor (nil: the first), at most `limit` rows.
    public typealias Fetch = @MainActor (_ after: Cursor?, _ limit: Int) async throws -> Page

    public private(set) var items: [Item] = []
    /// The latest summary a page brought.
    public private(set) var summary: Summary?
    private var next: Cursor?
    private var fetch: Fetch
    private let failureText: String
    private var hasLoaded = false
    private var isLoading = false
    private var isLoadingMore = false
    private var loadFailure: String?
    /// Bumped by every read, so a page that answers after a newer read began is dropped.
    private var generation = 0

    /// `failure`: what the list says when a page can't be read.
    public init(failure: String, fetch: @escaping Fetch) {
        failureText = failure
        self.fetch = fetch
    }

    /// A list with nothing to read until `load` gives it its fetch (a search, before anything is typed).
    public convenience init(failure: String) {
        self.init(failure: failure) { _, _ in Page(items: [], next: nil) }
    }

    public var hasMore: Bool { next != nil }

    /// Where the list stands; `matching`: a search or filter is on, so finding nothing reads as no match.
    public func phase(matching: Bool = false) -> ListPhase {
        if let loadFailure { return .failed(loadFailure) }
        if !hasLoaded { return .firstLoad }
        if isLoadingMore { return .loadingMore }
        if items.isEmpty { return matching ? .noMatch : .empty }
        return isLoading ? .refreshing : .loaded
    }

    /// What the page's `loadsMore` follows: the next page once the end comes near, never two at once.
    public func paging(matching: Bool = false) -> Paging {
        phase(matching: matching).paging(hasMore: hasMore) { [weak self] in Task { await self?.loadMore() } }
    }

    /// A new list (another query, folder or filter) from `fetch`: the rows shown stay until its first page answers.
    public func load(_ fetch: @escaping Fetch) async {
        self.fetch = fetch
        await read(after: nil, limit: Paging.pageSize)
    }

    /// Something changed: every page shown again in one read, so no row is lost or skipped as others come, go or move.
    public func refresh() async {
        let pages = max((items.count + Paging.pageSize - 1) / Paging.pageSize, 1)
        await read(after: nil, limit: pages * Paging.pageSize)
    }

    /// The next page, while there is one and nothing is loading.
    public func loadMore() async {
        guard let next, !isLoading else { return }
        await read(after: next, limit: Paging.pageSize)
    }

    /// Rows gone here (deleted, their chat deleted): out of the list at once.
    public func remove(where gone: (Item) -> Bool) {
        items.removeAll(where: gone)
    }

    /// Memory pressure: only the first page kept, read again so the next follows on from it.
    public func trimToFirstPage() async {
        guard !isLoading, items.count > Paging.pageSize else { return }
        items = Array(items.prefix(Paging.pageSize))
        await refresh()
    }

    /// A row changed here (ticked, its state known from an event): in place, without a read.
    public func update(_ id: Item.ID, _ change: (inout Item) -> Void) {
        guard let index = items.firstIndex(where: { $0.id == id }) else { return }
        change(&items[index])
    }

    private func read(after cursor: Cursor?, limit: Int) async {
        generation += 1
        let current = generation
        isLoading = true
        isLoadingMore = cursor != nil
        do {
            let page = try await fetch(cursor, limit)
            guard current == generation else { return }
            accept(page, appending: cursor != nil)
            loadFailure = nil
        } catch {
            guard current == generation else { return }
            loadFailure = failureText
        }
        hasLoaded = true
        isLoading = false
        isLoadingMore = false
    }

    /// A page in: after the rows shown, or in their place.
    private func accept(_ page: Page, appending: Bool) {
        if let summary = page.summary { self.summary = summary }
        next = page.next
        guard appending else { return items = page.items }
        let shown = Set(items.map(\.id))
        items += page.items.filter { !shown.contains($0.id) }
    }
}

extension PagedList.Page where Item: Identifiable {
    /// A page whose rows resume from the last row's cursor, the next only when this one came back full.
    public static func resuming(_ items: [Item], limit: Int, summary: Summary? = nil, cursor: (Item) -> Cursor) -> Self
    {
        Self(items: items, next: items.count == limit ? items.last.map(cursor) : nil, summary: summary)
    }
}
