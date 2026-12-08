import SwiftUI

/// Where a paged list stands, for `PhasedList` to draw: the same phases on every list (sidebar, Dictations, ⌘K).
public enum ListPhase: Equatable, Sendable {
    /// The first page is loading: placeholders stand in for the rows.
    case firstLoad
    case loaded
    /// The next page is loading: placeholder rows stand under the rows.
    case loadingMore
    /// Nothing exists yet.
    case empty
    /// A search found nothing.
    case noMatch
    /// Loading failed, with the message to show.
    case failed(String)

    /// The paging for the scroll view's `loadsMore`: a page is loading in the first-load and loading-more phases.
    public func paging(hasMore: Bool, loadMore: @escaping () -> Void) -> Paging {
        Paging(hasMore: hasMore, isLoading: self == .firstLoad || self == .loadingMore, loadMore: loadMore)
    }
}
