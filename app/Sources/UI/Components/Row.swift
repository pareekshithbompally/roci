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
    private let systemImage: String?
    private let tint: Color
    private let size: Size
    private let isSelected: Bool
    private let trailing: Trailing
    @State private var isHovered = false

    public init(
        _ title: String, systemImage: String? = nil, tint: Color = Palette.secondaryText, size: Size = .regular,
        isSelected: Bool = false, @ViewBuilder trailing: () -> Trailing
    ) {
        self.title = title
        self.systemImage = systemImage
        self.tint = tint
        self.size = size
        self.isSelected = isSelected
        self.trailing = trailing()
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            if let systemImage {
                Image(systemName: systemImage)
                    .symbolRenderingMode(.monochrome)
                    .fontWeight(.light)
                    .font(.system(size: IconSize.xSmall))
                    .foregroundStyle(tint)
                    .frame(width: IconSize.small)
            }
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

extension Row where Trailing == EmptyView {
    public init(
        _ title: String, systemImage: String? = nil, tint: Color = Palette.secondaryText, size: Size = .regular,
        isSelected: Bool = false
    ) {
        self.init(title, systemImage: systemImage, tint: tint, size: size, isSelected: isSelected) { EmptyView() }
    }
}
