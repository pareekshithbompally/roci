import SwiftUI

/// A failure shown where it happened, under the page header or the section it belongs to, the way System Settings
/// does: one red line with its symbol, no overlay (docs/design-system.md §7).
public struct FailureNote: View {
    private let text: String
    private let action: (title: String, run: () -> Void)?

    /// `action`: what the user can do about it, as a button after the line.
    public init(_ text: String, action: (title: String, run: () -> Void)? = nil) {
        self.text = text
        self.action = action
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            Label(text, systemImage: "exclamationmark.triangle")
                .font(Typography.callout)
                .foregroundStyle(Palette.failure)
            if let action { Button(action.title, action: action.run).buttonStyle(.chip) }
        }
        .padding(.horizontal, Spacing.xSmall)
    }
}

#Preview("Failure note") {
    FailureNote("Couldn’t delete it. Nothing was removed.")
        .padding(Spacing.large)
        .background(Palette.page)
}
