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
    /// A reply's text appearing as it streams: a steady reading pace on every provider, each new word fading in
    /// (`LiveReply`, `RevealFade`). The pace follows OpenHands' reading-pace streaming (about 60 characters a second;
    /// 120 read as too fast), not the model's speed.
    public enum Reveal {
        /// The steady pace, and the least while text waits, characters a second.
        public static let rate: Double = 60
        public static let minRate: Double = 40
        /// How far behind the arrived text the pace aims to stay within those speeds, seconds.
        public static let targetLag: Double = 0.35
        /// Only a backlog longer than this (seconds at `rate`) speeds the pace up, gently, to `catchUpRate`.
        public static let catchUpAfter: Double = 10
        public static let catchUpRate: Double = 120
        /// How quickly the pace follows its target, per second.
        public static let response: Double = 6
        /// Once the model is done, what's left catches up within this, seconds (OpenHands' follow-up: within a second).
        public static let finishWithin: Double = 1
        /// Each newly shown word fades in from this opacity over this long, seconds.
        public static let fadeFrom: Double = 0.15
        public static let fadeDuration: Double = 0.28
        /// A frame's length when there was none before it, and the longest a frame may count: past it the clock counts
        /// as stopped (the reply went off screen), and a stall is never caught up in one jump. Seconds.
        public static let firstFrame: Double = 1.0 / 60
        public static let longestFrame: Double = 0.25
    }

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

extension Motion {
    /// Dictation's voice pill (the old app's `animations.config.ts` voice and `motion.config.ts`): its motions, its
    /// poses, the beats of what waits for what, and how long it holds after capture ends. Under Reduce Motion every
    /// voice motion is one short fade (`reduced`), with no travel.
    public enum Voice {
        /// The pill and the composer it stands in for cross over on this, in and out: it starts at once and lands
        /// softly.
        public static let softIn = Animation.timingCurve(0.32, 0.72, 0, 1, duration: 0.34)
        public static let softOut = Animation.timingCurve(0.32, 0.72, 0, 1, duration: 0.26)
        /// A beat at the line's end (clock and buttons, a message) appearing and leaving.
        public static let fadeIn = Animation.timingCurve(0.32, 0.72, 0, 1, duration: 0.15)
        public static let fadeOut = Animation.timingCurve(0.4, 0, 1, 1, duration: 0.12)
        /// Reduce Motion: the one short fade, seconds.
        public static let reducedDuration = 0.16
        public static let reduced = Animation.easeInOut(duration: reducedDuration)

        /// Seconds after a phase starts: the old end beat has gone before the new one comes in; the pill owns the
        /// return before the chrome around the composer trails in.
        public static let controlInBeat = 0.1
        public static let chromeInBeat = 0.6

        /// `animation`, or the reduced fade under Reduce Motion.
        public static func animation(_ animation: Animation, reduceMotion: Bool) -> Animation {
            reduceMotion ? reduced : animation
        }

        /// Where something stands: its opacity, scale and offset.
        public struct Pose: Sendable {
            public let opacity: Double
            public let scale: CGFloat
            public let x: CGFloat
            public let y: CGFloat

            init(opacity: Double, scale: CGFloat = 1, x: CGFloat = 0, y: CGFloat = 0) {
                self.opacity = opacity
                self.scale = scale
                self.x = x
                self.y = y
            }
        }

        /// In place: the pill, a beat at the line's end, the chrome around the composer.
        public static let settled = Pose(opacity: 1)
        /// The pill: just below its slot (where it enters from, and where it goes when the words go into the box);
        /// toward the conversation (where it goes when they're sent); faded, with no travel (Reduce Motion).
        public static let pillCollapsed = Pose(opacity: 0, scale: 0.97, y: 10)
        public static let pillLifted = Pose(opacity: 0, y: -16)
        public static let faded = Pose(opacity: 0)
        /// A beat at the line's end: in from the right, out to the left.
        public static let beatEnterFrom = Pose(opacity: 0, x: 6)
        public static let beatLeaveTo = Pose(opacity: 0, x: -4)
        /// Chrome around the composer (the greeting, the empty-chat note) steps away from it while the pill is up.
        public static let chromeAbove = Pose(opacity: 0, y: -8)
        public static let chromeBelow = Pose(opacity: 0, y: 8)

        /// How long the pill stays after capture ends, by how it ended, seconds: a short beat into the box, none for a
        /// send (it leaves with the message) or a cancel, long enough to read a message otherwise.
        public enum Hold {
            public static let box = 0.2
            public static let send = 0.0
            public static let empty = 1.0
            public static let failed = 1.1
            public static let cancelled = 0.0
        }

        /// The live words show at most this many lines, the oldest fading out at the top.
        public static let liveTextLines = 6
    }
}
