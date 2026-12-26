#if os(macOS)
    import SwiftUI

    /// Every Format command in one Aa menu (`MarkdownCommand`), as Apple Notes' Aa: the dock's tools when short of room.
    public struct MarkdownFormatMenu: View {
        /// The notes it acts on, named rather than asked of focus, which a menu takes as it opens.
        private let document: String?

        public init(document: String? = nil) {
            self.document = document
        }

        public var body: some View {
            Menu {
                MarkdownCommandItems(document: document).labelStyle(.titleAndIcon).systemIcons()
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
#endif
