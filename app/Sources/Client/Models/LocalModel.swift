import Foundation

public struct LocalModel: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    /// Its Hugging Face repository (`org/name`) and that repository's page.
    public var repository: String
    public var pageUrl: URL?
    public var maker: String
    public var kind: LocalModelKind
    public var streams: Bool
    public var languages: [String]
    public var detectsLanguage: Bool
    public var bytes: Int
    public var installed: Bool
    public var downloading: Bool
    public var partial: Bool
    public var contextTokens: Int?
    public var tools: Bool?
    public var vision: Bool?
    public var quant: String?
    public var drafts: Bool

    public init(
        id: String,
        name: String,
        repository: String = "",
        pageUrl: URL? = nil,
        maker: String,
        kind: LocalModelKind,
        streams: Bool,
        languages: [String],
        detectsLanguage: Bool,
        bytes: Int,
        installed: Bool,
        downloading: Bool,
        partial: Bool,
        contextTokens: Int? = nil,
        tools: Bool? = nil,
        vision: Bool? = nil,
        quant: String? = nil,
        drafts: Bool
    ) {
        self.id = id
        self.name = name
        self.repository = repository
        self.pageUrl = pageUrl
        self.maker = maker
        self.kind = kind
        self.streams = streams
        self.languages = languages
        self.detectsLanguage = detectsLanguage
        self.bytes = bytes
        self.installed = installed
        self.downloading = downloading
        self.partial = partial
        self.contextTokens = contextTokens
        self.tools = tools
        self.vision = vision
        self.quant = quant
        self.drafts = drafts
    }
}

/// What an on-device model is for.
public enum LocalModelKind: Sendable, Hashable, CaseIterable {
    /// Speech to text.
    case speech
    /// Text to speech.
    case voice
    /// Search's embeddings.
    case embedding
    /// Search's reranker (Refine results).
    case reranker
    case chat

    /// Search's models: downloaded together, shown together.
    public static let search: [LocalModelKind] = [.embedding, .reranker]
}
