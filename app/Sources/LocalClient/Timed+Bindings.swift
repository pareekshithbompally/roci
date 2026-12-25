import Bindings
import Client
import Foundation

extension Timed {
    init(_ value: Bindings.Timed) {
        self.init(
            segments: value.segments.map(TimedText.init),
            words: value.words.map(TimedText.init)
        )
    }

    var bindings: Bindings.Timed {
        Bindings.Timed(
            segments: segments.map(\.bindings),
            words: words.map(\.bindings)
        )
    }
}
