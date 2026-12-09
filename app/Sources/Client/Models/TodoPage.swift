import Foundation

/// A page of the To-dos list, how many match in all, and how many of those the words match are open and done.
public struct TodoPage: Sendable, Hashable {
    public var items: [TodoItem]
    public var total: Int
    public var open: Int
    public var done: Int

    public init(items: [TodoItem], total: Int, open: Int = 0, done: Int = 0) {
        self.items = items
        self.total = total
        self.open = open
        self.done = done
    }
}
