import Client
import Foundation

/// How each kind of source shows: its symbol and its count ("2 meetings"). The one place a kind's look is decided.
extension ReplySource.Kind {
    var symbol: String {
        switch self {
        case .meeting: SessionSymbol.meeting
        case .entity: PeopleCopy.symbol
        case .document: SessionSymbol.document
        case .chat: SessionSymbol.chat
        case .note: AppleApp.notes.symbol
        case .web: SessionSymbol.web
        }
    }

    func count(_ count: Int) -> String {
        switch self {
        case .meeting: count == 1 ? String(localized: "1 meeting") : String(localized: "\(count) meetings")
        case .entity: PeopleCopy.sourceCount(count)
        case .document: count == 1 ? String(localized: "1 document") : String(localized: "\(count) documents")
        case .chat: count == 1 ? String(localized: "1 chat") : String(localized: "\(count) chats")
        case .note: count == 1 ? String(localized: "1 note") : String(localized: "\(count) notes")
        case .web: count == 1 ? String(localized: "1 web source") : String(localized: "\(count) web sources")
        }
    }
}

/// How one source shows in the list, and where opening it goes.
extension ReplySource {
    /// Unique among a reply's sources (Rust lists each once).
    var key: String {
        switch self {
        case .meeting(let id, _, _, _): "meeting:\(id)"
        case .entity(let entity): "entity:\(entity.id)"
        case .document(let path, _, _, _): "document:\(path)"
        case .chat(let id, _, _): "chat:\(id)"
        case .note(let id, _, _): "note:\(id)"
        case .web(let url, _): "web:\(url)"
        }
    }

    var title: String {
        switch self {
        case .meeting(_, let title, _, _), .chat(_, let title, _), .note(_, let title, _): title
        case .entity(let entity): entity.name
        case .document(_, let name, _, _): name
        case .web(let url, let title): title?.isEmpty == false ? title ?? url : URL(string: url)?.host() ?? url
        }
    }

    /// When it happened, its page, or its site.
    var detail: String? {
        switch self {
        case .meeting(_, _, let at, _): at.formatted(date: .abbreviated, time: .omitted)
        case .entity(let entity): PeopleCopy.facts(entity)
        case .document(_, _, let page, _): page.map { String(localized: "p. \($0)") }
        case .chat, .note: nil
        case .web(let url, _): URL(string: url)?.host()
        }
    }

    /// The words it was drawn on; none for a web page or a person, whose page has them.
    var excerpt: String? {
        switch self {
        case .meeting(_, _, _, let excerpt), .document(_, _, _, let excerpt), .chat(_, _, let excerpt),
            .note(_, _, let excerpt):
            excerpt.isEmpty ? nil : excerpt
        case .entity, .web: nil
        }
    }

    /// The screen it opens: its meeting, person, chat, or the document at its page; none for a note (Notes opens it) or a web
    /// page (the browser does).
    var destination: Destination? {
        switch self {
        case .meeting(let id, _, _, _): .meeting(id: id)
        case .entity(let entity): .entity(id: entity.id)
        case .chat(let id, _, _): .chat(id: id)
        case .document(let path, _, let page, _): .document(path: path, page: page)
        case .note, .web: nil
        }
    }

    var webURL: URL? {
        if case .web(let url, _) = self { URL(string: url) } else { nil }
    }
}
