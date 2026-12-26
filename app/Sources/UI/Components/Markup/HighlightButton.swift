#if os(macOS)
    import SwiftUI

    /// The toolbar's Highlight, as Preview's: a click marks the selected words or turns marking on, its arrow picks the mark.
    public struct HighlightButton: View {
        private let markup: PDFMarkup

        public init(_ markup: PDFMarkup) {
            self.markup = markup
        }

        public var body: some View {
            Menu {
                let option = MenuChoice(selection: Binding(get: { markup.look.highlight }, set: markup.pick))
                ForEach(HighlightMark.colors, id: \.self) { mark in
                    option(mark) { MenuOption(mark.title, image: .swatch(mark.color)) }
                }
                Divider()
                option(.underline) { MenuOption(HighlightMark.underline.title, systemImage: "underline") }
                option(.strikethrough) { MenuOption(HighlightMark.strikethrough.title, systemImage: "strikethrough") }
            } label: {
                Label(
                    MarkupCopy.highlight,
                    systemImage: markup.isHighlighting ? "highlighter.badge.ellipsis" : "highlighter")
            } primaryAction: {
                markup.highlight()
            }
            .disabled(!markup.canMarkUp)
            .help(MarkupCopy.highlight)
            .accessibilityAddTraits(markup.isHighlighting ? .isSelected : [])
        }
    }

    #Preview("Highlight button") {
        HighlightButton(.preview).padding(Spacing.large)
    }
#endif
