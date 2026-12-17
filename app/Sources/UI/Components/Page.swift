import SwiftUI

/// What every screen in the window's detail sits in.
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
