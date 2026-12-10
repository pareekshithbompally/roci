import Foundation

/// A file kept in Knowledge: what it is, and how far its indexing got (nil: its kind isn't indexed).
public struct KnowledgeFile: Sendable, Hashable, Identifiable {
    public var id: String
    public var path: String
    public var name: String
    public var mediaType: String
    /// An answer saved as a note.
    public var isNote: Bool
    /// Read as it is written (text, JSON), not converted.
    public var isText: Bool
    /// A PDF's pages, once it is read.
    public var pages: Int?
    public var addedAt: Date
    public var state: SourceState?
    /// Why it couldn't be read.
    public var error: String?
    /// Its pages (or the image) are also searched as pictures.
    public var pictures: Bool
    /// Its picture pieces, and how many are embedded (Indexing pictures… done of total).
    public var picturesTotal: Int
    public var picturesDone: Int

    public init(
        id: String, path: String, name: String, mediaType: String, isNote: Bool = false, isText: Bool = false,
        pages: Int? = nil, addedAt: Date, state: SourceState? = nil, error: String? = nil, pictures: Bool = false,
        picturesTotal: Int = 0, picturesDone: Int = 0
    ) {
        self.id = id
        self.path = path
        self.name = name
        self.mediaType = mediaType
        self.isNote = isNote
        self.isText = isText
        self.pages = pages
        self.addedAt = addedAt
        self.state = state
        self.error = error
        self.pictures = pictures
        self.picturesTotal = picturesTotal
        self.picturesDone = picturesDone
    }

    /// Where the list resumes after this file.
    public var cursor: ItemCursor { ItemCursor(at: addedAt, id: id) }
}
