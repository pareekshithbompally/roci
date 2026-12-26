import Bindings
import Client
import Foundation

extension KnowledgeGraph {
    init(_ value: Bindings.GraphView) {
        self.init(
            nodes: value.nodes.map(GraphNode.init),
            edges: value.edges.map(GraphEdge.init)
        )
    }
}
