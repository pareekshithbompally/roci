import SwiftUI

/// A small capsule label for a state: Ready, Transcribing 2/5, Failed.
public struct StatusBadge: View {
    public enum Tone: Sendable {
        case neutral, active, success, warning, failure
    }

    private let text: String
    private let tone: Tone
    private let systemImage: String?

    public init(_ text: String, tone: Tone = .neutral, systemImage: String? = nil) {
        self.text = text
        self.tone = tone
        self.systemImage = systemImage
    }

    public var body: some View {
        Label {
            Text(text)
        } icon: {
            if let systemImage { Image(systemName: systemImage) }
        }
        .labelStyle(.titleAndIcon)
        .font(Typography.badge)
        .foregroundStyle(color)
        .padding(.horizontal, Spacing.small)
        .padding(.vertical, Spacing.hairline)
        .background(tone.color.opacity(StatusBadge.Tone.tintStrength), in: .capsule)
        .accessibilityElement(children: .combine)
    }

    private var color: Color { tone.color }
}

extension StatusBadge.Tone {
    /// How strongly a tone's colour tints the ground it sits on (a badge, a notice).
    static let tintStrength = 0.14

    /// The tone's colour, for its text and symbol.
    var color: Color {
        switch self {
        case .neutral: Palette.secondaryText
        case .active: Palette.accent
        case .success: Palette.success
        case .warning: Palette.warning
        case .failure: Palette.failure
        }
    }
}

#Preview("Status badges") {
    HStack(spacing: Spacing.small) {
        StatusBadge("Off")
        StatusBadge("Transcribing", tone: .active)
        StatusBadge("On", tone: .success)
        StatusBadge("Needs key", tone: .warning)
        StatusBadge("Failed", tone: .failure, systemImage: "exclamationmark.triangle")
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
