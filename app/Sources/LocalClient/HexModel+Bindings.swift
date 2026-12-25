import Bindings
import Client
import Foundation

extension HexModel {
    init(_ value: Bindings.HexModel) {
        self.init(
            id: value.id,
            name: value.name,
            installed: value.installed
        )
    }
}
