#if os(macOS)
    import SwiftUI

    /// A PDF read and marked up in place, fitted to the width, gone to `place` each time it is opened there.
    public struct PDFMarkupView: View {
        @Bindable private var markup: PDFMarkup
        private let place: DocumentPlace?

        public init(_ markup: PDFMarkup, place: DocumentPlace? = nil) {
            self.markup = markup
            self.place = place
        }

        public var body: some View {
            UnderBottomBar { CanvasHost(markup: markup, place: place, bottomInset: $0) }
                .anchoredPopover(isPresented: isNoteOpen, anchor: .rect(.rect(notePlace)), arrowEdge: .trailing) {
                    NoteEditor(text: noteText)
                }
        }

        private var notePlace: CGRect { markup.openNote?.place ?? .zero }

        private var isNoteOpen: Binding<Bool> {
            Binding(get: { markup.openNote != nil }, set: { if !$0 { markup.closeNote() } })
        }

        private var noteText: Binding<String> {
            Binding(get: { markup.openNote?.text ?? "" }, set: { markup.openNote?.text = $0 })
        }
    }

    /// A note's words, in its popover.
    private struct NoteEditor: View {
        @Binding var text: String
        @FocusState private var isFocused: Bool

        var body: some View {
            TextEditor(text: $text)
                .font(Typography.body)
                .scrollContentBackground(.hidden)
                .focused($isFocused)
                .frame(width: Layout.noteWidth, height: Layout.noteHeight)
                .padding(Spacing.medium)
                .accessibilityLabel(MarkupCopy.note)
                .onAppear { isFocused = true }
        }
    }

    private struct CanvasHost: NSViewRepresentable {
        let markup: PDFMarkup
        let place: DocumentPlace?
        let bottomInset: CGFloat

        func makeNSView(context: Context) -> MarkupCanvas { MarkupCanvas(markup) }

        func updateNSView(_ view: MarkupCanvas, context: Context) {
            view.insetScrolling(bottom: bottomInset)
            view.place = place
        }

        static func dismantleNSView(_ view: MarkupCanvas, coordinator: ()) { view.close() }
    }

    #Preview("PDF markup", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        PDFMarkupView(.preview)
            .safeAreaInset(edge: .top, spacing: .zero) { MarkupBar(.preview) }
    }

    extension PDFMarkup {
        /// A session on no file, for previews.
        static var preview: PDFMarkup {
            PDFMarkup(url: URL(filePath: "/dev/null"), look: .standard, onChange: {}, onLook: { _ in })
        }
    }
#endif
