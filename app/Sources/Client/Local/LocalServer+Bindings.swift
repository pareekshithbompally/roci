import Bindings
import Foundation

extension LocalServer {
    init(_ value: Bindings.LocalServer) {
        self.init(
            id: value.id,
            baseUrl: value.baseUrl,
            running: value.running,
            models: value.models.map(ListedModel.init)
        )
    }
}
