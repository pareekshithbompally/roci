import Bindings
import Client
import Foundation

extension WebSource {
    init(_ value: Bindings.WebSource) {
        self.init(
            url: value.url,
            title: value.title
        )
    }
}
