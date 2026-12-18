import SwiftUI

/// The landing page's soft copper halo behind the mark and greeting: still, so it costs nothing once drawn.
public struct LandingGlow: View {
    @Environment(\.colorScheme) private var colorScheme

    public init() {}

    public var body: some View {
        let strength = colorScheme == .dark ? 1 : Glow.lightModeStrength
        ZStack {
            ForEach(Glow.layers.indices, id: \.self) { index in
                let layer = Glow.layers[index]
                Ellipse()
                    .fill(layer.color.opacity(layer.opacity * strength))
                    .frame(width: layer.size.width, height: layer.size.height)
                    .offset(layer.offset)
            }
        }
        .blur(radius: Layout.glowBlur)
        .frame(width: Layout.glowSize, height: Layout.glowSize)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

#Preview("Landing glow") {
    LandingGlow().frame(width: Layout.glowSize, height: Layout.glowSize).background(Palette.page)
}
