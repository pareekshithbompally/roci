import SwiftUI

extension View {
    /// A light sweeping across this view while it waits (loading text, placeholders); still under Reduce Motion.
    public func shimmering() -> some View {
        modifier(Shimmer())
    }
}

/// The sweep: one endless animation (`Motion.shimmerSweep`) of a bright band, so it never waits on the app's work.
private struct Shimmer: ViewModifier {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld
    @State private var swept = false

    /// The band's half-width, as a share of the gradient's (twice the view's width, so each sweep rests off the edge).
    private static let band = 0.15

    func body(content: Content) -> some View {
        content.overlay {
            if !reduceMotion && !motionHeld {
                GeometryReader { geometry in
                    LinearGradient(
                        stops: [
                            .init(color: .clear, location: 0.5 - Self.band),
                            .init(color: Palette.primaryText, location: 0.5),
                            .init(color: .clear, location: 0.5 + Self.band),
                        ], startPoint: .leading, endPoint: .trailing
                    )
                    .frame(width: geometry.size.width * 2)
                    // The sweep's own offset alone: an endless animation of the update it starts in would take the page's moves.
                    .animation(Motion.shimmerSweep) {
                        $0.offset(x: swept ? geometry.size.width : -geometry.size.width)
                    }
                }
                .mask(content)
                .onAppear { swept = true }
                .allowsHitTesting(false)
            }
        }
    }
}
