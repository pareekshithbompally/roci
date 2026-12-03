import Foundation

public struct ModelUsage: Sendable, Hashable {
    public var provider: String
    public var model: String
    public var calls: Int
    public var inputTokens: Int
    public var outputTokens: Int
    public var cacheReadTokens: Int
    public var cacheWriteTokens: Int
    public var reasoningTokens: Int
    public var estimatedCost: Double
    public var unpricedCalls: Int
    public var audioSeconds: Double

    public init(
        provider: String,
        model: String,
        calls: Int,
        inputTokens: Int,
        outputTokens: Int,
        cacheReadTokens: Int,
        cacheWriteTokens: Int,
        reasoningTokens: Int,
        estimatedCost: Double,
        unpricedCalls: Int,
        audioSeconds: Double
    ) {
        self.provider = provider
        self.model = model
        self.calls = calls
        self.inputTokens = inputTokens
        self.outputTokens = outputTokens
        self.cacheReadTokens = cacheReadTokens
        self.cacheWriteTokens = cacheWriteTokens
        self.reasoningTokens = reasoningTokens
        self.estimatedCost = estimatedCost
        self.unpricedCalls = unpricedCalls
        self.audioSeconds = audioSeconds
    }
}
