import Foundation

/// A live web page a chat made, without its page: what a card and a list show.
public struct Artifact: Sendable, Hashable, Identifiable {
    public var id: String
    /// Its app path (`assets/….html`), what a reply carries.
    public var path: String
    public var chatId: String?
    public var title: String
    public var tags: [String]
    /// The page's version, from 1.
    public var version: Int
    public var createdAt: Date

    public init(
        id: String, path: String, chatId: String? = nil, title: String, tags: [String] = [], version: Int = 1,
        createdAt: Date = Date()
    ) {
        self.id = id
        self.path = path
        self.chatId = chatId
        self.title = title
        self.tags = tags
        self.version = version
        self.createdAt = createdAt
    }
}

/// An earlier page an artifact keeps.
public struct ArtifactVersion: Sendable, Hashable, Identifiable {
    public var version: Int
    public var createdAt: Date
    public var id: Int { version }

    public init(version: Int, createdAt: Date) {
        self.version = version
        self.createdAt = createdAt
    }
}

/// An artifact with its page and its earlier pages, newest first.
public struct ArtifactDetail: Sendable, Hashable {
    public var artifact: Artifact
    /// The page as written: a body, or a whole page.
    public var content: String
    /// The page as it runs: `content` in the app's frame when it is a body.
    public var shown: String
    public var versions: [ArtifactVersion]

    public init(artifact: Artifact, content: String, shown: String, versions: [ArtifactVersion] = []) {
        self.artifact = artifact
        self.content = content
        self.shown = shown
        self.versions = versions
    }
}
