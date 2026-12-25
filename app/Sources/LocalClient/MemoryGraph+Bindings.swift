import Bindings
import Client
import Foundation

extension MemoryGraph {
    init(_ value: Bindings.MemoryGraph) {
        self.init(
            entities: value.entities.map(MemoryEntity.init),
            memories: value.memories.map(Memory.init),
            entityKinds: value.entityKinds
        )
    }
}
