import SwiftUI

/// What every screen in the window's detail sits in: the page ground over the whole column, under a toolbar with no
/// band of its own, and the screen's title (docs/design-system.md §7). Screens never paint their ground, toolbar or
/// title themselves.
public struct Page<Content: View>: View {
    private let title: String
    private let content: Content

    public init(title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    public var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Palette.page)
            .navigationTitle(title)
            .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
    }
}

#Preview("Page", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    Page(title: "Upcoming") {
        EmptyState("Upcoming", systemImage: "calendar", message: "Nothing on the calendar.")
    }
}
