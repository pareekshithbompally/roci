import Bindings
import Client
import Foundation

extension UsageBucketPart {
    init(_ value: Bindings.UsageBucketPart) {
        self.init(
            key: value.key,
            part: value.part,
            calls: Int(value.calls),
            tokens: Int(value.tokens),
            estimatedCost: value.estimatedCost
        )
    }
}
