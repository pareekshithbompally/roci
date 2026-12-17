import Foundation

/// An entity found by name.
public struct FoundEntity: Sendable, Hashable, Identifiable {
    public var entity: Entity
    /// One of the main ones, as Rust decides it.
    public var prominent: Bool
    public var id: String { entity.id }

    public init(
        entity: Entity,
        prominent: Bool
    ) {
        self.entity = entity
        self.prominent = prominent
    }
}
