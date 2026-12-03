import Foundation

public struct UsageBucketPart: Sendable, Hashable {
    public var key: String
    public var part: String
    public var calls: Int
    public var tokens: Int
    public var estimatedCost: Double

    public init(
        key: String,
        part: String,
        calls: Int,
        tokens: Int,
        estimatedCost: Double
    ) {
        self.key = key
        self.part = part
        self.calls = calls
        self.tokens = tokens
        self.estimatedCost = estimatedCost
    }
}
