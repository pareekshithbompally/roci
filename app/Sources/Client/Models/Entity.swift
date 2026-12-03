import Foundation

public struct Entity: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var entityType: String
    public var meetings: Int

    public init(
        id: String,
        name: String,
        entityType: String,
        meetings: Int
    ) {
        self.id = id
        self.name = name
        self.entityType = entityType
        self.meetings = meetings
    }
}
