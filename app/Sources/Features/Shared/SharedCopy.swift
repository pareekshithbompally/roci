import Foundation

/// Words more than one screen shows.
enum SharedCopy {
    static let today = String(localized: "Today")
    static let yesterday = String(localized: "Yesterday")
    static let newChat = String(localized: "New Chat")
    static let tryAgain = String(localized: "Try Again")
    static let delete = String(localized: "Delete")
    static let renameEllipsis = String(localized: "Rename…")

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
    static let keepFootnote = String(localized: "Off, it stays with this chat and is deleted with it.")
    static let pictures = String(localized: "Search pages as pictures")
    static let picturesFootnote = String(localized: "Also finds charts, diagrams and scans.")
    static func pageCount(_ pages: Int) -> String {
        String(AttributedString(localized: "^[\(pages) page](inflect: true)").characters)
    }
    /// Delete that asks first.
    static let deleteEllipsis = String(localized: "Delete…")
}
