import SwiftUI

/// A square icon button, 28 high (docs/design-system.md §5). Its tone says what it does: neutral (secondary until
/// hovered: info, more), accent (copper: a positive step such as Download), or destructive (red: Delete, Remove).
public struct IconButton: View {
    public enum Tone: Sendable {
        case neutral, accent, destructive
    }

    private let systemImage: String
    private let help: String
    private let tone: Tone
    private let action: () -> Void
    @State private var isHovered = false

    public init(_ systemImage: String, help: String, tone: Tone = .neutral, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.help = help
        self.tone = tone
        self.action = action
    }

    private var color: Color {
        switch tone {
        case .neutral: isHovered ? Palette.primaryText : Palette.secondaryText
        case .accent: Palette.copper
        case .destructive: Palette.failure
        }
    }

    public var body: some View {
        Button(action: action) {
            // Every symbol fits one glyph box, so a tall one (copy) or a wide one (speaker) matches the rest in size.
            Image(systemName: systemImage)
                .resizable()
                .fontWeight(SymbolWeight.line)
                .scaledToFit()
                .frame(width: IconSize.glyphBox, height: IconSize.glyphBox)
                .foregroundStyle(color)
                .frame(width: Control.small, height: Control.small)
                .background(isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        .help(help)
        .accessibilityLabel(help)
    }
}

#Preview("Icon buttons") {
    HStack(spacing: Spacing.hairline) {
        IconButton("square.and.pencil", help: "New chat") {}
        IconButton("plus", help: "Add") {}
        IconButton("minus.circle", help: "Remove") {}
        IconButton("info.circle", help: "About this model") {}
        IconButton("arrow.down.circle", help: "Download", tone: .accent) {}
        IconButton("trash", help: "Delete", tone: .destructive) {}
    }
    .padding(Spacing.large)
    .background(Palette.sidebar)
}
