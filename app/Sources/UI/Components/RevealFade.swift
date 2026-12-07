import SwiftUI

/// Text that is still arriving: its newest characters fade in along a soft leading edge, `Motion.Reveal.fadeCharacters`
/// long, so a growing paragraph glides instead of ticking. `strength` 1 while the text grows; animate it to 0 when it
/// stops and the edge brightens away. Use none under Reduce Motion.
public struct RevealFade: TextRenderer {
    public var strength: Double

    public init(strength: Double) {
        self.strength = strength
    }

    public var animatableData: Double {
        get { strength }
        set { strength = newValue }
    }

    public func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        let total = layout.reduce(0) { count, line in count + line.reduce(0) { $0 + $1.count } }
        var index = 0
        for line in layout {
            for run in line {
                for glyph in run.indices {
                    // How far this glyph is from the newest one, as a share of the edge: 0 at the edge, 1 past it.
                    let distance = Double(total - 1 - index) / Motion.Reveal.fadeCharacters
                    var faded = context
                    faded.opacity = 1 - strength * (1 - Motion.Reveal.edgeOpacity) * max(0, 1 - distance)
                    faded.draw(Text.Layout.RunSlice(run: run, indices: glyph..<(glyph + 1)))
                    index += 1
                }
            }
        }
    }
}

#Preview("Reveal fade", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: Spacing.large) {
        Text("A paragraph still arriving: its newest words are fading in at the edge")
            .textRenderer(RevealFade(strength: 1))
        Text("The same paragraph once it has settled, every word at full strength")
            .textRenderer(RevealFade(strength: 0))
    }
    .font(Typography.prose)
    .foregroundStyle(Palette.primaryText)
    .padding(Spacing.xLarge)
    .background(Palette.page)
}
