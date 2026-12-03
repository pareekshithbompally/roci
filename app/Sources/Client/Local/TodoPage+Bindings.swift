import Bindings
import Foundation

extension TodoPage {
    init(_ value: Bindings.TodosListResult) {
        self.init(
            items: value.items.map(TodoItem.init),
            total: Int(value.total)
        )
    }
}
