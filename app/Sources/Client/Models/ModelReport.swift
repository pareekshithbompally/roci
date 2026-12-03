import Foundation

public struct ModelReport: Sendable, Hashable {
    public var input: [Modality]?
    public var output: [Modality]?
    public var tools: Bool?
    public var reasoning: Bool?
    public var contextTokens: Int?

    public init(
        input: [Modality]? = nil,
        output: [Modality]? = nil,
        tools: Bool? = nil,
        reasoning: Bool? = nil,
        contextTokens: Int? = nil
    ) {
        self.input = input
        self.output = output
        self.tools = tools
        self.reasoning = reasoning
        self.contextTokens = contextTokens
    }
}
