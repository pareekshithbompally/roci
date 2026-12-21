import SwiftUI

/// Centres a page's content in its column with the page's gutter, and tells what is inside how much room the page has.
private struct PageColumn: ViewModifier {
    let width: CGFloat
    let alignment: Alignment
    @Environment(\.widthClass) private var widthClass

    func body(content: Content) -> some View {
        content
            .frame(maxWidth: width, alignment: alignment)
            .padding(.horizontal, widthClass.gutter)
            .frame(maxWidth: .infinity)
            .modifier(PageRoom(gutter: widthClass.gutter))
    }
}

extension View {
    /// Centres this in a page column, the chat's width unless given, with the page's gutter (design-system §7).
    public func pageColumn(_ width: CGFloat = Layout.pageColumn, alignment: Alignment = .center) -> some View {
        modifier(PageColumn(width: width, alignment: alignment))
    }
}
