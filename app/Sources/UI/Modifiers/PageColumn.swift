import SwiftUI

/// Centres a page's content in the page column (the chat's width) with the page's gutter: an item page's every part.
private struct PageColumn: ViewModifier {
    @Environment(\.widthClass) private var widthClass

    func body(content: Content) -> some View {
        content
            .frame(maxWidth: Layout.pageColumn)
            .padding(.horizontal, widthClass.gutter)
            .frame(maxWidth: .infinity)
    }
}

extension View {
    /// Centres this in the page column with the page's gutter (design-system §7, Item pages).
    public func pageColumn() -> some View {
        modifier(PageColumn())
    }
}
