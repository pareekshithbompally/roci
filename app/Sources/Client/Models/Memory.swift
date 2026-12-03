import Foundation

public struct Memory: Sendable, Hashable, Identifiable {
    public var id: String
    public var text: String
    public var source: String
    public var entityId: String?
    public var pinned: Bool
    public var createdAt: Date
    public var updatedAt: Date

    public init(
        id: String,
        text: String,
        source: String,
        entityId: String? = nil,
        pinned: Bool,
        createdAt: Date,
        updatedAt: Date
    ) {
        self.id = id
        self.text = text
        self.source = source
        self.entityId = entityId
        self.pinned = pinned
        self.createdAt = createdAt
        self.updatedAt = updatedAt
    }
}
