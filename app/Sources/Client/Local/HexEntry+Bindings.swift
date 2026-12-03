import Bindings
import Foundation

extension HexEntry {
    init(_ value: Bindings.HexEntry) {
        self.init(
            source: value.source,
            startMs: Int(value.startMs),
            endMs: Int(value.endMs),
            text: value.text
        )
    }
}
