import AppKit
import SwiftUI

/// A brand's logo tile, as the old app drew it: a rounded square (corners 22% of its size) with a faint edge, at the
/// list-art size by default (docs/design-system.md §5).
public struct LogoTile: View {
    private let name: String
    private let size: CGFloat

    public init(_ name: String, size: CGFloat = IconSize.medium) {
        self.name = name
        self.size = size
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
    @MainActor public static func menuImage(_ name: String, size: CGFloat = IconSize.small) -> Image {
        let renderer = ImageRenderer(content: LogoTile(name, size: size))
        renderer.scale = NSScreen.main?.backingScaleFactor ?? 2
        guard let image = renderer.nsImage else { return Art.logo(name) }
        return Image(nsImage: image)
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
