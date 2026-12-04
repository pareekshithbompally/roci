import SwiftUI

/// What leads a row or a menu item: an SF Symbol, drawn as a thin grey line, or a piece of art (a logo tile, a pane's
/// icon) drawn as it is.
public enum Glyph {
    case symbol(String)
    /// A brand's logo tile (`LogoTile`), by name.
    case logo(String)
    case art(Image)
    /// The app's mark (`AppMark`).
    case mark

    /// Draws the glyph at `size`, a symbol in `tint`.
    @MainActor @ViewBuilder func view(size: CGFloat, tint: Color) -> some View {
        switch self {
        case .symbol(let name):
            Image(systemName: name)
                .symbolRenderingMode(.monochrome)
                .fontWeight(.light)
                .font(.system(size: size * Self.symbolScale))
                .foregroundStyle(tint)
                .frame(width: size, height: size)
        case .logo(let name):
            LogoTile(name, size: size)
        case .mark:
            AppMark(size: size)
        case .art(let image):
            image.resizable().interpolation(.high).aspectRatio(contentMode: .fit).frame(width: size, height: size)
        }
    }

    /// A symbol sits a little smaller than its box, as a line icon does.
    private static let symbolScale = 0.875
}
