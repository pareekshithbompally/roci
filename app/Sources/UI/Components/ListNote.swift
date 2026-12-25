import SwiftUI

/// What an empty list says: with a symbol, the `EmptyState` and its button; without, one quiet line as the sidebar's Recents says it.
public struct ListNote: View {
    private let title: String
    private let systemImage: String?
    private let message: String?
    private let action: (title: String, run: () -> Void)?

    /// `action`: the way to fill it, as a button under the message or after a quiet line.
    public init(
        _ title: String, systemImage: String? = nil, message: String? = nil,
        action: (title: String, run: () -> Void)? = nil
    ) {
        self.title = title
        self.systemImage = systemImage
        self.message = message
        self.action = action
    }

    public var body: some View {
        if let systemImage {
            EmptyState(
                title, systemImage: systemImage, message: message,
                action: action.map { PageAction($0.title, action: $0.run) })
        } else {
            HStack(spacing: Spacing.small) {
                Text(title).font(Typography.body).foregroundStyle(Palette.secondaryText)
                if let action { Button(action.title, action: action.run).buttonStyle(.chip) }
            }
            .padding(.horizontal, Spacing.snug)
        }
    }
}

#Preview("List notes", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    VStack(spacing: Spacing.large) {
        ListNote("Nothing here yet", systemImage: "tray", message: "What you keep shows here.")
        ListNote("No recordings or chats yet")
        ListNote("No skills yet", action: ("Add a Skill…", {}))
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
