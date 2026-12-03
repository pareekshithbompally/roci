import Foundation

public struct FactSources: Sendable, Hashable {
    public var input: FactSource
    public var output: FactSource
    public var tools: FactSource
    public var reasoning: FactSource
    public var contextTokens: FactSource

    public init(
        input: FactSource,
        output: FactSource,
        tools: FactSource,
        reasoning: FactSource,
        contextTokens: FactSource
    ) {
        self.input = input
        self.output = output
        self.tools = tools
        self.reasoning = reasoning
        self.contextTokens = contextTokens
    }
}
