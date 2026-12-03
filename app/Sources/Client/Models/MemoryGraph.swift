import Foundation

public struct MemoryGraph: Sendable, Hashable {
    public var entities: [MemoryEntity]
    public var memories: [Memory]

    public init(
        entities: [MemoryEntity],
        memories: [Memory]
    ) {
        self.entities = entities
        self.memories = memories
    }
}
