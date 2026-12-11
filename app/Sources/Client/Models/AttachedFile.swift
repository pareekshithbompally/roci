/// A file a message carries: its app path (`assets/…`), its name and type.
public struct AttachedFile: Sendable, Hashable {
    public var path: String
    public var filename: String
    public var mediaType: String

    public init(path: String, filename: String, mediaType: String) {
        self.path = path
        self.filename = filename
        self.mediaType = mediaType
    }

    public var isImage: Bool { mediaType.hasPrefix("image/") }
    /// Copied into the app (a saved message's), not a file on disk still being sent.
    public var isSaved: Bool { !path.hasPrefix("/") }
}
