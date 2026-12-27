import SwiftUI

/// A brand's logo tile, as the old app drew it: a rounded square with a faint edge, at the list-art size by default.
public struct LogoTile: View {
    private let name: String
    @ScaledSize private var size: CGFloat

    public init(_ name: String, size: CGFloat = IconSize.medium) {
        self.name = name
        _size = ScaledSize(wrappedValue: size, limit: Layout.controlGrowth)
    }

    public var body: some View {
        Art.logo(name)
            .resizable()
            .interpolation(.high)
            .frame(width: size, height: size)
            .clipShape(.rect(cornerRadius: size * Radius.tileCorner, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: size * Radius.tileCorner, style: .continuous)
                    .strokeBorder(Palette.logoEdge)
            )
            .accessibilityHidden(true)
    }

    /// The tile drawn into an image at `size`, for native menus (which draw images, not views).
    @MainActor public static func menuImage(_ name: String, size: CGFloat = IconSize.menu) -> Image {
        renderMenuImage(LogoTile(name, size: size)) ?? Art.logo(name)
    }
}

#Preview("Logo tiles") {
    HStack(spacing: Spacing.small) {
        ForEach(["openai", "anthropic", "gemini", "llamacpp", "ollama", "device-mac", "ai"], id: \.self) {
            LogoTile($0)
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
