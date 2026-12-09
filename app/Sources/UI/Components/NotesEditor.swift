import AppKit
import SwiftUI

/// Notes as a clean rich page, as Apple Notes: Markdown-style lists and headings, the Aa menu, ⌘B ⌘I ⌘U, Format menu.
public struct NotesEditor: View {
    private let text: String
    private let formatting: Data?
    private let placeholder: String
    private let onChange: (String, Data?) -> Void
    @State private var view: NSTextView?
    @State private var isEmpty: Bool

    /// `onChange`: the plain text and its RTF, once writing pauses.
    public init(
        text: String, formatting: Data?, placeholder: String, onChange: @escaping (String, Data?) -> Void
    ) {
        self.text = text
        self.formatting = formatting
        self.placeholder = placeholder
        self.onChange = onChange
        _isEmpty = State(initialValue: text.isEmpty)
    }

    public var body: some View {
        NotesTextView(
            text: text, formatting: formatting, onReady: { view = $0 }, onEmpty: { isEmpty = $0 },
            onChange: onChange
        )
        .overlay(alignment: .topLeading) {
            if isEmpty {
                Text(placeholder)
                    .font(Typography.prose)
                    .foregroundStyle(Palette.tertiaryText)
                    .padding(.leading, Spacing.xSmall)
                    .allowsHitTesting(false)
            }
        }
        .toolbar { ToolbarItem { formatMenu } }
    }

    /// Aa: the formatting Apple Notes offers, on the selection or for what is typed next.
    private var formatMenu: some View {
        Menu {
            Button(String(localized: "Bold")) { view?.toggleNoteTrait(.boldFontMask) }
            Button(String(localized: "Italic")) { view?.toggleNoteTrait(.italicFontMask) }
            Button(String(localized: "Underline")) { view?.toggleNoteLine(.underlineStyle) }
            Button(String(localized: "Strikethrough")) { view?.toggleNoteLine(.strikethroughStyle) }
            Divider()
            Menu(String(localized: "Text Color")) {
                Button(String(localized: "Default")) { view?.setNoteTextColor(nil) }
                ForEach(Palette.noteColors, id: \.title) { choice in
                    Button(choice.title) { view?.setNoteTextColor(choice.color) }
                }
            }
            Menu(String(localized: "Highlight")) {
                Button(String(localized: "None")) { view?.setNoteHighlight(nil) }
                ForEach(Palette.noteColors, id: \.title) { choice in
                    Button(choice.title) {
                        view?.setNoteHighlight(choice.color.withAlphaComponent(Palette.noteHighlightAlpha))
                    }
                }
            }
            Divider()
            Button(String(localized: "Bulleted List")) { view?.toggleNoteList(numbered: false) }
            Button(String(localized: "Numbered List")) { view?.toggleNoteList(numbered: true) }
        } label: {
            Label(String(localized: "Format"), systemImage: "textformat")
        }
        .help(String(localized: "Format"))
    }
}

#Preview("Notes editor", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    NotesEditor(text: "BAA timing?\nmeters → harbor thu", formatting: nil, placeholder: "Notes") { _, _ in }
        .padding(Layout.sectionGap)
        .background(Palette.page)
}
