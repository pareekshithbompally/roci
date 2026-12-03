import Bindings
import Foundation

extension HexNotes {
    init(_ value: Bindings.HexNotes) {
        self.init(
            title: value.title,
            summary: value.summary
        )
    }
}
