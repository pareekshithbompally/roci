import SwiftUI

/// The toolbar's Aa menu while notes are open: the Format commands (`MarkdownCommand`), as Apple Notes' Aa.
public struct MarkdownFormatMenu: View {
    public init() {}

    public var body: some View {
        Menu {
            MarkdownCommandItems()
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
