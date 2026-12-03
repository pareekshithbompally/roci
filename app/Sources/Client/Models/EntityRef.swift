import Foundation

public struct EntityRef: Sendable, Hashable {
    public var name: String
    public var entityType: String

    public init(
        name: String,
        entityType: String
    ) {
        self.name = name
        self.entityType = entityType
    }
}
