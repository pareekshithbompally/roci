import Bindings
import Foundation

extension RelatedSource {
    init(_ value: Bindings.RelatedSource) {
        self.init(
            kind: value.kind,
            id: value.id,
            title: value.title,
            score: value.score,
            at: Date(unixMs: value.at)
        )
    }
}
