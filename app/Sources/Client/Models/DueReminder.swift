import Foundation

public struct DueReminder: Sendable, Hashable {
    public var todoId: String
    public var meetingId: String?
    public var todoText: String
    public var meetingTitle: String?
    public var fireAt: Date
    public var notificationId: Int

    public init(
        todoId: String,
        meetingId: String? = nil,
        todoText: String,
        meetingTitle: String? = nil,
        fireAt: Date,
        notificationId: Int
    ) {
        self.todoId = todoId
        self.meetingId = meetingId
        self.todoText = todoText
        self.meetingTitle = meetingTitle
        self.fireAt = fireAt
        self.notificationId = notificationId
    }
}
