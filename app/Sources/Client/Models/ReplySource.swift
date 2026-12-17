import Foundation

/// A source a reply drew on, one per meeting, document, earlier chat, Apple note or web page (docs/adr/0028).
/// Rust decides the list: each once, grouped by kind.
public enum ReplySource: Sendable, Hashable {
    case meeting(id: String, title: String, at: Date, excerpt: String)
    case document(path: String, name: String, page: Int?, excerpt: String)
    case chat(id: String, title: String, excerpt: String)
    case note(id: String, title: String, excerpt: String)
    case web(url: String, title: String?)

    /// The kinds, in the order a reply's sources list them.
    public enum Kind: Sendable, CaseIterable {
        case meeting, document, chat, note, web
    }

    public var kind: Kind {
        switch self {
        case .meeting: .meeting
        case .document: .document
        case .chat: .chat
        case .note: .note
        case .web: .web
        }
    }
}
