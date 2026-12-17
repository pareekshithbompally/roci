import AppKit
import SwiftUI

/// What leads a row or a menu item: an SF Symbol, a brand's logo, a piece of art (a pane's icon) or the app's mark. It
/// sits in the row-glyph column, drawn in its list's style; the kit component picks the style, never a screen
/// (docs/design-system.md §5).
public enum Glyph {
    case symbol(String)
    /// A brand's logo tile (`LogoTile`), by name.
    case logo(String)
    case art(Image)
    /// The app's mark (`AppMark`).
    case mark

    /// How a list draws its glyphs: one style per list.
    public enum Style {
        /// A symbol in the row's own font and weight, so it balances with its title (sidebar, palette, menus).
        case line
        /// A symbol on a tile in the panes' art style (Settings rows, as System Settings does).
        case tile
        /// One colour on an accent ground: a symbol, or the mark, in `tint` (a floating button).
        case solid
    }

    /// Draws the glyph in `style`, a line symbol in `tint`, in a column `size` wide.
    @MainActor @ViewBuilder func view(style: Style, tint: Color, size: CGFloat = IconSize.rowGlyph) -> some View {
        switch (self, style) {
        case (.symbol(let name), .line):
            Image(systemName: name)
                .symbolRenderingMode(.monochrome)
                .imageScale(.medium)
                .foregroundStyle(tint)
                .frame(width: size, height: size)
        case (.symbol(let name), .tile):
            SymbolTile(name, size: size, tint: tint)
        case (.symbol(let name), .solid):
            Image(systemName: name)
                .font(.system(size: size * IconSize.tileSymbol, weight: SymbolWeight.control))
                .foregroundStyle(tint)
                .frame(width: size, height: size)
        case (.mark, .solid):
            AppMark(size: size, tint: tint)
        case (.logo(let name), _):
            LogoTile(name, size: size)
        case (.mark, _):
            AppMark(size: size)
        case (.art(let image), _):
            image.resizable().interpolation(.high).aspectRatio(contentMode: .fit).frame(width: size, height: size)
        }
    }

    /// The glyph as a native menu item's image: a template the menu draws in its own text colour (the mark in one colour).
    @MainActor var menuImage: NSImage? {
        switch self {
        case .symbol(let name): return NSImage(systemSymbolName: name, accessibilityDescription: nil)
        case .mark:
            let renderer = ImageRenderer(content: AppMark(size: IconSize.small, tint: Palette.primaryText))
            renderer.scale = NSScreen.main?.backingScaleFactor ?? 2
            let image = renderer.nsImage
            image?.isTemplate = true
            return image
        case .logo, .art: return nil
        }
    }
}
