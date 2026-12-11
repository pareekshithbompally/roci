import SwiftUI

/// Where a paged list stands, for `PhasedList` to draw: the same phases on every list (sidebar, Dictations, ⌘K).
public enum ListPhase: Equatable, Sendable {
    /// The first page is loading: placeholder rows stand in for the rows (docs/UI.md §6).
    case firstLoad
    case loaded
    /// The rows are reloading (a new query, an update): they stay until the new ones replace them, no placeholders.
    case refreshing
    /// The next page is loading: placeholder rows stand under the rows.
    case loadingMore
    /// Nothing exists yet.
    case empty
    /// A search found nothing.
    case noMatch
    /// Loading failed, with the message to show.
    case failed(String)

    /// What the list shows, the one value its crossfade follows; refreshing, more loading and a failure stay content.
    public enum Stage: Equatable, Sendable {
        case loading, content, empty, noMatch
    }

    /// The note shown in place of the page (empty, no match), the outer containers' crossfade key; nil while the page
    /// shows, so its own placeholder-to-content swap is the only animation then.
    public var note: Stage? {
        stage == .empty || stage == .noMatch ? stage : nil
    }

    public var stage: Stage {
        switch self {
        case .firstLoad: .loading
        case .empty: .empty
        case .noMatch: .noMatch
        case .loaded, .refreshing, .loadingMore, .failed: .content
        }
    }

    /// The paging for `loadsMore`: no next page is asked for while any page is loading.
    public func paging(hasMore: Bool, loadMore: @escaping () -> Void) -> Paging {
        Paging(
            hasMore: hasMore, isLoading: self == .firstLoad || self == .refreshing || self == .loadingMore,
            loadMore: loadMore)
    }
}
