import Foundation

public struct NotificationResponse: Sendable, Hashable, Identifiable {
    public var id: String
    public var action: String
    public var userInfo: [String: String]

    public init(
        id: String,
        action: String,
        userInfo: [String: String]
    ) {
        self.id = id
        self.action = action
        self.userInfo = userInfo
    }
}
