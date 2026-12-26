#if os(macOS)
    import PDFKit

    /// The system's PDF view with marks made on it: it reads and scrolls as ever, and gives clicks to the tool in hand.
    final class MarkupCanvas: PDFView {
        /// A drag under way.
        enum Gesture {
            case move(PDFAnnotation, from: CGPoint, before: MarkState)
            case resize(PDFAnnotation, before: MarkState)
            case draw([CGPoint], PDFPage)
            case shape(MarkupShape, from: CGPoint, to: CGPoint, PDFPage)
        }

        let markup: PDFMarkup
        let overlay = MarkupOverlay()
        var gesture: Gesture?
        private(set) var selected: PDFAnnotation?
        var editor: TextBoxEditor?
        /// The right-click menu's rows, which act while it is held.
        var contextMenu: NativeMenu?
        /// The words a chat's source pointed at, highlighted here only.
        private(set) var cited: WordBoxes?
        /// A scanned page's words on their way, for the place last gone to.
        private var reading: Task<Void, Never>?

        var place: DocumentPlace? {
            didSet {
                guard place != oldValue else { return }
                isPlaced = false
                needsLayout = true
            }
        }
        private var isPlaced = true

        init(_ markup: PDFMarkup) {
            self.markup = markup
            super.init(frame: .zero)
            autoScales = true
            backgroundColor = .clear
            document = markup.document
            markup.canvas = self
            NotificationCenter.default.addObserver(
                self, selector: #selector(zoomed), name: .PDFViewScaleChanged, object: self)
        }

        @available(*, unavailable) required init?(coder: NSCoder) { nil }

        /// Its own history, so Undo here never reaches another page's.
        override var undoManager: UndoManager? { markup.undo }

        override func layout() {
            super.layout()
            layOver()
            guard !isPlaced, !bounds.isEmpty else { return }
            isPlaced = true
            showPlace()
        }

        /// The quote highlighted (never written to the file), or its page alone; a scan's words are read first.
        private func showPlace() {
            cite(nil)
            guard let place, let number = place.page, let page = page(at: number - 1) else { return }
            if let range = place.quoteRange(in: page.string ?? ""), let words = page.selection(for: range) {
                return show(WordBoxes(words), on: page)
            }
            go(to: page)
            guard place.quote != nil else { return }
            reading = Task { [weak self, markup] in
                let lines = place.lines(in: await markup.readWords(on: number))
                guard !Task.isCancelled, !lines.isEmpty, let self, page.document === document else { return }
                show(WordBoxes(lines, on: page), on: page)
            }
        }

        private func show(_ words: WordBoxes, on page: PDFPage) {
            cite(words)
            guard let box = words.box(on: page) else { return go(to: page) }
            // Room around the words, as the text reader leaves.
            go(to: box.insetBy(dx: -Layout.sectionGap, dy: -Layout.sectionGap), on: page)
        }

        /// The page at `index`; nil past the document's ends, where PDFKit would raise.
        private func page(at index: Int) -> PDFPage? {
            guard let document, (0..<document.pageCount).contains(index) else { return nil }
            return document.page(at: index)
        }

        /// Takes `words` as the cited ones, in place of any before or still being read.
        private func cite(_ words: WordBoxes?) {
            reading?.cancel()
            reading = nil
            cited = words
            frameCited()
        }

        private func frameCited() {
            overlay.highlight(
                (cited?.pages ?? []).flatMap { words in words.lines.map { overlaid($0, on: words.page) } })
        }

        /// The view is going: nothing it waits for is still wanted.
        func close() {
            finishEditing()
            cite(nil)
            document = nil
        }

        /// The file as it is now, at the page being read.
        func showDocument() {
            let number = currentPage.flatMap { document?.index(for: $0) }
            gesture = nil
            select(nil)
            cite(nil)
            document = markup.document
            layOver()
            if let page = number.flatMap({ page(at: $0) }) { go(to: page) }
        }

        // MARK: Over the pages

        /// The overlay lies on the pages themselves, so it scrolls with them.
        private func layOver() {
            guard let pages = documentView else { return }
            if overlay.superview !== pages { pages.addSubview(overlay) }
            if overlay.frame != pages.bounds { overlay.frame = pages.bounds }
            frameCited()
            frameSelected()
        }

        @objc private func zoomed() {
            frameCited()
            frameSelected()
            editor?.follow()
        }

        /// A box on `page` as the overlay places it.
        func overlaid(_ box: CGRect, on page: PDFPage) -> CGRect {
            overlay.convert(convert(box, from: page), from: self)
        }

        func frameSelected() {
            guard let selected, let page = selected.page, editor == nil else { return overlay.frame(nil, corner: nil) }
            let corner = selected.isResizable ? corner(of: selected, on: page) : nil
            overlay.frame(
                overlaid(selected.bounds, on: page).insetBy(dx: -Spacing.hairline, dy: -Spacing.hairline),
                corner: corner.map { overlay.convert($0, from: self) })
        }

        /// The bottom trailing corner a shape or text box is resized by, in this view.
        func corner(of mark: PDFAnnotation, on page: PDFPage) -> CGRect {
            let box = convert(mark.bounds, from: page)
            let point = CGPoint(x: box.maxX, y: isFlipped ? box.maxY : box.minY)
            return CGRect(origin: point, size: .zero).insetBy(dx: -Spacing.xSmall, dy: -Spacing.xSmall)
        }

        // MARK: Marks

        func select(_ mark: PDFAnnotation?) {
            selected = mark
            frameSelected()
        }

        /// The topmost mark at `point`, which is in this view.
        func mark(at point: CGPoint) -> PDFAnnotation? {
            guard let page = page(for: point, nearest: false) else { return nil }
            let point = convert(point, to: page)
            return page.annotations.last { $0.shouldDisplay && $0.isHit(at: point) }
        }

        func pageChanged(_ page: PDFPage) {
            annotationsChanged(on: page)
            if selected?.page == nil { selected = nil }
            frameSelected()
        }

        /// The selected words; nil when none are.
        var selectedWords: WordBoxes? {
            currentSelection.flatMap { $0.string?.isEmpty == false ? WordBoxes($0) : nil }
        }

        /// Marks the selected words, or the cited ones when `words` says so; whether there were any.
        func markSelection(as mark: HighlightMark, words: WordBoxes? = nil) -> Bool {
            guard markup.canMarkUp, let words = words ?? selectedWords else { return false }
            markup.undo.beginUndoGrouping()
            for words in words.pages {
                PDFAnnotation.marking(words.lines, as: mark).map { markup.add($0, to: words.page) }
            }
            markup.undo.endUndoGrouping()
            if words == cited { cite(nil) }
            clearSelection()
            return true
        }

        /// Makes the selected mark on words another kind; whether there was one.
        func remarkSelected(as mark: HighlightMark) -> Bool {
            guard let old = selected, old.kind == .words, let page = old.page,
                let new = PDFAnnotation.marking(old.markedLines, as: mark)
            else { return false }
            new.contents = old.contents
            markup.undo.beginUndoGrouping()
            markup.remove(old)
            markup.add(new, to: page)
            markup.undo.endUndoGrouping()
            select(new)
            return true
        }

        func restyleSelected(_ look: MarkupLook) {
            guard let selected else { return }
            change(selected) { $0.wear(look) }
        }

        /// One change to a mark, undone as one.
        func change(_ mark: PDFAnnotation, _ edit: (PDFAnnotation) -> Void) {
            TextBoxLook.restore(mark)
            let before = MarkState(mark)
            edit(mark)
            markup.changed(mark, from: before)
        }

        func removeSelected() {
            guard let selected else { return }
            select(nil)
            markup.remove(selected)
        }

        /// A note beside the mark, or where a click was, open to write in.
        func addNote(at point: CGPoint, on page: PDFPage) {
            let note = PDFAnnotation.note(at: point)
            markup.add(note, to: page)
            markup.pick(.select)
            open(note)
        }

        func open(_ note: PDFAnnotation) {
            guard let page = note.page else { return }
            select(note)
            var place = convert(note.bounds, from: page)
            // SwiftUI's popover measures from the top.
            if !isFlipped { place.origin.y = bounds.height - place.maxY }
            markup.openNote = .init(mark: note, place: place, text: note.contents ?? "")
        }

        // MARK: Tools

        /// A mark is being dragged or written.
        var isBusy: Bool { gesture != nil || editor != nil }

        func toolChanged() {
            if markup.tool != .text { clearSelection() }
            window?.invalidateCursorRects(for: self)
            window?.makeFirstResponder(self)
        }

        override func setCursorFor(_ area: PDFAreaOfInterest) {
            switch markup.tool {
            case .text: super.setCursorFor(area)
            case .select: NSCursor.arrow.set()
            case .draw, .shape, .textBox, .note: NSCursor.crosshair.set()
            }
        }

        override func keyDown(with event: NSEvent) {
            switch event.specialKey {
            case .delete, .backspace, .deleteForward:
                if selected == nil { super.keyDown(with: event) } else { removeSelected() }
            default:
                let isEscape = event.charactersIgnoringModifiers == "\u{1b}"
                let isHeld = selected != nil || markup.tool != .text || markup.isHighlighting
                guard isEscape, isHeld else { return super.keyDown(with: event) }
                markup.putAway()
            }
        }
    }
#endif
