import Bindings
import Foundation

extension SidePartial {
    init(_ value: Bindings.SidePartial) {
        self.init(speaker: value.speaker, text: value.text)
    }
}
