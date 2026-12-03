import Bindings
import Foundation

extension SidePartial {
    init(_ value: Bindings.SidePartial) {
        self.init(
            source: Speaker(value.source),
            text: value.text
        )
    }
}
