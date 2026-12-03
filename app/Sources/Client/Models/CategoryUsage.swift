import Foundation

public struct CategoryUsage: Sendable, Hashable {
    public var category: String
    public var calls: Int
    public var inputTokens: Int
    public var outputTokens: Int
    public var estimatedCost: Double
    public var unpricedCalls: Int

    public init(
        category: String,
        calls: Int,
        inputTokens: Int,
        outputTokens: Int,
        estimatedCost: Double,
        unpricedCalls: Int
    ) {
        self.category = category
        self.calls = calls
        self.inputTokens = inputTokens
        self.outputTokens = outputTokens
        self.estimatedCost = estimatedCost
        self.unpricedCalls = unpricedCalls
    }
}
