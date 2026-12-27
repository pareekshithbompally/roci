import SwiftUI

/// The quiet line over a chat's turn: a voice conversation that starts there, or the model the chat goes on with.
public struct TurnLabel: View {
    private let text: String
    private let systemImage: String?

    public init(_ text: String, systemImage: String? = nil) {
        self.text = text
        self.systemImage = systemImage
    }

    public var body: some View {
        HStack(spacing: Spacing.xSmall) {
            if let systemImage { Image(systemName: systemImage).accessibilityHidden(true) }
            Text(text)
        }
        .font(Typography.caption)
        .foregroundStyle(Palette.tertiaryText)
        .frame(maxWidth: .infinity)
    }
}

#Preview("Turn label") {
    VStack(spacing: Spacing.large) {
        TurnLabel("Voice conversation · 3 questions · 2 min", systemImage: "waveform")
        TurnLabel("Now using GPT-4.1")
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
