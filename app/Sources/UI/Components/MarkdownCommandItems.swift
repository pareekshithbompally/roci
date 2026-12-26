#if os(macOS)
    import SwiftUI

    /// The Format commands as menu items, in groups, Text Color after the first; on only while notes are being written.
    public struct MarkdownCommandItems: View {
        @FocusedValue(\.notesDocument) private var focused
        /// The notes these items act on when the menu is the editor's own (the dock's Aa); else the focused notes.
        private let owner: String?

        public init(document: String? = nil) {
            owner = document
        }

        private var document: String? { owner ?? focused }

        public var body: some View {
            ForEach(Array(MarkdownCommand.groups.enumerated()), id: \.offset) { index, group in
                if index > 0 { Divider() }
                ForEach(group, id: \.self) { MarkdownCommandButton($0, document: document, keyed: owner == nil) }
                if index == 0 {
                    Menu(String(localized: "Text Color")) {
                        MarkdownColorItems(document: document, keyed: owner == nil)
                    }
                }
            }
            .disabled(document == nil)
        }
    }

    /// One Format command as a button; only the app's Format menu carries its shortcut (`keyed`), so none clash.
    struct MarkdownCommandButton: View {
        private let command: MarkdownCommand
        private let document: String?
        private let keyed: Bool

        init(_ command: MarkdownCommand, document: String?, keyed: Bool = false) {
            self.command = command
            self.document = document
            self.keyed = keyed
        }

        var body: some View {
            Button(command.title, systemImage: command.systemImage) {
                if let document { command.perform(in: document) }
            }
            .keyboardShortcut(keyed ? command.shortcut : nil)
        }
    }

    /// The note colours as menu items: Default, then each colour.
    struct MarkdownColorItems: View {
        let document: String?
        var keyed = false

        var body: some View {
            ForEach(Array(MarkdownCommand.colors.enumerated()), id: \.offset) { index, command in
                if index == 1 { Divider() }
                MarkdownCommandButton(command, document: document, keyed: keyed)
            }
        }
    }

    #Preview("Format commands", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
        Menu("Format") { MarkdownCommandItems() }
            .padding(Layout.sectionGap)
            .background(Palette.page)
    }
#endif
