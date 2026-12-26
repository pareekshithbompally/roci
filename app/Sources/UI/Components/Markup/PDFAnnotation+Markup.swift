#if os(macOS)
    import PDFKit

    /// What a mark looks like and where it is: all that marking up changes, kept to undo it.
    struct MarkState: Equatable {
        var bounds: CGRect
        /// None is a clear border; PDFKit's own `color` can't say so for a mark read from a file.
        var color: NSColor?
        var fill: NSColor?
        var lineWidth: CGFloat?
        var font: NSFont?
        var fontColor: NSColor?
        var contents: String?

        init(_ mark: PDFAnnotation) {
            bounds = mark.bounds
            color = mark.value(forAnnotationKey: .color) as? NSColor
            fill = mark.interiorColor
            lineWidth = mark.border?.lineWidth
            contents = mark.contents
            guard mark.kind == .textBox else { return }
            font = mark.font
            fontColor = mark.fontColor
        }
    }

    extension PDFAnnotation {
        /// The kinds of mark Roci makes and changes; any other annotation (a link, a form's field) is the file's own.
        enum Kind {
            case words, drawing, shape, line, textBox, note
        }

        var kind: Kind? {
            switch type {
            case "Highlight", "Underline", "StrikeOut": .words
            case "Ink": .drawing
            case "Square", "Circle": .shape
            case "Line": .line
            case "FreeText": .textBox
            case "Text": .note
            default: nil
            }
        }

        var isResizable: Bool { kind == .shape || kind == .textBox }

        // MARK: Making one

        /// A mark on words, one box to a line of them, in the page's points.
        static func marking(_ lines: [CGRect], as mark: HighlightMark) -> PDFAnnotation? {
            guard let first = lines.first else { return nil }
            let bounds = lines.reduce(first) { $0.union($1) }
            let annotation = PDFAnnotation(bounds: bounds, forType: mark.subtype, withProperties: nil)
            annotation.quadrilateralPoints = lines.flatMap { line in
                let line = line.offsetBy(dx: -bounds.minX, dy: -bounds.minY)
                return [
                    CGPoint(x: line.minX, y: line.maxY), CGPoint(x: line.maxX, y: line.maxY),
                    CGPoint(x: line.minX, y: line.minY), CGPoint(x: line.maxX, y: line.minY),
                ].map { NSValue(point: $0) }
            }
            annotation.color = mark.color
            return annotation
        }

        static func drawing(_ points: [CGPoint], look: MarkupLook) -> PDFAnnotation? {
            guard points.count > 1 else { return nil }
            let bounds = CGRect(spanning: points).insetBy(dx: -CGFloat(look.lineWidth), dy: -CGFloat(look.lineWidth))
            let annotation = PDFAnnotation(bounds: bounds, forType: .ink, withProperties: nil)
            annotation.add(NSBezierPath(cgPath: .through(points.map { $0.from(bounds.origin) })))
            annotation.color = look.ink
            annotation.border = .solid(look.lineWidth)
            return annotation
        }

        static func shape(_ shape: MarkupShape, from start: CGPoint, to end: CGPoint, look: MarkupLook)
            -> PDFAnnotation?
        {
            let span = CGRect(spanning: [start, end])
            guard max(span.width, span.height) >= MarkupMetrics.smallest else { return nil }
            let annotation: PDFAnnotation
            switch shape {
            case .rectangle, .oval:
                annotation = PDFAnnotation(
                    bounds: span, forType: shape == .oval ? .circle : .square, withProperties: nil)
                annotation.color = look.border?.color ?? .clear
                annotation.interiorColor = look.fill?.color
            case .line, .arrow:
                let room = -CGFloat(look.lineWidth) * MarkupMetrics.arrowRoom
                let bounds = span.insetBy(dx: room, dy: room)
                annotation = PDFAnnotation(bounds: bounds, forType: .line, withProperties: nil)
                annotation.startPoint = start.from(bounds.origin)
                annotation.endPoint = end.from(bounds.origin)
                annotation.endLineStyle = shape == .arrow ? .openArrow : .none
                annotation.color = look.ink
            }
            annotation.border = .solid(look.lineWidth)
            return annotation
        }

        /// An empty text box whose first line starts at `point`.
        static func textBox(at point: CGPoint, look: MarkupLook) -> PDFAnnotation {
            let font = NSFont.systemFont(ofSize: CGFloat(look.textSize))
            let height = font.boundingRectForFont.height + MarkupMetrics.textInset * 2
            let annotation = PDFAnnotation(
                bounds: CGRect(x: point.x, y: point.y - height / 2, width: MarkupMetrics.textBoxWidth, height: height),
                forType: .freeText, withProperties: nil)
            annotation.font = font
            annotation.fontColor = look.ink
            annotation.color = look.fill?.color ?? .clear
            annotation.border = .solid(0)
            return annotation
        }

        static func note(at point: CGPoint) -> PDFAnnotation {
            let size = MarkupMetrics.note
            let annotation = PDFAnnotation(
                bounds: CGRect(
                    x: point.x - size.width / 2, y: point.y - size.height / 2, width: size.width, height: size.height),
                forType: .text, withProperties: nil)
            annotation.color = HighlightMark.yellow.color
            return annotation
        }

        // MARK: Changing one

        func show(_ state: MarkState) {
            bounds = state.bounds
            color = state.color ?? .clear
            interiorColor = state.fill
            if let lineWidth = state.lineWidth { border = .solid(lineWidth) }
            contents = state.contents
            guard kind == .textBox else { return }
            font = state.font
            fontColor = state.fontColor
        }

        /// The parts of `look` this kind of mark has.
        func wear(_ look: MarkupLook) {
            switch kind {
            case .drawing, .line:
                color = look.ink
                border = .solid(look.lineWidth)
            case .shape:
                color = look.border?.color ?? .clear
                interiorColor = look.fill?.color
                border = .solid(look.lineWidth)
            case .textBox:
                fontColor = look.ink
                color = look.fill?.color ?? .clear
                font = font?.withSize(CGFloat(look.textSize))
                fitWords()
            case .words, .note, nil: break
            }
        }

        /// A text box as tall as its words, its top where it was.
        func fitWords() {
            guard let font else { return }
            let room = CGSize(
                width: bounds.width - MarkupMetrics.textInset * 2, height: .greatestFiniteMagnitude)
            // An empty last line has a height of its own once something stands on it.
            let words = NSAttributedString(string: (contents ?? "") + " ", attributes: [.font: font])
            let height = words.boundingRect(with: room, options: [.usesLineFragmentOrigin, .usesFontLeading]).height
            let fitted = (height + MarkupMetrics.textInset * 2).rounded(.up)
            bounds = CGRect(x: bounds.minX, y: bounds.maxY - fitted, width: bounds.width, height: fitted)
        }

        /// The boxes a mark on words covers, one to a line, in the page's points.
        var markedLines: [CGRect] {
            let corners = (quadrilateralPoints ?? []).map { $0.pointValue.to(bounds.origin) }
            guard corners.count >= 4 else { return [bounds] }
            return stride(from: 0, to: corners.count - 3, by: 4).map { CGRect(spanning: Array(corners[$0..<$0 + 4])) }
        }

        // MARK: Finding one

        /// Whether a click at `point` on the page is on the mark: on its line where it is only a line, else anywhere in it.
        func isHit(at point: CGPoint) -> Bool {
            let local = point.from(bounds.origin)
            let box = CGRect(origin: .zero, size: bounds.size)
            switch kind {
            case .words: return markedLines.contains { $0.contains(point) }
            case .textBox, .note: return bounds.contains(point)
            case .drawing: return (paths ?? []).contains { isNear(local, $0.cgPath) }
            case .line: return isNear(local, .through([startPoint, endPoint]))
            case .shape:
                let outline =
                    type == "Circle" ? CGPath(ellipseIn: box, transform: nil) : CGPath(rect: box, transform: nil)
                return interiorColor == nil ? isNear(local, outline) : outline.contains(local)
            case nil: return false
            }
        }

        private func isNear(_ point: CGPoint, _ line: CGPath) -> Bool {
            let width = max(border?.lineWidth ?? 1, MarkupMetrics.reach)
            return line.copy(strokingWithWidth: width, lineCap: .round, lineJoin: .round, miterLimit: 1).contains(point)
        }
    }

    extension HighlightMark {
        var subtype: PDFAnnotationSubtype {
            switch self {
            case .underline: .underline
            case .strikethrough: .strikeOut
            case .yellow, .green, .blue, .pink, .purple: .highlight
            }
        }

        /// The mark a file's own words carry, when it is one of ours.
        init?(_ annotation: PDFAnnotation) {
            switch annotation.type {
            case "Underline": self = .underline
            case "StrikeOut": self = .strikethrough
            case "Highlight":
                let color = (annotation.value(forAnnotationKey: .color) as? NSColor)?.usingColorSpace(.sRGB)
                guard let color, let mark = Self.colors.first(where: { $0.color.isSame(as: color) }) else { return nil }
                self = mark
            default: return nil
            }
        }
    }

    extension NSColor {
        private var colorRounding: CGFloat { 0.02 }

        /// Whether both are the same colour as a file keeps it, which rounds.
        fileprivate func isSame(as other: NSColor) -> Bool {
            guard let mine = usingColorSpace(.sRGB) else { return false }
            let gaps = [
                mine.redComponent - other.redComponent, mine.greenComponent - other.greenComponent,
                mine.blueComponent - other.blueComponent,
            ]
            return gaps.allSatisfy { abs($0) < colorRounding }
        }
    }

    extension PDFBorder {
        static func solid(_ width: Int) -> PDFBorder { solid(CGFloat(width)) }

        static func solid(_ width: CGFloat) -> PDFBorder {
            let border = PDFBorder()
            border.lineWidth = width
            return border
        }
    }

    extension CGPoint {
        /// This point measured from `origin`, and back.
        fileprivate func from(_ origin: CGPoint) -> CGPoint { CGPoint(x: x - origin.x, y: y - origin.y) }
        fileprivate func to(_ origin: CGPoint) -> CGPoint { CGPoint(x: x + origin.x, y: y + origin.y) }
    }

    extension CGRect {
        /// The smallest box holding `points`.
        init(spanning points: [CGPoint]) {
            let xs = points.map(\.x)
            let ys = points.map(\.y)
            let origin = CGPoint(x: xs.min() ?? .zero, y: ys.min() ?? .zero)
            self.init(
                x: origin.x, y: origin.y, width: (xs.max() ?? .zero) - origin.x, height: (ys.max() ?? .zero) - origin.y)
        }
    }

    extension CGPath {
        static func through(_ points: [CGPoint]) -> CGPath {
            let path = CGMutablePath()
            path.addLines(between: points)
            return path
        }
    }
#endif
