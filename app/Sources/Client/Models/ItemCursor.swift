import Foundation

public struct ItemCursor: Sendable, Hashable, Identifiable {
    public var at: Date
    public var id: String

    public init(
        at: Date,
        id: String
    ) {
        self.at = at
        self.id = id
    }
}
