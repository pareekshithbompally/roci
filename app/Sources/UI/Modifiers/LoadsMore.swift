import SwiftUI

/// A list that loads in pages: whether there is more, whether a page is loading, and how to ask for the next one.
public struct Paging {
    /// How many rows one page reads, on every paged list.
    public static let pageSize = 30

    public let hasMore: Bool
    public let isLoading: Bool
    public let loadMore: () -> Void

    public init(hasMore: Bool, isLoading: Bool, loadMore: @escaping () -> Void) {
        self.hasMore = hasMore
        self.isLoading = isLoading
        self.loadMore = loadMore
    }
}

extension View {
    /// On a scroll view: asks for the next page once the end of the content comes within `Layout.loadMoreDistance` of
    /// the visible part, while there is more and nothing is loading; asks again after a page that still leaves the
    /// end in view.
    public func loadsMore(_ paging: Paging) -> some View {
        modifier(LoadsMore(paging: paging))
    }
}

private struct LoadsMore: ViewModifier {
    let paging: Paging
    @State private var nearEnd = false

    func body(content: Content) -> some View {
        content
            .onScrollGeometryChange(for: Bool.self) { geometry in
                let visibleEnd = geometry.contentOffset.y + geometry.containerSize.height
                return geometry.contentSize.height - visibleEnd < Layout.loadMoreDistance
            } action: { _, now in
                nearEnd = now
            }
            .onChange(of: nearEnd && paging.hasMore && !paging.isLoading, initial: true) { _, wants in
                if wants { paging.loadMore() }
            }
    }
}
