import Foundation

public struct KnowledgeGraph: Sendable, Hashable {
    public var nodes: [GraphNode]
    public var edges: [GraphEdge]

    public init(
        nodes: [GraphNode],
        edges: [GraphEdge]
    ) {
        self.nodes = nodes
        self.edges = edges
    }
}
