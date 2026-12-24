import Client
import UI

/// What a chat is about: the page Ask was opened on. Its composer starts at the bottom with it attached, no landing.
public enum ChatContext: Hashable, Sendable {
    case mention(ChatMention)
    case file(ChatAttachment)

    /// Its name, as the panel's title gives it.
    var title: String {
        switch self {
        case .mention(let mention): mention.title
        case .file(let file): file.filename
        }
    }

    /// The composer's hint.
    var placeholder: String {
        switch self {
        case .mention(.meeting): String(localized: "Ask about this meeting…")
        case .mention(.entity(let entity)): String(localized: "Ask about \(entity.name)…")
        case .file: String(localized: "Ask about this document…")
        }
    }
}

/// A meeting, person, organization or project a message is about.
public enum ChatMention: Hashable, Sendable, Identifiable {
    case meeting(Meeting)
    case entity(Entity)

    public var id: String {
        switch self {
        case .meeting(let meeting): meeting.id
        case .entity(let entity): entity.id
        }
    }

    var title: String {
        switch self {
        case .meeting(let meeting): meeting.title
        case .entity(let entity): entity.name
        }
    }

    var symbol: String {
        switch self {
        case .meeting: SessionSymbol.meeting
        case .entity(let entity): SessionSymbol.of(entity)
        }
    }

    /// It as a message carries it, beside the text.
    var sent: SentReference {
        switch self {
        case .meeting: SentReference(Reference(kind: .meeting, id: id, label: title))
        case .entity: SentReference(Reference(kind: .entity, id: id, label: title))
        }
    }

    var meetingId: String? { if case .meeting(let meeting) = self { meeting.id } else { nil } }
}
