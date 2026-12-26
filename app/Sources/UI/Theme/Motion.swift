import SwiftUI

/// Animations. Each is short and interruptible; with Reduce Motion they become instant (`Motion.animation`).
public enum Motion {
    public static let quick = Animation.snappy(duration: 0.18)
    public static let standard = Animation.smooth(duration: 0.28)
    /// How long the page on screen stays while the next one reads its first view (docs/UI.md §6).
    public static let pageHold = Duration.milliseconds(150)
    /// A page whose height hasn't changed for this long is laid out.
    static let layoutRest = Duration.milliseconds(50)
    /// A first load shows nothing this long (most local loads finish sooner), then its placeholders (docs/UI.md §6).
    public static let placeholderDelay = Duration.milliseconds(300)
    /// Placeholders, once shown, stay at least this long, so they never blink.
    public static let placeholderMinimum = Duration.milliseconds(400)
    /// How small a floating panel starts as it grows out of its button.
    public static let panelScale: CGFloat = 0.92
    /// How small the lost connection's cross starts and ends.
    static let crossScale: CGFloat = 0.6
    /// How far the dictation key gives under a finger, and how flat it leaves.
    static let pressScale: CGFloat = 0.95
    static let flatScale: CGFloat = 0.03
    /// The dictation key's ship: it dips, then leaves faster and faster, turning once about its length.
    static let launch = Animation.timingCurve(0.45, -0.25, 0.75, 0.65, duration: 0.6)
    static let launchRoll = Angle.degrees(360)
    /// The dictation key's colours crossing it and coming back.
    static let colorDrift = Animation.easeInOut(duration: 7).repeatForever(autoreverses: true)
    public static let emphasized = Animation.spring(duration: 0.4, bounce: 0.15)
    /// A sent message moving to the top of the conversation, the first one and every one after: a curve with an end.
    public static let messageSend = messageSend(share: 1)
    /// The same move over a `share` of the view's height: a shorter way takes less time.
    public static func messageSend(share: Double) -> Animation {
        .timingCurve(0.3, 0, 0.2, 1, duration: 0.32 * min(max(share, 0.5), 1))
    }
    /// A running clock's tick (a recording's time, a reply's wait), seconds.
    public static let clockTick: TimeInterval = 1
    /// A section opening or closing (thinking, a tool call): its height and fade, as layout moves.
    public static let disclosure = standard
    /// One line sliding over to its next words (`Rolling`).
    public static let roll = standard
    /// One sweep of the shimmer across running work's label, seconds.
    public static let shimmerPeriod: Double = 2
    /// One turn of the light round a working model's logo, seconds.
    public static let workingRingPeriod: Double = 1.5
    /// The two endless motions, played by SwiftUI's animation system so they keep their pace however busy the app is.
    public static let workingRingTurn = Animation.linear(duration: workingRingPeriod).repeatForever(autoreverses: false)
    public static let shimmerSweep = Animation.linear(duration: shimmerPeriod).repeatForever(autoreverses: false)
    /// Text as it arrives, revealed at a steady pace.
    public enum Reveal {
        /// The beat text is released on, seconds.
        public static let chunkInterval: Double = 0.1
        /// A beat this little early still counts, seconds: skipped, the next one would show double.
        public static let beatSlack: Double = 0.001
        /// How fast a line's words are swept in, characters a second.
        public static let sweepRate: Double = 700
        /// How far below its place a swept word starts, and how long it takes to rise and fade in, seconds.
        public static let rise: CGFloat = 8
        public static let riseDuration: Double = 0.45
        /// A line with no end yet is taken as whole once nothing has arrived for this long, seconds.
        public static let lineRest: Double = 1
        /// Words a beat releases where the whole text is already there (`WrittenOn`).
        public static let writtenWords = 2
        /// A new chunk starts at this opacity and brightens evenly to full over this long, seconds.
        public static let fadeFrom: Double = 0.15
        public static let fadeDuration: Double = 0.3
    }

    /// Pull to refresh's mark: how far it stretches with the pull, and its throw off the top.
    public enum Refresh {
        /// Its most added length, and how much of that its width gives up.
        public static let stretch: CGFloat = 0.35
        public static let narrowing: CGFloat = 0.4
        /// The rolls about its own length on the way up.
        public static let roll = Angle.degrees(720)
        /// Quickest at the start, so it clears the list springing back under it. `force`: the pull it is thrown from, as a
        /// share of the least that refreshes.
        public static func climb(force: CGFloat) -> Animation {
            .timingCurve(0.2, 0.35, 0.65, 0.9, duration: 0.7 / min(max(force, 1), 1.4))
        }
    }

    /// A code block still growing is coloured again at most this often.
    public static let recolorPause: Double = 0.3

    /// How long a control shows that its action worked (Copy's check) before it returns.
    public static let confirmation = Duration.seconds(1.5)

    /// The wait after a keystroke before a search runs, on every searchable list.
    public static let searchDebounce = Duration.milliseconds(300)
    /// How long writing pauses before it is saved (notes).
    public static let saveDebounce = Duration.milliseconds(600)
    /// How long marking up a PDF pauses before it is saved: each save writes the whole file.
    public static let markupSaveDebounce = Duration.milliseconds(1500)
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
    /// Motion held still: continuous animations (the glow, shimmers) draw one frame, as under Reduce Motion.
    @Entry public var motionHeld = false
}

extension View {
    /// Whether this view's continuous animations run: not under Reduce Motion and not while motion is held.
    public func motionStill(_ held: Bool) -> some View {
        environment(\.motionHeld, held)
    }
}

extension Motion {
    /// Dictation's voice row, its words and the overlay: their motions, their poses, the beats of what waits for what.
    public enum Voice {
        /// The iOS-style curve the voice motions share: it starts at once and lands softly.
        public static let softCurve = UnitCurve.bezier(
            startControlPoint: UnitPoint(x: 0.32, y: 0.72), endControlPoint: UnitPoint(x: 0, y: 1))
        /// The box closing to the voice row and opening again; dictated words drop into it on the second.
        public static let softIn = Animation.timingCurve(softCurve, duration: 0.34)
        public static let softOut = Animation.timingCurve(softCurve, duration: 0.26)
        /// The voice row's buttons, and the chrome around the composer, appearing and leaving.
        public static let fadeIn = Animation.timingCurve(softCurve, duration: 0.15)
        public static let fadeOut = Animation.timingCurve(0.4, 0, 1, 1, duration: 0.12)
        /// The dictation HUD's one spring: it comes, changes width and goes on it, with a little bounce.
        public static let morphDuration = 0.3
        public static let morphBounce = 0.15
        public static let morph = Animation.spring(duration: morphDuration, bounce: morphBounce)
        /// The live words, in the HUD and the composer (`LiveWords`): a word fading in where it stands, and a better hearing of it fading over it.
        public static let wordIn = Animation.timingCurve(1.0 / 3, 2.0 / 3, 2.0 / 3, 1, duration: 0.3)
        /// How long a word waits for a bubble's edge to make room for it.
        public static let wordRoom = 0.12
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
        /// Words a second at first, at least and at most, over the seconds the backlog and the rate's change take.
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

        /// The chat clearing for a voice conversation's full view, and coming back round it.
        public static let stage = Animation.smooth(duration: 0.42)
        /// A new line in the full view: everything above glides up.
        public static let stageLine = Animation.smooth(duration: 0.3)
        /// The full view's form away: small, where its button stands.
        public static let stageHidden = Pose(opacity: 0, scale: 0.4)
        /// Seconds the greeting waits before it comes back.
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

        /// In place.
        public static let settled = Pose(opacity: 1)
        /// The words over the row: just under their place; faded, with no travel.
        public static let wordsBelow = Pose(opacity: 0, y: 10)
        public static let faded = Pose(opacity: 0)
        /// The HUD away: shrunk into its centre and clear.
        public static let hudHidden = Pose(opacity: 0, scale: 0.6)
        /// The HUD's line while the microphone isn't live yet: at rest and dim, so speaking waits for it to wake.
        public static let hudWaitingOpacity = 0.4
        /// Chrome around the composer (the greeting, the empty-chat note) steps away from it while voice is on.
        public static let chromeAbove = Pose(opacity: 0, y: -8)

        /// How long the row or the overlay stays after capture ends, by how it ended, seconds.
        public enum Hold {
            public static let box = 0.2
            public static let send = 0.0
            public static let empty = 1.0
            public static let failed = 1.1
            public static let cancelled = 0.0
            /// The HUD after dictating into another app: its check once the words landed.
            public static let pasted = 0.6
            public static let kept = 1.6
        }

        /// The live words show at most this many lines, the oldest fading out at the top.
        public static let liveTextLines = 6
        /// Scrolled back to reread, the live words hold still.
        public static let resume: TimeInterval = 2
        public static let slack: CGFloat = 8
    }
}
