import Foundation

public struct MemoryGraph: Sendable, Hashable {
    public var entities: [MemoryEntity]
    public var memories: [Memory]
    /// What a memory can be about besides the user (person, organization, …), in the order offered.
    public var entityKinds: [String]

    public init(
        entities: [MemoryEntity],
        memories: [Memory],
        entityKinds: [String] = []
    ) {
        self.entities = entities
        self.memories = memories
        self.entityKinds = entityKinds
    }
}
