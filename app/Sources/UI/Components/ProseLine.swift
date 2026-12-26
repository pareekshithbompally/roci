import SwiftUI

/// A line of Markdown that no longer moves. With a link, or a page's `textAction`, the Mac draws it on the system text
/// view, which shows the hand over a link and the I-beam over words; SwiftUI's selectable text shows the I-beam over both.
struct ProseLine<Line: View>: View {
    let text: InlineMarkdown
    let style: TextStyle
    var color = Palette.primaryText
    var lineSpacing: CGFloat = 0
    /// Off while its words fade in or are read aloud: SwiftUI draws those.
    var isStill = true
    /// The line as SwiftUI draws it.
    @ViewBuilder let line: Line
    @Environment(\.textAction) private var action
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        #if os(macOS)
            if isStill, action != nil || text.hasLink {
                ProseText(
                    words: ProseWords.markdown(
                        text, style: style, color: color, lineSpacing: lineSpacing, dark: colorScheme == .dark),
                    action: action)
            } else {
                line
            }
        #else
            line
        #endif
    }
}
