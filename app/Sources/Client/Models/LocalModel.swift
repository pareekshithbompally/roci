import Foundation

public struct LocalModel: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var maker: String
    public var kind: String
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
        maker: String,
        kind: String,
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
