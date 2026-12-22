import Foundation
import UI

/// Words more than one screen shows.
enum SharedCopy {
    static let today = String(localized: "Today")
    static let yesterday = String(localized: "Yesterday")
    static let ask = String(localized: "Ask")
    static func askAbout(_ subject: String) -> String { String(localized: "Ask · \(subject)") }
    static let newChat = String(localized: "New Chat")
    static let tryAgain = String(localized: "Try Again")
    static let notNow = String(localized: "Not Now")
    static let delete = String(localized: "Delete")
    static let renameEllipsis = String(localized: "Rename…")
    static let chatActions = String(localized: "Chat Actions")

    /// A source being read into the index: "Indexing", then how far once its first passages are in ("Indexing 42%").
    static func indexing(_ fraction: Double?) -> String {
        guard let fraction else { return String(localized: "Indexing") }
        return String(localized: "Indexing \(fraction.formatted(.percent.precision(.fractionLength(0))))")
    }
    static let unreadable = String(localized: "Couldn’t read")

    /// The add sheet (Knowledge's Add, a chat's attach).
    static func addTitle(_ purpose: PendingFiles.Purpose) -> String {
        switch purpose {
        case .knowledge: String(localized: "Add to Knowledge")
        case .chat: String(localized: "Attach Files")
        }
    }
    static func addAction(_ purpose: PendingFiles.Purpose) -> String {
        switch purpose {
        case .knowledge: String(localized: "Add")
        case .chat: String(localized: "Attach")
        }
    }
    static let keep = String(localized: "Keep in Knowledge")
    /// What Keep does: for files Knowledge already has (`all`, or `some` of them), that copy is used.
    static func keepFootnote(all: Bool, some: Bool) -> String {
        if all { return String(localized: "Already in Knowledge. This chat uses that copy.") }
        if some { return String(localized: "Applies to the new files; the others are already in Knowledge.") }
        return String(localized: "Off, it stays with this chat and is deleted with it.")
    }
    /// A file's line in the add sheet: its pages, and whether Knowledge already has it.
    static func fileFacts(pages: Int?, kept: Bool) -> String? {
        let facts = [pages.map(pageCount), kept ? String(localized: "Already in Knowledge") : nil].compactMap { $0 }
        return facts.isEmpty ? nil : facts.joined(separator: MenuOption.factSeparator)
    }
    static let pictures = String(localized: "Search pages as pictures")
    static let picturesFootnote = String(localized: "Also finds charts, diagrams and scans.")
    static func pageCount(_ pages: Int) -> String {
        String(AttributedString(localized: "^[\(pages) page](inflect: true)").characters)
    }
    /// Delete that asks first.
    static let deleteEllipsis = String(localized: "Delete…")
    static let openMeeting = String(localized: "Open Meeting")
}
