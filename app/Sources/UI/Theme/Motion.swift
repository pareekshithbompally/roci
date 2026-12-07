import SwiftUI

/// Animations. Each is short and interruptible; with Reduce Motion they become instant (`Motion.animation`).
public enum Motion {
    public static let quick = Animation.snappy(duration: 0.18)
    public static let standard = Animation.smooth(duration: 0.28)
    public static let emphasized = Animation.spring(duration: 0.4, bounce: 0.15)
    /// A section opening or closing (thinking, a tool call): its height and fade, as layout moves.
    public static let disclosure = standard
    /// One sweep of the shimmer across running work's label, seconds.
    public static let shimmerPeriod: Double = 2
    /// One turn of the light round a working model's logo, seconds.
    public static let workingRingPeriod: Double = 1.5
    /// How long a control shows that its action worked (Copy's check) before it returns.
    public static let confirmation = Duration.seconds(1.5)

    /// `animation`, or none when the user asked for reduced motion.
    public static func animation(_ animation: Animation, reduceMotion: Bool) -> Animation? {
        reduceMotion ? nil : animation
    }
}

extension View {
    /// Animates changes of `value` with `animation`, instantly under Reduce Motion.
    public func motion<V: Equatable>(_ animation: Animation = Motion.standard, value: V) -> some View {
        modifier(MotionModifier(animation: animation, value: value))
    }
}

private struct MotionModifier<V: Equatable>: ViewModifier {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let animation: Animation
    let value: V

    func body(content: Content) -> some View {
        content.animation(Motion.animation(animation, reduceMotion: reduceMotion), value: value)
    }
}

extension EnvironmentValues {
    /// Motion held still: continuous animations (the glow, shimmers) draw one frame, as under Reduce Motion. Set for
    /// tests and snapshots, which need a screen that settles (docs/adr/0025).
    @Entry public var motionHeld = false
}

extension View {
    /// Whether this view's continuous animations run: not under Reduce Motion and not while motion is held.
    public func motionStill(_ held: Bool) -> some View {
        environment(\.motionHeld, held)
    }
}
