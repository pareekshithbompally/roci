import SwiftUI

/// Where a paged list stands, for `PhasedList` to draw: the same phases on every list (sidebar, Dictations, ⌘K).
public enum ListPhase: Equatable, Sendable {
    /// The first page is loading: placeholders stand in for the rows.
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

    /// The paging for `loadsMore`: no next page is asked for while any page is loading.
    public func paging(hasMore: Bool, loadMore: @escaping () -> Void) -> Paging {
        Paging(
            hasMore: hasMore, isLoading: self == .firstLoad || self == .refreshing || self == .loadingMore,
            loadMore: loadMore)
    }
}
