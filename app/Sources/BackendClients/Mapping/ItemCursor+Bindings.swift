import Bindings
import Client
import Foundation

extension ItemCursor {
    init(_ value: Bindings.ItemCursor) {
        self.init(
            at: Date(unixMs: value.at),
            id: value.id
        )
    }

    var bindings: Bindings.ItemCursor {
        Bindings.ItemCursor(
            at: at.unixMs,
            id: id
        )
    }
}
