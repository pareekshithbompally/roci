import Client
import Foundation
import UI
import UniformTypeIdentifiers

/// What Knowledge says.
enum KnowledgeCopy {
    static let title = String(localized: "Knowledge")
    static let empty = String(localized: "Add files with +, or drop them here, and every chat can use them.")
    static let noMatch = String(localized: "Nothing matches.")
    static let search = String(localized: "Search Knowledge")
    static let add = String(localized: "Add files")
    static let addFailed = String(localized: "Couldn’t add that file.")
    static let open = String(localized: "Open")
    static let ask = String(localized: "Ask about this file")
    static let openWithApp = String(localized: "Open with its app")
    static let showInFinder = String(localized: "Show in Finder")
    static let back = String(localized: "Back")
    static let delete = String(localized: "Delete")
    static let deleteQuestion = String(localized: "Delete this file?")
    static let deleteMessage = String(localized: "Chats that used it keep their answers; it won’t be searched again.")
    static let deleteFailed = String(localized: "Couldn’t delete it. Nothing was removed.")
    static let missing = String(localized: "This file isn’t in Knowledge any more.")
    static let indexing = String(localized: "Indexing")
    static let unreadable = String(localized: "Couldn’t read")

    static let scopeLabel = String(localized: "Show")
    static let loadFailed = String(localized: "Couldn’t load Knowledge.")

    /// Type · pages · added, under a file's name ("PDF document · 12 pages · added 3 Dec").
    static func facts(_ file: KnowledgeFile) -> String {
        var parts = [file.isNote ? String(localized: "Note") : kind(of: file.mediaType)]
        if let pages = file.pages { parts.append(String(localized: "\(pages) pages")) }
        parts.append(String(localized: "added \(file.addedAt.formatted(.dateTime.day().month(.abbreviated)))"))
        return parts.joined(separator: MenuOption.factSeparator)
    }

    /// A media type as the Mac names it ("PDF document"); "File" when it doesn't know it.
    private static func kind(of mediaType: String) -> String {
        UTType(mimeType: mediaType)?.localizedDescription ?? String(localized: "File")
    }

    static func scope(_ scope: KnowledgeViewModel.Scope) -> String {
        switch scope {
        case .all: String(localized: "All")
        case .documents: String(localized: "Documents")
        case .notes: String(localized: "Notes")
        }
    }
}
