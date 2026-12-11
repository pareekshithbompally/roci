import SwiftUI

/// A list that loads in pages: whether there is more, whether a page is loading, and how to ask for the next one.
public struct Paging {
    /// How many rows one page reads, on every paged list.
    public static let pageSize = 30
    /// How many turns one page of a meeting's transcript reads.
    public static let transcriptPageSize = 100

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
    /// On a scroll view: asks for the next page once its `edge` (the end, or the top for older messages) comes within
    /// one screen's height of the visible part, while there is more and nothing is loading; again while it stays near.
    public func loadsMore(_ paging: Paging, edge: VerticalEdge = .bottom) -> some View {
        modifier(LoadsMore(paging: paging, edge: edge))
    }
}

private struct LoadsMore: ViewModifier {
    let paging: Paging
    let edge: VerticalEdge
    @State private var nearEdge = false

    func body(content: Content) -> some View {
        content
            .onScrollGeometryChange(for: Bool.self) { geometry in
                let screen = geometry.containerSize.height
                switch edge {
                case .top: return geometry.contentOffset.y < screen
                case .bottom: return geometry.contentSize.height - (geometry.contentOffset.y + screen) < screen
                }
            } action: { _, now in
                nearEdge = now
            }
            .onChange(of: nearEdge && paging.hasMore && !paging.isLoading, initial: true) { _, wants in
                if wants { paging.loadMore() }
            }
    }
}
