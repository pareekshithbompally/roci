#if os(macOS)
    import AppKit
    import MarkdownEngine
    import SwiftUI

    /// Notes in Markdown, as Apple Notes writes them: styled as typed, pasted clean, growing in the page's scroll.
    public struct NotesEditor: View {
        private let document: String
        private let incoming: String
        private let placeholder: String
        private let onEdit: (String) -> Void
        private let configuration: MarkdownEditorConfiguration
        @State private var text: String
        @State private var isFocused = false

        /// `document`: whose notes; `text`: the notes as the model has them; `onEdit`: every edit, as typed.
        public init(document: String, text: String, placeholder: String, onEdit: @escaping (String) -> Void) {
            self.document = document
            incoming = text
            self.placeholder = placeholder
            self.onEdit = onEdit
            configuration = MarkdownEditorStyle.writing(document)
            _text = State(initialValue: text)
        }

        public var body: some View {
            VStack(spacing: .zero) {
                NativeTextViewWrapper(
                    text: $text, configuration: configuration, fontName: MarkdownEditorStyle.font.fontName,
                    fontSize: MarkdownEditorStyle.font.pointSize, documentId: document, parkingKey: Self.parkingKey,
                    isFocused: $isFocused,
                    fileDrop: EditorFileDrop(action: { _, _ in .refuse }, markdown: { _ in nil }, handOff: { _ in }),
                    placeholder: NSAttributedString(
                        string: placeholder,
                        attributes: [.font: MarkdownEditorStyle.font, .foregroundColor: Palette.appKitTertiaryText]))
                // The page goes on below the words: a click there writes at the end.
                Color.clear
                    .frame(height: Layout.notesPageBelow)
                    .contentShape(.rect)
                    .onTapGesture { isFocused = true }
            }
            .focusedSceneValue(\.notesDocument, isFocused ? document : nil)
            .writing(document, isFocused)
            .onChange(of: text) { _, text in if text != incoming { onEdit(text) } }
            .onChange(of: incoming) { _, incoming in if incoming != text { text = incoming } }
        }

        /// The one notes editor kept across meetings and tabs, so its undo history stays.
        private static let parkingKey = "notes"
    }

    #Preview("Notes editor", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
        NotesEditor(
            document: "preview", text: "# Pricing\n- BAA **timing**?\n- [ ] meters → harbor thu", placeholder: "Notes"
        ) { _ in }
        .padding(Layout.sectionGap)
        .background(Palette.page)
    }
#endif
