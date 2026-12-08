import Foundation

/// What the composer's + menu offers for a chat's next message, as Rust decides it.
public struct AttachOptions: Sendable, Hashable {
    /// A kind of file the menu offers.
    public enum Kind: Sendable, Hashable {
        case images, pdfs, textFiles, audio, video
    }

    /// One menu item: a kind and the file extensions its picker accepts.
    public struct Item: Sendable, Hashable {
        public var kind: Kind
        public var extensions: [String]

        public init(kind: Kind, extensions: [String]) {
            self.kind = kind
            self.extensions = extensions
        }
    }

    public var items: [Item]
    /// A document can be looked up instead of sent whole.
    public var canLookUp: Bool
    public var takesImages: Bool
    public var maxFiles: Int
    /// The files Import Meeting takes: recordings, and transcripts.
    public var importAudio: [String]
    public var importTranscript: [String]

    /// Whether a file is a document (a PDF or text file, by Rust's kinds), which can be looked up or sent whole.
    public func isDocument(_ filename: String) -> Bool {
        let ext = Self.fileExtension(of: filename)
        return items.contains { [.pdfs, .textFiles].contains($0.kind) && $0.extensions.contains(ext) }
    }

    /// Whether a file is one the menu's kinds take.
    public func accepts(_ filename: String) -> Bool {
        items.contains { $0.extensions.contains(Self.fileExtension(of: filename)) }
    }

    private static func fileExtension(of filename: String) -> String {
        (filename as NSString).pathExtension.lowercased()
    }

    public init(
        items: [Item], canLookUp: Bool, takesImages: Bool, maxFiles: Int, importAudio: [String] = [],
        importTranscript: [String] = []
    ) {
        self.items = items
        self.canLookUp = canLookUp
        self.takesImages = takesImages
        self.maxFiles = maxFiles
        self.importAudio = importAudio
        self.importTranscript = importTranscript
    }
}
