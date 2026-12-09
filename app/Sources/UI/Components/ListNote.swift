import SwiftUI

/// What an empty list says (nothing yet, or no match): with a symbol, the `EmptyState`; without, one quiet line as the
/// sidebar's Recents says it.
public struct ListNote: View {
    private let title: String
    private let systemImage: String?
    private let message: String?

    public init(_ title: String, systemImage: String? = nil, message: String? = nil) {
        self.title = title
        self.systemImage = systemImage
        self.message = message
    }

    public var body: some View {
        if let systemImage {
            EmptyState(title, systemImage: systemImage, message: message)
        } else {
            Text(title)
                .font(Typography.body)
                .foregroundStyle(Palette.secondaryText)
                .padding(.horizontal, Spacing.snug)
        }
    }
}

#Preview("List notes", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    VStack(spacing: Spacing.large) {
        ListNote("Nothing here yet", systemImage: "tray", message: "What you keep shows here.")
        ListNote("No recordings or chats yet")
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
