import Bindings
import Client
import Foundation

extension Memory {
    init(_ value: Bindings.MemoryRow) {
        self.init(
            id: value.id,
            text: value.text,
            source: value.source,
            entityId: value.entityId,
            pinned: value.pinned,
            createdAt: Date(unixMs: value.createdAt),
            updatedAt: Date(unixMs: value.updatedAt)
        )
    }
}
