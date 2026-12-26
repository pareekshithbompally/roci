#if os(macOS)
    import AppKit
    import SwiftUI

    /// The dock's tools while the page's notes are being written: Format and Done.
    struct WritingTools: View {
        let document: String

        var body: some View {
            FormatTools(document: document)
            Button(String(localized: "Done"), systemImage: "checkmark") {
                NSApp.keyWindow?.makeFirstResponder(nil)
            }
            .help(String(localized: "Done"))
        }
    }

    /// The Format commands in the dock as Table and four menus; short of room, the one Aa menu.
    private struct FormatTools: View {
        let document: String

        var body: some View {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: Spacing.small) {
                    MarkdownCommandButton(.table, document: document)
                    menu(String(localized: "Headings"), systemImage: "textformat.size") {
                        ForEach(MarkdownCommand.headings, id: \.self) { MarkdownCommandButton($0, document: document) }
                    }
                    menu(String(localized: "Lists"), systemImage: "list.bullet") {
                        ForEach(MarkdownCommand.blocks, id: \.self) { MarkdownCommandButton($0, document: document) }
                    }
                    menu(String(localized: "Text Color"), systemImage: "paintpalette") {
                        MarkdownColorItems(document: document)
                    }
                    menu(String(localized: "Text Style"), systemImage: "bold.italic.underline") {
                        ForEach(MarkdownCommand.inline, id: \.self) { MarkdownCommandButton($0, document: document) }
                    }
                }
                MarkdownFormatMenu(document: document)
            }
            .menuStyle(.button)
            .menuIndicator(.visible)
        }

        private func menu(_ title: String, systemImage: String, @ViewBuilder items: () -> some View) -> some View {
            Menu {
                items().labelStyle(.titleAndIcon).systemIcons()
            } label: {
                Label(title, systemImage: systemImage)
            }
            .fixedSize()
            .help(title)
        }
    }

    #Preview("Writing tools") {
        HStack(spacing: Spacing.small) { WritingTools(document: "preview") }
            .buttonStyle(.borderless)
            .labelStyle(.iconOnly)
            .padding(Spacing.large)
            .background(Palette.page)
    }
#endif
