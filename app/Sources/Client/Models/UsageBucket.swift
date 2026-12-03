import Foundation

public struct UsageBucket: Sendable, Hashable {
    public var key: String
    public var calls: Int
    public var inputTokens: Int
    public var outputTokens: Int
    public var cacheReadTokens: Int
    public var estimatedCost: Double

    public init(
        key: String,
        calls: Int,
        inputTokens: Int,
        outputTokens: Int,
        cacheReadTokens: Int,
        estimatedCost: Double
    ) {
        self.key = key
        self.calls = calls
        self.inputTokens = inputTokens
        self.outputTokens = outputTokens
        self.cacheReadTokens = cacheReadTokens
        self.estimatedCost = estimatedCost
    }
}
