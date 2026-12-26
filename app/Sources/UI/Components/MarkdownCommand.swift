#if os(macOS)
    import AppKit
    import MarkdownEngine
    import SwiftUI

    /// A Format command for notes, named and keyed as in Apple Notes, that writes the Markdown typing would (Aa and Format).
    public enum MarkdownCommand: Hashable, Sendable {
        case bold, italic, strikethrough, highlight, code
        case title, heading, subheading
        case bulletedList, numberedList, checklist, quote, table
        /// The selection in a note colour (`@color(red){…}`); `nil` takes the colour off.
        case color(NoteColor?)

        /// The inline styles, the headings and the blocks, as the dock's menus hold them (`FormatTools`).
        public static let inline: [MarkdownCommand] = [.bold, .italic, .strikethrough, .highlight, .code]
        public static let headings: [MarkdownCommand] = [.title, .heading, .subheading]
        public static let blocks: [MarkdownCommand] = [.bulletedList, .numberedList, .checklist, .quote]
        /// Default, then every note colour.
        public static let colors: [MarkdownCommand] = [.color(nil)] + NoteColor.allCases.map { .color($0) }

        /// The Format menu's groups, in order.
        public static let groups: [[MarkdownCommand]] = [inline, headings, blocks + [.table]]

        public var title: String {
            switch self {
            case .bold: String(localized: "Bold")
            case .italic: String(localized: "Italic")
            case .strikethrough: String(localized: "Strikethrough")
            case .highlight: String(localized: "Highlight")
            case .code: String(localized: "Code")
            case .title: String(localized: "Title")
            case .heading: String(localized: "Heading")
            case .subheading: String(localized: "Subheading")
            case .bulletedList: String(localized: "Bulleted List")
            case .numberedList: String(localized: "Numbered List")
            case .checklist: String(localized: "Checklist")
            case .quote: String(localized: "Block Quote")
            case .table: String(localized: "Table")
            case .color(let color): color?.title ?? String(localized: "Default")
            }
        }

        public var systemImage: String {
            switch self {
            case .bold: "bold"
            case .italic: "italic"
            case .strikethrough: "strikethrough"
            case .highlight: "highlighter"
            case .code: "chevron.left.forwardslash.chevron.right"
            case .title: "textformat.size.larger"
            case .heading: "textformat.size"
            case .subheading: "textformat.size.smaller"
            case .bulletedList: "list.bullet"
            case .numberedList: "list.number"
            case .checklist: "checklist"
            case .quote: "text.quote"
            case .table: "tablecells"
            case .color(let color): color == nil ? "circle.slash" : "circle.fill"
            }
        }

        /// Apple Notes' keys for the same commands.
        public var shortcut: KeyboardShortcut? {
            switch self {
            case .bold: KeyboardShortcut("b")
            case .italic: KeyboardShortcut("i")
            case .strikethrough: KeyboardShortcut("x", modifiers: [.command, .shift])
            case .title: KeyboardShortcut("t", modifiers: [.command, .shift])
            case .heading: KeyboardShortcut("h", modifiers: [.command, .shift])
            case .subheading: KeyboardShortcut("j", modifiers: [.command, .shift])
            case .bulletedList: KeyboardShortcut("7", modifiers: [.command, .shift])
            case .numberedList: KeyboardShortcut("9", modifiers: [.command, .shift])
            case .checklist: KeyboardShortcut("l", modifiers: [.command, .shift])
            case .quote: KeyboardShortcut("'")
            case .highlight, .code, .table, .color: nil
            }
        }

        /// Runs the command in notes `document`, the one being written in: the engine's own toggle, or Markdown typed in.
        @MainActor public func perform(in document: String) {
            guard let view = NSApp.keyWindow?.firstResponder as? NSTextView, view.isEditable,
                view.delegate is NativeTextViewCoordinator
            else { return }
            if let request = MarkdownEditorStyle.request(for: self, in: document) {
                NotificationCenter.default.post(name: request.name, object: nil, userInfo: request.userInfo)
                return
            }
            view.breakUndoCoalescing()
            switch self {
            case .checklist: toggleChecklist(in: view)
            case .table: insertTable(in: view)
            case .color(let color): recolor(color, in: view)
            default: break
            }
            view.undoManager?.setActionName(title)
            view.breakUndoCoalescing()
        }

        /// Each selected line becomes a task ("- [ ] "), a list item turning into one; when every line is a task, the boxes go.
        @MainActor private func toggleChecklist(in view: NSTextView) {
            rewriteLines(in: view) { rows in
                let isTask = { (row: String) in ["- [ ] ", "- [x] ", "- [X] "].contains { row.hasPrefix($0) } }
                let written = rows.filter { !$0.isEmpty }
                if !written.isEmpty && written.allSatisfy(isTask) {
                    return rows.map { isTask($0) ? String($0.dropFirst(6)) : $0 }
                }
                return rows.map { row in
                    if isTask(row) || (row.isEmpty && rows.count > 1) { return row }
                    for marker in ["- ", "* ", "+ "] where row.hasPrefix(marker) { return "- [ ] " + row.dropFirst(2) }
                    return "- [ ] " + row
                }
            }
        }

        /// A two-column table after the caret's line, the caret below it so the engine shows it as its grid at once.
        @MainActor private func insertTable(in view: NSTextView) {
            let text = view.string as NSString
            let end = NSMaxRange(text.lineRange(for: view.selectedRange()))
            let header = String(localized: "Column")
            let lead = end == 0 ? "" : text.character(at: end - 1) == 0x0A ? "\n" : "\n\n"
            let table = "| \(header) | \(header) |\n| --- | --- |\n|  |  |\n"
            view.insertText(lead + table + "\n", replacementRange: NSRange(location: end, length: 0))
            view.setSelectedRange(NSRange(location: end + (lead + table as NSString).length, length: 0))
        }

        /// Each selected line's words in `color`, or out of any colour (`nil`); nothing selected, an empty span to type in.
        @MainActor private func recolor(_ color: NoteColor?, in view: NSTextView) {
            guard let color else {
                rewriteLines(in: view) { rows in rows.map(Self.uncolored) }
                return
            }
            let selection = view.selectedRange()
            let opening = "@color(\(color.rawValue)){"
            let selected = (view.string as NSString).substring(with: selection)
            let wrapped = selected.components(separatedBy: "\n").map { $0.isEmpty ? $0 : opening + $0 + "}" }
            view.insertText(
                selected.isEmpty ? opening + "}" : wrapped.joined(separator: "\n"), replacementRange: selection)
            if selected.isEmpty {
                view.setSelectedRange(NSRange(location: selection.location + (opening as NSString).length, length: 0))
            }
        }

        /// A line with every `@color(name){…}` span as its words.
        private static func uncolored(_ row: String) -> String {
            var row = row
            while let open = row.range(of: #"@color\([A-Za-z]+\)\{"#, options: .regularExpression),
                let close = row[open.upperBound...].firstIndex(of: "}")
            {
                row = String(row[..<open.lowerBound] + row[open.upperBound..<close] + row[row.index(after: close)...])
            }
            return row
        }

        /// Replaces the selection's whole lines with `change` of them, the caret after the last.
        @MainActor private func rewriteLines(in view: NSTextView, _ change: ([String]) -> [String]) {
            let text = view.string as NSString
            let lines = text.lineRange(for: view.selectedRange())
            let block = text.substring(with: lines)
            let ending = block.hasSuffix("\n") ? "\n" : ""
            let replacement = change(block.dropLast(ending.count).components(separatedBy: "\n")).joined(separator: "\n")
            view.insertText(replacement + ending, replacementRange: lines)
            view.setSelectedRange(NSRange(location: lines.location + (replacement as NSString).length, length: 0))
        }
    }
#endif
