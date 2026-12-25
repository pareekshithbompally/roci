import Bindings
import Client
import Foundation

extension TodoPage {
    init(_ value: Bindings.TodoSearchResult) {
        self.init(
            items: value.items.map(TodoItem.init), total: Int(value.total), open: Int(value.open),
            done: Int(value.done))
    }
}
