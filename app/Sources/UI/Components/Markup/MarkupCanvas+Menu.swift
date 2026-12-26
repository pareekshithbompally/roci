#if os(macOS)
    import PDFKit

    extension MarkupCanvas {
        /// A mark's own menu; on selected or cited words, marking them, over the system's (Copy, Look Up).
        override func menu(for event: NSEvent) -> NSMenu? {
            guard markup.canMarkUp else { return super.menu(for: event) }
            let point = convert(event.locationInWindow, from: nil)
            if let mark = mark(at: point) {
                select(mark)
                return hold(entries(for: mark)).contextMenu()
            }
            let system = super.menu(for: event)
            guard let page = page(for: point, nearest: false) else { return system }
            let spot = convert(point, to: page)
            guard let words = words(at: spot, on: page) else { return system }
            return hold(entries(for: words, on: page)).contextMenu(over: system)
        }

        private func hold(_ entries: [MenuEntry]) -> NativeMenu {
            let menu = NativeMenu { entries }
            contextMenu = menu
            return menu
        }

        /// The selected words, else the cited ones when the click is on them.
        private func words(at spot: CGPoint, on page: PDFPage) -> WordBoxes? {
            if let selectedWords { return selectedWords }
            guard let cited, cited.lines(on: page).contains(where: { $0.contains(spot) }) else { return nil }
            return cited
        }

        private func entries(for words: WordBoxes, on page: PDFPage) -> [MenuEntry] {
            let highlight = HighlightMark.colors.contains(markup.look.highlight) ? markup.look.highlight : .yellow
            let mark = { [weak self] (mark: HighlightMark) in _ = self?.markSelection(as: mark, words: words) }
            return [
                .action(MarkupCopy.highlight, icon: .swatch(highlight.color)) { mark(highlight) },
                .action(HighlightMark.underline.title, icon: .symbol("underline")) { mark(.underline) },
                .action(HighlightMark.strikethrough.title, icon: .symbol("strikethrough")) { mark(.strikethrough) },
                .action(MarkupCopy.addNote, icon: .symbol("note.text")) { [weak self] in
                    mark(highlight)
                    if let box = words.box(on: page) { self?.addNote(beside: box, on: page) }
                },
            ]
        }

        private func entries(for mark: PDFAnnotation) -> [MenuEntry] {
            var entries: [MenuEntry] = []
            switch mark.kind {
            case .words:
                let now = HighlightMark(mark)
                entries = HighlightMark.colors.map { remark(as: $0, icon: .swatch($0.color), now: now) }
                entries += [
                    .divider, remark(as: .underline, icon: .symbol("underline"), now: now),
                    remark(as: .strikethrough, icon: .symbol("strikethrough"), now: now), .divider,
                    .action(MarkupCopy.addNote, icon: .symbol("note.text")) { [weak self] in
                        if let page = mark.page { self?.addNote(beside: mark.bounds, on: page) }
                    }, .divider,
                ]
            case .note:
                entries = [
                    .action(MarkupCopy.openNote, icon: .symbol("note.text")) { [weak self] in self?.open(mark) },
                    .divider,
                ]
            case .textBox:
                entries = [
                    .action(MarkupCopy.editText, icon: .symbol("character.cursor.ibeam")) { [weak self] in
                        if let page = mark.page { self?.write(mark, on: page) }
                    }, .divider,
                ]
            case .drawing, .shape, .line, nil: break
            }
            return entries + [
                .action(MarkupCopy.delete, icon: .symbol("trash")) { [weak self] in self?.removeSelected() }
            ]
        }

        private func remark(as mark: HighlightMark, icon: MenuIcon, now: HighlightMark?) -> MenuEntry {
            .action(mark.title, icon: icon, isChosen: mark == now) { [weak self] in _ = self?.remarkSelected(as: mark) }
        }

        /// A note in the page's margin, level with the top of `box`.
        private func addNote(beside box: CGRect, on page: PDFPage) {
            let sheet = page.bounds(for: displayBox)
            addNote(at: CGPoint(x: sheet.maxX - MarkupMetrics.note.width, y: box.maxY), on: page)
        }
    }
#endif
