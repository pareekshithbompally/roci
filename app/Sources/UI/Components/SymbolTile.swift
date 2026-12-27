import SwiftUI

/// An SF Symbol on a rounded tile, as the panes' art draws its own: copper on the Mac, the text's colour on the iPhone.
public struct SymbolTile: View {
    private let name: String
    @ScaledSize private var size: CGFloat
    private let tint: Color

    public init(_ name: String, size: CGFloat = IconSize.rowGlyph, tint: Color = Palette.accent) {
        self.name = name
        _size = ScaledSize(wrappedValue: size, limit: Layout.controlGrowth)
        self.tint = tint
    }

    public var body: some View {
        let shape = RoundedRectangle(cornerRadius: size * Radius.tileCorner, style: .continuous)
        Image(systemName: name)
            .symbolRenderingMode(.monochrome)
            .font(.system(size: size * IconSize.tileSymbol, weight: SymbolWeight.tile))
            .foregroundStyle(tint)
            .frame(width: size, height: size)
            .background(Palette.tileGround, in: shape)
            .overlay { shape.strokeBorder(Palette.logoEdge) }
            .accessibilityHidden(true)
    }
}

#Preview("Symbol tiles") {
    HStack(spacing: Spacing.small) {
        ForEach(["text.bubble", "bookmark", "brain", "textformat", "slider.horizontal.3", "server.rack"], id: \.self) {
            SymbolTile($0)
        }
        SymbolTile("mic", tint: Palette.primaryText)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
