import SwiftUI

/// An SF Symbol on a rounded tile in the panes' art style: copper on `tileGround`, corners and edge as a logo tile's.
/// A Settings row's icon, so a settings list reads in one style, as System Settings does (docs/design-system.md §5).
public struct SymbolTile: View {
    private let name: String
    private let size: CGFloat

    public init(_ name: String, size: CGFloat = IconSize.rowGlyph) {
        self.name = name
        self.size = size
    }

    public var body: some View {
        let shape = RoundedRectangle(cornerRadius: size * Radius.tileCorner, style: .continuous)
        Image(systemName: name)
            .symbolRenderingMode(.monochrome)
            .font(.system(size: size * IconSize.tileSymbol, weight: SymbolWeight.tile))
            .foregroundStyle(Palette.copper)
            .frame(width: size, height: size)
            .background(Palette.tileGround, in: shape)
            .overlay(shape.strokeBorder(Palette.logoEdge))
            .accessibilityHidden(true)
    }
}

extension SymbolTile {
    /// The tile drawn into an image at `size`, for native menus, as a logo tile is (`LogoTile.menuImage`).
    @MainActor public static func menuImage(_ name: String, size: CGFloat = IconSize.small) -> Image {
        renderMenuImage(SymbolTile(name, size: size)) ?? Image(systemName: name)
    }
}

#Preview("Symbol tiles") {
    HStack(spacing: Spacing.small) {
        ForEach(["text.bubble", "bookmark", "brain", "textformat", "slider.horizontal.3", "server.rack"], id: \.self) {
            SymbolTile($0)
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
