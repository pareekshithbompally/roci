import Bindings
import Client
import Foundation

extension EntityRef {
    init(_ value: Bindings.EntityRef) {
        self.init(
            name: value.name,
            entityType: value.entityType
        )
    }

    var bindings: Bindings.EntityRef {
        Bindings.EntityRef(
            name: name,
            entityType: entityType
        )
    }
}
