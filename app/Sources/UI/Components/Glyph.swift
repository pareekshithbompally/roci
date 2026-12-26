import SwiftUI

/// What leads a row or a menu item: an SF Symbol, a brand's logo, a piece of art (a pane's icon) or the app's mark.
public enum Glyph {
    case symbol(String)
    /// A brand's logo tile (`LogoTile`), by name.
    case logo(String)
    case art(Image)
    /// The app's mark (`AppMark`).
    case mark
    /// The app's mark as the connection's sign (`ConnectionMark`), never under `IconSize.connection`.
    case connection(isConnected: Bool)
    /// A step's place in what to do.
    case number(Int)
    /// How far something has come; nil while that isn't known.
    case progress(Double?)
    /// A person's initials (`NameBadge`), at a card's size.
    case person(String)

    /// How a list draws its glyphs: one style per list.
    public enum Style {
        /// A symbol in the row's own font and weight, so it balances with its title (sidebar, palette, menus).
        case line
        /// A symbol on a tile in the panes' art style (Settings rows, as System Settings does).
        case tile
        /// One colour on an accent ground: a symbol, or the mark, in `tint` (a floating button).
        case solid
        /// A white symbol on a coloured tile (the iPhone's rows).
        case color(TileGround)
    }

    /// Draws the glyph in `style`, a line symbol in `tint`, in a column `size` wide.
    @MainActor @ViewBuilder
    public func view(style: Style, tint: Color, size: CGFloat = IconSize.rowGlyph) -> some View {
        switch (self, style) {
        case (.symbol(let name), .line):
            Image(systemName: name)
                .symbolRenderingMode(.monochrome)
                .imageScale(.medium)
                .foregroundStyle(tint)
                .frame(height: size)
                .glyphColumn(size)
        case (.symbol(let name), .tile):
            SymbolTile(name, size: size, tint: tint)
        case (.symbol(let name), .color(let ground)):
            SymbolTile(name, size: size, ground: ground)
        case (.symbol(let name), .solid):
            Image(systemName: name)
                .font(.system(size: size * IconSize.tileSymbol, weight: SymbolWeight.control))
                .foregroundStyle(tint)
                .frame(width: size, height: size)
        case (.mark, .solid):
            AppMark(size: size, tint: tint)
        case (.logo(let name), _):
            LogoTile(name, size: size)
        case (.number(let number), _):
            NumberMark(number, size: size)
        case (.progress(let fraction), _):
            Group {
                if let fraction { ProgressRing(fraction) } else { ProgressView() }
            }
            .frame(height: size)
            .glyphColumn(size)
        case (.person(let name), _):
            NameBadge(.person(name))
        case (.mark, _):
            AppMark(size: size)
        case (.connection(let isConnected), _):
            ConnectionMark(size: max(size, IconSize.connection), isConnected: isConnected)
        case (.art(let image), _):
            image.resizable().interpolation(.high).aspectRatio(contentMode: .fit).frame(width: size, height: size)
        }
    }
}

/// A step's number on a copper circle.
private struct NumberMark: View {
    private let number: Int
    @ScaledSize private var size: CGFloat

    init(_ number: Int, size: CGFloat) {
        self.number = number
        _size = ScaledSize(wrappedValue: size, limit: Layout.controlGrowth)
    }

    var body: some View {
        Text(number, format: .number)
            .font(Typography.callout.weight(Typography.strongWeight))
            .foregroundStyle(Palette.onAccent)
            .frame(width: size, height: size)
            .background(TileGround.copper.color.gradient, in: .circle)
    }
}
