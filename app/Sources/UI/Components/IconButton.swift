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
            Image(systemName: systemImage)
                .fontWeight(SymbolWeight.line)
                .font(.system(size: IconSize.small))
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

/// A menu behind an icon button (a reply's ⋯ details): the same face as `IconButton`, a native menu on click.
public struct IconMenu<Content: View>: View {
    private let systemImage: String
    private let help: String
    private let content: Content
    @State private var isHovered = false

    public init(_ systemImage: String, help: String, @ViewBuilder content: () -> Content) {
        self.systemImage = systemImage
        self.help = help
        self.content = content()
    }

    public var body: some View {
        Menu {
            content
        } label: {
            Image(systemName: systemImage)
                .fontWeight(SymbolWeight.line)
                .font(.system(size: IconSize.small))
                .foregroundStyle(isHovered ? Palette.primaryText : Palette.secondaryText)
                .frame(width: Control.small, height: Control.small)
                .background(isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
                .contentShape(.rect)
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .onHover { isHovered = $0 }
        .help(help)
        .accessibilityLabel(help)
    }
}

#Preview("Icon menu") {
    IconMenu("ellipsis", help: "Details") {
        Text("GPT-4.1 mini")
        Text("Today at 10:42")
    }
    .padding(Spacing.large)
    .background(Palette.page)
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
