import SwiftUI

/// Animations. Each is short and interruptible; with Reduce Motion they become instant (`Motion.animation`).
public enum Motion {
    public static let quick = Animation.snappy(duration: 0.18)
    public static let standard = Animation.smooth(duration: 0.28)
    /// How long the page on screen stays while the next one reads its first view (docs/UI.md §6).
    public static let pageHold = Duration.milliseconds(150)
    /// A first load shows nothing this long (most local loads finish sooner), then its placeholders (docs/UI.md §6).
    public static let placeholderDelay = Duration.milliseconds(300)
    /// Placeholders, once shown, stay at least this long, so they never blink.
    public static let placeholderMinimum = Duration.milliseconds(400)
    /// How small a floating panel starts as it grows out of its button.
    public static let panelScale: CGFloat = 0.92
    public static let emphasized = Animation.spring(duration: 0.4, bounce: 0.15)
    /// A sent message moving to the top of the conversation, the first one and every one after: a curve with an end, as a
    /// spring's last points crawl in under the reply already starting.
    public static let messageSend = Animation.timingCurve(0.3, 0, 0.2, 1, duration: 0.32)
    /// A running clock's tick (a dictation's time, a reply's wait), seconds.
    public static let clockTick: TimeInterval = 1
    /// A section opening or closing (thinking, a tool call): its height and fade, as layout moves.
    public static let disclosure = standard
    /// One line sliding over to its next words (`Rolling`).
    public static let roll = standard
    /// One sweep of the shimmer across running work's label, seconds.
    public static let shimmerPeriod: Double = 2
    /// One turn of the light round a working model's logo, seconds.
    public static let workingRingPeriod: Double = 1.5
    /// The two endless motions, played by SwiftUI's animation system so they keep their pace however busy the app is:
    /// the light round a working model's logo, and the band across running work's label.
    public static let workingRingTurn = Animation.linear(duration: workingRingPeriod).repeatForever(autoreverses: false)
    public static let shimmerSweep = Animation.linear(duration: shimmerPeriod).repeatForever(autoreverses: false)
    /// A reply's text appearing as it streams, measured from Claude's desktop app (a screen recording at 30 and 60 fps,
    /// 2026-12-08): what has arrived is released in a chunk on an even beat, and each chunk brightens evenly from faint
    /// to full, so about three chunks are fading at any moment: the glide (`LiveReply`, `RevealFade`).
    public enum Reveal {
        /// The beat chunks are released on, seconds (Claude: every 3 to 4 frames at 30 fps).
        public static let chunkInterval: Double = 0.1
        /// A beat this little early still counts, seconds: skipped, the next one would show double.
        public static let beatSlack: Double = 0.001
        /// The most a chunk holds, characters (Claude: never more than about 7 words); a burst waits for the next beats.
        public static let chunkMax: Double = 40
        /// The flow (`RevealPace`): how far behind the writer it runs, seconds, so gaps in what arrives never show; its
        /// slowest and fastest, characters a second; and what may show at once when words start.
        public static let lead: Double = 0.45
        public static let rates: ClosedRange<Double> = 30...(chunkMax / chunkInterval)
        public static let firstShare: Double = 8
        /// A last word with nothing after it is whole once nothing has arrived for this long, seconds.
        public static let wordRest: Double = 0.35
        /// Words a beat releases where the whole text is already there (`WrittenOn`).
        public static let writtenWords = 2
        /// A new chunk starts at this opacity and brightens evenly to full over this long, seconds (Claude: about 14%,
        /// about 300 ms).
        public static let fadeFrom: Double = 0.15
        public static let fadeDuration: Double = 0.3
    }

    /// A code block still growing (a reply streaming) is coloured again once it has paused this long; until then its new
    /// lines show plain after the part already coloured. Seconds.
    public static let recolorPause: Double = 0.3

    /// How long a control shows that its action worked (Copy's check) before it returns.
    public static let confirmation = Duration.seconds(1.5)

    /// The wait after a keystroke before a search runs, on every searchable list.
    public static let searchDebounce = Duration.milliseconds(300)
    /// How long writing pauses before it is saved (notes).
    public static let saveDebounce = Duration.milliseconds(600)
    /// How long a recording's live mic mark stays after the voice was last heard, so a pause between words keeps it.
    public static let micMarkHold: TimeInterval = 2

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
        /// The iOS-style curve the voice motions share: it starts at once and lands softly.
        public static let softCurve = UnitCurve.bezier(
            startControlPoint: UnitPoint(x: 0.32, y: 0.72), endControlPoint: UnitPoint(x: 0, y: 1))
        /// The pill and the composer it stands in for cross over on this, in and out: it starts at once and lands
        /// softly.
        public static let softIn = Animation.timingCurve(softCurve, duration: 0.34)
        public static let softOut = Animation.timingCurve(softCurve, duration: 0.26)
        /// A beat at the line's end (clock and buttons, a message) appearing and leaving.
        public static let fadeIn = Animation.timingCurve(softCurve, duration: 0.15)
        public static let fadeOutDuration = 0.12
        public static let fadeOut = Animation.timingCurve(0.4, 0, 1, 1, duration: fadeOutDuration)
        /// The dictation HUD's one spring (Hex's `MORPH`): it comes, changes width and goes on it, with a little bounce.
        /// Horizon's line draws out and back on the same spring.
        public static let morphDuration = 0.3
        public static let morphBounce = 0.15
        public static let morph = Animation.spring(duration: morphDuration, bounce: morphBounce)
        /// The HUD's live words (`LiveWords`): a word fading in where it stands, and a better hearing of it fading over it.
        public static let wordIn = Animation.timingCurve(1.0 / 3, 2.0 / 3, 2.0 / 3, 1, duration: 0.3)
        public static let wordChange = Animation.linear(duration: 0.25)
        /// A word turning firm.
        public static let wordSettle = Animation.easeOut(duration: 0.4)
        /// The words after a changed one closing up, and a full line rolling away.
        public static let wordSlide = Animation.smooth(duration: 0.4)
        public static let wordRoll = Animation.smooth(duration: 0.55)
        /// How long the newest word must go unchanged before it shows as whole; the next word starting shows it at once.
        public static let wordRest = Duration.milliseconds(350)
        /// How often the pace is looked at while words wait.
        public static let wordFrame = Duration.seconds(1.0 / 60)
        /// Words a second: at first, at the least and at the most; what waits comes out over about `wordBacklog` seconds;
        /// the rate changes over about `wordRateEase` seconds.
        public static let wordRateAtFirst: Double = 5
        public static let wordRates: ClosedRange<Double> = 3.5...16
        public static let wordBacklog: Double = 0.4
        public static let wordRateEase: Double = 0.2

        /// Words a second while `waiting` are still to show.
        public static func wordRate(waiting: Int) -> Double {
            min(max(Double(waiting) / wordBacklog, wordRates.lowerBound), wordRates.upperBound)
        }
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
        /// The HUD away: shrunk into its centre and clear.
        public static let hudHidden = Pose(opacity: 0, scale: 0.6)
        /// The HUD's line while the microphone isn't live yet: at rest and dim, so speaking waits for it to wake.
        public static let hudWaitingOpacity = 0.4
        /// A beat at the line's end: in from the right, out to the left.
        public static let beatEnterFrom = Pose(opacity: 0, x: 6)
        public static let beatLeaveTo = Pose(opacity: 0, x: -4)
        /// Chrome around the composer (the greeting, the empty-chat note) steps away from it while the pill is up.
        public static let chromeAbove = Pose(opacity: 0, y: -8)

        /// How long the pill stays after capture ends, by how it ended, seconds: a short beat into the box, none for a
        /// send (it leaves with the message) or a cancel, long enough to read a message otherwise.
        public enum Hold {
            public static let box = 0.2
            public static let send = 0.0
            public static let empty = 1.0
            public static let failed = 1.1
            public static let cancelled = 0.0
            /// The HUD after dictating into another app: its check once the words landed, and its note when they were
            /// kept instead (long enough to read).
            public static let pasted = 0.6
            public static let kept = 1.6
        }

        /// The live words show at most this many lines, the oldest fading out at the top.
        public static let liveTextLines = 6
        /// Scrolled back to reread, the live words hold still; left still this long (seconds), or brought back within
        /// `slack` (points) of the end, they follow the newest words again.
        public static let resume: TimeInterval = 2
        public static let slack: CGFloat = 8
    }
}
