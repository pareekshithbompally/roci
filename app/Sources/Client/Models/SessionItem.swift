import Foundation

/// A row of the sidebar's history: a meeting or a chat.
public enum SessionItem: Sendable, Hashable, Identifiable {
    case meeting(Meeting)
    case chat(ChatSummary)

    public var id: String {
        switch self {
        case .meeting(let meeting): Self.meetingId(meeting.id)
        case .chat(let chat): Self.chatId(chat.id)
        }
    }

    /// The row id of the meeting `id`.
    public static func meetingId(_ id: String) -> String { "meeting:" + id }
    /// The row id of the chat `id`.
    public static func chatId(_ id: String) -> String { "chat:" + id }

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

    /// The same row under a new title.
    public func renamed(_ title: String) -> SessionItem {
        switch self {
        case .meeting(var meeting):
            meeting.title = title
            return .meeting(meeting)
        case .chat(var chat):
            chat.title = title
            return .chat(chat)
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
