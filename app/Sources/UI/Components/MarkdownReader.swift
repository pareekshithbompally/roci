import MarkdownEngine
import SwiftUI

/// Markdown read with every mark hidden, set as `NotesEditor` writes it, in its own scroll at the window's edge.
public struct MarkdownReader: View {
    private let text: String
    private let document: String

    /// `document`: which file, for its outline rail.
    public init(_ text: String, document: String) {
        self.text = text
        self.document = document
    }

    public var body: some View {
        NativeTextViewWrapper(
            text: .constant(text), configuration: MarkdownEditorStyle.reading(document),
            fontName: MarkdownEditorStyle.font.fontName, fontSize: MarkdownEditorStyle.font.pointSize,
            isEditable: false
        )
        .engineOutline(document: document)
    }
}

#Preview("Markdown reader", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    MarkdownReader(
        "## Baseline\n| Kind | Recall |\n|---|---|\n| exact | **0.52** |\n\n- Latency: p50 39 ms", document: "preview"
    )
    .background(Palette.page)
}
