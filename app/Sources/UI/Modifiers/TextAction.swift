import SwiftUI

/// One thing to do with words in the text on screen: an item in their right-click menu, its popover at those words.
struct TextAction: Equatable {
    let title: String
    let isEnabled: Bool
    let panel: @MainActor (_ words: String, _ close: @escaping @MainActor () -> Void) -> AnyView

    /// The panel isn't compared: text is drawn again only when the menu's item changes.
    nonisolated static func == (lhs: TextAction, rhs: TextAction) -> Bool {
        lhs.title == rhs.title && lhs.isEnabled == rhs.isEnabled
    }
}

extension EnvironmentValues {
    /// What the text inside offers on a right-click, on the Mac alone; with one, the kit draws that text in `ProseText`.
    @Entry var textAction: TextAction?
}

#if os(macOS)
    extension View {
        /// Adds `title` to the right-click menu of the text inside (`MarkdownView`, and `HighlightedText` given a style): the
        /// Mac selects the word clicked, or keeps the words selected, and `panel` opens at them.
        public func textAction<Panel: View>(
            _ title: String, isEnabled: Bool = true,
            @ViewBuilder panel:
                @escaping @MainActor (_ words: String, _ close: @escaping @MainActor () -> Void) -> Panel
        ) -> some View {
            environment(\.textAction, TextAction(title: title, isEnabled: isEnabled) { AnyView(panel($0, $1)) })
        }
    }
#endif
