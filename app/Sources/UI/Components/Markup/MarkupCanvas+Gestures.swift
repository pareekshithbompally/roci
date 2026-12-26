#if os(macOS)
    import PDFKit

    extension MarkupCanvas {
        override func mouseDown(with event: NSEvent) {
            window?.makeFirstResponder(self)
            finishEditing()
            let point = convert(event.locationInWindow, from: nil)
            guard markup.canMarkUp, let page = page(for: point, nearest: true) else { return readDown(event) }
            let spot = convert(point, to: page)
            switch markup.tool {
            case .text, .select: pressMark(at: point, spot: spot, on: page, event)
            case .draw: gesture = .draw([spot], page)
            case .shape(let shape): gesture = .shape(shape, from: spot, to: spot, page)
            case .textBox: write(.textBox(at: spot, look: markup.look), on: page)
            case .note: addNote(at: spot, on: page)
            }
        }

        override func mouseDragged(with event: NSEvent) {
            guard let gesture else { return super.mouseDragged(with: event) }
            let point = convert(event.locationInWindow, from: nil)
            switch gesture {
            case .move(let mark, let start, let before): move(mark, from: start, before, to: point)
            case .resize(let mark, let before): resize(mark, before, to: point)
            case .draw(let points, let page): self.gesture = .draw(sketch(points, to: point, on: page), page)
            case .shape(let shape, let start, _, let page):
                let end = convert(point, to: page)
                self.gesture = .shape(shape, from: start, to: end, page)
                sketch(.shape(shape, from: start, to: end, look: markup.look), on: page)
            }
            autoscroll(with: event)
        }

        override func mouseUp(with event: NSEvent) {
            guard let gesture else {
                super.mouseUp(with: event)
                return readUp(event)
            }
            self.gesture = nil
            overlay.sketch(nil)
            switch gesture {
            case .move(let mark, _, let before): drop(mark, before, clicks: event.clickCount)
            case .resize(let mark, let before): markup.changed(mark, from: before)
            case .draw(let points, let page):
                PDFAnnotation.drawing(points, look: markup.look).map { markup.add($0, to: page) }
            case .shape(let shape, let start, let end, let page):
                guard let mark = PDFAnnotation.shape(shape, from: start, to: end, look: markup.look) else { break }
                markup.add(mark, to: page)
                markup.pick(.select)
                select(mark)
            }
            markup.cameToRest()
        }

        // MARK: Reading

        /// The system's own click: selecting words, following a link.
        private func readDown(_ event: NSEvent) {
            select(nil)
            super.mouseDown(with: event)
            // PDFKit may follow the drag itself, and then no mouse up comes here.
            if NSEvent.pressedMouseButtons & 1 == 0 { readUp(event) }
        }

        /// Words just selected are marked while Highlight is on; a click on marked words selects their mark.
        private func readUp(_ event: NSEvent) {
            guard markup.canMarkUp else { return }
            if currentSelection?.string?.isEmpty == false {
                if markup.isHighlighting { _ = markSelection(as: markup.look.highlight) }
            } else {
                select(mark(at: convert(event.locationInWindow, from: nil)))
            }
        }

        // MARK: A mark

        private func pressMark(at point: CGPoint, spot: CGPoint, on page: PDFPage, _ event: NSEvent) {
            if let selected, selected.isResizable, selected.page === page,
                corner(of: selected, on: page).contains(point)
            {
                TextBoxLook.restore(selected)
                gesture = .resize(selected, before: MarkState(selected))
                return
            }
            let pressed = mark(at: point)
            // Words under a mark can still be selected, so the page takes the click first.
            guard let pressed, pressed.kind != .words else {
                return markup.tool == .text ? readDown(event) : select(pressed)
            }
            select(pressed)
            TextBoxLook.restore(pressed)
            gesture = .move(pressed, from: spot, before: MarkState(pressed))
        }

        private func move(_ mark: PDFAnnotation, from start: CGPoint, _ before: MarkState, to point: CGPoint) {
            guard let page = mark.page else { return }
            let spot = convert(point, to: page)
            let moved = before.bounds.offsetBy(dx: spot.x - start.x, dy: spot.y - start.y)
            mark.bounds = moved.kept(in: page.bounds(for: displayBox))
            pageChanged(page)
        }

        private func resize(_ mark: PDFAnnotation, _ before: MarkState, to point: CGPoint) {
            guard let page = mark.page else { return }
            let spot = convert(point, to: page)
            let least = MarkupMetrics.note
            let width = max(spot.x - before.bounds.minX, least.width)
            let height = max(before.bounds.maxY - spot.y, least.height)
            mark.bounds = CGRect(x: before.bounds.minX, y: before.bounds.maxY - height, width: width, height: height)
            if mark.kind == .textBox { mark.fitWords() }
            pageChanged(page)
        }

        /// A drag's end, or a click: a note opens, and a second click on a text box writes in it.
        private func drop(_ mark: PDFAnnotation, _ before: MarkState, clicks: Int) {
            guard mark.bounds == before.bounds else { return markup.changed(mark, from: before) }
            if mark.kind == .note { return open(mark) }
            if mark.kind == .textBox, clicks > 1, let page = mark.page { write(mark, on: page) }
        }

        // MARK: Drawing

        private func sketch(_ points: [CGPoint], to point: CGPoint, on page: PDFPage) -> [CGPoint] {
            let spot = convert(point, to: page)
            guard let last = points.last, hypot(spot.x - last.x, spot.y - last.y) >= MarkupMetrics.inkStep else {
                return points
            }
            let points = points + [spot]
            let shown = points.map { overlaid(CGRect(origin: $0, size: .zero), on: page).origin }
            overlay.sketch(
                .through(shown), stroke: markup.look.ink, width: CGFloat(markup.look.lineWidth) * scaleFactor)
            return points
        }

        /// A shape as it is dragged out: its box or line, an arrow's head drawn once it is let go.
        private func sketch(_ shape: PDFAnnotation?, on page: PDFPage) {
            guard let shape else { return overlay.sketch(nil) }
            let box = overlaid(shape.bounds, on: page)
            let path: CGPath
            switch shape.type {
            case "Circle": path = CGPath(ellipseIn: box, transform: nil)
            case "Square": path = CGPath(rect: box, transform: nil)
            default:
                let ends = [shape.startPoint, shape.endPoint].map { end in
                    CGRect(x: shape.bounds.minX + end.x, y: shape.bounds.minY + end.y, width: .zero, height: .zero)
                }
                path = .through(ends.map { overlaid($0, on: page).origin })
            }
            let isLine = shape.kind == .line
            overlay.sketch(
                path, stroke: isLine ? markup.look.ink : markup.look.border?.color,
                fill: isLine ? nil : markup.look.fill?.color, width: CGFloat(markup.look.lineWidth) * scaleFactor)
        }
    }

    extension CGRect {
        /// This box moved the least that puts it inside `page`.
        fileprivate func kept(in page: CGRect) -> CGRect {
            guard width <= page.width, height <= page.height else { return self }
            return CGRect(
                x: min(max(minX, page.minX), page.maxX - width), y: min(max(minY, page.minY), page.maxY - height),
                width: width, height: height)
        }
    }
#endif
