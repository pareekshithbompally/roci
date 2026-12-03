import Bindings
import Foundation

extension ModelPrice {
    init(_ value: Bindings.ModelPrice) {
        self.init(
            inputPer1m: value.inputPer1m,
            outputPer1m: value.outputPer1m,
            perMinute: value.perMinute,
            cacheReadPer1m: value.cacheReadPer1m,
            cacheWritePer1m: value.cacheWritePer1m
        )
    }

    var bindings: Bindings.ModelPrice {
        Bindings.ModelPrice(
            inputPer1m: inputPer1m,
            outputPer1m: outputPer1m,
            perMinute: perMinute,
            cacheReadPer1m: cacheReadPer1m,
            cacheWritePer1m: cacheWritePer1m
        )
    }
}
