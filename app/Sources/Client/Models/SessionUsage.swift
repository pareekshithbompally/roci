import Foundation

public struct SessionUsage: Sendable, Hashable {
    public var category: String
    public var provider: String
    public var model: String
    public var inputTokens: Int
    public var outputTokens: Int
    public var estimatedCost: Double?
    public var audioSeconds: Double
    public var createdAt: Date

    public init(
        category: String,
        provider: String,
        model: String,
        inputTokens: Int,
        outputTokens: Int,
        estimatedCost: Double? = nil,
        audioSeconds: Double,
        createdAt: Date
    ) {
        self.category = category
        self.provider = provider
        self.model = model
        self.inputTokens = inputTokens
        self.outputTokens = outputTokens
        self.estimatedCost = estimatedCost
        self.audioSeconds = audioSeconds
        self.createdAt = createdAt
    }
}
