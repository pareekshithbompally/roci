import SwiftUI

/// A round icon button: Send (filled), Stop, Record.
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
                .font(Typography.body.weight(.semibold))
                .foregroundStyle(filled ? Palette.window : tint)
                .frame(width: Layout.composerControl, height: Layout.composerControl)
                .background(filled ? tint : Palette.fill, in: .circle)
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(help)
    }
}
