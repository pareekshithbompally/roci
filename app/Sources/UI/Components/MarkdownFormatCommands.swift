#if os(macOS)
    import SwiftUI

    /// The menu bar's Format menu: the Markdown commands for notes.
    public struct MarkdownFormatCommands: Commands {
        public init() {}

        public var body: some Commands {
            CommandMenu(String(localized: "Format")) { MarkdownCommandItems() }
        }
    }

    extension FocusedValues {
        /// The notes document being written in the key window (`NotesEditor`), which the Format commands go to.
        @Entry var notesDocument: String?
    }
#endif
