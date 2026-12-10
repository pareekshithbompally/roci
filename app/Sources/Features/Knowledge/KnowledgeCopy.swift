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
    static let open = String(localized: "Open")
    static let ask = String(localized: "Ask")
    static let openWithApp = String(localized: "Open with its app")
    static let showInFinder = String(localized: "Show in Finder")

    static let delete = String(localized: "Delete")
    static let deleteQuestion = String(localized: "Delete this file?")
    static let deleteMessage = String(localized: "Chats that used it keep their answers; it won’t be searched again.")
    static let deleteFailed = String(localized: "Couldn’t delete it. Nothing was removed.")
    static let missing = String(localized: "This file isn’t in Knowledge any more.")
    static let indexing = String(localized: "Indexing")
    static let unreadable = String(localized: "Couldn’t read")
    static let ready = String(localized: "Ready")
    /// The Ask chat's field hint, and the control that puts its panel away.
    public static let askPlaceholder = String(localized: "Ask about this document")
    static let closeAsk = String(localized: "Close")
    static let notSearched = String(localized: "Not searched")
    static func indexingPictures(_ file: KnowledgeFile) -> String {
        String(localized: "Indexing pictures \(file.picturesDone) of \(file.picturesTotal)")
    }

    /// Searching a file's pages as pictures: the add sheet and the document's switch.
    static let addTitle = String(localized: "Add to Knowledge")
    static let addAction = String(localized: "Add")
    static let pictures = String(localized: "Search pages as pictures")
    static func picturesFootnote(_ estimate: Duration) -> String {
        let time = estimate.formatted(.units(allowed: [.hours, .minutes, .seconds], width: .wide, maximumUnitCount: 1))
        return String(localized: "Also finds charts, diagrams and scans. About \(time) of background work.")
    }
    static let picturesOn = String(localized: "Stop searching pages as pictures")
    static let picturesOff = String(localized: "Search pages as pictures")
    static func pageCount(_ pages: Int) -> String {
        String(AttributedString(localized: "^[\(pages) page](inflect: true)").characters)
    }

    static let scopeLabel = String(localized: "Show")
    static let loadFailed = String(localized: "Couldn’t load Knowledge.")

    /// The list's columns.
    static let nameColumn = String(localized: "Name")
    static let kindColumn = String(localized: "Kind")
    static let pagesColumn = String(localized: "Pages")
    static let addedColumn = String(localized: "Added")
    static let stateColumn = String(localized: "State")
    /// A fact the file doesn't have (a spreadsheet's pages).
    static let none = "—"

    static func count(_ count: Int, more: Bool) -> String {
        more ? String(localized: "\(count)+ files") : String(localized: "\(count) files")
    }

    /// What a file is: "Note", or its type as the Mac names it ("PDF document").
    static func kind(_ file: KnowledgeFile) -> String {
        file.isNote ? String(localized: "Note") : kind(of: file.mediaType)
    }

    static func pages(_ file: KnowledgeFile) -> String { file.pages.map { "\($0)" } ?? none }

    /// When a file was added ("28 Nov, 14:02").
    static func added(_ file: KnowledgeFile) -> String {
        file.addedAt.formatted(.dateTime.day().month(.abbreviated).hour().minute())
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
