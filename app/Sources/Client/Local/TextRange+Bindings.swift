import Bindings

extension TextRange {
    init(_ value: Bindings.TextRange) {
        self.init(start: Int(value.start), end: Int(value.end))
    }
}
