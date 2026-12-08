import SwiftUI

/// Text with a light sweeping across it while work runs ("Thinking…", "Writing the summary…"): faint words a brighter
/// band crosses from leading to trailing, as the old app drew it. The sweep is one endless animation
/// (`Motion.shimmerSweep`) under the words as a mask, so it never waits on the app's work. Faint and still under Reduce
/// Motion.
public struct ShimmerText: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotionSetting
    @Environment(\.motionHeld) private var motionHeld
    @State private var swept = false

    private var reduceMotion: Bool { reduceMotionSetting || motionHeld }
    private let text: String

    /// The band's half-width, as a share of the gradient's width (twice the text's, so half of each sweep is a rest off
    /// the edge).
    private static let band = 0.15

    public init(_ text: String) {
        self.text = text
    }

    public var body: some View {
        Text(text)
            .foregroundStyle(Palette.tertiaryText)
            .overlay {
                if !reduceMotion {
                    GeometryReader { geometry in
                        LinearGradient(
                            stops: [
                                .init(color: .clear, location: 0.5 - Self.band),
                                .init(color: Palette.primaryText, location: 0.5),
                                .init(color: .clear, location: 0.5 + Self.band),
                            ], startPoint: .leading, endPoint: .trailing
                        )
                        .frame(width: geometry.size.width * 2)
                        .offset(x: swept ? geometry.size.width : -geometry.size.width)
                    }
                    .mask(Text(text))
                    .onAppear { withAnimation(Motion.shimmerSweep) { swept = true } }
                }
            }
    }
}

#Preview("Shimmer") {
    ShimmerText("Thinking…").font(Typography.callout).motionStill(true).padding(Spacing.large).background(Palette.page)
}
