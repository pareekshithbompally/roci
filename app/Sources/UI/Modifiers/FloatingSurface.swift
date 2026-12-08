import SwiftUI

extension View {
    /// The surface that floats over the page (the composer, the voice pill): a solid fill, a hairline ring and a soft
    /// drop, so it stands off the page and nothing behind it shows through. `highlighted` rings it in copper (a drop
    /// target).
    public func floatingSurface(cornerRadius: CGFloat, highlighted: Bool = false) -> some View {
        background(Palette.bar, in: .rect(cornerRadius: cornerRadius))
            .overlay(
                RoundedRectangle(cornerRadius: cornerRadius)
                    .strokeBorder(highlighted ? Palette.copper : Palette.shadowRing)
            )
            .shadow(color: Palette.floatShadow, radius: Layout.floatShadowRadius, y: Layout.floatShadowY)
    }
}
