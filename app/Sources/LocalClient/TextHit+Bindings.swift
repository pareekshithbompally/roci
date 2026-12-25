import Bindings
import Client
import Foundation

extension TextHit {
    init(_ value: Bindings.TextHit) {
        self.init(
            kind: SearchKind(value.kind),
            id: value.id,
            title: value.title,
            excerpt: value.excerpt,
            at: Date(unixMs: value.at),
            ranges: value.ranges.map(TextRange.init),
            titleRanges: value.titleRanges.map(TextRange.init)
        )
    }
}
