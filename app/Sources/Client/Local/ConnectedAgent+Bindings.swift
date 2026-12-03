import Bindings
import Foundation

extension ConnectedAgent {
    init(_ value: Bindings.ConnectedAgent) {
        self.init(
            name: value.name,
            title: value.title
        )
    }
}
