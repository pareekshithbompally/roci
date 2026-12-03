import SwiftUI

/// The landing page's soft copper halo behind the mark and greeting: a wash, an amber companion and a warm core, each
/// drifting slowly. Still under Reduce Motion.
public struct LandingGlow: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.colorScheme) private var colorScheme

    public init() {}

    public var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: reduceMotion)) { timeline in
            let time = reduceMotion ? 0 : timeline.date.timeIntervalSinceReferenceDate
            let strength = colorScheme == .dark ? 1 : Self.lightModeStrength
            ZStack {
                ForEach(Self.layers.indices, id: \.self) { index in
                    let layer = Self.layers[index]
                    Ellipse()
                        .fill(layer.color.opacity(layer.opacity * strength))
                        .frame(width: layer.size.width, height: layer.size.height)
                        .offset(layer.offset)
                        .offset(drift(time, layer))
                }
            }
            .blur(radius: Layout.glowBlur)
        }
        .frame(width: Layout.glowSize, height: Layout.glowSize)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// One blob of the halo: its colour and strength, size, place, and how it drifts.
    private struct GlowLayer {
        let color: Color
        let opacity: Double
        let size: CGSize
        let offset: CGSize
        let period: Double
        let radius: CGFloat
    }

    /// The wash (the halo's body), the amber companion a little right, the warm core behind the mark.
    private static let layers = [
        GlowLayer(
            color: Palette.glowWash, opacity: 0.16, size: CGSize(width: 208, height: 192), offset: .zero, period: 23,
            radius: 14),
        GlowLayer(
            color: Palette.glowCompanion, opacity: 0.16, size: CGSize(width: 128, height: 112),
            offset: CGSize(width: 35, height: -6), period: 17, radius: 18),
        GlowLayer(
            color: Palette.glowCore, opacity: 0.2, size: CGSize(width: 112, height: 96),
            offset: CGSize(width: -21, height: -21), period: 13, radius: 10),
    ]
    /// Light mode needs a stronger tint to show on white.
    private static let lightModeStrength = 1.6

    private func drift(_ time: TimeInterval, _ layer: GlowLayer) -> CGSize {
        let angle = time / layer.period * 2 * .pi
        return CGSize(width: cos(angle) * layer.radius, height: sin(angle * 0.8) * layer.radius * 0.7)
    }
}
