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
            // Under the bars and the keyboard too, whose round corners show it.
            .background { Palette.page.ignoresSafeArea() }
            .navigationTitle(title)
            .runsUnderItsBars()
    }
}

extension View {
    /// Content runs on under the bars' floating buttons: the Mac's toolbar has no ground; an iPhone's edges fade softly,
    /// where the system's own choice can be a strip that cuts the content off.
    fileprivate func runsUnderItsBars() -> some View {
        #if os(macOS)
            toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        #else
            scrollEdgeEffectStyle(.soft, for: .all)
        #endif
    }
}

#Preview("Page", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    Page(title: "Upcoming") {
        EmptyState("Upcoming", systemImage: "calendar", message: "Nothing on the calendar.")
    }
}
