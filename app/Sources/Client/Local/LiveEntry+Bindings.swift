import Bindings
import Foundation

extension LiveEntry {
    init(_ value: Bindings.LiveEntry) {
        self.init(
            source: Speaker(value.source),
            startMs: value.startMs,
            endMs: value.endMs,
            text: value.text,
            timed: value.timed
        )
    }
}
