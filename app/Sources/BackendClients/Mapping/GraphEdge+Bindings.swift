import Bindings
import Client
import Foundation

extension GraphEdge {
    init(_ value: Bindings.GraphEdge) {
        self.init(
            source: value.source,
            target: value.target,
            relation: value.relation
        )
    }
}
