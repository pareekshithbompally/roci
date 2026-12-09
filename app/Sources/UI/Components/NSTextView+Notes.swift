import AppKit

/// Notes formatting on the system text view: the Aa menu's edits, and Markdown-style line starts ("- ", "1. ", "# ").
extension NSTextView {
    /// A list's marker before its text: a bullet, or a number.
    private enum ListMarker {
        case bullet
        case number(Int)

        var text: String {
            switch self {
            case .bullet: "•\t"
            case .number(let n): "\(n).\t"
            }
        }

        var next: ListMarker {
            switch self {
            case .bullet: .bullet
            case .number(let n): .number(n + 1)
            }
        }

        /// The marker a paragraph starts with, if any.
        init?(starting line: String) {
            if line.hasPrefix(ListMarker.bullet.text) {
                self = .bullet
            } else if let dot = line.firstIndex(of: "."), let n = Int(line[..<dot]),
                line[line.index(after: dot)...].hasPrefix("\t")
            {
                self = .number(n)
            } else {
                return nil
            }
        }
    }

    /// The notes' plain look: the chat's prose type and line spacing, the primary text colour.
    static var noteAttributes: [NSAttributedString.Key: Any] {
        [
            .font: Typography.appKitProse,
            .foregroundColor: Palette.appKitText,
            .paragraphStyle: paragraphStyle(indented: false),
        ]
    }

    private static func paragraphStyle(indented: Bool) -> NSParagraphStyle {
        let style = NSMutableParagraphStyle()
        style.lineSpacing = Typography.proseLineSpacing
        if indented {
            style.tabStops = [NSTextTab(textAlignment: .left, location: Layout.noteListIndent)]
            style.headIndent = Layout.noteListIndent
        }
        return style
    }

    // MARK: The Aa menu

    /// Bold or italic on the selection: off when its start has it, on otherwise.
    public func toggleNoteTrait(_ trait: NSFontTraitMask) {
        let manager = NSFontManager.shared
        let has = currentFont.map { manager.traits(of: $0).contains(trait) } ?? false
        editSelection(.font) { value in
            guard let font = value as? NSFont else { return value }
            return has ? manager.convert(font, toNotHaveTrait: trait) : manager.convert(font, toHaveTrait: trait)
        }
    }

    /// Underline or strikethrough on the selection: off when its start has it, on otherwise.
    public func toggleNoteLine(_ key: NSAttributedString.Key) {
        let has = (currentAttribute(key) as? Int).map { $0 != 0 } ?? false
        editSelection(key) { _ in has ? nil : NSUnderlineStyle.single.rawValue }
    }

    /// The selection's text colour (nil: the notes' own, which follows the appearance).
    public func setNoteTextColor(_ color: NSColor?) {
        editSelection(.foregroundColor) { _ in color ?? Palette.appKitText }
    }

    /// The selection's highlight (nil: none).
    public func setNoteHighlight(_ color: NSColor?) {
        editSelection(.backgroundColor) { _ in color }
    }

    /// Starts a bullet or numbered list at the insertion point's paragraph, or ends the one it is in.
    public func toggleNoteList(numbered: Bool) {
        let paragraph = currentParagraph
        if let marker = ListMarker(starting: paragraph.text) {
            replace(
                NSRange(location: paragraph.range.location, length: marker.text.utf16.count), with: "", indented: false)
        } else {
            replace(
                NSRange(location: paragraph.range.location, length: 0),
                with: (numbered ? ListMarker.number(1) : .bullet).text, indented: true)
        }
    }

    // MARK: Typing

    /// Applies a Markdown-style line start or a list's Return for `typed` at `range`; true when it did the change itself.
    func applyNoteTyping(_ typed: String?, at range: NSRange) -> Bool {
        guard range.length == 0, let typed else { return false }
        let paragraph = currentParagraph
        let before = String(paragraph.text.prefix(range.location - paragraph.range.location))
        switch typed {
        case " " where before == "-" || before == "*":
            replace(
                NSRange(location: paragraph.range.location, length: 1), with: ListMarker.bullet.text, indented: true)
        case " " where before.hasSuffix(".") && Int(before.dropLast()) != nil:
            let number = Int(before.dropLast()) ?? 1
            let length = before.utf16.count
            replace(
                NSRange(location: paragraph.range.location, length: length), with: ListMarker.number(number).text,
                indented: true)
        case " " where before == "#":
            replace(NSRange(location: paragraph.range.location, length: 1), with: "", indented: false)
            editParagraph(paragraph.range.location) { $0.addAttribute(.font, value: Self.headingFont, range: $1) }
            typingAttributes[.font] = Self.headingFont
        case "\n":
            if let marker = ListMarker(starting: paragraph.text) {
                // An empty item ends the list; any other goes on with the next marker.
                if paragraph.text.trimmingCharacters(in: .newlines) == marker.text {
                    replace(
                        NSRange(location: paragraph.range.location, length: marker.text.utf16.count), with: "",
                        indented: false)
                } else {
                    insertText("\n" + marker.next.text, replacementRange: range)
                }
            } else if (currentAttribute(.font) as? NSFont) == Self.headingFont {
                // A heading is one line: the next one is the notes' plain text again.
                insertText("\n", replacementRange: range)
                typingAttributes = Self.noteAttributes
            } else {
                return false
            }
        default:
            return false
        }
        return true
    }

    private static var headingFont: NSFont { Typography.appKitHeading }

    // MARK: Editing, undoable

    /// The insertion point's paragraph: its range and text.
    private var currentParagraph: (range: NSRange, text: String) {
        let string = self.string as NSString
        let range = string.paragraphRange(for: NSRange(location: selectedRange().location, length: 0))
        return (range, string.substring(with: range))
    }

    private var currentFont: NSFont? { currentAttribute(.font) as? NSFont }

    /// An attribute where the selection starts, or where typing goes on.
    private func currentAttribute(_ key: NSAttributedString.Key) -> Any? {
        let location = selectedRange().location
        guard selectedRange().length > 0, let storage = textStorage, location < storage.length else {
            return typingAttributes[key]
        }
        return storage.attribute(key, at: location, effectiveRange: nil)
    }

    /// Changes `key` over the selection (each run through `change`), or for typing when nothing is selected; undoable.
    private func editSelection(_ key: NSAttributedString.Key, change: (Any?) -> Any?) {
        let ranges = selectedRanges.map(\.rangeValue).filter { $0.length > 0 }
        guard let storage = textStorage, !ranges.isEmpty else {
            typingAttributes[key] = change(typingAttributes[key])
            return
        }
        guard shouldChangeText(inRanges: ranges.map(NSValue.init(range:)), replacementStrings: nil) else { return }
        storage.beginEditing()
        for range in ranges {
            storage.enumerateAttribute(key, in: range) { value, run, _ in
                if let new = change(value) {
                    storage.addAttribute(key, value: new, range: run)
                } else {
                    storage.removeAttribute(key, range: run)
                }
            }
        }
        storage.endEditing()
        didChangeText()
    }

    /// Replaces `range` with `text` and sets its paragraph's indent (a list item's, or none); undoable.
    private func replace(_ range: NSRange, with text: String, indented: Bool) {
        insertText(text, replacementRange: range)
        editParagraph(range.location) {
            $0.addAttribute(.paragraphStyle, value: Self.paragraphStyle(indented: indented), range: $1)
        }
        typingAttributes[.paragraphStyle] = Self.paragraphStyle(indented: indented)
    }

    /// Changes the paragraph at `location` in place; undoable.
    private func editParagraph(_ location: Int, change: (NSTextStorage, NSRange) -> Void) {
        guard let storage = textStorage else { return }
        let range = (string as NSString).paragraphRange(
            for: NSRange(location: min(location, storage.length), length: 0))
        guard shouldChangeText(in: range, replacementString: nil) else { return }
        storage.beginEditing()
        change(storage, range)
        storage.endEditing()
        didChangeText()
    }
}
