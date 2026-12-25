import Bindings
import Client

extension DictationLevels {
    init(_ value: Bindings.DictationLevels) {
        self.init(id: value.id, low: value.low, middle: value.middle, high: value.high)
    }
}
