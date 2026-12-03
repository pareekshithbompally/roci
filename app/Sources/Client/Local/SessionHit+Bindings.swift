import Bindings
import Foundation

extension SessionHit {
    init(_ value: Bindings.SessionSearchHit) {
        self.init(
            sourceType: value.sourceType,
            sourceId: value.sourceId,
            title: value.title,
            excerpt: value.excerpt,
            timestamp: Date(unixMs: value.timestamp),
            matchType: value.matchType
        )
    }
}
