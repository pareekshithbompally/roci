import Foundation

/// What the person changed on a proposal's card before approving it.
public struct ProposalEdits: Sendable, Hashable {
    /// The words they gave it; nil: as proposed.
    public var text: String?
    /// The settings changes they left out, by place.
    public var leftOut: Set<Int>
    /// The keys they typed for an MCP server, by name.
    public var keys: [String: String]

    public init(text: String? = nil, leftOut: Set<Int> = [], keys: [String: String] = [:]) {
        self.text = text
        self.leftOut = leftOut
        self.keys = keys
    }
}
