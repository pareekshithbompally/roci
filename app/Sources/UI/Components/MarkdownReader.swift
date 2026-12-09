import MarkdownEngine
import SwiftUI

/// Markdown read with every mark hidden, set as `NotesEditor` writes it, in its own scroll at the window's edge.
public struct MarkdownReader: View {
    private let text: String

    public init(_ text: String) {
        self.text = text
    }

    public var body: some View {
        NativeTextViewWrapper(
            text: .constant(text), configuration: MarkdownEditorStyle.reading,
            fontName: MarkdownEditorStyle.font.fontName, fontSize: MarkdownEditorStyle.font.pointSize,
            isEditable: false)
    }
}

#Preview("Markdown reader", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    MarkdownReader("## Baseline\n| Kind | Recall |\n|---|---|\n| exact | **0.52** |\n\n- Latency: p50 39 ms")
        .background(Palette.page)
}
