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

    // The button after the line where it fits on one line; under it, the line wrapping, where it doesn't (a narrow pane).
    public var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Spacing.small) {
                label; button
            }
            VStack(alignment: .leading, spacing: Spacing.small) {
                label; button
            }
        }
        .padding(.horizontal, Spacing.xSmall)
    }

    private var label: some View {
        Label(text, systemImage: "exclamationmark.triangle")
            .font(Typography.callout)
            .foregroundStyle(Palette.failure)
            .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder private var button: some View {
        if let action { Button(action.title, action: action.run).buttonStyle(.chip) }
    }
}

#Preview("Failure note") {
    FailureNote("Couldn’t delete it. Nothing was removed.")
        .padding(Spacing.large)
        .background(Palette.page)
}
