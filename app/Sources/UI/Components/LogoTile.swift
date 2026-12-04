import SwiftUI

/// A brand's logo tile at a glyph size (the model chip, menus, provider rows).
public struct LogoTile: View {
    private let name: String
    private let size: CGFloat

    public init(_ name: String, size: CGFloat = IconSize.small) {
        self.name = name
        self.size = size
    }

    public var body: some View {
        Glyph.art(Art.logo(name)).view(size: size, tint: .clear).accessibilityHidden(true)
    }
}
