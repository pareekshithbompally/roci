import Foundation

/// A source a reply drew on, one per meeting, person or project, document, earlier chat, Apple note or web page.
public enum ReplySource: Sendable, Hashable {
    case meeting(id: String, title: String, at: Date, excerpt: String)
    case entity(Entity)
    case document(path: String, name: String, passages: [SourcePassage])
    case chat(id: String, title: String, excerpt: String)
    case note(id: String, title: String, excerpt: String)
    case web(url: String, title: String?)

    /// A place in a document a reply drew on.
    public struct SourcePassage: Sendable, Hashable {
        /// From 1; nil in a document without pages.
        public var page: Int?
        /// The words to find there; nil when only the page is known.
        public var quote: String?
        public var excerpt: String

        public init(page: Int?, quote: String?, excerpt: String) {
            self.page = page
            self.quote = quote
            self.excerpt = excerpt
        }
    }

    /// The kinds, in the order a reply's sources list them.
    public enum Kind: Sendable, CaseIterable {
        case meeting, entity, document, chat, note, web
    }

    public var kind: Kind {
        switch self {
        case .meeting: .meeting
        case .entity: .entity
        case .document: .document
        case .chat: .chat
        case .note: .note
        case .web: .web
        }
    }
}
