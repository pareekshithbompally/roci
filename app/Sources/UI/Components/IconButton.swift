import SwiftUI

/// A square icon button, 28 high: secondary until hovered (docs/design-system.md §5).
public struct IconButton: View {
    private let systemImage: String
    private let help: String
    private let action: () -> Void
    @State private var isHovered = false

    public init(_ systemImage: String, help: String, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.help = help
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .fontWeight(.light)
                .font(.system(size: IconSize.small))
                .foregroundStyle(isHovered ? Palette.primaryText : Palette.secondaryText)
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
    }
    .padding(Spacing.large)
    .background(Palette.sidebar)
}
