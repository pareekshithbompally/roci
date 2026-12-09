import AppKit
import MarkdownEngine
import SwiftUI

/// A Format command for notes, named and keyed as in Apple Notes, that writes the Markdown typing would (Aa and Format).
public enum MarkdownCommand: Hashable, Sendable {
    case bold, italic, strikethrough, highlight, code
    case title, heading, subheading
    case bulletedList, numberedList, checklist, quote, table
    /// Text in one of the note colours (`Palette.noteColors`), by its Markdown name.
    case color(String)

    /// The menu's groups, in order.
    public static let groups: [[MarkdownCommand]] = [
        [.bold, .italic, .strikethrough, .highlight, .code],
        [.title, .heading, .subheading],
        [.bulletedList, .numberedList, .checklist, .quote, .table],
    ]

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
        case .color(let name): Palette.noteColors.first { $0.name == name }?.title ?? name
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
        case .color: "circle.fill"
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

    /// Runs the command in the notes editor being written in, and nowhere else: the engine's toggle, or Markdown typed in.
    @MainActor public func perform() {
        guard let view = NSApp.keyWindow?.firstResponder as? NSTextView, view.isEditable,
            view.delegate is NativeTextViewCoordinator
        else { return }
        if let request = MarkdownEditorStyle.request(for: self) {
            NotificationCenter.default.post(name: request.name, object: nil, userInfo: request.userInfo)
            return
        }
        view.breakUndoCoalescing()
        switch self {
        case .checklist: toggleChecklist(in: view)
        case .table: insertTable(in: view)
        case .color(let name): color(name, in: view)
        default: break
        }
    }

    /// Each selected line becomes a task ("- [ ] "), a list item turning into one; lines already tasks lose their box.
    @MainActor private func toggleChecklist(in view: NSTextView) {
        let text = view.string as NSString
        let lines = text.lineRange(for: view.selectedRange())
        let block = text.substring(with: lines)
        let ending = block.hasSuffix("\n") ? "\n" : ""
        let rows = block.dropLast(ending.count).components(separatedBy: "\n")
        let isTask = { (row: String) in ["- [ ] ", "- [x] ", "- [X] "].contains { row.hasPrefix($0) } }
        let removing = rows.allSatisfy { isTask($0) || $0.isEmpty }
        let changed = rows.map { row -> String in
            if removing { return isTask(row) ? String(row.dropFirst(6)) : row }
            if row.isEmpty && rows.count > 1 || isTask(row) { return row }
            for marker in ["- ", "* ", "+ "] where row.hasPrefix(marker) { return "- [ ] " + row.dropFirst(2) }
            return "- [ ] " + row
        }
        let replacement = changed.joined(separator: "\n") + ending
        view.insertText(replacement, replacementRange: lines)
        view.setSelectedRange(
            NSRange(location: lines.location + (replacement as NSString).length - ending.count, length: 0))
    }

    /// A two-column table on lines of its own after the caret's line, its first header cell selected to type over.
    @MainActor private func insertTable(in view: NSTextView) {
        let text = view.string as NSString
        let end = NSMaxRange(text.lineRange(for: view.selectedRange()))
        let header = String(localized: "Column")
        let lead = end > 0 && text.character(at: end - 1) != 0x0A ? "\n\n" : "\n"
        view.insertText(
            "\(lead)| \(header) | \(header) |\n| --- | --- |\n|  |  |\n",
            replacementRange: NSRange(location: end, length: 0))
        let first = end + (lead as NSString).length + 2
        view.setSelectedRange(NSRange(location: first, length: (header as NSString).length))
    }

    /// The selection in `name`'s colour; with nothing selected, an empty span with the caret inside to type in.
    @MainActor private func color(_ name: String, in view: NSTextView) {
        let selection = view.selectedRange()
        let opening = "@color(\(name)){"
        let selected = (view.string as NSString).substring(with: selection)
        view.insertText(opening + selected + "}", replacementRange: selection)
        if selected.isEmpty {
            view.setSelectedRange(NSRange(location: selection.location + (opening as NSString).length, length: 0))
        }
    }
}
