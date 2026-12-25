import Bindings
import Client
import Foundation

extension UsageSummary {
    init(_ value: Bindings.UsageSummary) {
        self.init(
            totalCost: value.totalCost,
            totalInputTokens: Int(value.totalInputTokens),
            totalOutputTokens: Int(value.totalOutputTokens),
            totalCacheReadTokens: Int(value.totalCacheReadTokens),
            totalCalls: Int(value.totalCalls),
            unpricedCalls: Int(value.unpricedCalls),
            firstAt: value.firstAt.map { Date(unixMs: $0) },
            byProviderModel: value.byProviderModel.map(ModelUsage.init),
            byCategory: value.byCategory.map(CategoryUsage.init),
            byTool: value.byTool.map(ToolUsage.init),
            trend: value.trend.map(UsageBucket.init),
            trendByModel: value.trendByModel.map(UsageBucketPart.init),
            trendByUseCase: value.trendByUseCase.map(UsageBucketPart.init),
            byModelUseCase: value.byModelUseCase.map(ModelUseCase.init)
        )
    }
}
