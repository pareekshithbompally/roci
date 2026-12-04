import SwiftUI

/// Text with a light sweeping across it while work runs ("Thinking…", "Writing the summary…"). Static under Reduce
/// Motion.
public struct ShimmerText: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotionSetting
    @Environment(\.motionHeld) private var motionHeld

    private var reduceMotion: Bool { reduceMotionSetting || motionHeld }
    private let text: String

    public init(_ text: String) {
        self.text = text
    }

    public var body: some View {
        if reduceMotion {
            Text(text).foregroundStyle(Palette.secondaryText)
        } else {
            TimelineView(.animation) { timeline in
                let phase = timeline.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.6) / 1.6
                Text(text)
                    .foregroundStyle(
                        LinearGradient(
                            stops: [
                                .init(color: Palette.secondaryText, location: phase - 0.2),
                                .init(color: Palette.primaryText, location: phase),
                                .init(color: Palette.secondaryText, location: phase + 0.2),
                            ], startPoint: .leading, endPoint: .trailing))
            }
        }
    }
}

#Preview("Shimmer") {
    ShimmerText("Thinking…").font(Typography.body).motionStill(true).padding(Spacing.large).background(Palette.page)
}
