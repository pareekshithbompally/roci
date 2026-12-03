import Foundation

public struct ModelOverrides: Sendable, Hashable {
    public var vision: Bool?
    public var audio: Bool?
    public var pdf: Bool?
    public var tools: Bool?
    public var reasoning: Bool?

    public init(
        vision: Bool? = nil,
        audio: Bool? = nil,
        pdf: Bool? = nil,
        tools: Bool? = nil,
        reasoning: Bool? = nil
    ) {
        self.vision = vision
        self.audio = audio
        self.pdf = pdf
        self.tools = tools
        self.reasoning = reasoning
    }
}
