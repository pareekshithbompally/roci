#if os(macOS)
    import Observation
    import PDFKit

    /// A PDF being read and marked up: its document, the tool in hand, and every change to its marks, each one undoable.
    @Observable @MainActor public final class PDFMarkup {
        /// A note whose words are open to write in.
        struct OpenNote {
            let mark: PDFAnnotation
            /// Where it is in the reader, for its popover.
            let place: CGRect
            var text: String
        }

        public let url: URL
        /// The file takes marks: it is no longer so for one locked against changes.
        public private(set) var canMarkUp = false
        /// What the next mark looks like.
        public private(set) var look: MarkupLook
        /// The markup bar is out.
        public var isBarShown = false
        /// Words are marked as they are selected.
        public private(set) var isHighlighting = false
        public private(set) var tool: MarkupTool = .text
        var openNote: OpenNote?

        @ObservationIgnored private(set) var document: PDFDocument?
        @ObservationIgnored weak var canvas: MarkupCanvas?
        @ObservationIgnored let undo = UndoManager()
        @ObservationIgnored private var file: FileWatch?
        /// Counts the changes made, and those the file has.
        @ObservationIgnored private var changes = 0
        @ObservationIgnored private var written = 0
        @ObservationIgnored private var kept = 0
        @ObservationIgnored private let onChange: @MainActor () -> Void
        @ObservationIgnored private let onLook: @MainActor (MarkupLook) -> Void
        @ObservationIgnored private let scan: @MainActor (_ page: Int) async -> [ScannedWord]
        /// The scanned page read last, so going back and forth between its passages reads it once.
        @ObservationIgnored private var scanned: (page: Int, words: [ScannedWord])?

        /// `onChange`: there is something to save; `onLook`: the look was picked, to keep for next time; `scan`: the words
        /// on a scanned page, from 1.
        public init(
            url: URL, look: MarkupLook, onChange: @escaping @MainActor () -> Void,
            onLook: @escaping @MainActor (MarkupLook) -> Void,
            scan: @escaping @MainActor (_ page: Int) async -> [ScannedWord] = { _ in [] }
        ) {
            self.url = url
            self.look = look
            self.onChange = onChange
            self.onLook = onLook
            self.scan = scan
            file = FileWatch(url) { [weak self] in self?.takeOutsideChange() }
            open()
        }

        isolated deinit { file?.stop() }

        private func open() {
            scanned = nil
            document = PDFDocument(url: url)
            // Writing an encrypted file again could drop its protection.
            canMarkUp = document.map { $0.allowsCommenting && !$0.isLocked && !$0.isEncrypted } ?? false
        }

        /// Another app wrote the file: read again, unless marks made here, one being written too, are still to be saved.
        private func takeOutsideChange() {
            finishEditing()
            guard !hasUnsaved else { return }
            undo.removeAllActions()
            open()
            canvas?.showDocument()
        }

        /// The words on a scanned page, from 1, read from its picture; none for a page with text of its own.
        func readWords(on page: Int) async -> [ScannedWord] {
            if let scanned, scanned.page == page { return scanned.words }
            let read = document
            let words = await scan(page)
            // The file may have changed meanwhile.
            if read === document, !words.isEmpty { scanned = (page, words) }
            return words
        }

        // MARK: Tools

        /// The toolbar's Highlight: marks the words already selected, else turns marking as you select on or off.
        func highlight() {
            if canvas?.markSelection(as: look.highlight) == true { return }
            let turnsOn = !isHighlighting
            // First: ending a text box picks a tool, which turns highlighting off.
            if turnsOn { hold(.text) }
            isHighlighting = turnsOn
        }

        func pick(_ mark: HighlightMark) {
            restyle { $0.highlight = mark }
            if canvas?.remarkSelected(as: mark) == true { return }
            if canvas?.markSelection(as: mark) != true {
                hold(.text)
                isHighlighting = true
            }
        }

        func pick(_ tool: MarkupTool) {
            isHighlighting = false
            hold(tool)
        }

        /// Picks part of the look: the selected mark takes it, and so does the next one.
        func restyleMarks(_ change: (inout MarkupLook) -> Void) {
            restyle(change)
            canvas?.restyleSelected(look)
        }

        /// Puts the tools down.
        func putAway() {
            isHighlighting = false
            hold(.text)
        }

        private func hold(_ tool: MarkupTool) {
            canvas?.finishEditing()
            if tool != .select { canvas?.select(nil) }
            self.tool = tool
            canvas?.toolChanged()
        }

        private func restyle(_ change: (inout MarkupLook) -> Void) {
            var look = look
            change(&look)
            guard look != self.look else { return }
            self.look = look
            onLook(look)
        }

        // MARK: Changes

        func add(_ mark: PDFAnnotation, to page: PDFPage) {
            page.addAnnotation(mark)
            undo.registerUndo(withTarget: self) { $0.remove(mark) }
            changed(page)
        }

        func remove(_ mark: PDFAnnotation) {
            guard let page = mark.page else { return }
            // Another app's note keeps its window as an annotation of its own.
            let popup = mark.popup.flatMap { $0.page === page ? $0 : nil }
            popup.map(page.removeAnnotation)
            page.removeAnnotation(mark)
            undo.registerUndo(withTarget: self) { markup in
                popup.map(page.addAnnotation)
                markup.add(mark, to: page)
            }
            changed(page)
        }

        /// `mark` was changed from `before`.
        func changed(_ mark: PDFAnnotation, from before: MarkState) {
            guard MarkState(mark) != before, let page = mark.page else { return }
            undo.registerUndo(withTarget: self) { markup in
                let after = MarkState(mark)
                mark.show(before)
                markup.changed(mark, from: after)
            }
            changed(page)
        }

        private func changed(_ page: PDFPage) {
            changes += 1
            canvas?.pageChanged(page)
            onChange()
        }

        /// Keeps the open note's words.
        func closeNote() {
            guard let note = openNote else { return }
            openNote = nil
            guard note.text != note.mark.contents ?? "" else { return }
            let before = MarkState(note.mark)
            note.mark.contents = note.text
            changed(note.mark, from: before)
        }

        // MARK: Saving

        /// Marks made here that the file doesn't have.
        public var hasUnsaved: Bool { changes != kept }

        /// Not in the middle of a mark, which would be written half made.
        public var isAtRest: Bool { canvas?.isBusy != true }

        /// Ends what is being written, so a save has it all.
        public func finishEditing() {
            canvas?.finishEditing()
            closeNote()
        }

        /// Something was held back from a save while it was being made.
        func cameToRest() {
            if hasUnsaved { onChange() }
        }

        /// Writes the marked-up file to `draft`; an error, with nothing left there, unless it opens again whole.
        public func write(to draft: URL) throws {
            written = changes
            file?.pause()
            let isWhole = autoreleasepool {
                guard let document, document.write(to: draft) else { return false }
                return PDFDocument(url: draft)?.pageCount == document.pageCount
            }
            guard isWhole else {
                discard(draft)
                throw CocoaError(.fileWriteUnknown)
            }
        }

        /// The draft last written is the file now.
        public func drafted() {
            kept = written
            file?.resume()
        }

        /// The draft last written didn't become the file.
        public func discard(_ draft: URL) {
            try? FileManager.default.removeItem(at: draft)
            file?.resume()
        }
    }
#endif
