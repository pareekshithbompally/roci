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
        .font(Typography.caption.weight(.medium))
        .foregroundStyle(color)
        .padding(.horizontal, Spacing.small)
        .padding(.vertical, Spacing.hairline)
        .background(color.opacity(Self.tintStrength), in: .capsule)
        .accessibilityElement(children: .combine)
    }

    /// How strongly the badge's colour tints its ground.
    private static let tintStrength = 0.14

    private var color: Color {
        switch tone {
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
