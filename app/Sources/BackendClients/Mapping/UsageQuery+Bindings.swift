import Bindings
import Client
import Foundation

extension UsageQuery {
    init(_ value: Bindings.UsageQuery) {
        self.init(
            sinceAt: value.sinceAt.map { Date(unixMs: $0) },
            untilAt: value.untilAt.map { Date(unixMs: $0) },
            bucket: value.bucket.map { UsageBucketSize($0) }
        )
    }

    var bindings: Bindings.UsageQuery {
        Bindings.UsageQuery(
            sinceAt: sinceAt.map { $0.unixMs },
            untilAt: untilAt.map { $0.unixMs },
            bucket: bucket.map { $0.bindings }
        )
    }
}
