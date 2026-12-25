import Bindings
import Client
import Foundation

extension CategoryUsage {
    init(_ value: Bindings.CategoryBreakdown) {
        self.init(
            category: value.category,
            calls: Int(value.calls),
            inputTokens: Int(value.inputTokens),
            outputTokens: Int(value.outputTokens),
            estimatedCost: value.estimatedCost,
            unpricedCalls: Int(value.unpricedCalls)
        )
    }
}
