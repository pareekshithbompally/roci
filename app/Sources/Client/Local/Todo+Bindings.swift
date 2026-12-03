import Bindings
import Foundation

extension Todo {
    init(_ value: Bindings.TodoRow) {
        self.init(
            id: value.id,
            text: value.text,
            owner: value.owner,
            dueDate: value.dueDate,
            completed: value.completed,
            source: value.source,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
