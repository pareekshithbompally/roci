import SwiftUI

/// A small dot that says how a thing stands by its colour alone, never a button: connected, recording, paused.
public struct StateDot: View {
    private let color: Color
    private let label: String

    /// `label`: what the colour means, for VoiceOver.
    public init(_ color: Color, label: String) {
        self.color = color
        self.label = label
    }

    public var body: some View {
        Image(systemName: "circle.fill")
            .foregroundStyle(color)
            .font(Typography.caption)
            .accessibilityLabel(label)
    }
}

#Preview("State dots") {
    HStack(spacing: Spacing.medium) {
        StateDot(Palette.success, label: "Connected")
        StateDot(Palette.recording, label: "Recording")
        StateDot(Palette.secondaryText, label: "Paused")
    }
    .padding(Spacing.large)
    .background(Palette.raised)
}
