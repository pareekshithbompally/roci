import AppKit
import MarkdownEngine
import SwiftUI

/// Notes in Markdown, as Apple Notes writes: styled as typed, pasted clean, growing in the page's scroll (design §5).
public struct NotesEditor: View {
    private let id: String
    private let placeholder: String
    private let onSave: (String) -> Void
    @State private var text: String
    @State private var saved: String
    @State private var isFocused = false
    @State private var pending: Task<Void, Never>?

    /// `id`: the document, so another starts fresh; `onSave`: the Markdown once writing pauses, and on leaving.
    public init(id: String, text: String, placeholder: String, onSave: @escaping (String) -> Void) {
        self.id = id
        self.placeholder = placeholder
        self.onSave = onSave
        _text = State(initialValue: text)
        _saved = State(initialValue: text)
    }

    public var body: some View {
        NativeTextViewWrapper(
            text: $text, configuration: MarkdownEditorStyle.writing, fontName: MarkdownEditorStyle.font.fontName,
            fontSize: MarkdownEditorStyle.font.pointSize, documentId: id, isFocused: $isFocused,
            placeholder: NSAttributedString(
                string: placeholder,
                attributes: [.font: MarkdownEditorStyle.font, .foregroundColor: Palette.appKitTertiaryText])
        )
        .focusedSceneValue(\.writesMarkdown, isFocused)
        .onChange(of: text) {
            pending?.cancel()
            pending = Task {
                try? await Task.sleep(for: Motion.saveDebounce)
                if !Task.isCancelled { save() }
            }
        }
        .onDisappear {
            pending?.cancel()
            save()
        }
        .toolbar { ToolbarItem { MarkdownFormatMenu() } }
    }

    private func save() {
        guard text != saved else { return }
        saved = text
        onSave(text)
    }
}

#Preview("Notes editor", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    NotesEditor(id: "preview", text: "# Pricing\n- BAA **timing**?\n- [ ] meters → harbor thu", placeholder: "Notes") {
        _ in
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
