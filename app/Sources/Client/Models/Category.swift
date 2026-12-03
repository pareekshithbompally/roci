import Foundation

public struct Category: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var createdAt: Date

    public init(
        id: String,
        name: String,
        createdAt: Date
    ) {
        self.id = id
        self.name = name
        self.createdAt = createdAt
    }
}
