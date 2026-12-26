import Bindings
import Client
import Foundation

extension MemoryEntity {
    init(_ value: Bindings.MemoryEntityRow) {
        self.init(
            id: value.id,
            name: value.name,
            entityType: value.entityType,
            createdAt: Date(unixMs: value.createdAt),
            updatedAt: Date(unixMs: value.updatedAt)
        )
    }
}
