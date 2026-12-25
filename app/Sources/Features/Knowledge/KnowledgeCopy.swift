import Client
import Foundation
import UI
import UniformTypeIdentifiers

/// What Knowledge says.
enum KnowledgeCopy {
    static let title = String(localized: "Knowledge")
    static let empty = String(localized: "Add files, or drop them here, and every chat can use them.")
    static let noMatch = String(localized: "Nothing matches.")
    static let search = String(localized: "Search Knowledge")
    static let add = String(localized: "Add files")
    static let addFailed = String(localized: "Couldn’t add that file.")
    static let more = String(localized: "More")
    static let openWithApp = String(localized: "Open with its app")

    static let deleteQuestion = String(localized: "Delete this file?")
    static let deleteMessage = String(localized: "Chats that used it keep their answers; it won’t be searched again.")
    static let deleteFailed = String(localized: "Couldn’t delete it. Nothing was removed.")
    static let missing = String(localized: "This file isn’t in Knowledge any more.")
    static let notSaved = String(localized: "Your changes aren’t saved yet. They’ll be saved again as you write.")
    static let placeholder = String(localized: "Write")
    static let markup = String(localized: "Markup")
    static let markupNotSaved = String(
        localized: "Your markup couldn’t be saved, so the file wasn’t changed. It’s still here.")
    static let tryAgain = String(localized: "Try Again")
    static let locked = String(localized: "This PDF is locked")
    static let lockedMessage = String(localized: "It can’t be marked up. You can still read, search and ask about it.")
    static let notSearched = String(localized: "Not searched")
    static func indexingPictures(_ file: KnowledgeFile) -> String {
        String(localized: "Pictures \(file.picturesDone) of \(file.picturesTotal)")
    }

    static let scopeLabel = String(localized: "Show")
    static let loadFailed = String(localized: "Couldn’t load Knowledge.")

    static func count(_ count: Int, more: Bool) -> String {
        more ? String(localized: "\(count)+ files") : String(localized: "\(count) files")
    }

    /// What a file is: "Note", or its type as the Mac names it ("PDF document").
    static func kind(_ file: KnowledgeFile) -> String {
        file.isNote ? String(localized: "Note") : kind(of: file.mediaType)
    }

    /// "PDF document · 24 pages".
    static func facts(_ file: KnowledgeFile) -> String {
        [kind(file), file.pages.map(SharedCopy.pageCount)].compactMap(\.self).joined(
            separator: MenuOption.factSeparator)
    }

    /// A media type as the Mac names it ("PDF document"); "File" when it doesn't know it.
    private static func kind(of mediaType: String) -> String {
        UTType(mimeType: mediaType)?.localizedDescription ?? String(localized: "File")
    }

    static func show(_ show: KnowledgeShow) -> String {
        switch show {
        case .all: String(localized: "All")
        case .documents: String(localized: "Documents")
        case .notes: String(localized: "Notes")
        }
    }
}
