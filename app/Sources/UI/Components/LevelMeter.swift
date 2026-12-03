import SwiftUI

/// An audio level as bars, drawn in one Canvas pass so it updates at the display's full rate without re-laying out.
public struct LevelMeter: View {
    private let levels: [Float]
    private let tint: Color

    /// `levels`: 0…1 per bar, oldest first.
    public init(levels: [Float], tint: Color = Palette.accent) {
        self.levels = levels
        self.tint = tint
    }

    public var body: some View {
        Canvas { context, size in
            guard !levels.isEmpty else { return }
            let gap: CGFloat = 2
            let width = max(1, (size.width - gap * CGFloat(levels.count - 1)) / CGFloat(levels.count))
            for (index, level) in levels.enumerated() {
                let height = max(2, CGFloat(min(max(level, 0), 1)) * size.height)
                let rect = CGRect(
                    x: CGFloat(index) * (width + gap), y: (size.height - height) / 2, width: width, height: height)
                context.fill(Path(roundedRect: rect, cornerRadius: width / 2), with: .color(tint))
            }
        }
        .accessibilityHidden(true)
    }
}
