import SwiftUI

/// The menu bar's Format menu: the Markdown commands for notes.
public struct MarkdownFormatCommands: Commands {
    public init() {}

    public var body: some Commands {
        CommandMenu(String(localized: "Format")) { MarkdownCommandItems() }
    }
}

extension FocusedValues {
    /// Whether a notes editor (`NotesEditor`) has the focus in the key window.
    @Entry var writesMarkdown: Bool?
}
