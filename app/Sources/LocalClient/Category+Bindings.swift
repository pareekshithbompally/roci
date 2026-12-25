import Bindings
import Client
import Foundation

extension Category {
    init(_ value: Bindings.CategoryRow) {
        self.init(
            id: value.id,
            name: value.name,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
