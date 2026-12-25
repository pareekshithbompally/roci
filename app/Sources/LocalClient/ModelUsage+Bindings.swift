import Bindings
import Client
import Foundation

extension ModelUsage {
    init(_ value: Bindings.ProviderModelBreakdown) {
        self.init(
            provider: value.provider,
            model: value.model,
            calls: Int(value.calls),
            inputTokens: Int(value.inputTokens),
            outputTokens: Int(value.outputTokens),
            cacheReadTokens: Int(value.cacheReadTokens),
            cacheWriteTokens: Int(value.cacheWriteTokens),
            reasoningTokens: Int(value.reasoningTokens),
            estimatedCost: value.estimatedCost,
            unpricedCalls: Int(value.unpricedCalls),
            audioSeconds: value.audioSeconds
        )
    }
}
