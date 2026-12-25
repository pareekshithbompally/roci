import Bindings
import Client
import Foundation

extension UsageBucket {
    init(_ value: Bindings.UsageBucket) {
        self.init(
            key: value.key,
            calls: Int(value.calls),
            inputTokens: Int(value.inputTokens),
            outputTokens: Int(value.outputTokens),
            cacheReadTokens: Int(value.cacheReadTokens),
            estimatedCost: value.estimatedCost
        )
    }
}
