#if os(macOS)
    import PDFKit

    /// The system's text view over a text box while its words are written.
    final class TextBoxEditor: NSTextView {
        let box: PDFAnnotation
        let page: PDFPage
        private let before: MarkState
        private weak var canvas: MarkupCanvas?

        static func make(_ box: PDFAnnotation, on page: PDFPage, in canvas: MarkupCanvas) -> TextBoxEditor {
            let words = NSTextContainer(size: CGSize(width: box.bounds.width, height: .greatestFiniteMagnitude))
            words.widthTracksTextView = true
            words.lineFragmentPadding = .zero
            let layout = NSTextLayoutManager()
            layout.textContainer = words
            let storage = NSTextContentStorage()
            storage.addTextLayoutManager(layout)
            return TextBoxEditor(box, on: page, in: canvas, words: words)
        }

        private init(_ box: PDFAnnotation, on page: PDFPage, in canvas: MarkupCanvas, words: NSTextContainer) {
            self.box = box
            self.page = page
            self.canvas = canvas
            before = MarkState(box)
            super.init(frame: .zero, textContainer: words)
            isRichText = false
            allowsUndo = true
            string = box.contents ?? ""
            textColor = box.fontColor
            insertionPointColor = box.fontColor ?? .black
            backgroundColor = before.color ?? .clear
            drawsBackground = before.color != nil
            follow()
        }

        @available(*, unavailable) required init?(coder: NSCoder) { nil }

        /// Typing is undone here, letter by letter; the box as a whole by the page.
        override var undoManager: UndoManager? { typing }
        private let typing = UndoManager()

        /// Keeps to its box as the words grow and the page zooms.
        func follow() {
            guard let canvas, let superview else { return }
            let scale = canvas.scaleFactor
            font = box.font.map { $0.withSize($0.pointSize * scale) }
            textContainerInset = NSSize(
                width: MarkupMetrics.textInset * scale, height: MarkupMetrics.textInset * scale)
            frame = superview.convert(canvas.convert(box.bounds, from: page), from: canvas)
        }

        override func viewDidMoveToSuperview() {
            super.viewDidMoveToSuperview()
            follow()
        }

        override func didChangeText() {
            super.didChangeText()
            box.contents = string
            box.fitWords()
            follow()
        }

        override func cancelOperation(_ sender: Any?) { canvas?.finishEditing() }

        /// The words as written, on the page: a new box with none is never added, an old one left with none goes.
        func finish(in markup: PDFMarkup) {
            box.shouldDisplay = true
            let isEmpty = string.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            if box.page == nil {
                if !isEmpty { markup.add(box, to: page) }
            } else if isEmpty {
                box.show(before)
                markup.remove(box)
            } else {
                markup.changed(box, from: before)
            }
        }
    }

    extension MarkupCanvas {
        /// Opens a text box, new or already on the page, to write in.
        func write(_ box: PDFAnnotation, on page: PDFPage) {
            finishEditing()
            TextBoxLook.restore(box)
            guard let pages = documentView else { return }
            let editor = TextBoxEditor.make(box, on: page, in: self)
            self.editor = editor
            box.shouldDisplay = false
            annotationsChanged(on: page)
            frameSelected()
            pages.addSubview(editor)
            window?.makeFirstResponder(editor)
        }

        /// Ends writing in a text box, which is then selected.
        func finishEditing() {
            guard let editor else { return }
            self.editor = nil
            editor.finish(in: markup)
            editor.removeFromSuperview()
            annotationsChanged(on: editor.page)
            if editor.box.page != nil {
                markup.pick(.select)
                select(editor.box)
            }
            markup.cameToRest()
        }
    }
#endif
