import SwiftUI

/// The composer's end button, 28 round: Send (copper, filled), Stop, Record (docs/design-system.md §5).
public struct RoundButton: View {
    private let systemImage: String
    private let tint: Color
    private let filled: Bool
    private let help: String
    private let action: () -> Void

    public init(systemImage: String, tint: Color, filled: Bool = false, help: String, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.tint = tint
        self.filled = filled
        self.help = help
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.system(size: IconSize.xSmall, weight: .semibold))
                .foregroundStyle(filled ? Palette.page : tint)
                .frame(width: Control.small, height: Control.small)
                .background(filled ? tint : .clear, in: .circle)
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(help)
    }
}

#Preview("Round buttons") {
    HStack(spacing: Spacing.small) {
        RoundButton(systemImage: "arrow.up", tint: Palette.copper, filled: true, help: "Send") {}
        RoundButton(systemImage: "stop.fill", tint: Palette.primaryText, help: "Stop") {}
        RoundButton(systemImage: "circle.fill", tint: Palette.recording, help: "Record") {}
    }
    .padding(Spacing.large)
    .background(Palette.raised)
}
