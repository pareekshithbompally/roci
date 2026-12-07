import SwiftUI

/// Text with a light sweeping across it while work runs ("Thinking…", "Writing the summary…"): faint words a brighter
/// band crosses from leading to trailing, as the old app drew it. Faint and still under Reduce Motion.
public struct ShimmerText: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotionSetting
    @Environment(\.motionHeld) private var motionHeld

    private var reduceMotion: Bool { reduceMotionSetting || motionHeld }
    private let text: String

    /// The band's half-width, as a share of the text's width.
    private static let band = 0.3
    /// The band travels twice the text's width each sweep, so half of each sweep is a rest off the edge.
    private static let travel = 2.0

    public init(_ text: String) {
        self.text = text
    }

    public var body: some View {
        if reduceMotion {
            Text(text).foregroundStyle(Palette.tertiaryText)
        } else {
            TimelineView(.animation) { timeline in
                let time = timeline.date.timeIntervalSinceReferenceDate
                let centre =
                    time.truncatingRemainder(dividingBy: Motion.shimmerPeriod) / Motion.shimmerPeriod * Self.travel
                Text(text)
                    .foregroundStyle(
                        LinearGradient(
                            colors: [Palette.tertiaryText, Palette.primaryText, Palette.tertiaryText],
                            startPoint: UnitPoint(x: centre - Self.band, y: UnitPoint.center.y),
                            endPoint: UnitPoint(x: centre + Self.band, y: UnitPoint.center.y)))
            }
        }
    }
}

#Preview("Shimmer") {
    ShimmerText("Thinking…").font(Typography.callout).motionStill(true).padding(Spacing.large).background(Palette.page)
}
