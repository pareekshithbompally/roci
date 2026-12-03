import Foundation

public struct MemoryEntity: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var entityType: String
    public var createdAt: Date
    public var updatedAt: Date

    public init(
        id: String,
        name: String,
        entityType: String,
        createdAt: Date,
        updatedAt: Date
    ) {
        self.id = id
        self.name = name
        self.entityType = entityType
        self.createdAt = createdAt
        self.updatedAt = updatedAt
    }
}
