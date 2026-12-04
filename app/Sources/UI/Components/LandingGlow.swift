import SwiftUI

/// The landing page's soft copper halo behind the mark and greeting: a wash, an amber companion and a warm core, each
/// drifting slowly. Still under Reduce Motion.
public struct LandingGlow: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotionSetting
    @Environment(\.motionHeld) private var motionHeld

    private var reduceMotion: Bool { reduceMotionSetting || motionHeld }
    @Environment(\.colorScheme) private var colorScheme

    public init() {}

    public var body: some View {
        TimelineView(.animation(minimumInterval: 1 / Glow.frameRate, paused: reduceMotion)) { timeline in
            let time = reduceMotion ? 0 : timeline.date.timeIntervalSinceReferenceDate
            let strength = colorScheme == .dark ? 1 : Glow.lightModeStrength
            ZStack {
                ForEach(Glow.layers.indices, id: \.self) { index in
                    let layer = Glow.layers[index]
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

    private func drift(_ time: TimeInterval, _ layer: Glow.Layer) -> CGSize {
        let angle = time / layer.period * 2 * .pi
        return CGSize(
            width: cos(angle) * layer.radius, height: sin(angle * Glow.verticalRate) * layer.radius * Glow.verticalReach
        )
    }
}

#Preview("Landing glow") {
    LandingGlow().frame(width: Layout.glowSize, height: Layout.glowSize).motionStill(true).background(Palette.page)
}
