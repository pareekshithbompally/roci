import Foundation
import SwiftUI

/// Text still arriving: each newly shown character fades in from `Motion.Reveal.fadeFrom` to full over
/// `Motion.Reveal.fadeDuration`, evenly, so new words land softly while the rest holds still. `ages` are the newest
/// characters' ages in seconds (how long since each showed; below zero, it hasn't yet), newest first; every older
/// character draws at full strength.
/// `rises`: swept in, as a reply's lines are: each rises into its place as it fades in (`Motion.Reveal.rise`).
/// Use none under Reduce Motion.
public struct RevealFade: TextRenderer {
    public var ages: [Double]
    private let rises: Bool

    public init(ages: [Double], rises: Bool = false) {
        self.ages = ages
        self.rises = rises
    }

    /// Room under the text for words still below their places.
    public var displayPadding: EdgeInsets {
        EdgeInsets(top: 0, leading: 0, bottom: rises ? Motion.Reveal.rise : 0, trailing: 0)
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
                    if rises {
                        let left = pow(1 - progress(fromEnd: total - 1 - index, over: Motion.Reveal.riseDuration), 3)
                        faded.opacity = 1 - left
                        faded.translateBy(x: .zero, y: Motion.Reveal.rise * left)
                    } else {
                        faded.opacity = opacity(fromEnd: total - 1 - index)
                    }
                    faded.draw(Text.Layout.RunSlice(run: run, indices: glyph..<(glyph + 1)))
                    index += 1
                }
            }
        }
    }

    /// A character's opacity by its place from the end: fading in while young, full once past the fade.
    private func opacity(fromEnd: Int) -> Double {
        if fromEnd >= 0, fromEnd < ages.count, ages[fromEnd] < 0 { return 0 }
        let progress = progress(fromEnd: fromEnd, over: Motion.Reveal.fadeDuration)
        return Motion.Reveal.fadeFrom + (1 - Motion.Reveal.fadeFrom) * progress
    }

    /// How far in a character is, 0 to 1, by its place from the end.
    private func progress(fromEnd: Int, over duration: Double) -> Double {
        guard fromEnd >= 0, fromEnd < ages.count else { return 1 }
        return min(max(ages[fromEnd] / duration, 0), 1)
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
