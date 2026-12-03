import Foundation

public struct MeetingRef: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var createdAt: Date

    public init(
        id: String,
        title: String,
        createdAt: Date
    ) {
        self.id = id
        self.title = title
        self.createdAt = createdAt
    }
}
