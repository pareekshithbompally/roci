import Foundation

/// A row of the sidebar's history: a meeting or a chat.
public enum SessionItem: Sendable, Hashable, Identifiable {
    case meeting(Meeting)
    case chat(ChatSummary)

    public var id: String {
        switch self {
        case .meeting(let meeting): "meeting:" + meeting.id
        case .chat(let chat): "chat:" + chat.id
        }
    }

    /// The time the list sorts on: a meeting's creation, a chat's last message.
    public var at: Date {
        switch self {
        case .meeting(let meeting): meeting.createdAt
        case .chat(let chat): chat.lastMessageAt
        }
    }

    public var title: String {
        switch self {
        case .meeting(let meeting): meeting.title
        case .chat(let chat): chat.title
        }
    }

    /// The cursor that lists the rows after this one.
    public var cursor: ItemCursor {
        switch self {
        case .meeting(let meeting): ItemCursor(at: meeting.createdAt, id: meeting.id)
        case .chat(let chat): ItemCursor(at: chat.lastMessageAt, id: chat.id)
        }
    }
}
