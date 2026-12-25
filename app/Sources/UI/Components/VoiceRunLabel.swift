import SwiftUI

/// The quiet line over the turns a voice conversation left in its chat.
public struct VoiceRunLabel: View {
    private let text: String

    public init(_ text: String) {
        self.text = text
    }

    public var body: some View {
        Label(text, systemImage: "waveform")
            .font(Typography.caption)
            .foregroundStyle(Palette.tertiaryText)
            .frame(maxWidth: .infinity)
    }
}

#Preview("Voice run label") {
    VoiceRunLabel("Voice conversation · 3 questions · 2 min").padding(Spacing.large).background(Palette.page)
}
