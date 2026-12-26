import Bindings
import Client
import Foundation

extension TimedText {
    init(_ value: Bindings.TimedText) {
        self.init(
            text: value.text,
            start: value.start,
            end: value.end
        )
    }

    var bindings: Bindings.TimedText {
        Bindings.TimedText(
            text: text,
            start: start,
            end: end
        )
    }
}
