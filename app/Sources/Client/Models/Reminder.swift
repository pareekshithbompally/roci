import Foundation

public struct Reminder: Sendable, Hashable {
    public var notificationId: Int
    public var fireAt: Date
    public var status: String
    public var createdAt: Date

    public init(
        notificationId: Int,
        fireAt: Date,
        status: String,
        createdAt: Date
    ) {
        self.notificationId = notificationId
        self.fireAt = fireAt
        self.status = status
        self.createdAt = createdAt
    }
}
