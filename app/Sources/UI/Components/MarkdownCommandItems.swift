import SwiftUI

/// The Format commands as menu items, in groups, Text Color after the first; on only while notes are being written.
public struct MarkdownCommandItems: View {
    @FocusedValue(\.writesMarkdown) private var writesMarkdown

    public init() {}

    public var body: some View {
        ForEach(Array(MarkdownCommand.groups.enumerated()), id: \.offset) { index, group in
            if index > 0 { Divider() }
            ForEach(group, id: \.self, content: item)
            if index == 0 {
                Menu(String(localized: "Text Color")) {
                    ForEach(Palette.noteColors, id: \.name) { item(.color($0.name)) }
                }
            }
        }
        .disabled(writesMarkdown != true)
    }

    private func item(_ command: MarkdownCommand) -> some View {
        Button(command.title, systemImage: command.systemImage) { command.perform() }
            .keyboardShortcut(command.shortcut)
    }
}
