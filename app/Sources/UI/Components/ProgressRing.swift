import SwiftUI

/// A small determinate ring (downloads, imports), with an optional stop action in its centre.
public struct ProgressRing: View {
    private let fraction: Double
    private let size: CGFloat
    private let tint: Color

    public init(_ fraction: Double, size: CGFloat = IconSize.small, tint: Color = Palette.accent) {
        self.fraction = min(max(fraction, 0), 1)
        self.size = size
        self.tint = tint
    }

    public var body: some View {
        ZStack {
            Circle().stroke(Palette.fill, lineWidth: Layout.ringLine)
            Circle()
                .trim(from: 0, to: fraction)
                .stroke(tint, style: StrokeStyle(lineWidth: Layout.ringLine, lineCap: .round))
                .rotationEffect(.degrees(-90))
        }
        .frame(width: size, height: size)
        .motion(Motion.quick, value: fraction)
        .accessibilityElement()
        .accessibilityValue(Text(fraction, format: .percent.precision(.fractionLength(0))))
    }
}

#Preview("Progress ring") {
    HStack(spacing: Spacing.large) {
        ProgressRing(0)
        ProgressRing(0.35)
        ProgressRing(1)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
