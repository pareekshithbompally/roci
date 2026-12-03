import Bindings
import Foundation

extension SavedPrice {
    init(_ value: Bindings.SavedPrice) {
        self.init(
            inputPer1m: value.inputPer1m,
            outputPer1m: value.outputPer1m,
            perMinute: value.perMinute
        )
    }
}
