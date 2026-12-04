import SwiftUI

/// A one-line row (sidebar, menus): an optional icon and the title, 32 high, hover and selected grounds
/// (docs/design-system.md §5). A row without an icon starts its title at the leading edge.
public struct Row<Trailing: View>: View {
    public enum Size {
        /// Sidebar and menu rows: body type, 32 high.
        case regular
        /// Rows inside content (thinking, tools, suggestions): callout type, 28 high.
        case compact
    }

    private let title: String
    private let glyph: Glyph?
    private let tint: Color
    private let size: Size
    private let isSelected: Bool
    private let trailing: Trailing
    @State private var isHovered = false

    public init(
        _ title: String, glyph: Glyph?, tint: Color = Palette.secondaryText, size: Size = .regular,
        isSelected: Bool = false, @ViewBuilder trailing: () -> Trailing
    ) {
        self.title = title
        self.glyph = glyph
        self.tint = tint
        self.size = size
        self.isSelected = isSelected
        self.trailing = trailing()
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            glyph?.view(size: IconSize.small, tint: tint)
            Text(title).lineLimit(1).truncationMode(.tail)
            Spacer(minLength: 0)
            trailing
        }
        .font(size == .regular ? Typography.body : Typography.callout)
        .foregroundStyle(Palette.primaryText)
        .padding(.horizontal, Spacing.snug)
        .padding(.vertical, size == .regular ? Spacing.xSmall : Spacing.hairline)
        .frame(minHeight: size == .regular ? Control.medium : Control.small)
        .background(ground, in: .rect(cornerRadius: Radius.small))
        .contentShape(.rect)
        .onHover { isHovered = $0 }
    }

    private var ground: Color {
        isSelected ? Palette.pressed : isHovered ? Palette.fill : .clear
    }
}

extension Row {
    /// A row led by an SF Symbol.
    public init(
        _ title: String, systemImage: String? = nil, tint: Color = Palette.secondaryText, size: Size = .regular,
        isSelected: Bool = false, @ViewBuilder trailing: () -> Trailing
    ) {
        self.init(
            title, glyph: systemImage.map(Glyph.symbol), tint: tint, size: size, isSelected: isSelected,
            trailing: trailing)
    }
}

extension Row where Trailing == EmptyView {
    public init(
        _ title: String, systemImage: String? = nil, tint: Color = Palette.secondaryText, size: Size = .regular,
        isSelected: Bool = false
    ) {
        self.init(title, systemImage: systemImage, tint: tint, size: size, isSelected: isSelected) { EmptyView() }
    }

    public init(_ title: String, glyph: Glyph?, size: Size = .regular, isSelected: Bool = false) {
        self.init(title, glyph: glyph, size: size, isSelected: isSelected) { EmptyView() }
    }
}

#Preview("Rows") {
    VStack(spacing: 0) {
        Row("Search", systemImage: "magnifyingglass") { KeyCaps(["⌘", "K"]) }
        Row("Selected", systemImage: "checklist", isSelected: true)
        Row("Weekly standup", systemImage: "waveform")
        Row("Launch checklist", systemImage: "bubble.left")
        Row(
            "A very long title that has to truncate before it reaches the edge of the sidebar",
            systemImage: "bubble.left")
        Row("Failed recording", systemImage: "exclamationmark.circle", tint: Palette.failure)
        Row("GPT-4.1 mini", glyph: .logo("openai"))
        Row("Compact row", systemImage: "sparkle", size: .compact)
    }
    .frame(width: Layout.sidebarIdeal)
    .padding(Spacing.small)
    .background(Palette.sidebar)
}
