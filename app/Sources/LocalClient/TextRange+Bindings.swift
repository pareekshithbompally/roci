import Bindings
import Client

extension TextRange {
    init(_ value: Bindings.TextRange) {
        self.init(start: Int(value.start), end: Int(value.end))
    }

    var bindings: Bindings.TextRange { .init(start: UInt32(clamping: start), end: UInt32(clamping: end)) }
}
