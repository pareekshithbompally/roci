import Foundation

public struct UsageSummary: Sendable, Hashable {
    public var totalCost: Double
    public var totalInputTokens: Int
    public var totalOutputTokens: Int
    public var totalCacheReadTokens: Int
    public var totalCalls: Int
    public var unpricedCalls: Int
    public var firstAt: Date?
    public var byProviderModel: [ModelUsage]
    public var byCategory: [CategoryUsage]
    public var byTool: [ToolUsage]
    public var trend: [UsageBucket]
    public var trendByModel: [UsageBucketPart]
    public var trendByUseCase: [UsageBucketPart]
    public var byModelUseCase: [ModelUseCase]

    public init(
        totalCost: Double,
        totalInputTokens: Int,
        totalOutputTokens: Int,
        totalCacheReadTokens: Int,
        totalCalls: Int,
        unpricedCalls: Int,
        firstAt: Date? = nil,
        byProviderModel: [ModelUsage],
        byCategory: [CategoryUsage],
        byTool: [ToolUsage],
        trend: [UsageBucket],
        trendByModel: [UsageBucketPart],
        trendByUseCase: [UsageBucketPart],
        byModelUseCase: [ModelUseCase]
    ) {
        self.totalCost = totalCost
        self.totalInputTokens = totalInputTokens
        self.totalOutputTokens = totalOutputTokens
        self.totalCacheReadTokens = totalCacheReadTokens
        self.totalCalls = totalCalls
        self.unpricedCalls = unpricedCalls
        self.firstAt = firstAt
        self.byProviderModel = byProviderModel
        self.byCategory = byCategory
        self.byTool = byTool
        self.trend = trend
        self.trendByModel = trendByModel
        self.trendByUseCase = trendByUseCase
        self.byModelUseCase = byModelUseCase
    }
}
