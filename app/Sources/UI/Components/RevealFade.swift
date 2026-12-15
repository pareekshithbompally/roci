import Foundation
import SwiftUI

/// Text still arriving: each newly shown character fades in from `Motion.Reveal.fadeFrom` to full over
/// `Motion.Reveal.fadeDuration`, evenly, so new words land softly while the rest holds still. `ages` are the newest
/// characters' ages in seconds (how long since each showed; below zero, it hasn't yet), newest first; every older
/// character draws at full strength.
/// Use none under Reduce Motion.
public struct RevealFade: TextRenderer {
    public var ages: [Double]

    public init(ages: [Double]) {
        self.ages = ages
    }

    public func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        let total = layout.reduce(0) { count, line in count + line.reduce(0) { $0 + $1.count } }
        var index = 0
        for line in layout {
            for run in line {
                // Only the newest few characters fade: a run before them draws whole.
                guard total - index - run.count < ages.count else {
                    context.draw(run)
                    index += run.count
                    continue
                }
                for glyph in run.indices {
                    var faded = context
                    faded.opacity = opacity(fromEnd: total - 1 - index)
                    faded.draw(Text.Layout.RunSlice(run: run, indices: glyph..<(glyph + 1)))
                    index += 1
                }
            }
        }
    }

    /// A character's opacity by its place from the end: fading in while young, full once past the fade.
    private func opacity(fromEnd: Int) -> Double {
        guard fromEnd >= 0, fromEnd < ages.count else { return 1 }
        guard ages[fromEnd] >= 0 else { return 0 }
        // Evenly, as Claude's does: its pixels brighten by about the same step every frame.
        let progress = min(max(ages[fromEnd] / Motion.Reveal.fadeDuration, 0), 1)
        return Motion.Reveal.fadeFrom + (1 - Motion.Reveal.fadeFrom) * progress
    }
}

#Preview("Reveal fade", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: Spacing.large) {
        // The last word has just landed; the one before it is halfway in.
        Text("A paragraph still arriving: its newest words fade in as they land")
            .textRenderer(RevealFade(ages: Array(repeating: 0.02, count: 5) + Array(repeating: 0.14, count: 5)))
        Text("The same paragraph once it has settled, every word at full strength")
    }
    .font(Typography.prose)
    .foregroundStyle(Palette.primaryText)
    .padding(Spacing.xLarge)
    .background(Palette.page)
}
