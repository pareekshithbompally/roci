import SwiftUI

/// The Format commands as menu items, in groups, Text Color after the first; on only while notes are being written.
public struct MarkdownCommandItems: View {
    @FocusedValue(\.notesDocument) private var document

    public init() {}

    public var body: some View {
        ForEach(Array(MarkdownCommand.groups.enumerated()), id: \.offset) { index, group in
            if index > 0 { Divider() }
            ForEach(group, id: \.self, content: item)
            if index == 0 {
                Menu(String(localized: "Text Color")) {
                    item(.color(nil))
                    Divider()
                    ForEach(NoteColor.allCases, id: \.self) { item(.color($0)) }
                }
            }
        }
        .disabled(document == nil)
    }

    private func item(_ command: MarkdownCommand) -> some View {
        Button(command.title, systemImage: command.systemImage) {
            if let document { command.perform(in: document) }
        }
        .keyboardShortcut(command.shortcut)
    }
}

#Preview("Format commands", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    Menu("Format") { MarkdownCommandItems() }
        .padding(Layout.sectionGap)
        .background(Palette.page)
}
