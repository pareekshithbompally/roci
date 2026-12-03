import Foundation

public struct GraphEdge: Sendable, Hashable {
    public var source: String
    public var target: String
    public var relation: String

    public init(
        source: String,
        target: String,
        relation: String
    ) {
        self.source = source
        self.target = target
        self.relation = relation
    }
}
