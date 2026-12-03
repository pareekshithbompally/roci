import Foundation

public struct Todo: Sendable, Hashable, Identifiable {
    public var id: String
    public var text: String
    public var owner: String?
    public var dueDate: String?
    public var completed: Bool
    public var source: String
    public var createdAt: Date

    public init(
        id: String,
        text: String,
        owner: String? = nil,
        dueDate: String? = nil,
        completed: Bool,
        source: String,
        createdAt: Date
    ) {
        self.id = id
        self.text = text
        self.owner = owner
        self.dueDate = dueDate
        self.completed = completed
        self.source = source
        self.createdAt = createdAt
    }
}
