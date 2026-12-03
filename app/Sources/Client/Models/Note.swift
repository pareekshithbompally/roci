import Foundation

public struct Note: Sendable, Hashable, Identifiable {
    public var id: String
    public var text: String
    public var createdAt: Date
    public var updatedAt: Date

    public init(
        id: String,
        text: String,
        createdAt: Date,
        updatedAt: Date
    ) {
        self.id = id
        self.text = text
        self.createdAt = createdAt
        self.updatedAt = updatedAt
    }
}
