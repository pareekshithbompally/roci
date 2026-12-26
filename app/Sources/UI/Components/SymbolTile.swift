import SwiftUI

/// An SF Symbol on a rounded tile: in the panes' art style, or white on a colour.
public struct SymbolTile: View {
    private let name: String
    @ScaledSize private var size: CGFloat
    private let tint: Color
    private let ground: TileGround?

    public init(_ name: String, size: CGFloat = IconSize.rowGlyph, tint: Color = Palette.accent) {
        self.name = name
        _size = ScaledSize(wrappedValue: size, limit: Layout.controlGrowth)
        self.tint = tint
        ground = nil
    }

    /// A white symbol on `ground`, as the iPhone's Settings has them.
    public init(_ name: String, size: CGFloat = IconSize.rowGlyph, ground: TileGround) {
        self.name = name
        _size = ScaledSize(wrappedValue: size, limit: Layout.controlGrowth)
        tint = Palette.onAccent
        self.ground = ground
    }

    public var body: some View {
        let shape = RoundedRectangle(cornerRadius: size * Radius.tileCorner, style: .continuous)
        Image(systemName: name)
            .symbolRenderingMode(.monochrome)
            .font(.system(size: size * IconSize.tileSymbol, weight: SymbolWeight.tile))
            .foregroundStyle(tint)
            .frame(width: size, height: size)
            .background {
                if let ground { shape.fill(ground.color.gradient) } else { shape.fill(Palette.tileGround) }
            }
            .overlay { if ground == nil { shape.strokeBorder(Palette.logoEdge) } }
            .accessibilityHidden(true)
    }
}

#Preview("Symbol tiles") {
    HStack(spacing: Spacing.small) {
        ForEach(["text.bubble", "bookmark", "brain", "textformat", "slider.horizontal.3", "server.rack"], id: \.self) {
            SymbolTile($0)
        }
        ForEach(TileGround.allCases, id: \.self) { SymbolTile("mic.fill", ground: $0) }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
