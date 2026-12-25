import Bindings
import Client
import Foundation

extension Entity {
    init(_ value: Bindings.EntityHit) {
        self.init(
            id: value.id,
            name: value.name,
            entityType: value.entityType,
            meetings: Int(value.meetings)
        )
    }
}
