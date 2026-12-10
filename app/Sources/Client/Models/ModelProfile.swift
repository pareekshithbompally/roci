import Foundation

public struct ModelProfile: Sendable, Hashable {
    public var input: [Modality]
    public var output: [Modality]
    public var tools: Bool
    public var reasoning: Bool
    public var contextTokens: Int?
    public var known: Bool
    public var sourceOf: FactSources
    public var correctedInputs: [Modality]
    public var correctedOutputs: [Modality]

    public init(
        input: [Modality],
        output: [Modality],
        tools: Bool,
        reasoning: Bool,
        contextTokens: Int? = nil,
        known: Bool,
        sourceOf: FactSources,
        correctedInputs: [Modality],
        correctedOutputs: [Modality] = []
    ) {
        self.input = input
        self.output = output
        self.tools = tools
        self.reasoning = reasoning
        self.contextTokens = contextTokens
        self.known = known
        self.sourceOf = sourceOf
        self.correctedInputs = correctedInputs
        self.correctedOutputs = correctedOutputs
    }
}
