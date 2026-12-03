import Foundation

public struct GraphNode: Sendable, Hashable, Identifiable {
    public var id: String
    public var label: String
    public var kind: String
    public var rank: Double
    public var group: Int

    public init(
        id: String,
        label: String,
        kind: String,
        rank: Double,
        group: Int
    ) {
        self.id = id
        self.label = label
        self.kind = kind
        self.rank = rank
        self.group = group
    }
}
