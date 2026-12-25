import Bindings
import Client
import Foundation

extension HexStatus {
    init(_ value: Bindings.HexStatus) {
        self.init(
            running: value.running,
            models: value.models.map(HexModel.init)
        )
    }
}
