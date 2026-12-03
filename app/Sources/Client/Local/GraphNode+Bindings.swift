import Bindings
import Foundation

extension GraphNode {
    init(_ value: Bindings.GraphNode) {
        self.init(
            id: value.id,
            label: value.label,
            kind: value.kind,
            rank: value.rank,
            group: Int(value.group)
        )
    }
}
