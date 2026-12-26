import SwiftUI

/// A square icon button, 28 high (docs/design-system.md §5).
public struct IconButton: View {
    public enum Tone: Sendable {
        case neutral, accent, destructive
    }

    private let systemImage: String
    private let help: String
    private let tone: Tone
    private let action: () -> Void

    public init(_ systemImage: String, help: String, tone: Tone = .neutral, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.help = help
        self.tone = tone
        self.action = action
    }

    public var body: some View {
        Button(action: action) { BoxedSymbol(systemImage) }
            .buttonStyle(IconButtonStyle(tone: tone))
            .help(help)
            .accessibilityLabel(help)
    }
}

/// An icon button's look, for any button whose label is one symbol (a `MenuButton`'s ⋯ too): square, quiet until hovered.
public struct IconButtonStyle: ButtonStyle {
    let tone: IconButton.Tone

    public init(tone: IconButton.Tone = .neutral) {
        self.tone = tone
    }

    public func makeBody(configuration: Configuration) -> some View {
        IconButtonFace(label: configuration.label, tone: tone)
    }
}

extension ButtonStyle where Self == IconButtonStyle {
    public static var icon: IconButtonStyle { IconButtonStyle() }
}

private struct IconButtonFace<Label: View>: View {
    let label: Label
    let tone: IconButton.Tone
    @State private var isHovered = false
    @ScaledSize(limit: Layout.controlGrowth) private var side = Control.small

    private var color: Color {
        switch tone {
        case .neutral: isHovered ? Palette.primaryText : Palette.secondaryText
        case .accent: Palette.accent
        case .destructive: Palette.failure
        }
    }

    var body: some View {
        label
            .foregroundStyle(color)
            .frame(width: side, height: side)
            .background(isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
            .touchTarget()
            .onHover { isHovered = $0 }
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
