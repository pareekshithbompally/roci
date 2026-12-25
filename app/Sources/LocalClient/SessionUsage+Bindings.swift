import Bindings
import Client
import Foundation

extension SessionUsage {
    init(_ value: Bindings.SessionUsageRow) {
        self.init(
            category: value.category,
            provider: value.provider,
            model: value.model,
            inputTokens: Int(value.inputTokens),
            outputTokens: Int(value.outputTokens),
            estimatedCost: value.estimatedCost,
            audioSeconds: value.audioSeconds,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
