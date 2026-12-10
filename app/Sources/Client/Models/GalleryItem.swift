import Foundation

/// One Gallery folder.
public enum GalleryKind: Sendable, Hashable, CaseIterable {
    case image
    case audio
}

/// How an image was made.
public struct ImageFacts: Sendable, Hashable {
    public var prompt: String
    public var provider: String
    public var model: String
    public var aspectRatio: String

    public init(prompt: String, provider: String, model: String, aspectRatio: String) {
        self.prompt = prompt
        self.provider = provider
        self.model = model
        self.aspectRatio = aspectRatio
    }
}

/// One Gallery item: an image with its facts, or audio with its words.
public struct GalleryItem: Sendable, Hashable, Identifiable {
    public var id: String
    public var kind: GalleryKind
    public var path: String
    public var previewPath: String?
    public var chatId: String?
    public var durationSeconds: Double?
    public var createdAt: Date
    /// Kept, so it can be deleted on its own; a chat's goes with its chat.
    public var deletable: Bool
    public var image: ImageFacts?
    /// The model that made an image, named as Default Models names it.
    public var model: ModelCredit?
    public var text: String?
    /// The voice audio was spoken in ("Soprano 1.1 · Lily").
    public var voice: String?
    /// When each sentence and word of `text` is spoken (a saved reply's).
    public var marks: [SpeechMark]
    /// The title of the chat it came from.
    public var chatTitle: String?

    public init(
        id: String,
        kind: GalleryKind,
        path: String,
        previewPath: String? = nil,
        chatId: String? = nil,
        durationSeconds: Double? = nil,
        createdAt: Date,
        deletable: Bool = false,
        image: ImageFacts? = nil,
        model: ModelCredit? = nil,
        text: String? = nil,
        voice: String? = nil,
        marks: [SpeechMark] = [],
        chatTitle: String? = nil
    ) {
        self.id = id
        self.kind = kind
        self.path = path
        self.previewPath = previewPath
        self.chatId = chatId
        self.durationSeconds = durationSeconds
        self.createdAt = createdAt
        self.deletable = deletable
        self.image = image
        self.model = model
        self.text = text
        self.voice = voice
        self.marks = marks
        self.chatTitle = chatTitle
    }

    /// Where the list resumes after this item.
    public var cursor: ItemCursor { ItemCursor(at: createdAt, id: id) }
}
