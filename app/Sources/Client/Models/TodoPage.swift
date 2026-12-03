import Foundation

public struct TodoPage: Sendable, Hashable {
    public var items: [TodoItem]
    public var total: Int

    public init(
        items: [TodoItem],
        total: Int
    ) {
        self.items = items
        self.total = total
    }
}
