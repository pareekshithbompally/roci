import Client
import Foundation
import UI

/// How each kind of source shows: its symbol and its heading in the sources list. The one place a kind's look is decided.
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

    /// Its group's label in the sources list ("Meetings").
    var heading: String {
        switch self {
        case .meeting: String(localized: "Meetings")
        case .entity: PeopleCopy.title
        case .document: String(localized: "Documents")
        case .chat: String(localized: "Chats")
        case .note: String(localized: "Notes")
        case .web: String(localized: "Web")
        }
    }

    /// The symbol for sources of `kinds`: the one kind's own, else the mark for sources of several kinds.
    static func symbol(of kinds: [Self]) -> String {
        kinds.count == 1 ? kinds[0].symbol : "books.vertical"
    }
}

/// How one source shows in the list, and where opening it goes.
extension ReplySource {
    /// Unique among a reply's sources (Rust lists each once).
    var key: String {
        switch self {
        case .meeting(let id, _, _, _): "meeting:\(id)"
        case .entity(let entity): "entity:\(entity.id)"
        case .document(let path, _, _): "document:\(path)"
        case .chat(let id, _, _): "chat:\(id)"
        case .note(let id, _, _): "note:\(id)"
        case .web(let url, _): "web:\(url)"
        }
    }

    var title: String {
        switch self {
        case .meeting(_, let title, _, _), .chat(_, let title, _), .note(_, let title, _): title
        case .entity(let entity): entity.name
        case .document(_, let name, _): name
        case .web(let url, let title): title?.isEmpty == false ? title ?? url : URL(string: url)?.host() ?? url
        }
    }

    /// A row of the sources list: what it says under the title, and the screen it opens; none for a note or a web page.
    struct Opening {
        var detail: String?
        var excerpt: String?
        var destination: Destination?
    }

    /// Its rows: one, or a document's one for each place drawn on. A web page or a person has no excerpt: its page has it.
    var openings: [Opening] {
        switch self {
        case .meeting(let id, _, let at, let excerpt):
            [
                Opening(
                    detail: at.formatted(date: .abbreviated, time: .omitted), excerpt: excerpt,
                    destination: .meeting(id: id))
            ]
        case .entity(let entity): [Opening(detail: PeopleCopy.facts(entity), destination: .entity(id: entity.id))]
        case .document(let path, _, let passages):
            passages.map {
                Opening(
                    detail: $0.page.map { String(localized: "p. \($0)") }, excerpt: $0.excerpt,
                    destination: .document(path: path, place: DocumentPlace(page: $0.page, quote: $0.quote)))
            }
        case .chat(let id, _, let excerpt): [Opening(excerpt: excerpt, destination: .chat(id: id))]
        case .note(_, _, let excerpt): [Opening(excerpt: excerpt)]
        case .web(let url, _): [Opening(detail: URL(string: url)?.host())]
        }
    }

    var webURL: URL? {
        if case .web(let url, _) = self { URL(string: url) } else { nil }
    }
}
