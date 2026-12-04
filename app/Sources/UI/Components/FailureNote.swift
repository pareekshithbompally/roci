import SwiftUI

/// A failure shown where it happened, under the page header or the section it belongs to, the way System Settings
/// does: one red line with its symbol, no overlay (docs/design-system.md §7).
public struct FailureNote: View {
    private let text: String

    public init(_ text: String) {
        self.text = text
    }

    public var body: some View {
        Label(text, systemImage: "exclamationmark.triangle")
            .font(Typography.callout)
            .foregroundStyle(Palette.failure)
            .padding(.horizontal, Spacing.xSmall)
    }
}

#Preview("Failure note") {
    FailureNote("Couldn’t delete it. Nothing was removed.")
        .padding(Spacing.large)
        .background(Palette.page)
}
