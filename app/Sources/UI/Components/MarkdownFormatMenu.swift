import SwiftUI

/// The toolbar's Aa menu while notes are open: the Format commands (`MarkdownCommand`), as Apple Notes' Aa.
public struct MarkdownFormatMenu: View {
    /// The editor whose toolbar it is: a toolbar menu takes focus from the text as it opens, so it doesn't ask focus.
    private let document: String?

    public init(document: String? = nil) {
        self.document = document
    }

    public var body: some View {
        Menu {
            MarkdownCommandItems(document: document)
        } label: {
            Label(String(localized: "Format"), systemImage: "textformat")
        }
        .help(String(localized: "Format"))
    }
}

#Preview("Format menu", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    MarkdownFormatMenu()
        .padding(Layout.sectionGap)
        .background(Palette.page)
}
