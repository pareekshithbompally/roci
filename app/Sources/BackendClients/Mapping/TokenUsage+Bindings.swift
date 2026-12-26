import Bindings
import Client
import Foundation

extension TokenUsage {
    init(_ value: Bindings.TokenUsage) {
        self.init(
            inputTokens: value.inputTokens.map { Int($0) },
            outputTokens: value.outputTokens.map { Int($0) },
            totalTokens: value.totalTokens.map { Int($0) },
            cacheReadTokens: value.cacheReadTokens.map { Int($0) },
            cacheWriteTokens: value.cacheWriteTokens.map { Int($0) },
            reasoningTokens: value.reasoningTokens.map { Int($0) }
        )
    }
}
