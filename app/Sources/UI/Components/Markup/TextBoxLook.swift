#if os(macOS)
    import PDFKit

    /// A text box's font, colour and border as its file has them: PDFKit writes them but doesn't read them back, so a change
    /// would otherwise turn the words black and small, in a black frame.
    struct TextBoxLook {
        let font: NSFont
        let color: NSColor
        private var hasBorder = true

        /// Gives a text box read from a file its own font before its first change; one already told its font keeps it.
        static func restore(_ box: PDFAnnotation) {
            guard box.kind == .textBox, box.value(forAnnotationKey: .defaultAppearance) == nil,
                let look = TextBoxLook(of: box)
            else { return }
            box.font = look.font
            box.fontColor = look.color
            if !look.hasBorder { box.border = .solid(0) }
        }

        private init?(of box: PDFAnnotation) {
            guard let page = box.page?.pageRef?.dictionary, let entry = Self.entry(for: box.bounds, in: page),
                let written = Self.appearance(of: entry)
            else { return nil }
            self.init(written)
            hasBorder = ["BS", "Border"].contains { Self.has($0, in: entry) }
        }

        /// The PDF's own words for it: "/Helvetica 14 Tf 1 0 0 rg".
        init?(_ appearance: String) {
            let words = appearance.split(whereSeparator: \.isWhitespace).map(String.init)
            guard let at = words.firstIndex(of: "Tf"), at >= 2, let size = Double(words[at - 1]), size > 0 else {
                return nil
            }
            let name = words[at - 2].trimmingCharacters(in: ["/"])
            font = NSFont(name: name, size: size) ?? .systemFont(ofSize: size)
            color = Self.color(in: words) ?? .black
        }

        private static func color(in words: [String]) -> NSColor? {
            for (mark, count) in [("rg", 3), ("g", 1)] {
                guard let at = words.firstIndex(of: mark), at >= count else { continue }
                let parts = words[(at - count)..<at].compactMap(Double.init).map { CGFloat($0) }
                guard parts.count == count, let first = parts.first, let last = parts.last else { continue }
                return Palette.written(red: first, green: parts[count / 2], blue: last)
            }
            return nil
        }

        /// The text box at `bounds` in the page's own list of annotations.
        private static func entry(for bounds: CGRect, in page: CGPDFDictionaryRef) -> CGPDFDictionaryRef? {
            var list: CGPDFArrayRef?
            guard CGPDFDictionaryGetArray(page, "Annots", &list), let list else { return nil }
            return (0..<CGPDFArrayGetCount(list)).lazy.compactMap { index -> CGPDFDictionaryRef? in
                var entry: CGPDFDictionaryRef?
                return CGPDFArrayGetDictionary(list, index, &entry) ? entry : nil
            }.first { isTextBox($0) && rect(of: $0)?.isNear(bounds) == true }
        }

        private static func isTextBox(_ entry: CGPDFDictionaryRef) -> Bool {
            var name: UnsafePointer<CChar>?
            guard CGPDFDictionaryGetName(entry, "Subtype", &name), let name else { return false }
            return String(cString: name) == "FreeText"
        }

        private static func has(_ key: String, in entry: CGPDFDictionaryRef) -> Bool {
            var value: CGPDFObjectRef?
            return CGPDFDictionaryGetObject(entry, key, &value)
        }

        private static func rect(of entry: CGPDFDictionaryRef) -> CGRect? {
            var list: CGPDFArrayRef?
            guard CGPDFDictionaryGetArray(entry, "Rect", &list), let list else { return nil }
            let sides = (0..<4).compactMap { index -> CGFloat? in
                var number: CGPDFReal = 0
                return CGPDFArrayGetNumber(list, index, &number) ? number : nil
            }
            guard sides.count == 4 else { return nil }
            return CGRect(spanning: [CGPoint(x: sides[0], y: sides[1]), CGPoint(x: sides[2], y: sides[3])])
        }

        /// Text in other apps' files; PDFKit itself writes it as a name, its spaces escaped twice.
        private static func appearance(of entry: CGPDFDictionaryRef) -> String? {
            var text: CGPDFStringRef?
            if CGPDFDictionaryGetString(entry, "DA", &text), let text {
                return CGPDFStringCopyTextString(text) as String?
            }
            var name: UnsafePointer<CChar>?
            guard CGPDFDictionaryGetName(entry, "DA", &name), let name else { return nil }
            return String(cString: name).replacing("#20", with: " ")
        }
    }

    extension CGRect {
        /// The same box as a file keeps it, which rounds.
        fileprivate func isNear(_ other: CGRect) -> Bool {
            [minX - other.minX, minY - other.minY, maxX - other.maxX, maxY - other.maxY].allSatisfy { abs($0) < 0.5 }
        }
    }
#endif
