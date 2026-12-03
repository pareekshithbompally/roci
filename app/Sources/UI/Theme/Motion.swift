import SwiftUI

/// Animations. Each is short and interruptible; with Reduce Motion they become instant (`Motion.animation`).
public enum Motion {
    public static let quick = Animation.snappy(duration: 0.18)
    public static let standard = Animation.smooth(duration: 0.28)
    public static let emphasized = Animation.spring(duration: 0.4, bounce: 0.15)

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
