/// A file sent with a question: copied into the app's files and kept with the chat.
public struct ChatAttachment: Sendable, Hashable {
    /// Where the file is now.
    public var path: String
    public var mediaType: String
    public var filename: String
    /// A document goes to the model whole instead of being looked up as needed (Search, the default).
    public var sendWhole: Bool
    /// Kept in Knowledge; else the chat's own, deleted with it.
    public var keep: Bool
    /// Its pages (or the image) are also searched as pictures.
    public var pictures: Bool

    public init(
        path: String, mediaType: String, filename: String, sendWhole: Bool = false, keep: Bool = false,
        pictures: Bool = false
    ) {
        self.path = path
        self.mediaType = mediaType
        self.filename = filename
        self.sendWhole = sendWhole
        self.keep = keep
        self.pictures = pictures
    }
}
