import Foundation

/// A person, organization or project by name, as a meeting heard it.
public struct EntityRef: Sendable, Hashable, Identifiable {
    public var name: String
    public var entityType: String

    public var id: String { entityType + ":" + name }

    public init(
        name: String,
        entityType: String
    ) {
        self.name = name
        self.entityType = entityType
    }
}
