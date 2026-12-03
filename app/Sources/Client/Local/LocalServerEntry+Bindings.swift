import Bindings
import Foundation

extension LocalServerEntry {
    init(_ value: Bindings.LocalRow) {
        self.init(
            server: LocalServer(value.server),
            saved: value.saved.map { ModelProvider($0) }
        )
    }
}
