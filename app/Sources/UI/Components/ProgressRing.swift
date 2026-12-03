import SwiftUI

/// A small determinate ring (downloads, imports), with an optional stop action in its centre.
public struct ProgressRing: View {
    private let fraction: Double
    private let size: CGFloat

    public init(_ fraction: Double, size: CGFloat = 16) {
        self.fraction = min(max(fraction, 0), 1)
        self.size = size
    }

    public var body: some View {
        ZStack {
            Circle().stroke(Palette.fill, lineWidth: 2)
            Circle()
                .trim(from: 0, to: fraction)
                .stroke(Palette.accent, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                .rotationEffect(.degrees(-90))
        }
        .frame(width: size, height: size)
        .motion(Motion.quick, value: fraction)
        .accessibilityElement()
        .accessibilityValue(Text(fraction, format: .percent.precision(.fractionLength(0))))
    }
}
