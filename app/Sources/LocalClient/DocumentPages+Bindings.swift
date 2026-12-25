import Bindings
import Client
import Foundation

extension DocumentPages {
    init(_ value: Bindings.DocumentPages) {
        self.init(
            name: value.name,
            pages: value.pages
        )
    }
}
