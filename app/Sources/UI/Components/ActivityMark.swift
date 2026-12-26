import SwiftUI

/// A live task's mark (its row, the activity button): one symbol in its state's colour, moving while work runs.
public struct ActivityMark: View {
    private let systemImage: String
    let tint: Color
    private let activity: SymbolActivity
    private let fraction: Double?

    /// `fraction`: how far the work has come, as a ring round it.
    public init(
        _ systemImage: String, tint: Color, activity: SymbolActivity = .none, fraction: Double? = nil
    ) {
        self.systemImage = systemImage
        self.tint = tint
        self.activity = activity
        self.fraction = fraction
    }

    public var body: some View {
        BoxedSymbol(systemImage)
            .foregroundStyle(tint)
            .symbolActivity(activity)
            .background { if let fraction { ProgressRing(fraction, size: Control.small, tint: tint) } }
            .accessibilityHidden(true)
    }
}

#Preview("Activity marks") {
    HStack(spacing: Spacing.small) {
        ActivityMark("arrow.down.circle", tint: Palette.accent, activity: .pulse)
        ActivityMark("arrow.down", tint: Palette.accent, fraction: 0.4)
        ActivityMark("record.circle.fill", tint: Palette.recording, activity: .pulse)
        ActivityMark("circle.dashed", tint: Palette.tertiaryText)
        ActivityMark("checkmark.circle.fill", tint: Palette.success)
        ActivityMark("exclamationmark.circle.fill", tint: Palette.failure)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
