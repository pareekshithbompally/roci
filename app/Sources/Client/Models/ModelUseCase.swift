import Foundation

public struct ModelUseCase: Sendable, Hashable {
    public var provider: String
    public var model: String
    public var category: String
    public var calls: Int
    public var tokens: Int
    public var estimatedCost: Double

    public init(
        provider: String,
        model: String,
        category: String,
        calls: Int,
        tokens: Int,
        estimatedCost: Double
    ) {
        self.provider = provider
        self.model = model
        self.category = category
        self.calls = calls
        self.tokens = tokens
        self.estimatedCost = estimatedCost
    }
}
