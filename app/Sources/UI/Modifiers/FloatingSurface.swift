import SwiftUI

extension View {
    /// The surface that floats over the page: a solid fill, a hairline ring and a soft drop.
    public func floatingSurface(cornerRadius: CGFloat, highlighted: Bool = false) -> some View {
        background(Palette.bar, in: .rect(cornerRadius: cornerRadius))
            .overlay(
                RoundedRectangle(cornerRadius: cornerRadius)
                    .strokeBorder(highlighted ? Palette.accent : Palette.shadowRing)
            )
            .shadow(color: Palette.floatShadow, radius: Layout.floatShadowRadius, y: Layout.floatShadowY)
    }
}
